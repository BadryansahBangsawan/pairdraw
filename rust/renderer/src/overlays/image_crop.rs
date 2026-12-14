//! `canvas/overlays/image-crop.ts`, `editor/image-edit.ts`, and `geometry/image-crop.ts`:
//! image edit mode in place of selection (faded ghost outside the layer, image corner dots,
//! and layer crop handles).

use scene_graph::matrix::{Mat3, invert, map_point, multiply, scaled};
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{Field, Fill, ImageScaleMode, Matrix as SgMatrix, SceneNode};
use skia_safe::paint::Cap;
use skia_safe::{Canvas, ClipOp, Color4f, Path, PathBuilder, Rect};

use crate::SkiaState;
use crate::images::{apply_image_fill_on_paint, decode_cached_image, make_image_fill_local_matrix};
use crate::overlays::outline::{in_node_space, screen_matrix};
use crate::overlays::state::ImageEdit;

/// `IMAGE_CROP_GHOST_ALPHA` (`geometry/image-crop.ts:39`).
const GHOST_ALPHA: f32 = 0.4;
/// `IMAGE_CROP_HANDLE` (`geometry/image-crop.ts:23`).
const CORNER_LENGTH: f64 = 12.0;
const EDGE_LENGTH: f64 = 16.0;
const THICKNESS: f32 = 3.0;
const IMAGE_HANDLE_RADIUS: f32 = 4.0;

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
}

type Quad = [Pt; 4];

struct EditedImage<'a> {
    node: &'a SceneNode,
    fill: &'a Fill,
    transform: SgMatrix,
    croppable: bool,
}

fn to_mat3(t: &SgMatrix) -> Mat3 {
    [t.m00, t.m01, t.m02, t.m10, t.m11, t.m12, 0.0, 0.0, 1.0]
}

fn from_mat3(m: &Mat3) -> SgMatrix {
    SgMatrix {
        m00: m[0],
        m01: m[1],
        m02: m[2],
        m10: m[3],
        m11: m[4],
        m12: m[5],
    }
}

fn layer_to_image(t: &SgMatrix, width: f64, height: f64) -> Mat3 {
    multiply(&to_mat3(t), &scaled(1.0 / width, 1.0 / height, 0.0, 0.0))
}

fn image_transform_from_local_matrix(
    local: &Mat3,
    width: f64,
    height: f64,
    image_width: f64,
    image_height: f64,
) -> Option<SgMatrix> {
    let unit = multiply(
        &multiply(&scaled(1.0 / width, 1.0 / height, 0.0, 0.0), local),
        &scaled(image_width, image_height, 0.0, 0.0),
    );
    invert(&unit).map(|inv| from_mat3(&inv))
}

fn cover_image_transform(width: f64, height: f64, image_width: f64, image_height: f64) -> SgMatrix {
    let image_aspect = image_width / image_height;
    let node_aspect = width / height;
    let (sx, sy) = if image_aspect > node_aspect {
        (node_aspect / image_aspect, 1.0)
    } else {
        (1.0, image_aspect / node_aspect)
    };
    SgMatrix {
        m00: sx,
        m01: 0.0,
        m02: (1.0 - sx) / 2.0,
        m10: 0.0,
        m11: sy,
        m12: (1.0 - sy) / 2.0,
    }
}

fn image_crop_quad(t: &SgMatrix, width: f64, height: f64) -> Option<Quad> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let to_layer = invert(&layer_to_image(t, width, height))?;
    let p0 = map_point(&to_layer, 0.0, 0.0);
    let p1 = map_point(&to_layer, 1.0, 0.0);
    let p2 = map_point(&to_layer, 1.0, 1.0);
    let p3 = map_point(&to_layer, 0.0, 1.0);
    Some([
        Pt { x: p0.0, y: p0.1 },
        Pt { x: p1.0, y: p1.1 },
        Pt { x: p2.0, y: p2.1 },
        Pt { x: p3.0, y: p3.1 },
    ])
}

fn image_edit_crops(graph: &Graph, node: &SceneNode) -> bool {
    let croppable_type = matches!(
        node.type_.value().map(|t| t.as_str()),
        Some("RECTANGLE" | "ROUNDED_RECTANGLE" | "ELLIPSE" | "STAR" | "POLYGON" | "FRAME")
    );
    if !croppable_type
        || node.child_ids.value().is_some_and(|c| !c.is_empty())
        || node.layout_mode.value().map(|m| m.as_str()) != Some("NONE")
    {
        return false;
    }
    let parent = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .and_then(|pid| graph.node(pid));
    let laid_out =
        parent.is_some_and(|p| p.layout_mode.value().map(|m| m.as_str()) != Some("NONE"));
    !laid_out || node.layout_positioning.value().map(|p| p.as_str()) == Some("ABSOLUTE")
}

fn image_crop_transform(
    fill: &Fill,
    node: &SceneNode,
    image_width: f64,
    image_height: f64,
) -> SgMatrix {
    if fill.image_scale_mode.value().map(|m| m.as_str()) == Some("CROP")
        && let Some(t) = fill.image_transform.value()
    {
        return t.clone();
    }
    let nw = num(&node.width);
    let nh = num(&node.height);
    let local = make_image_fill_local_matrix(
        "FILL",
        fill.image_transform.value(),
        fill.image_rotation.value().copied(),
        fill.scale.value().copied(),
        nw,
        nh,
        image_width,
        image_height,
        None,
    );
    image_transform_from_local_matrix(&local, nw, nh, image_width, image_height)
        .unwrap_or_else(|| cover_image_transform(nw, nh, image_width, image_height))
}

fn edited_image<'a>(
    state: &mut SkiaState,
    graph: &'a Graph,
    edit: Option<&ImageEdit>,
) -> Option<EditedImage<'a>> {
    let edit = edit?;
    let node = graph.node(&edit.node_id)?;
    let fill = node.fills.value()?.get(edit.index)?;
    if fill.type_.as_str() != "IMAGE" {
        return None;
    }
    let hash = fill.image_hash.value()?;
    if hash.0.is_empty() {
        return None;
    }
    let nw = num(&node.width);
    let nh = num(&node.height);
    if nw <= 0.0 || nh <= 0.0 {
        return None;
    }
    let img = decode_cached_image(state, hash, graph)?;
    let iw = f64::from(img.width());
    let ih = f64::from(img.height());
    if iw <= 0.0 || ih <= 0.0 {
        return None;
    }
    let transform = image_crop_transform(fill, node, iw, ih);
    let croppable = image_edit_crops(graph, node);
    Some(EditedImage {
        node,
        fill,
        transform,
        croppable,
    })
}

/// `editedImage(graph, edit)` presence check (`overlay-pass.ts:68`).
pub fn has_edited_image(state: &mut SkiaState, graph: &Graph, edit: Option<&ImageEdit>) -> bool {
    edited_image(state, graph, edit).is_some()
}

fn polyline(points: &[Pt], closed: bool) -> Path {
    let mut pb = PathBuilder::new();
    if let Some((first, rest)) = points.split_first() {
        pb.move_to((first.x as f32, first.y as f32));
        for pt in rest {
            pb.line_to((pt.x as f32, pt.y as f32));
        }
        if closed {
            pb.close();
        }
    }
    pb.detach()
}

fn draw_ghost(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    edited: &EditedImage<'_>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let node = edited.node;
    let nw = num(&node.width);
    let nh = num(&node.height);
    let Some(quad) = image_crop_quad(&edited.transform, nw, nh) else {
        return;
    };
    let mut fill = edited.fill.clone();
    fill.image_scale_mode = Field::Value(ImageScaleMode::Crop);
    fill.image_transform = Field::Value(edited.transform.clone());

    let matrix = screen_matrix(graph, node, preview, state.pan_x, state.pan_y, state.zoom);
    in_node_space(canvas, &matrix, || {
        let mut paint = state.paints.aux_fill.clone();
        paint.set_mask_filter(None);
        paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, GHOST_ALPHA), None);
        if !apply_image_fill_on_paint(state, &fill, node, graph, &mut paint) {
            return;
        }
        let path = polyline(&quad, true);
        canvas.save();
        canvas.clip_rect(
            Rect::new(0.0, 0.0, nw as f32, nh as f32),
            ClipOp::Difference,
            true,
        );
        canvas.draw_path(&path, &paint);
        canvas.restore();
        state.paints.aux_fill.set_shader(None);
        state
            .paints
            .aux_fill
            .set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    });
}

fn stroke_line(state: &mut SkiaState, canvas: &Canvas, points: &[Pt], width: f32, color: Color4f) {
    let paint = &mut state.paints.aux_stroke;
    let path = polyline(points, false);
    paint.set_path_effect(None);
    paint.set_mask_filter(None);
    paint.set_stroke_width(width);
    paint.set_color4f(color, None);
    paint.set_stroke_cap(Cap::Square);
    canvas.draw_path(&path, paint);
    paint.set_stroke_cap(Cap::Butt);
}

fn outline_quad(state: &mut SkiaState, canvas: &Canvas, quad: &Quad, color: Color4f) {
    let paint = &mut state.paints.aux_stroke;
    let path = polyline(quad, true);
    paint.set_path_effect(None);
    paint.set_mask_filter(None);
    paint.set_stroke_width(1.0);
    paint.set_color4f(color, None);
    canvas.draw_path(&path, paint);
}

fn unit(from: Pt, to: Pt) -> Pt {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let hypot = dx.hypot(dy);
    let length = if hypot == 0.0 { 1.0 } else { hypot };
    Pt {
        x: dx / length,
        y: dy / length,
    }
}

fn along(point: Pt, direction: Pt, distance: f64) -> Pt {
    Pt {
        x: point.x + direction.x * distance,
        y: point.y + direction.y * distance,
    }
}

fn midpoint(a: Pt, b: Pt) -> Pt {
    Pt {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
    }
}

fn draw_crop_handles(state: &mut SkiaState, canvas: &Canvas, frame: &Quad, color: Color4f) {
    let mut lines: Vec<Vec<Pt>> = Vec::with_capacity(8);
    for index in 0..4 {
        let corner = frame[index];
        let next = frame[(index + 1) % 4];
        let previous = frame[(index + 3) % 4];
        lines.push(vec![
            along(corner, unit(corner, previous), CORNER_LENGTH),
            corner,
            along(corner, unit(corner, next), CORNER_LENGTH),
        ]);
    }
    let edge_handles: [(&str, Pt); 4] = [
        ("n", midpoint(frame[0], frame[1])),
        ("e", midpoint(frame[1], frame[2])),
        ("s", midpoint(frame[2], frame[3])),
        ("w", midpoint(frame[3], frame[0])),
    ];
    for (handle, point) in edge_handles {
        let (from, to) = if handle == "n" || handle == "s" {
            (frame[0], frame[1])
        } else {
            (frame[1], frame[2])
        };
        let direction = unit(from, to);
        lines.push(vec![
            along(point, direction, -EDGE_LENGTH / 2.0),
            along(point, direction, EDGE_LENGTH / 2.0),
        ]);
    }
    let white = Color4f::new(1.0, 1.0, 1.0, 1.0);
    for line in &lines {
        stroke_line(state, canvas, line, THICKNESS + 2.0, color);
    }
    for line in &lines {
        stroke_line(state, canvas, line, THICKNESS, white);
    }
}

fn draw_image_handles(state: &mut SkiaState, canvas: &Canvas, image: &Quad, color: Color4f) {
    state.paints.aux_fill.set_mask_filter(None);
    state.paints.aux_stroke.set_path_effect(None);
    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_color4f(color, None);
    for point in image {
        state
            .paints
            .aux_fill
            .set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        canvas.draw_circle(
            (point.x as f32, point.y as f32),
            IMAGE_HANDLE_RADIUS,
            &state.paints.aux_fill,
        );
        canvas.draw_circle(
            (point.x as f32, point.y as f32),
            IMAGE_HANDLE_RADIUS,
            &state.paints.aux_stroke,
        );
    }
}

/// `drawImageCrop(r, canvas, graph, edit, preview)` (`image-crop.ts:146`).
pub fn draw_image_crop(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    edit: Option<&ImageEdit>,
    preview: Option<crate::RotationPreview<'_>>,
) {
    let Some(edited) = edited_image(state, graph, edit) else {
        return;
    };
    let nw = num(&edited.node.width);
    let nh = num(&edited.node.height);
    let Some(local_quad) = image_crop_quad(&edited.transform, nw, nh) else {
        return;
    };
    let matrix = screen_matrix(
        graph,
        edited.node,
        preview,
        state.pan_x,
        state.pan_y,
        state.zoom,
    );
    let to_screen = |pt: Pt| {
        let (x, y) = map_point(&matrix, pt.x, pt.y);
        Pt { x, y }
    };
    let frame: Quad = [
        to_screen(Pt { x: 0.0, y: 0.0 }),
        to_screen(Pt { x: nw, y: 0.0 }),
        to_screen(Pt { x: nw, y: nh }),
        to_screen(Pt { x: 0.0, y: nh }),
    ];
    let image: Quad = [
        to_screen(local_quad[0]),
        to_screen(local_quad[1]),
        to_screen(local_quad[2]),
        to_screen(local_quad[3]),
    ];

    draw_ghost(state, canvas, graph, &edited, preview);
    let color = state.sel_color(1.0);
    outline_quad(state, canvas, &image, color);
    outline_quad(state, canvas, &frame, color);
    draw_image_handles(state, canvas, &image, color);
    if edited.croppable {
        draw_crop_handles(state, canvas, &frame, color);
    }
}
