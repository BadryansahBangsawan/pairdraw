//! `src/app/editor/pen/create.ts`: the pen actions over the editor.

use core_editor::Editor;
use scene_graph::matrix::Mat3;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodeType, Vector, VectorNetwork, VectorSegment, VectorVertex};

use crate::pen::resume::{
    PenChain, Point, ResumedPenStateInit, chain_ending_at, create_resumed_pen_state, new_piece_at,
    whole_chain,
};

/// The pen's page-absolute state (`PenState`, the editor's state).
pub struct PenActions<'a> {
    editor: &'a mut Editor,
    state: &'a mut Option<ResumedPenStateInit>,
}

impl<'a> PenActions<'a> {
    pub fn new(editor: &'a mut Editor, state: &'a mut Option<ResumedPenStateInit>) -> Self {
        Self { editor, state }
    }

    /// `setTool(tool)`: panning or zooming mid-path, as Space and Z do, keeps the path open.
    pub fn set_tool(&mut self, g: &mut Graph, tool: &'static str) -> core_editor::R<()> {
        let has_path = self.state.as_ref().is_some_and(|s| !s.vertices.is_empty());
        if has_path && tool != "PEN" && tool != "HAND" && tool != "ZOOM" {
            self.editor.pen_commit(g, false)?;
        }
        self.editor.set_active_tool(tool);
        Ok(())
    }

    /// Continues `node_id`'s path with the pen, on the chain `pick` takes from its page-space
    /// network.
    fn resume_on(
        &mut self,
        g: &Graph,
        node_id: &str,
        pick: impl FnOnce(&VectorNetwork) -> PenChain,
    ) -> core_editor::R<()> {
        let id = JsString(node_id.encode_utf16().collect());
        let Some(node) = g.node(&id) else {
            return Ok(());
        };
        if node.type_.value() != Some(&NodeType::Vector) {
            return Ok(());
        }
        let Some(network) = node
            .vector_network
            .value()
            .and_then(Option::as_ref)
            .cloned()
        else {
            return Ok(());
        };
        let abs_network = transform_vector_network(&g.world_matrix_of(node), &network);
        *self.state = Some(create_resumed_pen_state(node, pick(&abs_network)));
        self.editor.clear_selection();
        self.editor.set_active_tool("PEN");
        self.editor.request_render();
        Ok(())
    }

    pub fn pen_resume_on_path(&mut self, g: &Graph, node_id: &str) -> core_editor::R<()> {
        self.resume_on(g, node_id, whole_chain)
    }

    pub fn pen_resume_from_endpoint(
        &mut self,
        g: &Graph,
        node_id: &str,
        endpoint_vertex_index: usize,
    ) -> core_editor::R<()> {
        self.resume_on(g, node_id, |network| {
            chain_ending_at(network, endpoint_vertex_index)
        })
    }

    /// Starts a new piece of `node_id`'s path at a page point, as a pen click off the path does.
    pub fn pen_start_piece(
        &mut self,
        g: &Graph,
        node_id: &str,
        point: Point,
    ) -> core_editor::R<()> {
        self.resume_on(g, node_id, |network| new_piece_at(network, point))
    }
}

/// `transformVectorNetwork(getWorldMatrix(node, graph), node.vectorNetwork)`: the network in
/// page space.
pub fn transform_vector_network(matrix: &Mat3, network: &VectorNetwork) -> VectorNetwork {
    let m = matrix;
    // `mapVector`: the linear part only, as tangents are directions.
    let map_vector = |v: &Vector| Vector {
        x: m[0] * v.x + m[1] * v.y,
        y: m[3] * v.x + m[4] * v.y,
    };
    VectorNetwork {
        regions: network.regions.clone(),
        segments: network
            .segments
            .iter()
            .map(|segment| VectorSegment {
                start: segment.start,
                end: segment.end,
                tangent_start: map_vector(&segment.tangent_start),
                tangent_end: map_vector(&segment.tangent_end),
            })
            .collect(),
        vertices: network
            .vertices
            .iter()
            .map(|vertex| VectorVertex {
                x: m[0] * vertex.x + m[1] * vertex.y + m[2],
                y: m[3] * vertex.x + m[4] * vertex.y + m[5],
                ..vertex.clone()
            })
            .collect(),
    }
}
