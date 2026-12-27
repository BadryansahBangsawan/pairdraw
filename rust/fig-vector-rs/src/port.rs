//! The Rust port of `packages/fig/src/node-change/vector/`: a thin layer over
//! `rust/shared/fig-vector`, which holds the port itself.

#![forbid(unsafe_code)]

use serde_json::Value;

use crate::js;

/// Port of `toKiwiWindingRule` (`packages/fig/src/node-change/vector/geometry.ts:10`).
pub fn to_kiwi_winding_rule(rule: Option<String>) -> Result<String, String> {
    fig_vector::to_kiwi_winding_rule(rule)
}

/// Port of `fromKiwiWindingRule` (`packages/fig/src/node-change/vector/geometry.ts:15`).
pub fn from_kiwi_winding_rule(rule: Option<String>) -> Result<String, String> {
    fig_vector::from_kiwi_winding_rule(rule)
}

/// Port of `alignGeometryWindingRules` (`packages/fig/src/node-change/vector/geometry.ts:19`).
pub fn align_geometry_winding_rules(
    geometry: Value,
    vector_network: Option<Value>,
) -> Result<Value, String> {
    fig_vector::align_geometry_winding_rules(geometry, vector_network)
}

/// Port of `decodeVectorNetworkBlob` (`packages/fig/src/node-change/vector/network.ts:20`).
pub fn decode_vector_network_blob(
    data: Value,
    style_override_table: Option<Value>,
) -> Result<Value, String> {
    fig_vector::decode_vector_network_blob(data, style_override_table)
}

/// Port of `resolveVectorNetwork` (`packages/fig/src/node-change/vector/geometry.ts:40`).
pub fn resolve_vector_network(nc: Value, blobs: Value) -> Result<Option<Value>, String> {
    fig_vector::resolve_vector_network(nc, blobs)
}

/// Port of `buildStyleOverrideTable` (`packages/fig/src/node-change/vector/network.ts:124`).
pub fn build_style_override_table(network: Value) -> Result<Value, String> {
    fig_vector::build_style_override_table(network)
}

/// Port of `encodeVectorNetworkBlob` (`packages/fig/src/node-change/vector/network.ts:158`).
pub fn encode_vector_network_blob(
    network: Value,
    style_to_id: Option<Value>,
    region_style_ids: Option<Value>,
) -> Result<Value, String> {
    fig_vector::encode_vector_network_blob(network, style_to_id, region_style_ids)
}

/// Port of `textPathStartSegment` (`packages/fig/src/node-change/vector/network.ts:235`).
pub fn text_path_start_segment(blob: Value) -> Result<f64, String> {
    fig_vector::text_path_start_segment(blob)
}

/// Port of `resolveStyleOverrideFills` (`packages/fig/src/node-change/vector/geometry.ts:85`).
pub fn resolve_style_override_fills(style_override_table: Option<Value>) -> Result<Value, String> {
    fig_vector::resolve_style_override_fills_with(
        style_override_table.unwrap_or_else(js::undefined),
        Value::Null,
    )
}

/// Port of `resolveVectorStyleOverrideFills` (`packages/fig/src/node-change/vector/geometry.ts:97`).
pub fn resolve_vector_style_override_fills(source: Value) -> Result<Value, String> {
    fig_vector::resolve_vector_style_override_fills_with(&source, Value::Null)
}

/// Port of `resolveGeometryPaths` (`packages/fig/src/node-change/vector/geometry.ts:104`).
pub fn resolve_geometry_paths(
    paths: Option<Value>,
    blobs: Value,
    fills_by_style_id: Option<Value>,
) -> Result<Vec<Value>, String> {
    fig_vector::resolve_geometry_paths(
        paths.unwrap_or_else(js::undefined),
        blobs,
        fills_by_style_id.unwrap_or_else(js::undefined),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_trips_a_network() {
        let network = json!({
            "vertices": [{ "x": 1.5, "y": 2, "handleMirroring": "ANGLE" }, { "x": 0, "y": 0 }],
            "segments": [{ "start": 0, "end": 1, "tangentStart": { "x": 0, "y": 0 },
                "tangentEnd": { "x": 0.25, "y": 0 } }],
            "regions": [{ "windingRule": "EVENODD", "loops": [[0]] }]
        });
        let built = build_style_override_table(network.clone()).unwrap_or_default();
        assert_eq!(
            built["table"],
            json!([{ "styleID": 1, "handleMirroring": "ANGLE" }])
        );
        let blob = encode_vector_network_blob(network, Some(built["styleToId"].clone()), None)
            .unwrap_or_default();
        let table = json!([{ "styleID": 1, "handleMirroring": "ANGLE" }]);
        let decoded = decode_vector_network_blob(blob.clone(), Some(table)).unwrap_or_default();
        assert_eq!(decoded["vertices"][0]["handleMirroring"], "ANGLE");
        assert_eq!(decoded["regions"][0]["windingRule"], "EVENODD");
        assert_eq!(text_path_start_segment(blob), Ok(0.0));
        assert!(decode_vector_network_blob(json!({ "$bytes": [1, 2] }), None).is_err());
    }

    #[test]
    fn winding_rules() {
        assert_eq!(
            to_kiwi_winding_rule(Some("EVENODD".into())),
            Ok("ODD".into())
        );
        assert_eq!(
            from_kiwi_winding_rule(Some("ODD".into())),
            Ok("EVENODD".into())
        );
        let geometry = json!([{ "windingRule": "NONZERO" }]);
        let network =
            json!({ "regions": [{ "windingRule": "EVENODD" }, { "windingRule": "EVENODD" }] });
        assert_eq!(
            align_geometry_winding_rules(geometry, Some(network)),
            Ok(json!([{ "windingRule": "EVENODD" }]))
        );
    }
}
