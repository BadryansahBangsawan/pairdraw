//! Port of the SceneGraph-taking exports in `packages/fig/src/node-change/variable/bindings.ts`
//! and `buildAssetRefToVarGuidMap` in `packages/fig/src/node-change/export/node.ts`.

use indexmap::{IndexMap, IndexSet};
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::{VarType, Variable};
use scene_graph::types::{JsString, NodeType, SceneNode, Slot};

use crate::guid::{Guid, string_to_guid};
use crate::source_metadata::effective_figma_raw_node_fields;

pub const OPACITY_UNIT_PER_PERCENT: f64 = 0.01;

const VARIABLE_BINDING_FIELDS: &[(&str, &str)] = &[
    ("cornerRadius", "CORNER_RADIUS"),
    ("topLeftRadius", "RECTANGLE_TOP_LEFT_CORNER_RADIUS"),
    ("topRightRadius", "RECTANGLE_TOP_RIGHT_CORNER_RADIUS"),
    ("bottomLeftRadius", "RECTANGLE_BOTTOM_LEFT_CORNER_RADIUS"),
    ("bottomRightRadius", "RECTANGLE_BOTTOM_RIGHT_CORNER_RADIUS"),
    ("strokeWeight", "STROKE_WEIGHT"),
    ("borderTopWeight", "BORDER_TOP_WEIGHT"),
    ("borderBottomWeight", "BORDER_BOTTOM_WEIGHT"),
    ("borderLeftWeight", "BORDER_LEFT_WEIGHT"),
    ("borderRightWeight", "BORDER_RIGHT_WEIGHT"),
    ("itemSpacing", "STACK_SPACING"),
    ("paddingLeft", "STACK_PADDING_LEFT"),
    ("paddingTop", "STACK_PADDING_TOP"),
    ("paddingRight", "STACK_PADDING_RIGHT"),
    ("paddingBottom", "STACK_PADDING_BOTTOM"),
    ("counterAxisSpacing", "STACK_COUNTER_SPACING"),
    ("gridRowGap", "GRID_ROW_GAP"),
    ("gridColumnGap", "GRID_COLUMN_GAP"),
    ("text", "TEXT_DATA"),
    ("visible", "VISIBLE"),
    ("opacity", "OPACITY"),
    ("width", "WIDTH"),
    ("height", "HEIGHT"),
    ("minWidth", "MIN_WIDTH"),
    ("maxWidth", "MAX_WIDTH"),
    ("minHeight", "MIN_HEIGHT"),
    ("maxHeight", "MAX_HEIGHT"),
    ("x", "X_POSITION"),
    ("y", "Y_POSITION"),
    ("rotation", "ROTATION"),
    ("fontSize", "FONT_SIZE"),
    ("letterSpacing", "LETTER_SPACING"),
    ("lineHeight", "LINE_HEIGHT"),
    ("fontFamily", "FONT_FAMILY"),
];

const TEXT_RUN_BINDING_FIELDS: &[(&str, &str)] = &[
    ("fontFamily", "FONT_FAMILY"),
    ("fontStyle", "FONT_STYLE"),
    ("fontSize", "FONT_SIZE"),
    ("letterSpacing", "LETTER_SPACING"),
    ("lineHeight", "LINE_HEIGHT"),
    ("paragraphSpacing", "PARAGRAPH_SPACING"),
    ("paragraphIndent", "PARAGRAPH_INDENT"),
];

const SCALED_RUN_BINDING_FIELDS: &[&str] = &[
    "fontSize",
    "letterSpacing",
    "lineHeight",
    "paragraphSpacing",
    "paragraphIndent",
];

fn kiwi_field_for(field: &str) -> Option<&'static str> {
    VARIABLE_BINDING_FIELDS
        .iter()
        .find(|(f, _)| *f == field)
        .map(|(_, k)| *k)
}

fn scene_field_for(kiwi_field: &str) -> Option<&'static str> {
    VARIABLE_BINDING_FIELDS
        .iter()
        .find(|(_, k)| *k == kiwi_field)
        .map(|(f, _)| *f)
}

fn text_run_kiwi_field(field: &str) -> Option<&'static str> {
    TEXT_RUN_BINDING_FIELDS
        .iter()
        .find(|(f, _)| *f == field)
        .map(|(_, k)| *k)
}

fn var_rest_string(var: &Variable, name: &str) -> Option<JsString> {
    var.rest.iter().find_map(|(k, v)| {
        if k != name {
            return None;
        }
        match v {
            JsValue::String(u) if !u.is_empty() => Some(JsString(u.clone())),
            _ => None,
        }
    })
}

fn var_type_str(t: &VarType) -> &'static str {
    match t {
        VarType::Color => "COLOR",
        VarType::Float => "FLOAT",
        VarType::String => "STRING",
        VarType::Boolean => "BOOLEAN",
    }
}

/// The non-empty `variableField` of a consumption entry.
fn entry_field(entry: &JsValue) -> Option<&[u16]> {
    match entry {
        JsValue::Object(o) => match o.get("variableField") {
            Some(JsValue::String(field)) if !field.is_empty() => Some(field),
            _ => None,
        },
        _ => None,
    }
}

/// `variableConsumptionEntries(node)` (`bindings.ts:82`): entries that name no field, then the
/// last entry of each field, those of `parameterConsumptionMap` over the older map's.
fn variable_consumption_entries(node: &JsObject) -> Vec<&JsValue> {
    let mut fields: IndexMap<&[u16], &JsValue> = IndexMap::new();
    let mut out: Vec<&JsValue> = Vec::new();
    for name in ["variableConsumptionMap", "parameterConsumptionMap"] {
        let Some(JsValue::Object(map)) = node.get(name) else {
            continue;
        };
        let Some(JsValue::Array(entries)) = map.get("entries") else {
            continue;
        };
        for entry in entries {
            match entry_field(entry) {
                Some(field) => {
                    fields.insert(field, entry);
                }
                None => out.push(entry),
            }
        }
    }
    out.extend(fields.into_values());
    out
}

/// `mergeVariableConsumptionMaps(base, patch)` (`bindings.ts:100`): one `parameterConsumptionMap`
/// with the entries of both, or nothing when `incoming` has none.
pub fn merge_variable_consumption_maps(base: &JsObject, incoming: &JsObject) -> JsObject {
    let mut out = JsObject::new();
    let patch = variable_consumption_entries(incoming);
    if patch.is_empty() {
        return out;
    }
    let mut entries: Vec<JsValue> = Vec::new();
    for entry in variable_consumption_entries(base).into_iter().chain(patch) {
        let field = entry_field(entry);
        let index = field.and_then(|field| {
            entries
                .iter()
                .position(|previous| entry_field(previous) == Some(field))
        });
        match index {
            Some(index) => entries[index] = entry.clone(),
            None => entries.push(entry.clone()),
        }
    }
    let mut map = JsObject::new();
    map.insert("entries", JsValue::Array(entries));
    out.insert("parameterConsumptionMap", JsValue::Object(map));
    out
}

/// `buildAssetRefToVarGuidMap(graph, varIdToGuid)` (`node.ts:120`).
pub fn build_asset_ref_to_var_guid_map(
    graph: &Graph,
    var_id_to_guid: &IndexMap<JsString, Guid>,
) -> IndexMap<JsString, Guid> {
    let mut map = IndexMap::new();
    for (var_id, variable) in graph.vars().variables() {
        let Some(key) = var_rest_string(variable, "key") else {
            continue;
        };
        let guid = var_id_to_guid
            .get(var_id)
            .copied()
            .unwrap_or_else(|| string_to_guid(&var_id.to_string()));
        map.insert(key.clone(), guid);
        if let Some(version) = var_rest_string(variable, "version") {
            let mut key_ver = key.0.clone();
            key_ver.push(u16::from(b'@'));
            key_ver.extend_from_slice(&version.0);
            map.insert(JsString(key_ver), guid);
        }
    }
    map
}

/// `variableAlias(graph, variableId, ids)` (`bindings.ts:200`).
pub fn variable_alias(
    graph: &Graph,
    variable_id: &JsString,
    ids: Option<&IndexMap<JsString, Guid>>,
) -> JsObject {
    if let Some(variable) = graph.vars().variables().get(variable_id)
        && let Some(key) = var_rest_string(variable, "key")
    {
        let mut asset_ref = JsObject::new();
        asset_ref.insert("key", JsValue::String(key.0));
        if let Some(version) = var_rest_string(variable, "version") {
            asset_ref.insert("version", JsValue::String(version.0));
        }
        let mut out = JsObject::new();
        out.insert("assetRef", JsValue::Object(asset_ref));
        return out;
    }
    let guid = ids
        .and_then(|m| m.get(variable_id).copied())
        .unwrap_or_else(|| string_to_guid(&variable_id.to_string()));
    let mut out = JsObject::new();
    out.insert("guid", JsValue::Object(guid.to_js_object()));
    out
}

fn consumption_entry(
    variable_field: &str,
    variable_id: Option<&JsString>,
    graph: &Graph,
    ids: Option<&IndexMap<JsString, Guid>>,
    multiplier: f64,
    expression: bool,
) -> Result<JsObject, String> {
    let Some(var_id) = variable_id.filter(|id| !id.0.is_empty()) else {
        let mut out = JsObject::new();
        out.insert("variableField", JsValue::string(variable_field));
        return Ok(out);
    };
    let Some(variable) = graph.vars().variables().get(var_id) else {
        return Err(format!(
            "Error: Missing bound variable {}",
            var_id.spelled()
        ));
    };
    if !multiplier.is_finite() {
        return Err("Error: Non-finite variable binding multiplier".to_owned());
    }
    let mut alias_val = JsObject::new();
    alias_val.insert("alias", JsValue::Object(variable_alias(graph, var_id, ids)));
    let mut alias = JsObject::new();
    alias.insert("dataType", JsValue::string("ALIAS"));
    alias.insert(
        "resolvedDataType",
        JsValue::string(var_type_str(&variable.type_)),
    );
    alias.insert("value", JsValue::Object(alias_val));

    let conversion = if variable_field == "VISIBLE" {
        Some(("IS_TRUTHY", "BOOLEAN"))
    } else if variable_field == "TEXT_DATA" && variable.type_ != VarType::String {
        Some(("STRINGIFY", "STRING"))
    } else {
        None
    };

    if let Some((func, resolved_type)) = conversion {
        let mut expr_val = JsObject::new();
        expr_val.insert("expressionFunction", JsValue::string(func));
        expr_val.insert(
            "expressionArguments",
            JsValue::Array(vec![JsValue::Object(alias)]),
        );
        let mut val = JsObject::new();
        val.insert("expressionValue", JsValue::Object(expr_val));
        let mut vdata = JsObject::new();
        vdata.insert("dataType", JsValue::string("EXPRESSION"));
        vdata.insert("resolvedDataType", JsValue::string(resolved_type));
        vdata.insert("value", JsValue::Object(val));
        let mut out = JsObject::new();
        out.insert("variableField", JsValue::string(variable_field));
        out.insert("variableData", JsValue::Object(vdata));
        return Ok(out);
    }

    if variable.type_ != VarType::Float || (!expression && multiplier == 1.0) {
        let mut out = JsObject::new();
        out.insert("variableField", JsValue::string(variable_field));
        out.insert("variableData", JsValue::Object(alias));
        return Ok(out);
    }

    let mut float_val = JsObject::new();
    float_val.insert("floatValue", JsValue::Number(multiplier));
    let mut float_arg = JsObject::new();
    float_arg.insert("dataType", JsValue::string("FLOAT"));
    float_arg.insert("resolvedDataType", JsValue::string("FLOAT"));
    float_arg.insert("value", JsValue::Object(float_val));

    let mut expr_val = JsObject::new();
    expr_val.insert("expressionFunction", JsValue::string("MULTIPLY"));
    expr_val.insert(
        "expressionArguments",
        JsValue::Array(vec![JsValue::Object(float_arg), JsValue::Object(alias)]),
    );
    let mut val = JsObject::new();
    val.insert("expressionValue", JsValue::Object(expr_val));
    let mut vdata = JsObject::new();
    vdata.insert("dataType", JsValue::string("EXPRESSION"));
    vdata.insert("resolvedDataType", JsValue::string("FLOAT"));
    vdata.insert("value", JsValue::Object(val));
    let mut out = JsObject::new();
    out.insert("variableField", JsValue::string(variable_field));
    out.insert("variableData", JsValue::Object(vdata));
    Ok(out)
}

/// `variableBindingEntry(field, variableId, graph, ids, multiplier, expression)` (`bindings.ts:118`).
pub fn variable_binding_entry(
    field: &str,
    variable_id: Option<&JsString>,
    graph: &Graph,
    ids: Option<&IndexMap<JsString, Guid>>,
    multiplier: f64,
    expression: bool,
) -> Result<Option<JsObject>, String> {
    let Some(variable_field) = kiwi_field_for(field) else {
        return Ok(None);
    };
    consumption_entry(
        variable_field,
        variable_id,
        graph,
        ids,
        multiplier,
        expression,
    )
    .map(Some)
}

/// `textRunVariableEntries(node, style, graph, ids)` (`bindings.ts:152`).
pub fn text_run_variable_entries(
    node: &SceneNode,
    style: &JsObject,
    graph: &Graph,
    ids: Option<&IndexMap<JsString, Guid>>,
) -> Result<Vec<JsObject>, String> {
    let Some(JsValue::Object(bound_vars)) = style.get("boundVariables") else {
        return Ok(Vec::new());
    };
    let style_scales = match style.get("variableBindingScales") {
        Some(JsValue::Object(o)) => Some(o),
        _ => None,
    };
    let mut out = Vec::new();
    for (field_units, val) in bound_vars.iter() {
        let field = String::from_utf16_lossy(field_units);
        let Some(variable_field) = text_run_kiwi_field(&field) else {
            continue;
        };
        let JsValue::String(var_units) = val else {
            continue;
        };
        if var_units.is_empty() {
            continue;
        }
        let var_id = JsString(var_units.clone());
        if !graph.vars().variables().contains_key(&var_id) {
            continue;
        }
        if !SCALED_RUN_BINDING_FIELDS.contains(&field.as_str()) {
            out.push(consumption_entry(
                variable_field,
                Some(&var_id),
                graph,
                ids,
                1.0,
                false,
            )?);
            continue;
        }
        let style_scale = style_scales.and_then(|o| match o.get(field.as_str()) {
            Some(JsValue::Number(n)) => Some(*n),
            _ => None,
        });
        let node_scale = node
            .variable_binding_scales
            .value()
            .and_then(|r| r.get(&field))
            .and_then(|s| match s {
                Slot::Value(n) => Some(*n),
                Slot::Undefined => None,
            });
        let multiplier = style_scale.or(node_scale).unwrap_or(1.0);
        let node_binds_field = node
            .bound_variables
            .value()
            .and_then(|r| r.get(&field))
            .is_some_and(|v| !v.0.is_empty());
        let fallback = if node_binds_field {
            node_scale.unwrap_or(1.0)
        } else {
            1.0
        };
        out.push(consumption_entry(
            variable_field,
            Some(&var_id),
            graph,
            ids,
            multiplier,
            multiplier != fallback,
        )?);
    }
    Ok(out)
}

pub fn numeric_binding_unit(field: &str, distance_scale: f64) -> f64 {
    if field == "opacity" {
        OPACITY_UNIT_PER_PERCENT
    } else if field == "rotation" {
        1.0
    } else {
        distance_scale
    }
}

/// `overrideVariableBindingEntry(field, target, owner, graph, ids)` (`bindings.ts:274`).
pub fn override_variable_binding_entry(
    field: &str,
    target: &SceneNode,
    owner: &SceneNode,
    graph: &Graph,
    ids: Option<&IndexMap<JsString, Guid>>,
) -> Result<Option<JsObject>, String> {
    let comp_scale = owner.component_scale.value().copied().unwrap_or(1.0);
    let units = numeric_binding_unit(field, comp_scale);
    let target_scale = target
        .variable_binding_scales
        .value()
        .and_then(|r| r.get(field))
        .and_then(|s| match s {
            Slot::Value(n) => Some(*n),
            Slot::Undefined => None,
        });
    let multiplier = match target_scale {
        None => 1.0,
        Some(s) => s / units,
    };
    let var_id = target.bound_variables.value().and_then(|r| r.get(field));
    variable_binding_entry(field, var_id, graph, ids, multiplier, false)
}

fn raw_consumption_entries(source: &JsObject) -> Vec<JsObject> {
    let mut fields: IndexMap<String, JsObject> = IndexMap::new();
    let mut unkeyed: Vec<JsObject> = Vec::new();
    for map_key in ["variableConsumptionMap", "parameterConsumptionMap"] {
        let Some(JsValue::Object(map_obj)) = source.get(map_key) else {
            continue;
        };
        let Some(JsValue::Array(entries)) = map_obj.get("entries") else {
            continue;
        };
        for item in entries {
            let JsValue::Object(entry) = item else {
                continue;
            };
            match entry.get("variableField") {
                Some(JsValue::String(u)) if !u.is_empty() => {
                    fields.insert(String::from_utf16_lossy(u), entry.clone());
                }
                _ => unkeyed.push(entry.clone()),
            }
        }
    }
    let mut out = unkeyed;
    out.extend(fields.into_values());
    out
}

/// `exportedVariableConsumptionEntries(node, graph, ids)` (`bindings.ts:289`).
pub fn exported_variable_consumption_entries(
    node: &SceneNode,
    graph: &Graph,
    ids: Option<&IndexMap<JsString, Guid>>,
) -> Result<Vec<JsObject>, String> {
    let mut fields: IndexSet<String> = IndexSet::new();
    if let Some(bound) = node.bound_variables.value() {
        for (k, _) in &bound.0 {
            fields.insert(k.to_string());
        }
    }
    let raw = effective_figma_raw_node_fields(node);
    for entry in raw_consumption_entries(&raw) {
        let data_type = match entry.get("variableData") {
            Some(JsValue::Object(vd)) => match vd.get("dataType") {
                Some(JsValue::String(u)) => Some(String::from_utf16_lossy(u)),
                _ => None,
            },
            _ => None,
        };
        if !matches!(data_type.as_deref(), Some("ALIAS" | "EXPRESSION")) {
            continue;
        }
        if let Some(JsValue::String(u)) = entry.get("variableField")
            && let Some(field) = scene_field_for(&String::from_utf16_lossy(u))
        {
            fields.insert(field.to_owned());
        }
    }
    let is_scaled_instance = matches!(node.type_.value(), Some(NodeType::Instance))
        && node.component_scale.value().copied().unwrap_or(1.0) != 1.0;
    let mut out = Vec::new();
    for field in fields {
        let scale = node
            .variable_binding_scales
            .value()
            .and_then(|r| r.get(&field))
            .and_then(|s| match s {
                Slot::Value(n) => Some(*n),
                Slot::Undefined => None,
            })
            .unwrap_or(1.0);
        let divisor = if field == "opacity" {
            OPACITY_UNIT_PER_PERCENT
        } else {
            1.0
        };
        let multiplier = scale / divisor;
        let var_id = node.bound_variables.value().and_then(|r| r.get(&field));
        if let Some(entry) =
            variable_binding_entry(&field, var_id, graph, ids, multiplier, is_scaled_instance)?
        {
            out.push(entry);
        }
    }
    Ok(out)
}
