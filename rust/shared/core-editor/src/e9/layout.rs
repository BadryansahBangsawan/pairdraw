//! `layoutAuthoredNodes` (`layout.ts:141`) and `sizeAutoResizingText`
//! (`layout/text-auto-resize.ts:80`), which reading authored content (a `.pen` file) runs on the
//! graph it built.

use scene_graph::scene::Graph;
use scene_graph::types::{Field, JsString, NodeField, NodePatch, SceneNode, Slot, TextAutoResize};

use crate::layout;
use crate::{R, child_ids, kind, node_id};

fn parent_of(g: &Graph, node: &SceneNode) -> Option<JsString> {
    match &node.parent_id {
        Field::Value(Some(parent)) if !parent.0.is_empty() && g.node(parent).is_some() => {
            Some(parent.clone())
        }
        _ => None,
    }
}

fn layout_mode_none(node: &SceneNode) -> bool {
    node.layout_mode
        .value()
        .is_some_and(|m| m.as_str() == "NONE")
}

/// `sizeAutoResizingText(graph, rootId, wrappingOnly)`: whether a size changed. The estimate path
/// of the measurement, as a headless editor has no text measurer installed.
pub fn size_auto_resizing_text(g: &mut Graph, root: &JsString, wrapping_only: bool) -> R<bool> {
    let mut changed = false;
    let mut stack = vec![root.clone()];
    while let Some(id) = stack.pop() {
        let Some(node) = g.node(&id).cloned() else {
            continue;
        };
        stack.extend(child_ids(&node).iter().cloned());
        let mode = node.text_auto_resize.value().copied();
        if kind(&node) != "TEXT" || (wrapping_only && mode != Some(TextAutoResize::Height)) {
            continue;
        }
        let width = node.width.value().copied().unwrap_or(f64::NAN);
        // Wrapping text the source gave no width wraps at the width its content takes.
        let unsized_ = mode == Some(TextAutoResize::Height) && width <= 0.0;
        let asked = if unsized_ {
            Some(TextAutoResize::WidthAndHeight)
        } else {
            mode
        };
        let Some(asked) = asked else {
            continue;
        };
        let changes = crate::e6::text_auto_resize_changes(
            &node,
            &NodePatch(vec![NodeField::Textautoresize(Slot::Value(asked))]),
        );
        let mut new_width = None;
        let mut new_height = None;
        let mut derived = None;
        for field in &changes.0 {
            match field {
                NodeField::Width(Slot::Value(w)) => new_width = Some(*w),
                NodeField::Height(Slot::Value(h)) => new_height = Some(*h),
                NodeField::Derivedtextheight(Slot::Value(d)) => derived = Some(*d),
                _ => {}
            }
        }
        let resized = new_width.is_some_and(|w| Some(w) != node.width.value().copied())
            || new_height.is_some_and(|h| Some(h) != node.height.value().copied());
        let current_derived = node.derived_text_height.value().copied();
        // A fixed-size box only learns how far its lines reach, which needs no layout.
        let measured = derived.is_some_and(|d| Some(d) != current_derived);
        if resized || measured {
            g.update_node(&id, changes)?;
        }
        changed |= resized;
    }
    Ok(changed)
}

/// `layoutAuthoredNodes(graph, rootIds)`.
pub fn layout_authored_nodes(g: &mut Graph, root_ids: &[JsString]) -> R<()> {
    let roots: Vec<JsString> = root_ids
        .iter()
        .filter(|id| g.node(id).is_some())
        .cloned()
        .collect();
    for id in &roots {
        size_auto_resizing_text(g, id, false)?;
    }
    // The TS keeps its layout bookkeeping in module-level `WeakMap`s keyed by layer object; a
    // graph just read has no layer an earlier layout saw, so a new state is the same.
    let mut state = layout::State::default();
    run_layout(&mut state, g, &roots)?;
    // Layout gives wrapping text its width, which its height follows.
    let mut any = false;
    for id in &roots {
        any |= size_auto_resizing_text(g, id, true)?;
    }
    if any {
        run_layout(&mut state, g, &roots)?;
    }
    // Connectors authored with the layers they join route once those layers are in place.
    for id in &roots {
        crate::e5::connectors::layout_authored_connectors(g, id)?;
    }
    Ok(())
}

fn run_layout(state: &mut layout::State, g: &mut Graph, roots: &[JsString]) -> R<()> {
    let mut ancestors: Vec<JsString> = Vec::new();
    for id in roots {
        layout::compute_all_layouts(state, g, Some(id))?;
        let mut parent = g.node(id).and_then(|n| parent_of(g, n));
        while let Some(parent_id) = parent {
            let Some(p) = g.node(&parent_id) else {
                break;
            };
            if !layout_mode_none(p) && !ancestors.contains(&parent_id) {
                ancestors.push(node_id(p));
            }
            parent = parent_of(g, p);
        }
    }
    for id in &ancestors {
        layout::compute_layout(state, g, id)?;
    }
    Ok(())
}
