//! The typed `SceneGraph` of ADR-028 (`graph.ts`, slice S1): the graph owns every table, changes
//! only through commands, reads through readers, and reports what it does as deliveries.
//!
//! - Nodes are the typed `SceneNode` of ADR-029, keyed by id in map order (a replaced id keeps its
//!   slot); the instance index, connector set, stale absolute-position cache, scope depths,
//!   layout-write buffer, pending source marks and event buffers are private.
//! - Every listener call of the TS graph is one [`Delivery`], handed to the sink in TS order with
//!   the scope flags true at that moment. The default sink is a journal the caller drains
//!   ([`Graph::drain`]); a sink may fail, as a throwing TS listener does, and the command then
//!   stops where the TS method would.
//! - Ids come from an injected generator. Errors are the TS error text, `Name: message`.

pub mod agent_notes;
pub mod assign;
pub mod behaviours;
pub mod checkpoint;
pub mod color;
pub mod comments;
pub mod components;
pub mod connectors;
pub mod coordinate;
pub mod css;
pub mod defaults;
pub mod design_memory;
pub mod draw_order;
pub mod extra;
pub mod fields;
pub mod figjam;
pub mod geometry;
pub mod group_bounds;
pub mod guides;
pub mod hit_test;
pub mod icons;
pub mod images;
pub mod instances;
mod layers;
pub mod layout;
pub mod mutation_impact;
pub mod node_events;
pub mod plugin_data;
pub mod polygon;
pub mod preview_capture;
pub mod reading_copy;
pub mod resize;
pub mod rules;
pub mod scaling;
pub mod script;
pub mod shape_with_text;
pub mod shared_styles;
pub mod slots;
pub mod snap;
pub mod statuses;
pub mod sticky;
pub mod token_sources;
pub mod transfer;
pub mod undo;
pub mod uuid;
pub mod values;
pub mod variables;
pub mod variations;

pub use layers::Layers;
pub use node_events::{NodeEventHandlers, NodeEventSubscription};

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};

use self::coordinate::{local_transform_from_world, node_local_matrix};
use self::defaults::{CONTAINER_TYPES, create_default_node, default_node_with};
use self::fields::{PatchExt, assign, get, remove, to_patch, undefined_field};
use self::images::Images;
use self::rules as r;
use self::values::{num, same_value, strict_eq};
use crate::matrix::{self, IDENTITY, Mat3};
use crate::types::{Field, JsString, NodeField, NodePatch, SceneNode, Slot};

pub type GraphResult<T> = Result<T, String>;

/// An id generator; it sees the graph, as a TS closure over it would.
pub type IdGen = Rc<RefCell<dyn FnMut(&Graph) -> String>>;

/// The scope getters true at a delivery (`isApplyingLayout`, ...).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flags {
    pub layout: bool,
    pub derived_layout: bool,
    pub imported_state: bool,
    pub component_derived: bool,
    pub source_metadata: bool,
}

/// A `parentId` as the node held it: absent, `undefined`, `null` or an id.
pub type ParentArg = Field<Option<JsString>>;

/// A node event (`node:created`, ...), as `onNodeEvents` handlers receive it.
#[derive(Clone, Debug)]
pub enum NodeEvent {
    Created(Arc<SceneNode>),
    Updated(JsString, NodePatch),
    PreviewUpdated(JsString, NodePatch),
    Deleted(JsString, ParentArg),
    Reparented(JsString, ParentArg, JsString),
    Reordered(JsString, JsString, f64, ParentArg),
}

/// One listener call of the TS graph.
#[derive(Clone, Debug)]
pub enum Delivery {
    /// A node event to every `onNodeEvents` handler.
    Node(NodeEvent),
    /// `observer.before(node)` for the change observer `observer`.
    Before { observer: u64, node: Arc<SceneNode> },
    /// `observer.created(node)`.
    ObserverCreated { observer: u64, id: Field<JsString> },
    /// `observer.beforeVariables()`.
    BeforeVariables { observer: u64 },
    /// A `runPreviewUpdates` observer, before a preview applies `changes`.
    PreviewBefore {
        id: Field<JsString>,
        changes: NodePatch,
    },
}

pub type Sink = Box<dyn FnMut(&Delivery, Flags) -> Result<(), String>>;

/// A node event held by `withBufferedEvents`; a created node is read when it is published.
enum Pending {
    Created(JsString, Option<Arc<SceneNode>>),
    Event(NodeEvent),
}

#[derive(Default)]
struct Depths {
    preview: u32,
    source_metadata: u32,
    imported_state: u32,
    layout: u32,
    derived_layout: u32,
    component_derived: u32,
}

/// `LayoutWrites` (layout/writes.ts): per layer, values before the first write, keys changed and
/// geometry keys an edit's layout wrote.
#[derive(Default)]
struct LayoutWrites {
    layers: IndexMap<JsString, LayerWrites>,
}

#[derive(Default)]
struct LayerWrites {
    before: Vec<(&'static str, Option<NodeField>)>,
    changed: Vec<&'static str>,
    edited: Vec<&'static str>,
}

const TRANSFORM_FIELDS: [&str; 5] = ["x", "y", "rotation", "flipX", "flipY"];
const LAYOUT_AFFECTING_KEYS: [&str; 36] = [
    "x",
    "y",
    "rotation",
    "flipX",
    "flipY",
    "width",
    "height",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisAlign",
    "counterAxisAlign",
    "counterAxisAlignContent",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "strokesIncludedInLayout",
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridColumnGap",
    "gridRowGap",
    "layoutPositioning",
    "layoutGrow",
    "layoutAlignSelf",
    "horizontalConstraint",
    "verticalConstraint",
    "gridPosition",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
];
/// `preview.ts`'s own layout keys.
const PREVIEW_LAYOUT_KEYS: [&str; 34] = [
    "x",
    "y",
    "width",
    "height",
    "rotation",
    "flipX",
    "flipY",
    "parentId",
    "childIds",
    "layoutMode",
    "layoutDirection",
    "layoutWrap",
    "primaryAxisSizing",
    "counterAxisSizing",
    "itemSpacing",
    "counterAxisSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "layoutGrow",
    "layoutAlignSelf",
    "layoutPositioning",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "visible",
    "text",
    "fontSize",
    "lineHeight",
    "letterSpacing",
    "styleRuns",
    "textAutoResize",
];
/// How deep `cloneSubtree` recursed in node 26 before its stack ran out, cloning a layer into its
/// own subtree through a parent cycle (S1-C finding 1). The depth depends on the JS engine's stack,
/// so this is the measured value, not a rule of the graph.
const CLONE_DEPTH_LIMIT: usize = 3654;
const SLICE_ERROR: &str = "Error: Cannot add a layer to a slice: a slice is an export region.";

pub struct Graph {
    nodes: Layers,
    root_id: JsString,
    id_generator: IdGen,
    imported_id_generator: Option<IdGen>,
    abs_pos_cache: HashMap<JsString, (f64, f64)>,
    depths: Depths,
    preview_observers: Vec<preview_capture::PreviewObserver>,
    pending_source_marks: Vec<(JsString, JsString)>,
    change_observers: Vec<u64>,
    next_observer: u64,
    layout_writes: Option<LayoutWrites>,
    position_preview_version: f64,
    instance_index: IndexMap<JsString, IndexSet<JsString>>,
    connector_ids: IndexSet<JsString>,
    buffers: Vec<Vec<Pending>>,
    sink: Sink,
    journal: Rc<RefCell<Vec<(Delivery, Flags)>>>,
    /// Variables, collections, active modes and applied bound-paint colors (slice S3).
    vars: variables::Tables,
    /// The instance sync's per-graph state: components syncing, removed copies (slice S4).
    sync: instances::SyncState,
    /// `graph.images`: encoded image bytes by the hash fills name them with.
    pub images: Images,
    /// `graph.enabledLibraries`: the `EnabledLibraryBinding` values by library id.
    pub enabled_libraries: IndexMap<JsString, js_value::JsValue>,
    /// `onNodeEvents` subscriptions for plain Rust callers, in registration order.
    node_subscribers: node_events::Registry,
    /// The id of the next `onNodeEvents` subscription.
    next_subscriber: u64,
    /// `graph.annotationCategories`: the `AnnotationCategory` values by category id.
    pub annotation_categories: IndexMap<JsString, js_value::JsValue>,
    /// `graph.documentKind` (`graph.ts:78`).
    pub document_kind: JsString,
    /// `graph.documentColorSpace` (`graph.ts:77`).
    pub document_color_space: JsString,
    /// `graph.figKiwiVersion` (`graph.ts:74`).
    pub fig_kiwi_version: Option<f64>,
    /// `graph.figSchemaDeflated` (`graph.ts:76`).
    pub fig_schema_deflated: Option<Vec<u8>>,
    /// Monotonic object-identity tokens for checkpoint identity checks (`checkpoint.ts`).
    next_identity: u64,
    node_identities: HashMap<JsString, u64>,
    var_identities: HashMap<JsString, u64>,
    image_identities: HashMap<JsString, u64>,
    /// Internal `before` observers used by `EditCheckpoint` (do not emit script events).
    before_hooks: HashMap<u64, Rc<RefCell<IndexSet<JsString>>>>,
    /// Per layer, a token for the objects its fields hold: a layer written after
    /// `willChangeNode`, or restored from a deep copy, holds new ones (`checkpoint.ts` compares
    /// field values by reference).
    value_identities: HashMap<JsString, u64>,
    /// Per-graph scratch memory owned by another crate, dropped with the graph.
    extensions: RefCell<HashMap<TypeId, Box<dyn Any>>>,
    /// Layers whose layout inputs changed since a layout pass last applied them, or whose flow
    /// changed (created, deleted, reparented or reordered). Layout clears them as it lays out.
    layout_dirty: IndexSet<JsString>,
    /// Layers with a grid layout mode, scanned on first use and kept current from node events.
    grid_frames: RefCell<Option<IndexSet<JsString>>>,
    /// Whether a full-document layout pass has completed on this graph: its laid-out frames are
    /// stable, so a clean layout pass over them publishes nothing.
    layout_settled: bool,
}

fn kind_of(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

/// A truthy string id field.
fn truthy_id(field: &Field<Option<JsString>>) -> Option<&JsString> {
    match field {
        Field::Value(Some(id)) if !id.0.is_empty() => Some(id),
        _ => None,
    }
}

fn child_ids(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
}

fn child_ids_mut(node: &mut SceneNode) -> GraphResult<&mut Vec<JsString>> {
    match &mut node.child_ids {
        Field::Value(ids) => Ok(ids),
        _ => Err("TypeError: Cannot read properties of undefined (reading 'push')".into()),
    }
}

fn parent_is(node: &SceneNode, id: &JsString) -> bool {
    matches!(&node.parent_id, Field::Value(Some(parent)) if parent == id)
}

/// `Array.prototype.splice`'s start for `start` in a list of `len`.
fn splice_start(start: f64, len: usize) -> usize {
    let len_f = len as f64;
    if start.is_nan() {
        return 0;
    }
    let start = start.trunc();
    let at = if start < 0.0 {
        (len_f + start).max(0.0)
    } else {
        start.min(len_f)
    };
    at as usize
}

/// `Math.min(index, len)`, -0 included.
fn js_min(index: f64, len: usize) -> f64 {
    let len = len as f64;
    if index.is_nan() || index < len {
        index
    } else if index > len {
        len
    } else if index == 0.0 && (index.is_sign_negative()) {
        index
    } else {
        len
    }
}

impl Graph {
    /// `new SceneGraph(idGenerator)` with a journal sink: the root and its first page. The first
    /// page's creation is delivered like any later one.
    pub fn new(id_generator: IdGen) -> GraphResult<Self> {
        let journal = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&journal);
        let sink: Sink = Box::new(move |delivery, flags| {
            log.borrow_mut().push((delivery.clone(), flags));
            Ok(())
        });
        Self::with_sink(id_generator, sink, journal)
    }

    /// `new SceneGraph(idGenerator)` delivering each event to `sink` only, holding no journal:
    /// `drain` returns nothing, as TS's graph keeps no record of deliveries after listeners run.
    pub fn with_events_sink(id_generator: IdGen, sink: Sink) -> GraphResult<Self> {
        Self::with_sink(id_generator, sink, Rc::new(RefCell::new(Vec::new())))
    }

    /// `new SceneGraph(idGenerator)` delivering to `sink` (graph.ts:109).
    pub fn with_sink(
        id_generator: IdGen,
        sink: Sink,
        journal: Rc<RefCell<Vec<(Delivery, Flags)>>>,
    ) -> GraphResult<Self> {
        let root_id = JsString::from((id_generator.borrow_mut())(&Self::placeholder()).as_str());
        let overrides = NodePatch(vec![
            NodeField::Name(Slot::Value("Document".into())),
            NodeField::Width(Slot::Value(0.0)),
            NodeField::Height(Slot::Value(0.0)),
        ]);
        let root = create_default_node(root_id.clone(), "FRAME", &overrides)?;
        let root_key = root.id.value().cloned().unwrap_or_default();
        let mut graph = Graph {
            root_id: root_key.clone(),
            id_generator,
            sink,
            journal,
            ..Self::placeholder()
        };
        let root_id_token = graph.fresh_identity();
        graph
            .node_identities
            .insert(root_key.clone(), root_id_token);
        graph.nodes.insert(root_key, root);
        graph.add_page(&JsString::from("Page 1"))?;
        Ok(graph)
    }

    fn placeholder() -> Self {
        Graph {
            nodes: Layers::default(),
            root_id: JsString::default(),
            id_generator: Rc::new(RefCell::new(|_: &Graph| String::new())),
            imported_id_generator: None,
            abs_pos_cache: HashMap::new(),
            depths: Depths::default(),
            preview_observers: Vec::new(),
            pending_source_marks: Vec::new(),
            change_observers: Vec::new(),
            next_observer: 0,
            layout_writes: None,
            position_preview_version: 0.0,
            instance_index: IndexMap::new(),
            connector_ids: IndexSet::new(),
            buffers: Vec::new(),
            sink: Box::new(|_, _| Ok(())),
            journal: Rc::new(RefCell::new(Vec::new())),
            vars: variables::Tables::default(),
            sync: instances::SyncState::default(),
            images: Images::new(),
            enabled_libraries: IndexMap::new(),
            node_subscribers: Rc::new(RefCell::new(Vec::new())),
            next_subscriber: 0,
            annotation_categories: IndexMap::new(),
            document_kind: JsString::from("design"),
            document_color_space: JsString::from("srgb"),
            fig_kiwi_version: None,
            fig_schema_deflated: None,
            next_identity: 0,
            node_identities: HashMap::new(),
            var_identities: HashMap::new(),
            image_identities: HashMap::new(),
            before_hooks: HashMap::new(),
            value_identities: HashMap::new(),
            extensions: RefCell::new(HashMap::new()),
            layout_dirty: IndexSet::new(),
            grid_frames: RefCell::new(None),
            layout_settled: false,
        }
    }

    /// The deliveries the journal sink collected since the last call.
    pub fn drain(&mut self) -> Vec<(Delivery, Flags)> {
        std::mem::take(&mut *self.journal.borrow_mut())
    }

    /// Records a node event that may make layout inputs stale, unless layout itself wrote it.
    fn mark_layout_dirty(&mut self, event: &NodeEvent) {
        let mut ids: Vec<JsString> = Vec::new();
        match event {
            NodeEvent::Created(node) => {
                if let Some(id) = node.id.value() {
                    ids.push(id.clone());
                }
                if let Some(parent) = node.parent_id.value().and_then(|p| p.as_ref()) {
                    ids.push(parent.clone());
                }
            }
            NodeEvent::Updated(id, _) | NodeEvent::PreviewUpdated(id, _) => ids.push(id.clone()),
            NodeEvent::Deleted(_, parent) => {
                if let Some(parent) = parent.value().and_then(|p| p.as_ref()) {
                    ids.push(parent.clone());
                }
            }
            NodeEvent::Reparented(id, old, new) => {
                ids.push(id.clone());
                if let Some(old) = old.value().and_then(|p| p.as_ref()) {
                    ids.push(old.clone());
                }
                ids.push(new.clone());
            }
            NodeEvent::Reordered(_, parent, _, previous) => {
                ids.push(parent.clone());
                if let Some(previous) = previous.value().and_then(|p| p.as_ref()) {
                    ids.push(previous.clone());
                }
            }
        }
        for id in ids {
            if !id.0.is_empty() {
                self.layout_dirty.insert(id);
            }
        }
    }

    /// Updates the cached set of grid layout frames when it has been scanned.
    fn note_grid_event(&self, event: &NodeEvent) {
        let mut cache = self.grid_frames.borrow_mut();
        let Some(set) = cache.as_mut() else {
            return;
        };
        let mut sync = |id: &JsString| {
            let is_grid = self
                .nodes
                .get(id)
                .is_some_and(|n| n.layout_mode.value().map(|m| m.as_str()) == Some("GRID"));
            if is_grid {
                set.insert(id.clone());
            } else {
                set.shift_remove(id);
            }
        };
        match event {
            NodeEvent::Created(node) => {
                if let Some(id) = node.id.value() {
                    sync(id);
                }
            }
            NodeEvent::Updated(id, _) | NodeEvent::PreviewUpdated(id, _) => sync(id),
            NodeEvent::Deleted(id, _) => {
                set.shift_remove(id);
            }
            NodeEvent::Reparented(..) | NodeEvent::Reordered(..) => {}
        }
    }

    /// Whether any layer uses a grid layout, scanned once per graph and kept current by events.
    pub fn has_grid_frames(&self) -> bool {
        let mut cache = self.grid_frames.borrow_mut();
        if cache.is_none() {
            let set: IndexSet<JsString> = self
                .nodes
                .values()
                .filter(|n| n.layout_mode.value().map(|m| m.as_str()) == Some("GRID"))
                .filter_map(|n| n.id.value().cloned())
                .collect();
            *cache = Some(set);
        }
        cache.as_ref().is_some_and(|set| !set.is_empty())
    }

    /// The layers with pending layout work (for diagnostics).
    pub fn layout_dirty_list(&self) -> Vec<JsString> {
        self.layout_dirty.iter().cloned().collect()
    }

    /// Whether a full-document layout pass has completed on this graph.
    pub fn layout_is_settled(&self) -> bool {
        self.layout_settled
    }

    /// Records that a full-document layout pass completed.
    pub fn layout_note_settled(&mut self) {
        self.layout_settled = true;
    }

    /// Whether any live layer whose layout can change has layout work pending since the last
    /// layout pass: a layer that lays nothing out inside a parent that lays nothing out changes
    /// no layout result.
    pub fn layout_dirty_is_empty(&self) -> bool {
        self.layout_dirty.iter().all(|id| {
            let Some(node) = self.nodes.get(id) else {
                return true;
            };
            let own_layout = node.layout_mode.value().map(|m| m.as_str()) != Some("NONE");
            let parent_layouts = node
                .parent_id
                .value()
                .and_then(|p| p.as_ref())
                .and_then(|pid| self.nodes.get(pid))
                .is_some_and(|parent| {
                    parent.layout_mode.value().map(|m| m.as_str()) != Some("NONE")
                });
            !own_layout && !parent_layouts
        })
    }

    /// Drops `id`'s pending mark, when an edit that cannot affect layout left it.
    pub fn layout_clear_dirty_node(&mut self, id: &JsString) {
        self.layout_dirty.swap_remove(id);
    }

    /// Drops pending marks of layers that are gone or whose layout cannot change: a layer that
    /// lays nothing out inside a parent that lays nothing out.
    pub fn layout_prune_dirty(&mut self) {
        let relevant = |id: &JsString| {
            let Some(node) = self.nodes.get(id) else {
                return false;
            };
            let own_layout = node.layout_mode.value().map(|m| m.as_str()) != Some("NONE");
            let parent_layouts = node
                .parent_id
                .value()
                .and_then(|p| p.as_ref())
                .and_then(|pid| self.nodes.get(pid))
                .is_some_and(|parent| {
                    parent.layout_mode.value().map(|m| m.as_str()) != Some("NONE")
                });
            own_layout || parent_layouts
        };
        self.layout_dirty.retain(relevant);
    }

    // --- Readers -------------------------------------------------------------------------------

    /// Per-graph memory owned by another crate, dropped with the graph (as TS's `WeakMap`s keyed
    /// by the graph release their entries when it is collected).
    pub fn extension<T: Default + 'static, R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut map = self.extensions.borrow_mut();
        let entry = map
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(T::default()));
        match entry.downcast_mut::<T>() {
            Some(value) => f(value),
            None => {
                let mut value = T::default();
                f(&mut value)
            }
        }
    }

    pub fn root_id(&self) -> &JsString {
        &self.root_id
    }
    pub fn node(&self, id: &JsString) -> Option<&SceneNode> {
        self.nodes.get(id)
    }
    /// Every node in map order (`getAllNodes`, `nodes.values()`).
    pub fn nodes(&self) -> impl ExactSizeIterator<Item = &SceneNode> {
        self.nodes.values()
    }
    pub fn position_preview_version(&self) -> f64 {
        self.position_preview_version
    }
    pub fn instance_index(&self) -> &IndexMap<JsString, IndexSet<JsString>> {
        &self.instance_index
    }
    pub fn connector_ids(&self) -> &IndexSet<JsString> {
        &self.connector_ids
    }

    pub fn flags(&self) -> Flags {
        Flags {
            layout: self.depths.layout > 0,
            derived_layout: self.depths.derived_layout > 0,
            imported_state: self.depths.imported_state > 0,
            component_derived: self.depths.component_derived > 0,
            source_metadata: self.depths.source_metadata > 0,
        }
    }

    /// `getPages(includeInternal)` (graph.ts:124).
    pub fn get_pages(&self, include_internal: bool) -> Vec<JsString> {
        self.get_children(&self.root_id)
            .into_iter()
            .filter(|id| {
                self.nodes.get(id).is_some_and(|n| {
                    kind_of(n) == "CANVAS"
                        && (include_internal || !n.internal_only.value().copied().unwrap_or(false))
                })
            })
            .collect()
    }

    /// `countDescendants(nodeId)` (graph.ts:206).
    pub fn count_descendants(&self, id: &JsString) -> f64 {
        let Some(node) = self.nodes.get(id) else {
            return 0.0;
        };
        let mut count = 0.0;
        let mut stack: Vec<JsString> = child_ids(node).to_vec();
        while let Some(id) = stack.pop() {
            count += 1.0;
            if let Some(child) = self.nodes.get(&id) {
                stack.extend(child_ids(child).iter().cloned());
            }
        }
        count
    }

    /// `getChildren(id)` as ids (graph.ts:400).
    pub fn get_children(&self, id: &JsString) -> Vec<JsString> {
        let Some(node) = self.nodes.get(id) else {
            return Vec::new();
        };
        child_ids(node)
            .iter()
            .filter(|c| self.nodes.contains_key(*c))
            .cloned()
            .collect()
    }

    /// `isContainer(id)` (graph.ts:408).
    pub fn is_container(&self, id: &JsString) -> bool {
        self.nodes
            .get(id)
            .is_some_and(|n| CONTAINER_TYPES.contains(&kind_of(n)))
    }

    /// `closest(id, match)` (graph.ts:421): the node or its nearest matching ancestor.
    pub fn closest(
        &self,
        id: &JsString,
        matches: &mut dyn FnMut(&Graph, &SceneNode) -> GraphResult<bool>,
    ) -> GraphResult<Option<JsString>> {
        let mut current = self.nodes.get(id);
        let mut steps = 0;
        while let Some(node) = current {
            if steps >= self.nodes.len() {
                break;
            }
            if matches(self, node)? {
                return Ok(Some(node.id.value().cloned().unwrap_or_default()));
            }
            current = truthy_id(&node.parent_id).and_then(|p| self.nodes.get(p));
            steps += 1;
        }
        Ok(None)
    }

    fn closest_id(&self, id: &JsString, target: &JsString) -> bool {
        matches!(
            self.closest(id, &mut |_, n| Ok(n.id.value() == Some(target))),
            Ok(Some(_))
        )
    }

    /// `isDescendant(childId, ancestorId)` (graph.ts:413).
    pub fn is_descendant(&self, child: &JsString, ancestor: &JsString) -> bool {
        self.closest_id(child, ancestor)
    }

    /// `pageOf(id)` (graph.ts:434).
    pub fn page_of(&self, id: &JsString) -> Option<JsString> {
        self.closest(id, &mut |_, n| Ok(kind_of(n) == "CANVAS"))
            .ok()
            .flatten()
    }

    /// `isEntityIdTaken(id)` (graph.ts:487): a node, variable, collection or mode has this id.
    pub fn is_entity_id_taken(&self, id: &JsString) -> bool {
        self.nodes.contains_key(id) || self.vars.holds_id(id)
    }

    /// The variable tables (slice S3).
    pub fn vars(&self) -> &variables::Tables {
        &self.vars
    }

    /// Puts the variable tables back as `tables` had them, for a refused edit's undo.
    pub fn restore_variables(&mut self, tables: variables::Tables) {
        self.vars = tables;
    }

    /// `getWorldMatrix(node)` (coordinate.ts:7).
    fn world_matrix(&self, node: &SceneNode) -> Mat3 {
        let mut chain: Vec<&SceneNode> = Vec::new();
        let mut visited: Vec<Option<&JsString>> = Vec::new();
        let mut current = Some(node);
        while let Some(n) = current {
            let id = n.id.value();
            if visited.contains(&id) {
                break;
            }
            visited.push(id);
            chain.push(n);
            let Some(parent) = truthy_id(&n.parent_id) else {
                break;
            };
            current = self.nodes.get(parent);
        }
        chain
            .iter()
            .rev()
            .fold(IDENTITY, |m, n| matrix::multiply(&m, &node_local_matrix(n)))
    }

    /// `getParentWorldMatrix(parent)` (coordinate.ts:63).
    fn parent_world_matrix(&self, parent: Option<&JsString>) -> Mat3 {
        match parent.and_then(|id| self.nodes.get(id)) {
            Some(node) if node.id.value() != Some(&self.root_id) => self.world_matrix(node),
            _ => IDENTITY,
        }
    }

    /// `clearAbsPosCache()`.
    pub fn clear_abs_pos_cache(&mut self) {
        self.abs_pos_cache.clear();
    }

    /// `getAbsolutePosition(id)` (graph.ts:442); a cached position outlives its node.
    pub fn get_absolute_position(&mut self, id: &JsString) -> (f64, f64) {
        if let Some(cached) = self.abs_pos_cache.get(id) {
            return *cached;
        }
        let Some(node) = self.nodes.get(id) else {
            return (0.0, 0.0);
        };
        let position = matrix::map_point(&self.world_matrix(node), 0.0, 0.0);
        self.abs_pos_cache.insert(id.clone(), position);
        position
    }

    /// `getAbsoluteBounds(id)` (graph.ts:454).
    pub fn get_absolute_bounds(&mut self, id: &JsString) -> [f64; 4] {
        let (x, y) = self.get_absolute_position(id);
        let size = |f: Option<&Field<f64>>| f.and_then(Field::value).copied().unwrap_or(0.0);
        let node = self.nodes.get(id);
        [
            x,
            y,
            size(node.map(|n| &n.width)),
            size(node.map(|n| &n.height)),
        ]
    }

    /// `flattenTree(parentId, depth)` as ids and depths (graph.ts:1109).
    pub fn flatten_tree(&self, parent: Option<&JsString>, depth: f64) -> Vec<(JsString, f64)> {
        let id = parent.unwrap_or(&self.root_id);
        let Some(start) = self.nodes.get(id) else {
            return Vec::new();
        };
        let mut result = Vec::new();
        let mut pending: Vec<(&SceneNode, f64, usize)> = vec![(start, depth, 0)];
        let mut walked: HashSet<Option<&JsString>> = HashSet::from([start.id.value()]);
        while let Some(frame) = pending.last_mut() {
            let ids = child_ids(frame.0);
            if frame.2 >= ids.len() {
                pending.pop();
                continue;
            }
            let child_id = &ids[frame.2];
            frame.2 += 1;
            let frame_depth = frame.1;
            let Some(child) = self.nodes.get(child_id) else {
                continue;
            };
            let container = !child_ids(child).is_empty();
            if container && walked.contains(&child.id.value()) {
                continue;
            }
            result.push((child.id.value().cloned().unwrap_or_default(), frame_depth));
            if container {
                walked.insert(child.id.value());
                pending.push((child, frame_depth + 1.0, 0));
            }
        }
        result
    }

    // --- Deliveries ----------------------------------------------------------------------------

    fn deliver(&mut self, delivery: &Delivery) -> GraphResult<()> {
        let flags = self.flags();
        (self.sink)(delivery, flags)?;
        if !flags.layout
            && let Delivery::Node(event) = delivery
        {
            self.mark_layout_dirty(event);
        }
        if let Delivery::Node(event) = delivery {
            self.note_grid_event(event);
        }
        if let Delivery::Node(event) = delivery
            && !self.node_subscribers.borrow().is_empty()
        {
            let subscribers: Vec<_> = self
                .node_subscribers
                .borrow()
                .iter()
                .map(|(_, handlers)| Rc::clone(handlers))
                .collect();
            for subscriber in subscribers {
                if let Some(handlers) = subscriber.borrow_mut().as_mut() {
                    handlers.dispatch(event);
                }
            }
        }
        Ok(())
    }

    /// `emitter.emit(event)`: now, or held by the innermost `withBufferedEvents`.
    fn emit(&mut self, event: NodeEvent) -> GraphResult<()> {
        if let Some(buffer) = self.buffers.last_mut() {
            let pending = match event {
                NodeEvent::Created(node) => {
                    Pending::Created(node.id.value().cloned().unwrap_or_default(), None)
                }
                event => Pending::Event(event),
            };
            buffer.push(pending);
            return Ok(());
        }
        self.deliver(&Delivery::Node(event))
    }

    /// Held `node:created` events read their node as it is when it goes, as the TS event keeps
    /// the node object.
    fn snapshot_pending(&mut self, id: Option<&JsString>) {
        for buffer in &mut self.buffers {
            for pending in buffer.iter_mut() {
                if let Pending::Created(pid, snapshot @ None) = pending
                    && id.is_none_or(|id| id == pid)
                    && let Some(node) = self.nodes.shared(pid)
                {
                    *snapshot = Some(Arc::clone(node));
                }
            }
        }
    }

    /// `willChangeNode(node)` (graph.ts:196).
    pub fn will_change_node(&mut self, id: &JsString) -> GraphResult<()> {
        if !self.nodes.contains_key(id) {
            return Ok(());
        }
        let token = self.fresh_identity();
        self.value_identities.insert(id.clone(), token);
        // The copy is for observers that are handed the layer. Without one it is left out: a page
        // changes once per layer added to it, and copying its child ids each time is quadratic.
        let hooks: Option<Vec<_>> = self
            .change_observers
            .iter()
            .map(|each| self.before_hooks.get(each))
            .collect();
        if let Some(hooks) = hooks {
            for announced in hooks {
                announced.borrow_mut().insert(id.clone());
            }
            return Ok(());
        }
        let Some(node) = self.nodes.shared(id).map(Arc::clone) else {
            return Ok(());
        };
        let mut before = Delivery::Before { observer: 0, node };
        for each in self.change_observers.clone() {
            if let Some(announced) = self.before_hooks.get(&each) {
                announced.borrow_mut().insert(id.clone());
                continue;
            }
            if let Delivery::Before { observer, .. } = &mut before {
                *observer = each;
            }
            self.deliver(&before)?;
        }
        Ok(())
    }

    /// `willChangeVariables()` (graph.ts:202).
    pub fn will_change_variables(&mut self) -> GraphResult<()> {
        for observer in self.change_observers.clone() {
            if self.before_hooks.contains_key(&observer) {
                continue;
            }
            self.deliver(&Delivery::BeforeVariables { observer })?;
        }
        Ok(())
    }

    /// `onNodeEvents(handlers)` (graph.ts:134): the subscription's handle, whose `unsubscribe`
    /// removes the handlers, as the closure TS returns does.
    pub fn on_node_events(&mut self, handlers: NodeEventHandlers) -> NodeEventSubscription {
        self.next_subscriber += 1;
        let id = self.next_subscriber;
        let handlers = Rc::new(RefCell::new(Some(handlers)));
        self.node_subscribers
            .borrow_mut()
            .push((id, Rc::clone(&handlers)));
        NodeEventSubscription::new(Rc::clone(&self.node_subscribers), handlers, id)
    }

    /// `observeNodeChanges(observer)`: the observer's id, for its deliveries and unbinding.
    pub fn observe_node_changes(&mut self) -> u64 {
        self.next_observer += 1;
        self.change_observers.push(self.next_observer);
        self.next_observer
    }

    /// Registers an internal `before` hook (for `EditCheckpoint`) in observer order.
    pub(crate) fn observe_before_hook(
        &mut self,
        announced: Rc<RefCell<IndexSet<JsString>>>,
    ) -> u64 {
        let id = self.observe_node_changes();
        self.before_hooks.insert(id, announced);
        id
    }

    /// The function `observeNodeChanges` returns.
    pub fn unobserve_node_changes(&mut self, observer: u64) {
        self.change_observers.retain(|o| *o != observer);
        self.before_hooks.remove(&observer);
    }

    pub(crate) fn fresh_identity(&mut self) -> u64 {
        self.next_identity += 1;
        self.next_identity
    }

    /// Sets an image entry with a fresh identity token (`graph.images.set(hash, bytes)`).
    pub fn set_image(&mut self, hash: JsString, bytes: Vec<u8>) {
        let token = self.fresh_identity();
        self.image_identities.insert(hash.clone(), token);
        self.images.insert(hash, bytes);
    }

    /// Removes an image entry (`graph.images.delete(hash)`).
    pub fn delete_image(&mut self, hash: &JsString) -> bool {
        self.image_identities.remove(hash);
        self.images.shift_remove(hash).is_some()
    }

    /// Gives an existing node a fresh object identity (`graph.nodes.set(id, structuredClone(n))`).
    pub fn replace_node_object(&mut self, id: &JsString) -> bool {
        if !self.nodes.contains_key(id) {
            return false;
        }
        let token = self.fresh_identity();
        self.node_identities.insert(id.clone(), token);
        true
    }

    /// Gives an existing variable a fresh object identity (`graph.variables.set(id, clone)`).
    pub fn replace_variable_object(&mut self, id: &JsString) -> bool {
        if !self.vars.variables.contains_key(id) {
            return false;
        }
        let token = self.fresh_identity();
        self.var_identities.insert(id.clone(), token);
        true
    }

    /// Direct mutable access to a node without `willChangeNode` (for direct field writes).
    pub fn node_mut(&mut self, id: &JsString) -> Option<&mut SceneNode> {
        self.nodes.get_mut(id)
    }

    /// Direct mutable access to a variable without `willChangeVariables`.
    pub fn variable_mut(&mut self, id: &JsString) -> Option<&mut variables::Variable> {
        self.vars.variables.get_mut(id)
    }

    /// Sets `rootId` directly (for document metadata / checkpoint tests).
    pub fn set_root_id(&mut self, root_id: JsString) {
        self.root_id = root_id;
    }

    // --- Ids -----------------------------------------------------------------------------------

    /// `generateEntityId(issued)` (graph.ts:469).
    fn generate_entity_id(
        &mut self,
        mut issued: Option<&mut IndexSet<JsString>>,
    ) -> GraphResult<JsString> {
        let mut limit = f64::INFINITY;
        let mut attempt = 0.0;
        while attempt < limit {
            let generator = self
                .imported_id_generator
                .clone()
                .unwrap_or_else(|| Rc::clone(&self.id_generator));
            let id = JsString::from((generator.borrow_mut())(self).as_str());
            let issued_has = issued.as_ref().is_some_and(|set| set.contains(&id));
            if self.is_entity_id_taken(&id) || issued_has {
                if limit.is_infinite() {
                    let size = issued.as_ref().map_or(0, |set| set.len());
                    limit = (self.nodes.len() + self.vars.entity_count() + size + 1) as f64;
                }
                attempt += 1.0;
                continue;
            }
            if let Some(set) = issued.as_mut() {
                set.insert(id.clone());
            }
            return Ok(id);
        }
        Err("Error: The ID generator only returned IDs that are in use".into())
    }

    /// `entityIdMinter()` called `count` times (graph.ts:289).
    pub fn mint_entity_ids(&mut self, count: usize) -> GraphResult<Vec<JsString>> {
        let mut issued = IndexSet::new();
        (0..count)
            .map(|_| self.generate_entity_id(Some(&mut issued)))
            .collect()
    }

    // --- Creation ------------------------------------------------------------------------------

    /// `addPage(name)` (graph.ts:120).
    pub fn add_page(&mut self, name: &JsString) -> GraphResult<JsString> {
        let overrides = NodePatch(vec![
            NodeField::Name(Slot::Value(name.clone())),
            NodeField::Width(Slot::Value(0.0)),
            NodeField::Height(Slot::Value(0.0)),
        ]);
        let root = self.root_id.clone();
        self.create_node("CANVAS", &root, &overrides)
    }

    fn index_instance(&mut self, component: &JsString, instance: &JsString) {
        self.instance_index
            .entry(component.clone())
            .or_default()
            .insert(instance.clone());
    }

    fn unindex_instance(&mut self, component: &JsString, instance: &JsString) {
        if let Some(set) = self.instance_index.get_mut(component) {
            set.shift_remove(instance);
        }
    }

    /// `reindexInstance(node, changes)` (graph.ts:513).
    fn reindex_instance(&mut self, id: &JsString, changes: &NodePatch) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        let truthy = |c: &Option<JsString>| c.clone().filter(|s| !s.0.is_empty());
        let node_component = match &node.component_id {
            Field::Value(c) => truthy(c),
            _ => None,
        };
        let before = (kind_of(node) == "INSTANCE")
            .then(|| node_component.clone())
            .flatten();
        let component_after = match changes.field("componentId") {
            Some(NodeField::Componentid(Slot::Value(c))) => truthy(c),
            Some(_) => None,
            None => node_component,
        };
        let type_after = match changes.field("type") {
            Some(NodeField::Type(Slot::Value(t))) => t.as_str(),
            _ => kind_of(node),
        };
        let after = (type_after == "INSTANCE")
            .then_some(component_after)
            .flatten();
        if before == after {
            return;
        }
        if let Some(c) = before {
            self.unindex_instance(&c, id);
        }
        if let Some(c) = after {
            self.index_instance(&c, id);
        }
    }

    /// `registerNode(node, parentId)` (graph.ts:522).
    fn register_node(
        &mut self,
        mut node: SceneNode,
        parent: Option<&JsString>,
    ) -> GraphResult<JsString> {
        node.parent_id = Field::Value(parent.cloned());
        let id = node.id.value().cloned().unwrap_or_default();
        let kind = kind_of(&node);
        let component = truthy_id(&node.component_id).cloned();
        self.vars.forget(&id);
        let token = self.fresh_identity();
        self.node_identities.insert(id.clone(), token);
        self.nodes.insert(id.clone(), node);
        if kind == "CONNECTOR" {
            self.connector_ids.insert(id.clone());
        }
        for observer in self.change_observers.clone() {
            if self.before_hooks.contains_key(&observer) {
                continue;
            }
            self.deliver(&Delivery::ObserverCreated {
                observer,
                id: Field::Value(id.clone()),
            })?;
        }
        if kind == "INSTANCE"
            && let Some(component) = component
        {
            self.index_instance(&component, &id);
        }
        let snapshot = self.nodes.shared(&id).map(Arc::clone);
        if let Some(node) = snapshot {
            self.emit(NodeEvent::Created(node))?;
        }
        Ok(id)
    }

    fn assert_parent_accepts_children(&self, parent: &JsString) -> GraphResult<()> {
        match self.nodes.get(parent) {
            Some(node) if kind_of(node) == "SLICE" => Err(SLICE_ERROR.into()),
            _ => Ok(()),
        }
    }

    /// `createNode(type, parentId, overrides)` (graph.ts:542).
    pub fn create_node(
        &mut self,
        kind: &str,
        parent_id: &JsString,
        overrides: &NodePatch,
    ) -> GraphResult<JsString> {
        if !self.nodes.contains_key(parent_id) {
            return Err(format!(
                "Error: Parent \"{}\" does not exist",
                parent_id.spelled()
            ));
        }
        self.assert_parent_accepts_children(parent_id)?;
        let id = self.generate_entity_id(None)?;
        let given = r::page_layout_overrides(kind, r::grid_layout_changes(overrides.clone()));
        let mut node = default_node_with(id, kind, given)?;
        let lines = r::stroke_line_changes(&node, overrides);
        assign(&mut node, &lines);
        self.will_change_node(parent_id)?;
        let node_id = node.id.value().cloned().unwrap_or_default();
        if let Some(parent) = self.nodes.get_mut(parent_id) {
            child_ids_mut(parent)?.push(node_id);
        }
        self.register_node(node, Some(parent_id))
    }

    /// `createNodeWithId(id, type, parentId, overrides)` (graph.ts:556).
    pub fn create_node_with_id(
        &mut self,
        id: &JsString,
        kind: &str,
        parent_id: Option<&JsString>,
        overrides: &NodePatch,
    ) -> GraphResult<JsString> {
        if self.nodes.contains_key(id) {
            return Err(format!("Error: Node \"{}\" already exists", id.spelled()));
        }
        if parent_id == Some(id) {
            return Err(format!(
                "Error: Node \"{}\" cannot be its own parent",
                id.spelled()
            ));
        }
        if let Some(parent) = parent_id {
            if !self.nodes.contains_key(parent) {
                return Err(format!(
                    "Error: Parent \"{}\" does not exist",
                    parent.spelled()
                ));
            }
            self.assert_parent_accepts_children(parent)?;
        }
        let given = r::page_layout_overrides(kind, r::grid_layout_changes(overrides.clone()));
        let mut node = default_node_with(id.clone(), kind, given)?;
        node.id = Field::Value(id.clone());
        if let Some(parent) = parent_id
            && let Some(p) = self.nodes.get(parent)
            && !child_ids(p).contains(id)
        {
            self.will_change_node(parent)?;
            if let Some(p) = self.nodes.get_mut(parent) {
                child_ids_mut(p)?.push(id.clone());
            }
        }
        self.register_node(node, parent_id)
    }

    // --- Scopes --------------------------------------------------------------------------------

    fn scoped<T>(
        &mut self,
        depth: fn(&mut Depths) -> &mut u32,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        *depth(&mut self.depths) += 1;
        let result = f(self);
        *depth(&mut self.depths) -= 1;
        result
    }

    /// `runPreviewUpdates(fn, beforeUpdate)` (graph.ts:592).
    pub fn run_preview_updates<T>(&mut self, observe: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        if observe {
            self.preview_observers
                .push(preview_capture::PreviewObserver::Sink);
        }
        let result = self.scoped(|d| &mut d.preview, f);
        if observe {
            self.preview_observers.pop();
        }
        result
    }

    /// `runPreviewUpdates(fn, capture)` with a node preview's `capture` observer
    /// (node-preview.ts:85): `capture` records each layer right before a preview write lands, in
    /// observer order with the other observers, and is handed back filled in.
    pub fn run_preview_updates_capturing<T>(
        &mut self,
        capture: &mut preview_capture::PreviewCapture,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.preview_observers
            .push(preview_capture::PreviewObserver::Capture(Box::new(
                std::mem::take(capture),
            )));
        let result = self.scoped(|d| &mut d.preview, f);
        if let Some(preview_capture::PreviewObserver::Capture(filled)) =
            self.preview_observers.pop()
        {
            *capture = *filled;
        }
        result
    }

    /// `preserveSourceMetadataDuring(fn)` (graph.ts:600).
    pub fn preserve_source_metadata_during<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.scoped(|d| &mut d.source_metadata, f)
    }

    /// `applyImportedStateDuring(fn, idGenerator)` (graph.ts:629).
    pub fn apply_imported_state_during<T>(
        &mut self,
        generator: Option<IdGen>,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.imported_id_generator.clone();
        self.imported_id_generator = generator.or_else(|| previous.clone());
        let result = self.scoped(
            |d| &mut d.imported_state,
            |g| g.preserve_source_metadata_during(f),
        );
        self.imported_id_generator = previous;
        result
    }

    /// `applyDerivedLayoutDuring(fn)` (graph.ts:647).
    pub fn apply_derived_layout_during<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.scoped(|d| &mut d.derived_layout, f)
    }

    /// `applyComponentDerivedDuring(fn)` (graph.ts:656).
    pub fn apply_component_derived_during<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.scoped(
            |d| &mut d.component_derived,
            |g| g.preserve_source_metadata_during(f),
        )
    }

    /// `withLayoutMutations(fn)` (graph.ts:673): updates publish once the outermost run ends; a
    /// failure while publishing replaces the run's own.
    pub fn with_layout_mutations<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> GraphResult<T>,
    ) -> GraphResult<T> {
        let outermost = self.depths.layout == 0;
        self.depths.layout += 1;
        if outermost {
            self.layout_writes = Some(LayoutWrites::default());
        }
        let result = f(self);
        let published = if outermost {
            self.publish_layout_updates()
        } else {
            Ok(())
        };
        self.depths.layout -= 1;
        published?;
        result
    }

    /// `publishLayoutUpdates()` (graph.ts:688).
    fn publish_layout_updates(&mut self) -> GraphResult<()> {
        let Some(writes) = self.layout_writes.take() else {
            return Ok(());
        };
        for (id, layer) in writes.layers {
            let Some(node) = self.nodes.get(&id) else {
                continue;
            };
            let mut changes = NodePatch::default();
            for (key, before) in &layer.before {
                let now = get(node, key);
                if layer.changed.contains(key) && same_value(key, now.as_ref(), before.as_ref()) {
                    continue;
                }
                changes.put(
                    now.or_else(|| undefined_field(key))
                        .unwrap_or(NodeField::X(Slot::Undefined)),
                );
            }
            if changes.0.is_empty() {
                continue;
            }
            let edited: Vec<String> = changes
                .keys()
                .into_iter()
                .filter(|k| layer.edited.contains(k))
                .map(str::to_owned)
                .collect();
            let node_id = node.id.value().cloned().unwrap_or_default();
            self.mark_source_fields_edited(&id, &edited, true)?;
            self.emit(NodeEvent::Updated(node_id, changes))?;
        }
        Ok(())
    }

    /// `withBufferedEvents(action)` (buffered-events.ts:37).
    pub fn with_buffered_events<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> GraphResult<T>,
    ) -> GraphResult<T> {
        self.buffers.push(Vec::new());
        let result = f(self);
        let pending = self.buffers.pop().unwrap_or_default();
        let value = result?;
        if let Some(outer) = self.buffers.last_mut() {
            outer.extend(pending);
            return Ok(value);
        }
        let mut failed = false;
        for item in pending {
            let event = match item {
                Pending::Event(event) => event,
                Pending::Created(id, snapshot) => {
                    match snapshot.or_else(|| self.nodes.shared(&id).map(Arc::clone)) {
                        Some(node) => NodeEvent::Created(node),
                        None => continue,
                    }
                }
            };
            failed |= self.deliver(&Delivery::Node(event)).is_err();
        }
        if failed {
            return Err("CommittedGraphEventError: Committed graph event delivery failed".into());
        }
        Ok(value)
    }

    /// `runOutsideEdits(write)` (graph.ts:156): change observers are paused while it runs, and come
    /// back after any opened meanwhile.
    pub fn run_outside_edits<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let paused = std::mem::take(&mut self.change_observers);
        let result = f(self);
        for observer in paused {
            if !self.change_observers.contains(&observer) {
                self.change_observers.push(observer);
            }
        }
        result
    }

    // --- Source marks --------------------------------------------------------------------------

    /// `markSourceFieldsEdited(node, keys, observe)` (source-metadata.ts:11).
    fn mark_source_fields_edited(
        &mut self,
        id: &JsString,
        keys: &[String],
        observe: bool,
    ) -> GraphResult<()> {
        let edited: Vec<&String> = keys.iter().filter(|k| *k != "textPicture").collect();
        if edited.is_empty() {
            return Ok(());
        }
        let Some(node) = self.nodes.get_mut(id) else {
            return Ok(());
        };
        let node_id = node.id.value().cloned().unwrap_or_default();
        let Field::Value(source) = &mut node.source else {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'editedFields')".into(),
            );
        };
        let mut fields: Vec<JsString> = Vec::new();
        for field in &source.edited_fields {
            if !fields.contains(field) {
                fields.push(field.clone());
            }
        }
        for key in edited {
            let key = JsString::from(key.as_str());
            if fields.contains(&key) {
                continue;
            }
            if observe {
                self.pending_source_marks
                    .push((node_id.clone(), key.clone()));
            }
            fields.push(key);
        }
        source.edited_fields = fields;
        Ok(())
    }

    fn mark_edited(&mut self, id: &JsString, keys: &[String]) -> GraphResult<()> {
        if self.depths.source_metadata == 0 && self.depths.layout == 0 {
            self.mark_source_fields_edited(id, keys, true)?;
        }
        Ok(())
    }

    /// `markSourceFieldsEdited(id, keys, true)` for a writer that replays a layout outside the
    /// graph's own edit path (the MCP host's fresh-read flush): marks even while a layout depth
    /// is open, which `mark_edited` skips.
    pub fn mark_edited_fields(&mut self, id: &JsString, keys: &[String]) -> GraphResult<()> {
        self.mark_source_fields_edited(id, keys, true)
    }

    /// `takeSourceMarks()` (graph.ts:608).
    pub fn take_source_marks(&mut self) -> Vec<(JsString, JsString)> {
        std::mem::take(&mut self.pending_source_marks)
    }

    /// `addSourceMarks(id, fields)` (graph.ts:615).
    pub fn add_source_marks(&mut self, id: &JsString, fields: &[String]) -> GraphResult<()> {
        self.mark_source_fields_edited(id, fields, false)
    }

    /// `removeSourceMarks(id, fields)` (graph.ts:621).
    pub fn remove_source_marks(&mut self, id: &JsString, fields: &[String]) -> GraphResult<()> {
        let Some(node) = self.nodes.get_mut(id) else {
            return Ok(());
        };
        let Field::Value(source) = &mut node.source else {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'editedFields')".into(),
            );
        };
        let kept: Vec<JsString> = source
            .edited_fields
            .iter()
            .filter(|f| !fields.iter().any(|r| *f == r.as_str()))
            .cloned()
            .collect();
        if kept.len() != source.edited_fields.len() {
            source.edited_fields = kept;
        }
        Ok(())
    }

    // --- Changes -------------------------------------------------------------------------------

    /// `updateNodePositionPreview(id, x, y)` (graph.ts:700).
    pub fn update_node_position_preview(
        &mut self,
        id: &JsString,
        x: f64,
        y: f64,
    ) -> GraphResult<()> {
        let changes = NodePatch(vec![
            NodeField::X(Slot::Value(x)),
            NodeField::Y(Slot::Value(y)),
        ]);
        self.update_node_preview(id, changes)
    }

    /// `updateNodePreview(id, changes)` (graph.ts:703).
    pub fn update_node_preview(&mut self, id: &JsString, changes: NodePatch) -> GraphResult<()> {
        let mut changes = changes;
        if let Some(node) = self.nodes.get(id) {
            r::assert_page_layout(node, &changes)?;
            changes = self.implied_changes(node, r::finite_geometry(changes));
        }
        if let Some(applied) = self.preview_apply(id, changes)? {
            self.emit(NodeEvent::PreviewUpdated(id.clone(), applied))?;
        }
        Ok(())
    }

    /// `updateNodePreview` of `preview.ts` (preview.ts:55).
    fn preview_apply(
        &mut self,
        id: &JsString,
        changes: NodePatch,
    ) -> GraphResult<Option<NodePatch>> {
        let Some(node) = self.nodes.get(id) else {
            return Ok(None);
        };
        let mut changes = changes;
        changes.0.retain(|f| !is_undefined(f));
        if changes
            .0
            .iter()
            .all(|f| strict_eq(get(node, f.name()).as_ref(), Some(f)))
        {
            return Ok(None);
        }
        if changes
            .keys()
            .iter()
            .any(|k| PREVIEW_LAYOUT_KEYS.contains(k))
        {
            self.abs_pos_cache.clear();
        }
        let mut normalized = if kind_of(node) == "TEXT" {
            r::text_cache_invalidation_changes(node, &changes).spread(&changes)
        } else {
            changes
        };
        normalize_patch_effects(&mut normalized);
        let node_id = node.id.clone();
        let applying_layout = self.depths.layout > 0;
        let preserving = self.depths.source_metadata > 0;
        for at in 0..self.preview_observers.len() {
            if let Some(preview_capture::PreviewObserver::Capture(capture)) =
                self.preview_observers.get_mut(at)
            {
                if let Some(node) = self.nodes.get_mut(id) {
                    capture.capture(node, &normalized, applying_layout, preserving);
                }
                continue;
            }
            self.deliver(&Delivery::PreviewBefore {
                id: node_id.clone(),
                changes: normalized.clone(),
            })?;
        }
        self.position_preview_version += 1.0;
        if let Some(node) = self.nodes.get_mut(id) {
            assign(node, &normalized);
        }
        Ok(Some(normalized))
    }

    /// `updateNode(id, changes)` (graph.ts:719).
    pub fn update_node(&mut self, id: &JsString, changes: NodePatch) -> GraphResult<()> {
        if self.depths.preview > 0 {
            return self.update_node_preview(id, changes);
        }
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        if changes.has("instanceOverrides") {
            self.sync.wrote_overrides(id);
        }
        let mut given = changes;
        given.0.retain(|f| !is_undefined(f));
        let given = r::grid_layout_changes(r::finite_geometry(given));
        r::assert_page_layout(node, &given)?;
        let implied = self.implied_changes(node, given);
        self.apply_node_changes(id, implied, &[])
    }

    /// `impliedChanges(node, changes)` (graph.ts:736).
    fn implied_changes(&self, node: &SceneNode, changes: NodePatch) -> NodePatch {
        let sized = if self.depths.layout > 0 {
            changes
        } else {
            r::with_generated_frame_size(node, changes)
        };
        let lines = r::stroke_line_changes(node, &sized);
        if lines.0.is_empty() {
            sized
        } else {
            sized.spread(&lines)
        }
    }

    /// `restoreNodeProperties(id, changes, absent)` (graph.ts:743).
    pub fn restore_node_properties(
        &mut self,
        id: &JsString,
        changes: NodePatch,
        absent: &[String],
    ) -> GraphResult<()> {
        if self.nodes.contains_key(id) {
            self.apply_node_changes(id, changes, absent)?;
        }
        Ok(())
    }

    /// `applyNodeChanges(node, changes, absent)` (graph.ts:752).
    fn apply_node_changes(
        &mut self,
        id: &JsString,
        changes: NodePatch,
        absent: &[String],
    ) -> GraphResult<()> {
        self.will_change_node(id)?;
        let mut changes = changes;
        for key in absent {
            if let Some(field) = undefined_field(key) {
                changes.put(field);
            }
        }
        let keys: Vec<String> = changes.keys().into_iter().map(str::to_owned).collect();
        if keys
            .iter()
            .any(|k| LAYOUT_AFFECTING_KEYS.contains(&k.as_str()))
        {
            self.abs_pos_cache.clear();
        }
        self.reindex_instance(id, &changes);
        if let Some(node) = self.nodes.get_mut(id)
            && kind_of(node) == "TEXT"
        {
            let invalidated = r::text_cache_invalidation_changes(node, &changes);
            assign(node, &invalidated);
        }
        if self.depths.source_metadata == 0 && self.depths.layout == 0 {
            self.mark_source_fields_edited(id, &keys, true)?;
        }
        normalize_patch_effects(&mut changes);
        let edit = self.depths.source_metadata == 0 && self.depths.derived_layout == 0;
        let Some(node) = self.nodes.get_mut(id) else {
            return Ok(());
        };
        if let Some(writes) = &mut self.layout_writes {
            writes.record(id, node, &changes, edit);
        }
        assign(node, &changes);
        if matches!(
            changes.field("fills"),
            Some(NodeField::Fills(Slot::Value(_)))
        ) {
            r::remove_stale_bindings(node, "fills", &mut changes);
        }
        if matches!(
            changes.field("strokes"),
            Some(NodeField::Strokes(Slot::Value(_)))
        ) {
            r::remove_stale_bindings(node, "strokes", &mut changes);
        }
        let written = matches!(
            changes.field("fills"),
            Some(NodeField::Fills(Slot::Value(_)))
        ) || matches!(
            changes.field("strokes"),
            Some(NodeField::Strokes(Slot::Value(_)))
        );
        if written && self.depths.imported_state == 0 {
            self.record_written_bound_paints(id, &changes);
        }
        if let Some(node) = self.nodes.get_mut(id) {
            for key in absent {
                remove(node, key);
            }
        }
        if self.layout_writes.is_none() {
            self.emit(NodeEvent::Updated(id.clone(), changes))?;
        }
        Ok(())
    }

    // --- Tree edits ----------------------------------------------------------------------------

    /// Whether moving under `parent` puts the layer inside an instance outside a slot
    /// (graph.ts:809).
    fn moves_into_instance_outside_slot(&self, parent: &JsString) -> bool {
        let mut current = self.nodes.get(parent);
        while let Some(node) = current {
            if r::has_slot_property(node) {
                return false;
            }
            if kind_of(node) == "INSTANCE" {
                return true;
            }
            current = truthy_id(&node.parent_id).and_then(|p| self.nodes.get(p));
        }
        false
    }

    /// Whether moving `node` under `parent` puts an instance inside its component (graph.ts:819).
    fn moves_instance_into_its_component(&self, id: &JsString, parent: &JsString) -> bool {
        let mut stack: Vec<&SceneNode> = self.nodes.get(id).into_iter().collect();
        while let Some(current) = stack.pop() {
            if let Some(component) = truthy_id(&current.component_id)
                && self.closest_id(parent, component)
            {
                return true;
            }
            stack.extend(child_ids(current).iter().filter_map(|c| self.nodes.get(c)));
        }
        false
    }

    fn filter_children(&mut self, parent: &JsString, child: &JsString) {
        if let Some(Field::Value(ids)) = self.nodes.get_mut(parent).map(|p| &mut p.child_ids) {
            ids.retain(|c| c != child);
        }
    }

    /// `reparentNode(nodeId, newParentId)` (graph.ts:835).
    pub fn reparent_node(&mut self, id: &JsString, new_parent: &JsString) -> GraphResult<()> {
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        if *id == self.root_id || kind_of(node) == "CANVAS" || self.is_descendant(new_parent, id) {
            return Ok(());
        }
        let old_parent = truthy_id(&node.parent_id)
            .filter(|p| self.nodes.contains_key(*p))
            .cloned();
        if !self.nodes.contains_key(new_parent) {
            return Ok(());
        }
        self.assert_parent_accepts_children(new_parent)?;
        if parent_is(node, new_parent)
            || self.moves_instance_into_its_component(id, new_parent)
            || self.moves_into_instance_outside_slot(new_parent)
        {
            return Ok(());
        }
        let old_parent_arg = node.parent_id.clone();
        self.will_change_node(id)?;
        if let Some(old) = &old_parent {
            self.will_change_node(old)?;
        }
        self.will_change_node(new_parent)?;
        self.abs_pos_cache.clear();
        let old_world = self.parent_world_matrix(old_parent.as_ref());
        let new_world = self.parent_world_matrix(Some(new_parent));
        if let Some(old) = &old_parent {
            self.filter_children(old, id);
        }
        if let Some(node) = self.nodes.get_mut(id) {
            node.parent_id = Field::Value(Some(new_parent.clone()));
        }
        if let Some(parent) = self.nodes.get_mut(new_parent) {
            child_ids_mut(parent)?.push(id.clone());
        }
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        let before: Vec<Option<NodeField>> =
            TRANSFORM_FIELDS.iter().map(|k| get(node, k)).collect();
        let local = node_local_matrix(node);
        let transform =
            if matrix::is_translation_only(&old_world) && matrix::is_translation_only(&new_world) {
                None
            } else {
                Some(local_transform_from_world(
                    node,
                    &matrix::multiply(&old_world, &local),
                    &new_world,
                ))
            };
        let Some(node) = self.nodes.get_mut(id) else {
            return Ok(());
        };
        match transform {
            None => {
                node.x = Field::Value(num(&node.x) + (old_world[2] - new_world[2]));
                node.y = Field::Value(num(&node.y) + (old_world[5] - new_world[5]));
            }
            Some(Some(t)) => {
                node.rotation = Field::Value(t.rotation);
                node.flip_x = Field::Value(t.flip_x);
                node.flip_y = Field::Value(t.flip_y);
                node.x = Field::Value(t.x);
                node.y = Field::Value(t.y);
            }
            Some(None) => {}
        }
        let changed: Vec<String> = TRANSFORM_FIELDS
            .iter()
            .zip(&before)
            .filter(|(k, was)| !strict_eq(get(node, k).as_ref(), was.as_ref()))
            .map(|(k, _)| (*k).to_owned())
            .collect();
        self.mark_edited(id, &changed)?;
        let previous = old_parent_arg.value().cloned().flatten();
        self.emit(NodeEvent::Reparented(
            id.clone(),
            old_parent_arg,
            new_parent.clone(),
        ))?;
        // Bound paints show their variables in the modes the layer now sits in.
        self.refresh_moved_bound_paints(id, previous.as_ref())
    }

    /// `insertChildAt(childId, parentId, index)` (graph.ts:896).
    pub fn insert_child_at(
        &mut self,
        id: &JsString,
        parent: &JsString,
        index: f64,
    ) -> GraphResult<()> {
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        if !self.nodes.contains_key(parent) || self.is_descendant(parent, id) {
            return Ok(());
        }
        self.assert_parent_accepts_children(parent)?;
        let previous = node.parent_id.clone();
        let old_parent = truthy_id(&previous)
            .filter(|p| self.nodes.contains_key(*p))
            .cloned();
        self.will_change_node(id)?;
        if let Some(old) = &old_parent {
            self.will_change_node(old)?;
        }
        self.will_change_node(parent)?;
        if let Some(old) = &old_parent {
            self.filter_children(old, id);
        }
        self.filter_children(parent, id);
        let mut at = 0.0;
        if let Some(p) = self.nodes.get_mut(parent) {
            let ids = child_ids_mut(p)?;
            at = js_min(index, ids.len());
            let start = splice_start(at, ids.len());
            ids.insert(start, id.clone());
        }
        if let Some(node) = self.nodes.get_mut(id) {
            node.parent_id = Field::Value(Some(parent.clone()));
        }
        self.abs_pos_cache.clear();
        let moved = previous.value().cloned().flatten();
        let other_parent = !matches!(&previous, Field::Value(Some(p)) if p == parent);
        self.emit(NodeEvent::Reordered(
            id.clone(),
            parent.clone(),
            at,
            previous,
        ))?;
        if other_parent {
            self.refresh_moved_bound_paints(id, moved.as_ref())?;
        }
        Ok(())
    }

    /// `deleteNode(id)` (graph.ts:919).
    pub fn delete_node(&mut self, id: &JsString) -> GraphResult<()> {
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        if *id == self.root_id {
            return Ok(());
        }
        let parent = truthy_id(&node.parent_id).cloned();
        self.will_change_node(id)?;
        if let Some(parent) = parent {
            self.will_change_node(&parent)?;
            self.filter_children(&parent, id);
        }
        self.delete_subtree(id)
    }

    /// `deleteSubtree(node)` (graph.ts:941): children first, each child list emptied before its
    /// children go; an explicit stack stands for the TS recursion.
    fn delete_subtree(&mut self, id: &JsString) -> GraphResult<()> {
        let mut frames: Vec<(JsString, Vec<JsString>, usize)> =
            vec![(id.clone(), self.take_children(id), 0)];
        while let Some((node, children, index)) = frames.last_mut() {
            if let Some(child) = children.get(*index).cloned() {
                *index += 1;
                if self.nodes.contains_key(&child) {
                    self.will_change_node(&child)?;
                    let grandchildren = self.take_children(&child);
                    frames.push((child, grandchildren, 0));
                }
                continue;
            }
            let node = node.clone();
            frames.pop();
            self.finish_delete(&node)?;
        }
        Ok(())
    }

    fn take_children(&mut self, id: &JsString) -> Vec<JsString> {
        match self.nodes.get_mut(id).map(|n| &mut n.child_ids) {
            Some(Field::Value(ids)) => std::mem::take(ids),
            _ => Vec::new(),
        }
    }

    /// The end of `deleteSubtree` for one node, once its children are gone.
    fn finish_delete(&mut self, id: &JsString) -> GraphResult<()> {
        let Some(node) = self.nodes.get(id) else {
            return Ok(());
        };
        let parent_arg = node.parent_id.clone();
        if kind_of(node) == "INSTANCE"
            && let Some(component) = truthy_id(&node.component_id).cloned()
        {
            self.unindex_instance(&component, id);
        }
        let mut owner = truthy_id(&parent_arg).cloned();
        while let Some(owner_id) = owner {
            let Some(o) = self.nodes.get_mut(&owner_id) else {
                break;
            };
            if kind_of(o) == "INSTANCE"
                && let Field::Value(state) = &mut o.instance_overrides
            {
                state.descendants.retain(|(target, _)| target != id);
            }
            owner = truthy_id(&o.parent_id).cloned();
        }
        self.connector_ids.shift_remove(id);
        self.snapshot_pending(Some(id));
        self.nodes.shift_remove(id);
        self.vars.forget(id);
        self.emit(NodeEvent::Deleted(id.clone(), parent_arg))
    }

    /// `cloneTree(sourceId, parentId, overrides)` (graph.ts:1009).
    pub fn clone_tree(
        &mut self,
        source: &JsString,
        parent: &JsString,
        overrides: &NodePatch,
    ) -> GraphResult<Option<JsString>> {
        let mut copies: IndexMap<JsString, JsString> = IndexMap::new();
        let clone = self.clone_subtree(source, parent, overrides, &mut copies)?;
        self.retarget_copied_overrides(&copies)?;
        // A copy placed in other modes than its source shows its bound paints there.
        if let Some(clone) = &clone {
            let previous = self
                .nodes
                .get(source)
                .and_then(|n| n.parent_id.value().cloned().flatten());
            self.refresh_moved_bound_paints(clone, previous.as_ref())?;
        }
        Ok(clone)
    }

    /// `cloneSubtree(sourceId, parentId, overrides, copies)` (graph.ts:1023), depth first with an
    /// explicit stack. Each level walks its source's live child list, as the TS loop does, so a
    /// clone appended to its own source is cloned again until the depth runs out.
    fn clone_subtree(
        &mut self,
        source: &JsString,
        parent: &JsString,
        overrides: &NodePatch,
        copies: &mut IndexMap<JsString, JsString>,
    ) -> GraphResult<Option<JsString>> {
        let Some(first) = self.clone_one(source, parent, overrides, copies)? else {
            return Ok(None);
        };
        let mut frames: Vec<(JsString, JsString, usize)> = vec![(source.clone(), first.clone(), 0)];
        while let Some((src, clone, index)) = frames.last_mut() {
            let Some(child) = self
                .nodes
                .get(src)
                .and_then(|n| child_ids(n).get(*index))
                .cloned()
            else {
                frames.pop();
                continue;
            };
            *index += 1;
            let clone = clone.clone();
            if !self.nodes.contains_key(&child) {
                continue;
            }
            if frames.len() >= CLONE_DEPTH_LIMIT {
                return Err("RangeError: Maximum call stack size exceeded".into());
            }
            if let Some(next) = self.clone_one(&child, &clone, &NodePatch::default(), copies)? {
                frames.push((child, next, 0));
            }
        }
        Ok(Some(first))
    }

    /// One level of `cloneSubtree`: the copy of `source` under `parent`, without its children.
    fn clone_one(
        &mut self,
        source: &JsString,
        parent: &JsString,
        overrides: &NodePatch,
        copies: &mut IndexMap<JsString, JsString>,
    ) -> GraphResult<Option<JsString>> {
        let Some(src) = self.nodes.get(source) else {
            return Ok(None);
        };
        let mut props = to_patch(src);
        let kind = kind_of(src);
        let src_id = src.id.value().cloned().unwrap_or_default();
        let marked = truthy_id(&src.status).is_some();
        for key in ["id", "parentId", "childIds"] {
            props.drop_key(key);
        }
        for f in &mut props.0 {
            if let NodeField::Source(Slot::Value(meta)) = f {
                meta.id = None;
                meta.order_key = None;
            }
        }
        props.put(NodeField::Status(Slot::Value(None)));
        for f in &mut props.0 {
            if let NodeField::Vectornetwork(Slot::Value(Some(network))) = f {
                network.rebuild_regions();
            }
        }
        r::without_variation_stand_in(&mut props);
        let clone = self.create_node(kind, parent, &props.spread(overrides))?;
        self.copy_applied_bound_paints(&src_id, &clone);
        copies.insert(src_id, clone.clone());
        if marked {
            self.mark_source_fields_edited(&clone, &["status".to_owned()], false)?;
        }
        Ok(Some(clone))
    }

    /// `Instances.retargetCopiedOverrides(graph, copies)` (instances/index.ts:322).
    fn retarget_copied_overrides(
        &mut self,
        copies: &IndexMap<JsString, JsString>,
    ) -> GraphResult<()> {
        for id in copies.values() {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            let Field::Value(state) = &node.instance_overrides else {
                continue;
            };
            if kind_of(node) != "INSTANCE" || state.descendants.is_empty() {
                continue;
            }
            let mut next = state.clone();
            let mut descendants: Vec<(JsString, _)> = Vec::new();
            for (target, fields) in &state.descendants {
                let key = copies.get(target).unwrap_or(target).clone();
                match descendants.iter_mut().find(|(k, _)| *k == key) {
                    Some(slot) => slot.1 = fields.clone(),
                    None => descendants.push((key, fields.clone())),
                }
            }
            next.descendants = descendants;
            let changes = NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(next))]);
            self.update_node(&id.clone(), changes)?;
        }
        Ok(())
    }

    /// Replaces the node table, as loaders do (`replaceTables`): the instance index and the
    /// connector set are rebuilt, the position cache cleared, and nothing delivered.
    pub fn replace_nodes(&mut self, nodes: IndexMap<JsString, SceneNode>, root_id: JsString) {
        self.replace_layers(nodes.into(), root_id);
    }

    fn replace_layers(&mut self, nodes: Layers, root_id: JsString) {
        self.snapshot_pending(None);
        self.instance_index.clear();
        self.connector_ids.clear();
        for (id, node) in nodes.iter() {
            match kind_of(node) {
                "CONNECTOR" => {
                    self.connector_ids.insert(id.clone());
                }
                "INSTANCE" => {
                    if let Some(component) = truthy_id(&node.component_id) {
                        self.instance_index
                            .entry(component.clone())
                            .or_default()
                            .insert(id.clone());
                    }
                }
                _ => {}
            }
        }
        self.nodes = nodes;
        self.root_id = root_id;
        self.abs_pos_cache.clear();
        self.vars.forget_all();
    }
}

impl LayoutWrites {
    /// `record(node, changes, edit)` (layout/writes.ts:27).
    fn record(&mut self, id: &JsString, node: &SceneNode, changes: &NodePatch, edit: bool) {
        let layer = self.layers.entry(id.clone()).or_default();
        for field in &changes.0 {
            let key = field.name();
            let now = get(node, key);
            if !layer.before.iter().any(|(k, _)| *k == key) {
                layer.before.push((key, now.clone()));
            }
            let fresh_same = match (&now, field) {
                (_, f) if values::value_text(f).starts_with(['[', '{']) && !is_marker(f) => false,
                (now, f) => same_value(key, now.as_ref(), Some(f)),
            };
            if !fresh_same && !layer.changed.contains(&key) {
                layer.changed.push(key);
            }
            if edit
                && ["x", "y", "rotation", "flipX", "flipY", "width", "height"].contains(&key)
                && !layer.edited.contains(&key)
            {
                layer.edited.push(key);
            }
        }
    }
}

/// Whether a field's text is a value marker (`undefined` or a special number), not an object.
fn is_marker(field: &NodeField) -> bool {
    let text = values::value_text(field);
    text.starts_with(r#"{"$undefined""#) || text.starts_with(r#"{"$num""#)
}

fn is_undefined(field: &NodeField) -> bool {
    fields::holds_undefined(field)
}

fn normalize_patch_effects(patch: &mut NodePatch) {
    for field in &mut patch.0 {
        if let NodeField::Effects(Slot::Value(effects)) = field {
            r::normalize_effects(effects);
        }
    }
}
