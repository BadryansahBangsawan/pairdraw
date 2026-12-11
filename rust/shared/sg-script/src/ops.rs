//! Reading and applying one operation (`Run.apply`, core.ts:401), and the final output.

use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexMap;
use js_json::Json;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::value::{Path, unknown_field};
use scene_graph::types::{
    JsString, NodePatch, SceneNode, decode_node, decode_node_patch, encode_node, read_spelled,
};

use super::encode::{UNDEFINED, enc_id_field, enc_ids, enc_js, enc_num, enc_units};
use super::{CHANGE_HOOKS, Kind, Listener, Listeners, NODE_EVENTS, own};

/// A recorder's check of each node event it receives, run at delivery as a TS handler would run:
/// an error is the handler throwing (see [`Script::record_node_events`]).
pub type RecordCheck = fn(&scene_graph::scene::NodeEvent) -> R<()>;

/// A node event a slice's recorder received, with the node it names as the graph held it when the
/// op that delivered the event ended (`None` until then; `Some(None)` for a node gone by then).
#[derive(Clone, Debug)]
pub struct RecordedEvent {
    pub event: scene_graph::scene::NodeEvent,
    /// The graph's scope flags when the event was delivered.
    pub flags: scene_graph::scene::Flags,
    pub after_op: Option<Option<Box<SceneNode>>>,
}

/// One operation's members, in script order.
pub type Op<'a> = &'a [(Vec<u16>, Json)];
type R<T> = Result<T, String>;

/// A slice driver's own operations (`extraOps` in `core.ts`): `Some(result)` when it handles the
/// op named `name`, the result being the encoded value or the error text; `None` leaves the op to
/// S1. It runs before S1 looks at the name, and may run nested lists through [`Script::nested`].
pub type ExtraOps = fn(&mut Script, &mut Graph, &str, Op<'_>) -> Option<R<String>>;

/// The [`ExtraOps`] of the plain S1 driver: none.
pub fn no_extra_ops(_: &mut Script, _: &mut Graph, _: &str, _: Op<'_>) -> Option<R<String>> {
    None
}

/// The op argument readers S1 uses, with S1's error texts, for slice drivers.
pub mod read {
    pub use super::{
        field, invalid, node_fields, num, op_list, optional_bool, optional_num, optional_text,
        refuse_clone_into_own_subtree, text, text_list, text_or_null, units_text,
    };
}

/// Members of `SceneGraph` left to a later slice (`LATER_SLICES`).
const LATER_SLICES: [(&str, &str); 45] = [
    ("addVariable", "S3"),
    ("removeVariable", "S3"),
    ("updateVariable", "S3"),
    ("updateVariableCollection", "S3"),
    ("addCollection", "S3"),
    ("createVariable", "S3"),
    ("createCollection", "S3"),
    ("createMode", "S3"),
    ("removeCollection", "S3"),
    ("getActiveModeId", "S3"),
    ("getNodeVariableModeId", "S3"),
    ("setActiveMode", "S3"),
    ("addMode", "S3"),
    ("removeMode", "S3"),
    ("renameMode", "S3"),
    ("setDefaultMode", "S3"),
    ("resolveVariable", "S3"),
    ("resolveColorVariable", "S3"),
    ("resolveNumberVariable", "S3"),
    ("resolveColorVariableForNode", "S3"),
    ("resolveNumberVariableForNode", "S3"),
    ("resolveVariableForNode", "S3"),
    ("resolveStringVariableForNode", "S3"),
    ("getVariablesForCollection", "S3"),
    ("getVariablesByType", "S3"),
    ("getLiveVariables", "S3"),
    ("getLiveCollections", "S3"),
    ("bindVariable", "S3"),
    ("unbindVariable", "S3"),
    ("hitTest", "S2"),
    ("hitTestDeep", "S2"),
    ("hitTestSelectable", "S2"),
    ("hitTestOpenContainer", "S2"),
    ("isOpenContainer", "S2"),
    ("isPointInNode", "S2"),
    ("hitTestDropTarget", "S2"),
    ("createInstance", "S4"),
    ("populateInstanceChildren", "S4"),
    ("swapInstanceComponent", "S4"),
    ("syncInstances", "S4"),
    ("syncInstancesTogether", "S4"),
    ("syncInstance", "S4"),
    ("detachInstance", "S4"),
    ("getMainComponent", "S4"),
    ("getInstances", "S4"),
];

/// What `name in LATER_SLICES` finds on `Object.prototype`, as `String()` prints it.
fn prototype_member(name: &str) -> Option<String> {
    match name {
        "__proto__" => Some("[object Object]".into()),
        "constructor" => Some("function Object() { [native code] }".into()),
        "hasOwnProperty"
        | "isPrototypeOf"
        | "propertyIsEnumerable"
        | "toLocaleString"
        | "toString"
        | "valueOf"
        | "__defineGetter__"
        | "__defineSetter__"
        | "__lookupGetter__"
        | "__lookupSetter__" => Some(format!("function {name}() {{ [native code] }}")),
        _ => None,
    }
}

const NODE_TYPES: [&str; 21] = [
    "CANVAS",
    "FRAME",
    "RECTANGLE",
    "ROUNDED_RECTANGLE",
    "ELLIPSE",
    "TEXT",
    "LINE",
    "STAR",
    "POLYGON",
    "VECTOR",
    "BOOLEAN_OPERATION",
    "GROUP",
    "SECTION",
    "COMPONENT",
    "COMPONENT_SET",
    "INSTANCE",
    "CONNECTOR",
    "SHAPE_WITH_TEXT",
    "STICKY",
    "SLICE",
    "SCRIPT",
];

/// `refuseCloneIntoOwnSubtree` (ADR-030): `parent` is `id` or inside its subtree.
pub fn refuse_clone_into_own_subtree(g: &Graph, id: &JsString, parent: &JsString) -> R<()> {
    if g.is_descendant(parent, id) {
        return Err(invalid("cannot clone a layer into its own subtree"));
    }
    Ok(())
}

pub fn invalid(message: impl std::fmt::Display) -> String {
    format!("InvalidOp: {message}")
}

pub fn field<'a>(op: Op<'a>, key: &str) -> Option<&'a Json> {
    op.iter()
        .find(|(k, _)| k.iter().copied().eq(key.encode_utf16()))
        .map(|(_, v)| v)
}

pub fn units_text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// `text(op, key)`.
pub fn text(op: Op<'_>, key: &str) -> R<JsString> {
    match field(op, key) {
        Some(Json::Str(s)) => Ok(JsString(s.clone())),
        _ => Err(invalid(format!("\"{key}\" must be a string"))),
    }
}

pub fn optional_text(op: Op<'_>, key: &str) -> R<Option<JsString>> {
    match field(op, key) {
        None => Ok(None),
        Some(_) => text(op, key).map(Some),
    }
}

pub fn text_or_null(op: Op<'_>, key: &str) -> R<Option<JsString>> {
    match field(op, key) {
        Some(Json::Null) => Ok(None),
        _ => text(op, key).map(Some),
    }
}

/// A number with the `$num` markers (`decode`).
fn number(value: Option<&Json>) -> Option<f64> {
    match value? {
        Json::Num(n) => Some(*n),
        Json::Obj(entries) if entries.len() == 1 => {
            let (key, inner) = &entries[0];
            let Json::Str(s) = inner else { return None };
            if units_text(key) != "$num" {
                return None;
            }
            match units_text(s).as_str() {
                "NaN" => Some(f64::NAN),
                "Infinity" => Some(f64::INFINITY),
                "-Infinity" => Some(f64::NEG_INFINITY),
                "-0" => Some(-0.0),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn num(op: Op<'_>, key: &str) -> R<f64> {
    number(field(op, key)).ok_or_else(|| invalid(format!("\"{key}\" must be a number")))
}

pub fn optional_num(op: Op<'_>, key: &str) -> R<Option<f64>> {
    match field(op, key) {
        None => Ok(None),
        Some(_) => num(op, key).map(Some),
    }
}

pub fn optional_bool(op: Op<'_>, key: &str) -> R<Option<bool>> {
    match field(op, key) {
        None => Ok(None),
        Some(Json::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(invalid(format!("\"{key}\" must be a boolean"))),
    }
}

/// `textList(op, key)`: missing or null reads as an empty list.
pub fn text_list(op: Op<'_>, key: &str) -> R<Vec<String>> {
    match field(op, key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(s) => Ok(units_text(s)),
                _ => Err(()),
            })
            .collect::<Result<_, ()>>()
            .map_err(|()| invalid(format!("\"{key}\" must be a list of strings"))),
        Some(_) => Err(invalid(format!("\"{key}\" must be a list of strings"))),
    }
}

/// The first name in `key` that is not a `SceneNode` member, as the checker reports it.
fn check_node_keys(op: Op<'_>, key: &str) -> R<()> {
    let Some(Json::Arr(items)) = field(op, key) else {
        return Ok(());
    };
    for item in items {
        if let Json::Str(units) = item
            && !scene_graph::scene::fields::FIELD_NAMES.contains(&units_text(units).as_str())
        {
            return Err(unknown_field(&Path::Member(&Path::Root, units)));
        }
    }
    Ok(())
}

pub fn op_list<'a>(op: Op<'a>) -> R<&'a [Json]> {
    match field(op, "ops") {
        None | Some(Json::Null) => Ok(&[]),
        Some(Json::Arr(items)) => Ok(items),
        Some(_) => Err(invalid("\"ops\" must be a list")),
    }
}

/// Whether `decode(value)` is an object (`isRecord`): a plain object, a `Map`, a `Set` or bytes.
fn decodes_to_record(value: &Json) -> bool {
    let Json::Obj(entries) = value else {
        return false;
    };
    if entries.len() != 1 {
        return true;
    }
    let (key, inner) = &entries[0];
    match units_text(key).as_str() {
        "$undefined" => *inner != Json::Bool(true),
        "$num" => number(Some(value)).is_none(),
        _ => true,
    }
}

/// Marker JSON text of a script value, for the typed decoders.
/// `value` as marker JSON text that reads back as the same value: `-0`, which `JSON.stringify`
/// writes as `0`, goes out as its `{"$num":"-0"}` marker. Lone surrogates already survive as
/// `\uXXXX` escapes, so the text is plain ASCII where it is not valid UTF-16.
fn json_text(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(&keep_negative_zero(value)))
}

fn keep_negative_zero(value: &Json) -> Json {
    match value {
        Json::Num(n) if *n == 0.0 && n.is_sign_negative() => Json::Obj(vec![(
            "$num".encode_utf16().collect(),
            Json::Str("-0".encode_utf16().collect()),
        )]),
        Json::Arr(items) => Json::Arr(items.iter().map(keep_negative_zero).collect()),
        Json::Obj(entries) => Json::Obj(
            entries
                .iter()
                .map(|(key, item)| (key.clone(), keep_negative_zero(item)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `nodeFields(op, key)` (core.ts:186): the fields, checked against the node types.
pub fn node_fields(op: Op<'_>, key: &str) -> R<NodePatch> {
    let value = match field(op, key) {
        None | Some(Json::Null) => return Ok(NodePatch::default()),
        Some(value) => value,
    };
    if !decodes_to_record(value) {
        return Err(invalid(format!("\"{key}\" must be an object")));
    }
    // The checker's error, `InvalidField: <path>: <problem>`, is the op's error.
    decode_node_patch(&json_text(value))
}

fn node_type(op: Op<'_>) -> R<String> {
    let kind = units_text(&text(op, "type")?.0);
    if NODE_TYPES.contains(&kind.as_str()) {
        Ok(kind)
    } else {
        Err(invalid("unsupported node type"))
    }
}

/// `nodeId(node)`: the id, or `undefined` for no node.
fn node_id(id: Option<&JsString>) -> String {
    id.map_or_else(|| UNDEFINED.to_owned(), enc_js)
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

/// One recorder's log, read while an op runs ([`Script::recorder_log`]).
#[derive(Clone)]
pub struct RecorderLog {
    listeners: Rc<RefCell<Listeners>>,
    handle: usize,
}

impl RecorderLog {
    /// The events the recorder received since the last take, oldest first, as
    /// [`Script::take_recorded`] returns them. Must not run while the graph delivers an event.
    pub fn take(&self) -> Vec<RecordedEvent> {
        self.listeners
            .borrow_mut()
            .logs
            .get_mut(self.handle)
            .map(std::mem::take)
            .unwrap_or_default()
    }
}

impl std::fmt::Debug for RecorderLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecorderLog")
            .field("handle", &self.handle)
            .finish()
    }
}

/// A script run: its results so far, the listeners the script holds and the slice's extra ops.
pub struct Script {
    results: Vec<String>,
    listeners: Rc<RefCell<Listeners>>,
    imported: Rc<RefCell<u64>>,
    extra: ExtraOps,
    /// A slice driver's own state for this script ([`Script::with_slice_state`]).
    slice: Option<Box<dyn std::any::Any>>,
}

impl Script {
    pub(crate) fn new(listeners: Rc<RefCell<Listeners>>, extra: ExtraOps) -> Self {
        Script {
            results: Vec::new(),
            listeners,
            imported: Rc::new(RefCell::new(0)),
            extra,
            slice: None,
        }
    }

    /// `runOne(op, rethrow)` (core.ts:323).
    pub(crate) fn run_one(&mut self, graph: &mut Graph, op: &Json, rethrow: bool) -> R<()> {
        let applied = self.apply(graph, op);
        self.listeners.borrow_mut().settle(graph);
        match applied {
            Ok(value) => {
                self.results.push(format!("{{\"ok\":{value}}}"));
                Ok(())
            }
            Err(error) => {
                self.results.push(format!(
                    "{{\"error\":{}}}",
                    enc_units(&read_spelled(&error))
                ));
                if rethrow { Err(error) } else { Ok(()) }
            }
        }
    }

    /// Runs a scope's nested `ops`: each records its result, and the first error ends the list and
    /// is returned (`nested(ops)` in `core.ts`).
    pub fn nested(&mut self, graph: &mut Graph, ops: &[Json]) -> R<()> {
        for op in ops {
            self.run_one(graph, op, true)?;
        }
        Ok(())
    }

    /// Adds a recorder after the listeners the script holds, as a TS module subscribing with
    /// `graph.onNodeEvents` would: it receives the node events named in `events` in its place in
    /// the listener order, runs `check` on each (an error is the handler throwing), and keeps
    /// them for [`Script::take_recorded`]. Returns the recorder's handle.
    pub fn record_node_events(&mut self, events: &[&str], check: RecordCheck) -> usize {
        let mut listeners = self.listeners.borrow_mut();
        let log = listeners.logs.len();
        listeners.logs.push(Vec::new());
        listeners.list.push(Listener {
            name: JsString::default(),
            kind: Kind::Record {
                events: own(events),
                log,
                check,
            },
            throws: None,
        });
        log
    }

    /// The events recorder `handle` received since the last call, oldest first. Events of the
    /// op still running come back without their `after_op` node.
    pub fn take_recorded(&mut self, handle: usize) -> Vec<RecordedEvent> {
        self.listeners
            .borrow_mut()
            .logs
            .get_mut(handle)
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// A live view of recorder `handle`'s log that a slice keeps beside its own state, so code
    /// running mid-op (with the slice state taken out of the script) can read the events
    /// delivered so far, as a TS handler sees each edit as it lands.
    pub fn recorder_log(&self, handle: usize) -> RecorderLog {
        RecorderLog {
            listeners: Rc::clone(&self.listeners),
            handle,
        }
    }

    /// Runs `f` with the slice driver's state of type `T` for this script, made with
    /// `T::default()` on first use, the way a TS module keeps per-graph state in a `WeakMap`.
    pub fn with_slice_state<T: std::any::Any + Default, V>(
        &mut self,
        f: impl FnOnce(&mut Self, &mut T) -> V,
    ) -> V {
        let mut state: Box<T> = self
            .slice
            .take()
            .and_then(|b| b.downcast::<T>().ok())
            .unwrap_or_default();
        let value = f(self, &mut state);
        self.slice = Some(state);
        value
    }

    fn named(listener: &Listener, name: &JsString) -> bool {
        !matches!(listener.kind, Kind::Record { .. }) && listener.name == *name
    }

    fn claim(&self, name: &JsString) -> R<()> {
        if self
            .listeners
            .borrow()
            .list
            .iter()
            .any(|l| Self::named(l, name))
        {
            return Err(invalid(format!(
                "listener \"{}\" already exists",
                name.spelled()
            )));
        }
        Ok(())
    }

    fn unsubscribe(&mut self, graph: &mut Graph, name: &JsString) -> R<()> {
        let mut listeners = self.listeners.borrow_mut();
        let Some(at) = listeners.list.iter().position(|l| Self::named(l, name)) else {
            return Err(invalid(format!("no listener \"{}\"", name.spelled())));
        };
        let listener = listeners.list.remove(at);
        if let Kind::Changes(observer, _) = listener.kind {
            graph.unobserve_node_changes(observer);
        }
        Ok(())
    }

    /// The generator `applyImportedStateDuring` takes, by name.
    fn id_generator(&self, name: Option<JsString>) -> R<Option<IdGen>> {
        let Some(name) = name else { return Ok(None) };
        match units_text(&name.0).as_str() {
            "imported" => {
                let counter = Rc::clone(&self.imported);
                Ok(Some(Rc::new(RefCell::new(move |_: &Graph| {
                    *counter.borrow_mut() += 1;
                    format!("i:{}", counter.borrow())
                }))))
            }
            "taken" => Ok(Some(Rc::new(RefCell::new(|g: &Graph| {
                units_text(&g.root_id().0)
            })))),
            _ => Err(invalid(format!(
                "unknown id generator \"{}\"",
                name.spelled()
            ))),
        }
    }

    fn load_snapshot(&mut self, graph: &mut Graph, op: Op<'_>) -> R<()> {
        let Some(Json::Arr(items)) = field(op, "nodes") else {
            return Err(invalid("\"nodes\" must be a list"));
        };
        let mut table: IndexMap<JsString, SceneNode> = IndexMap::new();
        for item in items {
            // `checkNode` on the decoded item; the error is the checker's own.
            let node = decode_node(&json_text(item))?;
            let (Some(id), Some(_)) = (node.id.value().cloned(), node.type_.value()) else {
                return Err(invalid("a snapshot node needs an id and a type"));
            };
            table.insert(id, node);
        }
        let root = text(op, "rootId")?;
        if !table.contains_key(&root) {
            return Err(invalid("the snapshot has no root node"));
        }
        graph.replace_nodes(table, root);
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one case per operation, as in core.ts"
    )]
    fn apply(&mut self, g: &mut Graph, raw: &Json) -> R<String> {
        let Json::Obj(entries) = raw else {
            return Err(invalid("an operation must be an object"));
        };
        let op: Op<'_> = entries;
        let name = match field(op, "op") {
            Some(Json::Str(s)) => Some(units_text(s)),
            _ => None,
        };
        if let Some(name) = &name
            && let Some(result) = (self.extra)(self, g, name, op)
        {
            return result;
        }
        if let Some(name) = &name {
            if let Some((_, slice)) = LATER_SLICES.iter().find(|(n, _)| n == name) {
                return Err(invalid(format!("{name} belongs to slice {slice}")));
            }
            if let Some(member) = prototype_member(name) {
                return Err(invalid(format!("{name} belongs to slice {member}")));
            }
        }
        let undefined = || Ok(UNDEFINED.to_owned());
        match name.as_deref().unwrap_or("") {
            "getPages" => {
                let include = optional_bool(op, "includeInternal")?.unwrap_or(false);
                Ok(enc_ids(&g.get_pages(include)))
            }
            "getAllNodes" => {
                let ids: Vec<String> = g.nodes().map(|n| enc_id_field(&n.id)).collect();
                Ok(format!("[{}]", ids.join(",")))
            }
            "getNode" => Ok(g
                .node(&text(op, "id")?)
                .map_or_else(|| UNDEFINED.to_owned(), encode_node)),
            "countDescendants" => Ok(enc_num(g.count_descendants(&text(op, "id")?))),
            "getChildren" => Ok(enc_ids(&g.get_children(&text(op, "id")?))),
            "isContainer" => Ok(bool_text(g.is_container(&text(op, "id")?))),
            "isDescendant" => {
                let id = text(op, "id")?;
                Ok(bool_text(g.is_descendant(&id, &text(op, "ancestor")?)))
            }
            "closest" => {
                let id = text(op, "id")?;
                let mut matches = matcher(&units_text(&text(op, "match")?.0))?;
                Ok(node_id(g.closest(&id, &mut *matches)?.as_ref()))
            }
            "pageOf" => Ok(g
                .page_of(&text(op, "id")?)
                .map_or_else(|| "null".to_owned(), |id| enc_js(&id))),
            "getAbsolutePosition" => {
                let (x, y) = g.get_absolute_position(&text(op, "id")?);
                Ok(format!("{{\"x\":{},\"y\":{}}}", enc_num(x), enc_num(y)))
            }
            "getAbsoluteBounds" => {
                let [x, y, w, h] = g.get_absolute_bounds(&text(op, "id")?);
                Ok(format!(
                    "{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}",
                    enc_num(x),
                    enc_num(y),
                    enc_num(w),
                    enc_num(h)
                ))
            }
            "isEntityIdTaken" => Ok(bool_text(g.is_entity_id_taken(&text(op, "id")?))),
            "flattenTree" => {
                let parent = optional_text(op, "parentId")?;
                let depth = optional_num(op, "depth")?.unwrap_or(0.0);
                let items: Vec<String> = g
                    .flatten_tree(parent.as_ref(), depth)
                    .iter()
                    .map(|(id, d)| format!("{{\"id\":{},\"depth\":{}}}", enc_js(id), enc_num(*d)))
                    .collect();
                Ok(format!("[{}]", items.join(",")))
            }
            "clearAbsPosCache" => {
                g.clear_abs_pos_cache();
                undefined()
            }
            "isPreservingSourceMetadata" => Ok(bool_text(g.flags().source_metadata)),
            "isApplyingImportedState" => Ok(bool_text(g.flags().imported_state)),
            "isApplyingComponentDerived" => Ok(bool_text(g.flags().component_derived)),
            "isApplyingDerivedLayout" => Ok(bool_text(g.flags().derived_layout)),
            "isApplyingLayout" => Ok(bool_text(g.flags().layout)),
            "addPage" => Ok(enc_js(&g.add_page(&text(op, "name")?)?)),
            "createNode" => {
                let kind = node_type(op)?;
                let parent = text(op, "parent")?;
                let overrides = node_fields(op, "overrides")?;
                Ok(enc_js(&g.create_node(&kind, &parent, &overrides)?))
            }
            "createNodeWithId" => {
                let id = text(op, "id")?;
                let kind = node_type(op)?;
                let parent = text_or_null(op, "parent")?;
                let overrides = node_fields(op, "overrides")?;
                Ok(enc_js(&g.create_node_with_id(
                    &id,
                    &kind,
                    parent.as_ref(),
                    &overrides,
                )?))
            }
            "cloneTree" => {
                let id = text(op, "id")?;
                let parent = text(op, "parent")?;
                let overrides = node_fields(op, "overrides")?;
                refuse_clone_into_own_subtree(g, &id, &parent)?;
                Ok(g.clone_tree(&id, &parent, &overrides)?
                    .map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            }
            "entityIdMinter" => {
                let count = num(op, "count")?;
                if count.fract() != 0.0 || !(0.0..=100.0).contains(&count) {
                    return Err(invalid("\"count\" must be an integer from 0 to 100"));
                }
                Ok(enc_ids(&g.mint_entity_ids(count as usize)?))
            }
            "updateNode" => {
                let id = text(op, "id")?;
                g.update_node(&id, node_fields(op, "changes")?)?;
                undefined()
            }
            "updateNodePreview" => {
                let id = text(op, "id")?;
                g.update_node_preview(&id, node_fields(op, "changes")?)?;
                undefined()
            }
            "updateNodePositionPreview" => {
                let id = text(op, "id")?;
                let x = num(op, "x")?;
                g.update_node_position_preview(&id, x, num(op, "y")?)?;
                undefined()
            }
            "restoreNodeProperties" => {
                let absent = text_list(op, "absent")?;
                check_node_keys(op, "absent")?;
                let id = text(op, "id")?;
                g.restore_node_properties(&id, node_fields(op, "changes")?, &absent)?;
                undefined()
            }
            "reparentNode" => {
                let id = text(op, "id")?;
                g.reparent_node(&id, &text(op, "parent")?)?;
                undefined()
            }
            "insertChildAt" => {
                let id = text(op, "id")?;
                let parent = text(op, "parent")?;
                g.insert_child_at(&id, &parent, num(op, "index")?)?;
                undefined()
            }
            "deleteNode" => {
                g.delete_node(&text(op, "id")?)?;
                undefined()
            }
            "loadSnapshot" => {
                self.load_snapshot(g, op)?;
                undefined()
            }
            "takeSourceMarks" => {
                let marks: Vec<String> = g
                    .take_source_marks()
                    .iter()
                    .map(|(id, f)| format!("[{},{}]", enc_js(id), enc_js(f)))
                    .collect();
                Ok(format!("[{}]", marks.join(",")))
            }
            "addSourceMarks" => {
                let id = text(op, "id")?;
                g.add_source_marks(&id, &text_list(op, "fields")?)?;
                undefined()
            }
            "removeSourceMarks" => {
                let id = text(op, "id")?;
                g.remove_source_marks(&id, &text_list(op, "fields")?)?;
                undefined()
            }
            "onNodeEvents" => {
                let name = text(op, "name")?;
                let events = if field(op, "events").is_none() {
                    own(&NODE_EVENTS)
                } else {
                    text_list(op, "events")?
                };
                let throws = optional_text(op, "throws")?.map(|t| units_text(&t.0));
                self.claim(&name)?;
                self.listeners.borrow_mut().list.push(Listener {
                    name,
                    kind: Kind::Events(events),
                    throws,
                });
                undefined()
            }
            "observeNodeChanges" => {
                let name = text(op, "name")?;
                let hooks = if field(op, "hooks").is_none() {
                    own(&CHANGE_HOOKS)
                } else {
                    text_list(op, "hooks")?
                };
                let throws = optional_text(op, "throws")?.map(|t| units_text(&t.0));
                self.claim(&name)?;
                let observer = g.observe_node_changes();
                self.listeners.borrow_mut().list.push(Listener {
                    name,
                    kind: Kind::Changes(observer, hooks),
                    throws,
                });
                undefined()
            }
            "unsubscribe" => {
                let name = text(op, "name")?;
                self.unsubscribe(g, &name)?;
                undefined()
            }
            "willChangeNode" => {
                g.will_change_node(&text(op, "id")?)?;
                undefined()
            }
            "willChangeVariables" => {
                g.will_change_variables()?;
                undefined()
            }
            "withLayoutMutations" => {
                let ops = op_list(op)?;
                g.with_layout_mutations(|g| self.nested(g, ops))?;
                undefined()
            }
            "applyDerivedLayoutDuring" => {
                let ops = op_list(op)?;
                g.apply_derived_layout_during(|g| self.nested(g, ops))?;
                undefined()
            }
            "applyComponentDerivedDuring" => {
                let ops = op_list(op)?;
                g.apply_component_derived_during(|g| self.nested(g, ops))?;
                undefined()
            }
            "preserveSourceMetadataDuring" => {
                let ops = op_list(op)?;
                g.preserve_source_metadata_during(|g| self.nested(g, ops))?;
                undefined()
            }
            "applyImportedStateDuring" => {
                let ops = op_list(op)?;
                let generator = self.id_generator(optional_text(op, "generator")?)?;
                g.apply_imported_state_during(generator, |g| self.nested(g, ops))?;
                undefined()
            }
            "withBufferedEvents" => {
                let ops = op_list(op)?;
                g.with_buffered_events(|g| self.nested(g, ops))?;
                undefined()
            }
            "runOutsideEdits" => {
                let ops = op_list(op)?;
                g.run_outside_edits(|g| self.nested(g, ops))?;
                undefined()
            }
            "runPreviewUpdates" => {
                let observer = optional_text(op, "observer")?;
                if let Some(name) = &observer
                    && *name != *"record"
                {
                    return Err(invalid(format!(
                        "unknown preview observer \"{}\"",
                        name.spelled()
                    )));
                }
                let ops = op_list(op)?;
                g.run_preview_updates(observer.is_some(), |g| self.nested(g, ops))?;
                undefined()
            }
            "throw" => Err(format!("Error: {}", text(op, "message")?.spelled())),
            "waitOutsideEdit" => Err(invalid(
                "waitOutsideEdit is async and has no synchronous driver op",
            )),
            _ => Err(invalid("unknown operation")),
        }
    }

    /// `output()` (core.ts:584).
    pub(crate) fn output(&self, g: &Graph) -> String {
        let index: Vec<String> = g
            .instance_index()
            .iter()
            .map(|(component, set)| {
                let items: Vec<String> = set.iter().map(enc_js).collect();
                format!("[{},{{\"$set\":[{}]}}]", enc_js(component), items.join(","))
            })
            .collect();
        let connectors: Vec<String> = g.connector_ids().iter().map(enc_js).collect();
        let nodes: Vec<String> = g.nodes().map(encode_node).collect();
        let listeners = self.listeners.borrow();
        format!(
            "{{\"results\":[{}],\"events\":[{}],\"rootId\":{},\"state\":{{\"positionPreviewVersion\":{},\"instanceIndex\":{{\"$map\":[{}]}},\"connectorIds\":{{\"$set\":[{}]}}}},\"nodes\":[{}]}}",
            self.results.join(","),
            listeners.events.join(","),
            enc_units(&g.root_id().0),
            enc_num(g.position_preview_version()),
            index.join(","),
            connectors.join(","),
            nodes.join(",")
        )
    }
}

type Matcher = Box<dyn FnMut(&Graph, &SceneNode) -> R<bool>>;

/// The predicate `closest` takes, by name (core.ts:282).
fn matcher(name: &str) -> R<Matcher> {
    let kind = |node: &SceneNode| node.type_.value().map_or("", |t| t.as_str());
    Ok(match name {
        "page" => Box::new(move |_, n| Ok(kind(n) == "CANVAS")),
        "frame" => Box::new(move |_, n| Ok(kind(n) == "FRAME")),
        "container" => Box::new(|g, n| Ok(n.id.value().is_some_and(|id| g.is_container(id)))),
        "root" => Box::new(|g, n| Ok(n.id.value() == Some(g.root_id()))),
        "always" => Box::new(|_, _| Ok(true)),
        "never" => Box::new(|_, _| Ok(false)),
        "throws" => Box::new(|_, _| Err("Error: match threw".to_owned())),
        _ => return Err(invalid(format!("unknown match \"{name}\""))),
    })
}
