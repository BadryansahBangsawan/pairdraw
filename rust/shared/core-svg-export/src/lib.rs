//! Headless SVG export (`packages/core/src/io/formats/svg/export.ts`) on the Rust scene graph.

#![forbid(unsafe_code)]

mod arrows;
mod defs;
mod effects;
mod export;
mod filter;
mod grain;
mod node;
mod paths;
mod shape_with_text;
mod strokes;
mod text;

pub use defs::RenderColorSpace;
pub use export::{
    SvgElementOptions, SvgExportOptions, render_node_svg_element, render_nodes_to_svg,
    render_region_svg,
};
pub use node::{AttrVal, SvgChild, SvgNode};
pub use paths::{geometry_blob_to_svg_path, node_outline_path};
