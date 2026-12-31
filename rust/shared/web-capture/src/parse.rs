//! `parse.ts`: reading a capture and normalizing it for import.

use std::collections::HashSet;
use std::sync::LazyLock;

use serde_json::{Map, Value};

use crate::format::{WebCapture, WebCaptureReadError, WebCaptureReadResult};
use crate::limits::{
    MAX_CAPTURE_DEPTH, MAX_CAPTURE_ELEMENTS, MAX_CAPTURE_JSON_LENGTH, WEB_CAPTURE_FORMAT,
};
use crate::record::{arr, get, map, str_of};
use crate::schema::web_capture_schema;
use crate::styles::is_captured_style_property;
use crate::urls::{is_js_space, safe_image_source, safe_link_url};

/// Attributes a layer can use: names, links, images, control kinds, and accessible labels.
static KEPT_ATTRIBUTES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    [
        "id",
        "class",
        "href",
        "src",
        "alt",
        "title",
        "type",
        "role",
        "aria-label",
        "lang",
        "dir",
    ]
    .into_iter()
    .collect()
});

/// Elements that never draw, whatever a capture claims.
static DROPPED_TAGS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    [
        "script", "style", "link", "meta", "head", "title", "template", "noscript", "iframe",
        "frame", "object", "embed", "base",
    ]
    .into_iter()
    .collect()
});

/// JSON nesting a capture within `MAX_CAPTURE_DEPTH` takes: an object and a `children` array per
/// element, the capture around the root, and the records of the deepest element, with room to
/// spare. Deeper values are refused before validation, whose recursion they could overflow.
const MAX_JSON_NESTING: usize = 2 * MAX_CAPTURE_DEPTH + 16;

/// Whether a value nests deeper than `limit`, walked without recursion; a cycle counts as deep.
fn nests_deeper_than(value: &Value, limit: usize) -> bool {
    let mut pending: Vec<(&Value, usize)> = vec![(value, 0)];
    while let Some((value, depth)) = pending.pop() {
        let children: Vec<&Value> = match value {
            Value::Object(entries) => entries.values().collect(),
            Value::Array(items) => items.iter().collect(),
            _ => continue,
        };
        if depth >= limit {
            return true;
        }
        for child in children {
            pending.push((child, depth + 1));
        }
    }
    false
}

/// Whether JSON opens more than `limit` brackets at once, outside its texts.
fn text_nests_deeper_than(json: &str, limit: usize) -> bool {
    let (mut depth, mut quoted, mut escaped) = (0_usize, false, false);
    for byte in json.bytes() {
        match (byte, quoted) {
            _ if escaped => escaped = false,
            (b'\\', true) => escaped = true,
            (b'"', _) => quoted = !quoted,
            (b'{' | b'[', false) => {
                depth += 1;
                if depth > limit {
                    return true;
                }
            }
            (b'}' | b']', false) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}

/// `captureHeaderSchema`: a loose object read first, so a capture from a newer capturer is told
/// apart from a damaged one.
fn capture_header(value: &Value) -> Option<f64> {
    let object = map(value)?;
    if object.get("format") != Some(&Value::String(WEB_CAPTURE_FORMAT.to_owned())) {
        return None;
    }
    object.get("version").and_then(Value::as_f64)
}

struct Budget {
    elements: usize,
    truncated: bool,
}

fn kept_attributes(attrs: &Map<String, Value>, base: Option<&str>) -> Map<String, Value> {
    let mut kept = Map::new();
    for (name, value) in attrs {
        if !KEPT_ATTRIBUTES.contains(name.as_str()) {
            continue;
        }
        let text = str_of(value).unwrap_or("");
        if name == "href" {
            if let Some(href) = safe_link_url(text, base) {
                kept.insert("href".into(), Value::String(href));
            }
        } else if name == "src" {
            if let Some(src) = safe_image_source(text, base) {
                kept.insert("src".into(), Value::String(src));
            }
        } else {
            kept.insert(name.clone(), value.clone());
        }
    }
    kept
}

/// The `url(...)` sources of a value, with the spans they occupy: `url\\(\\s*(['"]?)(.*?)\\1\\s*\\)`
/// written out, since the regex engine has no backreference.
fn background_urls(value: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut search = 0;
    while let Some(found) = value[search..].find("url(") {
        let start = search + found;
        let after = start + 4;
        let mut at = value[after..].char_indices().peekable();
        let mut content_start = after;
        while let Some((index, c)) = at.peek() {
            if is_js_space(*c) {
                content_start = after + index + c.len_utf8();
                at.next();
            } else {
                break;
            }
        }
        let rest = &value[content_start..];
        let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'');
        let mut matched = None;
        if let Some(quote) = quote {
            let quoted_start = content_start + quote.len_utf8();
            if let Some(close) = value[quoted_start..].find(quote) {
                let close = quoted_start + close;
                let mut index = close + quote.len_utf8();
                while let Some(c) = value[index..].chars().next() {
                    if !is_js_space(c) {
                        break;
                    }
                    index += c.len_utf8();
                }
                if value[index..].starts_with(')') {
                    matched = Some((start, index + 1, &value[quoted_start..close]));
                }
            }
        }
        if matched.is_none()
            && let Some(close) = value[content_start..].find(')')
        {
            let close = content_start + close;
            let content = &value[content_start..close];
            let trimmed = content.trim_end_matches(is_js_space);
            matched = Some((start, close + 1, trimmed));
        }
        if quote.is_some() && matched.is_none() {
            // A quoted source without a closing quote or parenthesis is no match at all.
            search = content_start;
            continue;
        }
        match matched {
            Some((start, end, source)) => {
                out.push((start, end, source));
                search = end;
            }
            None => break,
        }
    }
    out
}

/// A `background-image` list with every `url(...)` source limited to what an image layer may
/// keep; a layer whose source is unsafe is dropped, and a list left empty paints nothing.
/// Gradient layers carry no address and pass through as written.
fn kept_background_image(value: &str, base: Option<&str>) -> Option<String> {
    let mut layers: Vec<String> = Vec::new();
    let mut cursor = 0usize;
    let mut dropped = false;
    for (start, end, source) in background_urls(value) {
        match safe_image_source(source, base) {
            Some(source) => {
                layers.push(format!("{}url(\"{source}\")", &value[cursor..start]));
            }
            None => dropped = true,
        }
        cursor = end;
    }
    if cursor == 0 && !dropped {
        return Some(value.to_owned());
    }
    layers.push(value[cursor..].to_owned());
    // Split at top-level commas only: a gradient's own commas stay inside its parentheses.
    let joined = layers.concat();
    let mut kept: Vec<String> = Vec::new();
    let mut depth = 0i64;
    let mut current = String::new();
    for character in joined.chars() {
        if character == '(' {
            depth += 1;
        } else if character == ')' {
            depth -= 1;
        }
        if character == ',' && depth == 0 {
            kept.push(std::mem::take(&mut current));
            continue;
        }
        current.push(character);
    }
    kept.push(current);
    let painted: Vec<&str> = kept
        .iter()
        .map(|layer| layer.trim())
        .filter(|layer| !layer.is_empty() && *layer != "none")
        .collect();
    (!painted.is_empty()).then(|| painted.join(", "))
}

fn kept_style(style: &Map<String, Value>, base: Option<&str>) -> Map<String, Value> {
    let mut kept = Map::new();
    for (property, value) in style {
        if !is_captured_style_property(property) {
            continue;
        }
        if property == "background-image" {
            if let Some(image) = kept_background_image(value.as_str().unwrap_or(""), base) {
                kept.insert(property.clone(), Value::String(image));
            }
            continue;
        }
        kept.insert(property.clone(), value.clone());
    }
    kept
}

fn normalize_element(
    element: &Value,
    base: Option<&str>,
    depth: usize,
    budget: &mut Budget,
) -> Value {
    let mut children: Vec<Value> = Vec::new();
    for child in arr(get(element, "children").unwrap_or(&Value::Null))
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        if get(child, "type").and_then(str_of) == Some("text") {
            children.push(child.clone());
            continue;
        }
        let tag = get(child, "tagName").and_then(str_of).unwrap_or("");
        if DROPPED_TAGS.contains(tag) {
            continue;
        }
        if depth + 1 > MAX_CAPTURE_DEPTH || budget.elements >= MAX_CAPTURE_ELEMENTS {
            budget.truncated = true;
            continue;
        }
        budget.elements += 1;
        children.push(normalize_element(child, base, depth + 1, budget));
    }
    let mut normalized = Map::new();
    normalized.insert("type".into(), Value::String("element".into()));
    normalized.insert(
        "tagName".into(),
        get(element, "tagName").cloned().unwrap_or(Value::Null),
    );
    normalized.insert(
        "attrs".into(),
        Value::Object(kept_attributes(
            map(get(element, "attrs").unwrap_or(&Value::Null)).unwrap_or(&Map::new()),
            base,
        )),
    );
    if let Some(box_value) = get(element, "box") {
        normalized.insert("box".into(), box_value.clone());
    }
    normalized.insert(
        "computedStyle".into(),
        Value::Object(kept_style(
            map(get(element, "computedStyle").unwrap_or(&Value::Null)).unwrap_or(&Map::new()),
            base,
        )),
    );
    normalized.insert("children".into(), Value::Array(children));
    Value::Object(normalized)
}

/// A capture as an import may use it: only the attributes and properties layers read, links
/// limited to http, https, and mailto, images limited to raster data URLs and http(s) addresses,
/// and at most `MAX_CAPTURE_ELEMENTS` elements. Captures come from any page, so every reader
/// goes through this.
pub fn normalize_web_capture(capture: &WebCapture) -> WebCapture {
    let mut budget = Budget {
        elements: 1,
        truncated: false,
    };
    let base = get(capture, "source")
        .and_then(|source| get(source, "url"))
        .and_then(str_of);
    let root = normalize_element(
        get(capture, "root").unwrap_or(&Value::Null),
        base,
        0,
        &mut budget,
    );
    let mut normalized = map(capture).cloned().unwrap_or_default();
    normalized.insert("root".into(), root);
    let truncated = crate::record::truthy(get(capture, "truncated")) || budget.truncated;
    normalized.insert("truncated".into(), Value::Bool(truncated));
    Value::Object(normalized)
}

/// Reads a capture that is already a value, such as one a capturer handed over.
pub fn read_web_capture(value: &Value) -> WebCaptureReadResult {
    if nests_deeper_than(value, MAX_JSON_NESTING) {
        return WebCaptureReadResult::Err(WebCaptureReadError::Invalid);
    }
    let Some(version) = capture_header(value) else {
        return WebCaptureReadResult::Err(WebCaptureReadError::Invalid);
    };
    if version != crate::limits::WEB_CAPTURE_VERSION {
        return WebCaptureReadResult::Err(WebCaptureReadError::UnsupportedVersion);
    }
    if !web_capture_schema(value) {
        return WebCaptureReadResult::Err(WebCaptureReadError::Invalid);
    }
    WebCaptureReadResult::Ok(normalize_web_capture(value))
}

/// Reads a capture serialized as JSON, as files and clipboard payloads hold it.
pub fn parse_web_capture(text: &str) -> WebCaptureReadResult {
    if text.encode_utf16().count() > MAX_CAPTURE_JSON_LENGTH {
        return WebCaptureReadResult::Err(WebCaptureReadError::TooLarge);
    }
    // Counted first, because the reader calls itself once a level; its own limit is 128, which is 63 elements.
    if text_nests_deeper_than(text, MAX_JSON_NESTING) {
        return WebCaptureReadResult::Err(WebCaptureReadError::Invalid);
    }
    let mut reader = serde_json::Deserializer::from_str(text);
    reader.disable_recursion_limit();
    let mut values = reader.into_iter::<Value>();
    let (Some(Ok(value)), None) = (values.next(), values.next()) else {
        return WebCaptureReadResult::Err(WebCaptureReadError::Invalid);
    };
    read_web_capture(&value)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A capture of `levels` elements in one another, as text.
    fn nested(levels: usize) -> String {
        let open =
            r#"{"type":"element","tagName":"div","attrs":{},"computedStyle":{},"children":["#;
        let head = json!({
            "format": WEB_CAPTURE_FORMAT, "version": 1, "scope": "page",
            "source": { "url": "https://example.com/", "title": "Deep" },
            "capturedAt": "2026-01-01T00:00:00.000Z",
            "viewport": { "width": 800, "height": 600, "devicePixelRatio": 1 },
            "fonts": [], "truncated": false,
        })
        .to_string();
        let root = format!("{}{}", open.repeat(levels), "]}".repeat(levels));
        format!("{},\"root\":{root}}}", &head[..head.len() - 1])
    }

    fn levels_of(read: WebCaptureReadResult) -> Option<usize> {
        let WebCaptureReadResult::Ok(capture) = read else {
            return None;
        };
        let (mut levels, mut element) = (0, get(&capture, "root").cloned());
        while let Some(inner) = element {
            levels += 1;
            element = get(&inner, "children").and_then(|children| children.get(0).cloned());
        }
        Some(levels)
    }

    #[test]
    fn a_capture_is_read_as_deep_as_the_format_goes() {
        let deepest = MAX_CAPTURE_DEPTH + 1;
        for levels in [1, 60, 100, deepest] {
            assert_eq!(levels_of(parse_web_capture(&nested(levels))), Some(levels));
        }
        assert_eq!(
            levels_of(parse_web_capture(&nested(deepest + 1))),
            Some(deepest)
        );
        for levels in [400, 100_000, 1_000_000] {
            assert_eq!(levels_of(parse_web_capture(&nested(levels))), None);
        }
    }

    #[test]
    fn what_follows_the_capture_makes_it_unreadable() {
        for (after, levels) in [(" \n", Some(2)), ("x", None), ("{}", None), ("]", None)] {
            let text = nested(2) + after;
            assert_eq!(levels_of(parse_web_capture(&text)), levels, "{after}");
        }
    }

    #[test]
    fn brackets_in_a_text_are_no_levels() {
        let title = format!("\\\"{}", "[{".repeat(1000));
        let text = nested(3).replace("\"Deep\"", &json!(title).to_string());
        assert_eq!(levels_of(parse_web_capture(&text)), Some(3));
    }
}
