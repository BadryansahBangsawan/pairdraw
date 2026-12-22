//! The Rust port of `rust/parity/app-design-extras/driver.ts`: the same JSON script, executed on
//! `rust/shared/app-design-extras`.

use std::collections::{HashMap, HashSet};

use app_design_extras::design_check::{
    DESIGN_ISSUE_SEVERITIES, DesignCheckEditor, DesignCheckMessages, DesignCheckPreferences,
    DesignCheckSession, PageChecks, PageChecksHost, count_issues, group_issues_by_rule,
    highlight_for_issue, issue_action, issue_allowance, issue_detail, issue_swatch, issues_within,
    page_of, rule_help, rule_title, to_design_issues,
};
use app_design_extras::report::Notices;
use app_design_extras::text::js_string_of;
use app_design_extras::tokens::conditions::{
    CONDITION_KINDS, ModeCondition, change_condition_kind, is_automatic_condition,
    mode_condition_css, parse_mode_condition,
};
use app_design_extras::tokens::copy::{NoticeLevel, TokenCopyHost, copy_tokens, issue_subject};
use app_design_extras::tokens::css_expression::{CssExpressionPreview, css_expression_preview};
use app_design_extras::tokens::css_sync::{
    TokenCssHost, TokenCssLink, TokenCssState, apply_token_css_review, disk_changed,
    is_writable_link, push_token_css, record_token_css_link, restore_token_css_link,
    resync_token_css, set_token_css_link, token_css_drift, token_drift_key, unlink_token_css,
    watch_token_css,
};
use app_design_extras::tokens::design_tokens::{
    DESIGN_TOKEN_FILE_ACCEPT, TokenArchiveHost, TokenFile, export_design_token_archive,
    is_design_token_file_name, read_design_token_files,
};
use app_design_extras::tokens::dialog::{
    VariablesDialogState, import_token_files, open_variables_dialog, pending_token_import,
};
use app_design_extras::tokens::feature_label::feature_label;
use app_design_extras::tokens::follow::{recorded_token_css, stop_following_token_css};
use app_design_extras::tokens::locations::{
    SessionLocations, TokenSourceLocation, token_source_location_key,
};
use app_design_extras::tokens::model::{
    alias_candidates, css_reference_candidates, formula_candidates, group_tree, in_group,
    mode_attribute_text, mode_condition_placeholder, name_in_group, parse_token_value_text,
    reference_pill_name, reordered_variable_ids, search_token_ids, token_groups, token_value_text,
};
use app_design_extras::tokens::scopes::SCOPES_BY_TYPE;
use app_design_extras::tokens::sheet_patch::{patch_token_stylesheet, sync_token_stylesheet};
use app_design_extras::tokens::value_editor::{
    ParsedFormulaValue, TokenFormulaActions, parse_token_editor_text, token_editor_text,
};
use app_design_extras::values::{collection_from_json, variable_from_json, variable_to_json};
use app_design_extras::{Editor, from_js, json_stringify, number_to_string, to_js};
use core_editor::R;
use core_editor::e7::fixes::LintFix;
use scene_graph::scene::variables::model::{Collection, VarValue, Variable};
use scene_graph::scene::{
    Delivery, Graph, IdGen,
    token_sources::{read_token_sources, token_sources_plugin_data},
};
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};
use serde_json::{Map, Value, json};

type Js = JsString;

fn js(text: &str) -> Js {
    JsString::from(text)
}

fn text_of(id: &Js) -> String {
    String::from_utf16_lossy(&id.0)
}

fn invalid_script() -> String {
    json_stringify(&json!({"error": "invalid script"}))
}

fn text_field(value: Option<&Value>, fallback: &str) -> String {
    value
        .and_then(Value::as_str)
        .map_or_else(|| fallback.to_owned(), str::to_owned)
}

fn bool_field(value: Option<&Value>, fallback: bool) -> bool {
    value.and_then(Value::as_bool).unwrap_or(fallback)
}

fn num_field(value: Option<&Value>, fallback: f64) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(fallback)
}

fn list_field(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn record_field(value: Option<&Value>) -> Map<String, Value> {
    match value {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    }
}

fn strings_field(value: Option<&Value>) -> Vec<String> {
    list_field(value)
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_owned())
        .collect()
}

// --- graph fixtures ---------------------------------------------------------------------------

fn build_graph(spec: &Value) -> R<Graph> {
    let counter = std::rc::Rc::new(std::cell::RefCell::new(0u32));
    let id_counter = std::rc::Rc::clone(&counter);
    let id_gen: IdGen = std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
        let mut next = id_counter.borrow_mut();
        *next += 1;
        format!("0:{next}")
    }));
    let mut graph = Graph::new(id_gen).map_err(|error| error.to_string())?;
    for page in list_field(spec.get("pages")) {
        graph
            .add_page(&js(&text_field(Some(page), "")))
            .map_err(|error| error.to_string())?;
    }
    let pages = graph.get_pages(false);
    let nodes = list_field(spec.get("nodes"));
    let mut accepted: Vec<(String, &Value)> = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    for node in nodes {
        let id = text_field(node.get("id"), "");
        if id.is_empty() || ids.contains(&id) {
            continue;
        }
        let Some(parent) = resolve_parent(node.get("parent"), &pages, &ids) else {
            continue;
        };
        let raw_kind = text_field(node.get("type"), "FRAME");
        let kind = if matches!(
            raw_kind.as_str(),
            "BOOLEAN_OPERATION"
                | "CANVAS"
                | "COMPONENT"
                | "COMPONENT_SET"
                | "CONNECTOR"
                | "ELLIPSE"
                | "FRAME"
                | "GROUP"
                | "INSTANCE"
                | "LINE"
                | "POLYGON"
                | "RECTANGLE"
                | "ROUNDED_RECTANGLE"
                | "SCRIPT"
                | "SECTION"
                | "SHAPE_WITH_TEXT"
                | "SLICE"
                | "STAR"
                | "STICKY"
                | "TEXT"
                | "VECTOR"
        ) {
            raw_kind
        } else {
            "FRAME".to_owned()
        };
        graph
            .create_node_with_id(&js(&id), &kind, parent.as_ref(), &NodePatch(Vec::new()))
            .map_err(|error| error.to_string())?;
        ids.insert(id.clone());
        accepted.push((id, node));
    }
    for (node_id, node) in accepted {
        let id = js(&node_id);
        let mut fields: Vec<NodeField> = Vec::new();
        if let Some(name) = node.get("name").and_then(Value::as_str) {
            fields.push(NodeField::Name(Slot::Value(js(name))));
        }
        if let Some(visible) = node.get("visible").and_then(Value::as_bool) {
            fields.push(NodeField::Visible(Slot::Value(visible)));
        }
        if let Some(font_size) = node.get("fontSize").and_then(Value::as_f64) {
            fields.push(NodeField::Fontsize(Slot::Value(font_size)));
        }
        if let Some(width) = node.get("width").and_then(Value::as_f64) {
            fields.push(NodeField::Width(Slot::Value(width)));
        }
        if let Some(height) = node.get("height").and_then(Value::as_f64) {
            fields.push(NodeField::Height(Slot::Value(height)));
        }
        if !fields.is_empty() {
            graph
                .update_node(&id, NodePatch(fields))
                .map_err(|error| error.to_string())?;
        }
    }
    for collection in list_field(spec.get("collections")) {
        let collection = collection_from_json(collection)?;
        graph
            .add_collection(collection)
            .map_err(|error| error.to_string())?;
    }
    for raw_variable in list_field(spec.get("variables")) {
        let collection_id = raw_variable
            .get("collectionId")
            .and_then(Value::as_str)
            .unwrap_or("");
        if let Some(collection) = list_field(spec.get("collections"))
            .iter()
            .find(|collection| collection.get("id").and_then(Value::as_str) == Some(collection_id))
        {
            match collection.get("variableIds") {
                None => {
                    return Err(
                        "Cannot read properties of undefined (reading 'includes')".to_owned()
                    );
                }
                Some(Value::Null) => {
                    return Err("Cannot read properties of null (reading 'includes')".to_owned());
                }
                _ => {}
            }
        }
        let variable = variable_from_json(raw_variable)?;
        graph
            .add_variable(variable)
            .map_err(|error| error.to_string())?;
    }
    if let Some(Value::Array(sources)) = spec.get("tokenSources") {
        let sources_js: Vec<js_value::JsValue> = sources.iter().map(to_js).collect();
        let entries =
            token_sources_plugin_data(&graph, &sources_js).map_err(|error| error.to_string())?;
        let root = graph.root_id().clone();
        graph
            .update_node(
                &root,
                NodePatch(vec![NodeField::Plugindata(Slot::Value(entries))]),
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(graph)
}

/// A raw graph collection/variable from the script fixture.
fn raw_graph_items<'a>(script: &'a Value, key: &str) -> &'a [Value] {
    list_field(script.get("graph").and_then(|graph| graph.get(key)))
}

fn raw_variable_by_id<'a>(variables: &'a [Value], id: &str) -> Option<&'a Value> {
    variables
        .iter()
        .rev()
        .find(|variable| variable.get("id").and_then(Value::as_str) == Some(id))
}

fn has_explicit_web_name(raw: &Value) -> bool {
    let Some(web) = raw
        .get("codeSyntax")
        .and_then(|code| code.get("WEB"))
        .and_then(Value::as_str)
    else {
        return false;
    };
    let trimmed = web.trim();
    if trimmed.starts_with("--") && trimmed.len() > 2 {
        return !trimmed.chars().any(char::is_whitespace);
    }
    if let Some(inner) = trimmed
        .strip_prefix("var(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let inner = inner.trim();
        return inner.starts_with("--")
            && inner.len() > 2
            && !inner.chars().any(char::is_whitespace);
    }
    false
}

/// `variableCSSNames(collectionVariables(graph))` throws when a live variable's name is not a
/// string, and `collectionVariables` when a live collection's `variableIds` is missing.
fn check_variable_css_names(script: &Value) -> R<()> {
    let variables = raw_graph_items(script, "variables");
    for collection in raw_graph_items(script, "collections") {
        if collection.get("deleted").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let mut ids: Vec<String> = match collection.get("variableIds") {
            None => return Err("Cannot read properties of undefined (reading 'map')".to_owned()),
            Some(Value::Null) => {
                return Err("Cannot read properties of null (reading 'map')".to_owned());
            }
            Some(Value::Array(ids)) => ids
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            Some(_) => {
                return Err("collection.variableIds.map is not a function".to_owned());
            }
        };
        let collection_id = collection.get("id").and_then(Value::as_str).unwrap_or("");
        for raw in variables {
            if raw.get("collectionId").and_then(Value::as_str) != Some(collection_id) {
                continue;
            }
            let Some(id) = raw.get("id").and_then(Value::as_str) else {
                continue;
            };
            if raw.get("deleted").and_then(Value::as_bool) == Some(true) {
                ids.retain(|existing| existing != id);
            } else if !ids.iter().any(|existing| existing == id) {
                ids.push(id.to_owned());
            }
        }
        for id in ids {
            let Some(raw) = raw_variable_by_id(variables, &id) else {
                continue;
            };
            if has_explicit_web_name(raw) {
                continue;
            }
            match raw.get("name") {
                None => {
                    return Err("Cannot read properties of undefined (reading 'split')".to_owned());
                }
                Some(Value::Null) => {
                    return Err("Cannot read properties of null (reading 'split')".to_owned());
                }
                Some(Value::String(_)) => {}
                Some(_) => return Err("variable.name.split is not a function".to_owned()),
            }
        }
    }
    Ok(())
}

fn raw_collection_variables(script: &Value) -> Vec<&Value> {
    let variables = raw_graph_items(script, "variables");
    let mut out = Vec::new();
    for collection in raw_graph_items(script, "collections") {
        if collection.get("deleted").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        for id in list_field(collection.get("variableIds")) {
            if let Some(id) = id.as_str()
                && let Some(raw) = raw_variable_by_id(variables, id)
            {
                out.push(raw);
            }
        }
    }
    out
}

fn values_by_mode_read_error(values: Option<&Value>, key: &str, has_own: bool) -> Option<String> {
    match values {
        None => Some(if has_own {
            "Cannot convert undefined or null to object".to_owned()
        } else {
            format!("Cannot read properties of undefined (reading '{key}')")
        }),
        Some(Value::Null) => Some(if has_own {
            "Cannot convert undefined or null to object".to_owned()
        } else {
            format!("Cannot read properties of null (reading '{key}')")
        }),
        _ => None,
    }
}

fn check_split_names(variables: &[&Value]) -> R<()> {
    for raw in variables {
        match raw.get("name") {
            None => {
                return Err(
                    "Cannot read properties of undefined (reading 'lastIndexOf')".to_owned(),
                );
            }
            Some(Value::Null) => {
                return Err("Cannot read properties of null (reading 'lastIndexOf')".to_owned());
            }
            Some(Value::String(_)) => {}
            Some(_) => return Err("name.lastIndexOf is not a function".to_owned()),
        }
    }
    Ok(())
}

fn selected_token_group_variables(script: &Value) -> Vec<&Value> {
    let variables = raw_graph_items(script, "variables");
    if let Some(Value::Array(ids)) = script.get("variableIds") {
        return ids
            .iter()
            .filter_map(|id| id.as_str())
            .filter_map(|id| raw_variable_by_id(variables, id))
            .collect();
    }
    let collection_id = text_field(script.get("collectionId"), "");
    raw_graph_items(script, "collections")
        .iter()
        .rev()
        .find(|collection| collection.get("id").and_then(Value::as_str) == Some(&collection_id))
        .map(|collection| {
            list_field(collection.get("variableIds"))
                .iter()
                .filter_map(|id| id.as_str())
                .filter_map(|id| raw_variable_by_id(variables, id))
                .collect()
        })
        .unwrap_or_default()
}

fn check_token_groups_values(script: &Value) -> R<()> {
    let collection_id = text_field(script.get("collectionId"), "");
    let Some(collection) = raw_graph_items(script, "collections")
        .iter()
        .rev()
        .find(|collection| collection.get("id").and_then(Value::as_str) == Some(&collection_id))
    else {
        return Ok(());
    };
    let Some(first_mode) = list_field(collection.get("modes")).first() else {
        return Ok(());
    };
    let key = js_string_of(first_mode.get("modeId"));
    for raw in selected_token_group_variables(script) {
        if let Some(error) = values_by_mode_read_error(raw.get("valuesByMode"), &key, false) {
            return Err(error);
        }
    }
    Ok(())
}

fn check_candidate_resolution_values(script: &Value, op: &str) -> R<()> {
    let self_id = text_field(script.get("variableId"), "");
    let variables = raw_graph_items(script, "variables");
    let self_type = raw_variable_by_id(variables, &self_id)
        .and_then(|raw| raw.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let name_ids: HashSet<String> = if op == "css" {
        raw_collection_variables(script)
            .iter()
            .filter_map(|raw| raw.get("id").and_then(Value::as_str))
            .map(str::to_owned)
            .collect()
    } else {
        HashSet::new()
    };
    let resolved = |raw_type: &str| -> bool {
        match op {
            "css" => raw_type == "FLOAT",
            "alias" => raw_type == self_type && matches!(raw_type, "FLOAT" | "COLOR"),
            _ => {
                let allowed = if self_type == "COLOR" {
                    matches!(raw_type, "FLOAT" | "BOOLEAN" | "STRING" | "COLOR")
                } else {
                    matches!(raw_type, "FLOAT" | "BOOLEAN" | "STRING")
                };
                allowed && matches!(raw_type, "FLOAT" | "COLOR")
            }
        }
    };
    for raw in variables {
        if raw.get("deleted").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let Some(id) = raw.get("id").and_then(Value::as_str) else {
            continue;
        };
        if id == self_id {
            continue;
        }
        let raw_type = raw.get("type").and_then(Value::as_str).unwrap_or("");
        if !resolved(raw_type) {
            continue;
        }
        if op == "css" && !name_ids.contains(id) {
            continue;
        }
        if let Some(error) = values_by_mode_read_error(raw.get("valuesByMode"), "", true) {
            return Err(error);
        }
    }
    Ok(())
}

/// `for (const mode of collection.modes)` on a collection whose `modes` is missing or not a list.
fn check_collection_modes(script: &Value) -> R<()> {
    for collection in raw_graph_items(script, "collections") {
        if collection.get("deleted").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if !matches!(collection.get("modes"), Some(Value::Array(_))) {
            return Err("collection.modes is not iterable".to_owned());
        }
    }
    Ok(())
}

/// `trackTokenDrift`'s `variable.valuesByMode[modeId]`: a graph variable whose raw fixture
/// dropped `valuesByMode` throws on the first mode.
fn check_drift_values(script: &Value) -> R<()> {
    for raw in raw_collection_variables(script) {
        if raw.get("valuesByMode").is_some() {
            continue;
        }
        let collection_id = raw
            .get("collectionId")
            .and_then(Value::as_str)
            .unwrap_or("");
        let mode = raw_collection_by_id(script, collection_id)
            .and_then(|collection| collection.get("modes"))
            .and_then(Value::as_array)
            .and_then(|modes| modes.first())
            .and_then(|mode| mode.get("modeId"))
            .map(|mode| js_string_of(Some(mode)))
            .unwrap_or_default();
        return Err(format!(
            "Cannot read properties of undefined (reading '{mode}')"
        ));
    }
    Ok(())
}

fn check_token_stylesheet_values(script: &Value) -> R<()> {
    let collections = raw_graph_items(script, "collections");
    for raw in raw_collection_variables(script) {
        if raw
            .get("valuesByMode")
            .is_some_and(|value| !value.is_null())
        {
            continue;
        }
        let collection_id = raw
            .get("collectionId")
            .and_then(Value::as_str)
            .unwrap_or("");
        let default_mode = collections
            .iter()
            .rev()
            .find(|collection| collection.get("id").and_then(Value::as_str) == Some(collection_id))
            .and_then(|collection| collection.get("defaultModeId"))
            .filter(|value| !value.is_null())
            .map(|value| js_string_of(Some(value)))
            .unwrap_or_default();
        if let Some(error) =
            values_by_mode_read_error(raw.get("valuesByMode"), &default_mode, false)
        {
            return Err(error);
        }
    }
    Ok(())
}

fn check_token_slug_name(value: Option<&Value>, field: &str) -> R<()> {
    match value {
        None => Err("Cannot read properties of undefined (reading 'normalize')".to_owned()),
        Some(Value::Null) => Err("Cannot read properties of null (reading 'normalize')".to_owned()),
        Some(Value::String(_)) => Ok(()),
        Some(_) => Err(format!("{field}.normalize is not a function")),
    }
}

fn check_mode_names(script: &Value) -> R<()> {
    let collection_id = text_field(script.get("collectionId"), "");
    let Some(collection) = raw_graph_items(script, "collections")
        .iter()
        .rev()
        .find(|collection| collection.get("id").and_then(Value::as_str) == Some(&collection_id))
    else {
        return Ok(());
    };
    let mode_id = text_field(script.get("modeId"), "");
    if script.get("op").and_then(Value::as_str) == Some("modeConditionPlaceholder")
        && collection.get("defaultModeId").and_then(Value::as_str) == Some(&mode_id)
    {
        return Ok(());
    }
    let Some(mode) = list_field(collection.get("modes"))
        .iter()
        .find(|mode| mode.get("modeId").and_then(Value::as_str) == Some(mode_id.as_str()))
    else {
        return Ok(());
    };
    if collection
        .get("modeAttribute")
        .is_some_and(|value| !value.is_null())
    {
        return Ok(());
    }
    check_token_slug_name(collection.get("name"), "text")?;
    check_token_slug_name(mode.get("name"), "text")?;
    Ok(())
}

fn raw_variable_type<'a>(script: &'a Value, id: &str) -> Option<&'a Value> {
    raw_variable_by_id(raw_graph_items(script, "variables"), id).and_then(|raw| raw.get("type"))
}

fn raw_collection_by_id<'a>(script: &'a Value, collection_id: &str) -> Option<&'a Value> {
    raw_graph_items(script, "collections")
        .iter()
        .rev()
        .find(|collection| collection.get("id").and_then(Value::as_str) == Some(collection_id))
}

fn raw_active_mode(script: &Value, collection_id: &str) -> String {
    raw_collection_by_id(script, collection_id)
        .and_then(|collection| collection.get("defaultModeId"))
        .filter(|value| !value.is_null())
        .map(|value| js_string_of(Some(value)))
        .unwrap_or_default()
}

fn raw_value_in_mode<'a>(
    raw: &'a Value,
    collection: Option<&Value>,
    mode_id: &str,
) -> Option<&'a Value> {
    let values = raw.get("valuesByMode")?.as_object()?;
    if let Some(value) = values.get(mode_id) {
        return Some(value);
    }
    let default = collection
        .and_then(|collection| collection.get("defaultModeId"))
        .filter(|value| !value.is_null())
        .map(|value| js_string_of(Some(value)))
        .unwrap_or_default();
    if let Some(value) = values.get(&default) {
        return Some(value);
    }
    values.values().next()
}

fn raw_resolve_color(
    script: &Value,
    variable_id: &str,
    mode_id: Option<&str>,
    require_r: bool,
) -> Option<Value> {
    let variables = raw_graph_items(script, "variables");
    let initial = raw_variable_by_id(variables, variable_id)?;
    let initial_collection = initial
        .get("collectionId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mut id = variable_id.to_owned();
    let mut seen: HashSet<String> = HashSet::new();
    let mut followed = false;
    for _ in 0..40 {
        if !seen.insert(id.clone()) {
            return None;
        }
        let raw = raw_variable_by_id(variables, &id)?;
        let collection_id = raw
            .get("collectionId")
            .and_then(Value::as_str)
            .unwrap_or("");
        let collection = raw_collection_by_id(script, collection_id);
        let mode = match mode_id {
            Some(mode) if collection_id == initial_collection => mode.to_owned(),
            _ => raw_active_mode(script, collection_id),
        };
        let value = raw_value_in_mode(raw, collection, &mode)?;
        let map = value.as_object()?;
        if let Some(Value::String(alias)) = map.get("aliasId") {
            id = alias.clone();
            followed = true;
            continue;
        }
        if map.contains_key("expression") {
            return None;
        }
        if !value.is_object() {
            return None;
        }
        if (require_r || followed) && !map.contains_key("r") {
            return None;
        }
        return Some(value.clone());
    }
    None
}

fn replace_raw_colors(
    script: &Value,
    items: &mut [Value],
    require_r: bool,
    mode_of: impl Fn(&Value) -> Option<String>,
) {
    for item in items {
        let Some(id) = item.get("id").and_then(Value::as_str).map(str::to_owned) else {
            continue;
        };
        if item.get("color").is_none() {
            continue;
        }
        let mode = mode_of(item);
        if let Some(raw) = raw_resolve_color(script, &id, mode.as_deref(), require_r)
            && let Some(object) = item.as_object_mut()
        {
            object.insert("color".into(), raw);
        }
    }
}

fn replace_raw_group_colors(script: &Value, result: &mut Value) {
    let Some(groups) = result.as_array_mut() else {
        return;
    };
    for group in groups {
        let Some(rows) = group.get_mut("rows").and_then(Value::as_array_mut) else {
            continue;
        };
        for row in rows {
            let Some(id) = row
                .get("variable")
                .and_then(|variable| variable.get("id"))
                .and_then(Value::as_str)
                .map(str::to_owned)
            else {
                continue;
            };
            let Some(values) = row.get_mut("values").and_then(Value::as_array_mut) else {
                continue;
            };
            for value in values {
                if value.get("color").is_none() {
                    continue;
                }
                let mode = value
                    .get("modeId")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if let Some(raw) = raw_resolve_color(script, &id, mode.as_deref(), false)
                    && let Some(object) = value.as_object_mut()
                {
                    object.insert("color".into(), raw);
                }
            }
        }
    }
}

fn filter_alias_candidates(script: &Value, result: &mut Value) {
    let self_id = text_field(script.get("variableId"), "");
    let self_type = raw_variable_type(script, &self_id).cloned();
    let Some(items) = result.as_array_mut() else {
        return;
    };
    items.retain(|item| {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            return false;
        };
        raw_variable_type(script, id).cloned() == self_type
    });
}

fn filter_formula_candidates(script: &Value, result: &mut Value) {
    let self_id = text_field(script.get("variableId"), "");
    let self_color = raw_variable_type(script, &self_id).and_then(Value::as_str) == Some("COLOR");
    let mut allowed = HashSet::from(["FLOAT", "BOOLEAN", "STRING"]);
    if self_color {
        allowed.insert("COLOR");
    }
    let Some(items) = result.as_array_mut() else {
        return;
    };
    items.retain(|item| {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            return false;
        };
        raw_variable_type(script, id)
            .and_then(Value::as_str)
            .is_some_and(|raw_type| allowed.contains(raw_type))
    });
}

fn apply_raw_names(script: &Value, result: &mut Value) {
    let variables = raw_graph_items(script, "variables");
    let Some(items) = result.as_array_mut() else {
        return;
    };
    for item in items {
        let id = item.get("id").and_then(Value::as_str).map(str::to_owned);
        let Some(raw) = id.and_then(|id| raw_variable_by_id(variables, &id).cloned()) else {
            continue;
        };
        if let Some(object) = item.as_object_mut() {
            match raw.get("name") {
                Some(name) => {
                    object.insert("name".into(), name.clone());
                }
                None => {
                    object.shift_remove("name");
                }
            }
        }
    }
}

fn resolve_parent(
    parent: Option<&Value>,
    pages: &[Js],
    ids: &HashSet<String>,
) -> Option<Option<Js>> {
    match parent {
        None | Some(Value::Null) => Some(None),
        Some(value) => {
            let name = value.as_str().unwrap_or("");
            if let Some(rest) = name.strip_prefix("$page") {
                let index = rest.parse::<usize>().unwrap_or(0);
                return pages.get(index).cloned().map(Some);
            }
            ids.contains(name).then(|| Some(js(name)))
        }
    }
}

fn page_ref(graph: &Graph, value: Option<&Value>) -> String {
    let name = text_field(value, "");
    if let Some(rest) = name.strip_prefix("$page") {
        let index = rest.parse::<usize>().unwrap_or(0);
        return graph
            .get_pages(false)
            .get(index)
            .map(text_of)
            .unwrap_or_default();
    }
    name
}

fn variable_of(graph: &Graph, id: &Value) -> R<Variable> {
    let id = text_field(Some(id), "");
    graph
        .vars()
        .variables()
        .get(&js(&id))
        .cloned()
        .ok_or_else(|| format!("missing variable {id}"))
}

fn collection_of(graph: &Graph, id: &Value) -> R<Collection> {
    let id = text_field(Some(id), "");
    graph
        .vars()
        .collections()
        .get(&js(&id))
        .cloned()
        .ok_or_else(|| format!("missing collection {id}"))
}

// --- copy host -------------------------------------------------------------------------------

struct CopyDriver {
    copies: Vec<Value>,
    copied: Vec<Value>,
    toasts: Vec<Value>,
    copy_error: Option<String>,
}

impl TokenCopyHost for CopyDriver {
    fn copy_pending_text(&mut self, text: &str, format_label: Option<&str>) -> Result<(), String> {
        self.copies
            .push(format_label.map_or(Value::Null, |label| Value::String(label.to_owned())));
        // `copyPendingText` awaits the CSS promise before the browser reports a refusal.
        if text.is_empty() {
            return Err("No variables could be written as CSS".to_owned());
        }
        if let Some(error) = self.copy_error.clone() {
            return Err(error);
        }
        let mut copied = Map::new();
        if let Some(label) = format_label {
            copied.insert("label".into(), Value::String(label.to_owned()));
        }
        copied.insert("text".into(), Value::String(text.to_owned()));
        self.copied.push(Value::Object(copied));
        Ok(())
    }

    fn notice(&mut self, level: NoticeLevel, message: &str) {
        self.toasts
            .push(json!({ "kind": notice_kind(level), "message": message }));
    }
}

fn notice_kind(level: NoticeLevel) -> &'static str {
    match level {
        NoticeLevel::Info => "info",
        NoticeLevel::Warning => "warning",
        NoticeLevel::Error => "error",
    }
}

// --- archive host ----------------------------------------------------------------------------

struct ArchiveDriver {
    saves: Vec<(Vec<u8>, String, String, String, String)>,
    toasts: Vec<Value>,
}

impl TokenArchiveHost for ArchiveDriver {
    fn save_exported_file(
        &mut self,
        data: &[u8],
        name: &str,
        label: &str,
        extension: &str,
        mime: &str,
    ) -> Result<(), String> {
        self.saves.push((
            data.to_vec(),
            name.to_owned(),
            label.to_owned(),
            extension.to_owned(),
            mime.to_owned(),
        ));
        Ok(())
    }
}

impl Notices for ArchiveDriver {
    fn info(&mut self, message: &str) {
        self.toasts
            .push(json!({ "kind": "info", "message": message }));
    }
    fn warning(&mut self, message: &str) {
        self.toasts
            .push(json!({ "kind": "warning", "message": message }));
    }
    fn error(&mut self, message: &str) {
        self.toasts
            .push(json!({ "kind": "error", "message": message }));
    }
}

// --- css host --------------------------------------------------------------------------------

struct CssDriver {
    document_path: Option<String>,
    handles: HashMap<String, String>,
    /// The handle objects the script gave at the start; a handle id not in this set is
    /// `undefined` in the TS driver's `handleObjects`, so it never becomes a link's handle.
    handle_objects: HashSet<String>,
    write_errors: HashMap<String, String>,
    read_errors: HashMap<String, String>,
    locations: SessionLocations,
    has_tab: bool,
    watcher_start: u32,
    watcher_stop: u32,
    toasts: Vec<Value>,
}

impl TokenCssHost for CssDriver {
    fn now(&self) -> f64 {
        0.0
    }
    fn document_file_path(&self) -> Option<String> {
        self.document_path.clone()
    }
    fn read_path(&mut self, path: &str) -> Result<String, String> {
        self.handles
            .get(path)
            .cloned()
            .ok_or_else(|| format!("missing path {path}"))
    }
    fn write_path(&mut self, _path: &str, _text: &str) -> Result<(), String> {
        Ok(())
    }
    fn read_handle(&mut self, handle: &str) -> Result<String, String> {
        if let Some(error) = self.read_errors.get(handle) {
            return Err(error.clone());
        }
        self.handles
            .get(handle)
            .cloned()
            .ok_or_else(|| format!("missing handle {handle}"))
    }
    fn write_handle(&mut self, handle: &str, _text: &str) -> Result<(), String> {
        if let Some(error) = self.write_errors.get(handle) {
            return Err(error.clone());
        }
        Ok(())
    }
    fn can_read_handle(&mut self, _handle: &str) -> bool {
        true
    }
    fn download(&mut self, _text: &str, _name: &str) -> Result<(), String> {
        Ok(())
    }
    fn read_location(&mut self, key: &str) -> Option<TokenSourceLocation> {
        self.locations.read(key).cloned()
    }
    fn write_location(&mut self, location: TokenSourceLocation) {
        self.locations.write(location);
    }
    fn forget_location(&mut self, key: &str) {
        self.locations.forget(key);
    }
    fn has_tab(&self) -> bool {
        self.has_tab
    }
    fn resolve_expression(
        &mut self,
        _css: &str,
        _unit: &str,
        _tokens: &[(String, String)],
    ) -> Option<f64> {
        // No DOM probe in the headless driver, as `document` is undefined in Bun.
        None
    }
    fn start_watcher(&mut self, _link: &TokenCssLink, _generation: u64) -> Result<(), String> {
        self.watcher_start += 1;
        Ok(())
    }
    fn stop_watcher(&mut self) {
        self.watcher_stop += 1;
    }
    fn notice(&mut self, level: NoticeLevel, message: &str) {
        self.toasts
            .push(json!({ "kind": notice_kind(level), "message": message }));
    }
}

fn parse_handles(script: &Value) -> HashMap<String, String> {
    record_field(script.get("handles"))
        .into_iter()
        .map(|(key, value)| (key, value.as_str().unwrap_or("").to_owned()))
        .collect()
}

fn parse_string_map(script: &Value, key: &str) -> HashMap<String, String> {
    record_field(script.get(key))
        .into_iter()
        .map(|(key, value)| (key, value.as_str().unwrap_or("").to_owned()))
        .collect()
}

fn link_json(link: Option<&TokenCssLink>) -> Value {
    match link {
        None => Value::Null,
        Some(link) => json!({
            "id": link.id,
            "name": link.name,
            "path": link.path.clone().map_or(Value::Null, Value::String),
            "handle": link.handle.clone().map_or(Value::Null, Value::String),
            "text": link.text,
            "watching": link.watching,
        }),
    }
}

fn sources_json(graph: &Graph) -> Value {
    Value::Array(read_token_sources(graph).iter().map(from_js).collect())
}

// --- page checks host ------------------------------------------------------------------------

struct PagesDriverHost<'a> {
    graph: &'a Graph,
    current: String,
    pending: HashSet<String>,
    busy: bool,
    checks: HashMap<String, Vec<Value>>,
}

impl PageChecksHost for PagesDriverHost<'_> {
    fn pages(&self) -> Vec<String> {
        self.graph.get_pages(false).iter().map(text_of).collect()
    }
    fn has_node(&self, page_id: &str) -> bool {
        self.graph.node(&js(page_id)).is_some()
    }
    fn current_page_id(&self) -> String {
        self.current.clone()
    }
    fn is_pending(&self, page_id: &str) -> bool {
        self.pending.contains(page_id)
    }
    fn is_busy(&self) -> bool {
        self.busy
    }
    fn check(&mut self, page_id: &str) -> Result<Vec<Value>, String> {
        Ok(self.checks.get(page_id).cloned().unwrap_or_default())
    }
}

fn run_page_checks(script: &Value) -> R<Value> {
    let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
    let pending: HashSet<String> = list_field(script.get("pending"))
        .iter()
        .map(|id| page_ref(&graph, Some(id)))
        .collect();
    let mut checks: HashMap<String, Vec<Value>> = HashMap::new();
    for (key, value) in record_field(script.get("checks")) {
        checks.insert(
            page_ref(&graph, Some(&Value::String(key))),
            list_field(Some(&value)).to_vec(),
        );
    }
    let delays = match script.get("delays") {
        Some(Value::Object(map)) => Some((
            num_field(map.get("idle"), 0.0),
            num_field(map.get("step"), 0.0),
        )),
        _ => None,
    };
    let current = match script.get("currentPageId") {
        None | Some(Value::Null) => page_ref(&graph, Some(&Value::String("$page0".into()))),
        _ => page_ref(&graph, script.get("currentPageId")),
    };
    let mut host = PagesDriverHost {
        graph: &graph,
        current,
        pending,
        busy: false,
        checks,
    };
    let mut pages = PageChecks::new(delays);
    let mut observations: Vec<Value> = Vec::new();
    for raw_action in list_field(script.get("actions")) {
        let action = record_field(Some(raw_action));
        match text_field(action.get("action"), "").as_str() {
            "setCurrentPage" => {
                host.current = page_ref(&graph, action.get("pageId"));
            }
            "setPending" => {
                host.pending = list_field(action.get("pending"))
                    .iter()
                    .map(|id| page_ref(&graph, Some(id)))
                    .collect();
            }
            "setBusy" => {
                host.busy = bool_field(action.get("busy"), false);
            }
            "report" => {
                let page = page_ref(&graph, action.get("pageId"));
                pages.report(&page, list_field(action.get("issues")).to_vec());
            }
            "fresh" => {
                let page = page_ref(&graph, action.get("pageId"));
                let value = pages
                    .fresh(&page)
                    .cloned()
                    .map_or(Value::Null, Value::Array);
                observations.push(json!({"op": "fresh", "value": value}));
            }
            "invalidate" => {
                let page = match action.get("pageId") {
                    Some(Value::Null) => None,
                    _ => Some(page_ref(&graph, action.get("pageId"))),
                };
                pages.invalidate(&host, page.as_deref());
            }
            "invalidateAll" => pages.invalidate_all(&host),
            "start" => pages.start(&host),
            "stop" => pages.stop(),
            "fire" => {
                let fired = if pages.timer_pending {
                    pages.fire(&mut host)?;
                    1
                } else {
                    0
                };
                observations.push(json!({"op": "fire", "fired": fired}));
            }
            "queued" => observations.push(json!({"op": "queued", "value": pages.queued(&host)})),
            "notLoaded" => {
                observations.push(json!({"op": "notLoaded", "value": pages.not_loaded(&host)}))
            }
            _ => {}
        }
    }
    let results: Vec<Value> = pages
        .results
        .iter()
        .map(|(key, value)| json!([key, value]))
        .collect();
    Ok(json!({
        "active": pages.active,
        "results": results,
        "observations": observations,
    }))
}

// --- design check session ----------------------------------------------------------------

struct SessionHost {
    graph: Graph,
    editor: Editor,
    interactive: bool,
    fix_override: Option<f64>,
    highlights: Vec<Value>,
    switched: Vec<String>,
    selected: Vec<String>,
    revealed: Vec<String>,
    fixes: Vec<Value>,
}

impl DesignCheckEditor for SessionHost {
    fn graph(&self) -> &Graph {
        &self.graph
    }
    fn is_interactive_editing(&self) -> bool {
        self.interactive
    }
    fn set_design_issue_highlight(&mut self, highlight: Option<Value>) {
        self.highlights.push(highlight.unwrap_or(Value::Null));
    }
    fn switch_page(&mut self, page_id: &str) -> Result<(), String> {
        self.switched.push(page_id.to_owned());
        Ok(())
    }
    fn select(&mut self, ids: &[String]) {
        self.selected = ids.to_vec();
    }
    fn reveal_nodes(&mut self, ids: &[String]) {
        self.revealed = ids.to_vec();
    }
    fn apply_lint_fixes(&mut self, requests: &[(JsString, LintFix)]) -> Result<f64, String> {
        if let Some(count) = self.fix_override.take() {
            return Ok(count);
        }
        core_editor::e7::fixes::apply_lint_fixes(&mut self.editor, &mut self.graph, requests)
    }
}

struct QueueHost<'a> {
    graph: &'a Graph,
    current_page_id: String,
    agent_editing: bool,
}

impl PageChecksHost for QueueHost<'_> {
    fn pages(&self) -> Vec<String> {
        self.graph.get_pages(false).iter().map(text_of).collect()
    }
    fn has_node(&self, page_id: &str) -> bool {
        self.graph.node(&js(page_id)).is_some()
    }
    fn current_page_id(&self) -> String {
        self.current_page_id.clone()
    }
    fn is_pending(&self, _page_id: &str) -> bool {
        false
    }
    fn is_busy(&self) -> bool {
        self.agent_editing
    }
    fn check(&mut self, _page_id: &str) -> Result<Vec<Value>, String> {
        Ok(Vec::new())
    }
}

fn resolve_issue_page(graph: &Graph, issue: &Value) -> Value {
    let mut out = issue.clone();
    if let Some(object) = out.as_object_mut()
        && let Some(Value::String(page)) = object.get("pageId")
        && page.starts_with("$page")
    {
        let resolved = page_ref(graph, Some(&Value::String(page.clone())));
        object.insert("pageId".into(), Value::String(resolved));
    }
    out
}

fn run_design_check(script: &Value) -> R<Value> {
    let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
    let current = match script.get("currentPageId") {
        None => graph
            .get_pages(false)
            .first()
            .map(text_of)
            .unwrap_or_default(),
        Some(_) => page_ref(&graph, script.get("currentPageId")),
    };
    let prefs = record_field(script.get("preferences"));
    let preferences = DesignCheckPreferences {
        preset: text_field(prefs.get("preset"), "recommended"),
        disabled_rules: strings_field(prefs.get("disabledRules")),
    };
    let editor = Editor::new(&graph).map_err(|error| error.to_string())?;
    let mut host = SessionHost {
        graph,
        editor,
        interactive: false,
        fix_override: None,
        highlights: Vec::new(),
        switched: Vec::new(),
        selected: Vec::new(),
        revealed: Vec::new(),
        fixes: Vec::new(),
    };
    let mut session = DesignCheckSession::new(&mut host, current, preferences);
    let mut holders: Vec<u64> = Vec::new();
    for raw_action in list_field(script.get("actions")) {
        let action = record_field(Some(raw_action));
        match text_field(action.get("action"), "").as_str() {
            "setPanelVisible" => {
                session.set_panel_visible(&mut host, bool_field(action.get("visible"), false))?
            }
            "holdChecks" => holders.push(session.hold_checks(&mut host)?),
            "releaseChecks" => {
                let index = num_field(action.get("index"), 0.0) as usize;
                if let Some(id) = holders.get(index) {
                    session.release_checks(&mut host, *id)?;
                }
            }
            "setDocumentScope" => {
                session.set_document_scope(&mut host, bool_field(action.get("on"), false))?
            }
            "setPreferences" => {
                session.set_preferences(
                    &mut host,
                    DesignCheckPreferences {
                        preset: text_field(action.get("preset"), "recommended"),
                        disabled_rules: strings_field(action.get("disabledRules")),
                    },
                )?;
            }
            "setCurrentPage" => {
                let page = page_ref(&host.graph, action.get("pageId"));
                session.set_current_page(&mut host, &page)?;
            }
            "sceneChanged" => session.scene_changed(&mut host)?,
            "checkNow" => session.check_now(&mut host)?,
            "highlight" => {
                let issue = action.get("issue").filter(|value| !value.is_null());
                session.highlight_issue(&mut host, issue);
            }
            "openIssue" => {
                let issue =
                    resolve_issue_page(&host.graph, action.get("issue").unwrap_or(&Value::Null));
                session.open_issue(&mut host, &issue)?;
            }
            "applyFixes" => {
                host.fix_override = action.get("count").map(|count| num_field(Some(count), 0.0));
                let requests = list_field(action.get("requests")).to_vec();
                host.fixes.push(Value::Array(requests.clone()));
                session.apply_fixes(&mut host, &requests)?;
            }
            "undo" => host.editor.undo_or_redo(&mut host.graph, false)?,
            "redo" => host.editor.undo_or_redo(&mut host.graph, true)?,
            "holdForAgent" => {
                session.hold_for_agent(&mut host, bool_field(action.get("editing"), false))?
            }
            "graphReplaced" => session.graph_replaced(&mut host)?,
            "updateNode" => {
                let id = js(&text_field(action.get("id"), ""));
                let name = js(&text_field(action.get("name"), ""));
                host.graph
                    .update_node(&id, NodePatch(vec![NodeField::Name(Slot::Value(name))]))
                    .map_err(|error| error.to_string())?;
                for (delivery, _) in host.graph.drain() {
                    if let Delivery::Node(event) = delivery {
                        session.node_event(&mut host, &event);
                    }
                }
            }
            "deleteNode" => {
                let id = js(&text_field(action.get("id"), ""));
                host.graph
                    .delete_node(&id)
                    .map_err(|error| error.to_string())?;
                for (delivery, _) in host.graph.drain() {
                    if let Delivery::Node(event) = delivery {
                        session.node_event(&mut host, &event);
                    }
                }
            }
            "setInteractive" => host.interactive = bool_field(action.get("value"), false),
            "fire" => session.fire(&mut host)?,
            "dispose" => session.dispose(),
            _ => {}
        }
    }
    let snapshot = match &session.snapshot {
        None => Value::Null,
        Some(snapshot) => json!({"pageId": snapshot.page_id, "issues": snapshot.issues}),
    };
    let queue_host = QueueHost {
        graph: &host.graph,
        current_page_id: session.current_page_id.clone(),
        agent_editing: session.agent_editing,
    };
    let queued = session.pages.queued(&queue_host);
    let not_loaded = session.pages.not_loaded(&queue_host);
    let results: Vec<Value> = session
        .pages
        .results
        .iter()
        .map(|(key, value)| json!([key, value]))
        .collect();
    Ok(json!({
        "snapshot": snapshot,
        "enabled": session.enabled,
        "panelVisible": session.panel_visible,
        "documentScope": session.document_scope,
        "focusedIssueId": session.focused_issue_id.clone().map_or(Value::Null, Value::String),
        "pages": {
            "active": session.pages.active,
            "results": results,
            "queued": queued,
            "notLoaded": not_loaded,
        },
        "log": {
            "highlights": host.highlights,
            "switched": host.switched,
            "selected": host.selected,
            "revealed": host.revealed,
            "fixes": host.fixes,
        },
    }))
}

// --- css sync and follow ---------------------------------------------------------------

fn run_css_sync(script: &Value) -> R<Value> {
    let mut graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
    let handles = parse_handles(script);
    let document_path = script
        .get("documentPath")
        .filter(|value| !value.is_null())
        .map(|value| value.as_str().unwrap_or("").to_owned());
    let has_tab = bool_field(script.get("hasTab"), true);
    let handle_objects: HashSet<String> = handles.keys().cloned().collect();
    let mut host = CssDriver {
        document_path,
        handles: handles.clone(),
        handle_objects,
        write_errors: parse_string_map(script, "writeErrors"),
        read_errors: parse_string_map(script, "readErrors"),
        locations: SessionLocations::default(),
        has_tab,
        watcher_start: 0,
        watcher_stop: 0,
        toasts: Vec::new(),
    };
    let mut editor = Editor::new(&graph).map_err(|error| error.to_string())?;
    let mut state = TokenCssState::default();
    let mut observations: Vec<Value> = Vec::new();
    for raw_action in list_field(script.get("actions")) {
        let action = record_field(Some(raw_action));
        match text_field(action.get("action"), "").as_str() {
            "setLink" => {
                let handle_id = action
                    .get("handle")
                    .filter(|value| !value.is_null())
                    .map(|value| value.as_str().unwrap_or("").to_owned());
                let handle = handle_id
                    .as_ref()
                    .filter(|id| host.handle_objects.contains(*id))
                    .cloned();
                let path = action
                    .get("path")
                    .filter(|value| !value.is_null())
                    .map(|value| value.as_str().unwrap_or("").to_owned());
                let text = match action.get("text") {
                    Some(value) if !value.is_null() => value.as_str().unwrap_or("").to_owned(),
                    _ => handle_id
                        .as_ref()
                        .and_then(|id| handles.get(id).cloned())
                        .unwrap_or_default(),
                };
                let link = TokenCssLink {
                    id: text_field(action.get("id"), ""),
                    name: text_field(action.get("name"), "tokens.css"),
                    path,
                    handle,
                    text,
                    watching: bool_field(action.get("watching"), false),
                };
                set_token_css_link(&mut state, &mut host, Some(link));
            }
            "setNull" => set_token_css_link(&mut state, &mut host, None),
            "refreshLinkText" => {
                if let Some(link) = state.link.as_mut()
                    && let Some(handle) = &link.handle
                {
                    link.text = host.handles.get(handle).cloned().unwrap_or_default();
                }
            }
            "drift" => {
                if state.link.is_some() {
                    check_drift_values(script)?;
                }
                let drift = token_css_drift(
                    &graph,
                    &mut state,
                    &mut host,
                    bool_field(action.get("reread"), false),
                )?;
                observations.push(json!({
                    "op": "drift",
                    "value": drift.map_or(Value::Null, Value::Array),
                }));
            }
            "unlink" => unlink_token_css(&mut editor, &mut graph, &mut state, &mut host)?,
            "writeLocation" => {
                let source_id = text_field(action.get("sourceId"), "");
                let root = text_of(graph.root_id());
                let key = token_source_location_key(&root, &source_id);
                let path = action
                    .get("path")
                    .filter(|value| !value.is_null())
                    .map(|value| value.as_str().unwrap_or("").to_owned());
                let handle = action
                    .get("handle")
                    .filter(|value| !value.is_null())
                    .map(|value| value.as_str().unwrap_or("").to_owned())
                    .filter(|id| host.handle_objects.contains(id));
                host.write_location(TokenSourceLocation {
                    key,
                    path,
                    handle,
                    watching: bool_field(action.get("watching"), false),
                });
            }
            "restore" => restore_token_css_link(&graph, &mut state, &mut host)?,
            "watch" => watch_token_css(
                &graph,
                &mut state,
                &mut host,
                bool_field(action.get("watching"), false),
            )?,
            "applyReview" => {
                let choices: Vec<(String, String)> = record_field(action.get("choices"))
                    .into_iter()
                    .map(|(key, value)| (key, text_field(Some(&value), "")))
                    .collect();
                let result = apply_token_css_review(
                    &mut editor,
                    &mut graph,
                    &mut state,
                    &mut host,
                    &choices,
                )?;
                observations.push(json!({
                    "op": "applyReview",
                    "value": resync_json(result),
                }));
            }
            "recordLink" => {
                record_token_css_link(&mut editor, &mut graph, &mut state, &mut host)?;
                observations.push(json!({"op": "recordLink"}));
            }
            "resync" => {
                let result = resync_token_css(&mut editor, &mut graph, &mut state, &mut host)?;
                observations.push(json!({
                    "op": "resync",
                    "value": resync_json(result),
                }));
            }
            "push" => {
                let result = push_token_css(&mut editor, &mut graph, &mut state, &mut host)?;
                observations.push(json!({
                    "op": "push",
                    "value": push_json(result),
                }));
            }
            "diskChanged" => {
                disk_changed(&mut editor, &mut graph, &mut state, &mut host, "en")?;
                observations.push(json!({"op": "diskChanged"}));
            }
            "setHandle" => {
                let handle = text_field(action.get("handle"), "");
                host.handles
                    .insert(handle, text_field(action.get("text"), ""));
            }
            "undo" => {
                editor.undo_or_redo(&mut graph, false)?;
                observations.push(json!({"op": "undo"}));
            }
            "redo" => {
                editor.undo_or_redo(&mut graph, true)?;
                observations.push(json!({"op": "redo"}));
            }
            _ => {}
        }
    }
    let mut out = json!({
        "link": link_json(state.link.as_ref()),
        "observations": observations,
        "toasts": host.toasts,
        "watch": {"start": host.watcher_start, "stop": host.watcher_stop},
        "sources": sources_json(&graph),
    });
    if bool_field(script.get("reportGraph"), false) {
        let mut variables = Map::new();
        for (id, variable) in graph.vars().variables() {
            let encoded = variable_to_json(variable);
            variables.insert(
                text_of(id),
                encoded.get("valuesByMode").cloned().unwrap_or(Value::Null),
            );
        }
        overlay_raw_color_extras(script, &mut variables);
        if let Some(object) = out.as_object_mut() {
            object.insert("variables".into(), Value::Object(variables));
        }
    }
    Ok(out)
}

/// The TS graph keeps extra keys of a color object (`{r, G, b, a}`); the Rust graph stores the
/// four channels. Restore the raw object when its channels still match the graph's color.
fn overlay_raw_color_extras(script: &Value, variables: &mut Map<String, Value>) {
    let raw_variables = raw_graph_items(script, "variables");
    for (id, modes) in variables.iter_mut() {
        let Some(raw) = raw_variable_by_id(raw_variables, id) else {
            continue;
        };
        let Some(raw_modes) = raw.get("valuesByMode").and_then(Value::as_object) else {
            continue;
        };
        let Some(modes) = modes.as_object_mut() else {
            continue;
        };
        for (mode, value) in modes.iter_mut() {
            let Some(raw_value) = raw_modes.get(mode).and_then(Value::as_object) else {
                continue;
            };
            let Some(out) = value.as_object() else {
                continue;
            };
            if !out.contains_key("r") {
                continue;
            }
            let has_extra = raw_value
                .keys()
                .any(|key| !matches!(key.as_str(), "r" | "g" | "b" | "a"));
            if !has_extra {
                continue;
            }
            let channel = |key: &str, default: f64| -> Option<f64> {
                match raw_value.get(key) {
                    None => Some(default),
                    Some(value) => value.as_f64(),
                }
            };
            let same = channel("r", 0.0) == out.get("r").and_then(Value::as_f64)
                && channel("g", 0.0) == out.get("g").and_then(Value::as_f64)
                && channel("b", 0.0) == out.get("b").and_then(Value::as_f64)
                && channel("a", 0.0) == out.get("a").and_then(Value::as_f64);
            if same {
                *value = Value::Object(raw_value.clone());
            }
        }
    }
}

fn resync_json(result: Option<app_design_extras::tokens::css_sync::TokenCssResync>) -> Value {
    match result {
        None => Value::Null,
        Some(result) => json!({
            "applied": result.applied,
            "review": result.review,
        }),
    }
}

fn push_json(result: Option<app_design_extras::tokens::css_sync::TokenCSSPush>) -> Value {
    match result {
        None => Value::Null,
        Some(result) => json!({
            "updated": result.updated,
            "added": result.added,
            "inPlace": result.in_place,
            "issues": result.issues,
        }),
    }
}

fn run_follow(script: &Value) -> R<Value> {
    let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
    let handles = parse_handles(script);
    let document_path = script
        .get("documentPath")
        .filter(|value| !value.is_null())
        .map(|value| value.as_str().unwrap_or("").to_owned());
    let handle_objects: HashSet<String> = handles.keys().cloned().collect();
    let mut host = CssDriver {
        document_path,
        handles,
        handle_objects,
        write_errors: HashMap::new(),
        read_errors: HashMap::new(),
        locations: SessionLocations::default(),
        has_tab: true,
        watcher_start: 0,
        watcher_stop: 0,
        toasts: Vec::new(),
    };
    let mut state = TokenCssState::default();
    if bool_field(script.get("markLinked"), false) {
        app_design_extras::tokens::css_sync::mark_token_css_linked(&mut state);
    }
    for raw_action in list_field(script.get("actions")) {
        let action = record_field(Some(raw_action));
        match text_field(action.get("action"), "").as_str() {
            "finish" => recorded_token_css(
                &graph,
                &mut state,
                &mut host,
                &text_field(action.get("status"), ""),
                action.get("kind").and_then(Value::as_str),
            )?,
            "dispose" => stop_following_token_css(&mut state, &mut host),
            "writeLocation" => {
                let source_id = text_field(action.get("sourceId"), "");
                let root = text_of(graph.root_id());
                let key = token_source_location_key(&root, &source_id);
                let path = action
                    .get("path")
                    .filter(|value| !value.is_null())
                    .map(|value| value.as_str().unwrap_or("").to_owned());
                let handle = action
                    .get("handle")
                    .filter(|value| !value.is_null())
                    .map(|value| value.as_str().unwrap_or("").to_owned())
                    .filter(|id| host.handle_objects.contains(id));
                host.write_location(TokenSourceLocation {
                    key,
                    path,
                    handle,
                    watching: bool_field(action.get("watching"), false),
                });
            }
            _ => {}
        }
    }
    Ok(json!({
        "link": link_json(state.link.as_ref()),
        "sources": sources_json(&graph),
        "toasts": host.toasts,
    }))
}

// --- value editor formula seam ------------------------------------------------------------

struct FormulaSeam {
    parsed: Map<String, Value>,
}

impl TokenFormulaActions for FormulaSeam {
    fn parse(&self, _mode_id: &str, source: &str) -> Result<ParsedFormulaValue, String> {
        if let Some(found) = self.parsed.get(source) {
            let entries: Vec<(String, Value)> = found
                .as_object()
                .map(|map| {
                    map.iter()
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect()
                })
                .unwrap_or_default();
            return Ok(ParsedFormulaValue::from_entries(entries));
        }
        let source = Value::String(source.to_owned());
        Ok(ParsedFormulaValue::new(source.clone(), source))
    }

    fn format(&self, value: &Value) -> String {
        match value {
            Value::String(text) => format!("\"{text}\""),
            Value::Number(number) => number_to_string(number.as_f64().unwrap_or(f64::NAN)),
            Value::Bool(flag) => flag.to_string(),
            Value::Null => "null".to_owned(),
            Value::Object(map) => {
                if let Some(Value::String(alias)) = map.get("aliasId") {
                    return format!("{{{alias}}}");
                }
                if map.get("r").is_some_and(Value::is_number) {
                    return "color".to_owned();
                }
                "object".to_owned()
            }
            Value::Array(_) => "object".to_owned(),
        }
    }
}

fn var_value_from_json(value: Option<&Value>) -> Option<VarValue> {
    match value? {
        Value::Number(number) => Some(VarValue::Num(number.as_f64().unwrap_or(f64::NAN))),
        Value::String(text) => Some(VarValue::Str(js(text))),
        Value::Bool(flag) => Some(VarValue::Bool(*flag)),
        Value::Object(map) => {
            if let Some(Value::String(alias)) = map.get("aliasId") {
                return Some(VarValue::Alias(js(alias)));
            }
            let (Some(r), Some(g), Some(b), Some(a)) = (
                map.get("r").and_then(Value::as_f64),
                map.get("g").and_then(Value::as_f64),
                map.get("b").and_then(Value::as_f64),
                map.get("a").and_then(Value::as_f64),
            ) else {
                return None;
            };
            Some(VarValue::Color(scene_graph::types::Color { r, g, b, a }))
        }
        Value::Null => None,
        Value::Array(_) => None,
    }
}

fn value_of_var(value: Option<VarValue>) -> Value {
    match value {
        Some(VarValue::Num(number)) => {
            serde_json::Number::from_f64(number).map_or(Value::Null, Value::Number)
        }
        Some(VarValue::Str(text)) => Value::String(text_of(&text)),
        Some(VarValue::Bool(flag)) => Value::Bool(flag),
        _ => Value::Null,
    }
}

/// `modeValue` walks `collection.modes`; a `null` value in `valuesByMode` reaches `'expression' in
/// value` and throws before any row is produced.
fn check_null_token_group_values(script: &Value, variables: &[Variable]) -> R<()> {
    let collection_id = text_field(script.get("collectionId"), "");
    let Some(collection) = raw_collection_by_id(script, &collection_id) else {
        return Ok(());
    };
    let raw_variables = raw_graph_items(script, "variables");
    let mode_keys: Vec<String> = list_field(collection.get("modes"))
        .iter()
        .map(|mode| match mode.get("modeId") {
            Some(Value::String(id)) => id.clone(),
            Some(Value::Null) => "null".to_owned(),
            None => "undefined".to_owned(),
            Some(other) => other.to_string(),
        })
        .collect();
    for variable in variables {
        let id = text_of(&variable.id);
        let Some(raw) = raw_variable_by_id(raw_variables, &id) else {
            continue;
        };
        let Some(values) = raw.get("valuesByMode").and_then(Value::as_object) else {
            continue;
        };
        for key in &mode_keys {
            if values.get(key).is_some_and(Value::is_null) {
                return Err(
                    "Cannot use 'in' operator to search for 'expression' in null".to_owned(),
                );
            }
        }
    }
    Ok(())
}

/// A stored object that is neither an expression, alias nor color takes `modeValue`'s generic
/// object branch: `css` is black and `color` keeps the object as written (`{AliasId:...}`).
fn restore_unknown_object_values(script: &Value, collection: &Collection, groups: &mut [Value]) {
    let raw_variables = raw_graph_items(script, "variables");
    let raw_modes = raw_collection_by_id(script, &text_of(&collection.id))
        .map(|raw| list_field(raw.get("modes")).to_vec())
        .unwrap_or_default();
    for group in groups {
        let Some(rows) = group.get_mut("rows").and_then(Value::as_array_mut) else {
            continue;
        };
        for row in rows {
            let Some(id) = row
                .get("variable")
                .and_then(|variable| variable.get("id"))
                .and_then(Value::as_str)
                .map(str::to_owned)
            else {
                continue;
            };
            let Some(raw_variable) = raw_variable_by_id(raw_variables, &id) else {
                continue;
            };
            let Some(raw_values) = raw_variable.get("valuesByMode").and_then(Value::as_object)
            else {
                continue;
            };
            let Some(values) = row.get_mut("values").and_then(Value::as_array_mut) else {
                continue;
            };
            for (index, value) in values.iter_mut().enumerate() {
                let Some(mode) = raw_modes.get(index) else {
                    continue;
                };
                let key = match mode.get("modeId") {
                    Some(Value::String(id)) => id.clone(),
                    Some(Value::Null) | None => "null".to_owned(),
                    Some(other) => other.to_string(),
                };
                let Some(raw_value @ Value::Object(object)) = raw_values.get(&key) else {
                    continue;
                };
                if object.contains_key("expression")
                    || object.contains_key("aliasId")
                    || object.contains_key("r")
                {
                    continue;
                }
                let Some(out) = value.as_object_mut() else {
                    continue;
                };
                out.insert("css".into(), Value::String("#000000".into()));
                out.insert("color".into(), raw_value.clone());
            }
        }
    }
}

/// The `modeId` each row's value carries is the raw collection mode's `modeId` (`null` stays
/// `null`, a missing one is omitted by `JSON.stringify`), not the graph's text-normalized copy.
fn normalize_group_mode_ids(script: &Value, collection_id: &str, groups: &mut [Value]) {
    let Some(collection) = raw_collection_by_id(script, collection_id) else {
        return;
    };
    let raw_modes = list_field(collection.get("modes"));
    for group in groups {
        let Some(rows) = group.get_mut("rows").and_then(Value::as_array_mut) else {
            continue;
        };
        for row in rows {
            let Some(values) = row.get_mut("values").and_then(Value::as_array_mut) else {
                continue;
            };
            for (index, value) in values.iter_mut().enumerate() {
                let Some(object) = value.as_object_mut() else {
                    continue;
                };
                match raw_modes.get(index).and_then(|mode| mode.get("modeId")) {
                    Some(mode_id) => {
                        object.insert("modeId".into(), mode_id.clone());
                    }
                    None => {
                        object.remove("modeId");
                    }
                }
            }
        }
    }
}

// --- ops -------------------------------------------------------------------------------------

fn variable_list(graph: &Graph, script: &Value) -> R<Vec<Variable>> {
    if let Some(Value::Array(ids)) = script.get("variableIds") {
        ids.iter().map(|id| variable_of(graph, id)).collect()
    } else {
        let collection = collection_of(graph, script.get("collectionId").unwrap_or(&Value::Null))?;
        Ok(graph
            .get_variables_for_collection(&collection.id)
            .into_iter()
            .filter_map(|id| graph.vars().variables().get(&id).cloned())
            .collect())
    }
}

fn run_script(script: &Map<String, Value>) -> R<Value> {
    let op = text_field(script.get("op"), "");
    let script_value = Value::Object(script.clone());
    match op.as_str() {
        // --- design-check/format.ts --------------------------------------------------------
        "ruleTitle" => {
            let rule_id = text_field(script.get("ruleId"), "");
            Ok(Value::String(rule_title(
                &rule_id,
                &DesignCheckMessages::new("en"),
            )))
        }
        "ruleHelp" => {
            let rule_id = text_field(script.get("ruleId"), "");
            Ok(rule_help(&rule_id, &DesignCheckMessages::new("en"))
                .map_or(Value::Null, Value::String))
        }
        "issueDetail" => {
            let issue = script.get("issue").cloned().unwrap_or(Value::Null);
            Ok(issue_detail(&issue, &DesignCheckMessages::new("en"))
                .map_or(Value::Null, Value::String))
        }
        "issueSwatch" => {
            let issue = script.get("issue").cloned().unwrap_or(Value::Null);
            match issue_swatch(&issue) {
                None => Ok(Value::Null),
                Some(swatch) => serde_json::to_value(&swatch).map_err(|error| error.to_string()),
            }
        }
        "issueAllowance" => {
            let issue = script.get("issue").cloned().unwrap_or(Value::Null);
            match issue_allowance(&issue) {
                None => Ok(Value::Null),
                Some(allowance) => {
                    serde_json::to_value(&allowance).map_err(|error| error.to_string())
                }
            }
        }
        "issueAction" => {
            let issue = script.get("issue").cloned().unwrap_or(Value::Null);
            match issue_action(&issue, &DesignCheckMessages::new("en"))? {
                None => Ok(Value::Null),
                Some(action) => serde_json::to_value(&action).map_err(|error| error.to_string()),
            }
        }
        // --- design-check/issues.ts --------------------------------------------------------
        "designIssueSeverities" => Ok(json!(DESIGN_ISSUE_SEVERITIES)),
        "toDesignIssues" => {
            let page_id = text_field(script.get("pageId"), "");
            Ok(Value::Array(to_design_issues(
                list_field(script.get("messages")),
                &page_id,
            )))
        }
        "countIssues" => Ok(count_issues(list_field(script.get("issues")))),
        "groupIssuesByRule" => Ok(Value::Array(group_issues_by_rule(list_field(
            script.get("issues"),
        ))?)),
        "issuesWithin" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            let root_ids: HashSet<String> =
                strings_field(script.get("rootIds")).into_iter().collect();
            Ok(Value::Array(issues_within(
                list_field(script.get("issues")),
                &graph,
                &root_ids,
            )))
        }
        "highlightForIssue" => {
            let issue = script.get("issue").cloned().unwrap_or(Value::Null);
            Ok(highlight_for_issue(&issue))
        }
        // --- design-check/pages.ts ---------------------------------------------------------
        "pageOf" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            let node_id = match script.get("nodeId") {
                None | Some(Value::Null) => None,
                Some(Value::String(text)) => Some(text.clone()),
                Some(_) => Some(String::new()),
            };
            Ok(page_of(&graph, node_id.as_deref()).map_or(Value::Null, Value::String))
        }
        "pageChecks" => run_page_checks(&script_value),
        "designCheck" => run_design_check(&script_value),
        // --- tokens/conditions.ts ----------------------------------------------------------
        "conditionKinds" => Ok(json!(CONDITION_KINDS)),
        "parseModeCondition" => {
            let condition = match script.get("condition") {
                Some(Value::String(text)) => Some(text.as_str()),
                _ => None,
            };
            Ok(parse_mode_condition(condition).to_json())
        }
        "modeConditionCSS" => {
            let condition =
                ModeCondition::from_json(script.get("condition").unwrap_or(&Value::Null));
            Ok(mode_condition_css(&condition)?.map_or(Value::Null, Value::String))
        }
        "changeConditionKind" => {
            let current = ModeCondition::from_json(script.get("current").unwrap_or(&Value::Null));
            let kind = text_field(script.get("kind"), "");
            Ok(change_condition_kind(&current, &kind)?.to_json())
        }
        "isAutomaticCondition" => {
            let condition =
                ModeCondition::from_json(script.get("condition").unwrap_or(&Value::Null));
            Ok(Value::Bool(is_automatic_condition(&condition)?))
        }
        // --- tokens/copy.ts ----------------------------------------------------------------
        "issueSubject" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            let issue = script.get("issue").cloned().unwrap_or(Value::Null);
            Ok(Value::String(issue_subject(&graph, &issue)))
        }
        "copyTokens" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_variable_css_names(&script_value)?;
            check_token_stylesheet_values(&script_value)?;
            let mut host = CopyDriver {
                copies: Vec::new(),
                copied: Vec::new(),
                toasts: Vec::new(),
                copy_error: script
                    .get("copyError")
                    .filter(|value| match value {
                        Value::Null => false,
                        Value::Bool(flag) => *flag,
                        Value::Number(number) => number
                            .as_f64()
                            .is_some_and(|number| number != 0.0 && !number.is_nan()),
                        Value::String(text) => !text.is_empty(),
                        _ => true,
                    })
                    .map(|value| js_string_of(Some(value))),
            };
            copy_tokens(
                &graph,
                &text_field(script.get("format"), ""),
                "en",
                &mut host,
            )?;
            Ok(json!({"copies": host.copies, "copied": host.copied, "toasts": host.toasts}))
        }
        // --- tokens/css-expression.ts ------------------------------------------------------
        "cssExpressionPreview" => {
            let css = text_field(script.get("css"), "");
            let unit = text_field(script.get("unit"), "");
            let tokens: Vec<(String, String)> = list_field(script.get("tokens"))
                .iter()
                .map(|pair| {
                    let entry = list_field(Some(pair));
                    (text_field(entry.first(), ""), text_field(entry.get(1), ""))
                })
                .collect();
            let table = record_field(script.get("measure"));
            let mut measure =
                |property: &str, css: &str, variables: &[(String, String)]| -> String {
                    let pairs: Vec<Value> = variables.iter().map(|(k, v)| json!([k, v])).collect();
                    let key = json_stringify(&json!([property, css, pairs]));
                    table
                        .get(&key)
                        .map_or_else(String::new, |value| text_field(Some(value), ""))
                };
            let preview: Option<CssExpressionPreview> =
                css_expression_preview(&css, &unit, &tokens, &mut measure);
            Ok(preview.map_or(
                Value::Null,
                |preview| json!({"value": preview.value, "approximate": preview.approximate}),
            ))
        }
        // --- tokens/design-tokens.ts -------------------------------------------------------
        "designTokenAccept" => Ok(Value::String(DESIGN_TOKEN_FILE_ACCEPT.to_owned())),
        "isDesignTokenFileName" => Ok(Value::Bool(is_design_token_file_name(&text_field(
            script.get("name"),
            "",
        )))),
        "exportDesignTokenArchive" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_variable_css_names(&script_value)?;
            check_token_stylesheet_values(&script_value)?;
            let mut host = ArchiveDriver {
                saves: Vec::new(),
                toasts: Vec::new(),
            };
            export_design_token_archive(
                &graph,
                "en",
                &text_field(script.get("documentName"), ""),
                &mut host,
            )?;
            let saved = host.saves.first();
            let entries = match saved {
                None => Vec::new(),
                Some((bytes, ..)) => {
                    let mut entries: Vec<(String, String)> =
                        app_design_extras::zip::read_zip(bytes)?
                            .into_iter()
                            .map(|(path, bytes)| {
                                (path, String::from_utf8_lossy(&bytes).into_owned())
                            })
                            .collect();
                    entries.sort_by(|a, b| a.0.cmp(&b.0));
                    entries
                }
            };
            let saved_json = saved.map_or(Value::Null, |(_, file_name, format, ext, mime)| {
                json!({
                    "fileName": file_name,
                    "format": format,
                    "ext": ext,
                    "mime": mime,
                    "downloadName": "downloadBlob",
                })
            });
            let entry_values: Vec<Value> = entries
                .iter()
                .map(|(path, text)| json!([path, text]))
                .collect();
            Ok(json!({
                "saved": saved_json,
                "entries": entry_values,
                "toasts": host.toasts,
            }))
        }
        "readDesignTokenFiles" => {
            let mut files = Vec::new();
            for raw_file in list_field(script.get("files")) {
                let file = record_field(Some(raw_file));
                let name = text_field(file.get("name"), "");
                let relative = text_field(file.get("webkitRelativePath"), "");
                let bytes = match file.get("zipEntries") {
                    Some(Value::Array(zip_entries)) => {
                        let entries: Vec<(String, Vec<u8>)> = zip_entries
                            .iter()
                            .map(|entry| {
                                let pair = list_field(Some(entry));
                                (
                                    text_field(pair.first(), ""),
                                    text_field(pair.get(1), "").into_bytes(),
                                )
                            })
                            .collect();
                        app_design_extras::zip::write_zip(&entries)
                    }
                    _ => text_field(file.get("text"), "").into_bytes(),
                };
                files.push(TokenFile {
                    name,
                    relative_path: relative,
                    bytes,
                });
            }
            let sources = read_design_token_files(&files)?;
            Ok(Value::Array(
                sources
                    .iter()
                    .map(|source| json!({"path": source.path, "text": source.text}))
                    .collect(),
            ))
        }
        // --- tokens/dialog.ts --------------------------------------------------------------
        "variablesDialog" => {
            let mut state = VariablesDialogState::default();
            for raw_action in list_field(script.get("actions")) {
                let action = record_field(Some(raw_action));
                match text_field(action.get("action"), "").as_str() {
                    "open" => open_variables_dialog(&mut state),
                    "import" => import_token_files(&mut state, strings_field(action.get("files"))),
                    _ => {}
                }
            }
            Ok(json!({
                "variablesOpen": state.variables_open,
                "pending": pending_token_import(&state).map_or(Value::Null, |pending| json!(pending)),
            }))
        }
        // --- tokens/feature-label.ts -------------------------------------------------------
        "featureLabel" => {
            let tag = text_field(script.get("tag"), "");
            Ok(feature_label("en", &tag).map_or(Value::Null, Value::String))
        }
        // --- tokens/follow.ts --------------------------------------------------------------
        "follow" => run_follow(&script_value),
        // --- tokens/locations.ts -----------------------------------------------------------
        "tokenSourceLocationKey" => Ok(Value::String(token_source_location_key(
            &text_field(script.get("documentId"), ""),
            &text_field(script.get("sourceId"), ""),
        ))),
        "locations" => {
            let mut locations = SessionLocations::default();
            let mut observations = Vec::new();
            for raw_action in list_field(script.get("actions")) {
                let action = record_field(Some(raw_action));
                match text_field(action.get("action"), "").as_str() {
                    "write" => {
                        let path = action
                            .get("path")
                            .filter(|value| !value.is_null())
                            .map(|value| value.as_str().unwrap_or("").to_owned());
                        let handle = action
                            .get("handle")
                            .filter(|value| !value.is_null())
                            .map(|value| value.as_str().unwrap_or("").to_owned());
                        locations.write(TokenSourceLocation {
                            key: text_field(action.get("key"), ""),
                            path,
                            handle,
                            watching: bool_field(action.get("watching"), false),
                        });
                    }
                    "read" => {
                        let key = text_field(action.get("key"), "");
                        let value = locations.read(&key).map_or(Value::Null, |location| {
                            json!({
                                "key": location.key,
                                "path": location.path.clone().map_or(Value::Null, Value::String),
                                "handle": location.handle.clone().map_or(Value::Null, Value::String),
                                "watching": location.watching,
                            })
                        });
                        observations.push(json!({"op": "read", "value": value}));
                    }
                    "forget" => locations.forget(&text_field(action.get("key"), "")),
                    _ => {}
                }
            }
            Ok(Value::Array(observations))
        }
        // --- tokens/model.ts ---------------------------------------------------------------
        "tokenGroups" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_variable_css_names(&script_value)?;
            let selected = selected_token_group_variables(&script_value);
            check_split_names(&selected)?;
            check_token_groups_values(&script_value)?;
            let collection =
                collection_of(&graph, script.get("collectionId").unwrap_or(&Value::Null))?;
            let variables = variable_list(&graph, &script_value)?;
            check_null_token_group_values(&script_value, &variables)?;
            let raw_variables: HashMap<String, Value> =
                list_field(script.get("graph").and_then(|graph| graph.get("variables")))
                    .iter()
                    .filter_map(|variable| {
                        let id = variable.get("id")?.as_str()?;
                        Some((id.to_owned(), variable.clone()))
                    })
                    .collect();
            let mut groups = token_groups(&graph, &collection, &variables)?;
            normalize_group_mode_ids(&script_value, &text_of(&collection.id), &mut groups);
            restore_unknown_object_values(&script_value, &collection, &mut groups);
            for group in &mut groups {
                if let Some(rows) = group.get_mut("rows").and_then(Value::as_array_mut) {
                    for row in rows {
                        if let Some(object) = row.as_object_mut()
                            && let Some(id) = object
                                .get("variable")
                                .and_then(|variable| variable.get("id"))
                                .and_then(Value::as_str)
                                .map(str::to_owned)
                            && let Some(raw) = raw_variables.get(&id)
                        {
                            object.insert("variable".into(), raw.clone());
                        }
                    }
                }
            }
            let mut out = Value::Array(groups);
            replace_raw_group_colors(&script_value, &mut out);
            Ok(out)
        }
        "modeConditionPlaceholder" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_mode_names(&script_value)?;
            let collection =
                collection_of(&graph, script.get("collectionId").unwrap_or(&Value::Null))?;
            Ok(
                mode_condition_placeholder(&collection, &text_field(script.get("modeId"), ""))
                    .map_or(Value::Null, Value::String),
            )
        }
        "modeAttributeText" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_mode_names(&script_value)?;
            let collection =
                collection_of(&graph, script.get("collectionId").unwrap_or(&Value::Null))?;
            Ok(Value::String(mode_attribute_text(
                &collection,
                &text_field(script.get("modeId"), ""),
            )))
        }
        "parseTokenValueText" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            let variable = variable_of(&graph, script.get("variableId").unwrap_or(&Value::Null))?;
            Ok(value_of_var(parse_token_value_text(
                &variable,
                &text_field(script.get("text"), ""),
            )))
        }
        "tokenValueText" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            let variable = variable_of(&graph, script.get("variableId").unwrap_or(&Value::Null))?;
            let value = var_value_from_json(script.get("value"));
            Ok(Value::String(token_value_text(&variable, value.as_ref())))
        }
        "searchTokenIds" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_variable_css_names(&script_value)?;
            let selected = selected_token_group_variables(&script_value);
            check_split_names(&selected)?;
            check_token_groups_values(&script_value)?;
            let collection =
                collection_of(&graph, script.get("collectionId").unwrap_or(&Value::Null))?;
            let variables = variable_list(&graph, &script_value)?;
            check_null_token_group_values(&script_value, &variables)?;
            let mut groups = token_groups(&graph, &collection, &variables)?;
            normalize_group_mode_ids(&script_value, &text_of(&collection.id), &mut groups);
            let rows: Vec<Value> = groups
                .iter()
                .flat_map(|group| {
                    group
                        .get("rows")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default()
                })
                .collect();
            let query = text_field(script.get("query"), "");
            Ok(search_token_ids(&rows, &query).map_or(Value::Null, |ids| json!(ids)))
        }
        "groupTree" => {
            let mut groups: Vec<Value> = Vec::new();
            for raw_group in list_field(script.get("groups")) {
                let group = record_field(Some(raw_group));
                let raw_count = num_field(group.get("count"), 0.0);
                if !raw_count.is_finite() || raw_count > 4_294_967_295.0 {
                    return Err("Invalid array length".to_owned());
                }
                let count = raw_count.max(0.0) as usize;
                groups.push(json!({
                    "path": text_field(group.get("path"), ""),
                    "rows": vec![Value::Null; count],
                }));
            }
            Ok(Value::Array(group_tree(&groups)))
        }
        "inGroup" => Ok(Value::Bool(in_group(
            &text_field(script.get("path"), ""),
            &text_field(script.get("group"), ""),
        ))),
        "nameInGroup" => Ok(Value::String(name_in_group(
            &text_field(script.get("name"), ""),
            &text_field(script.get("group"), ""),
        ))),
        "reorderedVariableIds" => {
            let order = strings_field(script.get("order"));
            let visible = strings_field(script.get("visible"));
            let source_id = text_field(script.get("sourceId"), "");
            let target_index = num_field(script.get("targetIndex"), 0.0).max(0.0) as usize;
            Ok(json!(reordered_variable_ids(
                &order,
                &visible,
                &source_id,
                target_index
            )))
        }
        "referencePillName" => Ok(Value::String(reference_pill_name(&text_field(
            script.get("name"),
            "",
        )))),
        "cssReferenceCandidates" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_variable_css_names(&script_value)?;
            check_candidate_resolution_values(&script_value, "css")?;
            let variable = variable_of(&graph, script.get("variableId").unwrap_or(&Value::Null))?;
            let mut out = Value::Array(css_reference_candidates(&graph, &variable));
            apply_raw_names(&script_value, &mut out);
            if let Some(items) = out.as_array_mut() {
                replace_raw_colors(&script_value, items, true, |_| None);
            }
            Ok(out)
        }
        "aliasCandidates" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_candidate_resolution_values(&script_value, "alias")?;
            let variable = variable_of(&graph, script.get("variableId").unwrap_or(&Value::Null))?;
            let mut out = Value::Array(alias_candidates(&graph, &variable));
            apply_raw_names(&script_value, &mut out);
            filter_alias_candidates(&script_value, &mut out);
            if let Some(items) = out.as_array_mut() {
                replace_raw_colors(&script_value, items, true, |_| None);
            }
            Ok(out)
        }
        "formulaCandidates" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_candidate_resolution_values(&script_value, "formula")?;
            let variable = variable_of(&graph, script.get("variableId").unwrap_or(&Value::Null))?;
            let mut out = Value::Array(formula_candidates(&graph, &variable));
            apply_raw_names(&script_value, &mut out);
            filter_formula_candidates(&script_value, &mut out);
            if let Some(items) = out.as_array_mut() {
                replace_raw_colors(&script_value, items, true, |_| None);
            }
            Ok(out)
        }
        // --- tokens/scopes.ts --------------------------------------------------------------
        "scopesByType" => {
            let scopes = |type_: scene_graph::scene::variables::model::VarType| -> Value {
                json!(
                    SCOPES_BY_TYPE
                        .iter()
                        .find(|(candidate, _)| *candidate == type_)
                        .map(|(_, scopes)| *scopes)
                        .unwrap_or(&[])
                )
            };
            Ok(json!({
                "COLOR": scopes(scene_graph::scene::variables::model::VarType::Color),
                "FLOAT": scopes(scene_graph::scene::variables::model::VarType::Float),
                "STRING": scopes(scene_graph::scene::variables::model::VarType::String),
                "BOOLEAN": scopes(scene_graph::scene::variables::model::VarType::Boolean),
            }))
        }
        // --- tokens/value-editor.ts --------------------------------------------------------
        "tokenEditorText" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            let variable_id = text_field(script.get("variableId"), "");
            if let Some(raw) =
                raw_variable_by_id(raw_graph_items(&script_value, "variables"), &variable_id)
            {
                let key = text_field(script.get("modeId"), "");
                if let Some(error) = values_by_mode_read_error(raw.get("valuesByMode"), &key, false)
                {
                    return Err(error);
                }
            }
            let variable = variable_of(&graph, script.get("variableId").unwrap_or(&Value::Null))?;
            let seam = FormulaSeam {
                parsed: record_field(script.get("parseResults")),
            };
            Ok(Value::String(token_editor_text(
                &variable,
                &text_field(script.get("modeId"), ""),
                &seam,
            )))
        }
        "parseTokenEditorText" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            let variable = variable_of(&graph, script.get("variableId").unwrap_or(&Value::Null))?;
            let seam = FormulaSeam {
                parsed: record_field(script.get("parseResults")),
            };
            let edit = parse_token_editor_text(
                &variable,
                &text_field(script.get("modeId"), ""),
                &text_field(script.get("source"), ""),
                &seam,
            )?;
            serde_json::to_value(&edit).map_err(|error| error.to_string())
        }
        // --- core io/formats/design-tokens/css/sync.ts -------------------------------------
        "patchTokenStylesheet" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_variable_css_names(&script_value)?;
            check_collection_modes(&script_value)?;
            let (css, updated, added) = patch_token_stylesheet(
                &graph,
                &text_field(script.get("source"), ""),
                &text_field(script.get("generated"), ""),
            )?;
            Ok(json!({"css": css, "updated": updated, "added": added}))
        }
        "syncTokenStylesheet" => {
            let graph = build_graph(script.get("graph").unwrap_or(&Value::Null))?;
            check_variable_css_names(&script_value)?;
            check_collection_modes(&script_value)?;
            let sync = sync_token_stylesheet(&graph, &text_field(script.get("source"), ""))?;
            Ok(json!({
                "css": sync.css,
                "updated": sync.updated,
                "added": sync.added,
                "issues": sync.issues,
            }))
        }
        // --- tokens/css-sync.ts ------------------------------------------------------------
        "isWritableLink" => {
            let link = record_field(script.get("link"));
            let link = TokenCssLink {
                id: "l".to_owned(),
                name: "tokens.css".to_owned(),
                path: link
                    .get("path")
                    .filter(|value| !value.is_null())
                    .map(|value| value.as_str().unwrap_or("").to_owned()),
                handle: link
                    .get("handle")
                    .filter(|value| !value.is_null())
                    .map(|value| value.as_str().unwrap_or("").to_owned()),
                text: String::new(),
                watching: false,
            };
            Ok(Value::Bool(is_writable_link(&link)))
        }
        "tokenDriftKey" => {
            let drift = script.get("drift").cloned().unwrap_or(Value::Null);
            Ok(Value::String(token_drift_key(&drift)))
        }
        "cssSync" => run_css_sync(&script_value),
        _ => Ok(json!({"error": "unknown op"})),
    }
}

pub async fn run_app_design_extras_script(script: String) -> Result<String, String> {
    let parsed: Value = match serde_json::from_str(&script) {
        Ok(value) => value,
        Err(_) => return Ok(invalid_script()),
    };
    let Value::Object(map) = parsed else {
        return Ok(invalid_script());
    };
    match run_script(&map) {
        Ok(value) => Ok(json_stringify(&value)),
        Err(error) => Ok(json_stringify(&json!({"error": error}))),
    }
}
