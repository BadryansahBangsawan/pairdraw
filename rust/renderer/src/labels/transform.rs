//! `canvas/labels/transform.ts`: labels keep screen-sized type at a world-space anchor and in
//! the layer's orientation, with reflected axes removed so a flipped frame's title still reads.

use scene_graph::matrix::{Mat3, map_point, multiply, rotated, scaled};
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::SceneNode;

use crate::RotationPreview;

/// `LabelTransform`: where the text starts and how it is turned, in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelTransform {
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
}

/// `frameLabelPlacement`: the most horizontal pair of edges and the readable box inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameLabelPlacement {
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
    pub width: f64,
    pub height: f64,
}

/// `reflections(source)` (`geometry/scene.ts:80`): the flips on the way to the page root.
fn reflections(
    graph: &Graph,
    node: &SceneNode,
    preview: Option<RotationPreview<'_>>,
) -> (f64, f64) {
    let mut flip_x = 1.0;
    let mut flip_y = 1.0;
    let mut current = Some(crate::scene::projected_node(node, preview).into_owned());
    let mut steps = 0;
    while let Some(node) = current {
        if node.flip_x.value().copied().unwrap_or(false) {
            flip_x *= -1.0;
        }
        if node.flip_y.value().copied().unwrap_or(false) {
            flip_y *= -1.0;
        }
        let parent = node.parent_id.value().and_then(Option::as_ref);
        current = parent
            .and_then(|id| graph.node(id))
            .map(|parent| crate::scene::projected_node(parent, preview).into_owned());
        steps += 1;
        if steps > graph.nodes().count() {
            break;
        }
    }
    (flip_x, flip_y)
}

/// `unreflectedWorldMatrix(source)` (`geometry/scene.ts:106`): the world matrix with the
/// reflected axes removed and its origin moved to the visible corner.
pub fn unreflected_world_matrix(
    graph: &Graph,
    node: &SceneNode,
    preview: Option<RotationPreview<'_>>,
) -> Mat3 {
    let mut world = crate::scene::world_matrix(graph, node, preview);
    let (flip_x, flip_y) = reflections(graph, node, preview);
    let width = num(&node.width);
    let height = num(&node.height);
    let (origin_x, origin_y) = map_point(
        &world,
        if flip_x < 0.0 { width } else { 0.0 },
        if flip_y < 0.0 { height } else { 0.0 },
    );
    world[0] *= flip_x;
    world[3] *= flip_x;
    world[1] *= flip_y;
    world[4] *= flip_y;
    world[2] = origin_x;
    world[5] = origin_y;
    world
}

/// `labelTransform(node, graph, preview, anchor)` (`transform.ts:14`).
pub fn label_transform(
    graph: &Graph,
    node: &SceneNode,
    preview: Option<RotationPreview<'_>>,
    anchor: (f64, f64),
) -> LabelTransform {
    let world = unreflected_world_matrix(graph, node, preview);
    let (x, y) = map_point(&world, anchor.0, anchor.1);
    LabelTransform {
        x,
        y,
        rotation: (world[3].atan2(world[0]) * 180.0) / std::f64::consts::PI,
    }
}

/// `frameLabelPlacement(node, graph, preview, anchor)` (`transform.ts:26`).
pub fn frame_label_placement(
    graph: &Graph,
    node: &SceneNode,
    preview: Option<RotationPreview<'_>>,
    anchor: (f64, f64),
) -> FrameLabelPlacement {
    let world = unreflected_world_matrix(graph, node, preview);
    let orientation = (world[3].atan2(world[0]) * 180.0) / std::f64::consts::PI;
    let turns = ((orientation + 45.0) / 90.0).floor();
    let corner = ((turns % 4.0) + 4.0) % 4.0;
    let width = num(&node.width);
    let height = num(&node.height);
    let (origin_x, origin_y) = map_point(
        &world,
        if corner >= 2.0 { width } else { 0.0 },
        if corner == 1.0 || corner == 2.0 {
            height
        } else {
            0.0
        },
    );
    let (box_width, box_height) = if corner as i64 % 2 == 0 {
        (width, height)
    } else {
        (height, width)
    };
    let rotation = orientation - turns * 90.0;
    let (offset_x, offset_y) = map_point(
        &rotated((rotation * std::f64::consts::PI) / 180.0, 0.0, 0.0),
        anchor.0 * box_width,
        anchor.1 * box_height,
    );
    FrameLabelPlacement {
        x: origin_x + offset_x,
        y: origin_y + offset_y,
        rotation,
        width: box_width,
        height: box_height,
    }
}

/// `labelWorldMatrix(transform, zoom)` (`transform.ts:60`).
fn label_world_matrix(transform: &LabelTransform, zoom: f64) -> Mat3 {
    multiply(
        &multiply(
            &[1.0, 0.0, transform.x, 0.0, 1.0, transform.y, 0.0, 0.0, 1.0],
            &rotated(
                (transform.rotation * std::f64::consts::PI) / 180.0,
                0.0,
                0.0,
            ),
        ),
        &scaled(1.0 / zoom, 1.0 / zoom, 0.0, 0.0),
    )
}

/// `labelScreenMatrix(transform, viewport)` (`transform.ts:68`): the world-space label on screen,
/// with an upright label's origin on a whole screen pixel.
pub fn label_screen_matrix(transform: &LabelTransform, pan_x: f64, pan_y: f64, zoom: f64) -> Mat3 {
    let viewport = multiply(
        &[1.0, 0.0, pan_x, 0.0, 1.0, pan_y, 0.0, 0.0, 1.0],
        &scaled(zoom, zoom, 0.0, 0.0),
    );
    let mut matrix = multiply(&viewport, &label_world_matrix(transform, zoom));
    let upright = matrix[1].abs() < 1e-9 && matrix[3].abs() < 1e-9;
    if upright {
        matrix[2] = matrix[2].round();
        matrix[5] = matrix[5].round();
    }
    matrix
}
