//! `components/instances.ts` (the override readers and resets) and the reset half of
//! `figma-api/overrides.ts`.

use scene_graph::instance_fields::{INSTANCE_OVERRIDE_FIELDS, INSTANCE_SYNC_FIELD_OWNERS};
use scene_graph::scene::Graph;
use scene_graph::scene::slots::SlotScope;
use scene_graph::types::{InstanceOverrideState, JsMap, JsString, NodeField, Slot, Unknown};

use crate::{Editor, R, kind, patch, truthy_parent};

/// `onlyRecorded(fields)`: the names an instance can record.
fn only_recorded(fields: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for field in fields {
        if INSTANCE_OVERRIDE_FIELDS.contains(field) && !out.iter().any(|f| f == field) {
            out.push((*field).to_owned());
        }
    }
    out
}

/// `OVERRIDE_FIELD_GROUPS[group]`: the fields a property marker row writes.
fn group_fields(group: &str) -> Option<Vec<String>> {
    Some(match group {
        "fills" => only_recorded(&["fills", "fillStyleId"]),
        "strokes" => only_recorded(&[
            "strokes",
            "strokeWeight",
            "strokeAlign",
            "strokeJoin",
            "strokeMiterLimit",
            "dashPattern",
            "strokeStyleId",
        ]),
        "effects" => only_recorded(&["effects", "effectStyleId"]),
        "text" => only_recorded(&[
            "text",
            "fontFamily",
            "fontSize",
            "fontWeight",
            "lineHeight",
            "letterSpacing",
            "italic",
            "textAlignHorizontal",
            "textAlignVertical",
            "textCase",
            "textDecoration",
            "fontVariations",
            "fontFeatures",
            "textAutoResize",
            "textTruncation",
            "maxLines",
            "leadingTrim",
            "listSpacing",
            "hangingList",
            "textDirection",
            "styleRuns",
            "textParagraphs",
            "textStyleId",
        ]),
        "size" => only_recorded(&["width", "height"]),
        "corners" => only_recorded(&[
            "cornerRadius",
            "topLeftRadius",
            "topRightRadius",
            "bottomLeftRadius",
            "bottomRightRadius",
            "cornerSmoothing",
        ]),
        "autoLayout" => only_recorded(&[
            "layoutMode",
            "layoutDirection",
            "layoutWrap",
            "primaryAxisAlign",
            "counterAxisAlign",
            "counterAxisAlignContent",
            "primaryAxisSizing",
            "counterAxisSizing",
            "itemSpacing",
            "counterAxisSpacing",
            "paddingTop",
            "paddingRight",
            "paddingBottom",
            "paddingLeft",
            "strokesIncludedInLayout",
            "gridTemplateColumns",
            "gridTemplateRows",
            "gridColumnGap",
            "gridRowGap",
            "itemReverseZIndex",
            "layoutAlignSelf",
            "layoutGrow",
            "counterAxisAlignContent",
        ]),
        "layoutGrids" => only_recorded(&["layoutGrids", "gridStyleId"]),
        "clip" => only_recorded(&["clipsContent"]),
        "appearance" => only_recorded(&["visible"]),
        "opacity" => only_recorded(&["opacity", "blendMode"]),
        _ => return None,
    })
}

/// `isOverrideMarkerField(field)`.
fn is_override_marker_field(field: &str) -> bool {
    group_fields(field).is_some()
        || INSTANCE_OVERRIDE_FIELDS.contains(&field)
        || INSTANCE_SYNC_FIELD_OWNERS
            .iter()
            .any(|(_, owner)| *owner == field)
}

/// `overrideRecordedKeys(fields)`: the names and every recorded key they own.
pub(super) fn override_recorded_keys(fields: &[String]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for field in fields {
        if !keys.contains(field) {
            keys.push(field.clone());
        }
    }
    for (recorded, owner) in INSTANCE_SYNC_FIELD_OWNERS {
        if fields.iter().any(|f| f == owner) && !keys.iter().any(|k| k == recorded) {
            keys.push((*recorded).to_owned());
        }
    }
    keys
}

/// `resetKeys(fields)`.
fn reset_keys(fields: &[String]) -> Vec<String> {
    let names: Vec<String> = fields
        .iter()
        .flat_map(|f| group_fields(f).unwrap_or_else(|| vec![f.clone()]))
        .collect();
    override_recorded_keys(&names)
}

/// The fields a component property sets on a layer (`PROPERTY_FIELDS`).
fn property_fields(node: &scene_graph::types::SceneNode) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for reference in node
        .component_property_references
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        out.extend(match reference.field.as_str() {
            "TEXT" => &["text", "styleRuns", "textParagraphs"][..],
            "VISIBLE" => &["visible"][..],
            "INSTANCE_SWAP" => &["componentId", "name"][..],
            _ => &[][..],
        });
    }
    out
}

pub(super) fn empty_state() -> InstanceOverrideState {
    InstanceOverrideState {
        descendants: Vec::new(),
        self_: Vec::new(),
    }
}

pub(super) fn state_of(g: &Graph, id: &JsString) -> InstanceOverrideState {
    g.node(id)
        .and_then(|n| n.instance_overrides.value().cloned())
        .unwrap_or_else(empty_state)
}

fn is_slot_content(g: &Graph, id: &JsString) -> bool {
    g.node(id)
        .and_then(truthy_parent)
        .is_some_and(|parent| matches!(g.slot_scope(parent), SlotScope::Slot { .. }))
}

/// `withoutEdits(graph, state)`: the state but what component properties set.
pub(super) fn without_edits(g: &Graph, state: &InstanceOverrideState) -> InstanceOverrideState {
    let mut descendants: JsMap<JsString, JsMap<JsString, Unknown>> = Vec::new();
    for (node_id, fields) in &state.descendants {
        let kept: JsMap<JsString, Unknown> = if is_slot_content(g, node_id) {
            fields.clone()
        } else {
            let driven = g.node(node_id).map(property_fields).unwrap_or_default();
            fields
                .iter()
                .filter(|(field, _)| driven.iter().any(|d| field == *d))
                .cloned()
                .collect()
        };
        if !kept.is_empty() {
            descendants.push((node_id.clone(), kept));
        }
    }
    InstanceOverrideState {
        descendants,
        self_: Vec::new(),
    }
}

/// The outermost instance around `id` (the instance itself when no other holds it).
fn outermost_instance(g: &Graph, id: &JsString) -> JsString {
    let mut outermost = id.clone();
    let mut parent = g
        .node(id)
        .and_then(truthy_parent)
        .and_then(|p| g.find_instance_ancestor(p));
    while let Some(p) = parent {
        outermost = p.clone();
        parent = g
            .node(&p)
            .and_then(truthy_parent)
            .and_then(|q| g.find_instance_ancestor(q));
    }
    outermost
}

impl Editor {
    /// `overrideOwner(id)`: the instance a layer's own edits are recorded on.
    fn override_owner(g: &Graph, id: &JsString) -> Option<JsString> {
        let node = g.node(id)?;
        if kind(node) == "INSTANCE" {
            return Some(id.clone());
        }
        let parent = truthy_parent(node)?;
        g.closest(parent, &mut |_, n| Ok(kind(n) == "INSTANCE"))
            .ok()
            .flatten()
    }

    /// `instanceHasOverrides` is in `figma.rs`; this is `layerHasOverrides(id)`.
    pub fn layer_has_overrides(&self, g: &Graph, id: &JsString) -> bool {
        let Some(node) = g.node(id) else {
            return false;
        };
        if is_slot_content(g, id) {
            return false;
        }
        if kind(node) == "INSTANCE" {
            return node
                .instance_overrides
                .value()
                .is_some_and(|s| !s.self_.is_empty() || !s.descendants.is_empty());
        }
        Self::override_owner(g, id).is_some_and(|owner| {
            state_of(g, &owner)
                .descendants
                .iter()
                .find(|(k, _)| k == id)
                .is_some_and(|(_, f)| !f.is_empty())
        })
    }

    /// `overriddenFields(id)`.
    pub fn overridden_fields(&self, g: &Graph, id: &JsString) -> Vec<JsString> {
        let Some(node) = g.node(id) else {
            return Vec::new();
        };
        if is_slot_content(g, id) {
            return Vec::new();
        }
        let entry: Option<JsMap<JsString, Unknown>> = if kind(node) == "INSTANCE" {
            node.instance_overrides.value().map(|s| s.self_.clone())
        } else {
            Self::override_owner(g, id).and_then(|owner| {
                state_of(g, &owner)
                    .descendants
                    .iter()
                    .find(|(k, _)| k == id)
                    .map(|(_, f)| f.clone())
            })
        };
        let mut out: Vec<JsString> = Vec::new();
        for (field, _) in entry.unwrap_or_default() {
            let owned = field
                .to_rust()
                .and_then(|f| {
                    INSTANCE_SYNC_FIELD_OWNERS
                        .iter()
                        .find(|(recorded, _)| *recorded == f)
                        .map(|(_, owner)| JsString::from(*owner))
                })
                .unwrap_or(field);
            if !out.contains(&owned) {
                out.push(owned);
            }
        }
        out
    }

    /// `canOverrideFields(id)`.
    pub fn can_override_fields(&self, g: &Graph, id: &JsString) -> bool {
        g.node(id).is_some() && !is_slot_content(g, id) && Self::override_owner(g, id).is_some()
    }

    /// `resetInstanceOverridesFromSelection(id)` (instances.ts:170).
    pub fn reset_instance_overrides(&mut self, g: &mut Graph, id: &JsString) -> R<()> {
        if !g.node(id).is_some_and(|n| kind(n) == "INSTANCE") {
            return Ok(());
        }
        self.record_subtree_edit(g, "Reset all changes", std::slice::from_ref(id), |_, g| {
            // A layer put in place of a component's layer goes; the sync brings that layer back.
            let mut replaced: Vec<JsString> = Vec::new();
            fn collect(g: &Graph, id: &JsString, replaced: &mut Vec<JsString>) {
                let Some(node) = g.node(id) else { return };
                for child in crate::child_ids(node) {
                    if g.is_replaced_layer(child) {
                        replaced.push(child.clone());
                    } else {
                        collect(g, child, replaced);
                    }
                }
            }
            collect(g, id, &mut replaced);
            for layer in &replaced {
                g.delete_node(layer)?;
            }
            fn visit(g: &mut Graph, id: &JsString) -> R<()> {
                let Some(node) = g.node(id).cloned() else {
                    return Ok(());
                };
                if kind(&node) == "INSTANCE" {
                    let state = without_edits(g, &state_of(g, id));
                    g.update_node(
                        id,
                        patch(vec![NodeField::Instanceoverrides(Slot::Value(state))]),
                    )?;
                }
                let children = g
                    .node(id)
                    .map(|n| crate::child_ids(n).to_vec())
                    .unwrap_or_default();
                for child in children {
                    visit(g, &child)?;
                }
                Ok(())
            }
            visit(g, id)?;
            let outermost = outermost_instance(g, id);
            g.sync_instance(&outermost)
        })
    }

    /// `resetLayerOverridesFromSelection(id, fields)` (instances.ts:229).
    pub fn reset_layer_overrides(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        fields: Option<&[String]>,
    ) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let _ = node;
        let Some(owner) = Self::override_owner(g, id) else {
            return Ok(());
        };
        // Slot content is not an override, so resetting its row would revert the instance's copy.
        if is_slot_content(g, id) {
            return Ok(());
        }
        let label = if fields.is_some() {
            "Reset property changes"
        } else {
            "Reset layer changes"
        };
        self.record_subtree_edit(g, label, &[owner], |_, g| {
            // The refusals of `resetInstanceOverrideFields` change nothing.
            reset_override_fields(g, id, fields).map(|_| ())
        })
    }
}

/// `resetInstanceOverrideFields(graph, nodeId, fields)` (overrides.ts:545): why it refuses, with
/// nothing changed; the editor does not read it.
pub fn reset_override_fields(
    g: &mut Graph,
    id: &JsString,
    fields: Option<&[String]>,
) -> R<Option<String>> {
    let Some(node) = g.node(id).cloned() else {
        return Ok(Some(format!("Node \"{}\" not found.", id.spelled())));
    };
    let is_instance = kind(&node) == "INSTANCE";
    if !is_instance
        && truthy_parent(&node).is_some_and(|p| matches!(g.slot_scope(p), SlotScope::Slot { .. }))
    {
        let why = "slot content is not an override; reset the content instead.";
        return Ok(Some(why.to_owned()));
    }
    let owner: Option<JsString> = if is_instance {
        Some(id.clone())
    } else {
        truthy_parent(&node).and_then(|p| g.find_instance_ancestor(p))
    };
    let Some(owner) = owner else {
        let why = format!("Layer \"{}\" is not inside an instance.", id.spelled());
        return Ok(Some(why));
    };
    let mut named = fields.unwrap_or_default().iter();
    if let Some(unknown) = named.find(|field| !is_override_marker_field(field)) {
        return Ok(Some(format!("Unknown override field \"{unknown}\".")));
    }
    let keys = fields.map(reset_keys);
    let without = |state: &mut InstanceOverrideState, target: &JsString| {
        let Some(keys) = &keys else {
            state.descendants.retain(|(k, _)| k != target);
            return;
        };
        let Some(entry) = state.descendants.iter_mut().find(|(k, _)| k == target) else {
            return;
        };
        entry
            .1
            .retain(|(field, _)| !keys.iter().any(|k| field == k.as_str()));
        if entry.1.is_empty() {
            state.descendants.retain(|(k, _)| k != target);
        }
    };
    if is_instance {
        let mut state = state_of(g, id);
        match &keys {
            Some(keys) => state
                .self_
                .retain(|(field, _)| !keys.iter().any(|k| field == k.as_str())),
            None => {
                state.self_.clear();
                state.descendants.clear();
            }
        }
        g.update_node(
            id,
            patch(vec![NodeField::Instanceoverrides(Slot::Value(state))]),
        )?;
    } else {
        let mut state = state_of(g, &owner);
        without(&mut state, id);
        g.update_node(
            &owner,
            patch(vec![NodeField::Instanceoverrides(Slot::Value(state))]),
        )?;
    }
    let outermost = outermost_instance(g, &owner);
    g.sync_instance(&outermost)?;
    Ok(None)
}
