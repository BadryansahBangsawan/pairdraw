//! `layoutAuthoredNodes` (`layout.ts:141`) and `sizeAutoResizingText`
//! (`layout/text-auto-resize.ts:80`), which reading authored content (a `.pen` file) runs on the
//! graph it built.

use scene_graph::scene::Graph;
use scene_graph::types::{Field, JsString, SceneNode};

use crate::layout;
use crate::{R, node_id};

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

/// `sizeAutoResizingText(graph, rootId, wrappingOnly)`: whether a size changed.
pub fn size_auto_resizing_text(g: &mut Graph, root: &JsString, wrapping_only: bool) -> R<bool> {
    crate::e6::size_auto_resizing_text(g, root, wrapping_only)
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

/// `runLayoutForImpact` for edits written straight to the graph (`layout/mutations.ts`):
/// `runLayoutForNode` on each topmost changed layer (its layout and every auto layout ancestor's),
/// then the connectors the changed layers moved and the created connectors that join layers
/// already there.
pub fn layout_for_impact(g: &mut Graph, changed: &[JsString], created: &[JsString]) -> R<()> {
    layout_for_impact_parts(g, changed, &[], &[], created)
}

/// `createLayoutRunner().runLayoutForImpact(impact)` (`layout/mutations.ts`): the compact
/// layout scope over the impact's changed, previous-parent and current-parent ids.
pub fn layout_for_impact_parts(
    g: &mut Graph,
    changed: &[JsString],
    previous_parents: &[JsString],
    current_parents: &[JsString],
    created: &[JsString],
) -> R<()> {
    let mut candidates: Vec<JsString> = Vec::new();
    for id in changed {
        let Some(node) = g.node(id) else {
            continue;
        };
        let layout_mode = node.layout_mode.value().map(|m| m.as_str());
        let kind_canvas = node
            .type_
            .value()
            .is_some_and(|t| t == &scene_graph::types::NodeType::Canvas);
        if (kind_canvas || id == g.root_id()) && layout_mode == Some("NONE") {
            continue;
        }
        if !candidates.contains(id) {
            candidates.push(id.clone());
        }
    }
    for id in previous_parents.iter().chain(current_parents) {
        let Some(node) = g.node(id) else {
            continue;
        };
        if !layout_mode_none(node) && !candidates.contains(id) {
            candidates.push(id.clone());
        }
    }
    let roots: Vec<JsString> = candidates
        .iter()
        .filter(|id| {
            let mut parent = g.node(id).and_then(|n| parent_of(g, n));
            while let Some(pid) = parent {
                if candidates.contains(&pid) {
                    return false;
                }
                parent = g.node(&pid).and_then(|p| parent_of(g, p));
            }
            true
        })
        .cloned()
        .collect();
    let mut state = layout::State::default();
    for id in &roots {
        layout::compute_all_layouts(&mut state, g, Some(id))?;
        let mut parent = g.node(id).and_then(|n| parent_of(g, n));
        while let Some(pid) = parent {
            let Some(p) = g.node(&pid).cloned() else {
                break;
            };
            if !layout_mode_none(&p) {
                layout::compute_layout(&mut state, g, &pid)?;
            }
            parent = parent_of(g, &p);
        }
    }
    let mut connectors = g.connectors_affected_by(changed);
    for id in created {
        let Some(node) = g.node(id) else {
            continue;
        };
        if crate::kind(node) != "CONNECTOR" {
            continue;
        }
        let joins_existing = [&node.connector_start, &node.connector_end]
            .into_iter()
            .filter_map(|end| end.value().and_then(Option::as_ref))
            .filter_map(|end| end.node_id.as_ref())
            .any(|joined| {
                !joined.0.is_empty() && !created.contains(joined) && g.node(joined).is_some()
            });
        if joins_existing && !connectors.contains(id) {
            connectors.push(id.clone());
        }
    }
    g.with_layout_mutations(|g| {
        for id in &connectors {
            g.layout_connector(id, false, false)?;
        }
        Ok(())
    })?;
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
