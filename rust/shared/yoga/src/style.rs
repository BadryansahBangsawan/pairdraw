//! `yoga/style/Style.h`, `StyleLength.h`, `StyleSizeLength.h`, `GridTrack.h` and `GridLine.h` of
//! the OpenPencil fork (grid branch `d96884e`).
//!
//! The C++ stores values through `StyleValuePool` handles for compactness; that is a storage
//! detail with no effect on the resulting floats, so this port stores the values themselves. The
//! constructors keep the C++ filters (a NaN or infinite point or percent is undefined), the
//! resolvers keep the C++ expression order (`value * referenceLength * 0.01f`), and the edge
//! resolution keeps the Start/End-before-Left/Right order.

use crate::enums::{
    BoxSizing, Dimension, Direction, Display, Edge, FlexDirection, Gutter, Justify, Overflow,
    PhysicalEdge, PositionType, Wrap,
};
use crate::numeric::{FloatOptional, is_infinity, is_undefined, max_or_defined};

/// `Unit`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Undefined,
    Point,
    Percent,
    Auto,
    MaxContent,
    FitContent,
    Stretch,
}

/// `StyleLength`: a CSS length-percentage, `auto`, or undefined.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StyleLength {
    value: FloatOptional,
    unit: Unit,
}

impl StyleLength {
    pub fn points(value: f32) -> Self {
        if is_undefined(value) || is_infinity(value) {
            Self::undefined()
        } else {
            Self {
                value: FloatOptional::new(value),
                unit: Unit::Point,
            }
        }
    }

    pub fn percent(value: f32) -> Self {
        if is_undefined(value) || is_infinity(value) {
            Self::undefined()
        } else {
            Self {
                value: FloatOptional::new(value),
                unit: Unit::Percent,
            }
        }
    }

    pub fn auto() -> Self {
        Self {
            value: FloatOptional::undefined(),
            unit: Unit::Auto,
        }
    }

    pub fn undefined() -> Self {
        Self {
            value: FloatOptional::undefined(),
            unit: Unit::Undefined,
        }
    }

    pub fn is_auto(self) -> bool {
        self.unit == Unit::Auto
    }

    pub fn is_undefined(self) -> bool {
        self.unit == Unit::Undefined
    }

    pub fn is_points(self) -> bool {
        self.unit == Unit::Point
    }

    pub fn is_percent(self) -> bool {
        self.unit == Unit::Percent
    }

    pub fn is_defined(self) -> bool {
        !self.is_undefined()
    }

    pub fn value(self) -> FloatOptional {
        self.value
    }

    /// `StyleLength::resolve`: points pass through, percent scales by a hundredth of the reference,
    /// and every keyword (auto included) is undefined.
    pub fn resolve(self, reference_length: f32) -> FloatOptional {
        match self.unit {
            Unit::Point => self.value,
            Unit::Percent => FloatOptional::new(self.value.unwrap() * reference_length * 0.01),
            _ => FloatOptional::undefined(),
        }
    }
}

/// `StyleSizeLength`: like `StyleLength` plus the size keywords, and the fork's `stretch(fraction)`
/// which stores a fraction (the `fr` value) with the Stretch unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StyleSizeLength {
    value: FloatOptional,
    unit: Unit,
}

impl StyleSizeLength {
    pub fn points(value: f32) -> Self {
        if is_undefined(value) || is_infinity(value) {
            Self::undefined()
        } else {
            Self {
                value: FloatOptional::new(value),
                unit: Unit::Point,
            }
        }
    }

    pub fn percent(value: f32) -> Self {
        if is_undefined(value) || is_infinity(value) {
            Self::undefined()
        } else {
            Self {
                value: FloatOptional::new(value),
                unit: Unit::Percent,
            }
        }
    }

    pub fn stretch(fraction: f32) -> Self {
        if is_undefined(fraction) || is_infinity(fraction) {
            Self::undefined()
        } else {
            Self {
                value: FloatOptional::new(fraction),
                unit: Unit::Stretch,
            }
        }
    }

    pub fn auto() -> Self {
        Self {
            value: FloatOptional::undefined(),
            unit: Unit::Auto,
        }
    }

    pub fn max_content() -> Self {
        Self {
            value: FloatOptional::undefined(),
            unit: Unit::MaxContent,
        }
    }

    pub fn fit_content() -> Self {
        Self {
            value: FloatOptional::undefined(),
            unit: Unit::FitContent,
        }
    }

    /// The keyword-only stretch (`setWidthStretch` in the fork maps through `stretch(1)`; this
    /// constructor is the bare keyword the C++ also has).
    pub fn of_stretch() -> Self {
        Self {
            value: FloatOptional::undefined(),
            unit: Unit::Stretch,
        }
    }

    pub fn undefined() -> Self {
        Self {
            value: FloatOptional::undefined(),
            unit: Unit::Undefined,
        }
    }

    pub fn is_auto(self) -> bool {
        self.unit == Unit::Auto
    }

    pub fn is_max_content(self) -> bool {
        self.unit == Unit::MaxContent
    }

    pub fn is_fit_content(self) -> bool {
        self.unit == Unit::FitContent
    }

    pub fn is_stretch(self) -> bool {
        self.unit == Unit::Stretch
    }

    pub fn is_undefined(self) -> bool {
        self.unit == Unit::Undefined
    }

    pub fn is_defined(self) -> bool {
        !self.is_undefined()
    }

    pub fn is_points(self) -> bool {
        self.unit == Unit::Point
    }

    pub fn is_percent(self) -> bool {
        self.unit == Unit::Percent
    }

    pub fn value(self) -> FloatOptional {
        self.value
    }

    pub fn resolve(self, reference_length: f32) -> FloatOptional {
        match self.unit {
            Unit::Point => self.value,
            Unit::Percent => FloatOptional::new(self.value.unwrap() * reference_length * 0.01),
            _ => FloatOptional::undefined(),
        }
    }

    /// `StyleSizeLength::inexactEquals`: the same unit and a value within the epsilon.
    pub fn inexact_equals(self, other: Self) -> bool {
        self.unit == other.unit
            && crate::numeric::inexact_equals(self.value.unwrap(), other.value.unwrap())
    }
}

/// `GridLine`: an auto line, an integer line, or a span count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridLine {
    pub kind: crate::enums::GridLineType,
    /// Line position (1, 2, -1, -2, ...) or span count; 0 for auto.
    pub integer: i32,
}

impl GridLine {
    pub fn auto() -> Self {
        GridLine {
            kind: crate::enums::GridLineType::Auto,
            integer: 0,
        }
    }

    pub fn from_integer(value: i32) -> Self {
        GridLine {
            kind: crate::enums::GridLineType::Integer,
            integer: value,
        }
    }

    pub fn span(value: i32) -> Self {
        GridLine {
            kind: crate::enums::GridLineType::Span,
            integer: value,
        }
    }

    pub fn is_auto(self) -> bool {
        self.kind == crate::enums::GridLineType::Auto
    }

    pub fn is_integer(self) -> bool {
        self.kind == crate::enums::GridLineType::Integer
    }

    pub fn is_span(self) -> bool {
        self.kind == crate::enums::GridLineType::Span
    }
}

/// ECMAScript `ToInt32`, the conversion the fork's wasm binding applies to a JS number before it
/// reaches `GridLine::fromInteger`. `Infinity`, `-Infinity` and `NaN` become 0; a value is taken
/// modulo 2^32 and read as a signed 32-bit integer (`2^31` becomes `-2^31`).
pub fn js_to_int32(value: f64) -> i32 {
    if value.is_nan() || value.is_infinite() {
        return 0;
    }
    let truncated = value.trunc();
    let modulo = truncated % 4_294_967_296.0;
    let modulo = if modulo < 0.0 {
        modulo + 4_294_967_296.0
    } else {
        modulo
    };
    modulo as u32 as i32
}

/// `GridTrackSize`: a min and a max sizing function.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridTrackSize {
    pub min_sizing_function: StyleSizeLength,
    pub max_sizing_function: StyleSizeLength,
}

impl GridTrackSize {
    pub fn auto() -> Self {
        GridTrackSize {
            min_sizing_function: StyleSizeLength::auto(),
            max_sizing_function: StyleSizeLength::auto(),
        }
    }

    pub fn length(points: f32) -> Self {
        let length = StyleSizeLength::points(points);
        GridTrackSize {
            min_sizing_function: length,
            max_sizing_function: length,
        }
    }

    pub fn fr(fraction: f32) -> Self {
        GridTrackSize {
            min_sizing_function: StyleSizeLength::auto(),
            max_sizing_function: StyleSizeLength::stretch(fraction),
        }
    }

    pub fn percent(percentage: f32) -> Self {
        GridTrackSize {
            min_sizing_function: StyleSizeLength::percent(percentage),
            max_sizing_function: StyleSizeLength::percent(percentage),
        }
    }

    pub fn minmax(min: StyleSizeLength, max: StyleSizeLength) -> Self {
        GridTrackSize {
            min_sizing_function: min,
            max_sizing_function: max,
        }
    }
}

/// `GridTrackList`.
pub type GridTrackList = Vec<GridTrackSize>;

const EDGE_COUNT: usize = 9;
const GUTTER_COUNT: usize = 3;
const DIMENSION_COUNT: usize = 2;

/// `Style`.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    direction: Direction,
    flex_direction: FlexDirection,
    justify_content: Justify,
    justify_items: Justify,
    justify_self: Justify,
    align_content: crate::enums::Align,
    align_items: crate::enums::Align,
    align_self: crate::enums::Align,
    position_type: PositionType,
    flex_wrap: Wrap,
    overflow: Overflow,
    display: Display,
    box_sizing: BoxSizing,

    flex: FloatOptional,
    flex_grow: FloatOptional,
    flex_shrink: FloatOptional,
    flex_basis: StyleSizeLength,
    margin: [StyleLength; EDGE_COUNT],
    position: [StyleLength; EDGE_COUNT],
    padding: [StyleLength; EDGE_COUNT],
    border: [StyleLength; EDGE_COUNT],
    gap: [StyleLength; GUTTER_COUNT],
    dimensions: [StyleSizeLength; DIMENSION_COUNT],
    min_dimensions: [StyleSizeLength; DIMENSION_COUNT],
    max_dimensions: [StyleSizeLength; DIMENSION_COUNT],
    aspect_ratio: FloatOptional,

    grid_template_columns: GridTrackList,
    grid_template_rows: GridTrackList,
    grid_auto_columns: GridTrackList,
    grid_auto_rows: GridTrackList,
    grid_column_start: GridLine,
    grid_column_end: GridLine,
    grid_row_start: GridLine,
    grid_row_end: GridLine,
}

impl Default for Style {
    /// The member defaults of `Style.h:820-889` (direction inherit, flex direction column, justify
    /// flex-start, items/self alignment stretch/auto, relative position, no wrap, visible overflow,
    /// flex display, border-box, flex-basis/dimensions auto, every other value undefined).
    fn default() -> Self {
        Style {
            direction: Direction::Inherit,
            flex_direction: FlexDirection::Column,
            justify_content: Justify::FlexStart,
            justify_items: Justify::Stretch,
            justify_self: Justify::Auto,
            align_content: crate::enums::Align::FlexStart,
            align_items: crate::enums::Align::Stretch,
            align_self: crate::enums::Align::Auto,
            position_type: PositionType::Relative,
            flex_wrap: Wrap::NoWrap,
            overflow: Overflow::Visible,
            display: Display::Flex,
            box_sizing: BoxSizing::BorderBox,
            flex: FloatOptional::undefined(),
            flex_grow: FloatOptional::undefined(),
            flex_shrink: FloatOptional::undefined(),
            flex_basis: StyleSizeLength::auto(),
            margin: [StyleLength::undefined(); EDGE_COUNT],
            position: [StyleLength::undefined(); EDGE_COUNT],
            padding: [StyleLength::undefined(); EDGE_COUNT],
            border: [StyleLength::undefined(); EDGE_COUNT],
            gap: [StyleLength::undefined(); GUTTER_COUNT],
            dimensions: [StyleSizeLength::auto(), StyleSizeLength::auto()],
            min_dimensions: [StyleSizeLength::undefined(); DIMENSION_COUNT],
            max_dimensions: [StyleSizeLength::undefined(); DIMENSION_COUNT],
            aspect_ratio: FloatOptional::undefined(),
            grid_template_columns: Vec::new(),
            grid_template_rows: Vec::new(),
            grid_auto_columns: Vec::new(),
            grid_auto_rows: Vec::new(),
            grid_column_start: GridLine::auto(),
            grid_column_end: GridLine::auto(),
            grid_row_start: GridLine::auto(),
            grid_row_end: GridLine::auto(),
        }
    }
}

impl Style {
    pub fn direction(&self) -> Direction {
        self.direction
    }

    pub fn set_direction(&mut self, value: Direction) {
        self.direction = value;
    }

    pub fn flex_direction(&self) -> FlexDirection {
        self.flex_direction
    }

    pub fn set_flex_direction(&mut self, value: FlexDirection) {
        self.flex_direction = value;
    }

    pub fn justify_content(&self) -> Justify {
        self.justify_content
    }

    pub fn set_justify_content(&mut self, value: Justify) {
        self.justify_content = value;
    }

    pub fn justify_items(&self) -> Justify {
        self.justify_items
    }

    pub fn set_justify_items(&mut self, value: Justify) {
        self.justify_items = value;
    }

    pub fn justify_self(&self) -> Justify {
        self.justify_self
    }

    pub fn set_justify_self(&mut self, value: Justify) {
        self.justify_self = value;
    }

    pub fn align_content(&self) -> crate::enums::Align {
        self.align_content
    }

    pub fn set_align_content(&mut self, value: crate::enums::Align) {
        self.align_content = value;
    }

    pub fn align_items(&self) -> crate::enums::Align {
        self.align_items
    }

    pub fn set_align_items(&mut self, value: crate::enums::Align) {
        self.align_items = value;
    }

    pub fn align_self(&self) -> crate::enums::Align {
        self.align_self
    }

    pub fn set_align_self(&mut self, value: crate::enums::Align) {
        self.align_self = value;
    }

    pub fn position_type(&self) -> PositionType {
        self.position_type
    }

    pub fn set_position_type(&mut self, value: PositionType) {
        self.position_type = value;
    }

    pub fn flex_wrap(&self) -> Wrap {
        self.flex_wrap
    }

    pub fn set_flex_wrap(&mut self, value: Wrap) {
        self.flex_wrap = value;
    }

    pub fn overflow(&self) -> Overflow {
        self.overflow
    }

    pub fn set_overflow(&mut self, value: Overflow) {
        self.overflow = value;
    }

    pub fn display(&self) -> Display {
        self.display
    }

    pub fn set_display(&mut self, value: Display) {
        self.display = value;
    }

    pub fn flex(&self) -> FloatOptional {
        self.flex
    }

    pub fn set_flex(&mut self, value: FloatOptional) {
        self.flex = value;
    }

    pub fn flex_grow(&self) -> FloatOptional {
        self.flex_grow
    }

    pub fn set_flex_grow(&mut self, value: FloatOptional) {
        self.flex_grow = value;
    }

    pub fn flex_shrink(&self) -> FloatOptional {
        self.flex_shrink
    }

    pub fn set_flex_shrink(&mut self, value: FloatOptional) {
        self.flex_shrink = value;
    }

    pub fn flex_basis(&self) -> StyleSizeLength {
        self.flex_basis
    }

    pub fn set_flex_basis(&mut self, value: StyleSizeLength) {
        self.flex_basis = value;
    }

    pub fn margin(&self, edge: Edge) -> StyleLength {
        self.margin[edge.index()]
    }

    pub fn set_margin(&mut self, edge: Edge, value: StyleLength) {
        self.margin[edge.index()] = value;
    }

    pub fn position(&self, edge: Edge) -> StyleLength {
        self.position[edge.index()]
    }

    pub fn set_position(&mut self, edge: Edge, value: StyleLength) {
        self.position[edge.index()] = value;
    }

    pub fn padding(&self, edge: Edge) -> StyleLength {
        self.padding[edge.index()]
    }

    pub fn set_padding(&mut self, edge: Edge, value: StyleLength) {
        self.padding[edge.index()] = value;
    }

    pub fn border(&self, edge: Edge) -> StyleLength {
        self.border[edge.index()]
    }

    pub fn set_border(&mut self, edge: Edge, value: StyleLength) {
        self.border[edge.index()] = value;
    }

    pub fn gap(&self, gutter: Gutter) -> StyleLength {
        self.gap[gutter.index()]
    }

    pub fn set_gap(&mut self, gutter: Gutter, value: StyleLength) {
        self.gap[gutter.index()] = value;
    }

    pub fn dimension(&self, axis: Dimension) -> StyleSizeLength {
        self.dimensions[axis.index()]
    }

    pub fn set_dimension(&mut self, axis: Dimension, value: StyleSizeLength) {
        self.dimensions[axis.index()] = value;
    }

    pub fn min_dimension(&self, axis: Dimension) -> StyleSizeLength {
        self.min_dimensions[axis.index()]
    }

    pub fn set_min_dimension(&mut self, axis: Dimension, value: StyleSizeLength) {
        self.min_dimensions[axis.index()] = value;
    }

    pub fn max_dimension(&self, axis: Dimension) -> StyleSizeLength {
        self.max_dimensions[axis.index()]
    }

    pub fn set_max_dimension(&mut self, axis: Dimension, value: StyleSizeLength) {
        self.max_dimensions[axis.index()] = value;
    }

    pub fn aspect_ratio(&self) -> FloatOptional {
        self.aspect_ratio
    }

    /// `Style::setAspectRatio`: a zero or infinite ratio acts as auto.
    #[allow(clippy::float_cmp)]
    pub fn set_aspect_ratio(&mut self, value: FloatOptional) {
        self.aspect_ratio = if value.unwrap() == 0.0 || is_infinity(value.unwrap()) {
            FloatOptional::undefined()
        } else {
            value
        };
    }

    pub fn box_sizing(&self) -> BoxSizing {
        self.box_sizing
    }

    pub fn set_box_sizing(&mut self, value: BoxSizing) {
        self.box_sizing = value;
    }

    pub fn grid_template_columns(&self) -> &GridTrackList {
        &self.grid_template_columns
    }

    pub fn set_grid_template_columns(&mut self, value: GridTrackList) {
        self.grid_template_columns = value;
    }

    pub fn grid_template_rows(&self) -> &GridTrackList {
        &self.grid_template_rows
    }

    pub fn set_grid_template_rows(&mut self, value: GridTrackList) {
        self.grid_template_rows = value;
    }

    pub fn grid_auto_columns(&self) -> &GridTrackList {
        &self.grid_auto_columns
    }

    pub fn set_grid_auto_columns(&mut self, value: GridTrackList) {
        self.grid_auto_columns = value;
    }

    pub fn grid_auto_rows(&self) -> &GridTrackList {
        &self.grid_auto_rows
    }

    pub fn set_grid_auto_rows(&mut self, value: GridTrackList) {
        self.grid_auto_rows = value;
    }

    pub fn grid_column_start(&self) -> GridLine {
        self.grid_column_start
    }

    pub fn set_grid_column_start(&mut self, value: GridLine) {
        self.grid_column_start = value;
    }

    pub fn grid_column_end(&self) -> GridLine {
        self.grid_column_end
    }

    pub fn set_grid_column_end(&mut self, value: GridLine) {
        self.grid_column_end = value;
    }

    pub fn grid_row_start(&self) -> GridLine {
        self.grid_row_start
    }

    pub fn set_grid_row_start(&mut self, value: GridLine) {
        self.grid_row_start = value;
    }

    pub fn grid_row_end(&self) -> GridLine {
        self.grid_row_end
    }

    pub fn set_grid_row_end(&mut self, value: GridLine) {
        self.grid_row_end = value;
    }

    /// `resolvedMinDimension`: a content-box min adds its padding and border.
    pub fn resolved_min_dimension(
        &self,
        direction: Direction,
        axis: Dimension,
        reference_length: f32,
        owner_width: f32,
    ) -> FloatOptional {
        let value = self.min_dimension(axis).resolve(reference_length);
        if self.box_sizing == BoxSizing::BorderBox {
            return value;
        }
        let padding_and_border = FloatOptional::new(self.compute_padding_and_border_for_dimension(
            direction,
            axis,
            owner_width,
        ));
        crate::numeric::add_optional(
            value,
            if padding_and_border.is_defined() {
                padding_and_border
            } else {
                FloatOptional::new(0.0)
            },
        )
    }

    /// `resolvedMaxDimension`.
    pub fn resolved_max_dimension(
        &self,
        direction: Direction,
        axis: Dimension,
        reference_length: f32,
        owner_width: f32,
    ) -> FloatOptional {
        let value = self.max_dimension(axis).resolve(reference_length);
        if self.box_sizing == BoxSizing::BorderBox {
            return value;
        }
        let padding_and_border = FloatOptional::new(self.compute_padding_and_border_for_dimension(
            direction,
            axis,
            owner_width,
        ));
        crate::numeric::add_optional(
            value,
            if padding_and_border.is_defined() {
                padding_and_border
            } else {
                FloatOptional::new(0.0)
            },
        )
    }

    pub fn horizontal_insets_defined(&self) -> bool {
        self.position[Edge::Left.index()].is_defined()
            || self.position[Edge::Right.index()].is_defined()
            || self.position[Edge::All.index()].is_defined()
            || self.position[Edge::Horizontal.index()].is_defined()
            || self.position[Edge::Start.index()].is_defined()
            || self.position[Edge::End.index()].is_defined()
    }

    pub fn vertical_insets_defined(&self) -> bool {
        self.position[Edge::Top.index()].is_defined()
            || self.position[Edge::Bottom.index()].is_defined()
            || self.position[Edge::All.index()].is_defined()
            || self.position[Edge::Vertical.index()].is_defined()
    }

    pub fn is_flex_start_position_defined(
        &self,
        axis: FlexDirection,
        direction: Direction,
    ) -> bool {
        self.compute_position(crate::enums::flex_start_edge(axis), direction)
            .is_defined()
    }

    pub fn is_flex_start_position_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_position(crate::enums::flex_start_edge(axis), direction)
            .is_auto()
    }

    pub fn is_inline_start_position_defined(
        &self,
        axis: FlexDirection,
        direction: Direction,
    ) -> bool {
        self.compute_position(crate::enums::inline_start_edge(axis, direction), direction)
            .is_defined()
    }

    pub fn is_inline_start_position_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_position(crate::enums::inline_start_edge(axis, direction), direction)
            .is_auto()
    }

    pub fn is_flex_end_position_defined(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_position(crate::enums::flex_end_edge(axis), direction)
            .is_defined()
    }

    pub fn is_flex_end_position_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_position(crate::enums::flex_end_edge(axis), direction)
            .is_auto()
    }

    pub fn is_inline_end_position_defined(
        &self,
        axis: FlexDirection,
        direction: Direction,
    ) -> bool {
        self.compute_position(crate::enums::inline_end_edge(axis, direction), direction)
            .is_defined()
    }

    pub fn is_inline_end_position_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_position(crate::enums::inline_end_edge(axis, direction), direction)
            .is_auto()
    }

    pub fn compute_flex_start_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        axis_size: f32,
    ) -> f32 {
        self.compute_position(crate::enums::flex_start_edge(axis), direction)
            .resolve(axis_size)
            .unwrap_or(0.0)
    }

    pub fn compute_inline_start_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        axis_size: f32,
    ) -> f32 {
        self.compute_position(crate::enums::inline_start_edge(axis, direction), direction)
            .resolve(axis_size)
            .unwrap_or(0.0)
    }

    pub fn compute_flex_end_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        axis_size: f32,
    ) -> f32 {
        self.compute_position(crate::enums::flex_end_edge(axis), direction)
            .resolve(axis_size)
            .unwrap_or(0.0)
    }

    pub fn compute_inline_end_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        axis_size: f32,
    ) -> f32 {
        self.compute_position(crate::enums::inline_end_edge(axis, direction), direction)
            .resolve(axis_size)
            .unwrap_or(0.0)
    }

    pub fn compute_flex_start_margin(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        self.compute_margin(crate::enums::flex_start_edge(axis), direction)
            .resolve(width_size)
            .unwrap_or(0.0)
    }

    #[inline]
    pub fn compute_inline_start_margin(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        self.compute_margin(crate::enums::inline_start_edge(axis, direction), direction)
            .resolve(width_size)
            .unwrap_or(0.0)
    }

    pub fn compute_flex_end_margin(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        self.compute_margin(crate::enums::flex_end_edge(axis), direction)
            .resolve(width_size)
            .unwrap_or(0.0)
    }

    #[inline]
    pub fn compute_inline_end_margin(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        self.compute_margin(crate::enums::inline_end_edge(axis, direction), direction)
            .resolve(width_size)
            .unwrap_or(0.0)
    }

    pub fn compute_flex_start_border(&self, axis: FlexDirection, direction: Direction) -> f32 {
        max_or_defined(
            self.compute_border(crate::enums::flex_start_edge(axis), direction)
                .resolve(0.0)
                .unwrap(),
            0.0,
        )
    }

    #[inline]
    pub fn compute_inline_start_border(&self, axis: FlexDirection, direction: Direction) -> f32 {
        max_or_defined(
            self.compute_border(crate::enums::inline_start_edge(axis, direction), direction)
                .resolve(0.0)
                .unwrap(),
            0.0,
        )
    }

    pub fn compute_flex_end_border(&self, axis: FlexDirection, direction: Direction) -> f32 {
        max_or_defined(
            self.compute_border(crate::enums::flex_end_edge(axis), direction)
                .resolve(0.0)
                .unwrap(),
            0.0,
        )
    }

    #[inline]
    pub fn compute_inline_end_border(&self, axis: FlexDirection, direction: Direction) -> f32 {
        max_or_defined(
            self.compute_border(crate::enums::inline_end_edge(axis, direction), direction)
                .resolve(0.0)
                .unwrap(),
            0.0,
        )
    }

    pub fn compute_flex_start_padding(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        max_or_defined(
            self.compute_padding(crate::enums::flex_start_edge(axis), direction)
                .resolve(width_size)
                .unwrap(),
            0.0,
        )
    }

    #[inline]
    pub fn compute_inline_start_padding(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        max_or_defined(
            self.compute_padding(crate::enums::inline_start_edge(axis, direction), direction)
                .resolve(width_size)
                .unwrap(),
            0.0,
        )
    }

    pub fn compute_flex_end_padding(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        max_or_defined(
            self.compute_padding(crate::enums::flex_end_edge(axis), direction)
                .resolve(width_size)
                .unwrap(),
            0.0,
        )
    }

    #[inline]
    pub fn compute_inline_end_padding(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        max_or_defined(
            self.compute_padding(crate::enums::inline_end_edge(axis, direction), direction)
                .resolve(width_size)
                .unwrap(),
            0.0,
        )
    }

    #[inline]
    pub fn compute_inline_start_padding_and_border(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        self.compute_inline_start_padding(axis, direction, width_size)
            + self.compute_inline_start_border(axis, direction)
    }

    #[inline]
    pub fn compute_flex_start_padding_and_border(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        self.compute_flex_start_padding(axis, direction, width_size)
            + self.compute_flex_start_border(axis, direction)
    }

    #[inline]
    pub fn compute_inline_end_padding_and_border(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        self.compute_inline_end_padding(axis, direction, width_size)
            + self.compute_inline_end_border(axis, direction)
    }

    #[inline]
    pub fn compute_flex_end_padding_and_border(
        &self,
        axis: FlexDirection,
        direction: Direction,
        width_size: f32,
    ) -> f32 {
        self.compute_flex_end_padding(axis, direction, width_size)
            + self.compute_flex_end_border(axis, direction)
    }

    pub fn compute_padding_and_border_for_dimension(
        &self,
        direction: Direction,
        dimension: Dimension,
        width_size: f32,
    ) -> f32 {
        let flex_direction = if dimension == Dimension::Width {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        };
        self.compute_flex_start_padding_and_border(flex_direction, direction, width_size)
            + self.compute_flex_end_padding_and_border(flex_direction, direction, width_size)
    }

    pub fn compute_border_for_axis(&self, axis: FlexDirection) -> f32 {
        self.compute_inline_start_border(axis, Direction::Ltr)
            + self.compute_inline_end_border(axis, Direction::Ltr)
    }

    #[inline]
    pub fn compute_margin_for_axis(&self, axis: FlexDirection, width_size: f32) -> f32 {
        self.compute_inline_start_margin(axis, Direction::Ltr, width_size)
            + self.compute_inline_end_margin(axis, Direction::Ltr, width_size)
    }

    #[inline]
    pub fn compute_gap_for_axis(&self, axis: FlexDirection, owner_size: f32) -> f32 {
        let gap = if crate::enums::is_row(axis) {
            self.compute_column_gap()
        } else {
            self.compute_row_gap()
        };
        max_or_defined(gap.resolve(owner_size).unwrap(), 0.0)
    }

    pub fn compute_gap_for_dimension(&self, dimension: Dimension, owner_size: f32) -> f32 {
        let gap = if dimension == Dimension::Width {
            self.compute_column_gap()
        } else {
            self.compute_row_gap()
        };
        max_or_defined(gap.resolve(owner_size).unwrap(), 0.0)
    }

    pub fn flex_start_margin_is_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_margin(crate::enums::flex_start_edge(axis), direction)
            .is_auto()
    }

    pub fn flex_end_margin_is_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_margin(crate::enums::flex_end_edge(axis), direction)
            .is_auto()
    }

    pub fn inline_start_margin_is_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_margin(crate::enums::inline_start_edge(axis, direction), direction)
            .is_auto()
    }

    pub fn inline_end_margin_is_auto(&self, axis: FlexDirection, direction: Direction) -> bool {
        self.compute_margin(crate::enums::inline_end_edge(axis, direction), direction)
            .is_auto()
    }

    fn compute_column_gap(&self) -> StyleLength {
        if self.gap[Gutter::Column.index()].is_defined() {
            self.gap[Gutter::Column.index()]
        } else {
            self.gap[Gutter::All.index()]
        }
    }

    fn compute_row_gap(&self) -> StyleLength {
        if self.gap[Gutter::Row.index()].is_defined() {
            self.gap[Gutter::Row.index()]
        } else {
            self.gap[Gutter::All.index()]
        }
    }

    fn compute_left_edge(
        &self,
        edges: &[StyleLength; EDGE_COUNT],
        direction: Direction,
    ) -> StyleLength {
        if direction == Direction::Ltr && edges[Edge::Start.index()].is_defined() {
            edges[Edge::Start.index()]
        } else if direction == Direction::Rtl && edges[Edge::End.index()].is_defined() {
            edges[Edge::End.index()]
        } else if edges[Edge::Left.index()].is_defined() {
            edges[Edge::Left.index()]
        } else if edges[Edge::Horizontal.index()].is_defined() {
            edges[Edge::Horizontal.index()]
        } else {
            edges[Edge::All.index()]
        }
    }

    fn compute_top_edge(&self, edges: &[StyleLength; EDGE_COUNT]) -> StyleLength {
        if edges[Edge::Top.index()].is_defined() {
            edges[Edge::Top.index()]
        } else if edges[Edge::Vertical.index()].is_defined() {
            edges[Edge::Vertical.index()]
        } else {
            edges[Edge::All.index()]
        }
    }

    fn compute_right_edge(
        &self,
        edges: &[StyleLength; EDGE_COUNT],
        direction: Direction,
    ) -> StyleLength {
        if direction == Direction::Ltr && edges[Edge::End.index()].is_defined() {
            edges[Edge::End.index()]
        } else if direction == Direction::Rtl && edges[Edge::Start.index()].is_defined() {
            edges[Edge::Start.index()]
        } else if edges[Edge::Right.index()].is_defined() {
            edges[Edge::Right.index()]
        } else if edges[Edge::Horizontal.index()].is_defined() {
            edges[Edge::Horizontal.index()]
        } else {
            edges[Edge::All.index()]
        }
    }

    fn compute_bottom_edge(&self, edges: &[StyleLength; EDGE_COUNT]) -> StyleLength {
        if edges[Edge::Bottom.index()].is_defined() {
            edges[Edge::Bottom.index()]
        } else if edges[Edge::Vertical.index()].is_defined() {
            edges[Edge::Vertical.index()]
        } else {
            edges[Edge::All.index()]
        }
    }

    /// `Style::computePosition`.
    pub fn compute_position(&self, edge: PhysicalEdge, direction: Direction) -> StyleLength {
        match edge {
            PhysicalEdge::Left => self.compute_left_edge(&self.position, direction),
            PhysicalEdge::Top => self.compute_top_edge(&self.position),
            PhysicalEdge::Right => self.compute_right_edge(&self.position, direction),
            PhysicalEdge::Bottom => self.compute_bottom_edge(&self.position),
        }
    }

    #[inline]
    fn compute_margin(&self, edge: PhysicalEdge, direction: Direction) -> StyleLength {
        match edge {
            PhysicalEdge::Left => self.compute_left_edge(&self.margin, direction),
            PhysicalEdge::Top => self.compute_top_edge(&self.margin),
            PhysicalEdge::Right => self.compute_right_edge(&self.margin, direction),
            PhysicalEdge::Bottom => self.compute_bottom_edge(&self.margin),
        }
    }

    #[inline]
    fn compute_padding(&self, edge: PhysicalEdge, direction: Direction) -> StyleLength {
        match edge {
            PhysicalEdge::Left => self.compute_left_edge(&self.padding, direction),
            PhysicalEdge::Top => self.compute_top_edge(&self.padding),
            PhysicalEdge::Right => self.compute_right_edge(&self.padding, direction),
            PhysicalEdge::Bottom => self.compute_bottom_edge(&self.padding),
        }
    }

    #[inline]
    fn compute_border(&self, edge: PhysicalEdge, direction: Direction) -> StyleLength {
        match edge {
            PhysicalEdge::Left => self.compute_left_edge(&self.border, direction),
            PhysicalEdge::Top => self.compute_top_edge(&self.border),
            PhysicalEdge::Right => self.compute_right_edge(&self.border, direction),
            PhysicalEdge::Bottom => self.compute_bottom_edge(&self.border),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::Align;

    #[test]
    fn lengths_filter_undefined_and_infinite() {
        assert!(StyleLength::points(f32::NAN).is_undefined());
        assert!(StyleLength::points(f32::INFINITY).is_undefined());
        assert!(StyleLength::percent(f32::NEG_INFINITY).is_undefined());
        assert!(StyleSizeLength::points(f32::NAN).is_undefined());
        assert!(StyleSizeLength::stretch(f32::INFINITY).is_undefined());
        assert!(StyleLength::points(4.0).is_points());
        assert!(StyleLength::undefined().is_undefined());
        assert!(StyleLength::auto().is_auto());
    }

    #[test]
    fn resolve_is_points_or_percent_of_the_reference() {
        assert_eq!(StyleLength::points(12.5).resolve(400.0).unwrap(), 12.5);
        assert_eq!(StyleLength::percent(25.0).resolve(400.0).unwrap(), 100.0);
        assert!(StyleLength::percent(25.0).resolve(f32::NAN).is_undefined());
        assert!(StyleLength::auto().resolve(100.0).is_undefined());
        assert!(StyleSizeLength::max_content().resolve(100.0).is_undefined());
        assert!(StyleSizeLength::of_stretch().resolve(100.0).is_undefined());
        assert_eq!(StyleSizeLength::stretch(2.0).value().unwrap(), 2.0);
    }

    #[test]
    fn style_defaults_match_the_fork() {
        let style = Style::default();
        assert_eq!(style.direction(), Direction::Inherit);
        assert_eq!(style.flex_direction(), FlexDirection::Column);
        assert_eq!(style.justify_content(), Justify::FlexStart);
        assert_eq!(style.justify_items(), Justify::Stretch);
        assert_eq!(style.justify_self(), Justify::Auto);
        assert_eq!(style.align_content(), Align::FlexStart);
        assert_eq!(style.align_items(), Align::Stretch);
        assert_eq!(style.align_self(), Align::Auto);
        assert_eq!(style.position_type(), PositionType::Relative);
        assert_eq!(style.flex_wrap(), Wrap::NoWrap);
        assert_eq!(style.overflow(), Overflow::Visible);
        assert_eq!(style.display(), Display::Flex);
        assert_eq!(style.box_sizing(), BoxSizing::BorderBox);
        assert!(style.flex().is_undefined());
        assert!(style.flex_basis().is_auto());
        assert!(style.dimension(Dimension::Width).is_auto());
        assert!(style.min_dimension(Dimension::Width).is_undefined());
        assert!(style.max_dimension(Dimension::Height).is_undefined());
        assert!(style.aspect_ratio().is_undefined());
        assert!(style.grid_template_columns().is_empty());
        assert!(style.grid_column_start().is_auto());
    }

    #[test]
    fn aspect_ratio_zero_and_infinite_are_auto() {
        let mut style = Style::default();
        style.set_aspect_ratio(FloatOptional::new(0.0));
        assert!(style.aspect_ratio().is_undefined());
        style.set_aspect_ratio(FloatOptional::new(f32::INFINITY));
        assert!(style.aspect_ratio().is_undefined());
        style.set_aspect_ratio(FloatOptional::new(1.5));
        assert_eq!(style.aspect_ratio().unwrap(), 1.5);
    }

    #[test]
    fn edge_resolution_prefers_start_and_end_over_left_and_right() {
        let mut style = Style::default();
        style.set_padding(Edge::Left, StyleLength::points(1.0));
        style.set_padding(Edge::Start, StyleLength::points(5.0));
        style.set_padding(Edge::Right, StyleLength::points(2.0));
        style.set_padding(Edge::End, StyleLength::points(6.0));
        style.set_padding(Edge::Horizontal, StyleLength::points(3.0));
        style.set_padding(Edge::All, StyleLength::points(4.0));

        // LTR: Start wins on the left, End wins on the right.
        assert_eq!(
            style.compute_inline_start_padding(FlexDirection::Row, Direction::Ltr, 10.0),
            5.0
        );
        assert_eq!(
            style.compute_inline_end_padding(FlexDirection::Row, Direction::Ltr, 10.0),
            6.0
        );
        // RTL: the logical start resolves to the right edge, where `Right` falls through to
        // `Start`, so the logical values stay 5 and 6 on their new sides.
        assert_eq!(
            style.compute_inline_start_padding(FlexDirection::Row, Direction::Rtl, 10.0),
            5.0
        );
        assert_eq!(
            style.compute_inline_end_padding(FlexDirection::Row, Direction::Rtl, 10.0),
            6.0
        );
        // Top falls back to Vertical, then All.
        assert_eq!(
            style.compute_flex_start_padding(FlexDirection::Column, Direction::Ltr, 10.0),
            4.0
        );
        style.set_padding(Edge::Vertical, StyleLength::points(7.0));
        assert_eq!(
            style.compute_flex_start_padding(FlexDirection::Column, Direction::Ltr, 10.0),
            7.0
        );
    }

    #[test]
    fn margin_auto_is_reported_per_edge() {
        let mut style = Style::default();
        style.set_margin(Edge::Left, StyleLength::points(8.0));
        style.set_margin(Edge::Right, StyleLength::auto());
        assert_eq!(
            style.compute_margin_for_axis(FlexDirection::Row, 100.0),
            8.0
        );
        assert!(!style.flex_start_margin_is_auto(FlexDirection::Row, Direction::Ltr));
        assert!(style.flex_end_margin_is_auto(FlexDirection::Row, Direction::Ltr));
    }

    #[test]
    fn padding_and_border_are_clamped_to_zero() {
        let mut style = Style::default();
        style.set_padding(Edge::All, StyleLength::points(-4.0));
        style.set_border(Edge::All, StyleLength::points(-2.0));
        assert_eq!(
            style.compute_padding_and_border_for_dimension(Direction::Ltr, Dimension::Width, 100.0),
            0.0
        );
        style.set_padding(Edge::All, StyleLength::points(3.0));
        style.set_border(Edge::All, StyleLength::points(2.0));
        assert_eq!(
            style.compute_padding_and_border_for_dimension(Direction::Ltr, Dimension::Width, 100.0),
            10.0
        );
    }

    #[test]
    fn percentage_padding_uses_the_owner_width() {
        let mut style = Style::default();
        style.set_padding(Edge::Left, StyleLength::percent(10.0));
        style.set_padding(Edge::Right, StyleLength::percent(10.0));
        assert_eq!(
            style.compute_padding_and_border_for_dimension(Direction::Ltr, Dimension::Width, 200.0),
            40.0
        );
        // The vertical axis reads Top/Bottom, which are undefined here; the percentage still
        // resolves against the owner width in the C++ when they are set.
        style.set_padding(Edge::Top, StyleLength::percent(10.0));
        assert_eq!(
            style.compute_padding_and_border_for_dimension(
                Direction::Ltr,
                Dimension::Height,
                200.0
            ),
            20.0
        );
    }

    #[test]
    fn gaps_fall_back_to_all() {
        let mut style = Style::default();
        style.set_gap(Gutter::All, StyleLength::points(5.0));
        assert_eq!(style.compute_gap_for_axis(FlexDirection::Row, 100.0), 5.0);
        style.set_gap(Gutter::Column, StyleLength::points(8.0));
        assert_eq!(style.compute_gap_for_axis(FlexDirection::Row, 100.0), 8.0);
        assert_eq!(
            style.compute_gap_for_axis(FlexDirection::Column, 100.0),
            5.0
        );
        style.set_gap(Gutter::All, StyleLength::points(-3.0));
        assert_eq!(style.compute_gap_for_axis(FlexDirection::Row, 100.0), 8.0);
        style.set_gap(Gutter::Column, StyleLength::points(-3.0));
        assert_eq!(style.compute_gap_for_axis(FlexDirection::Row, 100.0), 0.0);
    }

    #[test]
    fn content_box_min_adds_padding_and_border() {
        let mut style = Style::default();
        style.set_min_dimension(Dimension::Width, StyleSizeLength::points(50.0));
        style.set_padding(Edge::All, StyleLength::points(4.0));
        assert_eq!(
            style
                .resolved_min_dimension(Direction::Ltr, Dimension::Width, 100.0, 100.0)
                .unwrap(),
            50.0
        );
        style.set_box_sizing(BoxSizing::ContentBox);
        assert_eq!(
            style
                .resolved_min_dimension(Direction::Ltr, Dimension::Width, 100.0, 100.0)
                .unwrap(),
            58.0
        );
        assert_eq!(
            style.resolved_max_dimension(Direction::Ltr, Dimension::Width, 100.0, 100.0),
            crate::numeric::FloatOptional::undefined()
        );
    }

    #[test]
    fn grid_constructors_match_the_helpers() {
        assert_eq!(
            GridTrackSize::length(10.0).min_sizing_function,
            StyleSizeLength::points(10.0)
        );
        assert_eq!(
            GridTrackSize::fr(2.0).min_sizing_function,
            StyleSizeLength::auto()
        );
        assert_eq!(
            GridTrackSize::fr(2.0).max_sizing_function,
            StyleSizeLength::stretch(2.0)
        );
        assert!(
            GridTrackSize::percent(20.0)
                .max_sizing_function
                .is_percent()
        );
        assert!(GridLine::auto().is_auto());
        assert!(GridLine::from_integer(-2).is_integer());
        assert!(GridLine::span(3).is_span());
    }

    #[test]
    fn js_number_to_int32_follows_ecmascript() {
        assert_eq!(js_to_int32(f64::INFINITY), 0);
        assert_eq!(js_to_int32(f64::NEG_INFINITY), 0);
        assert_eq!(js_to_int32(f64::NAN), 0);
        assert_eq!(js_to_int32(0.0), 0);
        assert_eq!(js_to_int32(2_147_483_648.0), -2_147_483_648);
        assert_eq!(js_to_int32(4_294_967_297.0), 1);
        assert_eq!(js_to_int32(-2_147_483_649.0), 2_147_483_647);
        assert_eq!(js_to_int32(3.9), 3);
        assert_eq!(js_to_int32(-3.9), -3);
    }
}
