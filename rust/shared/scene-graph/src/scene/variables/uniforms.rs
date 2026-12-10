//! Shader uniform bindings (`bindVariable`'s uniform branch, index.ts:482): a binding such as
//! `fills/0/uniforms/speed` is stored with the shader entry of the paint it names
//! (`shaders/model.ts`), not in `boundVariables`.

use js_value::{JsObject, JsValue};

use super::super::plugin_data::{fields, read_all_plugin_data, with_all_plugin_data};
use super::super::{Graph, GraphResult};
use super::paints::PaintList;
use crate::types::{Field, FillType, JsString, NodeField, NodePatch, PluginDataEntry, Slot};

/// `uniformBindingTarget(field)` (fields.ts:138): the list, index and uniform name.
pub(super) fn uniform_binding_target(field: &str) -> Option<(PaintList, f64, &str)> {
    if !super::is_uniform_binding(field) {
        return None;
    }
    let (list, rest) = field.split_once('/')?;
    let (digits, tail) = rest.split_once('/')?;
    let name = tail.strip_prefix("uniforms/")?;
    let list = if list == "fills" {
        PaintList::Fills
    } else {
        PaintList::Strokes
    };
    Some((list, digits.parse::<f64>().unwrap_or(f64::NAN), name))
}

/// The image a paint shows: an image paint's truthy `imageHash`.
fn shown_image(type_: FillType, image_hash: &Field<JsString>) -> Option<Vec<u16>> {
    match image_hash {
        Field::Value(image) if type_.as_str() == "IMAGE" && !image.0.is_empty() => {
            Some(image.0.clone())
        }
        _ => None,
    }
}

/// `shaderOfPaint(node, paint)` (model.ts:24): the first shader entry drawn by the image a
/// paint shows.
fn shader_of_paint(entries: Option<&[PluginDataEntry]>, image: &[u16]) -> Option<JsObject> {
    read_all_plugin_data(entries, &fields::SHADER)
        .into_iter()
        .find_map(|shader| match shader {
            JsValue::Object(object) if image_of(&object) == Some(image) => Some(object),
            _ => None,
        })
}

fn image_of(shader: &JsObject) -> Option<&[u16]> {
    match shader.get("image") {
        Some(JsValue::String(image)) => Some(image),
        _ => None,
    }
}

/// `withShaderPaints(node, paints, shaders)` (model.ts:41): the entries with `shader` set by its
/// image, keeping only shaders an image paint of `paints` shows.
fn with_shader_paints(
    entries: Option<&[PluginDataEntry]>,
    shown: &[Option<Vec<u16>>],
    shader: JsObject,
) -> GraphResult<Vec<PluginDataEntry>> {
    let shown: Vec<&[u16]> = shown.iter().flatten().map(Vec::as_slice).collect();
    let mut by_image: Vec<(Option<Vec<u16>>, JsValue)> = Vec::new();
    let mut put = |value: JsValue| {
        let key = match &value {
            JsValue::Object(object) => image_of(object).map(<[u16]>::to_vec),
            _ => None,
        };
        match by_image.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => by_image.push((key, value)),
        }
    };
    for value in read_all_plugin_data(entries, &fields::SHADER) {
        put(value);
    }
    put(JsValue::Object(shader));
    let kept: Vec<JsValue> = by_image
        .into_iter()
        .filter(|(key, _)| key.as_deref().is_some_and(|k| shown.contains(&k)))
        .map(|(_, value)| value)
        .collect();
    with_all_plugin_data(entries, &fields::SHADER, &kept)
}

impl Graph {
    /// The uniform branch of `bindVariable` (index.ts:482), after the field and type checks: a
    /// source shader on the paint records the binding; either way the layer reports a change.
    pub(super) fn bind_uniform(
        &mut self,
        node_id: &JsString,
        list: PaintList,
        index: f64,
        name: &str,
        variable_id: &JsString,
    ) -> GraphResult<()> {
        let Some(node) = self.nodes.get(node_id) else {
            return Ok(());
        };
        let paints: Option<Vec<Option<Vec<u16>>>> = match list {
            PaintList::Fills => node.fills.value().map(|paints| {
                paints
                    .iter()
                    .map(|p| shown_image(p.type_, &p.image_hash))
                    .collect()
            }),
            PaintList::Strokes => node.strokes.value().map(|paints| {
                paints
                    .iter()
                    .map(|p| shown_image(p.type_, &p.image_hash))
                    .collect()
            }),
        };
        let Some(paints) = paints else {
            return Err("TypeError: Cannot read properties of undefined (reading 'length')".into());
        };
        #[expect(clippy::cast_precision_loss, reason = "a paint count")]
        let length = paints.len() as f64;
        if index >= length {
            return Err(format!(
                "Error: Index {} out of range for {} (length {})",
                js_json::number_to_string(index),
                list.as_str(),
                paints.len()
            ));
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole index below the paint count"
        )]
        let image = paints.get(index as usize).cloned().flatten();
        let entries = node.plugin_data.value().map(Vec::as_slice);
        let shader = image.and_then(|image| shader_of_paint(entries, &image));
        if let Some(mut shader) = shader.filter(|s| s.contains_key("source")) {
            let mut bindings = match shader.get("uniformBindings") {
                Some(JsValue::Object(bindings)) => bindings.clone(),
                _ => JsObject::new(),
            };
            bindings.insert(name, JsValue::String(variable_id.0.clone()));
            shader.insert("uniformBindings", JsValue::Object(bindings));
            let next = with_shader_paints(entries, &paints, shader)?;
            if let Some(node) = self.nodes.get_mut(node_id) {
                node.plugin_data = Field::Value(next);
            }
        }
        // The TS writes the plugin data before `willChangeNode`, so the "before" image holds it.
        self.will_change_node(node_id)?;
        let Some(node) = self.nodes.get(node_id) else {
            return Ok(());
        };
        let plugin_data = match &node.plugin_data {
            Field::Value(entries) => Slot::Value(entries.clone()),
            Field::Absent | Field::Undefined => Slot::Undefined,
        };
        let patch = NodePatch(vec![
            NodeField::Plugindata(plugin_data),
            NodeField::Boundvariables(Slot::Value(
                node.bound_variables.value().cloned().unwrap_or_default(),
            )),
            NodeField::Variablebindingscales(Slot::Value(
                node.variable_binding_scales
                    .value()
                    .cloned()
                    .unwrap_or_default(),
            )),
        ]);
        self.emit(super::super::NodeEvent::Updated(node_id.clone(), patch))
    }
}
