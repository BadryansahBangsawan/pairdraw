//! The Rust port of `packages/scene-graph/src/parse-path.ts`: a thin layer over
//! `rust/shared/sg-parse-path`, which runs on the svgpath 2.6.0 mirror in `rust/shared/svgpath`
//! (ADR-021).

#![forbid(unsafe_code)]

/// Port of `parseSVGPath` (`packages/scene-graph/src/parse-path.ts:32`).
pub fn parse_svg_path(
    d: String,
    winding_rule: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    sg_parse_path::parse_svg_path(d, winding_rule, options)
}

/// Port of `parseSVGPathData` (`packages/scene-graph/src/parse-path.ts:49`).
pub fn parse_svg_path_data(
    d: String,
    winding_rule: String,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    sg_parse_path::parse_svg_path_data(d, winding_rule, options)
}

/// Port of `parsePluginVectorPath` (`packages/scene-graph/src/parse-path.ts:58`).
pub fn parse_plugin_vector_path(
    d: String,
    winding_rule: serde_json::Value,
) -> Result<serde_json::Value, String> {
    sg_parse_path::parse_plugin_vector_path(d, winding_rule)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js;
    use serde_json::{Value, json};

    #[test]
    fn closes_a_square() {
        let n = parse_svg_path(
            "M0 0H10V10H0Z".into(),
            Value::from("NONZERO"),
            js::undefined(),
        )
        .unwrap_or_default();
        assert_eq!(n["vertices"].as_array().map(Vec::len), Some(4));
        assert_eq!(n["regions"][0]["loops"], json!([[0, 1, 2, 3]]));
    }

    #[test]
    fn reports_parse_errors() {
        let r = parse_svg_path_data("M09 1".into(), "NONZERO".into(), json!({}));
        assert_eq!(
            r.unwrap_or_default()["error"],
            "SvgPath: numbers started with `0` such as `09` are illegal (at pos 1)"
        );
        let r = parse_plugin_vector_path("M0 0A5 5 0 0 1 10 0".into(), Value::from("NONE"));
        assert_eq!(r.unwrap_or_default()["error"], "Unsupported path command A");
    }

    #[test]
    fn null_options_throw() {
        assert!(parse_svg_path("M0 0".into(), Value::from("NONZERO"), Value::Null).is_err());
    }
}
