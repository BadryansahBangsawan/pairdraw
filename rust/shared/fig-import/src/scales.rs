//! The numeric variable binding scales of `node-change/variable/bindings.ts`
//! (`numericVariableBindingScales`, `numericVariableAssignmentScales`) and the field test of
//! `scene-graph/src/variables/fields.ts` they use.

use serde_json::{Map, Value};

use crate::rec::{gn, js_key_order, n, num};

/// `NUMERIC_FIELDS`.
const NUMERIC_FIELDS: [&str; 34] = [
    "opacity",
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "x",
    "y",
    "rotation",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "strokeWeight",
    "borderTopWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "borderRightWeight",
    "fontSize",
    "fontWeight",
    "letterSpacing",
    "lineHeight",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "paddingBottom",
    "itemSpacing",
    "counterAxisSpacing",
    "gridRowGap",
    "gridColumnGap",
    "paragraphSpacing",
    "paragraphIndent",
];

/// The keys of `VARIABLE_BINDING_FIELDS`, in the table's order.
const BINDING_FIELDS: [&str; 34] = [
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "strokeWeight",
    "borderTopWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "borderRightWeight",
    "itemSpacing",
    "paddingLeft",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "counterAxisSpacing",
    "gridRowGap",
    "gridColumnGap",
    "text",
    "visible",
    "opacity",
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "x",
    "y",
    "rotation",
    "fontSize",
    "letterSpacing",
    "lineHeight",
    "fontFamily",
];

/// `/^<prefix>(\d+)\/(<choices>)$/`.
fn indexed_path(field: &str, prefix: &str, choices: &[&str]) -> bool {
    let Some(rest) = field.strip_prefix(prefix) else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let Some(tail) = rest[digits..].strip_prefix('/') else {
        return false;
    };
    digits > 0 && choices.contains(&tail)
}

/// `isNumericVariableBindingField(field)`.
pub fn is_numeric_variable_binding_field(field: &str) -> bool {
    NUMERIC_FIELDS.contains(&field)
        || indexed_path(
            field,
            "effects/",
            &["radius", "spread", "offsetX", "offsetY"],
        )
        || indexed_path(
            field,
            "layoutGrids/",
            &["count", "gutterSize", "offset", "sectionSize"],
        )
}

fn numeric_binding_unit(field: &str, distance_scale: f64) -> f64 {
    match field {
        "opacity" => 0.01,
        "rotation" => 1.0,
        _ => distance_scale,
    }
}

/// `numericVariableBindingScales(bindings, layoutScale, declarationScales)`.
pub fn numeric_variable_binding_scales(
    bindings: Option<&Value>,
    layout_scale: f64,
    declaration_scales: Option<&Value>,
) -> Map<String, Value> {
    let mut scales = Map::new();
    let keys: Vec<String> = match bindings {
        Some(Value::Object(map)) => js_key_order(map.clone()).keys().cloned().collect(),
        _ => Vec::new(),
    };
    for field in keys {
        if !is_numeric_variable_binding_field(&field) {
            continue;
        }
        let declared = declaration_scales.and_then(|d| gn(d, &field));
        let value = match declared {
            Some(v) => v.clone(),
            None => n(numeric_binding_unit(&field, layout_scale)),
        };
        scales.insert(field, value);
    }
    scales
}

/// `numericVariableAssignmentScales(layoutScale)`.
pub fn numeric_variable_assignment_scales(layout_scale: f64) -> Map<String, Value> {
    let mut out = Map::new();
    if layout_scale == 1.0 {
        return out;
    }
    for field in BINDING_FIELDS {
        if !is_numeric_variable_binding_field(field) {
            continue;
        }
        let scale = numeric_binding_unit(field, layout_scale);
        if scale != 1.0 {
            out.insert(field.to_owned(), n(scale));
        }
    }
    out
}

/// A number from a record value, `undefined` otherwise.
pub fn number_of(v: Option<&Value>) -> Option<f64> {
    v.and_then(num)
}
