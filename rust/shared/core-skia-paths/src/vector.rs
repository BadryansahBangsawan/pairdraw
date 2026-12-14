//! The graph half of `canvas/flatten.ts` and `canvas/outline-stroke.ts`: what Flatten and Outline
//! stroke make of layers, as node patches. The path operations themselves are in [`crate::source`];
//! this module turns their results into the `VECTOR` and `GROUP` nodes the commands create.
//!
//! Every function takes the [`ShapeSource`] a renderer-backed host installs, so a headless engine
//! never builds a path it cannot draw.

use skia_safe::{Matrix, Path};

use scene_graph::matrix::{IDENTITY, Mat3, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::{Bounds, local_transform_from_world, node_local_matrix};
use scene_graph::scene::fields::{PatchExt, undefined_field};
use scene_graph::scene::values::num;
use scene_graph::types::{
    Field, Fill, JsString, NodeField, NodePatch, NodeType, SceneNode, Slot, decode_node_patch,
};

use crate::source::{
    ShapeSource, base_shape_path, can_contain_flattenable_children, can_make_boolean_source_path,
    make_boolean_operation_path, make_boolean_source_path, make_flatten_path,
    node_has_visible_fill, node_has_visible_stroke, place_for, stroke_area_path,
};
use crate::{copy, placed, to_svg, winding_name};

/// A layer Outline stroke makes in place of another: a vector, or for text a group holding one
/// vector per glyph (`OutlinePiece`, `canvas/outline-stroke.ts:34`).
pub struct OutlinePiece {
    pub kind: &'static str,
    pub props: NodePatch,
    pub children: Vec<NodePatch>,
}

/// What a layer becomes: its fill as a shape of its own, if it has one, under its stroke
/// (`OutlinedLayer`, `canvas/outline-stroke.ts:42`).
pub struct OutlinedLayer {
    pub fill: Option<OutlinePiece>,
    pub stroke: OutlinePiece,
}

/// What the outlines keep of the layer they replace, as Figma's do (`KEPT_FIELDS`).
const KEPT_FIELDS: [&str; 8] = [
    "opacity",
    "blendMode",
    "effects",
    "visible",
    "locked",
    "horizontalConstraint",
    "verticalConstraint",
    "layoutPositioning",
];

/// `node[name]`, `undefined` when the layer does not store the key.
fn read(node: &SceneNode, name: &str) -> NodeField {
    scene_graph::scene::fields::get(node, name)
        .or_else(|| undefined_field(name))
        .unwrap_or(NodeField::Effects(Slot::Undefined))
}

fn kept_fields(node: &SceneNode) -> NodePatch {
    NodePatch(KEPT_FIELDS.iter().map(|name| read(node, name)).collect())
}

fn kind_is(node: &SceneNode, kind: NodeType) -> bool {
    node.type_.value().is_some_and(|value| *value == kind)
}

/// `getNodeLocalMatrix(node)` moved by `(x, y)`: `Matrix.multiply(local, translated(x, y))`.
fn translated_local(node: &SceneNode, x: f64, y: f64) -> Mat3 {
    multiply(
        &node_local_matrix(node),
        &[1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0],
    )
}

fn sk_matrix(matrix: &Mat3) -> Matrix {
    Matrix::new_all(
        matrix[0] as f32,
        matrix[1] as f32,
        matrix[2] as f32,
        matrix[3] as f32,
        matrix[4] as f32,
        matrix[5] as f32,
        matrix[6] as f32,
        matrix[7] as f32,
        matrix[8] as f32,
    )
}

/// `boundsOf(paths)`: the union of the paths' boxes, or none when they cover no area.
fn bounds_of(paths: &[Path]) -> Option<Bounds> {
    let mut boxes = paths.iter().map(Path::bounds);
    let first = boxes.next()?;
    let (mut left, mut top) = (first.left(), first.top());
    let (mut right, mut bottom) = (first.right(), first.bottom());
    for bounds in boxes {
        left = left.min(bounds.left());
        top = top.min(bounds.top());
        right = right.max(bounds.right());
        bottom = bottom.max(bounds.bottom());
    }
    if right <= left || bottom <= top {
        return None;
    }
    Some(Bounds {
        x: f64::from(left),
        y: f64::from(top),
        width: f64::from(right) - f64::from(left),
        height: f64::from(bottom) - f64::from(top),
    })
}

/// `networkIn(r, path, frame)`'s network as the parser writes it: the path moved so `frame` starts at
/// the origin, `parseSVGPath(moved.toSVGString(), windingRuleOf(r, moved))`.
fn network_in(path: &Path, frame: &Bounds) -> Option<serde_json::Value> {
    let moved = placed(
        path,
        &sk_matrix(&[1.0, 0.0, -frame.x, 0.0, 1.0, -frame.y, 0.0, 0.0, 1.0]),
    );
    sg_parse_path::parse_svg_path(
        to_svg(&moved),
        serde_json::Value::from(winding_name(&moved)),
        serde_json::json!({}),
    )
    .ok()
}

/// The `vectorNetwork` field of a patch, read through the graph's own decoder.
fn network_field(network: &serde_json::Value) -> Option<NodeField> {
    let patch = decode_node_patch(&format!(r#"{{"vectorNetwork":{network}}}"#)).ok()?;
    patch.0.into_iter().next()
}

fn network_in_field(path: &Path, frame: &Bounds) -> Option<NodeField> {
    network_field(&network_in(path, frame)?)
}

/// The frame as `x`, `y`, `width` and `height`.
fn box_patch(frame: &Bounds) -> NodePatch {
    NodePatch(vec![
        NodeField::X(Slot::Value(frame.x)),
        NodeField::Y(Slot::Value(frame.y)),
        NodeField::Width(Slot::Value(frame.width)),
        NodeField::Height(Slot::Value(frame.height)),
    ])
}

/// `appearanceOf(node)`: the paint a single layer keeps when it flattens.
fn appearance_of(node: &SceneNode) -> NodePatch {
    NodePatch(
        [
            "fills",
            "strokes",
            "strokeWeight",
            "strokeAlign",
            "strokeJoin",
            "strokeMiterLimit",
            "dashPattern",
            "effects",
            "opacity",
            "blendMode",
        ]
        .into_iter()
        .map(|name| read(node, name))
        .collect(),
    )
}

/// `placedLike(node, frame)`: the frame in the layer's own axes, as a layer in its parent.
fn placed_like(node: &SceneNode, frame: &Bounds) -> NodePatch {
    let world = translated_local(node, frame.x, frame.y);
    let mut sized = node.clone();
    sized.width = Field::Value(frame.width);
    sized.height = Field::Value(frame.height);
    sized.type_ = Field::Value(NodeType::Vector);
    let mut patch = NodePatch::default();
    if let Some(placement) = local_transform_from_world(&sized, &world, &IDENTITY) {
        patch.put(NodeField::Rotation(Slot::Value(placement.rotation)));
        patch.put(NodeField::Flipx(Slot::Value(placement.flip_x)));
        patch.put(NodeField::Flipy(Slot::Value(placement.flip_y)));
        patch.put(NodeField::X(Slot::Value(placement.x)));
        patch.put(NodeField::Y(Slot::Value(placement.y)));
    }
    patch.put(NodeField::Width(Slot::Value(frame.width)));
    patch.put(NodeField::Height(Slot::Value(frame.height)));
    patch
}

/// `pieceOf(r, node, paths, name, childName, fills)`: what replaces the layer, or none when the
/// paths cover nothing.
fn piece_of(
    node: &SceneNode,
    paths: &[Path],
    name: &str,
    child_name: &str,
    fills: &[Fill],
) -> Option<OutlinePiece> {
    let frame = bounds_of(paths)?;
    let mut props = kept_fields(node).spread(&placed_like(node, &frame));
    props.put(NodeField::Name(Slot::Value(JsString::from(name))));
    let fill_slot = Slot::Value(fills.to_vec());
    if !kind_is(node, NodeType::Text) {
        let path = paths.first()?;
        props.put(NodeField::Fills(fill_slot));
        if let Some(network) = network_in_field(path, &frame) {
            props.put(network);
        }
        return Some(OutlinePiece {
            kind: "VECTOR",
            props,
            children: Vec::new(),
        });
    }
    let mut children = Vec::new();
    for path in paths {
        let Some(own) = bounds_of(std::slice::from_ref(path)) else {
            continue;
        };
        let mut child = NodePatch(vec![
            NodeField::Name(Slot::Value(JsString::from(child_name))),
            NodeField::X(Slot::Value(own.x - frame.x)),
            NodeField::Y(Slot::Value(own.y - frame.y)),
            NodeField::Width(Slot::Value(own.width)),
            NodeField::Height(Slot::Value(own.height)),
            NodeField::Fills(fill_slot.clone()),
        ]);
        if let Some(network) = network_in_field(path, &own) {
            child.put(network);
        }
        children.push(child);
    }
    Some(OutlinePiece {
        kind: "GROUP",
        props,
        children,
    })
}

/// `topmostPaintNode(node, graph)`: the layer whose paint a silhouette keeps.
fn topmost_paint_node<'a>(graph: &'a Graph, node: &'a SceneNode) -> &'a SceneNode {
    if !can_contain_flattenable_children(node) {
        return node;
    }
    let ids = node.child_ids.value().cloned().unwrap_or_default();
    for id in ids.iter().rev() {
        let Some(child) = graph.node(id) else {
            continue;
        };
        let visible = child.visible.value().copied().unwrap_or(false);
        let mask = child.is_mask.value().copied().unwrap_or(false);
        if visible && !mask {
            return topmost_paint_node(graph, child);
        }
    }
    node
}

/// `flattenLayerToVectorProps` (`canvas/flatten.ts:157`): one layer's own outline with its whole
/// appearance, as the patch the Flatten command creates.
pub fn flatten_layer_to_vector_props(
    source: &dyn ShapeSource,
    graph: &Graph,
    node: &SceneNode,
) -> Option<NodePatch> {
    let path = make_flatten_path(source, graph, node)?;
    let placed = place_for(node, &path);
    if placed.is_empty() {
        return None;
    }
    let frame = bounds_of(std::slice::from_ref(&placed))?;
    let mut props = NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(
        "Flatten",
    )))]);
    props = props.spread(&box_patch(&frame));
    props = props.spread(&appearance_of(node));
    if let Some(network) = network_in_field(&placed, &frame) {
        props.put(network);
    }
    Some(props)
}

/// `flattenNodesToVectorProps` (`canvas/flatten.ts:186`): several layers' silhouette, painted with
/// the topmost layer's fills, as the patch the Flatten command creates.
pub fn flatten_nodes_to_vector_props(
    source: &dyn ShapeSource,
    graph: &Graph,
    nodes: &[SceneNode],
) -> Option<NodePatch> {
    let mut placed_paths: Vec<Path> = Vec::new();
    for node in nodes {
        let path = make_boolean_source_path(source, graph, node)?;
        placed_paths.push(place_for(node, &path));
    }
    let drawn: Vec<Path> = placed_paths
        .into_iter()
        .filter(|path| !path.is_empty())
        .collect();
    let frame = bounds_of(&drawn)?;
    let mut networks = Vec::new();
    for path in &drawn {
        networks.push(network_in(path, &frame)?);
    }
    let merged =
        sg_vector_network::merge_vector_networks(serde_json::Value::Array(networks)).ok()?;
    let mut props = NodePatch(vec![NodeField::Name(Slot::Value(JsString::from(
        "Flatten",
    )))]);
    props = props.spread(&box_patch(&frame));
    let paint = topmost_paint_node(graph, nodes.first()?);
    props.put(NodeField::Fills(Slot::Value(
        paint.fills.value().cloned().unwrap_or_default(),
    )));
    // Several layers become their painted silhouette; the outline carries no stroke of its own.
    props.put(NodeField::Strokes(Slot::Value(Vec::new())));
    if let Some(field) = network_field(&merged) {
        props.put(field);
    }
    Some(props)
}

/// `canOutlineStroke(node)` (`canvas/outline-stroke.ts:131`).
pub fn can_outline_stroke(source: &dyn ShapeSource, node: &SceneNode) -> bool {
    can_make_boolean_source_path(source, node) && node_has_visible_stroke(node)
}

/// `omit(stroke, ['weight', 'align', 'cap', 'join', 'dashPattern'])` as a fill.
fn fill_from_stroke(stroke: &scene_graph::types::Stroke) -> Fill {
    Fill {
        blend_mode: stroke.blend_mode.clone(),
        color: stroke.color.clone(),
        custom_effect_id: stroke.custom_effect_id.clone(),
        density: stroke.density.clone(),
        filters: stroke.filters.clone(),
        gradient_stops: stroke.gradient_stops.clone(),
        gradient_transform: stroke.gradient_transform.clone(),
        horizontal_alignment: stroke.horizontal_alignment.clone(),
        image_hash: stroke.image_hash.clone(),
        image_rotation: stroke.image_rotation.clone(),
        image_scale_mode: stroke.image_scale_mode.clone(),
        image_transform: stroke.image_transform.clone(),
        mesh_columns: stroke.mesh_columns.clone(),
        mesh_points: stroke.mesh_points.clone(),
        mesh_rows: stroke.mesh_rows.clone(),
        noise_size: stroke.noise_size.clone(),
        noise_type: stroke.noise_type.clone(),
        opacity: stroke.opacity,
        pattern_spacing: stroke.pattern_spacing.clone(),
        pattern_tile_type: stroke.pattern_tile_type.clone(),
        scale: stroke.scale.clone(),
        source_node_id: stroke.source_node_id.clone(),
        spacing: stroke.spacing.clone(),
        type_: stroke.type_,
        vertical_alignment: stroke.vertical_alignment.clone(),
        visible: stroke.visible,
        key_order: scene_graph::types::KeyOrder::default(),
    }
}

/// `strokePaints(node)`: a layer's strokes as fills, which paint what the strokes painted.
fn stroke_paints(node: &SceneNode) -> Vec<Fill> {
    node.strokes
        .value()
        .map(|strokes| strokes.iter().map(fill_from_stroke).collect())
        .unwrap_or_default()
}

/// `sourcePaths(r, node, graph)`: a text layer by glyph, anything else as one path.
fn source_paths(source: &dyn ShapeSource, node: &SceneNode, graph: &Graph) -> Vec<Path> {
    if kind_is(node, NodeType::Text) {
        return source.text_glyph_paths(node).unwrap_or_default();
    }
    // A boolean is drawn as the shape its operation makes of its children.
    let path = if kind_is(node, NodeType::BooleanOperation) {
        make_boolean_operation_path(source, graph, node)
    } else {
        base_shape_path(source, node)
    };
    path.into_iter().collect()
}

/// `outlineStrokeLayer(r, node, graph)` (`canvas/outline-stroke.ts:143`): the stroke band as a
/// filled shape, over the layer's own fill when it has one.
pub fn outline_stroke_layer(
    source: &dyn ShapeSource,
    graph: &Graph,
    node: &SceneNode,
) -> Option<OutlinedLayer> {
    if !can_outline_stroke(source, node) {
        return None;
    }
    let sources = source_paths(source, node, graph);
    // A line's shape is already its stroke.
    let strokes: Vec<Path> = if kind_is(node, NodeType::Line) {
        sources.iter().map(copy).collect()
    } else {
        sources
            .iter()
            .filter_map(|path| stroke_area_path(path, node, false))
            .collect()
    };
    let source_name = node.name.value().map_or(String::new(), |n| n.spelled());
    let name = format!("{source_name} (Stroke)");
    let stroke = piece_of(node, &strokes, &name, "Stroke", &stroke_paints(node))?;
    let fill = (!kind_is(node, NodeType::Line) && node_has_visible_fill(node)).then(|| {
        let fills = node.fills.value().cloned().unwrap_or_default();
        piece_of(node, &sources, &source_name, "Vector", &fills)
    });
    Some(OutlinedLayer {
        fill: fill.flatten(),
        stroke,
    })
}

/// `layersToOutline(selected, graph)` (`canvas/outline-stroke.ts:185`): each selected layer with a
/// stroke, and inside a selected group or frame every stroked layer it holds; an instance's layers
/// stay with its component.
pub fn layers_to_outline(
    source: &dyn ShapeSource,
    graph: &Graph,
    selected: &[SceneNode],
) -> Vec<SceneNode> {
    let mut found: Vec<(JsString, SceneNode)> = Vec::new();
    for node in selected {
        visit_to_outline(source, graph, node, true, &mut found);
    }
    found.into_iter().map(|(_, node)| node).collect()
}

fn visit_to_outline(
    source: &dyn ShapeSource,
    graph: &Graph,
    node: &SceneNode,
    selected_itself: bool,
    found: &mut Vec<(JsString, SceneNode)>,
) {
    if !node.visible.value().copied().unwrap_or(false) && !selected_itself {
        return;
    }
    if can_contain_flattenable_children(node) {
        if kind_is(node, NodeType::Instance) {
            return;
        }
        let id = node.id.value().cloned().unwrap_or_default();
        for child in graph.get_children(&id) {
            if let Some(child) = graph.node(&child) {
                visit_to_outline(source, graph, child, false, found);
            }
        }
        return;
    }
    if can_outline_stroke(source, node) {
        let id = node.id.value().cloned().unwrap_or_default();
        if !found.iter().any(|(seen, _)| *seen == id) {
            found.push((id, node.clone()));
        }
    }
}

/// `booleanResultBounds(r, graph)(node)` (`canvas/boolean.ts:491`): the tight frame of a boolean's
/// result in its parent's space, or none for an empty result.
pub fn boolean_result_bounds(
    source: &dyn ShapeSource,
    graph: &Graph,
    node: &SceneNode,
) -> Option<Bounds> {
    let path = make_boolean_operation_path(source, graph, node)?;
    let bounds = path.compute_tight_bounds();
    let (left, top) = (f64::from(bounds.left()), f64::from(bounds.top()));
    let (right, bottom) = (f64::from(bounds.right()), f64::from(bounds.bottom()));
    // TS keeps `&&`, so a frame empty in one axis only still answers.
    if right <= left && bottom <= top {
        return None;
    }
    Some(Bounds {
        x: num(&node.x) + left,
        y: num(&node.y) + top,
        width: right - left,
        height: bottom - top,
    })
}

#[cfg(test)]
mod tests {
    use skia_safe::{PathBuilder, Rect};

    use super::*;

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Path {
        let mut builder = PathBuilder::default();
        builder.add_rect(Rect::new(left, top, right, bottom), None, None);
        builder.detach()
    }

    #[test]
    fn bounds_union_of_two_boxes() {
        let Some(union) = bounds_of(&[rect(0.0, 0.0, 10.0, 4.0), rect(-2.0, 1.0, 3.0, 9.0)]) else {
            panic!("two boxes have a union");
        };
        assert_eq!(
            (union.x, union.y, union.width, union.height),
            (-2.0, 0.0, 12.0, 9.0)
        );
        assert!(bounds_of(&[]).is_none());
        assert!(bounds_of(std::slice::from_ref(&rect(0.0, 0.0, 0.0, 5.0))).is_none());
    }

    #[test]
    fn network_in_moves_the_box_to_the_origin() {
        let frame = Bounds {
            x: 10.0,
            y: 20.0,
            width: 4.0,
            height: 3.0,
        };
        let moved = network_in(&rect(10.0, 20.0, 14.0, 23.0), &frame).unwrap_or_default();
        assert_eq!(moved["vertices"][0]["x"].as_f64(), Some(0.0));
        assert_eq!(moved["vertices"][0]["y"].as_f64(), Some(0.0));
        assert_eq!(moved["vertices"].as_array().map(Vec::len), Some(4));
    }

    #[test]
    fn network_field_is_a_vector_network() {
        let frame = Bounds {
            x: 0.0,
            y: 0.0,
            width: 4.0,
            height: 3.0,
        };
        let field = network_in_field(&rect(0.0, 0.0, 4.0, 3.0), &frame)
            .unwrap_or(NodeField::Name(Slot::Value(JsString::default())));
        match field {
            NodeField::Vectornetwork(Slot::Value(Some(network))) => {
                assert_eq!(network.vertices.len(), 4);
                assert_eq!(network.segments.len(), 4);
                assert_eq!(network.regions.len(), 1);
            }
            _ => panic!("expected a vector network"),
        }
    }
}
