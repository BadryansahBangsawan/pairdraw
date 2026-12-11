//! The Rust port of `packages/fig/src/node-change/plugin-data.ts`: effect binding positions, and
//! plugin data and relaunch data between `.fig` records and the scene graph.
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads,
//! `Object.entries` and `.map` do to them, so a malformed record fails, or passes through, where
//! the original does.

#![forbid(unsafe_code)]

// The port lives in the shared `fig-import` crate beside `nodeChangeToProps`.
use serde_json::Value;

pub fn remap_effect_bindings(bindings: Value, effects: Value) -> Result<Value, String> {
    fig_import::plugin_data_io::remap_effect_bindings(bindings, effects)
}

pub fn remap_effect_bindings_to_raw(bindings: Value, effects: Value) -> Result<Value, String> {
    fig_import::plugin_data_io::remap_effect_bindings_to_raw(bindings, effects)
}

pub fn extract_plugin_data(nc: Value) -> Result<Vec<Value>, String> {
    fig_import::plugin_data_io::extract_plugin_data(nc)
}

pub fn extract_plugin_relaunch_data(nc: Value) -> Result<Vec<Value>, String> {
    fig_import::plugin_data_io::extract_plugin_relaunch_data(nc)
}

pub fn merge_plugin_data(plugin_data: Value) -> Result<Vec<Value>, String> {
    fig_import::plugin_data_io::merge_plugin_data(plugin_data)
}

pub fn serialize_plugin_relaunch_data(entries: Value) -> Result<Vec<Value>, String> {
    fig_import::plugin_data_io::serialize_plugin_relaunch_data(entries)
}

pub fn apply_text_path_box_plugin_data(
    node: &mut Value,
    saved_in_figma_box: bool,
) -> Result<(), String> {
    fig_import::plugin_data_keep::apply_text_path_box_plugin_data(node, saved_in_figma_box)
}

pub fn extract_text_path_box(nc: Value) -> Result<Value, String> {
    fig_import::plugin_data_keep::extract_text_path_box(nc)
}

pub fn extract_mesh_fills(nc: Value) -> Result<Vec<Value>, String> {
    fig_import::plugin_data_keep::extract_mesh_fills(nc)
}

pub fn extract_bound_variables(nc: Value) -> Result<Value, String> {
    fig_import::plugin_data_keep::extract_bound_variables(nc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn moves_effect_bindings_to_modeled_positions() {
        let bindings =
            json!({ "effects/1/radius": "1:2", "effects/0/color": "3:4", "opacity": "5:6" });
        let effects = json!([{ "type": "REPEAT" }, { "type": "LAYER_BLUR" }]);
        assert_eq!(
            remap_effect_bindings(bindings.clone(), effects.clone()),
            Ok(json!({ "effects/0/radius": "1:2", "opacity": "5:6" }))
        );
        let modeled = json!({ "effects/0/radius": "1:2" });
        assert_eq!(
            remap_effect_bindings_to_raw(modeled, effects),
            Ok(json!({ "effects/1/radius": "1:2" }))
        );
        assert!(remap_effect_bindings(Value::Null, json!([])).is_err());
    }

    #[test]
    fn renames_plugin_data_fields() {
        let nc = json!({ "pluginData": [{ "pluginID": "p", "key": "k", "value": "v" }] });
        assert_eq!(
            extract_plugin_data(nc),
            Ok(vec![json!({ "pluginId": "p", "key": "k", "value": "v" })])
        );
        assert!(merge_plugin_data(json!({})).is_err());
        assert_eq!(extract_plugin_relaunch_data(json!({})), Ok(vec![]));
    }
}
