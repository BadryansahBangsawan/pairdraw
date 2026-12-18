//! `canvas/shadows/silhouette.ts`: what a shadow is cast from (`cast`) or hidden under when it
//! does not show behind the node (`knockout`).

use scene_graph::matrix::{Mat3, map_point, multiply};
use scene_graph::scene::Graph;
use scene_graph::scene::geometry::text_overflow::text_lines_reach;
use scene_graph::scene::geometry::visual::stroke_overflow_with;
use scene_graph::scene::values::num;
use scene_graph::types::{
    BlendMode, Color, Effect, Field, Fill, FillType, GeometryPath, JsString, MaskType, SceneNode,
    Stroke,
};
use skia_safe::Canvas;

use crate::SkiaState;
use crate::masks::{RectBox, render_masked_child_ids};
use crate::scene::{orientation_matrix, paint_shape_content};
use crate::shapes::{clip_node_shape, node_has_radius, node_has_smooth_corners};
use crate::strokes::sides::stroke_align_share;

/// `SilhouetteMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SilhouetteMode {
    Cast,
    Knockout,
}

/// `SILHOUETTE_PAINT` (`shadows/silhouette.ts:26`): the opaque white a silhouette paints with.
pub fn silhouette_paint() -> Fill {
    Fill {
        blend_mode: Field::Absent,
        color: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        },
        custom_effect_id: Field::Absent,
        density: Field::Absent,
        filters: Field::Absent,
        gradient_stops: Field::Absent,
        gradient_transform: Field::Absent,
        horizontal_alignment: Field::Absent,
        image_hash: Field::Absent,
        image_rotation: Field::Absent,
        image_scale_mode: Field::Absent,
        image_transform: Field::Absent,
        mesh_columns: Field::Absent,
        mesh_points: Field::Absent,
        mesh_rows: Field::Absent,
        noise_size: Field::Absent,
        noise_type: Field::Absent,
        opacity: 1.0,
        pattern_spacing: Field::Absent,
        pattern_tile_type: Field::Absent,
        scale: Field::Absent,
        source_node_id: Field::Absent,
        spacing: Field::Absent,
        type_: FillType::Solid,
        vertical_alignment: Field::Absent,
        visible: true,
        key_order: scene_graph::types::KeyOrder::default(),
    }
}

/// A paint as `paintCastsShadow` and `isOpaquePaint` read it: fills and strokes share the fields.
pub trait ShadowPaint {
    fn visible(&self) -> bool;
    fn opacity(&self) -> f64;
    fn gradient_stops(&self) -> Option<&Vec<scene_graph::types::GradientStop>>;
    fn is_solid(&self) -> bool;
    fn color(&self) -> &Color;
    fn blend_is_normal(&self) -> bool;
}

impl ShadowPaint for Fill {
    fn visible(&self) -> bool {
        self.visible
    }
    fn opacity(&self) -> f64 {
        self.opacity
    }
    fn gradient_stops(&self) -> Option<&Vec<scene_graph::types::GradientStop>> {
        self.gradient_stops.value()
    }
    fn is_solid(&self) -> bool {
        self.type_ == FillType::Solid
    }
    fn color(&self) -> &Color {
        &self.color
    }
    fn blend_is_normal(&self) -> bool {
        self.blend_mode
            .value()
            .is_none_or(|mode| *mode == BlendMode::Normal)
    }
}

impl ShadowPaint for Stroke {
    fn visible(&self) -> bool {
        self.visible
    }
    fn opacity(&self) -> f64 {
        self.opacity
    }
    fn gradient_stops(&self) -> Option<&Vec<scene_graph::types::GradientStop>> {
        self.gradient_stops.value()
    }
    fn is_solid(&self) -> bool {
        self.type_ == FillType::Solid
    }
    fn color(&self) -> &Color {
        &self.color
    }
    fn blend_is_normal(&self) -> bool {
        self.blend_mode
            .value()
            .is_none_or(|mode| *mode == BlendMode::Normal)
    }
}

fn kind_of(node: &SceneNode) -> &str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

fn items<T>(field: &Field<Vec<T>>) -> &[T] {
    field.value().map_or(&[], Vec::as_slice)
}

fn flag(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}

/// `paintCastsShadow(paint)` (`shadows/silhouette.ts:45`): a paint above 0% opacity, with a
/// gradient that has a visible stop.
pub fn paint_casts_shadow(paint: &impl ShadowPaint) -> bool {
    if !paint.visible() || paint.opacity() == 0.0 {
        return false;
    }
    paint
        .gradient_stops()
        .is_none_or(|stops| stops.iter().any(|stop| stop.color.a > 0.0))
}

/// `isLayerContainer(node)` (`shadows/silhouette.ts:53`).
pub fn is_layer_container(node: &SceneNode) -> bool {
    matches!(
        kind_of(node),
        "FRAME" | "GROUP" | "SECTION" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
    )
}

/// `fillsCastShadow(node)` (`shadows/silhouette.ts:57`).
pub fn fills_cast_shadow(node: &SceneNode) -> bool {
    items(&node.fills).iter().any(paint_casts_shadow)
        || items(&node.fill_geometry).iter().any(|geometry| {
            geometry
                .fills
                .value()
                .is_some_and(|fills| fills.iter().any(paint_casts_shadow))
        })
}

/// `paintsCastShadow(node)` (`shadows/silhouette.ts:64`).
pub fn paints_cast_shadow(node: &SceneNode) -> bool {
    fills_cast_shadow(node) || items(&node.strokes).iter().any(paint_casts_shadow)
}

/// `clipsChildren(node)` (`shadows/silhouette.ts:68`).
pub fn clips_children(node: &SceneNode) -> bool {
    flag(&node.clips_content) && kind_of(node) != "GROUP"
}

/// `drawsSilhouette(node)` (`shadows/silhouette.ts:72`).
pub fn draws_silhouette(node: &SceneNode) -> bool {
    flag(&node.visible) && !flag(&node.internal_only) && num(&node.opacity) > 0.0
}

/// `hasDrawnChildren(graph, node)` (`shadows/silhouette.ts:77`).
pub fn has_drawn_children(graph: &Graph, node: &SceneNode) -> bool {
    if !is_layer_container(node) {
        return false;
    }
    items(&node.child_ids).iter().any(|id| {
        graph.node(id).is_some_and(|child| {
            draws_silhouette(child) && !child.is_mask.value().copied().unwrap_or(false)
        })
    })
}

/// `silhouetteStroke(stroke)` (`shadows/silhouette.ts:86`).
fn silhouette_stroke(stroke: &Stroke) -> Stroke {
    let mut copy = stroke.clone();
    copy.type_ = FillType::Solid;
    copy.color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    copy.opacity = 1.0;
    copy.visible = true;
    copy.blend_mode = Field::Absent;
    copy
}

/// `silhouetteProxy(node, mode)` (`shadows/silhouette.ts:91`): the node with its shadow-casting
/// paints made opaque and no effects, or none when it draws none.
fn silhouette_proxy(node: &SceneNode, mode: SilhouetteMode) -> Option<SceneNode> {
    let strokes: Vec<Stroke> = items(&node.strokes)
        .iter()
        .filter(|stroke| paint_casts_shadow(*stroke))
        .map(silhouette_stroke)
        .collect();
    let casts_fill = fills_cast_shadow(node);
    let covers_area = mode == SilhouetteMode::Knockout
        && (!is_layer_container(node) || casts_fill || !strokes.is_empty() || clips_children(node));
    let fills = if casts_fill || covers_area {
        vec![silhouette_paint()]
    } else {
        Vec::new()
    };
    if fills.is_empty() && strokes.is_empty() {
        return None;
    }
    let fill_geometry: Vec<GeometryPath> = items(&node.fill_geometry)
        .iter()
        .map(|geometry| match geometry.fills.value() {
            Some(geometry_fills) => {
                let mut copy = geometry.clone();
                copy.fills = Field::Value(
                    if covers_area || geometry_fills.iter().any(paint_casts_shadow) {
                        vec![silhouette_paint()]
                    } else {
                        Vec::new()
                    },
                );
                copy
            }
            None => geometry.clone(),
        })
        .collect();
    let mut proxy = node.clone();
    proxy.fills = Field::Value(fills);
    proxy.strokes = Field::Value(strokes);
    proxy.fill_geometry = Field::Value(fill_geometry);
    proxy.effects = Field::Value(Vec::new());
    proxy.bound_variables = Field::Value(scene_graph::types::Record::default());
    Some(proxy)
}

/// `drawSilhouette(r, canvas, graph, node, mode, includeChildren)` (`shadows/silhouette.ts:127`).
pub fn draw_silhouette(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    mode: SilhouetteMode,
    include_children: bool,
) -> Result<(), String> {
    if let Some(proxy) = silhouette_proxy(node, mode) {
        if crate::boolean::is_boolean_operation(&proxy) {
            crate::boolean::paint_boolean_operation(state, canvas, &proxy, graph, None)?;
        } else {
            paint_shape_content(state, canvas, &proxy, graph, false)?;
        }
    }
    if include_children && is_layer_container(node) {
        draw_child_silhouettes(state, canvas, graph, node, mode)?;
    }
    Ok(())
}

fn draw_child_silhouettes(
    state: &mut SkiaState,
    canvas: &Canvas,
    graph: &Graph,
    node: &SceneNode,
    mode: SilhouetteMode,
) -> Result<(), String> {
    fn render_child(
        state: &mut SkiaState,
        canvas: &Canvas,
        graph: &Graph,
        child_id: &JsString,
        mode: SilhouetteMode,
    ) -> Result<(), String> {
        let Some(child) = graph.node(child_id) else {
            return Ok(());
        };
        if !draws_silhouette(child) {
            return Ok(());
        }
        canvas.save();
        canvas.translate((num(&child.x) as f32, num(&child.y) as f32));
        canvas.concat(&crate::sk_matrix(&orientation_matrix(child, None)));
        draw_silhouette(state, canvas, graph, child, mode, true)?;
        canvas.restore();
        Ok(())
    }
    canvas.save();
    if clips_children(node) {
        clip_node_shape(state, canvas, node)?;
    }
    let get_mask_type = |graph: &Graph, child_id: &JsString| -> Option<MaskType> {
        let child = graph.node(child_id)?;
        (draws_silhouette(child) && child.is_mask.value().copied().unwrap_or(false))
            .then(|| child.mask_type.value().copied().unwrap_or(MaskType::Alpha))
    };
    let get_child_bounds = |graph: &Graph, child_id: &JsString| child_box(graph, child_id);
    let mut draw_mask =
        |state: &mut SkiaState, canvas: &Canvas, graph: &Graph, child_id: &JsString| {
            if let Err(message) = render_child(state, canvas, graph, child_id, mode) {
                state.report_draw_failure(child_id, &message);
            }
        };
    let mut draw = |state: &mut SkiaState, canvas: &Canvas, graph: &Graph, child_id: &JsString| {
        if let Err(message) = render_child(state, canvas, graph, child_id, mode) {
            state.report_draw_failure(child_id, &message);
        }
    };
    render_masked_child_ids(
        state,
        canvas,
        graph,
        items(&node.child_ids),
        &get_mask_type,
        &mut draw,
        &mut draw_mask,
        Some(&get_child_bounds),
    );
    canvas.restore();
    Ok(())
}

/// `strokeOutset(stroke)` (`shadows/silhouette.ts:167`).
pub fn stroke_outset(stroke: &Stroke) -> f64 {
    stroke.weight * stroke_align_share(&stroke.align)
}

fn stroke_overflow(node: &SceneNode) -> f64 {
    let mut overflow = 0.0_f64;
    for stroke in items(&node.strokes) {
        if !paint_casts_shadow(stroke) {
            continue;
        }
        // A line's stroke lies wholly to one side of it, whatever its alignment, with its heads.
        let reach = if kind_of(node) == "LINE" {
            stroke_overflow_with(std::slice::from_ref(stroke), &node.stroke_cap, None, node)
                .unwrap_or(0.0)
        } else {
            stroke_outset(stroke)
        };
        overflow = overflow.max(reach);
    }
    overflow
}

/// `isOpaquePaint(paint)` (`shadows/silhouette.ts:181`).
fn is_opaque_paint(paint: &impl ShadowPaint) -> bool {
    paint.visible()
        && paint.is_solid()
        && paint.opacity() == 1.0
        && paint.color().a == 1.0
        && paint.blend_is_normal()
}

fn paints_over_own_knockout(node: &SceneNode) -> bool {
    let strokes: Vec<&Stroke> = items(&node.strokes)
        .iter()
        .filter(|stroke| paint_casts_shadow(*stroke))
        .collect();
    let covers_area = !is_layer_container(node)
        || fills_cast_shadow(node)
        || !strokes.is_empty()
        || clips_children(node);
    if covers_area && !items(&node.fills).iter().any(is_opaque_paint) {
        return false;
    }
    strokes.iter().all(|stroke| {
        stroke.align == scene_graph::types::SceneNodeStrokeAlign::Inside || is_opaque_paint(*stroke)
    })
}

/// `paintsOverKnockout(graph, node, includeChildren)` (`shadows/silhouette.ts:199`): the layer
/// paints opaquely over everything its knockout would clear.
pub fn paints_over_knockout(graph: &Graph, node: &SceneNode, include_children: bool) -> bool {
    if !paints_over_own_knockout(node) {
        return false;
    }
    if !include_children || !is_layer_container(node) {
        return true;
    }
    items(&node.child_ids).iter().all(|id| {
        let Some(child) = graph.node(id) else {
            return true;
        };
        if !draws_silhouette(child) {
            return true;
        }
        let blends = child
            .blend_mode
            .value()
            .is_some_and(|mode| !matches!(mode.as_str(), "NORMAL" | "PASS_THROUGH"));
        if child.is_mask.value().copied().unwrap_or(false) || num(&child.opacity) < 1.0 || blends {
            return false;
        }
        paints_over_knockout(graph, child, true)
    })
}

fn union_rect(a: Option<RectBox>, b: Option<RectBox>) -> Option<RectBox> {
    match (a, b) {
        (None, other) => other,
        (some, None) => some,
        (Some(a), Some(b)) => {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            Some(RectBox {
                x,
                y,
                width: (a.x + a.width).max(b.x + b.width) - x,
                height: (a.y + a.height).max(b.y + b.height) - y,
            })
        }
    }
}

fn translation(x: f64, y: f64) -> Mat3 {
    [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0]
}

/// The box a child's silhouette can cover, in its parent's coordinates (`childBox`).
pub fn child_box(graph: &Graph, child_id: &JsString) -> Option<RectBox> {
    let child = graph.node(child_id)?;
    if !draws_silhouette(child) {
        return None;
    }
    let local = silhouette_bounds(graph, child, true)?;
    let matrix = multiply(
        &translation(num(&child.x), num(&child.y)),
        &orientation_matrix(child, None),
    );
    let points = [
        map_point(&matrix, local.x, local.y),
        map_point(&matrix, local.x + local.width, local.y),
        map_point(&matrix, local.x + local.width, local.y + local.height),
        map_point(&matrix, local.x, local.y + local.height),
    ];
    let xs: Vec<f64> = points.iter().map(|(x, _)| *x).collect();
    let ys: Vec<f64> = points.iter().map(|(_, y)| *y).collect();
    let x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    Some(RectBox {
        x,
        y,
        width: xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) - x,
        height: ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) - y,
    })
}

fn children_bounds(graph: &Graph, node: &SceneNode) -> Option<RectBox> {
    let mut bounds: Option<RectBox> = None;
    for child_id in items(&node.child_ids) {
        bounds = union_rect(bounds, child_box(graph, child_id));
    }
    let bounds = bounds?;
    if !clips_children(node) {
        return Some(bounds);
    }
    let x = bounds.x.max(0.0);
    let y = bounds.y.max(0.0);
    let right = (bounds.x + bounds.width).min(num(&node.width));
    let bottom = (bounds.y + bounds.height).min(num(&node.height));
    (right > x && bottom > y).then_some(RectBox {
        x,
        y,
        width: right - x,
        height: bottom - y,
    })
}

/// `silhouetteBounds(graph, node, includeChildren)` (`shadows/silhouette.ts:277`): the box the
/// node's silhouette can cover, in its own coordinates, strokes included.
pub fn silhouette_bounds(
    graph: &Graph,
    node: &SceneNode,
    include_children: bool,
) -> Option<RectBox> {
    let overflow = stroke_overflow(node);
    let lines = text_lines_reach(node);
    let own = RectBox {
        x: -overflow,
        y: lines.0 - overflow,
        width: num(&node.width) + overflow * 2.0,
        height: lines.1 - lines.0 + overflow * 2.0,
    };
    if !include_children || !is_layer_container(node) {
        return Some(own);
    }
    union_rect(Some(own), children_bounds(graph, node))
}

/// Whether a point lies inside the node's rectangle and rounded corners (`pointInShape`).
fn point_in_shape(node: &SceneNode, x: f64, y: f64) -> bool {
    let epsilon = 0.01;
    let width = num(&node.width);
    let height = num(&node.height);
    if x < -epsilon || y < -epsilon || x > width + epsilon || y > height + epsilon {
        return false;
    }
    if !node_has_radius(node) {
        return true;
    }
    let smoothing = if node_has_smooth_corners(node) {
        1.0 + num(&node.corner_smoothing)
    } else {
        1.0
    };
    let radius = |value: f64| (value * smoothing).min(width / 2.0).min(height / 2.0);
    let corners = if flag(&node.independent_corners) {
        [
            num(&node.top_left_radius),
            num(&node.top_right_radius),
            num(&node.bottom_right_radius),
            num(&node.bottom_left_radius),
        ]
    } else {
        let corner = num(&node.corner_radius);
        [corner, corner, corner, corner]
    };
    let [top_left, top_right, bottom_right, bottom_left] = corners.map(radius);
    let outside_corner = |cx: f64, cy: f64, r: f64, in_corner: bool| {
        in_corner && (x - cx).hypot(y - cy) > r + epsilon
    };
    !(outside_corner(top_left, top_left, top_left, x < top_left && y < top_left)
        || outside_corner(
            width - top_right,
            top_right,
            top_right,
            x > width - top_right && y < top_right,
        )
        || outside_corner(
            width - bottom_right,
            height - bottom_right,
            bottom_right,
            x > width - bottom_right && y > height - bottom_right,
        )
        || outside_corner(
            bottom_left,
            height - bottom_left,
            bottom_left,
            x < bottom_left && y > height - bottom_left,
        ))
}

fn shape_contains_box(node: &SceneNode, box_: RectBox) -> bool {
    let right = box_.x + box_.width;
    let bottom = box_.y + box_.height;
    point_in_shape(node, box_.x, box_.y)
        && point_in_shape(node, right, box_.y)
        && point_in_shape(node, right, bottom)
        && point_in_shape(node, box_.x, bottom)
}

/// `shadowIncludesChildren(graph, node)` (`shadows/silhouette.ts:344`).
pub fn shadow_includes_children(graph: &Graph, node: &SceneNode) -> bool {
    if !has_drawn_children(graph, node) {
        return false;
    }
    if !fills_cast_shadow(node) {
        return true;
    }
    if clips_children(node) {
        return false;
    }
    children_bounds(graph, node).is_some_and(|bounds| !shape_contains_box(node, bounds))
}

/// Most children `separateShadowChildren` compares pair by pair before it leaves them to the layer.
const MAX_SEPARATE_CHILDREN: usize = 32;

/// Whether two boxes are more than `gap` apart along either axis (`apart`).
fn apart(a: &RectBox, b: &RectBox, gap: f64) -> bool {
    a.x + a.width + gap < b.x
        || b.x + b.width + gap < a.x
        || a.y + a.height + gap < b.y
        || b.y + b.height + gap < a.y
}

/// `separateShadowChildren(graph, node, gap)` (`shadows/silhouette.ts:361`): the children a
/// container's shadows come from, each casting on its own, or none.
pub fn separate_shadow_children(
    graph: &Graph,
    node: &SceneNode,
    gap: f64,
) -> Option<Vec<SceneNode>> {
    if !is_layer_container(node) || paints_cast_shadow(node) || clips_children(node) {
        return None;
    }
    let mut children: Vec<SceneNode> = Vec::new();
    for id in items(&node.child_ids) {
        let Some(child) = graph.node(id) else {
            continue;
        };
        if !draws_silhouette(child) {
            continue;
        }
        if child.is_mask.value().copied().unwrap_or(false)
            || children.len() == MAX_SEPARATE_CHILDREN
        {
            return None;
        }
        if is_layer_container(child) && shadow_includes_children(graph, child) {
            return None;
        }
        children.push(child.clone());
    }
    if children.len() < 2 {
        return (children.len() == 1).then_some(children);
    }
    let mut boxes: Vec<RectBox> = Vec::new();
    for child in &children {
        let child_id = child.id.value()?;
        let box_ = child_box(graph, child_id)?;
        if boxes.iter().any(|other| !apart(&box_, other, gap)) {
            return None;
        }
        boxes.push(box_);
    }
    Some(children)
}

/// The effects a shape draws itself, which `renderShape` sees (`shapeEffects`).
pub fn shape_effects(node: &SceneNode) -> Vec<&Effect> {
    let own_shadows = !is_layer_container(node);
    items(&node.effects)
        .iter()
        .filter(|effect| {
            let visible = match effect {
                Effect::ShadowEffect(shadow) => shadow.visible,
                Effect::NoiseEffect(noise) => noise.visible,
                Effect::ShaderEffect(shader) => shader.visible,
                Effect::TextureEffect(texture) => texture.visible,
            };
            if !visible {
                return false;
            }
            let kind = match effect {
                Effect::ShadowEffect(shadow) => shadow.type_.as_str(),
                Effect::NoiseEffect(_) => "NOISE",
                Effect::ShaderEffect(_) => "SHADER",
                Effect::TextureEffect(_) => "TEXTURE",
            };
            own_shadows || !matches!(kind, "DROP_SHADOW" | "INNER_SHADOW")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::scene::defaults::create_default_node;
    use scene_graph::types::{GradientStop, NodePatch};

    fn node(kind: &str) -> SceneNode {
        create_default_node(JsString::from("0:3"), kind, &NodePatch::default())
            .expect("a default node")
    }

    #[test]
    fn a_transparent_gradient_casts_no_shadow() {
        let mut fill = silhouette_paint();
        fill.gradient_stops = Field::Value(vec![GradientStop {
            color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            position: 0.0,
            key_order: scene_graph::types::KeyOrder::default(),
        }]);
        assert!(!paint_casts_shadow(&fill));
        fill.gradient_stops = Field::Value(vec![GradientStop {
            color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            position: 0.0,
            key_order: scene_graph::types::KeyOrder::default(),
        }]);
        assert!(paint_casts_shadow(&fill));
        fill.opacity = 0.0;
        assert!(!paint_casts_shadow(&fill));
    }

    #[test]
    fn a_knockout_proxy_makes_paints_opaque() {
        let mut rectangle = node("RECTANGLE");
        let mut paint = silhouette_paint();
        paint.opacity = 0.5;
        paint.color.a = 0.25;
        rectangle.fills = Field::Value(vec![paint]);
        let proxy = silhouette_proxy(&rectangle, SilhouetteMode::Cast).expect("a proxy");
        let fills = proxy.fills.value().expect("fills");
        assert_eq!(fills.len(), 1);
        assert_eq!(fills[0].opacity, 1.0);
        assert_eq!(fills[0].color.a, 1.0);
        assert!(
            proxy
                .effects
                .value()
                .is_none_or(|effects| effects.is_empty())
        );
    }

    #[test]
    fn only_containers_take_shadows_from_children() {
        assert!(is_layer_container(&node("FRAME")));
        assert!(is_layer_container(&node("GROUP")));
        assert!(!is_layer_container(&node("RECTANGLE")));
        assert!(!is_layer_container(&node("TEXT")));
    }
}
