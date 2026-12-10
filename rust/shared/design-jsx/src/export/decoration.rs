//! `export/decoration.ts`: a text's or span's decoration details as props.

use js_value::{JsValue, ops};
use scene_graph::types::SceneNode;

use super::paint::paint_prop_value;
use crate::enums::{TEXT_DECORATION_STYLE, print_lowercase};
use crate::values::{get, is_undefined, prop, s};

/// `fills.at(0)` as `collectDecorationProps` reads it: the first paint, or `undefined`.
fn first(fills: &JsValue) -> Result<JsValue, String> {
    match fills {
        JsValue::Array(items) => Ok(items.first().cloned().unwrap_or(JsValue::Undefined)),
        _ => Err("TypeError: fills.at is not a function".into()),
    }
}

/// `value ?? 'auto'`.
fn or_auto(value: JsValue) -> JsValue {
    if ops::nullish(&value) {
        s("auto")
    } else {
        value
    }
}

/// `collectDecorationProps(style, node, props, profile)`.
///
/// # Errors
/// A read of a missing member, or the color helper's error.
pub fn collect_decoration_props(
    style: &JsValue,
    node: &SceneNode,
    props: &mut Vec<JsValue>,
    profile: &str,
) -> Result<(), String> {
    let fills = get(style, "textDecorationFills")?;
    let kind = get(style, "textDecorationStyle")?;
    if !is_undefined(&kind) {
        props.push(prop(
            "textDecorationStyle",
            print_lowercase(TEXT_DECORATION_STYLE, &kind),
        ));
    }
    if ops::truthy(&fills) {
        let fill = first(&fills)?;
        let value = if ops::truthy(&fill) {
            paint_prop_value(&fill, node, profile)?
        } else {
            s("currentColor")
        };
        props.push(prop("textDecorationColor", value));
    }
    for name in ["textDecorationThickness", "textUnderlineOffset"] {
        let value = get(style, name)?;
        if !is_undefined(&value) {
            props.push(prop(name, or_auto(value)));
        }
    }
    let skip = get(style, "textDecorationSkipInk")?;
    if !is_undefined(&skip) {
        props.push(prop("textDecorationSkipInk", skip));
    }
    Ok(())
}
