//! `editor/eyedropper.ts`: writing a sampled colour into the selected layers' paints. Sampling the
//! document's pixels draws with the renderer and is not part of the headless editor.

use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, get};
use scene_graph::types::{
    Color, Field, Fill, FillType, JsString, NodeField, NodePatch, SceneNode, Slot, Stroke,
    decode_node_patch,
};
use sg_script::encode::enc_num;

use crate::layout::flag;
use crate::{Editor, R, kind, node_id, patch};

/// `EyedropperTarget`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Fill,
    Stroke,
}

fn solid_json(color: &Color, extra: &str) -> String {
    format!(
        r#"{{"type":"SOLID","color":{{"r":{},"g":{},"b":{},"a":1}},"opacity":1,"visible":true{extra}}}"#,
        enc_num(color.r),
        enc_num(color.g),
        enc_num(color.b)
    )
}

/// `eyedropperChanges(node, color, target)` (eyedropper.ts:141).
fn eyedropper_changes(node: &SceneNode, color: &Color, target: Target) -> R<NodePatch> {
    let mut bound = node.bound_variables.value().cloned().unwrap_or_default();
    if target == Target::Stroke {
        let mut paints: Vec<Stroke> = node.strokes.value().cloned().unwrap_or_default();
        let at = paints.iter().rposition(|p| p.type_ == FillType::Solid);
        let index = match at {
            Some(i) => {
                paints[i].color = Color {
                    a: paints[i].color.a,
                    ..color.clone()
                };
                i
            }
            None => {
                // A first stroke takes the weight and alignment the node keeps for its strokes
                // (`newStrokeGeometry`).
                let first = node.strokes.value().and_then(|s| s.first());
                let weight =
                    first.map_or_else(|| crate::layout::num(&node.stroke_weight), |s| s.weight);
                let align = first.map_or_else(
                    || node.stroke_align.value().map_or("CENTER", |a| a.as_str()),
                    |s| s.align.as_str(),
                );
                let extra = format!(r#","weight":{},"align":"{align}""#, enc_num(weight));
                let decoded = decode_node_patch(&format!(
                    r#"{{"strokes":[{}]}}"#,
                    solid_json(color, &extra)
                ))?;
                if let Some(NodeField::Strokes(Slot::Value(mut made))) =
                    decoded.0.into_iter().next()
                    && let Some(stroke) = made.pop()
                {
                    paints.push(stroke);
                }
                paints.len() - 1
            }
        };
        bound
            .0
            .retain(|(k, _)| k.spelled() != format!("strokes/{index}/color"));
        return Ok(patch(vec![
            NodeField::Strokes(Slot::Value(paints)),
            NodeField::Boundvariables(Slot::Value(bound)),
        ]));
    }
    let mut paints: Vec<Fill> = node.fills.value().cloned().unwrap_or_default();
    let at = paints.iter().rposition(|p| p.type_ == FillType::Solid);
    let index = match at {
        Some(i) => {
            paints[i].color = Color {
                a: paints[i].color.a,
                ..color.clone()
            };
            i
        }
        None => {
            let decoded =
                decode_node_patch(&format!(r#"{{"fills":[{}]}}"#, solid_json(color, "")))?;
            if let Some(NodeField::Fills(Slot::Value(mut made))) = decoded.0.into_iter().next()
                && let Some(fill) = made.pop()
            {
                paints.push(fill);
            }
            paints.len() - 1
        }
    };
    bound
        .0
        .retain(|(k, _)| k.spelled() != format!("fills/{index}/color"));
    let mut changes = patch(vec![
        NodeField::Fills(Slot::Value(paints)),
        NodeField::Boundvariables(Slot::Value(bound)),
    ]);
    // Text colour lives in the node fills; per-character fills would hide the sample.
    if kind(node) == "TEXT"
        && let Some(runs) = node.style_runs.value()
        && runs
            .iter()
            .any(|r| matches!(r.style.fills, Field::Value(_)))
    {
        let mut runs = runs.clone();
        for run in &mut runs {
            run.style.fills = Field::Absent;
        }
        changes.put(NodeField::Styleruns(Slot::Value(runs)));
    }
    Ok(changes)
}

/// `changesNothing(node, changes)` (eyedropper.ts:184).
fn changes_nothing(node: &SceneNode, changes: &NodePatch) -> bool {
    changes.0.iter().all(|field| {
        let name = field_name(field);
        get(node, name).is_some_and(|current| &current == field)
    })
}

fn field_name(field: &NodeField) -> &'static str {
    match field {
        NodeField::Strokes(_) => "strokes",
        NodeField::Fills(_) => "fills",
        NodeField::Boundvariables(_) => "boundVariables",
        _ => "styleRuns",
    }
}

impl Editor {
    /// `applySampledColor(editor, color, target)` (eyedropper.ts:191): how many layers changed.
    pub fn apply_sampled_color(
        &mut self,
        g: &mut Graph,
        color: &Color,
        target: Target,
    ) -> R<usize> {
        let nodes: Vec<SceneNode> = self
            .state
            .selected_ids
            .iter()
            .filter_map(|id| g.node(id).cloned())
            .filter(|n| !flag(&n.locked) && kind(n) != "GROUP")
            .collect();
        let mut edits = Vec::new();
        for node in &nodes {
            let changes = eyedropper_changes(node, color, target)?;
            if !changes_nothing(node, &changes) {
                edits.push((node_id(node), changes));
            }
        }
        if edits.is_empty() {
            return Ok(0);
        }
        let label = JsString::from("Eyedropper");
        let count = edits.len();
        self.run_batch(g, &label.clone(), |e, g| {
            for (id, changes) in &edits {
                e.guard("updateNodeWithUndo")?;
                e.update_node_with_undo(g, id, changes, label.clone())?;
            }
            Ok(())
        })?;
        Ok(count)
    }
}
