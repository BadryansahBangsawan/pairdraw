//! A Yoga-shaped node tree laid out on taffy 0.16.1 (ADR-012).
//!
//! The TS builds a Yoga tree with setters (`yoga-helpers.ts`, `flow-edges.ts`, `axis-sizing.ts`,
//! `grid.ts`); [`YNode`] keeps those setters' values with Yoga's own defaults (`Config.h`,
//! `Style.h` of the fork at `d96884e7`), so the builders port line by line. [`calculate`] turns the
//! tree into taffy styles that state every Yoga default explicitly: flex-shrink 0, relative
//! position, no automatic minimum size for flex items, direction resolved and set on every node,
//! start-aligned grid tracks, visible overflow, and no pixel rounding (`setPointScaleFactor(0)`).
//! Yoga stores floats, so values go in and come out as `f32`.

use taffy::prelude::*;
use taffy::{GridTemplateComponent, Overflow, Point};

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
    StartEndSpan(i16, u16),
    StartSpan(u16),
}

/// Physical edges in Yoga's `Edge` order used here: top, right, bottom, left.
pub const TOP: usize = 0;
pub const RIGHT: usize = 1;
pub const BOTTOM: usize = 2;
pub const LEFT: usize = 3;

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
        }
    }
}

/// A JS number as Yoga's `float`.
pub fn f(value: f64) -> f32 {
    value as f32
}

fn dimension(value: Dim, in_grid: bool) -> Dimension {
    match value {
        Dim::Undefined | Dim::Auto => Dimension::auto(),
        Dim::Points(v) => Dimension::length(v),
        // A grid item fills its cell through the grid's own stretch; elsewhere the keyword.
        Dim::Stretch if in_grid => Dimension::auto(),
        Dim::Stretch => Dimension::stretch(),
    }
}

/// A fixed size held within its min and max, as Yoga's `boundAxisWithinMinAndMax` holds it
/// (max first, then min) wherever it reads the size, intrinsic sizing included.
fn bound(value: Dim, min: Option<f32>, max: Option<f32>) -> Dim {
    let Dim::Points(mut v) = value else {
        return value;
    };
    if let Some(max) = max
        && v > max
    {
        v = max;
    }
    if let Some(min) = min
        && v < min
    {
        v = min;
    }
    Dim::Points(v)
}

/// The smallest border box of an axis. Yoga has no automatic minimum, so it is the node's own
/// minimum or 0; a grid that sizes an axis to its content sizes its tracks to at least the axis's
/// padding and border, so it never ends smaller than twice them, as Yoga's grid lays it out.
fn grid_floor(node: &YNode, grid: bool, size: Dim, min: Option<f32>, sides: [usize; 2]) -> f32 {
    let min = min.unwrap_or(0.0);
    if !grid || matches!(size, Dim::Points(_)) {
        return min;
    }
    let edges: f32 = sides
        .iter()
        .map(|&side| node.padding[side] + node.border[side])
        .sum();
    min.max(2.0 * edges)
}

fn limit(value: Option<f32>) -> LengthPercentageAuto {
    value.map_or(LengthPercentageAuto::auto(), LengthPercentageAuto::length)
}

fn align(value: YAlign, grid: bool) -> AlignItems {
    match value {
        YAlign::FlexStart if grid => AlignItems::START,
        YAlign::FlexStart | YAlign::SpaceBetween => AlignItems::FLEX_START,
        YAlign::Center => AlignItems::CENTER,
        YAlign::FlexEnd if grid => AlignItems::END,
        YAlign::FlexEnd => AlignItems::FLEX_END,
        YAlign::Stretch => AlignItems::STRETCH,
        YAlign::Baseline => AlignItems::BASELINE,
    }
}

fn align_content(value: YAlign, grid: bool) -> AlignContent {
    match value {
        YAlign::FlexStart | YAlign::Baseline if grid => AlignContent::START,
        YAlign::FlexStart | YAlign::Baseline => AlignContent::FLEX_START,
        YAlign::Center => AlignContent::CENTER,
        YAlign::FlexEnd if grid => AlignContent::END,
        YAlign::FlexEnd => AlignContent::FLEX_END,
        YAlign::Stretch => AlignContent::STRETCH,
        YAlign::SpaceBetween => AlignContent::SPACE_BETWEEN,
    }
}

fn justify(value: YJustify, grid: bool) -> JustifyContent {
    match value {
        YJustify::FlexStart if grid => JustifyContent::START,
        YJustify::FlexStart => JustifyContent::FLEX_START,
        YJustify::Center => JustifyContent::CENTER,
        YJustify::FlexEnd if grid => JustifyContent::END,
        YJustify::FlexEnd => JustifyContent::FLEX_END,
        YJustify::SpaceBetween => JustifyContent::SPACE_BETWEEN,
        YJustify::SpaceAround => JustifyContent::SPACE_AROUND,
    }
}

fn tracks(list: &[YTrack]) -> Vec<GridTemplateComponent<String>> {
    list.iter()
        .map(|track| match *track {
            YTrack::Fr(v) => GridTemplateComponent::Single(fr(v)),
            YTrack::Points(v) => GridTemplateComponent::Single(length(v)),
            YTrack::Auto => GridTemplateComponent::Single(auto()),
        })
        .collect()
}

fn place(value: YPlace) -> Line<GridPlacement> {
    match value {
        YPlace::Auto => Line {
            start: GridPlacement::Auto,
            end: GridPlacement::Auto,
        },
        YPlace::StartEndSpan(start, end) => Line {
            start: line(start),
            end: span(end),
        },
        YPlace::StartSpan(n) => Line {
            start: span(n),
            end: GridPlacement::Auto,
        },
    }
}

fn rect<T>(sides: [f32; 4], make: fn(f32) -> T) -> Rect<T> {
    Rect {
        left: make(sides[LEFT]),
        right: make(sides[RIGHT]),
        top: make(sides[TOP]),
        bottom: make(sides[BOTTOM]),
    }
}

fn style(node: &YNode, rtl: bool, parent_grid: bool) -> Style {
    // Yoga sizes a node with no children as a leaf, tracks or not: its padding and border.
    let grid = node.display == YDisplay::Grid && !node.children.is_empty();
    Style {
        display: match node.display {
            YDisplay::None => Display::None,
            _ if grid => Display::Grid,
            _ => Display::Flex,
        },
        direction: if rtl {
            taffy::Direction::Rtl
        } else {
            taffy::Direction::Ltr
        },
        overflow: Point {
            x: Overflow::Visible,
            y: Overflow::Visible,
        },
        position: if node.absolute {
            Position::Absolute
        } else {
            Position::Relative
        },
        inset: Rect {
            left: limit(node.left),
            top: limit(node.top),
            right: LengthPercentageAuto::auto(),
            bottom: LengthPercentageAuto::auto(),
        },
        size: Size {
            width: dimension(
                bound(node.width, node.min_width, node.max_width),
                parent_grid,
            ),
            height: dimension(
                bound(node.height, node.min_height, node.max_height),
                parent_grid,
            ),
        },
        // Yoga has no automatic minimum size: a flex item may shrink below its content.
        min_size: Size {
            width: LengthPercentageAuto::length(grid_floor(
                node,
                grid,
                node.width,
                node.min_width,
                [LEFT, RIGHT],
            )),
            height: LengthPercentageAuto::length(grid_floor(
                node,
                grid,
                node.height,
                node.min_height,
                [TOP, BOTTOM],
            )),
        },
        max_size: Size {
            width: limit(node.max_width),
            height: limit(node.max_height),
        },
        aspect_ratio: node.aspect_ratio,
        margin: rect(node.margin, LengthPercentageAuto::length),
        padding: rect(node.padding, LengthPercentage::length),
        border: rect(node.border, LengthPercentage::length),
        align_items: align(node.align_items, grid),
        justify_items: AlignItems::STRETCH,
        align_self: node.align_self.map(|a| align(a, parent_grid)),
        align_content: align_content(node.align_content, grid),
        justify_content: justify(node.justify, grid),
        gap: Size {
            width: LengthPercentage::length(node.gap_column),
            height: LengthPercentage::length(node.gap_row),
        },
        flex_direction: if node.row {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        },
        flex_wrap: if node.wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        flex_basis: node.basis.map_or(Dimension::auto(), Dimension::length),
        flex_grow: node.grow,
        flex_shrink: node.shrink,
        grid_template_columns: node.columns.as_deref().map(tracks).unwrap_or_default(),
        grid_template_rows: node.rows.as_deref().map(tracks).unwrap_or_default(),
        grid_column: place(node.column_place),
        grid_row: place(node.row_place),
        ..Style::default()
    }
}

/// The parent a node is built in: whether it is a grid, and whether it is a row.
#[derive(Clone, Copy, PartialEq)]
struct Parent {
    grid: bool,
    row: bool,
}

/// `parent` is `None` for the root.
fn build(
    tree: &mut TaffyTree<()>,
    node: &YNode,
    inherited_rtl: bool,
    parent: Option<Parent>,
) -> Result<NodeId, String> {
    let rtl = node.rtl.unwrap_or(inherited_rtl);
    let grid = node.display == YDisplay::Grid;
    let here = Parent {
        grid,
        row: node.row,
    };
    let children = node
        .children
        .iter()
        .map(|child| build(tree, child, rtl, Some(here)))
        .collect::<Result<Vec<_>, _>>()?;
    let in_flow = parent.filter(|p| !p.grid);
    let mut style = style(node, rtl, parent.is_some_and(|p| p.grid));
    // Yoga holds a flex basis within the item's min and max on its parent's main axis before it
    // shares out the free space; CSS clamps only the result. The basis is held here.
    // A leaf with no size on that axis has its padding and border for a basis.
    if let Some(p) = in_flow {
        let (min, max, size, sides) = if p.row {
            (node.min_width, node.max_width, node.width, [LEFT, RIGHT])
        } else {
            (node.min_height, node.max_height, node.height, [TOP, BOTTOM])
        };
        let leaf_basis = (matches!(size, Dim::Undefined | Dim::Auto)
            && node.children.is_empty()
            && min.is_some())
        .then(|| {
            sides
                .iter()
                .map(|&side| node.padding[side] + node.border[side])
                .sum::<f32>()
        });
        if let Some(basis) = node.basis.or(leaf_basis)
            && let Dim::Points(held) = bound(Dim::Points(basis), min, max)
        {
            style.flex_basis = Dimension::length(held);
        }
    }
    // Yoga measures a wrapping flow that hugs its main axis against the space its parent flow
    // offers there, and a flow that wraps takes all of it: CSS gives that box when the space is
    // the flow's max size, so a parent flow's inner size there caps it (100%). A parent whose
    // size there is not definite leaves it uncapped, where Yoga caps it by an ancestor's space.
    let hugs = |size: Dim| matches!(size, Dim::Undefined | Dim::Auto);
    if in_flow.is_some() && node.wrap && !node.absolute && node.display == YDisplay::Flex {
        if node.row && hugs(node.width) && node.max_width.is_none() {
            style.max_size.width = LengthPercentageAuto::percent(1.0);
        }
        if !node.row && hugs(node.height) && node.max_height.is_none() {
            style.max_size.height = LengthPercentageAuto::percent(1.0);
        }
    }
    tree.new_with_children(style, &children)
        .map_err(|e| format!("Error: taffy: {e}"))
}

fn read(tree: &TaffyTree<()>, id: NodeId, node: &mut YNode) -> Result<(), String> {
    let layout = tree.layout(id).map_err(|e| format!("Error: taffy: {e}"))?;
    node.computed_left = f64::from(layout.location.x);
    node.computed_top = f64::from(layout.location.y);
    node.computed_width = f64::from(layout.size.width);
    node.computed_height = f64::from(layout.size.height);
    let ids = tree
        .children(id)
        .map_err(|e| format!("Error: taffy: {e}"))?;
    for (child_id, child) in ids.into_iter().zip(node.children.iter_mut()) {
        read(tree, child_id, child)?;
    }
    Ok(())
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
    let mut tree: TaffyTree<()> = TaffyTree::new();
    tree.disable_rounding();
    let id = build(&mut tree, root, rtl, None)?;
    tree.compute_layout(
        id,
        Size {
            width: AvailableSpace::MaxContent,
            height: AvailableSpace::MaxContent,
        },
    )
    .map_err(|e| format!("Error: taffy: {e}"))?;
    read(&tree, id, root)
}
