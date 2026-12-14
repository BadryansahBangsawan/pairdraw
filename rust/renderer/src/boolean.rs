//! `canvas/boolean.ts`: a boolean operation's result path, and the fills and strokes it draws.
//!
//! The shape side of `boolean.ts` lives in `core-skia-paths` (`source.rs`, on Skia's own path
//! operations); this module holds the renderer's half: the operands of the operation as the
//! renderer builds them, `withRoundedCorners` on the combined path, and the paint pass Figma
//! gives a boolean (fills, then inner shadows, then strokes).

use std::cell::RefCell;

use core_skia_paths::{FigmaOp, ShapeSource, combine_all, fill_geometry_path, to_svg};
use scene_graph::scene::Graph;
use scene_graph::scene::values::num;
use scene_graph::types::{
    Field, KeyOrder, SceneNode, Vector, VectorRegion, VectorSegment, VectorVertex, WindingRule,
};
use skia_safe::{Canvas, ClipOp, Path, PathBuilder};

use crate::SkiaState;
use crate::colors::resolve_stroke_color;
use crate::fills::apply_fill;
use crate::paths::add_open_segments_to_path;
use crate::shadows::{EffectPass, render_effects};
use crate::shapes::{get_fill_geometry, get_vector_paths, make_node_shape_path};
use crate::strokes::configure_stroke_paint;

fn kind_of(node: &SceneNode) -> &str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

/// A layer's shape calls, over the renderer's state: the seam `core-skia-paths` reads a layer's
/// geometry through (`ShapeSource`).
struct RenderShapeSource<'a> {
    state: RefCell<&'a mut SkiaState>,
}

impl ShapeSource for RenderShapeSource<'_> {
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
}

/// A vector network as `parseSVGPath` returns one, kept as the typed model so
/// `addOpenSegmentsToPath` can read it.
#[derive(Default)]
struct ParsedNetwork {
    vertices: Vec<VectorVertex>,
    segments: Vec<VectorSegment>,
    regions: Vec<VectorRegion>,
}

fn point_of(value: &serde_json::Value) -> Vector {
    Vector {
        x: value["x"].as_f64().unwrap_or(f64::NAN),
        y: value["y"].as_f64().unwrap_or(f64::NAN),
    }
}

/// `parseSVGPath(path.toSVGString(), 'NONZERO', { includeOpenRegions: true })`: the network the
/// combined path describes, or an empty one when the data does not parse, as the TS parser answers.
fn parse_network(svg: &str) -> ParsedNetwork {
    let Ok(parsed) = sg_parse_path::parse_svg_path(
        svg.to_owned(),
        serde_json::Value::from("NONZERO"),
        serde_json::json!({ "includeOpenRegions": true }),
    ) else {
        return ParsedNetwork::default();
    };
    let mut network = ParsedNetwork::default();
    if let Some(vertices) = parsed["vertices"].as_array() {
        for vertex in vertices {
            network.vertices.push(VectorVertex {
                corner_radius: Field::Absent,
                handle_mirroring: Field::Absent,
                stroke_cap: Field::Absent,
                stroke_join: Field::Absent,
                x: vertex["x"].as_f64().unwrap_or(f64::NAN),
                y: vertex["y"].as_f64().unwrap_or(f64::NAN),
            });
        }
    }
    if let Some(segments) = parsed["segments"].as_array() {
        for segment in segments {
            network.segments.push(VectorSegment {
                start: segment["start"].as_f64().unwrap_or(f64::NAN),
                end: segment["end"].as_f64().unwrap_or(f64::NAN),
                tangent_start: point_of(&segment["tangentStart"]),
                tangent_end: point_of(&segment["tangentEnd"]),
            });
        }
    }
    if let Some(regions) = parsed["regions"].as_array() {
        for region in regions {
            let loops = region["loops"]
                .as_array()
                .map(|loops| {
                    loops
                        .iter()
                        .map(|loop_| {
                            loop_
                                .as_array()
                                .map(|indices| {
                                    indices
                                        .iter()
                                        .filter_map(serde_json::Value::as_f64)
                                        .collect()
                                })
                                .unwrap_or_default()
                        })
                        .collect()
                })
                .unwrap_or_default();
            network.regions.push(VectorRegion {
                loops,
                winding_rule: match region["windingRule"].as_str() {
                    Some("EVENODD") => WindingRule::Evenodd,
                    _ => WindingRule::Nonzero,
                },
                key_order: KeyOrder::default(),
            });
        }
    }
    network
}

/// `withRoundedCorners(r, path, radius)` (`canvas/boolean.ts:497`): every contour of `path`
/// rebuilt with its straight-line junctions rounded by `radius`.
pub fn with_rounded_corners(path: &Path, radius: f64) -> Path {
    let parsed = parse_network(&to_svg(path));
    let mut builder = PathBuilder::default();
    for region in &parsed.regions {
        for loop_ in &region.loops {
            let contour: Vec<VectorSegment> = loop_
                .iter()
                .filter_map(|index| usize::try_from(*index as i64).ok())
                .filter_map(|index| parsed.segments.get(index).cloned())
                .collect();
            // The parser answered, so the contour's vertices exist; a failing segment stops the
            // contour the way a throw would stop the TS builder.
            let _ = add_open_segments_to_path(&mut builder, &contour, &parsed.vertices, radius);
        }
    }
    let mut result = builder.detach();
    result.set_fill_type(path.fill_type());
    result
}

/// `makeBooleanOperationPath(r, node, graph)` (`canvas/boolean.ts:419`): the operation's visible
/// operands combined left to right, rounded by the node's corner radius, or the layer's saved fill
/// regions when the operands give nothing.
pub fn make_boolean_operation_path(
    state: &mut SkiaState,
    node: &SceneNode,
    graph: &Graph,
) -> Option<Path> {
    let source = RenderShapeSource {
        state: RefCell::new(state),
    };
    let ids = node.child_ids.value().cloned().unwrap_or_default();
    let mut operands: Vec<Path> = Vec::new();
    for id in ids {
        let Some(child) = graph.node(&id) else {
            continue;
        };
        if !child.visible.value().copied().unwrap_or(false) {
            continue;
        }
        if let Some(path) = core_skia_paths::transformed_shape_path(&source, graph, child) {
            operands.push(path);
        }
    }
    let result = if operands.is_empty() {
        None
    } else {
        let radius = num(&node.corner_radius);
        combine_all(&operands, operation_for_node(node)).map(|combined| {
            if radius > 0.0 {
                with_rounded_corners(&combined, radius)
            } else {
                combined
            }
        })
    };
    drop(operands);
    result.or_else(|| fill_geometry_path(&source, node))
}

/// `operationForNode(r, node)` (`canvas/boolean.ts:411`).
fn operation_for_node(node: &SceneNode) -> FigmaOp {
    node.boolean_operation
        .value()
        .and_then(|operation| FigmaOp::from_operation(operation.as_str()))
        .unwrap_or(FigmaOp::Union)
}

/// `drawAlignedStroke(r, canvas, path, stroke)` (`canvas/boolean.ts:540`): the stroke on the path
/// itself, widened and clipped to one side for an inside or outside stroke.
fn draw_aligned_stroke(
    state: &mut SkiaState,
    canvas: &Canvas,
    path: &Path,
    stroke: &scene_graph::types::Stroke,
) {
    let width = stroke.weight as f32;
    match stroke.align {
        scene_graph::types::SceneNodeStrokeAlign::Inside => {
            canvas.save();
            canvas.clip_path(path, ClipOp::Intersect, true);
            state.paints.stroke.set_stroke_width(width * 2.0);
            canvas.draw_path(path, &state.paints.stroke);
            canvas.restore();
        }
        scene_graph::types::SceneNodeStrokeAlign::Outside => {
            canvas.save();
            canvas.clip_path(path, ClipOp::Difference, true);
            state.paints.stroke.set_stroke_width(width * 2.0);
            canvas.draw_path(path, &state.paints.stroke);
            canvas.restore();
        }
        _ => {
            state.paints.stroke.set_stroke_width(width);
            canvas.draw_path(path, &state.paints.stroke);
        }
    }
}

/// Between a boolean's fills and its strokes: its inner shadows (`renderEffects(..., 'inner')`).
pub type Between<'a> = &'a mut dyn FnMut(&mut SkiaState, &Canvas) -> Result<(), String>;

/// `paintBooleanOperation(r, canvas, node, graph, between)` (`canvas/boolean.ts:509`): the
/// operation's fills, then `between` (its inner shadows), then its strokes.
pub fn paint_boolean_operation(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
    mut between: Option<Between<'_>>,
) -> Result<(), String> {
    let Some(path) = make_boolean_operation_path(state, node, graph) else {
        return Ok(());
    };
    for (fill_index, fill) in node
        .fills
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        if !fill.visible || !apply_fill(state, fill, fill_index, node, graph) {
            continue;
        }
        state.paints.fill.set_alpha_f(fill.opacity as f32);
        canvas.draw_path(&path, &state.paints.fill);
        state.paints.fill.set_shader(None);
    }
    if let Some(between) = between.as_mut() {
        between(state, canvas)?;
    }
    for stroke in node.strokes.value().map(Vec::as_slice).unwrap_or_default() {
        if !stroke.visible {
            continue;
        }
        let color = resolve_stroke_color(stroke, 0, node, graph);
        configure_stroke_paint(state, node, stroke, &color);
        draw_aligned_stroke(state, canvas, &path, stroke);
    }
    Ok(())
}

/// `renderBooleanOperation(r, canvas, node, graph)` (`canvas/boolean.ts:559`): the operation with
/// its effects, its inner shadows between its fills and strokes.
pub fn render_boolean_operation(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    graph: &Graph,
) -> Result<(), String> {
    render_effects(state, canvas, node, graph, EffectPass::Behind)?;
    let mut inner = |state: &mut SkiaState, canvas: &Canvas| {
        render_effects(state, canvas, node, graph, EffectPass::Inner)
    };
    paint_boolean_operation(state, canvas, node, graph, Some(&mut inner))?;
    render_effects(state, canvas, node, graph, EffectPass::Front)?;
    Ok(())
}

/// Whether the node draws as a boolean operation, for the callers that must not draw it as a box.
pub fn is_boolean_operation(node: &SceneNode) -> bool {
    kind_of(node) == "BOOLEAN_OPERATION"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::derived::is_path_text_with_stroke_geometry;
    use scene_graph::types::{DerivedTextGlyph, GeometryPath, JsString, TextPathData};
    use skia_safe::{PathBuilder, Rect};

    fn square() -> Path {
        let mut builder = PathBuilder::default();
        builder.add_rect(Rect::new(0.0, 0.0, 100.0, 100.0), None, None);
        builder.detach()
    }

    fn text_node() -> SceneNode {
        scene_graph::scene::defaults::create_default_node(
            JsString::from("0:3"),
            "TEXT",
            &scene_graph::types::NodePatch::default(),
        )
        .expect("a default text node")
    }

    fn a_glyph() -> DerivedTextGlyph {
        DerivedTextGlyph {
            advance: Field::Value(1.0),
            commands_blob: vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 0],
            emoji_code_points: Field::Absent,
            emoji_image_set: Field::Absent,
            first_character: Field::Value(0.0),
            font_size: 10.0,
            rotation: Field::Absent,
            scale_x: Field::Absent,
            scale_y: Field::Absent,
            x: 0.0,
            y: 0.0,
        }
    }

    fn a_text_path() -> TextPathData {
        TextPathData {
            forward: true,
            network: scene_graph::types::VectorNetwork {
                regions: Vec::new(),
                segments: Vec::new(),
                vertices: Vec::new(),
            },
            normalized_size: Vector { x: 10.0, y: 10.0 },
            start_segment: Field::Absent,
            t_value: 0.0,
        }
    }

    fn a_stroke_geometry() -> GeometryPath {
        GeometryPath {
            commands_blob: vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 0],
            fill_style_id: Field::Absent,
            fills: Field::Absent,
            winding_rule: WindingRule::Nonzero,
        }
    }

    #[test]
    fn a_square_network_parses_to_one_closed_region() {
        let parsed = parse_network("M0 0L10 0L10 10L0 10L0 0Z");
        assert_eq!(parsed.vertices.len(), 4);
        assert_eq!(parsed.segments.len(), 4);
        assert_eq!(parsed.regions.len(), 1);
        assert_eq!(parsed.regions[0].loops, vec![vec![0.0, 1.0, 2.0, 3.0]]);
        assert_eq!(parsed.regions[0].winding_rule, WindingRule::Nonzero);
    }

    #[test]
    fn unparsable_path_data_is_an_empty_network() {
        let parsed = parse_network("not a path");
        assert!(parsed.vertices.is_empty());
        assert!(parsed.segments.is_empty());
        assert!(parsed.regions.is_empty());
    }

    #[test]
    fn rounded_corners_cut_the_corners_and_keep_the_box() {
        let rounded = with_rounded_corners(&square(), 10.0);
        let bounds = rounded.bounds();
        assert!((bounds.left - 0.0).abs() < 0.01);
        assert!((bounds.top - 0.0).abs() < 0.01);
        assert!((bounds.right - 100.0).abs() < 0.01);
        assert!((bounds.bottom - 100.0).abs() < 0.01);
        // A radius-10 corner leaves (0.5, 0.5) outside the contour; the middle stays inside.
        assert!(!rounded.contains((0.5, 0.5)));
        assert!(rounded.contains((50.0, 50.0)));
        assert_eq!(rounded.fill_type(), square().fill_type());
    }

    #[test]
    fn a_zero_radius_changes_nothing_visible() {
        let rounded = with_rounded_corners(&square(), 0.0);
        assert!(rounded.contains((0.5, 0.5)));
        assert!(rounded.contains((50.0, 50.0)));
    }

    #[test]
    fn path_text_with_stroke_geometry_needs_every_part() {
        let mut node = text_node();
        node.text_path_data = Field::Value(Some(a_text_path()));
        node.derived_text_glyphs = Field::Value(Some(vec![a_glyph()]));
        node.stroke_geometry = Field::Value(vec![a_stroke_geometry()]);
        assert!(is_path_text_with_stroke_geometry(&node));

        node.stroke_geometry = Field::Value(Vec::new());
        assert!(!is_path_text_with_stroke_geometry(&node));

        node.stroke_geometry = Field::Value(vec![a_stroke_geometry()]);
        node.derived_text_glyphs = Field::Value(Some(Vec::new()));
        assert!(!is_path_text_with_stroke_geometry(&node));

        node.derived_text_glyphs = Field::Value(Some(vec![a_glyph()]));
        node.text_path_data = Field::Value(None);
        assert!(!is_path_text_with_stroke_geometry(&node));
    }

    #[test]
    fn a_box_is_not_path_text() {
        let mut node = text_node();
        node.type_ = Field::Value(scene_graph::types::NodeType::Rectangle);
        node.text_path_data = Field::Value(Some(a_text_path()));
        node.derived_text_glyphs = Field::Value(Some(vec![a_glyph()]));
        node.stroke_geometry = Field::Value(vec![a_stroke_geometry()]);
        assert!(!is_path_text_with_stroke_geometry(&node));
    }

    #[test]
    fn a_boolean_operation_is_recognized_by_type() {
        let mut node = text_node();
        assert!(!is_boolean_operation(&node));
        node.type_ = Field::Value(scene_graph::types::NodeType::BooleanOperation);
        assert!(is_boolean_operation(&node));
    }
}
