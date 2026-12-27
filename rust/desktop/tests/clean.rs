//! What the owner had removed, merged and renamed (2026-12-23): the removed entries are in no
//! menu, list, sheet or panel, and what stays is still there.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use pairdraw_desktop::menu::{NATIVE_FEATURES, is_removed, native_entries, native_groups};
use pairdraw_desktop::shell::keymap::as_shown_here as here;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    MainWindow, Modifiers, Panels, PointerKind, Proto, SH, headless_app, headless_shell,
    headless_window, open_headless_session,
};
use slint::ComponentHandle as _;
use slint::platform::{Key, WindowEvent};
use ui_commands::{KeyPlatform, MenuEntry, ShortcutPlatform, key_commands};

/// What the owner had removed, written here so that the app's own list is checked against it.
const GONE: [&str; 9] = [
    "view-multiplayer-cursors",
    "export-video",
    "insert-script",
    "goodies",
    "dev-tools",
    "profiler",
    "view-shader-mode",
    "present",
    "save-to",
];

fn window() -> Rc<MainWindow> {
    headless_window().expect("window")
}

fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
}

fn shows(label: &str) -> bool {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .next()
        .is_some()
}

fn has(label: &str, role: AccessibleRole) -> bool {
    ElementHandle::find_by_accessible_label(&*window(), label)
        .any(|found| found.accessible_role() == Some(role))
}

fn chord(held: &[Key], key: Key) {
    let send = |event| pairdraw_desktop::shell::keys::send_event(&window(), event);
    for &down in held {
        send(WindowEvent::KeyPressed { text: down.into() });
    }
    send(WindowEvent::KeyPressed { text: key.into() });
    send(WindowEvent::KeyReleased { text: key.into() });
    for &up in held.iter().rev() {
        send(WindowEvent::KeyReleased { text: up.into() });
    }
    wait(50);
}

fn open(path: Option<&str>) {
    open_headless_session(
        path,
        1280.0,
        1500.0,
        ui_theme::theme::AppTheme::Light,
        LocalStorage::memory(),
    )
    .expect("open");
    window().set_show_actions(true);
}

fn frame(from: (f64, f64), to: (f64, f64)) {
    let shell = headless_shell().expect("shell");
    let mut shell = shell.borrow_mut();
    shell.choose_tool("FRAME");
    let none = Modifiers::default();
    shell.canvas_pointer(PointerKind::Down, from.0, from.1, 0, none);
    shell.canvas_pointer(PointerKind::Move, to.0, to.1, 0, none);
    shell.canvas_pointer(PointerKind::Up, to.0, to.1, 0, none);
    shell.choose_tool("SELECT");
}

fn refresh() {
    headless_shell()
        .expect("shell")
        .borrow_mut()
        .refresh_panels(true);
    wait(20);
}

fn ids_of(entries: &[MenuEntry], out: &mut BTreeSet<String>) {
    for entry in entries {
        out.extend(entry.id.clone());
        ids_of(&entry.sub, out);
    }
}

fn the_menu_bar_leaves_them_out_and_keeps_the_rest() {
    let platform = ShortcutPlatform::Mac;
    let entries = native_entries(platform, &NATIVE_FEATURES);
    let shown: BTreeSet<String> = entries.iter().map(|entry| entry.id.clone()).collect();
    let mut shared = BTreeSet::new();
    for (_, items) in native_groups(platform, &NATIVE_FEATURES) {
        ids_of(&items, &mut shared);
    }
    for id in GONE {
        assert!(!shown.contains(id), "{id} is in the menu bar");
    }
    for id in &shared {
        let gone = GONE.contains(&id.as_str());
        assert!(gone || shown.contains(id), "{id} left the menu bar");
    }
    let snap = entries
        .iter()
        .find(|entry| entry.id == "snap-pixel-grid")
        .expect("View > Preferences keeps Snap to pixel grid");
    assert!(snap.accelerator.is_some(), "and its key");
}

fn the_command_list_leaves_them_out() {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().open_palette();
    let found = |query: &str| -> Vec<String> {
        shell.borrow_mut().palette_query_edited(query);
        let rows = shell.borrow().palette_row_labels();
        rows.into_iter()
            .filter(|(header, ..)| !header)
            .map(|(_, label, _)| label.to_lowercase())
            .collect()
    };
    for gone in [
        "multiplayer",
        "as video",
        "insert script",
        "goodies",
        "developer tools",
        "profiler",
        "shader mode",
        "language",
    ] {
        let rows = found(gone);
        assert!(
            !rows.iter().any(|row| row.contains(gone)),
            "{gone}: {rows:?}"
        );
    }
    assert!(!found("present").iter().any(|row| row == "present"));
    for kept in ["preview", "show comments", "keyboard shortcuts"] {
        let rows = found(kept);
        assert!(rows.iter().any(|row| row == kept), "{kept}: {rows:?}");
    }
    shell.borrow_mut().close_palette();
}

fn the_shortcut_sheet_names_no_removed_key() {
    let shell = headless_shell().expect("shell");
    let sections = shell.borrow().shortcut_sections();
    let entries: Vec<_> = sections
        .iter()
        .flat_map(|section| &section.entries)
        .collect();
    for id in GONE {
        assert!(!entries.iter().any(|entry| entry.id == id), "{id}");
    }
    assert!(
        !entries
            .iter()
            .any(|entry| entry.shortcut.contains(&here("⌥⌘\\"))),
        "the key of the multiplayer cursors"
    );
    let preview = entries
        .iter()
        .find(|entry| entry.id == "toggle-preview")
        .expect("Preview");
    assert_eq!(
        preview.shortcut.split(", ").count(),
        2,
        "Preview keeps both keys: {}",
        preview.shortcut
    );
    let comments = entries
        .iter()
        .find(|entry| entry.id == "view-comments")
        .expect("comments");
    assert_eq!(comments.label, "Show comments");
}

/// Nothing may say that a key belongs to a command that is gone.
fn the_removed_hold_no_key() {
    let platform = if cfg!(target_os = "macos") {
        KeyPlatform::Mac
    } else {
        KeyPlatform::Other
    };
    for command in key_commands(platform) {
        assert!(!is_removed(&command.id), "{}", command.id);
    }
}

fn both_keys_open_and_close_the_preview() {
    let previewing = || window().global::<Proto>().get_previewing();
    for held in [&[Key::Control][..], &[Key::Control, Key::Alt][..]] {
        chord(held, Key::Return);
        assert!(previewing(), "{held:?} opens the preview");
        chord(held, Key::Return);
        assert!(!previewing(), "{held:?} closes it");
    }
}

fn the_zoom_menu_has_no_snap_row() {
    let sh = window();
    let sh = sh.global::<SH>();
    sh.invoke_zoom_toggle();
    wait(20);
    for kept in ["Pixel grid", "Rulers", "Show comments"] {
        assert!(has(kept, AccessibleRole::ListItem), "{kept}");
    }
    for gone in ["Snap to pixel grid", "Comments"] {
        assert!(!has(gone, AccessibleRole::ListItem), "{gone}");
    }
    sh.invoke_zoom_toggle();
}

fn the_panels_name_things_once() {
    let shell = headless_shell().expect("shell");
    window()
        .global::<Panels>()
        .invoke_choose_view("design".into());
    refresh();
    assert!(window().global::<Proto>().get_has_targets(), "two frames");
    // The round button of the document's island, named with its keys.
    let preview = window().get_preview_label();
    assert!(preview.starts_with("Preview"), "{preview}");
    assert!(
        has(&preview, AccessibleRole::Button),
        "the Prototype button"
    );
    assert!(!has("Play", AccessibleRole::Button));
    assert!(!shows("Export as video"));
    // A part of its own now, asked for from the "..." menu at the head of the properties.
    for label in ["More actions", "Design memory for this layer"] {
        ElementHandle::find_by_accessible_label(&*window(), label)
            .find(|found| found.size().height > 0.0)
            .unwrap_or_else(|| panic!("no {label}"))
            .invoke_accessible_default_action();
        wait(100);
    }
    assert!(shows("Design memory for this layer"));

    assert!(shell.borrow_mut().dispatch("selection.createComponent"));
    assert!(shell.borrow_mut().dispatch("selection.createInstance"));
    // The two stand in the card of changes, which an instance has once something of its own is set.
    let app = headless_app().expect("app");
    {
        let app = &mut *app.borrow_mut();
        let instance = app.editor.state.selected_ids[0].clone();
        let patch = scene_graph::types::decode_node_patch(r#"{"opacity":0.5}"#).expect("patch");
        app.editor
            .update_node_with_undo(
                app.document.graph_mut(),
                &instance,
                &patch,
                scene_graph::types::JsString::from("Opacity"),
            )
            .expect("opacity");
    }
    refresh();
    assert!(shows("Push changes to main component"));
    assert!(!shows("Push overrides to main"));
    assert!(shows("Reset all changes"));
}

fn the_three_resets_are_told_apart() {
    // Two are rows of the "..." menu, each under its own words (`u14` runs one of them); the third is
    // the button with its own sign in the card of changes.
    let menu = include_str!("../src/shell/props.rs");
    for (action, key) in [
        ("restore-layer", "restoreComponentLayer"),
        ("reset-layer-overrides", "resetLayerChanges"),
    ] {
        let at = menu.find(&format!("\"{action}\"")).expect(action);
        let row = &menu[at..];
        let row = &row[..row.find("));").expect("the end of the row")];
        assert!(row.contains(&format!("\"{key}\"")), "{action}: {row}");
    }
    let card = include_str!("../ui/props-head.slint");
    let at = card.find("\"resetAllChanges\"").expect("resetAllChanges");
    let sign = card[..at].rfind("icons/").expect("icon");
    assert_eq!(
        card[sign..at].split('"').next(),
        Some("icons/rotate-ccw.svg")
    );
}

fn the_new_texts_follow_the_language() {
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().set_language("id");
    refresh();
    assert!(shows("Memori desain untuk layer ini"));
    window().global::<SH>().invoke_zoom_toggle();
    wait(20);
    assert!(has("Tampilkan komentar", AccessibleRole::ListItem));
    window().global::<SH>().invoke_zoom_toggle();
    shell.borrow_mut().set_language("en");
}

fn home_has_no_figma_card() {
    assert!(!shows("Import from Figma"));
    for kept in ["Open…", "New"] {
        assert!(has(kept, AccessibleRole::Button), "{kept}");
    }
}

#[test]
fn removed_merged_and_renamed() {
    the_menu_bar_leaves_them_out_and_keeps_the_rest();
    the_three_resets_are_told_apart();

    open(None);
    home_has_no_figma_card();

    let dir = std::env::temp_dir().join(format!("pairdraw-clean-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join("design.pen");
    std::fs::write(&path, r#"{"version":"2.8","children":[]}"#).expect("write");
    open(Some(&path.to_string_lossy()));
    assert!(headless_app().is_some());
    frame((420.0, 120.0), (560.0, 260.0));
    frame((120.0, 120.0), (320.0, 260.0));

    the_command_list_leaves_them_out();
    the_shortcut_sheet_names_no_removed_key();
    the_removed_hold_no_key();
    both_keys_open_and_close_the_preview();
    the_zoom_menu_has_no_snap_row();
    the_panels_name_things_once();
    the_new_texts_follow_the_language();
    let _ = std::fs::remove_dir_all(&dir);
}
