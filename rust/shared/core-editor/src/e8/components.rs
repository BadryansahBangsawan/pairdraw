//! Instance and component members of a layer proxy: `createInstance`, `detachInstance` and
//! `swapComponent` (proxy.ts), and `resetOverrides` (overrides.ts).

use scene_graph::scene::Graph;
use scene_graph::scene::slots::SlotScope;
use scene_graph::types::{InstanceOverrideState, JsMap, JsString, NodeField, Slot, Unknown};

use super::methods::read_internal_id;
use super::value::V;
use super::{error, type_error};
use crate::{Editor, R, assert_node_editable, kind, patch, truthy_parent};

/// The fields a component property sets on a layer (`propertyFields`, overrides.ts).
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

fn state_of(g: &Graph, id: &JsString) -> InstanceOverrideState {
    g.node(id)
        .and_then(|n| n.instance_overrides.value().cloned())
        .unwrap_or(InstanceOverrideState {
            descendants: Vec::new(),
            self_: Vec::new(),
        })
}

/// `withoutEdits(graph, state)` (overrides.ts): only what component properties set stays.
fn without_edits(g: &Graph, state: &InstanceOverrideState) -> InstanceOverrideState {
    let mut descendants: JsMap<JsString, JsMap<JsString, Unknown>> = Vec::new();
    for (node_id, fields) in &state.descendants {
        let in_slot = g
            .node(node_id)
            .and_then(truthy_parent)
            .is_some_and(|parent| matches!(g.slot_scope(parent), SlotScope::Slot { .. }));
        let kept: JsMap<JsString, Unknown> = if in_slot {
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

/// The outermost instance around `id`, or `id` itself.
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

/// `resetInstanceOverrides(graph, root)` (overrides.ts).
fn reset_instance_overrides(g: &mut Graph, root: &JsString) -> R<()> {
    fn collect(g: &Graph, id: &JsString, replaced: &mut Vec<JsString>) {
        for child in g.get_children(id) {
            if g.is_replaced_layer(&child) {
                replaced.push(child);
            } else {
                collect(g, &child, replaced);
            }
        }
    }
    let mut replaced = Vec::new();
    collect(g, root, &mut replaced);
    for id in &replaced {
        g.delete_node(id)?;
    }
    fn visit(g: &mut Graph, id: &JsString) -> R<()> {
        if g.node(id).is_some_and(|n| kind(n) == "INSTANCE") {
            let state = without_edits(g, &state_of(g, id));
            g.update_node(
                id,
                patch(vec![NodeField::Instanceoverrides(Slot::Value(state))]),
            )?;
        }
        for child in g.get_children(id) {
            visit(g, &child)?;
        }
        Ok(())
    }
    visit(g, root)?;
    let outermost = outermost_instance(g, root);
    g.sync_instance(&outermost)
}

impl Editor {
    /// The instance and component methods, or `None` for another method.
    pub(super) fn component_calls(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        method: &str,
        args: &[V],
    ) -> Option<R<V>> {
        let run = |e: &mut Editor, g: &mut Graph| -> R<V> {
            match method {
                "createInstance" => {
                    let node = e.raw(g, id)?;
                    if kind(&node) != "COMPONENT" {
                        return Err(error("createInstance() can only be called on components"));
                    }
                    let page = e.api()?.current_page.clone();
                    let made =
                        g.create_instance(id, &page, &scene_graph::types::NodePatch::default())?;
                    let Some(instance) = made else {
                        return Err(error("Failed to create instance"));
                    };
                    e.wrap_node(g, &instance)
                }
                "detachInstance" => {
                    let node = e.raw(g, id)?;
                    if kind(&node) != "INSTANCE" {
                        return Err(error("detachInstance() can only be called on instances"));
                    }
                    assert_node_editable(g, id)?;
                    g.detach_instance(id)?;
                    e.wrap_node(g, id)
                }
                "swapComponent" => {
                    let node = e.raw(g, id)?;
                    if kind(&node) != "INSTANCE" {
                        return Err(error("swapComponent() can only be called on instances"));
                    }
                    let component = args.first().unwrap_or(&V::Undef);
                    let target = match component {
                        V::Undef | V::Null => return Err(read_internal_id(component)),
                        V::Node(target) => g.node(target).filter(|n| kind(n) == "COMPONENT"),
                        _ => None,
                    };
                    let Some(target) = target.map(crate::node_id) else {
                        return Err(error("swapComponent() needs a component"));
                    };
                    assert_node_editable(g, id)?;
                    g.swap_instance_component(id, &target, false, true)?;
                    Ok(V::Undef)
                }
                // "resetOverrides"
                _ => {
                    let node = e.raw(g, id)?;
                    if kind(&node) != "INSTANCE" {
                        return Err(type_error(
                            "resetOverrides() can only be called on instances",
                        ));
                    }
                    assert_node_editable(g, id)?;
                    reset_instance_overrides(g, id)?;
                    Ok(V::Undef)
                }
            }
        };
        matches!(
            method,
            "createInstance" | "detachInstance" | "swapComponent" | "resetOverrides"
        )
        .then(|| run(self, g))
    }
}

/// `assertComponentSourceScope(graph, id, method)` (component-scope.ts).
fn assert_component_source_scope(g: &Graph, id: &JsString, method: &str) -> R<()> {
    let Some(node) = g.node(id) else {
        return Ok(());
    };
    let fail = |detail: String| -> R<()> {
        Err(error(format!(
            "in {method}: Cannot create component from node. {detail}"
        )))
    };
    let name = |n: &scene_graph::types::SceneNode| {
        n.name.value().map(JsString::spelled).unwrap_or_default()
    };
    match kind(node) {
        "INSTANCE" => {
            return fail(format!(
                "Instance \"{}\" is already an instance; detach it first.",
                name(node)
            ));
        }
        "COMPONENT" | "COMPONENT_SET" => {
            return fail(format!("\"{}\" is already a component.", name(node)));
        }
        _ => {}
    }
    let mut parent = truthy_parent(node).and_then(|p| g.node(p));
    while let Some(p) = parent {
        match kind(p) {
            "INSTANCE" => {
                return fail(format!(
                    "Instance \"{}\" keeps its own layers; detach it or create the component outside it.",
                    name(p)
                ));
            }
            "COMPONENT" | "COMPONENT_SET" => {
                return fail(format!(
                    "\"{}\" holds this layer; create the component outside it.",
                    name(p)
                ));
            }
            _ => {}
        }
        parent = truthy_parent(p).and_then(|q| g.node(q));
    }
    Ok(())
}

impl Editor {
    /// `graph.reparentNode` through the read-freshening graph: its `isDescendant` reads fresh.
    /// The host's fresh-read layout flush: lays the component out and marks the geometry the
    /// layout changed, as the oracle's `updateNode` does inside `componentFromNode`.
    fn flush_component_layout(&mut self, g: &mut Graph, component: &JsString) -> R<()> {
        let before = g.node(component).map(|node| {
            [
                node.x.value().copied().unwrap_or(f64::NAN),
                node.y.value().copied().unwrap_or(f64::NAN),
                node.width.value().copied().unwrap_or(f64::NAN),
                node.height.value().copied().unwrap_or(f64::NAN),
            ]
        });
        crate::layout::compute_all_layouts(&mut self.layout, g, Some(component))?;
        let Some(node) = g.node(component) else {
            return Ok(());
        };
        let after = [
            node.x.value().copied().unwrap_or(f64::NAN),
            node.y.value().copied().unwrap_or(f64::NAN),
            node.width.value().copied().unwrap_or(f64::NAN),
            node.height.value().copied().unwrap_or(f64::NAN),
        ];
        let names = ["x", "y", "width", "height"];
        let changed: Vec<String> = match before {
            Some(before) => names
                .iter()
                .zip(before.iter().zip(after.iter()))
                .filter(|(_, (before, after))| {
                    !(before.is_nan() && after.is_nan()) && before != after
                })
                .map(|(name, _)| (*name).to_owned())
                .collect(),
            None => Vec::new(),
        };
        if !changed.is_empty() {
            g.mark_edited_fields(component, &changed)?;
        }
        // The impact's parents: an auto-layout parent reflows and writes the component's x/y,
        // which the layout publish marks, as the oracle's fresh read does. The final page layout
        // after the tool (host post-step) settles the values again.
        if let Some(parent) = g
            .node(component)
            .and_then(|node| node.parent_id.value().cloned().flatten())
            && g.node(&parent)
                .map(|node| node.layout_mode.value().map(|mode| mode.as_str()))
                != Some(Some("NONE"))
        {
            crate::layout::compute_all_layouts(&mut self.layout, g, Some(&parent))?;
        }
        Ok(())
    }

    fn fresh_reparent(&mut self, g: &mut Graph, id: &JsString, parent: &JsString) -> R<()> {
        let reads = g
            .node(id)
            .is_some_and(|n| id != g.root_id() && kind(n) != "CANVAS");
        if reads {
            self.flush_pending_layout(g)?;
        }
        g.reparent_node(id, parent)
    }

    /// `graph.insertChildAt` through the read-freshening graph.
    fn fresh_insert(&mut self, g: &mut Graph, id: &JsString, parent: &JsString, at: f64) -> R<()> {
        if g.node(id).is_some() && g.node(parent).is_some() {
            self.flush_pending_layout(g)?;
        }
        g.insert_child_at(id, parent, at)
    }

    /// `wrapNodes(graph, type, nodes, parentId, index, props)` (container-wrap.ts) for a
    /// component or a component set, on the read-freshening graph.
    pub(super) fn fresh_wrap_nodes(
        &mut self,
        g: &mut Graph,
        ty: &str,
        nodes: &[scene_graph::types::SceneNode],
        parent: &JsString,
        index: Option<f64>,
        props: Vec<(&str, V)>,
    ) -> R<JsString> {
        self.flush_pending_layout(g)?;
        let refs: Vec<&scene_graph::types::SceneNode> = nodes.iter().collect();
        let bounds = g.axis_aligned_bounds_in_parent(&refs, parent);
        let name = match ty {
            "COMPONENT" => "Component",
            "BOOLEAN_OPERATION" => "Boolean",
            _ => "Component Set",
        };
        let mut fields = vec![
            ("name", super::value::s(name)),
            ("x", V::Num(bounds.x)),
            ("y", V::Num(bounds.y)),
            ("width", V::Num(bounds.width)),
            ("height", V::Num(bounds.height)),
            ("fills", V::Arr(Vec::new())),
        ];
        fields.extend(props);
        let container = g.create_node(
            ty,
            parent,
            &super::value::to_patch(&super::value::obj(fields))?,
        )?;
        // `inStackOrder` reads the parent fresh.
        self.flush_pending_layout(g)?;
        for node in crate::structure::in_stack_order(g, nodes, parent) {
            self.fresh_reparent(g, &crate::node_id(&node), &container)?;
        }
        if let Some(index) = index {
            self.fresh_insert(g, &container, parent, index)?;
        }
        Ok(container)
    }

    /// `figma.createComponentFromNode(node)` (index.ts) with `componentFromNode` (components.ts).
    pub(super) fn figma_component_from_node(&mut self, g: &mut Graph, args: &[V]) -> R<V> {
        let arg = args.first().unwrap_or(&V::Undef);
        let id = match arg {
            V::Undef | V::Null => return Err(read_internal_id(arg)),
            V::Node(id) => Some(id.clone()),
            _ => None,
        };
        self.flush_pending_layout(g)?;
        let Some(raw) = id.and_then(|id| g.node(&id).cloned()) else {
            return Err(error("Node not found"));
        };
        let id = crate::node_id(&raw);
        assert_component_source_scope(g, &id, "createComponentFromNode")?;
        let parent = match raw.parent_id.value().cloned().flatten() {
            Some(parent) => parent,
            None => self.api()?.current_page.clone(),
        };
        let index = g
            .node(&parent)
            .map_or(-1.0, |p| crate::index_of(crate::child_ids(p), &id));
        let component = if matches!(kind(&raw), "FRAME" | "GROUP") {
            let mut props = scene_graph::scene::transfer::clone_node_props_for_transfer(&raw)?;
            // `{ ...cloneNodeProps(node, null), type: 'COMPONENT' }`: the key keeps its place.
            let component_type =
                NodeField::Type(Slot::Value(scene_graph::types::NodeType::Component));
            match props.0.iter_mut().find(|f| matches!(f, NodeField::Type(_))) {
                Some(field) => *field = component_type,
                None => props.0.push(component_type),
            }
            let component = g.create_node("COMPONENT", &parent, &props)?;
            // `componentFromNode` reads through the fresh-read proxy at each structural call, and
            // every read flushes the pending layout of the edits so far. The host graph is not
            // the script graph, so lay the component out at those points here.
            for child in crate::child_ids(&raw) {
                if crate::e8::host_layout_flush() {
                    self.flush_component_layout(g, &component)?;
                }
                self.fresh_reparent(g, child, &component)?;
            }
            if index >= 0.0 {
                if crate::e8::host_layout_flush() {
                    self.flush_component_layout(g, &component)?;
                }
                self.fresh_insert(g, &component, &parent, index)?;
            }
            if crate::e8::host_layout_flush() {
                self.flush_component_layout(g, &component)?;
            }
            g.delete_node(&id)?;
            component
        } else {
            // `componentWrapProps([node])`: `newLayerDefaults('COMPONENT')` and the layer's name.
            let fills = super::api::create_defaults("COMPONENT", 1.0)
                .map_or(V::Undef, |defaults| defaults.get("fills"));
            let name = V::Str(raw.name.value().cloned().unwrap_or_default().0);
            let props = vec![("fills", fills), ("name", name)];
            self.fresh_wrap_nodes(
                g,
                "COMPONENT",
                std::slice::from_ref(&raw),
                &parent,
                (index >= 0.0).then_some(index),
                props,
            )?
        };
        self.wrap_node(g, &component)
    }
}
