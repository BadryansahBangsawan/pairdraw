//! The Rust port of `packages/pen/src/layout.ts`.
//!
//! `mapLayoutMode` runs as plain JavaScript on whatever node it gets, so the port reads its
//! `layout` and `type` the way JavaScript does on a structured argument with the bridge's markers.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// JavaScript's white space and line terminators, which `String.prototype.trim` removes.
fn is_js_space(c: char) -> bool {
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

/// `pen[key]`, or `None` for `undefined`. Reading a property of `undefined` or `null` throws.
fn property<'a>(pen: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if pen.is_null() || js::is_undefined(pen) {
        let what = if pen.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading '{key}')"
        ));
    }
    Ok(match pen {
        Value::Object(o) if js::as_number(pen).is_none() => {
            o.get(key).filter(|v| !js::is_undefined(v))
        }
        _ => None,
    })
}

/// `parseAutoLayoutDirection` (`packages/scene-graph/src/layout/keywords.ts`).
fn direction(value: Option<&Value>) -> Result<Option<&'static str>, String> {
    let name = match value {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) => s.trim_matches(is_js_space).to_lowercase(),
        Some(_) => return Err("TypeError: value?.trim is not a function".into()),
    };
    Ok(match name.as_str() {
        "row" | "horizontal" => Some("HORIZONTAL"),
        "column" | "col" | "vertical" => Some("VERTICAL"),
        _ => None,
    })
}

/// Port of `mapLayoutMode` (`packages/pen/src/layout.ts:108`).
pub fn map_layout_mode(pen: serde_json::Value) -> Result<String, String> {
    let layout = property(&pen, "layout")?;
    if let Some(direction) = direction(layout)? {
        return Ok(direction.into());
    }
    let frame = matches!(property(&pen, "type")?, Some(Value::String(t)) if t == "frame");
    Ok(if frame && layout.is_none() {
        "HORIZONTAL"
    } else {
        "NONE"
    }
    .into())
}

/// Port of `mapJustifyContent` (`packages/pen/src/layout.ts:129`).
pub fn map_justify_content(value: Option<String>) -> Result<String, String> {
    Ok(match value.as_deref().unwrap_or("start") {
        "center" => "CENTER",
        "end" => "MAX",
        "space_between" => "SPACE_BETWEEN",
        "space_around" => "SPACE_AROUND",
        _ => "MIN",
    }
    .into())
}

/// Port of `mapAlignItems` (`packages/pen/src/layout.ts:133`).
pub fn map_align_items(value: Option<String>) -> Result<String, String> {
    Ok(match value.as_deref().unwrap_or("start") {
        "center" => "CENTER",
        "end" => "MAX",
        _ => "MIN",
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn modes_and_alignments() {
        assert_eq!(
            map_layout_mode(json!({ "type": "frame" })),
            Ok("HORIZONTAL".into())
        );
        assert_eq!(
            map_layout_mode(json!({ "type": "frame", "layout": " Column " })),
            Ok("VERTICAL".into())
        );
        assert_eq!(
            map_layout_mode(json!({ "type": "frame", "layout": null })),
            Ok("NONE".into())
        );
        assert!(map_layout_mode(json!({ "layout": 3 })).is_err());
        assert!(map_layout_mode(Value::Null).is_err());
        assert_eq!(map_justify_content(None), Ok("MIN".into()));
        assert_eq!(
            map_justify_content(Some("space_around".into())),
            Ok("SPACE_AROUND".into())
        );
        assert_eq!(map_align_items(Some("end".into())), Ok("MAX".into()));
    }
}
