//! `editor/stickies.ts`, `editor/shapes/with-text.ts` and `undo.ts`' `pushCreatedSubtreesUndo`: the
//! commands on sticky notes and shapes with text, as FigJam's selection toolbar sets them.

use std::rc::Rc;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::figjam::{
    fig_jam_line_color_fields, fig_jam_line_style_fields, fig_jam_shape_paint,
    fig_jam_text_size_fields, fig_jam_typeface,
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

/// FigJam's palette fills, by name (`PALETTE` in palette.ts), for `figJamColorName`.
const PALETTE_FILLS: [(&str, u32); 21] = [
    ("black", 0x1e1e1e),
    ("darkGray", 0x757575),
    ("red", 0xf24822),
    ("orange", 0xff9e42),
    ("yellow", 0xffc943),
    ("green", 0x66d575),
    ("teal", 0x5ad8cc),
    ("blue", 0x3dadff),
    ("violet", 0x874fff),
    ("pink", 0xf849c1),
    ("white", 0xffffff),
    ("gray", 0xb3b3b3),
    ("lightGray", 0xd9d9d9),
    ("lightRed", 0xffc7c2),
    ("lightOrange", 0xffe0c2),
    ("lightYellow", 0xffecbd),
    ("lightGreen", 0xcdf4d3),
    ("lightTeal", 0xc6faf6),
    ("lightBlue", 0xc2e5ff),
    ("lightViolet", 0xdcccff),
    ("lightPink", 0xffc2ec),
];

/// `figJamColor(name)` as `[r, g, b, a]`.
pub(super) fn fig_color(name: &str) -> R<[f64; 4]> {
    let (_, hex) = PALETTE_FILLS
        .iter()
        .find(|(n, _)| *n == name)
        .ok_or_else(|| format!("InvalidOp: unknown FigJam color \"{name}\""))?;
    let channel = |shift: u32| f64::from((hex >> shift) & 0xff) / 255.0;
    Ok([channel(16), channel(8), channel(0), 1.0])
}

/// `figJamColorName(color)` (palette.ts:186).
fn color_name(color: Option<&Color>) -> Option<&'static str> {
    let color = color?;
    let close = |x: f64, y: f64| (x - y).abs() < 1.0 / 512.0;
    PALETTE_FILLS
        .iter()
        .find(|(_, hex)| {
            let channel = |shift: u32| f64::from((hex >> shift) & 0xff) / 255.0;
            close(color.r, channel(16)) && close(color.g, channel(8)) && close(color.b, channel(0))
        })
        .map(|(name, _)| *name)
}

/// `FigJamFillMode` of a fill (palette.ts:191).
fn fill_mode(fill: Option<&Fill>) -> &'static str {
    match fill {
        Some(f) if f.visible && f.opacity != 0.0 => {
            if f.opacity < 1.0 {
                "transparent"
            } else {
                "fill"
            }
        }
        _ => "none",
    }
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
            let mode = fill_mode(fills.first());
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
            if let Some(name) = color_name(fill.map(|f| &f.color)) {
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
