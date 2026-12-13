//! `editor/icons.ts` `setIconColor` and `icons/render.ts` `recolorIcon`: the icon commands that
//! need neither the icon provider (insert, swap, reset, options, bound redraws) nor a subtree
//! snapshot (detach).

use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::icons::read_icon_tint;
use scene_graph::scene::undo::Program;
use scene_graph::types::{Color, Fill, JsString, NodeField, PluginDataEntry, Slot, Stroke};

use crate::{Editor, R, patch};

/// One icon path's paints, as `setIconColor` records them.
#[derive(Clone, Debug)]
pub struct PathPaints {
    id: JsString,
    fills: Vec<Fill>,
    strokes: Vec<Stroke>,
}

/// An undo step of this module.
#[derive(Clone, Debug)]
pub enum Act {
    /// `apply(state)` (icons.ts:155): puts each path's paints back.
    Paints(Rc<Vec<PathPaints>>),
    /// `detachIcon`'s step: puts each layer's plugin data back.
    Detach(Rc<Vec<(JsString, Vec<PluginDataEntry>)>>),
}

fn tints(path: &scene_graph::types::SceneNode, kind: &str) -> bool {
    match read_icon_tint(path) {
        JsValue::Array(items) => items.iter().any(|item| match item {
            JsValue::String(units) => String::from_utf16_lossy(units) == kind,
            _ => false,
        }),
        _ => false,
    }
}

impl Editor {
    /// `paints()` (icons.ts:144): `{ id, fills, strokes }` of each child of the frame.
    fn icon_paints(g: &Graph, frame_id: &JsString) -> Vec<PathPaints> {
        g.get_children(frame_id)
            .into_iter()
            .filter_map(|id| {
                let node = g.node(&id)?;
                Some(PathPaints {
                    id,
                    fills: node.fills.value().cloned().unwrap_or_default(),
                    strokes: node.strokes.value().cloned().unwrap_or_default(),
                })
            })
            .collect()
    }

    /// `recolorIcon(graph, frameId, color)` (render.ts:168).
    fn recolor_icon(g: &mut Graph, frame_id: &JsString, color: &Color) -> R<()> {
        for id in g.get_children(frame_id) {
            let Some(path) = g.node(&id) else { continue };
            let (fills, strokes) = (
                path.fills.value().cloned().unwrap_or_default(),
                path.strokes.value().cloned().unwrap_or_default(),
            );
            let (tint_fill, tint_stroke) = (tints(path, "fill"), tints(path, "stroke"));
            if tint_fill {
                let fills = fills
                    .into_iter()
                    .map(|fill| Fill {
                        color: color.clone(),
                        ..fill
                    })
                    .collect();
                g.update_node(&id, patch(vec![NodeField::Fills(Slot::Value(fills))]))?;
            }
            if tint_stroke {
                let strokes = strokes
                    .into_iter()
                    .map(|stroke| Stroke {
                        color: color.clone(),
                        ..stroke
                    })
                    .collect();
                g.update_node(&id, patch(vec![NodeField::Strokes(Slot::Value(strokes))]))?;
            }
        }
        Ok(())
    }

    pub(super) fn run_icon_act(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::Detach(state) => {
                for (id, entries) in state.iter() {
                    g.update_node(
                        id,
                        patch(vec![NodeField::Plugindata(Slot::Value(entries.clone()))]),
                    )?;
                }
                self.request_render();
                Ok(())
            }
            Act::Paints(state) => {
                for path in state.iter() {
                    g.update_node(
                        &path.id,
                        patch(vec![
                            NodeField::Fills(Slot::Value(path.fills.clone())),
                            NodeField::Strokes(Slot::Value(path.strokes.clone())),
                        ]),
                    )?;
                }
                self.request_render();
                Ok(())
            }
        }
    }

    /// `detachIconFrame(frameId)` (`editor/icons.ts:126`) over `detachIcon`
    /// (`icons/render.ts:148`): plain artwork, one undo step named `Detach icon`.
    pub fn detach_icon(&mut self, g: &mut Graph, frame_id: &JsString) -> R<()> {
        let Some(frame) = g.node(frame_id) else {
            return Ok(());
        };
        if scene_graph::scene::icons::read_icon(frame).is_none() {
            return Ok(());
        }
        let plugin_entries = |g: &Graph| {
            let mut entries: Vec<(JsString, Vec<PluginDataEntry>)> = Vec::new();
            if let Some(frame) = g.node(frame_id)
                && let Some(data) = frame.plugin_data.value()
            {
                entries.push((frame_id.clone(), data.clone()));
            }
            for id in g.get_children(frame_id) {
                if let Some(node) = g.node(&id)
                    && let Some(data) = node.plugin_data.value()
                {
                    entries.push((id, data.clone()));
                }
            }
            entries
        };
        let before = plugin_entries(g);
        scene_graph::scene::icons::detach_icon(g, frame_id)?;
        let after = plugin_entries(g);
        let step = |state: Vec<(JsString, Vec<PluginDataEntry>)>| {
            Program::Run(crate::Act::E7(super::Act::Icon(Act::Detach(Rc::new(
                state,
            )))))
        };
        let entry = self.undo.entry(
            JsString::from("Detach icon"),
            step(after),
            step(before),
            None,
        );
        let marks = self.undo.uses_marks().then(|| g.take_source_marks());
        self.undo.record(entry, marks);
        self.request_render();
        Ok(())
    }

    /// `setIconColor(frameId, color)` (icons.ts:142).
    pub fn set_icon_color(&mut self, g: &mut Graph, frame_id: &JsString, color: &Color) -> R<()> {
        let before = Self::icon_paints(g, frame_id);
        Self::recolor_icon(g, frame_id, color)?;
        let after = Self::icon_paints(g, frame_id);
        let step = |state: Vec<PathPaints>| {
            Program::Run(crate::Act::E7(super::Act::Icon(Act::Paints(Rc::new(
                state,
            )))))
        };
        let entry = self.undo.entry(
            JsString::from("Change icon color"),
            step(after),
            step(before),
            None,
        );
        let marks = self.undo.uses_marks().then(|| g.take_source_marks());
        self.undo.record(entry, marks);
        self.request_render();
        Ok(())
    }
}
