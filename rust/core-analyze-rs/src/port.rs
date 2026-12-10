//! The Rust port of `packages/core/src/tools/analyze/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};

const NOT_ITERABLE: &str =
    "TypeError: nodes.slice is not a function or its return value is not iterable";

/// `Math.round(x)`: halves round toward +Infinity, and -0.5 to -0 keeps the sign.
fn js_round(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    if (-0.5..0.0).contains(&x) {
        return -0.0;
    }
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `node[key] - base[key]`, both read as arithmetic reads them.
fn difference(node: &JsValue, base: &JsValue, key: &str) -> Result<f64, String> {
    let a = ops::get(node, key)?;
    let b = ops::get(base, key)?;
    match (&a, &b) {
        (JsValue::BigInt(_), JsValue::BigInt(_)) => {
            Err("TypeError: Cannot convert a BigInt value to a number".into())
        }
        (JsValue::BigInt(_), _) | (_, JsValue::BigInt(_)) => {
            Err("TypeError: Cannot mix BigInt and other types, use explicit conversions".into())
        }
        _ => Ok(ops::to_number(&a)? - ops::to_number(&b)?),
    }
}

/// Port of `calcClusterConfidence` (`packages/core/src/tools/analyze/clusters.ts:13`).
pub fn calc_cluster_confidence(nodes: serde_json::Value) -> Result<f64, String> {
    let nodes = js_value::from_marker_json(&nodes.to_string())?;
    let length = ops::to_number(&ops::get(&nodes, "length")?).unwrap_or(f64::NAN);
    if length < 2.0 {
        return Ok(100.0);
    }
    // `nodes.slice(1)` iterated with `for...of`: arrays and typed arrays by item, strings by
    // code point; anything else has no `slice`.
    let (base, rest): (JsValue, Vec<JsValue>) = match &nodes {
        JsValue::Array(items) => (
            items.first().cloned().unwrap_or(JsValue::Undefined),
            items.iter().skip(1).cloned().collect(),
        ),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => (
            JsValue::Number(f64::from(bytes[0])),
            bytes[1..]
                .iter()
                .map(|b| JsValue::Number(f64::from(*b)))
                .collect(),
        ),
        JsValue::String(units) => (
            JsValue::String(vec![units[0]]),
            char::decode_utf16(units[1..].iter().copied())
                .map(|_| JsValue::String(Vec::new()))
                .collect(),
        ),
        _ => return Err(NOT_ITERABLE.into()),
    };
    let mut score = 0.0;
    for node in &rest {
        let size_diff =
            difference(node, &base, "width")?.abs() + difference(node, &base, "height")?.abs();
        let child_diff = difference(node, &base, "childCount")?.abs();
        if size_diff <= 4.0 && child_diff == 0.0 {
            score += 1.0;
        } else if size_diff <= 10.0 && child_diff <= 1.0 {
            score += 0.8;
        } else if size_diff <= 20.0 && child_diff <= 2.0 {
            score += 0.6;
        } else {
            score += 0.4;
        }
    }
    Ok(js_round(score / (length - 1.0) * 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scores_similar_nodes() {
        let same = json!([
            { "width": 100, "height": 50, "childCount": 3 },
            { "width": 102, "height": 51, "childCount": 3 }
        ]);
        assert_eq!(calc_cluster_confidence(same), Ok(100.0));
        let mixed = json!([
            { "width": 100, "height": 50, "childCount": 3 },
            { "width": 108, "height": 50, "childCount": 4 },
            { "width": 200, "height": 50, "childCount": 3 }
        ]);
        assert_eq!(calc_cluster_confidence(mixed), Ok(60.0));
        assert_eq!(calc_cluster_confidence(json!("abc")), Ok(40.0));
        assert_eq!(calc_cluster_confidence(json!([1])), Ok(100.0));
        assert_eq!(
            calc_cluster_confidence(json!(true)),
            Err(NOT_ITERABLE.into())
        );
        assert_eq!(js_round(-0.5).to_bits(), (-0.0f64).to_bits());
        assert_eq!(js_round(2.5), 3.0);
    }
}
