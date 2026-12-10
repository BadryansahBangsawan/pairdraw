//! Names: `defaultNodeName` (scene-graph `node-defaults.ts:62`), `namedByText`
//! (`editor/text/name.ts:14`), `nextNumberedName` (`editor/structure/rename.ts:33`) and the
//! JavaScript string rules they use.

use js_value::JsValue;
use js_value::ops::{is_js_space, string_to_number, to_js_string};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

use crate::{child_ids, kind, truthy_parent};

/// `String.prototype.trim` on UTF-16 units.
pub fn js_trim(units: &[u16]) -> &[u16] {
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(is_js_space);
    let start = units.iter().position(|u| !space(u)).unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|u| !space(u))
        .map_or(start, |e| e + 1);
    &units[start..end]
}

/// `defaultNodeName(type)`: `FRAME` gives `Frame`, `BOOLEAN_OPERATION` `Boolean operation`.
pub fn default_node_name(node_type: &str) -> JsString {
    let words = node_type.to_ascii_lowercase().replace('_', " ");
    let mut chars = words.chars();
    let name = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    JsString::from(name.as_str())
}

/// `namedByText(node)`: a text layer, or a shape with text or sticky note.
pub(crate) fn named_by_text(node: &SceneNode) -> bool {
    matches!(kind(node), "TEXT" | "SHAPE_WITH_TEXT" | "STICKY")
}

/// The number `/^<base> (\d+)$/` reads from `name`, with ASCII digits only.
fn numbered(name: &[u16], base: &[u16]) -> Option<f64> {
    let rest = name.strip_prefix(base)?.strip_prefix(&[u16::from(b' ')])?;
    let digits = !rest.is_empty() && rest.iter().all(|u| (0x30..=0x39).contains(u));
    digits.then(|| string_to_number(rest))
}

/// `nextNumberedName(graph, parentId, base)`: one past the highest number a layer on the page
/// of `parent_id` has with `base`.
pub(crate) fn next_numbered_name(g: &Graph, parent_id: &JsString, base: &str) -> JsString {
    let base_units: Vec<u16> = base.encode_utf16().collect();
    let mut page = g.node(parent_id);
    while let Some(node) = page {
        if kind(node) == "CANVAS" {
            break;
        }
        page = truthy_parent(node).and_then(|p| g.node(p));
    }
    let mut highest = 0.0_f64;
    let mut stack: Vec<JsString> = page
        .map(|p| child_ids(p).iter().rev().cloned().collect())
        .unwrap_or_default();
    while let Some(id) = stack.pop() {
        let Some(node) = g.node(&id) else { continue };
        if let Some(name) = node.name.value()
            && let Some(number) = numbered(&name.0, &base_units)
        {
            highest = js_max(highest, number);
        }
        stack.extend(child_ids(node).iter().rev().cloned());
    }
    let number = to_js_string(&JsValue::Number(highest + 1.0)).unwrap_or_default();
    let mut out = base_units;
    out.push(u16::from(b' '));
    out.extend(number);
    JsString(out)
}

/// `Math.max(a, b)` for the non-NaN numbers digits give.
fn js_max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_types_and_trims() {
        assert_eq!(
            default_node_name("BOOLEAN_OPERATION"),
            JsString::from("Boolean operation")
        );
        let text: Vec<u16> = "\u{feff} a b\u{3000}".encode_utf16().collect();
        assert_eq!(js_trim(&text), &text[2..5]);
        let nel: Vec<u16> = "\u{85}x".encode_utf16().collect();
        assert_eq!(js_trim(&nel), &nel[..]);
    }

    #[test]
    fn reads_numbered_names() {
        let base: Vec<u16> = "Group".encode_utf16().collect();
        let name: Vec<u16> = "Group 12".encode_utf16().collect();
        assert_eq!(numbered(&name, &base), Some(12.0));
        let arabic: Vec<u16> = "Group \u{663}".encode_utf16().collect();
        assert_eq!(numbered(&arabic, &base), None);
    }
}
