//! The colour picker on a variable's value: it edits the document through `updateVariableValue`,
//! and one colour choice is one undo step however far it is dragged.

use scene_graph::scene::variables::VarValue;
use scene_graph::types::{Color, JsString};
use slint::ComponentHandle as _;

use super::{Shell, js_str, random_id};
use crate::{App, Vars};

/// A picker target that names a variable's value: `variable:<mode>|<variable>|<session>`. The
/// steps of one choice share the session, so they undo together.
pub(in crate::shell) const TARGET: &str = "variable:";

fn parts(target: &str) -> Option<(&str, &str, &str)> {
    let (mode, rest) = target.strip_prefix(TARGET)?.split_once('|')?;
    let (id, session) = rest.split_once('|')?;
    Some((mode, id, session))
}

/// The colour a variable target holds; `None` for the targets of the properties panel.
pub(in crate::shell) fn variable_color(app: &App, target: &str) -> Option<Color> {
    let (mode, id, _) = parts(target)?;
    match app
        .document
        .graph()
        .vars()
        .variables()
        .get(&js_str(id))?
        .values_by_mode
        .get(mode)?
    {
        VarValue::Color(color) => Some(color.clone()),
        _ => None,
    }
}

pub(in crate::shell) fn is_variable_target(target: &str) -> bool {
    target.starts_with(TARGET)
}

/// Sets a variable target's colour.
pub(in crate::shell) fn set_variable_color(
    app: &mut App,
    target: &str,
    color: &Color,
) -> Result<(), String> {
    let Some((mode, id, session)) = parts(target) else {
        return Ok(());
    };
    let App {
        document, editor, ..
    } = app;
    editor.update_variable_value(
        document.graph_mut(),
        &js_str(id),
        &js_str(mode),
        VarValue::Color(color.clone()),
        Some(JsString::from(session)),
    )
}

impl Shell {
    pub(super) fn color_target_is_variable(&self) -> bool {
        self.panels_picker_target()
            .is_some_and(|target| is_variable_target(&target))
    }

    pub(super) fn pick_variable_color(&mut self, mode: &str) {
        let Some(window) = self.window() else { return };
        if self.color_target_is_variable() {
            self.picker_close();
            return;
        }
        let id = self.edited_id();
        let session = random_id(&format!("variable-color:{id}"));
        let y = window.global::<Vars>().get_color_y();
        self.open_color(&format!("{TARGET}{mode}|{id}|{session}"), y);
    }
}
