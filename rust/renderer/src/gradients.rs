//! `canvas/gradients/diamond.ts` and the gradient and mesh paint branches of `canvas/fills.ts`.

use scene_graph::matrix::{multiply, scaled};
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{
    Color, Fill, GradientStop, Matrix as SgMatrix, MeshGradientPoint, SceneNode, Stroke,
};
use skia_safe::gradient::{Colors, Gradient, Interpolation, shaders};
use skia_safe::runtime_effect::ChildPtr;
use skia_safe::vertices::{Builder, BuilderFlags, VertexMode};
use skia_safe::{
    BlendMode, Color4f, Data, FilterMode, Matrix, Paint, PictureRecorder, Point, Rect,
    RuntimeEffect, Shader, TileMode,
};

use crate::colors::{drawn_color, resolve_fill_color, resolve_stroke_color};
use crate::{SkiaState, sk_matrix};

/// `DIAMOND_GRADIENT` (`canvas/gradients/diamond.ts:5`): verbatim SkSL source.
const DIAMOND_GRADIENT: &str = "
uniform shader ramp;
half4 main(float2 position) {
  float2 distance = abs(position - float2(0.5));
  return ramp.eval(float2(2.0 * (distance.x + distance.y), 0.0));
}
";

/// `makeGradientLocalMatrix(r, width, height, transform)` (`canvas/fills.ts:415`).
pub fn make_gradient_local_matrix(width: f64, height: f64, transform: &SgMatrix) -> Matrix {
    let t = sg_gradient::invert_gradient_transform([
        transform.m00,
        transform.m01,
        transform.m02,
        transform.m10,
        transform.m11,
        transform.m12,
    ]);
    let w = if width != 0.0 && !width.is_nan() {
        width
    } else {
        1.0
    };
    let h = if height != 0.0 && !height.is_nan() {
        height
    } else {
        1.0
    };
    let mat = multiply(
        &scaled(w, h, 0.0, 0.0),
        &[t[0], t[1], t[2], t[3], t[4], t[5], 0.0, 0.0, 1.0],
    );
    sk_matrix(&mat)
}

/// `makeDiamondGradient(r, colors, positions, localMatrix)` (`canvas/gradients/diamond.ts:14`).
pub fn make_diamond_gradient(
    state: &mut SkiaState,
    colors: &[Color4f],
    positions: &[f32],
    local_matrix: &Matrix,
) -> Option<Shader> {
    if state.diamond_gradient_effect.is_none() {
        let effect = RuntimeEffect::make_for_shader(DIAMOND_GRADIENT, None).ok()?;
        state.diamond_gradient_effect = Some(effect);
    }
    let effect = state.diamond_gradient_effect.as_ref()?;
    let gradient_colors = Colors::new(colors, Some(positions), TileMode::Clamp, None);
    let gradient = Gradient::new(gradient_colors, Interpolation::default());
    let ramp = shaders::linear_gradient(
        (Point::new(0.0, 0.0), Point::new(1.0, 0.0)),
        &gradient,
        None,
    )?;
    effect.make_shader(
        Data::new_empty(),
        &[ChildPtr::Shader(ramp)],
        Some(local_matrix),
    )
}

/// Core gradient shader builder shared by fills and strokes (`canvas/fills.ts:443`).
pub fn apply_gradient_to_paint(
    state: &mut SkiaState,
    fill_type: &str,
    stops: &[GradientStop],
    transform: &SgMatrix,
    node: &SceneNode,
    paint: &mut Paint,
    mut resolve_stop: impl FnMut(&Color, usize) -> Color,
) -> bool {
    let mut colors = Vec::with_capacity(stops.len());
    let mut positions = Vec::with_capacity(stops.len());
    for (index, stop) in stops.iter().enumerate() {
        let c = resolve_stop(&stop.color, index);
        colors.push(Color4f::new(c.r as f32, c.g as f32, c.b as f32, c.a as f32));
        positions.push(stop.position as f32);
    }

    let w = num(&node.width);
    let h = num(&node.height);
    let local_matrix = make_gradient_local_matrix(w, h, transform);

    let shader = match fill_type {
        "GRADIENT_LINEAR" => {
            let gc = Colors::new(&colors, Some(&positions), TileMode::Clamp, None);
            let grad = Gradient::new(gc, Interpolation::default());
            shaders::linear_gradient(
                (Point::new(0.0, 0.5), Point::new(1.0, 0.5)),
                &grad,
                Some(&local_matrix),
            )
        }
        "GRADIENT_DIAMOND" => make_diamond_gradient(state, &colors, &positions, &local_matrix),
        "GRADIENT_RADIAL" => {
            let gc = Colors::new(&colors, Some(&positions), TileMode::Clamp, None);
            let grad = Gradient::new(gc, Interpolation::default());
            shaders::radial_gradient((Point::new(0.5, 0.5), 0.5), &grad, Some(&local_matrix))
        }
        "GRADIENT_ANGULAR" => {
            let gc = Colors::new(&colors, Some(&positions), TileMode::Clamp, None);
            let grad = Gradient::new(gc, Interpolation::default());
            shaders::sweep_gradient(
                Point::new(0.5, 0.5),
                (0.0, 360.0),
                &grad,
                Some(&local_matrix),
            )
        }
        _ => None,
    };

    let Some(shader) = shader else {
        return false;
    };
    paint.set_shader(shader);
    true
}

/// `applyGradientFill(r, fill, node, graph)` (`canvas/fills.ts:443`) on `state.paints.fill`.
pub fn apply_gradient_fill(
    state: &mut SkiaState,
    fill: &Fill,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    let Some(stops) = fill.gradient_stops.value() else {
        return false;
    };
    let Some(transform) = fill.gradient_transform.value() else {
        return false;
    };
    let mut paint = state.paints.fill.clone();
    let applied = apply_gradient_to_paint(
        state,
        fill.type_.as_str(),
        stops,
        transform,
        node,
        &mut paint,
        |color, stop_index| {
            let mut stop_fill = fill.clone();
            stop_fill.color = color.clone();
            resolve_fill_color(&stop_fill, stop_index, node, graph)
        },
    );
    if applied {
        state.paints.fill = paint;
    }
    applied
}

/// Gradient stroke hook for `applyStrokeShader` (`canvas/strokes.ts:259`): sets the shader on both
/// `state.paints.stroke` and `state.paints.fill`.
pub fn apply_gradient_stroke(
    state: &mut SkiaState,
    stroke: &Stroke,
    stroke_index: usize,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    let Some(stops) = stroke.gradient_stops.value() else {
        return false;
    };
    let Some(transform) = stroke.gradient_transform.value() else {
        return false;
    };
    let mut stroke_paint = state.paints.stroke.clone();
    let mut fill_paint = state.paints.fill.clone();
    let mut resolve = |color: &Color, _stop_index: usize| {
        let mut s = stroke.clone();
        s.color = color.clone();
        resolve_stroke_color(&s, stroke_index, node, graph)
    };
    let a = apply_gradient_to_paint(
        state,
        stroke.type_.as_str(),
        stops,
        transform,
        node,
        &mut stroke_paint,
        &mut resolve,
    );
    let b = apply_gradient_to_paint(
        state,
        stroke.type_.as_str(),
        stops,
        transform,
        node,
        &mut fill_paint,
        &mut resolve,
    );
    if a {
        state.paints.stroke = stroke_paint;
    }
    if b {
        state.paints.fill = fill_paint;
    }
    a && b
}

/// `isMeshFill(fill)` (`packages/scene-graph/src/gradient.ts:23`).
pub fn is_mesh_params<'a>(
    fill_type: &str,
    columns: Option<f64>,
    rows: Option<f64>,
    points: Option<&'a [MeshGradientPoint]>,
) -> Option<(usize, usize, &'a [MeshGradientPoint])> {
    if fill_type != "MESH" {
        return None;
    }
    let cols = columns?;
    let r = rows?;
    let pts = points?;
    if cols <= 0.0
        || r <= 0.0
        || !cols.is_finite()
        || !r.is_finite()
        || cols.fract() != 0.0
        || r.fract() != 0.0
    {
        return None;
    }
    let expected = sg_gradient::mesh_point_count(cols, r);
    if (pts.len() as f64) != expected {
        return None;
    }
    Some((cols as usize, r as usize, pts))
}

/// Core mesh shader builder shared by fills and strokes (`canvas/fills.ts:300`).
pub fn apply_mesh_to_paint(
    fill_type: &str,
    mesh_columns: Option<f64>,
    mesh_rows: Option<f64>,
    mesh_points: Option<&[MeshGradientPoint]>,
    node: &SceneNode,
    paint: &mut Paint,
    mut resolve_point: impl FnMut(&Color, usize) -> Color,
) -> bool {
    let Some((columns, rows, points)) =
        is_mesh_params(fill_type, mesh_columns, mesh_rows, mesh_points)
    else {
        return false;
    };
    let w = num(&node.width);
    let h = num(&node.height);
    if !(w > 0.0 && h > 0.0) {
        return false;
    }

    let stride = columns + 1;
    let index_count = rows * columns * 6;
    let vertex_count = points.len();
    let mut builder = Builder::new(
        VertexMode::Triangles,
        vertex_count,
        index_count,
        BuilderFlags::HAS_COLORS,
    );

    {
        let pos_slice = builder.positions();
        for (index, point) in points.iter().enumerate() {
            let px = point.position.x.clamp(0.0, 1.0) * w;
            let py = point.position.y.clamp(0.0, 1.0) * h;
            pos_slice[index] = Point::new(px as f32, py as f32);
        }
    }
    if let Some(color_slice) = builder.colors() {
        let to_u8 = |v: f64| -> u8 {
            let scaled = (255.0 * f64::from(v as f32)).clamp(0.0, 255.0);
            (scaled + 0.5).floor() as u8
        };
        for (index, point) in points.iter().enumerate() {
            let c = resolve_point(&point.color, index);
            color_slice[index] =
                skia_safe::Color::from_argb(to_u8(c.a), to_u8(c.r), to_u8(c.g), to_u8(c.b));
        }
    }
    if let Some(index_slice) = builder.indices() {
        let mut cursor = 0;
        for row in 0..rows {
            for column in 0..columns {
                let top_left = (row * stride + column) as u16;
                let top_right = top_left + 1;
                let bottom_left = top_left + stride as u16;
                let bottom_right = bottom_left + 1;
                index_slice[cursor] = top_left;
                index_slice[cursor + 1] = bottom_left;
                index_slice[cursor + 2] = top_right;
                index_slice[cursor + 3] = top_right;
                index_slice[cursor + 4] = bottom_left;
                index_slice[cursor + 5] = bottom_right;
                cursor += 6;
            }
        }
    }

    let verts = builder.detach();
    let bounds = Rect::from_ltrb(0.0, 0.0, w as f32, h as f32);
    let mut recorder = PictureRecorder::new();
    let canvas = recorder.begin_recording(bounds, false);
    let mut vertex_paint = Paint::default();
    vertex_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    canvas.draw_vertices(&verts, BlendMode::Modulate, &vertex_paint);
    let Some(picture) = recorder.finish_recording_as_picture(None) else {
        return false;
    };
    let shader = picture.to_shader(
        (TileMode::Clamp, TileMode::Clamp),
        FilterMode::Linear,
        None,
        Some(&bounds),
    );
    paint.set_shader(shader);
    true
}

/// `applyMeshFill(r, fill, node, graph)` (`canvas/fills.ts:300`) on `state.paints.fill`.
pub fn apply_mesh_fill(
    state: &mut SkiaState,
    fill: &Fill,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    let mut paint = state.paints.fill.clone();
    let applied = apply_mesh_to_paint(
        fill.type_.as_str(),
        fill.mesh_columns.value().copied(),
        fill.mesh_rows.value().copied(),
        fill.mesh_points.value().map(Vec::as_slice),
        node,
        &mut paint,
        |color, _| drawn_color(color, graph),
    );
    if applied {
        state.paints.fill = paint;
    }
    applied
}

/// Mesh stroke hook for `applyStrokeShader` (`canvas/strokes.ts:288`).
pub fn apply_mesh_stroke(
    state: &mut SkiaState,
    stroke: &Stroke,
    stroke_index: usize,
    node: &SceneNode,
    graph: &Graph,
) -> bool {
    let mut stroke_paint = state.paints.stroke.clone();
    let mut fill_paint = state.paints.fill.clone();
    let mut resolve = |color: &Color, _| {
        let mut s = stroke.clone();
        s.color = color.clone();
        resolve_stroke_color(&s, stroke_index, node, graph)
    };
    let a = apply_mesh_to_paint(
        stroke.type_.as_str(),
        stroke.mesh_columns.value().copied(),
        stroke.mesh_rows.value().copied(),
        stroke.mesh_points.value().map(Vec::as_slice),
        node,
        &mut stroke_paint,
        &mut resolve,
    );
    let b = apply_mesh_to_paint(
        stroke.type_.as_str(),
        stroke.mesh_columns.value().copied(),
        stroke.mesh_rows.value().copied(),
        stroke.mesh_points.value().map(Vec::as_slice),
        node,
        &mut fill_paint,
        &mut resolve,
    );
    if a {
        state.paints.stroke = stroke_paint;
    }
    if b {
        state.paints.fill = fill_paint;
    }
    a && b
}
