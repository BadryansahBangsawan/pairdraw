//! The Pairdraw SceneGraph in Rust: node fields and defaults, tree edits, the events they
//! deliver, and absolute coordinates, matching `packages/scene-graph/src/graph.ts`.

pub mod graph;
pub mod js;
pub mod matrix;
pub mod node;
pub mod scene;
pub mod types;

pub use graph::{GraphError, GraphEvent, GraphResult, SceneGraph};
pub use js::{Js, Obj};
pub use node::Node;
