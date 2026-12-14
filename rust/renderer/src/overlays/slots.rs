//! `canvas/overlays/slots.ts`: dashed pink outlines around the slots of the hovered and selected
//! layers; empty slots get a subtle pink tint.

use std::collections::BTreeSet;

use scene_graph::scene::Graph;
use scene_graph::scene::slots::slot_property_id;
use scene_graph::scene::values::num;
use scene_graph::types::{JsString, SceneNode};
use skia_safe::{Canvas, Rect};

use crate::SkiaState;
use crate::overlays::outline::{in_node_space, screen_matrix, with_screen_stroke};

/// `SLOT_EMPTY_FILL_ALPHA` (`core/src/constants.ts:24`).
const SLOT_EMPTY_FILL_ALPHA: f64 = 0.08;
/// `SLOT_DASH` (`overlays/slots.ts:12`).
const SLOT_DASH: f64 = 4.0;

fn focused_slots<'a>(graph: &'a Graph, ids: &[&JsString]) -> Vec<(JsString, &'a SceneNode)> {
    let mut order: Vec<JsString> = Vec::new();
    let mut seen: BTreeSet<JsString> = BTreeSet::new();
    let mut insert = |id: JsString| {
        if seen.insert(id.clone()) {
            order.push(id);
        }
    };

    for id in ids {
        let Some(node) = graph.node(id) else {
            continue;
        };
        if matches!(
            node.type_.value().map(|t| t.as_str()),
            Some("INSTANCE" | "COMPONENT")
        ) {
            for frame_id in graph.instance_slot_frames(node) {
                insert(frame_id);
            }
        }
        let mut ancestor = node
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|pid| graph.node(pid));
        while let Some(anc) = ancestor {
            if anc.type_.value().map(|t| t.as_str()) == Some("CANVAS") {
                break;
            }
            if slot_property_id(anc).is_some_and(|s| !s.0.is_empty()) {
                if let Some(anc_id) = anc.id.value() {
                    insert(anc_id.clone());
                }
                break;
            }
            if matches!(
                anc.type_.value().map(|t| t.as_str()),
                Some("INSTANCE" | "COMPONENT")
            ) {
                break;
            }
            ancestor = anc
                .parent_id
                .value()
                .and_then(Option::as_ref)
                .and_then(|pid| graph.node(pid));
        }
    }

    order
        .into_iter()
        .filter_map(|id| graph.node(&id).map(|n| (id, n)))
        .collect()
}

/// `drawSlotOutlines(r, canvas, graph, selectedIds, hoveredNodeId, preview)` (`slots.ts:39`).
pub fn draw_slot_outlines(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    selected_ids: &BTreeSet<JsString>,
    hovered_node_id: Option<&JsString>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let mut ids: Vec<&JsString> = selected_ids.iter().collect();
    if let Some(hid) = hovered_node_id {
        ids.push(hid);
    }
    let slots: Vec<&SceneNode> = focused_slots(graph, &ids)
        .into_iter()
        .filter(|(id, _)| !selected_ids.contains(id) && hovered_node_id != Some(id))
        .map(|(_, node)| node)
        .collect();
    if slots.is_empty() {
        return;
    }

    let fill_color = state.slot_color(SLOT_EMPTY_FILL_ALPHA);
    let stroke_color = state.slot_color(1.0);
    let pan_x = state.pan_x;
    let pan_y = state.pan_y;
    let zoom = state.zoom;
    state.paints.aux_fill.set_color4f(fill_color, None);
    let aux_fill = state.paints.aux_fill.clone();
    with_screen_stroke(
        state,
        stroke_color,
        1.0,
        Some([SLOT_DASH, SLOT_DASH]),
        |paint| {
            for frame in &slots {
                let matrix = screen_matrix(graph, frame, preview, pan_x, pan_y, zoom);
                let rect = Rect::new(
                    0.0,
                    0.0,
                    num(&frame.width) as f32,
                    num(&frame.height) as f32,
                );
                let is_empty = frame.child_ids.value().is_none_or(|c| c.is_empty());
                in_node_space(canvas, &matrix, || {
                    if is_empty {
                        canvas.draw_rect(rect, &aux_fill);
                    }
                    canvas.draw_rect(rect, paint);
                });
            }
        },
    );
}
