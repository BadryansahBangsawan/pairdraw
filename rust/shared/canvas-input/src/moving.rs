//! `packages/vue/src/shared/input/flow-reorder.ts`, `drop-target.ts`, and the move drag decisions
//! of `move/drag.ts` (`lockToAxis`, `staysInAutoLayout`, `absoluteInsertIndex`).

use std::collections::HashSet;

use scene_graph::matrix::{invert, map_point};
use scene_graph::scene::Graph;
use scene_graph::scene::icons::accepts_content;
use scene_graph::scene::slots::SlotScope;
use scene_graph::types::{JsString, SceneNode};

use crate::world::{f64_field, kind_of, layout_mode, layout_positioning, layout_wrap, visible};

fn id_of(node: &SceneNode) -> String {
    node.id
        .value()
        .map(|id| String::from_utf16_lossy(&id.0))
        .unwrap_or_default()
}

fn parent_of(node: &SceneNode) -> Option<String> {
    node.parent_id
        .value()
        .and_then(|p| p.as_ref())
        .map(|id| String::from_utf16_lossy(&id.0))
}

fn width_of(node: &SceneNode) -> f64 {
    f64_field(&node.width)
}
fn height_of(node: &SceneNode) -> f64 {
    f64_field(&node.height)
}

/// `lockToAxis(dx, dy, lock)` (move/drag.ts:104).
pub fn lock_to_axis(dx: f64, dy: f64, lock: bool) -> (f64, f64) {
    if !lock {
        return (dx, dy);
    }
    if dx.abs() >= dy.abs() {
        (dx, 0.0)
    } else {
        (0.0, dy)
    }
}

/// `staysInAutoLayout(parentId, bounds, editor)` (move/drag.ts:33).
pub fn stays_in_auto_layout(graph: &Graph, parent_id: &str, bounds: (f64, f64, f64, f64)) -> bool {
    let Some(parent) = graph.node(&JsString::from(parent_id)) else {
        return false;
    };
    let (left, top, right, bottom) = bounds;
    let past_x = (-right).max(left - width_of(parent));
    let past_y = (-bottom).max(top - height_of(parent));
    let is_row = layout_mode(parent) == "HORIZONTAL";
    let (along, across) = if is_row {
        (past_x, past_y)
    } else {
        (past_y, past_x)
    };
    along <= 15.0 && across <= 5.0
}

/// One flow a move drags along (`FlowDrag`).
#[derive(Debug, Clone)]
pub struct FlowDrag {
    pub parent_id: String,
    pub ids: Vec<String>,
    pub others: Vec<String>,
    pub start: f64,
}

fn in_flow(node: &SceneNode) -> bool {
    visible(node) && layout_positioning(node) != "ABSOLUTE"
}

/// `collectFlowDrags(originals, editor)` (flow-reorder.ts:31): `originals` is `(id, parentId)` in
/// the selection's order.
pub fn collect_flow_drags(
    graph: &Graph,
    originals: &[(String, String)],
) -> Result<Option<Vec<FlowDrag>>, String> {
    let mut by_parent: Vec<(String, Vec<String>)> = Vec::new();
    for (id, parent_id) in originals {
        let Some(node) = graph.node(&JsString::from(id.as_str())) else {
            return Ok(None);
        };
        let Some(parent) = graph.node(&JsString::from(parent_id.as_str())) else {
            return Ok(None);
        };
        if !in_flow(node) {
            return Ok(None);
        }
        let mode = layout_mode(parent);
        if mode != "HORIZONTAL" && mode != "VERTICAL" {
            return Ok(None);
        }
        if layout_wrap(parent) == "WRAP" {
            return Ok(None);
        }
        let existing = by_parent.iter().position(|(pid, _)| pid == parent_id);
        let entry_index = match existing {
            Some(index) => index,
            None => {
                by_parent.push((parent_id.clone(), Vec::new()));
                by_parent.len() - 1
            }
        };
        let entry = &mut by_parent[entry_index];
        if !entry.1.contains(id) {
            entry.1.push(id.clone());
        }
    }
    let mut flows = Vec::new();
    for (parent_id, selected) in by_parent {
        let selected_set: HashSet<&String> = selected.iter().collect();
        let children: Vec<SceneNode> = graph
            .get_children(&JsString::from(parent_id.as_str()))
            .iter()
            .filter_map(|id| graph.node(id).cloned())
            .collect();
        let flow: Vec<&SceneNode> = children.iter().filter(|c| in_flow(c)).collect();
        let others: Vec<String> = flow
            .iter()
            .filter(|child| !selected_set.contains(&id_of(child)))
            .map(|child| id_of(child))
            .collect();
        let first = flow
            .iter()
            .position(|child| selected_set.contains(&id_of(child)))
            .map_or(-1, |p| p as i64);
        let start = if first < 0 {
            (flow.len() as i64 + first).max(0) as usize
        } else {
            (first as usize).min(flow.len())
        };
        let start_count = flow[..start]
            .iter()
            .filter(|child| !selected_set.contains(&id_of(child)))
            .count() as f64;
        let ids: Vec<String> = children
            .iter()
            .filter(|child| selected_set.contains(&id_of(child)))
            .map(id_of)
            .collect();
        flows.push(FlowDrag {
            parent_id,
            ids,
            others,
            start: start_count,
        });
    }
    Ok(Some(flows))
}

fn layout_direction_for(graph: &Graph, node: &SceneNode) -> String {
    let own = node
        .layout_direction
        .value()
        .map(|d| d.as_str())
        .unwrap_or("AUTO");
    if own != "AUTO" {
        return own.to_owned();
    }
    match parent_of(node).and_then(|id| graph.node(&JsString::from(id.as_str()))) {
        Some(parent) => layout_direction_for(graph, parent),
        None => "LTR".to_owned(),
    }
}

fn drag_in_frame(graph: &Graph, parent_id: &str, dx: f64, dy: f64) -> (f64, f64) {
    let Some(parent) = graph.node(&JsString::from(parent_id)) else {
        return (dx, dy);
    };
    let Some(inverse) = invert(&graph.world_matrix_of(parent)) else {
        return (dx, dy);
    };
    let origin = map_point(&inverse, 0.0, 0.0);
    let moved = map_point(&inverse, dx, dy);
    (moved.0 - origin.0, moved.1 - origin.1)
}

/// `flowSlot(flow, dx, dy, editor)` (flow-reorder.ts:67).
pub fn flow_slot(graph: &Graph, flow: &FlowDrag, dx: f64, dy: f64) -> f64 {
    let Some(parent) = graph.node(&JsString::from(flow.parent_id.as_str())) else {
        return flow.start;
    };
    let is_row = layout_mode(parent) == "HORIZONTAL";
    let drag = drag_in_frame(graph, &flow.parent_id, dx, dy);
    let along = if is_row { drag.0 } else { drag.1 };
    let delta = if is_row && layout_direction_for(graph, parent) == "RTL" {
        -along
    } else {
        along
    };
    let sizes: Vec<f64> = flow
        .others
        .iter()
        .map(|id| {
            graph
                .node(&JsString::from(id.as_str()))
                .map_or(0.0, |node| {
                    if is_row {
                        width_of(node)
                    } else {
                        height_of(node)
                    }
                })
        })
        .collect();
    let gap = f64_field(&parent.item_spacing);
    let size_at = |index: f64| -> f64 {
        if index.fract() == 0.0 && index >= 0.0 && index < sizes.len() as f64 {
            sizes[index as usize]
        } else {
            f64::NAN
        }
    };
    let mut slot = flow.start;
    let mut passed = 0.0;
    if delta > 0.0 {
        while slot < sizes.len() as f64 && delta > passed + gap + size_at(slot) / 2.0 {
            passed += size_at(slot) + gap;
            slot += 1.0;
        }
    } else {
        while slot > 0.0 && -delta > passed + gap + size_at(slot - 1.0) / 2.0 {
            passed += size_at(slot - 1.0) + gap;
            slot -= 1.0;
        }
    }
    slot
}

fn js_at(items: &[String], index: f64) -> Option<&String> {
    if index.fract() != 0.0 {
        return None;
    }
    let numeric = if index >= 0.0 {
        index
    } else {
        items.len() as f64 + index
    };
    if numeric < 0.0 || numeric >= items.len() as f64 {
        return None;
    }
    items.get(numeric as usize)
}

fn js_slice(items: &[String], at: i64) -> (&[String], &[String]) {
    let len = items.len() as i64;
    let start = if at < 0 {
        (len + at).max(0)
    } else {
        at.min(len)
    } as usize;
    (&items[..start], &items[start..])
}

/// `flowOrder(flow, slot, editor)` (flow-reorder.ts:100).
pub fn flow_order(graph: &Graph, flow: &FlowDrag, slot: f64) -> Vec<String> {
    let Some(parent) = graph.node(&JsString::from(flow.parent_id.as_str())) else {
        return Vec::new();
    };
    let selected: HashSet<&String> = flow.ids.iter().collect();
    let child_ids: Vec<String> = parent
        .child_ids
        .value()
        .map(|ids| {
            ids.iter()
                .map(|id| String::from_utf16_lossy(&id.0))
                .collect()
        })
        .unwrap_or_default();
    let rest: Vec<String> = child_ids
        .into_iter()
        .filter(|id| !selected.contains(id))
        .collect();
    let before = js_at(&flow.others, slot);
    let last = js_at(&flow.others, -1.0);
    let at = if let Some(before) = before {
        rest.iter()
            .position(|id| id == before)
            .map_or(-1, |i| i as i64)
    } else if let Some(last) = last {
        rest.iter()
            .position(|id| id == last)
            .map_or(0, |i| i as i64 + 1)
    } else {
        rest.len() as i64
    };
    let (head, tail) = js_slice(&rest, at);
    let mut out = Vec::with_capacity(rest.len() + flow.ids.len());
    out.extend_from_slice(head);
    out.extend(flow.ids.iter().cloned());
    out.extend_from_slice(tail);
    out
}

/// `flowBlockBounds(flow, dx, dy, editor)` (flow-reorder.ts:133).
pub fn flow_block_bounds(graph: &Graph, flow: &FlowDrag, dx: f64, dy: f64) -> (f64, f64, f64, f64) {
    let parent = graph.node(&JsString::from(flow.parent_id.as_str()));
    let mut left = f64::INFINITY;
    let mut top = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    let Some(parent) = parent else {
        return (left, top, right, bottom);
    };
    let inverse = invert(&graph.world_matrix_of(parent));
    for id in &flow.ids {
        let Some(node) = graph.node(&JsString::from(id.as_str())) else {
            continue;
        };
        let world = graph.world_matrix_of(node);
        for (cx, cy) in [
            (0.0, 0.0),
            (width_of(node), 0.0),
            (width_of(node), height_of(node)),
            (0.0, height_of(node)),
        ] {
            let p = map_point(&world, cx, cy);
            let Some(local) = inverse
                .as_ref()
                .map(|inv| map_point(inv, p.0 + dx, p.1 + dy))
            else {
                continue;
            };
            left = left.min(local.0);
            right = right.max(local.0);
            top = top.min(local.1);
            bottom = bottom.max(local.1);
        }
    }
    (left, top, right, bottom)
}

/// `reparentDroppedNodes(editor, ids, targetId)` (drop-target.ts:126): the ids it reparents.
pub fn reparent_dropped_nodes(
    graph: &Graph,
    ids: &[String],
    target_id: Option<&str>,
    page_id: &str,
) -> Option<Vec<String>> {
    let target = target_id.unwrap_or(page_id);
    let moving: Vec<String> = ids
        .iter()
        .filter(|id| enclosing_container(graph, id, page_id) != target)
        .cloned()
        .collect();
    if moving.is_empty() {
        None
    } else {
        Some(moving)
    }
}

fn enclosing_container(graph: &Graph, id: &str, page_id: &str) -> String {
    // `getNode(getNode(id)?.parentId ?? '')`: a missing id reads the empty-id parent lookup.
    let lookup = graph
        .node(&JsString::from(id))
        .and_then(parent_of)
        .unwrap_or_default();
    let mut parent = graph.node(&JsString::from(lookup.as_str()));
    while let Some(node) = parent {
        let kind = kind_of(node);
        if (kind == "GROUP" || kind == "BOOLEAN_OPERATION") && parent_of(node).is_some() {
            let next = parent_of(node);
            parent = next
                .as_deref()
                .and_then(|pid| graph.node(&JsString::from(pid)));
            continue;
        }
        return id_of(node);
    }
    page_id.to_owned()
}

// ---------------------------------------------------------------------------------------------
// Drop target (`drop-target.ts`)
// ---------------------------------------------------------------------------------------------

/// The simplified `acceptingParent` used by the parity editor: a slice moves to its parent; other
/// nodes stand for themselves (slots are modelled by the app when it wires this in).
pub fn accepting_parent(graph: &Graph, id: &str) -> String {
    let mut current = id.to_owned();
    loop {
        let id_js = JsString::from(current.as_str());
        if let Some(node) = graph.node(&id_js)
            && kind_of(node) == "SLICE"
            && let Some(parent) = parent_of(node).filter(|parent| !parent.is_empty())
        {
            current = parent;
            continue;
        }
        let SlotScope::Locked { owner } = graph.slot_scope(&id_js) else {
            return current;
        };
        match graph
            .node(&owner)
            .and_then(parent_of)
            .filter(|parent| !parent.is_empty())
        {
            Some(parent) => current = parent,
            None => return current,
        }
    }
}

/// `acceptsChildren` (`components/slots/index.ts:37`).
pub fn accepts_children(graph: &Graph, parent_id: &str) -> bool {
    let id = JsString::from(parent_id);
    if graph.node(&id).is_some_and(|node| kind_of(node) == "SLICE") {
        return false;
    }
    !matches!(graph.slot_scope(&id), SlotScope::Locked { .. })
}

fn accepting_target(graph: &Graph, target_id: Option<&str>) -> Option<String> {
    let target_id = target_id?;
    let accepting = accepting_parent(graph, target_id);
    let node = graph.node(&JsString::from(accepting.as_str()))?;
    if !accepts_content(node) || !accepts_children(graph, &accepting) {
        return None;
    }
    Some(accepting)
}

/// `cycleSafeTarget(target, ids, editor)` (drop-target.ts:49), as a target id.
pub fn cycle_safe_target(graph: &Graph, target_id: Option<&str>, ids: &[String]) -> Option<String> {
    let target_id = target_id?;
    let js_ids: Vec<JsString> = ids.iter().map(|id| JsString::from(id.as_str())).collect();
    let safe_id = graph.cycle_safe_parent(&JsString::from(target_id), &js_ids);
    let safe = graph.node(&safe_id)?;
    if kind_of(safe) == "CANVAS" {
        None
    } else {
        Some(id_of(safe))
    }
}

/// `findMoveDropTarget(cx, cy, editor, excludeIds)` (drop-target.ts:24), as a target id.
pub fn find_move_drop_target(
    graph: &mut Graph,
    cx: f64,
    cy: f64,
    exclude_ids: &[String],
    page_id: &str,
) -> Result<Option<String>, String> {
    let moving: Vec<Option<SceneNode>> = exclude_ids
        .iter()
        .map(|id| graph.node(&JsString::from(id.as_str())).cloned())
        .collect();
    let components = !moving.is_empty()
        && moving
            .iter()
            .all(|node| node.as_ref().is_some_and(|n| kind_of(n) == "COMPONENT"));
    let component_sets: Option<Vec<JsString>> = if components {
        Some(
            moving
                .iter()
                .filter_map(|node| node.as_ref().and_then(parent_of))
                .map(|id| JsString::from(id.as_str()))
                .collect(),
        )
    } else {
        None
    };
    let exclude_set: indexmap::IndexSet<JsString> = exclude_ids
        .iter()
        .map(|id| JsString::from(id.as_str()))
        .collect();
    let component_set_set: Option<indexmap::IndexSet<JsString>> = component_sets
        .as_ref()
        .map(|sets| sets.iter().cloned().collect());
    let target = graph.hit_test_drop_target(
        cx,
        cy,
        &exclude_set,
        Some(&JsString::from(page_id)),
        component_set_set.as_ref(),
    )?;
    let mut drop_target: Option<SceneNode> = target.and_then(|id| graph.node(&id).cloned());
    let moving_section = moving
        .iter()
        .any(|node| node.as_ref().is_some_and(|n| kind_of(n) == "SECTION"));
    if moving_section
        && drop_target
            .as_ref()
            .is_some_and(|target| kind_of(target) != "SECTION")
    {
        drop_target = None;
    }
    let drop_id = drop_target.as_ref().map(id_of);
    let accepted = accepting_target(graph, drop_id.as_deref());
    Ok(cycle_safe_target(graph, accepted.as_deref(), exclude_ids))
}
