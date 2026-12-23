//! `editor/stickies.ts`, `editor/shapes/with-text.ts` and `undo.ts`' `pushCreatedSubtreesUndo`: the
//! commands on sticky notes and shapes with text, as FigJam's selection toolbar sets them.

use std::rc::Rc;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::figjam::{
    fig_jam_color, fig_jam_color_name, fig_jam_fill_mode, fig_jam_line_color_fields,
    fig_jam_line_style_fields, fig_jam_shape_paint, fig_jam_text_size_fields, fig_jam_typeface,
};
use scene_graph::scene::sticky::{
    Rgba, STICKY_SIZE, StickyContent, default_sticky_color, sticky_scale, sticky_width,
};
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    Color, Fill, FillType, JsString, NodeField, NodePatch, ShapeWithTextType, Slot,
};

use super::Act as E5Act;
use super::shape_text::{kind_fields, label_of};
use crate::e4::{Subtree, restore_subtree, snapshot_subtree};
use crate::{Act, Editor, R, kind, truthy_parent};

fn run(act: E5Act) -> Program<Act> {
    Program::Run(Act::E5(act))
}

/// `pushCreatedSubtreesUndo`'s step: the layers back (redo) or deleted (undo) with the selection.
#[derive(Debug)]
pub struct CreatedStep {
    roots: Vec<JsString>,
    snapshots: Subtree,
    next: Vec<JsString>,
    previous: Vec<JsString>,
}

/// `figJamColor(name)` as `[r, g, b, a]`.
pub(super) fn fig_color(name: &str) -> R<[f64; 4]> {
    let c = fig_jam_color(name)?;
    Ok([c.r, c.g, c.b, c.a])
}

fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

fn obj(entries: Vec<(&str, JsValue)>) -> JsValue {
    let mut o = JsObject::new();
    for (k, v) in entries {
        o.insert(k, v);
    }
    JsValue::Object(o)
}

impl Editor {
    /// `pushCreatedSubtreesUndo(ctx, label, rootIds, previousSelection)` (undo.ts:54).
    pub(crate) fn push_created_subtrees_undo(
        &mut self,
        g: &mut Graph,
        label: &str,
        roots: &[JsString],
        previous: Vec<JsString>,
    ) {
        let mut snapshots = Subtree::default();
        for id in roots {
            for (node_id, snapshot) in snapshot_subtree(g, id).0 {
                snapshots.0.insert(node_id, snapshot);
            }
        }
        let step = Rc::new(CreatedStep {
            roots: roots.to_vec(),
            snapshots,
            next: roots.to_vec(),
            previous,
        });
        self.push(
            g,
            &JsString::from(label),
            run(E5Act::Created(step.clone(), true)),
            run(E5Act::Created(step, false)),
        );
    }

    /// A created-layers step run.
    pub(super) fn run_created_step(
        &mut self,
        g: &mut Graph,
        step: &CreatedStep,
        redo: bool,
    ) -> R<()> {
        if redo {
            for id in &step.roots {
                if g.node(id).is_some() {
                    continue;
                }
                let Some(snapshot) = step.snapshots.0.get(id) else {
                    continue;
                };
                let parent = truthy_parent(snapshot)
                    .cloned()
                    .unwrap_or_else(|| self.state.current_page_id.clone());
                restore_subtree(g, snapshot, &parent, &step.snapshots)?;
                self.run_layout_for_node(g, id)?;
            }
            self.set_selected_ids(step.next.clone());
        } else {
            for id in step.roots.iter().rev() {
                g.delete_node(id)?;
            }
            self.set_selected_ids(step.previous.clone());
        }
        Ok(())
    }

    // --- stickies ---------------------------------------------------------------------------

    fn stickies_among(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
        ids.iter()
            .filter(|id| g.node(id).map(kind) == Some("STICKY"))
            .cloned()
            .collect()
    }

    /// `edit(label, ids, change)`: one subtree step around `change` run on each layer.
    fn edit_layers(
        &mut self,
        g: &mut Graph,
        label: &str,
        layers: Vec<JsString>,
        mut change: impl FnMut(&mut Self, &mut Graph, &JsString) -> R<()>,
    ) -> R<()> {
        if layers.is_empty() {
            return Ok(());
        }
        let roots = layers.clone();
        self.record_subtree_edit(g, label, &roots, |e, g| {
            for id in &layers {
                change(e, g, id)?;
            }
            Ok(())
        })
    }

    /// The name `create_sticky_note` signs a note with; notes are unsigned until one is given.
    pub fn set_user_name(&mut self, name: &str) {
        if self.e5.user_name != name {
            name.clone_into(&mut self.e5.user_name);
        }
    }

    /// `createStickyNote(parentId, center)` (stickies.ts:41).
    pub fn create_sticky_note(
        &mut self,
        g: &mut Graph,
        parent: &JsString,
        cx: f64,
        cy: f64,
    ) -> R<JsString> {
        let previous = self.state.selected_ids.clone();
        let content = StickyContent {
            color: Some(self.e5.sticky_color.unwrap_or_else(default_sticky_color)),
            ..StickyContent::default()
        };
        let props = obj(vec![
            ("x", JsValue::Number(js_round(cx - STICKY_SIZE / 2.0))),
            ("y", JsValue::Number(js_round(cy - STICKY_SIZE / 2.0))),
        ]);
        let id = g.create_sticky(parent, content, &props)?;
        if !self.e5.user_name.is_empty()
            && let Some((_, author)) = g.sticky_sublayers(&id)
        {
            let name = JsString::from(self.e5.user_name.as_str());
            g.update_node(&author, NodePatch(vec![NodeField::Text(Slot::Value(name))]))?;
        }
        self.run_layout_for_node(g, &id)?;
        self.push_created_subtrees_undo(g, "Create sticky", std::slice::from_ref(&id), previous);
        self.set_selected_ids(vec![id.clone()]);
        self.request_render();
        Ok(id)
    }

    /// `setStickyColor(ids, color)`.
    pub fn set_sticky_color(&mut self, g: &mut Graph, ids: &[JsString], color: Rgba) -> R<()> {
        self.e5.sticky_color = Some(color);
        let paint = Color {
            r: color[0],
            g: color[1],
            b: color[2],
            a: color[3],
        };
        let layers = Self::stickies_among(g, ids);
        self.edit_layers(g, "Change sticky color", layers, |e, g, id| {
            let Some(sticky) = g.node(id).cloned() else {
                return Ok(());
            };
            let current = sticky.fills.value().cloned().unwrap_or_default();
            let fills = match current.split_first() {
                Some((first, rest)) => {
                    let mut painted = first.clone();
                    painted.type_ = FillType::Solid;
                    painted.color = paint.clone();
                    std::iter::once(painted)
                        .chain(rest.iter().cloned())
                        .collect()
                }
                None => vec![solid_fill(&paint)?],
            };
            e.update_node(
                g,
                id,
                &NodePatch(vec![NodeField::Fills(Slot::Value(fills))]),
            )
        })
    }

    /// `setStickyTextSize(ids, size)`.
    pub fn set_sticky_text_size(&mut self, g: &mut Graph, ids: &[JsString], size: &str) -> R<()> {
        let layers = Self::stickies_among(g, ids);
        self.edit_layers(g, "Change sticky text size", layers, |e, g, id| {
            let Some((body, _)) = g.sticky_sublayers(id) else {
                return Ok(());
            };
            let face = g.node(&body).and_then(fig_jam_typeface).unwrap_or("simple");
            let fields = fig_jam_text_size_fields(size, face)?;
            e.update_node(g, &body, &fields)
        })
    }

    /// `setStickyAuthorVisible(ids, visible)`.
    pub fn set_sticky_author_visible(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        visible: bool,
    ) -> R<()> {
        let label = if visible {
            "Show sticky author"
        } else {
            "Hide sticky author"
        };
        let layers = Self::stickies_among(g, ids);
        self.edit_layers(g, label, layers, |e, g, id| {
            let Some((_, author)) = g.sticky_sublayers(id) else {
                return Ok(());
            };
            e.update_node(
                g,
                &author,
                &NodePatch(vec![NodeField::Visible(Slot::Value(visible))]),
            )
        })
    }

    /// `scaleStickyNote(id, scale, position)`.
    pub fn scale_sticky_note(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        scale: f64,
        x: f64,
        y: f64,
    ) -> R<()> {
        if g.node(id).map(kind) != Some("STICKY") {
            return Ok(());
        }
        self.record_subtree_edit(g, "Scale sticky", std::slice::from_ref(id), |_, g| {
            g.rescale_node_tree(id, scale)?;
            g.update_node(
                id,
                NodePatch(vec![
                    NodeField::X(Slot::Value(x)),
                    NodeField::Y(Slot::Value(y)),
                ]),
            )?;
            Ok(())
        })
    }

    /// `setStickyWide(id, wide, anchor)`.
    pub fn set_sticky_wide(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        wide: bool,
        right: bool,
    ) -> R<()> {
        let Some(sticky) = g.node(id).cloned() else {
            return Ok(());
        };
        if kind(&sticky) != "STICKY" {
            return Ok(());
        }
        let author = g
            .sticky_sublayers(id)
            .and_then(|(_, author)| g.node(&author).map(|a| crate::layout::num(&a.font_size)));
        let width = sticky_width(sticky_scale(author), wide);
        let current = crate::layout::num(&sticky.width);
        if width == current {
            return Ok(());
        }
        let x = if right {
            crate::layout::num(&sticky.x) + current - width
        } else {
            crate::layout::num(&sticky.x)
        };
        let label = if wide {
            "Make sticky wide"
        } else {
            "Make sticky square"
        };
        self.record_subtree_edit(g, label, std::slice::from_ref(id), |_, g| {
            g.update_node(
                id,
                NodePatch(vec![
                    NodeField::X(Slot::Value(x)),
                    NodeField::Width(Slot::Value(width)),
                ]),
            )?;
            Ok(())
        })
    }

    // --- shapes with text -------------------------------------------------------------------

    fn shapes_among(g: &Graph, ids: &[JsString]) -> Vec<JsString> {
        ids.iter()
            .filter(|id| g.node(id).map(kind) == Some("SHAPE_WITH_TEXT"))
            .cloned()
            .collect()
    }

    /// `setShapeWithTextKind(kind)`.
    pub fn set_shape_with_text_kind(&mut self, kind: &str) {
        self.e5.shape_kind = ShapeWithTextType::ALL
            .into_iter()
            .find(|k| k.as_str() == kind);
    }

    /// `state.shapeWithTextKind`: the kind the shape tool places.
    #[must_use]
    pub fn shape_with_text_kind(&self) -> ShapeWithTextType {
        self.e5.shape_kind.unwrap_or(ShapeWithTextType::Square)
    }

    /// `changeShapesWithTextKind(ids, kind)`.
    pub fn change_shapes_with_text_kind(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        new_kind: &str,
    ) -> R<()> {
        let changing: Vec<JsString> = Self::shapes_among(g, ids)
            .into_iter()
            .filter(|id| {
                g.node(id).is_some_and(|n| {
                    n.shape_with_text_type.value().map(|k| k.as_str()) != Some(new_kind)
                })
            })
            .collect();
        self.edit_layers(g, "Change shape", changing, |e, g, id| {
            let Some(shape) = g.node(id).cloned() else {
                return Ok(());
            };
            let fields = kind_fields(&shape, new_kind)?.patch()?;
            e.update_node(g, id, &fields)
        })
    }

    /// `paint(shape, name, mode)`.
    fn paint_shape(&mut self, g: &mut Graph, id: &JsString, name: &str, mode: &str) -> R<()> {
        let Some(shape) = g.node(id).cloned() else {
            return Ok(());
        };
        let label_id = label_of(g, &shape);
        let label = label_id.as_ref().and_then(|l| g.node(l)).cloned();
        let (shape_patch, label_patch) = fig_jam_shape_paint(&shape, label.as_ref(), name, mode)?;
        self.update_node(g, id, &shape_patch)?;
        if let Some(label_id) = label_id {
            self.update_node(g, &label_id, &label_patch)?;
        }
        Ok(())
    }

    /// `setShapesWithTextColor(ids, name)`.
    pub fn set_shapes_with_text_color(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        name: &str,
    ) -> R<()> {
        let layers = Self::shapes_among(g, ids);
        self.edit_layers(g, "Change shape color", layers, |e, g, id| {
            let Some(shape) = g.node(id).cloned() else {
                return Ok(());
            };
            let fills = shape.fills.value().cloned().unwrap_or_default();
            let mode = fig_jam_fill_mode(fills.first());
            e.paint_shape(g, id, name, if mode == "none" { "fill" } else { mode })
        })
    }

    /// `setShapesWithTextFillMode(ids, mode)`.
    pub fn set_shapes_with_text_fill_mode(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        mode: &str,
    ) -> R<()> {
        let layers = Self::shapes_among(g, ids);
        self.edit_layers(g, "Change shape fill", layers, |e, g, id| {
            let Some(shape) = g.node(id).cloned() else {
                return Ok(());
            };
            let fills = shape.fills.value().cloned().unwrap_or_default();
            let fill = fills.first();
            if let Some(name) = fig_jam_color_name(fill.map(|f| &f.color)) {
                return e.paint_shape(g, id, name, mode);
            }
            if let Some(fill) = fill {
                let mut next = fill.clone();
                next.opacity = match mode {
                    "fill" => 1.0,
                    "transparent" => 0.5,
                    _ => 0.0,
                };
                let all: Vec<Fill> = std::iter::once(next)
                    .chain(fills.iter().skip(1).cloned())
                    .collect();
                e.update_node(g, id, &NodePatch(vec![NodeField::Fills(Slot::Value(all))]))?;
            }
            Ok(())
        })
    }

    /// `setShapesWithTextLineStyle(ids, style)`.
    pub fn set_shapes_with_text_line_style(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        style: &str,
    ) -> R<()> {
        let layers = Self::shapes_among(g, ids);
        self.edit_layers(g, "Change shape line", layers, |e, g, id| {
            let Some(shape) = g.node(id).cloned() else {
                return Ok(());
            };
            let fields = fig_jam_line_style_fields(&shape, style)?;
            e.update_node(g, id, &fields)
        })
    }

    /// `setShapesWithTextLineColor(ids, name)`.
    pub fn set_shapes_with_text_line_color(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        name: &str,
    ) -> R<()> {
        let layers = Self::shapes_among(g, ids);
        self.edit_layers(g, "Change shape line color", layers, |e, g, id| {
            let Some(shape) = g.node(id).cloned() else {
                return Ok(());
            };
            let fields = fig_jam_line_color_fields(&shape, name)?;
            e.update_node(g, id, &fields)
        })
    }

    /// `setShapesWithTextTextSize(ids, size)`.
    pub fn set_shapes_with_text_text_size(
        &mut self,
        g: &mut Graph,
        ids: &[JsString],
        size: &str,
    ) -> R<()> {
        let layers = Self::shapes_among(g, ids);
        self.edit_layers(g, "Change shape text size", layers, |e, g, id| {
            let Some(shape) = g.node(id).cloned() else {
                return Ok(());
            };
            let Some(label) = label_of(g, &shape) else {
                return Ok(());
            };
            let face = g
                .node(&label)
                .and_then(fig_jam_typeface)
                .unwrap_or("simple");
            let fields = fig_jam_text_size_fields(size, face)?;
            e.update_node(g, &label, &fields)
        })
    }
}

fn solid_fill(color: &Color) -> R<Fill> {
    let patch = scene_graph::types::decode_node_patch(&format!(
        r#"{{"fills":[{{"type":"SOLID","color":{{"r":{},"g":{},"b":{},"a":{}}},"opacity":1,"visible":true}}]}}"#,
        sg_script::encode::enc_num(color.r),
        sg_script::encode::enc_num(color.g),
        sg_script::encode::enc_num(color.b),
        sg_script::encode::enc_num(color.a),
    ))?;
    match patch.0.into_iter().next() {
        Some(NodeField::Fills(Slot::Value(mut fills))) if fills.len() == 1 => Ok(fills.remove(0)),
        _ => Err("Error: sticky fill".to_owned()),
    }
}
