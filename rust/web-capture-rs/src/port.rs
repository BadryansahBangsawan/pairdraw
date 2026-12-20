//! The Rust port of `rust/parity/web-capture/driver.ts`: the same JSON script ops over
//! `rust/shared/web-capture`.

use serde::de::Deserialize as _;
use serde_json::{Map, Value, json};

use web_capture::clipboard::{
    WEB_CAPTURE_CLIPBOARD_END, WEB_CAPTURE_CLIPBOARD_START, encode_web_capture_clipboard,
    has_web_capture_clipboard_marker, read_web_capture_clipboard,
};
use web_capture::design_document::web_capture_design_document;
use web_capture::format::{WebCaptureReadError, WebCaptureReadResult};
use web_capture::html::{WebCaptureHtmlOptions, web_capture_to_html};
use web_capture::parse::{normalize_web_capture, read_web_capture};
use web_capture::sanitize::{has_web_content, sanitize_web_html};
use web_capture::styles::without_implied_values;

/// `JSON.parse` without serde's recursion limit, for values nested past its default.
fn parse_json(text: &str) -> Option<Value> {
    let mut deserializer = serde_json::Deserializer::from_str(text);
    deserializer.disable_recursion_limit();
    Value::deserialize(&mut deserializer).ok()
}

/// The deepest nesting of arrays and objects in JSON text, ignoring brackets inside strings.
fn json_nesting(text: &str) -> usize {
    let mut depth = 0usize;
    let mut deepest = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for byte in text.bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

/// `text(value)` of the driver: a string, or `''`.
fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// The deepest array/object nesting of a value, walked without recursion.
fn json_depth(value: &Value) -> usize {
    let mut deepest = 0;
    let mut pending: Vec<(&Value, usize)> = vec![(value, 0)];
    while let Some((current, depth)) = pending.pop() {
        match current {
            Value::Object(entries) => {
                deepest = deepest.max(depth + 1);
                for child in entries.values() {
                    pending.push((child, depth + 1));
                }
            }
            Value::Array(items) => {
                deepest = deepest.max(depth + 1);
                for child in items {
                    pending.push((child, depth + 1));
                }
            }
            _ => {}
        }
    }
    deepest
}

/// The length of every string in a value in UTF-16 units, walked without recursion.
fn text_length(value: &Value) -> usize {
    let mut total = 0;
    let mut pending: Vec<&Value> = vec![value];
    while let Some(current) = pending.pop() {
        match current {
            Value::String(text) => total += text.encode_utf16().count(),
            Value::Object(entries) => pending.extend(entries.values()),
            Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    total
}

/// The driver's `shallow`: a value nested deeper than 64 levels is summarized, so the recording
/// stays readable while the cases still tell apart.
fn shallow(value: Value) -> Value {
    let depth = json_depth(&value);
    if depth <= 64 {
        return value;
    }
    let mut summary = Map::new();
    summary.insert("deep".into(), Value::Bool(true));
    summary.insert("depth".into(), json!(depth));
    summary.insert("textLength".into(), json!(text_length(&value)));
    let truncated = value
        .get("truncated")
        .and_then(Value::as_bool)
        .map_or(Value::Null, Value::Bool);
    summary.insert("truncated".into(), truncated);
    Value::Object(summary)
}

fn read_result(result: WebCaptureReadResult) -> Value {
    match result {
        WebCaptureReadResult::Ok(capture) => json!({ "ok": true, "capture": capture }),
        WebCaptureReadResult::Err(error) => json!({ "ok": false, "error": error.as_str() }),
    }
}

/// A record of string values: the driver reads attribute and style values as strings.
fn string_record(value: Option<&Value>) -> Map<String, Value> {
    value
        .and_then(Value::as_object)
        .map(|entries| {
            entries
                .iter()
                .filter(|(_, item)| item.is_string())
                .map(|(key, item)| (key.clone(), item.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// JS `Number(value)` for the box fields; anything unreadable is 0 so JSON carries it.
fn number_of(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Number(number)) => number.as_f64().filter(|n| !n.is_nan()).unwrap_or(0.0),
        Some(Value::Bool(true)) => 1.0,
        Some(Value::String(text)) => js_number(text).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// JS `Number(string)`: decimal, hex, binary, octal, `Infinity`, or empty/whitespace as 0.
fn js_number(text: &str) -> Option<f64> {
    let trimmed = text.trim_matches(web_capture::urls::is_js_space);
    if trimmed.is_empty() {
        return Some(0.0);
    }
    if let Some(rest) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u64::from_str_radix(rest, 16).ok().map(|n| n as f64);
    }
    if let Some(rest) = trimmed
        .strip_prefix("0b")
        .or_else(|| trimmed.strip_prefix("0B"))
    {
        return u64::from_str_radix(rest, 2).ok().map(|n| n as f64);
    }
    if let Some(rest) = trimmed
        .strip_prefix("0o")
        .or_else(|| trimmed.strip_prefix("0O"))
    {
        return u64::from_str_radix(rest, 8).ok().map(|n| n as f64);
    }
    match trimmed {
        "Infinity" | "+Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ => trimmed.parse::<f64>().ok(),
    }
}

/// The driver's `designElement`: element records with string attrs and styles, text runs, and a
/// box of numbers, the shapes the design-document path's types give them.
fn design_element(value: &Value) -> Value {
    let object = value.as_object().cloned().unwrap_or_default();
    let children = object
        .get("children")
        .and_then(Value::as_array)
        .map(|children| {
            children
                .iter()
                .map(|child| {
                    let child_object = child.as_object().cloned().unwrap_or_default();
                    if child_object.get("type").and_then(Value::as_str) == Some("text") {
                        json!({
                            "type": "text",
                            "text": child_object.get("text").and_then(Value::as_str).unwrap_or(""),
                        })
                    } else {
                        design_element(child)
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let mut out = Map::new();
    out.insert("type".into(), json!("element"));
    out.insert(
        "tagName".into(),
        Value::String(
            object
                .get("tagName")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        ),
    );
    out.insert(
        "attrs".into(),
        Value::Object(string_record(object.get("attrs"))),
    );
    out.insert(
        "computedStyle".into(),
        Value::Object(string_record(object.get("computedStyle"))),
    );
    out.insert("children".into(), Value::Array(children));
    if let Some(box_value) = object.get("box").and_then(Value::as_object) {
        out.insert(
            "box".into(),
            json!({
                "x": number_of(box_value.get("x")),
                "y": number_of(box_value.get("y")),
                "width": number_of(box_value.get("width")),
                "height": number_of(box_value.get("height")),
            }),
        );
    }
    Value::Object(out)
}

/// The driver's `designCapture`.
fn design_capture(value: Option<&Value>) -> Value {
    let mut capture = value
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let root = capture.get("root").cloned().unwrap_or(Value::Null);
    capture.insert("root".into(), design_element(&root));
    Value::Object(capture)
}

fn html_options(options: Option<&Map<String, Value>>) -> WebCaptureHtmlOptions {
    WebCaptureHtmlOptions {
        images: options
            .and_then(|options| options.get("images"))
            .and_then(Value::as_bool),
    }
}

fn base_url(options: Option<&Map<String, Value>>) -> Option<String> {
    options
        .filter(|options| options.contains_key("baseURL"))
        .map(|options| text(options.get("baseURL")))
}

fn run(op: &str, args: Option<&Map<String, Value>>) -> Result<Value, Value> {
    let raw_capture = || {
        args.and_then(|args| args.get("capture"))
            .cloned()
            .unwrap_or(json!({}))
    };
    let options = args
        .and_then(|args| args.get("options"))
        .and_then(Value::as_object);
    Ok(match op {
        "encodeWebCaptureClipboard" => {
            let payload =
                encode_web_capture_clipboard(&design_capture(args.and_then(|a| a.get("capture"))));
            json!({ "html": payload.html, "text": payload.text })
        }
        "hasWebCaptureClipboardMarker" => {
            json!(has_web_capture_clipboard_marker(&text(
                args.and_then(|a| a.get("html"))
            )))
        }
        "readWebCaptureClipboard" => {
            match read_web_capture_clipboard(&text(args.and_then(|a| a.get("html")))) {
                None => Value::Null,
                Some(result) => read_result(result),
            }
        }
        "webCaptureDesignDocument" => {
            web_capture_design_document(&design_capture(args.and_then(|a| a.get("capture"))))
                .to_json()
        }
        "webCaptureToHTML" => json!(web_capture_to_html(
            &design_capture(args.and_then(|a| a.get("capture"))),
            html_options(options)
        )),
        "normalizeWebCapture" => normalize_web_capture(&raw_capture()),
        "parseWebCapture" => {
            let source = text(args.and_then(|a| a.get("text")));
            if source.encode_utf16().count() > web_capture::limits::MAX_CAPTURE_JSON_LENGTH {
                return Ok(read_result(WebCaptureReadResult::Err(
                    WebCaptureReadError::TooLarge,
                )));
            }
            // A value nested past what a capture may hold is refused before parsing, whose
            // recursion the TS parser handles but which no capture can pass (`readWebCapture`).
            let limit = 2 * web_capture::limits::MAX_CAPTURE_DEPTH + 16;
            if json_nesting(&source) > limit {
                return Ok(read_result(WebCaptureReadResult::Err(
                    WebCaptureReadError::Invalid,
                )));
            }
            match parse_json(&source) {
                Some(value) => read_result(read_web_capture(&value)),
                None => read_result(WebCaptureReadResult::Err(WebCaptureReadError::Invalid)),
            }
        }
        "readWebCapture" => {
            let value = args
                .and_then(|a| a.get("value"))
                .cloned()
                .unwrap_or(Value::Null);
            read_result(read_web_capture(&value))
        }
        "sanitizeWebHTML" => {
            let html = text(args.and_then(|a| a.get("html")));
            let base = base_url(options);
            json!(sanitize_web_html(&html, base.as_deref()))
        }
        "hasWebContent" => json!(has_web_content(&text(args.and_then(|a| a.get("html"))))),
        "withoutImpliedValues" => {
            let style = args
                .and_then(|a| a.get("style"))
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            Value::Object(without_implied_values(&style))
        }
        "serializeNodes" => {
            let nodes = args
                .and_then(|args| args.get("nodes"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let nodes: Vec<html_dom::Node> = nodes.iter().map(node_of).collect();
            json!(html_dom::serialize::serialize_nodes(&nodes))
        }
        "tooLarge" => {
            // Calls the export with an input over its limit, without writing megabytes into the script.
            let kind = text(args.and_then(|a| a.get("kind")));
            match kind.as_str() {
                "parse" => {
                    let text = "x".repeat(web_capture::limits::MAX_CAPTURE_JSON_LENGTH + 1);
                    read_result(web_capture::parse::parse_web_capture(&text))
                }
                "sanitize" => {
                    let html = "x".repeat(web_capture::limits::MAX_WEB_HTML_LENGTH + 1);
                    json!(sanitize_web_html(&html, None))
                }
                _ => Value::Null,
            }
        }
        "constants" => {
            let name = text(args.and_then(|a| a.get("name")));
            match name.as_str() {
                "WEB_CAPTURE_CLIPBOARD_START" => json!(WEB_CAPTURE_CLIPBOARD_START),
                "WEB_CAPTURE_CLIPBOARD_END" => json!(WEB_CAPTURE_CLIPBOARD_END),
                "WEB_CAPTURE_FORMAT" => json!(web_capture::limits::WEB_CAPTURE_FORMAT),
                "WEB_CAPTURE_VERSION" => json!(web_capture::limits::WEB_CAPTURE_VERSION),
                "MAX_CAPTURE_ELEMENTS" => json!(web_capture::limits::MAX_CAPTURE_ELEMENTS),
                "MAX_CAPTURE_DEPTH" => json!(web_capture::limits::MAX_CAPTURE_DEPTH),
                "MAX_CAPTURE_IMAGE_BYTES" => json!(web_capture::limits::MAX_CAPTURE_IMAGE_BYTES),
                "MAX_CAPTURE_IMAGES_BYTES" => json!(web_capture::limits::MAX_CAPTURE_IMAGES_BYTES),
                "MAX_CAPTURE_JSON_LENGTH" => json!(web_capture::limits::MAX_CAPTURE_JSON_LENGTH),
                "MAX_WEB_HTML_LENGTH" => json!(web_capture::limits::MAX_WEB_HTML_LENGTH),
                "CAPTURED_STYLE_PROPERTIES" => {
                    json!(web_capture::styles::CAPTURED_STYLE_PROPERTIES.to_vec())
                }
                _ => Value::Null,
            }
        }
        "safeLinkURL" => {
            let value = text(args.and_then(|a| a.get("value")));
            let base = args
                .and_then(|a| a.get("base"))
                .map(|base| text(Some(base)));
            json!(web_capture::urls::safe_link_url(&value, base.as_deref()))
        }
        "safeImageSource" => {
            let value = text(args.and_then(|a| a.get("value")));
            let base = args
                .and_then(|a| a.get("base"))
                .map(|base| text(Some(base)));
            json!(web_capture::urls::safe_image_source(
                &value,
                base.as_deref()
            ))
        }
        "isCapturedStyleProperty" => {
            json!(web_capture::styles::is_captured_style_property(&text(
                args.and_then(|a| a.get("property"))
            )))
        }
        "webCaptureSchema" => {
            json!({ "type": "object", "keys": web_capture::schema::web_capture_schema_keys() })
        }
        _ => {
            return Err(json!({
                "ok": false,
                "error": { "name": "Error", "message": format!("unknown op: {op}") }
            }));
        }
    })
}

fn node_of(value: &Value) -> html_dom::Node {
    let object = value.as_object().cloned().unwrap_or_default();
    let text = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    match text("kind").as_str() {
        "text" => html_dom::Node::Text(text("text")),
        "comment" => html_dom::Node::Comment(text("text")),
        "doctype" => html_dom::Node::Doctype {
            name: text("name"),
            public_id: String::new(),
            system_id: String::new(),
        },
        _ => {
            let attrs = object
                .get("attrs")
                .and_then(Value::as_array)
                .map(|attrs| {
                    attrs
                        .iter()
                        .map(|attr| {
                            let attr = attr.as_object().cloned().unwrap_or_default();
                            let string = |key: &str| {
                                attr.get(key).and_then(Value::as_str).map(str::to_owned)
                            };
                            html_dom::Attr {
                                name: string("name").unwrap_or_default(),
                                value: string("value").unwrap_or_default(),
                                namespace: string("namespace"),
                                prefix: string("prefix"),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let children = object
                .get("children")
                .and_then(Value::as_array)
                .map(|children| children.iter().map(node_of).collect())
                .unwrap_or_default();
            html_dom::Node::Element(html_dom::Element {
                tag: text("tag"),
                namespace: text("namespace"),
                attrs,
                children,
                content: None,
            })
        }
    }
}

/// Port of `runWebCaptureScript` (`driver.ts`).
pub fn run_web_capture_script(script: Value) -> Result<Value, String> {
    let parsed = match script {
        Value::String(source) => match parse_json(&source) {
            Some(value) => value,
            None => return Ok(json!({ "error": "invalid script" })),
        },
        other => other,
    };
    if !parsed.is_object() {
        return Ok(json!({ "error": "invalid script" }));
    }
    let op = text(parsed.get("op"));
    let args = parsed.get("args").and_then(Value::as_object);
    match run(&op, args) {
        Ok(value) => Ok(json!({ "ok": true, "value": shallow(value) })),
        Err(error) => Ok(error),
    }
}
