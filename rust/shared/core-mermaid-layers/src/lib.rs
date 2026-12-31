//! `packages/core/src/io/formats/mermaid/{layers,shapes,styles}.ts`: a parsed Mermaid flowchart
//! added to the SceneGraph as FigJam layers, arranged by `core-arrange`.

mod document;
mod layers;
mod shapes;
mod styles;

pub use document::read_flowchart_document;
pub use layers::{FlowchartLayers, Placement, add_flowchart};
pub use shapes::{FigJamShape, fig_jam_shape};
pub use styles::{FlowStyle, declarations_for, read_style};
