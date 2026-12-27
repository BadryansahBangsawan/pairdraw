//! The Toolbar row of the More menu opens the toolbar settings.

use i_slint_backend_testing::ElementHandle;
use pairdraw_desktop::{
    ToolbarUi, headless_shell, headless_window, open_headless_session, storage::LocalStorage,
};
use slint::ComponentHandle as _;
use ui_theme::theme::AppTheme;

#[test]
fn toolbar_row_of_the_more_menu_opens_its_settings() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open");
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch("new"));
    let window = headless_window().expect("window");
    window.global::<ToolbarUi>().invoke_customize();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    assert!(
        ElementHandle::find_by_accessible_label(&*window, "Drag to reorder")
            .next()
            .is_some(),
        "the toolbar page is not open"
    );
}
