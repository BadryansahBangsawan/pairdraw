//! `variables/graph.ts`: the readers that find a graph's variables, collections and modes from the
//! handles `designVar()` and `designMode()` make.
//!
//! A handle is the tagged object `{"$var": name, "collection"?}` or `{"$mode": name,
//! "collection"}`, where `collection` is a name or an object with a `name`, as the parity driver
//! `rust/parity/design-jsx/graph.ts` writes them.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::model::{Collection, Variable};
use scene_graph::types::JsString;

use crate::values::get;

/// The collection a handle names: by its name or id, or by the definition that holds it.
#[derive(Clone)]
pub enum CollectionRef {
    Name(JsString),
    Definition(JsString),
}

impl CollectionRef {
    /// `typeof collection === 'string' ? collection : collection.name`.
    fn name(&self) -> &JsString {
        match self {
            Self::Name(name) | Self::Definition(name) => name,
        }
    }
}

/// A `DesignVariable`.
pub struct VariableHandle {
    pub name: JsString,
    pub collection: Option<CollectionRef>,
}

fn text_of(value: &JsValue) -> Option<JsString> {
    match value {
        JsValue::String(units) => Some(JsString(units.clone())),
        _ => None,
    }
}

/// Reads `collection` of a handle: a string, or an object with a string `name`.
///
/// # Errors
/// A read of the handle fails.
pub fn collection_ref(handle: &JsValue) -> Result<Option<CollectionRef>, String> {
    match get(handle, "collection")? {
        JsValue::Undefined => Ok(None),
        JsValue::String(units) => Ok(Some(CollectionRef::Name(JsString(units)))),
        other @ JsValue::Object(_) => {
            Ok(text_of(&get(&other, "name")?).map(CollectionRef::Definition))
        }
        _ => Ok(None),
    }
}

/// `isVariable(value)`, with the handle it reads.
///
/// # Errors
/// A read of the handle fails.
pub fn variable_handle(value: &JsValue) -> Result<Option<VariableHandle>, String> {
    let JsValue::Object(object) = value else {
        return Ok(None);
    };
    let Some(name) = object.get("$var").and_then(text_of) else {
        return Ok(None);
    };
    Ok(Some(VariableHandle {
        name,
        collection: collection_ref(value)?,
    }))
}

/// `collectionNamed(graph, name)`: the one collection with this name; a name several collections
/// share is an error.
///
/// # Errors
/// The error `collectionNamed` throws.
pub fn collection_named<'g>(
    graph: &'g Graph,
    name: &JsString,
) -> Result<Option<&'g Collection>, String> {
    let mut matches = graph
        .vars()
        .collections()
        .values()
        .filter(|item| item.name == *name);
    let first = matches.next();
    if matches.next().is_some() {
        return Err(format!(
            "Error: More than one variable collection is named {}; rename one to use it",
            String::from_utf16_lossy(&name.0)
        ));
    }
    Ok(first)
}

fn variable_named<'g>(
    graph: &'g Graph,
    collection: &Collection,
    name: &JsString,
) -> Option<&'g Variable> {
    collection
        .variable_ids
        .iter()
        .filter_map(|id| graph.vars().variables().get(id))
        .find(|variable| variable.name == *name)
}

/// `resolveVariableId(graph, variable)`.
///
/// # Errors
/// The error it throws for a name in several collections, or a collection several share.
pub fn resolve_variable_id(
    graph: &Graph,
    variable: &VariableHandle,
) -> Result<Option<JsString>, String> {
    if let Some(collection) = variable
        .collection
        .as_ref()
        .filter(|c| !c.name().0.is_empty() || matches!(c, CollectionRef::Definition(_)))
    {
        let found = collection_named(graph, collection.name())?;
        return Ok(found
            .and_then(|found| variable_named(graph, found, &variable.name))
            .map(|found| found.id.clone()));
    }
    if graph.vars().variables().contains_key(&variable.name) {
        return Ok(Some(variable.name.clone()));
    }
    let live = graph.live_variables();
    let matches: Vec<&Variable> = live
        .iter()
        .filter_map(|id| graph.vars().variables().get(id))
        .filter(|item| item.name == variable.name)
        .collect();
    if matches.len() > 1 {
        let collection = graph
            .vars()
            .collections()
            .get(&matches[0].collection_id)
            .map(|found| found.name.clone())
            .unwrap_or_default();
        return Err(format!(
            "Error: Variable name {} is in more than one collection; name one, as in designVar('{}', '{}')",
            String::from_utf16_lossy(&variable.name.0),
            String::from_utf16_lossy(&collection.0),
            String::from_utf16_lossy(&variable.name.0)
        ));
    }
    Ok(matches.first().map(|found| found.id.clone()))
}

/// `requireVariableId(graph, variable)`.
///
/// # Errors
/// An error `resolveVariableId` throws, or the one for a variable that is not there.
pub fn require_variable_id(graph: &Graph, variable: &VariableHandle) -> Result<JsString, String> {
    if let Some(id) = resolve_variable_id(graph, variable)?.filter(|id| !id.0.is_empty()) {
        return Ok(id);
    }
    let name = String::from_utf16_lossy(&variable.name.0);
    let collection = variable
        .collection
        .as_ref()
        .map(|c| String::from_utf16_lossy(&c.name().0))
        .filter(|c| !c.is_empty());
    Err(match collection {
        Some(collection) => format!("Error: Unknown variable {name} in {collection}"),
        None => format!("Error: Unknown variable: {name}"),
    })
}

/// `variableModes(graph, value)`: the collection and mode ids a `mode` prop pins, by name.
///
/// # Errors
/// The errors `variableModes` throws.
pub fn variable_modes(graph: &Graph, value: &JsValue) -> Result<Option<JsValue>, String> {
    if matches!(value, JsValue::Undefined) {
        return Ok(None);
    }
    let modes: Vec<JsValue> = match value {
        JsValue::Array(items) => items.clone(),
        other => vec![other.clone()],
    };
    let mut result = JsObject::new();
    for mode in &modes {
        let name = match mode {
            JsValue::Object(object) => object.get("$mode").and_then(text_of),
            _ => None,
        };
        let Some(mode_name) = name else {
            return Err("Error: mode takes defineMode() or designMode() modes".to_owned());
        };
        let Some(collection) = collection_ref(mode)? else {
            return Err("Error: mode takes defineMode() or designMode() modes".to_owned());
        };
        let collection_name = collection.name().clone();
        let by_id = match &collection {
            CollectionRef::Name(name) => graph.vars().collections().get(name),
            CollectionRef::Definition(_) => None,
        };
        let found = match by_id {
            Some(found) => Some(found),
            None => collection_named(graph, &collection_name)?,
        };
        let Some(found) = found else {
            return Err(format!(
                "Error: Unknown variable collection: {}. A defineVars() collection is added once a layer binds one of its variables",
                String::from_utf16_lossy(&collection_name.0)
            ));
        };
        let Some(mode_id) = found.modes.iter().find(|item| item.name.0 == mode_name.0) else {
            return Err(format!(
                "Error: Collection {} has no mode named {}",
                String::from_utf16_lossy(&collection_name.0),
                String::from_utf16_lossy(&mode_name.0)
            ));
        };
        result.insert(
            &String::from_utf16_lossy(&found.id.0),
            JsValue::String(mode_id.mode_id.0.clone()),
        );
    }
    Ok(Some(JsValue::Object(result)))
}
