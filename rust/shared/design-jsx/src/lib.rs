//! Shared pieces of `packages/design-jsx`, used by the `design-jsx-*` ports.
//!
//! The graph readers return plain values (`JsValue`); a prop list is a list of `[name, value]`
//! pairs, a `HelperCall` is `{"$helper", "args"}` and a `Reference` is `{"$ref", "member"?}` as the
//! parity driver `rust/parity/design-jsx/graph.ts` writes them.

pub mod connectors;
pub mod export;
pub mod figjam_text;
pub mod schema;
pub mod shapes;
pub mod stickies;
pub mod values;
