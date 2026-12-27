//! Reading a `.pen` document into the Rust graph: `buildPenGraph` (`packages/pen/src/read.ts`) on a
//! graph the caller owns, without `layout` and `icons`, as the parity driver
//! `rust/parity/pen/graph.ts` runs it.
//!
//! This port covers every kind the reader takes: plain layers (frames, components, rectangles,
//! ellipses, polygons, lines, paths, groups, text, icon fonts) with variables, themes, paints,
//! strokes, effects, auto layout, placement, design memory and statuses, and the rest of the
//! reader (component instances, icons, annotations, embeds, slots, images, bundled fonts,
//! imports, library links, token sources, mesh paints). An unknown node type becomes the
//! `unknownNodeType` warning.

pub mod annotations;
pub mod icons;
pub mod ids;
pub mod instances;
pub mod js;
pub mod props;
pub mod vars;

use std::borrow::Cow;

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::matrix::{IDENTITY, Mat3, multiply, rotated, scaled};
use scene_graph::scene::Graph;
use scene_graph::scene::coordinate::local_transform_from_world;
use scene_graph::types::{JsString, decode_node_json, decode_node_patch_json, encode_node};

use js::{array_at, get, given, n, number_at, obj, s, set, text_at};
use vars::{VarContext, theme_of};

/// `PenPlacement`.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub x: f64,
    pub y: f64,
    pub rotation: f64,
    /// Whether the document gave exactly `0`, which `placement.rotation === 0` tests: a null
    /// rotation converts to 0 for the matrix yet still counts as turned.
    pub rotation_is_zero: bool,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Placement {
    pub fn is_plain(&self) -> bool {
        self.rotation_is_zero && !self.flip_x && !self.flip_y
    }
}

/// Bundled font family and style (`FontFamilyStyle`).
#[derive(Clone, Debug)]
pub struct FontFamilyStyle {
    pub family: String,
    pub style: String,
}

/// Options for reading a `.pen` document (`PenReadOptions` subset without callbacks).
#[derive(Clone, Debug, Default)]
pub struct ReadPenOptions {
    pub images: Vec<(String, Vec<u8>)>,
    pub fonts: Vec<(String, FontFamilyStyle)>,
    pub imports: Vec<(String, crate::imports::PenImport)>,
}

/// What reading one document builds up (`Build`).
pub struct Build {
    pub ctx: VarContext,
    /// A map, as in TS: every layer looks its own fields up here.
    pub effective: IndexMap<String, JsValue>,
    pub placements: Vec<(String, Placement)>,
    pub group_ids: Vec<String>,
    /// Reusable nodes by their pen.dev id.
    pub components: Vec<(String, JsValue)>,
    /// Instances in reading order, with the `ref` node that made each.
    pub instances: Vec<(String, JsValue)>,
    /// What a new layer of each kind holds, but for its id and its parent's.
    pub new_layers: Vec<(&'static str, JsValue)>,
    /// The components icons in components are instances of, by glyph and size.
    pub icon_components: Vec<(String, String)>,
    /// The page those components are on, added with the first one.
    pub icon_page_id: Option<String>,
    /// Layers whose children an override replaced, whose instances are detached.
    pub replaced: Vec<String>,
    /// The images this read draws (`build.images`).
    pub images: crate::images::ImageStore,
    /// Bundled fonts (`build.fonts`).
    pub fonts: Vec<(String, FontFamilyStyle)>,
    /// Optional icon source callback (`build.icons`).
    pub icons: Option<icons::IconDrawFn>,
}

/// `map.set(key, value)` of a `Map` kept as entries: a key already there keeps its place.
pub fn set_entry<T>(map: &mut Vec<(String, T)>, key: &str, value: T) {
    match map.iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key.to_owned(), value)),
    }
}

fn collect_components(nodes: &[JsValue], components: &mut Vec<(String, JsValue)>) {
    for node in nodes {
        if get(node, "reusable").is_some_and(js_value::ops::truthy) {
            let id = get(node, "id")
                .map(js::js_string)
                .unwrap_or_else(|| "undefined".into());
            set_entry(components, &id, node.clone());
        }
        if let Some(children) = array_at(node, "children") {
            collect_components(children, components);
        }
    }
}

/// `instanceFields(ref, component)`.
fn instance_fields(reference: &JsValue, component: Option<&JsValue>) -> JsValue {
    let mut own = obj(vec![]);
    for (key, value) in js::entries(reference) {
        if !matches!(key.as_str(), "ref" | "type" | "descendants" | "children") {
            set(&mut own, &key, value.clone());
        }
    }
    let Some(component) = component else {
        set(&mut own, "type", s("frame"));
        let missing = given(reference, "ref").cloned().unwrap_or_else(|| s(""));
        set(&mut own, "unresolvedRef", missing);
        return own;
    };
    let mut fields = obj(vec![]);
    for (key, value) in js::entries(component) {
        if !matches!(
            key.as_str(),
            "id" | "reusable" | "ref" | "children" | "descendants"
        ) {
            set(&mut fields, &key, value.clone());
        }
    }
    for (key, value) in js::entries(&own) {
        set(&mut fields, &key, value.clone());
    }
    let component_theme = get(component, "theme").filter(|t| js_value::ops::truthy(t));
    let ref_theme = get(reference, "theme").filter(|t| js_value::ops::truthy(t));
    let theme = if component_theme.is_some() || ref_theme.is_some() {
        let mut merged = obj(vec![]);
        for source in [component_theme, ref_theme].into_iter().flatten() {
            for (key, value) in js::entries(source) {
                set(&mut merged, &key, value.clone());
            }
        }
        merged
    } else {
        JsValue::Undefined
    };
    set(&mut fields, "theme", theme);
    let name = given(reference, "name")
        .or_else(|| given(component, "name"))
        .cloned()
        .unwrap_or(JsValue::Undefined);
    set(&mut fields, "name", name);
    fields
}

const KNOWN_TYPES: [&str; 15] = [
    "frame",
    "line",
    "rectangle",
    "ellipse",
    "polygon",
    "group",
    "text",
    "icon_font",
    "path",
    "icon",
    "sticky",
    "ref",
    "note",
    "prompt",
    "context",
];

pub fn load(g: &Graph, id: &str) -> Result<JsValue, String> {
    let node = g
        .node(&crate::read::js::key(id))
        .ok_or_else(|| format!("TypeError: no node {id}"))?;
    js_value::from_marker_json(&encode_node(node))
}

/// [`load`] of a layer that was just created with nothing but an id: all of one kind hold the same,
/// so only the first is read from the graph.
fn load_new(
    g: &Graph,
    id: &str,
    kind: &'static str,
    parent_id: &str,
    build: &mut Build,
) -> Result<JsValue, String> {
    if let Some((_, first)) = build.new_layers.iter().find(|(k, _)| *k == kind) {
        let mut node = first.clone();
        set(&mut node, "id", s(id));
        set(&mut node, "parentId", s(parent_id));
        debug_assert_eq!(node, load(g, id)?, "a new {kind} differs from the first");
        return Ok(node);
    }
    let node = load(g, id)?;
    build.new_layers.push((kind, node.clone()));
    Ok(node)
}

pub fn store(g: &mut Graph, node: &JsValue) -> Result<(), String> {
    g.replace_in_place(decode_node_json(js_value::to_json(node))?)
}

pub fn layout_mode_of(g: &Graph, id: &str) -> Result<String, String> {
    // Read from the layer itself: encoding a parent, with all its child ids, for every one of its
    // children takes time that grows with their square.
    let node = g
        .node(&crate::read::js::key(id))
        .ok_or_else(|| format!("TypeError: no node {id}"))?;
    let mode = node
        .layout_mode
        .value()
        .map_or("NONE", |mode| mode.as_str());
    Ok(mode.to_owned())
}

/// `node.parentId`, read from the layer itself as [`layout_mode_of`] reads its field.
pub fn parent_id_of(g: &Graph, id: &str) -> Result<Option<String>, String> {
    let node = g
        .node(&crate::read::js::key(id))
        .ok_or_else(|| format!("TypeError: no node {id}"))?;
    let parent = node.parent_id.value().and_then(Option::as_ref);
    Ok(parent.map(|parent| crate::read::js::units_text(&parent.0)))
}

fn scene_type(pen: &JsValue, ctx: &mut VarContext) -> &'static str {
    let kind = text_at(pen, "type").unwrap_or_default();
    if !KNOWN_TYPES.contains(&kind.as_str()) {
        let shown = match get(pen, "type") {
            Some(v) => js::js_string(v),
            None => "undefined".into(),
        };
        ctx.warnings.push(("unknownNodeType".into(), shown));
    }
    if matches!(kind.as_str(), "note" | "prompt" | "context") {
        return "STICKY";
    }
    match kind.as_str() {
        "frame" => {
            if get(pen, "reusable").is_some_and(js_value::ops::truthy) {
                "COMPONENT"
            } else {
                "FRAME"
            }
        }
        "line" => {
            let height = props::parse_size(get(pen, "height"), 100.0, ctx);
            if height.sizing == "FIXED" && height.value == 0.0 {
                "LINE"
            } else {
                "VECTOR"
            }
        }
        "rectangle" => "RECTANGLE",
        "ellipse" => "ELLIPSE",
        "polygon" => "POLYGON",
        "group" => "GROUP",
        "text" | "icon_font" => "TEXT",
        "path" => "VECTOR",
        _ => "FRAME",
    }
}

/// `createSceneNode(pen, parentId, build)`.
pub fn create_scene_node(
    g: &mut Graph,
    pen: &JsValue,
    parent_id: &str,
    build: &mut Build,
) -> Result<String, String> {
    let is_ref = text_at(pen, "type").as_deref() == Some("ref");
    let component = if is_ref {
        given(pen, "ref")
            .filter(|r| js_value::ops::truthy(r))
            .map(js::js_string)
            .and_then(|r| {
                build
                    .components
                    .iter()
                    .find(|(k, _)| *k == r)
                    .map(|(_, v)| v.clone())
            })
    } else {
        None
    };
    let fields = if is_ref {
        Cow::Owned(instance_fields(pen, component.as_ref()))
    } else {
        // Not a copy: it would hold every layer below once per level.
        Cow::Borrowed(pen)
    };
    let outer = get(&fields, "theme")
        .filter(|t| js_value::ops::truthy(t))
        .map(|theme| build.ctx.enter_theme(&theme_of(theme)));
    let result = create_in_theme(g, pen, &fields, component.as_ref(), parent_id, build);
    if let Some(outer) = outer {
        build.ctx.leave_theme(outer);
    }
    result
}

fn create_in_theme(
    g: &mut Graph,
    pen: &JsValue,
    fields: &JsValue,
    component: Option<&JsValue>,
    parent_id: &str,
    build: &mut Build,
) -> Result<String, String> {
    let is_ref = text_at(pen, "type").as_deref() == Some("ref");
    let instance_of =
        component.filter(|c| is_ref && text_at(c, "type").as_deref() == Some("frame"));
    let icon_instance = text_at(fields, "type").as_deref() == Some("icon")
        && icons::inside_component(g, parent_id)?;
    let kind = if instance_of.is_some() || icon_instance {
        "INSTANCE"
    } else {
        scene_type(fields, &mut build.ctx)
    };
    let pen_id = get(pen, "id")
        .map(js::js_string)
        .unwrap_or_else(|| "undefined".into());
    let id = if g.node(&crate::read::js::key(pen_id.as_str())).is_some() {
        g.mint_entity_ids(1)?
            .into_iter()
            .next()
            .map(|i| crate::read::js::units_text(&i.0))
            .unwrap_or_default()
    } else {
        pen_id
    };
    let (created, mut node) = if kind == "STICKY" {
        let created = annotations::create_annotation(g, fields, &id, parent_id, build)?;
        let node = load(g, &created)?;
        (created, node)
    } else {
        let patch = decode_node_patch_json(js_value::to_json(&obj(vec![("id", s(&id))])))?;
        let created = crate::read::js::units_text(
            &g.create_node(kind, &crate::read::js::key(parent_id), &patch)?
                .0,
        );
        let node = load_new(g, &created, kind, parent_id, build)?;
        (created, node)
    };
    // `(node.parentId && …) || 'NONE'`: the layer's own parent id, empty naming no parent.
    let parent_layout = match text_at(&node, "parentId") {
        Some(pid) if !pid.is_empty() && g.node(&crate::read::js::key(&pid)).is_some() => {
            layout_mode_of(g, &pid)?
        }
        _ => "NONE".to_owned(),
    };
    apply_properties(g, &mut node, fields, &parent_layout, build)?;
    if let Some(component) = instance_of {
        set(
            &mut node,
            "componentId",
            get(component, "id").cloned().unwrap_or(JsValue::Undefined),
        );
        store(g, &node)?;
        set_entry(&mut build.instances, &created, pen.clone());
        return Ok(created);
    }
    store(g, &node)?;
    // createChildren: a `ref`'s copies of its component's layers, named by the path to them.
    let pen_id = get(pen, "id")
        .map(js::js_string)
        .unwrap_or_else(|| "undefined".into());
    let children = if is_ref {
        component
            .and_then(|c| array_at(c, "children"))
            .unwrap_or(&[])
    } else {
        array_at(pen, "children").unwrap_or(&[])
    };
    for child in children {
        if is_ref {
            let mut copy = child.clone();
            let child_id = get(child, "id")
                .map(js::js_string)
                .unwrap_or_else(|| "undefined".into());
            set(&mut copy, "id", s(&format!("{pen_id}/{child_id}")));
            create_scene_node(g, &copy, &created, build)?;
        } else {
            create_scene_node(g, child, &created, build)?;
        }
    }
    if let Some(label) = props::placeholder_label(fields, &created) {
        create_scene_node(g, &label, &created, build)?;
    }
    create_pen_slot(g, &created, fields, build)?;
    Ok(created)
}

/// `createPenSlot(node, pen, build)`: a frame marked with `slot` becomes a slot of the component
/// it is in, suggesting the listed components the document defines as frames.
pub fn create_pen_slot(
    g: &mut Graph,
    id: &str,
    pen: &JsValue,
    build: &Build,
) -> Result<(), String> {
    let Some(suggested) = array_at(pen, "slot") else {
        return Ok(());
    };
    let node_id = crate::read::js::key(id);
    let Some(node) = g.node(&node_id) else {
        return Ok(());
    };
    if !g.can_create_slot(node) {
        return Ok(());
    }
    let property_id = crate::read::js::key(ids::create_component_property_id().as_str());
    let definition = g.create_slot_property(&node_id, &property_id)?;
    let owner = g.node(&node_id).and_then(|n| g.slot_owner(n));
    let (Some(definition), Some(owner)) = (definition, owner) else {
        return Ok(());
    };
    let preferred: Vec<JsString> = suggested
        .iter()
        .filter(|id| {
            let id = js::js_string(id);
            build
                .components
                .iter()
                .any(|(k, c)| *k == id && js::text_at(c, "type").as_deref() == Some("frame"))
        })
        .map(|id| crate::read::js::key(js::js_string(id).as_str()))
        .collect();
    if !preferred.is_empty() {
        let patch = scene_graph::scene::slots::SlotPropertyPatch {
            preferred_values: Some(preferred),
            ..Default::default()
        };
        g.update_slot_property(&owner, &definition.id, &patch)?;
    }
    Ok(())
}

/// `applyPenProperties(node, pen, build)`: a sticky takes its fields from `applyAnnotation`.
fn apply_properties(
    g: &mut Graph,
    node: &mut JsValue,
    pen: &JsValue,
    parent_layout: &str,
    build: &mut Build,
) -> Result<(), String> {
    if text_at(node, "type").as_deref() == Some("STICKY") {
        annotations::apply_annotation(g, node, pen, parent_layout, build)
    } else {
        props::apply_pen_properties(g, node, pen, parent_layout, build)
    }
}

/// `pathNetwork(pen, width, height)`.
fn path_network(pen: &JsValue, width: f64, height: f64) -> Option<JsValue> {
    let geometry = text_at(pen, "geometry").filter(|g| !g.is_empty())?;
    let rule = if text_at(pen, "fillRule").as_deref() == Some("evenodd") {
        "EVENODD"
    } else {
        "NONZERO"
    };
    let parsed = sg_parse_path::parse_svg_path(
        geometry,
        serde_json::Value::from(rule),
        serde_json::json!({}),
    )
    .ok()?;
    let mut network = js::from_serde(&parsed);
    let vertices = array_at(&network, "vertices")
        .map(<[JsValue]>::to_vec)
        .unwrap_or_default();
    if vertices.is_empty() {
        return Some(network);
    }
    let view_box: [f64; 4] = match array_at(pen, "viewBox") {
        Some(items) => {
            let at = |i: usize| match items.get(i) {
                Some(JsValue::Number(x)) => *x,
                _ => f64::NAN,
            };
            [at(0), at(1), at(2), at(3)]
        }
        None => {
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            );
            for vertex in &vertices {
                let x = number_at(vertex, "x").unwrap_or(f64::NAN);
                let y = number_at(vertex, "y").unwrap_or(f64::NAN);
                min_x = js_min(min_x, x);
                min_y = js_min(min_y, y);
                max_x = js_max(max_x, x);
                max_y = js_max(max_y, y);
            }
            [min_x, min_y, max_x - min_x, max_y - min_y]
        }
    };
    let [vx, vy, vw, vh] = view_box;
    let sx = if vw > 0.0 { width / vw } else { 1.0 };
    let sy = if vh > 0.0 { height / vh } else { 1.0 };
    let scaled_vertices = vertices
        .into_iter()
        .map(|mut vertex| {
            let x = number_at(&vertex, "x").unwrap_or(f64::NAN);
            let y = number_at(&vertex, "y").unwrap_or(f64::NAN);
            set(&mut vertex, "x", n((x - vx) * sx));
            set(&mut vertex, "y", n((y - vy) * sy));
            vertex
        })
        .collect();
    set(&mut network, "vertices", JsValue::Array(scaled_vertices));
    let segments = array_at(&network, "segments")
        .map(<[JsValue]>::to_vec)
        .unwrap_or_default();
    let scale = |v: Option<&JsValue>| {
        let x = v.and_then(|v| number_at(v, "x")).unwrap_or(f64::NAN);
        let y = v.and_then(|v| number_at(v, "y")).unwrap_or(f64::NAN);
        obj(vec![("x", n(x * sx)), ("y", n(y * sy))])
    };
    let scaled_segments = segments
        .into_iter()
        .map(|mut segment| {
            let start = scale(get(&segment, "tangentStart"));
            let end = scale(get(&segment, "tangentEnd"));
            set(&mut segment, "tangentStart", start);
            set(&mut segment, "tangentEnd", end);
            segment
        })
        .collect();
    set(&mut network, "segments", JsValue::Array(scaled_segments));
    Some(network)
}

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

fn line_network(width: f64, height: f64) -> JsValue {
    let zero = || obj(vec![("x", n(0.0)), ("y", n(0.0))]);
    obj(vec![
        (
            "vertices",
            JsValue::Array(vec![zero(), obj(vec![("x", n(width)), ("y", n(height))])]),
        ),
        (
            "segments",
            JsValue::Array(vec![obj(vec![
                ("start", n(0.0)),
                ("end", n(1.0)),
                ("tangentStart", zero()),
                ("tangentEnd", zero()),
            ])]),
        ),
        ("regions", JsValue::Array(Vec::new())),
    ])
}

/// `drawAtFinalSize(build, false)`.
fn draw_at_final_size(g: &mut Graph, build: &mut Build, laid_out: bool) -> Result<(), String> {
    // Only these kinds are drawn again; the other layers are neither copied nor read.
    let entries: Vec<(String, JsValue)> = build
        .effective
        .iter()
        .filter(|(_, pen)| {
            matches!(
                text_at(pen, "type").as_deref(),
                Some("path" | "line" | "icon")
            )
        })
        .map(|(id, pen)| (id.clone(), pen.clone()))
        .collect();
    for (id, pen) in &entries {
        if g.node(&crate::read::js::key(id.as_str())).is_none() {
            continue;
        }
        let mut node = load(g, id)?;
        let width = number_at(&node, "width").unwrap_or(0.0);
        let height = number_at(&node, "height").unwrap_or(0.0);
        let kind = text_at(pen, "type").unwrap_or_default();
        if kind == "path" {
            if let Some(network) = path_network(pen, width, height) {
                set(&mut node, "vectorNetwork", network);
                store(g, &node)?;
            }
        } else if kind == "line" && text_at(&node, "type").as_deref() == Some("VECTOR") {
            set(&mut node, "vectorNetwork", line_network(width, height));
            store(g, &node)?;
        } else if kind == "icon" && laid_out {
            // In the themes the icon was read in, which its colour and glyph may take variables
            // from.
            instances::in_ancestor_themes_mut(g, build, id, |g, build| {
                let leave = match get(pen, "theme").filter(|t| js_value::ops::truthy(t)) {
                    Some(theme) => Some(build.ctx.enter_theme(&theme_of(theme))),
                    None => None,
                };
                let result = redraw_icon_at_laid_out_size(g, id, pen, build);
                if let Some(outer) = leave {
                    build.ctx.leave_theme(outer);
                }
                result
            })?;
        }
    }
    Ok(())
}

/// `groupsInFlow(graph, groupIds)`: whether a group sits in an auto layout's flow, where fitting
/// it changes the layout.
fn groups_in_flow(g: &Graph, group_ids: &[String]) -> Result<bool, String> {
    for id in group_ids {
        if g.node(&crate::read::js::key(id.as_str())).is_none() {
            continue;
        }
        let Some(parent_id) = text_at(&load(g, id)?, "parentId") else {
            continue;
        };
        // `group.parentId ?` in the original: an empty id names no parent.
        if !parent_id.is_empty()
            && g.node(&crate::read::js::key(parent_id.as_str())).is_some()
            && layout_mode_of(g, &parent_id)? != "NONE"
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn translated(x: f64, y: f64) -> Mat3 {
    [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0]
}

/// `place(graph, node, placement, offset)`.
fn place(g: &mut Graph, id: &str, placement: Placement, offset: (f64, f64)) -> Result<(), String> {
    let world = multiply(
        &multiply(
            &multiply(
                &translated(placement.x, placement.y),
                &rotated(
                    (-placement.rotation * std::f64::consts::PI) / 180.0,
                    0.0,
                    0.0,
                ),
            ),
            &scaled(
                if placement.flip_x { -1.0 } else { 1.0 },
                if placement.flip_y { -1.0 } else { 1.0 },
                0.0,
                0.0,
            ),
        ),
        &translated(offset.0, offset.1),
    );
    let mut node = load(g, id)?;
    set(&mut node, "flipX", JsValue::Bool(placement.flip_x));
    let typed = decode_node_json(js_value::to_json(&node))?;
    let Some(local) = local_transform_from_world(&typed, &world, &IDENTITY) else {
        return Ok(());
    };
    let node = load(g, id)?;
    let parent = text_at(&node, "parentId");
    let in_flow = match parent {
        Some(parent)
            if !parent.is_empty() && g.node(&crate::read::js::key(parent.as_str())).is_some() =>
        {
            layout_mode_of(g, &parent)? != "NONE"
                && text_at(&node, "layoutPositioning").as_deref() != Some("ABSOLUTE")
        }
        _ => false,
    };
    let (x, y) = if in_flow {
        (
            get(&node, "x").cloned().unwrap_or(JsValue::Undefined),
            get(&node, "y").cloned().unwrap_or(JsValue::Undefined),
        )
    } else {
        (n(local.x), n(local.y))
    };
    let patch = obj(vec![
        ("rotation", n(local.rotation)),
        ("flipX", JsValue::Bool(local.flip_x)),
        ("flipY", JsValue::Bool(local.flip_y)),
        ("x", x),
        ("y", y),
    ]);
    g.update_node(
        &crate::read::js::key(id),
        decode_node_patch_json(js_value::to_json(&patch))?,
    )
}

/// `placeLayers(graph, placements, groupIds)` (`placement.ts:59`).
pub fn place_layers_from(
    g: &mut Graph,
    placements: &[(String, Placement)],
    group_ids: &[String],
) -> Result<(), String> {
    for (id, placement) in placements {
        if g.node(&crate::read::js::key(id.as_str())).is_some()
            && !group_ids.contains(id)
            && !placement.is_plain()
        {
            place(g, id, *placement, (0.0, 0.0))?;
        }
    }
    let mut origins = Vec::new();
    for id in group_ids {
        if g.node(&crate::read::js::key(id.as_str())).is_some() {
            let group = load(g, id)?;
            let x = number_at(&group, "x").unwrap_or(f64::NAN);
            let y = number_at(&group, "y").unwrap_or(f64::NAN);
            origins.push((id.clone(), (x, y)));
        }
    }
    let mut fits = 0.0;
    for id in group_ids.iter().rev() {
        g.fit_enclosing_groups(&[crate::read::js::key(id.as_str())], &mut fits)?;
        if g.node(&crate::read::js::key(id.as_str())).is_none() {
            continue;
        }
        let Some((_, origin)) = origins.iter().find(|(k, _)| k == id) else {
            continue;
        };
        let Some((_, placement)) = placements.iter().find(|(k, _)| k == id) else {
            continue;
        };
        if placement.is_plain() {
            continue;
        }
        let node = load(g, id)?;
        let x = number_at(&node, "x").unwrap_or(f64::NAN);
        let y = number_at(&node, "y").unwrap_or(f64::NAN);
        place(g, id, *placement, (x - origin.0, y - origin.1))?;
    }
    Ok(())
}

/// `placeLayers(graph, placements, groupIds)`.
fn place_layers(g: &mut Graph, build: &Build) -> Result<(), String> {
    place_layers_from(g, &build.placements, &build.group_ids)
}

/// `claimSlot(build, instance, target)` (`slots.ts:35`).
pub fn claim_slot(g: &mut Graph, instance_id: &str, target_id: &str) -> Result<bool, String> {
    let target_key = crate::read::js::key(target_id);
    let scene_graph::scene::slots::SlotScope::Slot {
        frame,
        instance: owner,
        property_id,
    } = g.slot_scope(&target_key)
    else {
        return Ok(false);
    };
    if crate::read::js::units_text(&frame.0) != target_id
        || crate::read::js::units_text(&owner.0) != instance_id
    {
        return Ok(false);
    }
    g.claim_slot_content(&frame, &owner, &property_id)?;
    Ok(true)
}

/// `redrawIconAtLaidOutSize(node, pen, build)` (`nodes.ts:291`).
pub fn redraw_icon_at_laid_out_size(
    g: &mut Graph,
    id: &str,
    pen: &JsValue,
    build: &mut Build,
) -> Result<(), String> {
    let (w, h) = props::resolve_icon_sizing(pen, &mut build.ctx);
    if w.sizing == "FIXED" && h.sizing == "FIXED" {
        return Ok(());
    }
    let mut node = load(g, id)?;
    let mut images = props::Images {
        store: &mut build.images,
        graph: &mut g.images,
    };
    let fills = props::convert_paints(
        get(pen, "fill"),
        "fills",
        &mut build.ctx,
        Some(&mut node),
        &mut images,
    )?;
    set(&mut node, "fills", JsValue::Array(fills));
    store(g, &node)?;
    icons::draw_icon_layer(g, id, pen, build)
}

/// `withPluginData(entries, field, value)` of a JSON field of the pairdraw plugin.
fn with_plugin_data(entries: &[JsValue], key: &str, value: &JsValue) -> Vec<JsValue> {
    let mut out: Vec<JsValue> = entries
        .iter()
        .filter(|entry| {
            let plugin = text_at(entry, "pluginId");
            !(matches!(plugin.as_deref(), Some("pairdraw" | "open-pencil"))
                && text_at(entry, "key").as_deref() == Some(key))
        })
        .cloned()
        .collect();
    out.push(obj(vec![
        ("pluginId", s("pairdraw")),
        ("key", s(key)),
        ("value", s(&js::stringify(value))),
    ]));
    out
}

/// Starts a script: the id session of a new graph.
pub fn reset_script_state(id_session: u64) {
    ids::reset(id_session);
}

/// `writeLibraryLinks(graph, doc)`.
pub fn write_library_links(g: &mut Graph, doc: &JsValue) -> Result<(), String> {
    let root_id = crate::read::js::units_text(&g.root_id().0);
    if g.node(&crate::read::js::key(root_id.as_str())).is_none() {
        return Ok(());
    }
    let root = load(g, &root_id)?;
    let original = array_at(&root, "pluginData").unwrap_or(&[]).to_vec();
    let mut entries = original.clone();
    let mut changed = false;
    if let Some(imports) = get(doc, "imports").filter(|i| !js::keys(i).is_empty()) {
        entries = with_plugin_data(&entries, "penImports", imports);
        changed = true;
    }
    if let Some(publication) =
        get(doc, "sourceLibraryPublication").filter(|p| js_value::ops::truthy(p))
    {
        entries = with_plugin_data(&entries, "sourceLibraryPublication", publication);
        changed = true;
    }
    if changed {
        let patch = obj(vec![("pluginData", JsValue::Array(entries))]);
        g.update_node(
            &crate::read::js::key(root_id.as_str()),
            decode_node_patch_json(js_value::to_json(&patch))?,
        )?;
    }
    if let Some(bindings) = array_at(doc, "enabledLibraries") {
        // `new Map(bindings.map((binding) => [binding.libraryId, binding]))`
        g.enabled_libraries = bindings
            .iter()
            .map(|binding| {
                let id = get(binding, "libraryId")
                    .and_then(|id| js_value::ops::to_js_string(id).ok())
                    .unwrap_or_else(|| "undefined".encode_utf16().collect());
                (JsString(id), binding.clone())
            })
            .collect();
    }
    Ok(())
}

/// Reads `doc` onto `g` as `buildPenGraph` does, returning the warnings in order:
/// `("unknownVariable", name)` and `("unknownNodeType", type)`.
///
/// `images` are the files the host loaded, by the URLs paints name them with
/// (`createImageStore(graph, images)`).
pub fn read_pen(
    g: &mut Graph,
    doc: &JsValue,
    images: Vec<(String, Vec<u8>)>,
) -> Result<Vec<(String, String)>, String> {
    read_pen_with_options(
        g,
        doc,
        ReadPenOptions {
            images,
            ..ReadPenOptions::default()
        },
    )
}

/// Reads `doc` onto `g` with `images`, `fonts`, and `imports` options.
pub fn read_pen_with_options(
    g: &mut Graph,
    doc: &JsValue,
    options: ReadPenOptions,
) -> Result<Vec<(String, String)>, String> {
    read_pen_inner(g, doc, options, None)
}

/// A host's `layout` option of `buildPenGraph`: lays out the whole graph.
pub type LayoutFn<'a> = &'a mut dyn FnMut(&mut Graph) -> Result<(), String>;

/// `buildPenGraph(doc, options)` with a `layout` option.
pub fn read_pen_laid_out(
    g: &mut Graph,
    doc: &JsValue,
    options: ReadPenOptions,
    layout: LayoutFn<'_>,
) -> Result<Vec<(String, String)>, String> {
    read_pen_inner(g, doc, options, Some(layout))
}

fn read_pen_inner(
    g: &mut Graph,
    doc: &JsValue,
    options: ReadPenOptions,
    mut layout: Option<LayoutFn<'_>>,
) -> Result<Vec<(String, String)>, String> {
    for page in g.get_pages(true) {
        g.delete_node(&page)?;
    }
    let merged_doc = crate::imports::with_imports(doc, &options.imports);
    let mut build = Build {
        new_layers: Vec::new(),
        ctx: VarContext::build(g, &merged_doc)?,
        effective: IndexMap::new(),
        placements: Vec::new(),
        group_ids: Vec::new(),
        components: Vec::new(),
        instances: Vec::new(),
        icon_components: Vec::new(),
        icon_page_id: None,
        replaced: Vec::new(),
        images: crate::images::ImageStore::new(options.images),
        fonts: options.fonts,
        icons: None,
    };
    let children = array_at(doc, "children").unwrap_or(&[]);
    collect_components(children, &mut build.components);
    for (_, imported) in &options.imports {
        collect_components(
            array_at(&imported.doc, "children").unwrap_or(&[]),
            &mut build.components,
        );
    }
    let name = given(doc, "name")
        .or_else(|| children.first().and_then(|c| given(c, "name")))
        .map(|name| match name {
            JsValue::String(units) => JsString(units.clone()),
            other => crate::read::js::key(js::js_string(other).as_str()),
        })
        .unwrap_or_else(|| crate::read::js::key("Page 1"));
    let page = crate::read::js::units_text(&g.add_page(&name)?.0);
    for child in children {
        create_scene_node(g, child, &page, &mut build)?;
    }
    let library_roots = crate::library::create_library_roots(
        g,
        doc,
        &options.imports,
        &mut build,
        create_scene_node,
    )?;
    instances::populate_instances(g, &mut build)?;
    if let Some(layout) = layout.as_mut() {
        layout(g)?;
    }
    draw_at_final_size(g, &mut build, layout.is_some())?;
    place_layers(g, &build)?;
    if let Some(layout) = layout.as_mut()
        && groups_in_flow(g, &build.group_ids)?
    {
        layout(g)?;
        draw_at_final_size(g, &mut build, true)?;
    }
    icons::remove_unused_icon_components(g, &mut build)?;
    crate::library::mark_library_roots(g, &library_roots)?;
    if g.get_pages(true).is_empty() {
        g.add_page(&crate::read::js::key("Page 1"))?;
    }
    if let Some(sources) = array_at(doc, "tokenSources").filter(|t| !t.is_empty()) {
        let root = g.root_id().clone();
        let rekeyed = scene_graph::scene::token_sources::rekey_token_sources(g, sources);
        let entries = scene_graph::scene::token_sources::token_sources_plugin_data(g, &rekeyed)?;
        let list: Vec<JsValue> = entries
            .iter()
            .map(|e| {
                obj(vec![
                    ("pluginId", JsValue::String(e.plugin_id.0.clone())),
                    ("key", JsValue::String(e.key.0.clone())),
                    ("value", JsValue::String(e.value.0.clone())),
                ])
            })
            .collect();
        let patch = obj(vec![("pluginData", JsValue::Array(list))]);
        g.update_node(&root, decode_node_patch_json(js_value::to_json(&patch))?)?;
    }
    if let Some(memory) = get(doc, "designMemory").filter(|m| js_value::ops::truthy(m)) {
        g.write_design_memory(Some(memory))?;
    }
    if let Some(statuses) = get(doc, "statuses").filter(|m| js_value::ops::truthy(m)) {
        g.write_status_workflow(Some(statuses))?;
    }
    write_library_links(g, doc)?;
    Ok(build.ctx.warnings)
}
