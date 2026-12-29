//! Port of the occurrence interpreter of `packages/fig/src/instance-overrides/interpret.ts` with
//! its `occurrence/`, `scale/`, `style/` and `bindings/` modules.
//!
//! Figma's instance model reduces to three things: an instance expands its component's subtree;
//! owners contribute layers, each a partial record at a path relative to that owner; and the
//! outermost owner wins where layers overlap. Records are marker JSON (`serde_json::Value`);
//! occurrences live in an arena and are told apart by index, where TS uses object identity.
//! Only well-typed Kiwi records are covered.

pub mod bind;
pub mod closure;
pub mod index;
mod names;
pub mod occ;
pub mod props;
pub mod scale;
pub mod style;
pub mod val;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use serde_json::Value;

use fig_import::variable::merge_variable_consumption_maps;

use bind::{
    Binding, bind_source_properties, component_bindings, declare_variable_binding_units,
    instance_bindings,
};
use index::{Load, SourceIndex, id_of, is_active_record, record_matches};
use occ::{Arena, BClaim, Late, Node, PClaim};
use props::Props;
use scale::uniform_scale_of;
use val::{Obj, get, guid_string, is_undef, opt, same_guid, set, spread, str_of, truthy, undef};

/// A thrown error: `SegmentError` and `InstancePathError` carry their data.
#[derive(Debug)]
pub enum E {
    /// The full text, `Name: message`.
    Err(String),
    Seg(usize, Value),
    Path(Obj, String),
}

impl E {
    pub fn text(self) -> String {
        match self {
            E::Err(s) => s,
            E::Seg(count, guid) => format!(
                "SegmentError: Expected one instance-path target for {}; found {count}",
                guid_string(&guid)
            ),
            E::Path(_, message) => format!("InstancePathError: {message}"),
        }
    }
}

impl From<String> for E {
    fn from(s: String) -> E {
        E::Err(fig_import::rec::thrown(s))
    }
}

fn err<T>(message: impl AsRef<str>) -> Result<T, E> {
    Err(E::Err(format!("Error: {}", message.as_ref())))
}

/// `InterpretInstanceOptions`: which callbacks the caller supplied.
#[derive(Clone, Default)]
pub struct Options {
    pub derived_bounds: bool,
    pub on_unresolved_property: bool,
    pub on_unresolved_assignment: bool,
    pub on_missing_component: bool,
    pub on_missing_slot_content: bool,
}

/// What the callbacks received.
#[derive(Default)]
pub struct Sink {
    pub unresolved_property: Vec<Value>,
    pub unresolved_assignment: Vec<Value>,
    pub missing_component: Vec<Value>,
    pub missing_slot_content: Vec<Value>,
    pub progress: usize,
    /// Which list each report went to, in call order across the lists.
    pub calls: Vec<Call>,
}

/// The callback a report went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    UnresolvedProperty,
    UnresolvedAssignment,
    MissingComponent,
    MissingSlotContent,
}

pub struct Tree {
    pub arena: Arena,
    pub root: usize,
}

/// `createOccurrenceInterpreter(changes)`: one source index per document.
pub struct Interpreter {
    pub index: SourceIndex,
}

impl Interpreter {
    pub fn new(changes: &[Value]) -> Result<Interpreter, E> {
        let active = changes
            .iter()
            .filter(|c| is_active_record(c))
            .map(|c| Arc::new(c.clone()));
        Ok(Interpreter {
            index: SourceIndex::create(active, None)?,
        })
    }

    /// The same over live records that are shared instead of copied; with `load` they are headers
    /// (see [`SourceIndex::create`]).
    pub fn over(
        records: impl IntoIterator<Item = Arc<Value>>,
        load: Option<Load>,
    ) -> Result<Interpreter, E> {
        Ok(Interpreter {
            index: SourceIndex::create(records, load)?,
        })
    }

    /// `interpretRoot(index, id, expectedType, options)`.
    pub fn root(
        &self,
        id: &str,
        expected: &str,
        options: &Options,
        sink: &mut Sink,
    ) -> Result<Tree, E> {
        let mut run = Run {
            index: &self.index,
            options,
            sink,
            arena: Arena::default(),
            expanding: HashSet::new(),
            assigned: HashMap::new(),
            replaced: HashMap::new(),
        };
        let found = self.index.source(id);
        if let Some(error) = self.index.failure() {
            return Err(error);
        }
        if str_of(found.and_then(|r| get(r, "type"))) != Some(expected) {
            let kind = match expected {
                "INSTANCE" => "an instance",
                "SYMBOL" => "a component",
                _ => "a page",
            };
            return err(format!("Expected {kind} source"));
        }
        let root = run.expand(id, &[], &[], 0);
        // A record that could not be read ends the run, whatever came of its absence.
        if let Some(error) = self.index.failure() {
            return Err(error);
        }
        let root = root?;
        Ok(Tree {
            arena: run.arena,
            root,
        })
    }
}

#[derive(Clone)]
struct Owner {
    id: String,
    rank: i64,
    main: Rc<RefCell<Option<String>>>,
    unresolved: Rc<RefCell<Vec<Obj>>>,
}

#[derive(Clone)]
struct Boundary {
    replaced: Vec<Value>,
    path: Vec<Value>,
}

#[derive(Clone)]
struct Layer {
    owner: Owner,
    declared_path: Vec<Value>,
    path: Vec<Value>,
    swap: Option<Value>,
    assignments: Vec<Value>,
    boundary: Option<Boundary>,
}

struct PLayer {
    path: Vec<Value>,
    props: Props,
}

struct Group {
    assignments: Vec<Value>,
    rank: i64,
}

struct RootResolution {
    effective: Option<Value>,
    replaced: Vec<Value>,
    groups: Vec<Group>,
    descendant: Vec<Layer>,
}

struct Subtree {
    base: Option<usize>,
    children: Vec<usize>,
    dangling: bool,
}

/// What an occurrence is finished with: its record, that record as bound, and its component.
struct Placed<'a> {
    raw: &'a Arc<Value>,
    source: &'a Props,
    base: Option<usize>,
    /// Whether the saved derived records of its layers apply.
    derived: bool,
}

struct Bound {
    source: Props,
    claims: Vec<BClaim>,
    bound: HashMap<String, i64>,
    superseded: Vec<Value>,
    slot_content: Option<String>,
}

const UNINHERITED_COMPONENT_FIELDS: [&str; 14] = [
    "componentKey",
    "sourceLibraryKey",
    "publishID",
    "publishedVersion",
    "sharedSymbolVersion",
    "isSymbolPublishable",
    "variantPropSpecs",
    "componentPropDefs",
    "overrideKey",
    "stackChildAlignSelf",
    "stackChildPrimaryGrow",
    "stackPositioning",
    "horizontalConstraint",
    "verticalConstraint",
];

struct Run<'a> {
    index: &'a SourceIndex,
    options: &'a Options,
    sink: &'a mut Sink,
    arena: Arena,
    expanding: HashSet<String>,
    /// Fields set by an owner's assignment, by the rank of that owner.
    assigned: HashMap<usize, HashMap<String, i64>>,
    /// Components an occurrence expanded before an outer decision replaced them.
    replaced: HashMap<usize, Vec<Value>>,
}

/// `assignedSlotContent(value)`: the content frame a slot value names, unless it is the default.
pub fn assigned_slot_content(value: Option<&Value>) -> Option<&Value> {
    let guid = opt(opt(value, "slotContentIdValue"), "guid").filter(|g| truthy(Some(g)))?;
    if val::is_unset(guid) {
        None
    } else {
        Some(guid)
    }
}

fn path_error(
    owner_id: &str,
    main: &Option<String>,
    path: &[Value],
    count: usize,
    guid: &Value,
    target_absent: bool,
) -> E {
    let mut d = Obj::new();
    d.insert("ownerId".into(), Value::String(owner_id.to_owned()));
    d.insert(
        "mainComponentId".into(),
        main.clone().map_or(Value::Null, Value::String),
    );
    d.insert("path".into(), Value::Array(path.to_vec()));
    d.insert(
        "reason".into(),
        Value::String(
            if count == 0 {
                "missing-target"
            } else {
                "ambiguous-target"
            }
            .to_owned(),
        ),
    );
    d.insert("missingGuid".into(), guid.clone());
    if count == 0 {
        d.insert("targetAbsent".into(), Value::Bool(target_absent));
    }
    let listed: Vec<String> = path.iter().map(guid_string).collect();
    let message = format!(
        "Override declared by {owner_id}, path [{}]: Expected one instance-path target for {}; found {count}",
        listed.join(", "),
        guid_string(guid)
    );
    E::Path(d, message)
}

fn component_keys(index: &SourceIndex, guid: Option<&Value>) -> Vec<Value> {
    let Some(guid) = guid else { return Vec::new() };
    let key = val::read_override_key(
        index
            .source(&guid_string(guid))
            .and_then(|r| get(r, "overrideKey")),
    );
    match key {
        Some(key) => vec![guid.clone(), key],
        None => vec![guid.clone()],
    }
}

impl Run<'_> {
    /// Tells the caller's callback, unless a record that could not be read ends the run.
    fn report(&mut self, call: Call, diagnostic: Obj) {
        if self.index.has_failed() {
            return;
        }
        let list = match call {
            Call::UnresolvedProperty => &mut self.sink.unresolved_property,
            Call::UnresolvedAssignment => &mut self.sink.unresolved_assignment,
            Call::MissingComponent => &mut self.sink.missing_component,
            Call::MissingSlotContent => &mut self.sink.missing_slot_content,
        };
        list.push(Value::Object(diagnostic));
        self.sink.calls.push(call);
    }

    fn is_stale_layer(&self, layer: &Layer) -> bool {
        layer.boundary.as_ref().is_some_and(|b| {
            b.replaced
                .iter()
                .any(|c| self.index.resolves_in_source_component(c, &b.path))
        })
    }

    /// `unresolvedStructural(layer, cause)`.
    fn unresolved_structural(
        &mut self,
        layer: &Layer,
        count: usize,
        guid: &Value,
    ) -> Result<(), E> {
        if count == 0 && self.is_stale_layer(layer) {
            return Ok(());
        }
        let absent = !self.index.has(&guid_string(guid));
        let error = path_error(
            &layer.owner.id,
            &layer.owner.main.borrow(),
            &layer.declared_path,
            count,
            guid,
            absent,
        );
        if count != 0 || !self.options.on_unresolved_assignment {
            return Err(error);
        }
        let E::Path(mut diagnostic, _) = error else {
            return Ok(());
        };
        diagnostic.insert(
            "assignments".into(),
            Value::Array(layer.assignments.clone()),
        );
        layer.owner.unresolved.borrow_mut().push(diagnostic);
        Ok(())
    }

    /// `routeToChildren(id, layers)`: layers to the direct child whose static subtree holds
    /// their first segment.
    fn route_to_children(
        &mut self,
        id: &str,
        layers: &[Layer],
    ) -> Result<HashMap<String, Vec<Layer>>, E> {
        let mut routed: HashMap<String, Vec<Layer>> = HashMap::new();
        for layer in layers {
            let Some(segment) = layer.path.first() else {
                return err("Cannot read properties of undefined (reading 'sessionID')");
            };
            let (count, found) = self.index.find_static_segment(id, segment);
            let Some((_, top_child)) = found else {
                self.unresolved_structural(layer, count, segment)?;
                continue;
            };
            let direct = self
                .index
                .source(&top_child)
                .is_some_and(|r| record_matches(r, segment));
            let mut next = layer.clone();
            if direct {
                next.path = layer.path[1..].to_vec();
            }
            routed.entry(top_child).or_default().push(next);
        }
        Ok(routed)
    }

    /// `bindingHistory(raw, effective, superseded)`.
    fn binding_history(raw: &Value, effective: Option<&Value>, superseded: &[Value]) -> Vec<Value> {
        let original = opt(get(raw, "symbolData"), "symbolID").filter(|g| truthy(Some(g)));
        let Some(effective) = effective else {
            return Vec::new();
        };
        original
            .into_iter()
            .chain(superseded.iter())
            .filter(|c| !same_guid(Some(c), effective))
            .cloned()
            .collect()
    }

    /// `resolveRoot(raw, source, superseded, structural, rank)`.
    fn resolve_root(
        &self,
        raw: &Value,
        source: &Props,
        superseded: &[Value],
        structural: &[Layer],
        rank: i64,
    ) -> Result<RootResolution, E> {
        let mut effective = opt(source.at("symbolData"), "symbolID")
            .filter(|g| truthy(Some(g)))
            .cloned();
        let mut replaced = Self::binding_history(raw, effective.as_ref(), superseded);
        let original = opt(get(raw, "symbolData"), "symbolID").filter(|g| truthy(Some(g)));
        let mut keys = component_keys(self.index_ref(), original);
        keys.extend(component_keys(self.index_ref(), effective.as_ref()));
        let mut groups = vec![Group {
            assignments: val::list(source.at("componentPropAssignments")).to_vec(),
            rank,
        }];
        let mut descendant = Vec::new();
        for layer in structural {
            let is_key = |keys: &[Value], g: &Value| keys.iter().any(|k| same_guid(Some(k), g));
            let addresses_root = layer.path.is_empty() || is_key(&keys, &layer.path[0]);
            if !addresses_root || layer.path.len() > 1 {
                if addresses_root {
                    let mut l = layer.clone();
                    l.path = layer.path[1..].to_vec();
                    descendant.push(l);
                } else {
                    descendant.push(layer.clone());
                }
                continue;
            }
            if let Some(swap) = &layer.swap {
                let Some(current) = effective.clone() else {
                    return err("Swap target is not an instance");
                };
                if !same_guid(Some(&current), swap) {
                    replaced.push(current);
                }
                effective = Some(swap.clone());
                for key in component_keys(self.index_ref(), effective.as_ref()) {
                    if !is_key(&keys, &key) {
                        keys.push(key);
                    }
                }
            }
            if !layer.assignments.is_empty() {
                groups.push(Group {
                    assignments: layer.assignments.clone(),
                    rank: layer.owner.rank,
                });
            }
        }
        Ok(RootResolution {
            effective,
            replaced,
            groups,
            descendant,
        })
    }

    fn index_ref(&self) -> &SourceIndex {
        self.index
    }

    /// `bindRecord(raw, bindings)`.
    fn bind_record(
        &mut self,
        raw: &Value,
        props: &Props,
        bindings: &[Binding],
    ) -> Result<Bound, E> {
        let (source, claims) = bind_source_properties(props, bindings);
        let mut out = Vec::new();
        let mut bound = HashMap::new();
        let mut superseded = Vec::new();
        let mut slot_content: Option<String> = None;
        for (claim, binding) in claims {
            if binding.assignment
                && let Some(rank) = binding.rank
            {
                bound.insert(claim.field.to_owned(), rank);
            }
            if claim.field == "symbolData" {
                for value in &binding.superseded {
                    if let Some(g) = get(value, "guidValue").filter(|g| truthy(Some(g))) {
                        superseded.push(g.clone());
                    }
                }
            }
            if claim.field == "slotContent" {
                slot_content = assigned_slot_content(Some(&binding.value)).map(guid_string);
            }
            out.push(claim);
        }
        if let Some(content) = slot_content.clone()
            && !self.index.has(&content)
        {
            if !self.options.on_missing_slot_content {
                return err(format!("Missing slot content {content}"));
            }
            let mut d = Obj::new();
            d.insert(
                "slotId".into(),
                Value::String(id_of(raw).unwrap_or_default()),
            );
            d.insert("slotContentId".into(), Value::String(content));
            self.report(Call::MissingSlotContent, d);
            slot_content = None;
        }
        Ok(Bound {
            source,
            claims: out,
            bound,
            superseded,
            slot_content,
        })
    }

    /// `ownLayers(source, owner)`. Bindings leave the overrides of `raw` as they are.
    fn own_layers(raw: &Arc<Value>, source: &Props, owner: &Owner) -> (Vec<Layer>, Vec<PLayer>) {
        let mut structural = Vec::new();
        let mut claims = Vec::new();
        let symbol = opt(source.at("symbolData"), "symbolID").filter(|g| truthy(Some(g)));
        if str_of(source.at("type")) == Some("INSTANCE")
            && let (Some(symbol), Some(modes)) = (
                symbol,
                source
                    .at("variableModeBySetMap")
                    .filter(|m| truthy(Some(m))),
            )
        {
            let mut props = Props::default();
            props.set("variableModeBySetMap", modes.clone());
            claims.push(PLayer {
                path: vec![symbol.clone()],
                props,
            });
        }
        for at in 0..props::overrides(raw).len() {
            let mut props = Props::of_override(raw, at);
            let guid_path = props.take("guidPath");
            let swap = props.take("overriddenSymbolID");
            let assignments = props.take("componentPropAssignments");
            let path: Vec<Value> = val::list(
                guid_path
                    .as_ref()
                    .filter(|g| !is_undef(g))
                    .and_then(|g| get(g, "guids")),
            )
            .to_vec();
            if path.is_empty() {
                continue;
            }
            let assignments: Vec<Value> = val::list(assignments.as_ref()).to_vec();
            let swap = swap.filter(|s| !is_undef(s) && truthy(Some(s)));
            if swap.is_some() || !assignments.is_empty() {
                structural.push(Layer {
                    owner: owner.clone(),
                    declared_path: path.clone(),
                    path: path.clone(),
                    swap,
                    assignments,
                    boundary: None,
                });
            }
            if !props.is_empty() {
                claims.push(PLayer { path, props });
            }
        }
        (structural, claims)
    }

    /// `expand(id, bindings, layers, rank)`.
    fn expand(
        &mut self,
        id: &str,
        bindings: &[Binding],
        layers: &[Layer],
        rank: i64,
    ) -> Result<usize, E> {
        if self.expanding.contains(id) {
            return err(format!("Cyclic component expansion at {id}"));
        }
        self.sink.progress += 1;
        let index = self.index;
        let (Some(raw), Some(props)) = (index.source(id), index.props(id)) else {
            return err(format!("Missing source node {id}"));
        };
        let record = self.bind_record(raw, props, bindings)?;
        self.expanding.insert(id.to_owned());
        let result = self.expand_inner(id, raw, record, bindings, layers, rank);
        self.expanding.remove(id);
        result
    }

    fn expand_inner(
        &mut self,
        id: &str,
        raw: &Arc<Value>,
        record: Bound,
        bindings: &[Binding],
        layers: &[Layer],
        rank: i64,
    ) -> Result<usize, E> {
        let source = record.source.clone();
        let owner = Owner {
            id: id.to_owned(),
            rank,
            main: Rc::new(RefCell::new(None)),
            unresolved: Rc::new(RefCell::new(Vec::new())),
        };
        let (own_structural, own_claims) = Self::own_layers(raw, &source, &owner);
        let mut structural: Vec<Layer> = own_structural;
        structural.extend(layers.iter().cloned());
        structural.sort_by_key(|a| std::cmp::Reverse(a.owner.rank));
        let root = self.resolve_root(raw, &source, &record.superseded, &structural, rank)?;
        let subtree = if let Some(effective) = root.effective.clone() {
            self.expand_base(&owner, &root, &effective, rank)?
        } else if let Some(content) = &record.slot_content {
            self.expand_slot_content(content, &root.descendant, rank)?
        } else {
            self.expand_children(id, &source, bindings, &root.groups, &root.descendant, rank)?
        };
        let at =
            self.create_occurrence(id, raw, &source, &root, &subtree, record.claims.clone())?;
        if let Some(content) = &record.slot_content {
            let node = &mut self.arena.nodes[at];
            node.slot_content_id = Some(content.clone());
            node.mark(Late::SlotContentId);
        }
        self.assigned.insert(at, record.bound.clone());
        if subtree.base.is_some() && !root.replaced.is_empty() {
            self.replaced.insert(at, root.replaced.clone());
        }
        declare_variable_binding_units(
            &mut self.arena.nodes[at],
            &source.consumption(),
            uniform_scale_of(&source),
        )?;
        let claims: Vec<PLayer> = if subtree.dangling {
            own_claims
                .into_iter()
                .filter(|c| c.path.len() == 1 && self.arena.is_root_guid(at, &c.path[0]))
                .collect()
        } else {
            own_claims
        };
        let placed = Placed {
            raw,
            source: &source,
            base: subtree.base,
            derived: !subtree.dangling,
        };
        self.finish_occurrence(at, &placed, &claims, rank)?;
        let main = self.arena.nodes[at].main_component_id.clone();
        for diagnostic in owner.unresolved.borrow().iter() {
            let mut d = diagnostic.clone();
            d.insert(
                "mainComponentId".into(),
                main.clone().map_or(Value::Null, Value::String),
            );
            self.report(Call::UnresolvedAssignment, d);
        }
        Ok(at)
    }

    /// `expandBase`: the component expansion receives the assignments as its own root layers and
    /// the descendant layers unchanged.
    fn expand_base(
        &mut self,
        owner: &Owner,
        root: &RootResolution,
        effective: &Value,
        rank: i64,
    ) -> Result<Subtree, E> {
        let component_id = guid_string(effective);
        if !self.index.has(&component_id) {
            if !self.options.on_missing_component {
                return err(format!("Missing source node {component_id}"));
            }
            let mut d = Obj::new();
            d.insert("ownerId".into(), Value::String(owner.id.clone()));
            d.insert("componentId".into(), Value::String(component_id));
            self.report(Call::MissingComponent, d);
            return Ok(Subtree {
                base: None,
                children: Vec::new(),
                dangling: true,
            });
        }
        *owner.main.borrow_mut() = Some(self.index.terminal_component(&component_id));
        let crossing = root.descendant.iter().map(|layer| {
            if root.replaced.is_empty() {
                layer.clone()
            } else {
                let mut l = layer.clone();
                l.boundary = Some(Boundary {
                    replaced: root.replaced.clone(),
                    path: layer.path.clone(),
                });
                l
            }
        });
        let root_layers = root
            .groups
            .iter()
            .filter(|g| !g.assignments.is_empty())
            .map(|g| Layer {
                owner: Owner {
                    rank: g.rank,
                    ..owner.clone()
                },
                declared_path: Vec::new(),
                path: Vec::new(),
                swap: None,
                assignments: g.assignments.clone(),
                boundary: None,
            });
        let all: Vec<Layer> = root_layers.chain(crossing).collect();
        let base = self.expand(&component_id, &[], &all, rank + 1)?;
        Ok(Subtree {
            base: Some(base),
            children: self.arena.nodes[base].children.clone(),
            dangling: false,
        })
    }

    /// `expandChildren`: a component definition starts a binding scope.
    fn expand_children(
        &mut self,
        id: &str,
        source: &Props,
        bindings: &[Binding],
        groups: &[Group],
        descendant: &[Layer],
        rank: i64,
    ) -> Result<Subtree, E> {
        let scoped: Vec<Binding> = if str_of(source.at("type")) == Some("SYMBOL") {
            groups
                .iter()
                .fold(component_bindings(source), |result, group| {
                    instance_bindings(&result, &group.assignments, Some(group.rank))
                })
        } else {
            bindings.to_vec()
        };
        let routed = self.route_to_children(id, descendant)?;
        let mut expanded = Vec::new();
        for child_id in self.index.child_ids(id).to_vec() {
            let layers = routed.get(&child_id).cloned().unwrap_or_default();
            expanded.push(self.expand(&child_id, &scoped, &layers, rank + 1)?);
        }
        Ok(Subtree {
            base: None,
            children: expanded,
            dangling: false,
        })
    }

    /// `expandSlotContent`: component property bindings do not reach into a slot.
    fn expand_slot_content(
        &mut self,
        content_id: &str,
        descendant: &[Layer],
        rank: i64,
    ) -> Result<Subtree, E> {
        let routed = self.route_to_children(content_id, descendant)?;
        let mut expanded = Vec::new();
        for child_id in self.index.child_ids(content_id).to_vec() {
            let layers = routed.get(&child_id).cloned().unwrap_or_default();
            expanded.push(self.expand(&child_id, &[], &layers, rank + 1)?);
        }
        Ok(Subtree {
            base: None,
            children: expanded,
            dangling: false,
        })
    }

    fn names_missing_slot_content(&self, assignment: &Value) -> bool {
        assigned_slot_content(opt(get(assignment, "varValue"), "value"))
            .is_some_and(|c| !self.index.has(&guid_string(c)))
    }

    /// `defaultInstanceName(occurrence)`.
    fn default_instance_name(&self, properties: &Props, source_id: &str) -> Value {
        let name = || properties.get("name").cloned().unwrap_or_else(undef);
        let source = self.index.source(source_id);
        if str_of(source.and_then(|s| get(s, "type"))) == Some("INSTANCE") {
            return name();
        }
        let parent_guid =
            opt(source.and_then(|s| get(s, "parentIndex")), "guid").filter(|g| truthy(Some(g)));
        let parent = parent_guid.and_then(|g| self.index.source(&guid_string(g)));
        match parent {
            Some(p) if get(p, "isStateGroup") == Some(&Value::Bool(true)) => {
                get(p, "name").cloned().unwrap_or_else(undef)
            }
            _ => name(),
        }
    }

    /// `createOccurrence(...)`.
    fn create_occurrence(
        &mut self,
        id: &str,
        raw: &Value,
        source: &Props,
        root: &RootResolution,
        subtree: &Subtree,
        binding_claims: Vec<BClaim>,
    ) -> Result<usize, E> {
        let original = opt(get(raw, "symbolData"), "symbolID").filter(|g| truthy(Some(g)));
        let source_component_override_key = component_keys(self.index, original).get(1).cloned();
        let effective = root.effective.as_ref();
        let is_instance = str_of(source.at("type")) == Some("INSTANCE");
        let base = subtree.base;
        let swapped =
            base.is_some() && effective.is_some_and(|e| !same_guid(original, e)) && is_instance;
        let mut placed = source.clone();
        if swapped {
            placed.remove("fillPaints");
            placed.remove("styleIdForFill");
        }
        // The component's look carries over; its identity and its place in its own parent do not.
        let mut properties = base.map_or_else(Props::default, |b| {
            let mut inherited = self.arena.nodes[b].properties.clone();
            inherited.retain(|field| !UNINHERITED_COMPONENT_FIELDS.contains(&field));
            inherited
        });
        properties.assign(&placed);
        if let (Some(effective), Some(data)) = (
            effective,
            source.at("symbolData").filter(|d| truthy(Some(d))),
        ) && get(data, "symbolID") != Some(effective)
        {
            let mut next = spread(Some(data));
            set(&mut next, "symbolID", effective.clone());
            properties.set("symbolData", Value::Object(next));
        }
        let base_props = base.map_or_else(
            || Value::Object(Obj::new()),
            |b| self.arena.nodes[b].properties.consumption(),
        );
        let merged = merge_variable_consumption_maps(&base_props, &source.consumption())?;
        properties.assign_value(merged);
        let (main, main_key, claims, scales, has_own_name) = match base {
            None => (None, None, Vec::new(), Vec::new(), false),
            Some(b) => {
                let n = &self.arena.nodes[b];
                (
                    Some(
                        n.main_component_id
                            .clone()
                            .unwrap_or_else(|| n.source_id.clone()),
                    ),
                    n.main_component_override_key
                        .clone()
                        .or_else(|| n.override_key.clone()),
                    n.property_claims.clone(),
                    n.variable_binding_scales.clone(),
                    str_of(self.index.source(&n.source_id).and_then(|r| get(r, "type")))
                        == Some("INSTANCE")
                        && n.has_own_name,
                )
            }
        };
        if is_instance {
            let list: Vec<Value> = root
                .groups
                .iter()
                .flat_map(|g| g.assignments.iter())
                .filter(|a| !self.names_missing_slot_content(a))
                .cloned()
                .collect();
            properties.set("componentPropAssignments", Value::Array(list));
        }
        if let Some(b) = base
            && !root.replaced.is_empty()
            && !has_own_name
        {
            let n = &self.arena.nodes[b];
            let name = if n.default_instance_name.is_null() || is_undef(&n.default_instance_name) {
                n.properties.get("name").cloned().unwrap_or_else(undef)
            } else {
                n.default_instance_name.clone()
            };
            properties.set("name", name);
        }
        let default_name = self.default_instance_name(&properties, id);
        let mut node = Node {
            source_id: id.to_owned(),
            source_component_id: original.cloned(),
            source_component_override_key,
            main_component_id: main,
            main_component_override_key: main_key,
            property_claims: claims,
            variable_binding_scales: scales,
            has_own_name,
            binding_claims,
            override_key: val::read_override_key(source.at("overrideKey")),
            properties,
            children: subtree.children.clone(),
            default_instance_name: default_name,
            slot_content_id: None,
            layout_scale: None,
            derived_size: None,
            inherited_outline_scale: None,
            late: Vec::new(),
        };
        node.mark(Late::DefaultInstanceName);
        self.arena.nodes.push(node);
        Ok(self.arena.nodes.len() - 1)
    }

    /// `finishOccurrence(...)`: this owner's property layers, then its placed geometry and caches.
    fn finish_occurrence(
        &mut self,
        at: usize,
        placed: &Placed<'_>,
        claims: &[PLayer],
        rank: i64,
    ) -> Result<(), E> {
        let source = placed.source;
        self.apply_property_claims(at, rank, claims)?;
        self.arena.apply_instance_layout_scale(at, source)?;
        self.arena.apply_placed_constraints(at, placed.base, source);
        if str_of(source.at("type")) == Some("INSTANCE")
            && let Some(size) = source.at("size").filter(|s| truthy(Some(s)))
        {
            let node = &mut self.arena.nodes[at];
            node.properties.set("size", size.clone());
            node.derived_size = Some(size.clone());
            node.mark(Late::DerivedSize);
        }
        if placed.derived {
            self.apply_derived_bounds(at, placed.raw)?;
        }
        Ok(())
    }

    /// `isRemovedTarget(context, owner, path)`.
    fn is_removed_target(&self, owner: usize, path: &[Value]) -> bool {
        let mut current = owner;
        for (position, segment) in path.iter().enumerate() {
            let rest = &path[position..];
            if self.replaced.get(&current).is_some_and(|r| {
                r.iter()
                    .any(|c| self.index.resolves_in_source_component(c, rest))
            }) {
                return true;
            }
            if position == 0 && self.arena.is_root_guid(current, segment) {
                continue;
            }
            match self.arena.find_segment(current, segment) {
                (_, Some(found)) => current = found,
                _ => return false,
            }
        }
        false
    }

    /// `resolveClaimTarget(context, owner, path, report)`.
    fn resolve_claim_target(
        &mut self,
        owner: usize,
        path: &[Value],
        report: bool,
    ) -> Result<Option<usize>, E> {
        let (count, guid) = match self.arena.resolve_path(owner, path) {
            Ok(target) => return Ok(Some(target)),
            Err(cause) => cause,
        };
        let absent = !self.index.has(&guid_string(&guid));
        let n = &self.arena.nodes[owner];
        let error = path_error(
            &n.source_id,
            &n.main_component_id,
            path,
            count,
            &guid,
            absent,
        );
        if count == 0 && self.is_removed_target(owner, path) {
            return Ok(None);
        }
        // A saved effective bound can name a layer the expansion replaced.
        if !report
            && let Some(last) = path.last()
            && self.index.has(&guid_string(last))
        {
            return Ok(None);
        }
        if !self.options.on_unresolved_property {
            return Err(error);
        }
        if let E::Path(d, _) = error {
            self.report(Call::UnresolvedProperty, d);
        }
        Ok(None)
    }

    fn apply_property_claims(
        &mut self,
        owner: usize,
        rank: i64,
        claims: &[PLayer],
    ) -> Result<(), E> {
        for claim in claims {
            if let Some(target) = self.resolve_claim_target(owner, &claim.path, true)? {
                self.apply_property_claim(owner, rank, target, claim)?;
            }
        }
        Ok(())
    }

    /// `applyPropertyClaim(context, owner, ownerRank, target, layer)`.
    fn apply_property_claim(
        &mut self,
        owner: usize,
        owner_rank: i64,
        target: usize,
        layer: &PLayer,
    ) -> Result<(), E> {
        let bound = self.assigned.get(&target);
        // An outer owner's assignment supersedes this owner's explicit value for the same field.
        let mut retained = layer.props.clone();
        retained.retain(|field| {
            bound
                .and_then(|b| b.get(field))
                .is_none_or(|rank| *rank >= owner_rank)
        });
        let index = self.index;
        style::yield_to_inherited_text_style(&mut self.arena.nodes[target], &mut retained, index)?;
        if retained.is_empty() {
            return Ok(());
        }
        let node = &mut self.arena.nodes[target];
        let own_source = index.source(&node.source_id).map(|record| &**record);
        style::complete_cleared_style_claim(node, &mut retained, own_source);
        declare_variable_binding_units(node, &retained.consumption(), 1.0)?;
        style::invalidate_inherited_text_data(&mut node.properties, &retained);
        style::invalidate_inherited_plugin_data(&mut node.properties, &retained);
        let merged = merge_variable_consumption_maps(
            &node.properties.consumption(),
            &retained.consumption(),
        )?;
        node.properties.assign(&retained);
        node.properties.assign_value(merged);
        if retained.contains_key("name") {
            node.has_own_name = true;
        }
        let declared_by = self.arena.nodes[owner].source_id.clone();
        self.arena.nodes[owner]
            .property_claims
            .push(Rc::new(PClaim {
                declared_by,
                path: layer.path.clone(),
                properties: retained,
            }));
        Ok(())
    }

    /// `applyDerivedBounds(context, owner, source)`.
    fn apply_derived_bounds(&mut self, owner: usize, record: &Arc<Value>) -> Result<(), E> {
        if !self.options.derived_bounds {
            return Ok(());
        }
        for (at, entry) in props::derived(record).iter().enumerate() {
            let path: Vec<Value> = val::list(opt(get(entry, "guidPath"), "guids")).to_vec();
            if path.is_empty() {
                continue;
            }
            let Some(target) = self.resolve_claim_target(owner, &path, false)? else {
                continue;
            };
            if target == owner {
                continue;
            }
            self.arena.apply_derived_entry(target, record, at);
        }
        Ok(())
    }
}
