//! The pencil remembers the look its last stroke was given (`pencil.ts`, the `node:updated`
//! listener): the next stroke, and the line shown while it is drawn, wear it.

use std::cell::RefCell;
use std::rc::Rc;

use core_editor::Editor;
use scene_graph::scene::{Graph, NodeEventHandlers};
use scene_graph::types::{JsString, NodePatch};

type Restyles = Rc<RefCell<Vec<(JsString, NodePatch)>>>;

/// The style changes since the editor was last told, from the first pencil press on.
#[derive(Debug, Default)]
pub(super) struct Restyled {
    changes: Option<Restyles>,
}

impl Restyled {
    fn follow(graph: &mut Graph) -> Restyles {
        let changes = Restyles::default();
        let seen = Rc::clone(&changes);
        // The listener lives as long as its graph.
        let _following = graph.on_node_events(NodeEventHandlers {
            updated: Some(Box::new(move |id, patch| {
                let restyles = patch
                    .0
                    .iter()
                    .any(|field| matches!(field.name(), "strokes" | "strokeCap" | "strokeJoin"));
                if restyles {
                    seen.borrow_mut().push((id.clone(), patch.clone()));
                }
            })),
            ..NodeEventHandlers::default()
        });
        changes
    }

    /// A pencil stroke starts: what its forerunner was given counts for it.
    pub(super) fn begin(&mut self, editor: &mut Editor, graph: &mut Graph) {
        if self.changes.is_none() {
            self.changes = Some(Self::follow(graph));
        }
        self.tell(editor, graph);
    }

    /// The stroke is made: the updates that made it are no restyle.
    pub(super) fn made(&self) {
        if let Some(changes) = &self.changes {
            changes.borrow_mut().clear();
        }
    }

    pub(super) fn tell(&self, editor: &mut Editor, graph: &Graph) {
        let Some(changes) = &self.changes else { return };
        for (id, patch) in changes.take() {
            editor.observe_pencil_style_update(graph, &id, &patch);
        }
    }
}
