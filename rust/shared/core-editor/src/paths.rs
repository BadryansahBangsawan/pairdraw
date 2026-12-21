//! The path operations a host with a renderer and loaded fonts provides (`ctx.getRenderer()` in
//! TS): Flatten, Outline stroke, the boolean source check and the boolean fit measure draw through
//! Skia, which this crate does not link.
//!
//! A host installs an implementation the way `core_text::measure` installs the font host. With
//! none installed the commands keep the headless behaviour: `flattenSelected`,
//! `outlineTextSelected` and `outlineStrokeSelected` run their checks and change nothing, as TS
//! does when `getRenderer()` is null.

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::types::{NodePatch, SceneNode};

use crate::R;

/// A layer an outline makes in place of another: its kind, its own fields, and the vector
/// children a text outline's group holds (empty for anything else).
#[derive(Clone, Debug)]
pub struct MadeNode {
    pub kind: String,
    pub props: NodePatch,
    pub children: Vec<NodePatch>,
}

/// What Outline stroke turns a layer into: its fill as a shape of its own, when it has one, under
/// its stroke (`OutlinedLayer`).
#[derive(Clone, Debug)]
pub struct OutlinedLayer {
    pub fill: Option<MadeNode>,
    pub stroke: MadeNode,
}

/// The path operations a renderer-backed host provides.
pub trait PathBackend {
    /// `getTextOutlineSupport(node).supported`: whether the loaded fonts can outline this layer.
    fn text_outline_supported(&self, node: &SceneNode) -> bool;
    /// `canMakeBooleanSourceNode(node, graph)`: every visible descendant gives a shape.
    fn can_make_boolean_source_node(&self, graph: &Graph, node: &SceneNode) -> R<bool>;
    /// `flattenLayerToVectorProps`: one layer's own outline with its appearance.
    fn flatten_layer(&self, graph: &Graph, node: &SceneNode) -> Option<NodePatch>;
    /// `flattenNodesToVectorProps`: several layers' silhouette.
    fn flatten_nodes(&self, graph: &Graph, nodes: &[SceneNode]) -> Option<NodePatch>;
    /// `canOutlineStroke(node)`.
    fn can_outline_stroke(&self, node: &SceneNode) -> bool;
    /// `outlineStrokeLayer`: the pieces replacing the layer, or none when its stroke covers
    /// nothing.
    fn outline_stroke(&self, graph: &Graph, node: &SceneNode) -> Option<OutlinedLayer>;
    /// `layersToOutline`: the selected layers, and inside a selected container every stroked
    /// layer it holds.
    fn layers_to_outline(&self, graph: &Graph, selected: &[SceneNode]) -> Vec<SceneNode>;
    /// `booleanResultBounds`: the tight box of a boolean's result in its parent's space.
    fn boolean_result_bounds(&self, graph: &Graph, node: &SceneNode) -> Option<Bounds>;
}

thread_local! {
    /// `installedMeasurers`' counterpart: the backends hosts installed, the last one taking over.
    static INSTALLED: RefCell<Vec<Rc<dyn PathBackend>>> = const { RefCell::new(Vec::new()) };
}

/// The backend installed now, as `getRenderer()` gives the TS editor's one.
pub fn current() -> Option<Rc<dyn PathBackend>> {
    INSTALLED.with(|installed| installed.borrow().last().cloned())
}

/// `installTextMeasurer`: `backend` answers path operations until the returned guard is dropped.
pub fn install(backend: Rc<dyn PathBackend>) -> Installed {
    INSTALLED.with(|installed| installed.borrow_mut().push(backend.clone()));
    Installed(Some(backend))
}

/// `withTextMeasurer`: `f` runs with `backend` installed, the previous one back afterwards.
pub fn with<T>(backend: Rc<dyn PathBackend>, f: impl FnOnce() -> T) -> T {
    let guard = install(backend);
    let out = f();
    drop(guard);
    out
}

/// Puts the backend installed before [`install`] back when dropped.
pub struct Installed(Option<Rc<dyn PathBackend>>);

impl Drop for Installed {
    fn drop(&mut self) {
        let Some(backend) = self.0.take() else {
            return;
        };
        // A guard kept in another thread local can outlive the stack at thread exit; there is
        // nothing left to restore then.
        let _ = INSTALLED.try_with(|installed| {
            let mut installed = installed.borrow_mut();
            if let Some(index) = installed
                .iter()
                .rposition(|candidate| Rc::ptr_eq(candidate, &backend))
            {
                installed.remove(index);
            }
        });
    }
}
