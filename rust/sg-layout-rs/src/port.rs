//! The Rust port of `packages/scene-graph/src/layout/`: the pure helpers of `aspect-ratio.ts`,
//! `guides.ts`, `keywords.ts` and `sizing.ts`.

#![forbid(unsafe_code)]

use crate::js;
use serde_json::{Value, json};

/// Figma's Auto count, as its archive stores it: as many sections as fit.
const AUTO_LAYOUT_GRID_COUNT: f64 = 2_147_483_647.0;

/// JavaScript's `String.prototype.trim` whitespace and line terminators.
fn js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `value?.trim().toLowerCase()`.
fn keyword(value: Option<&str>) -> Option<String> {
    value.map(|v| v.trim_matches(js_ws).to_lowercase())
}

fn position(name: &str) -> Option<String> {
    match name {
        "start" | "flex-start" => Some("MIN".into()),
        "center" => Some("CENTER".into()),
        "end" | "flex-end" => Some("MAX".into()),
        _ => None,
    }
}

/// Port of `lockedAspectRatioTarget` (`packages/scene-graph/src/layout/aspect-ratio.ts:8`).
pub fn locked_aspect_ratio_target(width: f64, height: f64) -> Result<Value, String> {
    Ok(json!({ "x": js::number(width), "y": js::number(height) }))
}

/// Port of `sizeKeepingAspectRatio` (`packages/scene-graph/src/layout/aspect-ratio.ts:43`).
pub fn size_keeping_aspect_ratio(ratio: f64, axis: String, value: f64) -> Result<Value, String> {
    let (width, height) = if axis == "width" {
        (value, value / ratio)
    } else {
        (value * ratio, value)
    };
    Ok(json!({ "width": js::number(width), "height": js::number(height) }))
}

/// `count === null || count === Infinity || (count ?? 0) >= AUTO_LAYOUT_GRID_COUNT`.
fn is_auto(count: &Value) -> bool {
    if count.is_null() {
        return true;
    }
    if js::is_undefined(count) {
        return false;
    }
    match count {
        Value::Bool(b) => f64::from(u8::from(*b)) >= AUTO_LAYOUT_GRID_COUNT,
        _ => {
            js::as_number(count).is_some_and(|n| n == f64::INFINITY || n >= AUTO_LAYOUT_GRID_COUNT)
        }
    }
}

/// Port of `isAutoGridCount` (`packages/scene-graph/src/layout/guides.ts:14`).
pub fn is_auto_grid_count(count: Value) -> Result<bool, String> {
    Ok(is_auto(&count))
}

/// Port of `layoutGridCount` (`packages/scene-graph/src/layout/guides.ts:22`).
pub fn layout_grid_count(grid: Value) -> Result<Value, String> {
    if grid.is_null() || js::is_undefined(&grid) {
        let what = if grid.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading 'count')"
        ));
    }
    let field = |name: &str| match &grid {
        Value::Object(o) => o.get(name).cloned().unwrap_or_else(js::undefined),
        _ => js::undefined(),
    };
    let count = field("count");
    let count = if js::is_undefined(&count) {
        field("numSections")
    } else {
        count
    };
    if is_auto(&count) {
        return Ok(js::number(AUTO_LAYOUT_GRID_COUNT));
    }
    Ok(if js::is_undefined(&count) {
        js::number(1.0)
    } else {
        count
    })
}

/// Port of `parseAutoLayoutDirection` (`packages/scene-graph/src/layout/keywords.ts:32`).
pub fn parse_auto_layout_direction(value: Option<String>) -> Result<Option<String>, String> {
    Ok(match keyword(value.as_deref()).as_deref() {
        Some("row" | "horizontal") => Some("HORIZONTAL".into()),
        Some("column" | "col" | "vertical") => Some("VERTICAL".into()),
        _ => None,
    })
}

/// Port of `parsePrimaryAxisAlign` (`packages/scene-graph/src/layout/keywords.ts:43`).
pub fn parse_primary_axis_align(value: Option<String>) -> Result<Option<String>, String> {
    Ok(match keyword(value.as_deref()).as_deref() {
        None => None,
        Some("space-between" | "between") => Some("SPACE_BETWEEN".into()),
        Some("space-around" | "around") => Some("SPACE_AROUND".into()),
        Some(name) => position(name),
    })
}

/// Port of `parseCounterAxisAlign` (`packages/scene-graph/src/layout/keywords.ts:52`).
pub fn parse_counter_axis_align(value: Option<String>) -> Result<Option<String>, String> {
    Ok(match keyword(value.as_deref()).as_deref() {
        None => None,
        Some("stretch") => Some("STRETCH".into()),
        Some("baseline") => Some("BASELINE".into()),
        Some(name) => position(name),
    })
}

/// Port of `parseLayoutAlignSelf` (`packages/scene-graph/src/layout/keywords.ts:61`).
pub fn parse_layout_align_self(value: Option<String>) -> Result<Option<String>, String> {
    if keyword(value.as_deref()).as_deref() == Some("auto") {
        return Ok(Some("AUTO".into()));
    }
    parse_counter_axis_align(value)
}

/// Port of `textAutoResizeFor` (`packages/scene-graph/src/layout/sizing.ts:114`).
pub fn text_auto_resize_for(hugs_width: bool, hugs_height: bool) -> Result<String, String> {
    Ok(if hugs_width && hugs_height {
        "WIDTH_AND_HEIGHT"
    } else if hugs_height {
        "HEIGHT"
    } else {
        "NONE"
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_counts() {
        assert!(is_auto(&Value::Null));
        assert!(!is_auto(&js::undefined()));
        assert!(is_auto(&json!(2_147_483_648.0)));
        assert_eq!(layout_grid_count(json!({})), Ok(json!(1)));
    }

    #[test]
    fn keywords_trim_and_lowercase() {
        assert_eq!(
            parse_primary_axis_align(Some(" Between ".into())),
            Ok(Some("SPACE_BETWEEN".into()))
        );
        assert_eq!(
            parse_layout_align_self(Some("AUTO".into())),
            Ok(Some("AUTO".into()))
        );
    }
}
