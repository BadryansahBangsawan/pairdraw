//! Editing a vector's path on the canvas (`src/app/editor/vector`, `shell/keyboard/node-edit.ts`):
//! the keys, undo and alignment that go to the open path instead of the layer, and what the
//! renderer draws of it.

use canvas_input::vector_engine::{self, NodeEditState};
use canvas_input::vector_gesture;
use pairdraw_renderer::overlays::state::{NodeEditState as DrawnPath, PenSegment, Vec2};
use scene_graph::scene::Graph;
use scene_graph::types::{KeyOrder, VectorRegion, WindingRule};
use serde_json::Value;
use ui_commands::KeyEvent;
use ui_commands::NudgePreferences;

use super::{Done, Input};
use crate::App;

fn number(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn index(value: &Value, key: &str) -> usize {
    value
        .get(key)
        .and_then(Value::as_f64)
        .map_or(0, |index| index as usize)
}

fn point(value: Option<&Value>) -> Vec2 {
    let at = |key| value.map_or(0.0, |value| number(value, key));
    Vec2 {
        x: at("x"),
        y: at("y"),
    }
}

fn region(value: &Value) -> Option<VectorRegion> {
    let rule: Vec<u16> = value.get("windingRule")?.as_str()?.encode_utf16().collect();
    let loops = value.get("loops")?.as_array()?;
    Some(VectorRegion {
        loops: loops
            .iter()
            .map(|one| {
                one.as_array()
                    .map(|segments| segments.iter().filter_map(Value::as_f64).collect())
                    .unwrap_or_default()
            })
            .collect(),
        winding_rule: WindingRule::from_units(&rule)?,
        key_order: KeyOrder::default(),
    })
}

/// The open path as the renderer takes it (`pipeline.ts` `nodeEditState`).
fn drawn(path: &NodeEditState, tool: &str) -> DrawnPath {
    DrawnPath {
        node_id: path.node_id.clone(),
        vertices: path.vertices.iter().map(|v| point(Some(v))).collect(),
        vertex_corner_radii: path
            .vertices
            .iter()
            .map(|v| v.get("cornerRadius").and_then(Value::as_f64))
            .collect(),
        segments: path
            .segments
            .iter()
            .map(|segment| PenSegment {
                start: index(segment, "start"),
                end: index(segment, "end"),
                tangent_start: point(segment.get("tangentStart")),
                tangent_end: point(segment.get("tangentEnd")),
            })
            .collect(),
        regions: path.regions.iter().filter_map(region).collect(),
        selected_vertex_indices: path.selected_vertices.iter().copied().collect(),
        selected_segment_indices: path.selected_segments.iter().copied().collect(),
        selected_handles: path.selected_handles.iter().copied().collect(),
        hovered_handle_info: path.hovered_handle.clone(),
        hovered_region: path.hovered_region,
        selected_regions: path.selected_regions.iter().copied().collect(),
        cut_tool: path.cut_tool,
        points_transformable: tool == "SELECT",
        transform_box: path
            .transform_box
            .iter()
            .flatten()
            .map(|&(x, y)| Vec2 { x, y })
            .collect(),
    }
}

impl Input {
    /// The path being edited, while its layer is in the document.
    pub fn open_path(&self, graph: &Graph) -> Option<&NodeEditState> {
        self.gesture
            .node_edit
            .as_ref()
            .filter(|path| graph.node(&path.node_id).is_some())
    }

    /// A path whose layer is gone, by a script, a panel or another person, has nothing to edit.
    pub(super) fn close_lost_path(&mut self, graph: &Graph) {
        if self.gesture.node_edit.is_some() && self.open_path(graph).is_none() {
            self.gesture.node_edit = None;
            self.gesture.guide_guides.clear();
        }
    }
}

impl App {
    pub(super) fn drawn_path(&self) -> Option<DrawnPath> {
        self.input
            .open_path(self.document.graph())
            .map(|path| drawn(path, self.editor.view.active_tool))
    }

    pub fn path_open(&self) -> bool {
        self.input.open_path(self.document.graph()).is_some()
    }

    /// `runNodeEditKey`: X takes and drops the cut tool, Escape drops it, ⌘J joins two ends, the
    /// arrows move the selected points. Returns whether the key was the path's.
    pub fn path_key(&mut self, event: &KeyEvent, nudge: NudgePreferences) -> Done<bool> {
        if self.input.text.is_some() || !self.path_open() {
            return Ok(false);
        }
        let App { editor, input, .. } = self;
        let Some(path) = input.gesture.node_edit.as_mut() else {
            return Ok(false);
        };
        let command = event.meta_key || event.ctrl_key;
        let code = event.code.as_str();
        if command || event.alt_key {
            let join = command && !event.alt_key && !event.shift_key && code == "KeyJ";
            if join && vector_engine::join_selected_endpoints(path, editor.view.place.zoom) {
                self.dirty = true;
            }
            return Ok(join);
        }
        let step = if event.shift_key {
            nudge.large
        } else {
            nudge.small
        };
        let taken = match code {
            "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" => {
                let (dx, dy) = match code {
                    "ArrowUp" => (0.0, -step),
                    "ArrowDown" => (0.0, step),
                    "ArrowLeft" => (-step, 0.0),
                    _ => (step, 0.0),
                };
                // The repeats of a held key join its first press in one step.
                vector_engine::nudge_selected(path, dx, dy, !event.repeat);
                true
            }
            "KeyX" if !event.shift_key => {
                let on = !path.cut_tool;
                vector_engine::set_cut_tool(editor, path, on);
                true
            }
            "Escape" if !event.shift_key && path.cut_tool => {
                vector_engine::set_cut_tool(editor, path, false);
                true
            }
            _ => false,
        };
        self.dirty |= taken;
        Ok(taken)
    }

    /// A tool key puts the cut tool down.
    pub fn drop_cut_tool(&mut self) {
        if let Some(path) = self.input.gesture.node_edit.as_mut() {
            path.cut_tool = false;
        }
    }

    /// `smartDelete`: the selected points, segments or handles go before any layer; with Alt the
    /// path breaks at the selected point. Returns whether a part was selected.
    pub fn delete_path_part(&mut self, break_open: bool) -> Done<bool> {
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        input.close_lost_path(graph);
        let Some(path) = input.gesture.node_edit.as_mut() else {
            return Ok(false);
        };
        if path.selected_vertices.is_empty()
            && path.selected_segments.is_empty()
            && path.selected_handles.is_empty()
        {
            return Ok(false);
        }
        self.dirty = true;
        if break_open {
            vector_engine::break_at_vertex(path);
        } else if vector_engine::delete_selected(editor, graph, path)? {
            input.gesture.node_edit = None;
        }
        Ok(true)
    }

    /// Undo and redo inside the open path. Returns whether there is one.
    pub fn undo_path(&mut self, redo: bool) -> bool {
        self.input.close_lost_path(self.document.graph());
        let App { editor, input, .. } = self;
        let Some(path) = input.gesture.node_edit.as_mut() else {
            return false;
        };
        if redo {
            vector_engine::redo(path, editor);
        } else {
            vector_engine::undo(path, editor);
        }
        self.dirty = true;
        true
    }

    /// The Position panel's alignment, for two or more selected points of the open path.
    pub fn align_path(&mut self, axis: &str, edge: &str) -> bool {
        self.input.close_lost_path(self.document.graph());
        let App { editor, input, .. } = self;
        let points = input
            .gesture
            .node_edit
            .as_ref()
            .map_or(0, |path| path.selected_vertices.len());
        if points < 2 {
            return false;
        }
        input.gesture.node_edit_align(editor, axis, edge);
        self.dirty = true;
        true
    }

    /// Text being typed, a path being drawn or edited and a run of arrow keys become the undo
    /// steps they would once done.
    pub(crate) fn settle(&mut self) -> Done<()> {
        self.commit_text()?;
        self.finish_path()?;
        let _measurer = self.render.font_host().map(|host| host.install());
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        if editor.pen_active() {
            input.finish_pen(editor, graph, false)?;
        }
        editor.flush_nudge(graph)
    }

    /// The nudges still waiting for their pause become one undo step now, before what comes next
    /// changes the document.
    pub(crate) fn end_nudges(&mut self) -> Done<()> {
        let steps = self.editor.undo.changes();
        self.editor.flush_nudge(self.document.graph_mut())?;
        if self.editor.undo.changes() != steps {
            self.catch_up();
        }
        Ok(())
    }

    /// Escape: the path is done, its changes one undo step. Returns whether one was open.
    pub fn finish_path(&mut self) -> Done<bool> {
        let measurer = self.render.font_host().map(|host| host.install());
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        input.close_lost_path(graph);
        input.gesture.guide_guides.clear();
        let taken = vector_gesture::escape(&mut input.gesture, editor, graph)?;
        drop(measurer);
        self.dirty |= taken;
        Ok(taken)
    }
}
