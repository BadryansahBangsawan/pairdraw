//! `yoga/node/Node.h`, `LayoutResults.h` and `CachedMeasurement.h` of the OpenPencil fork (grid
//! branch `d96884e`), plus the arena the C++ gets from its own children pointers.
//!
//! The algorithm in P2/P3 walks this tree exactly as `CalculateLayout.cpp` walks `Node*`; the
//! measure callback is a closure instead of `YGMeasureFunc` (no function pointer can carry the
//! caller's text state in safe Rust), invoked with the same arguments.

use crate::config::Config;
use crate::enums::{Dimension, Direction, FlexDirection, PhysicalEdge, PositionType, SizingMode};
use crate::numeric::{FloatOptional, max_or_defined};
use crate::style::{Style, StyleSizeLength};

/// A node identifier inside a [`Tree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(usize);

impl NodeId {
    pub fn index(self) -> usize {
        self.0
    }
}

/// `NodeType`: only the distinction that changes behaviour (text rounding and measure leaves).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NodeType {
    #[default]
    Default,
    Text,
}

/// `YGSize`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

/// A measure callback with the C++ `YGMeasureFunc` arguments: available width, width mode,
/// available height, height mode.
pub type MeasureFn<'a> =
    Box<dyn Fn(f32, crate::enums::MeasureMode, f32, crate::enums::MeasureMode) -> Size + 'a>;

/// A baseline callback (`YGBaselineFunc`).
pub type BaselineFn<'a> = Box<dyn Fn(f32, f32) -> f32 + 'a>;

/// `CachedMeasurement`.
#[derive(Clone, Copy, Debug)]
pub struct CachedMeasurement {
    pub available_width: f32,
    pub available_height: f32,
    pub width_sizing_mode: SizingMode,
    pub height_sizing_mode: SizingMode,
    pub computed_width: f32,
    pub computed_height: f32,
}

impl Default for CachedMeasurement {
    fn default() -> Self {
        CachedMeasurement {
            available_width: -1.0,
            available_height: -1.0,
            width_sizing_mode: SizingMode::MaxContent,
            height_sizing_mode: SizingMode::MaxContent,
            computed_width: -1.0,
            computed_height: -1.0,
        }
    }
}

impl PartialEq for CachedMeasurement {
    /// `CachedMeasurement::operator==`: modes must match, and a field is compared only when either
    /// side defines it.
    fn eq(&self, other: &Self) -> bool {
        let mut equal = self.width_sizing_mode == other.width_sizing_mode
            && self.height_sizing_mode == other.height_sizing_mode;
        // A field is compared only when either side defines it; two undefined values are equal.
        let compares = |a: f32, b: f32| {
            if a.is_nan() && b.is_nan() {
                true
            } else {
                a == b
            }
        };
        equal = equal && compares(self.available_width, other.available_width);
        equal = equal && compares(self.available_height, other.available_height);
        equal = equal && compares(self.computed_width, other.computed_width);
        equal = equal && compares(self.computed_height, other.computed_height);
        equal
    }
}

/// `LayoutResults`: the box a node carries after a layout pass, plus Yoga's measurement cache.
#[derive(Clone, Debug)]
pub struct LayoutResults {
    pub computed_flex_basis_generation: u32,
    pub computed_flex_basis: FloatOptional,
    pub generation_count: u32,
    pub config_version: u32,
    pub last_owner_direction: Direction,
    pub next_cached_measurements_index: usize,
    pub cached_measurements: [CachedMeasurement; LayoutResults::MAX_CACHED_MEASUREMENTS],
    pub cached_layout: CachedMeasurement,
    direction: Direction,
    had_overflow: bool,
    dimensions: [f32; 2],
    measured_dimensions: [f32; 2],
    raw_dimensions: [f32; 2],
    position: [f32; 4],
    margin: [f32; 4],
    border: [f32; 4],
    padding: [f32; 4],
}

impl Default for LayoutResults {
    /// The member defaults of `LayoutResults.h:117-126`.
    fn default() -> Self {
        LayoutResults {
            computed_flex_basis_generation: 0,
            computed_flex_basis: FloatOptional::undefined(),
            generation_count: 0,
            config_version: 0,
            last_owner_direction: Direction::Inherit,
            next_cached_measurements_index: 0,
            cached_measurements: [CachedMeasurement::default();
                LayoutResults::MAX_CACHED_MEASUREMENTS],
            cached_layout: CachedMeasurement::default(),
            direction: Direction::Inherit,
            had_overflow: false,
            dimensions: [crate::numeric::UNDEFINED; 2],
            measured_dimensions: [crate::numeric::UNDEFINED; 2],
            raw_dimensions: [crate::numeric::UNDEFINED; 2],
            position: [0.0; 4],
            margin: [0.0; 4],
            border: [0.0; 4],
            padding: [0.0; 4],
        }
    }
}

impl LayoutResults {
    /// `LayoutResults::MaxCachedMeasurements`.
    pub const MAX_CACHED_MEASUREMENTS: usize = 8;

    pub fn direction(&self) -> Direction {
        self.direction
    }

    pub fn set_direction(&mut self, direction: Direction) {
        self.direction = direction;
    }

    pub fn had_overflow(&self) -> bool {
        self.had_overflow
    }

    pub fn set_had_overflow(&mut self, had_overflow: bool) {
        self.had_overflow = had_overflow;
    }

    pub fn dimension(&self, axis: Dimension) -> f32 {
        self.dimensions[axis.index()]
    }

    pub fn set_dimension(&mut self, axis: Dimension, value: f32) {
        self.dimensions[axis.index()] = value;
    }

    pub fn measured_dimension(&self, axis: Dimension) -> f32 {
        self.measured_dimensions[axis.index()]
    }

    pub fn raw_dimension(&self, axis: Dimension) -> f32 {
        self.raw_dimensions[axis.index()]
    }

    pub fn set_measured_dimension(&mut self, axis: Dimension, value: f32) {
        self.measured_dimensions[axis.index()] = value;
    }

    pub fn set_raw_dimension(&mut self, axis: Dimension, value: f32) {
        self.raw_dimensions[axis.index()] = value;
    }

    pub fn position(&self, edge: PhysicalEdge) -> f32 {
        self.position[edge.index()]
    }

    pub fn set_position(&mut self, edge: PhysicalEdge, value: f32) {
        self.position[edge.index()] = value;
    }

    pub fn margin(&self, edge: PhysicalEdge) -> f32 {
        self.margin[edge.index()]
    }

    pub fn set_margin(&mut self, edge: PhysicalEdge, value: f32) {
        self.margin[edge.index()] = value;
    }

    pub fn border(&self, edge: PhysicalEdge) -> f32 {
        self.border[edge.index()]
    }

    pub fn set_border(&mut self, edge: PhysicalEdge, value: f32) {
        self.border[edge.index()] = value;
    }

    pub fn padding(&self, edge: PhysicalEdge) -> f32 {
        self.padding[edge.index()]
    }

    pub fn set_padding(&mut self, edge: PhysicalEdge, value: f32) {
        self.padding[edge.index()] = value;
    }
}

/// `Node`: a style, its layout results, its children and its callbacks.
pub struct Node<'a> {
    style: Style,
    layout: LayoutResults,
    line_index: usize,
    owner: Option<NodeId>,
    children: Vec<NodeId>,
    measure_func: Option<MeasureFn<'a>>,
    baseline_func: Option<BaselineFn<'a>>,
    node_type: NodeType,
    is_dirty: bool,
    has_new_layout: bool,
    is_reference_baseline: bool,
    always_forms_containing_block: bool,
    processed_dimensions: [StyleSizeLength; 2],
}

impl<'a> Default for Node<'a> {
    fn default() -> Self {
        Node {
            style: Style::default(),
            layout: LayoutResults::default(),
            line_index: 0,
            owner: None,
            children: Vec::new(),
            measure_func: None,
            baseline_func: None,
            node_type: NodeType::Default,
            is_dirty: true,
            has_new_layout: true,
            is_reference_baseline: false,
            always_forms_containing_block: false,
            processed_dimensions: [StyleSizeLength::undefined(); 2],
        }
    }
}

impl<'a> Node<'a> {
    pub fn style(&self) -> &Style {
        &self.style
    }

    pub fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }

    pub fn layout(&self) -> &LayoutResults {
        &self.layout
    }

    pub fn layout_mut(&mut self) -> &mut LayoutResults {
        &mut self.layout
    }

    pub fn line_index(&self) -> usize {
        self.line_index
    }

    pub fn set_line_index(&mut self, value: usize) {
        self.line_index = value;
    }

    pub fn owner(&self) -> Option<NodeId> {
        self.owner
    }

    pub fn children(&self) -> &[NodeId] {
        &self.children
    }

    pub fn measure_func(&self) -> Option<&MeasureFn<'a>> {
        self.measure_func.as_ref()
    }

    pub fn has_measure_func(&self) -> bool {
        self.measure_func.is_some()
    }

    pub fn has_baseline_func(&self) -> bool {
        self.baseline_func.is_some()
    }

    pub fn node_type(&self) -> NodeType {
        self.node_type
    }

    pub fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    pub fn set_dirty(&mut self, is_dirty: bool) {
        self.is_dirty = is_dirty;
    }

    pub fn has_new_layout(&self) -> bool {
        self.has_new_layout
    }

    pub fn set_has_new_layout(&mut self, value: bool) {
        self.has_new_layout = value;
    }

    pub fn is_reference_baseline(&self) -> bool {
        self.is_reference_baseline
    }

    pub fn set_is_reference_baseline(&mut self, value: bool) {
        self.is_reference_baseline = value;
    }

    pub fn always_forms_containing_block(&self) -> bool {
        self.always_forms_containing_block
    }

    pub fn set_always_forms_containing_block(&mut self, value: bool) {
        self.always_forms_containing_block = value;
    }

    pub fn processed_dimension(&self, axis: Dimension) -> StyleSizeLength {
        self.processed_dimensions[axis.index()]
    }

    pub fn set_processed_dimension(&mut self, axis: Dimension, value: StyleSizeLength) {
        self.processed_dimensions[axis.index()] = value;
    }

    /// `Node::measure`: a measure result with an undefined or negative dimension is replaced by
    /// `max(0, value)` (the C++ logs a warning and returns the same clamped size).
    pub fn measure(
        &self,
        available_width: f32,
        width_mode: crate::enums::MeasureMode,
        available_height: f32,
        height_mode: crate::enums::MeasureMode,
    ) -> Size {
        let Some(measure) = self.measure_func.as_ref() else {
            return Size::default();
        };
        let size = measure(available_width, width_mode, available_height, height_mode);
        if size.height.is_nan() || size.height < 0.0 || size.width.is_nan() || size.width < 0.0 {
            Size {
                width: max_or_defined(0.0, size.width),
                height: max_or_defined(0.0, size.height),
            }
        } else {
            size
        }
    }

    /// `Node::baseline`.
    pub fn baseline(&self, width: f32, height: f32) -> f32 {
        match self.baseline_func.as_ref() {
            Some(baseline) => baseline(width, height),
            None => height,
        }
    }

    /// `Node::dimensionWithMargin`.
    pub fn dimension_with_margin(&self, axis: FlexDirection, width_size: f32) -> f32 {
        self.layout
            .measured_dimension(crate::enums::dimension_for(axis))
            + self.style.compute_margin_for_axis(axis, width_size)
    }

    /// `Node::isLayoutDimensionDefined`.
    pub fn is_layout_dimension_defined(&self, axis: FlexDirection) -> bool {
        let value = self
            .layout
            .measured_dimension(crate::enums::dimension_for(axis));
        crate::numeric::is_defined(value) && value >= 0.0
    }

    /// `Node::hasDefiniteLength`.
    pub fn has_definite_length(&self, dimension: Dimension, owner_size: f32) -> bool {
        let used_value = self.processed_dimension(dimension).resolve(owner_size);
        used_value.is_defined() && used_value.unwrap() >= 0.0
    }

    /// `Node::resolveFlexGrow`: the root never grows, `flexGrow` wins, then a positive `flex`.
    pub fn resolve_flex_grow(&self, config: &Config) -> f32 {
        let _ = config;
        if self.owner.is_none() {
            return 0.0;
        }
        if self.style.flex_grow().is_defined() {
            return self.style.flex_grow().unwrap();
        }
        if self.style.flex().is_defined() && self.style.flex().unwrap() > 0.0 {
            return self.style.flex().unwrap();
        }
        0.0
    }

    /// `Node::resolveFlexShrink`.
    pub fn resolve_flex_shrink(&self, config: &Config) -> f32 {
        if self.owner.is_none() {
            return 0.0;
        }
        if self.style.flex_shrink().is_defined() {
            return self.style.flex_shrink().unwrap();
        }
        if !config.use_web_defaults()
            && self.style.flex().is_defined()
            && self.style.flex().unwrap() < 0.0
        {
            return -self.style.flex().unwrap();
        }
        if config.use_web_defaults() { 1.0 } else { 0.0 }
    }

    /// `Node::isNodeFlexible`.
    pub fn is_node_flexible(&self, config: &Config) -> bool {
        self.style.position_type() != PositionType::Absolute
            && (self.resolve_flex_grow(config) != 0.0 || self.resolve_flex_shrink(config) != 0.0)
    }

    /// `Node::relativePosition`.
    pub fn relative_position(
        &self,
        axis: FlexDirection,
        direction: Direction,
        axis_size: f32,
    ) -> f32 {
        if self.style.position_type() == PositionType::Static {
            return 0.0;
        }
        if self.style.is_inline_start_position_defined(axis, direction)
            && !self.style.is_inline_start_position_auto(axis, direction)
        {
            return self
                .style
                .compute_inline_start_position(axis, direction, axis_size);
        }
        -self
            .style
            .compute_inline_end_position(axis, direction, axis_size)
    }

    /// `Node::resolveDirection`: an inherited direction falls back to the owner's, then LTR.
    pub fn resolve_direction(&self, owner_direction: Direction) -> Direction {
        if self.style.direction() == Direction::Inherit {
            if owner_direction != Direction::Inherit {
                owner_direction
            } else {
                Direction::Ltr
            }
        } else {
            self.style.direction()
        }
    }

    /// `Node::processDimensions`: an equal min and max becomes the processed dimension.
    pub fn process_dimensions(&mut self) {
        for axis in [Dimension::Width, Dimension::Height] {
            let dimension = if self.style.max_dimension(axis).is_defined()
                && self
                    .style
                    .max_dimension(axis)
                    .inexact_equals(self.style.min_dimension(axis))
            {
                self.style.max_dimension(axis)
            } else {
                self.style.dimension(axis)
            };
            self.processed_dimensions[axis.index()] = dimension;
        }
    }

    /// `Node::getResolvedDimension`: a content-box size adds its padding and border.
    pub fn get_resolved_dimension(
        &self,
        direction: Direction,
        dimension: Dimension,
        reference_length: f32,
        owner_width: f32,
    ) -> FloatOptional {
        let value = self
            .processed_dimension(dimension)
            .resolve(reference_length);
        if self.style.box_sizing() == crate::enums::BoxSizing::BorderBox {
            return value;
        }
        let padding_and_border = FloatOptional::new(
            self.style
                .compute_padding_and_border_for_dimension(direction, dimension, owner_width),
        );
        crate::numeric::add_optional(
            value,
            if padding_and_border.is_defined() {
                padding_and_border
            } else {
                FloatOptional::new(0.0)
            },
        )
    }

    /// `Node::processFlexBasis`: `flex-basis` auto/undefined falls back to `flex` and then auto.
    pub fn process_flex_basis(&self, config: &Config) -> StyleSizeLength {
        let flex_basis = self.style.flex_basis();
        if !flex_basis.is_auto() && !flex_basis.is_undefined() {
            return flex_basis;
        }
        if self.style.flex().is_defined() && self.style.flex().unwrap() > 0.0 {
            return if config.use_web_defaults() {
                StyleSizeLength::auto()
            } else {
                StyleSizeLength::points(0.0)
            };
        }
        StyleSizeLength::auto()
    }

    /// `Node::resolveFlexBasis`.
    pub fn resolve_flex_basis(
        &self,
        config: &Config,
        direction: Direction,
        flex_direction: FlexDirection,
        reference_length: f32,
        owner_width: f32,
    ) -> FloatOptional {
        let value = self.process_flex_basis(config).resolve(reference_length);
        if self.style.box_sizing() == crate::enums::BoxSizing::BorderBox {
            return value;
        }
        let dimension = crate::enums::dimension_for(flex_direction);
        let padding_and_border = FloatOptional::new(
            self.style
                .compute_padding_and_border_for_dimension(direction, dimension, owner_width),
        );
        crate::numeric::add_optional(
            value,
            if padding_and_border.is_defined() {
                padding_and_border
            } else {
                FloatOptional::new(0.0)
            },
        )
    }

    /// `Node::hasErrata` through the tree's config.
    pub fn has_errata(&self, config: &Config, errata: crate::config::Errata) -> bool {
        config.has_errata(errata)
    }

    pub fn set_layout_direction(&mut self, direction: Direction) {
        self.layout.set_direction(direction);
    }

    pub fn set_layout_margin(&mut self, margin: f32, edge: PhysicalEdge) {
        self.layout.set_margin(edge, margin);
    }

    pub fn set_layout_border(&mut self, border: f32, edge: PhysicalEdge) {
        self.layout.set_border(edge, border);
    }

    pub fn set_layout_padding(&mut self, padding: f32, edge: PhysicalEdge) {
        self.layout.set_padding(edge, padding);
    }

    pub fn set_layout_last_owner_direction(&mut self, direction: Direction) {
        self.layout.last_owner_direction = direction;
    }

    pub fn set_layout_computed_flex_basis(&mut self, value: FloatOptional) {
        self.layout.computed_flex_basis = value;
    }

    pub fn set_layout_computed_flex_basis_generation(&mut self, generation: u32) {
        self.layout.computed_flex_basis_generation = generation;
    }

    pub fn set_layout_position(&mut self, position: f32, edge: PhysicalEdge) {
        self.layout.set_position(edge, position);
    }

    pub fn set_layout_measured_dimension(&mut self, value: f32, dimension: Dimension) {
        self.layout.set_measured_dimension(dimension, value);
    }

    pub fn set_layout_had_overflow(&mut self, value: bool) {
        self.layout.set_had_overflow(value);
    }

    pub fn set_layout_dimension(&mut self, value: f32, dimension: Dimension) {
        self.layout.set_dimension(dimension, value);
        self.layout.set_raw_dimension(dimension, value);
    }

    /// `Node::setMeasureFunc` without the fatal: a node with children refuses the callback.
    pub fn set_measure_func(&mut self, measure: Option<MeasureFn<'a>>) -> bool {
        if measure.is_some() && !self.children.is_empty() {
            return false;
        }
        self.node_type = if measure.is_some() {
            NodeType::Text
        } else {
            NodeType::Default
        };
        self.measure_func = measure;
        true
    }

    pub fn set_baseline_func(&mut self, baseline: Option<BaselineFn<'a>>) {
        self.baseline_func = baseline;
    }

    pub fn push_child(&mut self, child: NodeId) {
        self.children.push(child);
    }

    pub fn insert_child_at(&mut self, index: usize, child: NodeId) -> bool {
        if index > self.children.len() {
            return false;
        }
        self.children.insert(index, child);
        true
    }

    pub fn remove_child(&mut self, child: NodeId) -> bool {
        if let Some(index) = self
            .children
            .iter()
            .position(|candidate| *candidate == child)
        {
            self.children.remove(index);
            true
        } else {
            false
        }
    }

    pub fn set_owner(&mut self, owner: Option<NodeId>) {
        self.owner = owner;
    }
}

/// A tree of [`Node`]s. The arena replaces the C++ owner/children pointers; ids stay valid while a
/// node is in the tree, which is all `CalculateLayout.cpp` needs.
pub struct Tree<'a> {
    nodes: Vec<Node<'a>>,
    config: Config,
    generation: u32,
}

impl<'a> Tree<'a> {
    pub fn new(config: Config) -> Self {
        Tree {
            nodes: Vec::new(),
            config,
            generation: 0,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut Config {
        &mut self.config
    }

    /// `YGNodeNew`: a node with the default style.
    pub fn new_node(&mut self) -> NodeId {
        self.nodes.push(Node::default());
        NodeId(self.nodes.len() - 1)
    }

    pub fn new_node_with_style(&mut self, style: Style) -> NodeId {
        self.nodes.push(Node {
            style,
            ..Node::default()
        });
        NodeId(self.nodes.len() - 1)
    }

    pub fn node(&self, id: NodeId) -> Option<&Node<'a>> {
        self.nodes.get(id.0)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut Node<'a>> {
        self.nodes.get_mut(id.0)
    }

    pub fn style(&self, id: NodeId) -> Option<&Style> {
        self.node(id).map(Node::style)
    }

    pub fn style_mut(&mut self, id: NodeId) -> Option<&mut Style> {
        self.node_mut(id).map(Node::style_mut)
    }

    pub fn layout(&self, id: NodeId) -> Option<&LayoutResults> {
        self.node(id).map(Node::layout)
    }

    pub fn layout_mut(&mut self, id: NodeId) -> Option<&mut LayoutResults> {
        self.node_mut(id).map(Node::layout_mut)
    }

    pub fn children(&self, id: NodeId) -> Option<&[NodeId]> {
        self.node(id).map(Node::children)
    }

    /// `Node::getLayoutChildCount`: every child (the C++ expands `display: contents` instead;
    /// the editor never creates one).
    pub fn layout_child_count(&self, id: NodeId) -> usize {
        self.children(id).map_or(0, <[NodeId]>::len)
    }

    /// `Node::getLayoutChildren`: every child, `display: none` included; the layout passes skip
    /// or zero those where the C++ does.
    pub fn layout_children(&self, id: NodeId) -> Vec<NodeId> {
        self.children(id)
            .map(<[NodeId]>::to_vec)
            .unwrap_or_default()
    }

    /// The C++ generation counter (`gCurrentGenerationCount`): one increment per root pass.
    pub fn bump_generation(&mut self) -> u32 {
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    pub fn owner(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).and_then(Node::owner)
    }

    /// `Node::insertChild`: the child leaves its previous owner and gets this one.
    pub fn insert_child_at(&mut self, parent: NodeId, index: usize, child: NodeId) -> bool {
        if child == parent {
            return false;
        }
        if let Some(previous) = self.owner(child)
            && let Some(node) = self.node_mut(previous)
        {
            node.remove_child(child);
        }
        let inserted = match self.node_mut(parent) {
            Some(node) => node.insert_child_at(index, child),
            None => false,
        };
        if inserted && let Some(node) = self.node_mut(child) {
            node.set_owner(Some(parent));
        }
        inserted
    }

    /// `Node::appendChild`.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) -> bool {
        let index = self.children(parent).map(<[NodeId]>::len).unwrap_or(0);
        self.insert_child_at(parent, index, child)
    }

    /// `Node::removeChild`.
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> bool {
        let removed = match self.node_mut(parent) {
            Some(node) => node.remove_child(child),
            None => false,
        };
        if removed && let Some(node) = self.node_mut(child) {
            node.set_owner(None);
        }
        removed
    }

    pub fn set_measure_func(&mut self, id: NodeId, measure: Option<MeasureFn<'a>>) -> bool {
        match self.node_mut(id) {
            Some(node) => node.set_measure_func(measure),
            None => false,
        }
    }

    pub fn measure(
        &self,
        id: NodeId,
        available_width: f32,
        width_mode: crate::enums::MeasureMode,
        available_height: f32,
        height_mode: crate::enums::MeasureMode,
    ) -> Size {
        match self.node(id) {
            Some(node) => node.measure(available_width, width_mode, available_height, height_mode),
            None => Size::default(),
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{Edge, MeasureMode};
    use crate::style::StyleLength;

    #[test]
    fn layout_results_defaults_are_undefined_sizes_and_zero_edges() {
        let layout = LayoutResults::default();
        assert!(layout.dimension(Dimension::Width).is_nan());
        assert!(layout.measured_dimension(Dimension::Height).is_nan());
        assert!(layout.raw_dimension(Dimension::Width).is_nan());
        assert_eq!(layout.position(PhysicalEdge::Left), 0.0);
        assert_eq!(layout.direction(), Direction::Inherit);
        assert!(!layout.had_overflow());
        assert_eq!(layout.next_cached_measurements_index, 0);
        assert_eq!(layout.cached_measurements.len(), 8);
    }

    #[test]
    fn tree_keeps_children_and_owners() {
        let mut tree = Tree::new(Config::default());
        let parent = tree.new_node();
        let first = tree.new_node();
        let second = tree.new_node();
        assert!(tree.append_child(parent, first));
        assert!(tree.append_child(parent, second));
        assert_eq!(tree.children(parent), Some([first, second].as_slice()));
        assert_eq!(tree.owner(first), Some(parent));
        assert_eq!(tree.owner(parent), None);
        let third = tree.new_node();
        assert!(tree.insert_child_at(parent, 1, third));
        assert_eq!(
            tree.children(parent),
            Some([first, third, second].as_slice())
        );
        assert!(tree.remove_child(parent, third));
        assert_eq!(tree.children(parent), Some([first, second].as_slice()));
        assert_eq!(tree.owner(third), None);
        assert!(!tree.remove_child(parent, third));
        // A child moves between parents.
        let other = tree.new_node();
        assert!(tree.append_child(other, first));
        assert_eq!(tree.children(parent), Some([second].as_slice()));
        assert_eq!(tree.children(other), Some([first].as_slice()));
        assert_eq!(tree.owner(first), Some(other));
    }

    #[test]
    fn measure_clamps_invalid_and_negative_results() {
        let mut tree = Tree::new(Config::default());
        let node = tree.new_node();
        assert!(tree.set_measure_func(
            node,
            Some(Box::new(|width, _wm, _height, _hm| Size {
                width,
                height: width / 2.0
            }))
        ));
        let size = tree.measure(node, 80.0, MeasureMode::AtMost, 0.0, MeasureMode::Undefined);
        assert_eq!(
            size,
            Size {
                width: 80.0,
                height: 40.0
            }
        );

        let invalid = tree.new_node();
        assert!(tree.set_measure_func(
            invalid,
            Some(Box::new(|_w, _wm, _h, _hm| Size {
                width: f32::NAN,
                height: -4.0
            }))
        ));
        let size = tree.measure(
            invalid,
            10.0,
            MeasureMode::Exactly,
            10.0,
            MeasureMode::Exactly,
        );
        assert_eq!(
            size,
            Size {
                width: 0.0,
                height: 0.0
            }
        );
        assert_eq!(
            tree.node(invalid).map(Node::node_type),
            Some(NodeType::Text)
        );
    }

    #[test]
    fn measure_is_refused_on_a_parent() {
        let mut tree = Tree::new(Config::default());
        let parent = tree.new_node();
        let child = tree.new_node();
        assert!(tree.append_child(parent, child));
        assert!(!tree.set_measure_func(
            parent,
            Some(Box::new(|w, _wm, _h, _hm| Size {
                width: w,
                height: 1.0
            }))
        ));
        assert_eq!(
            tree.node(parent).map(Node::node_type),
            Some(NodeType::Default)
        );
        assert!(tree.set_measure_func(parent, None));
    }

    #[test]
    fn flex_factors_follow_the_cpp_resolution() {
        let mut tree = Tree::new(Config::default());
        let root = tree.new_node();
        let child = tree.new_node();
        assert!(tree.append_child(root, child));
        assert_eq!(
            tree.node(root).map(|n| n.resolve_flex_grow(tree.config())),
            Some(0.0)
        );
        assert_eq!(
            tree.node(child).map(|n| n.resolve_flex_grow(tree.config())),
            Some(0.0)
        );
        assert_eq!(
            tree.node(child)
                .map(|n| n.resolve_flex_shrink(tree.config())),
            Some(0.0)
        );
        if let Some(node) = tree.node_mut(child) {
            node.style_mut().set_flex_grow(FloatOptional::new(2.0));
            node.style_mut().set_flex(FloatOptional::new(-3.0));
        }
        assert_eq!(
            tree.node(child).map(|n| n.resolve_flex_grow(tree.config())),
            Some(2.0)
        );
        assert_eq!(
            tree.node(child)
                .map(|n| n.resolve_flex_shrink(tree.config())),
            Some(3.0)
        );
        let mut web = Config::default();
        web.set_use_web_defaults(true);
        let mut web_tree = Tree::new(web);
        let web_root = web_tree.new_node();
        let web_child = web_tree.new_node();
        assert!(web_tree.append_child(web_root, web_child));
        assert_eq!(
            web_tree
                .node(web_child)
                .map(|n| n.resolve_flex_shrink(web_tree.config())),
            Some(1.0)
        );
    }

    #[test]
    fn relative_position_prefers_the_inline_start() {
        let mut tree = Tree::new(Config::default());
        let node = tree.new_node();
        if let Some(node) = tree.node_mut(node) {
            node.style_mut()
                .set_position(Edge::Left, StyleLength::points(12.0));
        }
        let node_ref = tree.node(NodeId(0));
        assert!(node_ref.is_some());
        if let Some(node_ref) = node_ref {
            assert_eq!(
                node_ref.relative_position(FlexDirection::Row, Direction::Ltr, 100.0),
                12.0
            );
        }
    }
}
