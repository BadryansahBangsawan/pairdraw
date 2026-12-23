//! The design-token import plan (`io/formats/design-tokens/plan/index.ts`, `plan/changes.ts` and
//! `plan/styles.ts`): which collections, modes, variables and text/effect styles importing a
//! token bundle would add or update, and how many things that changes.

use std::collections::VecDeque;

use design_tokens::decode::{Decoded, Failure, Value, decode_variable_token};
use design_tokens::port::{PAIRDRAW_EXTENSION, is_str, path_name_units, reference};
use indexmap::IndexMap;
use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::fields::{PatchExt, get as node_field_value};
use scene_graph::scene::values::deep_eq;
use scene_graph::scene::variables::model::read_value;
use scene_graph::scene::variables::{Collection, VarType, VarValue, Variable};
use scene_graph::types::{
    Field, JsString, NodeField, NodePatch, SharedStyleType, Slot, TextLength, TextLengthUnit,
};

use crate::{Editor, R};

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

/// A variable a bound text-style field points at, as Pairdraw records it (`aliasData`).
#[derive(Clone, Debug)]
struct BindingTarget {
    set: Text,
    name: Text,
}

/// `PlannedStyle` (`plan/styles.ts:20`).
#[derive(Clone, Debug)]
pub(crate) struct PlannedStyle {
    kind: &'static str,
    name: Text,
    existing_node_id: Option<Text>,
    fields: JsValue,
    bindings: Vec<(&'static str, AliasTarget)>,
}

/// `TokenImportPlan`.
#[derive(Clone, Debug)]
pub struct Plan {
    pub(crate) collections: Vec<PlannedCollection>,
    pub(crate) styles: Vec<PlannedStyle>,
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
    /// Tokens by path in each collection's default mode, then composites, first one winning.
    literals: IndexMap<Text, JsValue>,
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
    let mut literals: IndexMap<Text, JsValue> = IndexMap::new();
    if let Ok(JsValue::Array(collections)) = get(planner.bundle, "collections") {
        for collection in collections {
            let modes = items(&get(&collection, "modes").unwrap_or(JsValue::Undefined));
            let mode = modes
                .iter()
                .find(|mode| ops::get(mode, "isDefault").is_ok_and(|value| ops::truthy(&value)))
                .or_else(|| modes.first());
            let Some(mode) = mode else { continue };
            for token in items(&get(mode, "tokens").unwrap_or(JsValue::Undefined)) {
                let path = get(&token, "path").unwrap_or(JsValue::Undefined);
                literals.entry(join_path(&path)).or_insert(token);
            }
        }
    }
    for token in items(&get(planner.bundle, "composites").unwrap_or(JsValue::Undefined)) {
        let path = get(&token, "path").unwrap_or(JsValue::Undefined);
        literals.entry(join_path(&path)).or_insert(token);
    }
    Indexes {
        variables,
        planned,
        literals,
    }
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

// --- Styles (`plan/styles.ts`, `apply.ts`) --------------------------------------------------

const TEXT_BINDING_FIELDS: [&str; 4] = ["fontFamily", "fontSize", "letterSpacing", "lineHeight"];
const TEXT_STYLE_FIELDS: [&str; 8] = [
    "fontFamily",
    "fontWeight",
    "italic",
    "fontSize",
    "lineHeight",
    "letterSpacing",
    "textDecoration",
    "textCase",
];
const AUTO_LINE_HEIGHT: f64 = 1.2;

#[derive(Clone, Debug)]
struct Typography {
    font_family: Text,
    font_weight: f64,
    italic: bool,
    font_size: f64,
    line_height: Option<TextLength>,
    letter_spacing: TextLength,
    text_decoration: &'static str,
    text_case: &'static str,
}

#[derive(Clone, Debug)]
struct OwnText {
    text: Typography,
    bindings: Option<JsObject>,
    alias_data: IndexMap<Text, BindingTarget>,
}

fn picklist(value: &JsValue, allowed: &[&'static str]) -> Option<&'static str> {
    let JsValue::String(units) = value else {
        return None;
    };
    let text = String::from_utf16_lossy(units);
    allowed.iter().copied().find(|item| *item == text)
}

fn number_value(value: &JsValue) -> Option<f64> {
    match value {
        JsValue::Number(number) if !number.is_nan() => Some(*number),
        _ => None,
    }
}

fn length_from_js(value: &JsValue) -> Option<TextLength> {
    let JsValue::Object(object) = value else {
        return None;
    };
    let unit = match object.get("unit")? {
        JsValue::String(units) => match String::from_utf16_lossy(units).as_str() {
            "PIXELS" => TextLengthUnit::Pixels,
            "PERCENT" => TextLengthUnit::Percent,
            _ => return None,
        },
        _ => return None,
    };
    let value = number_value(object.get("value")?)?;
    Some(TextLength { unit, value })
}

fn own_text(token: &JsValue) -> Option<OwnText> {
    let JsValue::Object(extensions) = member(token, "extensions")? else {
        return None;
    };
    let JsValue::Object(own) = extensions.get(PAIRDRAW_EXTENSION)? else {
        return None;
    };
    let JsValue::Object(text) = own.get("text")? else {
        return None;
    };
    let font_family = match text.get("fontFamily")? {
        JsValue::String(units) => units.clone(),
        _ => return None,
    };
    let font_weight = number_value(text.get("fontWeight")?)?;
    let italic = match text.get("italic")? {
        JsValue::Bool(value) => *value,
        _ => return None,
    };
    let font_size = number_value(text.get("fontSize")?)?;
    let line_height = match text.get("lineHeight")? {
        JsValue::Null => None,
        value => Some(length_from_js(value)?),
    };
    let letter_spacing = length_from_js(text.get("letterSpacing")?)?;
    let text_decoration = picklist(
        text.get("textDecoration")?,
        &["NONE", "UNDERLINE", "STRIKETHROUGH"],
    )?;
    let text_case = picklist(
        text.get("textCase")?,
        &["ORIGINAL", "UPPER", "LOWER", "TITLE"],
    )?;
    let bindings = match own.get("bindings") {
        None | Some(JsValue::Undefined) => None,
        Some(JsValue::Object(entries)) => {
            let mut out = JsObject::new();
            for (key, value) in entries.iter() {
                let JsValue::String(units) = value else {
                    return None;
                };
                out.insert(&key.to_vec(), JsValue::String(units.clone()));
            }
            Some(out)
        }
        Some(_) => return None,
    };
    let mut alias_data = IndexMap::new();
    if let Some(JsValue::Object(entries)) = own.get("aliasData") {
        for (key, value) in entries.iter() {
            let JsValue::Object(target) = value else {
                continue;
            };
            let Some(JsValue::String(set)) = target.get("targetVariableSetName") else {
                continue;
            };
            let Some(JsValue::String(name)) = target.get("targetVariableName") else {
                continue;
            };
            alias_data.insert(
                key.to_vec(),
                BindingTarget {
                    set: set.clone(),
                    name: name.clone(),
                },
            );
        }
    }
    Some(OwnText {
        text: Typography {
            font_family,
            font_weight,
            italic,
            font_size,
            line_height,
            letter_spacing,
            text_decoration,
            text_case,
        },
        bindings,
        alias_data,
    })
}

fn length_pixels(length: &TextLength, font_size: f64) -> f64 {
    match length.unit {
        TextLengthUnit::Pixels => length.value,
        TextLengthUnit::Percent => (length.value / 100.0) * font_size,
    }
}

fn dimension_js(px: f64) -> JsValue {
    let trimmed = design_tokens::port::trim_number(px).unwrap_or(px);
    obj(vec![
        ("value", JsValue::Number(trimmed)),
        ("unit", JsValue::string("px")),
    ])
}

fn length_js(length: &TextLength) -> JsValue {
    let unit = match length.unit {
        TextLengthUnit::Pixels => "PIXELS",
        TextLengthUnit::Percent => "PERCENT",
    };
    obj(vec![
        ("value", JsValue::Number(length.value)),
        ("unit", JsValue::string(unit)),
    ])
}

fn typography_value_js(text: &Typography, bindings: Option<&JsObject>) -> JsValue {
    let bound = |field: &str| bindings.and_then(|entries| entries.get(field)).cloned();
    let line_height = match &text.line_height {
        Some(length) => {
            let px = length_pixels(length, text.font_size);
            if text.font_size <= 0.0 {
                JsValue::Number(AUTO_LINE_HEIGHT)
            } else {
                let ratio = px / text.font_size;
                JsValue::Number(design_tokens::port::trim_number(ratio).unwrap_or(ratio))
            }
        }
        None => JsValue::Number(AUTO_LINE_HEIGHT),
    };
    obj(vec![
        (
            "fontFamily",
            bound("fontFamily").unwrap_or(JsValue::String(text.font_family.clone())),
        ),
        (
            "fontSize",
            bound("fontSize").unwrap_or_else(|| dimension_js(text.font_size)),
        ),
        ("fontWeight", JsValue::Number(text.font_weight)),
        ("lineHeight", line_height),
        (
            "letterSpacing",
            bound("letterSpacing").unwrap_or_else(|| {
                dimension_js(length_pixels(&text.letter_spacing, text.font_size))
            }),
        ),
    ])
}

fn own_text_current(token: &JsValue, own: &OwnText) -> bool {
    let value = typography_value_js(&own.text, own.bindings.as_ref());
    let token_value = member(token, "value")
        .cloned()
        .unwrap_or(JsValue::Undefined);
    is_equal(&token_value, &value)
}

fn typography_fields(text: &Typography) -> JsObject {
    let mut fields = JsObject::new();
    fields.insert("fontFamily", JsValue::String(text.font_family.clone()));
    fields.insert("fontWeight", JsValue::Number(text.font_weight));
    fields.insert("italic", JsValue::Bool(text.italic));
    fields.insert("fontSize", JsValue::Number(text.font_size));
    fields.insert(
        "lineHeight",
        match &text.line_height {
            Some(length) => length_js(length),
            None => JsValue::Null,
        },
    );
    fields.insert("letterSpacing", length_js(&text.letter_spacing));
    fields.insert("textDecoration", JsValue::string(text.text_decoration));
    fields.insert("textCase", JsValue::string(text.text_case));
    fields
}

#[derive(Clone, Debug)]
struct DecodedText {
    font_family: Text,
    font_size: f64,
    font_weight: f64,
    line_height: Option<TextLength>,
    letter_spacing: TextLength,
}

fn decoded_text_fields_js(decoded: &DecodedText) -> JsObject {
    let mut fields = JsObject::new();
    fields.insert("fontFamily", JsValue::String(decoded.font_family.clone()));
    fields.insert("fontSize", JsValue::Number(decoded.font_size));
    fields.insert("fontWeight", JsValue::Number(decoded.font_weight));
    fields.insert(
        "lineHeight",
        match &decoded.line_height {
            Some(length) => length_js(length),
            None => JsValue::Null,
        },
    );
    fields.insert("letterSpacing", length_js(&decoded.letter_spacing));
    fields
}

#[derive(Clone, Debug)]
enum Resolved {
    Token(JsValue),
    Value(JsValue),
}

fn resolve_literal(planner: &mut Planner<'_>, path: &[Text], depth: usize) -> Option<Resolved> {
    if depth > 16 {
        return None;
    }
    if planner.indexes.is_none() {
        planner.indexes = Some(build_indexes(planner));
    }
    let key = path.join(&u16::from(b'.'));
    let token = planner.indexes.as_ref()?.literals.get(&key).cloned();
    if let Some(token) = token {
        let value = ops::get(&token, "value").ok()?;
        if let Some(next) = reference(&value) {
            return resolve_literal(planner, &next, depth + 1);
        }
        return Some(Resolved::Token(token));
    }
    let name = path_name_units(path);
    let id = planner
        .indexes
        .as_ref()?
        .variables
        .get(&name)?
        .first()?
        .clone();
    let value = planner.graph.resolve_variable(&JsString(id), None, None)?;
    Some(Resolved::Value(var_value_js(&value)?))
}

fn field_value<T>(
    planner: &mut Planner<'_>,
    raw: &JsValue,
    decode: impl Fn(&JsValue) -> Option<T>,
) -> Option<T> {
    match reference(raw) {
        Some(path) => match resolve_literal(planner, &path, 0)? {
            Resolved::Token(token) => decode(&ops::get(&token, "value").ok()?),
            Resolved::Value(value) => decode(&value),
        },
        None => decode(raw),
    }
}

fn decode_dimension_value(value: &JsValue) -> Option<f64> {
    if let JsValue::Object(object) = value {
        let number = number_value(object.get("value")?)?;
        let unit = match object.get("unit")? {
            JsValue::String(units) => String::from_utf16_lossy(units),
            _ => return None,
        };
        return Some(if unit == "rem" { number * 16.0 } else { number });
    }
    let JsValue::String(units) = value else {
        return None;
    };
    sg_css::parse_css_number(Some(String::from_utf16_lossy(units)))
        .ok()
        .flatten()
}

fn pixels(value: &JsValue) -> Option<f64> {
    match value {
        JsValue::Number(number) => Some(*number),
        _ => decode_dimension_value(value),
    }
}

fn decoded_text_fields(token: &JsValue, planner: &mut Planner<'_>) -> Option<DecodedText> {
    let JsValue::Object(value) = member(token, "value")? else {
        return None;
    };
    let missing = JsValue::Undefined;
    let font_family = field_value(
        planner,
        value.get("fontFamily").unwrap_or(&missing),
        design_tokens::port::decode_font_family_value,
    )?;
    let font_size = field_value(planner, value.get("fontSize").unwrap_or(&missing), pixels)?;
    let multiplier = field_value(
        planner,
        value.get("lineHeight").unwrap_or(&missing),
        |value| match value {
            JsValue::Number(number) => Some(*number),
            _ => None,
        },
    );
    let line_height_px = if multiplier.is_none() {
        field_value(planner, value.get("lineHeight").unwrap_or(&missing), pixels)
    } else {
        None
    };
    let font_weight = field_value(
        planner,
        value.get("fontWeight").unwrap_or(&missing),
        design_tokens::port::decode_font_weight_value,
    )
    .unwrap_or(400.0);
    let line_height = match multiplier {
        Some(multiplier) => Some(TextLength {
            unit: TextLengthUnit::Percent,
            value: multiplier * 100.0,
        }),
        None => line_height_px.map(|value| TextLength {
            unit: TextLengthUnit::Pixels,
            value,
        }),
    };
    let letter_spacing = TextLength {
        unit: TextLengthUnit::Pixels,
        value: field_value(
            planner,
            value.get("letterSpacing").unwrap_or(&missing),
            pixels,
        )
        .unwrap_or(0.0),
    };
    Some(DecodedText {
        font_family,
        font_size,
        font_weight,
        line_height,
        letter_spacing,
    })
}

fn text_fields(token: &JsValue, planner: &mut Planner<'_>) -> Option<JsValue> {
    let own = own_text(token);
    if let Some(own) = &own
        && own_text_current(token, own)
    {
        return Some(JsValue::Object(typography_fields(&own.text)));
    }
    let decoded = decoded_text_fields(token, planner)?;
    let Some(own) = own else {
        return Some(JsValue::Object(decoded_text_fields_js(&decoded)));
    };
    let mut fields = typography_fields(&own.text);
    fields.insert("fontFamily", JsValue::String(decoded.font_family));
    fields.insert("fontSize", JsValue::Number(decoded.font_size));
    fields.insert("fontWeight", JsValue::Number(decoded.font_weight));
    fields.insert(
        "lineHeight",
        match &decoded.line_height {
            Some(length) => length_js(length),
            None => JsValue::Null,
        },
    );
    fields.insert("letterSpacing", length_js(&decoded.letter_spacing));
    Some(JsValue::Object(fields))
}

fn recorded_target<'a>(
    own: Option<&'a OwnText>,
    field: &str,
    reference: &JsValue,
) -> Option<&'a BindingTarget> {
    let own = own?;
    if matches!(reference, JsValue::Undefined) {
        return None;
    }
    let bindings = own.bindings.as_ref()?;
    if bindings.get(field) != Some(reference) {
        return None;
    }
    own.alias_data.get(&field.encode_utf16().collect::<Text>())
}

fn text_bindings(token: &JsValue, planner: &mut Planner<'_>) -> Vec<(&'static str, AliasTarget)> {
    let own = own_text(token);
    let references = match &own {
        Some(own) if own_text_current(token, own) => own
            .bindings
            .clone()
            .map(JsValue::Object)
            .unwrap_or_else(|| JsValue::Object(JsObject::new())),
        _ => match member(token, "value") {
            Some(JsValue::Object(_)) => member(token, "value")
                .cloned()
                .unwrap_or(JsValue::Undefined),
            _ => JsValue::Object(JsObject::new()),
        },
    };
    let mut bindings = Vec::new();
    for field in TEXT_BINDING_FIELDS {
        let Some(reference) = member(&references, field) else {
            continue;
        };
        let Some(path) = reference_units(reference) else {
            continue;
        };
        let target = recorded_target(own.as_ref(), field, reference);
        let collection = target
            .map(|target| JsValue::String(target.set.clone()))
            .unwrap_or(JsValue::Undefined);
        let name = target
            .map(|target| JsValue::String(target.name.clone()))
            .unwrap_or(JsValue::Undefined);
        if let Some(alias) = alias_target(planner, 0, &path, &collection, &name) {
            bindings.push((field, alias));
        }
    }
    bindings
}

fn reference_units(value: &JsValue) -> Option<Vec<Text>> {
    reference(value)
}

fn js_to_json(value: &JsValue) -> serde_json::Value {
    use serde_json::Value as Json;
    match value {
        JsValue::Null | JsValue::Undefined => Json::Null,
        JsValue::Bool(value) => Json::Bool(*value),
        JsValue::Number(number) => {
            serde_json::Number::from_f64(*number).map_or(Json::Null, Json::Number)
        }
        JsValue::String(units) => Json::String(String::from_utf16_lossy(units)),
        JsValue::Array(items) => Json::Array(items.iter().map(js_to_json).collect()),
        JsValue::Object(entries) => {
            let mut map = serde_json::Map::new();
            for (key, value) in entries.iter() {
                map.insert(String::from_utf16_lossy(key), js_to_json(value));
            }
            Json::Object(map)
        }
        JsValue::Map(entries) => Json::Array(
            entries
                .iter()
                .map(|(k, v)| Json::Array(vec![js_to_json(k), js_to_json(v)]))
                .collect(),
        ),
        JsValue::Set(items) => Json::Array(items.iter().map(js_to_json).collect()),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => Json::Array(
            bytes
                .iter()
                .map(|byte| Json::Number((*byte).into()))
                .collect(),
        ),
        JsValue::BigInt(text) => Json::String(text.clone()),
        JsValue::Date(text) => Json::String(text.clone()),
    }
}

fn json_to_js(value: &serde_json::Value) -> JsValue {
    match value {
        serde_json::Value::Null => JsValue::Null,
        serde_json::Value::Bool(value) => JsValue::Bool(*value),
        serde_json::Value::Number(number) => number.as_f64().map_or(JsValue::Null, JsValue::Number),
        serde_json::Value::String(text) => JsValue::string(text),
        serde_json::Value::Array(items) => JsValue::Array(items.iter().map(json_to_js).collect()),
        serde_json::Value::Object(entries) => {
            let mut out = JsObject::new();
            for (key, value) in entries {
                out.insert(key, json_to_js(value));
            }
            JsValue::Object(out)
        }
    }
}

fn decode_color_field(
    planner: &mut Planner<'_>,
    raw: &JsValue,
    profile: &JsValue,
) -> Option<JsValue> {
    field_value(planner, raw, |value| {
        if let JsValue::Object(object) = value
            && matches!(object.get("r"), Some(JsValue::Number(_)))
        {
            return Some(value.clone());
        }
        match design_tokens::port::decode_color_value(value.clone(), profile) {
            Ok(JsValue::Null) => None,
            Ok(color) => Some(color),
            Err(_) => None,
        }
    })
}

fn shadow_effects(
    raw: &JsValue,
    planner: &mut Planner<'_>,
    profile: &JsValue,
    depth: usize,
) -> Option<Vec<JsValue>> {
    if let Some(path) = reference_units(raw) {
        let resolved = if depth < 16 {
            resolve_literal(planner, &path, 0)
        } else {
            None
        };
        return match resolved {
            Some(Resolved::Token(token)) => {
                let value = member(&token, "value")
                    .cloned()
                    .unwrap_or(JsValue::Undefined);
                shadow_list(&value, planner, profile, depth + 1)
            }
            _ => None,
        };
    }
    let JsValue::Object(object) = raw else {
        return None;
    };
    let profile = profile.clone();
    let color = decode_color_field(
        planner,
        object.get("color").unwrap_or(&JsValue::Undefined),
        &profile,
    )?;
    let missing = JsValue::Undefined;
    let length = |planner: &mut Planner<'_>, key: &str| -> f64 {
        field_value(planner, object.get(key).unwrap_or(&missing), pixels).unwrap_or(0.0)
    };
    let (offset_x, offset_y) = (length(planner, "offsetX"), length(planner, "offsetY"));
    let radius = length(planner, "blur");
    let spread = length(planner, "spread");
    let kind = match object.get("inset") {
        Some(JsValue::Bool(true)) => "INNER_SHADOW",
        _ => "DROP_SHADOW",
    };
    let mut effect = JsObject::new();
    effect.insert("type", JsValue::string(kind));
    effect.insert("color", color);
    effect.insert(
        "offset",
        obj(vec![
            ("x", JsValue::Number(offset_x)),
            ("y", JsValue::Number(offset_y)),
        ]),
    );
    effect.insert("radius", JsValue::Number(radius));
    effect.insert("spread", JsValue::Number(spread));
    effect.insert("visible", JsValue::Bool(true));
    effect.insert("blendMode", JsValue::string("NORMAL"));
    Some(vec![JsValue::Object(effect)])
}

fn shadow_list(
    value: &JsValue,
    planner: &mut Planner<'_>,
    profile: &JsValue,
    depth: usize,
) -> Option<Vec<JsValue>> {
    let entries: Vec<JsValue> = match value {
        JsValue::Array(items) => items.clone(),
        other => vec![other.clone()],
    };
    let mut effects = Vec::new();
    for entry in &entries {
        effects.extend(shadow_effects(entry, planner, profile, depth)?);
    }
    (!effects.is_empty()).then_some(effects)
}

fn is_shadow_effect(effect: &JsValue) -> bool {
    let JsValue::Object(object) = effect else {
        return false;
    };
    matches!(
        object.get("type"),
        Some(JsValue::String(kind))
            if kind.iter().copied().eq("DROP_SHADOW".encode_utf16())
                || kind.iter().copied().eq("INNER_SHADOW".encode_utf16())
    )
}

fn replace_shadows(exact: &[JsValue], shadows: &[JsValue]) -> Vec<JsValue> {
    let mut queue: VecDeque<JsValue> = shadows.iter().cloned().collect();
    let mut effects = Vec::new();
    for effect in exact {
        let visible = effect
            .as_object()
            .and_then(|object| object.get("visible"))
            .is_some_and(ops::truthy);
        if !is_shadow_effect(effect) || !visible {
            effects.push(effect.clone());
            continue;
        }
        if let Some(next) = queue.pop_front() {
            effects.push(next);
        }
    }
    effects.extend(queue);
    effects
}

trait JsObjectExt {
    fn as_object(&self) -> Option<&JsObject>;
}

impl JsObjectExt for JsValue {
    fn as_object(&self) -> Option<&JsObject> {
        match self {
            JsValue::Object(object) => Some(object),
            _ => None,
        }
    }
}

fn only_keys(object: &JsObject, allowed: &[&str]) -> bool {
    object.keys().all(|key| {
        let key = String::from_utf16_lossy(key);
        allowed.contains(&key.as_str())
    })
}

fn finite_number(value: Option<&JsValue>, min: Option<f64>, max: Option<f64>) -> Option<f64> {
    let number = number_value(value?)?;
    if !number.is_finite() {
        return None;
    }
    if min.is_some_and(|min| number < min) || max.is_some_and(|max| number > max) {
        return None;
    }
    Some(number)
}

fn figma_color(value: Option<&JsValue>) -> Option<JsValue> {
    let JsValue::Object(object) = value? else {
        return None;
    };
    if !only_keys(object, &["r", "g", "b", "a"]) {
        return None;
    }
    let r = finite_number(object.get("r"), Some(0.0), Some(1.0))?;
    let g = finite_number(object.get("g"), Some(0.0), Some(1.0))?;
    let b = finite_number(object.get("b"), Some(0.0), Some(1.0))?;
    let a = finite_number(object.get("a"), Some(0.0), Some(1.0))?;
    Some(obj(vec![
        ("r", JsValue::Number(r)),
        ("g", JsValue::Number(g)),
        ("b", JsValue::Number(b)),
        ("a", JsValue::Number(a)),
    ]))
}

fn figma_vector(value: Option<&JsValue>) -> Option<JsValue> {
    let JsValue::Object(object) = value? else {
        return None;
    };
    if !only_keys(object, &["x", "y"]) {
        return None;
    }
    let x = finite_number(object.get("x"), None, None)?;
    let y = finite_number(object.get("y"), None, None)?;
    Some(obj(vec![
        ("x", JsValue::Number(x)),
        ("y", JsValue::Number(y)),
    ]))
}

const BLEND_MODES: [&str; 18] = [
    "NORMAL",
    "DARKEN",
    "MULTIPLY",
    "LINEAR_BURN",
    "COLOR_BURN",
    "LIGHTEN",
    "SCREEN",
    "LINEAR_DODGE",
    "COLOR_DODGE",
    "OVERLAY",
    "SOFT_LIGHT",
    "HARD_LIGHT",
    "DIFFERENCE",
    "EXCLUSION",
    "HUE",
    "SATURATION",
    "COLOR",
    "LUMINOSITY",
];

const PASS_THROUGH_BLEND: &str = "PASS_THROUGH";

fn figma_effect_scene(value: &JsValue) -> Option<JsValue> {
    let JsValue::Object(object) = value else {
        return None;
    };
    let kind = match object.get("type")? {
        JsValue::String(units) => String::from_utf16_lossy(units),
        _ => return None,
    };
    if kind == "GLASS" || kind == "SHADER" || kind == "NOISE" || kind == "TEXTURE" {
        return None;
    }
    if kind == "DROP_SHADOW" || kind == "INNER_SHADOW" {
        let allowed: &[&str] = if kind == "DROP_SHADOW" {
            &[
                "type",
                "color",
                "offset",
                "radius",
                "spread",
                "visible",
                "blendMode",
                "boundVariables",
                "showShadowBehindNode",
            ]
        } else {
            &[
                "type",
                "color",
                "offset",
                "radius",
                "spread",
                "visible",
                "blendMode",
                "boundVariables",
            ]
        };
        if !only_keys(object, allowed) {
            return None;
        }
        let color = figma_color(object.get("color"))?;
        let offset = figma_vector(object.get("offset"))?;
        let radius = finite_number(object.get("radius"), Some(0.0), None)?;
        let spread = match object.get("spread") {
            None | Some(JsValue::Undefined) => 0.0,
            value => finite_number(value, None, None)?,
        };
        let visible = match object.get("visible")? {
            JsValue::Bool(value) => *value,
            _ => return None,
        };
        let blend = match object.get("blendMode")? {
            JsValue::String(units) => {
                let text = String::from_utf16_lossy(units);
                if !BLEND_MODES.contains(&text.as_str()) && text != PASS_THROUGH_BLEND {
                    return None;
                }
                if text == PASS_THROUGH_BLEND {
                    "NORMAL".to_owned()
                } else {
                    text
                }
            }
            _ => return None,
        };
        if let Some(value) = object.get("boundVariables") {
            let JsValue::Object(bound) = value else {
                return None;
            };
            if !bound.is_empty() {
                return None;
            }
        }
        let mut scene = JsObject::new();
        scene.insert("type", JsValue::string(&kind));
        scene.insert("color", color);
        scene.insert("offset", offset);
        scene.insert("radius", JsValue::Number(radius));
        scene.insert("spread", JsValue::Number(spread));
        scene.insert("visible", JsValue::Bool(visible));
        scene.insert("blendMode", JsValue::string(&blend));
        if let Some(value) = object.get("showShadowBehindNode") {
            let JsValue::Bool(value) = value else {
                return None;
            };
            scene.insert("showShadowBehindNode", JsValue::Bool(*value));
        }
        return Some(JsValue::Object(scene));
    }
    if kind == "LAYER_BLUR" || kind == "BACKGROUND_BLUR" {
        if !only_keys(
            object,
            &["type", "radius", "visible", "blurType", "boundVariables"],
        ) {
            return None;
        }
        let radius = finite_number(object.get("radius"), Some(0.0), None)?;
        let visible = match object.get("visible")? {
            JsValue::Bool(value) => *value,
            _ => return None,
        };
        if let Some(value) = object.get("blurType") {
            match value {
                JsValue::String(units) if units.iter().copied().eq("NORMAL".encode_utf16()) => {}
                _ => return None,
            }
        }
        if let Some(value) = object.get("boundVariables") {
            let JsValue::Object(bound) = value else {
                return None;
            };
            if !bound.is_empty() {
                return None;
            }
        }
        let mut scene = JsObject::new();
        scene.insert("type", JsValue::string(&kind));
        scene.insert(
            "color",
            obj(vec![
                ("r", JsValue::Number(0.0)),
                ("g", JsValue::Number(0.0)),
                ("b", JsValue::Number(0.0)),
                ("a", JsValue::Number(0.0)),
            ]),
        );
        scene.insert(
            "offset",
            obj(vec![
                ("x", JsValue::Number(0.0)),
                ("y", JsValue::Number(0.0)),
            ]),
        );
        scene.insert("radius", JsValue::Number(radius));
        scene.insert("spread", JsValue::Number(0.0));
        scene.insert("visible", JsValue::Bool(visible));
        return Some(JsValue::Object(scene));
    }
    None
}

fn try_parse_figma_effects(value: &JsValue) -> Option<Vec<JsValue>> {
    let JsValue::Array(items) = value else {
        return None;
    };
    let mut effects = Vec::new();
    let mut seen_texture = false;
    for item in items {
        if let JsValue::Object(object) = item
            && let Some(JsValue::String(kind)) = object.get("type")
        {
            let kind = String::from_utf16_lossy(kind);
            if kind == "GLASS" || kind == "SHADER" {
                return None;
            }
        }
        let scene = figma_effect_scene(item)?;
        let texture = scene
            .as_object()
            .and_then(|object| object.get("type"))
            .is_some_and(|kind| match kind {
                JsValue::String(units) => units.iter().copied().eq("TEXTURE".encode_utf16()),
                _ => false,
            });
        if texture {
            if seen_texture {
                continue;
            }
            seen_texture = true;
        }
        effects.push(scene);
    }
    Some(effects)
}

fn shadow_token_value_js(effects: &[JsValue], profile: &str) -> JsValue {
    let mut values = Vec::new();
    for effect in effects {
        if !is_shadow_effect(effect) {
            continue;
        }
        let Some(object) = effect.as_object() else {
            continue;
        };
        if !object.get("visible").is_some_and(ops::truthy) {
            continue;
        }
        let color = object.get("color").cloned().unwrap_or(JsValue::Null);
        let color = design_tokens::port::color_token_value(
            js_to_json(&color),
            serde_json::Value::String(profile.to_owned()),
        )
        .map(|value| json_to_js(&value))
        .unwrap_or(JsValue::Null);
        let offset = object.get("offset").and_then(JsValue::as_object);
        let x = offset
            .and_then(|offset| offset.get("x"))
            .and_then(number_value)
            .unwrap_or(0.0);
        let y = offset
            .and_then(|offset| offset.get("y"))
            .and_then(number_value)
            .unwrap_or(0.0);
        let radius = object.get("radius").and_then(number_value).unwrap_or(0.0);
        let spread = object.get("spread").and_then(number_value).unwrap_or(0.0);
        let mut shadow = JsObject::new();
        shadow.insert("color", color);
        shadow.insert("offsetX", dimension_js(x));
        shadow.insert("offsetY", dimension_js(y));
        shadow.insert("blur", dimension_js(radius));
        shadow.insert("spread", dimension_js(spread));
        if let Some(JsValue::String(kind)) = object.get("type")
            && kind.iter().copied().eq("INNER_SHADOW".encode_utf16())
        {
            shadow.insert("inset", JsValue::Bool(true));
        }
        values.push(JsValue::Object(shadow));
    }
    match values.len() {
        0 => JsValue::Undefined,
        1 => values.remove(0),
        _ => JsValue::Array(values),
    }
}

fn own_effects(token: &JsValue) -> Option<JsValue> {
    let JsValue::Object(extensions) = member(token, "extensions")? else {
        return None;
    };
    let JsValue::Object(own) = extensions.get(PAIRDRAW_EXTENSION)? else {
        return None;
    };
    let JsValue::Array(effects) = own.get("effects")? else {
        return None;
    };
    Some(JsValue::Array(effects.clone()))
}

fn effect_fields(token: &JsValue, planner: &mut Planner<'_>, profile: &str) -> Option<JsValue> {
    let exact = own_effects(token).and_then(|effects| try_parse_figma_effects(&effects));
    let profile_js = JsValue::string(profile);
    if let Some(exact) = &exact {
        let value = shadow_token_value_js(exact, profile);
        let token_value = member(token, "value")
            .cloned()
            .unwrap_or(JsValue::Undefined);
        if is_equal(&token_value, &value) {
            return Some(obj(vec![("effects", JsValue::Array(exact.clone()))]));
        }
    }
    let token_value = member(token, "value")
        .cloned()
        .unwrap_or(JsValue::Undefined);
    let shadows = shadow_list(&token_value, planner, &profile_js, 0)?;
    let effects = match exact {
        Some(exact) => replace_shadows(&exact, &shadows),
        None => shadows,
    };
    Some(obj(vec![("effects", JsValue::Array(effects))]))
}

fn plan_styles(planner: &mut Planner<'_>) -> R<(Vec<PlannedStyle>, Vec<Skip>)> {
    let text_styles = planner
        .graph
        .get_shared_styles("text", &mut |_, _| std::cmp::Ordering::Equal);
    let effect_styles = planner
        .graph
        .get_shared_styles("effect", &mut |_, _| std::cmp::Ordering::Equal);
    let composites = items(&get(planner.bundle, "composites")?);
    let profile = String::from_utf16_lossy(&planner.graph.document_color_space.0);
    let mut styles = Vec::new();
    let mut skipped = Vec::new();
    for token in &composites {
        let name = get(token, "name")?;
        let type_name = match member(token, "type") {
            Some(JsValue::String(units)) => String::from_utf16_lossy(units),
            _ => String::new(),
        };
        let kind = match type_name.as_str() {
            "typography" => "TEXT",
            "shadow" => "EFFECT",
            _ => {
                skipped.push(Skip {
                    name,
                    collection: JsValue::Undefined,
                    reason: "unsupported-type",
                });
                continue;
            }
        };
        let fields = if kind == "TEXT" {
            text_fields(token, planner)
        } else {
            effect_fields(token, planner, &profile)
        };
        let Some(fields) = fields else {
            skipped.push(Skip {
                name,
                collection: JsValue::Undefined,
                reason: "invalid-value",
            });
            continue;
        };
        let style_name = match &name {
            JsValue::String(units) => units.clone(),
            _ => Vec::new(),
        };
        let existing = (if kind == "TEXT" {
            &text_styles
        } else {
            &effect_styles
        })
        .iter()
        .find(|style| {
            style
                .name
                .value()
                .is_some_and(|value| value.0 == style_name)
        })
        .map(|style| style.node_id.0.clone());
        let bindings = if kind == "TEXT" {
            text_bindings(token, planner)
        } else {
            Vec::new()
        };
        styles.push(PlannedStyle {
            kind,
            name: style_name,
            existing_node_id: existing,
            fields,
            bindings,
        });
    }
    Ok((styles, skipped))
}

fn flag(options: &JsValue, key: &str) -> R<bool> {
    Ok(truthy(&get(options, key)?))
}

/// `planTokenImport(graph, bundle, options)`, including styles when `options.styles` is set.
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
    let styles = if flag(options, "styles")? {
        let (styles, skipped) = plan_styles(&mut planner)?;
        planner.skipped.extend(skipped);
        styles
    } else {
        Vec::new()
    };
    Ok(Plan {
        collections: planner.collections,
        styles,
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
    let styles: Vec<JsValue> = plan.styles.iter().map(planned_style_js).collect();
    let variables: Vec<&PlannedVariable> = plan
        .collections
        .iter()
        .flat_map(|c| c.variables.iter())
        .collect();
    let updated = variables.iter().filter(|v| v.existing_id.is_some()).count()
        + plan
            .styles
            .iter()
            .filter(|style| style.existing_node_id.is_some())
            .count();
    let added = variables.len() + plan.styles.len() - updated;
    obj(vec![
        ("collections", JsValue::Array(collections)),
        ("styles", JsValue::Array(styles)),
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

/// `countTokenImportChanges(graph, plan)`: each planned style counts as one.
pub fn count_changes(graph: &Graph, plan: &Plan) -> R<usize> {
    let mut count = plan.styles.len();
    for collection in &plan.collections {
        count += collection_changes(graph, plan, collection)?;
    }
    Ok(count)
}

fn planned_style_js(style: &PlannedStyle) -> JsValue {
    let mut bindings = JsObject::new();
    for (field, target) in &style.bindings {
        bindings.insert(*field, alias_js(target));
    }
    obj(vec![
        ("kind", JsValue::string(style.kind)),
        ("name", JsValue::String(style.name.clone())),
        (
            "existingNodeId",
            style
                .existing_node_id
                .clone()
                .map_or(JsValue::Null, JsValue::String),
        ),
        ("fields", style.fields.clone()),
        ("bindings", JsValue::Object(bindings)),
    ])
}

thread_local! {
    static STYLE_ID_COUNTER: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Starts a script: the ids of styles a token import creates count from one again.
pub fn reset_style_ids() {
    STYLE_ID_COUNTER.with(|counter| counter.set(0));
}

fn random_style_hex() -> String {
    if let Some(bytes) = scene_graph::scene::uuid::random_uuid_bytes() {
        return bytes[..12]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
    }
    let count = STYLE_ID_COUNTER.with(|counter| {
        let next = counter.get() + 1;
        counter.set(next);
        next
    });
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

fn changed_fields_patch(node: &scene_graph::types::SceneNode, fields: &NodePatch) -> NodePatch {
    NodePatch(
        fields
            .0
            .iter()
            .filter(|field| match node_field_value(node, field.name()) {
                Some(current) => !deep_eq(Some(&current), Some(field)),
                None => true,
            })
            .cloned()
            .collect(),
    )
}

fn bound_field_id(node: &scene_graph::types::SceneNode, field: &str) -> Option<Text> {
    let Field::Value(bounds) = &node.bound_variables else {
        return None;
    };
    bounds
        .0
        .iter()
        .find(|(key, _)| key.0.iter().copied().eq(field.encode_utf16()))
        .map(|(_, id)| id.0.clone())
}

fn style_alias_id(alias: &AliasTarget, created: &[Vec<JsString>]) -> Option<JsString> {
    match alias {
        AliasTarget::Variable(id) => Some(JsString(id.clone())),
        AliasTarget::Planned {
            collection,
            variable,
        } => created
            .get(*collection)
            .and_then(|ids| ids.get(*variable))
            .cloned(),
    }
}

fn style_ref_field(node: &scene_graph::types::SceneNode, key: &str) -> Option<JsString> {
    match node_field_value(node, key) {
        Some(NodeField::Textstyleid(Slot::Value(value)))
        | Some(NodeField::Effectstyleid(Slot::Value(value))) => value,
        _ => None,
    }
}

fn style_consumers(g: &Graph, style: &scene_graph::types::SceneNode, kind: &str) -> Vec<JsString> {
    let key = if kind == "TEXT" {
        "textStyleId"
    } else {
        "effectStyleId"
    };
    let Some(source) = style.source.value().and_then(|source| source.id.clone()) else {
        return Vec::new();
    };
    let style_id = style.id.value().cloned();
    g.nodes()
        .filter_map(|node| {
            let id = node.id.value()?;
            if Some(id) == style_id.as_ref() {
                return None;
            }
            if style_ref_field(node, key).as_ref() != Some(&source) {
                return None;
            }
            if g.find_instance_ancestor(id).is_some() {
                return None;
            }
            Some(id.clone())
        })
        .collect()
}

fn consumer_patch(style: &scene_graph::types::SceneNode, kind: &str) -> NodePatch {
    let source_id = style.source.value().and_then(|source| source.id.clone());
    if kind == "EFFECT" {
        let effects = style.effects.value().cloned().unwrap_or_default();
        NodePatch(vec![
            NodeField::Effects(Slot::Value(effects)),
            NodeField::Effectstyleid(Slot::Value(source_id)),
        ])
    } else {
        let mut fields = vec![NodeField::Textstyleid(Slot::Value(source_id))];
        for name in TEXT_STYLE_FIELDS {
            if let Some(field) = node_field_value(style, name) {
                fields.push(field);
            }
        }
        NodePatch(fields)
    }
}

/// What an import writes styles through (`TokenImportTarget`): the graph alone, or the editor's
/// undoable actions.
trait StyleTarget {
    fn graph(&self) -> &Graph;
    fn add_style(&mut self, kind: SharedStyleType, fields: NodePatch) -> R<JsString>;
    fn update_node(&mut self, id: &JsString, changes: NodePatch) -> R<()>;
    fn bind_variable(&mut self, id: &JsString, field: &str, variable: &JsString) -> R<()>;
}

impl StyleTarget for &mut Graph {
    fn graph(&self) -> &Graph {
        self
    }

    fn add_style(&mut self, kind: SharedStyleType, mut fields: NodePatch) -> R<JsString> {
        let node_type = if kind == SharedStyleType::Text {
            "TEXT"
        } else {
            "RECTANGLE"
        };
        fields.put(NodeField::Sharedstyletype(Slot::Value(Some(kind))));
        fields.put(NodeField::Internalonly(Slot::Value(true)));
        let page = self
            .get_pages(false)
            .into_iter()
            .next()
            .unwrap_or_else(|| self.root_id().clone());
        let id = self.create_node(node_type, &page, &fields)?;
        let source_id = JsString::from(format!("style:{}", random_style_hex()).as_str());
        if let Some(node) = self.node_mut(&id)
            && let Field::Value(source) = &mut node.source
        {
            source.id = Some(source_id);
        }
        Ok(id)
    }

    fn update_node(&mut self, id: &JsString, changes: NodePatch) -> R<()> {
        Graph::update_node(self, id, changes)
    }

    fn bind_variable(&mut self, id: &JsString, field: &str, variable: &JsString) -> R<()> {
        Graph::bind_variable(self, id, field, variable)
    }
}

/// `createDesignTokenActions`' target (`editor/design-tokens.ts`): each change can be undone.
struct EditorStyles<'a> {
    editor: &'a mut Editor,
    graph: &'a mut Graph,
}

impl StyleTarget for EditorStyles<'_> {
    fn graph(&self) -> &Graph {
        self.graph
    }

    fn add_style(&mut self, kind: SharedStyleType, fields: NodePatch) -> R<JsString> {
        self.editor.create_style_node(self.graph, kind, &fields)
    }

    fn update_node(&mut self, id: &JsString, changes: NodePatch) -> R<()> {
        let label = JsString::from("Update style");
        self.editor
            .update_node_with_undo(self.graph, id, &changes, label)
    }

    fn bind_variable(&mut self, id: &JsString, field: &str, variable: &JsString) -> R<()> {
        self.editor.bind_variable(self.graph, id, field, variable)
    }
}

/// `applyStyles` through the editor's actions; `created` holds the variables the same import made,
/// by collection.
pub fn apply_styles_with_undo(
    editor: &mut Editor,
    graph: &mut Graph,
    plan: &Plan,
    created: &[Vec<JsString>],
) -> R<Vec<JsString>> {
    apply_styles(&mut EditorStyles { editor, graph }, plan, created)
}

fn apply_styles(
    target: &mut impl StyleTarget,
    plan: &Plan,
    created: &[Vec<JsString>],
) -> R<Vec<JsString>> {
    let missing = || "Error: style node missing".to_owned();
    let mut style_ids = Vec::new();
    for style in &plan.styles {
        let existing = (style.existing_node_id.clone().map(JsString))
            .and_then(|id| target.graph().node(&id).cloned().map(|node| (id, node)));
        let mut fields =
            scene_graph::types::decode_node_patch(&js_value::to_marker_json(&style.fields))?;
        let (node_id, own) = match existing {
            Some((id, node)) => {
                let changed = changed_fields_patch(&node, &fields);
                let own = !changed.0.is_empty();
                if own {
                    target.update_node(&id, changed)?;
                }
                (id, own)
            }
            None => {
                fields.put(NodeField::Name(Slot::Value(JsString(style.name.clone()))));
                let kind = if style.kind == "TEXT" {
                    SharedStyleType::Text
                } else {
                    SharedStyleType::Effect
                };
                (target.add_style(kind, fields)?, false)
            }
        };
        let node = target.graph().node(&node_id).cloned().ok_or_else(missing)?;
        for (field, alias) in &style.bindings {
            if let Some(variable_id) = style_alias_id(alias, created)
                && bound_field_id(&node, field).as_deref() != Some(variable_id.0.as_slice())
            {
                target.bind_variable(&node_id, field, &variable_id)?;
            }
        }
        if own {
            let style_node = target.graph().node(&node_id).cloned().unwrap_or(node);
            if style_node
                .source
                .value()
                .and_then(|source| source.id.as_ref())
                .is_some()
            {
                let patch = consumer_patch(&style_node, style.kind);
                let ref_key = if style.kind == "TEXT" {
                    "textStyleId"
                } else {
                    "effectStyleId"
                };
                for consumer_id in style_consumers(target.graph(), &style_node, style.kind) {
                    let Some(consumer) = target.graph().node(&consumer_id).cloned() else {
                        continue;
                    };
                    let changes = changed_fields_patch(&consumer, &patch);
                    if changes.0.is_empty() {
                        continue;
                    }
                    let mut applied = changes;
                    if !applied.0.iter().any(|field| field.name() == ref_key)
                        && let Some(reference) =
                            patch.0.iter().find(|field| field.name() == ref_key)
                    {
                        applied.0.push(reference.clone());
                    }
                    target.update_node(&consumer_id, applied)?;
                }
            }
        }
        style_ids.push(node_id);
    }
    Ok(style_ids)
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
    let style_ids = apply_styles(&mut &mut *g, plan, &created)?;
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
            (
                "styleNodeIds",
                JsValue::Array(
                    style_ids
                        .iter()
                        .map(|id| JsValue::String(id.0.clone()))
                        .collect(),
                ),
            ),
        ]),
        changed,
    ))
}
