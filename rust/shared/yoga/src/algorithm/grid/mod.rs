//! `algorithm/grid/`: CSS Grid placement, track sizing and layout, ported from the pinned fork.
//!
//! The C++ dereferences `Node*` values the pass has just collected from the tree; the port reads
//! the same ids through `Tree`, and `unwrap` is the fail-fast equivalent of that dereference. The
//! grid pass never invents an id it did not read from the tree.
#![allow(clippy::unwrap_used)]
// The C++ walks the column/row vectors by index because the same index feeds the gap arithmetic
// and the second vector; the port keeps that shape so the operation order reads like the fork.
#![allow(clippy::needless_range_loop)]

pub mod auto_placement;
pub mod layout;
pub mod track_sizing;

pub use auto_placement::{AutoPlacement, GridItem, ResolvedAutoPlacement};
pub(crate) use layout::calculate_grid_layout_internal;
pub use track_sizing::{GridTrack, GridTracks, TrackSizing};

#[cfg(test)]
mod tests;
