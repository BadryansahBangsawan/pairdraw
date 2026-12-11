//! `document/dependency-closure.ts` helpers: what a record names, and the sets the closure
//! collects.

use std::collections::{HashMap, HashSet};

use fig_graph::interpret::assigned_slot_content;
use fig_graph::interpret::closure::Resolver;
use fig_graph::interpret::val::{get, guid_string, list, opt, truthy};
use serde_json::Value;

use crate::bindings::STYLE_REFERENCE_FIELDS;

/// A `Set<string>` that remembers insertion order.
#[derive(Default, Clone, Debug)]
pub struct OrderedSet {
    pub items: Vec<String>,
    seen: HashSet<String>,
}

impl OrderedSet {
    pub fn add(&mut self, item: String) {
        if self.seen.insert(item.clone()) {
            self.items.push(item);
        }
    }

    pub fn has(&self, item: &str) -> bool {
        self.seen.contains(item)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// `SceneDependencyClosure`.
#[derive(Default, Debug)]
pub struct Closure {
    pub content_ids: OrderedSet,
    pub ancestor_ids: OrderedSet,
    pub missing_ids: OrderedSet,
    pub missing_component_ids: OrderedSet,
    pub missing_slot_content_ids: OrderedSet,
    pub external_preferred_keys: OrderedSet,
}

/// `forEachOverrideRecord(record, visit)`: the record, then each nested override, depth first.
pub fn for_each_override_record<'a>(record: &'a Value, visit: &mut dyn FnMut(&'a Value)) {
    visit(record);
    for nested in list(opt(get(record, "symbolData"), "symbolOverrides")) {
        for_each_override_record(nested, visit);
    }
}

/// `resolveReference(reference)` of `createResourceResolver`.
pub fn resolve_reference(resolver: &Resolver, reference: &Value) -> Option<String> {
    if let Some(guid) = get(reference, "guid").filter(|g| truthy(Some(g))) {
        return Some(guid_string(guid));
    }
    let asset = get(reference, "assetRef").filter(|a| truthy(Some(a)))?;
    let key = get(asset, "key")?.as_str()?;
    resolver.resolve_asset(key, get(asset, "version").and_then(Value::as_str))
}

/// `styleDependencies(node, resolve, available)`.
pub fn style_dependencies(
    node: &Value,
    resolver: &Resolver,
    available: &HashMap<String, usize>,
) -> Vec<String> {
    let mut result = OrderedSet::default();
    for_each_override_record(node, &mut |source| {
        let table = list(opt(get(source, "textData"), "styleOverrideTable"));
        for record in std::iter::once(source).chain(table.iter()) {
            for field in STYLE_REFERENCE_FIELDS {
                let Some(reference) = get(record, field).filter(|r| truthy(Some(r))) else {
                    continue;
                };
                if let Some(id) = resolve_reference(resolver, reference)
                    && available.contains_key(&id)
                {
                    result.add(id);
                }
            }
        }
    });
    result.items
}

/// `slotContentDependencies(node)`.
pub fn slot_content_dependencies(node: &Value) -> Vec<String> {
    let mut result = OrderedSet::default();
    for_each_override_record(node, &mut |source| {
        for value in list(get(source, "componentPropAssignments")) {
            let content = assigned_slot_content(opt(get(value, "varValue"), "value"));
            if let Some(content) = content {
                result.add(guid_string(content));
            }
        }
    });
    result.items
}
