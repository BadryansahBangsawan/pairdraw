//! Pass 2: new documents seed the pixel-grid and layout-grids toggles from the saved
//! preferences (`src/app/editor/session/types.ts:18-19`).

use pairdraw_desktop::{
    SH, headless_app, headless_shell, headless_window, open_headless_session, storage::LocalStorage,
};
use slint::ComponentHandle as _;
use ui_theme::theme::AppTheme;

#[test]
fn new_documents_inherit_saved_grid_visibility() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");
    {
        let app = headless_app().expect("app");
        assert!(app.borrow().show_pixel_grid);
        assert!(app.borrow().show_layout_grids);
    }

    // The zoom pill's pixel-grid toggle uses the same saved preference (`togglePixelGrid`).
    let window = headless_window().expect("window");
    window
        .global::<SH>()
        .invoke_zoom_action("toggle-pixel-grid".into());
    assert!(!headless_app().expect("app").borrow().show_pixel_grid);
    assert!(shell.borrow_mut().dispatch("view-layout-grids"));
    {
        let app = headless_app().expect("app");
        assert!(!app.borrow().show_pixel_grid);
        assert!(!app.borrow().show_layout_grids);
    }

    // A new design document.
    shell.borrow_mut().dispatch("new");
    {
        let app = headless_app().expect("app");
        assert!(!app.borrow().show_pixel_grid);
        assert!(!app.borrow().show_layout_grids);
    }

    // A New file tab behind the picker also gets the saved view.
    shell.borrow_mut().dispatch("new-tab");
    {
        let app = headless_app().expect("app");
        assert!(!app.borrow().show_pixel_grid);
        assert!(!app.borrow().show_layout_grids);
    }
}
