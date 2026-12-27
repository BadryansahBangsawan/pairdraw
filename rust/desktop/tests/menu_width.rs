//! A menu is as wide as its longest row.

use i_slint_backend_testing::ElementHandle;
use pairdraw_desktop::{
    MainWindow, headless_shell, headless_window, open_headless_session, storage::LocalStorage,
};
use ui_theme::theme::AppTheme;

#[test]
fn more_menu_grows_to_its_longest_row() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("open");
    let shell = headless_shell().expect("shell");
    assert!(shell.borrow_mut().dispatch("new"));
    let window: std::rc::Rc<MainWindow> = headless_window().expect("window");
    let wait = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    window.set_show_actions(true);
    wait();
    ElementHandle::find_by_accessible_label(&*window, "More")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
        })
        .expect("the More button")
        .invoke_accessible_default_action();
    wait();
    let row = ElementHandle::find_by_accessible_label(&*window, "Keyboard shortcuts")
        .find(|element| {
            element.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem)
        })
        .expect("the row");
    assert!(row.size().width > 180.0 - 16.0, "{} px", row.size().width);
}
