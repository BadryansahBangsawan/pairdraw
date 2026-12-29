//! `createArchiveDocumentReader` and its scoped reader (`document/read.ts`), with
//! `inheritFromAncestors` (`property-inheritance.ts`), `collectSceneDependencies`
//! (`dependency-closure.ts`) and `planComponentConstruction` (`components.ts`).
//!
//! Records come as headers that are read whole when something asks for them, as TS reads an
//! archive, or whole from the start (clipboard fragments, documents in memory). Either way a
//! record is prepared (bindings resolved, property definitions inherited, styles applied) when
//! first asked for, as TS does, so the same errors surface for the same reads. Prepared records
//! are shared, never copied.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Weak};

use fig_graph::interpret::closure::{Resolver, component_dependencies};
use fig_graph::interpret::val::{assign, get, guid_string, list, opt, spread, str_of, truthy};
use fig_graph::interpret::{E, Interpreter, Options, Sink, Tree};
use fig_import::convert::is_component_set_record;
use serde_json::{Map, Value};

use crate::bindings::{Diagnostic, Normalizer, STYLE_REFERENCE_FIELDS};
use crate::closure::{
    Closure, OrderedSet, resolve_reference, slot_content_dependencies, style_dependencies,
};
use crate::styles::{
    apply_effect, apply_fill, apply_grid, apply_stroke, apply_text, asset_ids_by_key,
    referenced_style_id,
};
use crate::value::{get_mut, list_mut, set};

fn error<T>(message: impl AsRef<str>) -> Result<T, E> {
    Err(E::Err(format!("Error: {}", message.as_ref())))
}

fn id_of(record: &Value) -> Option<String> {
    get(record, "guid")
        .filter(|g| truthy(Some(g)))
        .map(guid_string)
}

fn parent_id_of(record: &Value) -> Option<String> {
    opt(get(record, "parentIndex"), "guid")
        .filter(|g| truthy(Some(g)))
        .map(guid_string)
}

fn is_internal_only(record: &Value) -> bool {
    get(record, "internalOnly") == Some(&Value::Bool(true))
}

/// `bySavedPosition`: the position strings compared as text.
fn position_of(record: &Value) -> &str {
    str_of(opt(get(record, "parentIndex"), "position")).unwrap_or("")
}

fn compare_positions(a: &str, b: &str) -> std::cmp::Ordering {
    if a == b {
        std::cmp::Ordering::Equal
    } else if a.encode_utf16().lt(b.encode_utf16()) {
        std::cmp::Ordering::Less
    } else {
        std::cmp::Ordering::Greater
    }
}

/// A page as the reader lists it.
#[derive(Clone, Debug)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub position: Option<String>,
    pub internal_only: bool,
}

/// One page's read: the interpreter over the scene records, and what the scene holds.
pub struct Scoped {
    pub closure: Closure,
    pub pages: Vec<Page>,
    pub known_pages: HashSet<String>,
    /// Positions of the records the scene holds, in record order.
    pub scene: Vec<usize>,
    interpreter: Interpreter,
}

impl Scoped {
    /// What remains to know once the pages are read; the records it read go.
    pub fn into_closure(self) -> Closure {
        self.closure
    }
}

/// A page's occurrences, or a component's, in the arena they were read into.
pub struct Occurrence {
    pub tree: usize,
    pub node: usize,
}

/// `ComponentConstruction`.
pub struct Construction {
    pub source_id: String,
    pub parent_source_id: String,
    pub page_source_id: String,
    pub occurrence: Occurrence,
}

/// Reads record `position` whole from what an archive keeps of it.
pub type ReadWhole = Box<dyn Fn(usize) -> Result<Value, E>>;

/// Checks a record's bindings, and says which name nothing.
pub type Check = Arc<dyn Fn(Value) -> Result<Vec<Diagnostic>, E> + Send + Sync>;

/// What a check says of each record.
pub type Checked = Box<dyn Iterator<Item = Result<Vec<Diagnostic>, E>>>;

/// Reads the records at these places whole and gives each to the check, one after the other.
pub type ReadAll = Box<dyn FnOnce(Vec<usize>, Check) -> Checked>;

/// See [`Records::rest`].
pub type Rest = Box<dyn Fn()>;

/// An archive's records in order, the removed ones included.
pub struct Records {
    /// Each record, or its header (`RECORD_HEADER_FIELDS`) when `whole` reads the rest.
    pub heads: Vec<Value>,
    pub whole: Option<ReadWhole>,
    /// The same for many records, which may be read and checked side by side.
    pub all: Option<ReadAll>,
    /// Lets go of what `whole` can make again: called when no record is read for a while.
    pub rest: Option<Rest>,
}

impl From<Vec<Value>> for Records {
    fn from(heads: Vec<Value>) -> Records {
        Records {
            heads,
            whole: None,
            all: None,
            rest: None,
        }
    }
}

/// A live record as it came: what is asked of every record, and the rest.
struct Head {
    id: Option<Box<str>>,
    parent: Option<Box<str>>,
    kind: Option<Arc<str>>,
    /// Whether it has a `styleType`.
    style: bool,
    internal_only: bool,
    record: Kept,
}

enum Kept {
    /// The whole record.
    Value(Arc<Value>),
    /// The JSON of a header, whose record is read on demand: as a value it takes four times that,
    /// and a file has hundreds of thousands.
    Text(Box<[u8]>),
}

/// Whether nothing in a value is deeper than `levels`; JSON text is read back to 128.
fn is_shallow(value: &Value, levels: usize) -> bool {
    match value {
        Value::Array(items) => levels > 0 && items.iter().all(|item| is_shallow(item, levels - 1)),
        Value::Object(fields) => {
            levels > 0 && fields.values().all(|field| is_shallow(field, levels - 1))
        }
        _ => true,
    }
}

impl Head {
    fn new(record: Arc<Value>, whole: bool, kinds: &mut HashSet<Arc<str>>) -> Head {
        let kind = str_of(get(&record, "type")).map(|kind| {
            let known = kinds.get(kind).cloned();
            known.unwrap_or_else(|| {
                let kind = Arc::from(kind);
                kinds.insert(Arc::clone(&kind));
                kind
            })
        });
        let text = (!whole && is_shallow(&record, 16))
            .then(|| serde_json::to_vec(&*record).ok())
            .flatten();
        Head {
            id: id_of(&record).map(Box::from),
            parent: parent_id_of(&record).map(Box::from),
            kind,
            style: truthy(get(&record, "styleType")),
            internal_only: is_internal_only(&record),
            record: text.map_or(Kept::Value(record), |text| Kept::Text(text.into())),
        }
    }

    fn value(&self) -> Result<Arc<Value>, E> {
        match &self.record {
            Kept::Value(record) => Ok(Arc::clone(record)),
            Kept::Text(text) => match serde_json::from_slice(text) {
                Ok(record) => Ok(Arc::new(record)),
                Err(damaged) => error(format!("A record header does not read back: {damaged}")),
            },
        }
    }

    fn is_resource(&self) -> bool {
        matches!(self.kind.as_deref(), Some("VARIABLE" | "VARIABLE_SET"))
    }
}

/// The live records, and those read whole and prepared.
struct Core {
    heads: Vec<Head>,
    /// The place of each live record among all of them.
    places: Vec<usize>,
    read_whole: Option<ReadWhole>,
    ids: HashMap<String, usize>,
    children: HashMap<String, Vec<usize>>,
    assets: HashMap<String, String>,
    normalizer: Arc<Normalizer>,
    resolver: Resolver,
    /// Prepared records kept for the document: components the interpreter reads, and styles.
    kept: RefCell<HashMap<usize, Arc<Value>>>,
    /// Every prepared record that something still holds, so that none is read twice meanwhile.
    held: RefCell<HashMap<usize, Weak<Value>>>,
    preparing: RefCell<HashSet<usize>>,
}

/// The prepared records one read of pages holds until it is done (`scope()` in TS).
type Scope = RefCell<HashMap<usize, Arc<Value>>>;

pub struct Reader {
    core: Rc<Core>,
    source: Option<Interpreter>,
    rest: Option<Rest>,
    pub binding_diagnostics: Vec<Diagnostic>,
}

impl Reader {
    /// Opens the live records of an archive: indexes them, and checks every record's bindings.
    pub fn open(records: impl Into<Records>) -> Result<Reader, E> {
        let Records {
            heads,
            whole,
            all,
            rest,
        } = records.into();
        let (places, originals): (Vec<usize>, Vec<Arc<Value>>) = heads
            .into_iter()
            .enumerate()
            .filter(|(_, r)| str_of(get(r, "phase")) != Some("REMOVED"))
            .map(|(place, record)| (place, Arc::new(record)))
            .unzip();
        let mut ids: HashMap<String, usize> = HashMap::new();
        for (position, record) in originals.iter().enumerate() {
            let Some(id) = id_of(record) else { continue };
            if ids.contains_key(&id) {
                return error(format!("Duplicate source node {id}"));
            }
            ids.insert(id, position);
        }
        let mut children: HashMap<String, Vec<usize>> = HashMap::new();
        for (position, record) in originals.iter().enumerate() {
            if id_of(record).is_none() {
                continue;
            }
            if let Some(parent) = parent_id_of(record) {
                children.entry(parent).or_default().push(position);
            }
        }
        for siblings in children.values_mut() {
            siblings.sort_by(|a, b| {
                compare_positions(position_of(&originals[*a]), position_of(&originals[*b]))
            });
        }
        let normalizer = Arc::new(Normalizer::new(originals.iter().map(|r| &**r))?);
        let resolver = Resolver::new(originals.iter().map(|r| &**r))?;
        let assets = asset_ids_by_key(originals.iter().map(|r| &**r));
        let mut kinds = HashSet::new();
        let core = Core {
            normalizer,
            resolver,
            assets,
            heads: originals
                .into_iter()
                .map(|record| Head::new(record, whole.is_none(), &mut kinds))
                .collect(),
            places,
            read_whole: whole,
            ids,
            children,
            kept: RefCell::default(),
            held: RefCell::default(),
            preparing: RefCell::default(),
        };
        let mut binding_diagnostics = Vec::new();
        let normalizer = Arc::clone(&core.normalizer);
        let check: Check = Arc::new(move |mut record| {
            let mut found = Vec::new();
            normalizer.normalize(&mut record, Some(&mut found))?;
            Ok(found)
        });
        match all {
            Some(read) => {
                for found in read(core.places.clone(), check) {
                    binding_diagnostics.extend(found?);
                }
            }
            None => {
                for position in 0..core.heads.len() {
                    binding_diagnostics.extend(check(core.read(position)?)?);
                }
            }
        }
        Ok(Reader {
            core: Rc::new(core),
            source: None,
            rest,
            binding_diagnostics,
        })
    }

    /// No record is read for a while: what is only there to read them may go.
    pub fn rest(&self) {
        if let Some(rest) = &self.rest {
            rest();
        }
    }

    pub fn len(&self) -> usize {
        self.core.heads.len()
    }

    pub fn is_empty(&self) -> bool {
        self.core.heads.is_empty()
    }

    /// The `type` of a record.
    pub fn kind(&self, position: usize) -> Option<&str> {
        self.core.heads[position].kind.as_deref()
    }

    /// The GUID of a record, as text.
    pub fn id(&self, position: usize) -> Option<&str> {
        self.core.heads[position].id.as_deref()
    }

    pub fn position_of_id(&self, id: &str) -> Option<usize> {
        self.core.ids.get(id).copied()
    }

    /// `whole(header)` of the shared records: prepared once.
    pub fn whole(&self, position: usize) -> Result<Arc<Value>, E> {
        self.core.shared(position)
    }

    /// `createScopedReader(shared, pageIds)` without the lazy getters: the closure, the scene
    /// records and the interpreter over them.
    pub fn scope(&self, page_ids: Option<&[String]>) -> Result<Scoped, E> {
        let core = &*self.core;
        let pages = core.pages()?;
        let known_pages: HashSet<String> = core
            .heads
            .iter()
            .filter(|head| head.kind.as_deref() == Some("CANVAS"))
            .filter_map(|head| head.id.as_deref().map(str::to_owned))
            .collect();
        let held = Scope::default();
        let closure = core.collect(page_ids, &held)?;
        if !closure.missing_ids.is_empty() {
            return error(format!(
                "Missing reachable sources: {}",
                closure.missing_ids.items.join(", ")
            ));
        }
        let mut scene = Vec::new();
        let mut scene_records = Vec::new();
        for (position, head) in core.heads.iter().enumerate() {
            if head.is_resource() {
                continue;
            }
            if head.kind.as_deref() != Some("CANVAS") {
                let in_scene = head
                    .id
                    .as_deref()
                    .is_some_and(|id| closure.content_ids.has(id) || closure.ancestor_ids.has(id));
                if !in_scene {
                    continue;
                }
            }
            scene.push(position);
            scene_records.push(core.whole(position, &held)?);
        }
        let interpreter = Interpreter::over(scene_records, None)?;
        Ok(Scoped {
            closure,
            pages,
            known_pages,
            scene,
            interpreter,
        })
    }

    /// `readPage(id)`: a page's occurrence tree, slot content frames left out.
    pub fn read_page(&self, scoped: &Scoped, id: &str) -> Result<Tree, E> {
        self.read_page_with(scoped, id, &Options::default(), &mut Sink::default())
    }

    /// `readPage(id, options)`: what the callbacks of `options` received lands in `sink`.
    pub fn read_page_with(
        &self,
        scoped: &Scoped,
        id: &str,
        options: &Options,
        sink: &mut Sink,
    ) -> Result<Tree, E> {
        if !scoped.known_pages.contains(id) {
            return error(format!("Unknown page {id}"));
        }
        let mut tree = scoped.interpreter.root(id, "CANVAS", options, sink)?;
        let arena = &mut tree.arena;
        let keep: Vec<usize> = arena.nodes[tree.root]
            .children
            .iter()
            .copied()
            .filter(|child| {
                arena.nodes[*child].properties.get("isSlotContent") != Some(&Value::Bool(true))
            })
            .collect();
        arena.nodes[tree.root].children = keep;
        Ok(tree)
    }

    /// `sourceInterpreter.component(id)`: over every record but the resources, each read when the
    /// interpreter asks for it.
    fn read_component(&mut self, id: &str, options: &Options, sink: &mut Sink) -> Result<Tree, E> {
        if self.source.is_none() {
            let mut positions = Vec::new();
            let mut records = Vec::new();
            for (position, head) in self.core.heads.iter().enumerate() {
                if !head.is_resource() {
                    positions.push(position);
                    records.push(head.value()?);
                }
            }
            let core = Rc::clone(&self.core);
            let load = Rc::new(move |at: usize| core.shared(positions[at]));
            self.source = Some(Interpreter::over(records, Some(load))?);
        }
        match &self.source {
            Some(source) => source.root(id, "SYMBOL", options, sink),
            None => error("no source interpreter"),
        }
    }

    /// `planComponentConstruction(roots, readComponent, index, isBuilt, isWhole)` over page
    /// trees; the trees of the components it reads are added to `trees`.
    pub fn plan_components(
        &mut self,
        scoped: &Scoped,
        trees: &mut Vec<Tree>,
        roots: &[Occurrence],
    ) -> Result<Vec<Construction>, E> {
        self.plan_components_with(
            scoped,
            trees,
            roots,
            &|_: &str| false,
            &Options::default(),
            &mut Sink::default(),
        )
    }

    /// `planComponents(roots, options, isBuilt)`: components an earlier pass built are neither
    /// read nor planned again.
    pub fn plan_components_with(
        &mut self,
        scoped: &Scoped,
        trees: &mut Vec<Tree>,
        roots: &[Occurrence],
        is_built: &dyn Fn(&str) -> bool,
        options: &Options,
        sink: &mut Sink,
    ) -> Result<Vec<Construction>, E> {
        let mut page_components: HashMap<String, (usize, usize)> = HashMap::new();
        for root in roots {
            index_page_components(trees, root.tree, root.node, &mut page_components);
        }
        let mut plan = Plan {
            ordered: Vec::new(),
            complete: HashSet::new(),
            pending: HashSet::new(),
            page_components,
            is_built,
            options,
            sink,
        };
        for root in roots {
            self.visit(scoped, trees, &mut plan, root.tree, root.node)?;
        }
        Ok(plan.ordered)
    }

    fn visit(
        &mut self,
        scoped: &Scoped,
        trees: &mut Vec<Tree>,
        plan: &mut Plan<'_>,
        tree: usize,
        node: usize,
    ) -> Result<(), E> {
        for at in trees[tree].arena.walk(node) {
            let found = &trees[tree].arena.nodes[at];
            let main = found.main_component_id.clone();
            let own = (str_of(found.properties.get("type")) == Some("SYMBOL"))
                .then(|| found.source_id.clone())
                .filter(|id| scoped.closure.content_ids.has(id));
            if let Some(id) = main {
                self.ensure(scoped, trees, plan, &id)?;
            }
            if let Some(id) = own {
                self.ensure(scoped, trees, plan, &id)?;
            }
        }
        Ok(())
    }

    fn ensure(
        &mut self,
        scoped: &Scoped,
        trees: &mut Vec<Tree>,
        plan: &mut Plan<'_>,
        id: &str,
    ) -> Result<(), E> {
        if plan.complete.contains(id) {
            return Ok(());
        }
        if (plan.is_built)(id) {
            plan.complete.insert(id.to_owned());
            return Ok(());
        }
        if plan.pending.contains(id) {
            return error(format!("Cyclic component dependency {id}"));
        }
        plan.pending.insert(id.to_owned());
        let source = self.core.ids.get(id).map(|at| &self.core.heads[*at]);
        let Some(parent) = source.and_then(|head| head.parent.as_deref().map(str::to_owned)) else {
            return error(format!("Missing component parent {id}"));
        };
        let page = self.core.owner_page(id)?;
        let (tree, node) = match plan.page_components.get(id) {
            Some(found) => *found,
            None => {
                let read = self.read_component(id, plan.options, plan.sink)?;
                let root = read.root;
                trees.push(read);
                (trees.len() - 1, root)
            }
        };
        for child in trees[tree].arena.nodes[node].children.clone() {
            self.visit(scoped, trees, plan, tree, child)?;
        }
        plan.ordered.push(Construction {
            source_id: id.to_owned(),
            parent_source_id: parent,
            page_source_id: page,
            occurrence: Occurrence { tree, node },
        });
        plan.complete.insert(id.to_owned());
        plan.pending.remove(id);
        Ok(())
    }
}

impl Core {
    /// A copy of record `position`, whole, as the archive holds it.
    fn read(&self, position: usize) -> Result<Value, E> {
        match &self.read_whole {
            Some(read) => read(self.places[position]),
            None => Ok((*self.heads[position].value()?).clone()),
        }
    }

    /// `shared(header)`: prepared once and kept for the document.
    fn shared(&self, position: usize) -> Result<Arc<Value>, E> {
        self.whole(position, &self.kept)
    }

    /// `whole(header)` of `scope()`: prepared once while `scope` or anything else holds it.
    fn whole(&self, position: usize, scope: &Scope) -> Result<Arc<Value>, E> {
        if let Some(record) = scope.borrow().get(&position) {
            return Ok(Arc::clone(record));
        }
        let held = self.held.borrow().get(&position).and_then(Weak::upgrade);
        let record = match held {
            Some(record) => record,
            None => {
                let record = Arc::new(self.prepare(position, scope)?);
                self.held
                    .borrow_mut()
                    .insert(position, Arc::downgrade(&record));
                record
            }
        };
        scope.borrow_mut().insert(position, Arc::clone(&record));
        Ok(record)
    }

    fn prepare(&self, position: usize, scope: &Scope) -> Result<Value, E> {
        if !self.preparing.borrow_mut().insert(position) {
            return error("Cyclic component-property ancestry");
        }
        let result = self.prepare_record(position, scope);
        self.preparing.borrow_mut().remove(&position);
        result
    }

    fn parent_of(&self, position: usize) -> Option<usize> {
        let parent = self.heads[position].parent.as_deref()?;
        self.ids.get(parent).copied()
    }

    fn prepare_record(&self, position: usize, scope: &Scope) -> Result<Value, E> {
        let mut record = self.read(position)?;
        self.normalizer.normalize(&mut record, None)?;
        let mut ancestors = Vec::new();
        let mut parent = self.parent_of(position);
        while let Some(at) = parent {
            ancestors.push(self.whole(at, scope)?);
            parent = self.parent_of(at);
        }
        inherit_from_ancestors(&mut record, &ancestors)?;
        self.resolve_styles(&mut record)?;
        Ok(record)
    }

    /// The prepared style record a reference names; a record that is no style never matches.
    fn style(&self, reference: Option<&Value>) -> Result<Option<Arc<Value>>, E> {
        let Some(id) = referenced_style_id(reference, &self.assets) else {
            return Ok(None);
        };
        let Some(&position) = self.ids.get(&id) else {
            return Ok(None);
        };
        if !self.heads[position].style {
            return Ok(None);
        }
        self.shared(position).map(Some)
    }

    fn apply_style_refs(&self, fields: &mut Value) -> Result<(), E> {
        let style = self.style(get(fields, "styleIdForFill"))?;
        apply_fill(fields, style.as_deref());
        let style = self.style(get(fields, "styleIdForStrokeFill"))?;
        apply_stroke(fields, style.as_deref());
        let style = self.style(get(fields, "styleIdForEffect"))?;
        apply_effect(fields, style.as_deref());
        let style = self.style(get(fields, "styleIdForGrid"))?;
        apply_grid(fields, style.as_deref());
        let style = self.style(get(fields, "styleIdForText"))?;
        apply_text(fields, style.as_deref());
        Ok(())
    }

    fn resolve_styles(&self, node: &mut Value) -> Result<(), E> {
        self.apply_style_refs(node)?;
        let ranges = list(opt(get(node, "textData"), "styleOverrideTable")).len();
        for at in 0..ranges {
            let style = {
                let range = &list(opt(get(node, "textData"), "styleOverrideTable"))[at];
                self.style(get(range, "styleIdForFill"))?
            };
            if let Some(range) = get_mut(node, "textData")
                .and_then(|t| get_mut(t, "styleOverrideTable"))
                .and_then(|t| list_mut(Some(t)).get_mut(at))
            {
                apply_fill(range, style.as_deref());
            }
        }
        let overrides = list(opt(get(node, "symbolData"), "symbolOverrides")).len();
        for at in 0..overrides {
            if let Some(over) = get_mut(node, "symbolData")
                .and_then(|d| get_mut(d, "symbolOverrides"))
                .and_then(|o| list_mut(Some(o)).get_mut(at))
            {
                // The override is a part of `node`: resolve it on a copy and put it back.
                let mut copy = over.clone();
                self.resolve_styles(&mut copy)?;
                *over = copy;
            }
        }
        Ok(())
    }

    /// `documentFacts(...).pages`.
    fn pages(&self) -> Result<Vec<Page>, E> {
        let mut canvases: Vec<Arc<Value>> = self
            .heads
            .iter()
            .filter(|head| head.kind.as_deref() == Some("CANVAS"))
            .map(Head::value)
            .collect::<Result<_, E>>()?;
        canvases.sort_by(|a, b| compare_positions(position_of(a), position_of(b)));
        canvases
            .iter()
            .map(|page| {
                let Some(guid) = get(page, "guid").filter(|g| truthy(Some(g))) else {
                    return error("Page has no GUID");
                };
                Ok(Page {
                    id: guid_string(guid),
                    name: str_of(get(page, "name")).unwrap_or("").to_owned(),
                    position: str_of(opt(get(page, "parentIndex"), "position")).map(str::to_owned),
                    internal_only: is_internal_only(page),
                })
            })
            .collect()
    }

    fn on_internal_canvas(&self, position: usize) -> bool {
        let mut current = Some(position);
        let mut seen = HashSet::new();
        while let Some(at) = current {
            let head = &self.heads[at];
            if head.kind.as_deref() == Some("CANVAS") {
                return head.internal_only;
            }
            let Some(parent) = head.parent.as_deref() else {
                return false;
            };
            if !seen.insert(parent) {
                return false;
            }
            current = self.ids.get(parent).copied();
        }
        false
    }

    /// `collectSceneDependencies(changes, pageIds, index, whole, facts)`.
    fn collect(&self, page_ids: Option<&[String]>, scope: &Scope) -> Result<Closure, E> {
        let mut closure = Closure::default();
        if let Some(page_ids) = page_ids {
            for id in page_ids {
                let is_page = self
                    .ids
                    .get(id)
                    .is_some_and(|at| self.heads[*at].kind.as_deref() == Some("CANVAS"));
                if !is_page {
                    return error(format!("Unknown page {id}"));
                }
            }
        }
        let mut component_references = HashSet::new();
        let mut slot_content_references = HashSet::new();
        let mut looked_at: HashSet<String> = HashSet::new();
        let mut pending: Vec<String> = Vec::new();
        for head in &self.heads {
            if head.kind.as_deref() != Some("CANVAS") {
                continue;
            }
            let id = head.id.as_deref();
            let selected = match page_ids {
                Some(ids) => ids.iter().any(|page| page == id.unwrap_or_default()),
                None => !head.internal_only,
            };
            if selected && let Some(id) = id {
                pending.push(id.to_owned());
            }
        }
        while let Some(id) = pending.pop() {
            if closure.content_ids.has(&id) {
                continue;
            }
            let Some(&position) = self.ids.get(&id) else {
                if component_references.contains(&id) {
                    closure.missing_component_ids.add(id);
                } else if slot_content_references.contains(&id) {
                    closure.missing_slot_content_ids.add(id);
                } else {
                    closure.missing_ids.add(id);
                }
                continue;
            };
            closure.content_ids.add(id.clone());
            let record = self.whole(position, scope)?;
            let mut external = Vec::new();
            let components = component_dependencies(&record, &self.resolver, &mut external);
            for key in external {
                closure.external_preferred_keys.add(key);
            }
            component_references.extend(components.iter().cloned());
            let slot_content = slot_content_dependencies(&record);
            slot_content_references.extend(slot_content.iter().cloned());
            let mut next: Vec<String> = self.children.get(&id).map_or_else(Vec::new, |c| {
                c.iter()
                    .filter_map(|at| self.heads[*at].id.as_deref().map(str::to_owned))
                    .collect()
            });
            next.extend(self.set_variants(position, &mut looked_at, scope)?);
            next.extend(style_dependencies(&record, &self.resolver, &self.ids));
            next.extend(components);
            next.extend(slot_content);
            pending.extend(next);
        }
        // Ownership chains above content, stopping where an earlier chain already continues.
        for id in closure.content_ids.items.clone() {
            let mut visited = HashSet::from([id.clone()]);
            let mut parent = self
                .ids
                .get(&id)
                .and_then(|at| self.heads[*at].parent.as_deref().map(str::to_owned));
            while let Some(parent_id) = parent {
                if !visited.insert(parent_id.clone()) {
                    return error(format!("Cyclic source hierarchy at {parent_id}"));
                }
                if closure.ancestor_ids.has(&parent_id) {
                    break;
                }
                closure.ancestor_ids.add(parent_id.clone());
                match self.ids.get(&parent_id) {
                    None => {
                        closure.missing_ids.add(parent_id);
                        break;
                    }
                    Some(at) => parent = self.heads[*at].parent.as_deref().map(str::to_owned),
                }
            }
        }
        Ok(closure)
    }

    /// The other variants of a variant's set, once per set.
    fn set_variants(
        &self,
        position: usize,
        looked_at: &mut HashSet<String>,
        scope: &Scope,
    ) -> Result<Vec<String>, E> {
        let head = &self.heads[position];
        let parent_id = if head.kind.as_deref() == Some("SYMBOL") {
            head.parent.as_deref().map(str::to_owned)
        } else {
            None
        };
        let Some(parent_id) = parent_id else {
            return Ok(Vec::new());
        };
        if !looked_at.insert(parent_id.clone()) {
            return Ok(Vec::new());
        }
        let Some(&parent) = self.ids.get(&parent_id) else {
            return Ok(Vec::new());
        };
        if self.on_internal_canvas(parent) {
            return Ok(Vec::new());
        }
        let whole = self.whole(parent, scope)?;
        if !is_component_set_record(&whole) {
            return Ok(Vec::new());
        }
        Ok(self
            .children
            .get(&parent_id)
            .map_or_else(Vec::new, |siblings| {
                siblings
                    .iter()
                    .map(|at| &self.heads[*at])
                    .filter(|head| head.kind.as_deref() == Some("SYMBOL"))
                    .filter_map(|head| head.id.as_deref().map(str::to_owned))
                    .collect()
            }))
    }

    fn owner_page(&self, id: &str) -> Result<String, E> {
        let mut visited = HashSet::new();
        let mut current = Some(id.to_owned());
        while let Some(at) = current {
            if !visited.insert(at.clone()) {
                return error(format!("Cyclic source hierarchy at {at}"));
            }
            let Some(&position) = self.ids.get(&at) else {
                return error(format!("Missing source ancestor {at}"));
            };
            let source = &self.heads[position];
            if source.kind.as_deref() == Some("CANVAS") {
                return Ok(at);
            }
            current = source.parent.as_deref().map(str::to_owned);
        }
        error(format!("Component {id} has no source page"))
    }
}

struct Plan<'a> {
    ordered: Vec<Construction>,
    complete: HashSet<String>,
    pending: HashSet<String>,
    page_components: HashMap<String, (usize, usize)>,
    is_built: &'a dyn Fn(&str) -> bool,
    options: &'a Options,
    sink: &'a mut Sink,
}

fn index_page_components(
    trees: &[Tree],
    tree: usize,
    node: usize,
    found: &mut HashMap<String, (usize, usize)>,
) {
    let current = &trees[tree].arena.nodes[node];
    if current.main_component_id.is_some() {
        return;
    }
    if str_of(current.properties.get("type")) == Some("SYMBOL") {
        found.insert(current.source_id.clone(), (tree, node));
    }
    for child in &current.children {
        index_page_components(trees, tree, *child, found);
    }
}

/// `inheritFromAncestors(node, ancestors)`: each property definition that names a parent
/// definition completed from the nearest ancestor holding it.
pub fn inherit_from_ancestors(node: &mut Value, ancestors: &[Arc<Value>]) -> Result<(), E> {
    let Some(Value::Array(definitions)) = get(node, "componentPropDefs") else {
        return Ok(());
    };
    let mut result = Vec::with_capacity(definitions.len());
    'definitions: for definition in definitions {
        let Some(parent) = get(definition, "parentPropDefId").filter(|p| truthy(Some(p))) else {
            result.push(definition.clone());
            continue;
        };
        let id = guid_string(parent);
        for ancestor in ancestors {
            let matches: Vec<&Value> = list(get(ancestor, "componentPropDefs"))
                .iter()
                .filter(|candidate| {
                    get(candidate, "id")
                        .filter(|g| truthy(Some(g)))
                        .is_some_and(|g| guid_string(g) == id)
                })
                .collect();
            if matches.len() > 1 {
                return error(format!("Ambiguous parent property {id}"));
            }
            if let Some(found) = matches.first() {
                let mut merged: Map<String, Value> = spread(Some(found));
                assign(&mut merged, &spread(Some(definition)));
                result.push(Value::Object(merged));
                continue 'definitions;
            }
        }
        result.push(definition.clone());
    }
    set(node, "componentPropDefs", Value::Array(result));
    Ok(())
}

/// The ids a reader's references are looked up by, for tests.
pub fn reference_fields() -> [&'static str; 5] {
    STYLE_REFERENCE_FIELDS
}

/// `resolveReference` of the document's resources, for a reference record.
pub fn resolve(reader: &Reader, reference: &Value) -> Option<String> {
    resolve_reference(&reader.core.resolver, reference)
}

/// An `OrderedSet` of ids, as the closure reports them.
pub fn ids(set: &OrderedSet) -> &[String] {
    &set.items
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A header kept as text answers as the record itself does.
    #[test]
    fn a_header_reads_back_as_it_was() {
        let mut deep = json!(1.5);
        for _ in 0..200 {
            deep = json!([deep]);
        }
        for record in [
            json!({
                "guid": { "sessionID": 4_294_967_295_u32, "localID": 7 },
                "parentIndex": { "guid": { "sessionID": 0, "localID": 1 }, "position": "~!\"\u{e9}" },
                "type": "SYMBOL",
                "version": 0.1_f32,
                "styleType": "FILL",
                "name": { "$num": "-0" },
            }),
            json!({ "type": "VARIABLE", "name": deep }),
            json!({ "guid": null, "styleType": { "$undefined": true } }),
        ] {
            let record = Arc::new(record);
            let mut kinds = HashSet::new();
            let whole = Head::new(Arc::clone(&record), true, &mut kinds);
            let text = Head::new(Arc::clone(&record), false, &mut kinds);
            let read = text.value().expect("the header");
            assert_eq!(read.to_string(), record.to_string());
            assert_eq!(read, record);
            assert_eq!(text.internal_only, whole.internal_only);
            assert_eq!(text.id, whole.id);
            assert_eq!(text.parent, whole.parent);
            assert_eq!(text.kind, whole.kind);
            assert_eq!(text.style, whole.style);
            assert_eq!(text.id, id_of(&record).map(Box::from));
            assert_eq!(text.parent, parent_id_of(&record).map(Box::from));
        }
    }
}
