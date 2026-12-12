//! Yoga's enums and the direction/edge helpers of `yoga/algorithm/FlexDirection.h`, ported from
//! the OpenPencil fork (grid branch `d96884e`). Values follow `yoga/YGEnums.h`; only the variants
//! the editor reaches are declared, so a missing variant is a compile error rather than a guess.

/// `Direction`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Inherit,
    Ltr,
    Rtl,
}

impl Direction {
    pub fn resolve(self, owner: Direction) -> Direction {
        if self == Direction::Inherit {
            owner
        } else {
            self
        }
    }
}

/// `FlexDirection`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlexDirection {
    #[default]
    Column,
    ColumnReverse,
    Row,
    RowReverse,
}

/// `Justify`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
    Start,
    End,
    Auto,
}

/// `Align`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Auto,
    FlexStart,
    Center,
    FlexEnd,
    Stretch,
    Baseline,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Start,
    End,
}

/// `PositionType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PositionType {
    Static,
    #[default]
    Relative,
    Absolute,
}

/// `Wrap`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

/// `Overflow`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
}

/// `Display`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    #[default]
    Flex,
    None,
    Contents,
    Grid,
}

/// `BoxSizing`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxSizing {
    #[default]
    BorderBox,
    ContentBox,
}

/// `Dimension`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Width,
    Height,
}

impl Dimension {
    pub fn index(self) -> usize {
        match self {
            Dimension::Width => 0,
            Dimension::Height => 1,
        }
    }
}

/// `Edge`, in the array order `yoga/YGEnums.h` gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    Left,
    Top,
    Right,
    Bottom,
    Start,
    End,
    Horizontal,
    Vertical,
    All,
}

impl Edge {
    pub fn index(self) -> usize {
        match self {
            Edge::Left => 0,
            Edge::Top => 1,
            Edge::Right => 2,
            Edge::Bottom => 3,
            Edge::Start => 4,
            Edge::End => 5,
            Edge::Horizontal => 6,
            Edge::Vertical => 7,
            Edge::All => 8,
        }
    }
}

/// `PhysicalEdge`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhysicalEdge {
    #[default]
    Left,
    Top,
    Right,
    Bottom,
}

impl PhysicalEdge {
    pub fn index(self) -> usize {
        match self {
            PhysicalEdge::Left => 0,
            PhysicalEdge::Top => 1,
            PhysicalEdge::Right => 2,
            PhysicalEdge::Bottom => 3,
        }
    }
}

/// `Gutter`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gutter {
    #[default]
    Column,
    Row,
    All,
}

impl Gutter {
    pub fn index(self) -> usize {
        match self {
            Gutter::Column => 0,
            Gutter::Row => 1,
            Gutter::All => 2,
        }
    }
}

/// `MeasureMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeasureMode {
    #[default]
    Undefined,
    Exactly,
    AtMost,
}

/// `SizingMode` (`yoga/algorithm/SizingMode.h`): StretchFit is a definite available space,
/// MaxContent is a measurement under infinity, FitContent is one under a capped available space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SizingMode {
    StretchFit,
    #[default]
    MaxContent,
    FitContent,
}

/// `GridLineType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridLineType {
    #[default]
    Auto,
    Integer,
    Span,
}

/// `yoga::isRow`.
#[inline]
pub fn is_row(direction: FlexDirection) -> bool {
    matches!(direction, FlexDirection::Row | FlexDirection::RowReverse)
}

/// `yoga::isColumn`.
#[inline]
pub fn is_column(direction: FlexDirection) -> bool {
    matches!(
        direction,
        FlexDirection::Column | FlexDirection::ColumnReverse
    )
}

/// `yoga::resolveDirection`.
#[inline]
pub fn resolve_direction(direction: FlexDirection, layout: Direction) -> FlexDirection {
    if layout == Direction::Rtl {
        match direction {
            FlexDirection::Row => FlexDirection::RowReverse,
            FlexDirection::RowReverse => FlexDirection::Row,
            other => other,
        }
    } else {
        direction
    }
}

/// `yoga::resolveCrossDirection`.
#[inline]
pub fn resolve_cross_direction(direction: FlexDirection, layout: Direction) -> FlexDirection {
    if is_column(direction) {
        resolve_direction(FlexDirection::Row, layout)
    } else {
        FlexDirection::Column
    }
}

/// `yoga::flexStartEdge`.
#[inline]
pub fn flex_start_edge(direction: FlexDirection) -> PhysicalEdge {
    match direction {
        FlexDirection::Column => PhysicalEdge::Top,
        FlexDirection::ColumnReverse => PhysicalEdge::Bottom,
        FlexDirection::Row => PhysicalEdge::Left,
        FlexDirection::RowReverse => PhysicalEdge::Right,
    }
}

/// `yoga::flexEndEdge`.
#[inline]
pub fn flex_end_edge(direction: FlexDirection) -> PhysicalEdge {
    match direction {
        FlexDirection::Column => PhysicalEdge::Bottom,
        FlexDirection::ColumnReverse => PhysicalEdge::Top,
        FlexDirection::Row => PhysicalEdge::Right,
        FlexDirection::RowReverse => PhysicalEdge::Left,
    }
}

/// `yoga::inlineStartEdge`.
#[inline]
pub fn inline_start_edge(direction: FlexDirection, layout: Direction) -> PhysicalEdge {
    if is_row(direction) {
        if layout == Direction::Rtl {
            PhysicalEdge::Right
        } else {
            PhysicalEdge::Left
        }
    } else {
        PhysicalEdge::Top
    }
}

/// `yoga::inlineEndEdge`.
#[inline]
pub fn inline_end_edge(direction: FlexDirection, layout: Direction) -> PhysicalEdge {
    if is_row(direction) {
        if layout == Direction::Rtl {
            PhysicalEdge::Left
        } else {
            PhysicalEdge::Right
        }
    } else {
        PhysicalEdge::Bottom
    }
}

/// `yoga::dimension`.
#[inline]
pub fn dimension_for(direction: FlexDirection) -> Dimension {
    if is_row(direction) {
        Dimension::Width
    } else {
        Dimension::Height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_resolution_follows_the_owner() {
        assert_eq!(Direction::Inherit.resolve(Direction::Rtl), Direction::Rtl);
        assert_eq!(Direction::Ltr.resolve(Direction::Rtl), Direction::Ltr);
    }

    #[test]
    fn row_reverses_only_in_rtl() {
        assert_eq!(
            resolve_direction(FlexDirection::Row, Direction::Rtl),
            FlexDirection::RowReverse
        );
        assert_eq!(
            resolve_direction(FlexDirection::RowReverse, Direction::Rtl),
            FlexDirection::Row
        );
        assert_eq!(
            resolve_direction(FlexDirection::Column, Direction::Rtl),
            FlexDirection::Column
        );
        assert_eq!(
            resolve_cross_direction(FlexDirection::Column, Direction::Rtl),
            FlexDirection::RowReverse
        );
        assert_eq!(
            resolve_cross_direction(FlexDirection::Row, Direction::Ltr),
            FlexDirection::Column
        );
    }

    #[test]
    fn flex_edges_map_to_physical_edges() {
        assert_eq!(flex_start_edge(FlexDirection::Column), PhysicalEdge::Top);
        assert_eq!(
            flex_start_edge(FlexDirection::ColumnReverse),
            PhysicalEdge::Bottom
        );
        assert_eq!(flex_start_edge(FlexDirection::Row), PhysicalEdge::Left);
        assert_eq!(
            flex_start_edge(FlexDirection::RowReverse),
            PhysicalEdge::Right
        );
        assert_eq!(flex_end_edge(FlexDirection::Row), PhysicalEdge::Right);
        assert_eq!(flex_end_edge(FlexDirection::RowReverse), PhysicalEdge::Left);
        assert_eq!(
            inline_start_edge(FlexDirection::Row, Direction::Rtl),
            PhysicalEdge::Right
        );
        assert_eq!(
            inline_end_edge(FlexDirection::Row, Direction::Rtl),
            PhysicalEdge::Left
        );
        assert_eq!(
            inline_start_edge(FlexDirection::Column, Direction::Rtl),
            PhysicalEdge::Top
        );
        assert_eq!(
            inline_end_edge(FlexDirection::Column, Direction::Ltr),
            PhysicalEdge::Bottom
        );
    }

    #[test]
    fn dimension_follows_flex_axis() {
        assert_eq!(dimension_for(FlexDirection::Row), Dimension::Width);
        assert_eq!(
            dimension_for(FlexDirection::ColumnReverse),
            Dimension::Height
        );
    }

    #[test]
    fn edge_indices_match_the_c_arrays() {
        let edges = [
            Edge::Left,
            Edge::Top,
            Edge::Right,
            Edge::Bottom,
            Edge::Start,
            Edge::End,
            Edge::Horizontal,
            Edge::Vertical,
            Edge::All,
        ];
        for (index, edge) in edges.iter().enumerate() {
            assert_eq!(edge.index(), index);
        }
    }
}
