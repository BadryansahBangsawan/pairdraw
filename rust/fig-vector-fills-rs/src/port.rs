//! The Rust port of `rust/parity/fig/vector-fills.ts`: thin layer over `rust/shared/fig-vector`.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `resolveVectorStyleOverrideFillsWith` (`rust/parity/fig/vector-fills.ts:12`).
pub fn resolve_vector_style_override_fills_with(
    source: Value,
    colors: Value,
) -> Result<Value, String> {
    fig_vector::resolve_vector_style_override_fills_with(&source, colors)
}

/// Port of `resolveGeometryPathsWith` (`rust/parity/fig/vector-fills.ts:22`).
pub fn resolve_geometry_paths_with(
    paths: Value,
    blobs: Value,
    fills_by_style_id: Value,
) -> Result<Vec<Value>, String> {
    fig_vector::resolve_geometry_paths(paths, blobs, fills_by_style_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolves_vector_fills_and_geometry_paths() {
        let paint = json!({
            "type": "SOLID",
            "color": { "r": 1, "g": 0.32, "b": 0, "a": 1 },
            "opacity": 1,
            "visible": true,
            "blendMode": "NORMAL"
        });
        let map = resolve_vector_style_override_fills_with(
            json!({ "vectorData": { "styleOverrideTable": [{ "styleID": 4, "fillPaints": [paint] }] } }),
            Value::Null,
        )
        .unwrap();
        let paths = resolve_geometry_paths_with(
            json!([
                { "windingRule": "NONZERO", "commandsBlob": 0, "styleID": 4 },
                { "windingRule": "ODD", "commandsBlob": 1, "styleID": 0 }
            ]),
            json!([{ "$bytes": [1, 2, 3] }, { "$bytes": [4, 5] }]),
            map,
        )
        .unwrap();
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0]["fills"][0]["color"]["r"], 1);
        assert_eq!(paths[1]["windingRule"], "EVENODD");
    }
}
