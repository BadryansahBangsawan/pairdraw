//! Rust ports of the SceneGraph-taking exports of `packages/fig`.

#![forbid(unsafe_code)]

pub mod checkpoint;
pub mod component_values;
pub mod connector;
pub mod export;
pub mod export_index;
pub mod fill_sizing;
pub mod fonts;
pub mod geometry;
pub mod guid;
pub mod interpret;
pub mod linkage;
pub mod live_edits;
pub mod materialize;
pub mod metadata;
pub mod occurrence;
pub mod paint_bindings;
pub mod replaced_layers;
pub mod resolved_bindings;
pub mod source_children;
pub mod source_metadata;
pub mod variable_bindings;
pub mod variable_metadata;
pub mod variable_resources;

/// Port of `cloneRecord` (`packages/fig/src/node-change/clone.ts`): a copy that shares no mutable
/// data. Rust records are owned values, so the clone is that copy; the original exists only
/// because `structuredClone` is slow on plain Kiwi data.
pub fn clone_record<T: Clone>(value: &T) -> T {
    value.clone()
}
