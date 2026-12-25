//! JavaScript comparisons of node field values: `===`, `Object.is` and es-toolkit `isEqual`.
//!
//! Field values are compared through their canonical text, so one rule covers every field type.
//! Objects and arrays are compared by identity in JavaScript: a value the script passed is a new
//! object, so it is never identical to what a node holds, except the shared empty list and record
//! every layer holds until a field gets its own value (`empty-values.ts`).

use super::fields::{get, same_member};
use crate::types::{Field, NodeField, NodePatch, SceneNode, encode_node_patch};

/// A field value as JavaScript sees it.
#[derive(Debug, PartialEq)]
enum Shape {
    Undefined,
    Num(f64),
    /// A string, boolean or null, by its text.
    Scalar(String),
    /// An object or array, by its canonical text.
    Object(String),
}

/// The canonical text of a field's value.
pub fn value_text(field: &NodeField) -> String {
    let text = encode_node_patch(&NodePatch(vec![field.clone()]));
    let start = field.name().len() + 4;
    text.get(start..text.len().saturating_sub(1))
        .unwrap_or_default()
        .to_owned()
}

fn shape(field: Option<&NodeField>) -> Shape {
    let Some(field) = field else {
        return Shape::Undefined;
    };
    let text = value_text(field);
    match text.as_str() {
        r#"{"$undefined":true}"# => Shape::Undefined,
        r#"{"$num":"NaN"}"# => Shape::Num(f64::NAN),
        r#"{"$num":"Infinity"}"# => Shape::Num(f64::INFINITY),
        r#"{"$num":"-Infinity"}"# => Shape::Num(f64::NEG_INFINITY),
        r#"{"$num":"-0"}"# => Shape::Num(-0.0),
        _ if text.starts_with(['{', '[']) => Shape::Object(text),
        _ if text.starts_with(|c: char| c == '-' || c.is_ascii_digit()) => {
            Shape::Num(text.parse().unwrap_or(f64::NAN))
        }
        _ => Shape::Scalar(text),
    }
}

/// Whether `text` is the shared empty value field `name` holds once empty (`shareEmptyNodeValues`):
/// the empty list or record, or for `instanceOverrides` the empty override state.
fn shared_empty(name: &str, text: &str) -> bool {
    match name {
        "childIds" => false,
        "instanceOverrides" => text == r#"{"descendants":{"$map":[]},"self":{"$map":[]}}"#,
        _ => text == "[]" || text == "{}",
    }
}

/// `a === b` for a node's value and a value from outside the graph (a fresh object).
pub fn strict_eq(a: Option<&NodeField>, b: Option<&NodeField>) -> bool {
    match (shape(a), shape(b)) {
        (Shape::Num(x), Shape::Num(y)) => x == y,
        (Shape::Object(_), _) | (_, Shape::Object(_)) => false,
        (x, y) => x == y,
    }
}

/// `Object.is(a, b)` for two values the node held, objects by identity: only the shared empties
/// of `name` are one object.
pub fn same_value(name: &str, a: Option<&NodeField>, b: Option<&NodeField>) -> bool {
    match (shape(a), shape(b)) {
        (Shape::Num(x), Shape::Num(y)) => x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()),
        (Shape::Object(x), Shape::Object(y)) => x == y && shared_empty(name, &x),
        (x, y) => x == y,
    }
}

/// es-toolkit `isEqual(a, b)`: deep equality, NaN equal to itself.
pub fn deep_eq(a: Option<&NodeField>, b: Option<&NodeField>) -> bool {
    // Equal typed values are equal in JavaScript too; the text settles the rest.
    if a == b {
        return true;
    }
    match (shape(a), shape(b)) {
        (Shape::Num(x), Shape::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
        (x, y) => x == y,
    }
}

/// `isEqual(a[name], b[name])` for two layers.
pub fn same_field(a: &SceneNode, b: &SceneNode, name: &str) -> bool {
    same_member(a, b, name) || deep_eq(get(a, name).as_ref(), get(b, name).as_ref())
}

/// `Number(value)` of a numeric field: `undefined` reads as NaN.
pub fn num(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

/// Whether a numeric field is truthy.
pub fn num_truthy(field: &Field<f64>) -> bool {
    let n = num(field);
    n != 0.0 && !n.is_nan()
}

/// Whether a boolean field is truthy.
pub fn bool_truthy(field: &Field<bool>) -> bool {
    field.value().copied().unwrap_or(false)
}
