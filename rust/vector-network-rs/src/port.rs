//! The Rust port of `packages/scene-graph/src/vector-network.ts`: a thin layer over
//! `rust/shared/sg-vector-network`, which holds the port itself.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `mergeVectorNetworks` (`packages/scene-graph/src/vector-network.ts:9`).
pub fn merge_vector_networks(networks: Value) -> Result<Value, String> {
    sg_vector_network::merge_vector_networks(networks)
}

/// Port of `transformVectorNetwork` (`packages/scene-graph/src/vector-network.ts:49`).
pub fn transform_vector_network(m: Vec<f64>, vn: Value) -> Result<Value, String> {
    sg_vector_network::transform_vector_network(m, vn)
}

/// Port of `vectorNetworksEqual` (`packages/scene-graph/src/vector-network.ts:76`).
pub fn vector_networks_equal(a: Value, b: Value) -> Result<bool, String> {
    sg_vector_network::vector_networks_equal(a, b)
}

/// Port of `cloneVectorNetwork` (`packages/scene-graph/src/vector-network.ts:81`).
pub fn clone_vector_network(vn: Value) -> Result<Value, String> {
    sg_vector_network::clone_vector_network(vn)
}

/// Port of `validateVectorNetwork` (`packages/scene-graph/src/vector-network.ts:100`).
pub fn validate_vector_network(value: Value) -> Result<Vec<String>, String> {
    sg_vector_network::validate_vector_network(value)
}

/// Port of `normalizeVectorNetwork` (`packages/scene-graph/src/vector-network.ts:282`).
pub fn normalize_vector_network(vn: Value) -> Result<Value, String> {
    sg_vector_network::normalize_vector_network(vn)
}

/// Port of `vectorNetworkToSVGPaths` (`packages/scene-graph/src/vector-network.ts:434`).
pub fn vector_network_to_svg_paths(network: Value, decimals: Value) -> Result<Vec<String>, String> {
    sg_vector_network::vector_network_to_svg_paths(network, decimals)
}

/// Port of `regionSVGPaths` (`packages/scene-graph/src/vector-network.ts:451`).
pub fn region_svg_paths(network: Value, decimals: Value) -> Result<Vec<String>, String> {
    sg_vector_network::region_svg_paths(network, decimals)
}

/// Port of `looseSegments` (`packages/scene-graph/src/vector-network.ts:459`).
pub fn loose_segments(arg0: Value) -> Result<Value, String> {
    sg_vector_network::loose_segments(arg0)
}

/// Port of `vectorNetworkPaths` (`packages/scene-graph/src/vector-network.ts:477`).
pub fn vector_network_paths(network: Value) -> Result<Vec<Value>, String> {
    sg_vector_network::vector_network_paths(network)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn square() -> Value {
        let zero = json!({ "x": 0, "y": 0 });
        let seg = |s: u8, e: u8| json!({ "start": s, "end": e, "tangentStart": zero, "tangentEnd": zero });
        json!({
            "vertices": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }, { "x": 10, "y": 10 }],
            "segments": [seg(0, 1), seg(1, 2), seg(2, 0)],
            "regions": [{ "windingRule": "NONZERO", "loops": [[0, 1, 2]] }]
        })
    }

    #[test]
    fn regions_trace_closed_paths() {
        assert_eq!(
            region_svg_paths(square(), json!({ "$undefined": true })),
            Ok(vec!["M0 0L10 0L10 10L0 0Z".to_string()])
        );
        assert_eq!(validate_vector_network(square()), Ok(vec![]));
        assert_eq!(loose_segments(square()), Ok(json!([])));
        assert_eq!(vector_networks_equal(square(), square()), Ok(true));
        let open = json!({ "vertices": square()["vertices"], "segments": square()["segments"], "regions": [] });
        assert_eq!(
            vector_network_to_svg_paths(open, Value::Null),
            Ok(vec!["M10 0L10 10L0 0L10 0Z".to_string()])
        );
        assert!(clone_vector_network(Value::Null).is_err());
    }
}
