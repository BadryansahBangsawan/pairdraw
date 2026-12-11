//! The Rust port of `packages/drawio/src/write.ts` (`writeDrawIOFile`) and `style.ts`'s
//! `formatStyle`, the plain-value half of draw.io writing: a `DrawIOFile` as JSON goes to the XML
//! text draw.io opens.
//!
//! The document is the one `write.ts` builds: a namespace-less `<mxfile>` whose pages are
//! uncompressed `<diagram>` elements. xmldom 0.9.12's serializer, which the original writes the
//! document with, escapes `<`, `>`, `&` and `"` in attribute values and writes tab, line feed and
//! carriage return as `&#9;`, `&#10;` and `&#13;`; an element without children closes as `<tag/>`.
//! The text is UTF-16, since a label can hold a lone surrogate that no Rust `String` holds.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

/// `String(number)` as JavaScript writes it.
pub fn number(value: f64) -> String {
    ryu_js::Buffer::new().format(value).to_owned()
}

/// A string as sent by the recorder (`emit::js::utf16_string`): plain, or `{"$utf16": [...]}`.
fn string_units(value: &Value) -> Option<Vec<u16>> {
    match value {
        Value::String(s) => Some(s.encode_utf16().collect()),
        Value::Object(o) if o.len() == 1 => o
            .get("$utf16")?
            .as_array()?
            .iter()
            .map(|u| u.as_u64().and_then(|u| u16::try_from(u).ok()))
            .collect(),
        _ => None,
    }
}

/// `String(value)` for a `DrawIOFile` field; `undefined` for one that is missing.
pub fn js_string(value: Option<&Value>) -> Vec<u16> {
    match value {
        None => "undefined".encode_utf16().collect(),
        Some(value) => units_of(value),
    }
}

fn units_of(value: &Value) -> Vec<u16> {
    match value {
        Value::String(s) => s.encode_utf16().collect(),
        Value::Number(n) => match n.as_f64() {
            Some(n) => number(n).encode_utf16().collect(),
            None => "NaN".encode_utf16().collect(),
        },
        Value::Bool(b) => b.to_string().encode_utf16().collect(),
        Value::Null => "null".encode_utf16().collect(),
        Value::Array(items) => {
            let mut out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(u16::from(b','));
                }
                if item.is_null() {
                    continue;
                }
                out.extend(units_of(item));
            }
            out
        }
        Value::Object(_) => "[object Object]".encode_utf16().collect(),
    }
}

/// The keys of a JSON object in `Object.keys` order: an integer-like key first, ascending, then
/// the rest in insertion order.
fn js_keys(map: &Map<String, Value>) -> Vec<&String> {
    let index_key = |key: &String| -> Option<u32> {
        if key.is_empty() || (key.len() > 1 && key.starts_with('0')) {
            return None;
        }
        if !key.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        key.parse::<u32>().ok().filter(|n| *n < 4_294_967_295)
    };
    let mut indices: Vec<(u32, &String)> = Vec::new();
    let mut rest: Vec<&String> = Vec::new();
    for key in map.keys() {
        match index_key(key) {
            Some(index) => indices.push((index, key)),
            None => rest.push(key),
        }
    }
    indices.sort_by_key(|(index, _)| *index);
    indices
        .into_iter()
        .map(|(_, key)| key)
        .chain(rest)
        .collect()
}

/// `formatStyle(style)` (`style.ts:15`): the names, then `key=value;` pairs, in order.
pub fn format_style(style: &Value) -> Vec<u16> {
    let Some(object) = style.as_object() else {
        return Vec::new();
    };
    let mut out: Vec<u16> = Vec::new();
    if let Some(Value::Array(names)) = object.get("names") {
        for name in names {
            out.extend(string_units(name).unwrap_or_default());
            out.push(u16::from(b';'));
        }
    }
    if let Some(Value::Object(values)) = object.get("values") {
        for key in js_keys(values) {
            let Some(value) = values.get(key) else {
                continue;
            };
            out.extend(key.encode_utf16());
            out.push(u16::from(b'='));
            out.extend(units_of(value));
            out.push(u16::from(b';'));
        }
    }
    out
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// A growing UTF-16 text.
#[derive(Default)]
struct Out {
    units: Vec<u16>,
}

impl Out {
    fn push(&mut self, text: &str) {
        self.units.extend(text.encode_utf16());
    }

    fn push_units(&mut self, units: &[u16]) {
        self.units.extend_from_slice(units);
    }

    fn attr(&mut self, name: &str, value: &[u16]) {
        self.push(" ");
        self.push(name);
        self.push("=\"");
        for unit in value {
            match unit {
                0x3C => self.push("&lt;"),
                0x3E => self.push("&gt;"),
                0x26 => self.push("&amp;"),
                0x22 => self.push("&quot;"),
                0x09 => self.push("&#9;"),
                0x0A => self.push("&#10;"),
                0x0D => self.push("&#13;"),
                other => self.units.push(*other),
            }
        }
        self.push("\"");
    }

    fn attr_text(&mut self, name: &str, value: &str) {
        let units: Vec<u16> = value.encode_utf16().collect();
        self.attr(name, &units);
    }
}

/// `setNumber(element, name, value)`: a number, unless it is zero.
fn set_number(out: &mut Out, name: &str, value: Option<&Value>) {
    let n = value.and_then(Value::as_f64);
    if n.is_none_or(|n| n != 0.0) {
        out.attr(name, &js_string(value));
    }
}

/// `point(document, at, as?)` (`write.ts:17`).
fn point(out: &mut Out, at: &Value, as_: Option<&str>) {
    out.push("<mxPoint");
    out.attr("x", &js_string(at.get("x")));
    out.attr("y", &js_string(at.get("y")));
    if let Some(as_) = as_ {
        out.attr_text("as", as_);
    }
    out.push("/>");
}

/// `geometry(document, value)` (`write.ts:21`).
fn geometry(out: &mut Out, value: &Value) {
    out.push("<mxGeometry");
    set_number(out, "x", value.get("x"));
    set_number(out, "y", value.get("y"));
    set_number(out, "width", value.get("width"));
    set_number(out, "height", value.get("height"));
    if value.get("relative").is_some_and(truthy) {
        out.attr_text("relative", "1");
    }
    out.attr_text("as", "geometry");
    let mut has_children = false;
    let mut children = Out::default();
    if let Some(source) = value.get("sourcePoint").filter(|v| truthy(v)) {
        has_children = true;
        point(&mut children, source, Some("sourcePoint"));
    }
    if let Some(target) = value.get("targetPoint").filter(|v| truthy(v)) {
        has_children = true;
        point(&mut children, target, Some("targetPoint"));
    }
    if let Some(Value::Array(points)) = value.get("points")
        && !points.is_empty()
    {
        has_children = true;
        children.push("<mxArray");
        children.attr_text("as", "points");
        children.push(">");
        for at in points {
            point(&mut children, at, None);
        }
        children.push("</mxArray>");
    }
    if let Some(offset) = value.get("offset").filter(|v| truthy(v)) {
        has_children = true;
        point(&mut children, offset, Some("offset"));
    }
    if has_children {
        out.push(">");
        out.push_units(&children.units);
        out.push("</mxGeometry>");
    } else {
        out.push("/>");
    }
}

/// The `<mxCell>` a cell writes, without the `UserObject` wrapper.
fn cell_core(out: &mut Out, cell: &Value, wrapped: bool) {
    out.push("<mxCell");
    if !wrapped {
        out.attr("id", &js_string(cell.get("id")));
        out.attr("value", &js_string(cell.get("value")));
    }
    if let Some(style) = cell.get("style") {
        let style = format_style(style);
        if !style.is_empty() {
            out.attr("style", &style);
        }
    }
    // `element.setAttribute(cell.kind, '1')`: the kind itself names the attribute.
    out.push(" ");
    out.push_units(&js_string(cell.get("kind")));
    out.push("=\"1\"");
    if cell.get("visible").is_some_and(|v| !truthy(v)) {
        out.attr_text("visible", "0");
    }
    out.attr("parent", &js_string(cell.get("parent")));
    if let Some(source) = cell.get("source").filter(|v| truthy(v)) {
        out.attr("source", &js_string(Some(source)));
    }
    if let Some(target) = cell.get("target").filter(|v| truthy(v)) {
        out.attr("target", &js_string(Some(target)));
    }
    out.push(">");
    if let Some(value) = cell.get("geometry") {
        geometry(out, value);
    }
    out.push("</mxCell>");
}

/// `cellElement(document, cell)` (`write.ts:43`): a cell, wrapped in a `UserObject` when it
/// carries attributes.
fn cell_element(out: &mut Out, cell: &Value) {
    let attributes = match cell.get("attributes") {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    };
    let wrapped = !attributes.is_empty();
    if !wrapped {
        cell_core(out, cell, false);
        return;
    }
    out.push("<UserObject");
    out.attr("label", &js_string(cell.get("value")));
    for key in js_keys(&attributes) {
        if let Some(value) = attributes.get(key) {
            out.attr(key, &js_string(Some(value)));
        }
    }
    out.attr("id", &js_string(cell.get("id")));
    out.push(">");
    cell_core(out, cell, true);
    out.push("</UserObject>");
}

/// `pageElement(document, page)` (`write.ts:75`).
fn page_element(out: &mut Out, page: &Value) {
    out.push("<diagram");
    out.attr("id", &js_string(page.get("id")));
    out.attr("name", &js_string(page.get("name")));
    out.push("><mxGraphModel");
    if let Some(Value::Object(attributes)) = page.get("attributes") {
        for key in js_keys(attributes) {
            if let Some(value) = attributes.get(key) {
                out.attr(key, &js_string(Some(value)));
            }
        }
    }
    out.push("><root><mxCell");
    out.attr("id", &js_string(page.get("rootId")));
    out.push("/>");
    if let Some(Value::Array(layers)) = page.get("layers") {
        for layer in layers {
            out.push("<mxCell");
            out.attr("id", &js_string(layer.get("id")));
            if layer.get("name").is_some_and(truthy) {
                out.attr("value", &js_string(layer.get("name")));
            }
            if layer.get("locked").is_some_and(truthy) {
                out.attr_text("style", "locked=1;");
            }
            if layer.get("visible").is_some_and(|v| !truthy(v)) {
                out.attr_text("visible", "0");
            }
            out.attr("parent", &js_string(page.get("rootId")));
            out.push("/>");
        }
    }
    if let Some(Value::Array(cells)) = page.get("cells") {
        for cell in cells {
            cell_element(out, cell);
        }
    }
    out.push("</root></mxGraphModel></diagram>");
}

/// `writeDrawIOFile(file)` (`write.ts:92`), as UTF-16 text or the error it throws.
pub fn write_draw_io_file(file: &Value) -> Result<Vec<u16>, String> {
    let unreadable: Vec<Vec<u16>> = match file.get("unreadable") {
        Some(Value::Array(names)) => names
            .iter()
            .map(|n| string_units(n).unwrap_or_default())
            .collect(),
        _ => Vec::new(),
    };
    if !unreadable.is_empty() {
        let mut message = String::from("Could not write the draw.io pages ");
        for (index, name) in unreadable.iter().enumerate() {
            if index > 0 {
                message.push_str(", ");
            }
            message.push_str(&String::from_utf16_lossy(name));
        }
        return Err(message);
    }
    let mut out = Out::default();
    out.push("<mxfile");
    out.attr_text("host", "Pairdraw");
    let pages: &[Value] = match file.get("pages") {
        Some(Value::Array(pages)) => pages,
        _ => &[],
    };
    if pages.is_empty() {
        out.push("/>");
        return Ok(out.units);
    }
    out.push(">");
    for page in pages {
        page_element(&mut out, page);
    }
    out.push("</mxfile>");
    Ok(out.units)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn formats_style_names_then_pairs_in_order() {
        let units = format_style(
            &json!({ "names": ["ellipse"], "values": { "fillColor": "#fff", "rounded": "1" } }),
        );
        assert_eq!(
            String::from_utf16_lossy(&units),
            "ellipse;fillColor=#fff;rounded=1;"
        );
    }

    #[test]
    fn escapes_attribute_values_as_xmldom_does() {
        let mut out = Out::default();
        let units: Vec<u16> = "a<&>\"\t\n\r'".encode_utf16().collect();
        out.attr("v", &units);
        assert_eq!(
            String::from_utf16_lossy(&out.units),
            " v=\"a&lt;&amp;&gt;&quot;&#9;&#10;&#13;'\""
        );
    }

    #[test]
    fn writes_js_numbers() {
        assert_eq!(number(1.0), "1");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(1.5), "1.5");
    }

    #[test]
    fn writes_an_empty_cell_self_closed() {
        let file = json!({
            "pages": [{
                "id": "p",
                "name": "Page",
                "attributes": { "grid": "1", "gridSize": "10" },
                "rootId": "0",
                "layers": [{ "id": "1", "name": "", "visible": true, "locked": false }],
                "cells": [{
                    "id": "2",
                    "parent": "1",
                    "kind": "vertex",
                    "value": "",
                    "style": { "names": [], "values": {} },
                    "geometry": { "x": 1, "y": 0, "width": 2, "height": 0, "relative": false, "points": [], "sourcePoint": null, "targetPoint": null, "offset": null }
                }]
            }],
            "unreadable": []
        });
        assert_eq!(
            String::from_utf16_lossy(&write_draw_io_file(&file).expect("written")),
            "<mxfile host=\"Pairdraw\"><diagram id=\"p\" name=\"Page\"><mxGraphModel grid=\"1\" gridSize=\"10\"><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/><mxCell id=\"2\" value=\"\" vertex=\"1\" parent=\"1\"><mxGeometry x=\"1\" width=\"2\" as=\"geometry\"/></mxCell></root></mxGraphModel></diagram></mxfile>"
        );
    }

    #[test]
    fn wraps_a_cell_that_carries_attributes() {
        let file = json!({
            "pages": [{
                "id": "p", "name": "Page", "attributes": {}, "rootId": "0", "layers": [],
                "cells": [{
                    "id": "9", "parent": "0", "kind": "vertex", "value": "Linked",
                    "attributes": { "link": "https://example.com", "placeholders": "1" },
                    "style": { "names": [], "values": {} },
                    "geometry": { "x": 0, "y": 0, "width": 0, "height": 0, "relative": false, "points": [], "sourcePoint": null, "targetPoint": null, "offset": null }
                }]
            }],
            "unreadable": []
        });
        assert_eq!(
            String::from_utf16_lossy(&write_draw_io_file(&file).expect("written")),
            "<mxfile host=\"Pairdraw\"><diagram id=\"p\" name=\"Page\"><mxGraphModel><root><mxCell id=\"0\"/><UserObject label=\"Linked\" link=\"https://example.com\" placeholders=\"1\" id=\"9\"><mxCell vertex=\"1\" parent=\"0\"><mxGeometry as=\"geometry\"/></mxCell></UserObject></root></mxGraphModel></diagram></mxfile>"
        );
    }

    #[test]
    fn refuses_pages_it_could_not_read() {
        let file = json!({ "pages": [], "unreadable": ["Broken", "Gone"] });
        assert_eq!(
            write_draw_io_file(&file),
            Err(String::from(
                "Could not write the draw.io pages Broken, Gone"
            ))
        );
    }
}
