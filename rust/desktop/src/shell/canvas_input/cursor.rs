//! The cursor over the canvas (`toolCursor` and the cursors of `shared/input/geometry.ts`). The
//! gesture names a cursor as CSS; a drawn one is shown from the SVG inside it.

use std::cell::RefCell;
use std::collections::HashMap;

/// The start of a drawn CSS cursor: `url("data:image/svg+xml,...") x y, fallback`.
const DRAWN: &str = "url(\"data:image/svg+xml,";
/// The view box of `cursors/rotate.svg` as `encodeURIComponent` writes it, which no other cursor
/// has.
const ROTATE_VIEW_BOX: &str = "680%201800%20640%20620";

/// A cursor of the window: one the system draws, by the number `canvas-cursor` gives it, and the
/// picture shown instead when the cursor is a drawn one.
#[derive(Clone)]
pub struct Cursor {
    pub named: i32,
    pub drawn: Option<Drawn>,
}

#[derive(Clone)]
pub struct Drawn {
    pub image: slint::Image,
    pub hot_x: i32,
    pub hot_y: i32,
}

/// Whether a cursor is the one over a rotation corner.
pub(super) fn rotates(cursor: &str) -> bool {
    cursor.contains(ROTATE_VIEW_BOX)
}

thread_local! {
    /// The drawn cursors shown so far, by their CSS or the name of their tool. A cursor turns in
    /// whole degrees, so there are a few hundred at most.
    static DRAWN_CURSORS: RefCell<HashMap<String, Option<Drawn>>> = RefCell::new(HashMap::new());
}

fn remembered(key: &str, draw: impl FnOnce() -> Option<Drawn>) -> Option<Drawn> {
    DRAWN_CURSORS
        .with_borrow_mut(|cursors| cursors.entry(key.to_owned()).or_insert_with(draw).clone())
}

fn draw(svg: &[u8], hot_x: i32, hot_y: i32) -> Option<Drawn> {
    slint::Image::load_from_svg_data(svg)
        .ok()
        .map(|image| Drawn {
            image,
            hot_x,
            hot_y,
        })
}

/// The picture and hot spot of a drawn CSS cursor.
fn from_css(css: &str) -> Option<Drawn> {
    let (svg, rest) = css.strip_prefix(DRAWN)?.split_once("\")")?;
    let mut spot = rest.split(',').next()?.split_whitespace();
    let hot_x = spot.next()?.parse().ok()?;
    let hot_y = spot.next()?.parse().ok()?;
    draw(&uri_decoded(svg), hot_x, hot_y)
}

/// The bytes `encodeURIComponent` escaped.
fn uri_decoded(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let escaped = (byte == b'%')
            .then(|| after.get(..2))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(value) => {
                out.push(value);
                rest = &after[2..];
            }
            None => {
                out.push(byte);
                rest = after;
            }
        }
    }
    out
}

/// The cursor the gesture asks for.
pub fn of_gesture(css: &str) -> Cursor {
    let named = match css {
        "crosshair" => 1,
        "text" => 2,
        "grab" => 3,
        "grabbing" => 4,
        "ew-resize" | "col-resize" => 7,
        "ns-resize" | "row-resize" => 8,
        "pointer" => 9,
        "move" => 10,
        _ => 0,
    };
    let drawn = css
        .starts_with(DRAWN)
        .then(|| remembered(css, || from_css(css)))
        .flatten();
    Cursor { named, drawn }
}

/// The cursor of a tool (`TOOL_CURSORS`), by the number `canvas::tool_cursor`
/// gives it.
pub fn of_tool(tool: &str, named: i32) -> Cursor {
    let picture: Option<(&[u8], i32, i32)> = match (named, tool) {
        (4, _) => Some((
            include_bytes!("../../../../../packages/vue/src/shared/assets/cursors/hand-grab.svg"),
            16,
            16,
        )),
        (3, _) => Some((
            include_bytes!("../../../../../packages/vue/src/shared/assets/cursors/hand.svg"),
            16,
            16,
        )),
        (_, "PEN") => Some((
            include_bytes!("../../../../../packages/vue/src/shared/assets/cursors/pen.svg"),
            4,
            4,
        )),
        (_, "PENCIL") => Some((
            include_bytes!("../../../../../packages/vue/src/shared/assets/cursors/pencil.svg"),
            4,
            20,
        )),
        (_, "COMMENT") => Some((
            include_bytes!("../../../../../packages/vue/src/shared/assets/cursors/comment.svg"),
            5,
            24,
        )),
        (_, "EYEDROPPER") => Some((
            include_bytes!("../../../../../packages/vue/src/shared/assets/cursors/eyedropper.svg"),
            4,
            20,
        )),
        // The system's magnifier has no name in the toolkit.
        (5, _) => Some((ZOOM_IN, 10, 10)),
        (6, _) => Some((ZOOM_OUT, 10, 10)),
        _ => None,
    };
    let drawn = picture.and_then(|(svg, hot_x, hot_y)| {
        remembered(&format!("{tool} {named}"), || draw(svg, hot_x, hot_y))
    });
    Cursor { named, drawn }
}

const ZOOM_IN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke-linecap="round"><path d="M15.5 15.5 20 20" stroke="#fff" stroke-width="5"/><circle cx="10" cy="10" r="6.5" fill="#fff" stroke="#fff" stroke-width="3.5"/><path d="M15 15 20 20M10 7v6M7 10h6" stroke="#000" stroke-width="1.75"/><circle cx="10" cy="10" r="6.5" stroke="#000" stroke-width="1.5"/></svg>"##;
const ZOOM_OUT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke-linecap="round"><path d="M15.5 15.5 20 20" stroke="#fff" stroke-width="5"/><circle cx="10" cy="10" r="6.5" fill="#fff" stroke="#fff" stroke-width="3.5"/><path d="M15 15 20 20M7 10h6" stroke="#000" stroke-width="1.75"/><circle cx="10" cy="10" r="6.5" stroke="#000" stroke-width="1.5"/></svg>"##;

impl crate::App {
    /// The named cursor of the active tool, the closed hand while the view is dragged.
    pub fn canvas_tool_cursor(&self, alt: bool) -> i32 {
        let panning = matches!(
            self.input.drag,
            Some(core_editor::canvas_input::Drag::Pan(_))
        );
        crate::shell::canvas::tool_cursor(self.editor.view.active_tool, panning, alt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use canvas_input::handles::{build_resize_cursor, build_rotation_cursor, move_cursor};

    #[test]
    fn drawn_cursors_keep_their_hot_spot() {
        for css in [
            build_resize_cursor(45.0),
            build_rotation_cursor(90.0),
            move_cursor(),
        ] {
            let drawn = from_css(&css).expect("a picture");
            assert_eq!((drawn.hot_x, drawn.hot_y), (12, 12));
            assert_eq!(
                drawn.image.size(),
                slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(24, 24).size()
            );
        }
    }

    #[test]
    fn only_the_rotation_cursor_rotates() {
        assert!(rotates(&build_rotation_cursor(0.0)));
        assert!(rotates(&build_rotation_cursor(135.0)));
        assert!(!rotates(&build_resize_cursor(0.0)));
        assert!(!rotates(&move_cursor()));
    }

    #[test]
    fn every_tool_with_its_own_cursor_has_a_picture() {
        for (tool, named) in [
            ("PEN", 1),
            ("PENCIL", 1),
            ("HAND", 3),
            ("HAND", 4),
            ("COMMENT", 0),
            ("EYEDROPPER", 0),
            ("ZOOM", 5),
            ("ZOOM", 6),
        ] {
            assert!(of_tool(tool, named).drawn.is_some(), "{tool} {named}");
        }
        assert!(of_tool("SELECT", 0).drawn.is_none());
    }
}
