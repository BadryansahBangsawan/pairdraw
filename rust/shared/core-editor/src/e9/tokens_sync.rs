//! `design-tokens/sync/{files,drift}.ts`: linked code read into bundles, and the drift between
//! what the code declares and what the canvas holds. The sync tools (`token_drift`,
//! `sync_tokens`) live in `e10/`; this module is the graph read and the plan comparison.

#![forbid(unsafe_code)]

use indexmap::IndexMap;
use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::token_sources::read_token_sources;
use scene_graph::types::JsString;

use crate::R;

use super::tokens::{
    AliasTarget, Plan, PlannedCollection, PlannedValue, PlannedVariable, default_options,
    plan_token_import, planned_value, var_value_js,
};
use super::tokens_project::{basename_of, normalize_path};

type Text = Vec<u16>;

fn text(value: &JsValue) -> Option<Text> {
    match value {
        JsValue::String(units) => Some(units.clone()),
        _ => None,
    }
}

fn string_of(value: &JsValue) -> String {
    String::from_utf16_lossy(&ops::to_js_string(value).unwrap_or_default())
}

fn get(value: &JsValue, key: &str) -> R<JsValue> {
    ops::get(value, key)
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn list(value: &JsValue) -> Vec<JsValue> {
    match value {
        JsValue::Array(items) => items.clone(),
        _ => Vec::new(),
    }
}

fn obj(pairs: Vec<(&str, JsValue)>) -> JsValue {
    let mut out = JsObject::new();
    for (key, value) in pairs {
        out.insert(key, value);
    }
    JsValue::Object(out)
}

fn null() -> JsValue {
    JsValue::Null
}

fn truthy(value: &JsValue) -> bool {
    ops::truthy(value)
}

fn is_nullish(value: &JsValue) -> bool {
    matches!(value, JsValue::Undefined | JsValue::Null)
}

/// Path helpers from `project.ts`, shared by the folder reader.
fn normalize(path: &str) -> String {
    normalize_path(path)
}

fn basename(path: &str) -> String {
    basename_of(path)
}

fn js_string(text: &str) -> JsString {
    JsString(text.encode_utf16().collect())
}

fn js_text(text: &str) -> JsValue {
    JsValue::string(text)
}

fn is_js_space(ch: char) -> bool {
    u32::from(ch) <= 0xffff
        && matches!(
            ch as u16,
            0x0009 | 0x000a | 0x000b | 0x000c | 0x000d | 0x0020 | 0x00a0 | 0x1680 | 0x2000
                ..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff
        )
}

fn collapse(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for ch in text.chars() {
        if is_js_space(ch) {
            if !space {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(ch);
            space = false;
        }
    }
    out.trim_matches(|ch: char| u32::from(ch) <= 0xffff && is_js_space(ch))
        .to_string()
}

fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn number_text(value: f64) -> String {
    js_json::number_to_string(js_round(value * 1e4) / 1e4)
}

/// `toString()` of a JS value as `String(value)` prints it for the values tokens hold.
fn value_text(value: &JsValue) -> String {
    match value {
        JsValue::Number(number) => number_text(*number),
        JsValue::String(units) => String::from_utf16_lossy(units),
        JsValue::Bool(value) => value.to_string(),
        x => js_value::to_marker_json(x),
    }
}

fn color_json(value: &JsValue) -> Option<serde_json::Value> {
    let JsValue::Object(_) = value else {
        return None;
    };
    for channel in ["r", "g", "b"] {
        if !matches!(member(value, channel), Some(JsValue::Number(_))) {
            return None;
        }
    }
    serde_json::from_str(&js_value::to_marker_json(value)).ok()
}

fn color_hex8(value: &JsValue) -> Option<String> {
    color_json(value).and_then(|color| sg_color::color_to_hex8(color, None).ok())
}

fn alias_id(value: &JsValue) -> Option<JsString> {
    let JsValue::Object(_) = value else {
        return None;
    };
    member(value, "aliasId").and_then(text).map(JsString)
}

/// `tokenValueSignature(value, expression)`.
pub fn token_value_signature(value: &JsValue, expression: &JsValue) -> String {
    if truthy(expression) {
        return format!("={}", collapse(&string_of(expression)));
    }
    if is_nullish(value) {
        return String::new();
    }
    if let Some(id) = alias_id(value) {
        return format!("@{}", id.spelled());
    }
    if let Some(hex) = color_hex8(value) {
        return hex;
    }
    if let JsValue::Number(number) = value {
        return number_text(*number);
    }
    if let JsValue::String(_) | JsValue::Bool(_) = value {
        return value_text(value);
    }
    js_value::to_marker_json(value)
}

/// `describeValue(value, expression)`.
pub fn describe_value(graph: &Graph, value: &JsValue, expression: &JsValue) -> String {
    if truthy(expression) {
        return string_of(expression);
    }
    if is_nullish(value) {
        return String::new();
    }
    if let Some(id) = alias_id(value) {
        let name = graph
            .vars()
            .variables()
            .get(&id)
            .map(|variable| String::from_utf16_lossy(&variable.name.0))
            .unwrap_or_else(|| id.spelled());
        return format!("{{{name}}}");
    }
    if let Some(hex) = color_hex8(value) {
        return hex;
    }
    if let JsValue::Number(_) | JsValue::String(_) | JsValue::Bool(_) = value {
        return value_text(value);
    }
    js_value::to_marker_json(value)
}

/// `readTokenSourceFiles(graph, files)`.
pub fn read_token_source_files(graph: &Graph, files: &[JsValue]) -> R<JsValue> {
    let mut css = Vec::new();
    let mut tokens = Vec::new();
    for file in files {
        let path = member(file, "path").map(string_of).unwrap_or_default();
        let name = basename(&path);
        if name.ends_with(".css") || name == "components.json" {
            css.push(file.clone());
        } else {
            tokens.push(file.clone());
        }
    }
    let folder = obj(vec![
        ("files", JsValue::Array(css)),
        ("issues", JsValue::Array(Vec::new())),
    ]);
    let found = super::tokens_project::design_system_stylesheets(&folder)?;
    let mut issues = list(&get(&found, "issues")?);
    let mut bundles = Vec::new();
    for file in list(&get(&found, "stylesheets")?) {
        let (bundle, next) =
            super::tokens_project::read_design_system_stylesheet(graph, &file, issues)?;
        issues = next;
        bundles.push(bundle);
    }
    if !tokens.is_empty() {
        let json: serde_json::Value =
            serde_json::from_str(&js_value::to_marker_json(&JsValue::Array(tokens)))
                .map_err(|error| error.to_string())?;
        let bundle = design_tokens::port::read_design_tokens(json)?;
        let bundle = js_value::from_marker_json(&bundle.to_string())?;
        issues.extend(list(&get(&bundle, "issues")?));
        bundles.push(bundle);
    }
    Ok(obj(vec![
        ("bundles", JsValue::Array(bundles)),
        ("issues", JsValue::Array(issues)),
    ]))
}

/// `tokenSourceForFiles(graph, files, path)`.
pub fn token_source_for_files(
    graph: &Graph,
    files: &[JsValue],
    path: Option<&str>,
) -> Option<JsValue> {
    let sources = read_token_sources(graph);
    let source_path = |source: &JsValue| {
        member(source, "path")
            .and_then(text)
            .map(|u| String::from_utf16_lossy(&u))
    };
    let source_name = |source: &JsValue| {
        member(source, "name")
            .and_then(text)
            .map(|u| String::from_utf16_lossy(&u))
    };
    if let Some(path) = path {
        let place = normalize(path);
        return sources
            .iter()
            .find(|source| source_path(source).is_some_and(|value| normalize(&value) == place))
            .or_else(|| {
                sources.iter().find(|source| {
                    source_path(source).is_none()
                        && source_name(source).as_deref() == Some(&basename(&place))
                })
            })
            .cloned();
    }
    let paths: Vec<String> = files
        .iter()
        .map(|file| member(file, "path").map(string_of).unwrap_or_default())
        .map(|path| normalize(&path))
        .collect();
    sources
        .iter()
        .find(|source| source_path(source).is_some_and(|value| paths.contains(&normalize(&value))))
        .or_else(|| {
            sources.iter().find(|source| {
                source_name(source)
                    .is_some_and(|name| paths.iter().any(|path| basename(path) == name))
            })
        })
        .cloned()
}

/// A position in the plan and the code's value there, as sync compares it.
struct Position {
    key: String,
    variable_id: JsString,
    mode_id: JsString,
    collection: String,
    variable: String,
    mode: String,
    code: String,
    code_text: String,
}

struct Added {
    drift: JsValue,
    at: Option<String>,
    key: Option<String>,
}

struct Prepared {
    plan: Plan,
    positions: Vec<Position>,
    added: Vec<Added>,
    in_code: Vec<JsString>,
    names: Vec<String>,
    /// The index in [`TokenSync::drift`] of the drift at each position, so a resolution can
    /// leave, take or delete each entry by its own choice even when two serialise alike.
    decisions: IndexMap<String, usize>,
}

fn choice_text(choice: &JsValue, key: &str) -> String {
    member(choice, key).map(string_of).unwrap_or_default()
}

fn choice_kind(choice: &JsValue) -> String {
    member(choice, "kind").map(string_of).unwrap_or_default()
}

fn token_key(collection: &str, variable: &str) -> String {
    format!("{collection}/{variable}")
}

fn position_key(collection: usize, variable: usize, mode: Option<usize>) -> String {
    match mode {
        None => format!("{collection}:{variable}"),
        Some(mode) => format!("{collection}:{variable}:{mode}"),
    }
}

fn planned_token_key(collection: &PlannedCollection, planned: &PlannedVariable) -> String {
    let code_name = member(&planned.code_syntax, "WEB")
        .and_then(text)
        .and_then(|units| dom_css_tokens::parse_css_name(&String::from_utf16_lossy(&units)));
    token_key(
        &string_of(&collection.name),
        &code_name.unwrap_or_else(|| String::from_utf16_lossy(&planned.name)),
    )
}

/// The code's value for a planned value, and the new variable it adds when an alias points at one.
fn code_value(plan: &Plan, value: &PlannedValue) -> (Option<JsValue>, Option<String>) {
    let resolved = planned_value(plan, value);
    if resolved.is_some() {
        return (resolved, None);
    }
    if let PlannedValue::Alias(AliasTarget::Planned {
        collection,
        variable,
    }) = value
        && let Some(planned) = plan
            .collections
            .get(*collection)
            .and_then(|collection| collection.variables.get(*variable))
    {
        return (None, Some(String::from_utf16_lossy(&planned.name)));
    }
    (None, None)
}

fn code_signature(plan: &Plan, value: &PlannedValue, expression: &JsValue) -> String {
    let (resolved, added) = code_value(plan, value);
    match added {
        Some(name) => format!("@+{name}"),
        None => token_value_signature(&resolved.unwrap_or(JsValue::Undefined), expression),
    }
}

fn describe_code(graph: &Graph, plan: &Plan, value: &PlannedValue, expression: &JsValue) -> String {
    let (resolved, added) = code_value(plan, value);
    match added {
        Some(name) => format!("{{{name}}}"),
        None => describe_value(graph, &resolved.unwrap_or(JsValue::Undefined), expression),
    }
}

fn sync_plan(graph: &Graph, bundle: &JsValue) -> R<Plan> {
    let mut options = default_options(graph, bundle)?;
    if let JsValue::Object(object) = &mut options {
        object.insert("styles", JsValue::Bool(false));
    }
    plan_token_import(graph, bundle, &options)
}

fn expression_at(planned: &PlannedVariable, mode: usize) -> JsValue {
    planned
        .expressions
        .get(mode)
        .cloned()
        .unwrap_or(JsValue::Undefined)
}

fn prepare_bundle(graph: &Graph, bundle: &JsValue) -> R<Prepared> {
    let plan = sync_plan(graph, bundle)?;
    let mut prepared = Prepared {
        plan,
        positions: Vec::new(),
        added: Vec::new(),
        in_code: Vec::new(),
        names: Vec::new(),
        decisions: IndexMap::new(),
    };
    for (c, collection) in prepared.plan.collections.iter().enumerate() {
        for (v, planned) in collection.variables.iter().enumerate() {
            prepared.names.push(String::from_utf16_lossy(&planned.name));
            let variable = planned
                .existing_id
                .as_ref()
                .and_then(|id| graph.vars().variables().get(&JsString(id.clone())));
            let Some(variable) = variable else {
                let at = planned.values.iter().position(Option::is_some).unwrap_or(0);
                let first = planned.values.get(at).and_then(Option::as_ref);
                let mut entry = vec![
                    ("kind", js_text("added")),
                    ("collection", collection.name.clone()),
                    ("variable", JsValue::String(planned.name.clone())),
                    ("variableId", null()),
                    ("mode", null()),
                    ("modeId", null()),
                ];
                if let Some(first) = first {
                    entry.push((
                        "code",
                        js_text(&describe_code(
                            graph,
                            &prepared.plan,
                            first,
                            &expression_at(planned, at),
                        )),
                    ));
                }
                prepared.added.push(Added {
                    drift: obj(entry),
                    at: Some(position_key(c, v, None)),
                    key: Some(planned_token_key(collection, planned)),
                });
                continue;
            };
            prepared.in_code.push(variable.id.clone());
            for (m, value) in planned.values.iter().enumerate() {
                let Some(value) = value else { continue };
                let Some(mode) = collection.modes.get(m) else {
                    continue;
                };
                let target = &mode.target;
                let expression = expression_at(planned, m);
                let collection_name = string_of(&collection.name);
                let variable_name = String::from_utf16_lossy(&variable.name.0);
                let mode_name = string_of(&mode.name);
                let described = describe_code(graph, &prepared.plan, value, &expression);
                if choice_kind(target) == "new" {
                    prepared.added.push(Added {
                        drift: obj(vec![
                            ("kind", js_text("added")),
                            ("collection", js_text(&collection_name)),
                            ("variable", js_text(&variable_name)),
                            ("variableId", JsValue::String(variable.id.0.clone())),
                            ("mode", js_text(&mode_name)),
                            ("modeId", null()),
                            ("code", js_text(&described)),
                        ]),
                        at: None,
                        key: None,
                    });
                    continue;
                }
                prepared.positions.push(Position {
                    key: position_key(c, v, Some(m)),
                    variable_id: variable.id.clone(),
                    mode_id: js_string(&choice_text(target, "modeId")),
                    collection: collection_name,
                    variable: variable_name,
                    mode: mode_name,
                    code: code_signature(&prepared.plan, value, &expression),
                    code_text: described,
                });
            }
        }
    }
    Ok(prepared)
}

fn is_live_variable(graph: &Graph, id: &JsString) -> bool {
    let tables = graph.vars();
    let Some(variable) = tables.variables().get(id) else {
        return false;
    };
    if variable.is_deleted() {
        return false;
    }
    tables
        .collections()
        .get(&variable.collection_id)
        .is_none_or(|collection| !collection.is_deleted())
}

fn snapshot_text(base: Option<&JsValue>, variable: &str, mode: &str) -> Option<String> {
    let base = base?;
    let snapshot = member(base, "snapshot")?;
    let modes = member(snapshot, variable)?;
    member(modes, mode)
        .and_then(text)
        .map(|units| String::from_utf16_lossy(&units))
}

fn has_empty_snapshot(base: Option<&JsValue>, variable: &str) -> bool {
    let Some(base) = base else { return false };
    let Some(snapshot) = member(base, "snapshot") else {
        return false;
    };
    match member(snapshot, variable) {
        Some(JsValue::Object(object)) => object.is_empty(),
        _ => false,
    }
}

fn base_names(base: Option<&JsValue>) -> Vec<(String, String)> {
    let Some(base) = base else { return Vec::new() };
    let Some(JsValue::Object(names)) = member(base, "names") else {
        return Vec::new();
    };
    names
        .iter()
        .map(|(key, value)| {
            (
                String::from_utf16_lossy(key),
                String::from_utf16_lossy(&text(value).unwrap_or_default()),
            )
        })
        .collect()
}

fn base_snapshot_keys(base: Option<&JsValue>) -> Vec<String> {
    let Some(base) = base else { return Vec::new() };
    let Some(JsValue::Object(snapshot)) = member(base, "snapshot") else {
        return Vec::new();
    };
    snapshot
        .iter()
        .map(|(key, _)| String::from_utf16_lossy(key))
        .collect()
}

fn drift_kind(base: Option<String>, code: &str, canvas: &str) -> &'static str {
    match base {
        Some(base) if base == canvas => "code",
        Some(base) if base == code => "canvas",
        _ => "conflict",
    }
}

fn mode_expression(variable: &scene_graph::scene::variables::Variable, mode: &str) -> JsValue {
    let expressions = variable
        .rest
        .iter()
        .find(|(key, _)| key.0.iter().copied().eq("expressions".encode_utf16()))
        .map(|(_, value)| value);
    expressions
        .and_then(|value| member(value, mode).cloned())
        .and_then(|entry| member(&entry, "css").cloned())
        .unwrap_or(JsValue::Undefined)
}

fn canvas_of(graph: &Graph, position: &Position) -> Option<(String, String)> {
    let variable = graph.vars().variables().get(&position.variable_id)?;
    let mode = String::from_utf16_lossy(&position.mode_id.0);
    let value = variable
        .values_by_mode
        .get(&mode)
        .and_then(var_value_js)
        .unwrap_or(JsValue::Undefined);
    let expression = mode_expression(variable, &mode);
    Some((
        token_value_signature(&value, &expression),
        describe_value(graph, &value, &expression),
    ))
}

fn classify(graph: &Graph, prepared: &mut Prepared, base: Option<&JsValue>) -> Vec<JsValue> {
    let mut drift = Vec::new();
    let deleted: IndexMap<String, String> = base_names(base)
        .into_iter()
        .filter(|(id, _)| !is_live_variable(graph, &JsString(id.encode_utf16().collect())))
        .map(|(id, key)| (key, id))
        .collect();
    for added in &prepared.added {
        let id = if member(&added.drift, "variableId") == Some(&null()) {
            added
                .key
                .as_ref()
                .and_then(|key| deleted.get(key))
                .or_else(|| {
                    deleted.get(&token_key(
                        &member(&added.drift, "collection")
                            .map(string_of)
                            .unwrap_or_default(),
                        &member(&added.drift, "variable")
                            .map(string_of)
                            .unwrap_or_default(),
                    ))
                })
        } else {
            None
        };
        let found = match id {
            Some(id) => {
                let mut found = added.drift.clone();
                if let JsValue::Object(object) = &mut found {
                    object.insert("kind", js_text("deleted"));
                    object.insert("variableId", js_text(id));
                }
                found
            }
            None => added.drift.clone(),
        };
        if id.is_some() && has_empty_snapshot(base, &id.cloned().unwrap_or_default()) {
            continue;
        }
        let index = drift.len();
        if let Some(at) = &added.at {
            prepared.decisions.insert(at.clone(), index);
        }
        drift.push(found);
    }
    for position in &prepared.positions {
        if !is_live_variable(graph, &position.variable_id) {
            continue;
        }
        let Some((signature, text)) = canvas_of(graph, position) else {
            continue;
        };
        if signature == position.code {
            continue;
        }
        let base_value = snapshot_text(
            base,
            &String::from_utf16_lossy(&position.variable_id.0),
            &String::from_utf16_lossy(&position.mode_id.0),
        );
        let found = obj(vec![
            (
                "kind",
                js_text(drift_kind(base_value, &position.code, &signature)),
            ),
            ("collection", js_text(&position.collection)),
            ("variable", js_text(&position.variable)),
            (
                "variableId",
                JsValue::String(position.variable_id.0.clone()),
            ),
            ("mode", js_text(&position.mode)),
            ("modeId", JsValue::String(position.mode_id.0.clone())),
            ("code", js_text(&position.code_text)),
            ("canvas", js_text(&text)),
        ]);
        let index = drift.len();
        prepared.decisions.insert(position.key.clone(), index);
        drift.push(found);
    }
    drift
}

/// `missingDrift`: a variable the last sync took from the code that no file declares now.
fn missing_drift(graph: &Graph, variable: &scene_graph::scene::variables::Variable) -> JsValue {
    let collection = graph
        .vars()
        .collections()
        .get(&variable.collection_id)
        .map(|collection| String::from_utf16_lossy(&collection.name.0))
        .unwrap_or_default();
    obj(vec![
        ("kind", js_text("missing")),
        ("collection", js_text(&collection)),
        ("variable", JsValue::String(variable.name.0.clone())),
        ("variableId", JsValue::String(variable.id.0.clone())),
        ("mode", null()),
        ("modeId", null()),
    ])
}

fn gone_from_code(graph: &Graph, prepared: &[Prepared], base: Option<&JsValue>) -> Vec<JsValue> {
    let mut drift = Vec::new();
    for id in base_snapshot_keys(base) {
        let id = JsString(id.encode_utf16().collect());
        if !is_live_variable(graph, &id) {
            continue;
        }
        let Some(variable) = graph.vars().variables().get(&id) else {
            continue;
        };
        if prepared
            .iter()
            .any(|bundle| bundle.in_code.contains(&variable.id))
        {
            continue;
        }
        let name = String::from_utf16_lossy(&variable.name.0);
        if prepared.iter().any(|bundle| bundle.names.contains(&name)) {
            continue;
        }
        drift.push(missing_drift(graph, variable));
    }
    drift
}

/// `planTokenSync(graph, bundles, base).drift`.
pub fn plan_drift(graph: &Graph, bundles: &[JsValue], base: Option<&JsValue>) -> R<Vec<JsValue>> {
    let mut prepared = Vec::new();
    for bundle in bundles {
        prepared.push(prepare_bundle(graph, bundle)?);
    }
    let mut drift = Vec::new();
    for bundle in &mut prepared {
        drift.extend(classify(graph, bundle, base));
    }
    drift.extend(gone_from_code(graph, &prepared, base));
    Ok(drift)
}

/// The plan comparison, kept open for a resolution: the drift a person sees and the prepared
/// bundles the imports are built from.
pub struct TokenSync {
    drift: Vec<JsValue>,
    prepared: Vec<Prepared>,
}

/// `TokenSyncResolution`: the plans to let in, how many tokens came in or had a side picked, and
/// the drift left for a person.
pub struct Resolution {
    pub plans: Vec<Plan>,
    pub applied: usize,
    pub undecided: Vec<JsValue>,
}

fn kind_of(entry: &JsValue) -> String {
    member(entry, "kind").map(string_of).unwrap_or_default()
}

fn variable_id_of(entry: &JsValue) -> Option<JsString> {
    match member(entry, "variableId") {
        Some(JsValue::String(units)) => Some(JsString(units.clone())),
        _ => None,
    }
}

fn mode_id_of(entry: &JsValue) -> Option<JsString> {
    match member(entry, "modeId") {
        Some(JsValue::String(units)) => Some(JsString(units.clone())),
        _ => None,
    }
}

fn follows_code(entry: &JsValue) -> bool {
    matches!(kind_of(entry).as_str(), "code" | "added")
}

impl TokenSync {
    /// The drift `plan_sync` found, in the order `resolve` considers it.
    pub fn drift(&self) -> &[JsValue] {
        &self.drift
    }

    /// `resolve(choose)` with a per-token choice (`code` or `canvas`), as TS's `sync.resolve`.
    pub fn resolve_with<F>(&self, graph: &Graph, mut choose: F) -> R<Resolution>
    where
        F: FnMut(&JsValue) -> Option<String>,
    {
        let mut choices: Vec<Option<String>> = Vec::with_capacity(self.drift.len());
        for entry in &self.drift {
            choices.push(choose(entry));
        }
        let use_code =
            |index: usize| choices.get(index).and_then(|choice| choice.as_deref()) == Some("code");
        let mut plans = Vec::new();
        for prepared in &self.prepared {
            plans.push(bundle_import(
                graph,
                &prepared.plan,
                &prepared.decisions,
                &self.drift,
                &use_code,
            ));
        }
        let applied = self
            .drift
            .iter()
            .enumerate()
            .filter(|(index, entry)| {
                follows_code(entry) || (kind_of(entry) != "missing" && use_code(*index))
            })
            .count();
        let undecided = self
            .drift
            .iter()
            .enumerate()
            .filter(|(index, entry)| {
                !follows_code(entry)
                    && choices
                        .get(*index)
                        .and_then(|choice| choice.as_ref())
                        .is_none()
            })
            .map(|(_, entry)| entry.clone())
            .collect();
        Ok(Resolution {
            plans,
            applied,
            undecided,
        })
    }

    /// `resolve(choose)`: the imports for the decisions a person or the tool made, and what is
    /// left over. `conflicts` is `code`, `canvas`, or absent to leave the canvas value in place.
    pub fn resolve(&self, graph: &Graph, conflicts: Option<&str>) -> R<Resolution> {
        let use_code = |index: usize| {
            let entry = &self.drift[index];
            conflicts == Some("code") && kind_of(entry) != "missing"
        };
        let mut plans = Vec::new();
        for prepared in &self.prepared {
            plans.push(bundle_import(
                graph,
                &prepared.plan,
                &prepared.decisions,
                &self.drift,
                &use_code,
            ));
        }
        let applied = self
            .drift
            .iter()
            .enumerate()
            .filter(|(index, entry)| {
                follows_code(entry) || (kind_of(entry) != "missing" && use_code(*index))
            })
            .count();
        let undecided = self
            .drift
            .iter()
            .filter(|entry| {
                !follows_code(entry) && !(kind_of(entry) != "missing" && conflicts.is_some())
            })
            .cloned()
            .collect();
        Ok(Resolution {
            plans,
            applied,
            undecided,
        })
    }
}

/// `planTokenSync(graph, bundles, base)`.
pub fn plan_sync(graph: &Graph, bundles: &[JsValue], base: Option<&JsValue>) -> R<TokenSync> {
    let mut prepared = Vec::new();
    for bundle in bundles {
        prepared.push(prepare_bundle(graph, bundle)?);
    }
    let mut drift = Vec::new();
    for bundle in &mut prepared {
        let offset = drift.len();
        let entries = classify(graph, bundle, base);
        for index in bundle.decisions.values_mut() {
            *index += offset;
        }
        drift.extend(entries);
    }
    drift.extend(gone_from_code(graph, &prepared, base));
    Ok(TokenSync { drift, prepared })
}

/// `bundleImport`: values kept on the canvas keep their own expressions, and a variable deleted
/// on the canvas that nobody brings back is not made again.
fn bundle_import(
    graph: &Graph,
    plan: &Plan,
    decisions: &IndexMap<String, usize>,
    drift: &[JsValue],
    use_code: &dyn Fn(usize) -> bool,
) -> Plan {
    let mut next = plan.clone();
    let mut dropped: Vec<String> = Vec::new();
    for (c, collection) in next.collections.iter_mut().enumerate() {
        for (v, planned) in collection.variables.iter_mut().enumerate() {
            let existing = planned
                .existing_id
                .as_ref()
                .and_then(|id| graph.vars().variables().get(&JsString(id.clone())));
            let Some(variable) = existing else {
                if let Some(&index) = decisions.get(&position_key(c, v, None))
                    && let Some(decision) = drift.get(index)
                    && kind_of(decision) == "deleted"
                    && !use_code(index)
                {
                    dropped.push(position_key(c, v, None));
                }
                continue;
            };
            for (m, mode) in collection.modes.iter().enumerate() {
                if choice_kind(&mode.target) != "existing" {
                    continue;
                }
                if let Some(&index) = decisions.get(&position_key(c, v, Some(m)))
                    && let Some(decision) = drift.get(index)
                    && (kind_of(decision) == "code" || use_code(index))
                {
                    continue;
                }
                if let Some(value) = planned.values.get_mut(m) {
                    *value = None;
                }
                if let Some(expression) = planned.expressions.get_mut(m) {
                    *expression = mode_expression(variable, &choice_text(&mode.target, "modeId"));
                }
            }
        }
    }
    if dropped.is_empty() {
        return next;
    }
    without_variables(next, &dropped)
}

/// `withoutVariables`: aliases to a dropped variable are left out too, and a new collection that
/// loses every variable is not made.
fn without_variables(plan: Plan, dropped: &[String]) -> Plan {
    let is_dropped = |collection: usize, variable: usize| {
        dropped.contains(&position_key(collection, variable, None))
    };
    let mut moved: IndexMap<String, (usize, usize)> = IndexMap::new();
    let mut kept_collections = Vec::new();
    let Plan {
        collections,
        skipped,
        ..
    } = plan;
    for (c, collection) in collections.into_iter().enumerate() {
        let PlannedCollection {
            name,
            target,
            modes,
            mode_attribute,
            variables,
        } = collection;
        let originals: Vec<usize> = (0..variables.len())
            .filter(|v| !is_dropped(c, *v))
            .collect();
        let variables: Vec<PlannedVariable> = variables
            .into_iter()
            .enumerate()
            .filter(|(v, _)| !is_dropped(c, *v))
            .map(|(_, variable)| variable)
            .collect();
        if variables.is_empty() && choice_kind(&target) == "new" {
            continue;
        }
        let target_collection = kept_collections.len();
        for (new, old) in originals.iter().enumerate() {
            moved.insert(position_key(c, *old, None), (target_collection, new));
        }
        kept_collections.push(PlannedCollection {
            name,
            target,
            modes,
            mode_attribute,
            variables,
        });
    }
    let mut next = Plan {
        collections: kept_collections,
        styles: Vec::new(),
        skipped,
    };
    for collection in &mut next.collections {
        for variable in &mut collection.variables {
            for value in &mut variable.values {
                let Some(PlannedValue::Alias(AliasTarget::Planned {
                    collection,
                    variable,
                })) = value
                else {
                    continue;
                };
                match moved.get(&position_key(*collection, *variable, None)) {
                    Some((c, v)) => {
                        *value = Some(PlannedValue::Alias(AliasTarget::Planned {
                            collection: *c,
                            variable: *v,
                        }));
                    }
                    None => *value = None,
                }
            }
        }
    }
    next
}

thread_local! {
    /// The byte source a host seeds (`set_random_seed`): the MCP recorder makes
    /// `crypto.getRandomValues` deterministic, so a token link's id must come from the same
    /// generator. `None` draws the bytes, or counts where the process counts its ids, as the E10 recordings do.
    static RANDOM_STATE: std::cell::RefCell<Option<u32>> = const { std::cell::RefCell::new(None) };
}

/// Seeds `crypto.getRandomValues` as the MCP recorder does: the LCG from `record.ts`, starting at
/// `seed`, one step per byte. `None` restores drawn ids, or the counted ones the E10 driver records.
pub fn set_random_seed(seed: Option<u32>) {
    RANDOM_STATE.with(|state| *state.borrow_mut() = seed);
}

fn random_hex12(count: u64) -> String {
    if let Some(bytes) = RANDOM_STATE.with(|state| {
        state.borrow_mut().as_mut().map(|state| {
            let mut bytes = [0u8; 12];
            for slot in &mut bytes {
                *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *slot = ((*state >> 16) & 0xff) as u8;
            }
            bytes
        })
    }) {
        return bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    }
    if let Some(drawn) = scene_graph::scene::uuid::random_uuid_bytes() {
        // Without the two bytes that name the version.
        let drawn = drawn[..6].iter().chain(&drawn[10..]);
        return drawn.map(|byte| format!("{byte:02x}")).collect();
    }
    let mut bytes = [0u8; 12];
    for (i, slot) in bytes.iter_mut().rev().enumerate() {
        *slot = if i < 8 {
            ((count >> (8 * i)) & 0xff) as u8
        } else {
            0
        };
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `newLink`: a link named after where the files are, with a fresh id.
pub fn new_link(files: &[JsValue], path: Option<&str>, count: u64) -> JsValue {
    let stylesheets = files.iter().all(|file| {
        let path = member(file, "path").map(string_of).unwrap_or_default();
        basename(&path).ends_with(".css")
    });
    let first = files
        .first()
        .map(|file| member(file, "path").map(string_of).unwrap_or_default())
        .unwrap_or_else(|| "tokens".to_owned());
    let name = basename(path.unwrap_or(&first));
    let kind = if stylesheets {
        if files.len() > 1 { "folder" } else { "css" }
    } else {
        "dtcg"
    };
    let mut link = obj(vec![
        ("id", js_text(&random_hex12(count))),
        ("kind", js_text(kind)),
        ("name", js_text(&name)),
    ]);
    if let Some(path) = path
        && let JsValue::Object(object) = &mut link
    {
        object.insert("path", js_text(path));
    }
    link
}

/// `modeNames`: every live collection's modes by id and name.
fn mode_names(graph: &Graph) -> JsValue {
    let mut out = JsObject::new();
    for collection in graph.vars().collections().values() {
        if collection.is_deleted() {
            continue;
        }
        let mut modes = JsObject::new();
        for mode in &collection.modes {
            modes.insert(
                &String::from_utf16_lossy(&mode.mode_id.0),
                JsValue::String(mode.name.0.clone()),
            );
        }
        out.insert(
            &String::from_utf16_lossy(&collection.name.0),
            JsValue::Object(modes),
        );
    }
    JsValue::Object(out)
}

fn snapshot_of(previous: Option<&JsValue>) -> JsValue {
    previous
        .and_then(|base| member(base, "snapshot").cloned())
        .filter(|value| matches!(value, JsValue::Object(_)))
        .unwrap_or_else(|| JsValue::Object(JsObject::new()))
}

fn object_value(value: &JsValue) -> Option<&JsObject> {
    match value {
        JsValue::Object(object) => Some(object),
        _ => None,
    }
}

fn snapshot_entry(snapshot: &JsValue, id: &str) -> Option<JsValue> {
    object_value(snapshot)?.get(id).cloned()
}

/// `tokenSnapshot(graph, bundles, previous, undecided)`: what the code holds for the variables it
/// matches, plus what stays recorded for the deleted and the undecided ones.
pub fn token_snapshot(
    graph: &Graph,
    bundles: &[JsValue],
    previous: Option<&JsValue>,
    undecided: &[JsValue],
) -> R<JsValue> {
    let mut plans = Vec::new();
    for bundle in bundles {
        plans.push(sync_plan(graph, bundle)?);
    }
    // `tokenSnapshot` rebuilds both from the plans: a mode the new code no longer sets is gone,
    // rather than carried over from the previous sync.
    let mut snapshot = JsValue::Object(JsObject::new());
    let mut names = JsValue::Object(JsObject::new());
    // What the code's plans hold for the variables they match, files adding up.
    for plan in &plans {
        for collection in &plan.collections {
            for planned in &collection.variables {
                let Some(id) = planned
                    .existing_id
                    .as_ref()
                    .map(|id| String::from_utf16_lossy(id))
                else {
                    continue;
                };
                let mut modes = match snapshot_entry(&snapshot, &id) {
                    Some(JsValue::Object(object)) => object.clone(),
                    _ => JsObject::new(),
                };
                for (m, value) in planned.values.iter().enumerate() {
                    let Some(value) = value else { continue };
                    let target = collection.modes.get(m).map(|mode| &mode.target);
                    if target.map(choice_kind).as_deref() != Some("existing") {
                        continue;
                    }
                    let mode_id = target
                        .map(|target| choice_text(target, "modeId"))
                        .unwrap_or_default();
                    modes.insert(
                        &mode_id,
                        js_text(&code_signature(plan, value, &expression_at(planned, m))),
                    );
                }
                if let JsValue::Object(object) = &mut snapshot {
                    object.insert(&id, JsValue::Object(modes));
                }
                if let JsValue::Object(object) = &mut names {
                    object.insert(&id, js_text(&planned_token_key(collection, planned)));
                }
            }
        }
    }
    let waiting: Vec<String> = undecided
        .iter()
        .filter_map(|entry| variable_id_of(entry).map(|id| String::from_utf16_lossy(&id.0)))
        .collect();
    // A variable deleted on the canvas the code still has stays recorded.
    let declared: Vec<String> = plans
        .iter()
        .flat_map(|plan| {
            plan.collections.iter().flat_map(|collection| {
                collection
                    .variables
                    .iter()
                    .map(|planned| planned_token_key(collection, planned))
            })
        })
        .collect();
    let current: Vec<String> = object_value(&names)
        .map(|names| names.iter().map(|(_, value)| string_of(value)).collect())
        .unwrap_or_default();
    if let Some(JsValue::Object(previous_names)) = previous.and_then(|base| member(base, "names")) {
        for (id, key) in previous_names.iter() {
            let id_text = String::from_utf16_lossy(id);
            let key_text = string_of(key);
            if is_live_variable(graph, &JsString(id.to_vec()))
                || current.contains(&key_text)
                || !declared.contains(&key_text)
            {
                continue;
            }
            if let JsValue::Object(object) = &mut names {
                object.insert(&id_text, js_text(&key_text));
            }
            let value = if waiting.contains(&id_text) {
                previous
                    .and_then(|base| snapshot_entry(&snapshot_of(Some(base)), &id_text))
                    .unwrap_or_else(|| JsValue::Object(JsObject::new()))
            } else {
                JsValue::Object(JsObject::new())
            };
            if let JsValue::Object(object) = &mut snapshot {
                object.insert(&id_text, value);
            }
        }
    }
    // Drift left undecided keeps what the last sync recorded for it.
    let before = snapshot_of(previous);
    for entry in undecided {
        let Some(id) = variable_id_of(entry).map(|id| String::from_utf16_lossy(&id.0)) else {
            continue;
        };
        let kept = snapshot_entry(&before, &id);
        match mode_id_of(entry) {
            None => {
                if let Some(kept) = kept.clone()
                    && let JsValue::Object(object) = &mut snapshot
                {
                    object.insert(&id, kept);
                }
                if let Some(name) = previous
                    .and_then(|base| member(base, "names"))
                    .and_then(|names| member(names, &id))
                    .cloned()
                    && let JsValue::Object(object) = &mut names
                {
                    object.insert(&id, name);
                }
            }
            Some(mode) => {
                let mode_id = String::from_utf16_lossy(&mode.0);
                let mut modes = match snapshot_entry(&snapshot, &id) {
                    Some(JsValue::Object(object)) => object.clone(),
                    _ => JsObject::new(),
                };
                let value = kept
                    .as_ref()
                    .and_then(|kept| object_value(kept))
                    .and_then(|object| object.get(&mode_id))
                    .cloned();
                match value {
                    Some(value) => {
                        modes.insert(&mode_id, value);
                    }
                    None => {
                        modes.remove(&mode_id);
                    }
                }
                if let JsValue::Object(object) = &mut snapshot {
                    object.insert(&id, JsValue::Object(modes));
                }
            }
        }
    }
    Ok(obj(vec![
        ("snapshot", snapshot),
        ("names", names),
        ("modes", mode_names(graph)),
    ]))
}

/// `syncedTokenSources`: the link recorded as synced now, its snapshot taken from the code after
/// the resolution's imports.
pub fn synced_token_sources(
    graph: &Graph,
    link: &JsValue,
    bundles: &[JsValue],
    resolution: &Resolution,
) -> R<Vec<JsValue>> {
    let sources = read_token_sources(graph);
    let link_id = member(link, "id").cloned().unwrap_or(JsValue::Undefined);
    let previous = sources
        .iter()
        .find(|source| member(source, "id") == Some(&link_id))
        .cloned();
    let recorded = token_snapshot(graph, bundles, previous.as_ref(), &resolution.undecided)?;
    let mut synced = match link.clone() {
        JsValue::Object(object) => object,
        _ => JsObject::new(),
    };
    synced.insert("syncedAt", js_text(&super::fig_write::iso_now()));
    for key in ["snapshot", "names", "modes"] {
        if let Some(value) = member(&recorded, key) {
            synced.insert(key, value.clone());
        }
    }
    let synced = JsValue::Object(synced);
    match previous {
        Some(previous) => Ok(sources
            .into_iter()
            .map(|source| {
                if member(&source, "id") == member(&previous, "id") {
                    synced.clone()
                } else {
                    source
                }
            })
            .collect()),
        None => {
            let mut next = sources;
            next.push(synced);
            Ok(next)
        }
    }
}

/// `syncTokensIntoGraph`: every plan applied and laid out, then the link written on the root.
pub fn sync_tokens_into_graph(
    editor: &mut crate::Editor,
    graph: &mut Graph,
    link: &JsValue,
    bundles: &[JsValue],
    resolution: &Resolution,
) -> R<()> {
    for plan in &resolution.plans {
        let (_, changed) = super::tokens::apply_token_import_changed(graph, plan)?;
        if !changed.is_empty() {
            editor.reconcile_variable_layouts(graph, &crate::e7::Scope::Variables(changed))?;
        }
    }
    let sources = synced_token_sources(graph, link, bundles, resolution)?;
    let data = scene_graph::scene::token_sources::token_sources_plugin_data(graph, &sources)?;
    let root = graph.root_id().clone();
    graph.update_node(
        &root,
        scene_graph::types::NodePatch(vec![scene_graph::types::NodeField::Plugindata(
            scene_graph::types::Slot::Value(data),
        )]),
    )?;
    Ok(())
}

/// `syncTokenFiles(graph, files, options)`: the tool and CLI path, with the link recorded under
/// `path` when one is known.
pub fn sync_token_files(
    editor: &mut crate::Editor,
    graph: &mut Graph,
    files: &[JsValue],
    conflicts: Option<&str>,
    path: Option<&str>,
    random_count: &mut u64,
) -> R<JsValue> {
    let read = read_token_source_files(graph, files)?;
    let bundles = match member(&read, "bundles") {
        Some(JsValue::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let issues = member(&read, "issues")
        .cloned()
        .unwrap_or(JsValue::Array(Vec::new()));
    let linked = token_source_for_files(graph, files, path);
    let sync = plan_sync(graph, &bundles, linked.as_ref())?;
    let resolution = sync.resolve(graph, conflicts)?;
    let link = match linked {
        Some(link) => link,
        None => {
            *random_count += 1;
            new_link(files, path, *random_count)
        }
    };
    sync_tokens_into_graph(editor, graph, &link, &bundles, &resolution)?;
    Ok(obj(vec![
        ("applied", JsValue::Number(resolution.applied as f64)),
        ("left", JsValue::Array(resolution.undecided.clone())),
        ("issues", issues),
    ]))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    fn empty_graph() -> Graph {
        let counter = Rc::new(RefCell::new(0u64));
        let ids: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            let mut next = counter.borrow_mut();
            *next += 1;
            format!("0:{next}")
        }));
        Graph::new(ids).expect("graph")
    }

    fn deleted_plan() -> Plan {
        Plan {
            collections: vec![PlannedCollection {
                name: js_text("colors"),
                target: obj(vec![("kind", js_text("new"))]),
                modes: Vec::new(),
                mode_attribute: JsValue::Null,
                variables: vec![PlannedVariable {
                    name: "primary".encode_utf16().collect(),
                    type_: "COLOR",
                    existing_id: None,
                    values: Vec::new(),
                    expressions: Vec::new(),
                    unit: JsValue::Null,
                    scopes: JsValue::Null,
                    code_syntax: JsValue::Null,
                    hidden_from_publishing: JsValue::Null,
                    description: JsValue::Null,
                }],
            }],
            styles: Vec::new(),
            skipped: Vec::new(),
        }
    }

    #[test]
    fn duplicate_drift_entries_keep_their_own_choice() {
        let entry = obj(vec![
            ("kind", js_text("deleted")),
            ("collection", js_text("colors")),
            ("variable", js_text("primary")),
        ]);
        let mut first = IndexMap::new();
        first.insert(position_key(0, 0, None), 0);
        let mut second = IndexMap::new();
        second.insert(position_key(0, 0, None), 1);
        let sync = TokenSync {
            drift: vec![entry.clone(), entry],
            prepared: vec![
                Prepared {
                    plan: deleted_plan(),
                    positions: Vec::new(),
                    added: Vec::new(),
                    in_code: Vec::new(),
                    names: Vec::new(),
                    decisions: first,
                },
                Prepared {
                    plan: deleted_plan(),
                    positions: Vec::new(),
                    added: Vec::new(),
                    in_code: Vec::new(),
                    names: Vec::new(),
                    decisions: second,
                },
            ],
        };
        let mut calls = 0;
        let resolution = sync
            .resolve_with(&empty_graph(), |_| {
                let choice = if calls == 0 {
                    Some("canvas".to_owned())
                } else {
                    Some("code".to_owned())
                };
                calls += 1;
                choice
            })
            .expect("resolve");
        assert_eq!(calls, 2);
        assert_eq!(resolution.applied, 1);
        assert!(resolution.plans[0].collections.is_empty());
        assert_eq!(resolution.plans[1].collections.len(), 1);
        assert_eq!(resolution.plans[1].collections[0].variables.len(), 1);
        assert!(resolution.undecided.is_empty());
    }
}
