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

/// An OkHCL color as `{ h, c, l, a? }`.
#[derive(Clone, Copy, Debug)]
pub struct OkHcl {
    pub h: f64,
    pub c: f64,
    pub l: f64,
    pub a: Option<f64>,
}

/// `clampUnit(value)` (okhcl.ts:33); NaN stays NaN.
fn clamp_unit(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

impl OkHcl {
    /// `normalizeOkHCLColor(color)` (okhcl.ts:44).
    pub fn normalized(self) -> OkHcl {
        let hue = self.h % 360.0;
        OkHcl {
            h: if hue < 0.0 { hue + 360.0 } else { hue },
            c: super::coordinate::js_max(0.0, self.c),
            l: clamp_unit(self.l),
            a: Some(clamp_unit(self.a.unwrap_or(1.0))),
        }
    }

    /// The color as a JavaScript object, `a` left out when absent.
    pub fn to_js(self) -> JsValue {
        let mut object = js_value::JsObject::new();
        object.insert("h", JsValue::Number(self.h));
        object.insert("c", JsValue::Number(self.c));
        object.insert("l", JsValue::Number(self.l));
        if let Some(a) = self.a {
            object.insert("a", JsValue::Number(a));
        }
        JsValue::Object(object)
    }
}

/// The paint's new color and its plugin data, from `setNodeFillOkHCL` / `setNodeStrokeOkHCL`
/// (okhcl.ts:131, :153); `to_rgba` is `okhclToRGBA` in the caller's color space.
pub struct OkHclPaint {
    pub color: crate::types::Color,
    pub plugin_data: Vec<PluginDataEntry>,
}

/// `setNodeFillOkHCL` / `setNodeStrokeOkHCL` (okhcl.ts:131, :153) up to the paint list, which
/// the caller rebuilds with the color: the bounds check, the conversion, then the payload.
pub fn set_node_okhcl(
    node: &SceneNode,
    kind: &str,
    paints: usize,
    index: f64,
    color: OkHcl,
    to_rgba: &mut dyn FnMut(OkHcl) -> GraphResult<crate::types::Color>,
) -> GraphResult<OkHclPaint> {
    if index < 0.0 || index >= paints as f64 {
        let label = if kind == "fill" { "Fill" } else { "Stroke" };
        return Err(format!(
            "Error: {label} {} not found",
            js_json::number_to_string(index)
        ));
    }
    let rgba = to_rgba(color)?;
    let mut payloads: Vec<JsValue> = get_node_okhcl_payloads(node)
        .into_iter()
        .filter(|payload| !is_paint(payload, kind, index))
        .collect();
    let mut payload = js_value::JsObject::new();
    payload.insert("version", JsValue::Number(1.0));
    payload.insert("kind", JsValue::String(kind.encode_utf16().collect()));
    payload.insert("index", JsValue::Number(index));
    payload.insert("color", color.normalized().to_js());
    payloads.push(JsValue::Object(payload));
    let plugin_data = with_all_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &fields::OKHCL,
        &payloads,
    )?;
    Ok(OkHclPaint {
        color: rgba,
        plugin_data,
    })
}
