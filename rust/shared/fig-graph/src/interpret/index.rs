//! `instance-overrides/source-index.ts` and `tree.ts`, with the text style lookup of
//! `node-change/style/lookup.ts`: archive records by GUID, children in saved order.

use std::collections::HashMap;

use serde_json::Value;

use super::val::{get, guid_string, opt, read_override_key, same_guid, str_of, truthy};

pub struct SourceIndex {
    pub sources: HashMap<String, Value>,
    /// Child record ids by parent id, in saved order.
    pub children: HashMap<String, Vec<String>>,
    asset_ids: HashMap<String, String>,
}

/// `idOf`.
pub fn id_of(record: &Value) -> Option<String> {
    let guid = get(record, "guid").filter(|g| super::val::truthy(Some(g)))?;
    Some(guid_string(guid))
}

fn parent_id_of(record: &Value) -> Option<String> {
    let guid = opt(get(record, "parentIndex"), "guid").filter(|g| truthy(Some(g)))?;
    Some(guid_string(guid))
}

/// `isActiveRecord`.
pub fn is_active_record(record: &Value) -> bool {
    str_of(get(record, "phase")) != Some("REMOVED")
}

/// `compareOrderKeys(a.parentIndex?.position ?? '', b...)` on text positions.
fn saved_position(record: &Value) -> &str {
    str_of(opt(get(record, "parentIndex"), "position")).unwrap_or("")
}

impl SourceIndex {
    /// `createSourceIndex(changes)`.
    pub fn create(changes: &[Value]) -> Result<SourceIndex, String> {
        let mut sources: HashMap<String, Value> = HashMap::new();
        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        let mut ids: Vec<(String, Option<String>)> = Vec::new();
        for change in changes {
            let Some(id) = id_of(change) else { continue };
            if sources.contains_key(&id) {
                return Err(format!("Error: Duplicate source node {id}"));
            }
            sources.insert(id.clone(), crate::clone_record(change));
            ids.push((id, parent_id_of(change)));
        }
        for (id, parent) in &ids {
            if let Some(parent) = parent {
                children.entry(parent.clone()).or_default().push(id.clone());
            }
        }
        for siblings in children.values_mut() {
            siblings.sort_by(|a, b| {
                let (pa, pb) = (saved_position(&sources[a]), saved_position(&sources[b]));
                if pa == pb {
                    std::cmp::Ordering::Equal
                } else if pa.encode_utf16().lt(pb.encode_utf16()) {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            });
        }
        let mut asset_ids = HashMap::new();
        for node in changes {
            let (Some(guid), Some(Value::String(key))) = (get(node, "guid"), get(node, "key"))
            else {
                continue;
            };
            if !truthy(Some(guid)) {
                continue;
            }
            let id = guid_string(guid);
            asset_ids.insert(key.clone(), id.clone());
            if let Some(Value::String(version)) = get(node, "version") {
                asset_ids.insert(format!("{key}@{version}"), id);
            }
        }
        Ok(SourceIndex {
            sources,
            children,
            asset_ids,
        })
    }

    pub fn source(&self, id: &str) -> Option<&Value> {
        self.sources.get(id)
    }

    pub fn child_ids(&self, id: &str) -> &[String] {
        self.children.get(id).map_or(&[], Vec::as_slice)
    }

    /// `createTextStyleLookup(...)(reference)`: a text style record a reference names.
    pub fn text_style(&self, reference: Option<&Value>) -> Option<&Value> {
        let style = self.referenced_style(reference)?;
        let is_text = str_of(get(style, "type")) == Some("TEXT")
            && str_of(get(style, "styleType")) == Some("TEXT");
        is_text.then_some(style)
    }

    fn referenced_style(&self, reference: Option<&Value>) -> Option<&Value> {
        let reference = reference.filter(|r| !r.is_null() && !super::val::is_undef(r))?;
        if let Some(guid) = get(reference, "guid").filter(|g| truthy(Some(g))) {
            return self.sources.get(&guid_string(guid));
        }
        let asset = get(reference, "assetRef").filter(|a| truthy(Some(a)))?;
        let key = match get(asset, "key") {
            Some(Value::String(k)) => k.clone(),
            _ => "undefined".to_owned(),
        };
        let version = get(asset, "version").filter(|v| truthy(Some(v)));
        let by_version = version.and_then(|v| match v {
            Value::String(v) => self.asset_ids.get(&format!("{key}@{v}")),
            _ => None,
        });
        let id = by_version.or_else(|| self.asset_ids.get(&key))?;
        self.sources.get(id)
    }

    /// `recordTree.isInstance`: `record.symbolData?.symbolID !== undefined`.
    fn is_instance(record: &Value) -> bool {
        opt(get(record, "symbolData"), "symbolID").is_some()
    }

    /// `findStaticSegment(index, parentId, guid)`: the count of matches among a record's static
    /// descendants, and the single match with the direct child holding it.
    pub fn find_static_segment(
        &self,
        parent_id: &str,
        guid: &Value,
    ) -> (usize, Option<(String, String)>) {
        find_within_boundary(
            self.child_ids(parent_id).to_vec(),
            &|id: &String| self.child_ids(id).to_vec(),
            &|id: &String| self.sources.get(id).is_some_and(Self::is_instance),
            &|id: &String| {
                self.sources
                    .get(id)
                    .is_some_and(|r| record_matches(r, guid))
            },
        )
    }

    /// `resolvesInSourceComponent(index, componentId, path)`.
    pub fn resolves_in_source_component(&self, component: &Value, path: &[Value]) -> bool {
        let mut source_id = guid_string(component);
        for (position, segment) in path.iter().enumerate() {
            let Some(source) = self.sources.get(&source_id) else {
                return false;
            };
            if position == 0 && record_matches(source, segment) {
                continue;
            }
            let (_, found) = self.find_static_segment(&source_id, segment);
            let Some((record_id, _)) = found else {
                return false;
            };
            if position == path.len() - 1 {
                return true;
            }
            let record = &self.sources[&record_id];
            let Some(symbol) =
                opt(get(record, "symbolData"), "symbolID").filter(|s| truthy(Some(s)))
            else {
                return false;
            };
            source_id = guid_string(symbol);
        }
        false
    }

    /// `terminalComponent(index, id)`.
    pub fn terminal_component(&self, id: &str) -> String {
        let mut current = id.to_owned();
        let mut seen = std::collections::HashSet::new();
        while seen.insert(current.clone()) {
            let Some(record) = self.sources.get(&current) else {
                return current;
            };
            if str_of(get(record, "type")) != Some("INSTANCE") {
                return current;
            }
            let Some(symbol) =
                opt(get(record, "symbolData"), "symbolID").filter(|s| truthy(Some(s)))
            else {
                return current;
            };
            current = guid_string(symbol);
        }
        current
    }
}

/// `recordMatches(record, guid)`.
pub fn record_matches(record: &Value, guid: &Value) -> bool {
    same_guid(get(record, "guid"), guid)
        || read_override_key(get(record, "overrideKey"))
            .is_some_and(|key| same_guid(Some(&key), guid))
}

/// `findWithinBoundary`: nodes below `roots` through ordinary containers, never past an
/// instance. Returns the match count and, for exactly one, the match with its root-level node.
pub fn find_within_boundary<T: Clone>(
    roots: Vec<T>,
    children_of: &dyn Fn(&T) -> Vec<T>,
    is_instance: &dyn Fn(&T) -> bool,
    matches: &dyn Fn(&T) -> bool,
) -> (usize, Option<(T, T)>) {
    fn visit<T: Clone>(
        node: &T,
        top: &T,
        children_of: &dyn Fn(&T) -> Vec<T>,
        is_instance: &dyn Fn(&T) -> bool,
        matches: &dyn Fn(&T) -> bool,
        found: &mut Vec<(T, T)>,
    ) {
        if matches(node) {
            found.push((node.clone(), top.clone()));
            return;
        }
        if is_instance(node) {
            return;
        }
        for child in children_of(node) {
            visit(&child, top, children_of, is_instance, matches, found);
        }
    }
    let mut found = Vec::new();
    for root in &roots {
        visit(root, root, children_of, is_instance, matches, &mut found);
    }
    if found.len() == 1 {
        (1, found.pop())
    } else {
        (found.len(), None)
    }
}
