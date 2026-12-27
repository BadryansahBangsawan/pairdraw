//! Components Slint generates from `rust/desktop/ui`: part 2 of 7, on top of the parts before it.

#![allow(warnings, clippy::all, clippy::pedantic, clippy::nursery)]

pub use pairdraw_desktop_ui_part_1::*;

include!(concat!(env!("PAIRDRAW_UI_CODE"), "/part-2.rs"));
