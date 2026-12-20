//! `src/app/editor/prototype/scroll.ts`: the pure part, splitting a wheel over scrolling content
//! between the frames along the pointer path and the canvas pan. The DOM event wiring stays in the
//! UI slice.

/// The rest of a wheel delta after the frames along `path` took what they could.
pub type ScrollBy<'a> = &'a mut dyn FnMut(&[String], f64, f64) -> (f64, f64);

/// Splits a wheel over content that scrolls, in screen pixels at `zoom`: the frames along `path`
/// take what they can, and the rest pans the canvas, as the canvas pans on the wheel in play. Not
/// scrolled when no frame took any of it, so the canvas handles the wheel itself.
///
/// `scroll_by(path, dx, dy)` returns the rest of a canvas-unit delta after scrolling the frames
/// (the app passes `PlayScenes::scrollBy`).
pub fn split_wheel(
    scroll_by: ScrollBy<'_>,
    path: &[String],
    dx: f64,
    dy: f64,
    zoom: f64,
) -> (bool, (f64, f64)) {
    let scaled_x = dx / zoom;
    let scaled_y = dy / zoom;
    let (rest_x, rest_y) = scroll_by(path, scaled_x, scaled_y);
    let scrolled = rest_x != scaled_x || rest_y != scaled_y;
    let pan_x = if rest_x == 0.0 { 0.0 } else { -rest_x * zoom };
    let pan_y = if rest_y == 0.0 { 0.0 } else { -rest_y * zoom };
    (scrolled, (pan_x, pan_y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_taken_and_leftover() {
        let mut scroll_by = |_path: &[String], dx: f64, _dy: f64| (dx - 20.0, 0.0);
        let path = vec!["f".to_owned()];
        let (scrolled, pan) = split_wheel(&mut scroll_by, &path, 100.0, 0.0, 2.0);
        assert!(scrolled);
        assert_eq!(pan, (-60.0, 0.0));
    }
}
