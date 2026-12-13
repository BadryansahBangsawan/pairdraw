//! The Rust port of `packages/fig/src/clipboard/import.ts`.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::json;

use crate::js;

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn find(haystack: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

/// JS line terminators, which `.` does not match without the `s` flag.
fn is_line_terminator(unit: u16) -> bool {
    matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029)
}

/// `/open(.*?)close/` (`dot_all` adds the `s` flag): the first capture, as UTF-16 code units.
fn capture(text: &[u16], open: &str, close: &str, dot_all: bool) -> Option<Vec<u16>> {
    let (open, close) = (units(open), units(close));
    let mut start = 0;
    while let Some(at) = find(text, &open, start) {
        let body = at + open.len();
        let end = find(text, &close, body)?;
        let inner = &text[body..end];
        if dot_all || !inner.iter().copied().any(is_line_terminator) {
            return Some(inner.to_vec());
        }
        start = at + 1;
    }
    None
}

/// Port of `figmaClipboardPayload` (`packages/fig/src/clipboard/import.ts:34`).
pub fn figma_clipboard_payload(
    html: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let text = match jsv::defined(&html) {
        Some(v) => js::string_units(v).unwrap_or_else(|| units(&jsv::to_js_string(Some(v)))),
        None => units("undefined"),
    };
    let meta = capture(&text, "(figmeta)", "(/figmeta)", false);
    let buffer = capture(&text, "(figma)", "(/figma)", true);
    Ok(match (meta, buffer) {
        (Some(meta), Some(buffer)) if !meta.is_empty() && !buffer.is_empty() => Some(json!({
            "meta": js::utf16_string(&meta),
            "buffer": js::utf16_string(&buffer)
        })),
        _ => None,
    })
}

/// `GENERATED_FRAME_TYPES` from `packages/scene-graph/src/generated/index.ts`.
const GENERATED_FRAME_TYPES: [&str; 3] = ["SHAPE_WITH_TEXT", "STICKY", "CONNECTOR"];

/// `UNSUPPORTED_FRAGMENT_TYPES` of `packages/fig/src/node-classification.ts`.
const UNSUPPORTED_FRAGMENT_TYPES: [&str; 12] = [
    "STYLE",
    "STYLE_SET",
    "INTERNAL_ONLY_NODE",
    "WIDGET",
    "STAMP",
    "SHAPE_WITH_TEXT",
    "CODE_BLOCK",
    "TABLE_NODE",
    "TABLE_CELL",
    "SECTION_OVERLAY",
    "SLIDE",
    "VARIABLE_COLLECTION",
];

/// `CONTAINER_AND_RESOURCE_TYPES` of `packages/fig/src/node-classification.ts`.
const CONTAINER_AND_RESOURCE_TYPES: [&str; 4] = ["DOCUMENT", "CANVAS", "VARIABLE_SET", "VARIABLE"];

/// `isFigClipboardVisualType(type)` for a `type` read from a node-change record: only a string
/// the two sets do not name is visual; a number or object is not in either `Set`.
fn visual_type(kind: Option<&serde_json::Value>) -> bool {
    let Some(serde_json::Value::String(kind)) = kind else {
        return false;
    };
    !CONTAINER_AND_RESOURCE_TYPES.contains(&kind.as_str())
        && !(UNSUPPORTED_FRAGMENT_TYPES.contains(&kind.as_str())
            && !GENERATED_FRAME_TYPES.contains(&kind.as_str()))
}

fn key_of(guid: &serde_json::Value) -> Vec<u16> {
    let session = guid
        .get("sessionID")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let local = guid
        .get("localID")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let mut key: Vec<u16> = jsv::to_js_string(Some(&session)).encode_utf16().collect();
    key.push(u16::from(b':'));
    key.extend(jsv::to_js_string(Some(&local)).encode_utf16());
    key
}

/// `x + w` where `x` is `Infinity` or the width is: JavaScript adds the two as given.
fn plain(value: &serde_json::Value) -> f64 {
    js::as_number(value).unwrap_or(f64::NAN)
}

/// Port of `figmaNodesBounds` (`packages/fig/src/clipboard/import.ts:86`): the bounds of the
/// node changes a Figma clipboard carries, containers and unsupported records left out.
pub fn figma_nodes_bounds(
    node_changes: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let changes = match &node_changes {
        serde_json::Value::Array(items) => items.as_slice(),
        // A string iterates its characters, none of which has a `guid`.
        serde_json::Value::String(_) => return Ok(None),
        other if js::is_undefined(other) => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'Symbol.iterator')".into(),
            );
        }
        _ => return Err("TypeError: nodeChanges is not iterable".into()),
    };
    let mut parent_types: Vec<(Vec<u16>, String)> = Vec::new();
    for nc in changes {
        if nc.is_null() || js::is_undefined(nc) {
            return Err("TypeError: Cannot read properties of null (reading 'guid')".into());
        }
        if !nc
            .get("guid")
            .is_some_and(|g| !js::is_undefined(g) && !g.is_null())
        {
            continue;
        }
        let id = key_of(nc.get("guid").unwrap_or(&serde_json::Value::Null));
        let kind = match nc.get("type") {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(v) if js::is_undefined(v) || v.is_null() => String::new(),
            Some(v) => jsv::to_js_string(Some(v)),
            None => String::new(),
        };
        parent_types.push((id, kind));
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for nc in changes {
        if nc.is_null() || js::is_undefined(nc) {
            return Err("TypeError: Cannot read properties of null (reading 'type')".into());
        }
        if !visual_type(nc.get("type")) {
            continue;
        }
        let parent = nc.get("parentIndex").and_then(|p| p.get("guid"));
        let parent_key = parent
            .filter(|g| !js::is_undefined(g) && !g.is_null())
            .map(key_of);
        let child_of_visual = parent_key.is_some_and(|key| {
            parent_types
                .iter()
                .find(|(id, _)| *id == key)
                .is_some_and(|(_, kind)| {
                    !CONTAINER_AND_RESOURCE_TYPES.contains(&kind.as_str())
                        && !(UNSUPPORTED_FRAGMENT_TYPES.contains(&kind.as_str())
                            && !GENERATED_FRAME_TYPES.contains(&kind.as_str()))
                })
        });
        if child_of_visual {
            continue;
        }
        let x = nc
            .get("transform")
            .and_then(|t| t.get("m02"))
            .filter(|v| !js::is_undefined(v))
            .map_or(0.0, plain);
        let y = nc
            .get("transform")
            .and_then(|t| t.get("m12"))
            .filter(|v| !js::is_undefined(v))
            .map_or(0.0, plain);
        let w = nc
            .get("size")
            .and_then(|s| s.get("x"))
            .filter(|v| !js::is_undefined(v))
            .map_or(0.0, plain);
        let h = nc
            .get("size")
            .and_then(|s| s.get("y"))
            .filter(|v| !js::is_undefined(v))
            .map_or(0.0, plain);
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x + w);
        max_y = max_y.max(y + h);
    }
    if min_x == f64::INFINITY {
        return Ok(None);
    }
    Ok(Some(json!({
        "x": min_x,
        "y": min_y,
        "w": max_x - min_x,
        "h": max_y - min_y
    })))
}

#[cfg(test)]
mod nodes_bounds_tests {
    use super::*;

    #[test]
    fn bounds_skip_children_and_containers() {
        let changes = json!([
            { "type": "FRAME", "guid": { "sessionID": 1, "localID": 2 },
              "transform": { "m02": 10, "m12": 20 }, "size": { "x": 5, "y": 5 } },
            { "type": "RECTANGLE", "guid": { "sessionID": 1, "localID": 3 },
              "parentIndex": { "guid": { "sessionID": 1, "localID": 2 } },
              "transform": { "m02": 0, "m12": 0 }, "size": { "x": 100, "y": 100 } },
            { "type": "CANVAS", "guid": { "sessionID": 1, "localID": 1 },
              "transform": { "m02": -50, "m12": -50 }, "size": { "x": 1, "y": 1 } }
        ]);
        assert_eq!(
            figma_nodes_bounds(changes),
            Ok(Some(json!({ "x": 10.0, "y": 20.0, "w": 5.0, "h": 5.0 })))
        );
        assert_eq!(figma_nodes_bounds(json!([])), Ok(None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_markers() {
        let html = json!("<span>(figmeta)abc(/figmeta)</span><span>(figma)de\nf(/figma)</span>");
        let out = figma_clipboard_payload(html);
        assert_eq!(out, Ok(Some(json!({ "meta": "abc", "buffer": "de\nf" }))));
        assert_eq!(
            figma_clipboard_payload(json!("(figmeta)a\nb(/figmeta)(figma)x(/figma)")),
            Ok(None)
        );
        assert_eq!(
            figma_clipboard_payload(json!("(figmeta)(/figmeta)(figma)x(/figma)")),
            Ok(None)
        );
    }
}
