//! `--shot` states of comments and the accent picker, over the scenes of the TS reference shots.

use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use pairdraw_desktop::{MainWindow, U4, shell};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, SharedString};

fn wait(ms: u64) {
    for _ in 0..ms / 10 {
        mock_elapsed_time(Duration::from_millis(10));
    }
}

struct Hand<'a>(&'a MainWindow);

impl Hand<'_> {
    fn to(&self, x: f32, y: f32) {
        self.0.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
        wait(10);
    }

    fn press(&self, x: f32, y: f32, button: PointerEventButton) {
        self.to(x, y);
        self.0.window().dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, y),
            button,
        });
        wait(10);
    }

    fn release(&self, x: f32, y: f32, button: PointerEventButton) {
        self.0
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: LogicalPosition::new(x, y),
                button,
            });
        wait(30);
    }

    fn click(&self, (x, y): (f32, f32), button: PointerEventButton) {
        self.press(x, y, button);
        self.release(x, y, button);
    }

    fn key(&self, text: impl Into<SharedString>) {
        let text = text.into();
        let window = self.0.window();
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
        wait(10);
    }

    fn type_text(&self, text: &str) {
        for ch in text.chars() {
            if ch == '\n' {
                let shift: SharedString = Key::Shift.into();
                self.0.window().dispatch_event(WindowEvent::KeyPressed {
                    text: shift.clone(),
                });
                self.key(Key::Return);
                self.0
                    .window()
                    .dispatch_event(WindowEvent::KeyReleased { text: shift });
            } else {
                self.key(ch);
            }
        }
    }

    /// The middle of the `at`-th control with this label.
    fn middle(&self, label: &str, at: usize) -> Result<(f32, f32), String> {
        ElementHandle::find_by_accessible_label(self.0, label)
            .filter(|found| found.size().width > 0.0)
            .nth(at)
            .map(|found| {
                let (place, size) = (found.absolute_position(), found.size());
                (place.x + size.width / 2.0, place.y + size.height / 2.0)
            })
            .ok_or_else(|| format!("no control labelled {label:?}"))
    }

    fn canvas(&self, x: f32, y: f32) -> (f32, f32) {
        (self.0.get_canvas_x() + x, self.0.get_canvas_y() + y)
    }

    fn comment(&self, x: f32, y: f32, text: &str) {
        self.click(self.canvas(x, y), PointerEventButton::Left);
        self.type_text(text);
        self.key(Key::Return);
        self.key(Key::Escape);
    }
}

pub fn show(
    shell: &std::rc::Rc<std::cell::RefCell<shell::Shell>>,
    name: &str,
) -> Result<(), String> {
    let window = pairdraw_desktop::headless_window().ok_or_else(|| "no window".to_owned())?;
    let hand = Hand(&window);
    let left = PointerEventButton::Left;
    if let Some(accent) = name.strip_prefix("accent") {
        shell.borrow_mut().open_settings();
        wait(50);
        if !accent.is_empty() {
            hand.click(hand.middle("Custom color", 0)?, left);
            wait(300);
        }
        if accent == "-custom" {
            let (x, y) = hand.middle("Color picker", 0)?;
            hand.click((x + 20.0, y - 80.0), left);
        }
        hand.to(900.0, 780.0);
        wait(600);
        return Ok(());
    }
    {
        let mut shell = shell.borrow_mut();
        shell.set_comment_author_for_shot("Lilac Crane");
        shell.choose_tool("COMMENT");
        shell.refresh_panels(true);
    }
    wait(50);
    if !matches!(name, "empty" | "composer" | "region" | "stroke") {
        hand.comment(420.0, 220.0, "Make the header **bolder**");
        hand.comment(560.0, 310.0, "Check the spacing here");
    }
    let rest = hand.canvas(700.0, 600.0);
    match name {
        "empty" | "panel" => {}
        "long" => {
            hand.comment(
                640.0,
                420.0,
                &format!("The {}end", "quite long text about spacing ".repeat(12)),
            );
        }
        "filters" => hand.click(hand.middle("Filter and sort", 0)?, left),
        "thread" => {
            let threads = window.global::<U4>().get_comment_threads();
            let first = slint::Model::row_data(&threads, 0).ok_or("no thread")?;
            window.global::<U4>().invoke_comment_select_thread(first.id);
            wait(30);
            hand.type_text("Agreed, will do.");
            hand.key(Key::Return);
        }
        "row-menu" | "row-hover" => {
            let row = hand.middle("Lilac Crane: Check the spacing here", 0)?;
            if name == "row-menu" {
                hand.click(row, PointerEventButton::Right);
            } else {
                hand.to(row.0, row.1);
                wait(300);
                return Ok(());
            }
        }
        "pin-hover" => {
            let (x, y) = hand.canvas(436.0, 204.0);
            hand.to(x, y);
            wait(400);
            return Ok(());
        }
        "pin-menu" => hand.click(hand.canvas(436.0, 204.0), PointerEventButton::Right),
        "delete" => {
            hand.click(hand.canvas(436.0, 204.0), PointerEventButton::Right);
            hand.click(hand.middle("Delete", 0)?, left);
        }
        "resolved" => {
            let threads = window.global::<U4>().get_comment_threads();
            for thread in slint::Model::iter(&threads).collect::<Vec<_>>() {
                window
                    .global::<U4>()
                    .invoke_comment_set_resolved(thread.id, true);
            }
        }
        "composer" => {
            hand.click(hand.canvas(520.0, 300.0), left);
            hand.type_text("First line\nSecond line");
        }
        "region" | "stroke" => {
            let start = hand.canvas(420.0, 220.0);
            hand.press(start.0, start.1, left);
            let mut from = start;
            for (x, y) in [
                (520.0, 205.0),
                (640.0, 230.0),
                (660.0, 320.0),
                (590.0, 380.0),
                (450.0, 370.0),
                (405.0, 300.0),
                (420.0, 225.0),
            ] {
                let to = hand.canvas(x, y);
                for step in 1_u8..=6 {
                    let part = f32::from(step) / 6.0;
                    hand.to(
                        from.0 + (to.0 - from.0) * part,
                        from.1 + (to.1 - from.1) * part,
                    );
                }
                from = to;
            }
            if name == "stroke" {
                return Ok(());
            }
            hand.release(from.0, from.1, left);
            hand.type_text("This whole block");
        }
        other => return Err(format!("unknown shot state u18b-{other}")),
    }
    hand.to(rest.0, rest.1);
    wait(600);
    Ok(())
}
