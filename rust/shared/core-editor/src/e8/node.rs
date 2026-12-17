//! A layer proxy's members (`figma-api/proxy.ts`, `accessors/basic.ts`, `accessors/visual.ts`,
//! `accessor-utils.ts`, `plugin-data.ts`, `transform.ts`, `finite.ts`).

use scene_graph::matrix::{IDENTITY, Mat3, invert, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{local_transform_from_world, node_local_matrix};
use scene_graph::scene::slots::SlotScope;
use scene_graph::types::{JsString, SceneNode};

use super::value::{self, V, obj, s, units};
use super::{error, type_error, unported};
use crate::{Editor, R, assert_node_editable, kind, truthy_parent};

/// `GEOMETRY_FIELDS` (accessor-utils.ts).
const GEOMETRY_FIELDS: [&str; 8] = [
    "visible", "x", "y", "width", "height", "rotation", "flipX", "flipY",
];

/// Getter-only members of a layer proxy.
const READ_ONLY: [&str; 9] = [
    "id",
    "type",
    "removed",
    "width",
    "height",
    "parent",
    "children",
    "mainComponent",
    "absoluteTransform",
];

const PAIRDRAW: &str = "pairdraw";

pub(super) fn id_text(id: &JsString) -> String {
    id.spelled()
}

/// `containerTransform(node, scene)` (transform.ts).
pub(super) fn container_transform(g: &Graph, node: &SceneNode) -> Mat3 {
    multiply(
        &g.parent_to_container_matrix(node),
        &node_local_matrix(node),
    )
}

/// `setContainerTransform(scene, node, matrix)` (transform.ts).
fn set_container_transform(g: &mut Graph, id: &JsString, matrix: &Mat3) -> R<()> {
    let Some(node) = g.node(id) else {
        return Ok(());
    };
    let to_parent = invert(&g.parent_to_container_matrix(node)).unwrap_or(IDENTITY);
    let Some(local) = local_transform_from_world(node, &multiply(&to_parent, matrix), &IDENTITY)
    else {
        return Ok(());
    };
    let changes = obj(vec![
        ("rotation", V::Num(local.rotation)),
        ("flipX", V::Bool(local.flip_x)),
        ("flipY", V::Bool(local.flip_y)),
        ("x", V::Num(local.x)),
        ("y", V::Num(local.y)),
    ]);
    g.update_node(id, value::to_patch(&changes)?)
}

/// `fitGroupsAround(graph, parentId, options)` (accessor-utils.ts).
pub(super) fn fit_groups_around(g: &mut Graph, parent: Option<&JsString>) -> R<()> {
    let Some(parent) = parent else { return Ok(()) };
    let fitted = g
        .node(parent)
        .is_some_and(|n| matches!(kind(n), "GROUP" | "BOOLEAN_OPERATION"));
    if fitted {
        let mut fits = 0.0;
        g.fit_enclosing_groups(std::slice::from_ref(parent), &mut fits)?;
    }
    Ok(())
}

/// `followsFrameSize(node)` (pending-layout.ts).
fn follows_frame_size(node: &SceneNode) -> bool {
    let read = |name| value::node_field(node, name);
    !read("horizontalConstraint").same(&s("MIN")) || !read("verticalConstraint").same(&s("MIN"))
}

/// `layoutChain(graph, id)` (pending-layout.ts).
fn layout_chain(g: &Graph, id: &JsString) -> Vec<JsString> {
    let mut chain = Vec::new();
    let mut current = g.node(id);
    while let Some(node) = current {
        if kind(node) == "CANVAS" {
            break;
        }
        chain.push(crate::node_id(node));
        current = truthy_parent(node).and_then(|p| g.node(p));
    }
    chain
}

/// `finiteNumber(value, property, method)` (finite.ts).
pub(super) fn finite_number(g: &Graph, value: &V, property: &str, method: &str) -> R<f64> {
    match value {
        V::Num(n) if n.is_finite() => Ok(*n),
        other => Err(error(format!(
            "in {method}: Property \"{property}\" failed validation: Expected number, received {}",
            js_string(g, other)?
        ))),
    }
}

/// `String(value)`; a proxy prints through its `toString`, which throws once its layer is gone.
pub(super) fn js_string(g: &Graph, value: &V) -> R<String> {
    match value {
        V::Node(id) => proxy_string(g, id),
        V::Arr(items) => {
            let mut parts = Vec::new();
            for item in items {
                parts.push(match item {
                    V::Undef | V::Null => String::new(),
                    other => js_string(g, other)?,
                });
            }
            Ok(parts.join(","))
        }
        other => Ok(other.js_string()),
    }
}

/// `proxy.toString()`, in UTF-16 units.
fn proxy_units(g: &Graph, id: &JsString) -> R<Vec<u16>> {
    let node = g
        .node(id)
        .ok_or_else(|| error(format!("Node {} has been removed", id_text(id))))?;
    let mut out = units(&format!("[{} \"", kind(node)));
    out.extend(
        value::node_field(node, "name")
            .as_str()
            .unwrap_or_default()
            .0,
    );
    out.extend(units("\" "));
    out.extend(&id.0);
    out.push(u16::from(b']'));
    Ok(out)
}

/// `String(proxy)` inside a message.
fn proxy_string(g: &Graph, id: &JsString) -> R<String> {
    proxy_units(g, id).map(|u| JsString(u).spelled())
}

/// A plugin data entry's three strings.
fn entries(node: &SceneNode) -> Vec<(Vec<u16>, Vec<u16>, Vec<u16>)> {
    let V::Arr(list) = value::node_field(node, "pluginData") else {
        return Vec::new();
    };
    list.iter()
        .map(|entry| {
            let text = |k| match entry.get(k) {
                V::Str(u) => u,
                _ => Vec::new(),
            };
            (text("pluginId"), text("key"), text("value"))
        })
        .collect()
}

fn entry_value(entry: &(Vec<u16>, Vec<u16>, Vec<u16>)) -> V {
    obj(vec![
        ("pluginId", V::Str(entry.0.clone())),
        ("key", V::Str(entry.1.clone())),
        ("value", V::Str(entry.2.clone())),
    ])
}

/// `encodedSharedKey(entry, namespace)` (plugin-data.ts).
fn encoded_shared_key(
    entry: &(Vec<u16>, Vec<u16>, Vec<u16>),
    namespace: &[u16],
) -> Option<Vec<u16>> {
    let mut prefix = namespace.to_vec();
    prefix.push(u16::from(b'/'));
    if entry.0 != namespace || !entry.1.starts_with(&prefix) {
        return None;
    }
    Some(entry.1[prefix.len()..].to_vec())
}

fn is_pairdraw(entry: &(Vec<u16>, Vec<u16>, Vec<u16>)) -> bool {
    entry.0 == units(PAIRDRAW)
}

fn matches_shared(entry: &(Vec<u16>, Vec<u16>, Vec<u16>), namespace: &[u16], key: &[u16]) -> bool {
    if let Some(encoded) = encoded_shared_key(entry, namespace) {
        return encoded == key;
    }
    if is_pairdraw(entry) {
        return false;
    }
    entry.0 == namespace && entry.1 == key
}

fn arg_units(args: &[V], index: usize) -> Vec<u16> {
    match args.get(index) {
        Some(V::Str(u)) => u.clone(),
        _ => Vec::new(),
    }
}

impl Editor {
    /// `raw(target, internals)`: the layer, after syncing its instance; it must exist.
    pub(super) fn raw(&mut self, g: &mut Graph, id: &JsString) -> R<SceneNode> {
        self.flush_pending_sync(g, Some(id))?;
        g.node(id)
            .cloned()
            .ok_or_else(|| error(format!("Node {} has been removed", id_text(id))))
    }

    /// `flushPendingLayoutBefore(scene, node, { placesChildren })` (pending-layout.ts).
    pub(super) fn flush_pending_layout_before(
        &mut self,
        g: &mut Graph,
        node: &SceneNode,
        places_children: bool,
    ) -> R<()> {
        let api = self.api()?;
        if api.layout.changed_node_ids.is_empty() {
            return Ok(());
        }
        let depends = follows_frame_size(node)
            || (places_children
                && g.get_children(&crate::node_id(node))
                    .iter()
                    .filter_map(|c| g.node(c))
                    .any(follows_frame_size));
        if !depends {
            return Ok(());
        }
        let above = layout_chain(g, &crate::node_id(node));
        let impact = &self.api()?.layout;
        let reaches = impact
            .changed_node_ids
            .iter()
            .chain(&impact.current_parent_ids)
            .chain(&impact.previous_parent_ids)
            .any(|id| layout_chain(g, id).iter().any(|c| above.contains(c)));
        if reaches {
            self.flush_pending_layout(g)?;
        }
        Ok(())
    }

    /// `prepareFollowedFieldEdit(scene, node, setter, property)` (accessor-utils.ts).
    pub(super) fn prepare_followed_field_edit(
        g: &mut Graph,
        node: &SceneNode,
        setter: &str,
        property: &str,
    ) -> R<()> {
        let Some(parent) = truthy_parent(node).cloned() else {
            return Ok(());
        };
        match g.slot_scope(&parent) {
            SlotScope::Free => Ok(()),
            SlotScope::Locked { .. } => Err(error(format!(
                "in set_{setter}: This property cannot be overridden in an instance: {property}"
            ))),
            SlotScope::Slot {
                frame,
                instance,
                property_id,
            } => g.claim_slot_content(&frame, &instance, &property_id),
        }
    }

    /// `setTransform(target, internals, change)` (basic.ts).
    pub(super) fn set_transform(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        change: impl FnOnce(Mat3) -> Mat3,
    ) -> R<()> {
        assert_node_editable(g, id)?;
        let node = self.raw(g, id)?;
        self.flush_pending_layout_before(g, &node, false)?;
        let Some(live) = g.node(id) else {
            return Ok(());
        };
        let matrix = change(container_transform(g, live));
        set_container_transform(g, id, &matrix)?;
        let parent = g.node(id).and_then(truthy_parent).cloned();
        fit_groups_around(g, parent.as_ref())
    }

    /// `setTransform` with a translation Figma reads as `undefined`: `updateNode` drops the
    /// missing cells, so only the rotation and flips of the matrix are written.
    pub(super) fn set_orientation(&mut self, g: &mut Graph, id: &JsString, matrix: Mat3) -> R<()> {
        assert_node_editable(g, id)?;
        let node = self.raw(g, id)?;
        self.flush_pending_layout_before(g, &node, false)?;
        let Some(live) = g.node(id) else {
            return Ok(());
        };
        let to_parent = invert(&g.parent_to_container_matrix(live)).unwrap_or(IDENTITY);
        let Some(local) =
            local_transform_from_world(live, &multiply(&to_parent, &matrix), &IDENTITY)
        else {
            return Ok(());
        };
        let changes = obj(vec![
            ("rotation", V::Num(local.rotation)),
            ("flipX", V::Bool(local.flip_x)),
            ("flipY", V::Bool(local.flip_y)),
        ]);
        g.update_node(id, value::to_patch(&changes)?)?;
        let parent = g.node(id).and_then(truthy_parent).cloned();
        fit_groups_around(g, parent.as_ref())
    }

    /// `editNode(graph, id, changes, fitOptions)` (accessor-utils.ts).
    pub(super) fn edit_node(
        &self,
        g: &mut Graph,
        id: &JsString,
        changes: Vec<(Vec<u16>, V)>,
    ) -> R<()> {
        assert_node_editable(g, id)?;
        let applied: Vec<(Vec<u16>, V)> = changes
            .into_iter()
            .filter(|(_, v)| !matches!(v, V::Undef))
            .collect();
        if applied.is_empty() {
            return Ok(());
        }
        let before = g.node(id).cloned();
        let edit = match &before {
            Some(before) => {
                // Auto-sizing text measures its new content, as the editor's updates do.
                let mut applied = applied;
                let sized = crate::e6::text_auto_resize_changes(
                    before,
                    &value::to_patch(&V::Obj(applied.clone()))?,
                    Some(&self.e10.font_manager),
                );
                value::assign(&mut applied, &value::from_patch(&sized));
                let patch = value::to_patch(&V::Obj(applied))?;
                scene_graph::scene::shared_styles::style_detachment_changes(before, &patch)
            }
            None => value::to_patch(&V::Obj(applied))?,
        };
        let edit_value = value::from_patch(&edit);
        let V::Obj(edit_fields) = &edit_value else {
            return Ok(());
        };
        let before_object = before.as_ref().map(value::node_object);
        let changed: Vec<JsString> = edit_fields
            .iter()
            .filter(|(k, v)| match &before_object {
                None => true,
                Some(b) => !v.same(&b.get(&String::from_utf16_lossy(k))),
            })
            .map(|(k, _)| JsString(k.clone()))
            .collect();
        let geometry = edit_fields
            .iter()
            .any(|(k, _)| GEOMETRY_FIELDS.iter().any(|f| units(f) == *k));
        g.update_node(id, edit)?;
        g.record_instance_override(id, &changed)?;
        if geometry {
            let parent = g.node(id).and_then(truthy_parent).cloned();
            fit_groups_around(g, parent.as_ref())?;
        }
        Ok(())
    }

    /// `FigmaNodeProxy._update(changes)` (proxy.ts).
    pub(super) fn proxy_update(g: &mut Graph, id: &JsString, changes: V) -> R<()> {
        assert_node_editable(g, id)?;
        let keys: Vec<JsString> = match &changes {
            V::Obj(fields) => fields.iter().map(|(k, _)| JsString(k.clone())).collect(),
            _ => Vec::new(),
        };
        g.update_node(id, value::to_patch(&changes)?)?;
        g.record_instance_override(id, &keys)?;
        Ok(())
    }

    pub(super) fn node_get(&mut self, g: &mut Graph, id: &JsString, prop: &str) -> R<V> {
        self.wrap_node(g, id)?;
        match prop {
            "id" => Ok(V::Str(id.0.clone())),
            "removed" => Ok(V::Bool(g.node(id).is_none())),
            "type" => {
                let node = self.raw(g, id)?;
                if scene_graph::scene::slots::slot_property_id(&node).is_some() {
                    return Ok(s("SLOT"));
                }
                Ok(s(kind(&node)))
            }
            "name" | "opacity" | "visible" | "locked" | "expanded" | "isMask" | "maskType" => {
                let node = self.raw(g, id)?;
                Ok(value::node_field(&node, prop))
            }
            "x" | "y" => {
                self.flush_pending_layout(g)?;
                let node = self.raw(g, id)?;
                let m = container_transform(g, &node);
                Ok(V::Num(if prop == "x" { m[2] } else { m[5] }))
            }
            "width" | "height" => {
                self.flush_pending_layout(g)?;
                let node = self.raw(g, id)?;
                Ok(value::node_field(&node, prop))
            }
            "parent" => {
                let node = self.raw(g, id)?;
                match truthy_parent(&node).cloned() {
                    None => Ok(V::Null),
                    Some(parent) => self.wrap_node(g, &parent),
                }
            }
            "children" => {
                self.flush_pending_sync(g, Some(id))?;
                let generated = g.node(id).is_some_and(is_generated_frame);
                let ids = if generated {
                    Vec::new()
                } else {
                    g.get_children(id)
                };
                let mut out = Vec::new();
                for child in ids {
                    out.push(self.wrap_node(g, &child)?);
                }
                Ok(V::Arr(out))
            }
            "selection" => {
                let api = self.api()?;
                if !api.page_proxies.contains(id) {
                    return Ok(api
                        .plain
                        .get(&(id.clone(), "selection".to_owned()))
                        .cloned()
                        .unwrap_or(V::Undef));
                }
                Ok(V::Arr(api.selection.clone()))
            }
            "resolvedVariableModes" => self.resolved_variable_modes(g, id),
            "overrides" => self.instance_overrides(g, id),
            _ if super::connector::handles(prop) => self.connector_get(g, id, prop),
            _ => self.visual_get(g, id, prop),
        }
    }

    pub(super) fn node_set(&mut self, g: &mut Graph, id: &JsString, prop: &str, value: V) -> R<()> {
        self.wrap_node(g, id)?;
        if READ_ONLY.contains(&prop) {
            return Err(type_error(format!(
                "Cannot set property {prop} of [object Object] which has only a getter"
            )));
        }
        match prop {
            "name" => {
                let node = self.raw(g, id)?;
                let mut changes = vec![(units("name"), value)];
                if crate::text::named_by_text(&node) {
                    changes.push((units("autoRename"), V::Bool(false)));
                }
                self.edit_node(g, id, changes)?;
                let node = self.raw(g, id)?;
                let in_set = kind(&node) == "COMPONENT"
                    && truthy_parent(&node)
                        .and_then(|p| g.node(p))
                        .is_some_and(|p| kind(p) == "COMPONENT_SET");
                if in_set {
                    super::variants::sync_variant_name(g, &node)?;
                }
                Ok(())
            }
            "visible" | "locked" => self.edit_node(g, id, vec![(units(prop), value)]),
            "opacity" => {
                let opacity = finite_number(g, &value, "opacity", "set_opacity")?;
                self.edit_node(g, id, vec![(units("opacity"), V::Num(opacity))])
            }
            "expanded" => Self::proxy_update(g, id, obj(vec![("expanded", value)])),
            "x" | "y" => {
                let n = finite_number(g, &value, prop, &format!("set_{prop}"))?;
                let node = self.raw(g, id)?;
                Self::prepare_followed_field_edit(g, &node, prop, "relative-transform")?;
                let is_x = prop == "x";
                self.set_transform(g, id, |m| {
                    if is_x {
                        [m[0], m[1], n, m[3], m[4], m[5], 0.0, 0.0, 1.0]
                    } else {
                        [m[0], m[1], m[2], m[3], m[4], n, 0.0, 0.0, 1.0]
                    }
                })
            }
            "selection" => {
                let api = self.api()?;
                if !api.page_proxies.contains(id) {
                    api.plain
                        .insert((id.clone(), "selection".to_owned()), value);
                    return Ok(());
                }
                let items = match &value {
                    V::Arr(items) => items.clone(),
                    V::Undef | V::Null => {
                        return Err(type_error(format!(
                            "Cannot read properties of {} (reading 'map')",
                            value.js_string()
                        )));
                    }
                    // Any other value has no `map`.
                    _ => return Err(type_error("nodes.map is not a function")),
                };
                let next = items
                    .iter()
                    .map(|item| match item {
                        V::Node(n) => Ok(V::Str(n.0.clone())),
                        V::Undef | V::Null => Err(super::methods::read_internal_id(item)),
                        // `node[INTERNAL_ID]` is `undefined` for every value but a proxy.
                        _ => Ok(V::Undef),
                    })
                    .collect::<R<Vec<V>>>()?;
                let ids = |list: &[V]| -> Vec<V> {
                    list.iter()
                        .map(|item| match item {
                            V::Node(n) => V::Str(n.0.clone()),
                            _ => V::Undef,
                        })
                        .collect()
                };
                let api = self.api()?;
                let current = ids(&api.selection);
                let changed = next.len() != current.len()
                    || next.iter().zip(&current).any(|(a, b)| !a.same(b));
                api.selection = items;
                if changed {
                    let page = api.current_page.clone();
                    api.log
                        .push(V::Arr(vec![s("selection"), V::Arr(next), V::Str(page.0)]));
                }
                Ok(())
            }
            _ if super::connector::handles(prop) => self.connector_set(g, id, prop, value),
            _ => self.visual_set(g, id, prop, value),
        }
    }

    pub(super) fn node_call(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        method: &str,
        args: &[V],
    ) -> R<V> {
        match method {
            "toString" => {
                self.raw(g, id)?;
                Ok(V::Str(proxy_units(g, id)?))
            }
            "getPluginData" => {
                let node = self.raw(g, id)?;
                let key = arg_units(args, 0);
                let found = entries(&node)
                    .into_iter()
                    .find(|e| is_pairdraw(e) && e.1 == key);
                Ok(V::Str(found.map(|e| e.2).unwrap_or_default()))
            }
            "getPluginDataKeys" => {
                let node = self.raw(g, id)?;
                let pairdraw = units(PAIRDRAW);
                Ok(V::Arr(
                    entries(&node)
                        .into_iter()
                        .filter(|e| is_pairdraw(e) && encoded_shared_key(e, &e.0).is_none())
                        .map(|e| {
                            let _ = &pairdraw;
                            V::Str(e.1)
                        })
                        .collect(),
                ))
            }
            "getSharedPluginData" => {
                let node = self.raw(g, id)?;
                let (namespace, key) = (arg_units(args, 0), arg_units(args, 1));
                let found = entries(&node)
                    .into_iter()
                    .find(|e| matches_shared(e, &namespace, &key));
                Ok(V::Str(found.map(|e| e.2).unwrap_or_default()))
            }
            "getSharedPluginDataKeys" => {
                let node = self.raw(g, id)?;
                let namespace = arg_units(args, 0);
                Ok(V::Arr(
                    entries(&node)
                        .into_iter()
                        .filter_map(|e| {
                            if let Some(k) = encoded_shared_key(&e, &namespace) {
                                return Some(V::Str(k));
                            }
                            if is_pairdraw(&e) {
                                return None;
                            }
                            (e.0 == namespace).then_some(V::Str(e.1))
                        })
                        .collect(),
                ))
            }
            "setPluginData" | "setSharedPluginData" => {
                assert_node_editable(g, id)?;
                let node = self.raw(g, id)?;
                let shared = method == "setSharedPluginData";
                let (namespace, key, text) = if shared {
                    (arg_units(args, 0), arg_units(args, 1), arg_units(args, 2))
                } else {
                    (units(PAIRDRAW), arg_units(args, 0), arg_units(args, 1))
                };
                let mut kept: Vec<V> = entries(&node)
                    .iter()
                    .filter(|e| {
                        if shared {
                            !matches_shared(e, &namespace, &key)
                        } else {
                            !(is_pairdraw(e) && e.1 == key)
                        }
                    })
                    .map(entry_value)
                    .collect();
                if !text.is_empty() {
                    let stored_key = if shared {
                        let mut k = namespace.clone();
                        k.push(u16::from(b'/'));
                        k.extend_from_slice(&key);
                        k
                    } else {
                        key
                    };
                    kept.push(entry_value(&(namespace, stored_key, text)));
                }
                g.update_node(
                    id,
                    value::to_patch(&obj(vec![("pluginData", V::Arr(kept))]))?,
                )?;
                Ok(V::Undef)
            }
            "appendChild" | "insertChild" => {
                let child = match args.get(if method == "appendChild" { 0 } else { 1 }) {
                    Some(V::Node(c)) => c.clone(),
                    _ => return Err(unported(method)),
                };
                assert_node_editable(g, id)?;
                assert_node_editable(g, &child)?;
                if g.creates_component_cycle(&child, id) {
                    return Err(error(format!(
                        "in {method}: Cannot move node. Reparenting would create a component cycle"
                    )));
                }
                g.assert_node_movable(&child, method)?;
                g.assert_child_placement(id, method)?;
                self.reparent_and_fit(g, id, &child)?;
                if method == "insertChild" {
                    let index = match args.first() {
                        Some(V::Num(n)) => *n,
                        _ => return Err(unported(method)),
                    };
                    g.insert_child_at(&child, id, index)?;
                }
                Ok(V::Undef)
            }
            "remove" => {
                assert_node_editable(g, id)?;
                if let Some(parent) = g.node(id).and_then(truthy_parent).cloned() {
                    match g.slot_scope(&parent) {
                        SlotScope::Free => {}
                        SlotScope::Locked { .. } => {
                            return Err(error("in remove: Removing this node is not allowed"));
                        }
                        SlotScope::Slot {
                            frame,
                            instance,
                            property_id,
                        } => g.claim_slot_content(&frame, &instance, &property_id)?,
                    }
                }
                let parent = truthy_parent(&self.raw(g, id)?).cloned();
                let attached = g.attached_connectors(std::slice::from_ref(id));
                g.delete_node(id)?;
                for connector in &attached {
                    g.delete_node(connector)?;
                }
                fit_groups_around(g, parent.as_ref())?;
                Ok(V::Undef)
            }
            _ => self.more_calls(g, id, method, args),
        }
    }

    /// `_reparentAndFit(childId)` (proxy.ts).
    fn reparent_and_fit(&mut self, g: &mut Graph, parent: &JsString, child: &JsString) -> R<()> {
        let Some(node) = g.node(child) else {
            return Ok(());
        };
        let previous = truthy_parent(node).cloned();
        let transform = container_transform(g, node);
        g.reparent_node(child, parent)?;
        set_container_transform(g, child, &transform)?;
        fit_groups_around(g, previous.as_ref())?;
        fit_groups_around(g, Some(parent))
    }
}

/// `isGeneratedFrame(node)` (scene-graph `generated/index.ts`).
pub(super) fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(kind(node), "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use scene_graph::scene::Graph;
    use scene_graph::types::decode_node_patch;

    use crate::Editor;

    /// An E8 text resize measures with the editor's loaded face, not the glyph-width estimate.
    #[test]
    fn edit_node_measures_with_the_editors_loaded_fonts() {
        let counter = Rc::new(RefCell::new(0_u64));
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            let mut next = counter.borrow_mut();
            *next += 1;
            format!("0:{next}")
        }));
        let mut g = Graph::new(ids).expect("graph");
        let page = g.get_pages(false).into_iter().next().expect("page");
        let props = decode_node_patch(
            r#"{"name":"T","text":"Hello world","fontFamily":"Inter","fontSize":16,"width":100,"height":20,"textAutoResize":"WIDTH_AND_HEIGHT"}"#,
        )
        .expect("props");
        let id = g.create_node("TEXT", &page, &props).expect("text");
        let next = g
            .node(&page)
            .and_then(|node| node.child_ids.value().map(|ids| ids.len() as f64))
            .unwrap_or(0.0);
        g.insert_child_at(&id, &page, next).expect("insert");
        let editor = Editor::new(&g).expect("editor");
        assert!(
            editor
                .e10
                .font_manager
                .borrow_mut()
                .load_bundled("Inter", "Regular")
        );
        let before = g.node(&id).cloned().expect("text");
        let loaded = editor
            .e10
            .font_manager
            .borrow()
            .estimate_text_size(&before, Some(80.0))
            .expect("measured");
        editor
            .edit_node(
                &mut g,
                &id,
                vec![(super::units("maxWidth"), crate::e8::value::V::Num(80.0))],
            )
            .expect("set maxWidth");
        let height = g.node(&id).and_then(|node| node.height.value().copied());
        assert_eq!(height, Some(loaded.1));
    }
}
