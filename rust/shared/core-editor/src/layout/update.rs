//! The editor's `updateNode(id, changes)` (`editor/nodes.ts:86`) for the edits that lay out: the
//! layer takes the fields, the groups around it fit when it shows or hides, and its auto layout
//! and the auto layout frames above it lay out again (`runChangedLayout`).
//!
//! The rewrites the TS makes before writing are refused as `Unported` where they would change
//! the fields: text auto-resize and path text (slice E6), stroke line fields, leaving a shared
//! style or a named font face, instance overrides (slice E4) and layer modes that reconcile
//! variable layouts (slice E7). With none of them the TS writes the fields as given.

use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodePatch};

use super::kind;
use crate::{Editor, R, truthy_parent, unported};

/// Fields `strokeLineChanges` (strokes.ts:55) rewrites the strokes for.
const STROKE_LINE_FIELDS: [&str; 6] = [
    "strokes",
    "strokeWeight",
    "strokeAlign",
    "strokeCap",
    "strokeJoin",
    "dashPattern",
];

/// `FACE_KEYS` (shared-styles.ts:67).
const FACE_KEYS: [&str; 3] = ["fontFamily", "fontWeight", "italic"];

fn truthy(value: Option<&Option<JsString>>) -> bool {
    value
        .and_then(Option::as_ref)
        .is_some_and(|s| !s.0.is_empty())
}

impl Editor {
    /// `updateNode(id, changes)`; `keys` are the fields `changes` names, in order.
    pub fn update_node_with_layout(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        keys: &[String],
        changes: NodePatch,
    ) -> R<()> {
        let Some(node) = g.node(id) else {
            return Ok(());
        };
        let has = |name: &str| keys.iter().any(|k| k == name);
        if kind(node) == "TEXT" {
            return Err(unported("editing a text layer's fields (slice E6)"));
        }
        if STROKE_LINE_FIELDS.iter().any(|f| has(f)) {
            return Err(unported("stroke line fields in an editor update"));
        }
        let styled = [
            &node.fill_style_id,
            &node.stroke_style_id,
            &node.text_style_id,
            &node.effect_style_id,
            &node.grid_style_id,
        ]
        .iter()
        .any(|f| truthy(f.value()));
        let named_face = truthy(node.font_style.value()) && FACE_KEYS.iter().any(|f| has(f));
        if styled || named_face {
            return Err(unported("leaving a shared style in an editor update"));
        }
        if g.find_instance_ancestor(id).is_some() {
            return Err(unported(
                "instance overrides in an editor update (slice E4)",
            ));
        }
        if has("variableModes") {
            return Err(unported(
                "layer modes that reconcile variable layouts (slice E7)",
            ));
        }
        g.update_node(id, changes)?;
        // `runChangedLayout(id, changes)`.
        if has("visible") {
            let parents: Vec<JsString> = g
                .node(id)
                .and_then(truthy_parent)
                .into_iter()
                .cloned()
                .collect();
            let mut fits = 0.0;
            g.fit_enclosing_groups(&parents, &mut fits)?;
        }
        self.run_layout_for_node(g, id)
    }
}
