//! `applyReplacedLayersPluginData` (`node-change/export/replaced-layers.ts`): the layers an
//! instance shows in place of its component's, written onto its record as plugin data, since a
//! Figma instance holds only overrides of its component's layers.

use std::cell::RefCell;

use indexmap::IndexSet;
use js_value::{JsObject, JsValue};
use scene_graph::scene::plugin_data::with_plugin_data;
use scene_graph::types::{Field, JsString, NodeType, SceneNode};

use crate::export::context::{SceneNodeToKiwiContext, resolve_instance_guid};
use crate::export::node::scene_node_to_kiwi_with_context;
use crate::geometry::{definition_source, instance_export_address};
use crate::guid::{Guid, guid_to_string};
use crate::replaced_layers::REPLACED_LAYERS;

thread_local! {
    static ENCODER: RefCell<Option<kiwi::Encoder>> = const { RefCell::new(None) };
}

/// `getCompiledSchema().encodeMessage(message)` over the schema Pairdraw writes with.
fn encode_message(message: &JsValue) -> Result<Vec<u8>, String> {
    ENCODER.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            let schema = fig_kiwi::write::default_schema()?;
            *cell = Some(kiwi::Encoder::new(&schema)?);
        }
        match cell.as_ref() {
            Some(encoder) => encoder.encode("Message", message),
            None => Err("Error: no encoder".to_owned()),
        }
    })
}

/// `fromUint8Array(bytes)` of js-base64: standard alphabet, padded.
pub fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(char::from(ALPHABET[(n >> 18) as usize & 63]));
        out.push(char::from(ALPHABET[(n >> 12) as usize & 63]));
        out.push(if chunk.len() > 1 {
            char::from(ALPHABET[(n >> 6) as usize & 63])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(ALPHABET[n as usize & 63])
        } else {
            '='
        });
    }
    out
}

/// The replaced layers in an instance, nested instances' included, outside other replaced layers.
fn replaced_layers(ctx: &SceneNodeToKiwiContext<'_>, instance: &JsString) -> Vec<JsString> {
    let mut found = Vec::new();
    let mut seen = IndexSet::new();
    visit(ctx, instance, &mut found, &mut seen);
    found
}

fn visit(
    ctx: &SceneNodeToKiwiContext<'_>,
    node: &JsString,
    found: &mut Vec<JsString>,
    seen: &mut IndexSet<JsString>,
) {
    for child in ctx.graph.get_children(node) {
        if ctx.graph.is_replaced_layer(&child) {
            found.push(child);
        } else if !ctx.graph.shows_replaced_layer(&child) && seen.insert(child.clone()) {
            visit(ctx, &child, found, seen);
        }
    }
}

/// The GUID path of the component layer a replaced layer replaces, as an override would address it.
fn replaced_layer_path(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    instance: &SceneNode,
    layer: &JsString,
    counter: &mut f64,
) -> Option<Vec<String>> {
    let owner_id = ctx.graph.owning_instance(layer)?;
    let replaced = ctx.graph.replaced_component_layer_id(layer)?;
    let instance_id = instance.id.value().cloned().unwrap_or_default();
    let mut path: Vec<Guid> = if owner_id == instance_id {
        Vec::new()
    } else {
        let owner = ctx.graph.node(&owner_id)?;
        let ids = RefCell::new(Vec::<JsString>::new());
        instance_export_address(ctx.graph, instance, owner, &|id| {
            ids.borrow_mut().push(id.clone());
            Some(Guid {
                session_id: 0.0,
                local_id: 0.0,
            })
        })?;
        let mut guids = Vec::new();
        for id in ids.into_inner() {
            guids.push(resolve_instance_guid(ctx, &id, counter)?);
        }
        guids
    };
    let definition = definition_source(ctx.graph, Some(&replaced))?;
    path.push(resolve_instance_guid(ctx, &definition, counter)?);
    Some(path.iter().map(guid_to_string).collect())
}

pub fn apply_replaced_layers_plugin_data(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &mut SceneNode,
    counter: &mut f64,
) -> Result<(), String> {
    if node.type_.value().copied() != Some(NodeType::Instance) {
        return Ok(());
    }
    let node_id = node.id.value().cloned().unwrap_or_default();
    let images = JsValue::Map(
        ctx.graph
            .images
            .iter()
            .map(|(name, bytes)| {
                (
                    JsValue::String(name.0.clone()),
                    JsValue::Bytes(bytes.clone()),
                )
            })
            .collect(),
    );
    let mut stored: Vec<JsValue> = Vec::new();
    for layer in replaced_layers(ctx, &node_id) {
        let Some(path) = replaced_layer_path(ctx, node, &layer, counter) else {
            continue;
        };
        let Some(layer_node) = ctx.graph.node(&layer).cloned() else {
            continue;
        };
        let (write_children, slots) = (ctx.write_children, ctx.slot_content_records.take());
        ctx.write_children = Some(true);
        let records = scene_node_to_kiwi_with_context(
            &layer_node,
            Guid {
                session_id: 0.0,
                local_id: 0.0,
            },
            0,
            counter,
            ctx,
        );
        ctx.write_children = write_children;
        ctx.slot_content_records = slots;
        let mut records = records?;
        // Images go into the file under Figma's names (`nameImagesForFigma`).
        fig_image_walk::rename::name_images_in_records(&mut records, &images)?;
        let message = JsValue::Object(
            [
                ("type", JsValue::string("NODE_CHANGES")),
                (
                    "nodeChanges",
                    JsValue::Array(records.into_iter().map(JsValue::Object).collect()),
                ),
            ]
            .into_iter()
            .collect::<JsObject>(),
        );
        let bytes = encode_message(&message)?;
        let entry: JsObject = [
            (
                "path",
                JsValue::Array(path.iter().map(|p| JsValue::string(p)).collect()),
            ),
            ("records", JsValue::string(&base64_encode(&bytes))),
        ]
        .into_iter()
        .collect();
        stored.push(JsValue::Object(entry));
    }
    let value = (!stored.is_empty()).then_some(JsValue::Array(stored));
    let updated = with_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &REPLACED_LAYERS,
        value.as_ref(),
    )?;
    node.plugin_data = Field::Value(updated);
    Ok(())
}
