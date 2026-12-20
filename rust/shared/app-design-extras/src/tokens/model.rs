//! `src/app/editor/tokens/model.ts`: a collection's tokens grouped by name path with their CSS
//! names and per-mode previews, mode placeholders, value text, search, group tree, drag order,
//! alias and CSS-reference candidates.

use core_design_tokens_css::names::mode_attribute;
use core_design_tokens_css::{
    collection_variables, default_mode_condition, token_number_from_unit, token_number_in_unit,
    variable_css_names, variable_unit,
};
use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{
    Collection, Mode, Operand, VarType, VarValue, Variable,
};
use scene_graph::types::JsString;
use serde_json::{Map, Value, json};

use super::fuzzy::fuse_matches;
use crate::number_to_string;
use crate::values::variable_to_json;

/// `String(Number(value.toFixed(6)))`.
pub(crate) fn trim_number(value: f64) -> String {
    if !value.is_finite() || value.abs() >= 1e21 {
        return number_to_string(value);
    }
    let fixed = format!("{value:.6}");
    number_to_string(fixed.parse::<f64>().unwrap_or(f64::NAN))
}

/// `tokenNumberToCSS(value, unit)`: a stored number written in its unit.
pub(crate) fn token_number_to_css(value: f64, unit: &str) -> String {
    let number = trim_number(token_number_in_unit(value, unit));
    if unit == "none" || number == "0" {
        number
    } else {
        format!("{number}{unit}")
    }
}

fn color_json(color: &scene_graph::types::Color) -> Value {
    json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a })
}

fn color_hex(color: &scene_graph::types::Color) -> String {
    sg_color::color_to_hex(color_json(color)).unwrap_or_default()
}

fn text_of(units: &JsString) -> String {
    String::from_utf16_lossy(&units.0)
}

fn rest<'a>(variable: &'a Variable, key: &str) -> Option<&'a JsValue> {
    variable
        .rest
        .iter()
        .find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16()))
        .map(|(_, value)| value)
}

/// `variable.expressions?.[modeId]?.css`.
fn expression_of(variable: &Variable, mode_id: &str) -> Option<String> {
    let JsValue::Object(expressions) = rest(variable, "expressions")? else {
        return None;
    };
    let expression = expressions.get(mode_id)?;
    match expression {
        JsValue::Object(fields) => match fields.get("css")? {
            JsValue::String(text) => Some(String::from_utf16_lossy(text)),
            JsValue::Undefined | JsValue::Null => None,
            _ => None,
        },
        _ => None,
    }
}

/// A mode's value as the stylesheet writes it, with what the panel previews beside it.
fn insert(map: &mut Map<String, Value>, key: &str, value: Value) {
    map.insert(key.to_owned(), value);
}

fn color_expression_mode(
    graph: &Graph,
    variable: &Variable,
    mode_id: &str,
    color_operand: &Operand<scene_graph::types::Color>,
    opacity: &Operand<f64>,
) -> Value {
    let resolved = graph.resolve_variable(&variable.id, Some(&JsString::from(mode_id)), None);
    let color = match resolved {
        Some(VarValue::Color(color)) => Some(color),
        _ => None,
    };
    let base = match color_operand {
        Operand::Alias(id) => graph
            .vars()
            .variables()
            .get(id)
            .map(|target| text_of(&target.name))
            .unwrap_or_else(|| text_of(id)),
        Operand::Value(c) => color_hex(c),
    };
    let opacity = match opacity {
        Operand::Value(number) => format!("{}%", token_number_to_css(*number, "none")),
        Operand::Alias(id) => graph
            .vars()
            .variables()
            .get(id)
            .map(|target| text_of(&target.name))
            .unwrap_or_else(|| text_of(id)),
    };
    let label = format!("{base} · {opacity}");
    let mut out = Map::new();
    insert(&mut out, "modeId", json!(mode_id));
    insert(&mut out, "css", json!(label));
    insert(&mut out, "alias", json!(label));
    if let Some(color) = color {
        insert(&mut out, "color", color_json(&color));
    }
    Value::Object(out)
}

fn alias_result(variable: &Variable, resolved: Option<&VarValue>) -> Option<String> {
    match resolved {
        Some(VarValue::Num(number)) => Some(token_number_to_css(*number, &variable_unit(variable))),
        Some(VarValue::Bool(flag)) => Some(flag.to_string()),
        Some(VarValue::Str(text)) => Some(String::from_utf16_lossy(&text.0)),
        _ => None,
    }
}

/// A formula's result in this mode, a color's as its hex, with the formula as it reads.
fn formula_mode(
    graph: &Graph,
    variable: &Variable,
    mode_id: &str,
    value: &scene_graph::scene::variables::formula::tree::FormulaNode,
) -> Value {
    let resolved = graph.resolve_variable(&variable.id, Some(&JsString::from(mode_id)), None);
    let color = match &resolved {
        Some(VarValue::Color(color)) => Some(color.clone()),
        _ => None,
    };
    let css = match &color {
        Some(color) => color_hex(color),
        None => alias_result(variable, resolved.as_ref()).unwrap_or_default(),
    };
    let tables = graph.vars();
    let reference = |id: &JsString| -> Vec<u16> {
        tables.variables().get(id).map_or_else(
            || id.0.clone(),
            |target| text_of(&target.name).encode_utf16().collect(),
        )
    };
    let type_lookup = |id: &JsString| -> Option<VarType> {
        tables.variables().get(id).map(|target| target.type_)
    };
    let options = scene_graph::scene::variables::formula::print::PrintOptions {
        width: None,
        display: None,
        type_: Some(&type_lookup),
    };
    let formula =
        scene_graph::scene::variables::formula::print::print_formula(value, &reference, &options)
            .map(|units| String::from_utf16_lossy(&units))
            .unwrap_or_default();
    let mut out = Map::new();
    insert(&mut out, "modeId", json!(mode_id));
    insert(&mut out, "css", json!(css));
    if let Some(color) = color {
        insert(&mut out, "color", color_json(&color));
    }
    insert(&mut out, "formula", json!(formula));
    Value::Object(out)
}

fn mode_value(
    graph: &Graph,
    variable: &Variable,
    mode_id: &str,
    value: Option<&VarValue>,
) -> Value {
    let expression = expression_of(variable, mode_id);
    match value {
        Some(VarValue::Unsupported { function, .. }) => {
            let mut out = Map::new();
            insert(&mut out, "modeId", json!(mode_id));
            insert(&mut out, "css", json!(""));
            insert(&mut out, "unsupported", json!(text_of(function)));
            Value::Object(out)
        }
        Some(VarValue::Compose { color, opacity }) => {
            color_expression_mode(graph, variable, mode_id, color, opacity)
        }
        Some(VarValue::Formula { node, .. }) => {
            let base = formula_mode(graph, variable, mode_id, node);
            let mut out = base.as_object().cloned().unwrap_or_default();
            if let Some(expression) = expression {
                insert(&mut out, "expression", json!(expression));
            }
            Value::Object(out)
        }
        Some(VarValue::Alias(alias_id)) => {
            let target = graph.vars().variables().get(alias_id);
            let target_name = target.map(|target| text_of(&target.name));
            let resolved =
                graph.resolve_variable(&variable.id, Some(&JsString::from(mode_id)), None);
            let color = match &resolved {
                Some(VarValue::Color(color)) => Some(color.clone()),
                _ => None,
            };
            let mut out = Map::new();
            insert(&mut out, "modeId", json!(mode_id));
            insert(
                &mut out,
                "css",
                json!(target_name.clone().unwrap_or_else(|| text_of(alias_id))),
            );
            if let Some(name) = target_name {
                insert(&mut out, "alias", json!(name));
            }
            if let Some(result) = alias_result(variable, resolved.as_ref()) {
                insert(&mut out, "result", json!(result));
            }
            if let Some(color) = color {
                insert(&mut out, "color", color_json(&color));
            }
            if let Some(expression) = expression {
                insert(&mut out, "expression", json!(expression));
            }
            Value::Object(out)
        }
        Some(VarValue::Color(color)) => {
            let mut out = Map::new();
            insert(&mut out, "modeId", json!(mode_id));
            insert(&mut out, "css", json!(color_hex(color)));
            insert(&mut out, "color", color_json(color));
            if let Some(expression) = expression {
                insert(&mut out, "expression", json!(expression));
            }
            Value::Object(out)
        }
        Some(VarValue::Num(number)) => {
            let mut out = Map::new();
            insert(&mut out, "modeId", json!(mode_id));
            insert(
                &mut out,
                "css",
                json!(token_number_to_css(*number, &variable_unit(variable))),
            );
            if let Some(expression) = expression {
                insert(&mut out, "expression", json!(expression));
            }
            Value::Object(out)
        }
        Some(VarValue::Str(text)) => {
            let mut out = Map::new();
            insert(&mut out, "modeId", json!(mode_id));
            insert(&mut out, "css", json!(text_of(text)));
            if let Some(expression) = expression {
                insert(&mut out, "expression", json!(expression));
            }
            Value::Object(out)
        }
        Some(VarValue::Bool(flag)) => {
            let mut out = Map::new();
            insert(&mut out, "modeId", json!(mode_id));
            insert(&mut out, "css", json!(flag.to_string()));
            if let Some(expression) = expression {
                insert(&mut out, "expression", json!(expression));
            }
            Value::Object(out)
        }
        Some(VarValue::Undefined) | None => {
            let mut out = Map::new();
            insert(&mut out, "modeId", json!(mode_id));
            insert(&mut out, "css", json!(""));
            if let Some(expression) = expression {
                insert(&mut out, "expression", json!(expression));
            }
            Value::Object(out)
        }
    }
}

fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('/') {
        Some(at) => (&name[..at], &name[at + 1..]),
        None => ("", name),
    }
}

/// A collection's tokens grouped by their name path, with CSS names unique across the document.
pub fn token_groups(
    graph: &Graph,
    collection: &Collection,
    variables: &[Variable],
) -> Result<Vec<Value>, String> {
    let names = variable_css_names(&collection_variables(graph));
    let mut order: Vec<String> = Vec::new();
    let mut groups: IndexMap<String, Vec<Value>> = IndexMap::new();
    for variable in variables {
        let name = text_of(&variable.name);
        let (path, label) = split_name(&name);
        let css_name = names
            .get(&text_of(&variable.id))
            .cloned()
            .unwrap_or_else(|| text_of(&variable.id));
        let values: Vec<Value> = collection
            .modes
            .iter()
            .map(|mode| {
                let mode_id = text_of(&mode.mode_id);
                let value = variable.values_by_mode.get(&mode_id);
                mode_value(graph, variable, &mode_id, value)
            })
            .collect();
        let mut row = Map::new();
        insert(&mut row, "variable", variable_to_json(variable));
        insert(&mut row, "path", json!(path));
        insert(&mut row, "label", json!(label));
        insert(&mut row, "cssName", json!(css_name));
        insert(&mut row, "values", Value::Array(values));
        let row = Value::Object(row);
        if !groups.contains_key(path) {
            order.push(path.to_owned());
        }
        groups.entry(path.to_owned()).or_default().push(row);
    }
    let _ = order;
    Ok(groups
        .into_iter()
        .map(|(path, rows)| json!({ "path": path, "rows": rows }))
        .collect())
}

/// The condition a mode applies under when it names none, shown as the input's placeholder.
pub fn mode_condition_placeholder(collection: &Collection, mode_id: &str) -> Option<String> {
    if mode_id == text_of(&collection.default_mode_id) {
        return None;
    }
    let mode: &Mode = collection
        .modes
        .iter()
        .find(|candidate| text_of(&candidate.mode_id) == mode_id)?;
    Some(default_mode_condition(collection, mode))
}

/// The attribute that turns a manual mode on, as an element carries it: `data-theme="dark"`.
pub fn mode_attribute_text(collection: &Collection, mode_id: &str) -> String {
    let Some(mode) = collection
        .modes
        .iter()
        .find(|candidate| text_of(&candidate.mode_id) == mode_id)
    else {
        return String::new();
    };
    let (name, value) = mode_attribute(collection, mode);
    format!("{name}=\"{value}\"")
}

/// A number or text value typed for a token, numbers in the token's unit.
pub fn parse_token_value_text(variable: &Variable, text: &str) -> Option<VarValue> {
    if variable.type_ == VarType::String {
        return Some(VarValue::Str(JsString::from(text)));
    }
    if variable.type_ != VarType::Float {
        return None;
    }
    let number = js_value::ops::string_to_number(&text.encode_utf16().collect::<Vec<u16>>());
    let trimmed: String = text
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .to_owned();
    if !trimmed.is_empty() && number.is_finite() {
        Some(VarValue::Num(token_number_from_unit(
            number,
            &variable_unit(variable),
        )))
    } else {
        None
    }
}

/// A number or text value as it is typed back, numbers in the token's unit.
pub fn token_value_text(variable: &Variable, value: Option<&VarValue>) -> String {
    match value {
        Some(VarValue::Num(number)) => {
            let in_unit = token_number_in_unit(*number, &variable_unit(variable));
            trim_number(in_unit)
        }
        Some(VarValue::Str(text)) => text_of(text),
        Some(VarValue::Bool(flag)) => flag.to_string(),
        Some(VarValue::Undefined) | None => String::new(),
        Some(_) => String::new(),
    }
}

fn compact_strings(values: Vec<Option<String>>) -> Vec<String> {
    values
        .into_iter()
        .flatten()
        .filter(|value| !value.is_empty())
        .collect()
}

/// The tokens a search matches, with the same fuzzy matching as the command palette. `None` when
/// there is nothing to search for, so the list stays whole.
pub fn search_token_ids(rows: &[Value], query: &str) -> Option<Vec<String>> {
    let term = query.trim();
    if term.is_empty() {
        return None;
    }
    let mut matched = Vec::new();
    for row in rows {
        let variable = row.get("variable").cloned().unwrap_or(Value::Null);
        let id = variable
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let name = variable
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let css_name = row.get("cssName").and_then(Value::as_str).unwrap_or("");
        let description = variable
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let mut values: Vec<String> = Vec::new();
        for value in row
            .get("values")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let fields = compact_strings(vec![
                value.get("css").and_then(Value::as_str).map(str::to_owned),
                value
                    .get("alias")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                value
                    .get("expression")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                value
                    .get("formula")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            ]);
            values.extend(fields);
        }
        let texts: Vec<Vec<u16>> = std::iter::once(name.clone())
            .chain(std::iter::once(format!("--{css_name}")))
            .chain(std::iter::once(description.to_owned()))
            .chain(values.iter().cloned())
            .map(|text| text.encode_utf16().collect())
            .collect();
        if fuse_matches(term, &texts) {
            matched.push(id);
        }
    }
    Some(matched)
}

/// One group in the sidebar: its path, its last segment, how deep it sits, and its tokens.
pub fn group_tree(groups: &[Value]) -> Vec<Value> {
    let mut entries: IndexMap<String, (String, usize, i64, String)> = IndexMap::new();
    for group in groups {
        let path = group.get("path").and_then(Value::as_str).unwrap_or("");
        if path.is_empty() {
            continue;
        }
        let rows = group
            .get("rows")
            .and_then(Value::as_array)
            .map_or(0, |rows| rows.len() as i64);
        let segments: Vec<&str> = path.split('/').collect();
        for (index, segment) in segments.iter().enumerate() {
            let prefix = segments[..=index].join("/");
            let entry = entries
                .entry(prefix.clone())
                .or_insert_with(|| (prefix, index, 0, (*segment).to_owned()));
            entry.2 += rows;
        }
    }
    entries
        .into_values()
        .map(|(path, depth, count, label)| {
            json!({ "path": path, "label": label, "depth": depth, "count": count })
        })
        .collect()
}

/// Whether a token's group is `group` or sits inside it.
pub fn in_group(path: &str, group: &str) -> bool {
    path == group || path.starts_with(&format!("{group}/"))
}

/// A token's name moved into `group`, keeping its own last segment: `Brand/Primary`.
pub fn name_in_group(name: &str, group: &str) -> String {
    let label = &name[name.rfind('/').map_or(0, |at| at + 1)..];
    if group.is_empty() {
        label.to_owned()
    } else {
        format!("{group}/{label}")
    }
}

/// A collection's order after moving `sourceId` to `targetIndex` among the `visible` rows.
pub fn reordered_variable_ids(
    order: &[String],
    visible: &[String],
    source_id: &str,
    target_index: usize,
) -> Vec<String> {
    let mut moved: Vec<String> = visible
        .iter()
        .filter(|id| id.as_str() != source_id)
        .cloned()
        .collect();
    let at = target_index.min(moved.len());
    moved.insert(at, source_id.to_owned());
    let shown: std::collections::HashSet<&str> = visible.iter().map(String::as_str).collect();
    let mut next = 0usize;
    order
        .iter()
        .map(|id| {
            if shown.contains(id.as_str()) {
                let value = moved.get(next).cloned().unwrap_or_else(|| id.clone());
                if next < moved.len() {
                    next += 1;
                }
                value
            } else {
                id.clone()
            }
        })
        .collect()
}

/// A reference pill shows the last part of a variable's name, as its group row does.
pub fn reference_pill_name(name: &str) -> String {
    match name.rsplit('/').next() {
        Some(last) => last.to_owned(),
        None => name.to_owned(),
    }
}

/// Whether `fromId` reaches `targetId` through aliases in any mode.
fn aliases_to(
    graph: &Graph,
    from_id: &JsString,
    target_id: &JsString,
    seen: &mut Vec<JsString>,
) -> bool {
    if from_id == target_id {
        return true;
    }
    if seen.iter().any(|id| id == from_id) {
        return false;
    }
    seen.push(from_id.clone());
    let Some(from) = graph.vars().variables().get(from_id) else {
        return false;
    };
    let references: Vec<JsString> = from
        .values_by_mode
        .0
        .iter()
        .flat_map(|(_, value)| value.references())
        .collect();
    references
        .into_iter()
        .any(|id| aliases_to(graph, &id, target_id, seen))
}

fn resolve_number(graph: &Graph, id: &JsString) -> Option<f64> {
    match graph.resolve_variable(id, None, None) {
        Some(VarValue::Num(number)) => Some(number),
        _ => None,
    }
}

fn resolve_color(graph: &Graph, id: &JsString) -> Option<scene_graph::types::Color> {
    match graph.resolve_variable(id, None, None) {
        Some(VarValue::Color(color)) => Some(color),
        _ => None,
    }
}

/// Every other number token, by the CSS name the stylesheet declares it under.
pub fn css_reference_candidates(graph: &Graph, variable: &Variable) -> Vec<Value> {
    let names = variable_css_names(&collection_variables(graph));
    let mut out = Vec::new();
    for candidate_id in graph.live_variables() {
        let Some(candidate) = graph.vars().variables().get(&candidate_id) else {
            continue;
        };
        let Some(css_name) = names.get(&text_of(&candidate_id)) else {
            continue;
        };
        if candidate.id == variable.id || candidate.type_ != VarType::Float {
            continue;
        }
        let number = resolve_number(graph, &candidate_id);
        let text = match number {
            Some(number) => token_number_to_css(number, &variable_unit(candidate)),
            None => "—".to_owned(),
        };
        let collection = graph
            .vars()
            .collections()
            .get(&candidate.collection_id)
            .map(|collection| text_of(&collection.name))
            .unwrap_or_default();
        out.push(json!({
            "id": text_of(&candidate_id),
            "name": text_of(&candidate.name),
            "cssName": css_name,
            "collection": collection,
            "text": text,
        }));
    }
    out
}

fn reference_candidates(graph: &Graph, variable: &Variable, types: &[VarType]) -> Vec<Value> {
    let mut out = Vec::new();
    for candidate_id in graph.live_variables() {
        let Some(candidate) = graph.vars().variables().get(&candidate_id) else {
            continue;
        };
        if !types.contains(&candidate.type_) {
            continue;
        }
        let mut seen = Vec::new();
        if aliases_to(graph, &candidate_id, &variable.id, &mut seen) {
            continue;
        }
        let number = if candidate.type_ == VarType::Float {
            resolve_number(graph, &candidate_id)
        } else {
            None
        };
        let color = if candidate.type_ == VarType::Color {
            resolve_color(graph, &candidate_id)
        } else {
            None
        };
        let collection = graph
            .vars()
            .collections()
            .get(&candidate.collection_id)
            .map(|collection| text_of(&collection.name))
            .unwrap_or_default();
        let mut item = Map::new();
        insert(&mut item, "id", json!(text_of(&candidate_id)));
        insert(&mut item, "name", json!(text_of(&candidate.name)));
        insert(&mut item, "collection", json!(collection));
        if let Some(color) = color {
            insert(&mut item, "color", color_json(&color));
        }
        if let Some(number) = number {
            insert(
                &mut item,
                "text",
                json!(token_number_to_css(number, &variable_unit(candidate))),
            );
        }
        out.push(Value::Object(item));
    }
    out
}

/// Variables of the same type a token can point at: never itself, and never one that already
/// points back at it.
pub fn alias_candidates(graph: &Graph, variable: &Variable) -> Vec<Value> {
    reference_candidates(graph, variable, &[variable.type_])
}

/// Variables a formula can refer to: numbers, text and true/false values mix; colors only fill
/// an `if()` that gives a color.
pub fn formula_candidates(graph: &Graph, variable: &Variable) -> Vec<Value> {
    let mut types = vec![VarType::Float, VarType::Boolean, VarType::String];
    if variable.type_ == VarType::Color {
        types.push(VarType::Color);
    }
    reference_candidates(graph, variable, &types)
}
