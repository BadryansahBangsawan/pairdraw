//! Op argument readers shared by the export ops: the nodes, styles and names a script passes.

use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode, spell_units};
use sg_script::Op;
use sg_script::read::{field, invalid, text};

pub type R<T> = Result<T, String>;

/// `requireNode(graph, id)`.
pub fn node_named<'a>(g: &'a Graph, id: &JsString) -> R<&'a SceneNode> {
    g.node(id)
        .ok_or_else(|| invalid(format!("unknown node \"{}\"", spell_units(&id.0))))
}

/// `requireNode(graph, text(op, key))`.
pub fn node<'a>(g: &'a Graph, op: Op<'_>, key: &str) -> R<&'a SceneNode> {
    node_named(g, &text(op, key)?)
}

/// `optionalNode(graph, op, key)`: missing or null reads as no node.
pub fn optional_node<'a>(g: &'a Graph, op: Op<'_>, key: &str) -> R<Option<&'a SceneNode>> {
    match field(op, key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(id)) => node_named(g, &JsString(id.clone())).map(Some),
        Some(_) => Err(invalid(format!("\"{key}\" must be a string"))),
    }
}

/// `styleOf(op)`: the `style` object, whose values are all text.
pub fn style(op: Op<'_>) -> R<JsObject> {
    let mut style = JsObject::new();
    match field(op, "style") {
        None => {}
        Some(Json::Obj(entries)) => {
            for (key, value) in entries {
                let Json::Str(text) = value else {
                    return Err(invalid("\"style\" values must be text"));
                };
                style.insert(key, JsValue::String(text.clone()));
            }
        }
        Some(_) => return Err(invalid("\"style\" must be an object")),
    }
    Ok(style)
}

/// `style[key] = text`.
pub fn set(style: &mut JsObject, key: &str, value: String) {
    style.insert(key, JsValue::string(&value));
}

/// The number a field holds, NaN where TS reads `undefined`.
pub fn number(field: &scene_graph::types::Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}
