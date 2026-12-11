//! The Rust port of `packages/drawio/src/read.ts`.
//!
//! XML parsing is xmldom 0.9.12's, mirrored in `rust/shared/xmldom`; unpacking is fflate 0.8.3's,
//! mirrored in `rust/shared/fflate`, charged to the budget the way `inflate.ts` does for any
//! JavaScript value. Attribute values are UTF-16 code units, since a character reference such as
//! `&#xD800;` makes a string no Rust `String` holds.

#![forbid(unsafe_code)]

pub mod embedded;

use serde_json::{Map, Value, json};
use xmldom::{Document, NodeId, is_js_space};

use emit::js;

const MAX_INFLATED_BYTES: f64 = 32.0 * 1024.0 * 1024.0;
const STEP_BYTES: usize = 4096;

/// A parsed document and one of its elements.
#[derive(Clone, Copy)]
struct El<'a> {
    doc: &'a Document,
    id: NodeId,
}

impl<'a> El<'a> {
    fn local_name(self) -> &'a str {
        self.doc
            .element(self.id)
            .map_or("", |e| e.local_name.as_str())
    }

    fn attr(self, name: &str) -> Option<&'a [u16]> {
        self.doc.element(self.id)?.get_attribute(name)
    }

    fn attr_is(self, name: &str, value: &str) -> bool {
        self.attr(name)
            .is_some_and(|v| v.iter().copied().eq(value.encode_utf16()))
    }

    /// `getAttribute(name) ?? ''` as a JS string.
    fn attr_text(self, name: &str) -> Value {
        js::utf16_string(self.attr(name).unwrap_or_default())
    }

    /// `getAttribute(name)` as a JS string or null.
    fn attr_or_null(self, name: &str) -> Value {
        self.attr(name).map_or(Value::Null, js::utf16_string)
    }

    /// `childElements(element, name)`.
    fn children(self, name: Option<&str>) -> impl Iterator<Item = El<'a>> {
        let doc = self.doc;
        doc.children(self.id)
            .iter()
            .map(move |&id| El { doc, id })
            .filter(move |c| {
                doc.element(c.id).is_some() && name.is_none_or(|n| c.local_name() == n)
            })
    }

    fn first(self, name: &str) -> Option<El<'a>> {
        self.children(Some(name)).next()
    }

    /// `attributesOf(element, except)`.
    fn attributes_of(self, except: &[&str]) -> Value {
        let mut object = JsObject::default();
        for attr in self.doc.element(self.id).map_or(&[][..], |e| &e.attributes) {
            if !except.contains(&attr.name.as_str()) {
                object.set(&attr.name, js::utf16_string(&attr.value));
            }
        }
        object.into_value()
    }
}

/// A plain JavaScript object being filled by `obj[key] = value`: `__proto__` is not an own key,
/// and integer-like keys come first, in numeric order.
#[derive(Default)]
struct JsObject(Vec<(String, Value)>);

impl JsObject {
    fn set(&mut self, key: &str, value: Value) {
        if key == "__proto__" {
            return;
        }
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value,
            None => self.0.push((key.to_string(), value)),
        }
    }

    fn into_value(self) -> Value {
        let index = |k: &str| {
            let canonical =
                k == "0" || (!k.starts_with('0') && k.bytes().all(|b| b.is_ascii_digit()));
            k.parse::<u32>().ok().filter(|&n| canonical && n < u32::MAX)
        };
        let (mut indexed, named): (Vec<_>, Vec<_>) =
            self.0.into_iter().partition(|(k, _)| index(k).is_some());
        indexed.sort_by_key(|(k, _)| index(k));
        Value::Object(indexed.into_iter().chain(named).collect::<Map<_, _>>())
    }
}

fn is_space_unit(u: u16) -> bool {
    char::from_u32(u.into()).is_some_and(is_js_space)
}

/// `String.prototype.trim` over UTF-16 code units.
fn trim(units: &[u16]) -> &[u16] {
    let start = units
        .iter()
        .position(|&u| !is_space_unit(u))
        .unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|&u| !is_space_unit(u))
        .map_or(start, |e| e + 1);
    &units[start..end]
}

/// `Number.parseFloat`.
pub fn parse_float(units: &[u16]) -> f64 {
    let text = String::from_utf16_lossy(units);
    let s = text.trim_start_matches(is_js_space);
    let unsigned = s.strip_prefix(['+', '-']).unwrap_or(s);
    if unsigned.starts_with("Infinity") {
        return if s.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let b = s.as_bytes();
    let digits = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let sign = s.len() - unsigned.len();
    let mut end = digits(sign);
    let mut any = end > sign;
    if b.get(end) == Some(&b'.') {
        let fraction = digits(end + 1);
        any |= fraction > end + 1;
        end = fraction;
    }
    if !any {
        return f64::NAN;
    }
    if matches!(b.get(end), Some(b'e' | b'E')) {
        let at = end + 1 + usize::from(matches!(b.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(at);
        if exponent > at {
            end = exponent;
        }
    }
    s[..end].parse().unwrap_or(f64::NAN)
}

/// `number(element, name)`: the attribute as a finite number, else 0.
fn number(el: El, name: &str) -> Value {
    let value = parse_float(el.attr(name).unwrap_or_default());
    js::number(if value.is_finite() { value } else { 0.0 })
}

fn point_of(el: El) -> Value {
    json!({ "x": number(el, "x"), "y": number(el, "y") })
}

/// `parseStyle`.
pub fn parse_style(style: &[u16]) -> Value {
    let mut names = Vec::new();
    let mut values = JsObject::default();
    for part in style.split(|&u| u == u16::from(b';')) {
        let text = trim(part);
        if text.is_empty() {
            continue;
        }
        match text.iter().position(|&u| u == u16::from(b'=')) {
            None => names.push(js::utf16_string(text)),
            Some(eq) => {
                let key = String::from_utf16_lossy(&text[..eq]);
                values.set(&key, js::utf16_string(&text[eq + 1..]));
            }
        }
    }
    json!({ "names": names, "values": values.into_value() })
}

/// `styleFlag(parseStyle(style), key)`.
fn style_flag(style: &Value, key: &str) -> bool {
    style["values"].get(key).and_then(Value::as_str) == Some("1")
}

fn read_geometry(cell: El) -> Value {
    let Some(geometry) = cell.first("mxGeometry") else {
        return json!({
            "x": 0, "y": 0, "width": 0, "height": 0, "relative": false, "points": [],
            "sourcePoint": null, "targetPoint": null, "offset": null
        });
    };
    let points = geometry
        .children(Some("mxArray"))
        .find(|e| e.attr_is("as", "points"));
    let point = |r#as: &str| {
        let found = geometry
            .children(Some("mxPoint"))
            .find(|p| p.attr_is("as", r#as));
        found.map_or(Value::Null, point_of)
    };
    let points: Vec<Value> = points.map_or_else(Vec::new, |p| {
        p.children(Some("mxPoint")).map(point_of).collect()
    });
    json!({
        "x": number(geometry, "x"),
        "y": number(geometry, "y"),
        "width": number(geometry, "width"),
        "height": number(geometry, "height"),
        "relative": geometry.attr_is("relative", "1"),
        "points": points,
        "sourcePoint": point("sourcePoint"),
        "targetPoint": point("targetPoint"),
        "offset": point("offset"),
    })
}

/// `cellElements`: the cell, and its `UserObject` or `object` wrapper.
fn cell_elements(element: El) -> Option<(El, Option<El>)> {
    match element.local_name() {
        "mxCell" => Some((element, None)),
        "UserObject" | "object" => Some((element.first("mxCell")?, Some(element))),
        _ => None,
    }
}

fn read_cell(cell: El, wrapper: Option<El>, id: &[u16], parent: &[u16]) -> Value {
    let kind = if cell.attr_is("edge", "1") {
        "edge"
    } else {
        "vertex"
    };
    json!({
        "id": js::utf16_string(id),
        "parent": js::utf16_string(parent),
        "kind": kind,
        "value": wrapper.map_or_else(|| cell.attr_text("value"), |w| w.attr_text("label")),
        "style": parse_style(cell.attr("style").unwrap_or_default()),
        "geometry": read_geometry(cell),
        "visible": !cell.attr_is("visible", "0"),
        "source": cell.attr_or_null("source"),
        "target": cell.attr_or_null("target"),
        "attributes": wrapper.map_or_else(|| json!({}), |w| w.attributes_of(&["id", "label"])),
    })
}

/// `readModel`.
fn read_model(model: El, page_id: Value, page_name: Value) -> Option<Value> {
    let root = model.first("root")?;
    let mut read = Vec::new();
    for element in root.children(None) {
        let Some((cell, wrapper)) = cell_elements(element) else {
            continue;
        };
        let id = wrapper
            .unwrap_or(cell)
            .attr("id")
            .filter(|id| !id.is_empty());
        if let Some(id) = id {
            read.push((cell, wrapper, id, cell.attr("parent")));
        }
    }
    let root_id = read
        .iter()
        .find(|entry| entry.3.is_none_or(<[u16]>::is_empty))?
        .2;
    let (mut layers, mut cells) = (Vec::new(), Vec::new());
    for &(cell, wrapper, id, parent) in &read {
        let Some(parent) = parent.filter(|p| !p.is_empty()) else {
            continue;
        };
        let shown = cell.attr_is("vertex", "1") || cell.attr_is("edge", "1");
        if !shown && parent == root_id {
            let style = parse_style(cell.attr("style").unwrap_or_default());
            layers.push(json!({
                "id": js::utf16_string(id),
                "name": cell.attr_text("value"),
                "visible": !cell.attr_is("visible", "0"),
                "locked": style_flag(&style, "locked"),
            }));
        } else if shown {
            cells.push(read_cell(cell, wrapper, id, parent));
        }
    }
    Some(json!({
        "id": page_id,
        "name": page_name,
        "attributes": model.attributes_of(&[]),
        "rootId": js::utf16_string(root_id),
        "layers": layers,
        "cells": cells,
    }))
}

/// js-base64 3.9.3 `isValid`.
pub fn is_valid_base64(src: &str) -> bool {
    let s: String = src.chars().filter(|&c| !is_js_space(c)).collect();
    let s = s
        .strip_suffix("==")
        .or_else(|| s.strip_suffix('='))
        .unwrap_or(&s);
    let alnum = |c: char| c.is_ascii_alphanumeric();
    s.chars().all(|c| alnum(c) || c == '+' || c == '/')
        || s.chars().all(|c| alnum(c) || c == '-' || c == '_')
}

/// js-base64 3.9.3 `toUint8Array` on Node's `Uint8Array.fromBase64` (loose last chunk); `None`
/// where it throws.
pub fn to_uint8_array(src: &str) -> Option<Vec<u8>> {
    let sextet = |c: char| match c {
        'A'..='Z' => Some(c as u8 - b'A'),
        'a'..='z' => Some(c as u8 - b'a' + 26),
        '0'..='9' => Some(c as u8 - b'0' + 52),
        '+' | '-' => Some(62),
        '/' | '_' => Some(63),
        _ => None,
    };
    let values: Vec<u8> = src.chars().filter_map(sextet).collect();
    if values.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(values.len() * 3 / 4);
    for chunk in values.chunks(4) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &v)| n | u32::from(v) << (18 - 6 * i));
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    Some(out)
}

/// `Number(value)` for a budget's `remaining`; `Err` where mixing a bigint throws.
fn to_number(v: Option<&Value>) -> Result<f64, ()> {
    let Some(v) = v else { return Ok(f64::NAN) };
    if let Some(n) = js::as_number(v) {
        return Ok(n);
    }
    Ok(match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) => string_to_number(s),
        Value::Array(items) => match items.as_slice() {
            [] | [Value::Null] => 0.0,
            [one] if one.is_string() || js::as_number(one).is_some() => to_number(Some(one))?,
            _ => f64::NAN,
        },
        Value::Object(o) if o.contains_key("$bigint") => return Err(()),
        _ => f64::NAN,
    })
}

/// `Number(string)`.
fn string_to_number(text: &str) -> f64 {
    let s = text.trim_matches(is_js_space);
    let (radix, digits) = match s.get(..2) {
        Some("0x" | "0X") => (16, &s[2..]),
        Some("0o" | "0O") => (8, &s[2..]),
        Some("0b" | "0B") => (2, &s[2..]),
        _ => (10, s),
    };
    let unsigned = s.strip_prefix(['+', '-']).unwrap_or(s);
    match s {
        "" => 0.0,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ if radix != 10 && !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix)) => {
            let digit =
                |n: f64, c: char| n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0));
            u128::from_str_radix(digits, radix)
                .map_or_else(|_| digits.chars().fold(0.0, digit), |n| n as f64)
        }
        _ if radix != 10 || !unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.') => {
            f64::NAN
        }
        _ => s.parse().unwrap_or(f64::NAN),
    }
}

/// `budget.remaining -= length` and the overrun check; `Err` where the original throws.
fn charge(budget: &mut Value, length: usize) -> Result<(), ()> {
    let primitive = budget.is_null()
        || budget.is_boolean()
        || budget.is_string()
        || js::as_number(budget).is_some()
        || budget.get("$bigint").is_some();
    if primitive {
        return Err(());
    }
    let escaped = budget
        .as_object()
        .is_some_and(|o| o.len() == 1 && o.keys().all(|k| k.starts_with('$')));
    let object = if escaped {
        budget.get_mut("$object")
    } else {
        Some(&mut *budget)
    };
    let Some(object) = object.and_then(Value::as_object_mut) else {
        return Ok(());
    };
    let remaining = to_number(object.get("remaining"))? - length as f64;
    object.insert("remaining".into(), js::number(remaining));
    if remaining < 0.0 { Err(()) } else { Ok(()) }
}

/// `boundedInflate`.
pub fn bounded_inflate(data: &[u8], budget: &mut Value) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    let mut inflater = fflate::Inflate::new();
    for start in (0..data.len()).step_by(STEP_BYTES) {
        let end = start + STEP_BYTES;
        let mut ondata = |piece: &[u8]| {
            charge(budget, piece.len()).map_err(|()| String::new())?;
            output.extend_from_slice(piece);
            Ok(())
        };
        inflater
            .push(
                &data[start..end.min(data.len())],
                end >= data.len(),
                &mut ondata,
            )
            .ok()?;
    }
    Some(output)
}

/// `decodeURIComponent` of text whose every `%` starts an escape; `None` where it throws.
fn decode_uri_component(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            bytes.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(bytes).ok()
}

fn is_hex_pair(b: &[u8], at: usize) -> bool {
    b.get(at).is_some_and(u8::is_ascii_hexdigit) && b.get(at + 1).is_some_and(u8::is_ascii_hexdigit)
}

/// `percentDecoded`.
pub fn percent_decoded(text: &str) -> String {
    let b = text.as_bytes();
    let mut escaped = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        escaped.push(c);
        if c == '%' && !is_hex_pair(b, i + 1) {
            escaped.push_str("25");
        }
    }
    if let Some(decoded) = decode_uri_component(&escaped) {
        return decoded;
    }
    let (b, mut out, mut i) = (escaped.as_bytes(), String::new(), 0);
    while i < b.len() {
        let mut end = i;
        while b.get(end) == Some(&b'%') && is_hex_pair(b, end + 1) {
            end += 3;
        }
        if end > i {
            let run = &escaped[i..end];
            out.push_str(&decode_uri_component(run).unwrap_or_else(|| run.to_string()));
            i = end;
        } else {
            let c = escaped[i..].chars().next().unwrap_or_default();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// `inflateDiagram`.
fn inflate_diagram(text: &[u16], budget: &mut Value) -> Option<String> {
    let encoded = String::from_utf16_lossy(trim(text));
    if encoded.is_empty() || !is_valid_base64(&encoded) {
        return None;
    }
    let bytes = bounded_inflate(&to_uint8_array(&encoded)?, budget)?;
    let decoded = String::from_utf8_lossy(&bytes);
    Some(percent_decoded(
        decoded.strip_prefix('\u{feff}').unwrap_or(&decoded),
    ))
}

/// `readDiagram`: the page, or `Err` with the name of a page it could not read.
fn read_diagram(diagram: El, index: usize, budget: &mut Value) -> Result<Value, Value> {
    let name = match diagram.attr("name") {
        Some(name) if !name.is_empty() => js::utf16_string(name),
        _ => Value::String(format!("Page {}", index + 1)),
    };
    let id = diagram.attr("id").map_or_else(
        || Value::String(format!("page-{}", index + 1)),
        js::utf16_string,
    );
    let page = match diagram.first("mxGraphModel") {
        Some(model) => read_model(model, id, name.clone()),
        None => {
            let xml = inflate_diagram(&diagram.doc.text_content(diagram.id), budget);
            let doc = xml
                .filter(|x| !x.is_empty())
                .and_then(|x| xmldom::parse_from_string(&x).ok());
            let root = doc.as_ref().and_then(|d| {
                Some(El {
                    doc: d,
                    id: d.document_element()?,
                })
            });
            let model = root.filter(|r| r.local_name() == "mxGraphModel");
            model.and_then(|m| read_model(m, id, name.clone()))
        }
    };
    page.ok_or(name)
}

/// `readDrawIORoot` over a parsed `xmldom::Document` and root element id.
pub fn read_root_doc(doc: &Document, id: NodeId, budget: &mut Value) -> Option<Value> {
    read_root(El { doc, id }, budget)
}

/// `readDrawIORoot`.
fn read_root(root: El, budget: &mut Value) -> Option<Value> {
    if root.local_name() == "mxGraphModel" {
        let page = read_model(root, json!("page-1"), json!("Page 1"))?;
        return Some(json!({ "pages": [page], "unreadable": [] }));
    }
    if root.local_name() != "mxfile" {
        return None;
    }
    let (mut pages, mut unreadable) = (Vec::new(), Vec::new());
    for (index, diagram) in root.children(Some("diagram")).enumerate() {
        match read_diagram(diagram, index, budget) {
            Ok(page) => pages.push(page),
            Err(name) => unreadable.push(name),
        }
    }
    Some(json!({ "pages": pages, "unreadable": unreadable }))
}

/// Port of `parseDrawIOFile` (`packages/drawio/src/read.ts:163`). The caller's budget is
/// charged in place; `undefined` gets a fresh default one.
pub fn parse_draw_io_file(source: String, budget: &mut Value) -> Result<Value, String> {
    let mut fresh = json!({ "remaining": js::number(MAX_INFLATED_BYTES) });
    let budget = if js::is_undefined(budget) {
        &mut fresh
    } else {
        budget
    };
    let Ok(doc) = xmldom::parse_from_string(&source) else {
        return Ok(Value::Null);
    };
    let Some(id) = doc.document_element() else {
        return Ok(Value::Null);
    };
    Ok(read_root(El { doc: &doc, id }, budget).unwrap_or(Value::Null))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn parses_floats_as_javascript_does() {
        for (text, n) in [
            (" 12px", 12.0),
            ("1e3", 1e3),
            (".5", 0.5),
            ("+.5e-2", 0.005),
            ("0x10", 0.0),
            ("1e", 1.0),
        ] {
            assert_eq!(parse_float(&units(text)), n, "{text}");
        }
        assert!(parse_float(&units("abc")).is_nan());
        assert_eq!(parse_float(&units("-Infinity")), f64::NEG_INFINITY);
    }

    #[test]
    fn decodes_base64_loosely() {
        assert!(is_valid_base64(" QUJD== "));
        assert!(!is_valid_base64("QUJD==="));
        assert_eq!(to_uint8_array("QUI"), Some(b"AB".to_vec()));
        assert_eq!(to_uint8_array("QUJDR"), None);
    }

    #[test]
    fn keeps_stray_percents() {
        assert_eq!(percent_decoded("50% done%20%E2%82%AC"), "50% done €");
        assert_eq!(percent_decoded("%41 %FF"), "A %FF");
    }

    #[test]
    fn orders_style_keys_as_an_object() {
        let style = parse_style(&units(" b=1 ;; name;1=x;0=y;__proto__=z;b=2"));
        assert_eq!(
            style,
            json!({ "names": ["name"], "values": { "0": "y", "1": "x", "b": "2" } })
        );
    }
}
