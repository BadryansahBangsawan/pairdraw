//! `export/state.ts`: constraints, size limits, mask, visibility, lock, modes and bindings.

use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;

use super::bindings::{collect_binding_props, collect_mode_props};
use super::variables::VariableExport;
use crate::enums::{CONSTRAINT, MASK_TYPE, print_lowercase};
use crate::values::{eq, get, ne, prop, s};

fn field(node: &JsValue, key: &str) -> JsValue {
    get(node, key).unwrap_or(JsValue::Undefined)
}

fn flag(context: &JsValue, key: &str) -> bool {
    matches!(field(context, key), JsValue::Bool(true))
}

/// `collectConstraintProps(node, ctx, props)`.
fn collect_constraint_props(node: &JsValue, context: &JsValue, props: &mut Vec<JsValue>) {
    // Constraints apply where a parent does not lay its children out.
    if flag(context, "parentIsAutoLayout") && ne(&field(node, "layoutPositioning"), &s("ABSOLUTE"))
    {
        return;
    }
    let constraint = |key: &str| {
        let value = field(node, key);
        if eq(&value, &s("MIN")) {
            JsValue::Undefined
        } else {
            value
        }
    };
    let (horizontal, vertical) = (
        constraint("horizontalConstraint"),
        constraint("verticalConstraint"),
    );
    if !ops::truthy(&horizontal) && !ops::truthy(&vertical) {
        return;
    }
    // `horizontal && CONSTRAINT.print(horizontal)`.
    let written = |value: &JsValue| {
        if ops::truthy(value) {
            print_lowercase(CONSTRAINT, value)
        } else {
            value.clone()
        }
    };
    let mut entry = JsObject::new();
    entry.insert("horizontal", written(&horizontal));
    entry.insert("vertical", written(&vertical));
    props.push(prop("constraints", JsValue::Object(entry)));
}

/// `collectSizeLimitProps(node, props)`.
fn collect_size_limit_props(node: &JsValue, props: &mut Vec<JsValue>) {
    for (key, name) in [
        ("minWidth", "minW"),
        ("maxWidth", "maxW"),
        ("minHeight", "minH"),
        ("maxHeight", "maxH"),
    ] {
        let value = field(node, key);
        if !ops::nullish(&value) {
            props.push(prop(name, value));
        }
    }
}

/// `collectStateProps(node, ctx, props, variables)`.
///
/// # Errors
/// A node value that is not marker JSON.
pub fn collect_state_props(
    graph: &Graph,
    node: &JsValue,
    context: &JsValue,
    props: &mut Vec<JsValue>,
    variables: &VariableExport,
) -> Result<(), String> {
    collect_constraint_props(node, context, props);
    collect_size_limit_props(node, props);
    if ops::truthy(&field(node, "isMask")) {
        props.push(prop(
            "mask",
            print_lowercase(MASK_TYPE, &field(node, "maskType")),
        ));
    }
    if !ops::truthy(&field(node, "visible")) {
        props.push(prop("visible", JsValue::Bool(false)));
    }
    if ops::truthy(&field(node, "locked")) {
        props.push(prop("locked", JsValue::Bool(true)));
    }
    collect_mode_props(graph, node, props, variables);
    collect_binding_props(graph, node, props, variables)?;
    Ok(())
}
