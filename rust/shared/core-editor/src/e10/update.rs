//! The `update_node` tool (`tools/modify/update.ts`): several property edits to one layer, each
//! written the way the TypeScript writes it (through the proxy, or straight to the graph).

use js_value::JsValue;
use scene_graph::scene::shared_styles::style_detachment_changes;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use super::json::not_found;
use crate::R;
use crate::e8::value::{self, V, obj, units};

fn same(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Num(x), V::Num(y)) => x == y,
        (V::Str(x), V::Str(y)) => x == y,
        (V::Bool(x), V::Bool(y)) => x == y,
        (V::Undef, V::Undef) | (V::Null, V::Null) => true,
        _ => false,
    }
}

const SIZING: [&str; 5] = [
    "width",
    "height",
    "layoutSizingHorizontal",
    "layoutSizingVertical",
    "textAutoResize",
];

fn sizing(host: &mut Host<'_>, id: &JsString) -> R<Vec<V>> {
    SIZING.iter().map(|prop| host.get(id, prop)).collect()
}

/// `resized(node, width, height)`: the resize, and the names of what it changed.
fn resized(
    host: &mut Host<'_>,
    id: &JsString,
    width: Option<f64>,
    height: Option<f64>,
) -> R<Vec<V>> {
    let width = match width {
        Some(w) => V::Num(w),
        None => host.get(id, "width")?,
    };
    let height = match height {
        Some(h) => V::Num(h),
        None => host.get(id, "height")?,
    };
    let before = sizing(host, id)?;
    host.call(id, "resize", &[width, height])?;
    let after = sizing(host, id)?;
    let mut changed = Vec::new();
    if !same(&after[0], &before[0]) || !same(&after[1], &before[1]) {
        changed.push(V::Str(units("size")));
    }
    for index in 2..5 {
        if !same(&after[index], &before[index]) {
            changed.push(V::Str(units(SIZING[index])));
        }
    }
    Ok(changed)
}

fn push(updated: &mut Vec<V>, name: &str) {
    updated.push(V::Str(units(name)));
}

fn has(input: &JsValue, key: &str) -> bool {
    args::raw(input, key).is_some()
}

/// `figma.graph.updateNode(id, {field: value})`.
fn update_graph(host: &mut Host<'_>, id: &JsString, field: &str, value: V) -> R<()> {
    host.fresh()?;
    let patch = value::to_patch(&obj(vec![(field, value)]))?;
    host.g.update_node(id, patch)
}

/// `editTypography(changes)`: written to the layer directly, leaving its text style.
fn edit_typography(host: &mut Host<'_>, id: &JsString, field: &str, value: V) -> R<()> {
    host.fresh()?;
    let changes = value::to_patch(&obj(vec![(field, value)]))?;
    let Some(node) = host.g.node(id) else {
        return Ok(());
    };
    let detached = style_detachment_changes(node, &changes);
    host.g.update_node(id, detached)
}

pub fn update_node(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.fresh()?;
    crate::assert_node_editable(host.g, &id)?;
    // Refused before anything is written, so the call changes all or nothing.
    if has(input, "overflow_direction") {
        if let Some(refusal) = super::modify::scroll_refusal(host, &node)? {
            return Ok(obj(vec![("error", refusal)]));
        }
    } else if has(input, "boolean_operation") {
        let kind = host.get(&node, "type")?;
        if !matches!(&kind, V::Str(t) if *t == units("BOOLEAN_OPERATION")) {
            let name = host.get(&node, "name")?;
            let mut message = units("Only a boolean operation has boolean_operation; ");
            message.extend(units(&kind.js_string()));
            message.extend(units(" \""));
            message.extend(units(&name.js_string()));
            message.extend(units("\" does not."));
            return Ok(obj(vec![("error", V::Str(message))]));
        }
    }
    let mut updated: Vec<V> = Vec::new();
    if let Some(x) = args::num(input, "x") {
        host.set(&node, "x", &V::Num(x))?;
        push(&mut updated, "x");
    }
    if let Some(y) = args::num(input, "y") {
        host.set(&node, "y", &V::Num(y))?;
        push(&mut updated, "y");
    }
    let (width, height) = (args::num(input, "width"), args::num(input, "height"));
    if width.is_some() || height.is_some() {
        updated.extend(resized(host, &node, width, height)?);
    }
    if let Some(opacity) = args::num(input, "opacity") {
        host.set(&node, "opacity", &V::Num(opacity))?;
        push(&mut updated, "opacity");
    }
    if let Some(radius) = args::num(input, "corner_radius") {
        host.set(&node, "cornerRadius", &V::Num(radius))?;
        push(&mut updated, "cornerRadius");
    }
    if let Some(visible) = args::boolean(input, "visible") {
        host.set(&node, "visible", &V::Bool(visible))?;
        push(&mut updated, "visible");
    }
    if let Some(name) = args::text(input, "name") {
        host.set(&node, "name", &V::Str(name))?;
        push(&mut updated, "name");
    }
    if let Some(text) = args::text(input, "text") {
        update_graph(host, &node, "text", V::Str(text))?;
        push(&mut updated, "text");
    }
    if let Some(direction) = args::text(input, "text_direction") {
        update_graph(host, &node, "textDirection", V::Str(direction))?;
        push(&mut updated, "textDirection");
    }
    if let Some(direction) = args::text(input, "flow_direction") {
        update_graph(host, &node, "layoutDirection", V::Str(direction))?;
        push(&mut updated, "layoutDirection");
    }
    if let Some(size) = args::num(input, "font_size") {
        edit_typography(host, &node, "fontSize", V::Num(size))?;
        push(&mut updated, "fontSize");
    }
    if let Some(weight) = args::num(input, "font_weight") {
        edit_typography(host, &node, "fontWeight", V::Num(weight))?;
        push(&mut updated, "fontWeight");
    }
    for (key, prop) in [
        ("overflow_direction", "overflowDirection"),
        ("scroll_behavior", "scrollBehavior"),
        ("boolean_operation", "booleanOperation"),
    ] {
        if let Some(value) = args::text(input, key) {
            host.set(&node, prop, &V::Str(value))?;
            push(&mut updated, prop);
        }
    }
    Ok(obj(vec![
        ("id", V::Str(id.0.clone())),
        ("updated", V::Arr(updated)),
    ]))
}
