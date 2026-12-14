//! The graph side of `canvas/boolean.ts`: a layer's shape as Skia paths, the operands of a
//! boolean operation, and what Flatten and a stroke band take from them.
//!
//! The canvas asks the renderer for a layer's geometry (`makeNodeShapePath`, `getVectorPaths`,
//! `getFillGeometry`) and for a text layer's glyph outlines. A headless engine has neither, so
//! [`ShapeSource`] is that seam: the renderer (and the SVG exporter's own outline builder) supply
//! the shapes, and everything path-op-shaped lives here, on Skia's own path operations.
//!
//! Text stays open: [`ShapeSource::text_outline`] returns `None` until the font host shapes glyphs,
//! and every path that needs one then answers `None`, as the TS editor's `getTextOutlineSupport`
//! refusing an unloaded face does.

use skia_safe::paint::Cap;
use skia_safe::{Matrix, Path, PathBuilder, Point, StrokeRec, paint};

use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::types::{
    Fill, FillType, NodeType, SceneNode, SceneNodeStrokeAlign, Stroke, StrokeCap, StrokeJoin,
    VectorNetwork,
};

use crate::{
    FigmaOp, StrokeAlign, StrokeOptions, combine_all, copy, is_even_odd, placed, stroke_outline,
    unite,
};

/// The port's error text: a graph read that fails, as the TS throw carries it.
type R<T> = Result<T, String>;

/// The renderer calls `canvas/boolean.ts` makes for a layer's geometry, as a seam a headless host
/// implements: its own outline (`makeNodeShapePath`), a vector's live paths (`getVectorPaths`), a
/// vector's saved fill regions (`getFillGeometry`), and a text layer's outlines.
pub trait ShapeSource {
    /// `makeNodeShapePath(node)` (`canvas/shapes.ts:181`, spread 0): the layer's own outline.
    fn node_shape(&self, node: &SceneNode) -> Option<Path>;

    /// `getVectorPaths(node)` (`canvas/shapes.ts`): the vector's paths, its loose segments after
    /// its regions.
    fn vector_paths(&self, node: &SceneNode) -> Option<Vec<Path>>;

    /// `getFillGeometry(node)` (`canvas/shapes.ts`): the saved fill regions the vector was drawn
    /// from, when the renderer keeps them.
    fn fill_geometry(&self, node: &SceneNode) -> Option<Vec<Path>>;

    /// `textNodeToOutlinePath(node)` (`canvas/text/outlines.ts`): a text layer's glyph outlines,
    /// or `None` while no font host can shape it.
    fn text_outline(&self, _node: &SceneNode) -> Option<Path> {
        None
    }

    /// `getTextOutlineSupport(node).supported` (`text/outlines.ts`): whether the loaded faces can
    /// outline this text. A source that knows without building the path overrides this; the
    /// default asks for the path itself.
    fn text_outline_supported(&self, node: &SceneNode) -> bool {
        self.text_outline(node).is_some()
    }

    /// `textGlyphPaths(node)` (`canvas/text/outlines.ts`): each glyph the text draws as a path of
    /// its own, or `None` while no font host can shape it.
    fn text_glyph_paths(&self, _node: &SceneNode) -> Option<Vec<Path>> {
        None
    }
}

/// The Skia cap a stored `StrokeCap` names (`getStrokeCapEntity`, `canvas/strokes.ts:37`). Arrow
/// heads paint their own ends, so they stroke with butt caps.
pub fn cap_entity(cap: Option<StrokeCap>) -> Cap {
    match cap {
        Some(StrokeCap::Round) => Cap::Round,
        Some(StrokeCap::Square) => Cap::Square,
        _ => Cap::Butt,
    }
}

/// The Skia join a stored `StrokeJoin` names (`getStrokeJoinEntity`, `canvas/strokes.ts:45`).
pub fn join_entity(join: Option<StrokeJoin>) -> paint::Join {
    match join {
        Some(StrokeJoin::Round) => paint::Join::Round,
        Some(StrokeJoin::Bevel) => paint::Join::Bevel,
        _ => paint::Join::Miter,
    }
}

fn kind(node: &SceneNode) -> Option<NodeType> {
    node.type_.value().copied()
}

fn truthy(value: Option<&bool>) -> bool {
    value.copied().unwrap_or(false)
}

fn number(value: Option<&f64>) -> f64 {
    value.copied().unwrap_or(0.0)
}

/// `hasVisibleImageFill(node)`.
fn has_visible_image_fill(node: &SceneNode) -> bool {
    node.fills.value().is_some_and(|fills| {
        fills
            .iter()
            .any(|fill| fill.visible && fill.type_ == FillType::Image)
    })
}

/// `canMakeTextSourcePath(node)`: a text layer can give its glyph outlines, and has no image fill
/// over them.
fn can_make_text_source_path(source: &dyn ShapeSource, node: &SceneNode) -> bool {
    source.text_outline_supported(node) && !has_visible_image_fill(node)
}

/// `canMakeBooleanSourcePath(node)` (`canvas/boolean.ts:39`).
pub fn can_make_boolean_source_path(source: &dyn ShapeSource, node: &SceneNode) -> bool {
    if kind(node) == Some(NodeType::Text) {
        return can_make_text_source_path(source, node) && !has_visible_image_fill(node);
    }
    !matches!(kind(node), Some(NodeType::Section | NodeType::ComponentSet))
        && !has_visible_image_fill(node)
}

/// `canContainFlattenableChildren(node)` (`canvas/boolean.ts:333`).
pub fn can_contain_flattenable_children(node: &SceneNode) -> bool {
    matches!(
        kind(node),
        Some(NodeType::Group | NodeType::Frame | NodeType::Component | NodeType::Instance)
    )
}

/// `canMakeBooleanSourceNode(node, graph)` (`canvas/boolean.ts:44`): every visible descendant a
/// container holds must give a shape too, or the operand is refused rather than half-outlined.
pub fn can_make_boolean_source_node(
    source: &dyn ShapeSource,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
) -> R<bool> {
    if !can_make_boolean_source_path(source, node) {
        return Ok(false);
    }
    if kind(node) != Some(NodeType::BooleanOperation) && !can_contain_flattenable_children(node) {
        return Ok(true);
    }
    let ids = node.child_ids.value().cloned().unwrap_or_default();
    for id in ids {
        let Some(child) = graph.node(&id) else {
            continue;
        };
        if !truthy(child.visible.value()) {
            continue;
        }
        if !can_make_boolean_source_node(source, graph, child)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `nodeHasVisibleFill(node)`.
pub fn node_has_visible_fill(node: &SceneNode) -> bool {
    node.fills
        .value()
        .is_some_and(|fills| fills.iter().any(|fill| fill.visible))
}

/// `nodeHasVisibleStroke(node)`.
pub fn node_has_visible_stroke(node: &SceneNode) -> bool {
    node.strokes.value().is_some_and(|strokes| {
        strokes
            .iter()
            .any(|stroke| stroke.visible && stroke.weight > 0.0)
    })
}

fn stroke_weight(stroke: &Stroke) -> f64 {
    stroke.weight
}

fn stroke_opacity(stroke: &Stroke) -> f64 {
    stroke.opacity
}

fn fill_opacity(fill: &Fill) -> f64 {
    fill.opacity
}

/// `drawsPaint(paint)`: visible and above 0%.
fn stroke_draws(stroke: &Stroke) -> bool {
    stroke.visible && stroke_opacity(stroke) > 0.0
}

fn fill_draws(fill: &Fill) -> bool {
    fill.visible && fill_opacity(fill) > 0.0
}

fn draws_fill(node: &SceneNode) -> bool {
    node.fills
        .value()
        .is_some_and(|fills| fills.iter().any(fill_draws))
}

fn draws_stroke(node: &SceneNode) -> bool {
    node.strokes.value().is_some_and(|strokes| {
        strokes
            .iter()
            .any(|stroke| stroke_draws(stroke) && stroke_weight(stroke) > 0.0)
    })
}

/// `isOpenVectorNetwork(network)` (`vector/connectivity.ts:97`): no region, and a vertex with one
/// segment end.
fn is_open_network(network: &VectorNetwork) -> bool {
    if !network.regions.is_empty() {
        return false;
    }
    let mut ends = vec![0_i32; network.vertices.len()];
    for segment in &network.segments {
        ends[segment.start as usize] += 1;
        ends[segment.end as usize] += 1;
    }
    ends.contains(&1)
}

/// `strokeSide(node, stroke)`: an open vector network strokes on its centre line whatever the
/// stroke's alignment says.
fn stroke_side(node: &SceneNode, stroke: &Stroke) -> StrokeAlign {
    let open = kind(node) == Some(NodeType::Vector)
        && node
            .vector_network
            .value()
            .is_some_and(|network| network.as_ref().is_some_and(is_open_network));
    if open {
        return StrokeAlign::Center;
    }
    match stroke.align {
        SceneNodeStrokeAlign::Inside => StrokeAlign::Inside,
        SceneNodeStrokeAlign::Outside => StrokeAlign::Outside,
        _ => StrokeAlign::Center,
    }
}

fn fill_type_is_even_odd(path: &Path) -> bool {
    is_even_odd(path)
}

/// `unitedPath(r, regions)`.
fn united(regions: &[Path]) -> Option<Path> {
    unite(regions)
}

/// `fillGeometryPath(r, node)`: the vector's saved fill regions, united.
pub fn fill_geometry_path(source: &dyn ShapeSource, node: &SceneNode) -> Option<Path> {
    let regions = source.fill_geometry(node)?;
    if regions.is_empty() {
        return None;
    }
    united(&regions)
}

/// `networkRegionsPath(r, node)`: a network with at least two regions, its live paths united.
fn network_regions_path(source: &dyn ShapeSource, node: &SceneNode) -> Option<Path> {
    let network = node.vector_network.value().and_then(Option::as_ref)?;
    if network.regions.len() < 2 {
        return None;
    }
    let regions = source.vector_paths(node)?;
    if regions.is_empty() {
        return None;
    }
    united(&regions)
}

/// `savedFillShape(r, node)`.
fn saved_fill_shape(source: &dyn ShapeSource, node: &SceneNode) -> Option<Path> {
    fill_geometry_path(source, node).or_else(|| network_regions_path(source, node))
}

/// `joinedPath(r, parts)`: the parts added to one builder, keeping their fill rule when they all
/// share it.
fn joined_path(parts: &[Path]) -> Option<Path> {
    let first = parts.first()?;
    let mut builder = PathBuilder::default();
    for part in parts {
        builder.add_path(part, None);
    }
    let mut joined = builder.detach();
    if parts
        .iter()
        .all(|part| part.fill_type() == first.fill_type())
    {
        joined.set_fill_type(first.fill_type());
    }
    Some(joined)
}

/// `strokeSourcePath(r, node)`: a vector's paths joined, or the layer's own outline.
fn stroke_source_path(source: &dyn ShapeSource, node: &SceneNode) -> Option<Path> {
    if kind(node) == Some(NodeType::Vector)
        && let Some(parts) = source.vector_paths(node)
        && !parts.is_empty()
    {
        return joined_path(&parts);
    }
    base_shape_path(source, node)
}

/// `baseShapePath(r, node)`: the layer's shape in its own box.
pub fn base_shape_path(source: &dyn ShapeSource, node: &SceneNode) -> Option<Path> {
    match kind(node) {
        Some(NodeType::Text) => source.text_outline(node),
        Some(NodeType::Line) => line_shaft_path(node),
        _ => source.node_shape(node),
    }
}

/// `lineStrokePath`'s shaft, stroked: a LINE's first visible stroke, without its arrow heads
/// (those are `arrowHeadPath` in the renderer; [`line_shaft_with_heads`] adds them).
pub fn line_shaft_path(node: &SceneNode) -> Option<Path> {
    let stroke = node
        .strokes
        .value()
        .and_then(|strokes| strokes.iter().find(|stroke| stroke.visible));
    let weight = stroke.map_or(1.0, stroke_weight);
    let cap = stroke
        .and_then(|stroke| stroke.cap.value().copied())
        .or(node.stroke_cap.value().copied());
    let source = line_source(node, weight, cap)?;
    stroke_outline(
        &source,
        &StrokeOptions {
            width: weight as f32,
            cap: cap_entity(cap),
            ..StrokeOptions::default()
        },
    )
}

/// `makeLineStrokeOutline`'s result: the shaft's outline with the arrow heads the caller built
/// (`arrowHeadPath`) added, as one path.
pub fn line_shaft_with_heads(node: &SceneNode, heads: &[Path]) -> Option<Path> {
    let shaft = line_shaft_path(node)?;
    if heads.is_empty() {
        return Some(shaft);
    }
    let mut builder = PathBuilder::default();
    builder.add_path(&shaft, None);
    for head in heads {
        builder.add_path(head, None);
    }
    Some(builder.detach())
}

/// The one-segment line a LINE strokes (`lineStrokePath`, `canvas/strokes/line.ts:23`): its ends,
/// inset for a cap that trims the shaft.
fn line_source(node: &SceneNode, weight: f64, cap: Option<StrokeCap>) -> Option<Path> {
    let width = number(node.width.value());
    let height = number(node.height.value());
    let length = width.hypot(height);
    let (from, to) = if length == 0.0 {
        ((0.0, 0.0), (0.0, 0.0))
    } else {
        let (ux, uy) = (width / length, height / length);
        let inset = if matches!(cap, Some(StrokeCap::None | StrokeCap::ArrowEquilateral)) {
            0.0
        } else {
            weight.min(length) / 2.0
        };
        let offset = ((uy * weight) / 2.0, (-ux * weight) / 2.0);
        (
            (ux * inset + offset.0, uy * inset + offset.1),
            (
                width - ux * inset + offset.0,
                height - uy * inset + offset.1,
            ),
        )
    };
    let mut builder = PathBuilder::default();
    builder.move_to(Point::new(from.0 as f32, from.1 as f32));
    builder.line_to(Point::new(to.0 as f32, to.1 as f32));
    Some(builder.detach())
}

/// `makeFlattenPath(r, node, graph)`: a boolean's painted result, or the layer's own shape without
/// its stroke grown into it.
pub fn make_flatten_path(
    source: &dyn ShapeSource,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
) -> Option<Path> {
    if kind(node) == Some(NodeType::BooleanOperation) {
        return make_boolean_operation_path(source, graph, node);
    }
    saved_fill_shape(source, node).or_else(|| base_shape_path(source, node))
}

/// `strokeAreaPath(r, source, node, paint)` as the engine asks it: the area every visible stroke
/// paints along `path`, or `None` when none paints.
///
/// `paint` selects the stroke paint's own caps and joins (the clip band an export keeps), the way
/// the canvas paints them.
pub fn stroke_area_path(path: &Path, node: &SceneNode, paint: bool) -> Option<Path> {
    let strokes = node.strokes.value()?;
    let mut pieces: Vec<Path> = Vec::new();
    for stroke in strokes {
        if !stroke_draws(stroke) || stroke_weight(stroke) <= 0.0 {
            continue;
        }
        let side = stroke_side(node, stroke);
        let options = if paint {
            StrokeOptions {
                width: 0.0,
                miter_limit: 4.0,
                join: join_entity(
                    stroke
                        .join
                        .value()
                        .copied()
                        .or(node.stroke_join.value().copied()),
                ),
                cap: cap_entity(
                    stroke
                        .cap
                        .value()
                        .copied()
                        .or(node.stroke_cap.value().copied()),
                ),
            }
        } else {
            StrokeOptions::default()
        };
        let filled = saved_fill_shape_textless(node, path);
        if let Some(area) =
            crate::stroke_area(path, stroke_weight(stroke) as f32, side, &filled, &options)
        {
            pieces.push(area);
        }
    }
    united_pieces(pieces)
}

/// The filled shape a sided stroke clips against: the layer's own shape (`strokeArea`'s default
/// `filledShape = source`), which for a VECTOR is its united fill.
fn saved_fill_shape_textless(node: &SceneNode, fallback: &Path) -> Path {
    if kind(node) == Some(NodeType::Vector) && node.vector_network.value().is_some() {
        return copy(fallback);
    }
    copy(fallback)
}

/// `unitedPieces(r, pieces)`: one piece as it is, several united.
fn united_pieces(pieces: Vec<Path>) -> Option<Path> {
    if pieces.is_empty() {
        return None;
    }
    if pieces.len() == 1 {
        return pieces.into_iter().next();
    }
    unite(&pieces)
}

fn delete_paths(paths: Vec<Path>) {
    drop(paths);
}

/// `locatedShapePath`: `makeBooleanSourcePath`, moved by the node's own matrix.
pub fn transformed_shape_path(
    source: &dyn ShapeSource,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
) -> Option<Path> {
    let path = make_boolean_source_path(source, graph, node)?;
    Some(place_for(node, &path))
}

/// `placedPath(r, path, getNodeLocalMatrix(node))`.
pub fn place_for(node: &SceneNode, path: &Path) -> Path {
    let matrix = node_local_matrix(node);
    let sk_matrix = Matrix::new_all(
        matrix[0] as f32,
        matrix[1] as f32,
        matrix[2] as f32,
        matrix[3] as f32,
        matrix[4] as f32,
        matrix[5] as f32,
        matrix[6] as f32,
        matrix[7] as f32,
        matrix[8] as f32,
    );
    placed(path, &sk_matrix)
}

/// A container gives a boolean only its children's shapes, each placed (`containerSourcePath`).
fn container_source_path(
    source: &dyn ShapeSource,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
) -> Option<Path> {
    let ids = node.child_ids.value().cloned().unwrap_or_default();
    let mut pieces: Vec<Path> = Vec::new();
    for id in ids {
        let Some(child) = graph.node(&id) else {
            continue;
        };
        if !truthy(child.visible.value()) {
            continue;
        }
        match transformed_shape_path(source, graph, child) {
            Some(path) => pieces.push(path),
            None => {
                delete_paths(pieces);
                return None;
            }
        }
    }
    united_pieces(pieces)
}

/// `makeBooleanSourcePath(r, node, graph)` (`canvas/boolean.ts:355`): the shape a boolean operand
/// of this layer contributes: its fill, its stroke band, or both united.
pub fn make_boolean_source_path(
    source: &dyn ShapeSource,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
) -> Option<Path> {
    if kind(node) == Some(NodeType::BooleanOperation) {
        return make_boolean_operation_path(source, graph, node);
    }
    if !can_make_boolean_source_path(source, node) {
        return None;
    }
    if can_contain_flattenable_children(node) {
        return container_source_path(source, graph, node);
    }
    if kind(node) == Some(NodeType::Line) {
        return base_shape_path(source, node);
    }

    let saved_fill = (kind(node) == Some(NodeType::Vector))
        .then(|| saved_fill_shape(source, node))
        .flatten();
    let stroked = draws_stroke(node);
    if saved_fill.is_some() && !stroked {
        return saved_fill;
    }
    let outline = stroke_source_path(source, node);
    let outline = outline?;
    if !stroked {
        return Some(outline);
    }
    let fill = saved_fill.unwrap_or_else(|| copy(&outline));
    let mut pieces: Vec<Path> = Vec::new();
    if draws_fill(node) {
        pieces.push(copy(&fill));
    }
    // `addStrokePieces`: a vector strokes its regions and loose segments; every other layer strokes
    // its own outline.
    for stroke in node.strokes.value().map(Vec::as_slice).unwrap_or_default() {
        if !stroke_draws(stroke) || stroke_weight(stroke) <= 0.0 {
            continue;
        }
        let side = stroke_side(node, stroke);
        if let Some(area) = crate::stroke_area(
            &outline,
            stroke_weight(stroke) as f32,
            side,
            &fill,
            &StrokeOptions::default(),
        ) {
            pieces.push(area);
        }
    }
    united_pieces(pieces)
}

/// `makeBooleanOperationPath(r, node, graph)`: the operation's result from its visible operands,
/// left to right under one operation.
pub fn make_boolean_operation_path(
    source: &dyn ShapeSource,
    graph: &scene_graph::scene::Graph,
    node: &SceneNode,
) -> Option<Path> {
    let ids = node.child_ids.value().cloned().unwrap_or_default();
    let mut operands: Vec<Path> = Vec::new();
    for id in ids {
        let Some(child) = graph.node(&id) else {
            continue;
        };
        if !truthy(child.visible.value()) {
            continue;
        }
        if let Some(path) = transformed_shape_path(source, graph, child) {
            operands.push(path);
        }
    }
    if operands.is_empty() {
        return fill_geometry_path(source, node);
    }
    let radius = number(node.corner_radius.value());
    let combined = combined_operands(node, &operands);
    delete_paths(operands);
    // A corner radius rounds the combined contours (`withRoundedCorners`, `canvas/boolean.ts:497`).
    let result = match combined {
        Some(path) if radius > 0.0 => Some(crate::rounded::with_rounded_corners(&path, radius)),
        other => other,
    };
    result.or_else(|| fill_geometry_path(source, node))
}

/// `combinedOperands(r, node, operands)`: the operands folded left to right under the node's
/// operation, before any corner radius rounds the contours.
pub fn combined_operands(node: &SceneNode, operands: &[Path]) -> Option<Path> {
    if operands.is_empty() {
        return None;
    }
    combine_all(operands, combine_operation(node))
}

/// `operationForNode(r, node)`: the stored operation name, `UNION` when absent or unnamed.
fn combine_operation(node: &SceneNode) -> FigmaOp {
    node.boolean_operation
        .value()
        .and_then(|operation| FigmaOp::from_operation(operation.as_str()))
        .unwrap_or(FigmaOp::Union)
}

/// `windingRuleOf(r, path)` as flatten keeps it: whether the network fills even-odd.
pub fn network_winding(path: &Path) -> bool {
    fill_type_is_even_odd(path)
}

/// The fill rule Flatten writes into the network it parses: `NONZERO` or `EVENODD`.
pub fn winding_name(path: &Path) -> &'static str {
    if fill_type_is_even_odd(path) {
        "EVENODD"
    } else {
        "NONZERO"
    }
}

/// A stroke's Skia style, for a caller that strokes the same way the engine does.
pub fn stroke_style(weight: f64, cap: Option<StrokeCap>, join: Option<StrokeJoin>) -> StrokeRec {
    let mut paint = paint::Paint::default();
    paint.set_style(paint::Style::Stroke);
    paint.set_stroke_cap(cap_entity(cap));
    paint.set_stroke_join(join_entity(join));
    paint.set_stroke_width(weight as f32);
    StrokeRec::from_paint(&paint, Some(paint::Style::Stroke), 1.0)
}
