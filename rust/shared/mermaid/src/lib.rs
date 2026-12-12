//! `packages/mermaid`: a Mermaid flowchart read into its model. The pinned generated grammar
//! (`flow.js`, MIT; see `vendor/MERMAID-LICENSE.txt`) runs in the QuickJS sandbox (ADR-019) and
//! calls the Rust builder here; preprocessing, labels, shapes and the model are Rust.

mod builder;
mod bundle;
mod label;
mod model;
mod shapes;
mod source;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use js_sandbox::{Limits, Sandbox};
use serde_json::{Map, Value, json};

pub use model::{Direction, Edge, Flowchart, Label, Link, Node, Subgraph};
pub use shapes::{bracket_shape, shape_named};
pub use source::{PreparedSource, prepare_source};

/// A Mermaid flowchart (`flowchart …` or `graph …`) read into its model; the parse error names
/// what the grammar expected.
///
/// # Errors
/// The source is not a flowchart, or the grammar refuses it.
pub fn parse_flowchart(text: &str) -> Result<Flowchart, String> {
    let prepared = prepare_source(text);
    let code = match regex::Regex::new(r"}\s*\n") {
        Ok(pattern) => pattern.replace_all(&prepared.code, "}\n").into_owned(),
        Err(_) => prepared.code.clone(),
    };
    let builder = Rc::new(RefCell::new(builder::Builder::new()));
    let callback_builder = Rc::clone(&builder);
    let sandbox = Sandbox::new(Limits::default()).map_err(|error| error.to_string())?;
    let reply = sandbox
        .run_host_entry(
            bundle::BUNDLE,
            &code,
            Box::new(move |name, args| callback_builder.borrow_mut().call(name, args)),
            Some(Duration::from_secs(20)),
        )
        .map_err(|error| error.to_string())?;
    let value: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    Ok(builder.borrow_mut().finish(prepared.title))
}

impl Flowchart {
    /// The model as JSON, with `classDefs` as `[name, styles]` pairs so a `Map` keeps its order.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        object.insert(
            "direction".to_owned(),
            Value::String(self.direction.as_str().to_owned()),
        );
        object.insert(
            "nodes".to_owned(),
            Value::Array(self.nodes.iter().map(node_json).collect()),
        );
        object.insert(
            "edges".to_owned(),
            Value::Array(self.edges.iter().map(edge_json).collect()),
        );
        object.insert(
            "subgraphs".to_owned(),
            Value::Array(self.subgraphs.iter().map(subgraph_json).collect()),
        );
        object.insert(
            "classDefs".to_owned(),
            Value::Array(
                self.class_defs
                    .iter()
                    .map(|(name, styles)| json!([name, styles]))
                    .collect(),
            ),
        );
        if let Some(title) = &self.title {
            object.insert("title".to_owned(), Value::String(title.clone()));
        }
        if let Some(title) = &self.accessible_title {
            object.insert("accessibleTitle".to_owned(), Value::String(title.clone()));
        }
        if let Some(description) = &self.accessible_description {
            object.insert(
                "accessibleDescription".to_owned(),
                Value::String(description.clone()),
            );
        }
        Value::Object(object)
    }
}

fn label_json(label: &Label) -> Value {
    json!({ "text": label.text, "format": label.format })
}

fn node_json(node: &Node) -> Value {
    let mut object = Map::new();
    object.insert("id".to_owned(), Value::String(node.id.clone()));
    object.insert("label".to_owned(), label_json(&node.label));
    object.insert("shape".to_owned(), Value::String(node.shape.to_owned()));
    object.insert("classes".to_owned(), json!(node.classes));
    object.insert("styles".to_owned(), json!(node.styles));
    if let Some(link) = &node.link {
        let mut value = Map::new();
        value.insert("href".to_owned(), Value::String(link.href.clone()));
        if let Some(target) = &link.target {
            value.insert("target".to_owned(), Value::String(target.clone()));
        }
        object.insert("link".to_owned(), Value::Object(value));
    }
    if let Some(tooltip) = &node.tooltip {
        object.insert("tooltip".to_owned(), Value::String(tooltip.clone()));
    }
    Value::Object(object)
}

fn edge_json(edge: &Edge) -> Value {
    let mut object = Map::new();
    object.insert("id".to_owned(), Value::String(edge.id.clone()));
    object.insert("from".to_owned(), Value::String(edge.from.clone()));
    object.insert("to".to_owned(), Value::String(edge.to.clone()));
    if let Some(label) = &edge.label {
        object.insert("label".to_owned(), label_json(label));
    }
    object.insert(
        "startArrow".to_owned(),
        Value::String(edge.start_arrow.to_owned()),
    );
    object.insert(
        "endArrow".to_owned(),
        Value::String(edge.end_arrow.to_owned()),
    );
    object.insert("stroke".to_owned(), Value::String(edge.stroke.to_owned()));
    object.insert("length".to_owned(), json!(edge.length));
    object.insert("styles".to_owned(), json!(edge.styles));
    Value::Object(object)
}

fn subgraph_json(subgraph: &Subgraph) -> Value {
    let mut object = Map::new();
    object.insert("id".to_owned(), Value::String(subgraph.id.clone()));
    object.insert("title".to_owned(), label_json(&subgraph.title));
    object.insert("members".to_owned(), json!(subgraph.members));
    if let Some(direction) = subgraph.direction {
        object.insert(
            "direction".to_owned(),
            Value::String(direction.as_str().to_owned()),
        );
    }
    object.insert("classes".to_owned(), json!(subgraph.classes));
    object.insert("styles".to_owned(), json!(subgraph.styles));
    Value::Object(object)
}
