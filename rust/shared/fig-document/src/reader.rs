//! `createArchiveDocumentReader` and its scoped reader (`document/read.ts`), with
//! `inheritFromAncestors` (`property-inheritance.ts`), `collectSceneDependencies`
//! (`dependency-closure.ts`) and `planComponentConstruction` (`components.ts`).
//!
//! Records here are whole from the start; TS keeps headers and decodes a record when something
//! reads it. A record is prepared (bindings resolved, property definitions inherited, styles
//! applied) when first asked for, as TS does, so the same errors surface for the same reads.

use std::collections::{HashMap, HashSet};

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

fn is_resource(record: &Value) -> bool {
    matches!(
        str_of(get(record, "type")),
        Some("VARIABLE" | "VARIABLE_SET")
    )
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

pub struct Reader {
    originals: Vec<Value>,
    ids: HashMap<String, usize>,
    children: HashMap<String, Vec<usize>>,
    assets: HashMap<String, String>,
    normalizer: Normalizer,
    resolver: Resolver,
    kept: HashMap<usize, Value>,
    preparing: HashSet<usize>,
    source: Option<Interpreter>,
    pub binding_diagnostics: Vec<Diagnostic>,
}

impl Reader {
    /// Opens the live records of an archive: indexes them, and checks every record's bindings.
    pub fn open(records: Vec<Value>) -> Result<Reader, E> {
        let originals: Vec<Value> = records
            .into_iter()
            .filter(|r| str_of(get(r, "phase")) != Some("REMOVED"))
            .collect();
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
        let normalizer = Normalizer::new(&originals)?;
        let resolver = Resolver::new(&originals)?;
        let assets = asset_ids_by_key(&originals);
        let mut binding_diagnostics = Vec::new();
        for original in &originals {
            let mut record = original.clone();
            normalizer.normalize(&mut record, Some(&mut binding_diagnostics))?;
        }
        Ok(Reader {
            originals,
            ids,
            children,
            assets,
            normalizer,
            resolver,
            kept: HashMap::new(),
            preparing: HashSet::new(),
            source: None,
            binding_diagnostics,
        })
    }

    pub fn len(&self) -> usize {
        self.originals.len()
    }

    pub fn is_empty(&self) -> bool {
        self.originals.is_empty()
    }

    pub fn original(&self, position: usize) -> &Value {
        &self.originals[position]
    }

    pub fn position_of_id(&self, id: &str) -> Option<usize> {
        self.ids.get(id).copied()
    }

    /// `whole(header)` of the shared records: prepared once.
    pub fn whole(&mut self, position: usize) -> Result<Value, E> {
        if let Some(record) = self.kept.get(&position) {
            return Ok(record.clone());
        }
        let record = self.prepare(position)?;
        self.kept.insert(position, record.clone());
        Ok(record)
    }

    fn prepare(&mut self, position: usize) -> Result<Value, E> {
        if !self.preparing.insert(position) {
            return error("Cyclic component-property ancestry");
        }
        let result = self.prepare_record(position);
        self.preparing.remove(&position);
        result
    }

    fn prepare_record(&mut self, position: usize) -> Result<Value, E> {
        let mut record = self.originals[position].clone();
        self.normalizer.normalize(&mut record, None)?;
        let mut ancestors = Vec::new();
        let mut parent =
            parent_id_of(&self.originals[position]).and_then(|id| self.ids.get(&id).copied());
        while let Some(at) = parent {
            ancestors.push(self.whole(at)?);
            parent = parent_id_of(&self.originals[at]).and_then(|id| self.ids.get(&id).copied());
        }
        inherit_from_ancestors(&mut record, &ancestors)?;
        self.resolve_styles(&mut record)?;
        Ok(record)
    }

    /// The prepared style record a reference names; a record that is no style never matches.
    fn style(&mut self, reference: Option<&Value>) -> Result<Option<Value>, E> {
        let Some(id) = referenced_style_id(reference, &self.assets) else {
            return Ok(None);
        };
        let Some(&position) = self.ids.get(&id) else {
            return Ok(None);
        };
        if !truthy(get(&self.originals[position], "styleType")) {
            return Ok(None);
        }
        self.whole(position).map(Some)
    }

    fn apply_style_refs(&mut self, fields: &mut Value) -> Result<(), E> {
        let style = self.style(get(fields, "styleIdForFill"))?;
        apply_fill(fields, style.as_ref());
        let style = self.style(get(fields, "styleIdForStrokeFill"))?;
        apply_stroke(fields, style.as_ref());
        let style = self.style(get(fields, "styleIdForEffect"))?;
        apply_effect(fields, style.as_ref());
        let style = self.style(get(fields, "styleIdForGrid"))?;
        apply_grid(fields, style.as_ref());
        let style = self.style(get(fields, "styleIdForText"))?;
        apply_text(fields, style.as_ref());
        Ok(())
    }

    fn resolve_styles(&mut self, node: &mut Value) -> Result<(), E> {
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
                apply_fill(range, style.as_ref());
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
        let mut canvases: Vec<&Value> = self
            .originals
            .iter()
            .filter(|r| str_of(get(r, "type")) == Some("CANVAS"))
            .collect();
        canvases.sort_by(|a, b| compare_positions(position_of(a), position_of(b)));
        canvases
            .into_iter()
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
            let record = &self.originals[at];
            if str_of(get(record, "type")) == Some("CANVAS") {
                return is_internal_only(record);
            }
            let Some(parent) = parent_id_of(record) else {
                return false;
            };
            if !seen.insert(parent.clone()) {
                return false;
            }
            current = self.ids.get(&parent).copied();
        }
        false
    }

    /// `collectSceneDependencies(changes, pageIds, index, whole, facts)`.
    fn collect(&mut self, page_ids: Option<&[String]>) -> Result<Closure, E> {
        let mut closure = Closure::default();
        if let Some(page_ids) = page_ids {
            for id in page_ids {
                let is_page = self
                    .ids
                    .get(id)
                    .is_some_and(|at| str_of(get(&self.originals[*at], "type")) == Some("CANVAS"));
                if !is_page {
                    return error(format!("Unknown page {id}"));
                }
            }
        }
        let mut component_references = HashSet::new();
        let mut slot_content_references = HashSet::new();
        let mut looked_at: HashSet<String> = HashSet::new();
        let mut pending: Vec<String> = Vec::new();
        for record in &self.originals {
            if str_of(get(record, "type")) != Some("CANVAS") {
                continue;
            }
            let id = id_of(record);
            let selected = match page_ids {
                Some(ids) => ids.contains(&id.clone().unwrap_or_default()),
                None => !is_internal_only(record),
            };
            if selected && let Some(id) = id {
                pending.push(id);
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
            let record = self.whole(position)?;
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
                    .filter_map(|at| id_of(&self.originals[*at]))
                    .collect()
            });
            next.extend(self.set_variants(position, &mut looked_at)?);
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
                .and_then(|at| parent_id_of(&self.originals[*at]));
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
                    Some(at) => parent = parent_id_of(&self.originals[*at]),
                }
            }
        }
        Ok(closure)
    }

    /// The other variants of a variant's set, once per set.
    fn set_variants(
        &mut self,
        position: usize,
        looked_at: &mut HashSet<String>,
    ) -> Result<Vec<String>, E> {
        let node = &self.originals[position];
        let parent_id = if str_of(get(node, "type")) == Some("SYMBOL") {
            parent_id_of(node)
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
        let whole = self.whole(parent)?;
        if !is_component_set_record(&whole) {
            return Ok(Vec::new());
        }
        Ok(self
            .children
            .get(&parent_id)
            .map_or_else(Vec::new, |siblings| {
                siblings
                    .iter()
                    .filter(|at| str_of(get(&self.originals[**at], "type")) == Some("SYMBOL"))
                    .filter_map(|at| id_of(&self.originals[*at]))
                    .collect()
            }))
    }

    /// `createScopedReader(shared, pageIds)` without the lazy getters: the closure, the scene
    /// records and the interpreter over them.
    pub fn scope(&mut self, page_ids: Option<&[String]>) -> Result<Scoped, E> {
        let pages = self.pages()?;
        let known_pages: HashSet<String> = self
            .originals
            .iter()
            .filter(|r| str_of(get(r, "type")) == Some("CANVAS"))
            .filter_map(id_of)
            .collect();
        let closure = self.collect(page_ids)?;
        if !closure.missing_ids.is_empty() {
            return error(format!(
                "Missing reachable sources: {}",
                closure.missing_ids.items.join(", ")
            ));
        }
        let mut scene = Vec::new();
        let mut scene_records = Vec::new();
        for position in 0..self.originals.len() {
            let record = &self.originals[position];
            if is_resource(record) {
                continue;
            }
            if str_of(get(record, "type")) != Some("CANVAS") {
                let in_scene = id_of(record).is_some_and(|id| {
                    closure.content_ids.has(&id) || closure.ancestor_ids.has(&id)
                });
                if !in_scene {
                    continue;
                }
            }
            scene.push(position);
            scene_records.push(self.whole(position)?);
        }
        let interpreter = Interpreter::new(&scene_records)?;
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

    /// `sourceInterpreter.component(id)`: over every record but the resources.
    fn read_component(&mut self, id: &str, options: &Options, sink: &mut Sink) -> Result<Tree, E> {
        if self.source.is_none() {
            let mut records = Vec::new();
            for position in 0..self.originals.len() {
                if !is_resource(&self.originals[position]) {
                    records.push(self.whole(position)?);
                }
            }
            self.source = Some(Interpreter::new(&records)?);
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
        let source = self.ids.get(id).map(|at| &self.originals[*at]);
        let Some(parent) = source
            .and_then(|s| opt(get(s, "parentIndex"), "guid"))
            .filter(|g| truthy(Some(g)))
            .map(guid_string)
        else {
            return error(format!("Missing component parent {id}"));
        };
        let page = self.owner_page(id)?;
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
            let source = &self.originals[position];
            if str_of(get(source, "type")) == Some("CANVAS") {
                return Ok(at);
            }
            current = parent_id_of(source);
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
pub fn inherit_from_ancestors(node: &mut Value, ancestors: &[Value]) -> Result<(), E> {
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
    resolve_reference(&reader.resolver, reference)
}

/// An `OrderedSet` of ids, as the closure reports them.
pub fn ids(set: &OrderedSet) -> &[String] {
    &set.items
}
