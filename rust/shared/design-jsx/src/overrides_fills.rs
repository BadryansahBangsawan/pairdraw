//! `overrides/fills.ts` and `overrides/text.ts`: paints and text details a layer's props give.

use js_value::{JsObject, JsValue, ops};
use valibot::{self as vb, Issue, Schema};

use crate::enums::{TEXT_DECORATION_STYLE, parse_lowercase};
use crate::schema::{parse_script_input, summarize};
use crate::values::{get, s};

const MATRIX_KEYS: [&str; 6] = ["m00", "m01", "m02", "m10", "m11", "m12"];
const TRANSFORM_FIELDS: [&str; 2] = ["gradientTransform", "imageTransform"];

/// `AUTO`: the length that follows the font.
pub const AUTO: &str = "auto";
/// `CURRENT_COLOR`.
pub const CURRENT_COLOR: &str = "currentColor";

fn has_key(value: &JsValue, key: &str) -> bool {
    matches!(value, JsValue::Object(object) if object.get(key).is_some())
}

/// `isColor(value)` of `fills.ts`: an object with `r`, `g`, `b` and `a`.
#[must_use]
pub fn is_color(value: &JsValue) -> bool {
    ["r", "g", "b", "a"].iter().all(|key| has_key(value, key))
}

/// `isFill(value)`: an object with `type`, `color` and `visible`.
#[must_use]
pub fn is_fill(value: &JsValue) -> bool {
    ["type", "color", "visible"]
        .iter()
        .all(|key| has_key(value, key))
}

/// `isFillValue(value)`: a colour string, a colour, or a paint.
#[must_use]
pub fn is_fill_value(value: &JsValue) -> bool {
    matches!(value, JsValue::String(_)) || is_color(value) || is_fill(value)
}

fn received(expected: &'static str) -> impl Fn(&Issue) -> String {
    move |issue| format!("Expected {expected} but received {}", issue.received)
}

fn finite() -> Schema {
    vb::pipe(vb::number(), [vb::finite().into()])
}

/// `paintTransformSchema` (`packages/scene-graph/src/paints/schema.ts`).
fn paint_transform_schema() -> Schema {
    let row = || vb::strict_tuple([finite(), finite(), finite()]);
    let to_fields = vb::transform(|rows| {
        let cells = match &rows {
            JsValue::Array(rows) => rows
                .iter()
                .flat_map(|row| match row {
                    JsValue::Array(items) => items.clone(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => Vec::new(),
        };
        let mut out = JsObject::new();
        for (key, value) in MATRIX_KEYS.iter().zip(cells) {
            out.insert(*key, value);
        }
        JsValue::Object(out)
    });
    let rows = vb::pipe(vb::strict_tuple([row(), row()]), [to_fields.into()]);
    let fields = vb::strict_object(MATRIX_KEYS.map(|k| (k, finite())));
    vb::union([rows, fields]).message_with(received(
        "[[a, b, c], [d, e, f]] or { m00, m01, m02, m10, m11, m12 }",
    ))
}

/// `colorToFill(value, profile)` over `sg-color`.
fn color_to_fill(value: &JsValue, profile: &str) -> Result<JsValue, String> {
    let json: serde_json::Value =
        serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())?;
    let fill = sg_color::color_to_fill(json, Some(profile.to_owned()))?;
    js_value::from_marker_json(&fill.to_string())
}

/// `fillFromValue(value, profile)`.
///
/// # Errors
/// A colour that cannot be read, or a transform that is neither Figma's rows nor the fields.
pub fn fill_from_value(value: &JsValue, profile: &str) -> Result<JsValue, String> {
    if !is_fill(value) {
        return color_to_fill(value, profile);
    }
    let mut fill = value.clone();
    for field in TRANSFORM_FIELDS {
        let current = get(&fill, field)?;
        if matches!(current, JsValue::Undefined) {
            continue;
        }
        let result = vb::safe_parse(&paint_transform_schema(), current);
        if !result.success {
            return Err(format!(
                "Error: A paint's {field} expects Figma's [[a, b, c], [d, e, f]] or {{ m00, m01, m02, m10, m11, m12 }}:\n{}",
                summarize(&result.issues.unwrap_or_default())
            ));
        }
        if let JsValue::Object(object) = &mut fill {
            object.insert(field, result.output);
        }
    }
    Ok(fill)
}

fn length_schema() -> Schema {
    finite()
}

fn auto_length_schema() -> Schema {
    vb::union([length_schema(), vb::literal(s(AUTO))])
}

/// `openTypeTagSchema`: four printable ASCII characters.
fn open_type_tag_schema() -> Schema {
    vb::pipe(
        vb::string(),
        [vb::check(|value| {
            matches!(value, JsValue::String(units)
                if units.len() == 4 && units.iter().all(|u| (0x20..=0x7E).contains(u)))
        })
        .message("Expected a four-character tag")
        .into()],
    )
}

/// `textPropsSchema`.
fn text_props_schema() -> Schema {
    let paint_or_color = vb::pipe(
        vb::unknown(),
        [vb::check(is_fill_value)
            .message("Expected a colour or a paint")
            .into()],
    );
    let features = vb::pipe(
        vb::record(open_type_tag_schema(), vb::boolean()),
        [vb::check(|features| {
            let JsValue::Object(object) = features else {
                return true;
            };
            let tags: Vec<String> = object
                .iter()
                .map(|(key, _)| String::from_utf16_lossy(key).to_uppercase())
                .collect();
            let mut unique = tags.clone();
            unique.sort();
            unique.dedup();
            unique.len() == tags.len()
        })
        .message("Expected each feature tag once, in any case")
        .into()],
    );
    vb::object([
        ("textDecorationStyle", vb::optional(vb::string())),
        ("textDecorationColor", vb::optional(paint_or_color)),
        (
            "textDecorationThickness",
            vb::optional(auto_length_schema()),
        ),
        ("textUnderlineOffset", vb::optional(auto_length_schema())),
        ("textDecorationSkipInk", vb::optional(vb::boolean())),
        ("fontFeatures", vb::optional(features)),
        (
            "fontVariations",
            vb::optional(vb::record(open_type_tag_schema(), length_schema())),
        ),
        (
            "lang",
            vb::optional(vb::nullable(vb::pipe(
                vb::string(),
                [vb::trim().into(), vb::non_empty().into()],
            ))),
        ),
        (
            "fontOpticalSizing",
            vb::optional(vb::picklist_str([AUTO, "none"])),
        ),
        ("paragraphSpacing", vb::optional(length_schema())),
        ("listSpacing", vb::optional(length_schema())),
        ("paragraphIndent", vb::optional(length_schema())),
        ("hangingList", vb::optional(vb::boolean())),
    ])
}

fn auto_length(value: JsValue) -> JsValue {
    match &value {
        JsValue::String(_) => JsValue::Null,
        _ => value,
    }
}

/// `applyTextDetailOverrides(props, o, profile)`.
///
/// # Errors
/// The `Invalid <Text> props` error for props that do not fit, or one a paint raises.
pub fn apply_text_detail_overrides(
    props: &JsValue,
    o: &mut JsObject,
    profile: &str,
) -> Result<(), String> {
    let parsed = parse_script_input("Invalid <Text> props", &text_props_schema(), props.clone())
        .map_err(|message| format!("Error: {message}"))?;
    let read = |key: &str| get(&parsed, key);
    let color = read("textDecorationColor")?;
    if let Some(style) = parse_lowercase(TEXT_DECORATION_STYLE, &read("textDecorationStyle")?) {
        o.insert("textDecorationStyle", s(style));
    }
    if !matches!(color, JsValue::Undefined) {
        let current = matches!(&color, JsValue::String(units)
            if String::from_utf16_lossy(units).to_lowercase() == CURRENT_COLOR.to_lowercase());
        o.insert(
            "textDecorationFills",
            if current {
                JsValue::Array(Vec::new())
            } else {
                JsValue::Array(vec![fill_from_value(&color, profile)?])
            },
        );
    }
    for key in ["textDecorationThickness", "textUnderlineOffset"] {
        let value = read(key)?;
        if !matches!(value, JsValue::Undefined) {
            o.insert(key, auto_length(value));
        }
    }
    let skip = read("textDecorationSkipInk")?;
    if !matches!(skip, JsValue::Undefined) {
        o.insert("textDecorationSkipInk", skip);
    }
    if let features @ JsValue::Object(_) = read("fontFeatures")? {
        let list = entries(&features)
            .into_iter()
            .map(|(tag, enabled)| {
                let mut item = JsObject::new();
                item.insert("tag", s(&String::from_utf16_lossy(&tag).to_uppercase()));
                item.insert("enabled", enabled);
                JsValue::Object(item)
            })
            .collect();
        o.insert("fontFeatures", JsValue::Array(list));
    }
    if let variations @ JsValue::Object(_) = read("fontVariations")? {
        let list = entries(&variations)
            .into_iter()
            .map(|(axis, value)| {
                let mut item = JsObject::new();
                item.insert("axis", JsValue::String(axis));
                item.insert("value", value);
                JsValue::Object(item)
            })
            .collect();
        o.insert("fontVariations", JsValue::Array(list));
    }
    let language = read("lang")?;
    if !matches!(language, JsValue::Undefined) {
        o.insert("textLanguage", language);
    }
    let optical = read("fontOpticalSizing")?;
    if !matches!(optical, JsValue::Undefined) {
        o.insert(
            "opticalSizeFromFontSize",
            JsValue::Bool(ops::strict_equals(&optical, &s(AUTO))),
        );
    }
    for key in [
        "paragraphSpacing",
        "listSpacing",
        "paragraphIndent",
        "hangingList",
    ] {
        let value = read(key)?;
        if !matches!(value, JsValue::Undefined) {
            o.insert(key, value);
        }
    }
    Ok(())
}

/// `Object.entries(object)`: own keys and values, in order.
fn entries(object: &JsValue) -> Vec<(Vec<u16>, JsValue)> {
    match object {
        JsValue::Object(object) => object
            .iter()
            .map(|(key, value)| (key.to_vec(), value.clone()))
            .collect(),
        _ => Vec::new(),
    }
}
