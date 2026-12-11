//! The HTML importer of `packages/dom-css/src/import/` and its headless CSS runtime
//! (`runtime/headless/`): the styled `DesignDocument` of HTML text, and the layers built from it.

#![forbid(unsafe_code)]

pub mod cssom;
pub mod headless;
pub mod js;
pub mod types;

pub use headless::{compute_headless_styles, html_to_design_document, parse_html};
pub use types::{DesignDocument, DesignElement, DesignNode, StyleMap};
