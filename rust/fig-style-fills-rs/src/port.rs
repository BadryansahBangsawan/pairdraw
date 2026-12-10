//! The Rust port of `rust/parity/fig/style-fills.ts`: thin layer over `rust/shared/fig-vector`.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `resolveStyleOverrideFillsWith` (`rust/parity/fig/style-fills.ts:11`).
pub fn resolve_style_override_fills_with(
    style_override_table: Value,
    colors: Value,
) -> Result<Value, String> {
    fig_vector::resolve_style_override_fills_with(style_override_table, colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolves_style_override_fills_into_map() {
        let paint = json!({
            "type": "SOLID",
            "color": { "r": 0, "g": 0, "b": 0, "a": 1 },
            "colorVar": { "value": { "alias": { "guid": { "sessionID": 1, "localID": 2 } } } }
        });
        let colors = json!({ "1:2": { "r": 1, "g": 0.5, "b": 0, "a": 0.8 } });
        let out = resolve_style_override_fills_with(
            json!([{ "styleID": 4, "fillPaints": [paint] }, { "styleID": 7 }]),
            colors,
        )
        .unwrap();
        let entries = out["$map"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0][0], 4);
        assert_eq!(entries[0][1][0]["opacity"], json!(0.8));
    }
}
