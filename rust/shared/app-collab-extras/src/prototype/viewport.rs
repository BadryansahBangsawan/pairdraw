//! `src/app/editor/prototype/viewport.ts`: fitting a frame to the play stage and panning a
//! scrolling screen to reveal a layer.

/// A rectangle, as `Rect` (`packages/scene-graph/src/primitives`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A viewport state, as `state`'s pan and zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
}

/// A size, as `useElementSize`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub width: f64,
    pub height: f64,
}

/// An overflow direction as the graph stores it (`OverflowDirection`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overflow {
    None,
    Horizontal,
    Vertical,
    Both,
}

impl Overflow {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "NONE" => Self::None,
            "HORIZONTAL" => Self::Horizontal,
            "VERTICAL" => Self::Vertical,
            "BOTH" => Self::Both,
            _ => return None,
        })
    }

    fn vertical(self) -> bool {
        matches!(self, Self::Vertical | Self::Both)
    }

    fn horizontal(self) -> bool {
        matches!(self, Self::Horizontal | Self::Both)
    }
}

/// The part of a frame play fits to the stage. A top-level frame that scrolls vertically and is
/// taller than the stage fits its full width from the top, and one that scrolls sideways and is
/// wider fits its full height from the left, so the canvas pans through the rest as Figma
/// scrolls a frame longer than its device; any other frame fits whole.
pub fn play_fit_area(frame: Rect, overflow: Overflow, stage: Stage) -> Rect {
    if stage.width <= 0.0 || stage.height <= 0.0 || frame.width <= 0.0 || frame.height <= 0.0 {
        return frame;
    }
    let stage_ratio = stage.height / stage.width;
    let vertical = overflow.vertical();
    let horizontal = overflow.horizontal();
    if vertical && frame.height / frame.width > stage_ratio {
        return Rect {
            height: frame.width * stage_ratio,
            ..frame
        };
    }
    if horizontal && frame.height / frame.width < stage_ratio {
        return Rect {
            width: frame.height / stage_ratio,
            ..frame
        };
    }
    frame
}

/// How far to pan a screen that scrolls by panning so a layer drawn at `reveal` meets the stage's
/// top left, along the axes the screen scrolls, without panning past either end of the screen.
pub fn reveal_pan(
    frame: Rect,
    reveal: (f64, f64),
    overflow: Overflow,
    view: View,
    stage: Stage,
) -> (f64, f64) {
    let View { pan_x, pan_y, zoom } = view;
    let along = |start: f64, length: f64, stage_length: f64, at: f64, pan: f64| -> f64 {
        let low = stage_length - (start + length) * zoom;
        let high = -start * zoom;
        let lowest = low.min(high);
        let highest = low.max(high);
        (-at * zoom).max(lowest).min(highest) - pan
    };
    let vertical = overflow.vertical();
    let horizontal = overflow.horizontal();
    (
        if horizontal {
            along(frame.x, frame.width, stage.width, reveal.0, pan_x)
        } else {
            0.0
        },
        if vertical {
            along(frame.y, frame.height, stage.height, reveal.1, pan_y)
        } else {
            0.0
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_a_tall_scrolling_frame_by_width() {
        let frame = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 400.0,
        };
        let stage = Stage {
            width: 200.0,
            height: 400.0,
        };
        let fitted = play_fit_area(frame, Overflow::Vertical, stage);
        assert_eq!(fitted.height, 200.0);
    }

    #[test]
    fn pans_to_reveal_within_bounds() {
        let frame = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 300.0,
        };
        let view = View {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        };
        let stage = Stage {
            width: 200.0,
            height: 200.0,
        };
        let (dx, dy) = reveal_pan(frame, (0.0, 50.0), Overflow::Vertical, view, stage);
        assert_eq!(dx, 0.0);
        assert_eq!(dy, -50.0);
    }
}
