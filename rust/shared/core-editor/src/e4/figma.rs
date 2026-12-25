//! `figma-api/overrides.ts` `instanceOverrides`: which layers of an instance differ from their
//! component, as the editor's `instanceHasOverrides` reads it. The editor only asks whether any
//! layer has an entry, so the entries keep no field names (Figma's sorted list of them is not
//! built).

use scene_graph::scene::Graph;
use scene_graph::scene::fields::{get, holds_undefined};
use scene_graph::scene::slots::SlotScope;
use scene_graph::types::{Field, JsString, NodeField, SceneNode, SceneNodeStrokeAlign, Stroke};

use crate::{Editor, child_ids, kind, node_id, truthy_parent};

/// The fields Figma lists an override of ours under; `true` for a field it lists at all
/// (`FIGMA_OVERRIDE_FIELDS`). A layer's own size, size limits, clipping, the layout mode and a
/// swap are not listed.
fn figma_lists(field: &str) -> bool {
    matches!(
        field,
        "width"
            | "height"
            | "name"
            | "visible"
            | "locked"
            | "text"
            | "styleRuns"
            | "textParagraphs"
            | "listSpacing"
            | "fontSize"
            | "fontFamily"
            | "fontWeight"
            | "italic"
            | "fontStyle"
            | "letterSpacing"
            | "lineHeight"
            | "textCase"
            | "textDecoration"
            | "textDecorationStyle"
            | "textDecorationThickness"
            | "textUnderlineOffset"
            | "textDecorationFills"
            | "textDecorationSkipInk"
            | "textAlignHorizontal"
            | "textAlignVertical"
            | "textAutoResize"
            | "textTruncation"
            | "maxLines"
            | "leadingTrim"
            | "paragraphSpacing"
            | "paragraphIndent"
            | "hangingList"
            | "fills"
            | "strokes"
            | "effects"
            | "opacity"
            | "blendMode"
            | "cornerRadius"
            | "topLeftRadius"
            | "topRightRadius"
            | "bottomRightRadius"
            | "bottomLeftRadius"
            | "cornerSmoothing"
            | "strokeWeight"
            | "borderTopWeight"
            | "borderRightWeight"
            | "borderBottomWeight"
            | "borderLeftWeight"
            | "strokeAlign"
            | "strokeCap"
            | "strokeJoin"
            | "strokeMiterLimit"
            | "dashPattern"
            | "layoutWrap"
            | "primaryAxisAlign"
            | "counterAxisAlign"
            | "primaryAxisSizing"
            | "counterAxisSizing"
            | "itemSpacing"
            | "counterAxisSpacing"
            | "paddingTop"
            | "paddingRight"
            | "paddingBottom"
            | "paddingLeft"
            | "gridColumnGap"
            | "gridRowGap"
            | "itemReverseZIndex"
            | "layoutGrids"
            | "layoutGrow"
            | "layoutAlignSelf"
            | "boundVariables"
            | "variableModes"
            | "fillStyleId"
            | "strokeStyleId"
            | "textStyleId"
            | "effectStyleId"
            | "gridStyleId"
    )
}

/// The value of a field as `Reflect.get(node, field)` reads it: `None` when it is `undefined`.
fn value_of(node: &SceneNode, field: &str) -> Option<NodeField> {
    get(node, field).filter(|f| !holds_undefined(f))
}

/// `paints(strokes)`: a stroke by its paint alone, no weight or alignment.
fn paints(strokes: &Field<Vec<Stroke>>) -> Option<Vec<Stroke>> {
    strokes.value().map(|list| {
        list.iter()
            .cloned()
            .map(|mut s| {
                s.weight = 0.0;
                s.align = SceneNodeStrokeAlign::ALL[0];
                s
            })
            .collect()
    })
}

/// `differs(node, source, field)`.
fn differs(node: &SceneNode, source: Option<&SceneNode>, field: &str) -> bool {
    let Some(source) = source else {
        return true;
    };
    if field == "strokes" {
        return paints(&node.strokes) != paints(&source.strokes);
    }
    value_of(node, field) != value_of(source, field)
}

fn component_id(node: &SceneNode) -> Option<JsString> {
    node.component_id
        .value()
        .cloned()
        .flatten()
        .filter(|c| !c.0.is_empty())
}

/// `resolveCopiedLayer(graph, linked)`: follow a nested copy's chain to the layer an edit
/// belongs to.
fn resolve_copied_layer<'a>(g: &'a Graph, linked: &'a SceneNode) -> &'a SceneNode {
    let mut target = linked;
    for _ in 0..32 {
        let Some(next_id) = component_id(target) else {
            break;
        };
        let parent = truthy_parent(target).and_then(|p| g.node(p));
        if parent.is_none_or(|p| kind(p) != "INSTANCE") {
            break;
        }
        let Some(next) = g.node(&next_id) else { break };
        target = next;
    }
    target
}

/// `matchingComponentChild(graph, source, step)`.
fn matching_component_child<'a>(
    g: &'a Graph,
    source: &SceneNode,
    step: &SceneNode,
) -> Option<&'a SceneNode> {
    let siblings: Vec<&SceneNode> = child_ids(source).iter().filter_map(|c| g.node(c)).collect();
    let index = truthy_parent(step)
        .and_then(|p| g.node(p))
        .and_then(|p| child_ids(p).iter().position(|c| *c == node_id(step)));
    if let Some(at) = index
        && let Some(candidate) = child_ids(source).get(at).and_then(|c| g.node(c))
        && kind(candidate) == kind(step)
    {
        return Some(candidate);
    }
    let _ = siblings.len();
    child_ids(source)
        .iter()
        .filter_map(|c| g.node(c))
        .find(|s| kind(s) == kind(step) && s.name.value() == step.name.value())
        .or_else(|| {
            child_ids(source)
                .iter()
                .filter_map(|c| g.node(c))
                .find(|s| kind(s) == kind(step))
        })
}

/// `componentLayerByName(graph, node, owner)`: a copy made by cloning carries no link to its
/// source, so match the path from its instance to the instance's component.
fn component_layer_by_name<'a>(
    g: &'a Graph,
    node: &SceneNode,
    owner: Option<&SceneNode>,
) -> Option<&'a SceneNode> {
    let owner = owner.filter(|o| kind(o) == "INSTANCE")?;
    let mut source_id = component_id(owner)?;
    let mut path: Vec<SceneNode> = Vec::new();
    let mut current = Some(node.clone());
    while let Some(c) = current {
        if node_id(&c) == node_id(owner) {
            current = Some(c);
            break;
        }
        let parent = truthy_parent(&c).and_then(|p| g.node(p)).cloned();
        path.insert(0, c);
        current = parent;
    }
    current?;
    let mut source = g.node(&source_id);
    while let Some(s) = source {
        if kind(s) != "INSTANCE" {
            break;
        }
        let Some(next) = component_id(s) else { break };
        source_id = next;
        source = g.node(&source_id);
    }
    for step in &path {
        source = matching_component_child(g, source?, step);
    }
    source
}

/// `componentLayer(graph, node, owner)`: the layer of the component a node copies.
pub(super) fn component_layer<'a>(
    g: &'a Graph,
    node: &SceneNode,
    owner: Option<&SceneNode>,
) -> Option<&'a SceneNode> {
    let linked = component_id(node).and_then(|c| g.node(&c));
    if kind(node) != "INSTANCE" || linked.is_some_and(|l| kind(l) == "INSTANCE") {
        return linked.map(|l| resolve_copied_layer(g, l));
    }
    let source = owner
        .and_then(|o| o.instance_overrides.value())
        .and_then(|s| s.descendants.iter().find(|(k, _)| *k == node_id(node)))
        .and_then(|(_, fields)| fields.iter().find(|(k, _)| k == "sourceComponentId"))
        .map(|(_, v)| v.clone());
    if let Some(js_value::JsValue::String(units)) = source {
        return g.node(&JsString(units));
    }
    component_layer_by_name(g, node, owner)
}

/// `editedFields(graph, node, root)` as a list.
fn edited_fields(g: &Graph, node: &SceneNode, root: &SceneNode) -> Vec<String> {
    let is_root = node_id(node) == node_id(root);
    let owner = if is_root {
        None
    } else {
        truthy_parent(node)
            .and_then(|p| g.find_instance_ancestor(p))
            .and_then(|id| g.node(&id))
    };
    let source = if is_root {
        component_id(root).and_then(|c| g.node(&c))
    } else {
        component_layer(g, node, owner)
    };
    let mut fields: Vec<String> = Vec::new();
    let mut push = |name: String| {
        if !fields.contains(&name) {
            fields.push(name);
        }
    };
    let name_of = |key: &JsString| {
        let text = String::from_utf16_lossy(&key.0);
        if text.starts_with("variableModes/") {
            "variableModes".to_owned()
        } else {
            text
        }
    };
    if kind(node) == "INSTANCE"
        && let Some(state) = node.instance_overrides.value()
    {
        for (key, _) in &state.self_ {
            push(name_of(key));
        }
    }
    if let Some(entry) = owner
        .and_then(|o| o.instance_overrides.value())
        .and_then(|s| s.descendants.iter().find(|(k, _)| *k == node_id(node)))
    {
        for (key, _) in &entry.1 {
            push(name_of(key));
        }
    }
    if is_root {
        push("width".to_owned());
        push("height".to_owned());
    }
    fields.retain(|f| differs(node, source, f));
    fields
}

/// The fields a component property sets on a layer, which Figma reports as the property's.
fn property_driven(node: &SceneNode) -> Vec<&'static str> {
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

impl Editor {
    /// The fields an instance and its layers have of their own, those `instance_has_overrides` counts, one for each
    /// layer and field.
    pub fn instance_override_fields(&self, g: &Graph, id: &JsString) -> Vec<String> {
        fn visit(g: &Graph, node: &SceneNode, root: &SceneNode, found: &mut Vec<String>) {
            let layer = node_id(node);
            let in_slot = truthy_parent(node)
                .is_some_and(|p| matches!(g.slot_scope(p), SlotScope::Slot { .. }));
            if !in_slot {
                let mut skipped = property_driven(node);
                if layer != node_id(root) {
                    skipped.extend(["width", "height"]);
                }
                let fields = edited_fields(g, node, root);
                found.extend(
                    fields
                        .into_iter()
                        .filter(|f| !skipped.contains(&f.as_str()) && figma_lists(f)),
                );
            }
            for child in child_ids(node).iter().filter_map(|c| g.node(c)) {
                visit(g, child, root, found);
            }
        }
        let mut found = Vec::new();
        if let Some(root) = g.node(id).filter(|root| kind(root) == "INSTANCE") {
            visit(g, root, root, &mut found);
        }
        found
    }

    /// `instanceHasOverrides(id)` (instances.ts:151): whether `id` is an instance holding any edit
    /// of its own, slot content apart.
    pub fn instance_has_overrides(&self, g: &Graph, id: &JsString) -> bool {
        let Some(root) = g.node(id) else {
            return false;
        };
        if kind(root) != "INSTANCE" {
            return false;
        }
        let in_slot = |layer: &JsString| {
            g.node(layer)
                .and_then(truthy_parent)
                .is_some_and(|p| matches!(g.slot_scope(p), SlotScope::Slot { .. }))
        };
        fn visit(
            g: &Graph,
            node: &SceneNode,
            root: &SceneNode,
            in_slot: &dyn Fn(&JsString) -> bool,
        ) -> bool {
            let layer = node_id(node);
            let slot_content = layer != node_id(root) && in_slot(&layer);
            if !slot_content {
                let mut skipped = property_driven(node);
                if layer != node_id(root) {
                    skipped.extend(["width", "height"]);
                }
                let listed = edited_fields(g, node, root)
                    .iter()
                    .any(|f| !skipped.contains(&f.as_str()) && figma_lists(f));
                // `.some(!isSlotContent(entry.id))` of the editor.
                if listed && !in_slot(&layer) {
                    return true;
                }
            }
            child_ids(node)
                .iter()
                .filter_map(|c| g.node(c))
                .any(|child| visit(g, child, root, in_slot))
        }
        visit(g, root, root, &in_slot)
    }
}
