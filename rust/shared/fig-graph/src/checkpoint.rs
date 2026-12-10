//! Port of `checkpointComponent` and `restoreComponentCheckpoint` of
//! `document/component/checkpoint.ts`.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use crate::occurrence::{ComponentOccurrence, Occurrence};

#[derive(Clone, Debug, PartialEq)]
pub struct CheckpointNode {
    pub path: Vec<JsString>,
    pub node_id: JsString,
    /// `None` is a checkpoint that does not have the field, which no occurrence equals.
    pub main_component_id: Option<Option<JsString>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComponentCheckpoint {
    pub root_id: JsString,
    pub nodes: Vec<CheckpointNode>,
}

/// `checkpointComponent(component)`: paths use source identities at every level.
pub fn checkpoint_component(
    component: &ComponentOccurrence,
) -> Result<ComponentCheckpoint, String> {
    let mut nodes = Vec::new();
    visit_checkpoint(
        component,
        &component.occurrence,
        &mut Vec::new(),
        &mut nodes,
    )?;
    let root_id = component.root_id.clone().ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'id')".to_owned()
    })?;
    Ok(ComponentCheckpoint { root_id, nodes })
}

fn visit_checkpoint(
    component: &ComponentOccurrence,
    occurrence: &Occurrence,
    path: &mut Vec<JsString>,
    nodes: &mut Vec<CheckpointNode>,
) -> Result<(), String> {
    let Some(node) = component.nodes.get(&occurrence.index) else {
        // A layer deleted before a resumed checkpoint is left out, as the restore leaves it out.
        if !path.is_empty() {
            return Ok(());
        }
        return Err("Error: Missing checkpoint occurrence".to_owned());
    };
    nodes.push(CheckpointNode {
        path: path.clone(),
        node_id: node.clone(),
        main_component_id: Some(occurrence.main_component_id.clone()),
    });
    let mut ids: HashSet<&JsString> = HashSet::new();
    for child in &occurrence.children {
        if !ids.insert(&child.source_id) {
            return Err(format!(
                "Error: Ambiguous checkpoint child {}",
                child.source_id.spelled()
            ));
        }
        path.push(child.source_id.clone());
        visit_checkpoint(component, child, path, nodes)?;
        path.pop();
    }
    Ok(())
}

/// What `restoreComponentCheckpoint` returns of `materialized`: the root layer and the layer of
/// each occurrence that has one, in the order they were matched.
#[derive(Debug)]
pub struct RestoredComponent {
    pub root_id: JsString,
    pub nodes: IndexMap<usize, JsString>,
}

/// A checkpoint as a caller hands it over: any value can stand where the type puts a string or a
/// list, and the restore fails or goes on the way JavaScript does with it.
pub struct RawCheckpoint {
    pub root_id: JsValue,
    pub nodes: JsValue,
}

fn text_of(value: &JsValue) -> String {
    match ops::to_js_string(value) {
        Ok(text) => JsString(text).spelled(),
        Err(message) => message,
    }
}

/// `[...value]` for the values a `for ... of` takes here: an array, or a string by its characters.
fn iterate(value: &JsValue, what: &str) -> Result<Vec<JsValue>, String> {
    match value {
        JsValue::Array(items) => Ok(items.clone()),
        JsValue::String(units) => {
            let mut out = Vec::new();
            let mut at = 0;
            while at < units.len() {
                let pair = (0xD800..0xDC00).contains(&units[at])
                    && units
                        .get(at + 1)
                        .is_some_and(|next| (0xDC00..0xE000).contains(next));
                let end = at + if pair { 2 } else { 1 };
                out.push(JsValue::String(units[at..end].to_vec()));
                at = end;
            }
            Ok(out)
        }
        _ => Err(format!("TypeError: {what} is not iterable")),
    }
}

fn path_key(path: &[JsValue]) -> Vec<u16> {
    let mut key = Vec::new();
    for (i, part) in path.iter().enumerate() {
        if i > 0 {
            key.push(u16::from(b'/'));
        }
        if !matches!(part, JsValue::Null | JsValue::Undefined)
            && let Ok(text) = ops::to_js_string(part)
        {
            key.extend_from_slice(&text);
        }
    }
    key
}

fn visit_current(
    graph: &Graph,
    id: &JsString,
    path: &mut Vec<JsValue>,
    out: &mut HashMap<Vec<u16>, JsString>,
) {
    out.insert(path_key(path), id.clone());
    for child in graph.get_children(id) {
        let source = graph
            .node(&child)
            .and_then(|node| node.source.value())
            .and_then(|source| source.id.as_ref())
            .filter(|source| !source.0.is_empty());
        if let Some(source) = source {
            path.push(JsValue::String(source.0.clone()));
            visit_current(graph, &child, path, out);
            path.pop();
        }
    }
}

/// `restoreComponentCheckpoint(graph, occurrence, checkpoint)`.
pub fn restore_component_checkpoint(
    graph: &Graph,
    occurrence: &Occurrence,
    checkpoint: &RawCheckpoint,
) -> Result<RestoredComponent, String> {
    let root_id = match &checkpoint.root_id {
        JsValue::String(units) if graph.node(&JsString(units.clone())).is_some() => {
            JsString(units.clone())
        }
        other => {
            return Err(format!(
                "Error: Missing resumed component {}",
                text_of(other)
            ));
        }
    };
    let mut currently: HashMap<Vec<u16>, JsString> = HashMap::new();
    visit_current(graph, &root_id, &mut Vec::new(), &mut currently);
    let mut nodes: IndexMap<usize, JsString> = IndexMap::new();
    for entry in iterate(&checkpoint.nodes, "checkpoint.nodes")? {
        let JsValue::Object(fields) = &entry else {
            return Err(match entry {
                JsValue::Null => {
                    "TypeError: Cannot read properties of null (reading 'path')".to_owned()
                }
                JsValue::Undefined => {
                    "TypeError: Cannot read properties of undefined (reading 'path')".to_owned()
                }
                _ => "TypeError: entry.path is not iterable".to_owned(),
            });
        };
        let field = |name: &str| fields.get(name).unwrap_or(&JsValue::Undefined);
        let path = iterate(field("path"), "entry.path")?;
        let mut target = occurrence;
        for id in &path {
            let mut matches = target
                .children
                .iter()
                .filter(|child| matches!(id, JsValue::String(s) if s[..] == child.source_id.0[..]));
            let (Some(only), None) = (matches.next(), matches.next()) else {
                return Err(format!(
                    "Error: Invalid checkpoint source path {}",
                    text_of(id)
                ));
            };
            target = only;
        }
        let node = match field("nodeId") {
            JsValue::String(units) if graph.node(&JsString(units.clone())).is_some() => {
                Some(JsString(units.clone()))
            }
            _ => currently.get(&path_key(&path)).cloned(),
        };
        let Some(node) = node else {
            continue;
        };
        let same_main = match (field("mainComponentId"), &target.main_component_id) {
            (JsValue::Null, None) => true,
            (JsValue::String(a), Some(b)) => a[..] == b.0[..],
            _ => false,
        };
        if nodes.contains_key(&target.index) || !same_main {
            return Err(format!(
                "Error: Invalid checkpoint occurrence {}",
                text_of(field("nodeId"))
            ));
        }
        nodes.insert(target.index, node);
    }
    if nodes.get(&occurrence.index) != Some(&root_id) {
        return Err("Error: Invalid checkpoint root".to_owned());
    }
    Ok(RestoredComponent { root_id, nodes })
}
