//! The glyph of a row in the Layers panel (`nodeIcon` in `src/components/icons/index.ts`): a shape
//! draws its own outline (`outlines.ts`), a shape with text its kind (`shapes.ts`), and every other
//! layer the glyph of its type.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use pairdraw_renderer::paths::shape_with_text::shape_with_text_geometry;
use scene_graph::matrix::{Mat3, map_point, multiply};
use scene_graph::scene::coordinate::Placement;
use scene_graph::scene::polygon::{OutlineCommand, outline_svg_path, round_hundredths};
use scene_graph::types::{
    ArcData, Field, FillType, JsString, SceneNode, ShapeWithTextType, VectorNetwork,
};

use super::panels::{icon, kind, layer_icon_name};

/// The icon slot, and what Figma draws in it: 9 px across, stroked 1 px.
const SLOT: f64 = 12.0;
const SHAPE: f64 = 9.0;
const STROKE: f64 = 1.0;
/// Figma shows its generic vector glyph once vertices and segments together reach this many.
const MAX_VECTOR_ELEMENTS: usize = 129;

/// What an outline is drawn from (`LAYER_OUTLINE_FIELDS`), to tell when it is out of date.
#[derive(PartialEq)]
struct Outline {
    kind: &'static str,
    numbers: [Field<f64>; 11],
    flags: [Field<bool>; 3],
    arc: Field<Option<ArcData>>,
    network: Field<Option<VectorNetwork>>,
}

fn numbers(node: &SceneNode) -> [&Field<f64>; 11] {
    [
        &node.width,
        &node.height,
        &node.rotation,
        &node.corner_radius,
        &node.top_left_radius,
        &node.top_right_radius,
        &node.bottom_right_radius,
        &node.bottom_left_radius,
        &node.corner_smoothing,
        &node.point_count,
        &node.star_inner_radius,
    ]
}

fn flags(node: &SceneNode) -> [&Field<bool>; 3] {
    [&node.flip_x, &node.flip_y, &node.independent_corners]
}

impl Outline {
    fn of(node: &SceneNode) -> Self {
        Self {
            kind: kind(node),
            numbers: numbers(node).map(Clone::clone),
            flags: flags(node).map(Clone::clone),
            arc: node.arc_data.clone(),
            network: node.vector_network.clone(),
        }
    }

    /// Whether `node` still has this outline, without a copy of it: every row asks at each refresh.
    fn is_of(&self, node: &SceneNode) -> bool {
        self.kind == kind(node)
            && self.numbers.each_ref() == numbers(node)
            && self.flags.each_ref() == flags(node)
            && self.arc == node.arc_data
            && self.network == node.vector_network
    }
}

thread_local! {
    /// The outline of each shape on the page shown, redrawn only when the shape changes.
    static OUTLINES: RefCell<HashMap<JsString, (Outline, Option<slint::Image>)>> =
        RefCell::default();
    static KINDS: RefCell<Vec<(ShapeWithTextType, slint::Image)>> = const { RefCell::new(Vec::new()) };
}

/// The colour a row's glyph takes: the text's, a component's or a slot's.
pub(super) fn tone(node: &SceneNode) -> i32 {
    if scene_graph::scene::slots::slot_property_id(node).is_some() {
        2
    } else {
        i32::from(matches!(
            kind(node),
            "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
        ))
    }
}

/// Forgets the outlines of layers that are no longer listed.
pub(super) fn keep_outlines(listed: &HashSet<&JsString>) {
    OUTLINES.with(|cache| cache.borrow_mut().retain(|id, _| listed.contains(id)));
}

pub(super) fn row_icon(node: &SceneNode) -> slint::Image {
    let generic = || icon(layer_icon_name(node));
    if scene_graph::scene::slots::slot_property_id(node).is_some()
        || node.is_mask.value() == Some(&true)
    {
        return generic();
    }
    match kind(node) {
        "SHAPE_WITH_TEXT" => node
            .shape_with_text_type
            .value()
            .map_or_else(generic, |kind| shape_kind_icon(*kind)),
        "RECTANGLE" | "ELLIPSE" | "LINE" | "POLYGON" | "STAR" | "VECTOR" => {
            let drawn =
                kind(node) != "VECTOR" || matches!(node.vector_network.value(), Some(Some(_)));
            if drawn && shows_image(node) {
                return icon("image");
            }
            outline_icon(node).unwrap_or_else(generic)
        }
        _ => generic(),
    }
}

/// `showsImage(node)`: a visible image paint, in fills or strokes.
fn shows_image(node: &SceneNode) -> bool {
    let fills = node.fills.value().into_iter().flatten();
    let strokes = node.strokes.value().into_iter().flatten();
    fills
        .map(|paint| (&paint.type_, paint.visible, paint.opacity))
        .chain(strokes.map(|paint| (&paint.type_, paint.visible, paint.opacity)))
        .any(|(kind, visible, opacity)| *kind == FillType::Image && visible && opacity > 0.0)
}

fn outline_icon(node: &SceneNode) -> Option<slint::Image> {
    let id = node.id.value()?;
    OUTLINES.with(|cache| {
        if let Some((known, image)) = cache.borrow().get(id)
            && known.is_of(node)
        {
            return image.clone();
        }
        let image =
            outline_svg(node).and_then(|svg| slint::Image::load_from_svg_data(svg.as_bytes()).ok());
        cache
            .borrow_mut()
            .insert(id.clone(), (Outline::of(node), image.clone()));
        image
    })
}

/// `drawsVector(outline)`: something to draw, not too much, and no broken indices.
fn draws_vector(network: &VectorNetwork) -> bool {
    let (vertices, segments) = (network.vertices.len(), network.segments.len());
    segments > 0
        && vertices + segments < MAX_VECTOR_ELEMENTS
        && network
            .vertices
            .iter()
            .all(|vertex| vertex.x.is_finite() && vertex.y.is_finite())
        && network.segments.iter().all(|segment| {
            let known = |at: f64| at.fract() == 0.0 && at >= 0.0 && at < vertices as f64;
            known(segment.start)
                && known(segment.end)
                && [&segment.tangent_start, &segment.tangent_end]
                    .iter()
                    .all(|tangent| tangent.x.is_finite() && tangent.y.is_finite())
        })
}

/// `outlineIconSVG(outline)`: the outline turned and reflected as the layer is, its box fitted to
/// the icon and centred, never filled.
fn outline_svg(node: &SceneNode) -> Option<String> {
    if let Some(Some(network)) = node.vector_network.value()
        && kind(node) == "VECTOR"
        && !draws_vector(network)
    {
        return None;
    }
    let path = core_svg_export::node_outline_path(node).filter(|path| !path.is_empty())?;
    let placement = Placement::of(node);
    let (width, height) = (placement.width, placement.height);
    let placed = placement.local_matrix(0.0, 0.0);
    let corners = [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
        .map(|(x, y)| map_point(&placed, x, y));
    let span = |of: fn(&(f64, f64)) -> f64| {
        let least = corners.iter().map(of).fold(f64::INFINITY, f64::min);
        let most = corners.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
        (least, most - least)
    };
    let ((min_x, box_width), (min_y, box_height)) = (span(|at| at.0), span(|at| at.1));
    let extent = box_width.max(box_height);
    if !(extent > 0.0 && extent.is_finite()) {
        return None;
    }
    let scale = SHAPE / extent;
    let fit: Mat3 = [
        scale,
        0.0,
        (SLOT - box_width * scale) / 2.0 - min_x * scale,
        0.0,
        scale,
        (SLOT - box_height * scale) / 2.0 - min_y * scale,
        0.0,
        0.0,
        1.0,
    ];
    let [a, c, e, b, d, f, ..] = multiply(&fit, &placed);
    // The SVG renderer has no `non-scaling-stroke`; the fit scales evenly, so the width is undone.
    let stroke = STROKE / scale;
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{SLOT}" height="{SLOT}" viewBox="0 0 {SLOT} {SLOT}"><path d="{path}" transform="matrix({a} {b} {c} {d} {e} {f})" fill="none" stroke="black" stroke-width="{stroke}"/></svg>"#
    ))
}

/// `shapeKindIconSVG(kind)`, from the geometry the canvas draws the kind from.
pub(super) fn shape_kind_icon(kind: ShapeWithTextType) -> slint::Image {
    KINDS.with(|cache| {
        if let Some((_, image)) = cache.borrow().iter().find(|(known, _)| *known == kind) {
            return image.clone();
        }
        let geometry = shape_with_text_geometry(kind, 18.0, 18.0, 1.0);
        let paths: String = [geometry.outline, geometry.details]
            .iter()
            .filter(|commands| !commands.is_empty())
            .map(|commands| {
                let inset: Vec<OutlineCommand> = commands
                    .iter()
                    .map(|command| match command {
                        OutlineCommand::M(x, y) => OutlineCommand::M(x + 3.0, y + 3.0),
                        OutlineCommand::L(x, y) => OutlineCommand::L(x + 3.0, y + 3.0),
                        OutlineCommand::C(points) => OutlineCommand::C(points.map(|at| at + 3.0)),
                        OutlineCommand::Z => OutlineCommand::Z,
                    })
                    .collect();
                format!(
                    r#"<path d="{}"/>"#,
                    outline_svg_path(&inset, &mut round_hundredths)
                )
            })
            .collect();
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.5" stroke-linejoin="round">{paths}</svg>"#
        );
        let image = slint::Image::load_from_svg_data(svg.as_bytes()).unwrap_or_default();
        cache.borrow_mut().push((kind, image.clone()));
        image
    })
}

#[cfg(test)]
mod tests {
    use scene_graph::types::{NodeType, Vector, VectorSegment, VectorVertex};

    use super::*;

    fn shape(type_: NodeType, width: f64, height: f64) -> SceneNode {
        SceneNode {
            type_: Field::Value(type_),
            width: Field::Value(width),
            height: Field::Value(height),
            ..SceneNode::default()
        }
    }

    fn matrix(node: &SceneNode) -> Vec<f64> {
        let svg = outline_svg(node).expect("outline");
        let from = svg.find("matrix(").expect("matrix") + 7;
        let numbers = &svg[from..from + svg[from..].find(')').expect("end")];
        numbers
            .split(' ')
            .map(|n| (n.parse::<f64>().expect("number") * 1000.0).round() / 1000.0)
            .collect()
    }

    #[test]
    fn a_shape_draws_its_own_box_centred_in_the_slot() {
        // 200 x 120 fits to 9 x 5.4 in the 12 px slot.
        let mut wide = shape(NodeType::Rectangle, 200.0, 120.0);
        assert_eq!(matrix(&wide), [0.045, 0.0, 0.0, 0.045, 1.5, 3.3]);
        // Turned by 90 degrees it stands upright: 5.4 x 9.
        wide.rotation = Field::Value(90.0);
        assert_eq!(matrix(&wide), [0.0, 0.045, -0.045, 0.0, 8.7, 1.5]);
        assert!(outline_svg(&shape(NodeType::Rectangle, 0.0, 0.0)).is_none());
        assert!(outline_svg(&shape(NodeType::Text, 10.0, 10.0)).is_none());
    }

    #[test]
    fn a_broken_or_crowded_vector_keeps_the_generic_glyph() {
        let at = |x: f64, y: f64| VectorVertex {
            x,
            y,
            corner_radius: Field::Absent,
            handle_mirroring: Field::Absent,
            stroke_cap: Field::Absent,
            stroke_join: Field::Absent,
        };
        let line = |start: f64, end: f64| VectorSegment {
            start,
            end,
            tangent_start: Vector { x: 0.0, y: 0.0 },
            tangent_end: Vector { x: 0.0, y: 0.0 },
        };
        let network = |segments: Vec<VectorSegment>| VectorNetwork {
            vertices: vec![at(0.0, 0.0), at(10.0, 10.0)],
            segments,
            regions: Vec::new(),
        };
        assert!(draws_vector(&network(vec![line(0.0, 1.0)])));
        assert!(!draws_vector(&network(Vec::new())));
        assert!(!draws_vector(&network(vec![line(0.0, 2.0)])));
        assert!(!draws_vector(&network(vec![line(0.0, 1.0); 127])));
    }
}
