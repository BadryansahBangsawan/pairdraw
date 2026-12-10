//! The Rust port of `boundedRasterScale` and `parseVectorNetworkJSON` from
//! `packages/core/src/tools/vector/`.
//!
//! `parseVectorNetworkJSON` checks with the shared Valibot mirror and `validateVectorNetwork` from
//! `shared/sg-vector-network`. The tools and the vectorizer registry take functions and stay in
//! TypeScript.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use js_value::JsValue;
use valibot as v;

/// `Math.max(a, b)`: NaN wins, and `+0` is larger than `-0`.
fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)`: NaN wins, and `-0` is smaller than `+0`.
fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// Port of `boundedRasterScale` (`packages/core/src/tools/vector/export.ts:58`).
pub fn bounded_raster_scale(
    width: f64,
    height: f64,
    scale: f64,
    max_edge: f64,
) -> Result<f64, String> {
    let longest_edge = max(width, height);
    Ok(if longest_edge > 0.0 {
        min(scale, max_edge / longest_edge)
    } else {
        0.0
    })
}

/// `vectorNetworkSchema` (`packages/core/src/tools/vector/network.ts:10`).
fn network_schema() -> v::Schema {
    let finite = || v::pipe(v::number(), [v::finite().into()]);
    let int = || v::pipe(v::number(), [v::integer().into()]);
    let point = || v::object([("x", finite()), ("y", finite())]);
    let zero = || {
        JsValue::Object(
            [("x", JsValue::Number(0.0)), ("y", JsValue::Number(0.0))]
                .into_iter()
                .collect(),
        )
    };
    let mirroring = v::picklist_str(["NONE", "ANGLE", "ANGLE_AND_LENGTH"]);
    let vertex = v::object([
        ("x", finite()),
        ("y", finite()),
        ("strokeCap", v::optional(v::string())),
        ("strokeJoin", v::optional(v::string())),
        ("cornerRadius", v::optional(finite())),
        ("handleMirroring", v::optional(mirroring)),
    ]);
    let segment = v::object([
        ("start", int()),
        ("end", int()),
        ("tangentStart", v::optional_with(point(), zero())),
        ("tangentEnd", v::optional_with(point(), zero())),
    ]);
    let region = v::object([
        ("windingRule", v::picklist_str(["NONZERO", "EVENODD"])),
        ("loops", v::array(v::array(int()))),
    ]);
    v::object([
        ("vertices", v::array(vertex)),
        ("segments", v::array(segment)),
        (
            "regions",
            v::optional_with(v::array(region), JsValue::Array(Vec::new())),
        ),
    ])
}

/// `validateVectorNetwork` over a JavaScript value.
fn validate(value: &JsValue) -> Result<Vec<String>, String> {
    let marker =
        serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())?;
    sg_vector_network::validate_vector_network(marker)
}

/// Port of `parseVectorNetworkJSON` (`packages/core/src/tools/vector/network.ts:58`).
pub fn parse_vector_network_json(text: serde_json::Value) -> Result<serde_json::Value, String> {
    let text = js_value::from_marker_json(&text.to_string())?;
    let failure: Rc<RefCell<Option<String>>> = Rc::default();
    let seen = Rc::clone(&failure);
    let check = v::raw_check(move |dataset| {
        if !dataset.typed {
            return Vec::new();
        }
        match validate(&dataset.value) {
            Ok(messages) => messages
                .into_iter()
                .map(|message| v::IssueInfo {
                    message: Some(message),
                    ..v::IssueInfo::default()
                })
                .collect(),
            Err(error) => {
                *seen.borrow_mut() = Some(error);
                Vec::new()
            }
        }
    });
    let schema = v::pipe(
        v::string(),
        [
            v::parse_json().into(),
            check.into(),
            network_schema().into(),
        ],
    );
    let result = v::safe_parse(&schema, text);
    if let Some(error) = failure.borrow_mut().take() {
        return Err(error);
    }
    let out = match result.issues {
        None => [("network", result.output)].into_iter().collect(),
        Some(issues) if issues.iter().any(|i| i.type_ == "parse_json") => {
            [("error", JsValue::string("Invalid VectorNetwork JSON"))]
                .into_iter()
                .collect()
        }
        Some(issues) => {
            let messages: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
            let error = format!("Invalid VectorNetwork: {}", messages.join("; "));
            [("error", JsValue::string(&error))].into_iter().collect()
        }
    };
    serde_json::from_str(&js_value::to_marker_json(&JsValue::Object(out)))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_fits_the_longest_edge() {
        assert_eq!(bounded_raster_scale(100.0, 50.0, 4.0, 200.0), Ok(2.0));
        assert_eq!(bounded_raster_scale(0.0, 0.0, 4.0, 200.0), Ok(0.0));
        assert!(min(0.0, -0.0).is_sign_negative());
        assert!(max(-0.0, 0.0).is_sign_positive());
    }

    fn parsed(text: &str) -> serde_json::Value {
        parse_vector_network_json(serde_json::Value::String(text.into())).unwrap_or_default()
    }

    // Expected values from Node: `parseVectorNetworkJSON` of the same text.
    #[test]
    fn network_json() {
        assert_eq!(
            parsed("{"),
            serde_json::json!({"error": "Invalid VectorNetwork JSON"})
        );
        assert_eq!(
            parsed(r#"{"vertices":[{"x":0,"y":0,"strokeCap":5}],"segments":[]}"#),
            serde_json::json!({"error": "Invalid VectorNetwork: Invalid type: Expected string but received 5"})
        );
        assert_eq!(
            parsed(r#"{"vertices":[{"x":0,"y":0}],"segments":[{"start":0,"end":0}]}"#),
            serde_json::json!({"network": {"vertices": [{"x": 0, "y": 0}], "segments": [{"start": 0, "end": 0, "tangentStart": {"x": 0, "y": 0}, "tangentEnd": {"x": 0, "y": 0}}], "regions": []}})
        );
    }
}
