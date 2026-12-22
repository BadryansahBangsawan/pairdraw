//! `editor/icons.ts`: `insertIcon`, `swapIconGlyph`, `resetIcon`, `setIconOptions`,
//! `detachIconFrame`, `setIconColor`, and `icons/render.ts` `recolorIcon`. Fetching an icon is the
//! caller's: these methods take the already-fetched [`IconData`](super::IconData).

use std::rc::Rc;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::icons::{read_icon, read_icon_tint};
use scene_graph::scene::undo::Program;
use scene_graph::types::{Color, Fill, JsString, NodeField, PluginDataEntry, Slot, Stroke};

use crate::e4::{Subtree, restore_subtree, snapshot_subtree};
use crate::{Act as EditorAct, Editor, R, child_ids, index_of, parent_or, patch, truthy_parent};

/// `ICON_SIZE` (`editor/icons.ts:22`): the size a picked icon is placed at.
pub const ICON_SIZE: f64 = 24.0;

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
    /// `changeIcon`'s `show(snapshot)`: puts the frame's subtree back under its parent.
    ShowIcon(Rc<IconFrameState>),
    /// `pushCreatedSubtreesUndo`'s forward: puts missing roots back.
    RestoreCreated(Rc<Vec<CreatedRoot>>),
    /// `pushCreatedSubtreesUndo`'s inverse: deletes the roots, last first.
    DeleteRoots(Rc<Vec<JsString>>),
}

/// The frame a `changeIcon` snapshot belongs to.
#[derive(Clone, Debug)]
pub struct IconFrameState {
    pub frame_id: JsString,
    pub parent_id: JsString,
    pub index: f64,
    pub subtree: Subtree,
}

/// One root a `pushCreatedSubtreesUndo` step restores.
#[derive(Clone, Debug)]
pub struct CreatedRoot {
    pub root_id: JsString,
    pub parent_id: JsString,
    pub subtree: Subtree,
}

/// `parseIconName(name)`: `prefix:name`, or `None` when the name has no set.
pub fn parse_icon_name(name: &str) -> Option<(&str, &str)> {
    let colon = name.find(':')?;
    if colon == 0 || colon == name.len() - 1 {
        return None;
    }
    Some((&name[..colon], &name[colon + 1..]))
}

/// The icon fields `readIcon` holds: its name and options.
fn icon_name_and_options(icon: &JsValue) -> (Option<String>, Option<JsValue>) {
    let JsValue::Object(entries) = icon else {
        return (None, None);
    };
    let name = entries.get("name").and_then(|value| match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    });
    let options = match entries.get("options") {
        Some(JsValue::Undefined) | None | Some(JsValue::Null) => None,
        Some(value) => Some(value.clone()),
    };
    (name, options)
}

/// The current icon of a frame: its `prefix:name` and options.
pub fn frame_icon(g: &Graph, frame_id: &JsString) -> Option<(String, Option<JsValue>)> {
    let frame = g.node(frame_id)?;
    let icon = read_icon(frame)?;
    let (name, options) = icon_name_and_options(&icon);
    name.map(|name| (name, options))
}

/// `{ ...base, ...over }` for option objects, in JS property order.
pub fn merge_icon_options(base: Option<&JsValue>, over: &JsValue) -> JsValue {
    let mut out = JsObject::new();
    if let Some(JsValue::Object(entries)) = base {
        for (key, value) in entries.iter() {
            out.insert(key, value.clone());
        }
    }
    if let JsValue::Object(entries) = over {
        for (key, value) in entries.iter() {
            out.insert(key, value.clone());
        }
    }
    JsValue::Object(out)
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
            Act::ShowIcon(state) => {
                if let Some(root) = state.subtree.0.get(&state.frame_id) {
                    if g.node(&state.frame_id).is_some() {
                        g.delete_node(&state.frame_id)?;
                    }
                    restore_subtree(g, root, &state.parent_id, &state.subtree)?;
                    if state.index != -1.0 {
                        g.insert_child_at(&state.frame_id, &state.parent_id, state.index)?;
                    }
                }
                self.request_render();
                Ok(())
            }
            Act::RestoreCreated(roots) => {
                for root in roots.iter() {
                    if g.node(&root.root_id).is_some() {
                        continue;
                    }
                    let Some(snapshot) = root.subtree.0.get(&root.root_id) else {
                        continue;
                    };
                    restore_subtree(g, snapshot, &root.parent_id, &root.subtree)?;
                    self.run_layout_for_node(g, &root.root_id)?;
                }
                self.request_render();
                Ok(())
            }
            Act::DeleteRoots(ids) => {
                for id in ids.iter().rev() {
                    if g.node(id).is_some() {
                        g.delete_node(id)?;
                    }
                }
                self.request_render();
                Ok(())
            }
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

    /// `changeIcon(label, frameId, change)` (`editor/icons.ts:33`): runs `change` on the icon
    /// frame undoably, putting back the subtree it had before.
    fn change_icon(
        &mut self,
        g: &mut Graph,
        label: &str,
        frame_id: &JsString,
        change: impl FnOnce(&mut Graph, &JsString) -> R<()>,
    ) -> R<()> {
        let Some(frame) = g.node(frame_id).cloned() else {
            return Ok(());
        };
        let Some(parent_id) = truthy_parent(&frame).cloned() else {
            return Ok(());
        };
        let index = g
            .node(&parent_id)
            .map_or(-1.0, |parent| index_of(child_ids(parent), frame_id));
        let before = snapshot_subtree(g, frame_id);
        change(g, frame_id)?;
        let after = snapshot_subtree(g, frame_id);
        let step = |state: IconFrameState| {
            Program::Run(EditorAct::E7(super::Act::Icon(Act::ShowIcon(Rc::new(
                state,
            )))))
        };
        let state = |subtree: Subtree| IconFrameState {
            frame_id: frame_id.clone(),
            parent_id: parent_id.clone(),
            index,
            subtree,
        };
        let label = JsString::from(label);
        self.push(g, &label, step(state(after)), step(state(before)));
        self.request_render();
        Ok(())
    }

    /// `drawIcon(label, frameId, name, options)` (`editor/icons.ts:67`) with the icon already
    /// fetched: draws it afresh in the icon frame `frame_id` as one undo step `label`.
    pub fn draw_icon(
        &mut self,
        g: &mut Graph,
        label: &str,
        frame_id: &JsString,
        icon: &super::IconData,
    ) -> R<()> {
        let Some(frame) = g.node(frame_id) else {
            return Ok(());
        };
        if read_icon(frame).is_none() {
            return Ok(());
        }
        self.change_icon(g, label, frame_id, |g, frame_id| {
            super::icon_render::swap_icon(g, frame_id, icon)
        })
    }

    /// `insertIcon(name, color)` (`editor/icons.ts:57`) with the icon already fetched: places it
    /// at the middle of the view, in the entered container or the page, and selects it. One undo
    /// step named `Insert icon`.
    pub fn insert_icon(
        &mut self,
        g: &mut Graph,
        icon: &super::IconData,
        color: &Color,
    ) -> R<Option<JsString>> {
        if icon.paths.is_empty() {
            return Err(format!(
                "Error: Icon \"{}:{}\" not found",
                icon.prefix, icon.name
            ));
        }
        let parent_id = self
            .state
            .entered_container_id
            .clone()
            .unwrap_or_else(|| self.state.current_page_id.clone());
        let (width, height) = self.viewport_size;
        let (origin_x, origin_y) = if parent_id == self.state.current_page_id {
            (0.0, 0.0)
        } else {
            g.get_absolute_position(&parent_id)
        };
        let place = &self.view.place;
        let x = (width / 2.0 - place.pan_x) / place.zoom - origin_x - ICON_SIZE / 2.0;
        let y = (height / 2.0 - place.pan_y) / place.zoom - origin_y - ICON_SIZE / 2.0;
        let overrides = patch(vec![
            NodeField::X(Slot::Value(crate::e11::rpc::js_round(x))),
            NodeField::Y(Slot::Value(crate::e11::rpc::js_round(y))),
        ]);
        let previous_selection = self.state.selected_ids.clone();
        let frame_id = super::icon_render::place_icon(
            g, &parent_id, icon, ICON_SIZE, color, &overrides, true,
        )?;
        let subtree = snapshot_subtree(g, &frame_id);
        let parent = subtree
            .0
            .get(&frame_id)
            .map_or_else(|| parent_id.clone(), |root| parent_or(root, &parent_id));
        let restored = vec![CreatedRoot {
            root_id: frame_id.clone(),
            parent_id: parent,
            subtree,
        }];
        let forward = Program::Seq(vec![
            Program::Run(EditorAct::E7(super::Act::Icon(Act::RestoreCreated(
                Rc::new(restored),
            )))),
            Program::Run(EditorAct::Select(vec![frame_id.clone()])),
        ]);
        let inverse = Program::Seq(vec![
            Program::Run(EditorAct::E7(super::Act::Icon(Act::DeleteRoots(Rc::new(
                vec![frame_id.clone()],
            ))))),
            Program::Run(EditorAct::Select(previous_selection)),
        ]);
        let label = JsString::from("Insert icon");
        self.push(g, &label, forward, inverse);
        self.set_selected_ids(vec![frame_id.clone()]);
        self.request_render();
        Ok(Some(frame_id))
    }

    /// Options a provider fetch for `next_name` should use when swapping `frame_id`: the current
    /// icon's options when both names are in the same set, otherwise none.
    pub fn swap_icon_options(
        &self,
        g: &Graph,
        frame_id: &JsString,
        next_name: &str,
    ) -> Option<JsValue> {
        let (current, options) = frame_icon(g, frame_id)?;
        let current_prefix = parse_icon_name(&current)?.0;
        let next_prefix = parse_icon_name(next_name)?.0;
        (current_prefix == next_prefix).then_some(options).flatten()
    }

    /// The options `frame_id`'s icon was drawn with, for fetching it afresh.
    pub fn icon_options(&self, g: &Graph, frame_id: &JsString) -> Option<JsValue> {
        frame_icon(g, frame_id)?.1
    }

    /// The options a `setIconOptions` fetch should use: the icon's own options with `options` set
    /// over them.
    pub fn merged_icon_options(
        &self,
        g: &Graph,
        frame_id: &JsString,
        options: &JsValue,
    ) -> Option<JsValue> {
        let (_, current) = frame_icon(g, frame_id)?;
        Some(merge_icon_options(current.as_ref(), options))
    }

    /// `swapIconGlyph(frameId, name)` (`editor/icons.ts:97`) with the icon already fetched (fetch
    /// it with [`Editor::swap_icon_options`]): one undo step `Swap icon`.
    pub fn swap_icon_glyph(
        &mut self,
        g: &mut Graph,
        frame_id: &JsString,
        icon: &super::IconData,
    ) -> R<()> {
        self.draw_icon(g, "Swap icon", frame_id, icon)
    }

    /// `resetIcon(frameId)` (`editor/icons.ts:106`) with the icon fetched afresh (fetch it with
    /// [`Editor::icon_options`]): one undo step `Reset icon`.
    pub fn reset_icon(
        &mut self,
        g: &mut Graph,
        frame_id: &JsString,
        icon: &super::IconData,
    ) -> R<()> {
        self.draw_icon(g, "Reset icon", frame_id, icon)
    }

    /// `setIconOptions(frameId, options)` (`editor/icons.ts:117`) with the icon fetched with
    /// [`Editor::merged_icon_options`]: one undo step `Change icon options`.
    pub fn set_icon_options(
        &mut self,
        g: &mut Graph,
        frame_id: &JsString,
        icon: &super::IconData,
    ) -> R<()> {
        self.draw_icon(g, "Change icon options", frame_id, icon)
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

/// `iconColor(graph, frame)`: the color an icon's tinted paths have, or `None` when none takes it.
pub fn frame_icon_color(g: &Graph, frame: &scene_graph::types::SceneNode) -> Option<Color> {
    super::icon_render::icon_color(g, frame)
}

/// The size `resetIcon` / `swapIconGlyph` refetch an icon at: `Math.min(width, height)`.
pub fn icon_refetch_size(g: &Graph, frame_id: &JsString) -> Option<f64> {
    let frame = g.node(frame_id)?;
    let width = frame.width.value().copied().unwrap_or(f64::NAN);
    let height = frame.height.value().copied().unwrap_or(f64::NAN);
    Some(if width.is_nan() || height.is_nan() {
        f64::NAN
    } else if width < height {
        width
    } else {
        height
    })
}
