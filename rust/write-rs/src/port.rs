//! The Rust port of `packages/drawio/src/write.ts`.
//!
//! The original builds an xmldom document and serializes it; this port builds the same element
//! tree and writes it the way xmldom 0.9's `XMLSerializer` does: attributes in the order they were
//! first set, values escaped, and childless elements closed with `/>`. The argument arrives as the
//! JavaScript value the original sees, so its property reads and conversions follow JavaScript.

#![forbid(unsafe_code)]

mod js_value;

use serde_json::Value;

use crate::js;
use js_value::{elements, format_style, get, inner, nullish, to_js_string};

const HOST: &str = "Pairdraw";

/// An element as xmldom keeps it: `setAttribute` on a name it has replaces the value in place.
struct Node {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

impl Node {
    fn new(name: &str) -> Self {
        let (attributes, children) = (Vec::new(), Vec::new());
        Self {
            name: name.to_string(),
            attributes,
            children,
        }
    }

    fn set_text(&mut self, name: &str, value: String) {
        match self.attributes.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = value,
            None => self.attributes.push((name.to_string(), value)),
        }
    }

    /// `setAttribute(name, value)`, which stores `'' + value`.
    fn set(&mut self, name: &str, value: &Value) {
        self.set_text(name, to_js_string(value, false));
    }

    fn write(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (name, value) in &self.attributes {
            out.push_str(&format!(" {name}=\""));
            for c in value.chars() {
                match c {
                    '<' => out.push_str("&lt;"),
                    '>' => out.push_str("&gt;"),
                    '&' => out.push_str("&amp;"),
                    '"' => out.push_str("&quot;"),
                    '\t' | '\n' | '\r' => out.push_str(&format!("&#{};", u32::from(c))),
                    _ => out.push(c),
                }
            }
            out.push('"');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        self.children.iter().for_each(|child| child.write(out));
        out.push_str(&format!("</{}>", self.name));
    }
}

fn truthy(v: &Value) -> bool {
    if let Some(n) = js::as_number(v) {
        return n != 0.0 && !n.is_nan();
    }
    match v {
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => !nullish(v) && js::string_units(v).is_none_or(|u| !u.is_empty()),
    }
}

/// `v > 0`.
fn positive(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::String(s) => s.trim().parse::<f64>().is_ok_and(|n| n > 0.0),
        _ => js::as_number(v).is_some_and(|n| n > 0.0),
    }
}

/// The values `for (const x of v)` visits.
fn iterate(v: &Value) -> Result<Vec<Value>, String> {
    match (v, inner(v).as_array()) {
        (Value::String(s), _) => Ok(s.chars().map(|c| Value::String(c.into())).collect()),
        (_, Some(items)) => Ok(items.clone()),
        _ => Err("TypeError: value is not iterable".into()),
    }
}

/// `Object.entries(v)`.
fn entries(v: &Value) -> Result<Vec<(String, Value)>, String> {
    if nullish(v) {
        return Err("TypeError: Cannot convert undefined or null to object".into());
    }
    Ok(match elements(v) {
        Some(list) => (0..).map(|i: usize| i.to_string()).zip(list).collect(),
        None => inner(v)
            .as_object()
            .cloned()
            .into_iter()
            .flatten()
            .collect(),
    })
}

fn set_number(element: &mut Node, name: &str, value: &Value) {
    if js::as_number(value) != Some(0.0) {
        element.set(name, value);
    }
}

fn point(at: &Value, r#as: Option<&str>) -> Result<Node, String> {
    let mut element = Node::new("mxPoint");
    element.set("x", &get(at, "x")?);
    element.set("y", &get(at, "y")?);
    if let Some(r#as) = r#as {
        element.set_text("as", r#as.into());
    }
    Ok(element)
}

fn geometry(value: &Value) -> Result<Node, String> {
    let mut element = Node::new("mxGeometry");
    for name in ["x", "y", "width", "height"] {
        set_number(&mut element, name, &get(value, name)?);
    }
    if truthy(&get(value, "relative")?) {
        element.set_text("relative", "1".into());
    }
    element.set_text("as", "geometry".into());
    for name in ["sourcePoint", "targetPoint"] {
        let at = get(value, name)?;
        if truthy(&at) {
            element.children.push(point(&at, Some(name))?);
        }
    }
    let at = get(value, "points")?;
    if positive(&get(&at, "length")?) {
        let mut points = Node::new("mxArray");
        points.set_text("as", "points".into());
        for at in iterate(&at)? {
            points.children.push(point(&at, None)?);
        }
        element.children.push(points);
    }
    let offset = get(value, "offset")?;
    if truthy(&offset) {
        element.children.push(point(&offset, Some("offset"))?);
    }
    Ok(element)
}

/// A cell as draw.io writes it, wrapped in a `UserObject` when it carries attributes.
fn cell_element(cell: &Value) -> Result<Node, String> {
    let mut element = Node::new("mxCell");
    let attributes = entries(&get(cell, "attributes")?)?;
    let wrapped = !attributes.is_empty();
    if !wrapped {
        element.set("id", &get(cell, "id")?);
        element.set("value", &get(cell, "value")?);
    }
    let style = format_style(get(cell, "style")?)?;
    if !style.is_empty() {
        element.set_text("style", style);
    }
    element.set_text(&to_js_string(&get(cell, "kind")?, false), "1".into());
    if !truthy(&get(cell, "visible")?) {
        element.set_text("visible", "0".into());
    }
    element.set("parent", &get(cell, "parent")?);
    for name in ["source", "target"] {
        let end = get(cell, name)?;
        if truthy(&end) {
            element.set(name, &end);
        }
    }
    element.children.push(geometry(&get(cell, "geometry")?)?);
    if !wrapped {
        return Ok(element);
    }
    let mut wrapper = Node::new("UserObject");
    wrapper.set("label", &get(cell, "value")?);
    for (name, value) in &attributes {
        wrapper.set(name, value);
    }
    wrapper.set("id", &get(cell, "id")?);
    wrapper.children.push(element);
    Ok(wrapper)
}

fn page_element(page: &Value) -> Result<Node, String> {
    let mut diagram = Node::new("diagram");
    diagram.set("id", &get(page, "id")?);
    diagram.set("name", &get(page, "name")?);
    let mut model = Node::new("mxGraphModel");
    for (name, value) in entries(&get(page, "attributes")?)? {
        model.set(&name, &value);
    }
    let root_id = get(page, "rootId")?;
    let mut root = Node::new("root");
    let mut root_cell = Node::new("mxCell");
    root_cell.set("id", &root_id);
    root.children.push(root_cell);
    for layer in iterate(&get(page, "layers")?)? {
        let mut element = Node::new("mxCell");
        element.set("id", &get(&layer, "id")?);
        let name = get(&layer, "name")?;
        if truthy(&name) {
            element.set("value", &name);
        }
        if truthy(&get(&layer, "locked")?) {
            element.set_text("style", "locked=1;".into());
        }
        if !truthy(&get(&layer, "visible")?) {
            element.set_text("visible", "0".into());
        }
        element.set("parent", &root_id);
        root.children.push(element);
    }
    for cell in iterate(&get(page, "cells")?)? {
        root.children.push(cell_element(&cell)?);
    }
    model.children.push(root);
    diagram.children.push(model);
    Ok(diagram)
}

/// Port of `writeDrawIOFile` (`packages/drawio/src/write.ts:96`).
pub fn write_draw_io_file(file: Value) -> Result<String, String> {
    let unreadable = get(&file, "unreadable")?;
    if positive(&get(&unreadable, "length")?) {
        let Some(items) = inner(&unreadable).as_array() else {
            return Err("TypeError: file.unreadable.join is not a function".into());
        };
        let names: Vec<String> = items.iter().map(|v| to_js_string(v, true)).collect();
        return Err(format!(
            "Could not write the draw.io pages {}",
            names.join(", ")
        ));
    }
    let mut root = Node::new("mxfile");
    root.set_text("host", HOST.into());
    for page in iterate(&get(&file, "pages")?)? {
        root.children.push(page_element(&page)?);
    }
    let mut out = String::new();
    root.write(&mut out);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn writes_an_empty_file_and_refuses_unreadable_pages() {
        let empty = json!({ "pages": [], "unreadable": [] });
        assert_eq!(
            write_draw_io_file(empty).unwrap(),
            r#"<mxfile host="Pairdraw"/>"#
        );
        let error = write_draw_io_file(json!({ "pages": [], "unreadable": ["A", null] }));
        assert_eq!(error.unwrap_err(), "Could not write the draw.io pages A, ");
    }
}
