//! What a drop in a reorderable list does (`useFlatReorderDrag.ts`): paints and effects move in
//! their property list, component properties and variables through the engine's own commands.

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::types::JsString;
use slint::ComponentHandle as _;

use super::Shell;
use crate::{App, MainWindow, Reorder};

/// `getReorderDestinationIndex` (`@atlaskit/pragmatic-drag-and-drop-hitbox`): the index the row at
/// `start` ends at when it is dropped before or after the row at `target`.
pub fn destination_index(start: usize, target: usize, before: bool) -> usize {
    if start == target {
        start
    } else if start < target {
        if before { target - 1 } else { target }
    } else if before {
        target
    } else {
        target + 1
    }
}

impl Shell {
    fn reorder_dropped(&mut self, list: &str, source: &str, target: &str, before: bool) {
        match list {
            "property" => self.reorder_property(source, target, before),
            "variable" => self.reorder_variable(source, target, before),
            _ => {
                if let (Ok(from), Ok(over)) = (source.parse(), target.parse()) {
                    let to = destination_index(from, over, before);
                    if to != from {
                        self.design_action(&format!("{list}-move:{from}:{to}"));
                    }
                }
            }
        }
    }

    fn reorder_property(&mut self, source: &str, target: &str, before: bool) {
        if let Some(app) = self.app() {
            let mut app = app.borrow_mut();
            let App {
                document, editor, ..
            } = &mut *app;
            let Some(owner) = editor.state.selected_ids.first().cloned() else {
                return;
            };
            // The rows `move` counts: every property but slots.
            let ids: Vec<JsString> = document
                .graph()
                .node(&owner)
                .and_then(|node| node.component_property_definitions.value())
                .map(|definitions| {
                    definitions
                        .iter()
                        .filter(|definition| definition.type_.as_str() != "SLOT")
                        .map(|definition| definition.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            let source = JsString::from(source);
            let target = JsString::from(target);
            let (Some(from), Some(over)) = (
                ids.iter().position(|id| *id == source),
                ids.iter().position(|id| *id == target),
            ) else {
                return;
            };
            let to = destination_index(from, over, before);
            if to == from {
                return;
            }
            let _ =
                editor.move_component_property(document.graph_mut(), &owner, &source, to as f64);
            app.dirty = true;
        }
        self.after_panel_edit();
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    window
        .global::<Reorder>()
        .on_dropped(move |list, source, target, before| {
            if let Some(shell) = weak.upgrade()
                && let Ok(mut shell) = shell.try_borrow_mut()
            {
                shell.reorder_dropped(&list, &source, &target, before);
            }
        });
}

#[cfg(test)]
mod tests {
    use app_design_extras::tokens::model::reordered_variable_ids;

    use super::destination_index;

    /// Every start, target and edge of a list of four, from the package's own function.
    #[test]
    fn destination_matches_the_drag_library() {
        for (start, target, before, expected) in DESTINATIONS {
            assert_eq!(
                destination_index(start, target, before),
                expected,
                "{start} over {target}, before: {before}"
            );
        }
    }

    #[test]
    fn hidden_rows_keep_their_places() {
        let ids = |text: &str| -> Vec<String> { text.split(' ').map(str::to_owned).collect() };
        let order = ids("a b c d e");
        let visible = ids("a c e");
        assert_eq!(
            reordered_variable_ids(&order, &visible, "a", 2),
            ids("c b e d a")
        );
        assert_eq!(
            reordered_variable_ids(&order, &visible, "e", 0),
            ids("e b a d c")
        );
    }

    #[rustfmt::skip]
    const DESTINATIONS: [(usize, usize, bool, usize); 32] = [(0, 0, true, 0),(0, 0, false, 0),(0, 1, true, 0),(0, 1, false, 1),(0, 2, true, 1),(0, 2, false, 2),(0, 3, true, 2),(0, 3, false, 3),(1, 0, true, 0),(1, 0, false, 1),(1, 1, true, 1),(1, 1, false, 1),(1, 2, true, 1),(1, 2, false, 2),(1, 3, true, 2),(1, 3, false, 3),(2, 0, true, 0),(2, 0, false, 1),(2, 1, true, 1),(2, 1, false, 2),(2, 2, true, 2),(2, 2, false, 2),(2, 3, true, 2),(2, 3, false, 3),(3, 0, true, 0),(3, 0, false, 1),(3, 1, true, 1),(3, 1, false, 2),(3, 2, true, 2),(3, 2, false, 3),(3, 3, true, 3),(3, 3, false, 3),];
}
