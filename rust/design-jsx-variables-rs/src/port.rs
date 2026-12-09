//! The Rust port of `scalarProps` and `paintProps` from
//! `packages/design-jsx/src/variables/props.ts`.
//!
//! The rest of the folder stays in TypeScript: `graph.ts` works on a `SceneGraph`, and the
//! handles in `index.ts` are keyed by symbols, which JSON cannot carry.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

const PADDING_FIELDS: [&str; 4] = ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"];

/// The own properties destructuring reads from the context, or the error it throws.
fn context(value: &Value) -> Result<Option<&Map<String, Value>>, String> {
    match value {
        Value::Null => Err(
            "TypeError: Cannot destructure property 'text' of 'object null' as it is null.".into(),
        ),
        Value::Object(o) if o.len() == 1 => match o.iter().next() {
            Some((key, _)) if key == "$undefined" => Err(
                "TypeError: Cannot destructure property 'text' of 'undefined' as it is undefined."
                    .into(),
            ),
            Some((key, Value::Object(inner))) if key == "$object" => Ok(Some(inner)),
            Some((key, _))
                if matches!(
                    key.as_str(),
                    "$num"
                        | "$bigint"
                        | "$utf16"
                        | "$date"
                        | "$bytes"
                        | "$buffer"
                        | "$map"
                        | "$set"
                ) =>
            {
                Ok(None)
            }
            _ => Ok(Some(o)),
        },
        Value::Object(o) => Ok(Some(o)),
        _ => Ok(None),
    }
}

/// JavaScript truthiness of a bridged value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(_) => js::as_number(value).is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) => true,
        Value::Object(o) if o.len() == 1 => match o.iter().next() {
            Some((key, inner)) => match key.as_str() {
                "$undefined" => false,
                "$num" => js::as_number(value).is_some_and(|n| n != 0.0 && !n.is_nan()),
                "$bigint" => inner
                    .as_str()
                    .is_some_and(|s| s.trim_start_matches('-') != "0"),
                "$utf16" => js::string_units(value).is_some_and(|u| !u.is_empty()),
                _ => true,
            },
            None => true,
        },
        Value::Object(_) => true,
    }
}

fn flag(context: Option<&Map<String, Value>>, name: &str) -> bool {
    context.and_then(|o| o.get(name)).is_some_and(truthy)
}

fn bound(prop: &str, fields: &[&str]) -> Value {
    json!({ "prop": prop, "fields": fields })
}

/// Port of `scalarProps` (`packages/design-jsx/src/variables/props.ts:21`).
pub fn scalar_props(arg0: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    let ctx = context(&arg0)?;
    let (text, grid, wrap) = (flag(ctx, "text"), flag(ctx, "grid"), flag(ctx, "wrap"));
    let mut props = vec![
        bound("w", &["width"]),
        bound("h", &["height"]),
        bound("p", &PADDING_FIELDS),
        bound("px", &["paddingLeft", "paddingRight"]),
        bound("py", &["paddingTop", "paddingBottom"]),
        bound("pt", &["paddingTop"]),
        bound("pr", &["paddingRight"]),
        bound("pb", &["paddingBottom"]),
        bound("pl", &["paddingLeft"]),
        bound("rounded", &["cornerRadius"]),
        bound("roundedTL", &["topLeftRadius"]),
        bound("roundedTR", &["topRightRadius"]),
        bound("roundedBL", &["bottomLeftRadius"]),
        bound("roundedBR", &["bottomRightRadius"]),
        bound("strokeWidth", &["strokeWeight"]),
        bound("opacity", &["opacity"]),
    ];
    if grid {
        props.push(bound("columnGap", &["gridColumnGap"]));
        props.push(bound("rowGap", &["gridRowGap"]));
        props.push(bound("gap", &["gridColumnGap", "gridRowGap"]));
    } else {
        props.push(bound("gap", &["itemSpacing"]));
        if wrap {
            props.push(bound("rowGap", &["counterAxisSpacing"]));
        }
    }
    if text {
        props.push(bound("fontSize", &["fontSize"]));
        props.push(bound("size", &["fontSize"]));
        props.push(bound("lineHeight", &["lineHeight"]));
        props.push(bound("letterSpacing", &["letterSpacing"]));
    }
    Ok(props)
}

/// Port of `paintProps` (`packages/design-jsx/src/variables/props.ts:64`).
pub fn paint_props(arg0: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    let text = flag(context(&arg0)?, "text");
    let fill = ["fills/0/color"];
    let stroke = ["strokes/0/color"];
    let mut props = vec![
        bound("bg", &fill),
        bound("fill", &fill),
        bound("background", &fill),
        bound("backgroundColor", &fill),
    ];
    if text {
        props.push(bound("color", &fill));
    }
    props.push(bound("stroke", &stroke));
    props.push(bound("border", &stroke));
    props.push(bound("borderColor", &stroke));
    Ok(props)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_props_by_context() {
        let names = |props: Vec<Value>| -> Vec<String> {
            props
                .iter()
                .map(|p| p["prop"].as_str().unwrap_or_default().to_owned())
                .collect()
        };
        let grid = names(scalar_props(json!({ "grid": 1, "text": "" })).unwrap());
        assert_eq!(grid[16..], ["columnGap", "rowGap", "gap"]);
        let wrap = names(scalar_props(json!({ "wrap": true, "text": true })).unwrap());
        assert_eq!(wrap.len(), 22);
        assert_eq!(
            names(paint_props(json!({ "text": true })).unwrap())[4],
            "color"
        );
        assert!(
            paint_props(js::undefined())
                .unwrap_err()
                .contains("'undefined'")
        );
        assert!(
            scalar_props(json!(null))
                .unwrap_err()
                .contains("object null")
        );
    }
}
