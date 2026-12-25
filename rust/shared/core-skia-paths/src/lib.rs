//! Path operations on Skia for the engine and the renderer: the pure path parts of
//! `packages/core/src/canvas/{boolean,flatten,outline-stroke}.ts` and
//! `packages/core/src/io/formats/{stroke-outline,boolean-path}.ts`.
//!
//! The editor draws through CanvasKit; a headless engine has no renderer, so the path operations
//! a boolean, Flatten, Outline stroke and an SVG export need live here instead, on the same Skia
//! the renderer links (`pathops`, `SkStrokeRec`, `SkParsePath`).
//!
//! CanvasKit's bindings are the reference:
//! `Path.MakeFromOp` is `pathops::op`, `Path.makeStroked` is `skpathutils::FillPathWithPaint`
//! with a stroke-style paint (`canvaskit_bindings.cpp`, `MakeStroked`), and `toSVGString` is
//! `SkParsePath::ToSVGString` in its default absolute encoding.

mod line;
mod rounded;
mod source;
mod vector;

use skia_safe::{Matrix, Path, PathBuilder, PathFillType, StrokeRec, op, paint};

pub use line::line_stroke_outline;
pub use paint::{Cap as StrokeCap, Join as StrokeJoin};
pub use rounded::with_rounded_corners;
pub use skia_safe::PathOp;
pub use source::{
    ShapeSource, base_shape_path, can_contain_flattenable_children, can_make_boolean_source_node,
    can_make_boolean_source_path, cap_entity, combined_operands, fill_geometry_path, join_entity,
    make_boolean_operation_path, make_boolean_source_path, make_flatten_path, network_winding,
    node_has_visible_fill, node_has_visible_stroke, place_for, stroke_area_path, stroke_style,
    transformed_shape_path, winding_name,
};
pub use vector::{
    OutlinePiece, OutlinedLayer, boolean_result_bounds, can_outline_stroke,
    flatten_layer_to_vector_props, flatten_nodes_to_vector_props, layers_to_outline,
    outline_stroke_layer,
};

/// Figma's boolean operation names (`SceneNode['booleanOperation']`) as Skia path operations
/// (`canvas/boolean.ts` `BOOLEAN_PATH_OP`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FigmaOp {
    /// `UNION`.
    Union,
    /// `SUBTRACT`: the first operand minus the rest.
    Subtract,
    /// `INTERSECT`.
    Intersect,
    /// `EXCLUDE`: `XOR`.
    Exclude,
}

impl FigmaOp {
    /// The operation a stored `booleanOperation` names, or `None` for any other value.
    pub fn from_operation(operation: &str) -> Option<Self> {
        match operation {
            "UNION" => Some(Self::Union),
            "SUBTRACT" => Some(Self::Subtract),
            "INTERSECT" => Some(Self::Intersect),
            "EXCLUDE" => Some(Self::Exclude),
            _ => None,
        }
    }

    /// The Skia operation the name maps to.
    pub fn path_op(self) -> PathOp {
        match self {
            Self::Union => PathOp::Union,
            Self::Subtract => PathOp::Difference,
            Self::Intersect => PathOp::Intersect,
            Self::Exclude => PathOp::XOR,
        }
    }
}

/// A stroke's side of its path (`Stroke['align']`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeAlign {
    /// `CENTER`: half of the weight falls on each side.
    Center,
    /// `INSIDE`: the band is clipped to the filled shape.
    Inside,
    /// `OUTSIDE`: the filled shape is cut out of the band.
    Outside,
}

impl StrokeAlign {
    /// The alignment a stored `strokeAlign` names, or `None` for any other value.
    pub fn from_align(align: &str) -> Option<Self> {
        match align {
            "CENTER" => Some(Self::Center),
            "INSIDE" => Some(Self::Inside),
            "OUTSIDE" => Some(Self::Outside),
            _ => None,
        }
    }
}

/// What CanvasKit's `StrokeOpts` holds, at the defaults its `interface.js` sets: a miter join, butt
/// caps, a miter limit of 4 and precision 1.
#[derive(Clone, Copy, Debug)]
pub struct StrokeOptions {
    /// `width`.
    pub width: f32,
    /// `miter_limit`.
    pub miter_limit: f32,
    /// `join`.
    pub join: StrokeJoin,
    /// `cap`.
    pub cap: StrokeCap,
}

impl Default for StrokeOptions {
    fn default() -> Self {
        Self {
            width: 0.0,
            miter_limit: 4.0,
            join: StrokeJoin::Miter,
            cap: StrokeCap::Butt,
        }
    }
}

impl StrokeOptions {
    /// A stroke of `width` and CanvasKit's other defaults.
    pub fn of_width(width: f32) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }
}

/// A copy of `path` (`Path.copy`), its fill rule included.
pub fn copy(path: &Path) -> Path {
    path.clone()
}

/// `Path.MakeFromOp(one, two, op)`: the combined path, or `None` when Skia cannot combine them.
pub fn combine(one: &Path, two: &Path, operation: FigmaOp) -> Option<Path> {
    op(one, two, operation.path_op())
}

/// `combinedOperands` (`canvas/boolean.ts`): the operands combined left to right under one
/// operation, the first operand copied, or `None` when a combination fails. `None` for no operands.
pub fn combine_all(operands: &[Path], op: FigmaOp) -> Option<Path> {
    let mut result = copy(operands.first()?);
    for operand in &operands[1..] {
        result = combine(&result, operand, op)?;
    }
    Some(result)
}

/// `unitedPath` (`canvas/boolean.ts`): the regions unioned left to right, or `None` when a union
/// fails. `None` for no regions.
pub fn unite(regions: &[Path]) -> Option<Path> {
    let mut merged = copy(regions.first()?);
    for region in &regions[1..] {
        merged = op(&merged, region, PathOp::Union)?;
    }
    Some(merged)
}

/// `Path.makeStroked`: the area the stroke paints, or `None` where CanvasKit returns null (a
/// hairline stroke, which a zero width makes).
pub fn stroke_outline(source: &Path, options: &StrokeOptions) -> Option<Path> {
    let mut paint = paint::Paint::default();
    paint.set_style(paint::Style::Stroke);
    paint.set_stroke_cap(options.cap);
    paint.set_stroke_join(options.join);
    paint.set_stroke_width(options.width);
    paint.set_stroke_miter(options.miter_limit);
    let rec = StrokeRec::from_paint(&paint, Some(paint::Style::Stroke), 1.0);
    let mut builder = PathBuilder::default();
    let mut outline = if rec.apply_to_path(&mut builder, source) {
        builder.detach()
    } else {
        copy(source)
    };
    if !outline.is_finite() {
        outline.reset();
    }
    (!rec.is_hairline_style()).then_some(outline)
}

/// `strokeArea` (`canvas/boolean.ts`): the area `weight` of stroke paints along `source`, on the
/// stroke's side of `filled_shape`.
///
/// A centred stroke is the band itself; inside keeps the band within the filled shape and outside
/// takes the filled shape out of the band, a band twice the weight wide so its drawn half is the
/// stroke. `None` where CanvasKit's `makeStroked` returns null.
pub fn stroke_area(
    source: &Path,
    weight: f32,
    align: StrokeAlign,
    filled_shape: &Path,
    options: &StrokeOptions,
) -> Option<Path> {
    let width = if align == StrokeAlign::Center {
        weight
    } else {
        weight * 2.0
    };
    let band = stroke_outline(source, &StrokeOptions { width, ..*options })?;
    if align == StrokeAlign::Center {
        return Some(band);
    }
    let kept_side = if align == StrokeAlign::Inside {
        PathOp::Intersect
    } else {
        PathOp::Difference
    };
    op(&band, filled_shape, kept_side)
}

/// `placedPath` (`canvas/boolean.ts`): `path` moved by `matrix`. A builder drops the fill rule, so
/// it is set back.
pub fn placed(path: &Path, matrix: &Matrix) -> Path {
    let mut builder = PathBuilder::default();
    builder.add_path(path, None);
    builder.transform(matrix);
    let mut placed = builder.detach();
    placed.set_fill_type(path.fill_type());
    placed
}

/// `windingRuleOf` (`canvas/boolean.ts`) as the export's flag: whether the path fills by the
/// even-odd rule.
pub fn is_even_odd(path: &Path) -> bool {
    path.fill_type() == PathFillType::EvenOdd
}

/// `path.toSVGString()`: the path as SVG path data, in `SkParsePath::ToSVGString`'s absolute
/// encoding and number formatting.
pub fn to_svg(path: &Path) -> String {
    path.to_svg()
}

/// `Path.MakeFromSVGString`: the path an SVG path string describes, or `None` when it does not
/// parse.
pub fn from_svg(svg: &str) -> Option<Path> {
    Path::from_svg(svg)
}

/// `boundsOf` (`canvas/flatten.ts` and `canvas/outline-stroke.ts`): the box every path covers, or
/// `None` when they cover nothing.
pub fn bounds_union(paths: &[Path]) -> Option<(f32, f32, f32, f32)> {
    let first = paths.first()?;
    let (mut left, mut top, mut right, mut bottom) = rect_of(first.bounds());
    for path in &paths[1..] {
        let (l, t, r, b) = rect_of(path.bounds());
        left = left.min(l);
        top = top.min(t);
        right = right.max(r);
        bottom = bottom.max(b);
    }
    (right > left && bottom > top).then_some((left, top, right, bottom))
}

fn rect_of(rect: &skia_safe::Rect) -> (f32, f32, f32, f32) {
    (rect.left, rect.top, rect.right, rect.bottom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::Point;

    fn rect_path(left: f32, top: f32, right: f32, bottom: f32) -> Path {
        let mut builder = PathBuilder::default();
        builder.move_to(Point::new(left, top));
        builder.line_to(Point::new(right, top));
        builder.line_to(Point::new(right, bottom));
        builder.line_to(Point::new(left, bottom));
        builder.close();
        builder.detach()
    }

    fn bounds(path: &Path) -> (f32, f32, f32, f32) {
        rect_of(path.bounds())
    }

    fn contours(path: &Path) -> usize {
        to_svg(path).matches('M').count()
    }

    #[test]
    fn operation_names_map_to_figmas_four() {
        assert_eq!(FigmaOp::from_operation("UNION"), Some(FigmaOp::Union));
        assert_eq!(FigmaOp::from_operation("SUBTRACT"), Some(FigmaOp::Subtract));
        assert_eq!(
            FigmaOp::from_operation("INTERSECT"),
            Some(FigmaOp::Intersect)
        );
        assert_eq!(FigmaOp::from_operation("EXCLUDE"), Some(FigmaOp::Exclude));
        assert_eq!(FigmaOp::from_operation("MERGE"), None);
        assert_eq!(FigmaOp::Union.path_op(), PathOp::Union);
        assert_eq!(FigmaOp::Subtract.path_op(), PathOp::Difference);
        assert_eq!(FigmaOp::Intersect.path_op(), PathOp::Intersect);
        assert_eq!(FigmaOp::Exclude.path_op(), PathOp::XOR);
    }

    #[test]
    fn union_of_two_rects_keeps_both() {
        let one = rect_path(0.0, 0.0, 10.0, 10.0);
        let two = rect_path(10.0, 0.0, 20.0, 10.0);
        let united = combine(&one, &two, FigmaOp::Union).unwrap();
        assert_eq!(bounds(&united), (0.0, 0.0, 20.0, 10.0));
        // One contour: the shared edge joins them.
        assert_eq!(contours(&united), 1);
    }

    #[test]
    fn subtract_leaves_the_hole_out() {
        let one = rect_path(0.0, 0.0, 20.0, 10.0);
        let two = rect_path(5.0, 0.0, 15.0, 10.0);
        let cut = combine(&one, &two, FigmaOp::Subtract).unwrap();
        assert_eq!(bounds(&cut), (0.0, 0.0, 20.0, 10.0));
        assert_eq!(contours(&cut), 2);
    }

    #[test]
    fn intersect_keeps_the_overlap() {
        let one = rect_path(0.0, 0.0, 10.0, 10.0);
        let two = rect_path(5.0, 0.0, 15.0, 10.0);
        let both = combine(&one, &two, FigmaOp::Intersect).unwrap();
        assert_eq!(bounds(&both), (5.0, 0.0, 10.0, 10.0));
        assert_eq!(contours(&both), 1);
    }

    #[test]
    fn exclude_keeps_the_non_overlap() {
        let one = rect_path(0.0, 0.0, 10.0, 10.0);
        let two = rect_path(5.0, 0.0, 15.0, 10.0);
        let either = combine(&one, &two, FigmaOp::Exclude).unwrap();
        assert_eq!(bounds(&either), (0.0, 0.0, 15.0, 10.0));
        assert_eq!(contours(&either), 2);
    }

    #[test]
    fn combining_left_to_right_and_from_one_operand() {
        let one = rect_path(0.0, 0.0, 10.0, 10.0);
        let two = rect_path(10.0, 0.0, 20.0, 10.0);
        let three = rect_path(20.0, 0.0, 30.0, 10.0);
        let all = combine_all(&[one.clone(), two.clone(), three.clone()], FigmaOp::Union).unwrap();
        assert_eq!(bounds(&all), (0.0, 0.0, 30.0, 10.0));
        let single = combine_all(std::slice::from_ref(&one), FigmaOp::Union).unwrap();
        assert_eq!(bounds(&single), bounds(&one));
        assert!(combine_all(&[], FigmaOp::Union).is_none());
    }

    #[test]
    fn unite_merges_every_region() {
        let regions = [
            rect_path(0.0, 0.0, 10.0, 10.0),
            rect_path(10.0, 0.0, 20.0, 10.0),
            rect_path(20.0, 0.0, 30.0, 10.0),
        ];
        let united = unite(&regions).unwrap();
        assert_eq!(bounds(&united), (0.0, 0.0, 30.0, 10.0));
        assert_eq!(contours(&united), 1);
        assert!(unite(&[]).is_none());
    }

    #[test]
    fn a_zero_width_stroke_is_a_hairline_and_has_no_outline() {
        let line = {
            let mut builder = PathBuilder::default();
            builder.move_to(Point::new(0.0, 0.0));
            builder.line_to(Point::new(10.0, 0.0));
            builder.detach()
        };
        assert!(stroke_outline(&line, &StrokeOptions::of_width(0.0)).is_none());
    }

    #[test]
    fn a_butt_capped_line_outline_is_the_weight_thick() {
        let line = {
            let mut builder = PathBuilder::default();
            builder.move_to(Point::new(0.0, 0.0));
            builder.line_to(Point::new(10.0, 0.0));
            builder.detach()
        };
        let outline = stroke_outline(&line, &StrokeOptions::of_width(2.0)).unwrap();
        let (l, t, r, b) = bounds(&outline);
        assert!(l.abs() < 1e-3 && r > 9.999 && r < 10.001);
        assert!(t > -1.001 && t < -0.999 && b > 0.999 && b < 1.001);
    }

    #[test]
    fn a_round_capped_line_reaches_past_its_ends() {
        let line = {
            let mut builder = PathBuilder::default();
            builder.move_to(Point::new(0.0, 0.0));
            builder.line_to(Point::new(10.0, 0.0));
            builder.detach()
        };
        let options = StrokeOptions {
            cap: StrokeCap::Round,
            ..StrokeOptions::of_width(2.0)
        };
        let outline = stroke_outline(&line, &options).unwrap();
        let (l, _, r, _) = bounds(&outline);
        assert!(l > -1.001 && l < -0.999 && r > 10.999 && r < 11.001);
    }

    #[test]
    fn a_centred_stroke_band_is_the_weight_wide() {
        let shape = rect_path(0.0, 0.0, 10.0, 10.0);
        let band = stroke_area(
            &shape,
            2.0,
            StrokeAlign::Center,
            &shape,
            &StrokeOptions::of_width(2.0),
        )
        .unwrap();
        assert_eq!(bounds(&band), (-1.0, -1.0, 11.0, 11.0));
    }

    #[test]
    fn an_inside_stroke_stays_within_the_shape() {
        let shape = rect_path(0.0, 0.0, 10.0, 10.0);
        let band = stroke_area(
            &shape,
            2.0,
            StrokeAlign::Inside,
            &shape,
            &StrokeOptions::of_width(2.0),
        )
        .unwrap();
        assert_eq!(bounds(&band), (0.0, 0.0, 10.0, 10.0));
    }

    #[test]
    fn an_outside_stroke_lies_past_the_shape() {
        let shape = rect_path(0.0, 0.0, 10.0, 10.0);
        let band = stroke_area(
            &shape,
            2.0,
            StrokeAlign::Outside,
            &shape,
            &StrokeOptions::of_width(2.0),
        )
        .unwrap();
        // Twice the weight wide, minus the shape: the outer half remains, two pixels out.
        assert_eq!(bounds(&band), (-2.0, -2.0, 12.0, 12.0));
        // Both rings: Skia's difference keeps the band's inner contour, as CanvasKit's does.
        assert_eq!(contours(&band), 2);
    }

    #[test]
    fn placing_keeps_the_fill_rule() {
        let mut shape = rect_path(0.0, 0.0, 10.0, 10.0);
        shape.set_fill_type(PathFillType::EvenOdd);
        let moved = placed(&shape, &Matrix::translate((5.0, 3.0)));
        assert_eq!(bounds(&moved), (5.0, 3.0, 15.0, 13.0));
        assert_eq!(moved.fill_type(), PathFillType::EvenOdd);
        assert!(is_even_odd(&moved));
    }

    #[test]
    fn svg_strings_print_like_canvaskit() {
        let square = rect_path(0.0, 0.0, 10.0, 10.0);
        // The bytes CanvasKit 0.41.1 prints for the same path, and the same path again after a
        // round trip through `MakeFromSVGString`.
        assert_eq!(to_svg(&square), "M0 0L10 0L10 10L0 10L0 0Z");
        let parsed = from_svg("M0 0L10 0L10 10L0 10L0 0Z").unwrap();
        assert_eq!(bounds(&parsed), (0.0, 0.0, 10.0, 10.0));
        assert!(from_svg("not a path").is_none());
    }

    /// `Path.copy()` keeps the fill rule, so an operand's hole stays open in what copies it.
    #[test]
    fn a_ring_keeps_its_hole_through_a_copy_and_a_union() {
        let mut builder = PathBuilder::default();
        builder.add_path(&rect_path(0.0, 0.0, 80.0, 80.0), None);
        builder.add_path(&rect_path(20.0, 20.0, 60.0, 60.0), None);
        let mut ring = builder.detach();
        ring.set_fill_type(PathFillType::EvenOdd);
        let hole = Point::new(40.0, 40.0);
        assert!(!ring.contains(hole));
        assert!(!copy(&ring).contains(hole));

        let beside = rect_path(100.0, 0.0, 160.0, 80.0);
        let operands = [ring, beside];
        let united = combine_all(&operands, FigmaOp::Union).unwrap();
        assert!(!united.contains(hole));
        assert!(
            united.contains(Point::new(10.0, 10.0)) && united.contains(Point::new(130.0, 40.0))
        );
        assert!(!unite(&operands).unwrap().contains(hole));
    }

    /// The bytes CanvasKit 0.41.1 prints for the same calls, recorded from the frozen TS toolchain
    /// (`node_modules/canvaskit-wasm`): a union, a stroked band, and a difference of the two.
    #[test]
    fn path_data_is_canvaskits_bytes() {
        let square = rect_path(0.0, 0.0, 10.0, 10.0);
        let overlap = rect_path(5.0, 0.0, 15.0, 10.0);
        assert_eq!(
            to_svg(&combine(&square, &overlap, FigmaOp::Union).unwrap()),
            "M5 0L0 0L0 10L15 10L15 0L5 0Z"
        );
        let band = stroke_outline(&square, &StrokeOptions::of_width(2.0)).unwrap();
        assert_eq!(
            to_svg(&band),
            "M-1 -1L11 -1L11 11L-1 11L-1 -1ZM1 1L1 9L9 9L9 1L1 1Z"
        );
        let outside = stroke_area(
            &square,
            2.0,
            StrokeAlign::Outside,
            &square,
            &StrokeOptions::of_width(2.0),
        )
        .unwrap();
        assert_eq!(
            to_svg(&outside),
            "M12 -2L-2 -2L-2 12L12 12L12 -2ZM10 0L0 0L0 10L10 10L10 0Z"
        );
    }

    #[test]
    fn bounds_union_takes_every_box() {
        let paths = [
            rect_path(0.0, 0.0, 10.0, 10.0),
            rect_path(4.0, 6.0, 20.0, 8.0),
        ];
        assert_eq!(bounds_union(&paths), Some((0.0, 0.0, 20.0, 10.0)));
        assert_eq!(bounds_union(&[]), None);
    }
}
