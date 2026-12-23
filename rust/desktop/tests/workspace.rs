//! Tabs, Home, the recent files, Settings and the unsaved-changes prompt on Slint's testing
//! backend. One test, because the testing backend and the headless session belong to one thread.

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::shell::FilePicker;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{headless_app, headless_shell, headless_window};
use slint::ComponentHandle as _;
use slint::Model as _;
use slint::platform::{Key, WindowEvent};
use ui_theme::theme::AppTheme;

/// The open and save dialogs, answered from a queue.
struct Picker {
    open: Rc<RefCell<Vec<String>>>,
    save: Rc<RefCell<Vec<String>>>,
}

impl FilePicker for Picker {
    fn pick_open(&mut self) -> Option<String> {
        self.open.borrow_mut().pop()
    }

    fn pick_save(&mut self, _name: &str) -> Option<String> {
        self.save.borrow_mut().pop()
    }
}

fn press(text: &str, modifiers: &[Key]) {
    let window = headless_window().expect("window");
    for key in modifiers {
        window.window().dispatch_event(WindowEvent::KeyPressed {
            text: (*key).into(),
        });
    }
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.into() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: text.into() });
    for key in modifiers.iter().rev() {
        window.window().dispatch_event(WindowEvent::KeyReleased {
            text: (*key).into(),
        });
    }
}

/// `(name, active, dirty, home)` of every tab the bar shows.
fn tabs() -> Vec<(String, bool, bool, bool)> {
    let window = headless_window().expect("window");
    window
        .get_tabs()
        .iter()
        .map(|tab| (tab.name.to_string(), tab.active, tab.dirty, tab.home))
        .collect()
}

fn roles(label: &str) -> Vec<AccessibleRole> {
    let window = headless_window().expect("window");
    ElementHandle::find_by_accessible_label(&*window, label)
        .filter_map(|element| element.accessible_role())
        .collect()
}

#[test]
fn tabs_home_recent_files_settings_and_close_prompt() {
    let dir = std::env::temp_dir().join(format!("pairdraw-workspace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("Poster.pen");
    std::fs::write(
        &pen,
        r##"{"version":"2.8","children":[{"type":"rectangle","id":"r1","x":0,"y":0,"width":100,"height":80,"fill":"#ff0000"}]}"##,
    )
    .expect("write");
    let pen = pen.to_string_lossy().into_owned();
    let store = dir.join("local-storage.json");
    let _ = std::fs::remove_file(&store);

    // A first start: Home alone, nothing recent, the empty state.
    pairdraw_desktop::open_headless_session(
        None,
        1280.0,
        800.0,
        AppTheme::Dark,
        LocalStorage::file(store.clone()),
    )
    .expect("open");
    let shell = headless_shell().expect("shell");
    let open_queue = Rc::new(RefCell::new(Vec::new()));
    let save_queue = Rc::new(RefCell::new(Vec::new()));
    shell.borrow_mut().file_picker = Box::new(Picker {
        open: Rc::clone(&open_queue),
        save: Rc::clone(&save_queue),
    });
    let window = headless_window().expect("window");
    assert_eq!(tabs(), vec![("Home".to_owned(), true, false, true)]);
    assert!(window.get_show_home());
    assert!(!window.get_home_has_files());
    assert!(headless_app().is_none());
    // Editor commands wait for a document; the tab commands do not.
    assert!(!shell.borrow().can_run("view.zoom100"));
    assert!(shell.borrow().can_run("new"));
    assert!(!shell.borrow().can_run("close"));

    // ⌘T opens a New file tab (Home's layout); ⌘W closes it. Home's search holds the caret and
    // keeps both keys, so they come from the menu bar, which this backend does not have.
    assert!(shell.borrow_mut().dispatch("new-tab"));
    assert_eq!(tabs().len(), 2);
    assert!(window.get_tabs().row_data(1).expect("tab").new_file);
    assert!(window.get_show_home());
    // The tabs slide unless Settings or the system asks for less motion.
    let slides = || {
        shell.borrow_mut().refresh_workspace();
        window.global::<pairdraw_desktop::TabsUi>().get_animated()
    };
    let motion = |value: &str| {
        let shell = shell.borrow();
        let mut workspace = shell.workspace.borrow_mut();
        workspace.set_preference(&["appearance", "animations"], serde_json::json!(value));
    };
    shell.borrow().set_less_motion(false);
    assert!(slides());
    motion("off");
    assert!(!slides());
    motion("system");
    shell.borrow().set_less_motion(true);
    assert!(!slides());
    assert!(shell.borrow_mut().dispatch("close"));
    assert_eq!(tabs(), vec![("Home".to_owned(), true, false, true)]);

    // Open… picks a file: it opens in a tab in front and goes first in the recent files.
    open_queue.borrow_mut().push(pen.clone());
    press("o", &[Key::Control]);
    assert_eq!(
        tabs(),
        vec![
            ("Home".to_owned(), false, false, true),
            ("Poster".to_owned(), true, false, false),
        ]
    );
    assert!(!window.get_show_home());
    assert!(shell.borrow().can_run("view.zoom100"));
    let poster = headless_app().expect("poster");

    // ⌘N: a new design in its own tab, with its own editor; switching swaps the canvas.
    press("n", &[Key::Control]);
    assert_eq!(tabs().len(), 3);
    assert_eq!(tabs()[2], ("Untitled".to_owned(), true, false, false));
    let design = headless_app().expect("design");
    assert!(!Rc::ptr_eq(&poster, &design));
    assert!(shell.borrow_mut().dispatch("previous-tab"));
    assert!(Rc::ptr_eq(&headless_app().expect("front"), &poster));
    assert!(shell.borrow_mut().dispatch("next-tab"));
    assert!(Rc::ptr_eq(&headless_app().expect("front"), &design));

    // An edit marks the tab unsaved; closing asks, Cancel keeps it.
    design
        .borrow_mut()
        .add_rectangle(10.0, 10.0, 50.0, 40.0)
        .expect("edit");
    shell.borrow_mut().refresh_workspace();
    assert!(tabs()[2].2, "the edited design shows its dirty dot");
    press("w", &[Key::Control]);
    assert!(shell.borrow().unsaved_prompt_open());
    assert!(window.get_unsaved_open());
    assert_eq!(
        window.get_unsaved_heading().as_str(),
        "Save changes to “Untitled”?"
    );
    for label in ["Don’t Save", "Cancel", "Save"] {
        assert!(
            roles(label).contains(&AccessibleRole::Button),
            "{label} is a button"
        );
    }
    shell.borrow_mut().unsaved_answer(2);
    assert!(!window.get_unsaved_open());
    assert_eq!(tabs().len(), 3);

    // Save with a cancelled dialog keeps the tab; Save to a path writes it and closes the tab.
    press("w", &[Key::Control]);
    shell.borrow_mut().unsaved_answer(0);
    assert_eq!(tabs().len(), 3, "a cancelled save dialog keeps the tab");
    let saved = dir.join("Design.fig").to_string_lossy().into_owned();
    save_queue.borrow_mut().push(saved.clone());
    press("w", &[Key::Control]);
    shell.borrow_mut().unsaved_answer(0);
    assert_eq!(tabs().len(), 2);
    assert!(std::fs::metadata(&saved).expect("saved file").len() > 0);

    // A new edit, then Don't Save, closes without writing.
    press("n", &[Key::Control]);
    headless_app()
        .expect("design")
        .borrow_mut()
        .add_rectangle(0.0, 0.0, 10.0, 10.0)
        .expect("edit");
    press("w", &[Key::Control]);
    assert!(shell.borrow().unsaved_prompt_open());
    shell.borrow_mut().unsaved_answer(1);
    assert_eq!(tabs().len(), 2);

    // The poster closes at once (no changes); Home comes back to the front with the recent list.
    press("w", &[Key::Control]);
    assert_eq!(tabs(), vec![("Home".to_owned(), true, false, true)]);
    assert!(window.get_home_has_files());
    assert_eq!(window.get_home_entries().row_count(), 2);
    assert_eq!(
        window
            .get_home_entries()
            .row_data(0)
            .expect("first")
            .name
            .as_str(),
        "Design.fig"
    );

    // Sort by name, search, then forget an entry.
    shell.borrow_mut().home_sort_chosen(1);
    let names: Vec<String> = window
        .get_home_entries()
        .iter()
        .map(|entry| entry.name.to_string())
        .collect();
    assert_eq!(names, vec!["Design.fig", "Poster.pen"]);
    shell.borrow_mut().home_query_edited("post");
    assert_eq!(window.get_home_entries().row_count(), 1);
    shell.borrow_mut().home_query_edited("zzz");
    assert_eq!(window.get_home_no_match().as_str(), "No files match “zzz”.");
    shell.borrow_mut().home_query_edited("");
    shell.borrow_mut().home_view_chosen(false);
    assert!(!window.get_home_grid());
    let poster_id = shell
        .borrow()
        .home_entry_ids()
        .into_iter()
        .find(|id| id.ends_with("Poster.pen"))
        .expect("poster entry");
    shell.borrow_mut().recent_action(&poster_id, 0);
    assert_eq!(window.get_home_entries().row_count(), 1);

    // A recent file that is gone leaves the list and Home says why.
    std::fs::remove_file(&saved).expect("remove");
    let design_id = shell.borrow().home_entry_ids()[0].clone();
    shell.borrow_mut().open_recent(&design_id);
    assert!(!window.get_home_open_error().is_empty());
    assert!(!window.get_home_has_files());

    // Settings: ⌘, opens it; a switch and the theme write the stored preferences at once.
    press(",", &[Key::Control]);
    assert!(shell.borrow().settings_is_open());
    assert!(window.get_settings_open());
    let rows = shell.borrow().settings_rows();
    assert!(rows.iter().any(|(id, ..)| id == "recovery.enabled"));
    shell
        .borrow_mut()
        .settings_switch_toggled("recovery.enabled");
    shell.borrow_mut().settings_option_chosen("theme", 1);
    assert_eq!(shell.borrow().theme_setting, AppTheme::Light);
    shell
        .borrow_mut()
        .settings_option_chosen("appearance.accent", 1);
    shell
        .borrow_mut()
        .settings_option_chosen("files.recentLimit", 1);
    shell.borrow_mut().settings_section_chosen("editor");
    shell
        .borrow_mut()
        .settings_switch_toggled("editing.snapping.halfPixel");
    assert!(roles("Settings").contains(&AccessibleRole::Groupbox));
    assert!(roles("Snap to half pixels").contains(&AccessibleRole::Switch));
    // Fonts and Diagnostics are enabled in lane SH.
    shell.borrow_mut().settings_section_chosen("fonts");
    assert_eq!(window.get_settings_section().as_str(), "fonts");
    shell.borrow_mut().settings_section_chosen("diagnostics");
    assert_eq!(window.get_settings_section().as_str(), "diagnostics");
    shell.borrow_mut().close_settings();
    assert!(!window.get_settings_open());

    // The language applies live: the labels follow.
    shell.borrow_mut().set_language("id");
    assert_ne!(window.get_home_title().as_str(), "Recent files");
    shell.borrow_mut().set_language("en");
    assert_eq!(window.get_home_title().as_str(), "Recent files");

    // Everything above was stored: a second start reads it back.
    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&store).expect("store")).expect("json");
    let preferences: serde_json::Value = serde_json::from_str(
        stored["pairdraw:preferences:v1"]
            .as_str()
            .expect("preferences"),
    )
    .expect("preferences json");
    assert_eq!(preferences["recovery"]["enabled"], false);
    assert_eq!(preferences["editing"]["snapping"]["halfPixel"], true);
    assert_eq!(preferences["appearance"]["accent"]["preset"], "blue");
    assert_eq!(preferences["files"]["recentLimit"], 25);
    assert_eq!(stored["pairdraw:theme"], "light");
    assert_eq!(stored["pairdraw:home-files-sort"], "name");
    assert_eq!(stored["pairdraw:home-files-view"], "list");

    // Roles and labels of the tab bar and Home (ADR-061).
    assert!(roles("Home").contains(&AccessibleRole::Tab));
    assert!(roles("New file").contains(&AccessibleRole::Button));
    assert!(roles("Open…").contains(&AccessibleRole::Button));
    assert!(roles("Design").contains(&AccessibleRole::Button));
    assert!(roles("Import from Figma").contains(&AccessibleRole::Button));
    assert!(roles("Search files…").contains(&AccessibleRole::TextInput));

    let _ = std::fs::remove_dir_all(&dir);
}

/// `createEditor` gives the theme's page background to a new document only (create.ts:234-240);
/// an opened file that stores none stays light (`replaceGraph`).
#[test]
fn only_a_new_document_takes_the_theme_background() {
    use core_editor::e3::{InterfaceTheme, PAGE_DEFAULT_BACKGROUNDS};

    let dir = std::env::temp_dir().join(format!("pairdraw-page-colour-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("plain.pen");
    std::fs::write(&path, r#"{"version":"2.8","children":[]}"#).expect("write");

    let dark = Some(InterfaceTheme::Dark);
    let opened = pairdraw_desktop::App::open(&path.to_string_lossy(), 800.0, 600.0, dark);
    let new = pairdraw_desktop::App::blank(800.0, 600.0, dark);
    assert_eq!(
        opened.expect("open").page_color().r,
        PAGE_DEFAULT_BACKGROUNDS.light.r
    );
    assert_eq!(
        new.expect("new").page_color().r,
        PAGE_DEFAULT_BACKGROUNDS.dark.r
    );
    let _ = std::fs::remove_dir_all(&dir);
}
