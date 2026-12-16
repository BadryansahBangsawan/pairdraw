//! Shared pieces of `packages/design-jsx`, used by the `design-jsx-*` ports.
//!
//! The graph readers return plain values (`JsValue`); a prop list is a list of `[name, value]`
//! pairs, a `HelperCall` is `{"$helper", "args"}` and a `Reference` is `{"$ref", "member"?}` as the
//! parity driver `rust/parity/design-jsx/graph.ts` writes them.

pub mod attributes;
pub mod component_properties;
pub mod components;
pub mod connectors;
pub mod cooperative;
pub mod design_renderer;
pub mod design_vars;
pub mod elements;
pub mod enums;
pub mod export;
pub mod figjam_text;
pub mod helpers;
pub mod order;
pub mod overrides;
pub mod overrides_fills;
pub mod own_layer;
pub mod props_overrides;
pub mod reconcile;
pub mod refs;
pub mod reka;
pub mod renderer;
pub mod schema;
pub mod shapes;
pub mod stickies;
pub mod text_content;
pub mod text_direction;
pub mod values;
pub mod variable_defs;
pub mod variable_input;
pub mod vector_paths;
pub mod warnings;
