//! The create tools of `tools/create/basic.ts`: a shape, a page and a slice, each built through
//! the Figma API and answered with the new layer's summary.

use js_value::JsValue;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use super::json::node_summary;
use crate::R;
use crate::e8::value::{V, obj};

/// The layer `parent_id` names, or `None` for no parent (an empty id is no parent either).
fn parent_of(host: &mut Host<'_>, input: &JsValue) -> R<Option<JsString>> {
    match args::text(input, "parent_id").filter(|id| !id.is_empty()) {
        Some(id) => host.node_by_id(&JsString(id)),
        None => Ok(None),
    }
}

/// `prepareSlotInsertion(figma.graph, parent.id, method)`: refused before anything is created.
fn prepare(host: &mut Host<'_>, parent: &JsString, method: &str) -> R<()> {
    host.fresh()?;
    host.g.assert_child_placement(parent, method)?;
    Ok(())
}

/// Places a new layer as the tools do: position, size, then under its parent.
fn place(host: &mut Host<'_>, node: &JsString, input: &JsValue) -> R<()> {
    let number = |key: &str| V::Num(args::num(input, key).unwrap_or_default());
    host.set(node, "x", &number("x"))?;
    host.set(node, "y", &number("y"))?;
    host.call(node, "resize", &[number("width"), number("height")])?;
    Ok(())
}

fn created(host: &mut Host<'_>, method: &str) -> R<JsString> {
    match host.api_call(method, &[])? {
        V::Node(id) => Ok(id),
        _ => Err(format!("TypeError: {method} did not make a layer")),
    }
}

fn append(host: &mut Host<'_>, parent: Option<&JsString>, node: &JsString) -> R<()> {
    if let Some(parent) = parent {
        host.call(parent, "appendChild", &[V::Node(node.clone())])?;
    }
    Ok(())
}

pub fn create_shape(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let parent = parent_of(host, input)?;
    if let Some(parent) = &parent {
        prepare(host, parent, "create_shape")?;
    }
    let kind = args::text(input, "type").unwrap_or_default();
    let method = match String::from_utf16_lossy(&kind).as_str() {
        "FRAME" => "createFrame",
        "RECTANGLE" => "createRectangle",
        "ELLIPSE" => "createEllipse",
        "TEXT" => "createText",
        "LINE" => "createLine",
        "STAR" => "createStar",
        "POLYGON" => "createPolygon",
        _ => "createSection",
    };
    let node = created(host, method)?;
    place(host, &node, input)?;
    if let Some(name) = args::text(input, "name").filter(|name| !name.is_empty()) {
        host.set(&node, "name", &V::Str(name))?;
    }
    append(host, parent.as_ref(), &node)?;
    node_summary(host, &node)
}

pub fn create_page(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let page = created(host, "createPage")?;
    let name = args::text(input, "name").unwrap_or_default();
    host.set(&page, "name", &V::Str(name.clone()))?;
    let id = host.get(&page, "id")?;
    Ok(obj(vec![("id", id), ("name", V::Str(name))]))
}

pub fn create_slice(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let parent = parent_of(host, input)?;
    if let Some(parent) = &parent {
        prepare(host, parent, "create_slice")?;
    }
    let node = created(host, "createSlice")?;
    place(host, &node, input)?;
    let name = args::text(input, "name").unwrap_or_else(|| "Slice".encode_utf16().collect());
    host.set(&node, "name", &V::Str(name))?;
    append(host, parent.as_ref(), &node)?;
    node_summary(host, &node)
}

/// One end of `create_connector` as the plugin API takes it (`endpoint` in `create/connector.ts`).
fn connector_end(input: &JsValue, key: &str, straight: bool) -> V {
    let end = args::raw(input, key).cloned().unwrap_or(JsValue::Undefined);
    let field = |name: &str| -> Option<&JsValue> {
        match &end {
            JsValue::Object(object) => object
                .get(name)
                .filter(|value| !matches!(value, JsValue::Undefined)),
            _ => None,
        }
    };
    let text = |name: &str| match field(name) {
        Some(JsValue::String(units)) => Some(units.clone()),
        _ => None,
    };
    let number = |name: &str| match field(name) {
        Some(JsValue::Number(n)) => *n,
        _ => 0.0,
    };
    match text("id").filter(|id| !id.is_empty()) {
        Some(id) => {
            let magnet = text("magnet").unwrap_or_else(|| {
                crate::e8::value::units(if straight { "CENTER" } else { "AUTO" })
            });
            obj(vec![
                ("endpointNodeId", V::Str(id)),
                ("magnet", V::Str(magnet)),
            ])
        }
        None => obj(vec![(
            "position",
            obj(vec![("x", V::Num(number("x"))), ("y", V::Num(number("y")))]),
        )]),
    }
}

pub fn create_connector(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let connector = created(host, "createConnector")?;
    let line_type = args::text(input, "line_type").filter(|t| !t.is_empty());
    let straight = line_type
        .as_ref()
        .is_some_and(|t| *t == crate::e8::value::units("STRAIGHT"));
    if let Some(line_type) = line_type {
        host.set(&connector, "connectorLineType", &V::Str(line_type))?;
    }
    host.set(
        &connector,
        "connectorStart",
        &connector_end(input, "start", straight),
    )?;
    host.set(
        &connector,
        "connectorEnd",
        &connector_end(input, "end", straight),
    )?;
    if let Some(cap) = args::text(input, "start_cap").filter(|t| !t.is_empty()) {
        host.set(&connector, "connectorStartStrokeCap", &V::Str(cap))?;
    }
    if let Some(cap) = args::text(input, "end_cap").filter(|t| !t.is_empty()) {
        host.set(&connector, "connectorEndStrokeCap", &V::Str(cap))?;
    }
    if let Some(label) = args::text(input, "label").filter(|t| !t.is_empty()) {
        match host.get(&connector, "text")? {
            V::Node(text) => host.set(&text, "characters", &V::Str(label))?,
            other => {
                return Err(format!(
                    "TypeError: Cannot set properties of {} (setting 'characters')",
                    other.js_string()
                ));
            }
        }
    }
    if let Some(name) = args::text(input, "name").filter(|t| !t.is_empty()) {
        host.set(&connector, "name", &V::Str(name))?;
    }
    node_summary(host, &connector)
}
