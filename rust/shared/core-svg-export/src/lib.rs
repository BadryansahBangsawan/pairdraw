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

pub use defs::{
    BooleanPathResolver, DrawnVariationsResolver, RenderColorSpace, StrokeOutlinePath,
    StrokeOutlineResolver, SvgCharacterEdges, SvgExportContext, SvgFallbackFace, SvgFontAlias,
    SvgFontRequest, SvgTextLayout, SvgTextLine, TintPaint,
};
pub use export::{
    SvgElementOptions, SvgExportOptions, icon_tint, render_node_svg_element, render_nodes_to_svg,
    render_region_svg, slice_region,
};
pub use node::{AttrVal, SvgChild, SvgNode, render_svg_node};
pub use paths::{geometry_blob_to_svg_path, node_outline_path};
