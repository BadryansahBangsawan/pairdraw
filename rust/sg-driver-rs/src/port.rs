//! The Rust port of `rust/parity/scene-graph/driver.ts`: runs a JSON script of graph operations on
//! a fresh `SceneGraph` from the `pairdraw-scene-graph` crate and writes the parity encoding of
//! each result, every event, and the final nodes.

#![forbid(unsafe_code)]

use scene_graph::js::{encode, encode_number, quote};
use scene_graph::{GraphError, GraphEvent, Js, Obj, SceneGraph};
use serde_json::Value;

/// Node types the driver's `createNode` takes.
const NODE_TYPES: [&str; 5] = ["FRAME", "RECTANGLE", "GROUP", "ELLIPSE", "LINE"];

/// Why an operation failed: an error the driver reports, or a path the port does not cover.
enum OpError {
    Thrown(String),
    Unported(&'static str),
}

impl From<GraphError> for OpError {
    fn from(error: GraphError) -> Self {
        match error {
            GraphError::Thrown { name, message } => OpError::Thrown(format!("{name}: {message}")),
            GraphError::Unported(what) => OpError::Unported(what),
        }
    }
}

fn invalid(message: &str) -> OpError {
    OpError::Thrown(format!("InvalidOp: {message}"))
}

fn from_json(value: Value) -> Js {
    match value {
        Value::Null => Js::Null,
        Value::Bool(flag) => Js::Bool(flag),
        Value::Number(n) => Js::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => Js::Str(text),
        Value::Array(items) => Js::Arr(items.into_iter().map(from_json).collect()),
        Value::Object(fields) => {
            Js::Obj(fields.into_iter().map(|(k, v)| (k, from_json(v))).collect())
        }
    }
}

fn encoded(value: &Js) -> String {
    let mut out = String::new();
    encode(value, &mut out);
    out
}

fn text<'a>(op: &'a Obj, key: &str) -> Result<&'a Js, OpError> {
    match op.get(key) {
        Some(value @ Js::Str(_)) => Ok(value),
        _ => Err(invalid(&format!("\"{key}\" must be a string"))),
    }
}

fn fields(op: &Obj, key: &str) -> Result<Obj, OpError> {
    match op.get(key) {
        None | Some(Js::Undefined | Js::Null) => Ok(Obj::new()),
        Some(Js::Obj(fields)) => Ok(fields.clone()),
        Some(_) => Err(invalid(&format!("\"{key}\" must be an object"))),
    }
}

fn key(value: &Js) -> &str {
    value.as_str().unwrap_or_default()
}

fn apply(graph: &mut SceneGraph, op: &Js) -> Result<String, OpError> {
    let Js::Obj(op) = op else {
        return Err(invalid("an operation must be an object"));
    };
    let undefined = encoded(&Js::Undefined);
    match op.get("op").and_then(Js::as_str) {
        Some("addPage") => Ok(encoded(&graph.add_page(key(text(op, "name")?))?)),
        Some("createNode") => {
            let kind = key(text(op, "type")?);
            if !NODE_TYPES.contains(&kind) {
                return Err(invalid("unsupported node type"));
            }
            let overrides = fields(op, "overrides")?;
            let parent = text(op, "parent")?;
            Ok(encoded(&graph.create_node(kind, parent, &overrides)?))
        }
        Some("updateNode") => {
            let id = key(text(op, "id")?);
            graph.update_node(id, &fields(op, "changes")?)?;
            Ok(undefined)
        }
        Some("reparentNode") => {
            let id = text(op, "id")?;
            graph.reparent_node(id, text(op, "parent")?)?;
            Ok(undefined)
        }
        Some("insertChildAt") => {
            let Some(Js::Num(index)) = op.get("index") else {
                return Err(invalid("\"index\" must be a number"));
            };
            let id = text(op, "id")?;
            graph.insert_child_at(id, text(op, "parent")?, *index)?;
            Ok(undefined)
        }
        Some("deleteNode") => {
            graph.delete_node(text(op, "id")?)?;
            Ok(undefined)
        }
        Some("getChildren") => Ok(encoded(&Js::Arr(graph.get_children(text(op, "id")?)?))),
        Some("getAbsolutePosition") => {
            let (x, y) = graph.get_absolute_position(key(text(op, "id")?));
            let mut out = String::from("{\"x\":");
            encode_number(x, &mut out);
            out.push_str(",\"y\":");
            encode_number(y, &mut out);
            out.push('}');
            Ok(out)
        }
        Some("getAbsoluteBounds") => {
            let (x, y, width, height) = graph.get_absolute_bounds(key(text(op, "id")?));
            let mut out = String::from("{\"x\":");
            encode_number(x, &mut out);
            out.push_str(",\"y\":");
            encode_number(y, &mut out);
            out.push_str(",\"width\":");
            encode(&width, &mut out);
            out.push_str(",\"height\":");
            encode(&height, &mut out);
            out.push('}');
            Ok(out)
        }
        Some("isDescendant") => {
            let id = text(op, "id")?;
            Ok(encoded(&Js::Bool(
                graph.is_descendant(id, text(op, "ancestor")?),
            )))
        }
        _ => Err(invalid("unknown operation")),
    }
}

fn encode_event(event: &GraphEvent, out: &mut String) {
    let mut list = |name: &str, values: &[&Js]| {
        out.push_str("[\"");
        out.push_str(name);
        out.push('"');
        for value in values {
            out.push(',');
            encode(value, out);
        }
        out.push(']');
    };
    match event {
        GraphEvent::ObserveCreated(id) => list("observeCreated", &[id]),
        GraphEvent::Before(node) => list("before", &[&Js::Obj(node.clone())]),
        GraphEvent::Created(node) => list("created", &[&Js::Obj(node.clone())]),
        GraphEvent::Updated(id, changes) => list("updated", &[id, &Js::Obj(changes.clone())]),
        GraphEvent::Deleted(id, parent) => list("deleted", &[id, parent]),
        GraphEvent::Reparented(id, old, new) => list("reparented", &[id, old, new]),
        GraphEvent::Reordered(id, parent, index, previous) => {
            list("reordered", &[id, parent, &Js::Num(*index), previous]);
        }
    }
}

/// Port of `runGraphScript` (`driver.ts`).
pub fn run_graph_script(script: String) -> Result<String, String> {
    let Ok(parsed) = serde_json::from_str::<Value>(&script) else {
        return Ok("{\"error\":\"script is not JSON\"}".into());
    };
    let Value::Array(ops) = parsed else {
        return Ok("{\"error\":\"script is not a list\"}".into());
    };
    let mut counter = 0_u64;
    let ids = Box::new(move || {
        counter += 1;
        format!("0:{counter}")
    });
    let unported = |what: &str| format!("Error: unported SceneGraph path: {what}");
    let mut graph = SceneGraph::new(ids).map_err(|error| match OpError::from(error) {
        OpError::Thrown(message) => message,
        OpError::Unported(what) => unported(what),
    })?;
    let mut results: Vec<String> = Vec::with_capacity(ops.len());
    let mut events: Vec<String> = Vec::new();
    for op in ops {
        let result = match apply(&mut graph, &from_json(op)) {
            Ok(value) => format!("{{\"ok\":{value}}}"),
            Err(OpError::Thrown(message)) => {
                let mut out = String::from("{\"error\":");
                quote(&message, &mut out);
                out.push('}');
                out
            }
            Err(OpError::Unported(what)) => return Err(unported(what)),
        };
        results.push(result);
        for event in graph.events.drain(..) {
            let mut out = String::new();
            encode_event(&event, &mut out);
            events.push(out);
        }
    }
    let nodes: Vec<String> = graph
        .nodes
        .values()
        .map(|node| encoded(&Js::Obj(node.clone())))
        .collect();
    let mut out = format!(
        "{{\"results\":[{}],\"events\":[{}],\"rootId\":",
        results.join(","),
        events.join(",")
    );
    quote(&graph.root_id, &mut out);
    out.push_str(&format!(",\"nodes\":[{}]}}", nodes.join(",")));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(script: &str) -> String {
        run_graph_script(script.into()).unwrap_or_else(|error| error)
    }

    #[test]
    fn rejects_scripts_that_are_not_lists() {
        assert_eq!(run("nope"), "{\"error\":\"script is not JSON\"}");
        assert_eq!(run("{}"), "{\"error\":\"script is not a list\"}");
    }

    #[test]
    fn reports_operation_errors_and_keeps_going() {
        let out = run(
            r#"[5,{"op":"createNode","type":"FRAME","parent":"0:9"},{"op":"getChildren","id":"0:2"}]"#,
        );
        assert!(out.starts_with(
            r#"{"results":[{"error":"InvalidOp: an operation must be an object"},{"error":"Error: Parent \"0:9\" does not exist"},{"ok":[]}]"#
        ));
    }

    #[test]
    fn a_created_node_is_reported_and_listed() {
        let out = run(r#"[{"op":"createNode","type":"RECTANGLE","parent":"0:2"}]"#);
        assert!(out.contains(r#"["observeCreated","0:3"],["created",{"id":"0:3","type":"RECTANGLE","name":"Rectangle""#));
        assert!(out.contains(r#""parentId":"0:2""#));
    }
}
