//! `canvas/scene.ts`'s stroke drawing: `paintNodeStrokes`, the branches it chooses, and the
//! helpers a section or a component set shares (`forVisibleStrokes`, the aligned vector paths,
//! the fill-side stroke geometry and the arrow heads).

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{Color, SceneNode, SceneNodeStrokeAlign, Stroke, StrokeCap};
use skia_safe::{Canvas, ClipOp, Color4f, Path, PathBuilder};

use crate::SkiaState;
use crate::colors::resolve_stroke_color;
use crate::paths::arrows::{collect_arrow_endpoints, has_trimmed_shaft, trim_arrow_shafts};
use crate::paths::{
    add_stroke_run_to_path, is_open_vector_network, stroke_runs, vector_network_to_centerline_path,
    vector_network_to_path,
};
use crate::shapes::{
    clip_node_shape, get_fill_geometry, get_stroke_geometry, get_vector_paths, node_key,
};
use crate::strokes::line::draw_line_stroke;
use crate::strokes::outlined_dashes::draw_outlined_dashes;
use crate::strokes::sides::{
    dash_effect, draw_dashed_rect_stroke, draw_individual_side_strokes, stroke_cap,
    stroke_dashes_by_outline, stroke_side_weights,
};
use crate::strokes::{
    StrokeOptions, apply_stroke_shader, configure_stroke_paint, draw_arrow_heads,
    draw_dashed_rrect_with_solid_corners, draw_rrect_stroke_with_align, draw_stroke_with_align,
    draw_styled_rrect_stroke, get_stroke_cap_entity, get_stroke_join_entity, make_stroked,
    normalize_dash_pattern, set_stroke_blend_mode,
};

fn kind_of(node: &SceneNode) -> &str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

fn items<T>(field: &scene_graph::types::Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

fn dash_of(stroke: &Stroke) -> Vec<f64> {
    normalize_dash_pattern(stroke.dash_pattern.value().map_or(&[][..], Vec::as_slice))
}

/// `vectorStrokePaths(r, node)` (`scene.ts:814`): a path per stroke run, so the corners inside a
/// run join and only its open ends take caps.
fn vector_stroke_paths(
    state: &mut SkiaState,
    node: &SceneNode,
) -> Result<Option<Rc<Vec<Path>>>, String> {
    let Some(network) = node
        .vector_network
        .value()
        .and_then(|network| network.as_ref())
    else {
        return Ok(None);
    };
    let key = node_key(node);
    if let Some(cached) = state.node_paths.vector_stroke.get(&key) {
        return Ok(Some(cached));
    }
    let mut paths = Vec::new();
    for run in stroke_runs(&network.segments)? {
        let mut builder = PathBuilder::new();
        add_stroke_run_to_path(&mut builder, &run, &network.segments, &network.vertices)?;
        paths.push(builder.detach());
    }
    if paths.is_empty() {
        return Ok(None);
    }
    Ok(Some(state.node_paths.vector_stroke.store(key, paths)))
}

/// `strokeOutlineKey(node, stroke, source)` (`scene.ts:833`): stroke outlines are cached under
/// `<nodeId>|…`, which `NodePathCaches.invalidate` removes.
fn stroke_outline_key(node: &SceneNode, stroke: &Stroke, source: &str) -> String {
    let caps = format!(
        "{:?}|{:?}",
        stroke.cap.value().map(|cap| cap.as_str()),
        stroke.join.value().map(|join| join.as_str())
    );
    format!(
        "{}|{}|{}|{}|{}",
        node_key(node),
        source,
        stroke.weight,
        caps,
        num(&node.stroke_miter_limit)
    )
}

/// `drawVectorPathStrokes(r, canvas, vectorPaths, stroke, sc, miterLimit, outlineCacheKey)`
/// (`scene.ts:841`).
fn draw_vector_path_strokes(
    state: &mut SkiaState,
    canvas: &Canvas,
    vector_paths: &[Path],
    stroke: &Stroke,
    sc: &Color,
    miter_limit: f64,
    outline_cache_key: Option<&str>,
) -> Result<(), String> {
    let dash = dash_of(stroke);
    if !dash.is_empty() {
        let paint = &mut state.paints.stroke;
        paint.set_color4f(
            Color4f::new(sc.r as f32, sc.g as f32, sc.b as f32, sc.a as f32),
            None,
        );
        paint.set_alpha_f(stroke.opacity as f32);
        paint.set_stroke_width(stroke.weight as f32);
        paint.set_stroke_cap(get_stroke_cap_entity(stroke.cap.value().copied().as_ref()));
        paint.set_stroke_join(get_stroke_join_entity(
            stroke.join.value().copied().as_ref(),
        ));
        paint.set_stroke_miter(miter_limit as f32);
        paint.set_path_effect(dash_effect(&dash, 0.0));
        for path in vector_paths {
            canvas.draw_path(path, &state.paints.stroke);
        }
        state.paints.stroke.set_path_effect(None);
        return Ok(());
    }
    let stroke_options = StrokeOptions {
        width: stroke.weight as f32,
        miter_limit: miter_limit as f32,
        cap: get_stroke_cap_entity(stroke.cap.value().copied().as_ref()),
        join: get_stroke_join_entity(stroke.join.value().copied().as_ref()),
    };
    state.paints.fill.set_color4f(
        Color4f::new(sc.r as f32, sc.g as f32, sc.b as f32, sc.a as f32),
        None,
    );
    state.paints.fill.set_alpha_f(stroke.opacity as f32);
    if let Some(key) = outline_cache_key
        && let Some(cached) = state.node_paths.stroke_outline.get(key)
    {
        for outline in cached.iter() {
            canvas.draw_path(outline, &state.paints.fill);
        }
        return Ok(());
    }
    let mut outlines = Vec::new();
    for path in vector_paths {
        if let Some(outline) = make_stroked(path, &stroke_options) {
            outlines.push(outline);
        }
    }
    for outline in &outlines {
        canvas.draw_path(outline, &state.paints.fill);
    }
    // Drawing copies the outline, so one without a cache key is done with here.
    if let Some(key) = outline_cache_key {
        state
            .node_paths
            .stroke_outline
            .store(key.to_owned(), outlines);
    }
    Ok(())
}

/// `isRectangularType(type)` (`renderer.ts:463`): a type whose dashes Figma lays out by side.
fn is_rectangular_type(kind: &str) -> bool {
    matches!(
        kind,
        "FRAME"
            | "RECTANGLE"
            | "ROUNDED_RECTANGLE"
            | "COMPONENT"
            | "INSTANCE"
            | "SECTION"
            | "GROUP"
    )
}

/// `drawFigmaDashes(r, canvas, node, stroke)` (`scene.ts:895`): Figma's dash layout on a
/// rectangle, frame, section or component set; false when it does not cover the stroke.
pub fn draw_figma_dashes(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
) -> bool {
    let dash = dash_of(stroke);
    if dash.is_empty() {
        return false;
    }
    if stroke_dashes_by_outline(node, stroke) {
        draw_dashed_rect_stroke(
            state,
            canvas,
            node,
            stroke,
            stroke_side_weights(node, stroke),
            &dash,
        );
    } else if node
        .independent_stroke_weights
        .value()
        .copied()
        .unwrap_or(false)
    {
        return false;
    } else {
        draw_outlined_dashes(state, canvas, node, stroke, &dash);
    }
    true
}

/// `drawRegularStroke(r, canvas, node, stroke, sc)` (`scene.ts:913`).
fn draw_regular_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    sc: &Color,
) -> Result<(), String> {
    configure_stroke_paint(state, node, stroke, sc);
    let dash = dash_of(stroke);
    state.paints.stroke.set_path_effect(dash_effect(&dash, 0.0));
    let rectangular = is_rectangular_type(kind_of(node));
    let independent = node
        .independent_stroke_weights
        .value()
        .copied()
        .unwrap_or(false);
    if independent && rectangular {
        draw_individual_side_strokes(state, canvas, node, stroke);
    } else if !rectangular || !draw_figma_dashes(state, canvas, node, stroke) {
        draw_stroke_with_align(state, canvas, node, &stroke.align)?;
    }
    Ok(())
}

/// `clipToStrokeSide(r, canvas, closed, align, inside)` (`scene.ts:980`): clips to the side the
/// alignment keeps, and reports whether it clipped at all.
fn clip_to_stroke_side(
    canvas: &Canvas,
    closed: &[Path],
    align: &SceneNodeStrokeAlign,
    inside: Option<&Path>,
) -> bool {
    if matches!(align, SceneNodeStrokeAlign::Outside) && !closed.is_empty() {
        canvas.save();
        for path in closed {
            canvas.clip_path(path, ClipOp::Difference, true);
        }
        return true;
    }
    let (true, Some(inside)) = (matches!(align, SceneNodeStrokeAlign::Inside), inside) else {
        return false;
    };
    canvas.save();
    canvas.clip_path(inside, ClipOp::Intersect, true);
    true
}

/// `cachedFillUnion(r, node, fillPaths)` (`scene.ts:1002`): the fill geometry as one path, cached
/// under `<nodeId>|fill-union`.
fn cached_fill_union(state: &mut SkiaState, node: &SceneNode, fill_paths: &[Path]) -> Option<Path> {
    let key = format!("{}|fill-union", node_key(node));
    if let Some(cached) = state.node_paths.stroke_outline.get(&key) {
        return cached.first().cloned();
    }
    let united = unite_paths(fill_paths);
    if let Some(united) = &united {
        state
            .node_paths
            .stroke_outline
            .store(key, vec![united.clone()]);
    }
    united
}

/// `unitePaths(r, paths)` (`scene.ts:1016`): one path covering every path given, or none when a
/// union fails.
fn unite_paths(paths: &[Path]) -> Option<Path> {
    let mut united = paths.first()?.clone();
    for path in &paths[1..] {
        united = skia_safe::op(&united, path, skia_safe::PathOp::Union)?;
    }
    Some(united)
}

/// `drawAlignedVectorPathStrokes(r, canvas, node, vectorPaths, stroke, sc)` (`scene.ts:936`): a
/// vector's paths on the side its alignment takes, as a shape's stroke is.
fn draw_aligned_vector_path_strokes(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    vector_paths: &[Path],
    stroke: &Stroke,
    sc: &Color,
) -> Result<(), String> {
    let miter = num(&node.stroke_miter_limit);
    // `vectorNetworkToPath` lists a path for each region, then one for the open segments.
    let regions = node
        .vector_network
        .value()
        .and_then(|network| network.as_ref())
        .map_or(0, |network| network.regions.len());
    let split = regions.min(vector_paths.len());
    let (closed, open) = vector_paths.split_at(split);
    let inside = if matches!(stroke.align, SceneNodeStrokeAlign::Inside) && !closed.is_empty() {
        unite_paths(closed)
    } else {
        None
    };
    let sided = clip_to_stroke_side(canvas, closed, &stroke.align, inside.as_ref());
    if !sided {
        let key = stroke_outline_key(node, stroke, "regions");
        draw_vector_path_strokes(state, canvas, vector_paths, stroke, sc, miter, Some(&key))?;
        return Ok(());
    }
    let mut doubled = stroke.clone();
    doubled.weight = stroke.weight * 2.0;
    let doubled_key = stroke_outline_key(node, &doubled, "closed");
    draw_vector_path_strokes(
        state,
        canvas,
        closed,
        &doubled,
        sc,
        miter,
        Some(&doubled_key),
    )?;
    canvas.restore();
    if !open.is_empty() {
        let open_key = stroke_outline_key(node, stroke, "open");
        draw_vector_path_strokes(state, canvas, open, stroke, sc, miter, Some(&open_key))?;
    }
    Ok(())
}

/// `drawVectorStrokeGeometry(r, canvas, sg, sc, opacity)` (`scene.ts:800`).
fn draw_vector_stroke_geometry(
    state: &mut SkiaState,
    canvas: &Canvas,
    sg: &[Path],
    sc: &Color,
    opacity: f64,
) {
    state.paints.fill.set_color4f(
        Color4f::new(sc.r as f32, sc.g as f32, sc.b as f32, sc.a as f32),
        None,
    );
    state.paints.fill.set_alpha_f(opacity as f32);
    for path in sg {
        canvas.draw_path(path, &state.paints.fill);
    }
}

/// `drawFillSideStrokeGeometry(r, canvas, node, stroke, sc, sg)` (`scene.ts:1070`).
fn draw_fill_side_stroke_geometry(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    sc: &Color,
    sg: &[Path],
) -> Result<(), String> {
    let fill_paths = get_fill_geometry(state, node);
    let open_network = node
        .vector_network
        .value()
        .and_then(|network| network.as_ref())
        .is_some_and(is_open_vector_network);
    let sideable = fill_paths.is_some() && !open_network;
    let inside = if sideable && matches!(stroke.align, SceneNodeStrokeAlign::Inside) {
        fill_paths
            .as_ref()
            .and_then(|paths| cached_fill_union(state, node, paths))
    } else {
        None
    };
    let filled = match (sideable, fill_paths.as_deref()) {
        (true, Some(paths)) => clip_to_stroke_side(canvas, paths, &stroke.align, inside.as_ref()),
        _ => false,
    };
    if !filled {
        draw_vector_stroke_geometry(state, canvas, sg, sc, stroke.opacity);
        return Ok(());
    }
    draw_vector_stroke_geometry(state, canvas, sg, sc, stroke.opacity);
    canvas.restore();
    Ok(())
}

/// `drawNodeStroke` (`scene.ts:1027`): saved stroke geometry first, then the vector's own paths,
/// then the outline.
#[expect(
    clippy::too_many_arguments,
    reason = "the signature is canvas/scene.ts's drawNodeStroke, so the port stays a line-by-line match"
)]
fn stroke_node_with_style(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    sc: &Color,
    sg: Option<&Rc<Vec<Path>>>,
    vector_paths: Option<&Rc<Vec<Path>>>,
    vector_stroke: Option<&Rc<Vec<Path>>>,
) -> Result<(), String> {
    let has_visible_fill = items(&node.fills).iter().any(|fill| fill.visible);
    let centerline = vector_stroke.is_some()
        && matches!(stroke.align, SceneNodeStrokeAlign::Center)
        && num(&node.corner_radius) == 0.0
        && kind_of(node) == "VECTOR"
        && !has_visible_fill;
    if centerline && let Some(vector_stroke) = vector_stroke {
        let key = stroke_outline_key(node, stroke, "runs");
        draw_vector_path_strokes(
            state,
            canvas,
            vector_stroke,
            stroke,
            sc,
            num(&node.stroke_miter_limit),
            Some(&key),
        )?;
        return Ok(());
    }
    if let Some(sg) = sg {
        if kind_of(node) == "VECTOR" && !matches!(stroke.align, SceneNodeStrokeAlign::Center) {
            return draw_fill_side_stroke_geometry(state, canvas, node, stroke, sc, sg);
        }
        if !matches!(stroke.align, SceneNodeStrokeAlign::Inside) {
            if matches!(kind_of(node), "VECTOR" | "TEXT") {
                draw_vector_stroke_geometry(state, canvas, sg, sc, stroke.opacity);
            } else {
                draw_regular_stroke(state, canvas, node, stroke, sc)?;
            }
            return Ok(());
        }
        canvas.save();
        clip_node_shape(state, canvas, node)?;
        draw_vector_stroke_geometry(state, canvas, sg, sc, stroke.opacity);
        canvas.restore();
        return Ok(());
    }
    if let Some(vector_paths) = vector_paths {
        draw_aligned_vector_path_strokes(state, canvas, node, vector_paths, stroke, sc)?;
    } else {
        draw_regular_stroke(state, canvas, node, stroke, sc)?;
    }
    Ok(())
}

/// `drawNodeArrowHeads(r, canvas, node, stroke, color)` (`scene.ts:1105`): arrow-cap heads for a
/// stroke on a vector's open path ends, after the shaft whichever branch drew it.
fn draw_node_arrow_heads(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    color: &Color,
) {
    if kind_of(node) != "VECTOR" {
        return;
    }
    let Some(network) = node
        .vector_network
        .value()
        .and_then(|network| network.as_ref())
    else {
        return;
    };
    let cap = stroke_cap(node, stroke).unwrap_or(StrokeCap::None);
    let endpoints = collect_arrow_endpoints(network, cap);
    if !endpoints.is_empty() {
        draw_arrow_heads(
            state,
            canvas,
            &endpoints,
            stroke.weight,
            color,
            stroke.opacity,
        );
    }
}

/// `forVisibleStrokes(r, node, graph, draw)` (`scene.ts:573`): every stroke a node draws passes
/// through here, so a gradient or image stroke gets its shader here, and it is cleared before the
/// next stroke.
pub fn for_visible_strokes(
    state: &mut SkiaState,
    node: &SceneNode,
    graph: &Graph,
    draw: &mut dyn FnMut(&mut SkiaState, &Stroke, &Color) -> Result<(), String>,
) -> Result<(), String> {
    for (index, stroke) in items(&node.strokes).iter().enumerate() {
        if !stroke.visible {
            continue;
        }
        let draws = apply_stroke_shader(state, stroke, index, node, graph);
        set_stroke_blend_mode(state, stroke.blend_mode.value().map(|mode| mode.as_str()));
        let result = if draws {
            let color = resolve_stroke_color(stroke, index, node, graph);
            draw(state, stroke, &color)
        } else {
            Ok(())
        };
        state.paints.stroke.set_shader(None);
        state.paints.fill.set_shader(None);
        set_stroke_blend_mode(state, Some("NORMAL"));
        result?;
    }
    Ok(())
}

/// `paintNodeStrokes(r, canvas, node, graph, sg, vectorPaths, vectorStroke)` (`scene.ts:1117`).
fn paint_node_strokes_inner(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
    sg: Option<&Rc<Vec<Path>>>,
    vector_paths: Option<&Rc<Vec<Path>>>,
    vector_stroke: Option<&Rc<Vec<Path>>>,
) -> Result<(), String> {
    for_visible_strokes(state, node, graph, &mut |state, stroke, color| {
        if kind_of(node) == "LINE" {
            return draw_line_stroke(state, canvas, node, stroke, color);
        }
        let has_dash = !dash_of(stroke).is_empty();
        if has_dash
            && kind_of(node) == "VECTOR"
            && let Some(network) = node
                .vector_network
                .value()
                .and_then(|network| network.as_ref())
        {
            let centerline = vector_network_to_centerline_path(network, num(&node.corner_radius))?;
            draw_vector_path_strokes(
                state,
                canvas,
                std::slice::from_ref(&centerline),
                stroke,
                color,
                num(&node.stroke_miter_limit),
                None,
            )?;
            draw_node_arrow_heads(state, canvas, node, stroke, color);
            return Ok(());
        }
        let cap = stroke_cap(node, stroke).unwrap_or(StrokeCap::None);
        if sg.is_none()
            && matches!(stroke.align, SceneNodeStrokeAlign::Center)
            && kind_of(node) == "VECTOR"
            && let Some(network) = node
                .vector_network
                .value()
                .and_then(|network| network.as_ref())
            && has_trimmed_shaft(network, cap)
        {
            // The line stops short of a triangle or equilateral head, so it is stroked from its
            // own pulled-back copy rather than the cached paths.
            let network = trim_arrow_shafts(network, cap, stroke.weight)?;
            let paths = vector_network_to_path(&network, num(&node.corner_radius))?;
            draw_vector_path_strokes(
                state,
                canvas,
                &paths,
                stroke,
                color,
                num(&node.stroke_miter_limit),
                None,
            )?;
            draw_node_arrow_heads(state, canvas, node, stroke, color);
            return Ok(());
        }
        stroke_node_with_style(
            state,
            canvas,
            node,
            stroke,
            color,
            sg,
            vector_paths,
            vector_stroke,
        )?;
        draw_node_arrow_heads(state, canvas, node, stroke, color);
        Ok(())
    })
}

/// `paintShapeContent`'s stroke stage (`scene.ts:1185`): the paths a stroke draws, then every
/// visible stroke with its alignment, dashes and arrow heads. A path Skia cannot build is
/// reported against the node, as `renderNode`'s catch reports a throw.
pub fn paint_node_strokes(state: &mut SkiaState, canvas: &Canvas, node: &SceneNode, graph: &Graph) {
    let sg = if items(&node.stroke_geometry).is_empty() {
        None
    } else {
        get_stroke_geometry(state, node)
    };
    let vector = kind_of(node) == "VECTOR";
    let result = (|| -> Result<(), String> {
        let vector_paths = if vector {
            get_vector_paths(state, node)?
        } else {
            None
        };
        let vector_stroke = if vector {
            vector_stroke_paths(state, node)?
        } else {
            None
        };
        paint_node_strokes_inner(
            state,
            canvas,
            node,
            graph,
            sg.as_ref(),
            vector_paths.as_ref(),
            vector_stroke.as_ref(),
        )
    })();
    if let Err(message) = result
        && let Some(node_id) = node.id.value()
    {
        state.report_draw_failure(node_id, &message);
    }
}

/// `renderSection`'s stroke loop (`scene.ts:600`) with Figma's dashes first and the aligned
/// rounded box otherwise, for R7's `renderSection`.
pub fn section_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    color: &Color,
    rrect: &skia_safe::RRect,
) -> Result<(), String> {
    configure_stroke_paint(state, node, stroke, color);
    if node
        .independent_stroke_weights
        .value()
        .copied()
        .unwrap_or(false)
    {
        draw_individual_side_strokes(state, canvas, node, stroke);
        return Ok(());
    }
    if !draw_figma_dashes(state, canvas, node, stroke) {
        draw_rrect_stroke_with_align(state, canvas, rrect, node, stroke);
    }
    Ok(())
}

/// `renderComponentSet`'s stroke loop (`scene.ts:626`), for R7's `renderComponentSet`.
pub fn component_set_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    color: &Color,
    rrect: &skia_safe::RRect,
) {
    // `renderComponentSet` configures the paint before its dash branches, so Figma's dashes draw
    // in the stroke's own colour.
    configure_stroke_paint(state, node, stroke, color);
    let dash = dash_of(stroke);
    if draw_figma_dashes(state, canvas, node, stroke) {
        return;
    }
    let dash_phase = stroke
        .dash_pattern
        .value()
        .and_then(|dash| dash.get(1))
        .copied()
        .unwrap_or(0.0);
    if !dash.is_empty() {
        draw_dashed_rrect_with_solid_corners(
            state,
            canvas,
            node,
            stroke,
            color,
            num(&node.corner_radius)
                .min(num(&node.width) / 2.0)
                .min(num(&node.height) / 2.0),
            dash_phase,
        );
    } else {
        draw_styled_rrect_stroke(state, canvas, rrect, node, stroke, color, dash_phase);
    }
}
