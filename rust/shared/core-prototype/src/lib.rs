//! The play runtime of `packages/core/src/prototype/`: the plain-value helpers (easing, pointer
//! paths, reaction equality, sessions, timeline steps) and, over the Rust scene graph, play's
//! hit testing, scrolling, inherited reactions and start frame.
//!
//! Time and frames come in as arguments: nothing here reads a clock or requests a frame.

#![forbid(unsafe_code)]

pub mod ops;
pub mod play;
pub mod port;

pub use port::{proto, rt};
