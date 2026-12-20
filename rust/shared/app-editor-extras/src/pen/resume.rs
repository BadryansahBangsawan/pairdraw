//! `src/app/editor/pen/resume.ts`: the chain a resumed pen draws on, and the pen state it starts.

use scene_graph::types::{SceneNode, VectorNetwork, VectorSegment, VectorVertex};

/// A point (`Vector`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// One entry of the resumed path: the network's segment `index`, run end to start when `reversed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResumedSegment {
    pub index: usize,
    pub reversed: bool,
}

/// The path the pen continues (`ResumedPath`).
#[derive(Clone, Debug, PartialEq)]
pub struct ResumedPath {
    pub network: VectorNetwork,
    pub vertices: Vec<usize>,
    pub segments: Vec<ResumedSegment>,
}

/// A chain the pen walks: its vertices and segments, and the path it continues.
#[derive(Clone, Debug, PartialEq)]
pub struct PenChain {
    pub vertices: Vec<VectorVertex>,
    pub segments: Vec<VectorSegment>,
    pub path: ResumedPath,
}

/// The values a resumed pen state carries (`PenStateInit`).
#[derive(Clone, Debug, PartialEq)]
pub struct ResumedPenStateInit {
    pub vertices: Vec<VectorVertex>,
    pub segments: Vec<VectorSegment>,
    pub drag_tangent: Option<Point>,
    pub opposite_drag_tangent: Option<Point>,
    pub closing_to_first: bool,
    pub pending_close: bool,
    pub resuming_node_id: scene_graph::types::JsString,
    pub resumed_path: ResumedPath,
    pub resumed_fills: Vec<scene_graph::types::Fill>,
    pub resumed_strokes: Vec<scene_graph::types::Stroke>,
}

/// `createResumedPenState(node, chain)`.
pub fn create_resumed_pen_state(node: &SceneNode, chain: PenChain) -> ResumedPenStateInit {
    ResumedPenStateInit {
        vertices: chain.vertices,
        segments: chain.segments,
        drag_tangent: None,
        opposite_drag_tangent: None,
        closing_to_first: false,
        pending_close: false,
        resuming_node_id: node.id.value().cloned().unwrap_or_default(),
        resumed_path: chain.path,
        resumed_fills: node.fills.value().cloned().unwrap_or_default(),
        resumed_strokes: node.strokes.value().cloned().unwrap_or_default(),
    }
}

/// The whole network as the pen's chain, in its own order.
pub fn whole_chain(network: &VectorNetwork) -> PenChain {
    PenChain {
        vertices: network.vertices.clone(),
        segments: network.segments.clone(),
        path: ResumedPath {
            network: network.clone(),
            vertices: (0..network.vertices.len()).collect(),
            segments: (0..network.segments.len())
                .map(|index| ResumedSegment {
                    index,
                    reversed: false,
                })
                .collect(),
        },
    }
}

/// A chain that starts a new piece of `network` at `point`: it walks none of the network, so
/// committing adds everything the pen draws beside the pieces already there.
pub fn new_piece_at(network: &VectorNetwork, point: Point) -> PenChain {
    PenChain {
        vertices: vec![VectorVertex {
            corner_radius: scene_graph::types::Field::Absent,
            handle_mirroring: scene_graph::types::Field::Absent,
            stroke_cap: scene_graph::types::Field::Absent,
            stroke_join: scene_graph::types::Field::Absent,
            x: point.x,
            y: point.y,
        }],
        segments: Vec::new(),
        path: ResumedPath {
            network: network.clone(),
            vertices: Vec::new(),
            segments: Vec::new(),
        },
    }
}

/// The chain a pen continuing from `end` draws on: walked out from `end` and turned around, so
/// `end` is its last vertex, where the pen adds the next point. At a branch the walk takes one
/// way; the branches it leaves stay in `network` and are kept when the pen commits.
pub fn chain_ending_at(network: &VectorNetwork, end: usize) -> PenChain {
    let mut walk = vec![end];
    let mut walked: Vec<usize> = Vec::new();
    let mut visited: Vec<usize> = vec![end];
    loop {
        let from = *walk.last().unwrap_or(&end);
        let found = network.segments.iter().position(|s| {
            let start = s.start as usize;
            let stop = s.end as usize;
            (start == from && !visited.contains(&stop))
                || (stop == from && !visited.contains(&start))
        });
        let Some(index) = found else {
            break;
        };
        let segment = &network.segments[index];
        let start = segment.start as usize;
        let stop = segment.end as usize;
        let next = if start == from { stop } else { start };
        visited.push(next);
        walk.push(next);
        walked.push(index);
    }

    let vertices: Vec<usize> = walk.iter().rev().copied().collect();
    let mut segments = Vec::new();
    for (k, index) in walked.iter().rev().copied().enumerate() {
        let segment = &network.segments[index];
        let reversed = segment.start as usize != vertices[k];
        let (tangent_start, tangent_end) = if reversed {
            (segment.tangent_end.clone(), segment.tangent_start.clone())
        } else {
            (segment.tangent_start.clone(), segment.tangent_end.clone())
        };
        segments.push(VectorSegment {
            start: k as f64,
            end: k as f64 + 1.0,
            tangent_start,
            tangent_end,
        });
    }
    let path_segments = segments
        .iter()
        .enumerate()
        .map(|(k, _)| {
            let index = walked[walked.len() - 1 - k];
            ResumedSegment {
                index,
                reversed: network.segments[index].start as usize != vertices[k],
            }
        })
        .collect();
    PenChain {
        vertices: vertices
            .iter()
            .filter_map(|index| network.vertices.get(*index).cloned())
            .collect(),
        segments,
        path: ResumedPath {
            network: network.clone(),
            vertices,
            segments: path_segments,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex(x: f64, y: f64) -> VectorVertex {
        VectorVertex {
            corner_radius: scene_graph::types::Field::Absent,
            handle_mirroring: scene_graph::types::Field::Absent,
            stroke_cap: scene_graph::types::Field::Absent,
            stroke_join: scene_graph::types::Field::Absent,
            x,
            y,
        }
    }

    fn segment(start: f64, end: f64) -> VectorSegment {
        VectorSegment {
            start,
            end,
            tangent_start: scene_graph::types::Vector { x: 0.0, y: 0.0 },
            tangent_end: scene_graph::types::Vector { x: 0.0, y: 0.0 },
        }
    }

    #[test]
    fn walks_a_chain_back_from_its_end() {
        let network = VectorNetwork {
            regions: Vec::new(),
            segments: vec![segment(0.0, 1.0), segment(1.0, 2.0)],
            vertices: vec![vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(2.0, 0.0)],
        };
        let chain = chain_ending_at(&network, 2);
        assert_eq!(chain.path.vertices, vec![0, 1, 2]);
        assert_eq!(chain.path.segments.len(), 2);
        assert_eq!(chain.segments[0].start, 0.0);
        assert_eq!(chain.segments[0].end, 1.0);
        assert_eq!(chain.segments[0].tangent_start.x, 0.0);
        let whole = whole_chain(&network);
        assert_eq!(whole.path.vertices, (0..3).collect::<Vec<usize>>());
        assert_eq!(whole.vertices, network.vertices);
    }
}
