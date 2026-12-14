//! The engine's `PathBackend` over `core-skia-paths` and the Rust renderer's font host: what
//! `getRenderer()` gives the TS editor. Flatten, Outline stroke, the boolean source check and the
//! boolean fit measure run here on real glyph outlines, so a TEXT layer no longer answers
//! `Unported`.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use core_editor::paths::{MadeNode, OutlinedLayer, PathBackend};
use core_font_host::FontHost;
use core_skia_paths::{
    ShapeSource, boolean_result_bounds, can_make_boolean_source_node, can_outline_stroke,
    flatten_layer_to_vector_props, flatten_nodes_to_vector_props, layers_to_outline,
    outline_stroke_layer,
};
use pairdraw_renderer::SkiaState;
use pairdraw_renderer::shapes::{get_fill_geometry, get_vector_paths, make_node_shape_path};
use pairdraw_renderer::text::outlines::{text_glyph_paths, text_outline_path};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::types::{NodePatch, SceneNode};
use skia_safe::Path;

/// A renderer state with every bundled face loaded: the host the path operations shape text on.
pub struct Host {
    state: RefCell<SkiaState>,
}

impl Host {
    pub fn new() -> Result<Self, String> {
        let mut fonts = FontHost::new()?;
        for face in core_font_host::bundled_faces() {
            fonts.load_bundled(face.family, face.style)?;
        }
        let mut state = SkiaState::new();
        state.font_host = Some(Rc::new(fonts));
        Ok(Host {
            state: RefCell::new(state),
        })
    }

    /// The renderer state, for the operations that draw through it (`makeBooleanOperationPath`).
    pub fn state(&self) -> RefMut<'_, SkiaState> {
        self.state.borrow_mut()
    }
}

impl ShapeSource for Host {
    fn node_shape(&self, node: &SceneNode) -> Option<Path> {
        make_node_shape_path(&mut self.state.borrow_mut(), node, 0.0).ok()
    }

    fn vector_paths(&self, node: &SceneNode) -> Option<Vec<Path>> {
        get_vector_paths(&mut self.state.borrow_mut(), node)
            .ok()
            .flatten()
            .map(|paths| (*paths).clone())
    }

    fn fill_geometry(&self, node: &SceneNode) -> Option<Vec<Path>> {
        get_fill_geometry(&mut self.state.borrow_mut(), node).map(|paths| (*paths).clone())
    }

    fn text_outline_supported(&self, node: &SceneNode) -> bool {
        let host = self.state.borrow().font_host.clone();
        host.is_some_and(|host| core_font_host::text_outline_supported(host.faces(), node))
    }

    fn text_outline(&self, node: &SceneNode) -> Option<Path> {
        let host = self.state.borrow().font_host.clone()?;
        text_outline_path(&host, node)
    }

    fn text_glyph_paths(&self, node: &SceneNode) -> Option<Vec<Path>> {
        let host = self.state.borrow().font_host.clone()?;
        text_glyph_paths(&host, node)
    }
}

/// A piece `core-skia-paths` builds in the shape the engine's trait takes it.
fn made(piece: core_skia_paths::OutlinePiece) -> MadeNode {
    MadeNode {
        kind: piece.kind.to_owned(),
        props: piece.props,
        children: piece.children,
    }
}

impl PathBackend for Host {
    fn text_outline_supported(&self, node: &SceneNode) -> bool {
        <Self as ShapeSource>::text_outline_supported(self, node)
    }

    fn can_make_boolean_source_node(
        &self,
        graph: &Graph,
        node: &SceneNode,
    ) -> Result<bool, String> {
        can_make_boolean_source_node(self, graph, node)
    }

    fn flatten_layer(&self, graph: &Graph, node: &SceneNode) -> Option<NodePatch> {
        flatten_layer_to_vector_props(self, graph, node)
    }

    fn flatten_nodes(&self, graph: &Graph, nodes: &[SceneNode]) -> Option<NodePatch> {
        flatten_nodes_to_vector_props(self, graph, nodes)
    }

    fn can_outline_stroke(&self, node: &SceneNode) -> bool {
        can_outline_stroke(self, node)
    }

    fn outline_stroke(&self, graph: &Graph, node: &SceneNode) -> Option<OutlinedLayer> {
        outline_stroke_layer(self, graph, node).map(|outlined| OutlinedLayer {
            fill: outlined.fill.map(made),
            stroke: made(outlined.stroke),
        })
    }

    fn layers_to_outline(&self, graph: &Graph, selected: &[SceneNode]) -> Vec<SceneNode> {
        layers_to_outline(self, graph, selected)
    }

    fn boolean_result_bounds(&self, graph: &Graph, node: &SceneNode) -> Option<Bounds> {
        boolean_result_bounds(self, graph, node)
    }
}
