//! The Rust port of `packages/fig/src/node-change/plugin-data.ts`: effect binding positions, and
//! plugin data and relaunch data between `.fig` records and the scene graph.
//!
//! Arguments arrive as structured values of any shape; [`jsv`] does what property reads,
//! `Object.entries` and `.map` do to them, so a malformed record fails, or passes through, where
//! the original does.

#![forbid(unsafe_code)]

// The port lives in the shared `fig-import` crate beside `nodeChangeToProps`.
pub use fig_import::plugin_data_io::*;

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
