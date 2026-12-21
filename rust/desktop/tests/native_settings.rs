//! Native acceptance: `tests/e2e/native/settings.spec.ts` — the platform Settings shortcut opens
//! Settings while an editable input holds focus, and native snapping checkmarks follow the
//! preferences (the second is missing in Rust).

use pairdraw_desktop::menu::{NATIVE_FEATURES, native_entries};
use pairdraw_desktop::storage::LocalStorage;
use pairdraw_desktop::{Modifiers, PointerKind};
use pairdraw_desktop::{headless_app, headless_shell, headless_window, open_headless_session};
use slint::ComponentHandle as _;
use slint::platform::{Key, WindowEvent};
use ui_commands::ShortcutPlatform;
use ui_theme::theme::AppTheme;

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

fn platform() -> ShortcutPlatform {
    if cfg!(target_os = "macos") {
        ShortcutPlatform::Mac
    } else if cfg!(windows) {
        ShortcutPlatform::Windows
    } else {
        ShortcutPlatform::Linux
    }
}

#[test]
fn settings_shortcut_opens_settings_while_the_text_input_is_editing() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");

    // Start editing a text layer: the canvas's text input is active and holds the edit text.
    shell.borrow_mut().choose_tool("TEXT");
    let none = Modifiers::default();
    shell
        .borrow_mut()
        .canvas_pointer(PointerKind::Down, 120.0, 120.0, 0, none);
    shell
        .borrow_mut()
        .canvas_pointer(PointerKind::Up, 120.0, 120.0, 0, none);
    let window = headless_window().expect("window");
    window.set_edit_text("Hi".into());
    shell.borrow_mut().text_edited("Hi", 2, 2);
    assert!(headless_app().expect("app").borrow().input.text.is_some());
    assert!(!shell.borrow().settings_is_open());

    // ⌘, / Ctrl+, opens Settings while that input is focused.
    press(",", &[Key::Control]);
    assert!(
        shell.borrow().settings_is_open(),
        "the platform Settings shortcut must open Settings while an input is focused"
    );
    assert!(window.get_settings_open());
}

#[test]
#[ignore = "missing: native menu snapping checkmarks follow Settings preferences (rust/desktop/src/shell.rs menu_state never fills snapping_geometry/objects/pixel_grid and settings_switch_toggled does not refresh the menu)"]
fn snapping_checkmarks_follow_preferences() {
    open_headless_session(None, 1280.0, 800.0, AppTheme::Dark, LocalStorage::memory())
        .expect("headless session");
    let shell = headless_shell().expect("shell");
    shell.borrow_mut().dispatch("new");
    let window = headless_window().expect("window");
    let entries = native_entries(platform(), &NATIVE_FEATURES);
    let index = entries
        .iter()
        .find(|entry| entry.id == "snap-objects")
        .expect("snap-objects is a native menu entry")
        .index;
    let model = window.global::<pairdraw_desktop::MenuModel>();
    assert!(pairdraw_desktop::shell::menu_checked_at(&model, index));
    shell
        .borrow_mut()
        .settings_switch_toggled("editing.snapping.objects");
    shell.borrow().refresh_menu();
    assert!(
        !pairdraw_desktop::shell::menu_checked_at(&model, index),
        "the menu checkmark must follow the snapping preference"
    );
}
