//! Open the Tour: a tab of its own with nothing to save, in the app's theme and on its first
//! chapter; the other documents stay as they are.

use pairdraw_desktop::{headless_app, headless_shell};

#[test]
fn the_tour_opens_in_its_own_tab_and_follows_the_theme() {
    let dir = std::env::temp_dir().join(format!("pairdraw-tour-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let pen = dir.join("doc.pen");
    std::fs::write(&pen, r#"{"version":"2.8","children":[]}"#).expect("write");
    pairdraw_desktop::open_headless(&pen.to_string_lossy(), 1280.0, 800.0).expect("open");
    let shell = headless_shell().expect("shell");
    let before = headless_app().expect("app");
    let tab = || {
        let shell = shell.borrow();
        let workspace = shell.workspace.borrow();
        let tab = workspace.registry.active_tab().expect("tab");
        (tab.name.clone(), tab.dirty, tab.path.clone())
    };

    assert!(shell.borrow_mut().dispatch("theme-dark"));
    assert!(shell.borrow_mut().can_run("open-tour"));
    assert!(shell.borrow_mut().dispatch("open-tour"));
    let tour = headless_app().expect("tour");
    assert!(!std::rc::Rc::ptr_eq(&before, &tour));
    assert_eq!(tab(), ("Demo".to_owned(), false, None));

    // The first chapter fills the view: it starts inside it, not at the page's far end.
    {
        let app = tour.borrow();
        assert!(app.viewport.zoom > 0.1, "{}", app.viewport.zoom);
    }

    // The page takes the theme's colour, which is not an edit.
    let dark = tour.borrow().page_color();
    assert!(dark.r < 0.5, "{dark:?}");
    assert!(shell.borrow_mut().dispatch("theme-light"));
    let light = tour.borrow().page_color();
    assert!(light.r > 0.5, "{light:?}");
    assert!(!tour.borrow().has_unsaved_changes());
    assert!(!tour.borrow().editor.undo.can_undo());

    // A second tour is another tab (Home is the first); the first document kept its own colour.
    let own = before.borrow().page_color();
    assert!(shell.borrow_mut().dispatch("open-tour"));
    assert_eq!(shell.borrow().workspace.borrow().registry.tabs().len(), 4);
    assert!(shell.borrow_mut().dispatch("theme-dark"));
    assert_eq!(before.borrow().page_color(), own);
    let _ = std::fs::remove_dir_all(&dir);
}
