//! Node-event subscriptions on the graph for plain Rust callers (`Graph.onNodeEvents`,
//! `scene-graph/src/events.ts`): the handlers a caller lends to the graph, and the handle that
//! removes them again.

use std::cell::RefCell;
use std::rc::Rc;

use crate::types::{JsString, NodePatch, SceneNode};

use super::NodeEvent;

/// `node:created` handler.
pub type CreatedHandler = Box<dyn FnMut(&SceneNode)>;
/// `node:updated` and `node:previewUpdated` handler.
pub type UpdatedHandler = Box<dyn FnMut(&JsString, &NodePatch)>;
/// `node:deleted` handler; the parent is `None` where TS gives `null`.
pub type DeletedHandler = Box<dyn FnMut(&JsString, Option<&JsString>)>;
/// `node:reparented` handler; the old parent is `None` where TS gives `null`.
pub type ReparentedHandler = Box<dyn FnMut(&JsString, Option<&JsString>, &JsString)>;
/// `node:reordered` handler; the previous parent is `None` where TS gives `null`.
pub type ReorderedHandler = Box<dyn FnMut(&JsString, &JsString, f64, Option<&JsString>)>;

/// The handlers of one `Graph::on_node_events` subscription, as TS's `SceneGraphEventHandlers`.
/// Each field is optional; a missing one ignores its event.
#[derive(Default)]
pub struct NodeEventHandlers {
    /// `node:created`.
    pub created: Option<CreatedHandler>,
    /// `node:updated`.
    pub updated: Option<UpdatedHandler>,
    /// `node:previewUpdated`.
    pub preview_updated: Option<UpdatedHandler>,
    /// `node:deleted`.
    pub deleted: Option<DeletedHandler>,
    /// `node:reparented`.
    pub reparented: Option<ReparentedHandler>,
    /// `node:reordered`.
    pub reordered: Option<ReorderedHandler>,
}

impl NodeEventHandlers {
    /// Delivers one node event to the matching handler.
    pub(super) fn dispatch(&mut self, event: &NodeEvent) {
        match event {
            NodeEvent::Created(node) => {
                if let Some(handler) = &mut self.created {
                    handler(node);
                }
            }
            NodeEvent::Updated(id, changes) => {
                if let Some(handler) = &mut self.updated {
                    handler(id, changes);
                }
            }
            NodeEvent::PreviewUpdated(id, changes) => {
                if let Some(handler) = &mut self.preview_updated {
                    handler(id, changes);
                }
            }
            NodeEvent::Deleted(id, parent) => {
                if let Some(handler) = &mut self.deleted {
                    handler(id, parent.value().and_then(|p| p.as_ref()));
                }
            }
            NodeEvent::Reparented(id, old_parent, new_parent) => {
                if let Some(handler) = &mut self.reparented {
                    handler(id, old_parent.value().and_then(|p| p.as_ref()), new_parent);
                }
            }
            NodeEvent::Reordered(id, parent, index, previous_parent) => {
                if let Some(handler) = &mut self.reordered {
                    handler(
                        id,
                        parent,
                        *index,
                        previous_parent.value().and_then(|p| p.as_ref()),
                    );
                }
            }
        }
    }
}

type Subscriber = (u64, Rc<RefCell<Option<NodeEventHandlers>>>);
pub(super) type Registry = Rc<RefCell<Vec<Subscriber>>>;

/// The one subscription `Graph::on_node_events` added; [`NodeEventSubscription::unsubscribe`]
/// removes it, as the function TS's `onNodeEvents` returns does.
pub struct NodeEventSubscription {
    subscribers: Registry,
    handlers: Rc<RefCell<Option<NodeEventHandlers>>>,
    id: u64,
}

impl NodeEventSubscription {
    pub(super) fn new(
        subscribers: Registry,
        handlers: Rc<RefCell<Option<NodeEventHandlers>>>,
        id: u64,
    ) -> Self {
        NodeEventSubscription {
            subscribers,
            handlers,
            id,
        }
    }

    /// Stops this subscription's handlers from receiving node events.
    pub fn unsubscribe(self) {
        *self.handlers.borrow_mut() = None;
        self.subscribers
            .borrow_mut()
            .retain(|(id, _)| *id != self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Graph, IdGen, NodeEvent};
    use crate::types::{Field, NodeField, Slot};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn graph() -> Graph {
        let mut next = 0u64;
        let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            next += 1;
            format!("0:{next}")
        }));
        Graph::new(ids).expect("graph")
    }

    #[test]
    fn node_event_subscription_receives_and_unsubscribes() {
        let mut g = graph();
        let page = g.get_pages(false)[0].clone();
        let seen: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let created_seen = Rc::clone(&seen);
        let updated_seen = Rc::clone(&seen);
        let deleted_seen = Rc::clone(&seen);
        let stop = g.on_node_events(NodeEventHandlers {
            created: Some(Box::new(move |node| {
                created_seen.borrow_mut().push(format!(
                    "created {}",
                    node.id.value().cloned().unwrap_or_default().spelled()
                ));
            })),
            updated: Some(Box::new(move |id, _| {
                updated_seen
                    .borrow_mut()
                    .push(format!("updated {}", id.spelled()));
            })),
            deleted: Some(Box::new(move |id, _| {
                deleted_seen
                    .borrow_mut()
                    .push(format!("deleted {}", id.spelled()));
            })),
            ..NodeEventHandlers::default()
        });
        let id = g
            .create_node("RECTANGLE", &page, &NodePatch::default())
            .expect("create");
        g.update_node(&id, NodePatch(vec![NodeField::X(Slot::Value(1.0))]))
            .expect("update");
        g.delete_node(&id).expect("delete");
        stop.unsubscribe();
        let _ = g.create_node("RECTANGLE", &page, &NodePatch::default());
        let seen = seen.borrow().clone();
        assert_eq!(seen.len(), 3, "{seen:?}");
        assert!(seen[0].starts_with("created 0:"), "{seen:?}");
        assert!(seen[1].starts_with("updated 0:"), "{seen:?}");
        assert!(seen[2].starts_with("deleted 0:"), "{seen:?}");
    }

    #[test]
    fn node_event_handlers_see_null_parents_as_none() {
        let mut handlers = NodeEventHandlers {
            deleted: Some(Box::new(|_, parent| {
                assert!(parent.is_none());
            })),
            ..NodeEventHandlers::default()
        };
        handlers.dispatch(&NodeEvent::Deleted(
            JsString::from("0:3"),
            Field::Value(None),
        ));
    }
}
