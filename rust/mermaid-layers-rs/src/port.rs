//! The Rust port of `layers.ts`: a flowchart added to a fresh graph through
//! `core_mermaid_layers::add_flowchart`, on the S1 driver's graph and id session.

#![forbid(unsafe_code)]

use core_mermaid_layers::{FlowchartLayers, Placement, add_flowchart};
use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use sg_script::read::field;
use sg_script::{Op, Script};

fn quote(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

fn js_string(id: &JsString) -> String {
    String::from_utf16_lossy(&id.0)
}

fn encode_result(result: &FlowchartLayers) -> String {
    let ids: Vec<String> = result.ids.iter().map(|id| quote(&js_string(id))).collect();
    let layers: Vec<String> = result
        .layers
        .iter()
        .map(|(id, layer)| format!("[{},{}]", quote(id), quote(&js_string(layer))))
        .collect();
    let connectors: Vec<String> = result
        .connectors
        .iter()
        .map(|(id, connector)| format!("[{},{}]", quote(id), quote(&js_string(connector))))
        .collect();
    format!(
        "{{\"ids\":[{}],\"layers\":{{\"$map\":[{}]}},\"connectors\":{{\"$map\":[{}]}}}}",
        ids.join(","),
        layers.join(","),
        connectors.join(",")
    )
}

fn point(value: &Json, key: &str) -> Result<(f64, f64), String> {
    let read = |name: &str| match value.get(name) {
        Some(Json::Num(number)) => Some(*number),
        _ => None,
    };
    match (read("x"), read("y")) {
        (Some(x), Some(y)) => Ok((x, y)),
        _ => Err(format!("\"{key}\" must be {{x, y}}")),
    }
}

/// A string field; the driver reports the message alone, without `runOne`'s type prefix, as its
/// `addFlowchart` branch pushes `error.message` and not `errorText`.
fn text(op: Op<'_>, key: &str) -> Result<JsString, String> {
    match field(op, key) {
        Some(Json::Str(units)) => Ok(JsString(units.clone())),
        _ => Err(format!("\"{key}\" must be a string")),
    }
}

fn placement(op: Op<'_>) -> Result<Placement, String> {
    let Some(raw) = field(op, "placement") else {
        return Ok(Placement::default());
    };
    if !matches!(raw, Json::Obj(_)) {
        return Err("\"placement\" must be an object".to_owned());
    }
    if let Some(top_left) = raw.get("topLeft") {
        let (x, y) = point(top_left, "placement.topLeft")?;
        return Ok(Placement::TopLeft { x, y });
    }
    if let Some(center) = raw.get("center") {
        let (x, y) = point(center, "placement.center")?;
        return Ok(Placement::Center { x, y });
    }
    Err("\"placement\" must be {topLeft} or {center}".to_owned())
}

fn add(g: &mut Graph, op: Op<'_>) -> Result<String, String> {
    let source = text(op, "text")?;
    let source = String::from_utf16_lossy(&source.0);
    let parent = match field(op, "parent") {
        Some(Json::Str(units)) => JsString(units.clone()),
        _ => g.get_pages(false).into_iter().next().unwrap_or_default(),
    };
    if g.node(&parent).is_none() {
        let name = js_string(&parent);
        return Ok(format!(
            "{{\"error\":{}}}",
            quote(&format!("Parent {name} not found"))
        ));
    }
    // The driver builds the chart before it reads `placement`, so a parse error wins.
    let chart = mermaid::parse_flowchart(&source)?;
    let placement = placement(op)?;
    match add_flowchart(g, &parent, &chart, placement) {
        Ok(result) => Ok(encode_result(&result)),
        Err(error) => Err(error),
    }
}

fn ops(
    _script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    match name {
        "addFlowchart" => Some(add(g, op)),
        // `mermaidOps` in the TS driver answers every other op with the string `null`, so a base
        // operation in the same script is a no-op on both sides.
        _ => Some(Ok("null".to_owned())),
    }
}

/// Port of `runMermaidLayers` (`layers.ts:64`).
pub async fn run_mermaid_layers(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn adds_a_flowchart() {
        let script = r#"[{"op":"addFlowchart","text":"flowchart LR\n A[Start] --> B[End]\n"}]"#;
        let out = run_mermaid_layers(script.into()).await.unwrap_or_default();
        assert!(out.contains("\"ids\""), "{out}");
        assert!(out.contains("SHAPE_WITH_TEXT"), "{out}");
    }

    #[tokio::test]
    async fn reports_the_driver_messages() {
        let bad = run_mermaid_layers(r#"[{"op":"addFlowchart","text":0}]"#.into())
            .await
            .unwrap_or_default();
        assert!(
            bad.contains(r##""error":"\"text\" must be a string""##),
            "{bad}"
        );
        let misplaced = run_mermaid_layers(
            r#"[{"op":"addFlowchart","text":"flowchart TB\nA --> B","placement":{"middle":{"x":0,"y":0}}}]"#
                .into(),
        )
        .await
        .unwrap_or_default();
        assert!(
            misplaced.contains(r##""error":"\"placement\" must be {topLeft} or {center}""##),
            "{misplaced}"
        );
    }
}
