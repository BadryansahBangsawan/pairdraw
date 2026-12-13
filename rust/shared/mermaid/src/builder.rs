//! `flowchart/builder.ts`: the `yy` object Mermaid's grammar calls, as a Rust builder.

use std::collections::HashSet;

use indexmap::IndexMap;
use serde_json::{Map, Value, json};

use crate::label::{GrammarText, read_label};
use crate::model::{Direction, Edge, Flowchart, Label, Link, Node, Subgraph};
use crate::shapes::{bracket_shape, shape_named};

/// Mermaid's longest edge: more dashes than this count as this many.
const MAX_EDGE_LENGTH: usize = 10;

const STROKES: &[(&str, &str)] = &[
    ("normal", "normal"),
    ("thick", "thick"),
    ("dotted", "dotted"),
    ("invisible", "invisible"),
];

const ARROWHEADS: &[(&str, &str)] = &[
    ("arrow_point", "arrow"),
    ("arrow_circle", "circle"),
    ("arrow_cross", "cross"),
    ("arrow_open", "none"),
];

#[derive(Clone)]
struct LinkInfo {
    type_: String,
    stroke: String,
    length: Option<usize>,
    text: Option<GrammarText>,
    id: Option<String>,
}

#[derive(Default)]
struct ShapeData {
    shape: Option<String>,
    label: Option<String>,
    label_type: Option<String>,
}

pub struct Builder {
    dir: Direction,
    nodes: IndexMap<String, Node>,
    edges: Vec<Edge>,
    subgraphs: Vec<Subgraph>,
    class_defs: IndexMap<String, Vec<String>>,
    default_edge_style: Vec<String>,
    subgraph_count: usize,
    first_graph_seen: bool,
    accessible_title: Option<String>,
    accessible_description: Option<String>,
}

fn arg(args: &[Value], index: usize) -> Option<&Value> {
    args.get(index).filter(|value| !value.is_null())
}

fn arg_str(args: &[Value], index: usize) -> Option<String> {
    arg(args, index).and_then(Value::as_str).map(str::to_owned)
}

fn arg_strs(args: &[Value], index: usize) -> Option<Vec<String>> {
    arg(args, index).and_then(Value::as_array).map(|items| {
        items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    })
}

fn grammar_text(value: &Value) -> Option<GrammarText> {
    let text = value.get("text")?.as_str()?.to_owned();
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("text")
        .to_owned();
    Some(GrammarText { text, kind })
}

fn split_outside_quotes(text: &str, separators: &[char]) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    for character in text.chars() {
        if let Some(open) = quote {
            current.push(character);
            if character == open {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => {
                quote = Some(character);
                current.push(character);
            }
            '[' | '{' | '(' => {
                depth += 1;
                current.push(character);
            }
            ']' | '}' | ')' => {
                depth = depth.saturating_sub(1);
                current.push(character);
            }
            _ if separators.contains(&character) && depth == 0 => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(character),
        }
    }
    parts.push(current);
    parts
}

fn unquote(text: &str) -> String {
    text.trim()
        .trim_matches(|character| character == '"' || character == '\'')
        .to_owned()
}

/// `@{ … }` data, which is YAML; generated flow mappings are read key by key.
fn shape_data(text: &str) -> ShapeData {
    let mut data = ShapeData::default();
    let body = text.trim().trim_start_matches('{').trim_end_matches('}');
    for part in split_outside_quotes(body, &[',', '\n']) {
        let Some((key, value)) = part.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = unquote(value);
        match key {
            "shape" => data.shape = Some(value),
            "label" => data.label = Some(value),
            "labelType" => data.label_type = Some(value),
            _ => {}
        }
    }
    data
}

fn arrowheads(link_type: &str) -> (&'static str, &'static str) {
    if let Some(rest) = link_type.strip_prefix("double_") {
        let head = ARROWHEADS
            .iter()
            .find(|(name, _)| *name == rest)
            .map_or("arrow", |(_, head)| head);
        return (head, head);
    }
    (
        "none",
        ARROWHEADS
            .iter()
            .find(|(name, _)| *name == link_type)
            .map_or("arrow", |(_, head)| head),
    )
}

fn end_of_link(text: &str) -> LinkInfo {
    let link = text.trim();
    let mut line = link[..link.len().saturating_sub(1)].to_owned();
    let mut type_ = "arrow_open".to_owned();
    if let Some(tail) = link.chars().last() {
        let head = match tail {
            'x' => Some(("arrow_cross", 'x')),
            '>' => Some(("arrow_point", '<')),
            'o' => Some(("arrow_circle", 'o')),
            _ => None,
        };
        if let Some((head_type, opening)) = head {
            type_ = head_type.to_owned();
            if link.starts_with(opening) {
                type_ = format!("double_{type_}");
                line = line[1..].to_owned();
            }
        }
    }
    let mut stroke = "normal".to_owned();
    let mut length = line.chars().count().saturating_sub(1);
    if line.starts_with('=') {
        stroke = "thick".to_owned();
    }
    if line.starts_with('~') {
        stroke = "invisible".to_owned();
    }
    let dots = line.matches('.').count();
    if dots > 0 {
        stroke = "dotted".to_owned();
        length = dots;
    }
    LinkInfo {
        type_,
        stroke,
        length: Some(length),
        text: None,
        id: None,
    }
}

fn start_of_link(text: &str) -> (String, String) {
    let mut rest = text.trim().to_owned();
    let mut type_ = "arrow_open".to_owned();
    if let Some(head) = rest.chars().next() {
        let opening = match head {
            '<' => Some("arrow_point"),
            'x' => Some("arrow_cross"),
            'o' => Some("arrow_circle"),
            _ => None,
        };
        if let Some(opening) = opening {
            type_ = opening.to_owned();
            rest = rest[1..].to_owned();
        }
    }
    let mut stroke = "normal".to_owned();
    if rest.contains('=') {
        stroke = "thick".to_owned();
    }
    if rest.contains('.') {
        stroke = "dotted".to_owned();
    }
    (type_, stroke)
}

impl Builder {
    #[must_use]
    pub fn new() -> Self {
        Builder {
            dir: Direction::Tb,
            nodes: IndexMap::new(),
            edges: Vec::new(),
            subgraphs: Vec::new(),
            class_defs: IndexMap::new(),
            default_edge_style: Vec::new(),
            subgraph_count: 0,
            first_graph_seen: false,
            accessible_title: None,
            accessible_description: None,
        }
    }

    /// One grammar callback: `args_json` is the JSON array of its arguments, and the reply is
    /// the JSON value the grammar's semantic action receives.
    pub fn call(&mut self, name: &str, args_json: &str) -> Result<String, String> {
        let args: Vec<Value> =
            serde_json::from_str(args_json).map_err(|error| error.to_string())?;
        match name {
            "firstGraph" => {
                let first = !self.first_graph_seen;
                self.first_graph_seen = true;
                Ok(if first { "true" } else { "false" }.to_owned())
            }
            "setDirection" => {
                self.dir = Direction::parse(&arg_str(&args, 0).unwrap_or_default());
                Ok("null".to_owned())
            }
            "setAccTitle" => {
                self.accessible_title = arg_str(&args, 0);
                Ok("null".to_owned())
            }
            "setAccDescription" => {
                self.accessible_description = arg_str(&args, 0);
                Ok("null".to_owned())
            }
            "addVertex" => {
                self.add_vertex(&args)?;
                Ok("null".to_owned())
            }
            "destructLink" => {
                let info = self.destruct_link(&args)?;
                Ok(link_json(&info))
            }
            "addLink" => {
                self.add_link(&args)?;
                Ok("null".to_owned())
            }
            "updateLinkInterpolate" => Ok("null".to_owned()),
            "updateLink" => {
                self.update_link(&args)?;
                Ok("null".to_owned())
            }
            "addClass" => {
                self.add_class(&args);
                Ok("null".to_owned())
            }
            "setClass" => {
                self.set_class(&args);
                Ok("null".to_owned())
            }
            "setLink" => {
                self.set_link(&args);
                Ok("null".to_owned())
            }
            "setTooltip" => {
                self.set_tooltip(&args);
                Ok("null".to_owned())
            }
            "setClickEvent" => Ok("null".to_owned()),
            "addSubGraph" => {
                let id = self.add_sub_graph(&args);
                Ok(serde_json::to_string(&id).map_err(|error| error.to_string())?)
            }
            other => Err(format!("TypeError: yy.{other} is not a function")),
        }
    }

    fn add_vertex(&mut self, args: &[Value]) -> Result<(), String> {
        let Some(id) = arg_str(args, 0) else {
            return Ok(());
        };
        if id.trim().is_empty() {
            return Ok(());
        }
        let text = arg(args, 1).and_then(grammar_text);
        let vertex_type = arg_str(args, 2);
        let styles = arg_strs(args, 3);
        let classes = arg_strs(args, 4);
        let metadata = arg_str(args, 7);
        let data = metadata.as_deref().map(shape_data);
        if self.edges.iter().any(|edge| edge.id == id) || (data.is_some() && self.is_subgraph(&id))
        {
            return Ok(());
        }
        let node = self.nodes.entry(id.clone()).or_insert_with(|| Node {
            id: id.clone(),
            label: Label {
                text: id.clone(),
                format: "text",
            },
            shape: "rect",
            classes: Vec::new(),
            styles: Vec::new(),
            link: None,
            tooltip: None,
        });
        if let Some(text) = &text {
            node.label = read_label(text);
        }
        if let Some(vertex_type) = vertex_type {
            node.shape = bracket_shape(&vertex_type);
        }
        if let Some(styles) = styles {
            node.styles.extend(styles);
        }
        if let Some(classes) = classes {
            node.classes.extend(classes);
        }
        let Some(data) = data else {
            return Ok(());
        };
        let Some(node) = self.nodes.get_mut(&id) else {
            return Ok(());
        };
        if let Some(shape) = &data.shape {
            if shape == &shape.to_lowercase() {
                if let Some(named) = shape_named(shape) {
                    node.shape = named;
                } else {
                    return Err(format!("No such shape: {shape}."));
                }
            } else {
                return Err(format!("No such shape: {shape}."));
            }
        }
        if let Some(label) = &data.label {
            let kind = if data.label_type.as_deref() == Some("text")
                || data.label_type.as_deref() == Some("string")
            {
                "text"
            } else {
                "markdown"
            };
            node.label = read_label(&GrammarText {
                text: label.clone(),
                kind: kind.to_owned(),
            });
        }
        Ok(())
    }

    fn destruct_link(&self, args: &[Value]) -> Result<LinkInfo, String> {
        let end = arg_str(args, 0).unwrap_or_default();
        let info = end_of_link(&end);
        let Some(start) = arg_str(args, 1) else {
            return Ok(info);
        };
        let (start_type, start_stroke) = start_of_link(&start);
        if start_stroke != info.stroke {
            return Ok(LinkInfo {
                type_: "INVALID".to_owned(),
                stroke: "INVALID".to_owned(),
                length: None,
                text: None,
                id: None,
            });
        }
        if start_type == "arrow_open" {
            return Ok(info);
        }
        if start_type != info.type_ {
            return Ok(LinkInfo {
                type_: "INVALID".to_owned(),
                stroke: "INVALID".to_owned(),
                length: None,
                text: None,
                id: None,
            });
        }
        Ok(LinkInfo {
            type_: format!("double_{start_type}"),
            ..info
        })
    }

    fn add_link(&mut self, args: &[Value]) -> Result<(), String> {
        let starts = arg_strs(args, 0).unwrap_or_default();
        let ends = arg_strs(args, 1).unwrap_or_default();
        let Some(link) = arg(args, 2) else {
            return Ok(());
        };
        let link = LinkInfo {
            type_: link
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("arrow_open")
                .to_owned(),
            stroke: link
                .get("stroke")
                .and_then(Value::as_str)
                .unwrap_or("normal")
                .to_owned(),
            length: link
                .get("length")
                .and_then(Value::as_f64)
                .map(|length| length as usize),
            text: link.get("text").and_then(grammar_text),
            id: link.get("id").and_then(Value::as_str).map(str::to_owned),
        };
        let id = link.id.as_deref().map(|id| id.replace('@', ""));
        for from in &starts {
            for to in &ends {
                let named = Some(from) == starts.last() && Some(to) == ends.first();
                self.add_edge(from, to, &link, if named { id.as_deref() } else { None });
            }
        }
        Ok(())
    }

    fn add_edge(&mut self, from: &str, to: &str, link: &LinkInfo, id: Option<&str>) {
        let label = link.text.as_ref().map(read_label);
        let edge_id = match id {
            Some(id) if !self.edges.iter().any(|edge| edge.id == id) => id.to_owned(),
            _ => {
                let count = self
                    .edges
                    .iter()
                    .filter(|edge| edge.from == from && edge.to == to)
                    .count();
                format!("L_{from}_{to}_{count}")
            }
        };
        let (start_arrow, end_arrow) = arrowheads(&link.type_);
        let stroke = STROKES
            .iter()
            .find(|(name, _)| *name == link.stroke)
            .map_or("normal", |(_, stroke)| *stroke);
        self.edges.push(Edge {
            id: edge_id,
            from: from.to_owned(),
            to: to.to_owned(),
            label: label.filter(|label| !label.text.is_empty()),
            start_arrow,
            end_arrow,
            stroke,
            length: link.length.unwrap_or(1).min(MAX_EDGE_LENGTH),
            styles: Vec::new(),
        });
    }

    fn update_link(&mut self, args: &[Value]) -> Result<(), String> {
        let positions = arg(args, 0)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let styles = arg_strs(args, 1).unwrap_or_default();
        for position in positions {
            if position.as_str() == Some("default") {
                self.default_edge_style = styles.clone();
                continue;
            }
            let number = match &position {
                Value::Number(number) => number.as_f64(),
                Value::String(text) => text.trim().parse::<f64>().ok(),
                _ => None,
            };
            let Some(number) = number else {
                continue;
            };
            let index = number as isize;
            if index < 0 || self.edges.get(index as usize).is_none() {
                return Err(format!(
                    "The index {number} for linkStyle is out of bounds. Valid indices for linkStyle are between 0 and {}.",
                    self.edges.len() as f64 - 1.0
                ));
            }
            self.edges[index as usize].styles = styles.clone();
        }
        Ok(())
    }

    fn add_class(&mut self, args: &[Value]) {
        let ids = arg_str(args, 0).unwrap_or_default();
        let styles = arg_strs(args, 1).unwrap_or_default();
        let joined = styles.join(",");
        let mut declarations = Vec::new();
        let mut current = String::new();
        let characters: Vec<char> = joined.chars().collect();
        let mut index = 0;
        while index < characters.len() {
            let character = characters[index];
            if character == '\\' && characters.get(index + 1) == Some(&',') {
                current.push(',');
                index += 2;
                continue;
            }
            if character == ',' || character == ';' {
                declarations.push(std::mem::take(&mut current));
            } else {
                current.push(character);
            }
            index += 1;
        }
        declarations.push(current);
        for id in ids.split(',') {
            let existing = self.class_defs.get(id).cloned().unwrap_or_default();
            let mut next = existing;
            next.extend(declarations.clone());
            self.class_defs.insert(id.to_owned(), next);
        }
    }

    fn set_class(&mut self, args: &[Value]) {
        let ids = arg_str(args, 0).unwrap_or_default();
        let class_name = arg_str(args, 1).unwrap_or_default();
        for id in ids.split(',') {
            if let Some(subgraph) = self.subgraphs.iter_mut().find(|subgraph| subgraph.id == id) {
                subgraph.classes.push(class_name.clone());
            } else if let Some(node) = self.nodes.get_mut(id) {
                node.classes.push(class_name.clone());
            }
        }
    }

    fn set_link(&mut self, args: &[Value]) {
        let ids = arg_str(args, 0).unwrap_or_default();
        let href = arg_str(args, 1).unwrap_or_default();
        let target = arg_str(args, 2);
        for id in ids.split(',') {
            if let Some(node) = self.nodes.get_mut(id) {
                node.link = Some(Link {
                    href: href.clone(),
                    target: target.clone(),
                });
            }
        }
    }

    fn set_tooltip(&mut self, args: &[Value]) {
        let Some(tooltip) = arg_str(args, 1) else {
            return;
        };
        let ids = arg_str(args, 0).unwrap_or_default();
        for id in ids.split(',') {
            if let Some(node) = self.nodes.get_mut(id) {
                node.tooltip = Some(tooltip.clone());
            }
        }
    }

    fn add_sub_graph(&mut self, args: &[Value]) -> String {
        let id_text = arg(args, 0).and_then(grammar_text);
        let list = arg(args, 1)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let title_text = arg(args, 2).and_then(grammar_text);
        let mut id = id_text.as_ref().map(|text| text.text.trim().to_owned());
        if let (Some(id_text), Some(title_text)) = (&id_text, &title_text)
            && id_text.text == title_text.text
            && id_text.text.chars().any(char::is_whitespace)
        {
            id = None;
        }
        let mut dir = None;
        let mut members: Vec<String> = Vec::new();
        let mut flattened: Vec<&Value> = Vec::new();
        for item in &list {
            match item {
                Value::Array(items) => flattened.extend(items),
                other => flattened.push(other),
            }
        }
        for item in flattened {
            if let Value::Object(object) = item
                && object.get("stmt").and_then(Value::as_str) == Some("dir")
                && let Some(value) = object.get("value").and_then(Value::as_str)
            {
                dir = Some(Direction::parse(value));
                continue;
            }
            let Some(text) = item.as_str() else {
                continue;
            };
            if text.trim().is_empty() || members.iter().any(|member| member == text) {
                continue;
            }
            members.push(text.to_owned());
        }
        let subgraph_id = id.unwrap_or_else(|| {
            let value = format!("subGraph{}", self.subgraph_count);
            self.subgraph_count += 1;
            value
        });
        let own: Vec<String> = members
            .into_iter()
            .filter(|member| {
                member != &subgraph_id
                    && !self
                        .subgraphs
                        .iter()
                        .any(|subgraph| subgraph.members.contains(member))
            })
            .collect();
        if let Some(existing) = self
            .subgraphs
            .iter_mut()
            .find(|subgraph| subgraph.id == subgraph_id)
        {
            existing.members.extend(own);
            return subgraph_id;
        }
        let title = title_text.as_ref().map(read_label).unwrap_or(Label {
            text: String::new(),
            format: "text",
        });
        self.subgraphs.push(Subgraph {
            id: subgraph_id.clone(),
            title,
            members: own,
            direction: dir,
            classes: Vec::new(),
            styles: Vec::new(),
        });
        subgraph_id
    }

    fn is_subgraph(&self, id: &str) -> bool {
        self.subgraphs.iter().any(|subgraph| subgraph.id == id)
    }

    /// Takes the builder's model out of a builder the sandbox callback may still reference.
    #[must_use]
    pub fn finish(&mut self, title: Option<String>) -> Flowchart {
        let builder = std::mem::replace(self, Builder::new());
        builder.result(title)
    }

    /// `result(title)`: the model a parse produced, after subgraph style statements are folded in.
    #[must_use]
    pub fn result(mut self, title: Option<String>) -> Flowchart {
        let subgraph_ids: HashSet<String> = self
            .subgraphs
            .iter()
            .map(|subgraph| subgraph.id.clone())
            .collect();
        for subgraph in &mut self.subgraphs {
            if let Some(node) = self.nodes.get(&subgraph.id) {
                subgraph.styles.extend(node.styles.clone());
                subgraph.classes.extend(node.classes.clone());
            }
        }
        let default_style = self.default_edge_style.clone();
        let edges = self
            .edges
            .into_iter()
            .map(|mut edge| {
                let mut styles = default_style.clone();
                styles.append(&mut edge.styles);
                edge.styles = styles;
                edge
            })
            .collect();
        Flowchart {
            direction: self.dir,
            nodes: self
                .nodes
                .into_values()
                .filter(|node| !subgraph_ids.contains(&node.id))
                .collect(),
            edges,
            subgraphs: self.subgraphs,
            class_defs: self.class_defs.into_iter().collect(),
            title,
            accessible_title: self.accessible_title,
            accessible_description: self.accessible_description,
        }
    }
}

fn link_json(link: &LinkInfo) -> String {
    let mut object = Map::new();
    object.insert("type".to_owned(), Value::String(link.type_.clone()));
    object.insert("stroke".to_owned(), Value::String(link.stroke.clone()));
    if let Some(length) = link.length {
        object.insert("length".to_owned(), json!(length));
    }
    serde_json::to_string(&Value::Object(object)).unwrap_or_else(|_| "{}".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_grammar_call_reads_as_v8() {
        let mut builder = Builder::new();
        let error = builder
            .call("bogusName", "[]")
            .expect_err("an unknown grammar call fails");
        assert_eq!(error, "TypeError: yy.bogusName is not a function");
    }
}
