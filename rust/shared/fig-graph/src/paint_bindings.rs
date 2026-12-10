//! Port of `packages/fig/src/document/bindings/paint.ts`.

use scene_graph::scene::variables::paint_binding_target;
use scene_graph::scene::{Graph, GraphResult};
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

/// `applyDocumentPaintBindings(graph, materialized)` (`paint.ts:20`).
pub fn apply_document_paint_bindings(
    graph: &mut Graph,
    materialized_ids: &[JsString],
) -> GraphResult<()> {
    let written_both = NodePatch(vec![
        NodeField::Fills(Slot::Value(Vec::new())),
        NodeField::Strokes(Slot::Value(Vec::new())),
    ]);
    for id in materialized_ids {
        let shown = graph.shown_paint_bindings(id);
        if !shown.0.is_empty() {
            graph.update_node(id, shown)?;
        }
        graph.record_written_bound_paints(id, &written_both);
        let fields: Vec<JsString> = graph
            .node(id)
            .and_then(|n| n.bound_variables.value())
            .map(|bv| bv.0.iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default();
        for field in fields {
            let Some((list, _)) = paint_binding_target(&field.to_string()) else {
                continue;
            };
            if graph.copies_component_paints(id, list) {
                graph.apply_bound_paint_color(id, &field)?;
            }
        }
    }
    Ok(())
}
