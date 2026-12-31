//! The app menu of a system without a bar for it: every item the bar has is in it and runs.

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use pairdraw_desktop::menu::{NATIVE_FEATURES, NativeKind, native_entries, platform_of};
use pairdraw_desktop::shell::context_menu::MenuEntry;
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{
    ContextMenuUi, Modifiers, PointerKind, headless_app, headless_shell, headless_window,
    open_headless_session,
};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, Model as _};
use ui_theme::theme::AppTheme;

fn layers() -> usize {
    let app = headless_app().expect("app");
    let app = app.borrow();
    app.document.graph().get_children(&app.page_id).len()
}

fn click(label: &str, role: AccessibleRole) {
    let window = headless_window().expect("window");
    let element = ElementHandle::find_by_accessible_label(&*window, label)
        .find(|element| element.accessible_role() == Some(role))
        .unwrap_or_else(|| {
            let all: Vec<_> = i_slint_backend_testing::ElementQuery::from_root(&*window)
                .match_descendants()
                .find_all()
                .iter()
                .filter(|e| e.accessible_role() == Some(role))
                .filter_map(ElementHandle::accessible_label)
                .collect();
            panic!("no {role:?} {label:?} in {all:?}")
        });
    let (at, size) = (element.absolute_position(), element.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    drop(window);
    let window = headless_window().expect("window");
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        window.window().dispatch_event(event);
    }
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(400));
}

#[test]
fn the_app_menu_has_every_item_of_the_bar() {
    open_headless_session(None, 1280.0, 900.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    {
        let mut shell = shell.borrow_mut();
        assert!(shell.dispatch("new"));
        shell.choose_tool("RECTANGLE");
        let held = Modifiers::default();
        shell.canvas_pointer(PointerKind::Down, 500.0, 300.0, 0, held);
        shell.canvas_pointer(PointerKind::Move, 600.0, 400.0, 0, held);
        shell.canvas_pointer(PointerKind::Up, 600.0, 400.0, 0, held);
    }
    assert_eq!(layers(), 1);
    // The app shows its buttons over the canvas; a window without a screen starts bare.
    headless_window().expect("window").set_show_actions(true);

    shell.borrow().refresh_menu();
    let menus = shell.borrow().app_menu_entries();
    let bar = native_entries(platform_of(std::env::consts::OS), &NATIVE_FEATURES);
    let count = |kinds: &[NativeKind]| bar.iter().filter(|e| kinds.contains(&e.kind)).count();
    assert_eq!(menus.len(), count(&[NativeKind::Group]));
    let items: Vec<&MenuEntry> = menus.iter().flat_map(|menu| &menu.sub).collect();
    assert_eq!(
        items.iter().filter(|item| !item.is_separator()).count(),
        count(&[NativeKind::Item, NativeKind::Checkbox])
    );
    // The keys the catalogue alone has are written here too, as in the bar.
    for id in [
        "view-layers-panel",
        "view-properties-panel",
        "keyboard-shortcuts",
    ] {
        let index = bar.iter().position(|entry| entry.id == id).expect(id);
        let at = bar[..index]
            .iter()
            .filter(|e| matches!(e.kind, NativeKind::Item | NativeKind::Checkbox))
            .count();
        let shown = items.iter().filter(|item| !item.is_separator()).nth(at);
        let shown = shown.expect(id);
        assert!(!shown.shortcut.is_empty(), "{id}: {}", shown.label);
    }
    for menu in &menus {
        assert!(!menu.sub[0].is_separator(), "{}", menu.label);
        assert!(
            !menu.sub[menu.sub.len() - 1].is_separator(),
            "{}",
            menu.label
        );
        for pair in menu.sub.windows(2) {
            assert!(!(pair[0].is_separator() && pair[1].is_separator()));
        }
    }

    // In the person's language, the last one too.
    shell.borrow_mut().set_language("id");
    let titles: Vec<String> = shell
        .borrow()
        .app_menu_entries()
        .into_iter()
        .map(|menu| menu.label)
        .collect();
    if !cfg!(target_os = "macos") {
        assert_eq!(titles.last().map(String::as_str), Some("Bantuan"));
    }
    shell.borrow_mut().set_language("en");

    if cfg!(target_os = "linux") {
        click("Menu", AccessibleRole::Button);
        let open = || {
            let window = headless_window().expect("window");
            window.global::<ContextMenuUi>().get_open()
        };
        assert!(open());
        // The icons belong to the canvas's own menu; the menus of the bar have none.
        let rows = headless_window()
            .expect("window")
            .global::<ContextMenuUi>()
            .get_rows();
        assert!(
            rows.iter()
                .all(|row| row.glyph.size().width == 0 && !row.room)
        );
        click("Edit", AccessibleRole::ListItem);
        click("Undo Ctrl+Z", AccessibleRole::ListItem);
        assert!(!open());
        assert_eq!(layers(), 0, "Undo ran");
    }
}
