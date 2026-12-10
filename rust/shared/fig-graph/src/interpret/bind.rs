//! `bindings/properties.ts` (component property bindings) and `bindings/variables.ts`
//! (`declareVariableBindingUnits`) of `instance-overrides`.

use serde_json::Value;

use fig_import::variable::{
    linear_variable_expression, scene_field_for, variable_consumption_entries,
};

use super::occ::{BClaim, Node};
use super::val::{Obj, get, is_undef, opt, same_guid, set, spread, str_of, truthy, undef};

/// `PropertyBinding`: values belong to one component expansion.
#[derive(Clone, Debug)]
pub struct Binding {
    pub id: Value,
    pub value: Value,
    pub assignment: bool,
    pub rank: Option<i64>,
    pub superseded: Vec<Value>,
}

/// `assignmentValue(assignment)`.
fn assignment_value(assignment: &Value) -> Option<Value> {
    if let Some(value) = get(assignment, "value").filter(|v| truthy(Some(v))) {
        let any = ["boolValue", "textValue", "guidValue", "textDataValue"]
            .iter()
            .any(|k| get(value, k).is_some());
        if any {
            return Some(value.clone());
        }
    }
    let variable = opt(get(assignment, "varValue"), "value");
    let v = variable?;
    let single = |key: &str, inner: Value| {
        let mut o = Obj::new();
        o.insert(key.to_owned(), inner);
        Some(Value::Object(o))
    };
    if let Some(guid) = opt(get(v, "symbolIdValue"), "guid").filter(|g| truthy(Some(g))) {
        return single("guidValue", guid.clone());
    }
    for key in ["boolValue", "textValue", "textDataValue"] {
        if let Some(x) = get(v, key) {
            return single(key, x.clone());
        }
    }
    if let Some(slot) = get(v, "slotContentIdValue").filter(|s| truthy(Some(s))) {
        return single("slotContentIdValue", slot.clone());
    }
    None
}

/// `instanceBindings(defaults, assignments, rank)`.
pub fn instance_bindings(
    defaults: &[Binding],
    assignments: &[Value],
    rank: Option<i64>,
) -> Vec<Binding> {
    let mut result = defaults.to_vec();
    for assignment in assignments {
        let value = assignment_value(assignment);
        let (Some(def_id), Some(value)) =
            (get(assignment, "defID").filter(|d| truthy(Some(d))), value)
        else {
            continue;
        };
        let binding = Binding {
            id: def_id.clone(),
            value,
            assignment: true,
            rank,
            superseded: Vec::new(),
        };
        match result
            .iter()
            .position(|entry| same_guid(Some(&entry.id), &binding.id))
        {
            None => result.push(binding),
            Some(index) => {
                let previous = &result[index];
                let mut superseded = previous.superseded.clone();
                superseded.push(previous.value.clone());
                result[index] = Binding {
                    superseded,
                    ..binding
                };
            }
        }
    }
    result
}

/// `componentBindings(source)`.
pub fn component_bindings(source: &Value) -> Vec<Binding> {
    super::val::list(get(source, "componentPropDefs"))
        .iter()
        .filter_map(|definition| {
            let id = get(definition, "id").filter(|d| truthy(Some(d)))?;
            let initial = get(definition, "initialValue").filter(|d| truthy(Some(d)))?;
            Some(Binding {
                id: id.clone(),
                value: initial.clone(),
                assignment: false,
                rank: None,
                superseded: Vec::new(),
            })
        })
        .collect()
}

/// `bindSourceProperties(source, bindings, record)`: the record with its bound fields, and each
/// claim with the binding that made it.
pub fn bind_source_properties(
    source: &Value,
    bindings: &[Binding],
) -> (Value, Vec<(BClaim, Binding)>) {
    let mut result = spread(Some(source));
    let mut claims = Vec::new();
    for reference in super::val::list(get(source, "componentPropRefs")) {
        let Some(def_id) = get(reference, "defID").filter(|d| truthy(Some(d))) else {
            continue;
        };
        if truthy(get(reference, "isDeleted")) {
            continue;
        }
        let Some(binding) = bindings
            .iter()
            .find(|entry| same_guid(Some(&entry.id), def_id))
        else {
            continue;
        };
        let value = &binding.value;
        let origin = if binding.assignment {
            "assignment"
        } else {
            "default"
        };
        let mut claim = |field: &'static str| {
            claims.push((
                BClaim {
                    definition_id: binding.id.clone(),
                    field,
                    origin,
                },
                binding.clone(),
            ));
        };
        match str_of(get(reference, "componentPropNodeField")) {
            Some("VISIBLE") if get(value, "boolValue").is_some() => {
                set(
                    &mut result,
                    "visible",
                    get(value, "boolValue").cloned().unwrap_or_else(undef),
                );
                claim("visible");
            }
            Some("TEXT_DATA") => {
                let text = match get(value, "textValue") {
                    Some(Value::String(s)) => Some(Value::String(s.clone())),
                    other => opt(other, "characters")
                        .filter(|v| !v.is_null())
                        .or_else(|| opt(get(value, "textDataValue"), "characters"))
                        .cloned(),
                };
                if let Some(text) = text {
                    let current = opt(
                        result.get("textData").filter(|v| !is_undef(v)),
                        "characters",
                    );
                    if current != Some(&text) {
                        set(&mut result, "derivedTextData", undef());
                    }
                    let mut data = spread(result.get("textData"));
                    set(&mut data, "characters", text);
                    set(&mut result, "textData", Value::Object(data));
                    claim("textData");
                }
            }
            Some("OVERRIDDEN_SYMBOL_ID") if truthy(get(value, "guidValue")) => {
                let mut data = spread(result.get("symbolData"));
                set(
                    &mut data,
                    "symbolID",
                    get(value, "guidValue").cloned().unwrap_or_else(undef),
                );
                set(&mut result, "symbolData", Value::Object(data));
                claim("symbolData");
            }
            Some("SLOT_CONTENT_ID") if truthy(get(value, "slotContentIdValue")) => {
                claim("slotContent");
            }
            _ => {}
        }
    }
    (Value::Object(result), claims)
}

/// `declareVariableBindingUnits(target, patch, ownScale)`.
pub fn declare_variable_binding_units(
    target: &mut Node,
    patch: &Value,
    own_scale: f64,
) -> Result<(), String> {
    for entry in variable_consumption_entries(patch.clone())? {
        let Some(field) = get(&entry, "variableField")
            .and_then(Value::as_str)
            .and_then(scene_field_for)
        else {
            continue;
        };
        let data = get(&entry, "variableData").cloned();
        let expression = linear_variable_expression(data, None)?;
        let multiplier = match &expression {
            Some(e) if truthy(get(e, "reference")) => super::val::to_number(get(e, "multiplier")),
            _ => 1.0,
        };
        let unit = if field == "opacity" { 0.01 } else { 1.0 };
        let in_placed = truthy(
            opt(get(&entry, "variableData"), "value").and_then(|v| get(v, "expressionValue")),
        ) && field != "opacity"
            && field != "rotation";
        let scale = (multiplier * unit) / if in_placed { own_scale } else { 1.0 };
        match target
            .variable_binding_scales
            .iter_mut()
            .find(|(k, _)| k == field)
        {
            Some(slot) => slot.1 = scale,
            None => target
                .variable_binding_scales
                .push((field.to_owned(), scale)),
        }
    }
    Ok(())
}
