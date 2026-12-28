//! `instance-overrides/source-index.ts` and `tree.ts`, with the text style lookup of
//! `node-change/style/lookup.ts`: archive records by GUID, children in saved order.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::Value;

use super::E;
use super::props::Props;
use super::val::{get, guid_string, opt, read_override_key, same_guid, str_of, truthy};

/// Reads a record whole, by its place among the records an index was made of.
pub type Load = Rc<dyn Fn(usize) -> Result<Arc<Value>, E>>;

struct Source {
    at: usize,
    /// The record, or its header where the index reads records whole on demand.
    head: Arc<Value>,
    whole: OnceCell<Arc<Value>>,
    /// `{...record}`, which every occurrence of the record starts from.
    props: OnceCell<Props>,
}

pub struct SourceIndex {
    sources: HashMap<String, Source>,
    /// Child record ids by parent id, in saved order.
    pub children: HashMap<String, Vec<String>>,
    asset_ids: HashMap<String, String>,
    load: Option<Load>,
    /// Why a record could not be read, until the read that met it ends.
    failed: RefCell<Option<E>>,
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
    /// `createSourceIndex(changes)`. With `load`, `changes` are headers: they hold what this
    /// reads, and a record is read whole when something asks for it.
    pub fn create(
        changes: impl IntoIterator<Item = Arc<Value>>,
        load: Option<Load>,
    ) -> Result<SourceIndex, String> {
        let mut sources: HashMap<String, Source> = HashMap::new();
        let mut children: HashMap<String, Vec<String>> = HashMap::new();
        let mut ids: Vec<(String, Option<String>)> = Vec::new();
        let mut asset_ids = HashMap::new();
        for (at, change) in changes.into_iter().enumerate() {
            let Some(id) = id_of(&change) else { continue };
            if sources.contains_key(&id) {
                return Err(format!("Error: Duplicate source node {id}"));
            }
            if let Some(Value::String(key)) = get(&change, "key") {
                asset_ids.insert(key.clone(), id.clone());
                if let Some(Value::String(version)) = get(&change, "version") {
                    asset_ids.insert(format!("{key}@{version}"), id.clone());
                }
            }
            ids.push((id.clone(), parent_id_of(&change)));
            let source = Source {
                at,
                head: change,
                whole: OnceCell::new(),
                props: OnceCell::new(),
            };
            sources.insert(id, source);
        }
        for (id, parent) in &ids {
            if let Some(parent) = parent {
                children.entry(parent.clone()).or_default().push(id.clone());
            }
        }
        for siblings in children.values_mut() {
            siblings.sort_by(|a, b| {
                let (pa, pb) = (
                    saved_position(&sources[a].head),
                    saved_position(&sources[b].head),
                );
                if pa == pb {
                    std::cmp::Ordering::Equal
                } else if pa.encode_utf16().lt(pb.encode_utf16()) {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            });
        }
        Ok(SourceIndex {
            sources,
            children,
            asset_ids,
            load,
            failed: RefCell::new(None),
        })
    }

    /// The whole record. One that cannot be read is none, and [`Self::failure`] says why.
    pub fn source(&self, id: &str) -> Option<&Arc<Value>> {
        let source = self.sources.get(id)?;
        let Some(load) = &self.load else {
            return Some(&source.head);
        };
        if source.whole.get().is_none() {
            match load(source.at) {
                Ok(record) => source.whole.set(record).ok()?,
                Err(error) => {
                    self.failed.borrow_mut().get_or_insert(error);
                    return None;
                }
            }
        }
        source.whole.get()
    }

    /// `{...source(id)}`.
    pub fn props(&self, id: &str) -> Option<&Props> {
        let record = self.source(id)?;
        Some(
            self.sources
                .get(id)?
                .props
                .get_or_init(|| Props::of(record)),
        )
    }

    pub fn has(&self, id: &str) -> bool {
        self.sources.contains_key(id)
    }

    /// Whether a record could not be read: what follows from its absence is not to be reported.
    pub fn has_failed(&self) -> bool {
        self.failed.borrow().is_some()
    }

    /// Why a record could not be read, once.
    pub fn failure(&self) -> Option<E> {
        self.failed.borrow_mut().take()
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

    fn referenced_style(&self, reference: Option<&Value>) -> Option<&Arc<Value>> {
        let reference = reference.filter(|r| !r.is_null() && !super::val::is_undef(r))?;
        if let Some(guid) = get(reference, "guid").filter(|g| truthy(Some(g))) {
            return self.source(&guid_string(guid));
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
        self.source(id)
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
            &|id: &String| {
                self.source(id)
                    .is_some_and(|record| Self::is_instance(record))
            },
            &|id: &String| {
                self.sources
                    .get(id)
                    .is_some_and(|source| record_matches(&source.head, guid))
            },
        )
    }

    /// `resolvesInSourceComponent(index, componentId, path)`.
    pub fn resolves_in_source_component(&self, component: &Value, path: &[Value]) -> bool {
        let mut source_id = guid_string(component);
        for (position, segment) in path.iter().enumerate() {
            let Some(source) = self.source(&source_id) else {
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
            let Some(symbol) = opt(
                self.source(&record_id).and_then(|r| get(r, "symbolData")),
                "symbolID",
            )
            .filter(|s| truthy(Some(s))) else {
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
            let Some(record) = self.source(&current) else {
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
