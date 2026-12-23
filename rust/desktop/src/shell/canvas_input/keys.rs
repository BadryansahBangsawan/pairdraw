//! The keys the canvas input reads besides the shortcuts: the modifiers that measure and reach
//! deeper, Space, Escape, the selection keys of `shell/keyboard/actions.ts`, and the list keys
//! while typing (`canvas/text-edit/keyboard.ts`).

use canvas_input::gesture::{GestureDrag, KeyChord};
use canvas_input::paragraphs::{TextNode, change_indentation, toggle_list_type};
use core_editor::canvas_input::Drag;
use scene_graph::types::{JsString, NodeField, NodePatch, Slot, TextListType};
use ui_commands::KeyEvent;

use super::Done;
use crate::App;

/// What a list key does to the paragraphs of the text being typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStep {
    Toggle(TextListType),
    /// Tab nests, Shift+Tab unnests.
    Nest(bool),
}

/// The physical key: on macOS the toolkit names ⌘ Control and ⌃ Meta.
fn modifier_code(code: &str) -> Option<String> {
    let mac = cfg!(target_os = "macos");
    let named = if let Some(side) = code.strip_prefix("Control") {
        format!("{}{side}", if mac { "Meta" } else { "Control" })
    } else if let Some(side) = code.strip_prefix("Meta") {
        format!("{}{side}", if mac { "Control" } else { "Meta" })
    } else if code.starts_with("Alt") {
        code.to_owned()
    } else {
        return None;
    };
    Some(named)
}

/// `ListStep` for a key while typing: ⌘⇧8 bullets, ⌘⇧7 numbers, Tab and Shift+Tab.
pub fn list_step(event: &KeyEvent) -> Option<ListStep> {
    let command = event.meta_key || event.ctrl_key;
    match event.code.as_str() {
        "Digit8" if command && event.shift_key => Some(ListStep::Toggle(TextListType::Unordered)),
        "Digit7" if command && event.shift_key => Some(ListStep::Toggle(TextListType::Ordered)),
        "Tab" if !command => Some(ListStep::Nest(!event.shift_key)),
        _ => None,
    }
}

impl App {
    /// A modifier went down or up: Alt measures, ⌘ and Ctrl reach the deepest layer, also in a
    /// marquee being dragged. Returns whether the canvas shows something else now.
    pub fn modifier_key(&mut self, code: &str, held: bool) -> Done<bool> {
        if code.starts_with("Shift") {
            self.input.shift_held = held;
            return self.connector_key("Shift");
        }
        let Some(code) = modifier_code(code) else {
            return Ok(false);
        };
        self.sync_view();
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        input.tick(editor, graph)?;
        let before = input.hover_shown(editor);
        if held {
            input.gesture.key_down(editor, graph, &code)?;
        } else {
            input.gesture.key_up(editor, graph, &code)?;
        }
        let marquee = matches!(input.gesture.canvas.drag, Some(Drag::Marquee(_)))
            && editor.view.marquee.is_some()
            && !code.starts_with("Alt");
        if marquee && let Some(mut pointer) = input.gesture.last_pointer {
            pointer.meta = input.gesture.meta_held;
            pointer.ctrl = input.gesture.control_held;
            input.gesture.move_to(editor, graph, pointer)?;
        }
        let changed = marquee || before != input.hover_shown(editor);
        self.dirty |= changed;
        let key = code.trim_end_matches("Left").trim_end_matches("Right");
        Ok(self.connector_key(key)? || changed)
    }

    /// Space while layers move keeps them in their parents. Returns whether a move took it.
    pub fn hold_parents(&mut self, held: bool) -> Done<bool> {
        if !self.input.moving() {
            return Ok(false);
        }
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        self.dirty = true;
        if held {
            input.gesture.key_down(editor, graph, "Space")
        } else {
            input.gesture.key_up(editor, graph, "Space")
        }
    }

    /// Escape during a drag that gives way to it (`ESCAPABLE_DRAGS`).
    pub fn escape_drag(&mut self) -> Done<bool> {
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        let taken = if matches!(input.gesture.drag, Some(GestureDrag::Rotate(_))) {
            input.cancel(editor, graph)?;
            true
        } else {
            input.gesture.key_down(editor, graph, "Escape")?
        };
        self.dirty |= taken;
        Ok(taken)
    }

    /// Delete and Backspace take the selected ruler guide before any layer.
    pub fn delete_guide(&mut self, code: &str) -> Done<bool> {
        if self.selected_guide.is_none() {
            return Ok(false);
        }
        self.sync_guide();
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let taken = input.gesture.key_down(editor, document.graph_mut(), code)?;
        if taken {
            self.selected_guide =
                super::overlays::guide_selection(self.input.gesture.guide_selected.as_ref());
            self.dirty = true;
        }
        Ok(taken)
    }

    /// Enter, Shift+Enter, Tab, Shift+Tab and the opacity digits on the selection.
    pub fn selection_key(&mut self, event: &KeyEvent) -> Done<bool> {
        self.sync_view();
        let measurer = self.render.font_host().map(|host| host.install());
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        input.tick(editor, graph)?;
        input.close_lost_path(graph);
        input.text_in();
        let drag = input.gesture.drag_kind();
        let selected = editor.state.selected_ids.clone();
        let chord = KeyChord {
            code: event.code.clone(),
            key: event.key.clone(),
            shift: event.shift_key,
            alt: event.alt_key,
            meta: event.meta_key,
            ctrl: event.ctrl_key,
        };
        let taken = input.gesture.selection_key_down(editor, graph, &chord)?;
        if editor.state.selected_ids != selected {
            input.selection_changed(editor, graph, drag)?;
        }
        input.text_out();
        drop(measurer);
        self.dirty |= taken;
        Ok(taken)
    }

    /// A list key while typing: what was typed becomes its own step first, then the paragraphs
    /// change in another, and typing goes on where it was. Returns whether there was a list or
    /// a text to change.
    pub fn list_key(&mut self, step: ListStep) -> Done<bool> {
        let measurer = self.render.font_host().map(|host| host.install());
        let App {
            document,
            editor,
            input,
            ..
        } = self;
        let graph = document.graph_mut();
        let Some((id, cursor, anchor)) = input
            .text
            .as_ref()
            .map(|text| (text.node_id.clone(), text.cursor, text.anchor))
        else {
            return Ok(false);
        };
        let Some(node) = graph.node(&id) else {
            return Ok(false);
        };
        let number = |field: &scene_graph::types::Field<f64>| field.value().copied().unwrap_or(0.0);
        let text = TextNode {
            id: id.spelled(),
            text: node.text.value().map(JsString::spelled).unwrap_or_default(),
            paragraphs: node.text_paragraphs.value().cloned().unwrap_or_default(),
            list_spacing: number(&node.list_spacing),
            paragraph_spacing: number(&node.paragraph_spacing),
            paragraph_indent: number(&node.paragraph_indent),
        };
        let selection =
            (cursor != anchor).then(|| (cursor.min(anchor) as f64, cursor.max(anchor) as f64));
        let (changes, label, paragraphs) = match step {
            ListStep::Toggle(list) => toggle_list_type(true, selection, cursor as f64, &text, list),
            ListStep::Nest(deeper) => change_indentation(
                true,
                selection,
                cursor as f64,
                &text,
                if deeper { 1.0 } else { -1.0 },
            ),
        };
        if !changes {
            return Ok(false);
        }
        input.commit_text(editor, graph)?;
        editor.update_node_with_undo(
            graph,
            &id,
            &NodePatch(vec![NodeField::Textparagraphs(Slot::Value(paragraphs))]),
            JsString::from(label),
        )?;
        input.start_text_editing(editor, graph, &id);
        if let Some(text) = input.text.as_mut() {
            (text.cursor, text.anchor) = (cursor, anchor);
        }
        drop(measurer);
        self.dirty = true;
        Ok(true)
    }

    /// The guide another part of the app selected or dropped, for the gesture.
    pub(super) fn sync_guide(&mut self) {
        self.input.gesture.guide_selected =
            self.selected_guide
                .as_ref()
                .map(|guide| canvas_input::guide_drags::GuideSelection {
                    owner_id: guide.owner_id.clone(),
                    guide_id: guide.guide_id.clone(),
                });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_key_is_meta_on_macos() {
        let (command, other) = if cfg!(target_os = "macos") {
            ("MetaLeft", "ControlLeft")
        } else {
            ("ControlLeft", "MetaLeft")
        };
        assert_eq!(modifier_code("ControlLeft").as_deref(), Some(command));
        assert_eq!(modifier_code("MetaLeft").as_deref(), Some(other));
        assert_eq!(modifier_code("AltLeft").as_deref(), Some("AltLeft"));
        assert_eq!(modifier_code("KeyA"), None);
    }
}
