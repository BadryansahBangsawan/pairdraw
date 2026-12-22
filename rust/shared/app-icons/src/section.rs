//! `packages/vue/src/controls/icon/use.ts`: the selected icon's state and the guards its actions
//! apply, without the Vue refs or the provider calls.

use core_editor::Editor;
use core_editor::e7::icons::{frame_icon, frame_icon_color, icon_refetch_size, parse_icon_name};
use core_editor::icons::{IconCollection, IconOption};
use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::icons::read_icon;
use scene_graph::types::{Color, JsString};

/// `options` of `useIcon`: each control's value, the icon's drawn one over its set's default.
pub fn options_with_defaults(
    controls: &[IconOption],
    drawn: Option<&JsValue>,
) -> IndexMap<String, JsValue> {
    let mut out = IndexMap::new();
    for control in controls {
        let key = control.key();
        let value = match drawn {
            Some(JsValue::Object(object)) => match object.get(key) {
                Some(JsValue::Undefined) | Some(JsValue::Null) | None => control.default_value(),
                Some(value) => value.clone(),
            },
            _ => control.default_value(),
        };
        out.insert(key.to_owned(), value);
    }
    out
}

/// The selected icon's state (`useIcon`).
#[derive(Clone, Debug, Default)]
pub struct IconSection {
    pub frame_id: Option<JsString>,
    pub name: Option<String>,
    /// The color of the icon's tinted paths; `None` for an icon drawn only in its own colors.
    pub color: Option<Color>,
    /// The selected icon's SVG markup, once fetched.
    pub preview: Option<String>,
    /// The set's name, once the catalogue is in.
    pub set_name: Option<String>,
    /// How icons of the selected icon's set can be drawn, once the catalogue is in.
    pub option_controls: Vec<IconOption>,
    /// The options the selected icon was drawn with, each defaulted.
    pub options: IndexMap<String, JsValue>,
    /// The icon's paths were edited since it was placed.
    pub modified: bool,
    /// A drag in the open color picker is coalescing color steps.
    pub picking: bool,
}

impl IconSection {
    pub fn new() -> Self {
        Self::default()
    }

    fn selected_node(editor: &Editor, g: &Graph) -> Option<scene_graph::types::SceneNode> {
        match editor.selected_nodes(g).as_slice() {
            [node] => Some(node.clone()),
            _ => None,
        }
    }

    /// Recomputes name, color, frame id, modified and options from the selection.
    pub fn sync_selection(&mut self, editor: &Editor, g: &Graph) {
        let node = Self::selected_node(editor, g);
        let name = node
            .as_ref()
            .and_then(read_icon)
            .and_then(|icon| match icon {
                JsValue::Object(object) => match object.get("name") {
                    Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
                    _ => None,
                },
                _ => None,
            });
        self.name = name.clone();
        self.frame_id = if name.is_some() {
            node.as_ref()
                .map(|node| node.id.value().cloned().unwrap_or_default())
        } else {
            None
        };
        self.color = match (&node, &name) {
            (Some(node), Some(_)) => frame_icon_color(g, node),
            _ => None,
        };
        let drawn = node
            .as_ref()
            .and_then(|node| frame_icon(g, &node.id.value().cloned().unwrap_or_default()))
            .and_then(|(_, options)| options);
        self.options = options_with_defaults(&self.option_controls, drawn.as_ref());
        self.modified = match (&node, &name) {
            (Some(node), Some(_)) => g
                .is_icon_modified(node, &mut |a, b| a.cmp(b))
                .unwrap_or(false),
            _ => false,
        };
    }

    /// The `watchImmediate(name, …)` start: resets the preview and set info when the selected
    /// icon changed, and returns the current icon name when one is selected. The caller fetches
    /// its preview and the catalogue, then calls [`finish_watch`].
    pub fn begin_watch(&mut self, editor: &Editor, g: &Graph) -> Option<String> {
        let previous = self.name.clone();
        self.sync_selection(editor, g);
        if self.name != previous {
            self.preview = None;
            self.set_name = None;
            self.option_controls.clear();
            self.options.clear();
        }
        self.name.clone()
    }

    /// The watch's answer: ignored when the selection moved to another icon while it loaded.
    pub fn finish_watch(
        &mut self,
        watched: &str,
        editor: &Editor,
        g: &Graph,
        preview: Option<String>,
        sets: &[IconCollection],
    ) -> bool {
        if self.name.as_deref() != Some(watched) {
            return false;
        }
        let units: Vec<u16> = watched.encode_utf16().collect();
        let end = match units.iter().position(|unit| *unit == u16::from(b':')) {
            Some(colon) => colon,
            None => units.len().saturating_sub(1),
        };
        let prefix_units = &units[..end];
        self.preview = preview;
        let info = sets
            .iter()
            .find(|info| info.prefix.encode_utf16().eq(prefix_units.iter().copied()));
        self.set_name = info.map(|info| info.name.clone());
        self.option_controls = info
            .and_then(|info| info.options.clone())
            .unwrap_or_default();
        self.sync_selection(editor, g);
        true
    }

    /// `reset()` guard: the frame to redraw, when an icon is selected.
    pub fn reset_frame(&self) -> Option<JsString> {
        if self.name.is_some() {
            self.frame_id.clone()
        } else {
            None
        }
    }

    /// `detach()` guard: the frame to detach, when an icon is selected.
    pub fn detach_frame(&self) -> Option<JsString> {
        self.reset_frame()
    }

    /// `swap(next)` guard: the icon name changes to a different name.
    pub fn should_swap(&self, next: &str) -> bool {
        self.name.as_deref().is_some_and(|current| current != next)
    }

    /// `setOption(key, value)` guard: the option differs from the drawn one.
    pub fn should_set_option(&self, key: &str, value: &JsValue) -> bool {
        if self.name.is_none() {
            return false;
        }
        self.options.get(key) != Some(value)
    }

    /// `setColorPicking(open)`.
    pub fn set_color_picking(&mut self, open: bool) {
        self.picking = open;
    }

    /// `setColor`'s coalescing key while a picker drag is open.
    pub fn color_batch_key(&self) -> Option<String> {
        if self.picking {
            self.frame_id
                .as_ref()
                .map(|id| format!("icon-color:{}", String::from_utf16_lossy(&id.0)))
        } else {
            None
        }
    }

    /// `swap`'s fetch options: keeps options only within the same set.
    pub fn swap_options(&self, g: &Graph, next_name: &str) -> Option<JsValue> {
        let frame_id = self.frame_id.as_ref()?;
        let current = frame_icon(g, frame_id)?;
        let same = parse_icon_name(&current.0)?.0 == parse_icon_name(next_name)?.0;
        if same { current.1 } else { None }
    }

    /// The size a reset or swap refetches the icon at.
    pub fn refetch_size(&self, g: &Graph) -> Option<f64> {
        icon_refetch_size(g, self.frame_id.as_ref()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_options_win_and_nullish_values_fall_back_to_defaults() {
        let controls = vec![
            IconOption::Range {
                key: "wght".to_owned(),
                name: "Weight".to_owned(),
                min: 100.0,
                max: 700.0,
                default: 400.0,
                step: 1.0,
            },
            IconOption::Range {
                key: "FILL".to_owned(),
                name: "Fill".to_owned(),
                min: 0.0,
                max: 1.0,
                default: 0.0,
                step: 1.0,
            },
        ];
        let mut drawn = js_value::JsObject::new();
        drawn.insert("wght", JsValue::Number(600.0));
        drawn.insert("FILL", JsValue::Null);
        let options = options_with_defaults(&controls, Some(&JsValue::Object(drawn)));
        assert_eq!(options.get("wght"), Some(&JsValue::Number(600.0)));
        assert_eq!(options.get("FILL"), Some(&JsValue::Number(0.0)));
    }
}
