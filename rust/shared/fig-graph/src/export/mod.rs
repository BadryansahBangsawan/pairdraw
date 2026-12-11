//! `.fig` Kiwi export path (`sceneNodeToKiwi`, `sceneNodeToKiwiWithContext`, and sub-serializers).

pub mod context;
pub mod generated;
pub mod layout;
pub mod node;
pub mod overrides;
pub mod prototype;
pub mod replaced;
pub mod text;

use js_value::JsObject;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, PluginDataEntry, SceneNode};

use crate::guid::Guid;
pub use context::{SceneNodeToKiwiContext, SceneNodeToKiwiOptions};
pub use node::{map_to_figma_type, overridable_node_fields, scene_node_to_kiwi_with_context};

pub struct SceneNodeToKiwiResult {
    pub records: Vec<JsObject>,
    pub next_local_id: f64,
    pub blobs: Vec<Vec<u8>>,
    pub slot_content_records: Option<Vec<JsObject>>,
    /// `pluginData` written onto live graph nodes during the export; apply it with
    /// `Graph::assign_in_place`.
    pub live_plugin_data: Vec<(JsString, Vec<PluginDataEntry>)>,
}

/// Port of `sceneNodeToKiwi` (`packages/fig/src/node-change/serialize.ts:703`).
pub fn scene_node_to_kiwi(
    node: &SceneNode,
    parent_guid: Guid,
    child_index: usize,
    mut local_id_counter: f64,
    graph: &Graph,
    blobs: Vec<Vec<u8>>,
    options: SceneNodeToKiwiOptions,
) -> Result<SceneNodeToKiwiResult, String> {
    let mut ctx = SceneNodeToKiwiContext::new(graph, blobs, options);
    let records = scene_node_to_kiwi_with_context(
        node,
        parent_guid,
        child_index,
        &mut local_id_counter,
        &mut ctx,
    )?;
    Ok(SceneNodeToKiwiResult {
        records,
        next_local_id: local_id_counter,
        blobs: ctx.blobs,
        slot_content_records: ctx.slot_content_records,
        live_plugin_data: ctx.live_plugin_data,
    })
}
