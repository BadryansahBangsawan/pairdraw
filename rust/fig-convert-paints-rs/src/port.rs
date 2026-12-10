//! The Rust port of `rust/parity/fig/paints.ts`: thin layer over `rust/shared/fig-paint`.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `convertFillsWith` (`rust/parity/fig/paints.ts:13`).
pub fn convert_fills_with(paints: Value, colors: Value) -> Result<Vec<Value>, String> {
    fig_paint::convert_fills_with(paints, colors)
}

/// Port of `convertStrokesWith` (`rust/parity/fig/paints.ts:18`).
pub fn convert_strokes_with(
    paints: Value,
    weight: Value,
    align: Value,
    cap: Value,
    join: Value,
    dash_pattern: Value,
    colors: Value,
) -> Result<Vec<Value>, String> {
    let align = align.as_str().map(str::to_owned);
    fig_paint::convert_strokes_with(paints, weight, align, cap, join, dash_pattern, colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn converts_fills_and_strokes_with_table() {
        let paint = json!({
            "type": "SOLID",
            "color": { "r": 0, "g": 0, "b": 0, "a": 1 },
            "colorVar": { "value": { "alias": { "guid": { "sessionID": 1, "localID": 2 } } } }
        });
        let colors = json!({ "1:2": { "r": 1, "g": 0, "b": 0, "a": 0.4 } });
        let fills = convert_fills_with(json!([paint]), colors.clone()).unwrap();
        assert_eq!(fills[0]["color"], json!({ "r": 1, "g": 0, "b": 0, "a": 1 }));
        assert_eq!(fills[0]["opacity"], json!(0.4));

        let strokes = convert_strokes_with(
            json!([paint]),
            json!(2),
            json!("OUTSIDE"),
            json!({ "$undefined": true }),
            json!({ "$undefined": true }),
            json!({ "$undefined": true }),
            colors,
        )
        .unwrap();
        assert_eq!(strokes[0]["weight"], json!(2));
        assert_eq!(strokes[0]["align"], json!("OUTSIDE"));
    }
}
