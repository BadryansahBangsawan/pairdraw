//! The modify tools of `tools/modify/` (`state.ts`, `effects.ts`, `geometry.ts`, `layout.ts`)
//! and `batch_update` of `tools/structure/batch.ts`: each reads its arguments, then writes the
//! layer through the Figma API as the TypeScript does, in the same order.

use core_tool_css::Lengths;
use js_value::JsValue;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use super::json::not_found;
use super::shape::{Act, S, act, arr, desc, described, opt, pipe, tool_number};
use crate::R;
use crate::e8::value::{self, V, obj, s, units};

fn id_arg(input: &JsValue) -> JsString {
    JsString(args::text(input, "id").unwrap_or_default())
}

fn echo_id(id: &JsString) -> V {
    V::Str(id.0.clone())
}

fn text_arg(input: &JsValue, key: &str) -> V {
    V::Str(args::text(input, key).unwrap_or_default())
}

fn num_arg(input: &JsValue, key: &str) -> f64 {
    args::num(input, key).unwrap_or_default()
}

/// A tool that writes one property from one argument and echoes it.
fn write_one(host: &mut Host<'_>, input: &JsValue, prop: &str, value: V, out_key: &str) -> R<V> {
    let id = id_arg(input);
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.set(&node, prop, &value)?;
    Ok(obj(vec![("id", echo_id(&id)), (out_key, value)]))
}

pub fn set_visible(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let value = V::Bool(args::boolean(input, "value").unwrap_or_default());
    write_one(host, input, "visible", value, "visible")
}

pub fn set_blend(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    write_one(
        host,
        input,
        "blendMode",
        text_arg(input, "mode"),
        "blendMode",
    )
}

pub fn set_locked(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let value = V::Bool(args::boolean(input, "value").unwrap_or_default());
    write_one(host, input, "locked", value, "locked")
}

pub fn set_stroke_align(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    write_one(
        host,
        input,
        "strokeAlign",
        text_arg(input, "align"),
        "strokeAlign",
    )
}

pub fn set_rotation(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let angle = V::Num(num_arg(input, "angle"));
    write_one(host, input, "rotation", angle, "rotation")
}

pub fn set_opacity(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let value = V::Num(num_arg(input, "value"));
    write_one(host, input, "opacity", value, "opacity")
}

/// A shorthand argument as `parseLengthShorthand(value, slots, field)` reads it.
fn lengths(value: &JsValue, slots: f64, field: &str) -> R<Lengths> {
    core_tool_css::parse_length_shorthand(value, &JsValue::Number(slots), field)
}

fn lengths_error(message: String) -> V {
    obj(vec![("error", V::Str(units(&message)))])
}

pub fn set_radius(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    if let Some(radius) = args::raw(input, "radius") {
        let corners = match lengths(radius, 4.0, "radius")? {
            Lengths::Error(message) => return Ok(lengths_error(message)),
            Lengths::Values(corners) => corners,
        };
        if corners.iter().all(|value| *value == corners[0]) {
            host.set(&node, "cornerRadius", &V::Num(corners[0]))?;
        } else {
            for (prop, value) in [
                "topLeftRadius",
                "topRightRadius",
                "bottomRightRadius",
                "bottomLeftRadius",
            ]
            .into_iter()
            .zip(&corners)
            {
                host.set(&node, prop, &V::Num(*value))?;
            }
        }
    }
    for (key, prop) in [
        ("top_left", "topLeftRadius"),
        ("top_right", "topRightRadius"),
        ("bottom_right", "bottomRightRadius"),
        ("bottom_left", "bottomLeftRadius"),
    ] {
        if let Some(value) = args::num(input, key) {
            host.set(&node, prop, &V::Num(value))?;
        }
    }
    let corner_radius = host.get(&node, "cornerRadius")?;
    if matches!(corner_radius, V::Num(_)) {
        return Ok(obj(vec![
            ("id", echo_id(&id)),
            ("cornerRadius", corner_radius),
        ]));
    }
    let mut fields = vec![("id", echo_id(&id))];
    for prop in [
        "topLeftRadius",
        "topRightRadius",
        "bottomRightRadius",
        "bottomLeftRadius",
    ] {
        fields.push((prop, host.get(&node, prop)?));
    }
    Ok(obj(fields))
}

pub fn set_minmax(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    for (key, prop) in [
        ("min_width", "minWidth"),
        ("max_width", "maxWidth"),
        ("min_height", "minHeight"),
        ("max_height", "maxHeight"),
    ] {
        match args::raw(input, key) {
            Some(JsValue::Number(n)) => host.set(&node, prop, &V::Num(*n))?,
            Some(JsValue::Null) => host.set(&node, prop, &V::Null)?,
            _ => {}
        }
    }
    let mut fields = vec![("id", echo_id(&id))];
    for prop in ["minWidth", "maxWidth", "minHeight", "maxHeight"] {
        fields.push((prop, host.get(&node, prop)?));
    }
    Ok(obj(fields))
}

/// `DEFAULT_SHADOW_COLOR`.
fn default_shadow_color() -> V {
    obj(vec![
        ("r", V::Num(0.0)),
        ("g", V::Num(0.0)),
        ("b", V::Num(0.0)),
        ("a", V::Num(0.25)),
    ])
}

/// `parseOptionalToolColor(value, profile)`: the colour, `None` when left out, or the refusal.
fn tool_color(value: &JsValue, profile: &JsString) -> R<Result<Option<V>, V>> {
    let JsValue::String(text) = value else {
        return Ok(Ok(None));
    };
    let parsed = sg_color::try_parse_color(
        String::from_utf16_lossy(text),
        Some(String::from_utf16_lossy(&profile.0)),
    )?;
    let Some(color) = parsed else {
        let mut message = units("\"");
        message.extend(text);
        message.extend(units(
            "\" is not a color; use a hex value, a color name, or a color function",
        ));
        return Ok(Err(obj(vec![("error", V::Str(message))])));
    };
    let channel = |key: &str| V::Num(color.get(key).and_then(|c| c.as_f64()).unwrap_or_default());
    Ok(Ok(Some(obj(vec![
        ("r", channel("r")),
        ("g", channel("g")),
        ("b", channel("b")),
        ("a", channel("a")),
    ]))))
}

pub fn set_effects(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let profile = host.g.document_color_space.clone();
    let color = match args::raw(input, "color") {
        Some(value) => match tool_color(value, &profile)? {
            Ok(color) => color,
            Err(refusal) => return Ok(refusal),
        },
        None => None,
    };
    let shadow_color = color.unwrap_or_else(default_shadow_color);
    let kind = text_arg(input, "type");
    let radius = V::Num(num_arg(input, "radius"));
    let is_blur = matches!(&kind, V::Str(t) if *t == units("FOREGROUND_BLUR") || *t == units("BACKGROUND_BLUR"));
    let effect = if is_blur {
        let background = matches!(&kind, V::Str(t) if *t == units("BACKGROUND_BLUR"));
        obj(vec![
            (
                "type",
                s(if background {
                    "BACKGROUND_BLUR"
                } else {
                    "LAYER_BLUR"
                }),
            ),
            ("radius", radius),
            ("visible", V::Bool(true)),
            ("blurType", s("NORMAL")),
        ])
    } else {
        obj(vec![
            ("type", kind),
            ("color", shadow_color),
            (
                "offset",
                obj(vec![
                    ("x", V::Num(num_arg(input, "offset_x"))),
                    ("y", V::Num(num_arg(input, "offset_y"))),
                ]),
            ),
            ("radius", radius),
            ("spread", V::Num(num_arg(input, "spread"))),
            ("visible", V::Bool(true)),
            ("blendMode", s("NORMAL")),
        ])
    };
    let mut effects = match host.get(&node, "effects")? {
        V::Arr(items) => items,
        _ => Vec::new(),
    };
    effects.push(effect);
    host.set(&node, "effects", &V::Arr(effects))?;
    let count = match host.get(&node, "effects")? {
        V::Arr(items) => items.len() as f64,
        _ => 0.0,
    };
    Ok(obj(vec![("id", echo_id(&id)), ("effects", V::Num(count))]))
}

pub fn set_constraints(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let horizontal = args::text(input, "horizontal");
    let vertical = args::text(input, "vertical");
    if horizontal.is_some() || vertical.is_some() {
        let horizontal = match horizontal {
            Some(text) => V::Str(text),
            None => host.get(&node, "constraints")?.get("horizontal"),
        };
        let vertical = match vertical {
            Some(text) => V::Str(text),
            None => host.get(&node, "constraints")?.get("vertical"),
        };
        host.set(
            &node,
            "constraints",
            &obj(vec![("horizontal", horizontal), ("vertical", vertical)]),
        )?;
    }
    let constraints = host.get(&node, "constraints")?;
    Ok(obj(vec![
        ("id", echo_id(&id)),
        ("constraints", constraints),
    ]))
}

pub fn set_layout_child(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input);
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let mut updated = Vec::new();
    for (key, prop) in [
        ("sizing_horizontal", "layoutSizingHorizontal"),
        ("sizing_vertical", "layoutSizingVertical"),
    ] {
        if let Some(text) = args::text(input, key) {
            host.set(&node, prop, &V::Str(text))?;
            updated.push(s(prop));
        }
    }
    if let Some(grow) = args::num(input, "grow") {
        host.set(&node, "layoutGrow", &V::Num(grow))?;
        updated.push(s("layoutGrow"));
    }
    for (key, prop) in [
        ("align_self", "layoutAlign"),
        ("positioning", "layoutPositioning"),
    ] {
        if let Some(text) = args::text(input, key) {
            host.set(&node, prop, &V::Str(text))?;
            updated.push(s(prop));
        }
    }
    Ok(obj(vec![
        ("id", echo_id(&id)),
        ("updated", V::Arr(updated)),
    ]))
}

/// The lengths `parseSpacing` reads before the frame changes.
/// The padding and gap lengths a call gave.
type Spacing = (Option<Vec<f64>>, Option<Vec<f64>>);

fn parse_spacing(input: &JsValue) -> R<Result<Spacing, V>> {
    let mut parsed = (None, None);
    for (key, slots, field) in [("padding", 4.0, "padding"), ("gap", 2.0, "gap")] {
        let Some(value) = args::raw(input, key) else {
            continue;
        };
        match lengths(value, slots, field)? {
            Lengths::Error(message) => return Ok(Err(lengths_error(message))),
            Lengths::Values(values) if key == "padding" => parsed.0 = Some(values),
            Lengths::Values(values) => parsed.1 = Some(values),
        }
    }
    Ok(Ok(parsed))
}

fn page_refusal(id: &JsString) -> V {
    let mut message = units("A page cannot hold auto layout. Set it on a frame inside the page (");
    message.extend(&id.0);
    message.extend(units(")."));
    obj(vec![("error", V::Str(message))])
}

/// `new PairdrawAPI(figma).setLayoutDirection(node, direction)`: the layer's `layoutDirection`
/// written to the graph, with the instance override it records.
fn write_layout_direction(host: &mut Host<'_>, id: &JsString, direction: &[u16]) -> R<()> {
    use scene_graph::types::{Field, LayoutDirection, NodeField, Slot};
    let name = String::from_utf16_lossy(direction);
    let next = match name.as_str() {
        "AUTO" => LayoutDirection::Auto,
        "LTR" => LayoutDirection::Ltr,
        "RTL" => LayoutDirection::Rtl,
        _ => {
            return Err(format!(
                "Error: Unknown direction {name}; use AUTO, LTR, RTL"
            ));
        }
    };
    crate::assert_node_editable(host.g, id)?;
    let same = host
        .g
        .node(id)
        .is_some_and(|n| matches!(&n.layout_direction, Field::Value(current) if *current == next));
    host.g.update_node(
        id,
        crate::patch(vec![NodeField::Layoutdirection(Slot::Value(next))]),
    )?;
    if !same {
        host.g
            .record_instance_override(id, &[JsString::from("layoutDirection")])?;
    }
    Ok(())
}

pub fn set_layout(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let (padding, gap) = match parse_spacing(input)? {
        Ok(spacing) => spacing,
        Err(refusal) => return Ok(refusal),
    };
    let id = id_arg(input);
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.fresh()?;
    let raw = host.g.node(&id).map(value::node_object);
    let kind = raw.as_ref().map_or(V::Undef, |n| n.get("type"));
    let layout_mode = raw.as_ref().map_or(V::Undef, |n| n.get("layoutMode"));
    let is = |value: &V, text: &str| matches!(value, V::Str(t) if *t == units(text));
    if is(&kind, "CANVAS") {
        return Ok(page_refusal(&id));
    }
    let direction = args::text(input, "direction");
    if direction.is_none() && is(&layout_mode, "NONE") {
        return Ok(obj(vec![(
            "error",
            s(
                "Frame has no auto-layout. Pass direction (\"HORIZONTAL\" or \"VERTICAL\") to enable it.",
            ),
        )]));
    }
    let was_none = is(&layout_mode, "NONE");
    if let Some(direction) = direction {
        host.set(&node, "layoutMode", &V::Str(direction))?;
    }
    if was_none {
        host.set(&node, "primaryAxisSizingMode", &s("AUTO"))?;
        host.set(&node, "counterAxisSizingMode", &s("AUTO"))?;
    }
    if let Some(spacing) = args::num(input, "spacing") {
        host.set(&node, "itemSpacing", &V::Num(spacing))?;
    }
    for (key, prop) in [
        ("align", "primaryAxisAlignItems"),
        ("counter_align", "counterAxisAlignItems"),
    ] {
        if let Some(text) = args::text(input, key) {
            host.set(&node, prop, &V::Str(text))?;
        }
    }
    if let Some(flow) = args::text(input, "flow_direction") {
        host.fresh()?;
        write_layout_direction(host, &id, &flow)?;
    }
    for (key, prop) in [
        ("wrap", "layoutWrap"),
        ("counter_align_content", "counterAxisAlignContent"),
    ] {
        if let Some(text) = args::text(input, key) {
            host.set(&node, prop, &V::Str(text))?;
        }
    }
    if let Some(first) = args::boolean(input, "first_on_top") {
        host.set(&node, "itemReverseZIndex", &V::Bool(first))?;
    }
    if let Some(padding) = padding {
        for (prop, value) in ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"]
            .into_iter()
            .zip(padding)
        {
            host.set(&node, prop, &V::Num(value))?;
        }
    }
    if let Some(gap) = gap {
        host.set(&node, "itemSpacing", &V::Num(gap[0]))?;
        host.set(&node, "counterAxisSpacing", &V::Num(gap[1]))?;
    }
    if let Some(horizontal) = args::num(input, "padding_horizontal") {
        host.set(&node, "paddingLeft", &V::Num(horizontal))?;
        host.set(&node, "paddingRight", &V::Num(horizontal))?;
    }
    if let Some(vertical) = args::num(input, "padding_vertical") {
        host.set(&node, "paddingTop", &V::Num(vertical))?;
        host.set(&node, "paddingBottom", &V::Num(vertical))?;
    }
    let spacing = host.get(&node, "itemSpacing")?;
    Ok(obj(vec![("id", echo_id(&id)), ("spacing", spacing)]))
}

/// `nonNegative()` of `structure/batch.ts`.
fn non_negative() -> S {
    tool_number(vec![act(Act::MinVal(0.0))])
}

/// `batchPropsSchema`: every prop an operation may set.
pub fn batch_props() -> S {
    let sizing = || S::Pick(vec!["FIXED", "HUG", "FILL"]);
    S::Strict(vec![
        ("spacing", opt(non_negative())),
        ("padding", opt(non_negative())),
        ("padding_horizontal", opt(non_negative())),
        ("padding_vertical", opt(non_negative())),
        (
            "align",
            opt(S::Pick(vec![
                "MIN",
                "CENTER",
                "MAX",
                "SPACE_BETWEEN",
                "SPACE_AROUND",
            ])),
        ),
        (
            "counter_align",
            opt(S::Pick(vec!["MIN", "CENTER", "MAX", "STRETCH"])),
        ),
        ("sizing_horizontal", opt(sizing())),
        ("sizing_vertical", opt(sizing())),
        ("grow", opt(non_negative())),
        ("name", opt(S::Str)),
        ("visible", opt(S::Bool)),
        ("corner_radius", opt(non_negative())),
        (
            "opacity",
            opt(tool_number(vec![
                act(Act::MinVal(0.0)),
                act(Act::MaxVal(1.0)),
            ])),
        ),
        (
            "auto_resize",
            opt(S::Pick(vec![
                "NONE",
                "WIDTH_AND_HEIGHT",
                "HEIGHT",
                "TRUNCATE",
            ])),
        ),
        ("direction", opt(S::Pick(vec!["HORIZONTAL", "VERTICAL"]))),
        ("overflow_direction", opt(overflow_direction())),
        ("scroll_behavior", opt(scroll_behavior())),
    ])
}

/// `overflowDirectionInput()`.
pub fn overflow_direction() -> S {
    described(
        S::Pick(vec!["NONE", "HORIZONTAL", "VERTICAL", "BOTH"]),
        "Overflow scrolling in prototype play (FRAME, COMPONENT, INSTANCE). A nested frame scrolls only while it clips its content.",
    )
}

/// `scrollBehaviorInput()`.
pub fn scroll_behavior() -> S {
    described(
        S::Pick(vec!["SCROLLS", "FIXED", "STICKY_SCROLLS"]),
        "Scroll behavior in prototype play: SCROLLS moves with the content, FIXED stays in the frame, STICKY_SCROLLS scrolls until it reaches the frame's top or left edge.",
    )
}

/// `batchOpsSchema`.
fn batch_ops() -> S {
    arr(S::Strict(vec![("id", S::Str), ("props", batch_props())]))
}

/// The `operations` argument: the array, or the same array as a JSON string.
pub fn batch_operations_input() -> S {
    pipe(
        S::Union(vec![batch_ops(), S::Str]),
        vec![desc(
            "Array of {\"id\",\"props\"}, or the same array as a JSON string: [{\"id\":\"0:5\",\"props\":{\"spacing\":8}},{\"id\":\"0:6\",\"props\":{\"sizing_horizontal\":\"FILL\",\"grow\":1}}]",
        )],
    )
}

/// The prop names the description lists, in schema order.
pub fn batch_prop_names() -> Vec<&'static str> {
    match batch_props() {
        S::Strict(entries) => entries.into_iter().map(|(key, _)| key).collect(),
        _ => Vec::new(),
    }
}

/// `v.summarize(issues)`.
fn summarize(issues: &[valibot::Issue]) -> Vec<u16> {
    let mut summary: Vec<u16> = Vec::new();
    for issue in issues {
        if !summary.is_empty() {
            summary.push(10);
        }
        summary.extend(units("\u{d7} "));
        summary.extend(units(&issue.message));
        let mut dot_path: Vec<u16> = Vec::new();
        let mut usable = issue.path.is_some();
        for item in issue.path.iter().flatten() {
            let key = match &item.key {
                JsValue::String(text) => text.clone(),
                JsValue::Number(n) => units(&js_json::number_to_string(*n)),
                _ => {
                    usable = false;
                    break;
                }
            };
            if !dot_path.is_empty() {
                dot_path.push(46);
            }
            dot_path.extend(key);
        }
        if usable && !dot_path.is_empty() {
            summary.extend(units("\n  \u{2192} at "));
            summary.extend(dot_path);
        }
    }
    summary
}

/// `parseOperations`: the operations as `(id, props)`, or the `{error}` every problem makes.
pub(super) fn parse_operations(operations: &JsValue) -> Result<Vec<(JsString, JsValue)>, V> {
    let schema = batch_ops().schema();
    // Valibot's `Invalid JSON: Received "<message>"`, with V8's message as it is (a lone
    // surrogate in it cannot pass through a Rust `String`).
    if let JsValue::String(text) = operations
        && js_json::parse(text).is_none()
        && let Some(message) = js_json::parse_error_units(text)
    {
        let mut error = units("Invalid operations:\n\u{d7} Invalid JSON: Received \"");
        error.extend(message);
        error.push(34);
        return Err(obj(vec![("error", V::Str(error))]));
    }
    let result = if matches!(operations, JsValue::String(_)) {
        let from_json = valibot::pipe(
            valibot::string(),
            [
                valibot::Item::Action(valibot::parse_json()),
                valibot::Item::Schema(schema),
            ],
        );
        valibot::safe_parse(&from_json, operations.clone())
    } else {
        valibot::safe_parse(&schema, operations.clone())
    };
    if !result.success {
        let mut message = units("Invalid operations:\n");
        message.extend(summarize(&result.issues.unwrap_or_default()));
        return Err(obj(vec![("error", V::Str(message))]));
    }
    let JsValue::Array(items) = result.output else {
        return Ok(Vec::new());
    };
    Ok(items
        .into_iter()
        .filter_map(|item| {
            let JsValue::Object(op) = item else {
                return None;
            };
            let id = match op.get("id") {
                Some(JsValue::String(id)) => JsString(id.clone()),
                _ => JsString::default(),
            };
            Some((id, op.get("props").cloned().unwrap_or(JsValue::Undefined)))
        })
        .collect())
}

/// The props a frame's auto layout holds; a page holds no layout, so it takes none of them.
const LAYOUT_PROPS: [&str; 10] = [
    "spacing",
    "padding",
    "padding_horizontal",
    "padding_vertical",
    "align",
    "counter_align",
    "sizing_horizontal",
    "sizing_vertical",
    "grow",
    "direction",
];

/// `scrollRefusal(node)`.
pub(super) fn scroll_refusal(host: &mut Host<'_>, node: &JsString) -> R<Option<V>> {
    let kind = host.get(node, "type")?;
    if matches!(&kind, V::Str(t) if ["FRAME", "COMPONENT", "INSTANCE"].iter().any(|k| *t == units(k)))
    {
        return Ok(None);
    }
    let name = host.get(node, "name")?;
    let mut message = units("Only a frame, component or instance scrolls; ");
    message.extend(units(&kind.js_string()));
    message.extend(units(" \""));
    message.extend(units(&name.js_string()));
    message.extend(units("\" cannot."));
    Ok(Some(V::Str(message)))
}

fn apply_batch_props(host: &mut Host<'_>, node: &JsString, props: &JsValue) -> R<()> {
    let number = |key: &str| args::num(props, key);
    let text = |key: &str| args::text(props, key);
    if let Some(spacing) = number("spacing") {
        host.set(node, "itemSpacing", &V::Num(spacing))?;
    }
    if let Some(padding) = number("padding") {
        for prop in ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"] {
            host.set(node, prop, &V::Num(padding))?;
        }
    }
    if let Some(horizontal) = number("padding_horizontal") {
        host.set(node, "paddingLeft", &V::Num(horizontal))?;
        host.set(node, "paddingRight", &V::Num(horizontal))?;
    }
    if let Some(vertical) = number("padding_vertical") {
        host.set(node, "paddingTop", &V::Num(vertical))?;
        host.set(node, "paddingBottom", &V::Num(vertical))?;
    }
    for (key, prop) in [
        ("align", "primaryAxisAlignItems"),
        ("counter_align", "counterAxisAlignItems"),
        ("sizing_horizontal", "layoutSizingHorizontal"),
        ("sizing_vertical", "layoutSizingVertical"),
    ] {
        if let Some(value) = text(key) {
            host.set(node, prop, &V::Str(value))?;
        }
    }
    if let Some(grow) = number("grow") {
        host.set(node, "layoutGrow", &V::Num(grow))?;
    }
    if let Some(name) = text("name") {
        host.set(node, "name", &V::Str(name))?;
    }
    if let Some(visible) = args::boolean(props, "visible") {
        host.set(node, "visible", &V::Bool(visible))?;
    }
    if let Some(radius) = number("corner_radius") {
        host.set(node, "cornerRadius", &V::Num(radius))?;
    }
    if let Some(opacity) = number("opacity") {
        host.set(node, "opacity", &V::Num(opacity))?;
    }
    for (key, prop) in [
        ("auto_resize", "textAutoResize"),
        ("direction", "layoutMode"),
        ("overflow_direction", "overflowDirection"),
        ("scroll_behavior", "scrollBehavior"),
    ] {
        if let Some(value) = text(key) {
            host.set(node, prop, &V::Str(value))?;
        }
    }
    Ok(())
}

pub fn batch_update(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let operations = args::raw(input, "operations")
        .cloned()
        .unwrap_or(JsValue::Undefined);
    let ops = match parse_operations(&operations) {
        Ok(ops) => ops,
        Err(error) => return Ok(error),
    };
    // Find every layer before writing, so a missing one leaves the document untouched.
    let mut targets = Vec::new();
    for (id, props) in ops {
        let Some(node) = host.node_by_id(&id)? else {
            return Ok(not_found(&id));
        };
        host.fresh()?;
        let is_page = host.g.node(&id).is_some_and(
            |n| matches!(value::node_object(n).get("type"), V::Str(t) if t == units("CANVAS")),
        );
        let has = |key: &str| matches!(&props, JsValue::Object(o) if o.contains_key(key));
        if is_page && LAYOUT_PROPS.iter().any(|key| has(key)) {
            let mut message =
                units("A page cannot hold auto layout. Set it on a frame inside the page (");
            message.extend(&id.0);
            message.extend(units(")."));
            return Ok(obj(vec![("error", V::Str(message))]));
        }
        if has("overflow_direction")
            && let Some(refusal) = scroll_refusal(host, &node)?
        {
            return Ok(obj(vec![("error", refusal)]));
        }
        targets.push((node, props));
    }
    let mut results = Vec::new();
    for (node, props) in &targets {
        apply_batch_props(host, node, props)?;
        let updated: Vec<V> = match props {
            JsValue::Object(o) => o.keys().map(|k| V::Str(k.to_vec())).collect(),
            _ => Vec::new(),
        };
        if !updated.is_empty() {
            let id = host.get(node, "id")?;
            results.push(obj(vec![("id", id), ("updated", V::Arr(updated))]));
        }
    }
    let mut out = vec![("updated", V::Num(results.len() as f64))];
    if !results.is_empty() {
        out.push(("results", V::Arr(results)));
    }
    Ok(obj(out))
}
