//! Components Slint generates from `rust/desktop/ui`: part 5 of 7, on top of the parts before it.

#![allow(warnings, clippy::all, clippy::pedantic, clippy::nursery)]

pub use pairdraw_desktop_ui_part_4::*;

include!(concat!(env!("PAIRDRAW_UI_CODE"), "/part-5.rs"));
