//! `designDocumentToSceneGraph` (`packages/dom-css/src/import/scene-graph.ts`) and the helpers it
//! runs (`import/text.ts`, `import/background-pictures.ts`, `import/css-values.ts`,
//! `import/fonts.ts`), over the typed SceneGraph. The styled `DesignDocument` comes from
//! `dom-css-import`; the flow, stacking and paragraph placement are `dom-css-graph`'s ports of the
//! same import modules.

#![forbid(unsafe_code)]

pub mod background;
mod base64;
pub mod build;
pub mod shadows;
pub mod style;
pub mod text;

pub use build::{Options, design_document_to_scene_graph};
