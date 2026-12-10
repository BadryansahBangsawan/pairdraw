//! OkHCL payloads kept in a node's plugin data: the node-taking exports of `color/okhcl.ts`
//! (slice S5).

use js_value::JsValue;

use super::GraphResult;
use super::plugin_data::schema::{self, Obj, member};
use super::plugin_data::{fields, read_all_plugin_data, with_all_plugin_data};
use crate::types::{PluginDataEntry, SceneNode};

fn okhcl_color(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("h", schema::any_number)?
        .req("c", schema::any_number)?
        .req("l", schema::any_number)?
        .opt_or_undefined("a", schema::any_number)?
        .end()
}

/// `okhclSchema` (plugin-data/fields.ts:134).
pub fn okhcl_schema(value: &JsValue) -> Option<JsValue> {
    Obj::new(value)?
        .req("version", |v| {
            matches!(v, JsValue::Number(n) if *n == 1.0).then(|| v.clone())
        })?
        .req("kind", |v| schema::picklist(v, &["fill", "stroke"]))?
        .req("index", schema::any_number)?
        .req("color", okhcl_color)?
        .end()
}

/// `getNodeOkHCLPayloads(node)` (okhcl.ts:183).
pub fn get_node_okhcl_payloads(node: &SceneNode) -> Vec<JsValue> {
    read_all_plugin_data(node.plugin_data.value().map(Vec::as_slice), &fields::OKHCL)
}

fn is_paint(payload: &JsValue, kind: &str, index: f64) -> bool {
    matches!(member(payload, "kind"), Some(JsValue::String(k)) if kind.encode_utf16().eq(k.iter().copied()))
        && matches!(member(payload, "index"), Some(JsValue::Number(i)) if *i == index)
}

/// `clearNodeFillOkHCL` / `clearNodeStrokeOkHCL` (okhcl.ts:175, :179): the plugin data without
/// paint `index`'s payload (`withOkHCLPayload` without a color, okhcl.ts:118).
pub fn clear_node_okhcl(
    node: &SceneNode,
    kind: &str,
    index: f64,
) -> GraphResult<Vec<PluginDataEntry>> {
    let payloads: Vec<JsValue> = get_node_okhcl_payloads(node)
        .into_iter()
        .filter(|payload| !is_paint(payload, kind, index))
        .collect();
    with_all_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &fields::OKHCL,
        &payloads,
    )
}

/// `getFillOkHCL` / `getStrokeOkHCL` (okhcl.ts:187, :195): the payload of paint `index`.
pub fn get_paint_okhcl(node: &SceneNode, kind: &str, index: f64) -> Option<JsValue> {
    get_node_okhcl_payloads(node)
        .into_iter()
        .find(|payload| is_paint(payload, kind, index))
}
