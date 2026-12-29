//! Port of `materializeInstance` of `instance-overrides/materialize-instance.ts`, with the
//! override recording of `bindings/variables.ts` and the claim resolution of
//! `occurrence/path.ts` it runs.
//!
//! An occurrence is told apart by the `index` it had when the tree was read (pre-order, the
//! root first), as in `occurrence.rs`. Layers are named by id; maps from occurrences to layers
//! keep insertion order, as the `Map`s of the original do.
//!
//! Not ported: `shareUnchanged`, which swaps a layer's field for its source layer's equal object.
//! Values here are copies, so the swap changes nothing a reader can see.

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use indexmap::IndexMap;
use js_json::Json;
use js_value::{JsObject, JsValue, units};
use scene_graph::scene::Graph;
use scene_graph::scene::instances::set_instance_override;
use scene_graph::types::{
    Field, JsString, NodeField, NodePatch, SceneNode, Slot, Val, decode_node_patch_val,
    encode_node_patch,
};
use serde_json::{Map, Value, json};

use crate::interpret::occ::PClaim;
use crate::interpret::props::{Props, grid_position};
use fig_import::blobs::Blobs;
use fig_import::convert::{map_grid_child_align, node_change_to_props};
use fig_import::path_text::scale_geometry_paths;
use fig_import::rec::{chain, get, gn, n, strict_eq, thrown, truthy};
use fig_import::scales::{numeric_variable_assignment_scales, numeric_variable_binding_scales};
use fig_import::variable::{scene_field_for, variable_consumption_entries};

type R<T> = Result<T, String>;

fn err<T>(message: impl AsRef<str>) -> R<T> {
    Err(format!("Error: {}", message.as_ref()))
}

fn invalid<T>(message: String) -> R<T> {
    Err(format!("InvalidOp: {message}"))
}

/// `InstanceOccurrence`, with what materializing reads.
#[derive(Clone, Debug)]
pub struct Occ {
    pub index: usize,
    pub source_id: String,
    pub override_key: Option<Value>,
    pub main_component_id: Option<String>,
    pub main_component_override_key: Option<Value>,
    pub source_component_override_key: Option<Value>,
    pub source_component_id: Option<Value>,
    pub properties: Props,
    pub children: Vec<Occ>,
    pub property_claims: Vec<Rc<PClaim>>,
    /// `(origin, field)` of each binding claim.
    pub binding_claims: Vec<(String, String)>,
    pub derived_size: Option<(f64, f64)>,
    pub inherited_outline_scale: Option<((f64, f64), (f64, f64))>,
    pub layout_scale: Option<f64>,
    pub variable_binding_scales: Option<Value>,
    pub slot_content_id: Option<String>,
}

fn pre_order<'a>(occurrence: &'a Occ, into: &mut Vec<&'a Occ>) {
    into.push(occurrence);
    for child in &occurrence.children {
        pre_order(child, into);
    }
}

type Make<'a, T> = Box<dyn Fn(Vec<&'a Occ>) -> Vec<T> + 'a>;

/// What is made of occurrences, some ahead of the one that is asked for: on several threads.
pub struct Ahead<'a, T> {
    rest: std::vec::IntoIter<&'a Occ>,
    ready: VecDeque<(*const Occ, T)>,
    make: Make<'a, T>,
}

impl<'a, T: Send + 'static> Ahead<'a, T> {
    /// So many records stand in memory as values, beside what is made of them.
    const AT_ONCE: usize = 512;

    /// `take` says what of an occurrence `make` works on; only `make` runs on other threads.
    pub fn new<I: Send + 'static>(
        occurrences: Vec<&'a Occ>,
        blobs: &Rc<Blobs>,
        take: impl Fn(&'a Occ) -> I + 'a,
        make: impl Fn(I, &Blobs) -> T + Send + Sync + 'static,
    ) -> Self {
        let (blobs, make) = (Rc::clone(blobs), Arc::new(make));
        Ahead {
            rest: occurrences.into_iter(),
            ready: VecDeque::new(),
            make: Box::new(move |occurrences| {
                let make = Arc::clone(&make);
                let items = occurrences.into_iter().map(&take).collect();
                blobs.make_all(items, move |item, blobs| make(item, blobs))
            }),
        }
    }

    /// What was made of an occurrence. They are asked for in the order given; one may be left out.
    pub fn of(&mut self, occurrence: &Occ) -> Option<T> {
        loop {
            while let Some((of, made)) = self.ready.pop_front() {
                if std::ptr::eq(of, occurrence) {
                    return Some(made);
                }
            }
            let next: Vec<&'a Occ> = self.rest.by_ref().take(Self::AT_ONCE).collect();
            if next.is_empty() {
                return None;
            }
            let of = next.iter().copied().map(std::ptr::from_ref);
            let of: Vec<*const Occ> = of.collect();
            self.ready = of.into_iter().zip((self.make)(next)).collect();
        }
    }
}

fn text_of(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn marker(value: &JsValue) -> R<Value> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

fn object<'a>(value: &'a JsValue, label: &str, what: &str) -> R<&'a JsObject> {
    match value {
        JsValue::Object(o) => Ok(o),
        _ => invalid(format!("{label}{what}")),
    }
}

fn pair(value: Option<&JsValue>, label: &str) -> R<(f64, f64)> {
    match value {
        Some(JsValue::Object(o)) => match (o.get("x"), o.get("y")) {
            (Some(JsValue::Number(x)), Some(JsValue::Number(y))) => Ok((*x, *y)),
            _ => invalid(format!("{label} must be {{x, y}} numbers")),
        },
        _ => invalid(format!("{label} must be {{x, y}} numbers")),
    }
}

fn optional<'a>(o: &'a JsObject, key: &str) -> Option<&'a JsValue> {
    o.get(key).filter(|v| !matches!(v, JsValue::Undefined))
}

fn read_claims(o: &JsObject, label: &str) -> R<Vec<Rc<PClaim>>> {
    let claims: &[JsValue] = match optional(o, "propertyClaims") {
        None => &[],
        Some(JsValue::Array(list)) => list,
        _ => return invalid(format!("{label}.propertyClaims must be an array")),
    };
    let mut out = Vec::new();
    for (at, claim) in claims.iter().enumerate() {
        let bad = || {
            invalid(format!(
                "{label}.propertyClaims[{at}] must be {{path, properties}}"
            ))
        };
        let JsValue::Object(c) = claim else {
            return bad();
        };
        let (Some(JsValue::Array(path)), Some(props @ JsValue::Object(_))) =
            (c.get("path"), c.get("properties"))
        else {
            return bad();
        };
        out.push(Rc::new(PClaim {
            path: path.iter().map(marker).collect::<R<Vec<_>>>()?,
            properties: Props::from_value(marker(props)?),
            ..PClaim::default()
        }));
    }
    Ok(out)
}

fn read_binding_claims(o: &JsObject, label: &str) -> R<Vec<(String, String)>> {
    let claims: &[JsValue] = match optional(o, "bindingClaims") {
        None => &[],
        Some(JsValue::Array(list)) => list,
        _ => return invalid(format!("{label}.bindingClaims must be an array")),
    };
    let mut out = Vec::new();
    for (at, claim) in claims.iter().enumerate() {
        let field = match claim {
            JsValue::Object(c) => c.get("field"),
            _ => None,
        };
        let origin = match claim {
            JsValue::Object(c) => c.get("origin"),
            _ => None,
        };
        let (Some(JsValue::String(field)), Some(JsValue::String(origin))) = (field, origin) else {
            return invalid(format!(
                "{label}.bindingClaims[{at}] must be {{field, origin}}"
            ));
        };
        out.push((text_of(origin), text_of(field)));
    }
    Ok(out)
}

fn guid_key(o: &JsObject, key: &str, label: &str) -> R<Option<Value>> {
    match optional(o, key) {
        None => Ok(None),
        Some(guid @ JsValue::Object(_)) => Ok(Some(marker(guid)?)),
        Some(_) => invalid(format!("{label}.{key} must be a GUID object")),
    }
}

impl Occ {
    /// `readFullTree(raw, label)` of the parity driver.
    pub fn read(value: &JsValue, label: &str) -> R<Occ> {
        fn build(value: &JsValue, label: &str, next: &mut usize) -> R<Occ> {
            let o = object(value, label, " must be an occurrence object")?;
            let Some(JsValue::String(source_id)) = o.get("sourceId") else {
                return invalid(format!("{label}.sourceId must be a string"));
            };
            let main = match o.get("mainComponentId") {
                Some(JsValue::Null) => None,
                Some(JsValue::String(id)) => Some(text_of(id)),
                _ => return invalid(format!("{label}.mainComponentId must be a string or null")),
            };
            let Some(JsValue::Array(children)) = o.get("children") else {
                return invalid(format!("{label}.children must be an array"));
            };
            let Some(properties @ JsValue::Object(_)) = o.get("properties") else {
                return invalid(format!("{label}.properties must be an object"));
            };
            let property_claims = read_claims(o, label)?;
            let binding_claims = read_binding_claims(o, label)?;
            let override_key = guid_key(o, "overrideKey", label)?;
            let main_component_override_key = guid_key(o, "mainComponentOverrideKey", label)?;
            let source_component_override_key = guid_key(o, "sourceComponentOverrideKey", label)?;
            let source_component_id = guid_key(o, "sourceComponentId", label)?;
            let derived_size = match optional(o, "derivedSize") {
                None => None,
                v => Some(pair(v, &format!("{label}.derivedSize"))?),
            };
            let inherited_outline_scale = match optional(o, "inheritedOutlineScale") {
                None => None,
                Some(JsValue::Object(s)) => Some((
                    pair(
                        s.get("fill"),
                        &format!("{label}.inheritedOutlineScale.fill"),
                    )?,
                    pair(
                        s.get("stroke"),
                        &format!("{label}.inheritedOutlineScale.stroke"),
                    )?,
                )),
                Some(_) => {
                    return invalid(format!("{label}.inheritedOutlineScale must be an object"));
                }
            };
            let layout_scale = match optional(o, "layoutScale") {
                None => None,
                Some(JsValue::Number(v)) => Some(*v),
                Some(_) => return invalid(format!("{label}.layoutScale must be a number")),
            };
            let variable_binding_scales = match optional(o, "variableBindingScales") {
                None => None,
                Some(v @ JsValue::Object(_)) => Some(marker(v)?),
                Some(_) => {
                    return invalid(format!("{label}.variableBindingScales must be an object"));
                }
            };
            let slot_content_id = match o.get("slotContentId") {
                Some(JsValue::String(id)) => Some(text_of(id)),
                _ => None,
            };
            let index = *next;
            *next += 1;
            let children = children
                .iter()
                .map(|child| build(child, label, next))
                .collect::<R<Vec<_>>>()?;
            Ok(Occ {
                index,
                source_id: text_of(source_id),
                override_key,
                main_component_id: main,
                main_component_override_key,
                source_component_override_key,
                source_component_id,
                properties: Props::from_value(marker(properties)?),
                children,
                property_claims,
                binding_claims,
                derived_size,
                inherited_outline_scale,
                layout_scale,
                variable_binding_scales,
                slot_content_id,
            })
        }
        build(value, label, &mut 0)
    }

    /// `occurrences(root)`: this occurrence, then each child's, parents first.
    pub fn walk<'a>(&'a self, out: &mut Vec<&'a Occ>) {
        out.push(self);
        for child in &self.children {
            child.walk(out);
        }
    }
}

/// What an occurrence tree needs beyond the graph it is written into.
#[derive(Default)]
pub struct Options {
    /// The blob table, shared between calls.
    pub blobs: std::rc::Rc<Blobs>,
    /// Graph ids for occurrences a component definition already materialized.
    pub source_children: HashMap<usize, JsString>,
    /// Nodes to update in place rather than create.
    pub existing_nodes: IndexMap<usize, JsString>,
    /// The id to create a layer under that is a record of its own.
    pub record_ids: HashMap<usize, JsString>,
}

/// `MaterializedInstance`: the root layer and the layer of each occurrence, in creation order.
pub struct Materialized {
    pub root: JsString,
    pub nodes: IndexMap<usize, JsString>,
}

fn js(text: &str) -> JsString {
    JsString::from(text)
}

fn type_name(graph: &Graph, id: &JsString) -> Option<&'static str> {
    graph.node(id)?.type_.value().map(|t| t.as_str())
}

/// `setInstanceOverride(ownInstanceOverrides(owner), owner.id, node, field, value)`; an
/// `undefined` value is the parameter's default, `true`.
pub(crate) fn set_override(
    graph: &mut Graph,
    owner: &JsString,
    node: &JsString,
    field: &JsString,
    value: JsValue,
) -> R<()> {
    let Some(Field::Value(state)) = graph.node_mut(owner).map(|n| &mut n.instance_overrides) else {
        return Err("TypeError: Cannot read properties of undefined (reading 'self')".to_owned());
    };
    set_instance_override(state, owner, node, field, value);
    Ok(())
}

/// The key order JavaScript gives a value: `template`'s keys first (the object the layer was
/// written from), then the known small shapes (`{r, g, b, a}`, `{value, unit}`, `{x, y}`).
/// Typed values hold their keys in the model's own order, which this undoes.
fn in_js_order(value: JsValue, template: Option<&Value>) -> JsValue {
    match value {
        JsValue::Object(object) => {
            let named = template.and_then(Value::as_object);
            let mut rest: Vec<(Vec<u16>, JsValue)> = object
                .iter()
                .map(|(key, value)| (key.to_vec(), value.clone()))
                .collect();
            let mut ordered: Vec<(Vec<u16>, JsValue)> = Vec::new();
            if let Some(named) = named {
                for key in named.keys() {
                    let units: Vec<u16> = key.encode_utf16().collect();
                    if let Some(at) = rest.iter().position(|(k, _)| *k == units) {
                        ordered.push(rest.remove(at));
                    }
                }
            }
            const SHAPES: [&[&str]; 5] = [
                &["r", "g", "b", "a"],
                &["value", "unit"],
                &["x", "y"],
                // A drop or inner shadow, a blur, then a paint, as `convert.ts` writes them.
                &[
                    "type",
                    "color",
                    "offset",
                    "radius",
                    "spread",
                    "visible",
                    "blendMode",
                    "showShadowBehindNode",
                ],
                &["type", "color", "opacity", "visible", "blendMode"],
            ];
            let text = |k: &[u16]| String::from_utf16_lossy(k);
            if let Some(shape) = SHAPES
                .iter()
                .find(|s| rest.iter().all(|(k, _)| s.contains(&text(k).as_str())))
            {
                rest.sort_by_key(|(k, _)| shape.iter().position(|s| *s == text(k)));
            }
            ordered.extend(rest);
            let mut out = JsObject::new();
            for (key, child) in ordered {
                let child_template = named.and_then(|n| n.get(&text(&key)));
                out.insert(key.as_slice(), in_js_order(child, child_template));
            }
            JsValue::Object(out)
        }
        JsValue::Array(items) => {
            let listed = template.and_then(Value::as_array);
            JsValue::Array(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(at, item)| in_js_order(item, listed.and_then(|l| l.get(at))))
                    .collect(),
            )
        }
        other => other,
    }
}

/// `target[name]` as an unknown value; `undefined` when the field is absent. `template` is the
/// value the layer was written with, when this run wrote it.
fn node_field_value(node: &SceneNode, name: &str, template: Option<&Value>) -> R<JsValue> {
    let Some(field) = scene_graph::scene::fields::get(node, name) else {
        return Ok(JsValue::Undefined);
    };
    let text = encode_node_patch(&NodePatch(vec![field]));
    match js_value::from_marker_json(&text)? {
        JsValue::Object(o) => Ok(in_js_order(
            o.get(name).cloned().unwrap_or(JsValue::Undefined),
            template,
        )),
        _ => Ok(JsValue::Undefined),
    }
}

pub fn patch_of(props: &Map<String, Value>) -> R<NodePatch> {
    decode_node_patch_val(revived_object(props))
}

/// `Val::revive(parsed(value))`, without the values in between.
fn revived(value: &Value) -> Val {
    match value {
        Value::Null => Val::Null,
        Value::Bool(value) => Val::Bool(*value),
        Value::Number(number) => Val::Num(number_of(number)),
        Value::String(text) => Val::Str(units(text)),
        Value::Array(items) => Val::Arr(items.iter().map(revived).collect()),
        Value::Object(fields) => revived_object(fields),
    }
}

fn revived_object(fields: &Map<String, Value>) -> Val {
    // A marker has one key, and the keys that are sorted start with a digit.
    let marks = fields.len() == 1 && fields.keys().any(|key| key.starts_with('$'));
    if marks || fields.keys().any(|key| starts_with_digit(key)) {
        return Val::revive(parsed_object(fields));
    }
    Val::Obj(
        fields
            .iter()
            .map(|(key, value)| (units(key), revived(value)))
            .collect(),
    )
}

fn number_of(number: &serde_json::Number) -> f64 {
    number
        .as_f64()
        .unwrap_or_else(|| number.to_string().parse().unwrap_or(f64::NAN))
}

fn starts_with_digit(key: &str) -> bool {
    key.starts_with(|c: char| c.is_ascii_digit())
}

/// `JSON.parse(JSON.stringify(value))`, without the text.
fn parsed(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(value) => Json::Bool(*value),
        Value::Number(number) => Json::Num(number_of(number)),
        Value::String(text) => Json::Str(units(text)),
        Value::Array(items) => Json::Arr(items.iter().map(parsed).collect()),
        Value::Object(fields) => parsed_object(fields),
    }
}

fn parsed_object(fields: &Map<String, Value>) -> Json {
    let named = |(key, value): (&String, &Value)| (units(key), parsed(value));
    if !fields.keys().any(|key| starts_with_digit(key)) {
        return Json::Obj(fields.iter().map(named).collect());
    }
    let mut entries = Vec::with_capacity(fields.len());
    for (key, value) in fields.iter().map(named) {
        js_json::set_key(&mut entries, key, value);
    }
    Json::Obj(entries)
}

/// `scaleInheritedOutlines(converted, occurrence)`.
fn scale_inherited_outlines(
    converted: &mut Map<String, Value>,
    scale: Option<((f64, f64), (f64, f64))>,
) -> R<()> {
    let Some((fill, stroke)) = scale else {
        return Ok(());
    };
    for (key, (sx, sy)) in [("fillGeometry", fill), ("strokeGeometry", stroke)] {
        if let Some(paths) = converted.get(key).filter(|p| truthy(p)) {
            let scaled = scale_geometry_paths(paths, sx, sy).map_err(thrown)?;
            converted.insert(key.to_owned(), scaled);
        }
    }
    Ok(())
}

/// `assertMaterializableType`.
fn assert_materializable(node_type: &str) -> R<()> {
    if node_type == "DOCUMENT" || node_type == "VARIABLE" {
        return err(format!(
            "Cannot materialize {node_type} as an instance descendant"
        ));
    }
    Ok(())
}

/// What an occurrence is written from, for a thread of its own.
struct Task {
    properties: Props,
    parent: Option<Props>,
    outline_scale: Option<((f64, f64), (f64, f64))>,
    derived_size: Option<(f64, f64)>,
    layout_scale: f64,
    assignment_scale: f64,
    binding_scales: Option<Value>,
    component_id: Value,
    /// Whether a claim may read what the layer was written with.
    claimed: bool,
}

/// An occurrence converted: its node type, and the patch its layer is written with.
struct Prepared {
    node_type: String,
    written: R<Written>,
}

struct Written {
    patch: R<NodePatch>,
    /// The lists and objects of the patch that a claim can name, with their keys in order.
    templates: Map<String, Value>,
}

struct Run<'a> {
    graph: &'a mut Graph,
    root: &'a Occ,
    components: &'a dyn Fn(&str) -> Option<JsString>,
    options: &'a Options,
    prepared: HashMap<usize, Prepared>,
    /// What claims read of the props each layer was last written with, by layer id.
    written: HashMap<JsString, Map<String, Value>>,
    nodes: IndexMap<usize, JsString>,
}

fn node_type_of(props: &Map<String, Value>) -> String {
    props
        .get("nodeType")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// `occurrenceMetadata(current, converted)`.
fn metadata(properties: &Props, converted: &Map<String, Value>) -> Value {
    let mut source = converted.get("source").cloned().unwrap_or(Value::Null);
    let order = chain(properties.at("parentIndex"), &["position"])
        .cloned()
        .unwrap_or(Value::Null);
    let uniform = chain(properties.at("symbolData"), &["uniformScaleFactor"])
        .cloned()
        .unwrap_or(Value::Null);
    if let Value::Object(map) = &mut source {
        map.insert("orderKey".into(), order);
        if let Some(Value::Object(fig)) = map.get_mut("fig") {
            fig.insert("uniformScaleFactor".into(), uniform);
        }
    }
    source
}

/// `gridCell(occurrence, parent)`.
fn grid_cell(properties: &Props, parent: Option<&Props>) -> R<Map<String, Value>> {
    let mut cell = Map::new();
    let Some(parent) = parent else {
        return Ok(cell);
    };
    let position = grid_position(properties, parent).map_err(thrown)?;
    let mut aligns = Map::new();
    for key in ["gridChildHorizontalAlign", "gridChildVerticalAlign"] {
        if let Some(value) = properties.at(key) {
            aligns.insert(key.into(), json!(map_grid_child_align(value)));
        }
    }
    if let Some(position) = position {
        cell.insert("gridPosition".into(), position);
    }
    cell.extend(aligns);
    Ok(cell)
}

impl Task {
    /// The converted record and what its layer is written with.
    fn prepare(self, blobs: &Blobs) -> R<Prepared> {
        let record = self.properties.to_value();
        let converted = blobs.with(&record, |blobs| {
            node_change_to_props(&record, blobs, "occurrence", None)
        });
        let mut converted = converted.map_err(thrown)?;
        scale_inherited_outlines(&mut converted, self.outline_scale)?;
        let node_type = node_type_of(&converted);
        if node_type == "TEXT"
            && let Some((x, y)) = self.derived_size
        {
            converted.insert(
                "derivedLayout".into(),
                json!({ "width": n(x), "height": n(y) }),
            );
        }
        Ok(Prepared {
            node_type,
            written: self.write(converted),
        })
    }

    /// The props the layer is written with: the converted record and its identity.
    fn write(self, converted: Map<String, Value>) -> R<Written> {
        let source = metadata(&self.properties, &converted);
        let mut props = converted;
        props.shift_remove("nodeType");
        props.extend(grid_cell(&self.properties, self.parent.as_ref())?);
        props.insert(
            "variableAssignmentScales".into(),
            Value::Object(numeric_variable_assignment_scales(self.assignment_scale)),
        );
        props.insert("componentScale".into(), n(self.layout_scale));
        let bound = props.get("boundVariables").filter(|b| !b.is_null());
        props.insert(
            "variableBindingScales".into(),
            Value::Object(numeric_variable_binding_scales(
                bound,
                self.layout_scale,
                self.binding_scales.as_ref(),
            )),
        );
        props.insert("componentId".into(), self.component_id);
        props.insert("source".into(), source);
        let patch = patch_of(&props);
        let mut templates = Map::new();
        if self.claimed {
            let named = OVERRIDE_FIELDS.iter().flat_map(|(_, scenes, _)| *scenes);
            for scene in named {
                if let Some(value @ (Value::Array(_) | Value::Object(_))) = props.get_mut(*scene) {
                    templates.insert((*scene).to_owned(), value.take());
                }
            }
        }
        Ok(Written { patch, templates })
    }
}

/// Each occurrence with the one it stands in, parents first.
fn with_parents<'a>(
    occurrence: &'a Occ,
    parent: Option<&'a Occ>,
    into: &mut HashMap<*const Occ, &'a Occ>,
) {
    if let Some(parent) = parent {
        into.insert(std::ptr::from_ref(occurrence), parent);
    }
    for child in &occurrence.children {
        with_parents(child, Some(occurrence), into);
    }
}

impl Run<'_> {
    fn validate(&mut self, occurrence: &Occ) -> R<()> {
        let mut all = Vec::new();
        pre_order(occurrence, &mut all);
        let mut parents = HashMap::new();
        with_parents(occurrence, None, &mut parents);
        let claimed = all.iter().any(|one| !one.property_claims.is_empty());
        let (components, options) = (self.components, self.options);
        let task = move |current: &Occ| {
            let layout_scale = current.layout_scale.unwrap_or(1.0);
            let component_id = match &current.main_component_id {
                None => options
                    .source_children
                    .get(&current.index)
                    .map_or(Value::Null, |id| json!(id.spelled())),
                Some(main) => components(main)
                    .map_or_else(fig_import::js::undefined, |id| json!(id.spelled())),
            };
            Task {
                properties: current.properties.clone(),
                parent: parents
                    .get(&std::ptr::from_ref(current))
                    .map(|parent| parent.properties.clone()),
                outline_scale: current.inherited_outline_scale,
                derived_size: current.derived_size,
                layout_scale,
                assignment_scale: if current.main_component_id.is_some() {
                    layout_scale
                } else {
                    1.0
                },
                binding_scales: current.variable_binding_scales.clone(),
                component_id,
                claimed,
            }
        };
        let mut ahead = Ahead::new(all.clone(), &options.blobs, task, Task::prepare);
        for current in all {
            self.validate_one(current, &mut ahead)?;
        }
        Ok(())
    }

    fn validate_one(&mut self, current: &Occ, ahead: &mut Ahead<R<Prepared>>) -> R<()> {
        if self.prepared.contains_key(&current.index) {
            return err("Repeated or cyclic instance occurrence");
        }
        let prepared = ahead
            .of(current)
            .unwrap_or_else(|| err("Missing converted occurrence"))?;
        let node_type = prepared.node_type.clone();
        assert_materializable(&node_type)?;
        if let Some(existing) = self.options.existing_nodes.get(&current.index)
            && type_name(self.graph, existing) != Some(node_type.as_str())
        {
            return err(format!(
                "Invalid preallocated occurrence {}",
                current.source_id
            ));
        }
        self.prepared.insert(current.index, prepared);
        if let Some(source) = self
            .options
            .source_children
            .get(&current.index)
            .filter(|s| !s.0.is_empty())
            && type_name(self.graph, source) != Some(node_type.as_str())
        {
            return err(format!("Invalid source child for {}", current.source_id));
        }
        if let Some(main) = &current.main_component_id {
            let id = (self.components)(main);
            if id.is_none_or(|id| type_name(self.graph, &id) != Some("COMPONENT")) {
                return err(format!("Missing materialized component {main}"));
            }
        }
        Ok(())
    }

    fn create(
        &mut self,
        current: &Occ,
        parent: &JsString,
        owner: Option<&JsString>,
    ) -> R<JsString> {
        let Some(Prepared { node_type, written }) = self.prepared.remove(&current.index) else {
            return err("Missing prepared occurrence");
        };
        assert_materializable(&node_type)?;
        let Written { patch, templates } = written?;
        let existing = self.options.existing_nodes.get(&current.index).cloned();
        if let Some(existing) = &existing {
            let parent_of = self
                .graph
                .node(existing)
                .and_then(|n| n.parent_id.value().cloned().flatten());
            if parent_of.as_ref() != Some(parent) {
                return err(format!(
                    "Preallocated occurrence has wrong parent {}",
                    current.source_id
                ));
            }
        }
        let patch = patch?;
        let id = match &existing {
            Some(existing) => {
                self.graph.update_node(existing, patch).map_err(thrown)?;
                existing.clone()
            }
            None => {
                let record = match owner {
                    Some(_) => None,
                    None => self
                        .options
                        .record_ids
                        .get(&current.index)
                        .filter(|id| !id.0.is_empty()),
                };
                match record {
                    Some(id) => {
                        self.graph
                            .create_node_with_id(id, &node_type, Some(parent), &patch)
                    }
                    None => self.graph.create_node(&node_type, parent, &patch),
                }
                .map_err(thrown)?
            }
        };
        if templates.is_empty() {
            self.written.remove(&id);
        } else {
            self.written.insert(id.clone(), templates);
        }
        self.nodes
            .entry(current.index)
            .or_insert_with(|| id.clone());
        let created_type = type_name(self.graph, &id).unwrap_or_default();
        if existing.is_some() && current.index != self.root.index && created_type == "COMPONENT" {
            return Ok(id);
        }
        if let Some(owner) = owner {
            for (origin, field) in &current.binding_claims {
                if origin == "assignment" && field == "visible" {
                    let visible = self
                        .graph
                        .node(&id)
                        .and_then(|n| n.visible.value().copied())
                        .map_or(JsValue::Undefined, JsValue::Bool);
                    set_override(self.graph, owner, &id, &js("visible"), visible)?;
                }
            }
        }
        let source_child = self.options.source_children.get(&current.index).cloned();
        if let Some(owner) = owner
            && current.main_component_id.is_some()
            && let Some(source_id) = &source_child
        {
            set_override(
                self.graph,
                owner,
                &id,
                &js("sourceComponentId"),
                JsValue::String(source_id.0.clone()),
            )?;
            let component_of = |graph: &Graph, id: &JsString| {
                graph.node(id).and_then(|n| n.component_id.value().cloned())
            };
            let source_component = component_of(self.graph, source_id);
            let own_component = component_of(self.graph, &id);
            if source_component != own_component {
                let value = match own_component {
                    Some(Some(id)) => JsValue::String(id.0),
                    Some(None) => JsValue::Null,
                    None => JsValue::Undefined,
                };
                set_override(self.graph, owner, &id, &js("componentId"), value)?;
            }
        }
        let next_owner = if created_type == "INSTANCE" {
            Some(id.clone())
        } else {
            owner.cloned()
        };
        let mut children = Vec::new();
        for child in &current.children {
            children.push(self.create(child, &id, next_owner.as_ref())?);
        }
        self.graph.assign_in_place(
            &id,
            &NodePatch(vec![NodeField::Childids(Slot::Value(children))]),
        )?;
        Ok(id)
    }
}

/// `materializeInstance(graph, parentId, occurrence, components, options)`.
pub fn materialize_instance(
    graph: &mut Graph,
    parent_id: &JsString,
    occurrence: &Occ,
    components: &dyn Fn(&str) -> Option<JsString>,
    options: &Options,
) -> R<Materialized> {
    if graph.node(parent_id).is_none() {
        return err("Missing materialization parent");
    }
    let mut run = Run {
        graph,
        root: occurrence,
        components,
        options,
        prepared: HashMap::new(),
        written: HashMap::new(),
        nodes: options.existing_nodes.clone(),
    };
    run.validate(occurrence)?;
    let root = run.create(occurrence, parent_id, None)?;
    record_property_claims(&mut run, occurrence)?;
    Ok(Materialized {
        root,
        nodes: run.nodes,
    })
}

// ---- property claims ---------------------------------------------------------------------

#[derive(PartialEq)]
enum Kind {
    Scalar,
    Visible,
    Text,
    TextStyle,
    Paint,
    Size,
    LayoutDistance,
    LayoutMode,
    Node,
}

/// `OVERRIDE_FIELDS`: raw field, scene fields, kind; in the table's order.
const OVERRIDE_FIELDS: &[(&str, &[&str], Kind)] = &[
    ("name", &["name"], Kind::Scalar),
    ("opacity", &["opacity"], Kind::Scalar),
    ("fontSize", &["fontSize"], Kind::Scalar),
    ("visible", &["visible"], Kind::Visible),
    ("variableModeBySetMap", &["variableModes"], Kind::Node),
    (
        "textData",
        &["text", "styleRuns", "textParagraphs"],
        Kind::Text,
    ),
    ("styleIdForText", &["textStyleId"], Kind::TextStyle),
    ("fillPaints", &["fills"], Kind::Paint),
    ("strokePaints", &["strokes"], Kind::Paint),
    ("size", &["width", "height"], Kind::Size),
    ("stackSpacing", &["itemSpacing"], Kind::LayoutDistance),
    (
        "stackCounterSpacing",
        &["counterAxisSpacing"],
        Kind::LayoutDistance,
    ),
    (
        "stackHorizontalPadding",
        &["paddingLeft"],
        Kind::LayoutDistance,
    ),
    (
        "stackVerticalPadding",
        &["paddingTop"],
        Kind::LayoutDistance,
    ),
    ("stackPaddingRight", &["paddingRight"], Kind::LayoutDistance),
    (
        "stackPaddingBottom",
        &["paddingBottom"],
        Kind::LayoutDistance,
    ),
    ("textAutoResize", &["textAutoResize"], Kind::LayoutMode),
    ("stackChildPrimaryGrow", &["layoutGrow"], Kind::LayoutMode),
    (
        "stackPrimarySizing",
        &["primaryAxisSizing"],
        Kind::LayoutMode,
    ),
    (
        "stackCounterSizing",
        &["counterAxisSizing"],
        Kind::LayoutMode,
    ),
    (
        "stackChildAlignSelf",
        &["layoutAlignSelf"],
        Kind::LayoutMode,
    ),
    ("cornerRadius", &["cornerRadius"], Kind::Node),
    (
        "rectangleTopLeftCornerRadius",
        &["topLeftRadius"],
        Kind::Node,
    ),
    (
        "rectangleTopRightCornerRadius",
        &["topRightRadius"],
        Kind::Node,
    ),
    (
        "rectangleBottomRightCornerRadius",
        &["bottomRightRadius"],
        Kind::Node,
    ),
    (
        "rectangleBottomLeftCornerRadius",
        &["bottomLeftRadius"],
        Kind::Node,
    ),
    (
        "rectangleCornerRadiiIndependent",
        &["independentCorners"],
        Kind::Node,
    ),
    ("cornerSmoothing", &["cornerSmoothing"], Kind::Node),
    ("strokeWeight", &["strokeWeight"], Kind::Node),
    ("strokeAlign", &["strokeAlign"], Kind::Node),
    ("borderTopWeight", &["borderTopWeight"], Kind::Node),
    ("borderRightWeight", &["borderRightWeight"], Kind::Node),
    ("borderBottomWeight", &["borderBottomWeight"], Kind::Node),
    ("borderLeftWeight", &["borderLeftWeight"], Kind::Node),
    (
        "borderStrokeWeightsIndependent",
        &["independentStrokeWeights"],
        Kind::Node,
    ),
    ("strokeCap", &["strokeCap"], Kind::Node),
    ("strokeJoin", &["strokeJoin"], Kind::Node),
    ("miterLimit", &["strokeMiterLimit"], Kind::Node),
    ("dashPattern", &["dashPattern"], Kind::Node),
    ("blendMode", &["blendMode"], Kind::Node),
    ("effects", &["effects"], Kind::Node),
    ("locked", &["locked"], Kind::Node),
    ("layoutGrids", &["layoutGrids"], Kind::Node),
    ("styleIdForFill", &["fillStyleId"], Kind::Node),
    ("styleIdForStrokeFill", &["strokeStyleId"], Kind::Node),
    ("styleIdForEffect", &["effectStyleId"], Kind::Node),
    ("stackPrimaryAlignItems", &["primaryAxisAlign"], Kind::Node),
    ("stackCounterAlignItems", &["counterAxisAlign"], Kind::Node),
    ("stackPositioning", &["layoutPositioning"], Kind::Node),
    (
        "fontName",
        &["fontFamily", "fontWeight", "italic", "fontStyle"],
        Kind::Node,
    ),
    ("fontVariations", &["fontVariations"], Kind::Node),
    (
        "detachOpticalSizeFromFontSize",
        &["opticalSizeFromFontSize"],
        Kind::Node,
    ),
    ("lineHeight", &["lineHeight"], Kind::Node),
    ("letterSpacing", &["letterSpacing"], Kind::Node),
    ("paragraphSpacing", &["paragraphSpacing"], Kind::Node),
    ("textCase", &["textCase"], Kind::Node),
    ("textDecoration", &["textDecoration"], Kind::Node),
    ("textAlignHorizontal", &["textAlignHorizontal"], Kind::Node),
    ("textAlignVertical", &["textAlignVertical"], Kind::Node),
    ("textTruncation", &["textTruncation"], Kind::Node),
    ("maxLines", &["maxLines"], Kind::Node),
];

/// `sameGuid(left, right)`: `left?.sessionID === right.sessionID && left.localID === right.localID`.
fn same_guid(left: Option<&Value>, right: &Value) -> R<bool> {
    if right.is_null() {
        return Err("TypeError: Cannot read properties of null (reading 'sessionID')".to_owned());
    }
    let left = left.filter(|v| !v.is_null());
    if left.is_none() {
        // `left?.sessionID === right.sessionID && left.localID`: with no left, an undefined
        // right session reaches the second read and throws.
        let session = get(right, "sessionID").filter(|v| !fig_import::js::is_undefined(v));
        return if session.is_none() {
            Err("TypeError: Cannot read properties of undefined (reading 'localID')".to_owned())
        } else {
            Ok(false)
        };
    }
    let part = |v: Option<&Value>, key: &str| v.and_then(|v| get(v, key)).cloned();
    let same = |a: Option<Value>, b: Option<Value>| match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => strict_eq(&a, &b),
        _ => false,
    };
    Ok(
        same(part(left, "sessionID"), part(Some(right), "sessionID"))
            && same(part(left, "localID"), part(Some(right), "localID")),
    )
}

fn is_root_guid(owner: &Occ, guid: &Value) -> R<bool> {
    let symbol = chain(owner.properties.at("symbolData"), &["symbolID"]);
    Ok(same_guid(symbol, guid)?
        || same_guid(owner.main_component_override_key.as_ref(), guid)?
        || same_guid(owner.source_component_override_key.as_ref(), guid)?
        || same_guid(owner.source_component_id.as_ref(), guid)?)
}

/// `findSegment(root, guid)`: through ordinary containers, never into an instance.
fn find_segment<'a>(root: &'a Occ, guid: &Value) -> R<&'a Occ> {
    fn visit<'a>(node: &'a Occ, guid: &Value, id: &str, found: &mut Vec<&'a Occ>) -> R<()> {
        if same_guid(node.override_key.as_ref(), guid)? || node.source_id == id {
            found.push(node);
            return Ok(());
        }
        if node.main_component_id.is_some() {
            return Ok(());
        }
        for child in &node.children {
            visit(child, guid, id, found)?;
        }
        Ok(())
    }
    let id = fig_paint::guid_to_string(guid).map_err(thrown)?;
    let mut found: Vec<&Occ> = Vec::new();
    for child in &root.children {
        visit(child, guid, &id, &mut found)?;
    }
    match found.as_slice() {
        [one] => Ok(one),
        _ => Err(format!(
            "SegmentError: Expected one instance-path target for {id}; found {}",
            found.len()
        )),
    }
}

/// `resolveOccurrencePath(owner, path)`.
fn resolve_path<'a>(owner: &'a Occ, path: &[Value]) -> R<&'a Occ> {
    let mut target = owner;
    for (index, guid) in path.iter().enumerate() {
        if index == 0 && is_root_guid(owner, guid)? {
            continue;
        }
        target = find_segment(target, guid)?;
    }
    Ok(target)
}

/// `bindingOverrideField(field)`.
fn binding_override_field(field: &str) -> JsString {
    JsString::from(format!("boundVariables/{field}").as_str())
}

/// `target.boundVariables[field] ?? null`.
fn bound_variable(graph: &Graph, target: &JsString, field: &str) -> JsValue {
    graph
        .node(target)
        .and_then(|n| n.bound_variables.value())
        .and_then(|record| record.0.iter().find(|(k, _)| k.spelled() == field))
        .map_or(JsValue::Null, |(_, v)| JsValue::String(v.0.clone()))
}

/// `recordPaintBindingClaims(owner, target, scene, paints)`.
fn record_paint_binding_claims(
    graph: &mut Graph,
    owner: &JsString,
    target: &JsString,
    scene: &str,
    paints: &Value,
) -> R<()> {
    let Some(list) = paints.as_array() else {
        return Ok(());
    };
    let mut declared = false;
    for (index, paint) in list.iter().enumerate() {
        if paint.is_null() || fig_import::js::is_undefined(paint) {
            let name = if paint.is_null() { "null" } else { "undefined" };
            return Err(format!(
                "TypeError: Cannot read properties of {name} (reading 'colorVar')"
            ));
        }
        let alias = chain(Some(paint), &["colorVar", "value", "alias"]);
        if !alias.is_some_and(truthy) {
            continue;
        }
        let key = format!("{scene}/{index}/color");
        let value = bound_variable(graph, target, &key);
        set_override(graph, owner, target, &binding_override_field(&key), value)?;
        declared = true;
    }
    if declared {
        set_override(
            graph,
            owner,
            target,
            &js("boundVariables"),
            JsValue::Undefined,
        )?;
    }
    Ok(())
}

/// `recordVariableBindingClaims(owner, target, patch)`.
fn record_variable_binding_claims(
    graph: &mut Graph,
    owner: &JsString,
    target: &JsString,
    patch: &Value,
) -> R<()> {
    for entry in variable_consumption_entries(patch)? {
        if let Some(data) = get(&entry, "variableData").filter(|d| truthy(d)) {
            let data_type = gn(data, "dataType").and_then(Value::as_str).unwrap_or("");
            if data_type != "ALIAS" && data_type != "EXPRESSION" {
                continue;
            }
        }
        let Some(field) = get(&entry, "variableField")
            .and_then(Value::as_str)
            .and_then(scene_field_for)
        else {
            continue;
        };
        let value = bound_variable(graph, target, field);
        set_override(graph, owner, target, &binding_override_field(field), value)?;
        set_override(
            graph,
            owner,
            target,
            &js("boundVariables"),
            JsValue::Undefined,
        )?;
    }
    Ok(())
}

/// `claimApplies(field, value, target)`.
fn claim_applies(kind: &Kind, value: &Value, graph: &Graph, target: &JsString) -> bool {
    match kind {
        Kind::Text => matches!(value, Value::Object(o) if o.contains_key("characters")),
        Kind::TextStyle => graph
            .node(target)
            .and_then(|n| n.text_style_id.value().cloned().flatten())
            .is_some_and(|id| !id.0.is_empty()),
        _ => true,
    }
}

/// `recordPropertyClaims(nodes)`.
fn record_property_claims(run: &mut Run<'_>, root: &Occ) -> R<()> {
    let mut all = Vec::new();
    root.walk(&mut all);
    let by_index: HashMap<usize, &Occ> = all.iter().map(|o| (o.index, *o)).collect();
    let entries: Vec<(usize, JsString)> = run.nodes.iter().map(|(k, v)| (*k, v.clone())).collect();
    for (owner_index, owner) in entries {
        if type_name(run.graph, &owner) != Some("INSTANCE") {
            continue;
        }
        let Some(owner_occ) = by_index.get(&owner_index) else {
            continue;
        };
        for claim in &owner_occ.property_claims {
            let target_occ = resolve_path(owner_occ, &claim.path)?;
            let Some(target) = run.nodes.get(&target_occ.index).cloned() else {
                return err("Unmaterialized property claim target");
            };
            for (raw, scenes, kind) in OVERRIDE_FIELDS {
                let Some(value) = claim.properties.get(raw) else {
                    continue;
                };
                if !claim_applies(kind, value, run.graph, &target) {
                    continue;
                }
                for scene in *scenes {
                    let template = run.written.get(&target).and_then(|p| p.get(*scene));
                    let current = match run.graph.node(&target) {
                        Some(node) => node_field_value(node, scene, template)?,
                        None => JsValue::Undefined,
                    };
                    set_override(run.graph, &owner, &target, &js(scene), current)?;
                }
                if *kind == Kind::Paint {
                    record_paint_binding_claims(run.graph, &owner, &target, scenes[0], value)?;
                }
            }
            record_variable_binding_claims(
                run.graph,
                &owner,
                &target,
                &claim.properties.consumption(),
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_read_as_its_json_text_is() {
        let value: Value = serde_json::from_str(
            r#"{"b":{"12":1,"b":[{"$num":"-0"},{"$bytes":[0,255]},{"$object":{"$num":"x"}},
                {"$map":[["é",{"$undefined":true}]]},{"$num":"no"},{"$other":[]}],"3":2,"01":3,"4294967295":4},
                "a":"é😀\u0000","n":[-0.0,0.1,1e-7,9007199254740993,18446744073709551615,-5,1e21],
                "7":null,"__proto__":true}"#,
        )
        .expect("JSON");
        let text: Vec<u16> = value.to_string().encode_utf16().collect();
        let read = js_json::parse(&text).expect("JSON");
        assert_eq!(parsed(&value), read);
        assert_eq!(
            js_json::stringify(&parsed(&value)),
            js_json::stringify(&read)
        );
        assert_eq!(revived(&value), Val::revive(read));
    }
}
