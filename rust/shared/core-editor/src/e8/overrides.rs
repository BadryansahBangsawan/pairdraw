//! An instance's `overrides` getter (`figma-api/overrides.ts:742`, `instanceOverrides` at :360):
//! each layer of the instance with the fields an edit changed on it, named as Figma names them.

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::slots::SlotScope;
use scene_graph::types::{JsString, SceneNode};

use super::value::{self, V, obj, s};
use crate::{Editor, R, kind, node_id, truthy_parent};

/// `FIGMA_OVERRIDE_FIELDS` (overrides.ts:125): the names Figma lists for an override of a field.
fn figma_names(field: &str) -> &'static [&'static str] {
    match field {
        "width" | "height" => &["height", "width"],
        "name" => &["name"],
        "visible" => &["visible"],
        "locked" => &["locked"],
        "text" => &["characters", "styledTextSegments"],
        "styleRuns" | "textParagraphs" | "listSpacing" => &["styledTextSegments"],
        "fontSize" => &["fontSize"],
        "fontFamily" | "fontWeight" | "italic" | "fontStyle" => &["fontName"],
        "letterSpacing" => &["letterSpacing"],
        "lineHeight" => &["lineHeight"],
        "textCase" => &["textCase"],
        "textDecoration" => &["textDecoration"],
        "textDecorationStyle" => &["textDecorationStyle"],
        "textDecorationThickness" => &["textDecorationThickness"],
        "textUnderlineOffset" => &["textDecorationOffset"],
        "textDecorationFills" => &["textDecorationColor"],
        "textDecorationSkipInk" => &["textDecorationSkipInk"],
        "textAlignHorizontal" => &["textAlignHorizontal"],
        "textAlignVertical" => &["textAlignVertical"],
        "textAutoResize" => &["textAutoResize"],
        "textTruncation" => &["textTruncation"],
        "maxLines" => &["maxLines"],
        "leadingTrim" => &["leadingTrim"],
        "paragraphSpacing" => &["paragraphSpacing"],
        "paragraphIndent" => &["paragraphIndent"],
        "hangingList" => &["hangingList"],
        "fills" => &["fills"],
        "strokes" => &["strokes"],
        "effects" => &["effects"],
        "opacity" => &["opacity"],
        "blendMode" => &["blendMode"],
        "cornerRadius" => &[
            "bottomLeftRadius",
            "bottomRightRadius",
            "cornerRadius",
            "topLeftRadius",
            "topRightRadius",
        ],
        "topLeftRadius" => &["topLeftRadius"],
        "topRightRadius" => &["topRightRadius"],
        "bottomRightRadius" => &["bottomRightRadius"],
        "bottomLeftRadius" => &["bottomLeftRadius"],
        "cornerSmoothing" => &["cornerSmoothing"],
        "strokeWeight" => &[
            "strokeBottomWeight",
            "strokeLeftWeight",
            "strokeRightWeight",
            "stokeTopWeight",
            "strokeWeight",
        ],
        "borderTopWeight" => &["stokeTopWeight"],
        "borderRightWeight" => &["strokeRightWeight"],
        "borderBottomWeight" => &["strokeBottomWeight"],
        "borderLeftWeight" => &["strokeLeftWeight"],
        "strokeAlign" => &["strokeAlign"],
        "strokeCap" => &["strokeCap"],
        "strokeJoin" => &["strokeJoin"],
        "strokeMiterLimit" => &["strokeMiterLimit"],
        "dashPattern" => &["dashPattern"],
        "layoutWrap" => &["layoutWrap"],
        "primaryAxisAlign" => &["primaryAxisAlignItems"],
        "counterAxisAlign" => &["counterAxisAlignItems"],
        "primaryAxisSizing" => &["primaryAxisSizingMode"],
        "counterAxisSizing" => &["counterAxisSizingMode"],
        "itemSpacing" => &["itemSpacing"],
        "counterAxisSpacing" => &["counterAxisSpacing"],
        "paddingTop" => &["paddingTop"],
        "paddingRight" => &["paddingRight"],
        "paddingBottom" => &["paddingBottom"],
        "paddingLeft" => &["paddingLeft"],
        "gridColumnGap" => &["gridColumnGap"],
        "gridRowGap" => &["gridRowGap"],
        "itemReverseZIndex" => &["itemReverseZIndex"],
        "layoutGrids" => &["layoutGrids"],
        "layoutGrow" => &["layoutGrow"],
        "layoutAlignSelf" => &["layoutAlign"],
        "boundVariables" => &["boundVariables"],
        "variableModes" => &["explicitVariableModes"],
        "fillStyleId" => &["fillStyleId"],
        "strokeStyleId" => &["strokeStyleId"],
        "textStyleId" => &["textStyleId"],
        "effectStyleId" => &["effectStyleId"],
        "gridStyleId" => &["gridStyleId"],
        _ => &[],
    }
}

/// `propertyFields(node)`: fields a component property sets, which Figma does not list.
fn property_fields(node: &SceneNode) -> Vec<String> {
    let mut out = Vec::new();
    if let V::Arr(references) = value::node_field(node, "componentPropertyReferences") {
        for reference in references {
            let field = reference.get("field");
            let names: &[&str] = if field.same(&s("TEXT")) {
                &["text", "styleRuns", "textParagraphs"]
            } else if field.same(&s("VISIBLE")) {
                &["visible"]
            } else if field.same(&s("INSTANCE_SWAP")) {
                &["componentId", "name"]
            } else {
                &[]
            };
            out.extend(names.iter().map(|n| (*n).to_string()));
        }
    }
    out
}

/// `sortKey(name)`: Figma's misspelled top weight sorts as spelled right.
fn sort_key(name: &str) -> &str {
    if name == "stokeTopWeight" {
        "strokeTopWeight"
    } else {
        name
    }
}

/// `figmaFields(fields, skipped)`, sorted as `localeCompare` sorts these ASCII names.
fn figma_fields(fields: &[String], skipped: &[String]) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    for field in fields {
        if skipped.contains(field) {
            continue;
        }
        for name in figma_names(field) {
            if !names.contains(name) {
                names.push(name);
            }
        }
    }
    names.sort_by(|a, b| {
        let (a, b) = (sort_key(a), sort_key(b));
        a.to_lowercase()
            .cmp(&b.to_lowercase())
            .then_with(|| b.cmp(a))
    });
    names
}

fn string_of(value: &JsValue) -> Option<JsString> {
    match value {
        JsValue::String(units) => Some(JsString(units.clone())),
        _ => None,
    }
}

fn units_text(units: &JsString) -> String {
    String::from_utf16_lossy(&units.0)
}

/// `owner.instanceOverrides.descendants.get(id)`'s field names and values.
fn descendant_fields(owner: Option<&SceneNode>, id: &JsString) -> Vec<(String, JsValue)> {
    owner
        .and_then(|o| o.instance_overrides.value())
        .and_then(|state| state.descendants.iter().find(|(k, _)| k == id))
        .map(|(_, fields)| {
            fields
                .iter()
                .map(|(k, v)| (units_text(k), v.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// `resolveCopiedLayer(graph, linked)`.
fn resolve_copied_layer(g: &Graph, linked: &SceneNode) -> SceneNode {
    let mut target = linked.clone();
    for _ in 0..32 {
        let Some(component) = target
            .component_id
            .value()
            .and_then(Option::as_ref)
            .cloned()
        else {
            break;
        };
        if component.0.is_empty() {
            break;
        }
        let parent = truthy_parent(&target).and_then(|p| g.node(p));
        if !parent.is_some_and(|p| kind(p) == "INSTANCE") {
            break;
        }
        let Some(next) = g.node(&component) else {
            break;
        };
        target = next.clone();
    }
    target
}

/// `node.componentId` when truthy.
fn component_of(node: &SceneNode) -> Option<JsString> {
    node.component_id
        .value()
        .and_then(Option::as_ref)
        .filter(|id| !id.0.is_empty())
        .cloned()
}

/// `matchingComponentChild(graph, source, step)`.
fn matching_component_child(g: &Graph, source: &SceneNode, step: &SceneNode) -> Option<SceneNode> {
    let siblings: Vec<SceneNode> = g
        .get_children(&node_id(source))
        .into_iter()
        .filter_map(|id| g.node(&id).cloned())
        .collect();
    let step_id = node_id(step);
    let index = truthy_parent(step)
        .and_then(|p| g.node(p))
        .and_then(|p| crate::child_ids(p).iter().position(|c| *c == step_id));
    let at_index = index.and_then(|i| siblings.get(i));
    if let Some(at) = at_index
        && kind(at) == kind(step)
    {
        return Some(at.clone());
    }
    siblings
        .iter()
        .find(|s| kind(s) == kind(step) && s.name == step.name)
        .or_else(|| siblings.iter().find(|s| kind(s) == kind(step)))
        .cloned()
}

/// `componentLayerByName(graph, node, owner)`.
fn component_layer_by_name(
    g: &Graph,
    node: &SceneNode,
    owner: Option<&SceneNode>,
) -> Option<SceneNode> {
    let owner = owner.filter(|o| kind(o) == "INSTANCE")?;
    let owner_component = component_of(owner)?;
    let owner_id = node_id(owner);
    let mut path: Vec<SceneNode> = Vec::new();
    let mut current = Some(node.clone());
    while let Some(c) = current.clone() {
        if node_id(&c) == owner_id {
            break;
        }
        path.insert(0, c.clone());
        current = truthy_parent(&c).and_then(|p| g.node(p)).cloned();
    }
    current.as_ref()?;
    let mut source = g.node(&owner_component).cloned();
    while let Some(s) = source.clone() {
        if kind(&s) != "INSTANCE" {
            break;
        }
        let Some(next) = component_of(&s) else { break };
        source = g.node(&next).cloned();
    }
    for step in &path {
        source = matching_component_child(g, source.as_ref()?, step);
    }
    source
}

/// `componentLayer(graph, node, owner)`.
fn component_layer(g: &Graph, node: &SceneNode, owner: Option<&SceneNode>) -> Option<SceneNode> {
    let linked = component_of(node).and_then(|id| g.node(&id)).cloned();
    if kind(node) != "INSTANCE" || linked.as_ref().is_some_and(|l| kind(l) == "INSTANCE") {
        return linked.map(|l| resolve_copied_layer(g, &l));
    }
    let source = descendant_fields(owner, &node_id(node))
        .into_iter()
        .find(|(k, _)| k == "sourceComponentId")
        .and_then(|(_, v)| string_of(&v));
    if let Some(source) = source {
        return g.node(&source).cloned();
    }
    component_layer_by_name(g, node, owner)
}

/// `differs(node, source, field)`.
fn differs(node: &SceneNode, source: Option<&SceneNode>, field: &str) -> bool {
    let Some(source) = source else { return true };
    if field == "strokes" {
        let paints = |n: &SceneNode| match value::node_field(n, "strokes") {
            V::Arr(items) => V::Arr(
                items
                    .into_iter()
                    .map(|stroke| match stroke {
                        V::Obj(fields) => V::Obj(
                            fields
                                .into_iter()
                                .filter(|(k, _)| {
                                    *k != value::units("weight") && *k != value::units("align")
                                })
                                .collect(),
                        ),
                        other => other,
                    })
                    .collect(),
            ),
            other => other,
        };
        return !paints(node).same(&paints(source));
    }
    !value::node_field(node, field).same(&value::node_field(source, field))
}

/// `editedFields(graph, node, root)`.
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
        component_of(root).and_then(|id| g.node(&id)).cloned()
    } else {
        component_layer(g, node, owner)
    };
    let mut fields: Vec<String> = Vec::new();
    if kind(node) == "INSTANCE"
        && let Some(state) = node.instance_overrides.value()
    {
        fields.extend(state.self_.iter().map(|(k, _)| units_text(k)));
    }
    fields.extend(
        descendant_fields(owner, &node_id(node))
            .into_iter()
            .map(|(k, _)| k),
    );
    let mut fields: Vec<String> = fields
        .into_iter()
        .map(|f| {
            // `overriddenVariableModeCollection(field)` (instances/overrides.ts:32).
            if !f.starts_with("variableModes/") {
                f
            } else {
                "variableModes".to_string()
            }
        })
        .collect();
    if is_root {
        fields.push("width".to_string());
        fields.push("height".to_string());
    }
    let mut unique: Vec<String> = Vec::new();
    for f in fields {
        if !unique.contains(&f) {
            unique.push(f);
        }
    }
    unique
        .into_iter()
        .filter(|f| differs(node, source.as_ref(), f))
        .collect()
}

impl Editor {
    /// The `overrides` getter: `undefined` but for an instance, read after pending layout.
    pub(super) fn instance_overrides(&mut self, g: &mut Graph, id: &JsString) -> R<V> {
        let node = self.raw(g, id)?;
        if kind(&node) != "INSTANCE" {
            return Ok(V::Undef);
        }
        self.flush_pending_layout(g)?;
        let Some(root) = g.node(id).cloned() else {
            return Ok(V::Arr(Vec::new()));
        };
        let mut out = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(node) = stack.pop() {
            let nid = node_id(&node);
            let is_root = nid == node_id(&root);
            let slot_content = !is_root
                && truthy_parent(&node)
                    .is_some_and(|p| matches!(g.slot_scope(p), SlotScope::Slot { .. }));
            if !slot_content {
                let mut skipped = property_fields(&node);
                if !is_root {
                    skipped.push("width".to_string());
                    skipped.push("height".to_string());
                }
                let fields = figma_fields(&edited_fields(g, &node, &root), &skipped);
                if !fields.is_empty() {
                    out.push(obj(vec![
                        ("id", V::Str(nid.0.clone())),
                        (
                            "overriddenFields",
                            V::Arr(fields.into_iter().map(s).collect()),
                        ),
                    ]));
                }
            }
            let children: Vec<SceneNode> = g
                .get_children(&nid)
                .into_iter()
                .filter_map(|c| g.node(&c).cloned())
                .collect();
            stack.extend(children.into_iter().rev());
        }
        Ok(V::Arr(out))
    }
}
