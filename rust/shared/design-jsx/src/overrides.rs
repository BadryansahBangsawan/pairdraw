//! `props-overrides.ts`: the fields a layer's props set, for the parts that read no schema.

use js_value::{JsObject, JsValue, ops};

use crate::enums::{CONSTRAINT, MASK_TYPE, STROKE_ALIGN, STROKE_CAP, STROKE_JOIN, parse_lowercase};
use crate::values::{eq, get, n, ne, s};

/// `DESIGN_JSX_PROPERTY_ALIASES`: the other names a property is written under.
const PROPERTY_ALIASES: [(&str, &[&str]); 16] = [
    ("w", &["width"]),
    ("h", &["height"]),
    ("bg", &["fill", "background", "backgroundColor"]),
    ("stroke", &["border", "borderColor"]),
    ("rounded", &["cornerRadius", "borderRadius"]),
    ("rotate", &["rotation"]),
    ("p", &["padding"]),
    ("colStart", &["col"]),
    ("rowStart", &["row"]),
    ("justify", &["justifyContent"]),
    ("items", &["align", "alignItems"]),
    ("size", &["fontSize"]),
    ("font", &["fontFamily"]),
    ("weight", &["fontWeight"]),
    (
        "textAlign",
        &["textAlignHorizontal", "textHorizontalAlignment"],
    ),
    ("textAlignVertical", &["textVerticalAlignment"]),
];

/// `designJSXProp(props, name)`: the value under the first of the property's names that is set.
///
/// # Errors
/// A read of `props` fails.
pub fn design_jsx_prop(props: &JsValue, name: &str) -> Result<JsValue, String> {
    let aliases: &[&str] = PROPERTY_ALIASES
        .iter()
        .find(|(known, _)| *known == name)
        .map_or(&[], |(_, aliases)| aliases);
    for key in std::iter::once(name).chain(aliases.iter().copied()) {
        let value = get(props, key)?;
        if !ops::nullish(&value) {
            return Ok(value);
        }
    }
    Ok(JsValue::Undefined)
}

/// `fillSizingFields(parentLayout, axis)`.
fn fill_sizing_fields(parent_layout: &JsValue, axis: &str, o: &mut JsObject) {
    if eq(parent_layout, &s("NONE")) {
        o.insert("layoutGrow", n(1.0));
        o.insert("layoutAlignSelf", s("STRETCH"));
        return;
    }
    let primary = if eq(parent_layout, &s("VERTICAL")) {
        "VERTICAL"
    } else {
        "HORIZONTAL"
    };
    if axis == primary {
        o.insert("layoutGrow", n(1.0));
    } else {
        o.insert("layoutAlignSelf", s("STRETCH"));
    }
}

fn set(o: &mut JsObject, key: &str, value: JsValue) {
    o.insert(key, value);
}

/// `applySizeOverrides(props, o, parentLayout)`: sets `o`, returns `(w, h)`.
///
/// # Errors
/// A read of `props` fails.
pub fn apply_size_overrides(
    props: &JsValue,
    o: &mut JsObject,
    parent_layout: &JsValue,
) -> Result<(JsValue, JsValue), String> {
    let w = design_jsx_prop(props, "w")?;
    let h = design_jsx_prop(props, "h")?;
    if matches!(w, JsValue::Number(_)) {
        set(o, "width", w.clone());
    }
    if matches!(h, JsValue::Number(_)) {
        set(o, "height", h.clone());
    }
    if eq(&w, &s("fill")) {
        fill_sizing_fields(parent_layout, "HORIZONTAL", o);
    }
    if eq(&h, &s("fill")) {
        fill_sizing_fields(parent_layout, "VERTICAL", o);
    }
    let x = get(props, "x")?;
    let y = get(props, "y")?;
    let top = get(props, "top")?;
    let left = get(props, "left")?;
    let defined = |value: &JsValue| !matches!(value, JsValue::Undefined);
    if defined(&x) {
        set(o, "x", x.clone());
    }
    if defined(&y) {
        set(o, "y", y.clone());
    }
    if defined(&top) {
        set(o, "y", top.clone());
    }
    if defined(&left) {
        set(o, "x", left.clone());
    }
    if eq(&get(props, "position")?, &s("absolute")) {
        set(o, "layoutPositioning", s("ABSOLUTE"));
    }
    let explicit = defined(&x) || defined(&y) || defined(&top) || defined(&left);
    if explicit && ne(parent_layout, &s("NONE")) {
        set(o, "layoutPositioning", s("ABSOLUTE"));
    }
    Ok((w, h))
}

fn number_prop(value: &JsValue) -> Option<f64> {
    match value {
        JsValue::Number(x) => Some(*x),
        _ => None,
    }
}

/// `arcOverride(props)`: an ellipse's arc in radians, from degrees; `None` when none is set.
fn arc_override(props: &JsValue) -> Result<Option<JsValue>, String> {
    let start = number_prop(&get(props, "startAngle")?);
    let end = number_prop(&get(props, "endAngle")?);
    let inner = number_prop(&get(props, "innerRadius")?);
    if start.is_none() && end.is_none() && inner.is_none() {
        return Ok(None);
    }
    let start_degrees = start.unwrap_or(0.0);
    let mut arc = JsObject::new();
    arc.insert(
        "startingAngle",
        n(start_degrees * std::f64::consts::PI / 180.0),
    );
    arc.insert(
        "endingAngle",
        n(end.unwrap_or(start_degrees + 360.0) * std::f64::consts::PI / 180.0),
    );
    arc.insert("innerRadius", n(inner.unwrap_or(0.0)));
    Ok(Some(JsValue::Object(arc)))
}

/// `shapeOverrides(nodeType, props)`: the fields a shape element's own props set.
///
/// # Errors
/// A read of `props` fails.
pub fn shape_overrides(node_type: &str, props: &JsValue) -> Result<JsObject, String> {
    let mut o = JsObject::new();
    if node_type == "STAR" || node_type == "POLYGON" {
        let points = number_prop(&get(props, "pointCount")?)
            .or_else(|| number_prop(&get(props, "points").unwrap_or(JsValue::Undefined)));
        if let Some(points) = points {
            o.insert("pointCount", n(points));
        }
    }
    if node_type == "STAR"
        && let Some(radius) = number_prop(&get(props, "innerRadius")?)
    {
        o.insert("starInnerRadius", n(radius));
    }
    if node_type == "ELLIPSE"
        && let Some(arc) = arc_override(props)?
    {
        o.insert("arcData", arc);
    }
    Ok(o)
}

/// `typeof value === 'object' && value !== null`.
fn is_object(value: &JsValue) -> bool {
    matches!(
        value,
        JsValue::Object(_)
            | JsValue::Array(_)
            | JsValue::Map(_)
            | JsValue::Set(_)
            | JsValue::Date(_)
            | JsValue::Bytes(_)
            | JsValue::Buffer(_)
    )
}

/// `key in value` of an object whose own keys are the plain ones.
fn has_key(value: &JsValue, key: &str) -> bool {
    matches!(value, JsValue::Object(object) if object.get(key).is_some())
}

fn put(o: &mut JsObject, key: &str, value: Option<&'static str>) {
    if let Some(value) = value {
        o.insert(key, s(value));
    }
}

/// `applyStateOverrides(props, o)`.
///
/// # Errors
/// A read of `props` fails.
pub fn apply_state_overrides(props: &JsValue, o: &mut JsObject) -> Result<(), String> {
    let visible = get(props, "visible")?;
    if matches!(visible, JsValue::Bool(_)) {
        o.insert("visible", visible);
    }
    let locked = get(props, "locked")?;
    if matches!(locked, JsValue::Bool(_)) {
        o.insert("locked", locked);
    }
    let constraints = get(props, "constraints")?;
    if is_object(&constraints) && !matches!(constraints, JsValue::Array(_)) {
        let horizontal = parse_lowercase(CONSTRAINT, &get(&constraints, "horizontal")?);
        let vertical = parse_lowercase(CONSTRAINT, &get(&constraints, "vertical")?);
        put(o, "horizontalConstraint", horizontal);
        put(o, "verticalConstraint", vertical);
    }
    for (prop, field) in [
        ("minW", "minWidth"),
        ("maxW", "maxWidth"),
        ("minH", "minHeight"),
        ("maxH", "maxHeight"),
    ] {
        if let JsValue::Number(x) = get(props, prop)?
            && x.is_finite()
        {
            o.insert(field, n(x));
        }
    }
    // `mask` alone masks by alpha; an unknown mask type leaves the layer as it was.
    let mask = get(props, "mask")?;
    let mask_type = if matches!(mask, JsValue::Bool(true)) {
        Some("ALPHA")
    } else {
        parse_lowercase(MASK_TYPE, &mask)
    };
    if let Some(mask_type) = mask_type {
        o.insert("isMask", JsValue::Bool(true));
        o.insert("maskType", s(mask_type));
    }
    Ok(())
}

/// `isColor(value)` of `strokes.ts`.
fn is_stroke_color(value: &JsValue) -> bool {
    has_key(value, "r") && has_key(value, "a")
}

/// `isStrokeValue(value)`.
pub(crate) fn is_stroke_value(value: &JsValue) -> bool {
    if !has_key(value, "color") {
        return false;
    }
    match get(value, "color") {
        Ok(JsValue::String(_)) => true,
        Ok(color) => is_stroke_color(&color),
        Err(_) => false,
    }
}

/// `dashValue(value)`: the numbers of a list, when there are any.
fn dash_value(value: &JsValue) -> Option<JsValue> {
    let JsValue::Array(items) = value else {
        return None;
    };
    let numbers: Vec<JsValue> = items
        .iter()
        .filter(|item| matches!(item, JsValue::Number(_)))
        .cloned()
        .collect();
    (!numbers.is_empty()).then_some(JsValue::Array(numbers))
}

/// `toStroke(value, profile)`.
fn to_stroke(value: &JsValue, dash: &JsValue, profile: &str) -> Result<JsValue, String> {
    let color = get(value, "color")?;
    let color = match &color {
        JsValue::String(units) => {
            let parsed =
                sg_color::parse_color(String::from_utf16_lossy(units), Some(profile.to_owned()))?;
            js_value::from_marker_json(&parsed.to_string())?
        }
        other => other.clone(),
    };
    let opacity = match get(value, "opacity")? {
        JsValue::Number(x) => JsValue::Number(x),
        _ => get(&color, "a")?,
    };
    let nullish_or = |key: &str, fallback: JsValue| -> Result<JsValue, String> {
        let found = get(value, key)?;
        Ok(if ops::nullish(&found) {
            fallback
        } else {
            found
        })
    };
    let mut stroke = JsObject::new();
    stroke.insert("type", s("SOLID"));
    stroke.insert("color", color);
    stroke.insert("opacity", opacity);
    stroke.insert("visible", nullish_or("visible", JsValue::Bool(true))?);
    stroke.insert("weight", nullish_or("weight", n(1.0))?);
    stroke.insert(
        "align",
        s(parse_lowercase(STROKE_ALIGN, &get(value, "align")?).unwrap_or("INSIDE")),
    );
    if let Some(dash) = dash_value(dash) {
        stroke.insert("dashPattern", dash);
    }
    put(
        &mut stroke,
        "cap",
        parse_lowercase(STROKE_CAP, &get(value, "cap")?),
    );
    put(
        &mut stroke,
        "join",
        parse_lowercase(STROKE_JOIN, &get(value, "join")?),
    );
    Ok(JsValue::Object(stroke))
}

/// `strokeValues(props)`: the strokes `strokes` lists, or the one `stroke` describes, each with the
/// dash it gives.
fn stroke_values(props: &JsValue) -> Result<Vec<(JsValue, JsValue)>, String> {
    let strokes = get(props, "strokes")?;
    if let JsValue::Array(items) = &strokes {
        let mut found = Vec::new();
        for item in items.iter().filter(|item| is_stroke_value(item)) {
            found.push((item.clone(), get(item, "dash")?));
        }
        return Ok(found);
    }
    let color = design_jsx_prop(props, "stroke")?;
    if !matches!(color, JsValue::String(_)) && !is_stroke_color(&color) {
        return Ok(Vec::new());
    }
    let first_set = |a: &str, b: &str| -> Result<JsValue, String> {
        let first = get(props, a)?;
        Ok(if ops::nullish(&first) {
            get(props, b)?
        } else {
            first
        })
    };
    let mut single = JsObject::new();
    single.insert("color", color);
    single.insert("weight", first_set("strokeWidth", "borderWidth")?);
    single.insert("align", get(props, "strokeAlign")?);
    single.insert("dash", get(props, "strokeDash")?);
    let value = JsValue::Object(single);
    let dash = get(&value, "dash")?;
    Ok(vec![(value, dash)])
}

/// `applyStrokeOverrides(props, o, profile)`.
///
/// # Errors
/// A read of `props` fails, or a colour string cannot be read.
pub fn apply_stroke_overrides(
    props: &JsValue,
    o: &mut JsObject,
    profile: &str,
) -> Result<(), String> {
    let weights = get(props, "strokeWeights")?;
    if is_object(&weights) && !matches!(weights, JsValue::Array(_)) {
        o.insert("independentStrokeWeights", JsValue::Bool(true));
        for (key, side) in [
            ("borderTopWeight", "top"),
            ("borderRightWeight", "right"),
            ("borderBottomWeight", "bottom"),
            ("borderLeftWeight", "left"),
        ] {
            let width = match get(&weights, side)? {
                JsValue::Number(x) => x,
                _ => 0.0,
            };
            o.insert(key, n(width));
        }
    }
    put(
        o,
        "strokeCap",
        parse_lowercase(STROKE_CAP, &get(props, "strokeCap")?),
    );
    put(
        o,
        "strokeJoin",
        parse_lowercase(STROKE_JOIN, &get(props, "strokeJoin")?),
    );
    let node_dash = dash_value(&get(props, "dashPattern")?);
    if let Some(dash) = &node_dash {
        o.insert("dashPattern", dash.clone());
    }
    let mut strokes = Vec::new();
    for (value, own_dash) in stroke_values(props)? {
        let dash = if ops::nullish(&own_dash) {
            node_dash.clone().unwrap_or(JsValue::Undefined)
        } else {
            own_dash
        };
        strokes.push(to_stroke(&value, &dash, profile)?);
    }
    if !strokes.is_empty() {
        o.insert("strokes", JsValue::Array(strokes));
    }
    Ok(())
}
