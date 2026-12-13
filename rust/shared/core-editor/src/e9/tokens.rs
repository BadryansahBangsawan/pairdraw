//! The design-token import plan (`io/formats/design-tokens/plan/index.ts` and `plan/changes.ts`):
//! which collections, modes and variables importing a token bundle would add or update, and how
//! many things that changes. Text and effect styles (`plan/styles.ts`) are not planned here.

use design_tokens::decode::{Decoded, Failure, Value, decode_variable_token};
use design_tokens::port::{is_str, path_name_units};
use indexmap::IndexMap;
use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::read_value;
use scene_graph::scene::variables::{Collection, VarType, VarValue, Variable};
use scene_graph::types::JsString;

use crate::R;

type Text = Vec<u16>;

// --- Argument shapes -----------------------------------------------------------------------

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

fn is_text(value: Option<&JsValue>) -> bool {
    matches!(value, Some(JsValue::String(_)))
}

fn is_optional_text(value: Option<&JsValue>) -> bool {
    matches!(value, None | Some(JsValue::Undefined | JsValue::String(_)))
}

fn is_list(value: Option<&JsValue>, check: impl Fn(&JsValue) -> bool) -> bool {
    matches!(value, Some(JsValue::Array(list)) if list.iter().all(check))
}

fn is_read_token(token: &JsValue) -> bool {
    matches!(token, JsValue::Object(_))
        && is_list(member(token, "path"), |part| {
            matches!(part, JsValue::String(_))
        })
        && is_text(member(token, "name"))
        && is_optional_text(member(token, "type"))
        && is_optional_text(member(token, "description"))
        && matches!(member(token, "extensions"), Some(JsValue::Object(_)))
}

/// A bundle as `readDesignTokens` returns one: the planner trusts its shape, so the driver checks it.
pub fn is_bundle(bundle: &JsValue) -> bool {
    matches!(bundle, JsValue::Object(_))
        && is_list(member(bundle, "collections"), |collection| {
            matches!(collection, JsValue::Object(_))
                && is_text(member(collection, "name"))
                && is_optional_text(member(collection, "modeAttribute"))
                && is_list(member(collection, "modes"), |mode| {
                    matches!(mode, JsValue::Object(_))
                        && is_text(member(mode, "name"))
                        && matches!(member(mode, "isDefault"), Some(JsValue::Bool(_)))
                        && is_optional_text(member(mode, "condition"))
                        && is_list(member(mode, "tokens"), is_read_token)
                })
        })
        && is_list(member(bundle, "composites"), is_read_token)
}

fn is_choice(choice: &JsValue, id: &str) -> bool {
    if !matches!(choice, JsValue::Object(_)) {
        return false;
    }
    match member(choice, "kind") {
        Some(kind) if is_str(kind, "skip") => true,
        Some(kind) if is_str(kind, "new") => is_text(member(choice, "name")),
        Some(kind) if is_str(kind, "existing") => is_text(member(choice, id)),
        _ => false,
    }
}

pub fn is_import_options(options: &JsValue) -> bool {
    matches!(options, JsValue::Object(_))
        && matches!(member(options, "addMissing"), Some(JsValue::Bool(_)))
        && is_list(member(options, "collections"), |choice| {
            matches!(choice, JsValue::Object(_))
                && member(choice, "target").is_some_and(|t| is_choice(t, "collectionId"))
                && is_list(member(choice, "modes"), |mode| is_choice(mode, "modeId"))
        })
}

/// A variable an alias points at: one in the document, or one this import plans.
#[derive(Clone, Debug)]
pub(crate) enum AliasTarget {
    Variable(Text),
    Planned { collection: usize, variable: usize },
}

#[derive(Clone, Debug)]
pub(crate) enum PlannedValue {
    Literal(JsValue),
    Alias(AliasTarget),
}

#[derive(Clone, Debug)]
pub(crate) struct PlannedVariable {
    pub(crate) name: Text,
    pub(crate) type_: &'static str,
    pub(crate) existing_id: Option<Text>,
    pub(crate) values: Vec<Option<PlannedValue>>,
    pub(crate) expressions: Vec<JsValue>,
    pub(crate) unit: JsValue,
    pub(crate) scopes: JsValue,
    pub(crate) code_syntax: JsValue,
    pub(crate) hidden_from_publishing: JsValue,
    pub(crate) description: JsValue,
}

#[derive(Clone, Debug)]
pub(crate) struct PlannedMode {
    pub(crate) name: JsValue,
    pub(crate) target: JsValue,
    pub(crate) is_default: JsValue,
    pub(crate) condition: JsValue,
}

#[derive(Clone, Debug)]
pub(crate) struct PlannedCollection {
    pub(crate) name: JsValue,
    pub(crate) target: JsValue,
    pub(crate) modes: Vec<PlannedMode>,
    pub(crate) mode_attribute: JsValue,
    pub(crate) variables: Vec<PlannedVariable>,
}

#[derive(Clone, Debug)]
pub(crate) struct Skip {
    name: JsValue,
    collection: JsValue,
    reason: &'static str,
}

/// `TokenImportPlan`.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub(crate) collections: Vec<PlannedCollection>,
    pub(crate) skipped: Vec<Skip>,
}

struct Planner<'a> {
    graph: &'a Graph,
    bundle: &'a JsValue,
    collections: Vec<PlannedCollection>,
    /// By collection, the token path joined with `.` to the planned variable's index.
    paths: Vec<IndexMap<Text, usize>>,
    existing_by_collection: Vec<Option<&'a Collection>>,
    skipped: Vec<Skip>,
    indexes: Option<Indexes>,
}

struct Indexes {
    /// The document's variables by name.
    variables: IndexMap<Text, Vec<Text>>,
    /// The first planned collection with each name: its index and its variables' indexes by name.
    planned: IndexMap<Text, (usize, IndexMap<Text, usize>)>,
}

fn js_text(value: &JsValue) -> Text {
    ops::to_js_string(value).unwrap_or_default()
}

fn text_of(value: &JsValue) -> Option<&Text> {
    match value {
        JsValue::String(s) => Some(s),
        _ => None,
    }
}

fn items(value: &JsValue) -> Vec<JsValue> {
    match value {
        JsValue::Array(items) => items.clone(),
        _ => Vec::new(),
    }
}

fn get(value: &JsValue, key: &str) -> R<JsValue> {
    ops::get(value, key)
}

fn kind_is(value: &JsValue, kind: &str) -> R<bool> {
    Ok(is_str(&get(value, "kind")?, kind))
}

fn obj(pairs: Vec<(&str, JsValue)>) -> JsValue {
    let mut out = JsObject::new();
    for (key, value) in pairs {
        out.insert(key, value);
    }
    JsValue::Object(out)
}

fn rest_of<'a>(rest: &'a [(JsString, JsValue)], key: &str) -> &'a JsValue {
    const NONE: &JsValue = &JsValue::Undefined;
    rest.iter()
        .find(|(name, _)| name.0.iter().copied().eq(key.encode_utf16()))
        .map_or(NONE, |(_, value)| value)
}

fn truthy(value: &JsValue) -> bool {
    ops::truthy(value)
}

/// `isLibraryCollection`: a library's collections carry a key.
fn is_library(collection: &Collection) -> bool {
    truthy(rest_of(&collection.rest, "key"))
}

fn live_collections(graph: &Graph) -> Vec<&Collection> {
    graph
        .vars()
        .collections()
        .values()
        .filter(|c| !c.is_deleted())
        .collect()
}

fn live_variables(graph: &Graph) -> Vec<&Variable> {
    graph
        .vars()
        .variables()
        .values()
        .filter(|variable| {
            !variable.is_deleted()
                && !graph
                    .vars()
                    .collections()
                    .get(&variable.collection_id)
                    .is_some_and(Collection::is_deleted)
        })
        .collect()
}

fn mode_choice_new(name: &JsValue) -> JsValue {
    obj(vec![
        ("kind", JsValue::string("new")),
        ("name", name.clone()),
    ])
}

/// `defaultTokenImportOptions(graph, bundle)`: collections and modes matched by name.
pub fn default_options(graph: &Graph, bundle: &JsValue) -> R<JsValue> {
    let existing: Vec<&Collection> = live_collections(graph)
        .into_iter()
        .filter(|c| !is_library(c))
        .collect();
    let mut claimed: Vec<&JsString> = Vec::new();
    let mut choices = Vec::new();
    for collection in items(&get(bundle, "collections")?) {
        let name = get(&collection, "name")?;
        let matched = existing
            .iter()
            .find(|candidate| {
                text_of(&name).is_some_and(|n| *n == candidate.name.0)
                    && !claimed.contains(&&candidate.id)
            })
            .copied();
        let modes = items(&get(&collection, "modes")?);
        let choice = match matched {
            None => obj(vec![
                ("target", mode_choice_new(&name)),
                (
                    "modes",
                    JsValue::Array(
                        modes
                            .iter()
                            .map(|mode| Ok(mode_choice_new(&get(mode, "name")?)))
                            .collect::<R<_>>()?,
                    ),
                ),
            ]),
            Some(matched) => {
                claimed.push(&matched.id);
                let mut mode_choices = Vec::new();
                for mode in &modes {
                    let mode_name = get(mode, "name")?;
                    let found = matched
                        .modes
                        .iter()
                        .find(|m| text_of(&mode_name).is_some_and(|n| *n == m.name.0));
                    mode_choices.push(match found {
                        Some(found) => obj(vec![
                            ("kind", JsValue::string("existing")),
                            ("modeId", JsValue::String(found.mode_id.0.clone())),
                        ]),
                        None => mode_choice_new(&mode_name),
                    });
                }
                obj(vec![
                    (
                        "target",
                        obj(vec![
                            ("kind", JsValue::string("existing")),
                            ("collectionId", JsValue::String(matched.id.0.clone())),
                        ]),
                    ),
                    ("modes", JsValue::Array(mode_choices)),
                ])
            }
        };
        choices.push(choice);
    }
    Ok(obj(vec![
        ("collections", JsValue::Array(choices)),
        ("addMissing", JsValue::Bool(true)),
        ("styles", JsValue::Bool(true)),
    ]))
}

fn join_path(path: &JsValue) -> Text {
    let mut out = Vec::new();
    for (i, part) in items(path).iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b'.'));
        }
        if !ops::nullish(part) {
            out.extend(js_text(part));
        }
    }
    out
}

/// A collection's tokens by name, one per mode, in the order they first appear.
fn tokens_by_name(
    collection: &JsValue,
    modes: &[usize],
) -> R<IndexMap<Text, Vec<Option<JsValue>>>> {
    let mut names: IndexMap<Text, Vec<Option<JsValue>>> = IndexMap::new();
    let all_modes = items(&get(collection, "modes")?);
    for (planned, mode_index) in modes.iter().enumerate() {
        let mode = all_modes
            .get(*mode_index)
            .ok_or("TypeError: Cannot read properties of undefined (reading 'tokens')")?;
        for token in items(&get(mode, "tokens")?) {
            let name = js_text(&get(&token, "name")?);
            let row = names.entry(name).or_insert_with(|| vec![None; modes.len()]);
            row[planned] = Some(token);
        }
    }
    Ok(names)
}

fn build_indexes(planner: &Planner<'_>) -> Indexes {
    let mut variables: IndexMap<Text, Vec<Text>> = IndexMap::new();
    for variable in live_variables(planner.graph) {
        variables
            .entry(variable.name.0.clone())
            .or_default()
            .push(variable.id.0.clone());
    }
    let mut planned: IndexMap<Text, (usize, IndexMap<Text, usize>)> = IndexMap::new();
    for (index, collection) in planner.collections.iter().enumerate() {
        let name = js_text(&collection.name);
        if planned.contains_key(&name) {
            continue;
        }
        let by_name = collection
            .variables
            .iter()
            .enumerate()
            .map(|(at, variable)| (variable.name.clone(), at))
            .collect();
        planned.insert(name, (index, by_name));
    }
    Indexes { variables, planned }
}

/// A collection's variables by name, the first of any repeated name winning.
fn variables_by_name<'a>(
    graph: &'a Graph,
    collection: Option<&Collection>,
) -> IndexMap<Text, &'a Variable> {
    let mut by_name = IndexMap::new();
    for id in collection.map_or(&[][..], |c| c.variable_ids.as_slice()) {
        if let Some(variable) = graph.vars().variables().get(id) {
            by_name.entry(variable.name.0.clone()).or_insert(variable);
        }
    }
    by_name
}

/// The variable an alias names; see `aliasTarget` in the original.
fn alias_target(
    planner: &mut Planner<'_>,
    from: usize,
    path: &[Text],
    collection: &JsValue,
    name: &JsValue,
) -> Option<AliasTarget> {
    if planner.indexes.is_none() {
        planner.indexes = Some(build_indexes(planner));
    }
    let graph = planner.graph;
    let count = planner.paths.len();
    let indexes = planner.indexes.as_ref()?;
    if truthy(collection) && truthy(name) {
        let (wanted_collection, wanted_name) = (js_text(collection), js_text(name));
        if let Some((index, variables)) = indexes.planned.get(&wanted_collection)
            && let Some(variable) = variables.get(&wanted_name)
        {
            return Some(AliasTarget::Planned {
                collection: *index,
                variable: *variable,
            });
        }
        let existing = indexes.variables.get(&wanted_name).and_then(|ids| {
            ids.iter().find(|id| {
                graph
                    .vars()
                    .variables()
                    .get(&JsString((*id).clone()))
                    .and_then(|v| graph.vars().collections().get(&v.collection_id))
                    .is_some_and(|c| c.name.0 == wanted_collection)
            })
        });
        // A named target that is not there is missing: the same path in another collection is
        // a different variable.
        return existing.map(|id| AliasTarget::Variable(id.clone()));
    }
    let key = path.join(&u16::from(b'.'));
    let mut order = vec![from];
    order.extend((0..count).filter(|i| *i != from));
    for index in order {
        if let Some(variable) = planner.paths.get(index).and_then(|paths| paths.get(&key)) {
            return Some(AliasTarget::Planned {
                collection: index,
                variable: *variable,
            });
        }
    }
    indexes
        .variables
        .get(&path_name_units(path))
        .and_then(|ids| ids.first())
        .map(|id| AliasTarget::Variable(id.clone()))
}

fn target_type(planner: &Planner<'_>, target: &AliasTarget) -> Option<&'static str> {
    match target {
        AliasTarget::Variable(id) => planner
            .graph
            .vars()
            .variables()
            .get(&JsString(id.clone()))
            .map(|v| v.type_.as_str()),
        AliasTarget::Planned {
            collection,
            variable,
        } => planner
            .collections
            .get(*collection)
            .and_then(|c| c.variables.get(*variable))
            .map(|v| v.type_),
    }
}

fn existing_or(value: JsValue, fallback: Option<&JsValue>) -> JsValue {
    if ops::nullish(&value) {
        fallback.cloned().unwrap_or(JsValue::Undefined)
    } else {
        value
    }
}

/// `plannedVariable` with `tokenFields`.
fn planned_variable(
    name: &Text,
    existing: Option<&Variable>,
    decoded: &[Option<Decoded>],
) -> PlannedVariable {
    let first = decoded.iter().flatten().find(|d| d.type_.is_some());
    let fields = first.or_else(|| decoded.iter().flatten().next());
    // Pairdraw's tokens state a variable's own fields; other tools' leave an updated one's alone.
    let kept = if fields.is_some_and(|f| f.own) {
        None
    } else {
        existing
    };
    let from_kept = |key: &str| kept.map(|v| rest_of(&v.rest, key));
    let undefined = JsValue::Undefined;
    let field =
        |pick: fn(&Decoded) -> &JsValue| fields.map_or(undefined.clone(), |f| pick(f).clone());
    PlannedVariable {
        name: name.clone(),
        type_: first
            .and_then(|f| f.type_)
            .or_else(|| existing.map(|v| v.type_.as_str()))
            .unwrap_or("STRING"),
        existing_id: existing.map(|v| v.id.0.clone()),
        values: Vec::new(),
        expressions: decoded
            .iter()
            .map(|d| {
                d.as_ref()
                    .map_or(JsValue::Undefined, |d| d.expression.clone())
            })
            .collect(),
        unit: existing_or(field(|f| &f.unit), from_kept("unit")),
        scopes: existing_or(field(|f| &f.scopes), from_kept("scopes")),
        code_syntax: existing_or(field(|f| &f.code_syntax), from_kept("codeSyntax")),
        hidden_from_publishing: existing_or(
            field(|f| &f.hidden_from_publishing),
            kept.map(|v| JsValue::Bool(v.hidden_from_publishing))
                .as_ref(),
        ),
        description: field(|f| &f.description),
    }
}

type Row = (usize, Vec<Option<Decoded>>);

/// First pass: which variables a collection plans, typed from tokens that declare a type.
fn plan_variables(
    planner: &mut Planner<'_>,
    index: usize,
    collection: &JsValue,
    mode_indexes: &[usize],
    add_missing: bool,
) -> R<Vec<Row>> {
    let collection_name = get(collection, "name")?;
    let existing_by_name = variables_by_name(planner.graph, planner.existing_by_collection[index]);
    let profile = JsValue::String(planner.graph.document_color_space.0.clone());
    let mut rows = Vec::new();
    let mut paths: IndexMap<Text, usize> = IndexMap::new();
    for (name, tokens) in tokens_by_name(collection, mode_indexes)? {
        let mut failure = None;
        let mut usable: Vec<Option<Decoded>> = Vec::new();
        for token in &tokens {
            match token {
                None => usable.push(None),
                Some(token) => match decode_variable_token(token, &profile)? {
                    Ok(decoded) => usable.push(Some(decoded)),
                    Err(error) => {
                        failure.get_or_insert(error);
                        usable.push(None);
                    }
                },
            }
        }
        let name_value = JsValue::String(name.clone());
        if usable.iter().all(Option::is_none) {
            planner.skipped.push(Skip {
                name: name_value,
                collection: collection_name.clone(),
                reason: failure.unwrap_or(Failure::InvalidValue).as_str(),
            });
            continue;
        }
        let existing = existing_by_name.get(&name).copied();
        if existing.is_none() && !add_missing {
            planner.skipped.push(Skip {
                name: name_value,
                collection: collection_name.clone(),
                reason: "not-added",
            });
            continue;
        }
        let variable = planned_variable(&name, existing, &usable);
        if existing.is_some_and(|e| e.type_.as_str() != variable.type_) {
            planner.skipped.push(Skip {
                name: name_value,
                collection: collection_name.clone(),
                reason: "type-mismatch",
            });
            continue;
        }
        let at = planner.collections[index].variables.len();
        for token in tokens.iter().flatten() {
            paths.insert(join_path(&get(token, "path")?), at);
        }
        planner.collections[index].variables.push(variable);
        rows.push((at, usable));
    }
    planner.paths[index] = paths;
    Ok(rows)
}

/// Second pass: values, with aliases resolved now that every planned variable exists.
fn plan_values(planner: &mut Planner<'_>, index: usize, rows: Vec<Row>) {
    let collection_name = planner.collections[index].name.clone();
    for (at, decoded) in rows {
        let name = JsValue::String(planner.collections[index].variables[at].name.clone());
        let mut typed = planner.collections[index].variables[at]
            .existing_id
            .is_some()
            || decoded.iter().flatten().any(|d| d.type_.is_some());
        let mut values = Vec::new();
        for entry in &decoded {
            let Some(entry) = entry else {
                values.push(None);
                continue;
            };
            let skip = |planner: &mut Planner<'_>, reason: &'static str| {
                planner.skipped.push(Skip {
                    name: name.clone(),
                    collection: collection_name.clone(),
                    reason,
                });
            };
            match &entry.value {
                Value::Literal(literal) => {
                    if entry.type_ != Some(planner.collections[index].variables[at].type_) {
                        skip(planner, "mixed-types");
                        values.push(None);
                    } else {
                        values.push(Some(PlannedValue::Literal(literal.clone())));
                    }
                }
                Value::Alias {
                    path,
                    collection,
                    name: target_name,
                } => {
                    let target = alias_target(planner, index, path, collection, target_name);
                    let type_ = target.as_ref().and_then(|t| target_type(planner, t));
                    let (Some(target), Some(type_)) = (target, type_) else {
                        skip(planner, "missing-alias");
                        values.push(None);
                        continue;
                    };
                    if !typed {
                        planner.collections[index].variables[at].type_ = type_;
                        typed = true;
                    }
                    if type_ != planner.collections[index].variables[at].type_ {
                        skip(planner, "mixed-types");
                        values.push(None);
                    } else {
                        values.push(Some(PlannedValue::Alias(target)));
                    }
                }
            }
        }
        planner.collections[index].variables[at].values = values;
    }
}

fn flag(options: &JsValue, key: &str) -> R<bool> {
    Ok(truthy(&get(options, key)?))
}

/// `planTokenImport(graph, bundle, options)`, without styles.
pub fn plan_token_import<'a>(graph: &'a Graph, bundle: &'a JsValue, options: &JsValue) -> R<Plan> {
    let mut planner = Planner {
        graph,
        bundle,
        collections: Vec::new(),
        paths: Vec::new(),
        existing_by_collection: Vec::new(),
        skipped: Vec::new(),
        indexes: None,
    };
    let choices = items(&get(options, "collections")?);
    let mut chosen: Vec<(JsValue, Vec<usize>)> = Vec::new();
    for (bundle_index, collection) in items(&get(planner.bundle, "collections")?)
        .into_iter()
        .enumerate()
    {
        let Some(choice) = choices.get(bundle_index) else {
            continue;
        };
        let target = get(choice, "target")?;
        if kind_is(&target, "skip")? {
            continue;
        }
        let mode_choices = items(&get(choice, "modes")?);
        let modes = items(&get(&collection, "modes")?);
        let mut mode_indexes = Vec::new();
        for mode_index in 0..modes.len() {
            let skipped = match mode_choices.get(mode_index) {
                Some(choice) => kind_is(choice, "skip")?,
                None => false,
            };
            if !skipped {
                mode_indexes.push(mode_index);
            }
        }
        if mode_indexes.is_empty() {
            continue;
        }
        let mut planned_modes = Vec::new();
        for mode_index in &mode_indexes {
            let mode = &modes[*mode_index];
            let mode_target = match mode_choices.get(*mode_index) {
                Some(choice) if !kind_is(choice, "skip")? => choice.clone(),
                _ => mode_choice_new(&get(mode, "name")?),
            };
            planned_modes.push(PlannedMode {
                name: get(mode, "name")?,
                target: mode_target,
                is_default: get(mode, "isDefault")?,
                condition: get(mode, "condition")?,
            });
        }
        planner
            .existing_by_collection
            .push(if kind_is(&target, "existing")? {
                let id = get(&target, "collectionId")?;
                planner
                    .graph
                    .vars()
                    .collections()
                    .get(&JsString(js_text(&id)))
            } else {
                None
            });
        planner.collections.push(PlannedCollection {
            name: get(&collection, "name")?,
            target,
            modes: planned_modes,
            mode_attribute: get(&collection, "modeAttribute")?,
            variables: Vec::new(),
        });
        planner.paths.push(IndexMap::new());
        chosen.push((collection, mode_indexes));
    }
    let add_missing = flag(options, "addMissing")?;
    let mut all_rows = Vec::new();
    for (index, (collection, mode_indexes)) in chosen.iter().enumerate() {
        all_rows.push(plan_variables(
            &mut planner,
            index,
            collection,
            mode_indexes,
            add_missing,
        )?);
    }
    for (index, rows) in all_rows.into_iter().enumerate() {
        plan_values(&mut planner, index, rows);
    }
    Ok(Plan {
        collections: planner.collections,
        skipped: planner.skipped,
    })
}

// --- Plan as data --------------------------------------------------------------------------

fn alias_js(target: &AliasTarget) -> JsValue {
    match target {
        AliasTarget::Variable(id) => obj(vec![
            ("kind", JsValue::string("variable")),
            ("variableId", JsValue::String(id.clone())),
        ]),
        AliasTarget::Planned {
            collection,
            variable,
        } => obj(vec![
            ("kind", JsValue::string("planned")),
            ("collection", JsValue::Number(*collection as f64)),
            ("variable", JsValue::Number(*variable as f64)),
        ]),
    }
}

fn planned_value_js(value: &Option<PlannedValue>) -> JsValue {
    match value {
        None => JsValue::Undefined,
        Some(PlannedValue::Literal(literal)) => obj(vec![
            ("kind", JsValue::string("literal")),
            ("value", literal.clone()),
        ]),
        Some(PlannedValue::Alias(target)) => obj(vec![
            ("kind", JsValue::string("alias")),
            ("target", alias_js(target)),
        ]),
    }
}

fn variable_js(variable: &PlannedVariable) -> JsValue {
    obj(vec![
        ("name", JsValue::String(variable.name.clone())),
        ("type", JsValue::string(variable.type_)),
        (
            "existingId",
            variable
                .existing_id
                .clone()
                .map_or(JsValue::Null, JsValue::String),
        ),
        (
            "values",
            JsValue::Array(variable.values.iter().map(planned_value_js).collect()),
        ),
        ("expressions", JsValue::Array(variable.expressions.clone())),
        ("unit", variable.unit.clone()),
        ("scopes", variable.scopes.clone()),
        ("codeSyntax", variable.code_syntax.clone()),
        (
            "hiddenFromPublishing",
            variable.hidden_from_publishing.clone(),
        ),
        ("description", variable.description.clone()),
    ])
}

/// The plan as the JavaScript object the original returns.
pub fn plan_js(plan: &Plan) -> JsValue {
    let collections = plan
        .collections
        .iter()
        .map(|c| {
            obj(vec![
                ("name", c.name.clone()),
                ("target", c.target.clone()),
                (
                    "modes",
                    JsValue::Array(
                        c.modes
                            .iter()
                            .map(|m| {
                                obj(vec![
                                    ("name", m.name.clone()),
                                    ("target", m.target.clone()),
                                    ("isDefault", m.is_default.clone()),
                                    ("condition", m.condition.clone()),
                                ])
                            })
                            .collect(),
                    ),
                ),
                ("modeAttribute", c.mode_attribute.clone()),
                (
                    "variables",
                    JsValue::Array(c.variables.iter().map(variable_js).collect()),
                ),
            ])
        })
        .collect();
    let skipped: Vec<JsValue> = plan
        .skipped
        .iter()
        .map(|s| {
            obj(vec![
                ("name", s.name.clone()),
                ("collection", s.collection.clone()),
                ("reason", JsValue::string(s.reason)),
            ])
        })
        .collect();
    let variables: Vec<&PlannedVariable> = plan
        .collections
        .iter()
        .flat_map(|c| c.variables.iter())
        .collect();
    let updated = variables.iter().filter(|v| v.existing_id.is_some()).count();
    let added = variables.len() - updated;
    obj(vec![
        ("collections", JsValue::Array(collections)),
        ("styles", JsValue::Array(Vec::new())),
        ("skipped", JsValue::Array(skipped.clone())),
        (
            "counts",
            obj(vec![
                ("added", JsValue::Number(added as f64)),
                ("updated", JsValue::Number(updated as f64)),
                ("skipped", JsValue::Number(skipped.len() as f64)),
            ]),
        ),
    ])
}

// --- countTokenImportChanges ---------------------------------------------------------------

/// A stored value as the JavaScript value `isEqual` compares, or `None` for an expression.
pub(crate) fn var_value_js(value: &VarValue) -> Option<JsValue> {
    Some(match value {
        VarValue::Num(n) => JsValue::Number(*n),
        VarValue::Str(s) => JsValue::String(s.0.clone()),
        VarValue::Bool(b) => JsValue::Bool(*b),
        VarValue::Alias(id) => obj(vec![("aliasId", JsValue::String(id.0.clone()))]),
        VarValue::Color(c) => obj(vec![
            ("r", JsValue::Number(c.r)),
            ("g", JsValue::Number(c.g)),
            ("b", JsValue::Number(c.b)),
            ("a", JsValue::Number(c.a)),
        ]),
        _ => return None,
    })
}

/// es-toolkit's `isEqual` on the values a variable holds.
fn is_equal(a: &JsValue, b: &JsValue) -> bool {
    match (a, b) {
        (JsValue::Number(x), JsValue::Number(y)) => x == y || (x.is_nan() && y.is_nan()),
        (JsValue::Object(x), JsValue::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, value)| y.get(key).is_some_and(|other| is_equal(value, other)))
        }
        _ => a == b,
    }
}

/// `plannedValue(plan, value)`: what a planned value sets, `None` where it points at a new variable.
pub(crate) fn planned_value(plan: &Plan, value: &PlannedValue) -> Option<JsValue> {
    match value {
        PlannedValue::Literal(literal) => Some(literal.clone()),
        PlannedValue::Alias(AliasTarget::Variable(id)) => {
            Some(obj(vec![("aliasId", JsValue::String(id.clone()))]))
        }
        PlannedValue::Alias(AliasTarget::Planned {
            collection,
            variable,
        }) => plan
            .collections
            .get(*collection)
            .and_then(|c| c.variables.get(*variable))
            .and_then(|v| v.existing_id.clone())
            .map(|id| obj(vec![("aliasId", JsValue::String(id))])),
    }
}

fn collection_changes(graph: &Graph, plan: &Plan, collection: &PlannedCollection) -> R<usize> {
    if kind_is(&collection.target, "new")? {
        return Ok(collection.variables.len() + 1);
    }
    let mut changed = 0;
    for mode in &collection.modes {
        if kind_is(&mode.target, "new")? {
            changed += 1;
        }
    }
    for variable in &collection.variables {
        let current = variable
            .existing_id
            .as_ref()
            .and_then(|id| graph.vars().variables().get(&JsString(id.clone())));
        let Some(current) = current else {
            changed += 1;
            continue;
        };
        let unit_changed = !matches!(variable.unit, JsValue::Undefined)
            && variable.unit != *rest_of(&current.rest, "unit");
        let mut differs = false;
        for (index, value) in variable.values.iter().enumerate() {
            let (Some(value), Some(mode)) = (value, collection.modes.get(index)) else {
                continue;
            };
            if !kind_is(&mode.target, "existing")? {
                differs = true;
                break;
            }
            let mode_id = js_text(&get(&mode.target, "modeId")?);
            let stored = current
                .values_by_mode
                .0
                .iter()
                .find(|(key, _)| key.0 == mode_id)
                .and_then(|(_, value)| var_value_js(value));
            let next = planned_value(plan, value);
            let same = match (&stored, &next) {
                (Some(stored), Some(next)) => is_equal(stored, next),
                _ => false,
            };
            if !same {
                differs = true;
                break;
            }
            let css = match rest_of(&current.rest, "expressions") {
                JsValue::Object(by_mode) => match by_mode.get(&mode_id) {
                    Some(JsValue::Object(expression)) => {
                        expression.get("css").cloned().unwrap_or(JsValue::Undefined)
                    }
                    _ => JsValue::Undefined,
                },
                _ => JsValue::Undefined,
            };
            if variable
                .expressions
                .get(index)
                .unwrap_or(&JsValue::Undefined)
                != &css
            {
                differs = true;
                break;
            }
        }
        if unit_changed || differs {
            changed += 1;
        }
    }
    Ok(changed)
}

/// `countTokenImportChanges(graph, plan)`; styles are not planned here, so they add nothing.
pub fn count_changes(graph: &Graph, plan: &Plan) -> R<usize> {
    let mut count = 0;
    for collection in &plan.collections {
        count += collection_changes(graph, plan, collection)?;
    }
    Ok(count)
}

// --- applyTokenImport -------------------------------------------------------------------------

fn js_string(value: &JsValue) -> R<Text> {
    ops::to_js_string(value)
}

fn choice_kind(value: &JsValue) -> R<Text> {
    js_string(&get(value, "kind")?)
}

fn units_of(text: &str) -> Text {
    text.encode_utf16().collect()
}

fn choice_text(target: &JsValue, key: &str) -> R<Text> {
    js_string(&get(target, key)?)
}

fn nullish(value: &JsValue) -> bool {
    matches!(value, JsValue::Null | JsValue::Undefined)
}

fn optional_js(value: &JsValue) -> Option<JsValue> {
    (!nullish(value)).then(|| value.clone())
}

/// `variable[key] = value`, or the key removed for `undefined`; an existing key keeps its place.
fn set_rest(key: &str, value: Option<JsValue>, rest: &mut Vec<(JsString, JsValue)>) {
    let name = JsString::from(key);
    let position = rest.iter().position(|(existing, _)| *existing == name);
    match (value, position) {
        (Some(value), Some(index)) => rest[index].1 = value,
        (Some(value), None) => rest.push((name, value)),
        (None, Some(index)) => {
            rest.remove(index);
        }
        (None, None) => {}
    }
}

/// `plannedValue(value, created)`: what a planned value sets.
fn applied_value(value: &PlannedValue, created: &[Vec<JsString>]) -> Option<JsValue> {
    match value {
        PlannedValue::Literal(literal) => Some(literal.clone()),
        PlannedValue::Alias(AliasTarget::Variable(id)) => {
            Some(obj(vec![("aliasId", JsValue::String(id.clone()))]))
        }
        PlannedValue::Alias(AliasTarget::Planned {
            collection,
            variable,
        }) => created
            .get(*collection)
            .and_then(|ids| ids.get(*variable))
            .map(|id| obj(vec![("aliasId", JsValue::String(id.0.clone()))])),
    }
}

/// The stored value in the JS form `isEqual` compares, and whether it exists at all.
fn stored_value(g: &Graph, id: &JsString, mode: &str) -> Option<JsValue> {
    let variable = g.vars().variables().get(id)?;
    var_value_js(variable.values_by_mode.get(mode)?)
}

fn value_of_js(value: &JsValue) -> R<VarValue> {
    let json = js_value::to_json(value);
    read_value(scene_graph::types::value::Val::revive(json), "(value)")
}

/// `applyTokenImport`: collections and modes, then every variable, then values and fields.
pub fn apply_token_import(g: &mut Graph, plan: &Plan) -> R<JsValue> {
    Ok(apply_token_import_changed(g, plan)?.0)
}

/// `applyTokenImport` with the ids of the variables whose value it wrote, which
/// `importTokensIntoGraph` lays out.
pub fn apply_token_import_changed(g: &mut Graph, plan: &Plan) -> R<(JsValue, Vec<JsString>)> {
    let mut changed: Vec<JsString> = Vec::new();
    // Collections first, so every mode and variable has a home.
    let mut collection_ids: Vec<JsString> = Vec::new();
    for planned in &plan.collections {
        let target = &planned.target;
        let id = if choice_kind(target)? == units_of("existing") {
            JsString(choice_text(target, "collectionId")?)
        } else {
            g.create_collection(JsString(js_string(&planned.name)?))?
        };
        collection_ids.push(id);
    }
    // Then each collection's modes.
    let mut mode_ids: Vec<Vec<JsString>> = Vec::new();
    for (index, planned) in plan.collections.iter().enumerate() {
        let collection_id = collection_ids[index].clone();
        let is_new = choice_kind(&planned.target)? == units_of("new");
        let mut unclaimed = if is_new {
            g.vars()
                .collections()
                .get(&collection_id)
                .map(|collection| collection.default_mode_id.clone())
        } else {
            None
        };
        let mut ids = Vec::new();
        for mode in &planned.modes {
            if choice_kind(&mode.target)? == units_of("existing") {
                ids.push(JsString(choice_text(&mode.target, "modeId")?));
                continue;
            }
            if let Some(default) = unclaimed.take() {
                g.rename_mode(&collection_id, &default, JsString(js_string(&mode.name)?))?;
                ids.push(default);
                continue;
            }
            ids.push(
                g.create_mode(&collection_id, JsString(js_string(&mode.name)?), None)?
                    .unwrap_or_default(),
            );
        }
        for (mode, mode_id) in planned.modes.iter().zip(ids.iter()) {
            if truthy(&mode.condition) {
                let condition = JsString(js_string(&mode.condition)?);
                g.update_variable_collection(&collection_id, |collection| {
                    if let Some(entry) = collection
                        .modes
                        .iter_mut()
                        .find(|entry| entry.mode_id == *mode_id)
                    {
                        entry.condition = scene_graph::types::Field::Value(condition.clone());
                    }
                    Ok(())
                })?;
            }
        }
        if is_new {
            if let Some(default_index) = planned
                .modes
                .iter()
                .position(|mode| truthy(&mode.is_default))
                && default_index > 0
            {
                g.set_default_mode(&collection_id, &ids[default_index])?;
            }
            if truthy(&planned.mode_attribute) {
                let attribute = JsString(js_string(&planned.mode_attribute)?);
                g.update_variable_collection(&collection_id, |collection| {
                    set_rest(
                        "modeAttribute",
                        Some(JsValue::String(attribute.0.clone())),
                        &mut collection.rest,
                    );
                    Ok(())
                })?;
            }
        }
        mode_ids.push(ids);
    }
    // Every variable exists before any value is set, so aliases can point at later ones.
    let mut created: Vec<Vec<JsString>> = Vec::new();
    for (index, planned) in plan.collections.iter().enumerate() {
        let collection_id = &collection_ids[index];
        let mut ids = Vec::new();
        for variable in &planned.variables {
            if let Some(existing) = &variable.existing_id
                && g.vars()
                    .variables()
                    .contains_key(&JsString(existing.clone()))
            {
                ids.push(JsString(existing.clone()));
                continue;
            }
            let type_ = match variable.type_ {
                "COLOR" => VarType::Color,
                "FLOAT" => VarType::Float,
                "STRING" => VarType::String,
                "BOOLEAN" => VarType::Boolean,
                // `variableTypeOf` maps a token to one of these four; another type cannot come
                // from the decoder, so this is a graph-invariant break, not a missing path.
                _ => {
                    return Err(format!("InvalidOp: variable type \"{}\"", variable.type_));
                }
            };
            ids.push(g.create_variable(
                JsString(variable.name.clone()),
                type_,
                collection_id.clone(),
                None,
            )?);
        }
        created.push(ids);
    }
    // Values, then the token fields every mode shares.
    for (collection_index, planned) in plan.collections.iter().enumerate() {
        for (variable_index, variable) in planned.variables.iter().enumerate() {
            let made = &created[collection_index][variable_index];
            let modes = &mode_ids[collection_index];
            for (mode_index, value) in variable.values.iter().enumerate() {
                let Some(value) = value else { continue };
                let Some(next) = applied_value(value, &created) else {
                    continue;
                };
                let Some(mode_id) = modes.get(mode_index) else {
                    continue;
                };
                let mode_text = String::from_utf16_lossy(&mode_id.0);
                if stored_value(g, made, &mode_text).is_some_and(|stored| is_equal(&stored, &next))
                {
                    continue;
                }
                let written = value_of_js(&next)?;
                let wrote = g.update_variable(made, |variable| {
                    variable.values_by_mode.insert(
                        JsString(mode_text.clone().encode_utf16().collect()),
                        written.clone(),
                    );
                    Ok(())
                })?;
                if wrote && !changed.contains(made) {
                    changed.push(made.clone());
                }
            }
            let mut expressions = JsObject::new();
            for (mode_index, css) in variable.expressions.iter().enumerate() {
                let Some(mode_id) = modes.get(mode_index) else {
                    continue;
                };
                let resolved = g.vars().variables().get(made).and_then(|variable| {
                    variable
                        .values_by_mode
                        .get(&String::from_utf16_lossy(&mode_id.0))
                });
                if truthy(css)
                    && let Some(VarValue::Num(resolved)) = resolved
                {
                    expressions.insert(
                        &String::from_utf16_lossy(&mode_id.0),
                        obj(vec![
                            ("css", css.clone()),
                            ("resolved", JsValue::Number(*resolved)),
                        ]),
                    );
                }
            }
            let expressions = (!expressions.is_empty()).then_some(JsValue::Object(expressions));
            g.update_variable(made, |made| {
                set_rest("unit", optional_js(&variable.unit), &mut made.rest);
                set_rest("scopes", optional_js(&variable.scopes), &mut made.rest);
                set_rest(
                    "codeSyntax",
                    optional_js(&variable.code_syntax),
                    &mut made.rest,
                );
                set_rest("expressions", expressions.clone(), &mut made.rest);
                made.hidden_from_publishing = !nullish(&variable.hidden_from_publishing)
                    && truthy(&variable.hidden_from_publishing);
                if !nullish(&variable.description) {
                    made.description = JsString(js_string(&variable.description)?);
                }
                Ok(())
            })?;
        }
    }
    Ok((
        obj(vec![
            (
                "collectionIds",
                JsValue::Array(
                    collection_ids
                        .iter()
                        .map(|id| JsValue::String(id.0.clone()))
                        .collect(),
                ),
            ),
            (
                "variableIds",
                JsValue::Array(
                    created
                        .iter()
                        .flatten()
                        .map(|id| JsValue::String(id.0.clone()))
                        .collect(),
                ),
            ),
            ("styleNodeIds", JsValue::Array(Vec::new())),
        ]),
        changed,
    ))
}
