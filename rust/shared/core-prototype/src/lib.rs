//! The play runtime of `packages/core/src/prototype/`: the plain-value helpers (easing, pointer
//! paths, reaction equality, sessions, timeline steps) and, over the Rust scene graph, play's
//! hit testing, scrolling, inherited reactions and start frame.
//!
//! Time and frames come in as arguments: nothing here reads a clock or requests a frame.

#![forbid(unsafe_code)]

pub mod ops;
pub mod play;
pub mod port;
pub mod scene;
pub mod scenes;
pub mod smart_animate;
pub mod snapshot;
pub mod subgraph;
pub mod timeline;
pub mod window;

pub use port::{proto, rt};
