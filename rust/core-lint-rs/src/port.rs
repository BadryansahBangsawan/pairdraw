//! The Rust port of `packages/core/src/lint/`: the plain-value helpers (`safeFixes` and the
//! name, number and tree utilities). Arguments arrive as the JavaScript values the bindings pass.

#![forbid(unsafe_code)]

mod lint;
#[expect(
    dead_code,
    reason = "the JavaScript semantics helpers are shared with core-vector-rs; this unit uses a part"
)]
mod rt;

use serde_json::Value;

/// Runs a port over the decoded arguments and encodes its result.
fn call(args: &[&Value], f: fn(&[rt::V]) -> rt::R<rt::V>) -> Result<Value, String> {
    let values = args
        .iter()
        .map(|a| rt::from_wire(a))
        .collect::<Result<Vec<_>, _>>()?;
    rt::to_wire(&f(&values)?)
}

/// Port of `safeFixes` (`packages/core/src/lint/fixes.ts:42`).
pub fn safe_fixes(messages: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&messages], lint::safe_fixes)
}

/// Port of `isDefaultName` (`packages/core/src/lint/utils.ts:2`).
pub fn is_default_name(name: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&name], lint::is_default_name)
}

/// Port of `nameWords` (`packages/core/src/lint/utils.ts:13`).
pub fn name_words(name: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&name], lint::name_words)
}

/// Port of `isMultipleOf` (`packages/core/src/lint/utils.ts:23`).
pub fn is_multiple_of(
    value: serde_json::Value,
    base: serde_json::Value,
    tolerance: serde_json::Value,
) -> Result<serde_json::Value, String> {
    call(&[&value, &base, &tolerance], lint::is_multiple_of)
}

/// Port of `getNodePath` (`packages/core/src/lint/utils.ts:46`).
pub fn get_node_path(node: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&node], lint::get_node_path)
}

/// Port of `ownsComponentTree` (`packages/core/src/lint/utils.ts:61`).
pub fn owns_component_tree(r#type: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&r#type], lint::owns_component_tree)
}

/// Port of `inComponentTree` (`packages/core/src/lint/utils.ts:74`).
pub fn in_component_tree(node: serde_json::Value) -> Result<serde_json::Value, String> {
    call(&[&node], lint::in_component_tree)
}
