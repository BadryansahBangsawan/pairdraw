//! A Rust port of the Yoga fork Pairdraw pins: `@open-pencil/yoga-layout@3.3.0-grid.3`, built from
//! the fork's `grid` branch at commit `d96884e` (MIT, `LICENSE-yoga`).
//!
//! P1 covers the pieces every layout pass shares: the numeric helpers (undefined is NaN), the
//! enums and edge helpers, the style value types and resolvers, the node/tree with its layout
//! results and measurement cache, the measure callback, and the pixel grid. The flexbox algorithm
//! (P2) and the grid algorithm (P3) follow in `algorithm/`.
//!
//! Fidelity rule: every expression keeps the C++ order and stays `f32` (Yoga stores floats);
//! comments cite the fork's file and line where the order changes last bits. Reordering a sum or
//! promoting an intermediate to `f64` is a bug, not an optimization.

pub mod algorithm;
pub mod config;
pub mod enums;
pub mod measure;
pub mod node;
pub mod numeric;
pub mod pixel_grid;
pub mod style;

pub use config::{Config, Errata};
pub use enums::{
    Align, BoxSizing, Dimension, Direction, Display, Edge, FlexDirection, GridLineType, Gutter,
    Justify, MeasureMode, Overflow, PhysicalEdge, PositionType, SizingMode, Wrap,
};
pub use measure::can_use_cached_measurement;
pub use node::{
    BaselineFn, CachedMeasurement, LayoutResults, MeasureFn, Node, NodeId, NodeType, Size, Tree,
};
pub use numeric::{FloatOptional, UNDEFINED, is_defined, is_undefined};
pub use pixel_grid::{round_layout_results_to_pixel_grid, round_value_to_pixel_grid};
pub use style::{
    GridLine, GridTrackList, GridTrackSize, Style, StyleLength, StyleSizeLength, Unit, js_to_int32,
};
