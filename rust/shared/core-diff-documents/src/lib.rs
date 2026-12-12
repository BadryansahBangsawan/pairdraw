//! `packages/core/src/tools/analyze/diff/`: a structural diff of two documents, page by page.
//! Nodes match by name path, so two versions of a file compare even though their IDs differ.

pub mod documents;
pub mod format;
pub mod operations;
pub mod projection;
pub mod text;

pub use documents::{DiffOptions, DocumentDiff, PageDiff, diff_documents};
pub use format::format_operations;
pub use operations::DiffOperation;
pub use projection::{DiffMatch, ProjectOptions, ProjectedNode, project_tree};
