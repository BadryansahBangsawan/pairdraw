//! Shared styles: `shared-styles.ts` (slice S5) — the document's style layers, which styles a
//! layer offers, and which style links an edit leaves.

use std::cmp::Ordering;

use super::{Graph, fields};
use crate::types::{
    CharacterStyleOverride, Field, JsString, NodeField, NodePatch, SceneNode, Slot, Stroke,
};

/// `STYLE_REF_KEYS` with `SHARED_STYLE_FIELDS` (shared-styles.ts:14, :58), in kind order.
const STYLE_KINDS: [(&str, &str, &[&str]); 5] = [
    ("fill", "fillStyleId", &["fills"]),
    ("stroke", "strokeStyleId", &["strokes"]),
    (
        "text",
        "textStyleId",
        &[
            "fontFamily",
            "fontWeight",
            "italic",
            "fontStyle",
            "fontSize",
            "lineHeight",
            "letterSpacing",
            "textDecoration",
            "textCase",
            "fontFeatures",
            "paragraphSpacing",
            "paragraphIndent",
            "listSpacing",
        ],
    ),
    ("effect", "effectStyleId", &["effects"]),
    ("grid", "gridStyleId", &["layoutGrids"]),
];

/// `FACE_KEYS` (shared-styles.ts:67).
const FACE_KEYS: [&str; 3] = ["fontFamily", "fontWeight", "italic"];

/// `sharedStyleRefKey(kind)` (shared-styles.ts:85); `None` for an unknown kind.
pub fn shared_style_ref_key(kind: &str) -> Option<&'static str> {
    STYLE_KINDS
        .iter()
        .find(|(k, _, _)| *k == kind)
        .map(|(_, ref_key, _)| *ref_key)
}

/// `sharedStyleTypeForKind(kind)` (shared-styles.ts:89); `None` for an unknown kind.
pub fn shared_style_type_for_kind(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "fill" | "stroke" => "FILL",
        "text" => "TEXT",
        "effect" => "EFFECT",
        "grid" => "GRID",
        _ => return None,
    })
}

/// `rangeFontStyle(node, style)` (shared-styles.ts:76): `Value(None)` is null.
pub fn range_font_style(
    node: &SceneNode,
    style: &CharacterStyleOverride,
) -> Field<Option<JsString>> {
    if !matches!(style.font_style, Field::Absent | Field::Undefined) {
        return style.font_style.clone();
    }
    let sets_face = !matches!(style.font_family, Field::Absent | Field::Undefined)
        || !matches!(style.font_weight, Field::Absent | Field::Undefined)
        || !matches!(style.italic, Field::Absent | Field::Undefined);
    if sets_face {
        Field::Value(None)
    } else {
        node.font_style.clone()
    }
}

/// One shared style as `getSharedStyles` lists it.
pub struct SharedStyle {
    pub id: JsString,
    pub node_id: JsString,
    pub name: Field<JsString>,
    pub type_: &'static str,
}

fn source_id(node: &SceneNode) -> Option<&JsString> {
    node.source
        .value()
        .and_then(|s| s.id.as_ref())
        .filter(|id| !id.0.is_empty())
}

fn style_type(node: &SceneNode) -> Field<Option<&'static str>> {
    match &node.shared_style_type {
        Field::Absent => Field::Absent,
        Field::Undefined => Field::Undefined,
        Field::Value(t) => Field::Value(t.map(|t| t.as_str())),
    }
}

impl Graph {
    /// `sharedStyleLayers(graph)` (shared-styles.ts:93): source id to node id, in first-set
    /// order with the last layer winning.
    pub fn shared_style_layers(&self) -> indexmap::IndexMap<JsString, JsString> {
        let mut styles = indexmap::IndexMap::new();
        for node in self.nodes.values() {
            if matches!(node.shared_style_type, Field::Value(None)) {
                continue;
            }
            if let (Some(source), Some(id)) = (source_id(node), node.id.value()) {
                styles.insert(source.clone(), id.clone());
            }
        }
        styles
    }

    /// `getSharedStyles(graph, kind)` (shared-styles.ts:100), sorted by `compare` on the names
    /// (`localeCompare`; the caller supplies the collator).
    pub fn get_shared_styles(
        &self,
        kind: &str,
        compare: &mut dyn FnMut(&Field<JsString>, &Field<JsString>) -> Ordering,
    ) -> Vec<SharedStyle> {
        let type_ = shared_style_type_for_kind(kind);
        let mut styles: Vec<SharedStyle> = self
            .nodes
            .values()
            .filter(|node| {
                let own = style_type(node);
                match type_ {
                    Some(t) => own == Field::Value(Some(t)),
                    // An unknown kind's type is `undefined`, matching a layer without one.
                    None => matches!(own, Field::Absent | Field::Undefined),
                }
            })
            .filter_map(|node| {
                Some(SharedStyle {
                    id: source_id(node)?.clone(),
                    node_id: node.id.value().cloned().unwrap_or_default(),
                    name: node.name.clone(),
                    type_: type_.unwrap_or(""),
                })
            })
            .collect();
        styles.sort_by(|a, b| compare(&a.name, &b.name));
        styles
    }
}

/// A stroke's paint, its line keys left out (`omit(stroke, STROKE_LINE_KEYS)`).
fn paint_of(stroke: &Stroke) -> Stroke {
    Stroke {
        weight: 0.0,
        align: crate::types::SceneNodeStrokeAlign::Center,
        cap: Field::Absent,
        join: Field::Absent,
        dash_pattern: Field::Absent,
        ..stroke.clone()
    }
}

/// `restylesStrokeLines(current, next)` (shared-styles.ts:116).
fn restyles_stroke_lines(current: &[Stroke], next: &[Stroke]) -> bool {
    let paints = |s: &[Stroke]| s.iter().map(paint_of).collect::<Vec<_>>();
    let lines = |s: &[Stroke]| {
        s.iter()
            .map(|k| {
                (
                    k.weight,
                    k.align,
                    k.cap.value().copied(),
                    k.join.value().copied(),
                    k.dash_pattern.value().cloned(),
                )
            })
            .collect::<Vec<_>>()
    };
    paints(current) == paints(next) && lines(current) != lines(next)
}

/// JavaScript truthiness of a node field read by name.
fn truthy(field: Option<NodeField>) -> bool {
    match field {
        Some(NodeField::Fillstyleid(Slot::Value(Some(id))))
        | Some(NodeField::Strokestyleid(Slot::Value(Some(id))))
        | Some(NodeField::Textstyleid(Slot::Value(Some(id))))
        | Some(NodeField::Effectstyleid(Slot::Value(Some(id))))
        | Some(NodeField::Gridstyleid(Slot::Value(Some(id))))
        | Some(NodeField::Fontstyle(Slot::Value(Some(id)))) => !id.0.is_empty(),
        _ => false,
    }
}

fn null_link(reference: &str) -> Option<NodeField> {
    Some(match reference {
        "fillStyleId" => NodeField::Fillstyleid(Slot::Value(None)),
        "strokeStyleId" => NodeField::Strokestyleid(Slot::Value(None)),
        "textStyleId" => NodeField::Textstyleid(Slot::Value(None)),
        "effectStyleId" => NodeField::Effectstyleid(Slot::Value(None)),
        "gridStyleId" => NodeField::Gridstyleid(Slot::Value(None)),
        _ => return None,
    })
}

/// `styleDetachmentChanges(node, changes)` (shared-styles.ts:124).
pub fn style_detachment_changes(node: &SceneNode, changes: &NodePatch) -> NodePatch {
    let has = |name: &str| changes.0.iter().any(|f| f.name() == name);
    let mut next = changes.0.clone();
    for (kind, reference, own) in STYLE_KINDS {
        if has(reference) || !truthy(fields::get(node, reference)) {
            continue;
        }
        if !own.iter().any(|f| has(f)) {
            continue;
        }
        if kind == "stroke" {
            let new = changes.0.iter().find_map(|f| match f {
                NodeField::Strokes(Slot::Value(s)) => Some(s),
                _ => None,
            });
            if let (Some(new), Some(current)) = (new, node.strokes.value())
                && restyles_stroke_lines(current, new)
            {
                continue;
            }
        }
        next.extend(null_link(reference));
    }
    let changes_face = FACE_KEYS.iter().any(|key| {
        changes
            .0
            .iter()
            .find(|f| f.name() == *key)
            .is_some_and(|change| {
                let undefined = matches!(
                    change,
                    NodeField::Fontfamily(Slot::Undefined)
                        | NodeField::Fontweight(Slot::Undefined)
                        | NodeField::Italic(Slot::Undefined)
                );
                match fields::get(node, key) {
                    Some(current) => current != *change,
                    None => !undefined,
                }
            })
    });
    if changes_face && !has("fontStyle") && truthy(fields::get(node, "fontStyle")) {
        next.push(NodeField::Fontstyle(Slot::Value(None)));
    }
    NodePatch(next)
}
