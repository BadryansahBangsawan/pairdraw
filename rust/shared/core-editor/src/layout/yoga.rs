//! A Yoga-shaped node tree laid out on the ported fork (`rust/shared/yoga`).
//!
//! The TS builds a Yoga tree with setters (`yoga-helpers.ts`, `flow-edges.ts`, `axis-sizing.ts`,
//! `grid.ts`); [`YNode`] keeps those setters' values with Yoga's own defaults (`Config.h`,
//! `Style.h` of the fork at `d96884e7`), so the builders port line by line. [`calculate`] builds
//! a `yoga::Tree` from the same fields and runs the ported fork's `calculate_layout`, so the
//! numbers are the engine's, not an approximation. Yoga stores floats, so values go in and come
//! out as `f32`.

use scene_graph::types::SceneNode;
use yoga::{
    Align, Config, Dimension, Direction, Display, Edge, FlexDirection, FloatOptional, GridLine,
    GridTrackSize, Gutter, Justify, MeasureMode, NodeId, PhysicalEdge, PositionType, Size, Style,
    StyleLength, StyleSizeLength, Tree, Wrap,
};

/// A Yoga size value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Dim {
    /// Never set (Yoga's undefined, laid out as auto).
    #[default]
    Undefined,
    Auto,
    Points(f32),
    /// The fork's `setWidthStretch()`/`setHeightStretch()`.
    Stretch,
}

/// Yoga's `Align` values Pairdraw uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YAlign {
    FlexStart,
    Center,
    FlexEnd,
    Stretch,
    Baseline,
    SpaceBetween,
}

/// Yoga's `Justify` values Pairdraw uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YJustify {
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
    SpaceAround,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YDisplay {
    Flex,
    Grid,
    None,
}

/// A grid track as `mapGridTrack` gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum YTrack {
    Fr(f32),
    Points(f32),
    Auto,
}

/// A grid line placement: an explicit start line with an end span, or a start span.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum YPlace {
    #[default]
    Auto,
    StartEndSpan(i32, i32),
    StartSpan(i32),
}

/// Physical edges in Yoga's `Edge` order used here: right, bottom, left.
pub const RIGHT: usize = 1;
pub const BOTTOM: usize = 2;
pub const LEFT: usize = 3;

/// The measure callback a growing text leaf needs once a text measurer is installed
/// (`configureTextLeaf`, `layout.ts:708`): the text, and what the box fixes about its layout.
#[derive(Clone, Debug)]
pub enum YMeasure {
    /// `textAutoResize: WIDTH_AND_HEIGHT`: measured at the constraint width when it wraps.
    AutoWidth {
        node: SceneNode,
        wraps: bool,
        fonts: Option<crate::e10::Fonts>,
    },
    /// `textAutoResize: HEIGHT`: its height measured at the constraint width.
    Height {
        node: SceneNode,
        fixed_width: f64,
        fills_width: bool,
        fonts: Option<crate::e10::Fonts>,
    },
}

impl YMeasure {
    /// The `YGMeasureFunc` result: `layout.ts:717-724` (`WIDTH_AND_HEIGHT`) and `:740-744`
    /// (`HEIGHT`), which ignore the available height and its mode.
    fn size(&self, available_width: f32, width_mode: MeasureMode) -> Size {
        let available = f64::from(available_width);
        let constrained = width_mode != MeasureMode::Undefined;
        match self {
            YMeasure::AutoWidth { node, wraps, fonts } => {
                let max_width = (*wraps && constrained).then_some(available);
                let measured = crate::e6::measure_auto_width_text(
                    node,
                    max_width.or_else(|| crate::e6::auto_width_wrap_width(node)),
                    fonts.as_ref(),
                );
                Size {
                    width: measured.0 as f32,
                    height: measured.1 as f32,
                }
            }
            YMeasure::Height {
                node,
                fixed_width,
                fills_width,
                fonts,
            } => {
                let constraint = if *fills_width {
                    available
                } else if constrained {
                    let fallback = if *fixed_width != 0.0 {
                        *fixed_width
                    } else {
                        available
                    };
                    available.min(fallback)
                } else {
                    *fixed_width
                };
                let fixed = node.width.value().copied().unwrap_or(0.0);
                let glyphs = node
                    .derived_text_glyphs
                    .value()
                    .and_then(|glyphs| glyphs.as_ref())
                    .is_some_and(|glyphs| !glyphs.is_empty());
                if constraint == fixed && glyphs {
                    return Size {
                        width: constraint as f32,
                        height: node.height.value().copied().unwrap_or(0.0) as f32,
                    };
                }
                let measured =
                    crate::e6::measure_text_for_layout(node, Some(constraint), fonts.as_ref());
                Size {
                    width: constraint as f32,
                    height: measured.1 as f32,
                }
            }
        }
    }
}

/// One Yoga node: the style its setters wrote, its children, and after [`calculate`] its box.
#[derive(Clone, Debug)]
pub struct YNode {
    pub display: YDisplay,
    /// `None` inherits the parent's direction (Yoga's `Inherit`); `Some(true)` is RTL.
    pub rtl: Option<bool>,
    pub row: bool,
    pub wrap: bool,
    pub justify: YJustify,
    pub align_items: YAlign,
    pub align_content: YAlign,
    pub align_self: Option<YAlign>,
    pub absolute: bool,
    pub left: Option<f32>,
    pub top: Option<f32>,
    pub width: Dim,
    pub height: Dim,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
    pub grow: f32,
    pub shrink: f32,
    pub basis: Option<f32>,
    pub gap_column: f32,
    pub gap_row: f32,
    pub padding: [f32; 4],
    pub border: [f32; 4],
    pub margin: [f32; 4],
    pub aspect_ratio: Option<f32>,
    pub columns: Option<Vec<YTrack>>,
    pub rows: Option<Vec<YTrack>>,
    pub column_place: YPlace,
    pub row_place: YPlace,
    pub children: Vec<YNode>,
    /// For a grid cell wrapper (`grid.ts` `wrapGridChild`): its child 0 is the layer's own box.
    pub cell_wrapper: bool,
    pub computed_left: f64,
    pub computed_top: f64,
    pub computed_width: f64,
    pub computed_height: f64,
    /// The text measure callback, for a growing text leaf laid out with a measurer installed.
    pub measure: Option<YMeasure>,
}

impl Default for YNode {
    fn default() -> Self {
        YNode {
            display: YDisplay::Flex,
            rtl: None,
            row: false,
            wrap: false,
            justify: YJustify::FlexStart,
            align_items: YAlign::Stretch,
            align_content: YAlign::FlexStart,
            align_self: None,
            absolute: false,
            left: None,
            top: None,
            width: Dim::Undefined,
            height: Dim::Undefined,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            grow: 0.0,
            shrink: 0.0,
            basis: None,
            gap_column: 0.0,
            gap_row: 0.0,
            padding: [0.0; 4],
            border: [0.0; 4],
            margin: [0.0; 4],
            aspect_ratio: None,
            columns: None,
            rows: None,
            column_place: YPlace::Auto,
            row_place: YPlace::Auto,
            children: Vec::new(),
            cell_wrapper: false,
            computed_left: 0.0,
            computed_top: 0.0,
            computed_width: 0.0,
            computed_height: 0.0,
            measure: None,
        }
    }
}

/// A JS number as Yoga's `float`.
pub fn f(value: f64) -> f32 {
    value as f32
}

/// A grid line or span as the fork's binding receives it: ECMAScript `ToInt32` (`Infinity` and
/// `-Infinity` become 0, `2^31` becomes `-2^31`), then the int32 the setter stores.
pub fn placement_line(value: f64) -> i32 {
    yoga::js_to_int32(value)
}

fn dimension(value: Dim) -> StyleSizeLength {
    match value {
        Dim::Undefined | Dim::Auto => StyleSizeLength::auto(),
        Dim::Points(v) => StyleSizeLength::points(v),
        Dim::Stretch => StyleSizeLength::of_stretch(),
    }
}

/// The Yoga style for one `YNode`: the setters `yoga-helpers.ts`/`grid.ts` call, field for field.
fn style(node: &YNode) -> Style {
    let mut style = Style::default();
    style.set_display(match node.display {
        YDisplay::Flex => Display::Flex,
        YDisplay::Grid => Display::Grid,
        YDisplay::None => Display::None,
    });
    style.set_direction(match node.rtl {
        None => Direction::Inherit,
        Some(true) => Direction::Rtl,
        Some(false) => Direction::Ltr,
    });
    style.set_flex_direction(if node.row {
        FlexDirection::Row
    } else {
        FlexDirection::Column
    });
    style.set_flex_wrap(if node.wrap { Wrap::Wrap } else { Wrap::NoWrap });
    style.set_justify_content(match node.justify {
        YJustify::FlexStart => Justify::FlexStart,
        YJustify::Center => Justify::Center,
        YJustify::FlexEnd => Justify::FlexEnd,
        YJustify::SpaceBetween => Justify::SpaceBetween,
        YJustify::SpaceAround => Justify::SpaceAround,
    });
    style.set_align_items(y_align(node.align_items));
    style.set_align_content(y_align(node.align_content));
    if let Some(align_self) = node.align_self {
        style.set_align_self(y_align(align_self));
    }
    style.set_position_type(if node.absolute {
        PositionType::Absolute
    } else {
        PositionType::Relative
    });
    if let Some(left) = node.left {
        style.set_position(Edge::Left, StyleLength::points(left));
    }
    if let Some(top) = node.top {
        style.set_position(Edge::Top, StyleLength::points(top));
    }
    style.set_dimension(Dimension::Width, dimension(node.width));
    style.set_dimension(Dimension::Height, dimension(node.height));
    if let Some(min_width) = node.min_width {
        style.set_min_dimension(Dimension::Width, StyleSizeLength::points(min_width));
    }
    if let Some(min_height) = node.min_height {
        style.set_min_dimension(Dimension::Height, StyleSizeLength::points(min_height));
    }
    if let Some(max_width) = node.max_width {
        style.set_max_dimension(Dimension::Width, StyleSizeLength::points(max_width));
    }
    if let Some(max_height) = node.max_height {
        style.set_max_dimension(Dimension::Height, StyleSizeLength::points(max_height));
    }
    style.set_flex_grow(FloatOptional::new(node.grow));
    style.set_flex_shrink(FloatOptional::new(node.shrink));
    if let Some(basis) = node.basis {
        style.set_flex_basis(StyleSizeLength::points(basis));
    }
    style.set_gap(Gutter::Column, StyleLength::points(node.gap_column));
    style.set_gap(Gutter::Row, StyleLength::points(node.gap_row));
    for (index, edge) in [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left]
        .into_iter()
        .enumerate()
    {
        style.set_padding(edge, StyleLength::points(node.padding[index]));
        style.set_border(edge, StyleLength::points(node.border[index]));
        style.set_margin(edge, StyleLength::points(node.margin[index]));
    }
    if let Some(ratio) = node.aspect_ratio {
        style.set_aspect_ratio(FloatOptional::new(ratio));
    }
    if let Some(columns) = &node.columns {
        style.set_grid_template_columns(columns.iter().map(track_size).collect());
    }
    if let Some(rows) = &node.rows {
        style.set_grid_template_rows(rows.iter().map(track_size).collect());
    }
    let (column_start, column_end) = grid_line(node.column_place);
    if let Some(start) = column_start {
        style.set_grid_column_start(start);
    }
    if let Some(end) = column_end {
        style.set_grid_column_end(end);
    }
    let (row_start, row_end) = grid_line(node.row_place);
    if let Some(start) = row_start {
        style.set_grid_row_start(start);
    }
    if let Some(end) = row_end {
        style.set_grid_row_end(end);
    }
    style
}

fn y_align(align: YAlign) -> Align {
    match align {
        YAlign::FlexStart => Align::FlexStart,
        YAlign::Center => Align::Center,
        YAlign::FlexEnd => Align::FlexEnd,
        YAlign::Stretch => Align::Stretch,
        YAlign::Baseline => Align::Baseline,
        YAlign::SpaceBetween => Align::SpaceBetween,
    }
}

fn track_size(track: &YTrack) -> GridTrackSize {
    match *track {
        YTrack::Fr(v) => GridTrackSize::fr(v),
        YTrack::Points(v) => GridTrackSize::length(v),
        YTrack::Auto => GridTrackSize::auto(),
    }
}

/// `applyGridChild`'s line setters: `Auto` sets nothing, `StartEndSpan` sets both lines,
/// `StartSpan` sets one span.
fn grid_line(place: YPlace) -> (Option<GridLine>, Option<GridLine>) {
    match place {
        YPlace::Auto => (None, None),
        YPlace::StartEndSpan(start, end) => (
            Some(GridLine::from_integer(start)),
            Some(GridLine::span(end)),
        ),
        YPlace::StartSpan(span) => (Some(GridLine::span(span)), None),
    }
}

fn set_children(tree: &mut Tree<'_>, id: NodeId, node: &YNode) {
    for child in &node.children {
        let child_id = build(tree, child);
        tree.append_child(id, child_id);
    }
}

fn build(tree: &mut Tree<'_>, node: &YNode) -> NodeId {
    let id = tree.new_node_with_style(style(node));
    if let Some(measure) = &node.measure {
        let measure = measure.clone();
        tree.set_measure_func(
            id,
            Some(Box::new(move |width, width_mode, _height, _height_mode| {
                measure.size(width, width_mode)
            })),
        );
    }
    set_children(tree, id, node);
    id
}

fn read(tree: &Tree<'_>, id: NodeId, node: &mut YNode) {
    if let Some(layout) = tree.layout(id) {
        node.computed_left = f64::from(layout.position(PhysicalEdge::Left));
        node.computed_top = f64::from(layout.position(PhysicalEdge::Top));
        node.computed_width = f64::from(layout.measured_dimension(Dimension::Width));
        node.computed_height = f64::from(layout.measured_dimension(Dimension::Height));
    }
    if let Some(children) = tree.children(id) {
        for (child_id, child) in children.iter().zip(node.children.iter_mut()) {
            read(tree, *child_id, child);
        }
    }
}

/// Yoga's `StyleSizeLength::points` turns NaN and infinity into undefined, and it does not count
/// a negative point size as defined (`styleDefinesDimension`), so a node given any of them lays
/// out as auto, as an unset size does.
fn undefine_negative_sizes(node: &mut YNode) {
    for size in [&mut node.width, &mut node.height] {
        if matches!(size, Dim::Points(v) if *v < 0.0 || !v.is_finite()) {
            *size = Dim::Undefined;
        }
    }
    // The same constructor turns a non-finite edge, gap, limit, basis or offset into undefined.
    for v in node
        .padding
        .iter_mut()
        .chain(node.border.iter_mut())
        .chain(node.margin.iter_mut())
        .chain([&mut node.gap_column, &mut node.gap_row])
    {
        if !v.is_finite() {
            *v = 0.0;
        }
    }
    for v in [
        &mut node.min_width,
        &mut node.min_height,
        &mut node.max_width,
        &mut node.max_height,
        &mut node.basis,
        &mut node.left,
        &mut node.top,
    ] {
        if v.is_some_and(|x| !x.is_finite()) {
            *v = None;
        }
    }
    node.children.iter_mut().for_each(undefine_negative_sizes);
}

/// `root.calculateLayout(undefined, undefined, direction)`: lays the tree out and stores every
/// node's computed box.
pub fn calculate(root: &mut YNode, rtl: bool) -> Result<(), String> {
    undefine_negative_sizes(root);
    // `setPointScaleFactor(0)`: the editor takes Yoga's floats, never a pixel grid.
    let mut config = Config::default();
    config.set_point_scale_factor(0.0);
    let mut tree = Tree::new(config);
    let id = tree.new_node_with_style(style(root));
    set_children(&mut tree, id, root);
    yoga::algorithm::calculate::calculate_layout(
        &mut tree,
        id,
        f32::NAN,
        f32::NAN,
        if rtl { Direction::Rtl } else { Direction::Ltr },
    );
    read(&tree, id, root);
    Ok(())
}
