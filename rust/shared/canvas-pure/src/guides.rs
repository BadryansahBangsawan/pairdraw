//! Port of `packages/core/src/canvas/guides/{geometry,types}.ts`.

use serde_json::{Value, json};

use crate::js_helpers::{js_max, js_min, prop_f64};

/// A guide line in screen coordinates (`GuideScreenSegment`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuideScreenSegment {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

/// `distanceToGuideSegment` (`guides/geometry.ts:55`).
pub fn distance_to_guide_segment(x: f64, y: f64, segment: GuideScreenSegment) -> f64 {
    let dx = segment.x2 - segment.x1;
    let dy = segment.y2 - segment.y1;
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared == 0.0 {
        0.0
    } else {
        js_max(
            0.0,
            js_min(
                1.0,
                ((x - segment.x1) * dx + (y - segment.y1) * dy) / length_squared,
            ),
        )
    };
    ferrigura_jsmath::node::hypot(x - (segment.x1 + t * dx), y - (segment.y1 + t * dy))
}

/// Bridge wrapper for `distanceToGuideSegment` taking a JSON segment value.
pub fn distance_to_guide_segment_value(x: f64, y: f64, segment: &Value) -> Result<f64, String> {
    let x2 = prop_f64(segment, "x2")?;
    let x1 = prop_f64(segment, "x1")?;
    let y2 = prop_f64(segment, "y2")?;
    let y1 = prop_f64(segment, "y1")?;
    Ok(distance_to_guide_segment(
        x,
        y,
        GuideScreenSegment { x1, y1, x2, y2 },
    ))
}

/// `createGuideOverlayState` (`guides/types.ts:31`).
pub fn create_guide_overlay_state() -> Value {
    json!({
        "preview": null,
        "hovered": null,
        "selected": null,
        "redline": null,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distances() {
        let seg = GuideScreenSegment {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 0.0,
        };
        assert_eq!(distance_to_guide_segment(5.0, 5.0, seg), 5.0);
        assert_eq!(distance_to_guide_segment(15.0, 0.0, seg), 5.0);
        assert_eq!(distance_to_guide_segment(-3.0, 4.0, seg), 5.0);
        let point = GuideScreenSegment {
            x1: 0.0,
            y1: 0.0,
            x2: 0.0,
            y2: 0.0,
        };
        assert_eq!(distance_to_guide_segment(3.0, 4.0, point), 5.0);
    }
}
