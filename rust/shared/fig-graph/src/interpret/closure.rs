//! Port of `materializeComponentClosure` of `instance-overrides/component-closure.ts`, with
//! `componentDependencies` (`document/component/dependencies.ts`) and `createResourceResolver`
//! (`document/resource-reference.ts`).

use std::collections::{HashMap, HashSet};

use fig_import::blobs::Blobs;
use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::Value;

use crate::component_values::link_component_property_values;
use crate::materialize::{
    Claim, Materialized, Occ, Options as MaterializeOptions, materialize_instance,
};
use crate::occurrence::{ComponentOccurrence, Occurrence};
use crate::source_children::{link_instance_source_children, map_instance_source_children};

use super::occ::{Arena, scales_json};
use super::val::{get, guid_string, list, opt, str_of, truthy};
use super::{E, Interpreter, Options, Sink, Tree};

/// `createResourceResolver(resources)`: exact versioned lookup.
pub struct Resolver {
    keys: HashMap<String, IndexMap<String, String>>,
}

impl Resolver {
    pub fn new<'a>(resources: impl IntoIterator<Item = &'a Value>) -> Result<Resolver, E> {
        let mut keys: HashMap<String, IndexMap<String, String>> = HashMap::new();
        for resource in resources {
            let (Some(guid), Some(Value::String(key))) = (
                get(resource, "guid").filter(|g| truthy(Some(g))),
                get(resource, "key"),
            ) else {
                continue;
            };
            let versions = keys.entry(key.clone()).or_default();
            let version = match get(resource, "version") {
                Some(Value::String(v)) => v.clone(),
                _ => String::new(),
            };
            let id = guid_string(guid);
            if versions
                .get(&version)
                .is_some_and(|existing| *existing != id)
            {
                return Err(E::Err(format!(
                    "Error: Ambiguous resource {key} version {version}"
                )));
            }
            versions.insert(version, id);
        }
        Ok(Resolver { keys })
    }

    /// `resolveReference({assetRef: {key, version}})`.
    pub fn resolve_asset(&self, key: &str, version: Option<&str>) -> Option<String> {
        let versions = self.keys.get(key);
        if let Some(version) = version.filter(|v| !v.is_empty()) {
            return versions?.get(version).cloned();
        }
        if let Some(found) = versions.and_then(|v| v.get("")) {
            return Some(found.clone());
        }
        let versions = versions?;
        if versions.len() == 1 {
            versions.values().next().cloned()
        } else {
            None
        }
    }
}

/// A `Set` of source ids that keeps insertion order.
#[derive(Default)]
struct Deps {
    list: Vec<String>,
    seen: HashSet<String>,
}

impl Deps {
    fn add_id(&mut self, id: String) {
        if self.seen.insert(id.clone()) {
            self.list.push(id);
        }
    }

    /// `add(guid)`: `if (guid) dependencies.add(guidToString(guid))`.
    fn add(&mut self, guid: Option<&Value>) {
        if let Some(g) = guid.filter(|g| truthy(Some(g))) {
            self.add_id(guid_string(g));
        }
    }

    /// `assignment(value)`.
    fn assignment(&mut self, value: Option<&Value>, var: Option<&Value>) {
        self.add(value.and_then(|v| get(v, "guidValue")));
        self.add(opt(opt(var, "value"), "symbolIdValue").and_then(|v| get(v, "guid")));
    }
}

/// `forEachOverrideRecord(node, visit)` with `componentDependencies`' visitor.
fn visit_record(
    record: &Value,
    over: Option<&Value>,
    resolver: &Resolver,
    external: &mut Vec<String>,
    deps: &mut Deps,
) {
    deps.add(opt(get(record, "symbolData"), "symbolID"));
    deps.add(over.and_then(|o| get(o, "overriddenSymbolID")));
    for definition in list(get(record, "componentPropDefs")) {
        let kind = str_of(get(definition, "type"));
        if kind == Some("INSTANCE_SWAP") {
            deps.assignment(get(definition, "initialValue"), get(definition, "varValue"));
        }
        if kind == Some("INSTANCE_SWAP") || kind == Some("SLOT") {
            for entry in list(opt(
                get(definition, "preferredValues"),
                "instanceSwapValues",
            )) {
                let Some(Value::String(key)) = get(entry, "key").filter(|k| truthy(Some(k))) else {
                    continue;
                };
                match resolver.resolve_asset(key, str_of(get(entry, "version"))) {
                    Some(id) => deps.add_id(id),
                    None => external.push(key.clone()),
                }
            }
        }
    }
    for value in list(get(record, "componentPropAssignments")) {
        deps.assignment(get(value, "value"), get(value, "varValue"));
    }
    for nested in list(opt(get(record, "symbolData"), "symbolOverrides")) {
        visit_record(nested, Some(nested), resolver, external, deps);
    }
}

/// `componentDependencies(node, resolveReference, reportExternalPreferred)`.
pub fn component_dependencies(
    node: &Value,
    resolver: &Resolver,
    external: &mut Vec<String>,
) -> Vec<String> {
    let mut deps = Deps::default();
    visit_record(node, None, resolver, external, &mut deps);
    deps.list
}

/// `Boolean`-free pre-order index of each occurrence, as `Occ` and `Occurrence` read them.
pub fn to_occ(arena: &Arena, root: usize) -> Occ {
    fn build(arena: &Arena, at: usize, next: &mut usize) -> Occ {
        let n = &arena.nodes[at];
        let index = *next;
        *next += 1;
        let children = n.children.iter().map(|&c| build(arena, c, next)).collect();
        let pair = |v: &Value| {
            (
                super::val::to_number(get(v, "x")),
                super::val::to_number(get(v, "y")),
            )
        };
        Occ {
            index,
            source_id: n.source_id.clone(),
            override_key: n.override_key.clone(),
            main_component_id: n.main_component_id.clone(),
            main_component_override_key: n.main_component_override_key.clone(),
            source_component_override_key: n.source_component_override_key.clone(),
            source_component_id: n.source_component_id.clone(),
            properties: Value::Object(n.properties.clone()),
            children,
            property_claims: n
                .property_claims
                .iter()
                .map(|c| Claim {
                    path: c.path.clone(),
                    properties: Value::Object(c.properties.clone()),
                })
                .collect(),
            binding_claims: n
                .binding_claims
                .iter()
                .map(|c| (c.origin.to_owned(), c.field.to_owned()))
                .collect(),
            derived_size: n.derived_size.as_ref().map(pair),
            inherited_outline_scale: n.inherited_outline_scale,
            layout_scale: n.layout_scale,
            variable_binding_scales: Some(scales_json(&n.variable_binding_scales)),
            slot_content_id: n.slot_content_id.clone(),
        }
    }
    build(arena, root, &mut 0)
}

pub fn to_occurrence(arena: &Arena, root: usize) -> Occurrence {
    fn build(arena: &Arena, at: usize, next: &mut usize) -> Occurrence {
        let n = &arena.nodes[at];
        let index = *next;
        *next += 1;
        let children = n.children.iter().map(|&c| build(arena, c, next)).collect();
        Occurrence {
            index,
            source_id: JsString::from(n.source_id.as_str()),
            main_component_id: n.main_component_id.as_deref().map(JsString::from),
            slot_content_id: n.slot_content_id.as_deref().map(JsString::from),
            children,
        }
    }
    build(arena, root, &mut 0)
}

/// One effective component: its occurrence tree, as read, and the layers it was built as.
pub struct Entry {
    pub tree: Tree,
    pub root_id: JsString,
    /// Layer ids by pre-order occurrence index.
    pub nodes: IndexMap<usize, JsString>,
}

pub struct Closure {
    pub components: IndexMap<String, Entry>,
    pub external_preferred_keys: Vec<String>,
}

struct Run<'a> {
    graph: &'a mut Graph,
    parent_id: &'a JsString,
    interpreter: Interpreter,
    resolver: Resolver,
    options: &'a Options,
    sink: &'a mut Sink,
    blobs: std::rc::Rc<Blobs>,
    external: Vec<String>,
    property_dependencies: Vec<String>,
    components: IndexMap<JsString, ComponentOccurrence>,
    entries: IndexMap<String, Entry>,
    ids: IndexMap<JsString, JsString>,
    pending: HashSet<String>,
}

impl Run<'_> {
    fn visit(&mut self, arena: &Arena, root: usize) -> Result<(), E> {
        for at in arena.walk(root) {
            let node = &arena.nodes[at];
            let props = Value::Object(node.properties.clone());
            for dependency in component_dependencies(&props, &self.resolver, &mut self.external) {
                if !self.property_dependencies.contains(&dependency) {
                    self.property_dependencies.push(dependency);
                }
            }
            if let Some(main) = node.main_component_id.clone() {
                self.ensure(&main)?;
            }
        }
        Ok(())
    }

    fn ensure(&mut self, id: &str) -> Result<(), E> {
        let key = JsString::from(id);
        if self.components.contains_key(&key) {
            return Ok(());
        }
        if self.pending.contains(id) {
            return Err(E::Err(format!("Error: Cyclic component dependency {id}")));
        }
        self.pending.insert(id.to_owned());
        let tree = self
            .interpreter
            .root(id, "SYMBOL", self.options, self.sink)?;
        self.visit(&tree.arena, tree.root)?;
        let occ = to_occ(&tree.arena, tree.root);
        let occurrence = to_occurrence(&tree.arena, tree.root);
        let source_children =
            map_instance_source_children(&occurrence, &self.components).map_err(E::Err)?;
        let ids: HashMap<String, JsString> = self
            .ids
            .iter()
            .map(|(k, v)| (k.spelled(), v.clone()))
            .collect();
        let options = MaterializeOptions {
            blobs: std::rc::Rc::clone(&self.blobs),
            source_children: source_children.into_iter().collect(),
            ..MaterializeOptions::default()
        };
        let Materialized { root, nodes } =
            materialize_instance(self.graph, self.parent_id, &occ, &ids, &options)
                .map_err(E::Err)?;
        let node_map: HashMap<usize, JsString> =
            nodes.iter().map(|(k, v)| (*k, v.clone())).collect();
        link_instance_source_children(self.graph, &occurrence, &node_map, &self.components)
            .map_err(E::Err)?;
        self.components.insert(
            key.clone(),
            ComponentOccurrence {
                occurrence,
                root_id: Some(root.clone()),
                nodes: node_map,
            },
        );
        self.entries.insert(
            id.to_owned(),
            Entry {
                tree,
                root_id: root.clone(),
                nodes,
            },
        );
        self.ids.insert(key, root);
        self.pending.remove(id);
        Ok(())
    }
}

/// `materializeComponentClosure(graph, parentId, changes, root, blobs, options)`.
pub fn materialize_component_closure(
    graph: &mut Graph,
    parent_id: &JsString,
    changes: &[Value],
    root: &Tree,
    blobs: std::rc::Rc<Blobs>,
    options: &Options,
    sink: &mut Sink,
) -> Result<Closure, E> {
    let interpreter = Interpreter::new(changes)?;
    let existing: HashSet<JsString> = graph
        .nodes()
        .filter_map(|n| n.id.value().cloned())
        .collect();
    let resolver = Resolver::new(changes)?;
    let mut run = Run {
        graph,
        parent_id,
        interpreter,
        resolver,
        options,
        sink,
        blobs,
        external: Vec::new(),
        property_dependencies: Vec::new(),
        components: IndexMap::new(),
        entries: IndexMap::new(),
        ids: IndexMap::new(),
        pending: HashSet::new(),
    };
    run.visit(&root.arena, root.root)?;
    // A property default can point back to its own definition without forming a cyclic
    // occurrence tree: drain these edges after effective expansion.
    let mut next = 0;
    while next < run.property_dependencies.len() {
        let dependency = run.property_dependencies[next].clone();
        run.ensure(&dependency)?;
        next += 1;
    }
    let materialized: Vec<JsString> = run
        .graph
        .nodes()
        .filter_map(|n| n.id.value().cloned())
        .filter(|id| !existing.contains(id))
        .collect();
    link_component_property_values(run.graph, &run.ids, &materialized, None).map_err(E::Err)?;
    let mut external = Vec::new();
    for key in run.external {
        if !external.contains(&key) {
            external.push(key);
        }
    }
    Ok(Closure {
        components: run.entries,
        external_preferred_keys: external,
    })
}

/// An arena holding the parts of a full occurrence tree that path resolution reads. Indices are
/// the pre-order positions `Occ::index` carries.
pub fn arena_from_occ(root: &Occ) -> Arena {
    fn push(arena: &mut Arena, occ: &Occ) -> usize {
        let at = arena.nodes.len();
        arena.nodes.push(super::occ::Node {
            source_id: occ.source_id.clone(),
            source_component_id: occ.source_component_id.clone(),
            source_component_override_key: occ.source_component_override_key.clone(),
            main_component_id: occ.main_component_id.clone(),
            main_component_override_key: occ.main_component_override_key.clone(),
            property_claims: Vec::new(),
            variable_binding_scales: Vec::new(),
            has_own_name: false,
            binding_claims: Vec::new(),
            override_key: occ.override_key.clone(),
            properties: occ.properties.as_object().cloned().unwrap_or_default(),
            children: Vec::new(),
            default_instance_name: super::val::undef(),
            slot_content_id: occ.slot_content_id.clone(),
            layout_scale: None,
            derived_size: None,
            inherited_outline_scale: None,
            late: Vec::new(),
        });
        let children: Vec<usize> = occ.children.iter().map(|c| push(arena, c)).collect();
        arena.nodes[at].children = children;
        at
    }
    let mut arena = Arena::default();
    push(&mut arena, root);
    arena
}
