//! Integration tests for U5 desktop services in `pairdraw-desktop`:
//! - Atomic save, dirty dot, window title, recent files, save-failure banner
//! - Autosave 3 s debounce, window blur flush, window hide flush, disk fingerprint check (R14)
//! - Single close-tab prompt and multi-document quit review (`confirm_all_documents`)
//! - Outside change (clean reloads, dirty asks Reload / Ignore)
//! - Settings › AI assistants (U5M `pairdraw-mcp-install` client inspection, toggle, backup, error alert)

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::services::{MemoryMcpClientStore, memory_mcp_client_store};
use pairdraw_desktop::shell::settings::SettingsPage;
use pairdraw_desktop::shell::{FilePicker, QueuedFilePicker};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    Panels, SettingsUi, headless_app, headless_shell, headless_window, open_headless_session,
};
use pairdraw_mcp_install::McpClientId;
use slint::{ComponentHandle as _, Model as _};
use ui_theme::theme::AppTheme;

/// The card about the last assistant that was changed: whether it is an error, and its heading.
fn notice(window: &pairdraw_desktop::MainWindow) -> Option<(bool, String)> {
    let groups = window.global::<SettingsUi>().get_groups();
    let card = groups.iter().find(|group| group.id == "client")?;
    Some((card.kind == 1, card.title.into()))
}

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let seq = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pairdraw-u5-services-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn has_accessible(
    window: &pairdraw_desktop::MainWindow,
    role: AccessibleRole,
    label: &str,
) -> bool {
    ElementHandle::find_by_accessible_label(window, label)
        .any(|element| element.accessible_role() == Some(role))
}

/// Remembers the names the save dialog is asked with, and cancels it.
struct AskedNames(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

impl FilePicker for AskedNames {
    fn pick_open(&mut self) -> Option<String> {
        None
    }

    fn pick_save(&mut self, name: &str) -> Option<String> {
        self.0.borrow_mut().push(name.to_owned());
        None
    }
}

#[test]
fn desktop_services_end_to_end() {
    let dir = temp_dir("all");

    // 1. Open, Save, Save As, dirty dot, title, recent files, save-failure banner
    {
        open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
            .expect("open headless");
        let shell = headless_shell().expect("shell");
        let window = headless_window().expect("window");

        shell.borrow_mut().dispatch("new");
        let clean_title = window.get_window_title().to_string();
        assert!(clean_title.contains("Untitled"), "title: {clean_title}");
        assert!(!clean_title.contains('*'), "clean title must not have *");

        let app = headless_app().expect("app");
        app.borrow_mut()
            .add_rectangle(10.0, 20.0, 100.0, 80.0)
            .expect("add rect");
        shell.borrow_mut().refresh_workspace();
        let dirty_title = window.get_window_title().to_string();
        assert!(dirty_title.contains('*'), "dirty title: {dirty_title}");

        // Save As via QueuedFilePicker
        let saved_fig = dir.join("design.fig");
        let mut picker = QueuedFilePicker::default();
        picker
            .save_queue
            .push_back(saved_fig.to_string_lossy().into_owned());
        shell.borrow_mut().file_picker = Box::new(picker);
        shell.borrow_mut().dispatch("save-as");
        shell.borrow_mut().finish_saves();
        assert!(saved_fig.exists(), "design.fig should exist after Save As");
        assert!(
            !app.borrow().has_unsaved_changes(),
            "saved doc must be clean"
        );
        assert!(
            window.get_window_title().to_string().contains("design"),
            "title should update to saved filename"
        );
        let recents = shell.borrow().workspace.borrow().recent_documents();
        assert_eq!(
            recents.first().and_then(|d| d.path()),
            Some(saved_fig.to_string_lossy().as_ref())
        );

        // Save As offers the name with the ending of the document's kind and format.
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        shell.borrow_mut().file_picker = Box::new(AskedNames(asked.clone()));
        let kind = app.borrow().editor.view.document_kind;
        app.borrow_mut().editor.view.document_kind = "board";
        shell.borrow_mut().dispatch("save-as");
        shell.borrow_mut().finish_saves();
        app.borrow_mut().editor.view.document_kind = kind;
        shell.borrow_mut().dispatch("save-as");
        shell.borrow_mut().finish_saves();
        let path = app.borrow_mut().path.replace("design.pen".to_owned());
        shell.borrow_mut().dispatch("save-as");
        shell.borrow_mut().finish_saves();
        app.borrow_mut().path = path;
        assert_eq!(*asked.borrow(), ["design.jam", "design.fig", "design.pen"]);

        // A `.pen` holds one page: a save of two says so (`reportWriteWarnings`).
        window.global::<Panels>().invoke_add_page();
        let mut picker = QueuedFilePicker::default();
        for name in ["design.pen", "design.fig"] {
            let path = dir.join(name).to_string_lossy().into_owned();
            picker.save_queue.push_back(path);
        }
        shell.borrow_mut().file_picker = Box::new(picker);
        shell.borrow_mut().dispatch("save-as");
        shell.borrow_mut().finish_saves();
        let told = "Pencil.dev files hold one page; 2 pages were merged into";
        assert!(
            window
                .get_toasts()
                .iter()
                .any(|toast| toast.message.contains(told)),
            "the save tells that the pages were merged"
        );
        shell.borrow_mut().dispatch("save-as");
        shell.borrow_mut().finish_saves();

        // Save failure on a read-only file shows the persistent banner
        let ro_file = dir.join("readonly.fig");
        std::fs::copy(&saved_fig, &ro_file).expect("copy ro");
        let mut perms = std::fs::metadata(&ro_file).expect("meta").permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&ro_file, perms).expect("set readonly");
        let err = app
            .borrow_mut()
            .save_to(&ro_file.to_string_lossy())
            .expect_err("read-only save must fail");
        assert!(!err.is_empty());
        shell.borrow_mut().refresh_workspace();
        assert!(
            window.get_save_failure_visible(),
            "save failure banner must show on read-only error"
        );
        assert!(
            has_accessible(&window, AccessibleRole::Button, "Save elsewhere"),
            "the card must offer Save elsewhere"
        );
        // Restore write permission for cleanup
        let mut perms = std::fs::metadata(&ro_file).expect("meta").permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            perms.set_mode(0o644);
        }
        #[cfg(not(unix))]
        #[expect(clippy::permissions_set_readonly_false)]
        // It warns of what Unix makes of it.
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(&ro_file, perms);
    }

    // 2. Autosave 3 s debounce, blur flush, hide flush
    {
        open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
            .expect("open headless");
        let shell = headless_shell().expect("shell");
        shell.borrow_mut().dispatch("new");
        let app = headless_app().expect("app");
        let autosave_path = dir.join("autosave.fig");
        app.borrow_mut()
            .add_rectangle(0.0, 0.0, 50.0, 50.0)
            .expect("rect 1");
        app.borrow_mut()
            .save_to(&autosave_path.to_string_lossy())
            .expect("initial save");
        let bytes_after_save = std::fs::read(&autosave_path).expect("read");

        // Second edit: nothing written before 3 s, written after 3.5 s.
        app.borrow_mut()
            .add_rectangle(60.0, 0.0, 50.0, 50.0)
            .expect("rect 2");
        shell.borrow_mut().advance_services_clock(1000);
        assert!(
            app.borrow().has_unsaved_changes(),
            "autosave must not fire at 1 s"
        );
        shell.borrow_mut().advance_services_clock(2500);
        assert!(
            !app.borrow().has_unsaved_changes(),
            "autosave must fire after 3 s debounce"
        );
        let bytes_after_debounce = std::fs::read(&autosave_path).expect("read");
        assert_ne!(bytes_after_save, bytes_after_debounce);

        // Blur flush
        app.borrow_mut()
            .add_rectangle(120.0, 0.0, 50.0, 50.0)
            .expect("rect 3");
        shell.borrow_mut().window_blur();
        shell.borrow_mut().finish_saves();
        assert!(
            !app.borrow().has_unsaved_changes(),
            "blur must flush autosave"
        );

        // Hide flush
        app.borrow_mut()
            .add_rectangle(180.0, 0.0, 50.0, 50.0)
            .expect("rect 4");
        shell.borrow_mut().window_hide();
        shell.borrow_mut().finish_saves();
        assert!(
            !app.borrow().has_unsaved_changes(),
            "hide must flush autosave"
        );
    }

    // 3. Outside change: clean reloads, dirty asks Reload / Ignore
    {
        open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
            .expect("open headless");
        let shell = headless_shell().expect("shell");
        let window = headless_window().expect("window");
        shell.borrow_mut().dispatch("new");
        let app = headless_app().expect("app");
        let base = dir.join("base.fig");
        let disk = dir.join("disk.fig");
        app.borrow_mut()
            .save_to(&base.to_string_lossy())
            .expect("save base");
        app.borrow_mut()
            .add_rectangle(10.0, 10.0, 60.0, 40.0)
            .expect("rect");
        app.borrow_mut()
            .save_to(&disk.to_string_lossy())
            .expect("save disk");
        let tab_id = shell
            .borrow()
            .workspace
            .borrow()
            .registry
            .active_tab_id()
            .to_owned();
        shell.borrow_mut().advance_services_clock(1200);
        // Clean doc reloads silently when base overwrites disk.
        std::fs::copy(&base, &disk).expect("overwrite disk with base");
        shell.borrow_mut().check_outside_change(&tab_id, true);
        assert!(!shell.borrow().disk_change_open());
        let app = headless_app().expect("reloaded app");
        let children = app
            .borrow()
            .document
            .graph()
            .node(&app.borrow().page_id)
            .and_then(|n| n.child_ids.value())
            .map_or(0, Vec::len);
        assert_eq!(children, 0, "clean doc must reload base (0 shapes)");

        // Dirty doc asks Reload / Ignore.
        app.borrow_mut()
            .add_rectangle(100.0, 10.0, 60.0, 40.0)
            .expect("dirty rect");
        shell.borrow_mut().advance_services_clock(1200);
        shell.borrow_mut().check_outside_change(&tab_id, true);
        assert!(shell.borrow().disk_change_open());
        assert!(has_accessible(
            &window,
            AccessibleRole::Button,
            "Load theirs"
        ));
        assert!(has_accessible(&window, AccessibleRole::Button, "Keep mine"));
        // Ignore keeps the edit.
        shell.borrow_mut().disk_change_answer(1);
        assert!(!shell.borrow().disk_change_open());
        let children = app
            .borrow()
            .document
            .graph()
            .node(&app.borrow().page_id)
            .and_then(|n| n.child_ids.value())
            .map_or(0, Vec::len);
        assert_eq!(children, 1, "Ignore must keep local edit");

        // Reload discards local edit and loads disk.
        shell.borrow_mut().check_outside_change(&tab_id, true);
        assert!(shell.borrow().disk_change_open());
        shell.borrow_mut().disk_change_answer(0);
        assert!(!shell.borrow().disk_change_open());
        let app = headless_app().expect("reloaded app");
        let children = app
            .borrow()
            .document
            .graph()
            .node(&app.borrow().page_id)
            .and_then(|n| n.child_ids.value())
            .map_or(0, Vec::len);
        assert_eq!(children, 0, "Reload must restore file from disk");
    }

    // 4. Multi-document quit review prompt
    {
        open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
            .expect("open headless");
        let shell = headless_shell().expect("shell");
        let window = headless_window().expect("window");
        shell.borrow_mut().dispatch("new");
        headless_app()
            .expect("app 1")
            .borrow_mut()
            .add_rectangle(0.0, 0.0, 20.0, 20.0)
            .expect("rect 1");
        shell.borrow_mut().dispatch("new");
        headless_app()
            .expect("app 2")
            .borrow_mut()
            .add_rectangle(0.0, 0.0, 30.0, 30.0)
            .expect("rect 2");
        let quit_now = shell.borrow_mut().request_quit();
        assert!(!quit_now, "quit must pause for 2 dirty documents");
        assert!(window.get_unsaved_open());
        assert!(has_accessible(
            &window,
            AccessibleRole::Button,
            "Review Changes…"
        ));
        assert!(has_accessible(
            &window,
            AccessibleRole::Button,
            "Discard Changes"
        ));
        // Cancel clears quit_pending.
        shell.borrow_mut().unsaved_answer(2);
        assert!(!window.get_unsaved_open());
        assert!(!shell.borrow().services_ui.quit_pending);
    }

    // 5. Settings › AI assistants (U5M pairdraw-mcp-install)
    {
        open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
            .expect("open headless");
        let shell = headless_shell().expect("shell");
        let window = headless_window().expect("window");
        let mut fake = MemoryMcpClientStore::empty();
        fake.set_client(
            McpClientId::ClaudeCode,
            true,
            "~/.claude.json".to_owned(),
            Some(r#"{"mcpServers":{}}"#.to_owned()),
        );
        fake.set_client(
            McpClientId::ClaudeDesktop,
            true,
            "~/claude_desktop_config.json".to_owned(),
            Some(r#"{"mcpServers":{}}"#.to_owned()),
        );
        fake.set_write_error(McpClientId::ClaudeDesktop, Some("write-failed".to_owned()));
        shell.borrow().workspace.borrow_mut().mcp_client_store = memory_mcp_client_store(fake);

        shell.borrow_mut().dispatch("settings");
        shell
            .borrow_mut()
            .show_settings_page(SettingsPage::Assistants);
        shell.borrow_mut().mcp_refresh_sync();
        assert_eq!(shell.borrow().services_ui.mcp.statuses.len(), 10);

        // Toggle Claude Code on -> success alert with backup notice.
        shell.borrow_mut().mcp_toggle_sync("claude-code", true);
        assert_eq!(
            notice(&window),
            Some((false, "Added to Claude Code".to_owned()))
        );

        // Toggle Claude Desktop on -> failure alert.
        shell.borrow_mut().mcp_toggle_sync("claude-desktop", true);
        assert_eq!(
            notice(&window),
            Some((true, "Could not change Claude Desktop".to_owned()))
        );
        assert!(has_accessible(
            &window,
            AccessibleRole::Button,
            "Check again"
        ));
    }

    let _ = std::fs::remove_dir_all(&dir);
}
