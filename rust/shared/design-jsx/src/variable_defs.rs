//! `applyVariableDefinitions` from `packages/design-jsx/src/variables/graph.ts`: the collections a
//! tree declares through `defineVars()`/`defineMode()` handles, created or updated by name, with
//! each variable's value in each mode.
//!
//! A handle is the JSON the sandbox keeps for a frozen variable handle: `{"$var": name,
//! "collection": {"name", "modes": [{"name", "values"}]}}`. Definitions are collected from the
//! whole tree first, in JS `Map` order: a collection comes after the ones it aliases.

#![forbid(unsafe_code)]

use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{VarType, VarValue};
use scene_graph::types::{Color, JsString};

use crate::design_vars::{collection_named, require_variable_id, variable_handle};
use crate::renderer::TreeNode;

/// One mode a collection declares: its name and the variables' values in it.
#[derive(Clone)]
pub struct ModeDef {
    pub name: String,
    pub values: Vec<(String, JsValue)>,
    /// The mode's `values` when it was not an object. The original reads it with `Object.keys`
    /// and property access, which still work on a string or an array, so it is kept as it is.
    pub raw_values: Option<JsValue>,
}

/// A collection definition a handle carries.
#[derive(Clone)]
pub struct Definition {
    pub name: String,
    pub modes: Vec<ModeDef>,
}

fn text_of(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(units) => String::from_utf16(units).ok(),
        _ => None,
    }
}

fn object_of(value: &JsValue) -> Option<&JsObject> {
    match value {
        JsValue::Object(object) => Some(object),
        _ => None,
    }
}

/// The definition a `$var`/`$mode` handle's `collection` carries, if it carries one.
fn definition_of(value: &JsValue) -> Option<Definition> {
    let object = object_of(value)?;
    if object.get("$var").is_none() && object.get("$mode").is_none() {
        return None;
    }
    let collection = object_of(object.get("collection")?)?;
    let name = text_of(collection.get("name")?)?;
    let JsValue::Array(modes) = collection.get("modes")? else {
        return None;
    };
    let mut mode_defs = Vec::with_capacity(modes.len());
    for mode in modes {
        let mode = object_of(mode)?;
        let mode_name = text_of(mode.get("name")?)?;
        let raw = mode.get("values").cloned().unwrap_or(JsValue::Undefined);
        let (values, raw_values) = match raw {
            JsValue::Object(object) => (
                object
                    .iter()
                    .map(|(key, value)| (String::from_utf16_lossy(key), value.clone()))
                    .collect(),
                None,
            ),
            other => (Vec::new(), Some(other)),
        };
        mode_defs.push(ModeDef {
            name: mode_name,
            values,
            raw_values,
        });
    }
    Some(Definition {
        name,
        modes: mode_defs,
    })
}

fn fingerprint(definition: &Definition) -> String {
    let json = definition_json(definition);
    String::from_utf16_lossy(&js_json::stringify(&json))
}

fn definition_json(definition: &Definition) -> Json {
    let modes = definition
        .modes
        .iter()
        .map(|mode| {
            Json::Obj(vec![
                (units("name"), text_json(&mode.name)),
                (
                    units("values"),
                    match &mode.raw_values {
                        Some(raw) => js_json_value(&js_value::to_json(raw)),
                        None => Json::Obj(
                            mode.values
                                .iter()
                                .map(|(name, value)| {
                                    (units(name), js_json_value(&js_value::to_json(value)))
                                })
                                .collect(),
                        ),
                    },
                ),
            ])
        })
        .collect();
    Json::Obj(vec![
        (units("name"), text_json(&definition.name)),
        (units("modes"), Json::Arr(modes)),
    ])
}

fn js_json_value(value: &Json) -> Json {
    value.clone()
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn text_json(text: &str) -> Json {
    Json::Str(units(text))
}

/// Every collection the tree declares, in `Map` order; the same definition twice counts once.
///
/// # Errors
/// The error for one name defined with different variables.
pub fn collect_definitions(tree: &TreeNode) -> Result<Vec<Definition>, String> {
    let mut found: Vec<Definition> = Vec::new();
    let mut fingerprints: Vec<String> = Vec::new();
    let mut visiting: Vec<String> = Vec::new();
    collect_value(&tree.props, &mut found, &mut fingerprints, &mut visiting)?;
    for child in &tree.children {
        if let crate::renderer::TreeChild::Node(child) = child {
            for definition in collect_definitions(child)? {
                push_definition(definition, &mut found, &mut fingerprints)?;
            }
        }
    }
    Ok(found)
}

fn push_definition(
    definition: Definition,
    found: &mut Vec<Definition>,
    fingerprints: &mut Vec<String>,
) -> Result<(), String> {
    let fp = fingerprint(&definition);
    if let Some(index) = found.iter().position(|item| item.name == definition.name) {
        if fingerprint(&found[index]) != fp {
            return Err(format!(
                "Collection {} is defined twice with different variables",
                definition.name
            ));
        }
        return Ok(());
    }
    found.push(definition);
    if !fingerprints.contains(&fp) {
        fingerprints.push(fp);
    }
    Ok(())
}

fn collect_value(
    value: &JsValue,
    found: &mut Vec<Definition>,
    fingerprints: &mut Vec<String>,
    visiting: &mut Vec<String>,
) -> Result<(), String> {
    if let Some(definition) = definition_of(value) {
        let fp = fingerprint(&definition);
        if let Some(index) = found.iter().position(|item| item.name == definition.name) {
            if fingerprint(&found[index]) != fp {
                return Err(format!(
                    "Collection {} is defined twice with different variables",
                    definition.name
                ));
            }
            return Ok(());
        }
        if visiting.contains(&fp) {
            return Ok(());
        }
        visiting.push(fp.clone());
        for mode in &definition.modes {
            match &mode.raw_values {
                Some(raw) => collect_value(raw, found, fingerprints, visiting)?,
                None => {
                    for (_, item) in &mode.values {
                        collect_value(item, found, fingerprints, visiting)?;
                    }
                }
            }
        }
        visiting.pop();
        found.push(definition);
        fingerprints.push(fp);
        return Ok(());
    }
    match value {
        JsValue::Array(items) => {
            for item in items {
                collect_value(item, found, fingerprints, visiting)?;
            }
        }
        JsValue::Object(object) => {
            for (_, item) in object.iter() {
                collect_value(item, found, fingerprints, visiting)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn literal_type(value: &JsValue) -> Option<VarType> {
    match value {
        JsValue::Number(_) => Some(VarType::Float),
        JsValue::Bool(_) => Some(VarType::Boolean),
        JsValue::String(_) => Some(VarType::Color),
        _ => None,
    }
}

fn type_name(type_: VarType) -> &'static str {
    type_.as_str()
}

/// The type a defined variable holds: its first value's, or for an alias, its target's.
fn defined_type(
    graph: &Graph,
    definition: &Definition,
    name: &str,
    visiting: &mut Vec<String>,
) -> Result<VarType, String> {
    let key = format!("{}\u{0}{name}", definition.name);
    if visiting.contains(&key) {
        return Err(format!("Variable {name} aliases itself"));
    }
    visiting.push(key);
    let value = mode_value(&definition.modes[0], name)?
        .ok_or_else(|| format!("Variable {name} has no value in {}", definition.name))?;
    let value = &value;
    let result = if let Some(handle) = variable_handle(value)? {
        match &handle.collection {
            Some(crate::design_vars::CollectionRef::Definition(_)) => {
                // An alias to a variable of a collection defined in the tree: follow the
                // definition when the value carries one, else the graph's variable.
                match definition_of(value) {
                    Some(nested) if nested.name == handle_name(&handle) => {
                        defined_type(graph, &nested, name, visiting)?
                    }
                    _ => graph
                        .vars()
                        .variables()
                        .get(&require_variable_id(graph, &handle)?)
                        .map_or_else(
                            || Err(format!("Unknown variable: {name}")),
                            |variable| Ok(variable.type_),
                        )?,
                }
            }
            _ => graph
                .vars()
                .variables()
                .get(&require_variable_id(graph, &handle)?)
                .map_or_else(
                    || Err(format!("Unknown variable: {name}")),
                    |variable| Ok(variable.type_),
                )?,
        }
    } else {
        literal_type(value).ok_or_else(|| format!("Variable {name} has no plain value"))?
    };
    visiting.pop();
    Ok(result)
}

fn handle_name(handle: &crate::design_vars::VariableHandle) -> String {
    String::from_utf16_lossy(&handle.name.0)
}

fn stored_value(
    graph: &Graph,
    type_: VarType,
    name: &str,
    value: &JsValue,
) -> Result<VarValue, String> {
    if let Some(handle) = variable_handle(value)? {
        return Ok(VarValue::Alias(require_variable_id(graph, &handle)?));
    }
    let literal =
        literal_type(value).ok_or_else(|| format!("Variable {name} has no plain value"))?;
    if literal != type_ {
        return Err(format!(
            "Variable {name} mixes {} with {} values",
            type_name(type_),
            type_name(literal)
        ));
    }
    match value {
        JsValue::Number(number) => Ok(VarValue::Num(*number)),
        JsValue::Bool(flag) => Ok(VarValue::Bool(*flag)),
        JsValue::String(units) => {
            let text = String::from_utf16_lossy(units);
            let parsed = sg_color::try_parse_color(text.clone(), None)?;
            let Some(color) = parsed else {
                return Err(format!(
                    "Variable {name} has \"{text}\", which is not a color"
                ));
            };
            Ok(VarValue::Color(Color {
                r: color["r"].as_f64().unwrap_or(0.0),
                g: color["g"].as_f64().unwrap_or(0.0),
                b: color["b"].as_f64().unwrap_or(0.0),
                a: color["a"].as_f64().unwrap_or(1.0),
            }))
        }
        _ => Err(format!("Variable {name} has no plain value")),
    }
}

fn variable_named<'g>(
    graph: &'g Graph,
    collection: &scene_graph::scene::variables::Collection,
    name: &str,
) -> Option<&'g scene_graph::scene::variables::Variable> {
    collection
        .variable_ids
        .iter()
        .filter_map(|id| graph.vars().variables().get(id))
        .find(|variable| variable.name.to_rust().as_deref() == Some(name))
}

fn ensure_collection(graph: &mut Graph, definition: &Definition) -> Result<JsString, String> {
    let name = JsString::from(definition.name.as_str());
    let existing = collection_named(graph, &name)?.map(|collection| collection.id.clone());
    let id = match existing {
        Some(id) => id,
        None => {
            let id = graph.create_collection(name)?;
            let default = graph
                .vars()
                .collections()
                .get(&id)
                .map(|collection| collection.default_mode_id.clone());
            if let (Some(default), Some(first)) = (default, definition.modes.first()) {
                graph.rename_mode(&id, &default, JsString::from(first.name.as_str()))?;
            }
            id
        }
    };
    let missing: Vec<String> = {
        let collection = graph
            .vars()
            .collections()
            .get(&id)
            .ok_or_else(|| format!("Collection {} was not created", definition.name))?;
        definition
            .modes
            .iter()
            .filter(|mode| {
                !collection
                    .modes
                    .iter()
                    .any(|known| known.name.to_rust().as_deref() == Some(mode.name.as_str()))
            })
            .map(|mode| mode.name.clone())
            .collect()
    };
    for name in missing {
        graph.create_mode(&id, JsString::from(name.as_str()), None)?;
    }
    let collection = graph
        .vars()
        .collections()
        .get(&id)
        .ok_or_else(|| format!("Collection {} was not created", definition.name))?;
    let first = definition.modes.first().map(|mode| mode.name.as_str());
    if let Some(first) = first
        && let Some(mode) = collection
            .modes
            .iter()
            .find(|known| known.name.to_rust().as_deref() == Some(first))
        && collection.default_mode_id != mode.mode_id
    {
        let mode_id = mode.mode_id.clone();
        graph.set_default_mode(&id, &mode_id)?;
    }
    Ok(id)
}

/// The keys `Object.keys` lists for a mode's `values`, or its error for `null`/`undefined`.
fn mode_keys(mode: &ModeDef) -> Result<Vec<(String, JsValue)>, String> {
    match &mode.raw_values {
        None => Ok(mode.values.clone()),
        Some(raw) => match raw {
            JsValue::Null | JsValue::Undefined => {
                Err("Cannot convert undefined or null to object".to_owned())
            }
            JsValue::String(units) => Ok(units
                .iter()
                .enumerate()
                .map(|(index, unit)| (index.to_string(), JsValue::String(vec![*unit])))
                .collect()),
            JsValue::Array(items) => Ok(items
                .iter()
                .enumerate()
                .map(|(index, item)| (index.to_string(), item.clone()))
                .collect()),
            _ => Ok(Vec::new()),
        },
    }
}

/// `mode.values[name]`: an index or `length` for a string or array, else nothing.
fn mode_value(mode: &ModeDef, name: &str) -> Result<Option<JsValue>, String> {
    match &mode.raw_values {
        None => Ok(mode
            .values
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.clone())),
        Some(raw) => match raw {
            JsValue::Null => Err(format!("Cannot read properties of null (reading '{name}')")),
            JsValue::Undefined => Err(format!(
                "Cannot read properties of undefined (reading '{name}')"
            )),
            JsValue::String(units) => {
                if name == "length" {
                    return Ok(Some(JsValue::Number(units.len() as f64)));
                }
                Ok(index_of(name)
                    .and_then(|index| units.get(index))
                    .map(|unit| JsValue::String(vec![*unit])))
            }
            JsValue::Array(items) => {
                if name == "length" {
                    return Ok(Some(JsValue::Number(items.len() as f64)));
                }
                Ok(index_of(name).and_then(|index| items.get(index)).cloned())
            }
            _ => Ok(None),
        },
    }
}

/// A canonical array index, as `Object.keys` writes one.
fn index_of(name: &str) -> Option<usize> {
    let index = name.parse::<usize>().ok()?;
    (index.to_string() == name).then_some(index)
}

/// The variables a collection created, with the first mode's entries.
type CreatedCollection = (Vec<JsString>, Vec<(String, JsValue)>);

/// `applyVariableDefinitions(graph, tree)`.
///
/// # Errors
/// The errors `applyVariableDefinitions` throws: a collection defined twice with different
/// variables, a variable whose values mix types, a colour that cannot be read, an unknown alias.
pub fn apply_variable_definitions(graph: &mut Graph, tree: &TreeNode) -> Result<(), String> {
    let definitions = collect_definitions(tree)?;
    let mut collections = Vec::with_capacity(definitions.len());
    for definition in &definitions {
        collections.push(ensure_collection(graph, definition)?);
    }
    let mut created: Vec<CreatedCollection> = Vec::with_capacity(definitions.len());
    for (index, definition) in definitions.iter().enumerate() {
        let collection = &collections[index];
        let entries = mode_keys(&definition.modes[0])?;
        let mut variables = Vec::new();
        for (name, _) in &entries {
            let type_ = defined_type(graph, definition, name, &mut Vec::new())?;
            let existing = graph
                .vars()
                .collections()
                .get(collection)
                .and_then(|collection| variable_named(graph, collection, name));
            let id = match existing {
                Some(variable) => {
                    if variable.type_ != type_ {
                        return Err(format!(
                            "Variable {name} in {} is {}, not {}",
                            definition.name,
                            type_name(variable.type_),
                            type_name(type_)
                        ));
                    }
                    variable.id.clone()
                }
                None => graph.create_variable(
                    JsString::from(name.as_str()),
                    type_,
                    collection.clone(),
                    None,
                )?,
            };
            variables.push(id);
        }
        created.push((variables, entries));
    }
    for (index, definition) in definitions.iter().enumerate() {
        let collection = &collections[index];
        let (ids, first_values) = &created[index];
        for (variable_index, id) in ids.iter().enumerate() {
            let name = &first_values[variable_index].0;
            let type_ = graph
                .vars()
                .variables()
                .get(id)
                .map(|variable| variable.type_)
                .ok_or_else(|| format!("Unknown variable: {name}"))?;
            for mode in &definition.modes {
                let mode_id = graph
                    .vars()
                    .collections()
                    .get(collection)
                    .and_then(|collection| {
                        collection.modes.iter().find(|known| {
                            known.name.to_rust().as_deref() == Some(mode.name.as_str())
                        })
                    })
                    .map(|known| known.mode_id.clone());
                let Some(mode_id) = mode_id else {
                    continue;
                };
                let value = mode_value(mode, name)?.or_else(|| {
                    first_values
                        .iter()
                        .find(|(known, _)| known == name)
                        .map(|(_, value)| value.clone())
                });
                let Some(value) = value else {
                    continue;
                };
                let stored = stored_value(graph, type_, name, &value)?;
                graph.update_variable(id, move |variable| {
                    variable.values_by_mode.insert(mode_id, stored);
                    Ok(())
                })?;
            }
        }
    }
    Ok(())
}
