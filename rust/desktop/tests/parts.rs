//! The shared parts of `ui/parts` by keyboard: what Tab, the arrows, Enter, Space and Escape do.

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};

slint::slint! {
    #[edition = "1.19"]
    import { Button, Segments, Switch, Slider, Menu, Dialog, TextField } from "../ui/parts/all.slint";
    import { Theme, Agents } from "../ui/theme.slint";
    export { Theme, Agents }

    export component Controls inherits Window {
        width: 400px;
        height: 300px;
        out property <int> pressed;
        out property <int> segment;
        out property <bool> on;
        out property <float> value;
        out property <int> settled;
        VerticalLayout {
            alignment: start;
            Button { text: "Export"; clicked => { root.pressed += 1; } }
            Button { text: "Off"; enabled: false; clicked => { root.pressed += 100; } }
            Segments { items: [{ text: "A" }, { text: "B" }]; selected: root.segment; chosen(at) => { root.segment = at; } }
            Switch { checked: root.on; toggled(on) => { root.on = on; } }
            Slider {
                value: root.value;
                changing(value) => { root.value = value; }
                settled(value) => { root.value = value; root.settled += 1; }
            }
        }
    }

    export component Menus inherits Window {
        width: 400px;
        height: 300px;
        out property <int> chosen: -1;
        out property <int> opened: -1;
        out property <int> closed;
        Menu {
            items: [{ text: "Copy" }, { separator: true }, { text: "Group", disabled: true }, { text: "Order", submenu: true }, { text: "Delete" }];
            chosen(at) => { root.chosen = at; }
            open-submenu(at, x, y) => { root.opened = at; }
            dismiss => { root.closed += 1; }
        }
    }

    export component Dialogs inherits Window {
        width: 400px;
        height: 300px;
        in property <bool> running;
        out property <int> dismissed;
        out property <int> confirmed;
        out property <string> typed;
        Dialog {
            width: 100%;
            height: 100%;
            can-dismiss: !root.running;
            dismiss => { root.dismissed += 1; }
            confirm => { root.confirmed += 1; }
            TextField { focus-on-open: true; edited(text) => { root.typed = text; } }
        }
    }
}

fn press(window: &slint::Window, key: impl Into<SharedString>) {
    let text = key.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

fn luminance(color: slint::Color) -> f64 {
    let line = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * line(color.red()) + 0.7152 * line(color.green()) + 0.0722 * line(color.blue())
}

/// Every agent's text on its own tint and on its own colour has 4.5:1, light and dark.
fn agents_can_be_read(window: &Controls) {
    let agents = window.global::<Agents>();
    for dark in [false, true] {
        window.global::<Theme>().set_dark(dark);
        for id in ["claude", "codex", "gemini", "cursor", "omp", "my-script"] {
            let second = window.global::<Theme>().get_ink_2();
            for (front, back) in [
                (agents.invoke_text(id.into()), agents.invoke_soft(id.into())),
                (second, agents.invoke_soft(id.into())),
                (
                    agents.invoke_on_colour(id.into()),
                    agents.invoke_colour(id.into()),
                ),
            ] {
                let (a, b) = (luminance(front), luminance(back));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{id}, dark {dark}: {ratio:.2}");
            }
        }
    }
}

/// One test, for the testing backend belongs to the thread that installs it.
#[test]
fn the_shared_parts_work_by_keyboard() {
    i_slint_backend_testing::init_no_event_loop();

    let controls = Controls::new().expect("controls");
    controls.show().expect("show");
    agents_can_be_read(&controls);
    let window = controls.window();
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    press(window, Key::Tab);
    press(window, " ");
    press(window, Key::Return);
    assert_eq!(controls.get_pressed(), 2, "Space and Enter press a button");
    press(window, Key::Tab);
    press(window, Key::RightArrow);
    assert_eq!(
        controls.get_segment(),
        1,
        "Tab leaves out a button that is off"
    );
    press(window, Key::RightArrow);
    assert_eq!(controls.get_segment(), 1, "the choice stops at the end");
    press(window, Key::Tab);
    press(window, " ");
    assert!(controls.get_on(), "Space turns a switch on");
    press(window, Key::Tab);
    press(window, Key::RightArrow);
    assert_eq!(
        controls.get_value(),
        1.0,
        "an arrow moves a slider by a step"
    );
    press(window, Key::End);
    assert_eq!(controls.get_value(), 100.0);
    assert_eq!(controls.get_settled(), 0, "a run of keys goes on");
    press(window, Key::Return);
    press(window, Key::Return);
    assert_eq!(controls.get_settled(), 1, "Enter settles a run once");
    controls.hide().expect("hide");

    let menus = Menus::new().expect("menus");
    menus.show().expect("show");
    let window = menus.window();
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    press(window, Key::DownArrow);
    press(window, Key::DownArrow);
    press(window, Key::RightArrow);
    assert_eq!(
        menus.get_opened(),
        3,
        "the arrows pass a line and a row that is off"
    );
    press(window, Key::UpArrow);
    press(window, Key::UpArrow);
    press(window, Key::Return);
    assert_eq!(menus.get_chosen(), 4, "the arrows go round");
    press(window, Key::Escape);
    assert_eq!(menus.get_closed(), 1);
    menus.hide().expect("hide");

    let dialogs = Dialogs::new().expect("dialogs");
    dialogs.show().expect("show");
    let window = dialogs.window();
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    press(window, "a");
    assert_eq!(dialogs.get_typed(), "a", "the field has the caret");
    press(window, Key::Escape);
    assert_eq!(dialogs.get_dismissed(), 1);
    dialogs.set_running(true);
    press(window, Key::Escape);
    assert_eq!(dialogs.get_dismissed(), 1, "not while its work runs");
}
