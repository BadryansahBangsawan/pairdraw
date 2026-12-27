//! Canvas pointer and keyboard input logic of the Vue app (`packages/vue/src/shared/input/**` and
//! `packages/vue/src/canvas/**`) for the native app (milestone 4, slice U10).
//!
//! Each module ports the decisions of the TS file named in its doc comment as pure functions over
//! events, the view, the graph and the editor state. The parity crate `rust/canvas-input-rs`
//! drives both against the same JSON script.

pub mod auto_layout;
pub mod click_count;
pub mod drag_threshold;
pub mod edit_handles;
mod enum_check;
pub mod gesture;
pub mod guide_drags;
pub mod guides;
pub mod handle_drags;
pub mod handles;
pub mod move_snap;
pub mod moving;
pub mod paragraphs;
pub mod pencil;
pub mod resize_drag;
pub mod scale_drag;
pub mod snap;
pub mod text_keys;
pub mod vector_edit;
pub mod vector_engine;
pub mod vector_gesture;
pub mod world;
