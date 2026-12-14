//! CanvasKit-free pure modules of `packages/core/src/canvas`.
//!
//! Modules are named after the TS files they port so `rust/renderer` and the
//! `rust/canvas-*-rs` parity crates share one implementation (ADR-021, ADR-026).

pub mod guides;
pub mod images;
pub mod js_helpers;
pub mod labels;
pub mod noise;
pub mod overlays;
pub mod paths;
pub mod renderer;
pub mod retained_backing;
pub mod root;
pub mod shaders;
pub mod shadows;
pub mod strokes;
pub mod text;
pub mod text_layout;
