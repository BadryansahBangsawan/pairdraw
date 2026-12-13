//! Layer proxy methods beyond the tree and plugin data ones: `clone` (proxy.ts), the finders
//! (traversal.ts) and the aspect ratio lock (accessors/layout.ts).

use std::collections::VecDeque;

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodePatch, SceneNode};

use super::value::{self, V, obj, s};
use super::{error, type_error, unported};
use crate::{Editor, R, assert_node_editable, truthy_parent};

/// `descendants(scene, node)` (basic.ts) as resize snapshots, in tree order.
fn descendants(
    g: &Graph,
    id: &JsString,
    out: &mut Vec<(JsString, scene_graph::types::SceneNode)>,
) -> R<()> {
    for child in g.get_children(id) {
        if let Some(node) = g.node(&child) {
            out.push((
                child.clone(),
                scene_graph::scene::resize::create_resize_snapshot(node)?,
            ));
        }
        descendants(g, &child, out)?;
    }
    Ok(())
}

/// The node types `findAllWithCriteria` keeps, or every type.
enum Criteria {
    All,
    Types(Vec<V>),
}

/// The front of V8's `new Set(value)` refusal: `typeof`, with a primitive's spelling.
fn not_iterable_label(value: &V) -> String {
    match value {
        V::Num(n) => format!("number {}", js_json::number_to_string(*n)),
        V::Bool(b) => format!("boolean {b}"),
        other => other.type_name().to_owned(),
    }
}

impl Editor {
    pub(super) fn more_calls(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        method: &str,
        args: &[V],
    ) -> R<V> {
        match method {
            "lockAspectRatio" | "unlockAspectRatio" => {
                self.set_aspect_ratio_lock(g, id, method == "lockAspectRatio")?;
                Ok(V::Undef)
            }
            "clone" => self.clone_node(g, id),
            "rescale" => {
                let value = args.first().cloned().unwrap_or(V::Undef);
                let scale = super::node::finite_number(g, &value, "scale", "rescale")?;
                assert_node_editable(g, id)?;
                let node = self.raw(g, id)?;
                self.flush_pending_layout_before(g, &node, true)?;
                if let Some(parent) = truthy_parent(&node)
                    && g.find_instance_ancestor(parent).is_some()
                {
                    return Err(error(
                        "This property cannot be overridden in an instance: size",
                    ));
                }
                g.rescale_node_tree(id, scale)?;
                let mut scaled = vec![id.clone()];
                let mut below = Vec::new();
                descendants(g, id, &mut below)?;
                scaled.extend(below.into_iter().map(|(child, _)| child));
                for layer in &scaled {
                    if let Some(current) = g.node(layer) {
                        crate::layout::restored_hugged_size(&mut self.layout, current);
                    }
                }
                Ok(V::Undef)
            }
            "resize" | "resizeWithoutConstraints" => {
                let width = args.first().cloned().unwrap_or(V::Undef);
                let height = args.get(1).cloned().unwrap_or(V::Undef);
                self.resize_node(g, id, &width, &height, method == "resize")?;
                Ok(V::Undef)
            }
            "findAll" | "findChildren" => {
                let callback = args.first().cloned().unwrap_or(V::Undef);
                let mut out = Vec::new();
                self.find(g, id, method == "findAll", &Criteria::All, &mut out)?;
                if callback.truthy() && !out.is_empty() {
                    return Err(type_error("callback is not a function"));
                }
                Ok(V::Arr(out))
            }
            "findAllWithCriteria" => {
                let criteria = args.first().cloned().unwrap_or(V::Undef);
                // `criteria.types`: a property read, `undefined` for every value but null.
                let types = match &criteria {
                    V::Undef | V::Null => {
                        return Err(type_error(format!(
                            "Cannot read properties of {} (reading 'types')",
                            criteria.js_string()
                        )));
                    }
                    other => other.get("types"),
                };
                let criteria = if !types.truthy() {
                    Criteria::All
                } else {
                    // `new Set(criteria.types)`: its elements, or V8's refusal.
                    match types {
                        V::Arr(items) => Criteria::Types(items),
                        // A string or a byte array is iterable: elements no layer type is.
                        V::Str(_) | V::Bytes(_) => Criteria::Types(Vec::new()),
                        V::Other(super::value::OtherKind::Set(items)) => Criteria::Types(items),
                        // A Map iterates `[key, value]` pairs, never a type.
                        V::Other(super::value::OtherKind::Map(_)) => Criteria::Types(Vec::new()),
                        other => {
                            return Err(type_error(format!(
                                "{} is not iterable (cannot read property Symbol(Symbol.iterator))",
                                not_iterable_label(&other)
                            )));
                        }
                    }
                };
                let mut out = Vec::new();
                self.find(g, id, true, &criteria, &mut out)?;
                Ok(V::Arr(out))
            }
            _ => self
                .component_calls(g, id, method, args)
                .or_else(|| self.variable_calls(g, id, method, args))
                .or_else(|| self.text_calls(g, id, method, args))
                .unwrap_or_else(|| Err(unported(method))),
        }
    }

    /// `findAll` / `findChildren` (traversal.ts) on the graph the proxies hold, so only wrapping a
    /// layer the API has not seen flushes pending layout.
    fn find(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        deep: bool,
        criteria: &Criteria,
        out: &mut Vec<V>,
    ) -> R<()> {
        let generated = g.node(id).is_some_and(super::node::is_generated_frame);
        let children = if generated {
            Vec::new()
        } else {
            g.get_children(id)
        };
        if !deep {
            for child in children {
                out.push(self.wrap_node(g, &child)?);
            }
            return Ok(());
        }
        for child in children {
            let proxy = self.wrap_node(g, &child)?;
            let keep = match criteria {
                Criteria::All => true,
                Criteria::Types(types) => {
                    let kind = self.node_get(g, &child, "type")?;
                    types
                        .iter()
                        .any(|t| matches!(t, V::Str(_)) && t.same(&kind))
                }
            };
            if keep {
                out.push(proxy);
            }
            self.find(g, &child, true, criteria, out)?;
        }
        Ok(())
    }

    /// `resizeNode(target, internals, width, height, constrained)` (basic.ts).
    fn resize_node(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        width: &V,
        height: &V,
        constrained: bool,
    ) -> R<()> {
        assert_node_editable(g, id)?;
        let node = self.raw(g, id)?;
        self.flush_pending_layout_before(g, &node, constrained)?;
        let method = if constrained {
            "resize"
        } else {
            "resizeWithoutConstraints"
        };
        let mut size = [0.0; 2];
        for (slot, (property, value)) in size.iter_mut().zip([("width", width), ("height", height)])
        {
            let problem = match value {
                V::Num(n) if !n.is_nan() => {
                    (*n < 0.0).then(|| "Too small: expected number to be >=0".to_owned())
                }
                V::Undef => Some("Required value missing".to_owned()),
                V::Num(_) => Some("Expected number, received NaN".to_owned()),
                V::Arr(_) => Some("Expected number, received array".to_owned()),
                V::Null => Some("Expected number, received null".to_owned()),
                other => Some(format!("Expected number, received {}", other.type_name())),
            };
            if let Some(problem) = problem {
                return Err(error(format!(
                    "in {method}: Property \"{property}\" failed validation: {problem}"
                )));
            }
            if let V::Num(n) = value {
                *slot = *n;
            }
        }
        let [mut w, mut h] = size;
        let node_kind = crate::kind(&node).to_owned();
        if node_kind == "VECTOR" && w == 0.0 && h == 0.0 {
            return Err(error("Cannot set width and height of vector node to zero"));
        }
        if w.is_nan() || h.is_nan() {
            return Err(error("Number must be finite"));
        }
        if constrained {
            w = w.max(1e-4);
            h = if node_kind == "LINE" && h == 0.0 {
                0.0
            } else {
                h.max(1e-4)
            };
        }
        if let Some(parent) = truthy_parent(&node)
            && g.find_instance_ancestor(parent).is_some()
        {
            return Ok(());
        }
        let before = super::node::container_transform(g, &node);
        let num = |k: &str| match value::node_field(&node, k) {
            V::Num(n) => n,
            _ => f64::NAN,
        };
        let (old_w, old_h) = (num("width"), num("height"));
        let mut placed = Vec::new();
        if constrained || node_kind == "INSTANCE" {
            descendants(g, id, &mut placed)?;
        }
        let geometry = if node_kind == "VECTOR" {
            let has_network = !matches!(
                value::node_field(&node, "vectorNetwork"),
                V::Null | V::Undef
            );
            let bounds = if has_network {
                let network = value::node_field(&node, "vectorNetwork");
                let text = value::encode(&network);
                serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|json| core_vector::compute_accurate_bounds(json).ok())
                    .map(|rect| {
                        (
                            rect.get("width")
                                .and_then(serde_json::Value::as_f64)
                                .unwrap_or(0.0),
                            rect.get("height")
                                .and_then(serde_json::Value::as_f64)
                                .unwrap_or(0.0),
                        )
                    })
            } else {
                None
            };
            let from = |old: f64, fallback: f64| if old > 0.0 { old } else { fallback };
            let (from_w, from_h) = (
                from(old_w, bounds.map_or(0.0, |b| b.0)),
                from(old_h, bounds.map_or(0.0, |b| b.1)),
            );
            let snapshot = scene_graph::scene::resize::create_resize_snapshot(&node)?;
            let fields = scene_graph::scene::resize::scaled_geometry_changes(
                &snapshot,
                from_w,
                from_h,
                if w != 0.0 { w } else { from_w },
                if h != 0.0 { h } else { from_h },
            )?;
            value::from_patch(&scene_graph::types::NodePatch(fields))
        } else {
            value::from_patch(&scene_graph::scene::resize::shape_geometry_changes(
                &node, w, h,
            )?)
        };
        let recaptured = value::from_patch(&scene_graph::scene::layout::recaptured_aspect_ratio(
            &node, w, h,
        ));
        let (changed_w, changed_h) = (w != old_w, h != old_h);
        let mut sizing = Vec::new();
        let layout_mode = value::node_field(&node, "layoutMode");
        let row = layout_mode.same(&s("HORIZONTAL"));
        if row || layout_mode.same(&s("VERTICAL")) {
            for (field, changed) in [
                ("primaryAxisSizing", if row { changed_w } else { changed_h }),
                ("counterAxisSizing", if row { changed_h } else { changed_w }),
            ] {
                if changed && !value::node_field(&node, field).same(&s("FIXED")) {
                    sizing.push((super::value::units(field), s("FIXED")));
                }
            }
        }
        if node_kind == "TEXT" {
            let mode = value::node_field(&node, "textAutoResize");
            let hugs = |m: &str| mode.same(&s(m));
            if changed_h && (hugs("HEIGHT") || hugs("WIDTH_AND_HEIGHT")) {
                sizing.push((super::value::units("textAutoResize"), s("NONE")));
            } else if changed_w && hugs("WIDTH_AND_HEIGHT") {
                sizing.push((super::value::units("textAutoResize"), s("HEIGHT")));
            }
        }
        let sizing = V::Obj(sizing);
        let mut update = vec![
            (super::value::units("width"), V::Num(w)),
            (super::value::units("height"), V::Num(h)),
        ];
        for part in [&geometry, &recaptured, &sizing] {
            value::assign(&mut update, part);
        }
        g.update_node(id, value::to_patch(&V::Obj(update))?)?;
        if !placed.is_empty() && old_w > 0.0 && old_h > 0.0 {
            let changes =
                g.compute_constrained_resize_changes(id, (old_w, old_h), (w, h), &placed)?;
            for (child, change) in changes {
                g.update_node(&child, change)?;
            }
        }
        let mut keys: Vec<JsString> = Vec::new();
        if changed_w || changed_h {
            keys.push(JsString(super::value::units("width")));
            keys.push(JsString(super::value::units("height")));
        }
        for part in [&geometry, &recaptured, &sizing] {
            if let V::Obj(fields) = part {
                keys.extend(fields.iter().map(|(k, _)| JsString(k.clone())));
            }
        }
        g.record_instance_override(id, &keys)?;
        self.set_transform(g, id, |_| before)
    }

    /// `clone()` (proxy.ts).
    fn clone_node(&mut self, g: &mut Graph, id: &JsString) -> R<V> {
        assert_node_editable(g, id)?;
        let node = self.raw(g, id)?;
        let parent = match value::node_field(&node, "parentId") {
            V::Str(p) => JsString(p),
            _ => self.api()?.current_page.clone(),
        };
        if let Some(p) = g.node(id).and_then(truthy_parent).cloned() {
            g.assert_child_placement(&p, "clone")?;
        }
        let mut at = Some(parent.clone());
        while let Some(layer) = at {
            if layer == *id {
                // TS copies the layer into its own copy until the stack overflows.
                return Err(error("Maximum call stack size exceeded"));
            }
            at = g.node(&layer).and_then(truthy_parent).cloned();
        }
        let Some(cloned) = g.clone_tree(id, &parent, &NodePatch(Vec::new()))? else {
            return Err(error(format!(
                "Failed to clone node {}",
                String::from_utf16_lossy(&id.0)
            )));
        };
        if let Some(copy) = g.node(&cloned).cloned()
            && scene_graph::scene::slots::slot_property_id(&copy).is_some()
        {
            let references = match value::node_field(&copy, "componentPropertyReferences") {
                V::Arr(items) => items
                    .into_iter()
                    .filter(|r| !r.get("field").same(&s("SLOT_CONTENT")))
                    .collect(),
                _ => Vec::new(),
            };
            let patch = value::to_patch(&obj(vec![(
                "componentPropertyReferences",
                V::Arr(references),
            )]))?;
            g.update_node(&cloned, patch)?;
        }
        self.stage_wrap(cloned)
    }
}

/// `value[INTERNAL_ID]` on `undefined` or `null`.
pub(super) fn read_internal_id(value: &V) -> String {
    type_error(format!(
        "Cannot read properties of {} (reading 'Symbol(id)')",
        value.js_string()
    ))
}

/// One graph edit of a staged API call, each made after the edits before it were recorded.
#[derive(Debug)]
enum Step {
    /// `wrapNodes`' second `inStackOrder`: its read lays out the new group first.
    Order {
        members: Vec<SceneNode>,
        group: JsString,
        parent: JsString,
        index: Option<f64>,
    },
    Reparent(JsString, JsString),
    Insert(JsString, JsString, f64),
    Delete(JsString),
    Wrap(JsString),
}

/// The rest of a staged call: its steps, the proxies made so far, and whether it returns a list.
#[derive(Debug)]
pub struct Staged {
    steps: VecDeque<Step>,
    out: Vec<V>,
    list: bool,
}

impl Editor {
    /// `figma.group(nodes, parent, index)` (index.ts) with `wrapNodes` (container-wrap.ts).
    pub(super) fn figma_group(&mut self, g: &mut Graph, args: &[V]) -> R<V> {
        let parent_arg = args.get(1).unwrap_or(&V::Undef);
        let parent = match parent_arg {
            V::Node(parent) => Some(parent),
            V::Undef | V::Null => return Err(read_internal_id(parent_arg)),
            _ => None,
        };
        let nodes_arg = args.first().unwrap_or(&V::Undef);
        let nodes = match nodes_arg {
            V::Arr(nodes) => nodes,
            V::Undef | V::Null => {
                return Err(type_error(format!(
                    "Cannot read properties of {} (reading 'map')",
                    nodes_arg.js_string()
                )));
            }
            // `nodes.map`: any value but a list has no `map`.
            _ => return Err(type_error("nodes.map is not a function")),
        };
        let index = match args.get(2) {
            None | Some(V::Undef) => None,
            Some(V::Num(n)) => Some(*n),
            Some(_) => None,
        };
        self.flush_pending_layout(g)?;
        let mut members = Vec::new();
        for node in nodes {
            let id = match node {
                V::Node(id) => id,
                V::Undef | V::Null => return Err(read_internal_id(node)),
                V::Obj(_) | V::Arr(_) | V::Str(_) | V::Num(_) | V::Bool(_) => {
                    return Err(error("Node undefined not found"));
                }
                _ => return Err(error("Node undefined not found")),
            };
            let raw = g
                .node(id)
                .cloned()
                .ok_or_else(|| error(format!("Node {} not found", super::node::id_text(id))))?;
            members.push(raw);
        }
        let Some(parent) = parent else {
            return Err(error("Parent \"undefined\" does not exist"));
        };
        let ids: Vec<JsString> = members.iter().map(crate::node_id).collect();
        g.assert_group_placement(parent, &ids, "group")?;
        let stacked = crate::structure::in_stack_order(g, &members, parent);
        let bounds = g.group_bounds(&stacked.iter().collect::<Vec<_>>(), parent, (0.0, 0.0));
        let patch = value::to_patch(&obj(vec![
            ("name", s("Group")),
            ("x", V::Num(bounds.x)),
            ("y", V::Num(bounds.y)),
            ("width", V::Num(bounds.width)),
            ("height", V::Num(bounds.height)),
            ("fills", V::Arr(Vec::new())),
        ]))?;
        let group = g.create_node("GROUP", parent, &patch)?;
        self.stage(
            vec![Step::Order {
                members,
                group,
                parent: parent.clone(),
                index,
            }],
            false,
        )
    }

    /// `figma.union|subtract|intersect|exclude(nodes, parent, index)` (index.ts
    /// `_booleanOperation`) with `createBooleanOperation` (boolean.ts), painted as a script paints.
    pub(super) fn figma_boolean_operation(
        &mut self,
        g: &mut Graph,
        operation: &str,
        args: &[V],
    ) -> R<V> {
        // `nodes.length < 2` runs before the parent is read, then `nodes.map`.
        let first = args.first().cloned().unwrap_or(V::Undef);
        match &first {
            V::Undef | V::Null => {
                return Err(type_error(format!(
                    "Cannot read properties of {} (reading 'length')",
                    first.js_string()
                )));
            }
            V::Arr(nodes) if nodes.len() < 2 => {
                return Err(error("Need at least 2 nodes for boolean operation"));
            }
            V::Str(units) if units.len() < 2 => {
                return Err(error("Need at least 2 nodes for boolean operation"));
            }
            V::Bytes(bytes) if bytes.len() < 2 => {
                return Err(error("Need at least 2 nodes for boolean operation"));
            }
            V::Obj(_) if matches!(first.get("length"), V::Num(n) if n < 2.0) => {
                return Err(error("Need at least 2 nodes for boolean operation"));
            }
            _ => {}
        }
        let parent = match args.get(1) {
            Some(V::Node(parent)) => Some(parent.clone()),
            Some(V::Undef) | Some(V::Null) => {
                return Err(read_internal_id(args.get(1).unwrap_or(&V::Undef)));
            }
            Some(_) => None,
            None => None,
        };
        let V::Arr(nodes) = &first else {
            return Err(type_error("nodes.map is not a function"));
        };
        let nodes = nodes.clone();
        let index = match args.get(2) {
            None | Some(V::Undef) => None,
            Some(V::Num(n)) => Some(*n),
            Some(_) => None,
        };
        self.flush_pending_layout(g)?;
        let mut members = Vec::new();
        for node in &nodes {
            let V::Node(id) = node else {
                return Err(error("Node undefined not found"));
            };
            let raw = g
                .node(id)
                .cloned()
                .ok_or_else(|| error(format!("Node {} not found", super::node::id_text(id))))?;
            members.push(raw);
        }
        let Some(parent) = parent else {
            return Err(error("Parent \"undefined\" does not exist"));
        };
        let ids: Vec<JsString> = members.iter().map(crate::node_id).collect();
        g.assert_group_placement(&parent, &ids, &operation.to_lowercase())?;
        let fills = js_json::parse(
            &crate::e5::shapes::shape_fill()
                .encode_utf16()
                .collect::<Vec<_>>(),
        )
        .map_or(V::Arr(Vec::new()), |json| value::decode(&json, false));
        let label = match operation {
            "UNION" => "Union",
            "SUBTRACT" => "Subtract",
            "INTERSECT" => "Intersect",
            _ => "Exclude",
        };
        let props = vec![
            ("name", s(label)),
            ("booleanOperation", s(operation)),
            ("fills", V::Arr(vec![fills])),
            ("strokes", V::Arr(Vec::new())),
        ];
        let container =
            self.fresh_wrap_nodes(g, "BOOLEAN_OPERATION", &members, &parent, index, props)?;
        // Figma sizes a boolean to its result, and the groups around it follow.
        let mut fits = 0.0;
        g.fit_enclosing_groups(std::slice::from_ref(&container), &mut fits)?;
        self.wrap_node(g, &container)
    }

    /// `figma.flatten(nodes, parent, index)` (index.ts) with `flattenSceneNodes`'s headless path
    /// (`flatten.ts:9`): without a renderer there are no outlines to merge, so the first layer's
    /// box stands in. The sources are removed after the vector is in place.
    pub(super) fn figma_flatten(&mut self, g: &mut Graph, args: &[V]) -> R<V> {
        // `nodes.length === 0` runs before the parent is read; then `for (const node of nodes)`.
        let first = args.first().cloned().unwrap_or(V::Undef);
        let nodes = match &first {
            V::Undef | V::Null => {
                return Err(type_error(format!(
                    "Cannot read properties of {} (reading 'length')",
                    first.js_string()
                )));
            }
            V::Arr(nodes) if nodes.is_empty() => {
                return Err(error("Need at least 1 node to flatten"));
            }
            V::Arr(nodes) => nodes,
            V::Str(units) => {
                if units.is_empty() {
                    return Err(error("Need at least 1 node to flatten"));
                }
                // Its characters are no layer: `getNode(undefined)` finds nothing.
                return Err(error("Node not found"));
            }
            V::Bytes(bytes) => {
                if bytes.is_empty() {
                    return Err(error("Need at least 1 node to flatten"));
                }
                return Err(error("Node not found"));
            }
            V::Obj(_) => {
                if matches!(first.get("length"), V::Num(n) if n == 0.0) {
                    return Err(error("Need at least 1 node to flatten"));
                }
                // `for (const node of nodes)` names no iterator symbol, unlike `new Set(value)`.
                return Err(type_error("nodes is not iterable"));
            }
            _ => {
                return Err(type_error("nodes is not iterable"));
            }
        };
        let parent = match args.get(1) {
            Some(V::Node(parent)) => parent.clone(),
            None | Some(V::Undef) | Some(V::Null) => self.api()?.current_page.clone(),
            Some(_) => return Err(error("Parent \"undefined\" does not exist")),
        };
        let index = match args.get(2) {
            None | Some(V::Undef) => None,
            Some(V::Num(n)) => Some(*n),
            Some(_) => None,
        };
        self.flush_pending_layout(g)?;
        let mut members = Vec::new();
        for node in nodes {
            let V::Node(id) = node else {
                return Err(error("Node not found"));
            };
            let raw = g.node(id).cloned().ok_or_else(|| error("Node not found"))?;
            members.push(raw);
        }
        let ids: Vec<JsString> = members.iter().map(crate::node_id).collect();
        g.assert_group_placement(&parent, &ids, "flatten")?;
        let first = &members[0];
        let number = |field: &scene_graph::types::Field<f64>| field.value().copied().unwrap_or(0.0);
        let patch = value::to_patch(&obj(vec![
            ("name", s("Flatten")),
            ("x", V::Num(number(&first.x))),
            ("y", V::Num(number(&first.y))),
            ("width", V::Num(number(&first.width))),
            ("height", V::Num(number(&first.height))),
            ("fills", value::node_field(first, "fills")),
        ]))?;
        let vector = g.create_node("VECTOR", &parent, &patch)?;
        let mut steps: Vec<Step> = Vec::new();
        if let Some(index) = index {
            steps.push(Step::Insert(vector.clone(), parent.clone(), index));
        }
        steps.extend(ids.into_iter().map(Step::Delete));
        steps.push(Step::Wrap(vector));
        self.stage(steps, false)
    }

    /// `figma.ungroup(node)` (index.ts) with `ungroupNode` (ungroup.ts).
    pub(super) fn figma_ungroup(&mut self, g: &mut Graph, args: &[V]) -> R<V> {
        let arg = args.first().unwrap_or(&V::Undef);
        let id = match arg {
            V::Node(id) => id,
            V::Undef | V::Null => return Err(read_internal_id(arg)),
            // `getNode(undefined)` finds nothing for any value but a proxy, after the read laid
            // out pending edits.
            _ => {
                self.flush_pending_layout(g)?;
                return Ok(V::Arr(Vec::new()));
            }
        };
        self.flush_pending_layout(g)?;
        let parent = g.node(id).and_then(truthy_parent).cloned();
        let Some(parent) = parent.filter(|p| g.node(p).is_some()) else {
            return Ok(V::Arr(Vec::new()));
        };
        g.assert_child_placement(&parent, "ungroup")?;
        let (Some(node), Some(owner)) = (g.node(id), g.node(&parent)) else {
            return Ok(V::Arr(Vec::new()));
        };
        let at = crate::index_of(crate::child_ids(owner), id);
        let children = crate::child_ids(node).to_vec();
        let mut steps = Vec::new();
        for (i, child) in children.iter().enumerate() {
            steps.push(Step::Reparent(child.clone(), parent.clone()));
            steps.push(Step::Insert(child.clone(), parent.clone(), at + i as f64));
        }
        steps.push(Step::Delete(id.clone()));
        steps.extend(children.into_iter().map(Step::Wrap));
        self.stage(steps, true)
    }

    /// `wrapNode(id)` of a layer this call made: its fresh read lays out the edits so far.
    pub(super) fn stage_wrap(&mut self, id: JsString) -> R<V> {
        self.stage(vec![Step::Wrap(id)], false)
    }

    fn stage(&mut self, steps: Vec<Step>, list: bool) -> R<V> {
        self.api()?.staged = Some(Staged {
            steps: steps.into(),
            out: Vec::new(),
            list,
        });
        Ok(V::Undef)
    }

    /// Runs the next step of a staged call; the call's result once no step is left.
    pub(super) fn continue_staged(&mut self, g: &mut Graph, mut staged: Staged) -> R<V> {
        match staged.steps.pop_front() {
            Some(Step::Order {
                members,
                group,
                parent,
                index,
            }) => {
                self.flush_pending_layout(g)?;
                let mut next: Vec<Step> = crate::structure::in_stack_order(g, &members, &parent)
                    .iter()
                    .map(|n| Step::Reparent(crate::node_id(n), group.clone()))
                    .collect();
                if let Some(index) = index {
                    next.push(Step::Insert(group.clone(), parent, index));
                }
                next.push(Step::Wrap(group));
                for step in next.into_iter().rev() {
                    staged.steps.push_front(step);
                }
            }
            // `reparentNode` and `insertChildAt` start with `isDescendant`, a fresh read.
            Some(Step::Reparent(id, parent)) => {
                let reads = g
                    .node(&id)
                    .is_some_and(|n| id != *g.root_id() && crate::kind(n) != "CANVAS");
                if reads {
                    self.flush_pending_layout(g)?;
                }
                g.reparent_node(&id, &parent)?;
            }
            Some(Step::Insert(id, parent, at)) => {
                if g.node(&id).is_some() && g.node(&parent).is_some() {
                    self.flush_pending_layout(g)?;
                }
                g.insert_child_at(&id, &parent, at)?;
            }
            Some(Step::Delete(id)) => g.delete_node(&id)?,
            Some(Step::Wrap(id)) => {
                let proxy = self.wrap_node(g, &id)?;
                staged.out.push(proxy);
            }
            None => {
                return Ok(if staged.list {
                    V::Arr(staged.out)
                } else {
                    staged.out.pop().unwrap_or(V::Undef)
                });
            }
        }
        self.api()?.staged = Some(staged);
        Ok(V::Undef)
    }
}
