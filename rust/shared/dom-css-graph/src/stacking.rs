//! `applyStacking` (`import/stacking.ts`): puts a container's children in CSS paint order.

use std::cmp::Ordering;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{
    Field, JsString, LayoutMode, NodeField, NodePatch, SceneNodeLayoutPositioning, Slot,
};

use crate::js;
use crate::read::R;

/// A child as the builder made it: the layer and the style that decides where CSS paints it.
pub struct Painted {
    pub id: JsString,
    pub style: JsObject,
}

/// `pickStyle(style, property)?.trim()`.
fn value(style: &JsObject, property: &str) -> Option<String> {
    match style.get(property) {
        Some(JsValue::String(units)) => Some(js::trim(&String::from_utf16_lossy(units)).to_owned()),
        _ => None,
    }
}

fn is_positioned(style: &JsObject) -> bool {
    value(style, "position").is_some_and(|position| position != "static")
}

fn z_index_of(style: &JsObject) -> Option<f64> {
    if !is_positioned(style) {
        return None;
    }
    let text = value(style, "z-index").filter(|v| !v.is_empty() && v != "auto")?;
    let z = js_value::ops::parse_int10(&js_value::units(&text));
    (z.is_finite() && z.fract() == 0.0).then_some(z)
}

/// `Number.parseFloat(text)`.
fn parse_float(text: &str) -> f64 {
    let s = text.trim_start_matches(js::is_space);
    let bytes = s.as_bytes();
    let mut at = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if s[at..].starts_with("Infinity") {
        let end = at + "Infinity".len();
        return js::number(&s[..end]);
    }
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let whole = digits(at);
    at += whole;
    let mut fraction = 0;
    if bytes.get(at) == Some(&b'.') {
        fraction = digits(at + 1);
        if whole > 0 || fraction > 0 {
            at += 1 + fraction;
        }
    }
    if whole == 0 && fraction == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
        let exponent = digits(at + 1 + sign);
        if exponent > 0 {
            at += 1 + sign + exponent;
        }
    }
    js::number(&s[..at])
}

/// `formsStackingContext(style)`.
fn forms_stacking_context(style: &JsObject) -> bool {
    let position = value(style, "position");
    let opacity = parse_float(&value(style, "opacity").unwrap_or_else(|| "1".to_owned()));
    z_index_of(style).is_some()
        || position.as_deref() == Some("fixed")
        || position.as_deref() == Some("sticky")
        || opacity < 1.0
        || value(style, "transform").unwrap_or_else(|| "none".to_owned()) != "none"
        || value(style, "filter").unwrap_or_else(|| "none".to_owned()) != "none"
        || value(style, "isolation").as_deref() == Some("isolate")
        || value(style, "mix-blend-mode").unwrap_or_else(|| "normal".to_owned()) != "normal"
}

fn slot<T: Clone>(field: &Field<T>) -> Slot<T> {
    field.value().cloned().map_or(Slot::Undefined, Slot::Value)
}

struct Stacked {
    id: JsString,
    z: f64,
}

fn by_z(a: &Stacked, b: &Stacked) -> Ordering {
    let diff = a.z - b.z;
    if diff < 0.0 {
        Ordering::Less
    } else if diff > 0.0 {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// `applyStacking(graph, parent, style, parts)`.
pub fn apply_stacking(
    g: &mut Graph,
    parent_id: &JsString,
    style: &JsObject,
    parts: &[Painted],
) -> R<()> {
    if parts.is_empty() {
        return Ok(());
    }
    let (parent_none, parent_children) = {
        let parent = crate::read::node_named(g, parent_id)?;
        (
            parent.layout_mode.value() == Some(&LayoutMode::None),
            parent.child_ids.value().cloned().unwrap_or_default(),
        )
    };
    let mut children: Vec<Stacked> = Vec::new();
    let mut flow_after = false;
    for part in parts {
        let layer = crate::read::node_named(g, &part.id)?;
        let movable = layer.layout_positioning.value()
            == Some(&SceneNodeLayoutPositioning::Absolute)
            || parent_none;
        if !is_positioned(&part.style) || !movable {
            // A positioned box before a box in the flow is painted out of tree order.
            if children.iter().any(|child| child.z == 0.0) {
                flow_after = true;
            }
            continue;
        }
        children.push(Stacked {
            id: part.id.clone(),
            z: z_index_of(&part.style).unwrap_or(0.0),
        });
    }
    if !flow_after && children.iter().all(|child| child.z == 0.0) {
        return Ok(());
    }

    let mut below: Vec<&Stacked> = children.iter().filter(|child| child.z < 0.0).collect();
    below.sort_by(|a, b| by_z(a, b));
    let mut above: Vec<&Stacked> = children.iter().filter(|child| child.z >= 0.0).collect();
    above.sort_by(|a, b| by_z(a, b));
    let order: Vec<JsString> = below
        .iter()
        .map(|child| child.id.clone())
        .chain(
            parent_children
                .iter()
                .filter(|id| !children.iter().any(|child| child.id == **id))
                .cloned(),
        )
        .chain(above.iter().map(|child| child.id.clone()))
        .collect();
    for (index, id) in order.iter().enumerate() {
        g.insert_child_at(id, parent_id, index as f64)?;
    }
    if !below.is_empty() && !forms_stacking_context(style) {
        lift_background(g, parent_id, below.len())?;
    }
    Ok(())
}

/// `liftBackground(graph, parent, index)`.
fn lift_background(g: &mut Graph, parent_id: &JsString, index: usize) -> R<()> {
    let parent = crate::read::node_named(g, parent_id)?;
    let fills = parent.fills.value().cloned().unwrap_or_default();
    if !fills.iter().any(|fill| fill.visible) {
        return Ok(());
    }
    let positioning = if parent.layout_mode.value() == Some(&LayoutMode::None) {
        SceneNodeLayoutPositioning::Auto
    } else {
        SceneNodeLayoutPositioning::Absolute
    };
    let overrides = NodePatch(vec![
        NodeField::Name(Slot::Value(JsString(js_value::units("background")))),
        NodeField::X(Slot::Value(0.0)),
        NodeField::Y(Slot::Value(0.0)),
        NodeField::Width(slot(&parent.width)),
        NodeField::Height(slot(&parent.height)),
        NodeField::Fills(Slot::Value(fills)),
        NodeField::Cornerradius(slot(&parent.corner_radius)),
        NodeField::Topleftradius(slot(&parent.top_left_radius)),
        NodeField::Toprightradius(slot(&parent.top_right_radius)),
        NodeField::Bottomrightradius(slot(&parent.bottom_right_radius)),
        NodeField::Bottomleftradius(slot(&parent.bottom_left_radius)),
        NodeField::Independentcorners(slot(&parent.independent_corners)),
        NodeField::Layoutpositioning(Slot::Value(positioning)),
    ]);
    let background = g.create_node("RECTANGLE", parent_id, &overrides)?;
    g.insert_child_at(&background, parent_id, index as f64)?;
    g.update_node(
        parent_id,
        NodePatch(vec![NodeField::Fills(Slot::Value(Vec::new()))]),
    )
}

#[cfg(test)]
mod tests {
    use super::parse_float;

    #[test]
    fn parse_float_reads_the_longest_decimal_prefix() {
        // Expected values from `Number.parseFloat` under Node.
        for (text, want) in [
            ("1.", 1.0),
            (".5", 0.5),
            ("5e-1", 0.5),
            ("1e", 1.0),
            ("  2x", 2.0),
            ("0x10", 0.0),
            ("+.5e+1", 5.0),
            ("1e+", 1.0),
            ("0.5abc", 0.5),
            ("-Infinity", f64::NEG_INFINITY),
            ("Infinityx", f64::INFINITY),
        ] {
            assert_eq!(parse_float(text), want, "{text:?}");
        }
        for text in [".", "e5", "-", "", "abc"] {
            assert!(parse_float(text).is_nan(), "{text:?}");
        }
        assert_eq!(parse_float("1_0"), 1.0);
    }
}
