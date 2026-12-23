//! What a picker reads and writes on the document: the paint, effect colour or selection colour a
//! target names, written as previews the gesture commits.

use core_editor::Editor;
use scene_graph::scene::Graph;
use scene_graph::scene::color::OkHcl;
use scene_graph::types::{
    Color, Effect, Field, Fill, JsString, NodeField, NodePatch, SceneNode, Slot,
};

use super::Target;
use super::fill::{paint_of_stroke, stroke_with};
use crate::App;
use crate::shell::dp::{SelColor, selection_color_updates};
use crate::shell::panels::{selected_nodes, shown_list};

pub(in crate::shell) fn id_of(node: &SceneNode) -> JsString {
    node.id
        .value()
        .cloned()
        .unwrap_or_else(|| JsString::from(""))
}

fn fills(node: &SceneNode) -> Option<Vec<Fill>> {
    node.fills.value().cloned()
}

fn strokes(node: &SceneNode) -> Option<Vec<scene_graph::types::Stroke>> {
    node.strokes.value().cloned()
}

/// The paint `index` the panel shows for the selection.
pub(in crate::shell) fn shown_paint(app: &App, of_fills: bool, index: usize) -> Option<Fill> {
    let nodes = selected_nodes(app);
    let refs: Vec<&SceneNode> = nodes.iter().collect();
    if refs.is_empty() {
        return None;
    }
    if of_fills {
        let (_, node) = shown_list(&refs, fills, false);
        node.fills.value()?.get(index).cloned()
    } else {
        let (_, node) = shown_list(&refs, strokes, true);
        node.strokes.value()?.get(index).map(paint_of_stroke)
    }
}

/// The colour `target` names, for the targets that hold one colour.
pub(super) fn plain_color(app: &App, frozen: &[SelColor], target: Target) -> Option<Color> {
    let effect = |index: usize| {
        let node = selected_nodes(app).into_iter().next()?;
        node.effects.value()?.get(index).cloned()
    };
    match target {
        Target::Page => Some(app.page_color()),
        Target::Grid(index) => {
            let node = selected_nodes(app).into_iter().next()?;
            let grid = node.layout_grids.value()?.get(index)?;
            Some(grid.color.value().cloned().unwrap_or(Color {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 0.1,
            }))
        }
        Target::Shadow(index) | Target::Noise(index) => match effect(index)? {
            Effect::ShadowEffect(shadow) => Some(shadow.color),
            Effect::NoiseEffect(noise) => Some(noise.color),
            _ => None,
        },
        Target::NoiseSecond(index) => match effect(index)? {
            Effect::NoiseEffect(noise) => noise.noise.secondary_color.value().cloned(),
            _ => None,
        },
        Target::Selection(index) => frozen.get(index).map(|entry| entry.color.clone()),
        Target::Paint { .. }
        | Target::Icon
        | Target::Variable
        | Target::Memory
        | Target::Accent => None,
    }
}

/// The undo step of an edit to `target`.
pub(super) fn label(target: Target) -> &'static str {
    match target {
        Target::Page => "Change page color",
        Target::Grid(_) => "Change grid color",
        Target::Paint { fills: true, .. } => "Change fill color",
        Target::Paint { .. } => "Change stroke color",
        Target::Shadow(_) | Target::Noise(_) | Target::NoiseSecond(_) => "Change effect",
        Target::Selection(_) => "Change selection color",
        // Their own edits name their steps.
        Target::Icon | Target::Variable | Target::Memory | Target::Accent => "",
    }
}

/// The variable a paint's colour follows, dropped from the layer as its colour is edited
/// (`beginMutation('edit')`).
fn without_binding(node: &SceneNode, of_fills: bool, index: usize) -> Option<NodeField> {
    let kind = if of_fills { "fills" } else { "strokes" };
    let path = format!("{kind}/{index}/color");
    let mut bound = node.bound_variables.value()?.clone();
    let before = bound.0.len();
    bound.0.retain(|(key, _)| key.spelled() != path);
    (bound.0.len() != before).then_some(NodeField::Boundvariables(Slot::Value(bound)))
}

/// `actions.update(index, item)`: the shown paint after `edit`, on every selected layer. A layer
/// with no strokes takes the shown ones, unless the stroked layers differ.
pub(super) fn write_paint(
    app: &mut App,
    of_fills: bool,
    index: usize,
    edit: &mut dyn FnMut(&mut Fill),
) -> Result<(), String> {
    let nodes = selected_nodes(app);
    let refs: Vec<&SceneNode> = nodes.iter().collect();
    if refs.is_empty() {
        return Ok(());
    }
    let mut patches: Vec<(JsString, NodePatch)> = Vec::new();
    if of_fills {
        let (_, shown) = shown_list(&refs, fills, false);
        let Some(mut item) = shown.fills.value().and_then(|l| l.get(index)).cloned() else {
            return Ok(());
        };
        edit(&mut item);
        for node in &nodes {
            let mut list = fills(node).unwrap_or_default();
            let Some(slot) = list.get_mut(index) else {
                continue;
            };
            *slot = item.clone();
            let mut patch = NodePatch(vec![NodeField::Fills(Slot::Value(list))]);
            patch.0.extend(without_binding(node, true, index));
            patches.push((id_of(node), patch));
        }
    } else {
        let (mixed, shown) = shown_list(&refs, strokes, true);
        let shown_strokes = strokes(shown).unwrap_or_default();
        let Some(stroke) = shown_strokes.get(index) else {
            return Ok(());
        };
        let mut paint = paint_of_stroke(stroke);
        edit(&mut paint);
        let item = stroke_with(stroke, &paint);
        for node in &nodes {
            let mut list = strokes(node).unwrap_or_default();
            if list.is_empty() && !mixed {
                list.clone_from(&shown_strokes);
            }
            let Some(slot) = list.get_mut(index) else {
                continue;
            };
            *slot = item.clone();
            let mut patch = NodePatch(vec![NodeField::Strokes(Slot::Value(list))]);
            patch.0.extend(without_binding(node, false, index));
            patches.push((id_of(node), patch));
        }
    }
    preview(app, patches)
}

fn preview(app: &mut App, patches: Vec<(JsString, NodePatch)>) -> Result<(), String> {
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    for (id, patch) in patches {
        let patch = editor.layer_changes(g, &id, &patch);
        editor.preview_update(g, &id, patch)?;
    }
    Ok(())
}

/// Edits effect `index` of every selected layer, each keeping its other values.
pub(in crate::shell) fn write_effect(
    app: &mut App,
    index: usize,
    edit: &mut dyn FnMut(&mut Effect),
) -> Result<(), String> {
    let mut patches = Vec::new();
    for node in selected_nodes(app) {
        let Some(mut list) = node.effects.value().cloned() else {
            continue;
        };
        let Some(effect) = list.get_mut(index) else {
            continue;
        };
        edit(effect);
        patches.push((
            id_of(&node),
            NodePatch(vec![NodeField::Effects(Slot::Value(list))]),
        ));
    }
    preview(app, patches)
}

/// Puts `color` on a target that holds one colour.
pub(super) fn write_plain(
    app: &mut App,
    frozen: &mut [SelColor],
    target: Target,
    color: &Color,
) -> Result<(), String> {
    match target {
        Target::Page => {
            let App {
                document, editor, ..
            } = app;
            editor.set_page_color(document.graph_mut(), color)?;
            app.mark_changed();
            let page = app.page_id.clone();
            let _ = app.render.prepare(app.document.graph(), &page);
            Ok(())
        }
        Target::Grid(index) => {
            let mut patches = Vec::new();
            for node in selected_nodes(app) {
                let Some(mut grids) = node.layout_grids.value().cloned() else {
                    continue;
                };
                let Some(grid) = grids.get_mut(index) else {
                    continue;
                };
                let a = grid.color.value().map_or(0.1, |c| c.a);
                grid.color = Field::Value(Color { a, ..color.clone() });
                patches.push((
                    id_of(&node),
                    NodePatch(vec![NodeField::Layoutgrids(Slot::Value(grids))]),
                ));
            }
            preview(app, patches)
        }
        Target::Shadow(index) | Target::Noise(index) => {
            write_effect(app, index, &mut |effect| match effect {
                Effect::ShadowEffect(shadow) => shadow.color = color.clone(),
                Effect::NoiseEffect(noise) => noise.color = color.clone(),
                _ => {}
            })
        }
        Target::NoiseSecond(index) => write_effect(app, index, &mut |effect| {
            if let Effect::NoiseEffect(noise) = effect {
                noise.noise.secondary_color = Field::Value(color.clone());
                noise.noise.key_order.saw("secondaryColor");
            }
        }),
        Target::Selection(index) => {
            let Some(entry) = frozen.get_mut(index) else {
                return Ok(());
            };
            let color = Color {
                a: 1.0,
                ..color.clone()
            };
            let ids = app.editor.state.selected_ids.clone();
            let updates =
                selection_color_updates(app.document.graph(), &ids, entry, &color, entry.opacity);
            *entry = SelColor::new(color, entry.opacity);
            preview(app, updates)
        }
        Target::Paint { .. }
        | Target::Icon
        | Target::Variable
        | Target::Memory
        | Target::Accent => Ok(()),
    }
}

/// The OkHCL colour stored for paint `index` of the first selected layer.
pub(super) fn stored_okhcl(app: &App, of_fills: bool, index: usize) -> Option<OkHcl> {
    let node = selected_nodes(app).into_iter().next()?;
    let kind = if of_fills { "fill" } else { "stroke" };
    scene_graph::scene::color::get_paint_okhcl(&node, kind, index as f64)
        .and_then(|payload| super::color::payload_okhcl(&payload))
}

/// `setNodeFillOkHCL` / `setNodeStrokeOkHCL` on the first selected layer.
pub(super) fn write_okhcl(
    editor: &mut Editor,
    g: &mut Graph,
    id: &JsString,
    of_fills: bool,
    index: usize,
    next: &dyn Fn(OkHcl) -> OkHcl,
) -> Result<(), String> {
    let Some(node) = g.node(id).cloned() else {
        return Ok(());
    };
    let profile = g.document_color_space.spelled();
    let kind = if of_fills { "fill" } else { "stroke" };
    let (len, color) = if of_fills {
        let list = node.fills.value().map_or(&[][..], Vec::as_slice);
        (list.len(), list.get(index).map(|p| p.color.clone()))
    } else {
        let list = node.strokes.value().map_or(&[][..], Vec::as_slice);
        (list.len(), list.get(index).map(|p| p.color.clone()))
    };
    let current = scene_graph::scene::color::get_paint_okhcl(&node, kind, index as f64)
        .and_then(|payload| super::color::payload_okhcl(&payload))
        .unwrap_or_else(|| {
            super::color::to_okhcl(&color.unwrap_or(super::color::BLACK), Some(&profile))
        });
    let made = scene_graph::scene::color::set_node_okhcl(
        &node,
        kind,
        len,
        index as f64,
        next(current),
        &mut |c| super::color::from_okhcl(c, Some(&profile)),
    )?;
    let paints = if of_fills {
        let mut list = fills(&node).unwrap_or_default();
        if let Some(paint) = list.get_mut(index) {
            super::fill::set_solid(paint, made.color);
        }
        NodeField::Fills(Slot::Value(list))
    } else {
        let mut list = strokes(&node).unwrap_or_default();
        if let Some(paint) = list.get_mut(index) {
            paint.opacity = made.color.a;
            paint.color = made.color;
        }
        NodeField::Strokes(Slot::Value(list))
    };
    editor.preview_update(
        g,
        id,
        NodePatch(vec![
            paints,
            NodeField::Plugindata(Slot::Value(made.plugin_data)),
        ]),
    )
}
