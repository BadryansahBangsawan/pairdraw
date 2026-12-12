//! `algorithm/grid/TrackSizing.h`: the CSS Grid track sizing algorithm (11.3-11.8), ported line by
//! line from the pinned fork. Every expression keeps the C++ order and stays `f32`.
//!
//! The C++ shares its track vectors and item vector with `GridLayout.cpp` by reference; this port
//! owns them, and `GridLayout` moves them in on construction and takes them back with
//! [`TrackSizing::into_parts`]. Estimators are snapshots where the C++ closes over live vectors
//! (row tracks are not mutated while the width pass runs, and `makeCrossDimensionEstimatorUsingBaseSize`
//! already copies its base sizes).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::algorithm::calculate::{calculate_layout_internal, constrain_max_size_for_mode};
use crate::algorithm::{
    bound_axis, calculate_baseline, fallback_alignment_align, fallback_alignment_justify,
    padding_and_border_for_axis, resolve_child_alignment, resolve_child_justification,
};
use crate::enums::{Align, Dimension, Direction, FlexDirection, Justify, Overflow, SizingMode};
use crate::node::{NodeId, Tree};
use crate::numeric::{inexact_equals, is_defined};
use crate::style::StyleSizeLength;

use super::auto_placement::{BaselineItemGroups, GridItem};

/// `GridTrack` (`algorithm/grid/GridTrack.h`).
#[derive(Clone, Copy, Debug)]
pub struct GridTrack {
    pub size: crate::style::GridTrackSize,
    pub base_size: f32,
    pub growth_limit: f32,
    pub infinitely_growable: bool,
}

impl GridTrack {
    pub fn new(size: crate::style::GridTrackSize) -> Self {
        GridTrack {
            size,
            base_size: 0.0,
            growth_limit: 0.0,
            infinitely_growable: false,
        }
    }

    pub fn min_sizing_function(&self) -> StyleSizeLength {
        self.size.min_sizing_function
    }

    pub fn max_sizing_function(&self) -> StyleSizeLength {
        self.size.max_sizing_function
    }
}

/// `GridTracks`.
#[derive(Default)]
pub struct GridTracks {
    pub column_tracks: Vec<GridTrack>,
    pub row_tracks: Vec<GridTrack>,
}

/// `TrackSizing::AffectedSize`.
#[derive(Clone, Copy, PartialEq)]
pub enum AffectedSize {
    BaseSize,
    GrowthLimit,
}

/// `TrackSizing::ContentDistribution`.
#[derive(Clone, Copy, Default, Debug)]
pub struct ContentDistribution {
    pub start_offset: f32,
    pub between_tracks_offset: f32,
    pub effective_gap: f32,
}

/// `TrackSizing::ItemConstraint`.
#[derive(Clone, Copy, Debug)]
pub struct ItemConstraint {
    pub width: f32,
    pub height: f32,
    pub width_sizing_mode: SizingMode,
    pub height_sizing_mode: SizingMode,
    pub containing_block_width: f32,
    pub containing_block_height: f32,
}

/// `TrackSizing::CrossDimensionEstimator`.
pub type CrossDimensionEstimator = Rc<dyn Fn(&GridItem) -> f32>;

/// `TrackSizing::ItemSizeContribution`; affected tracks are indices into the column or row
/// vector the contribution belongs to (the C++ holds `GridTrack*`).
struct ItemSizeContribution {
    item: usize,
    affected_tracks: Vec<usize>,
    size_contribution: f32,
}

/// `TrackSizing`.
pub struct TrackSizing<'a, 'b> {
    pub tree: &'a mut Tree<'b>,
    pub node: NodeId,
    pub column_tracks: Vec<GridTrack>,
    pub row_tracks: Vec<GridTrack>,
    pub container_inner_width: f32,
    pub container_inner_height: f32,
    pub grid_items: Vec<GridItem>,
    pub width_sizing_mode: SizingMode,
    pub height_sizing_mode: SizingMode,
    pub direction: Direction,
    pub owner_width: f32,
    pub owner_height: f32,
    pub depth: u32,
    pub generation_count: u32,
    cross_dimension_estimator: Option<CrossDimensionEstimator>,

    // below flags are used for optimization purposes
    pub has_percentage_column_tracks: bool,
    pub has_percentage_row_tracks: bool,
    has_only_fixed_tracks: bool,
    has_intrinsic_tracks: bool,
    has_flexible_tracks: bool,

    // Pre-computed baseline sharing groups (indices into `grid_items`)
    baseline_item_groups: BaselineItemGroups,
}

impl<'a, 'b> TrackSizing<'a, 'b> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tree: &'a mut Tree<'b>,
        node: NodeId,
        column_tracks: Vec<GridTrack>,
        row_tracks: Vec<GridTrack>,
        container_inner_width: f32,
        container_inner_height: f32,
        grid_items: Vec<GridItem>,
        width_sizing_mode: SizingMode,
        height_sizing_mode: SizingMode,
        direction: Direction,
        owner_width: f32,
        owner_height: f32,
        depth: u32,
        generation_count: u32,
        baseline_item_groups: BaselineItemGroups,
    ) -> Self {
        TrackSizing {
            tree,
            node,
            column_tracks,
            row_tracks,
            container_inner_width,
            container_inner_height,
            grid_items,
            width_sizing_mode,
            height_sizing_mode,
            direction,
            owner_width,
            owner_height,
            depth,
            generation_count,
            cross_dimension_estimator: None,
            has_percentage_column_tracks: false,
            has_percentage_row_tracks: false,
            has_only_fixed_tracks: false,
            has_intrinsic_tracks: false,
            has_flexible_tracks: false,
            baseline_item_groups,
        }
    }

    /// Everything `GridLayout` sizes and lays out with after the passes.
    pub fn into_parts(self) -> (Vec<GridTrack>, Vec<GridTrack>, Vec<GridItem>) {
        (self.column_tracks, self.row_tracks, self.grid_items)
    }

    fn tracks(&self, dimension: Dimension) -> &Vec<GridTrack> {
        if dimension == Dimension::Width {
            &self.column_tracks
        } else {
            &self.row_tracks
        }
    }

    fn container_size(&self, dimension: Dimension) -> f32 {
        if dimension == Dimension::Width {
            self.container_inner_width
        } else {
            self.container_inner_height
        }
    }

    fn sizing_mode(&self, dimension: Dimension) -> SizingMode {
        if dimension == Dimension::Width {
            self.width_sizing_mode
        } else {
            self.height_sizing_mode
        }
    }

    fn style_gap(&self, dimension: Dimension, container_size: f32) -> f32 {
        self.tree
            .style(self.node)
            .unwrap()
            .compute_gap_for_dimension(dimension, container_size)
    }

    // 11.1. Grid Sizing Algorithm
    // https://www.w3.org/TR/css-grid-1/#algo-grid-sizing
    pub fn run_grid_sizing_algorithm(&mut self) {
        self.compute_item_track_crossing_flags();

        // 1. First, the track sizing algorithm is used to resolve the sizes of the
        // grid columns.
        let row_height_from_fixed_tracks = self.make_row_height_estimator_using_fixed_tracks(
            self.calculate_effective_row_gap_for_estimation(),
        );
        self.run_track_sizing(Dimension::Width, Some(row_height_from_fixed_tracks.clone()));

        // 2. Next, the track sizing algorithm resolves the sizes of the grid rows.
        let column_width_from_base_sizes = self.make_cross_dimension_estimator_using_base_size(
            Dimension::Width,
            self.calculate_effective_gap_from_base_sizes(Dimension::Width),
        );
        self.run_track_sizing(
            Dimension::Height,
            Some(column_width_from_base_sizes.clone()),
        );

        // 3. Then, if the min-content contribution of any grid item has changed
        // Only intrinsic tracks can affect the cross track size in above steps, so
        // this step is only needed if there are intrinsic tracks
        if self.has_intrinsic_tracks {
            let row_height_from_base_sizes = self.make_cross_dimension_estimator_using_base_size(
                Dimension::Height,
                self.calculate_effective_gap_from_base_sizes(Dimension::Height),
            );
            if self.contributions_changed(
                Dimension::Width,
                &row_height_from_fixed_tracks,
                &row_height_from_base_sizes,
            ) {
                self.run_track_sizing(Dimension::Width, Some(row_height_from_base_sizes.clone()));
                // 4. Next, if the min-content contribution of any grid item has changed
                let new_column_width_from_base_sizes = self
                    .make_cross_dimension_estimator_using_base_size(
                        Dimension::Width,
                        self.calculate_effective_gap_from_base_sizes(Dimension::Width),
                    );
                if self.contributions_changed(
                    Dimension::Height,
                    &column_width_from_base_sizes,
                    &new_column_width_from_base_sizes,
                ) {
                    self.run_track_sizing(
                        Dimension::Height,
                        Some(new_column_width_from_base_sizes.clone()),
                    );
                }
            }
        }
    }

    // 11.3. Track Sizing Algorithm
    // https://www.w3.org/TR/css-grid-1/#algo-track-sizing
    fn run_track_sizing(
        &mut self,
        dimension: Dimension,
        estimator: Option<CrossDimensionEstimator>,
    ) {
        // Store the estimator for use in calculateItemConstraints
        self.cross_dimension_estimator = estimator;

        // Step 1: Initialize Track Sizes
        self.initialize_track_sizes(dimension);
        // Step 2: Resolve Intrinsic Track Sizes
        self.resolve_intrinsic_track_sizes(dimension);
        // Step 3: Maximize Track Sizes
        self.maximize_track_sizes(dimension);
        // Step 4: Expand Flexible Tracks
        self.expand_flexible_tracks(dimension);
        // Step 5: Stretch Auto Tracks
        self.stretch_auto_tracks(dimension);
    }

    // 11.4 Initialize Track Sizes
    // https://www.w3.org/TR/css-grid-1/#algo-init
    // Also sets some flags (hasPercentageTracks, hasOnlyFixedTracks) for
    // optimization purposes
    fn initialize_track_sizes(&mut self, dimension: Dimension) {
        let container_size = self.container_size(dimension);
        {
            let has_percentage_tracks = if dimension == Dimension::Width {
                &mut self.has_percentage_column_tracks
            } else {
                &mut self.has_percentage_row_tracks
            };
            *has_percentage_tracks = false;
        }
        self.has_only_fixed_tracks = true;
        self.has_intrinsic_tracks = false;
        self.has_flexible_tracks = false;

        let mut has_percentage_tracks = false;
        let mut has_only_fixed_tracks = self.has_only_fixed_tracks;
        let mut has_intrinsic_tracks = self.has_intrinsic_tracks;
        let mut has_flexible_tracks = self.has_flexible_tracks;

        let tracks: &mut Vec<GridTrack> = if dimension == Dimension::Width {
            &mut self.column_tracks
        } else {
            &mut self.row_tracks
        };
        for track in tracks.iter_mut() {
            // detect percentage tracks for optimization purposes
            if is_percentage_sizing_function(track.min_sizing_function())
                || is_percentage_sizing_function(track.max_sizing_function())
            {
                has_percentage_tracks = true;
            }

            if is_fixed_sizing_function(track.min_sizing_function(), container_size) {
                let resolved = track.min_sizing_function().resolve(container_size);
                track.base_size = resolved.unwrap();
            } else if is_intrinsic_sizing_function(track.min_sizing_function(), container_size) {
                track.base_size = 0.0;
                has_only_fixed_tracks = false;
                has_intrinsic_tracks = true;
            } else {
                // THIS SHOULD NEVER HAPPEN
                track.base_size = 0.0;
            }

            if is_fixed_sizing_function(track.max_sizing_function(), container_size) {
                let resolved = track.max_sizing_function().resolve(container_size);
                track.growth_limit = resolved.unwrap();
            } else if is_intrinsic_sizing_function(track.max_sizing_function(), container_size) {
                track.growth_limit = f32::INFINITY;
                has_only_fixed_tracks = false;
                has_intrinsic_tracks = true;
            } else if is_flexible_sizing_function(track.max_sizing_function()) {
                track.growth_limit = f32::INFINITY;
                has_only_fixed_tracks = false;
                has_flexible_tracks = true;
            } else {
                // THIS SHOULD NEVER HAPPEN
                track.growth_limit = f32::INFINITY;
            }

            // In all cases, if the growth limit is less than the base size, increase
            // the growth limit to match the base size.
            if track.growth_limit < track.base_size {
                track.growth_limit = track.base_size;
            }

            // minmax(20px, 40px) type of tracks are not fixed tracks
            if track.base_size < track.growth_limit {
                has_only_fixed_tracks = false;
            }
        }

        if dimension == Dimension::Width {
            self.has_percentage_column_tracks = has_percentage_tracks;
        } else {
            self.has_percentage_row_tracks = has_percentage_tracks;
        }
        self.has_only_fixed_tracks = has_only_fixed_tracks;
        self.has_intrinsic_tracks = has_intrinsic_tracks;
        self.has_flexible_tracks = has_flexible_tracks;
    }

    // 11.5 Resolve Intrinsic Track Sizes
    // https://www.w3.org/TR/css-grid-1/#algo-content
    fn resolve_intrinsic_track_sizes(&mut self, dimension: Dimension) {
        // Step 1: Shim baseline-aligned items (only for height dimension i.e.
        // align-items/align-self)
        if dimension == Dimension::Height {
            self.shim_baseline_aligned_items();
        }

        // Fast path - if tracks are fixed-sized, skip below steps
        if self.has_only_fixed_tracks {
            return;
        }

        // Step 2. and Step 3 Increase sizes to accommodate spanning items
        self.accomodate_spanning_items_crossing_content_sized_tracks(dimension);
        // Step 4. Increase sizes to accommodate spanning items crossing flexible
        // tracks
        self.accomodate_spanning_items_crossing_flexible_tracks(dimension);
        // Step 5. If any track still has an infinite growth limit (because, for
        // example, it had no items placed in it or it is a flexible track), set its
        // growth limit to its base size.
        let tracks = if dimension == Dimension::Width {
            &mut self.column_tracks
        } else {
            &mut self.row_tracks
        };
        for track in tracks.iter_mut() {
            if track.growth_limit == f32::INFINITY {
                track.growth_limit = track.base_size;
            }
        }
    }

    // https://www.w3.org/TR/css-grid-1/#algo-baseline-shims
    fn shim_baseline_aligned_items(&mut self) {
        let groups: Vec<Vec<usize>> = self.baseline_item_groups.values().cloned().collect();
        for items in groups {
            let mut max_baseline_with_margin = 0.0f32;
            let mut item_baselines: Vec<(usize, f32)> = Vec::with_capacity(items.len());

            for &index in &items {
                let item = self.grid_items[index].clone();

                if self.item_size_depends_on_intrinsic_tracks(&item) {
                    continue;
                }

                let containing_block_width = match &self.cross_dimension_estimator {
                    Some(estimator) => estimator(&item),
                    None => f32::NAN,
                };
                let containing_block_height = f32::NAN;

                let item_constraints = self.calculate_item_constraints_full(
                    &item,
                    containing_block_width,
                    containing_block_height,
                );

                // The editor's direction is the layout direction the C++ reads here.
                let layout_direction = self.tree.layout(self.node).unwrap().direction();
                calculate_layout_internal(
                    self.tree,
                    item.node,
                    item_constraints.width,
                    item_constraints.height,
                    layout_direction,
                    SizingMode::MaxContent,
                    item_constraints.height_sizing_mode,
                    item_constraints.containing_block_width,
                    item_constraints.containing_block_height,
                    true,
                    self.depth + 1,
                    self.generation_count,
                );

                let baseline = calculate_baseline(self.tree, item.node);
                let margin_top = self
                    .tree
                    .style(item.node)
                    .unwrap()
                    .compute_inline_start_margin(
                        FlexDirection::Column,
                        self.direction,
                        item_constraints.containing_block_width,
                    );
                let baseline_with_margin = baseline + margin_top;

                item_baselines.push((index, baseline_with_margin));
                max_baseline_with_margin = max_baseline_with_margin.max(baseline_with_margin);
            }

            for (index, baseline_with_margin) in item_baselines {
                self.grid_items[index].baseline_shim =
                    max_baseline_with_margin - baseline_with_margin;
            }
        }
    }

    // https://www.w3.org/TR/css-grid-1/#algo-single-span-items
    // https://www.w3.org/TR/css-grid-1/#algo-spanning-items
    fn accomodate_spanning_items_crossing_content_sized_tracks(&mut self, dimension: Dimension) {
        if !self.has_intrinsic_tracks {
            return;
        }
        let container_size = self.container_size(dimension);
        let sizing_mode = self.sizing_mode(dimension);

        // 2. Size tracks to fit non-spanning items (span = 1 items)
        // https://www.w3.org/TR/css-grid-1/#algo-single-span-items
        let mut spanning_item_indices: Vec<usize> = Vec::with_capacity(self.grid_items.len());
        for index in 0..self.grid_items.len() {
            let item = self.grid_items[index].clone();
            if item.crosses_flexible_track(dimension) {
                continue;
            }
            let (start_index, end_index) = span_indices(&item, dimension);
            let span = end_index - start_index;
            if span == 1 {
                let item_constraints = self.calculate_item_constraints(&item, dimension);
                let (min_sizing_function, max_sizing_function) = {
                    let track = if dimension == Dimension::Width {
                        &self.column_tracks[start_index]
                    } else {
                        &self.row_tracks[start_index]
                    };
                    (track.min_sizing_function(), track.max_sizing_function())
                };
                // For auto minimums:
                if is_auto_sizing_function(min_sizing_function, container_size) {
                    let contribution = if sizing_mode == SizingMode::MaxContent {
                        limited_min_content_contribution(self, &item, dimension, &item_constraints)
                    } else {
                        minimum_contribution(self, &item, dimension, &item_constraints)
                    };
                    let track = if dimension == Dimension::Width {
                        &mut self.column_tracks[start_index]
                    } else {
                        &mut self.row_tracks[start_index]
                    };
                    track.base_size = track.base_size.max(contribution);
                }

                // For max-content maximums:
                if is_auto_sizing_function(max_sizing_function, container_size) {
                    let contribution =
                        max_content_contribution(self, &item, dimension, &item_constraints);
                    let track = if dimension == Dimension::Width {
                        &mut self.column_tracks[start_index]
                    } else {
                        &mut self.row_tracks[start_index]
                    };
                    if track.growth_limit == f32::INFINITY {
                        track.growth_limit = contribution;
                    } else {
                        track.growth_limit = track.growth_limit.max(contribution);
                    }
                }
                // In all cases, if a track's growth limit is now less than its base
                // size, increase the growth limit to match the base size.
                let track = if dimension == Dimension::Width {
                    &mut self.column_tracks[start_index]
                } else {
                    &mut self.row_tracks[start_index]
                };
                if track.growth_limit < track.base_size {
                    track.growth_limit = track.base_size;
                }
            } else {
                spanning_item_indices.push(index);
            }
        }

        // 3. Increase sizes to accommodate spanning items crossing content-sized
        // tracks: https://www.w3.org/TR/css-grid-1/#algo-spanning-items
        if spanning_item_indices.is_empty() {
            return;
        }

        spanning_item_indices.sort_by(|&i, &j| {
            let a = &self.grid_items[i];
            let b = &self.grid_items[j];
            let (a_start, a_end) = span_indices(a, dimension);
            let (b_start, b_end) = span_indices(b, dimension);
            (a_end - a_start).cmp(&(b_end - b_start))
        });

        let mut previous_span: usize = 1;
        let mut items_for_intrinsic_min: Vec<ItemSizeContribution> = Vec::new();
        let mut items_for_intrinsic_max: Vec<ItemSizeContribution> = Vec::new();
        let mut items_for_max_content_max: Vec<ItemSizeContribution> = Vec::new();

        for &index in &spanning_item_indices {
            let item = self.grid_items[index].clone();

            if item.crosses_flexible_track(dimension) {
                continue;
            }

            let (start_index, end_index) = span_indices(&item, dimension);
            let span = end_index - start_index;

            if span > previous_span {
                self.distribute_space_to_tracks_for_items_with_the_same_span(
                    dimension,
                    &mut items_for_intrinsic_min,
                    &mut items_for_intrinsic_max,
                    &mut items_for_max_content_max,
                );
                previous_span = span;
            }

            let mut intrinsic_minimum_sizing_function_tracks: Vec<usize> = Vec::new();
            let mut intrinsic_maximum_sizing_function_tracks: Vec<usize> = Vec::new();
            let mut max_content_maximum_sizing_function_tracks: Vec<usize> = Vec::new();

            for i in start_index..end_index {
                let track = if dimension == Dimension::Width {
                    &self.column_tracks[i]
                } else {
                    &self.row_tracks[i]
                };

                if is_intrinsic_sizing_function(track.min_sizing_function(), container_size) {
                    intrinsic_minimum_sizing_function_tracks.push(i);
                }

                if is_intrinsic_sizing_function(track.max_sizing_function(), container_size) {
                    intrinsic_maximum_sizing_function_tracks.push(i);
                }

                // auto as max sizing function is treated as max-content sizing function
                if is_auto_sizing_function(track.max_sizing_function(), container_size) {
                    max_content_maximum_sizing_function_tracks.push(i);
                }
            }

            let item_constraints = self.calculate_item_constraints(&item, dimension);
            if !intrinsic_minimum_sizing_function_tracks.is_empty() {
                let min_contribution = if sizing_mode == SizingMode::MaxContent {
                    limited_min_content_contribution(self, &item, dimension, &item_constraints)
                } else {
                    minimum_contribution(self, &item, dimension, &item_constraints)
                };
                items_for_intrinsic_min.push(ItemSizeContribution {
                    item: index,
                    affected_tracks: intrinsic_minimum_sizing_function_tracks,
                    size_contribution: min_contribution,
                });
            }

            if !intrinsic_maximum_sizing_function_tracks.is_empty() {
                let min_content_contrib =
                    min_content_contribution(self, &item, dimension, &item_constraints);
                items_for_intrinsic_max.push(ItemSizeContribution {
                    item: index,
                    affected_tracks: intrinsic_maximum_sizing_function_tracks,
                    size_contribution: min_content_contrib,
                });
            }

            if !max_content_maximum_sizing_function_tracks.is_empty() {
                let max_content_contrib =
                    max_content_contribution(self, &item, dimension, &item_constraints);
                items_for_max_content_max.push(ItemSizeContribution {
                    item: index,
                    affected_tracks: max_content_maximum_sizing_function_tracks,
                    size_contribution: max_content_contrib,
                });
            }
        }

        // Process last span
        self.distribute_space_to_tracks_for_items_with_the_same_span(
            dimension,
            &mut items_for_intrinsic_min,
            &mut items_for_intrinsic_max,
            &mut items_for_max_content_max,
        );
    }

    fn distribute_space_to_tracks_for_items_with_the_same_span(
        &mut self,
        dimension: Dimension,
        items_for_intrinsic_min: &mut Vec<ItemSizeContribution>,
        items_for_intrinsic_max: &mut Vec<ItemSizeContribution>,
        items_for_max_content_max: &mut Vec<ItemSizeContribution>,
    ) {
        // Step 1: For intrinsic minimums
        if !items_for_intrinsic_min.is_empty() {
            self.distribute_extra_space_across_spanned_tracks(
                dimension,
                items_for_intrinsic_min,
                AffectedSize::BaseSize,
            );
            items_for_intrinsic_min.clear();
        }

        // Step 2 and Step 3 are skipped since we're not supporting min-content
        // and max-content yet

        // Step 4: If at this point any track's growth limit is now less than its
        // base size, increase its growth limit to match its base size
        let tracks = if dimension == Dimension::Width {
            &mut self.column_tracks
        } else {
            &mut self.row_tracks
        };
        for track in tracks.iter_mut() {
            if track.growth_limit < track.base_size {
                track.growth_limit = track.base_size;
            }

            // https://www.w3.org/TR/css-grid-1/#infinitely-growable
            // reset infinitely growable flag for each track
            // This flag gets set in Step 5 and used in Step 6, so we need to reset
            // it before running Step 5.
            track.infinitely_growable = false;
        }

        // Step 5: For intrinsic maximums
        if !items_for_intrinsic_max.is_empty() {
            self.distribute_extra_space_across_spanned_tracks(
                dimension,
                items_for_intrinsic_max,
                AffectedSize::GrowthLimit,
            );
            items_for_intrinsic_max.clear();
        }

        // Step 6: For max-content maximums
        if !items_for_max_content_max.is_empty() {
            self.distribute_extra_space_across_spanned_tracks(
                dimension,
                items_for_max_content_max,
                AffectedSize::GrowthLimit,
            );
            items_for_max_content_max.clear();
        }
    }

    // https://www.w3.org/TR/css-grid-1/#algo-spanning-flex-items
    fn accomodate_spanning_items_crossing_flexible_tracks(&mut self, dimension: Dimension) {
        if !self.has_flexible_tracks {
            return;
        }
        let sizing_mode = self.sizing_mode(dimension);

        let mut items_spanning_flexible: Vec<ItemSizeContribution> = Vec::new();

        for index in 0..self.grid_items.len() {
            let item = self.grid_items[index].clone();
            if !item.crosses_flexible_track(dimension) {
                continue;
            }

            let (start, end) = span_indices(&item, dimension);
            let mut flexible_tracks: Vec<usize> = Vec::new();

            let tracks = self.tracks(dimension);
            for i in start..end.min(tracks.len()) {
                if is_flexible_sizing_function(tracks[i].max_sizing_function()) {
                    flexible_tracks.push(i);
                }
            }

            if !flexible_tracks.is_empty() {
                let item_constraints = self.calculate_item_constraints(&item, dimension);
                let min_contribution = if sizing_mode == SizingMode::MaxContent {
                    limited_min_content_contribution(self, &item, dimension, &item_constraints)
                } else {
                    minimum_contribution(self, &item, dimension, &item_constraints)
                };

                items_spanning_flexible.push(ItemSizeContribution {
                    item: index,
                    affected_tracks: flexible_tracks,
                    size_contribution: min_contribution,
                });
            }
        }

        if !items_spanning_flexible.is_empty() {
            self.distribute_space_to_flexible_tracks_for_items(dimension, &items_spanning_flexible);
        }
    }

    // https://www.w3.org/TR/css-grid-1/#extra-space
    fn distribute_extra_space_across_spanned_tracks(
        &mut self,
        dimension: Dimension,
        grid_item_size_contributions: &[ItemSizeContribution],
        affected_size_type: AffectedSize,
    ) {
        let container_size = self.container_size(dimension);
        let gap = self.style_gap(dimension, container_size);

        let mut tracks: Vec<GridTrack> = std::mem::take(if dimension == Dimension::Width {
            &mut self.column_tracks
        } else {
            &mut self.row_tracks
        });

        let mut planned_increase: HashMap<usize, f32> = HashMap::new();
        planned_increase.reserve(grid_item_size_contributions.len());

        // 1. Maintain separately for each affected track a planned increase,
        // initially set to 0. (This prevents the size increases from becoming
        // order-dependent.)
        for item_size_contribution in grid_item_size_contributions {
            for track in &item_size_contribution.affected_tracks {
                planned_increase.insert(*track, 0.0);
            }
        }

        // 2. For each accommodated item, considering only tracks the item spans:
        for item_size_contribution in grid_item_size_contributions {
            let mut item_incurred_increase: HashMap<usize, f32> = HashMap::new();
            item_incurred_increase.reserve(item_size_contribution.affected_tracks.len());
            for track in &item_size_contribution.affected_tracks {
                item_incurred_increase.insert(*track, 0.0);
            }

            // 2.1 Find the space to distribute
            let item = &self.grid_items[item_size_contribution.item];
            let (start, end) = span_indices(item, dimension);
            let mut total_spanned_tracks_size = 0.0f32;
            for i in start..end.min(tracks.len()) {
                let track = &tracks[i];
                if affected_size_type == AffectedSize::BaseSize {
                    total_spanned_tracks_size += track.base_size;
                } else {
                    // For infinite growth limits, substitute the track's base size
                    total_spanned_tracks_size += if track.growth_limit == f32::INFINITY {
                        track.base_size
                    } else {
                        track.growth_limit
                    };
                }
                if i < end - 1 {
                    // gaps are treated as tracks of fixed size. Item can span over gaps.
                    total_spanned_tracks_size += gap;
                }
            }

            let mut space_to_distribute =
                0.0f32.max(item_size_contribution.size_contribution - total_spanned_tracks_size);
            let mut frozen_tracks: HashSet<usize> = HashSet::new();
            frozen_tracks.reserve(item_size_contribution.affected_tracks.len());

            // 2.2. Distribute space up to limits
            while frozen_tracks.len() < item_size_contribution.affected_tracks.len()
                && space_to_distribute > 0.0
                && !inexact_equals(space_to_distribute, 0.0)
            {
                let unfrozen_track_count =
                    item_size_contribution.affected_tracks.len() - frozen_tracks.len();
                let distribution_per_track = space_to_distribute / unfrozen_track_count as f32;

                for track_index in &item_size_contribution.affected_tracks {
                    if frozen_tracks.contains(track_index) {
                        continue;
                    }

                    let mut limit: f32;
                    let affected_size: f32;

                    if affected_size_type == AffectedSize::BaseSize {
                        affected_size = tracks[*track_index].base_size;
                        limit = tracks[*track_index].growth_limit;
                    } else {
                        affected_size = tracks[*track_index].growth_limit;
                        limit = f32::INFINITY;
                        if tracks[*track_index].growth_limit != f32::INFINITY
                            && !tracks[*track_index].infinitely_growable
                        {
                            limit = tracks[*track_index].growth_limit;
                        }

                        // If the affected size was a growth limit and the track is not
                        // marked infinitely growable, then each item-incurred increase will
                        // be zero.
                        if !tracks[*track_index].infinitely_growable {
                            frozen_tracks.insert(*track_index);
                            continue;
                        }
                    }

                    let incurred = *item_incurred_increase.get(track_index).unwrap();
                    if affected_size + distribution_per_track + incurred > limit {
                        frozen_tracks.insert(*track_index);
                        let increase = limit - affected_size - incurred;
                        *item_incurred_increase.get_mut(track_index).unwrap() += increase;
                        space_to_distribute -= increase;
                    } else {
                        *item_incurred_increase.get_mut(track_index).unwrap() +=
                            distribution_per_track;
                        space_to_distribute -= distribution_per_track;
                    }
                }
            }

            // 2.3. Distribute space to non-affected tracks:
            // Currently, browsers do not implement this step.
            // https://github.com/w3c/csswg-drafts/issues/3648

            // 2.4. Distribute space beyond limits
            if space_to_distribute > 0.0 && !inexact_equals(space_to_distribute, 0.0) {
                let mut tracks_to_grow_beyond_limits: Vec<usize> = Vec::new();
                for track_index in &item_size_contribution.affected_tracks {
                    if is_intrinsic_sizing_function(
                        tracks[*track_index].max_sizing_function(),
                        container_size,
                    ) {
                        tracks_to_grow_beyond_limits.push(*track_index);
                    }
                }

                // if there are no such tracks, then all affected tracks.
                if affected_size_type == AffectedSize::BaseSize
                    && tracks_to_grow_beyond_limits.is_empty()
                {
                    tracks_to_grow_beyond_limits = item_size_contribution.affected_tracks.clone();
                }

                while space_to_distribute > 0.0
                    && !inexact_equals(space_to_distribute, 0.0)
                    && !tracks_to_grow_beyond_limits.is_empty()
                {
                    let unfrozen_track_count = tracks_to_grow_beyond_limits.len();
                    let distribution_per_track = space_to_distribute / unfrozen_track_count as f32;
                    for track_index in &tracks_to_grow_beyond_limits {
                        *item_incurred_increase.get_mut(track_index).unwrap() +=
                            distribution_per_track;
                        space_to_distribute -= distribution_per_track;
                    }
                }
            }

            // 2.5. For each affected track, if the track's item-incurred increase is
            // larger than the track's planned increase set the track's planned
            // increase to that value.
            for track_index in &item_size_contribution.affected_tracks {
                let incurred = *item_incurred_increase.get(track_index).unwrap();
                let planned = planned_increase.get_mut(track_index).unwrap();
                if incurred > *planned {
                    *planned = incurred;
                }
            }
        }

        // 3. Update the tracks affected sizes
        for (track_index, increase) in &planned_increase {
            if affected_size_type == AffectedSize::BaseSize {
                tracks[*track_index].base_size += increase;
            } else if tracks[*track_index].growth_limit == f32::INFINITY {
                tracks[*track_index].growth_limit = tracks[*track_index].base_size + increase;
                tracks[*track_index].infinitely_growable = true;
            } else {
                tracks[*track_index].growth_limit += increase;
            }
        }

        if dimension == Dimension::Width {
            self.column_tracks = tracks;
        } else {
            self.row_tracks = tracks;
        }
    }

    // https://www.w3.org/TR/css-grid-1/#extra-space
    // Similar to distribute extra space for content sized tracks, but distributes
    // space considering flex factors.
    fn distribute_space_to_flexible_tracks_for_items(
        &mut self,
        dimension: Dimension,
        grid_item_size_contributions: &[ItemSizeContribution],
    ) {
        let container_size = self.container_size(dimension);
        let gap = self.style_gap(dimension, container_size);

        let mut tracks: Vec<GridTrack> = std::mem::take(if dimension == Dimension::Width {
            &mut self.column_tracks
        } else {
            &mut self.row_tracks
        });

        // Step 1: Maintain planned increase for each affected track
        let mut planned_increase: HashMap<usize, f32> = HashMap::new();
        for item_size_contribution in grid_item_size_contributions {
            for track in &item_size_contribution.affected_tracks {
                planned_increase.insert(*track, 0.0);
            }
        }

        // Step 2: For each item
        for item_size_contribution in grid_item_size_contributions {
            let mut item_incurred_increase: HashMap<usize, f32> = HashMap::new();
            for track in &item_size_contribution.affected_tracks {
                item_incurred_increase.insert(*track, 0.0);
            }

            // 2.1 Find space to distribute
            let item = &self.grid_items[item_size_contribution.item];
            let (start, end) = span_indices(item, dimension);
            let mut total_spanned_tracks_size = 0.0f32;
            for i in start..end.min(tracks.len()) {
                total_spanned_tracks_size += tracks[i].base_size;
                if i < end - 1 {
                    // gaps are treated as tracks of fixed size. Item can span over gaps.
                    total_spanned_tracks_size += gap;
                }
            }

            let space_to_distribute =
                0.0f32.max(item_size_contribution.size_contribution - total_spanned_tracks_size);

            let mut sum_of_flex_factors = 0.0f32;
            for track in &item_size_contribution.affected_tracks {
                sum_of_flex_factors += tracks[*track].max_sizing_function().value().unwrap();
            }

            if sum_of_flex_factors > 0.0 {
                // Distribute space by flex ratios (normalized)
                for track in &item_size_contribution.affected_tracks {
                    let flex_factor = tracks[*track].max_sizing_function().value().unwrap();
                    let increase = space_to_distribute * flex_factor / sum_of_flex_factors;
                    *item_incurred_increase.get_mut(track).unwrap() += increase;
                }
            } else {
                // All flex factors are zero, distribute equally
                let equal_share =
                    space_to_distribute / item_size_contribution.affected_tracks.len() as f32;
                for track in &item_size_contribution.affected_tracks {
                    *item_incurred_increase.get_mut(track).unwrap() += equal_share;
                }
            }

            for track in &item_size_contribution.affected_tracks {
                let incurred = *item_incurred_increase.get(track).unwrap();
                let planned = planned_increase.get_mut(track).unwrap();
                if incurred > *planned {
                    *planned = incurred;
                }
            }
        }

        // Step 3: Update the tracks' affected sizes by adding in the planned
        // increase
        for (track_index, increase) in &planned_increase {
            tracks[*track_index].base_size += increase;
        }

        if dimension == Dimension::Width {
            self.column_tracks = tracks;
        } else {
            self.row_tracks = tracks;
        }
    }

    // 11.6. Maximize Tracks
    // https://www.w3.org/TR/css-grid-1/#algo-grow-tracks
    fn maximize_track_sizes(&mut self, dimension: Dimension) {
        // Fast path - if tracks are fixed-sized, skip below steps
        if self.has_only_fixed_tracks {
            return;
        }

        let container_size = self.container_size(dimension);

        // Save original base sizes before maximization
        let tracks = self.tracks(dimension);
        let original_base_sizes: Vec<f32> = tracks.iter().map(|t| t.base_size).collect();

        // First attempt with the original container inner size
        self.distribute_free_space_to_tracks(dimension, container_size);

        // Check if this would cause the grid to be larger than the grid container's
        // inner size as limited by its max-width/height
        let total_grid_size = self.get_total_base_size(dimension);

        // Get the max constraint for this dimension
        let padding_and_border = if dimension == Dimension::Width {
            padding_and_border_for_axis(
                self.tree,
                self.node,
                FlexDirection::Row,
                self.direction,
                self.owner_width,
            )
        } else {
            padding_and_border_for_axis(
                self.tree,
                self.node,
                FlexDirection::Column,
                self.direction,
                self.owner_width,
            )
        };

        let max_container_border_box_size =
            self.tree.style(self.node).unwrap().resolved_max_dimension(
                self.direction,
                dimension,
                if dimension == Dimension::Width {
                    self.owner_width
                } else {
                    self.owner_height
                },
                self.owner_width,
            );

        let max_container_inner_size = if max_container_border_box_size.is_defined() {
            max_container_border_box_size.unwrap() - padding_and_border
        } else {
            f32::NAN
        };

        if is_defined(max_container_inner_size) && total_grid_size > max_container_inner_size {
            // Redo this step, treating the available grid space as equal to the
            // grid container's inner size when it's sized to its max-width/height
            // Reset base sizes to their values before this maximize step
            let tracks = if dimension == Dimension::Width {
                &mut self.column_tracks
            } else {
                &mut self.row_tracks
            };
            for (i, track) in tracks.iter_mut().enumerate() {
                track.base_size = original_base_sizes[i];
            }

            self.distribute_free_space_to_tracks(dimension, max_container_inner_size);
        }
    }

    // Distribute space in maximizeTrackSizes step
    // https://www.w3.org/TR/css-grid-1/#algo-grow-tracks
    fn distribute_free_space_to_tracks(
        &mut self,
        dimension: Dimension,
        target_available_size: f32,
    ) {
        let sizing_mode = self.sizing_mode(dimension);
        let mut free_space = 0.0f32;
        if is_defined(target_available_size) {
            let total_base_size = self.get_total_base_size(dimension);
            free_space = 0.0f32.max(target_available_size - total_base_size);
        }

        // For the purpose of this step: if sizing the grid container under a
        // max-content constraint, the free space is infinite; if sizing under a
        // min-content constraint, the free space is zero.
        if sizing_mode == SizingMode::MaxContent {
            free_space = f32::INFINITY;
        }

        // If the free space is positive, distribute it equally to the base sizes of
        // all tracks, freezing tracks as they reach their growth limits (and
        // continuing to grow the unfrozen tracks as needed).
        if free_space > 0.0 && !inexact_equals(free_space, 0.0) {
            let tracks = if dimension == Dimension::Width {
                &mut self.column_tracks
            } else {
                &mut self.row_tracks
            };
            // growth limit will not be Infinite in maximizeTrackSizes step since we
            // had set Infinite growth limit to base size in
            // resolveIntrinsicTrackSizes's last step -
            // https://www.w3.org/TR/css-grid-1/#algo-finite-growth
            if free_space == f32::INFINITY {
                for track in tracks.iter_mut() {
                    track.base_size = track.growth_limit;
                }
            } else {
                let mut frozen_tracks: HashSet<usize> = HashSet::new();
                frozen_tracks.reserve(tracks.len());
                let mut extra_space = free_space;

                while frozen_tracks.len() < tracks.len()
                    && extra_space > 0.0
                    && !inexact_equals(extra_space, 0.0)
                {
                    let unfrozen_track_count = tracks.len() - frozen_tracks.len();
                    let distribution_per_track = extra_space / unfrozen_track_count as f32;

                    for index in 0..tracks.len() {
                        if frozen_tracks.contains(&index) {
                            continue;
                        }

                        // Check if adding this distribution would exceed the growth limit
                        if tracks[index].base_size + distribution_per_track
                            > tracks[index].growth_limit
                        {
                            let increase =
                                0.0f32.max(tracks[index].growth_limit - tracks[index].base_size);
                            tracks[index].base_size += increase;
                            extra_space -= increase;
                            frozen_tracks.insert(index);
                        } else {
                            tracks[index].base_size += distribution_per_track;
                            extra_space -= distribution_per_track;
                        }
                    }
                }
            }
        }
    }

    // 11.7. Expand Flexible Tracks
    // https://www.w3.org/TR/css-grid-1/#algo-flex-tracks
    fn expand_flexible_tracks(&mut self, dimension: Dimension) {
        if !self.has_flexible_tracks {
            return;
        }

        let container_size = self.container_size(dimension);
        let gap = self.style_gap(dimension, container_size);

        let free_space = self.calculate_free_space(dimension);

        let mut flex_fraction = 0.0f32;
        // If the free space is zero or if sizing the grid container under a
        // min-content constraint:
        if inexact_equals(free_space, 0.0) {
            flex_fraction = 0.0;
        }
        // Otherwise, if the free space is a definite length:
        // The used flex fraction is the result of finding the size of an fr using
        // all of the grid tracks and a space to fill of the available grid space.
        else if is_defined(free_space) {
            let track_count = self.tracks(dimension).len();
            flex_fraction =
                self.find_fr_size(dimension, 0, track_count, container_size, &HashSet::new());
        }
        // Otherwise, if the free space is an indefinite length:
        // The used flex fraction is the maximum of:
        // For each flexible track, if the flexible track's flex factor is greater
        // than one, the result of dividing the track's base size by its flex
        // factor; otherwise, the track's base size. For each grid item that crosses
        // a flexible track, the result of finding the size of an fr using all the
        // grid tracks that the item crosses and a space to fill of the item’s
        // max-content contribution.
        else {
            for track in self.tracks(dimension) {
                if is_flexible_sizing_function(track.max_sizing_function())
                    && track.max_sizing_function().value().is_defined()
                {
                    let flex_factor = track.max_sizing_function().value().unwrap();
                    if flex_factor > 1.0 {
                        flex_fraction = flex_fraction.max(track.base_size / flex_factor);
                    } else {
                        flex_fraction = flex_fraction.max(track.base_size);
                    }
                }
            }

            for index in 0..self.grid_items.len() {
                let item = self.grid_items[index].clone();
                if !item.crosses_flexible_track(dimension) {
                    continue;
                }
                let item_constraints = self.calculate_item_constraints(&item, dimension);
                let item_max_content_contribution =
                    max_content_contribution(self, &item, dimension, &item_constraints);
                let (start_index, end_index) = span_indices(&item, dimension);
                flex_fraction = flex_fraction.max(self.find_fr_size(
                    dimension,
                    start_index,
                    end_index,
                    item_max_content_contribution,
                    &HashSet::new(),
                ));
            }
        }

        // If using this flex fraction would cause the grid to be smaller than the
        // grid container's min-width/height (or larger than the grid container's
        // max-width/height), then redo this step, treating the free space as
        // definite and the available grid space as equal to the grid container's
        // inner size when it's sized to its min-width/height (max-width/height).

        // Calculate what the grid size would be with this flex fraction
        let mut new_total_size = 0.0f32;
        let track_count = self.tracks(dimension).len();
        for i in 0..track_count {
            let track = &self.tracks(dimension)[i];
            if is_flexible_sizing_function(track.max_sizing_function())
                && track.max_sizing_function().value().is_defined()
            {
                let flex_factor = track.max_sizing_function().value().unwrap();
                new_total_size += track.base_size.max(flex_fraction * flex_factor);
            } else {
                new_total_size += track.base_size;
            }
            if i < track_count - 1 {
                new_total_size += gap;
            }
        }

        // Check min constraint for this dimension
        let padding_and_border = if dimension == Dimension::Width {
            padding_and_border_for_axis(
                self.tree,
                self.node,
                FlexDirection::Row,
                self.direction,
                self.owner_width,
            )
        } else {
            padding_and_border_for_axis(
                self.tree,
                self.node,
                FlexDirection::Column,
                self.direction,
                self.owner_width,
            )
        };
        let min_container_outer = self.tree.style(self.node).unwrap().resolved_min_dimension(
            self.direction,
            dimension,
            if dimension == Dimension::Width {
                self.owner_width
            } else {
                self.owner_height
            },
            self.owner_width,
        );
        let min_container_size = if min_container_outer.is_defined() {
            min_container_outer.unwrap() - padding_and_border
        } else {
            f32::NAN
        };

        if is_defined(min_container_size) && new_total_size < min_container_size {
            // Redo with min constraint
            flex_fraction = self.find_fr_size(
                dimension,
                0,
                track_count,
                min_container_size,
                &HashSet::new(),
            );
        }

        // Get the max constraint for this dimension
        let max_container_outer = self.tree.style(self.node).unwrap().resolved_max_dimension(
            self.direction,
            dimension,
            if dimension == Dimension::Width {
                self.owner_width
            } else {
                self.owner_height
            },
            self.owner_width,
        );

        let max_container_size = if max_container_outer.is_defined() {
            max_container_outer.unwrap() - padding_and_border
        } else {
            f32::NAN
        };

        if is_defined(max_container_size) && new_total_size > max_container_size {
            // Redo with max constraint
            flex_fraction = self.find_fr_size(
                dimension,
                0,
                track_count,
                max_container_size,
                &HashSet::new(),
            );
        }

        // For each flexible track, if the product of the used flex fraction and the
        // track's flex factor is greater than the track's base size, set its base
        // size to that product.
        let tracks = if dimension == Dimension::Width {
            &mut self.column_tracks
        } else {
            &mut self.row_tracks
        };
        for track in tracks.iter_mut() {
            if is_flexible_sizing_function(track.max_sizing_function())
                && track.max_sizing_function().value().is_defined()
            {
                let flex_factor = track.max_sizing_function().value().unwrap();
                let new_size = flex_fraction * flex_factor;
                if new_size > track.base_size {
                    track.base_size = new_size;
                }
            }
        }
    }

    // 11.7.1. Find the Size of an fr
    // https://www.w3.org/TR/css-grid-1/#algo-find-fr-size
    fn find_fr_size(
        &self,
        dimension: Dimension,
        start_index: usize,
        end_index: usize,
        space_to_fill: f32,
        non_flexible_tracks: &HashSet<usize>,
    ) -> f32 {
        let container_size = self.container_size(dimension);
        let gap = self.style_gap(dimension, container_size);
        let mut leftover_space = space_to_fill;
        let mut flex_factor_sum = 0.0f32;
        let mut flexible_tracks: Vec<usize> = Vec::new();
        let tracks = self.tracks(dimension);

        for i in start_index..end_index {
            let track = &tracks[i];
            // Let leftover space be the space to fill minus the base sizes of the
            // non-flexible grid tracks.
            if i < end_index - 1 {
                // gap is treated as a non-flexible track
                leftover_space -= gap;
            }

            if !is_flexible_sizing_function(track.max_sizing_function())
                || non_flexible_tracks.contains(&i)
            {
                leftover_space -= track.base_size;
            }
            // Let flex factor sum be the sum of the flex factors of the flexible
            // tracks.
            else if track.max_sizing_function().is_stretch()
                && track.max_sizing_function().value().is_defined()
            {
                flex_factor_sum += track.max_sizing_function().value().unwrap();
                flexible_tracks.push(i);
            }
        }

        // If this value is less than 1, set it to 1 instead.
        if flex_factor_sum < 1.0 {
            flex_factor_sum = 1.0;
        }

        // Let the hypothetical fr size be the leftover space divided by the flex
        // factor sum.
        let hypothetical_fr_size = leftover_space / flex_factor_sum;
        // If the product of the hypothetical fr size and a flexible track's flex
        // factor is less than the track's base size, restart this algorithm
        // treating all such tracks as inflexible.
        let mut inflexible_tracks: HashSet<usize> = HashSet::new();
        for track_index in &flexible_tracks {
            let track = &tracks[*track_index];
            if track.max_sizing_function().is_stretch()
                && track.max_sizing_function().value().is_defined()
            {
                let flex_factor = track.max_sizing_function().value().unwrap();
                if hypothetical_fr_size * flex_factor < track.base_size {
                    inflexible_tracks.insert(*track_index);
                }
            }
        }

        // restart this algorithm treating all such tracks as inflexible.
        if !inflexible_tracks.is_empty() {
            inflexible_tracks.extend(non_flexible_tracks.iter().copied());
            return self.find_fr_size(
                dimension,
                start_index,
                end_index,
                space_to_fill,
                &inflexible_tracks,
            );
        }

        hypothetical_fr_size
    }

    // 11.8. Stretch auto Tracks
    // https://www.w3.org/TR/css-grid-1/#algo-stretch
    fn stretch_auto_tracks(&mut self, dimension: Dimension) {
        // Fast path - if tracks are fixed-sized, skip below steps
        if self.has_only_fixed_tracks {
            return;
        }

        let container_size = self.container_size(dimension);

        // When the content-distribution property of the grid container is normal or
        // stretch in this axis, this step expands tracks that have an auto max
        // track sizing function by dividing any remaining positive, definite free
        // space equally amongst them. If the free space is indefinite, but the grid
        // container has a definite min-width/height, use that size to calculate the
        // free space for this step instead.
        let should_stretch = if dimension == Dimension::Width {
            self.tree.style(self.node).unwrap().justify_content() == Justify::Stretch
        } else {
            self.tree.style(self.node).unwrap().align_content() == Align::Stretch
        };

        if should_stretch {
            // Count only auto tracks for distribution
            let mut auto_tracks: Vec<usize> = Vec::new();
            {
                let tracks = self.tracks(dimension);
                for (index, track) in tracks.iter().enumerate() {
                    if is_auto_sizing_function(track.max_sizing_function(), container_size) {
                        auto_tracks.push(index);
                    }
                }
            }

            if auto_tracks.is_empty() {
                return;
            }

            let mut free_space = self.calculate_free_space(dimension);

            // If the free space is indefinite, but the grid container has a definite
            // min-width/height, use that size to calculate the free space for this
            // step instead.
            if !is_defined(free_space) {
                let padding_and_border = if dimension == Dimension::Width {
                    padding_and_border_for_axis(
                        self.tree,
                        self.node,
                        FlexDirection::Row,
                        self.direction,
                        self.owner_width,
                    )
                } else {
                    padding_and_border_for_axis(
                        self.tree,
                        self.node,
                        FlexDirection::Column,
                        self.direction,
                        self.owner_width,
                    )
                };

                let min_container_border_box_size =
                    self.tree.style(self.node).unwrap().resolved_min_dimension(
                        self.direction,
                        dimension,
                        if dimension == Dimension::Width {
                            self.owner_width
                        } else {
                            self.owner_height
                        },
                        self.owner_width,
                    );
                let min_container_inner_size = if min_container_border_box_size.is_defined() {
                    min_container_border_box_size.unwrap() - padding_and_border
                } else {
                    f32::NAN
                };

                if is_defined(min_container_inner_size) {
                    let total_base_size = self.get_total_base_size(dimension);
                    free_space = 0.0f32.max(min_container_inner_size - total_base_size);
                }
            }

            if is_defined(free_space) && free_space > 0.0 && !inexact_equals(free_space, 0.0) {
                // Divide free space equally among auto tracks only
                let free_space_per_auto_track = free_space / auto_tracks.len() as f32;
                let tracks = if dimension == Dimension::Width {
                    &mut self.column_tracks
                } else {
                    &mut self.row_tracks
                };
                for index in auto_tracks {
                    tracks[index].base_size += free_space_per_auto_track;
                }
            }
        }
    }

    // https://www.w3.org/TR/css-grid-1/#free-space
    fn calculate_free_space(&self, dimension: Dimension) -> f32 {
        let mut free_space = f32::NAN;
        let container_size = self.container_size(dimension);
        if is_defined(container_size) {
            let total_base_size = self.get_total_base_size(dimension);
            free_space = 0.0f32.max(container_size - total_base_size);
        }

        free_space
    }

    fn measure_item(
        &mut self,
        item: &GridItem,
        dimension: Dimension,
        constraints: &ItemConstraint,
    ) -> f32 {
        let layout_direction = self.tree.layout(self.node).unwrap().direction();
        calculate_layout_internal(
            self.tree,
            item.node,
            constraints.width,
            constraints.height,
            layout_direction,
            constraints.width_sizing_mode,
            constraints.height_sizing_mode,
            constraints.containing_block_width,
            constraints.containing_block_height,
            false,
            self.depth + 1,
            self.generation_count,
        );

        self.tree
            .layout(item.node)
            .unwrap()
            .measured_dimension(dimension)
    }

    // There are 4 size contribution types used for intrinsic track sizing
    // 1. minContentContribution - item's min-content size + margins
    // 2. maxContentContribution - item's max-content size + margins
    // 3. minimumContribution - smallest outer size
    // 4. limitedMinContentContribution - min-content clamped by fixed track
    // limits

    // TODO: Yoga does not support min-content constraint yet so we use the
    // max-content size contributions here
    fn min_content_contribution(
        &mut self,
        item: &GridItem,
        dimension: Dimension,
        item_constraints: &ItemConstraint,
    ) -> f32 {
        let margin_for_axis = self.tree.style(item.node).unwrap().compute_margin_for_axis(
            if dimension == Dimension::Width {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            },
            item_constraints.containing_block_width,
        );

        let mut contribution =
            self.measure_item(item, dimension, item_constraints) + margin_for_axis;

        if dimension == Dimension::Height {
            contribution += item.baseline_shim;
        }
        contribution
    }

    fn max_content_contribution(
        &mut self,
        item: &GridItem,
        dimension: Dimension,
        item_constraints: &ItemConstraint,
    ) -> f32 {
        let margin_for_axis = self.tree.style(item.node).unwrap().compute_margin_for_axis(
            if dimension == Dimension::Width {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            },
            item_constraints.containing_block_width,
        );

        let mut contribution =
            self.measure_item(item, dimension, item_constraints) + margin_for_axis;

        if dimension == Dimension::Height {
            contribution += item.baseline_shim;
        }
        contribution
    }

    // Minimum contribution: the smallest outer size the item can have
    // https://www.w3.org/TR/css-grid-1/#minimum-contribution
    fn minimum_contribution(
        &mut self,
        item: &GridItem,
        dimension: Dimension,
        item_constraints: &ItemConstraint,
    ) -> f32 {
        let container_size = self.container_size(dimension);
        let containing_block_size = if dimension == Dimension::Width {
            item_constraints.containing_block_width
        } else {
            item_constraints.containing_block_height
        };

        let margin_for_axis = self.tree.style(item.node).unwrap().compute_margin_for_axis(
            if dimension == Dimension::Width {
                FlexDirection::Row
            } else {
                FlexDirection::Column
            },
            item_constraints.containing_block_width,
        );

        let preferred_size = self.tree.style(item.node).unwrap().dimension(dimension);
        let min_size = self.tree.style(item.node).unwrap().min_dimension(dimension);

        let mut contribution: f32;

        // If preferred size is definite (not auto/percent), use min-content
        // contribution
        if !preferred_size.is_auto() && !preferred_size.is_percent() {
            return self.min_content_contribution(item, dimension, item_constraints);
        }

        // If explicit min-size is set, use it
        if min_size.is_defined() && !min_size.is_auto() {
            let resolved_min_size = min_size.resolve(containing_block_size);
            contribution = resolved_min_size.unwrap() + margin_for_axis;
        }
        // Otherwise compute automatic minimum size
        else {
            contribution =
                self.automatic_minimum_size(item, dimension, item_constraints, container_size)
                    + margin_for_axis;
        }

        if dimension == Dimension::Height {
            contribution += item.baseline_shim;
        }
        contribution
    }

    // https://www.w3.org/TR/css-grid-1/#min-size-auto
    fn automatic_minimum_size(
        &mut self,
        item: &GridItem,
        dimension: Dimension,
        item_constraints: &ItemConstraint,
        container_size: f32,
    ) -> f32 {
        let overflow = self.tree.style(item.node).unwrap().overflow();
        let (start_index, end_index) = span_indices(item, dimension);

        // Check its computed overflow is not a scrollable overflow value
        if overflow == Overflow::Scroll || overflow == Overflow::Hidden {
            return 0.0;
        }

        // Check if it spans at least one track in that axis whose min track sizing
        // function is auto
        let mut spans_auto_min_track = false;
        {
            let tracks = self.tracks(dimension);
            for i in start_index..end_index {
                // TODO: check if this should also consider percentage auto behaving
                // tracks
                if tracks[i].min_sizing_function().is_auto() {
                    spans_auto_min_track = true;
                    break;
                }
            }
        }
        if !spans_auto_min_track {
            return 0.0;
        }

        // Check if it spans more than one track in that axis, none of those tracks
        // are flexible
        let spans_multiple_tracks = (end_index - start_index) > 1;
        if spans_multiple_tracks && item.crosses_flexible_track(dimension) {
            return 0.0;
        }

        self.content_based_minimum(item, dimension, item_constraints, container_size)
    }

    // https://www.w3.org/TR/css-grid-1/#content-based-minimum-size
    fn content_based_minimum(
        &mut self,
        item: &GridItem,
        dimension: Dimension,
        item_constraints: &ItemConstraint,
        container_size: f32,
    ) -> f32 {
        let mut result = self.measure_item(item, dimension, item_constraints);
        // Clamp by fixed track limit if all spanned tracks have fixed max sizing
        // function
        let fixed_limit = self.compute_fixed_tracks_limit(item, dimension, container_size);
        if is_defined(fixed_limit) {
            result = result.min(fixed_limit);
        }

        // Clamp by max-size if definite
        let containing_block_size = if dimension == Dimension::Width {
            item_constraints.containing_block_width
        } else {
            item_constraints.containing_block_height
        };
        let max_size = self.tree.style(item.node).unwrap().max_dimension(dimension);
        if max_size.is_defined() {
            let resolved_max_size = max_size.resolve(containing_block_size);
            if resolved_max_size.is_defined() {
                result = result.min(resolved_max_size.unwrap());
            }
        }

        result
    }

    // https://www.w3.org/TR/css-grid-1/#limited-contribution
    fn limited_min_content_contribution(
        &mut self,
        item: &GridItem,
        dimension: Dimension,
        item_constraints: &ItemConstraint,
    ) -> f32 {
        let container_size = self.container_size(dimension);

        let fixed_limit = self.compute_fixed_tracks_limit(item, dimension, container_size);
        let min_content = self.min_content_contribution(item, dimension, item_constraints);
        let minimum = self.minimum_contribution(item, dimension, item_constraints);

        if is_defined(fixed_limit) {
            return min_content.min(fixed_limit).max(minimum);
        }

        min_content.max(minimum)
    }

    fn compute_fixed_tracks_limit(
        &self,
        item: &GridItem,
        dimension: Dimension,
        container_size: f32,
    ) -> f32 {
        let (start_index, end_index) = span_indices(item, dimension);
        let gap = self.style_gap(dimension, container_size);

        let mut limit = 0.0f32;
        let tracks = self.tracks(dimension);
        for i in start_index..end_index {
            if !is_fixed_sizing_function(tracks[i].max_sizing_function(), container_size) {
                return f32::NAN;
            }
            let resolved = tracks[i].max_sizing_function().resolve(container_size);
            if resolved.is_defined() {
                limit += resolved.unwrap();
            }
            if i < end_index - 1 {
                limit += gap;
            }
        }
        limit
    }

    pub fn get_total_base_size(&self, dimension: Dimension) -> f32 {
        let container_size = self.container_size(dimension);
        let tracks = self.tracks(dimension);
        let gap = self.style_gap(dimension, container_size);

        let mut total_base_size = 0.0f32;
        for (i, track) in tracks.iter().enumerate() {
            total_base_size += track.base_size;
            if i < tracks.len() - 1 {
                total_base_size += gap;
            }
        }
        total_base_size
    }

    pub fn has_percentage_tracks(&self, dimension: Dimension) -> bool {
        if dimension == Dimension::Width {
            self.has_percentage_column_tracks
        } else {
            self.has_percentage_row_tracks
        }
    }

    pub fn calculate_content_distribution(
        &self,
        dimension: Dimension,
        free_space: f32,
    ) -> ContentDistribution {
        let num_tracks = if dimension == Dimension::Width {
            self.column_tracks.len() as f32
        } else {
            self.row_tracks.len() as f32
        };
        let container_size = self.container_size(dimension);
        let base_gap = self.style_gap(dimension, container_size);

        let mut result = ContentDistribution {
            start_offset: 0.0,
            between_tracks_offset: 0.0,
            effective_gap: base_gap,
        };

        if inexact_equals(free_space, 0.0) {
            return result;
        }

        if dimension == Dimension::Width {
            let justify_content = if free_space > 0.0 {
                self.tree.style(self.node).unwrap().justify_content()
            } else {
                fallback_alignment_justify(self.tree.style(self.node).unwrap().justify_content())
            };

            match justify_content {
                Justify::Center => {
                    result.start_offset = free_space / 2.0;
                }
                Justify::End => {
                    result.start_offset = free_space;
                }
                Justify::SpaceBetween => {
                    if num_tracks > 1.0 {
                        result.between_tracks_offset = free_space / (num_tracks - 1.0);
                    }
                }
                Justify::SpaceAround => {
                    if num_tracks > 0.0 {
                        result.between_tracks_offset = free_space / num_tracks;
                        result.start_offset = result.between_tracks_offset / 2.0;
                    }
                }
                Justify::SpaceEvenly => {
                    result.between_tracks_offset = free_space / (num_tracks + 1.0);
                    result.start_offset = result.between_tracks_offset;
                }
                _ => {}
            }
        } else {
            let align_content = if free_space > 0.0 {
                self.tree.style(self.node).unwrap().align_content()
            } else {
                fallback_alignment_align(self.tree.style(self.node).unwrap().align_content())
            };
            match align_content {
                Align::Center => {
                    // content center works with negative free space too
                    // refer grid_align_content_center_negative_space_gap fixture
                    result.start_offset = free_space / 2.0;
                }
                Align::End => {
                    result.start_offset = free_space;
                }
                Align::SpaceBetween => {
                    if num_tracks > 1.0 {
                        // negative free space is not distributed with space between,
                        // checkout grid_align_content_space_between_negative_space_gap
                        // fixture
                        result.between_tracks_offset = 0.0f32.max(free_space / (num_tracks - 1.0));
                    }
                }
                Align::SpaceAround => {
                    if num_tracks > 0.0 {
                        result.between_tracks_offset = free_space / num_tracks;
                        result.start_offset = result.between_tracks_offset / 2.0;
                    }
                }
                Align::SpaceEvenly => {
                    result.between_tracks_offset = free_space / (num_tracks + 1.0);
                    result.start_offset = result.between_tracks_offset;
                }
                _ => {}
            }
        }

        result.effective_gap = base_gap + result.between_tracks_offset;
        result
    }

    fn calculate_item_constraints(&self, item: &GridItem, dimension: Dimension) -> ItemConstraint {
        let mut containing_block_width = f32::NAN;
        let mut containing_block_height = f32::NAN;
        if dimension == Dimension::Width {
            containing_block_height = match &self.cross_dimension_estimator {
                Some(estimator) => estimator(item),
                None => f32::NAN,
            };
        } else {
            containing_block_width = match &self.cross_dimension_estimator {
                Some(estimator) => estimator(item),
                None => f32::NAN,
            };
        }

        self.calculate_item_constraints_full(item, containing_block_width, containing_block_height)
    }

    /// `calculateItemConstraints(item, containingBlockWidth, containingBlockHeight)`, the form
    /// `GridLayout.cpp` calls before laying an item out.
    pub fn calculate_item_constraints_for_layout(
        &self,
        item: &GridItem,
        containing_block_width: f32,
        containing_block_height: f32,
    ) -> ItemConstraint {
        self.calculate_item_constraints_full(item, containing_block_width, containing_block_height)
    }

    fn calculate_item_constraints_full(
        &self,
        item: &GridItem,
        containing_block_width: f32,
        containing_block_height: f32,
    ) -> ItemConstraint {
        let mut available_width = f32::NAN;
        let mut available_height = f32::NAN;
        let mut item_width_sizing_mode = SizingMode::MaxContent;
        let mut item_height_sizing_mode = SizingMode::MaxContent;
        let has_definite_width = self
            .tree
            .node(item.node)
            .unwrap()
            .has_definite_length(Dimension::Width, containing_block_width);
        let has_definite_height = self
            .tree
            .node(item.node)
            .unwrap()
            .has_definite_length(Dimension::Height, containing_block_height);

        if is_defined(containing_block_width) {
            item_width_sizing_mode = SizingMode::FitContent;
            available_width = containing_block_width;
        }

        if is_defined(containing_block_height) {
            item_height_sizing_mode = SizingMode::FitContent;
            available_height = containing_block_height;
        }

        let margin_inline = self
            .tree
            .style(item.node)
            .unwrap()
            .compute_margin_for_axis(FlexDirection::Row, containing_block_width);
        if has_definite_width {
            item_width_sizing_mode = SizingMode::StretchFit;
            let mut resolved_width = self
                .tree
                .node(item.node)
                .unwrap()
                .get_resolved_dimension(
                    self.direction,
                    Dimension::Width,
                    containing_block_width,
                    containing_block_width,
                )
                .unwrap();
            resolved_width = bound_axis(
                self.tree,
                item.node,
                FlexDirection::Row,
                self.direction,
                resolved_width,
                containing_block_width,
                containing_block_width,
            );
            available_width = resolved_width + margin_inline;
        }

        let margin_block = self
            .tree
            .style(item.node)
            .unwrap()
            .compute_margin_for_axis(FlexDirection::Column, containing_block_width);
        if has_definite_height {
            item_height_sizing_mode = SizingMode::StretchFit;
            let mut resolved_height = self
                .tree
                .node(item.node)
                .unwrap()
                .get_resolved_dimension(
                    self.direction,
                    Dimension::Height,
                    containing_block_height,
                    containing_block_width,
                )
                .unwrap();
            resolved_height = bound_axis(
                self.tree,
                item.node,
                FlexDirection::Column,
                self.direction,
                resolved_height,
                containing_block_height,
                containing_block_width,
            );
            available_height = resolved_height + margin_block;
        }

        let justify_self = resolve_child_justification(self.tree, self.node, item.node);
        let align_self = resolve_child_alignment(self.tree, self.node, item.node);

        let has_margin_inline_auto = self
            .tree
            .style(item.node)
            .unwrap()
            .inline_start_margin_is_auto(FlexDirection::Row, self.direction)
            || self
                .tree
                .style(item.node)
                .unwrap()
                .inline_end_margin_is_auto(FlexDirection::Row, self.direction);
        let has_margin_block_auto = self
            .tree
            .style(item.node)
            .unwrap()
            .inline_start_margin_is_auto(FlexDirection::Column, self.direction)
            || self
                .tree
                .style(item.node)
                .unwrap()
                .inline_end_margin_is_auto(FlexDirection::Column, self.direction);

        // For stretch-aligned items with a definite containing block size and no
        // auto margins, treat the item as having a definite size in that axis (it
        // will stretch to fill).
        let item_style = self.tree.style(item.node).unwrap();

        if is_defined(containing_block_width)
            && !has_definite_width
            && justify_self == Justify::Stretch
            && !has_margin_inline_auto
        {
            item_width_sizing_mode = SizingMode::StretchFit;
            available_width = containing_block_width;
        }

        if is_defined(containing_block_height)
            && !self
                .tree
                .node(item.node)
                .unwrap()
                .has_definite_length(Dimension::Height, containing_block_height)
            && align_self == Align::Stretch
            && !has_margin_block_auto
        {
            item_height_sizing_mode = SizingMode::StretchFit;
            available_height = containing_block_height;
        }

        if item_style.aspect_ratio().is_defined()
            && !inexact_equals(item_style.aspect_ratio().unwrap(), 0.0)
        {
            let aspect_ratio = item_style.aspect_ratio().unwrap();
            if item_width_sizing_mode == SizingMode::StretchFit
                && item_height_sizing_mode == SizingMode::StretchFit
            {
                if !has_definite_width && !has_definite_height {
                    let mut resolved_width = (available_height - margin_block) * aspect_ratio;
                    resolved_width = bound_axis(
                        self.tree,
                        item.node,
                        FlexDirection::Row,
                        self.direction,
                        resolved_width,
                        containing_block_width,
                        containing_block_width,
                    );
                    available_width = resolved_width + margin_inline;
                }
            } else if item_width_sizing_mode == SizingMode::StretchFit
                && item_height_sizing_mode != SizingMode::StretchFit
            {
                let mut resolved_height = (available_width - margin_inline) / aspect_ratio;
                resolved_height = bound_axis(
                    self.tree,
                    item.node,
                    FlexDirection::Column,
                    self.direction,
                    resolved_height,
                    containing_block_height,
                    containing_block_width,
                );
                available_height = resolved_height + margin_block;
                item_height_sizing_mode = SizingMode::StretchFit;
            } else if item_height_sizing_mode == SizingMode::StretchFit
                && item_width_sizing_mode != SizingMode::StretchFit
            {
                let mut resolved_width = (available_height - margin_block) * aspect_ratio;
                resolved_width = bound_axis(
                    self.tree,
                    item.node,
                    FlexDirection::Row,
                    self.direction,
                    resolved_width,
                    containing_block_width,
                    containing_block_width,
                );
                available_width = resolved_width + margin_inline;
                item_width_sizing_mode = SizingMode::StretchFit;
            }
        }

        let (mode, size) = constrain_max_size_for_mode(
            self.tree,
            item.node,
            self.direction,
            FlexDirection::Row,
            containing_block_width,
            containing_block_width,
            item_width_sizing_mode,
            available_width,
        );
        item_width_sizing_mode = mode;
        available_width = size;
        let (mode, size) = constrain_max_size_for_mode(
            self.tree,
            item.node,
            self.direction,
            FlexDirection::Column,
            containing_block_height,
            containing_block_width,
            item_height_sizing_mode,
            available_height,
        );
        item_height_sizing_mode = mode;
        available_height = size;

        ItemConstraint {
            width: available_width,
            height: available_height,
            width_sizing_mode: item_width_sizing_mode,
            height_sizing_mode: item_height_sizing_mode,
            containing_block_width,
            containing_block_height,
        }
    }

    fn calculate_effective_row_gap_for_estimation(&self) -> f32 {
        let row_gap = self.style_gap(Dimension::Height, self.container_inner_height);

        if !is_defined(self.container_inner_height) {
            return row_gap;
        }

        let mut total_track_size = 0.0f32;
        for track in &self.row_tracks {
            if is_fixed_sizing_function(track.max_sizing_function(), self.container_inner_height) {
                total_track_size += track
                    .max_sizing_function()
                    .resolve(self.container_inner_height)
                    .unwrap();
            } else {
                return row_gap;
            }
        }

        let total_gap_size = if self.row_tracks.len() > 1 {
            row_gap * (self.row_tracks.len() - 1) as f32
        } else {
            0.0
        };
        let free_space = self.container_inner_height - total_track_size - total_gap_size;

        let distribution = self.calculate_content_distribution(Dimension::Height, free_space);

        distribution.effective_gap
    }

    fn calculate_effective_gap_from_base_sizes(&self, dimension: Dimension) -> f32 {
        let container_size = self.container_size(dimension);
        let gap = self.style_gap(dimension, container_size);
        let tracks = self.tracks(dimension);

        if !is_defined(container_size) {
            return gap;
        }

        let mut total_track_size = 0.0f32;
        for track in tracks {
            total_track_size += track.base_size;
        }

        let total_gap_size = if tracks.len() > 1 {
            gap * (tracks.len() - 1) as f32
        } else {
            0.0
        };
        let free_space = container_size - total_track_size - total_gap_size;

        let distribution = self.calculate_content_distribution(dimension, free_space);

        distribution.effective_gap
    }

    fn contributions_changed(
        &mut self,
        dimension: Dimension,
        estimator_before: &CrossDimensionEstimator,
        estimator_after: &CrossDimensionEstimator,
    ) -> bool {
        for index in 0..self.grid_items.len() {
            let item = self.grid_items[index].clone();
            if !item.crosses_intrinsic_track(dimension) {
                continue;
            }

            let cross_dim_before = estimator_before(&item);
            let cross_dim_after = estimator_after(&item);

            // If cross dimension hasn't changed, contribution depending on it won't
            // change
            if inexact_equals(cross_dim_before, cross_dim_after) {
                continue;
            }

            let containing_block_width = if dimension == Dimension::Width {
                f32::NAN
            } else {
                cross_dim_before
            };
            let containing_block_height = if dimension == Dimension::Width {
                cross_dim_before
            } else {
                f32::NAN
            };
            let constraints_before = self.calculate_item_constraints_full(
                &item,
                containing_block_width,
                containing_block_height,
            );
            let contribution_before =
                self.min_content_contribution(&item, dimension, &constraints_before);

            let containing_block_width = if dimension == Dimension::Width {
                f32::NAN
            } else {
                cross_dim_after
            };
            let containing_block_height = if dimension == Dimension::Width {
                cross_dim_after
            } else {
                f32::NAN
            };
            let constraints_after = self.calculate_item_constraints_full(
                &item,
                containing_block_width,
                containing_block_height,
            );
            let contribution_after =
                self.min_content_contribution(&item, dimension, &constraints_after);

            if !inexact_equals(contribution_before, contribution_after) {
                return true;
            }
        }
        false
    }

    fn item_size_depends_on_intrinsic_tracks(&self, item: &GridItem) -> bool {
        let height_style = self
            .tree
            .style(item.node)
            .unwrap()
            .dimension(Dimension::Height);
        if height_style.is_percent() {
            for i in item.row_start..item.row_end.min(self.row_tracks.len()) {
                if is_intrinsic_sizing_function(
                    self.row_tracks[i].min_sizing_function(),
                    self.container_inner_height,
                ) || is_intrinsic_sizing_function(
                    self.row_tracks[i].max_sizing_function(),
                    self.container_inner_height,
                ) {
                    return true;
                }
            }
        }
        false
    }

    fn compute_item_track_crossing_flags(&mut self) {
        let column_tracks = &self.column_tracks;
        let row_tracks = &self.row_tracks;
        let (container_inner_width, container_inner_height) =
            (self.container_inner_width, self.container_inner_height);
        for item in &mut self.grid_items {
            item.crosses_flexible_column = false;
            item.crosses_intrinsic_column = false;
            item.crosses_flexible_row = false;
            item.crosses_intrinsic_row = false;

            for i in item.column_start..item.column_end {
                if is_flexible_sizing_function(column_tracks[i].max_sizing_function()) {
                    item.crosses_flexible_column = true;
                } else if is_intrinsic_sizing_function(
                    column_tracks[i].max_sizing_function(),
                    container_inner_width,
                ) {
                    item.crosses_intrinsic_column = true;
                }
                if is_intrinsic_sizing_function(
                    column_tracks[i].min_sizing_function(),
                    container_inner_width,
                ) {
                    item.crosses_intrinsic_column = true;
                }
            }

            for i in item.row_start..item.row_end {
                if is_flexible_sizing_function(row_tracks[i].max_sizing_function()) {
                    item.crosses_flexible_row = true;
                } else if is_intrinsic_sizing_function(
                    row_tracks[i].max_sizing_function(),
                    container_inner_height,
                ) {
                    item.crosses_intrinsic_row = true;
                }
                if is_intrinsic_sizing_function(
                    row_tracks[i].min_sizing_function(),
                    container_inner_height,
                ) {
                    item.crosses_intrinsic_row = true;
                }
            }
        }
    }

    fn make_row_height_estimator_using_fixed_tracks(&self, gap: f32) -> CrossDimensionEstimator {
        let container_height = self.container_inner_height;
        let fixed_track_sizes: Vec<Option<f32>> = self
            .row_tracks
            .iter()
            .map(|track| {
                if is_fixed_sizing_function(track.max_sizing_function(), container_height) {
                    track
                        .max_sizing_function()
                        .resolve(container_height)
                        .is_defined()
                        .then(|| {
                            track
                                .max_sizing_function()
                                .resolve(container_height)
                                .unwrap()
                        })
                } else {
                    None
                }
            })
            .collect();
        let track_count = fixed_track_sizes.len();
        Rc::new(move |item: &GridItem| -> f32 {
            let mut height = 0.0f32;
            for i in item.row_start..item.row_end.min(track_count) {
                if let Some(size) = fixed_track_sizes[i] {
                    height += size;
                    if i < item.row_end - 1 {
                        height += gap;
                    }
                } else {
                    return f32::NAN;
                }
            }
            height
        })
    }

    fn make_cross_dimension_estimator_using_base_size(
        &self,
        dimension: Dimension,
        gap: f32,
    ) -> CrossDimensionEstimator {
        let base_sizes: Vec<f32> = self
            .tracks(dimension)
            .iter()
            .map(|track| track.base_size)
            .collect();
        let is_width = dimension == Dimension::Width;
        Rc::new(move |item: &GridItem| -> f32 {
            let (start, end) = if is_width {
                (item.column_start, item.column_end)
            } else {
                (item.row_start, item.row_end)
            };
            let mut width = 0.0f32;
            for i in start..end.min(base_sizes.len()) {
                width += base_sizes[i];
                if i < end - 1 {
                    width += gap;
                }
            }
            width
        })
    }
}

// Free helpers, mirroring the C++ static member functions used by the pass.

/// `TrackSizing::isFixedSizingFunction`.
fn is_fixed_sizing_function(sizing_function: StyleSizeLength, reference_length: f32) -> bool {
    sizing_function.is_defined() && sizing_function.resolve(reference_length).is_defined()
}

/// `TrackSizing::isIntrinsicSizingFunction`.
fn is_intrinsic_sizing_function(sizing_function: StyleSizeLength, reference_length: f32) -> bool {
    is_auto_sizing_function(sizing_function, reference_length)
}

/// `TrackSizing::isAutoSizingFunction`.
fn is_auto_sizing_function(sizing_function: StyleSizeLength, reference_length: f32) -> bool {
    sizing_function.is_auto() || (sizing_function.is_percent() && !is_defined(reference_length))
}

/// `TrackSizing::isFlexibleSizingFunction`.
fn is_flexible_sizing_function(sizing_function: StyleSizeLength) -> bool {
    sizing_function.is_stretch()
}

/// `TrackSizing::isPercentageSizingFunction`.
fn is_percentage_sizing_function(sizing_function: StyleSizeLength) -> bool {
    sizing_function.is_percent()
}

/// `item.*startIndexKey` / `item.*endIndexKey` for a dimension.
fn span_indices(item: &GridItem, dimension: Dimension) -> (usize, usize) {
    if dimension == Dimension::Width {
        (item.column_start, item.column_end)
    } else {
        (item.row_start, item.row_end)
    }
}

/// `calculateFreeSpace` reads `getTotalBaseSize` and the C++ contribution functions are members;
/// these free wrappers keep the call sites reading like the original.
fn min_content_contribution(
    sizing: &mut TrackSizing<'_, '_>,
    item: &GridItem,
    dimension: Dimension,
    item_constraints: &ItemConstraint,
) -> f32 {
    sizing.min_content_contribution(item, dimension, item_constraints)
}

fn max_content_contribution(
    sizing: &mut TrackSizing<'_, '_>,
    item: &GridItem,
    dimension: Dimension,
    item_constraints: &ItemConstraint,
) -> f32 {
    sizing.max_content_contribution(item, dimension, item_constraints)
}

fn minimum_contribution(
    sizing: &mut TrackSizing<'_, '_>,
    item: &GridItem,
    dimension: Dimension,
    item_constraints: &ItemConstraint,
) -> f32 {
    sizing.minimum_contribution(item, dimension, item_constraints)
}

fn limited_min_content_contribution(
    sizing: &mut TrackSizing<'_, '_>,
    item: &GridItem,
    dimension: Dimension,
    item_constraints: &ItemConstraint,
) -> f32 {
    sizing.limited_min_content_contribution(item, dimension, item_constraints)
}
