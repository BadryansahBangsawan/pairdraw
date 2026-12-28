//! `editor/graph-events.ts`, the renderers' half: a canvas keeps the picture of a layer with effects
//! and the paths of a vector, so every change of the document names the layers to draw anew. Each
//! canvas takes the names at its next draw.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use pairdraw_renderer::SkiaState;
use scene_graph::scene::NodeEvent;
use scene_graph::types::{JsString, NodePatch};

#[derive(Default)]
struct Layers {
    /// Another graph took the place of a document's.
    all: bool,
    pictures: HashSet<JsString>,
    paths: HashSet<String>,
    /// Every layer that changed at all, for the kept scene.
    changed: HashSet<JsString>,
}

thread_local! {
    /// The canvases there are. A change goes to each of them, whichever document it shows: an id of
    /// another document costs one drawing.
    static CANVASES: RefCell<Vec<Weak<RefCell<Layers>>>> = const { RefCell::new(Vec::new()) };
}

thread_local! {
    /// How often a layer changed in more than its place, size and paint.
    static CONTENT_CHANGES: Cell<u64> = const { Cell::new(0) };
}

/// A number that stays the same while the layers of every document keep their tree, names, texts,
/// fonts and variables: what a walk of the layers found of these is still true.
pub(crate) fn content_changes() -> u64 {
    CONTENT_CHANGES.get()
}

/// Whether a patch only places, sizes or paints its layer.
fn changes_looks_only(patch: &NodePatch) -> bool {
    patch.0.iter().all(|field| {
        matches!(
            field.name(),
            "x" | "y"
                | "width"
                | "height"
                | "rotation"
                | "flipX"
                | "flipY"
                | "opacity"
                | "cornerRadius"
                | "topLeftRadius"
                | "topRightRadius"
                | "bottomLeftRadius"
                | "bottomRightRadius"
                | "independentCorners"
                // Every step of a resize names how the layer is sized.
                | "primaryAxisSizing"
                | "counterAxisSizing"
                | "layoutGrow"
                | "layoutAlignSelf"
                | "fills"
                | "strokes"
                | "effects"
                | "fillGeometry"
                | "strokeGeometry"
        )
    })
}

fn each_canvas(note: impl Fn(&mut Layers)) {
    CANVASES.with(|canvases| {
        canvases.borrow_mut().retain(|canvas| {
            let Some(layers) = canvas.upgrade() else {
                return false;
            };
            note(&mut layers.borrow_mut());
            true
        });
    });
}

/// `GEOMETRY_CACHE_KEYS`: what a vector's paths follow.
fn changes_paths(patch: &NodePatch) -> bool {
    patch.0.iter().any(|field| {
        matches!(
            field.name(),
            "vectorNetwork" | "cornerRadius" | "fillGeometry" | "strokeGeometry"
        )
    })
}

/// `rendererInvalidationForChanges(changes, { preview: true }).nodePicture`: a layer that only moves
/// keeps its picture while it is dragged.
fn changes_picture(patch: &NodePatch) -> bool {
    patch.0.iter().any(|field| {
        !matches!(
            field.name(),
            "x" | "y" | "rotation" | "flipX" | "flipY" | "parentId"
        )
    })
}

/// A change of a layer (`onNodeUpdated`, `onNodePreviewUpdated`, `onNodeStructureChanged`).
pub(crate) fn note_event(event: &NodeEvent) {
    let (id, picture, paths) = match event {
        NodeEvent::Updated(id, patch) => (Some(id), true, changes_paths(patch)),
        NodeEvent::PreviewUpdated(id, patch) => {
            (Some(id), changes_picture(patch), changes_paths(patch))
        }
        NodeEvent::Created(node) => (node.id.value(), true, false),
        NodeEvent::Deleted(id, _)
        | NodeEvent::Reparented(id, ..)
        | NodeEvent::Reordered(id, ..) => (Some(id), true, false),
    };
    if !matches!(event, NodeEvent::Updated(_, patch) | NodeEvent::PreviewUpdated(_, patch)
        if changes_looks_only(patch))
    {
        CONTENT_CHANGES.set(CONTENT_CHANGES.get() + 1);
    }
    let Some(id) = id else { return };
    each_canvas(|layers| {
        if layers.all {
            return;
        }
        layers.changed.insert(id.clone());
        if picture {
            layers.pictures.insert(id.clone());
        }
        if paths {
            layers.paths.insert(id.spelled());
        }
    });
}

/// A document gets a graph: its ids may name other layers than the ones drawn before.
pub(crate) fn note_other_graph() {
    CONTENT_CHANGES.set(CONTENT_CHANGES.get() + 1);
    each_canvas(|layers| {
        layers.pictures.clear();
        layers.paths.clear();
        layers.changed.clear();
        layers.all = true;
    });
}

/// What one canvas has to draw anew.
pub(crate) struct Stale(Rc<RefCell<Layers>>);

impl Stale {
    pub(crate) fn watch() -> Self {
        let layers = Rc::new(RefCell::new(Layers::default()));
        CANVASES.with(|canvases| canvases.borrow_mut().push(Rc::downgrade(&layers)));
        Stale(layers)
    }

    /// Makes `states` forget the layers named since the last call, and returns every layer that
    /// changed; `None` when the document has another graph.
    pub(crate) fn apply(&self, states: &mut [&mut SkiaState]) -> Option<HashSet<JsString>> {
        let layers = std::mem::take(&mut *self.0.borrow_mut());
        for state in states {
            if layers.all {
                state.forget_all_layers();
            } else {
                state.forget_layers(&layers.pictures, &layers.paths);
            }
        }
        (!layers.all).then_some(layers.changed)
    }
}
