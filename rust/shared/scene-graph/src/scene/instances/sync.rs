//! Instance sync (`instances/sync.ts`, the sync half of `instances/index.ts` and the helpers only
//! it reaches: `assignments.ts`, `content-size.ts`, `placement.ts`, `modes.ts`,
//! `main-component.ts` and `vector-geometry.ts`): copies follow their component's layers, keeping
//! what the instance overrides, binds or assigns.

use std::collections::HashSet;

use indexmap::IndexSet;
use js_value::JsValue;

use super::clone::copy_prop;
use super::copies::SyncContext;
use super::overrides::{
    binding_override_field, copied_component_layer_id, descendant_fields, empty_state,
    has_instance_override, overridden_binding_field, override_keys, set_instance_override,
    variable_mode_override_field,
};
use super::{id_of, overrides_patch};
use crate::instance_fields::{
    INSTANCE_FRAME_FOLLOWED_FIELDS, INSTANCE_SYNC_FIELD_OWNERS, INSTANCE_SYNC_FIELDS,
    INSTANCE_SYNC_PROPS,
};
use crate::scene::fields::{PatchExt, assign, get};
use crate::scene::layout::enforced_aspect_ratio;
use crate::scene::resize::{
    layout_constrained_child_rect, paths, resized_child_rect, shape_geometry_changes,
};
use crate::scene::rules::{
    STROKE_LINE_FIELDS, TEXT_SHAPING_FIELDS, stroke_line, with_stroke_lines,
};
use crate::scene::slots::slot_property_id;
use crate::scene::values::{deep_eq, num, value_text};
use crate::scene::variables::{Fallback, paint_binding_target};
use crate::scene::{Graph, GraphResult, child_ids, kind_of, truthy_id};
use crate::types::{
    Field, JsString, NodeField, NodePatch, Record, SceneNode, Slot, Vector, VectorNetwork,
};

const UNDEFINED: &str = r#"{"$undefined":true}"#;

/// The first `TEXT_METRIC_FIELDS` (fields/text.ts:4) lead `TEXT_SHAPING_FIELDS`.
const TEXT_METRIC_COUNT: usize = 15;

/// `PLACEMENT_FIELDS` (placement.ts:6).
const PLACEMENT_FIELDS: [&str; 4] = ["x", "y", "width", "height"];

/// `STROKE_OUTLINE_FIELDS` (vector-geometry.ts:9).
const STROKE_OUTLINE_FIELDS: [&str; 7] = [
    "strokes",
    "strokeWeight",
    "strokeAlign",
    "strokeCap",
    "strokeJoin",
    "strokeMiterLimit",
    "dashPattern",
];

/// `PATH_TOLERANCE` (vector-geometry.ts:7).
const PATH_TOLERANCE: f64 = 1e-3;

/// `INSTANCE_CHAIN_LIMIT` (assignments.ts:13).
const INSTANCE_CHAIN_LIMIT: usize = 16;

/// A captured layer of `captureInstanceOverrides`: its name path, snapshot and kept fields.
type Captured = (String, SceneNode, Vec<JsString>);

/// A field predicate: what a sync keeps or protects.
type Pred<'a> = &'a dyn Fn(&str) -> bool;

/// Whether a patch value is set: present and not `undefined`.
fn defined(field: Option<&NodeField>) -> bool {
    field.is_some_and(|f| value_text(f) != UNDEFINED)
}

/// `updates[key] ?? node[key]`.
fn or_node(updates: &NodePatch, node: &SceneNode, key: &str) -> Option<NodeField> {
    match updates.field(key) {
        Some(f) if !matches!(value_text(f).as_str(), UNDEFINED | "null") => Some(f.clone()),
        _ => get(node, key),
    }
}

/// `{ ...node, ...updates }`.
fn merged(node: &SceneNode, updates: &NodePatch) -> SceneNode {
    let mut copy = node.clone();
    assign(&mut copy, updates);
    copy
}

fn text_eq(field: &Field<impl Copy + EnumText>, text: &str) -> bool {
    field.value().is_some_and(|v| v.enum_text() == text)
}

/// The text of a string-literal union value.
trait EnumText {
    fn enum_text(self) -> &'static str;
}

macro_rules! enum_text {
    ($($t:ty),*) => {$(
        impl EnumText for $t {
            fn enum_text(self) -> &'static str {
                self.as_str()
            }
        }
    )*};
}
enum_text!(
    crate::types::LayoutMode,
    crate::types::SceneNodeLayoutPositioning,
    crate::types::TextAutoResize
);

fn records(node: &SceneNode) -> (Record<JsString>, Record<Slot<f64>>, Record<JsString>) {
    (
        node.bound_variables.value().cloned().unwrap_or_default(),
        node.variable_binding_scales
            .value()
            .cloned()
            .unwrap_or_default(),
        node.variable_modes.value().cloned().unwrap_or_default(),
    )
}

fn keys<T>(record: &Record<T>) -> Vec<String> {
    record.0.iter().map(|(k, _)| k.to_string()).collect()
}

fn remove<T>(record: &mut Record<T>, key: &str) {
    record.0.retain(|(k, _)| k != key);
}

fn self_keys(node: &SceneNode) -> Vec<String> {
    node.instance_overrides
        .value()
        .map(|state| state.self_.iter().map(|(k, _)| k.to_string()).collect())
        .unwrap_or_default()
}

/// `bindingProtection(scopes)` (sync.ts:97): the fields the scopes protect.
fn binding_protection(scopes: &[Vec<String>]) -> HashSet<String> {
    let mut fields = HashSet::new();
    for scope in scopes {
        let per_field = scope.iter().any(|f| overridden_binding_field(f).is_some());
        for field in scope {
            if field != "boundVariables" || !per_field {
                fields.insert(field.clone());
            }
        }
    }
    fields
}

/// The predicate `bindingProtection` returns.
fn protects(fields: &HashSet<String>, field: &str) -> bool {
    if fields.contains(field) {
        return true;
    }
    overridden_binding_field(field)
        .and_then(paint_binding_target)
        .is_some_and(|(list, _)| fields.contains(list.as_str()))
}

/// `ownsSelfFillField(target, field)` (main-component.ts:26) on the target's own override keys.
fn owns_self_fill_field(own: &[String], field: &str) -> bool {
    let has = |key: &str| own.iter().any(|k| k == key);
    if field == "fills" || field == "fillStyleId" {
        return has(field) || has("fills");
    }
    overridden_binding_field(field)
        .and_then(paint_binding_target)
        .is_some_and(|(list, _)| list.as_str() == "fills")
        && (has(field) || has("boundVariables") || has("fills"))
}

/// `isProtectedSyncField(node, key, protectedField)` (sync.ts:146).
fn is_protected_sync_field(bound: &[String], key: &str, protected: Pred<'_>) -> bool {
    protected(key)
        || (bound.iter().any(|k| k == key)
            && (protected("boundVariables") || protected(&binding_override_field(key).to_string())))
}

/// `syncBindingFields(target, source, updates, protectedField)` (sync.ts:113).
fn sync_binding_fields(
    target: &SceneNode,
    source: &SceneNode,
    updates: &mut NodePatch,
    protected: Pred<'_>,
) {
    if protected("boundVariables") {
        return;
    }
    let (source_bound, source_scales, _) = records(source);
    let (target_bound, target_scales, _) = records(target);
    let mut bindings = source_bound.clone();
    let mut scales = source_scales.clone();
    let mut fields: IndexSet<String> = IndexSet::new();
    fields.extend(keys(&source_bound));
    fields.extend(keys(&target_bound));
    fields.extend(keys(&target_scales));
    for field in fields {
        if !protected(&binding_override_field(&field).to_string()) {
            continue;
        }
        match target_bound.get(&field) {
            Some(value) => bindings.insert(JsString(field.encode_utf16().collect()), value.clone()),
            None => remove(&mut bindings, &field),
        }
        match target_scales.get(&field) {
            Some(Slot::Value(value)) => scales.insert(
                JsString(field.encode_utf16().collect()),
                Slot::Value(*value),
            ),
            _ => remove(&mut scales, &field),
        }
    }
    updates.put(NodeField::Boundvariables(Slot::Value(bindings)));
    updates.put(NodeField::Variablebindingscales(Slot::Value(scales)));
}

/// `syncedVariableModes(target, source, overridden)` (modes.ts:22).
fn synced_variable_modes(
    target: &SceneNode,
    source: &SceneNode,
    overridden: Pred<'_>,
) -> Option<Record<JsString>> {
    if overridden("variableModes") {
        return None;
    }
    let (_, _, source_modes) = records(source);
    let (_, _, target_modes) = records(target);
    let mut modes = source_modes.clone();
    let mut collections: IndexSet<String> = IndexSet::new();
    collections.extend(keys(&source_modes));
    collections.extend(keys(&target_modes));
    for collection in collections {
        if !overridden(&variable_mode_override_field(&collection).to_string()) {
            continue;
        }
        match target_modes.get(&collection) {
            Some(mode) => modes.insert(JsString(collection.encode_utf16().collect()), mode.clone()),
            None => remove(&mut modes, &collection),
        }
    }
    Some(modes)
}

/// `syncVariableModeFields(target, source, updates, protectedField)` (sync.ts:134).
fn sync_variable_mode_fields(
    target: &SceneNode,
    source: &SceneNode,
    updates: &mut NodePatch,
    protected: Pred<'_>,
) {
    let own = if kind_of(target) == "INSTANCE" {
        self_keys(target)
    } else {
        Vec::new()
    };
    let claimed = |field: &str| protected(field) || own.iter().any(|k| k == field);
    if let Some(modes) = synced_variable_modes(target, source, &claimed) {
        updates.put(NodeField::Variablemodes(Slot::Value(modes)));
    }
}

fn number(field: Option<&NodeField>) -> Option<f64> {
    match field? {
        NodeField::Width(Slot::Value(n)) | NodeField::Height(Slot::Value(n)) => Some(*n),
        _ => None,
    }
}

/// `transformVectorNetwork([sx, 0, 0, 0, sy, 0, 0, 0, 1], network)` (vector-network.ts:48).
fn scaled_network(network: &VectorNetwork, sx: f64, sy: f64) -> VectorNetwork {
    let mut copy = network.clone();
    for vertex in &mut copy.vertices {
        let (x, y) = (vertex.x, vertex.y);
        vertex.x = sx * x + 0.0 * y + 0.0;
        vertex.y = 0.0 * x + sy * y + 0.0;
    }
    let map = |v: &Vector| Vector {
        x: sx * v.x + 0.0 * v.y,
        y: 0.0 * v.x + sy * v.y,
    };
    for segment in &mut copy.segments {
        segment.tangent_start = map(&segment.tangent_start);
        segment.tangent_end = map(&segment.tangent_end);
    }
    copy.rebuild_regions();
    copy
}

/// `samePath(a, b)` (vector-geometry.ts:23), with `null` and `undefined` apart.
fn same_path(a: &Field<Option<VectorNetwork>>, b: Option<&VectorNetwork>) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() <= PATH_TOLERANCE;
    let (a, b) = match (a, b) {
        (Field::Value(Some(a)), Some(b)) => (a, b),
        (Field::Value(None), None) => return true,
        _ => return false,
    };
    if a.vertices.len() != b.vertices.len() || a.segments.len() != b.segments.len() {
        return false;
    }
    let same_vertices = a.vertices.iter().zip(&b.vertices).all(|(v, w)| {
        let mut rest = v.clone();
        let mut other = w.clone();
        (rest.x, rest.y, other.x, other.y) = (0.0, 0.0, 0.0, 0.0);
        near(v.x, w.x) && near(v.y, w.y) && rest == other
    });
    let same_segments = a.segments.iter().zip(&b.segments).all(|(s, o)| {
        s.start == o.start
            && s.end == o.end
            && near(s.tangent_start.x, o.tangent_start.x)
            && near(s.tangent_start.y, o.tangent_start.y)
            && near(s.tangent_end.x, o.tangent_end.x)
            && near(s.tangent_end.y, o.tangent_end.y)
    });
    same_vertices && same_segments && a.regions == b.regions
}

/// `followVectorGeometry(updates, copy, source)` (vector-geometry.ts:55).
fn follow_vector_geometry(updates: &mut NodePatch, copy: &SceneNode, source: &SceneNode) {
    if kind_of(source) != "VECTOR" {
        return;
    }
    let width = number(updates.field("width")).unwrap_or_else(|| num(&copy.width));
    let height = number(updates.field("height")).unwrap_or_else(|| num(&copy.height));
    let (sw, sh) = (num(&source.width), num(&source.height));
    let sx = if sw > 0.0 { width / sw } else { 1.0 };
    let sy = if sh > 0.0 { height / sh } else { 1.0 };
    let scaled = sx != 1.0 || sy != 1.0;
    let network = source.vector_network.value().cloned().flatten().map(|n| {
        if scaled {
            scaled_network(&n, sx, sy)
        } else {
            let mut copy = n;
            copy.rebuild_regions();
            copy
        }
    });
    if same_path(&copy.vector_network, network.as_ref()) {
        return;
    }
    let (fx, fy) = if scaled { (sx, sy) } else { (1.0, 1.0) };
    let outlines = |field: &Field<Vec<crate::types::GeometryPath>>| {
        paths(field.value().map_or(&[][..], Vec::as_slice), fx, fy)
    };
    let strokes_alike = STROKE_OUTLINE_FIELDS
        .iter()
        .all(|f| deep_eq(or_node(updates, copy, f).as_ref(), get(source, f).as_ref()));
    updates.put(NodeField::Vectornetwork(Slot::Value(network)));
    updates.put(NodeField::Fillgeometry(Slot::Value(outlines(
        &source.fill_geometry,
    ))));
    updates.put(NodeField::Strokegeometry(Slot::Value(if strokes_alike {
        outlines(&source.stroke_geometry)
    } else {
        Vec::new()
    })));
}

/// `remeasureChangedText(updates, copy)` (content-size.ts:79).
fn remeasure_changed_text(updates: &mut NodePatch, copy: &SceneNode) {
    if kind_of(copy) != "TEXT" || !matches!(copy.derived_layout, Field::Value(Some(_))) {
        return;
    }
    let metric = &TEXT_SHAPING_FIELDS[..TEXT_METRIC_COUNT];
    if updates.keys().iter().any(|k| metric.contains(k)) {
        updates.put(NodeField::Derivedlayout(Slot::Value(None)));
    }
}

/// `SyncedPlacement` (content-size.ts:42): the placed box, and whether the sync places each axis.
struct Placement {
    placed: (f64, f64, f64, f64),
    x: bool,
    y: bool,
}

fn rect(node: &SceneNode) -> (f64, f64, f64, f64) {
    (
        num(&node.x),
        num(&node.y),
        num(&node.width),
        num(&node.height),
    )
}

/// `PROPERTY_REFERENCE_FIELDS` (assignments.ts:7).
fn reference_field(kind: &str) -> Option<&'static str> {
    match kind {
        "VISIBLE" => Some("visible"),
        "TEXT" => Some("text"),
        "INSTANCE_SWAP" => Some("componentId"),
        _ => None,
    }
}

/// An enclosing assignment: the instance and the value it assigns.
struct Assignment {
    instance: JsString,
    value: JsString,
}

impl Graph {
    /// `enclosingInstanceOverrideFields(graph, node)` (sync.ts:390).
    fn enclosing_instance_override_fields(&self, node: &SceneNode) -> Vec<Vec<String>> {
        let id = id_of(node);
        let mut fields = Vec::new();
        let mut parent = self.parent_node(node);
        while let Some(current) = parent {
            if kind_of(current) == "INSTANCE" {
                fields.push(
                    current
                        .instance_overrides
                        .value()
                        .and_then(|state| descendant_fields(state, &id))
                        .map(|f| f.iter().map(|(k, _)| k.to_string()).collect())
                        .unwrap_or_default(),
                );
            }
            parent = self.parent_node(current);
        }
        fields
    }

    /// `placedByConstraints(source, compParent, instParent, factor)` (placement.ts:13).
    fn placed_by_constraints(
        source: &SceneNode,
        comp_parent: &SceneNode,
        inst_parent: &SceneNode,
        factor: f64,
    ) -> SceneNode {
        let before = (
            num(&comp_parent.width) * factor,
            num(&comp_parent.height) * factor,
        );
        let after = (num(&inst_parent.width), num(&inst_parent.height));
        if before.0 == after.0 && before.1 == after.1 {
            return source.clone();
        }
        let (x, y, width, height) = layout_constrained_child_rect(
            rect(source),
            before,
            after,
            source.horizontal_constraint.value().copied(),
            source.vertical_constraint.value().copied(),
            enforced_aspect_ratio(source),
            Some(source),
        );
        let mut placed = source.clone();
        placed.x = Field::Value(x);
        placed.y = Field::Value(y);
        placed.width = Field::Value(width);
        placed.height = Field::Value(height);
        placed
    }

    /// `copySyncedFields(updates, copy, source, input)` (sync.ts:186).
    fn copy_synced_fields(
        &self,
        updates: &mut NodePatch,
        copy: &SceneNode,
        source: &SceneNode,
        parents: (&SceneNode, &SceneNode),
        factor: f64,
        skip: Pred<'_>,
    ) -> GraphResult<Placement> {
        let (comp_parent, inst_parent) = parents;
        let placed_by_layout = !text_eq(&inst_parent.layout_mode, "NONE")
            && !text_eq(&source.layout_positioning, "ABSOLUTE");
        let placed = if placed_by_layout {
            source.clone()
        } else {
            Self::placed_by_constraints(source, comp_parent, inst_parent, factor)
        };
        for key in INSTANCE_SYNC_FIELDS {
            if *key == "boundVariables" || *key == "variableModes" {
                continue;
            }
            if placed_by_layout && (*key == "x" || *key == "y") {
                continue;
            }
            if skip(key) {
                continue;
            }
            let owner = INSTANCE_SYNC_FIELD_OWNERS
                .iter()
                .find(|(field, _)| field == key)
                .map(|(_, owner)| *owner);
            if owner.is_some_and(skip) {
                continue;
            }
            let from = if PLACEMENT_FIELDS.contains(key) {
                &placed
            } else {
                source
            };
            if deep_eq(get(copy, key).as_ref(), get(from, key).as_ref()) {
                continue;
            }
            copy_prop(updates, from, key)?;
        }
        if defined(updates.field("fills")) {
            let style = if skip("fillStyleId") {
                &copy.fill_style_id
            } else {
                &source.fill_style_id
            };
            updates.put(NodeField::Fillstyleid(match style {
                Field::Value(v) => Slot::Value(v.clone()),
                _ => Slot::Undefined,
            }));
        }
        follow_vector_geometry(updates, copy, source);
        remeasure_changed_text(updates, copy);
        Ok(Placement {
            placed: rect(&placed),
            x: !placed_by_layout && !skip("x"),
            y: !placed_by_layout && !skip("y"),
        })
    }

    /// `contentSizedAxes(graph, current, source, updates)` (content-size.ts:16).
    fn content_sized_axes(
        &self,
        current: &SceneNode,
        source: &SceneNode,
        updates: &NodePatch,
    ) -> (bool, bool) {
        let copy = merged(current, updates);
        if kind_of(&copy) == "TEXT" {
            if TEXT_SHAPING_FIELDS
                .iter()
                .all(|f| deep_eq(get(&copy, f).as_ref(), get(source, f).as_ref()))
            {
                return (false, false);
            }
            let both = text_eq(&copy.text_auto_resize, "WIDTH_AND_HEIGHT");
            return (both, both || text_eq(&copy.text_auto_resize, "HEIGHT"));
        }
        let laid_out = |axis: &str| {
            let sizing = self.layout_sizing(&copy, axis);
            sizing == "FILL" || (sizing == "HUG" && !text_eq(&copy.layout_mode, "NONE"))
        };
        (laid_out("HORIZONTAL"), laid_out("VERTICAL"))
    }

    /// `keepOwnContentSize(graph, updates, copy, source, placement)` (content-size.ts:52).
    fn keep_own_content_size(
        &self,
        updates: &mut NodePatch,
        copy: &SceneNode,
        source: &SceneNode,
        placement: Option<&Placement>,
    ) {
        let (width, height) = self.content_sized_axes(copy, source, updates);
        if width {
            updates.drop_key("width");
        }
        if height {
            updates.drop_key("height");
        }
        let Some(placement) = placement else {
            return;
        };
        let last = merged(copy, updates);
        let (fw, fh) = (num(&last.width), num(&last.height));
        let (x, y, _, _) = resized_child_rect(
            placement.placed,
            (fw, fh),
            last.horizontal_constraint.value().copied(),
            last.vertical_constraint.value().copied(),
        );
        if placement.x && fw != placement.placed.2 {
            updates.put(NodeField::X(Slot::Value(x)));
        }
        if placement.y && fh != placement.placed.3 {
            updates.put(NodeField::Y(Slot::Value(y)));
        }
    }

    /// `applySyncedModes(graph, target, updates)` (sync.ts:285).
    fn apply_synced_modes(&mut self, target: &JsString, updates: &NodePatch) -> GraphResult<()> {
        let Some(modes @ NodeField::Variablemodes(Slot::Value(_))) = updates.field("variableModes")
        else {
            return Ok(());
        };
        let Some(node) = self.nodes.get(target) else {
            return Ok(());
        };
        if !deep_eq(Some(modes), get(node, "variableModes").as_ref()) {
            self.update_node(target, NodePatch(vec![modes.clone()]))?;
        }
        Ok(())
    }

    /// `resolveBoundNumbersInPlace(graph, target, updates, kept)` (sync.ts:242).
    fn resolve_bound_numbers_in_place(
        &mut self,
        target_id: &JsString,
        updates: &mut NodePatch,
        kept: Pred<'_>,
    ) -> GraphResult<()> {
        let Some(target) = self.nodes.get(target_id) else {
            return Ok(());
        };
        let (own_bound, _, _) = records(target);
        let given = match updates.field("boundVariables") {
            Some(NodeField::Boundvariables(Slot::Value(record))) => Some(record.clone()),
            _ => None,
        };
        let bound = given.clone().unwrap_or_else(|| own_bound.clone());
        let rebound: Vec<String> = match &given {
            Some(record) => record
                .0
                .iter()
                .filter(|(k, v)| own_bound.get(&k.to_string()) != Some(v))
                .map(|(k, _)| k.to_string())
                .collect(),
            None => Vec::new(),
        };
        use crate::scene::variables::{
            effect_binding_target, effect_color_binding_target, is_numeric_field,
            layout_grid_binding_target,
        };
        let lists: Vec<String> = bound
            .0
            .iter()
            .filter_map(|(k, _)| {
                let k = k.to_string();
                let list = if effect_binding_target(&k).is_some()
                    || effect_color_binding_target(&k).is_some()
                {
                    "effects"
                } else if layout_grid_binding_target(&k).is_some() {
                    "layoutGrids"
                } else {
                    return None;
                };
                updates.has(list).then(|| list.to_owned())
            })
            .collect();
        let has_binding = |field: &str| {
            if field == "effects" || field == "layoutGrids" {
                let prefix = format!("{field}/");
                bound
                    .0
                    .iter()
                    .any(|(k, _)| k.to_string().starts_with(&prefix))
            } else {
                bound.get(field).is_some_and(|v| !v.0.is_empty())
            }
        };
        let mut candidates: IndexSet<String> = IndexSet::new();
        candidates.extend(updates.keys().into_iter().map(str::to_owned));
        candidates.extend(rebound);
        candidates.extend(lists);
        let synced: Vec<String> = candidates
            .into_iter()
            .filter(|f| {
                (is_numeric_field(f)
                    || effect_binding_target(f).is_some()
                    || layout_grid_binding_target(f).is_some()
                    || f == "effects"
                    || f == "layoutGrids")
                    && has_binding(f)
                    && !kept(f)
            })
            .collect();
        if synced.is_empty() {
            return Ok(());
        }
        self.apply_synced_modes(target_id, updates)?;
        let Some(target) = self.nodes.get(target_id) else {
            return Ok(());
        };
        let all = merged(target, updates);
        let resolved = self.resolved_numeric_bindings(&all, Fallback::Active);
        for field in &synced {
            if let Some(value) = resolved.field(field) {
                updates.put(value.clone());
            }
        }
        if synced.iter().any(|f| f == "effects") {
            let mut with_effects = all.clone();
            if let Some(effects @ NodeField::Effects(Slot::Value(_))) = updates.field("effects") {
                crate::scene::fields::set(&mut with_effects, effects.clone());
            }
            if let Some(colors) = self.resolved_effect_color_bindings(&with_effects) {
                updates.put(NodeField::Effects(Slot::Value(colors)));
            }
        }
        Ok(())
    }

    /// `applySyncedStrokeLines(graph, target, updates, kept)` (sync.ts:295).
    pub(super) fn apply_synced_stroke_lines(
        &self,
        target_id: &JsString,
        updates: &mut NodePatch,
        kept: Pred<'_>,
    ) {
        let Some(NodeField::Strokes(Slot::Value(strokes))) = updates.field("strokes").cloned()
        else {
            return;
        };
        let Some(first) = strokes.first() else {
            return;
        };
        let Some(target) = self.nodes.get(target_id) else {
            return;
        };
        let (own_bound, own_scales, _) = records(target);
        let bound = match updates.field("boundVariables") {
            Some(NodeField::Boundvariables(Slot::Value(r))) => r.clone(),
            _ => own_bound,
        };
        let scales = match updates.field("variableBindingScales") {
            Some(NodeField::Variablebindingscales(Slot::Value(r))) => r.clone(),
            _ => own_scales,
        };
        let bound_weight = if kept("strokeWeight") {
            None
        } else {
            bound
                .get("strokeWeight")
                .filter(|v| !v.0.is_empty())
                .cloned()
        };
        let weight_scale = match scales.get("strokeWeight") {
            Some(Slot::Value(n)) => *n,
            _ => 1.0,
        };
        let resolved = bound_weight.and_then(|v| self.node_number(target_id, &v, Fallback::Active));
        let mut lines = NodePatch::default();
        for field in STROKE_LINE_FIELDS {
            let own = kept(field);
            let synced = if own {
                get(target, field)
            } else {
                updates.field(field).cloned()
            };
            let value = match resolved {
                Some(weight) if field == "strokeWeight" => {
                    Some(NodeField::Strokeweight(Slot::Value(weight * weight_scale)))
                }
                _ => synced,
            };
            let Some(value) = value.filter(|v| defined(Some(v))) else {
                continue;
            };
            let differs = if own {
                strokes
                    .iter()
                    .any(|s| !deep_eq(Some(&value), stroke_line(s, field).as_ref()))
            } else {
                !deep_eq(Some(&value), stroke_line(first, field).as_ref())
            };
            if differs {
                lines.put(value);
            }
        }
        if !lines.0.is_empty() {
            updates.put(NodeField::Strokes(Slot::Value(with_stroke_lines(
                &strokes, &lines,
            ))));
        }
    }

    /// `updateSyncedProps(graph, target, updates, kept)` (sync.ts:222).
    fn update_synced_props(
        &mut self,
        target_id: &JsString,
        mut updates: NodePatch,
        kept: Pred<'_>,
    ) -> GraphResult<()> {
        self.resolve_bound_numbers_in_place(target_id, &mut updates, kept)?;
        if ["fills", "strokes", "boundVariables"]
            .iter()
            .any(|k| defined(updates.field(k)))
        {
            self.apply_synced_modes(target_id, &updates)?;
            self.keep_copy_bound_paints(target_id, &mut updates);
        }
        self.apply_synced_stroke_lines(target_id, &mut updates, kept);
        let Some(target) = self.nodes.get(target_id) else {
            return Ok(());
        };
        let mut changed = NodePatch(
            updates
                .0
                .iter()
                .filter(|f| !deep_eq(get(target, f.name()).as_ref(), Some(f)))
                .cloned()
                .collect(),
        );
        if changed.has("fills")
            && let Some(style) = updates.field("fillStyleId")
            && defined(Some(style))
        {
            changed.put(style.clone());
        }
        if !changed.0.is_empty() {
            self.update_node(target_id, changed)?;
        }
        Ok(())
    }

    // --- Assignments (assignments.ts) -----------------------------------------------------------

    /// `definesProperty(graph, instance, propertyId)` (assignments.ts:15).
    fn defines_property(&self, instance: &SceneNode, property: &JsString) -> bool {
        let mut component = truthy_id(&instance.component_id).and_then(|c| self.nodes.get(c));
        let mut hops = 0;
        while let Some(node) = component {
            if kind_of(node) != "INSTANCE" || hops >= INSTANCE_CHAIN_LIMIT {
                break;
            }
            component = truthy_id(&node.component_id).and_then(|c| self.nodes.get(c));
            hops += 1;
        }
        let set = component
            .and_then(|c| self.parent_node(c))
            .filter(|p| kind_of(p) == "COMPONENT_SET");
        [component, set].into_iter().flatten().any(|node| {
            node.component_property_definitions
                .value()
                .is_some_and(|defs| defs.iter().any(|d| d.id == *property))
        })
    }

    /// `findEnclosingAssignment(graph, node, propertyId)` (assignments.ts:36).
    fn find_enclosing_assignment(
        &self,
        node: &SceneNode,
        property: &JsString,
    ) -> Option<Assignment> {
        let mut current = self.parent_node(node);
        while let Some(parent) = current {
            if kind_of(parent) == "INSTANCE" {
                if let Some(value) = parent
                    .component_property_assignments
                    .value()
                    .and_then(|a| a.0.iter().find(|(k, _)| k == property))
                {
                    return Some(Assignment {
                        instance: id_of(parent),
                        value: value.1.clone(),
                    });
                }
                if self.defines_property(parent, property) {
                    return None;
                }
            }
            current = self.parent_node(parent);
        }
        None
    }

    /// `enclosingInstances(graph, node)` (assignments.ts:66).
    fn enclosing_instances(&self, node: &SceneNode) -> Vec<&SceneNode> {
        let mut found = Vec::new();
        let mut parent = self.parent_node(node);
        while let Some(current) = parent {
            if kind_of(current) == "INSTANCE" {
                found.push(current);
            }
            parent = self.parent_node(current);
        }
        found
    }

    /// `textEditOutranks(graph, layer, propertyId, assignment)` (assignments.ts:84).
    fn text_edit_outranks(
        &self,
        layer: &SceneNode,
        property: &JsString,
        assignment: &Assignment,
    ) -> bool {
        let instances = self.enclosing_instances(layer);
        let outermost = |node: &JsString, field: &JsString| -> Option<usize> {
            instances.iter().rposition(|instance| {
                instance
                    .instance_overrides
                    .value()
                    .and_then(|state| descendant_fields(state, node))
                    .is_some_and(|f| f.iter().any(|(k, _)| k == field))
            })
        };
        let Some(text_level) = outermost(&id_of(layer), &JsString("text".encode_utf16().collect()))
        else {
            return false;
        };
        let overridden = outermost(
            &assignment.instance,
            &super::overrides::assignment_override_field(property),
        );
        let level = match overridden {
            Some(level) => Some(level),
            None => instances
                .iter()
                .position(|i| id_of(i) == assignment.instance),
        };
        // `indexOf` gives -1 when the instance is not enclosing.
        level.is_none_or(|level| text_level > level)
    }

    /// `applyEnclosingAssignments(graph, clone)` (assignments.ts:111).
    fn apply_enclosing_assignments(&mut self, clone_id: &JsString) -> GraphResult<()> {
        let Some(clone) = self.nodes.get(clone_id) else {
            return Ok(());
        };
        let references = clone
            .component_property_references
            .value()
            .cloned()
            .unwrap_or_default();
        for reference in references {
            let Some(field) = reference_field(reference.field.as_str()) else {
                continue;
            };
            let Some(clone) = self.nodes.get(clone_id) else {
                break;
            };
            let Some(assignment) = self.find_enclosing_assignment(clone, &reference.property_id)
            else {
                continue;
            };
            let value = assignment.value;
            match field {
                "visible" => self.update_node(
                    clone_id,
                    NodePatch(vec![NodeField::Visible(Slot::Value(value == *"true"))]),
                )?,
                "text" => {
                    self.update_node(
                        clone_id,
                        NodePatch(vec![NodeField::Text(Slot::Value(value))]),
                    )?;
                }
                _ => {
                    if kind_of(clone) == "INSTANCE" && self.nodes.contains_key(&value) {
                        self.swap_instance_component(clone_id, &value, false, true)?;
                    }
                }
            }
        }
        for child in self.get_children(clone_id) {
            self.apply_enclosing_assignments(&child)?;
        }
        Ok(())
    }

    /// `propertyDrivenFields(graph, instChild, compChild)` (assignments.ts:131).
    fn property_driven_fields(
        &self,
        inst_child: &SceneNode,
        comp_child: &SceneNode,
    ) -> Vec<String> {
        let mut driven = Vec::new();
        for reference in comp_child
            .component_property_references
            .value()
            .into_iter()
            .flatten()
        {
            if let Some(field) = reference_field(reference.field.as_str())
                && self
                    .find_enclosing_assignment(inst_child, &reference.property_id)
                    .is_some()
                && !driven.iter().any(|d| d == field)
            {
                driven.push(field.to_owned());
            }
        }
        driven
    }

    /// `assignedFieldValues(graph, instChild, compChild)` (assignments.ts:147).
    fn assigned_field_values(&self, inst_child: &SceneNode, comp_child: &SceneNode) -> NodePatch {
        let mut values = NodePatch::default();
        for reference in comp_child
            .component_property_references
            .value()
            .into_iter()
            .flatten()
        {
            let Some(assignment) =
                self.find_enclosing_assignment(inst_child, &reference.property_id)
            else {
                continue;
            };
            let kind = reference.field.as_str();
            if kind == "TEXT" && kind_of(inst_child) == "TEXT" {
                if !self.text_edit_outranks(inst_child, &reference.property_id, &assignment) {
                    values.put(NodeField::Text(Slot::Value(assignment.value)));
                }
            } else if kind == "VISIBLE" {
                values.put(NodeField::Visible(Slot::Value(assignment.value == *"true")));
            }
        }
        values
    }

    // --- Main components (main-component.ts) ----------------------------------------------------

    /// `sourceWithEffectiveFill(graph, source, target)` (main-component.ts:44).
    fn source_with_effective_fill(&self, source: &SceneNode, target: &SceneNode) -> SceneNode {
        if kind_of(source) != "INSTANCE" || kind_of(target) != "INSTANCE" {
            return source.clone();
        }
        let original = self.main_component_of(source);
        let effective = self.main_component_of(target);
        let (Some(original), Some(effective)) = (original, effective) else {
            return source.clone();
        };
        if original == effective {
            return source.clone();
        }
        let Some(effective) = self.nodes.get(&effective) else {
            return source.clone();
        };
        fn fill_entries<T: Clone>(from: &Field<Record<T>>, to: &Field<Record<T>>) -> Record<T> {
            let from = from.value().map(|r| r.0.as_slice()).unwrap_or_default();
            let to = to.value().map(|r| r.0.as_slice()).unwrap_or_default();
            let mut record = Record::default();
            for (k, v) in from
                .iter()
                .filter(|(k, _)| !k.to_string().starts_with("fills/"))
            {
                record.insert(k.clone(), v.clone());
            }
            for (k, v) in to
                .iter()
                .filter(|(k, _)| k.to_string().starts_with("fills/"))
            {
                record.insert(k.clone(), v.clone());
            }
            record
        }
        let mut next = source.clone();
        next.fills = effective.fills.clone();
        next.fill_style_id = effective.fill_style_id.clone();
        next.bound_variables = Field::Value(fill_entries(
            &source.bound_variables,
            &effective.bound_variables,
        ));
        next.variable_binding_scales = Field::Value(fill_entries(
            &source.variable_binding_scales,
            &effective.variable_binding_scales,
        ));
        next
    }

    // --- Children (sync.ts) ---------------------------------------------------------------------

    /// `linkMatchedChild(graph, context, instParentId, instChild, compChildId)` (sync.ts:416).
    fn link_matched_child(
        &mut self,
        ctx: &mut SyncContext,
        inst_parent: &JsString,
        inst_child: &JsString,
        comp_child: &JsString,
    ) -> GraphResult<()> {
        let Some(child) = self.nodes.get(inst_child) else {
            return Ok(());
        };
        let is_instance = kind_of(child) == "INSTANCE";
        let recorded =
            has_instance_override(&ctx.overrides, inst_parent, inst_child, "sourceComponentId");
        if is_instance || recorded {
            let owner = ctx.instance_id.clone();
            self.will_change_node(&owner)?;
            let (parent, child_id, layer) =
                (inst_parent.clone(), inst_child.clone(), comp_child.clone());
            self.ctx_edit(ctx, |state| {
                set_instance_override(
                    state,
                    &parent,
                    &child_id,
                    &JsString("sourceComponentId".encode_utf16().collect()),
                    JsValue::String(layer.0.clone()),
                );
            });
            if self.nodes.contains_key(&owner) {
                self.rewrite_own_overrides(ctx, &owner)?;
            }
        }
        if !is_instance {
            self.update_node(
                inst_child,
                NodePatch(vec![NodeField::Componentid(Slot::Value(Some(
                    comp_child.clone(),
                )))]),
            )?;
        }
        Ok(())
    }

    /// `matchLinkedChildren(...)` (sync.ts:530): replaced layers, then copies by
    /// `sourceComponentId` or `componentId`.
    fn match_linked_children(
        &self,
        inst_parent: &JsString,
        ctx: &SyncContext,
        owner: Option<&JsString>,
        comp_children: &[JsString],
        matched: &mut indexmap::IndexMap<JsString, JsString>,
        used: &mut IndexSet<JsString>,
    ) {
        let children = self
            .nodes
            .get(inst_parent)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        let mut replacements: IndexSet<JsString> = IndexSet::new();
        for child in &children {
            let replaced = self
                .replaced_layer_in(owner, child)
                .filter(|r| !r.0.is_empty());
            let layer = replaced.and_then(|r| self.replaced_layer_match(&r, comp_children));
            let Some(layer) = layer else {
                continue;
            };
            if !self.nodes.contains_key(child) || matched.contains_key(&layer) {
                continue;
            }
            matched.insert(layer, child.clone());
            used.insert(child.clone());
            replacements.insert(child.clone());
        }
        for child in &children {
            let Some(node) = self.nodes.get(child) else {
                continue;
            };
            if replacements.contains(child) {
                continue;
            }
            let Some(layer) = copied_component_layer_id(&ctx.overrides, inst_parent, node) else {
                continue;
            };
            if comp_children.contains(&layer) {
                if matched.contains_key(&layer) {
                    continue;
                }
                matched.insert(layer, child.clone());
                used.insert(child.clone());
            }
        }
    }

    /// `matchFallbackChildren(...)` (sync.ts:438): by name and type, in sibling order.
    fn match_fallback_children(
        &mut self,
        comp_parent: &JsString,
        inst_parent: &JsString,
        ctx: &mut SyncContext,
        matched: &mut indexmap::IndexMap<JsString, JsString>,
        used: &mut IndexSet<JsString>,
    ) -> GraphResult<()> {
        use indexmap::IndexMap;
        use std::collections::VecDeque;
        let comp_children = self
            .nodes
            .get(comp_parent)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        let inst_children = self
            .nodes
            .get(inst_parent)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        let mut by_type: IndexMap<&'static str, IndexMap<JsString, VecDeque<JsString>>> =
            IndexMap::new();
        let mut remaining: IndexMap<&'static str, usize> = IndexMap::new();
        let mut unmatched: IndexMap<&'static str, usize> = IndexMap::new();
        for id in &comp_children {
            if matched.contains_key(id) {
                continue;
            }
            if let Some(child) = self.nodes.get(id) {
                *unmatched.entry(kind_of(child)).or_default() += 1;
            }
        }
        for id in &inst_children {
            let Some(child) = self.nodes.get(id) else {
                continue;
            };
            if used.contains(id) {
                continue;
            }
            let kind = kind_of(child);
            *remaining.entry(kind).or_default() += 1;
            let name = child.name.value().cloned().unwrap_or_default();
            by_type
                .entry(kind)
                .or_default()
                .entry(name)
                .or_default()
                .push_back(id.clone());
        }
        for id in &comp_children {
            if matched.contains_key(id) {
                continue;
            }
            let Some(comp) = self.nodes.get(id) else {
                continue;
            };
            let kind = kind_of(comp);
            let count = remaining.get(kind).copied().unwrap_or(0);
            if count > unmatched.get(kind).copied().unwrap_or(0) {
                continue;
            }
            let name = comp.name.value().cloned().unwrap_or_default();
            let Some(found) = by_type
                .get_mut(kind)
                .and_then(|names| names.get_mut(&name))
                .and_then(VecDeque::pop_front)
            else {
                continue;
            };
            remaining.insert(kind, count.saturating_sub(1));
            matched.insert(id.clone(), found.clone());
            used.insert(found.clone());
            self.link_matched_child(ctx, inst_parent, &found, id)?;
        }
        Ok(())
    }

    /// `sortInstanceChildren(...)` (sync.ts:492).
    fn sort_instance_children(
        &mut self,
        inst_parent: &JsString,
        comp_order: &[JsString],
        ctx: &SyncContext,
        matched: &indexmap::IndexMap<JsString, JsString>,
    ) -> GraphResult<()> {
        let matched_layer: std::collections::HashMap<&JsString, &JsString> = matched
            .iter()
            .map(|(layer, child)| (child, layer))
            .collect();
        let children = self
            .nodes
            .get(inst_parent)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        #[expect(clippy::cast_precision_loss, reason = "child counts")]
        let ranks: Vec<(JsString, f64)> = children
            .iter()
            .enumerate()
            .map(|(index, id)| {
                let mapped = matched_layer.get(id).map(|l| (*l).clone()).or_else(|| {
                    self.nodes
                        .get(id)
                        .and_then(|n| copied_component_layer_id(&ctx.overrides, inst_parent, n))
                        .filter(|l| !l.0.is_empty())
                });
                let rank = mapped
                    .and_then(|l| comp_order.iter().rposition(|c| *c == l))
                    .map_or((comp_order.len() + index) as f64, |i| i as f64);
                (id.clone(), rank)
            })
            .collect();
        let mut sorted = ranks.clone();
        sorted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for (index, (id, _)) in sorted.iter().enumerate() {
            let current = self
                .nodes
                .get(inst_parent)
                .and_then(|n| child_ids(n).get(index).cloned());
            if current.as_ref() != Some(id) {
                #[expect(clippy::cast_precision_loss, reason = "a child index")]
                self.insert_child_at(id, inst_parent, index as f64)?;
            }
        }
        Ok(())
    }

    /// `placeMissingChildren(...)` (sync.ts:574).
    fn place_missing_children(
        &mut self,
        comp_parent: &JsString,
        inst_parent: &JsString,
        matched: &mut indexmap::IndexMap<JsString, JsString>,
        used: &mut IndexSet<JsString>,
        ctx: &mut SyncContext,
    ) -> GraphResult<()> {
        for child in matched.values() {
            ctx.matched.insert(child.clone());
        }
        let comp_children = self
            .nodes
            .get(comp_parent)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        for layer in &comp_children {
            if matched.contains_key(layer) {
                continue;
            }
            let moved = match self.unplaced_copy(ctx, layer, inst_parent) {
                Some(copy) => Some(copy),
                None => self.restore_removed_copy(ctx, layer, inst_parent)?,
            };
            if let Some(moved) = moved {
                let end = self
                    .nodes
                    .get(inst_parent)
                    .map_or(0, |n| child_ids(n).len());
                #[expect(clippy::cast_precision_loss, reason = "a child index")]
                self.insert_child_at(&moved, inst_parent, end as f64)?;
                matched.insert(layer.clone(), moved.clone());
                used.insert(moved.clone());
                ctx.matched.insert(moved);
                continue;
            }
            if !self.nodes.contains_key(layer) {
                continue;
            }
            let Some(clone) = self.clone_child_in_coordinates(
                layer,
                comp_parent,
                inst_parent,
                super::CloneMode::Deep,
            )?
            else {
                continue;
            };
            let has_children = self
                .nodes
                .get(layer)
                .is_some_and(|n| !child_ids(n).is_empty());
            if has_children && !self.has_unplaced_copies_below(ctx, layer) {
                self.clone_children_with_mapping(layer, &clone, super::CloneMode::Deep)?;
            }
            self.apply_enclosing_assignments(&clone)?;
            self.apply_bound_paint_colors_in(&clone)?;
            matched.insert(layer.clone(), clone.clone());
            used.insert(clone.clone());
            ctx.matched.insert(clone);
        }
        let children = self
            .nodes
            .get(inst_parent)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        for child in children {
            if !used.contains(&child) {
                ctx.leftovers.insert(child);
            }
        }
        Ok(())
    }

    /// `syncChildren(graph, compParentId, instParentId, overrides, context)` (sync.ts:617).
    pub(super) fn sync_children(
        &mut self,
        comp_parent_id: &JsString,
        inst_parent_id: &JsString,
        ctx: &mut SyncContext,
    ) -> GraphResult<()> {
        if comp_parent_id == inst_parent_id || self.is_descendant(inst_parent_id, comp_parent_id) {
            return Ok(());
        }
        let (Some(_), Some(inst_parent)) = (
            self.nodes.get(comp_parent_id),
            self.nodes.get(inst_parent_id),
        ) else {
            return Ok(());
        };
        let owner = if kind_of(inst_parent) == "INSTANCE" {
            Some(inst_parent_id.clone())
        } else {
            self.closest_node(inst_parent_id, |n| kind_of(n) == "INSTANCE")
                .map(id_of)
        };
        let mut matched: indexmap::IndexMap<JsString, JsString> = indexmap::IndexMap::new();
        let mut used: IndexSet<JsString> = IndexSet::new();
        let comp_children = self
            .nodes
            .get(comp_parent_id)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();

        // Pass 1: replacements, then `sourceComponentId` or `componentId`.
        self.match_linked_children(
            inst_parent_id,
            ctx,
            owner.as_ref(),
            &comp_children,
            &mut matched,
            &mut used,
        );
        // Pass 2: by name and type.
        self.match_fallback_children(comp_parent_id, inst_parent_id, ctx, &mut matched, &mut used)?;
        // Pass 3: move, restore or clone what is missing.
        self.place_missing_children(comp_parent_id, inst_parent_id, &mut matched, &mut used, ctx)?;

        // Pass 4: synchronize properties and recurse.
        let comp_children = self
            .nodes
            .get(comp_parent_id)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        for comp_child_id in &comp_children {
            let Some(inst_child_id) = matched.get(comp_child_id).cloned() else {
                continue;
            };
            let (Some(comp_child), Some(inst_child)) = (
                self.nodes.get(comp_child_id),
                self.nodes.get(&inst_child_id),
            ) else {
                continue;
            };
            if self
                .replaced_layer_in(owner.as_ref(), &inst_child_id)
                .is_some()
            {
                continue;
            }
            let (Some(comp_parent), Some(inst_parent)) = (
                self.nodes.get(comp_parent_id),
                self.nodes.get(inst_parent_id),
            ) else {
                continue;
            };
            let comp_child = comp_child.clone();
            let inst_child = inst_child.clone();
            let comp_parent = comp_parent.clone();
            let inst_parent = inst_parent.clone();

            let mut scopes = self.enclosing_instance_override_fields(&inst_child);
            scopes.push(
                descendant_fields(&ctx.overrides, &inst_child_id)
                    .map(|f| f.iter().map(|(k, _)| k.to_string()).collect())
                    .unwrap_or_default(),
            );
            let fields = binding_protection(&scopes);
            let own_self = self_keys(&inst_child);
            let protected =
                |field: &str| protects(&fields, field) || owns_self_fill_field(&own_self, field);
            let driven = self.property_driven_fields(&inst_child, &comp_child);
            let (bound, _, _) = records(&inst_child);
            let bound = keys(&bound);
            let kept = |key: &str| {
                driven.iter().any(|d| d == key) || is_protected_sync_field(&bound, key, &protected)
            };
            let component_scale = (num(&comp_child.component_scale)
                * num(&inst_parent.component_scale))
                / num(&comp_parent.component_scale);
            let effective = self.source_with_effective_fill(&comp_child, &inst_child);
            let source = self.source_in_target_coordinates(&effective, component_scale)?;
            let mut updates = NodePatch(vec![
                NodeField::Componentscale(Slot::Value(component_scale)),
                NodeField::Componentpropertyreferences(Slot::Value(
                    comp_child
                        .component_property_references
                        .value()
                        .cloned()
                        .unwrap_or_default(),
                )),
            ]);
            sync_binding_fields(&inst_child, &source, &mut updates, &protected);
            let modes_protected =
                |field: &str| driven.iter().any(|d| d == field) || protected(field);
            sync_variable_mode_fields(&inst_child, &source, &mut updates, &modes_protected);
            let placement = self.copy_synced_fields(
                &mut updates,
                &inst_child,
                &source,
                (&comp_parent, &inst_parent),
                component_scale / num(&comp_child.component_scale),
                &kept,
            )?;
            let assigned = self.assigned_field_values(&inst_child, &comp_child);
            for field in assigned.0 {
                updates.put(field);
            }
            self.keep_own_content_size(&mut updates, &inst_child, &source, Some(&placement));
            self.update_synced_props(&inst_child_id, updates, &kept)?;

            let Some(inst_child) = self.nodes.get(&inst_child_id) else {
                continue;
            };
            if !child_ids(&comp_child).is_empty()
                && !has_instance_override(
                    &ctx.overrides,
                    inst_parent_id,
                    &inst_child_id,
                    "componentId",
                )
                && !self.owns_slot_content(inst_child, slot_property_id(&comp_child).as_ref())
            {
                self.sync_children(comp_child_id, &inst_child_id, ctx)?;
            }
        }

        // Pass 5: sort the instance's children in component order.
        let comp_order = self
            .nodes
            .get(comp_parent_id)
            .map(|n| child_ids(n).to_vec())
            .unwrap_or_default();
        self.sort_instance_children(inst_parent_id, &comp_order, ctx, &matched)
    }

    // --- Instances (index.ts) -------------------------------------------------------------------

    /// `syncInstances(graph, componentId)` (instances/index.ts:234).
    pub fn sync_instances(&mut self, component_id: &JsString) -> GraphResult<()> {
        let instances = self.get_instances(component_id);
        self.sync_instances_of(component_id, &instances)
    }

    /// `syncInstancesTogether(graph, componentIds)` (instances/index.ts:242).
    pub fn sync_instances_together(&mut self, component_ids: &[JsString]) -> GraphResult<()> {
        self.group_copy_removals(|g| {
            for id in component_ids {
                g.sync_instances(id)?;
            }
            Ok(())
        })
    }

    /// `syncInstance(graph, instanceId)` (instances/index.ts:249).
    pub fn sync_instance(&mut self, instance_id: &JsString) -> GraphResult<()> {
        let Some(instance) = self.nodes.get(instance_id) else {
            return Ok(());
        };
        if kind_of(instance) != "INSTANCE" {
            return Ok(());
        }
        let Some(component) = truthy_id(&instance.component_id).cloned() else {
            return Ok(());
        };
        self.sync_instances_of(&component, std::slice::from_ref(instance_id))
    }

    /// `syncInstancesOf(graph, componentId, instances)` (instances/index.ts:255).
    fn sync_instances_of(
        &mut self,
        component_id: &JsString,
        instances: &[JsString],
    ) -> GraphResult<()> {
        if self
            .nodes
            .get(component_id)
            .is_none_or(|c| kind_of(c) != "COMPONENT")
        {
            return Ok(());
        }
        if self.sync.syncing.contains(component_id) {
            return Ok(());
        }
        self.sync.syncing.insert(component_id.clone());
        let result = self.group_copy_removals(|g| {
            for instance_id in instances {
                g.sync_one_instance(component_id, instance_id)?;
            }
            Ok(())
        });
        self.sync.syncing.shift_remove(component_id);
        result
    }

    /// One instance of `syncInstancesOf`'s loop.
    fn sync_one_instance(
        &mut self,
        component_id: &JsString,
        instance_id: &JsString,
    ) -> GraphResult<()> {
        let (Some(component), Some(instance)) =
            (self.nodes.get(component_id), self.nodes.get(instance_id))
        else {
            // The TS loop holds the instance objects it was given; a removed one still syncs
            // against nothing the graph has.
            return Ok(());
        };
        let component = component.clone();
        let instance = instance.clone();
        let mut scopes = self.enclosing_instance_override_fields(&instance);
        scopes.push(self_keys(&instance));
        let fields = binding_protection(&scopes);
        let protected = |field: &str| protects(&fields, field);
        let source =
            self.source_in_target_coordinates(&component, num(&instance.component_scale))?;
        let mut updates = NodePatch::default();
        sync_binding_fields(&instance, &source, &mut updates, &protected);
        sync_variable_mode_fields(&instance, &source, &mut updates, &protected);
        let (bound, _, _) = records(&instance);
        let bound = keys(&bound);
        let kept = |key: &str| is_protected_sync_field(&bound, key, &protected);
        for key in INSTANCE_SYNC_PROPS {
            if *key == "boundVariables" || *key == "variableModes" || kept(key) {
                continue;
            }
            copy_prop(&mut updates, &source, key)?;
        }
        for key in INSTANCE_FRAME_FOLLOWED_FIELDS {
            if !kept(key) {
                copy_prop(&mut updates, &source, key)?;
            }
        }
        self.keep_own_content_size(&mut updates, &instance, &source, None);
        if updates.has("width") || updates.has("height") {
            let width = number(updates.field("width")).unwrap_or_else(|| num(&instance.width));
            let height = number(updates.field("height")).unwrap_or_else(|| num(&instance.height));
            let shaped = shape_geometry_changes(&instance, width, height)?;
            for field in shaped.0 {
                updates.put(field);
            }
        }
        self.update_synced_props(instance_id, updates, &kept)?;
        let mut ctx = self.sync_context(instance_id);
        self.sync_children(component_id, instance_id, &mut ctx)?;
        self.remove_leftover_copies(&mut ctx)
    }

    /// `restoreReplacedLayer(graph, nodeId)` (instances/index.ts:689).
    pub fn restore_replaced_layer(&mut self, node_id: &JsString) -> GraphResult<bool> {
        let Some(owner) = self.owning_instance(node_id) else {
            return Ok(false);
        };
        if self.replaced_layer_in(Some(&owner), node_id).is_none() {
            return Ok(false);
        }
        let mut outermost = owner.clone();
        let mut above = self.owning_instance(&owner);
        while let Some(next) = above {
            above = self.owning_instance(&next);
            outermost = next;
        }
        self.forget_overrides_of(node_id)?;
        self.delete_node(node_id)?;
        self.sync_instance(&outermost)?;
        if let Some(above) = self.owning_instance(&owner)
            && let Some(state) = self
                .nodes
                .get(&above)
                .and_then(|n| n.instance_overrides.value())
            && super::overrides::get_instance_override(state, &above, &owner, "componentId")
                .is_some_and(js_truthy)
        {
            self.sync_instance(&owner)?;
        }
        Ok(true)
    }

    /// `recordNestedSwap(graph, instance, componentId)` (instances/index.ts:132).
    fn record_nested_swap(
        &mut self,
        instance_id: &JsString,
        component_id: &JsString,
    ) -> GraphResult<()> {
        let Some(instance) = self.nodes.get(instance_id) else {
            return Ok(());
        };
        let Some(owner) =
            truthy_id(&instance.parent_id).and_then(|p| self.find_instance_ancestor(p))
        else {
            return Ok(());
        };
        let own_component = truthy_id(&instance.component_id).cloned();
        let Some(owner_node) = self.nodes.get(&owner) else {
            return Ok(());
        };
        let mut owned = owner_node
            .instance_overrides
            .value()
            .cloned()
            .unwrap_or_else(empty_state);
        let existing = super::overrides::get_instance_override(
            &owned,
            &owner,
            instance_id,
            "sourceComponentId",
        );
        if !matches!(existing, Some(JsValue::String(_)))
            && let Some(component) = own_component
        {
            set_instance_override(
                &mut owned,
                &owner,
                instance_id,
                &JsString("sourceComponentId".encode_utf16().collect()),
                JsValue::String(component.0),
            );
        }
        set_instance_override(
            &mut owned,
            &owner,
            instance_id,
            &JsString("componentId".encode_utf16().collect()),
            JsValue::String(component_id.0.clone()),
        );
        self.update_node(&owner, overrides_patch(owned))
    }

    /// `swapInstanceComponent(graph, instanceId, componentId, options)` (instances/index.ts:164).
    pub fn swap_instance_component(
        &mut self,
        instance_id: &JsString,
        component_id: &JsString,
        keep_name: bool,
        restore_overrides: bool,
    ) -> GraphResult<()> {
        let (Some(instance), Some(component)) =
            (self.nodes.get(instance_id), self.nodes.get(component_id))
        else {
            return Ok(());
        };
        if kind_of(component) != "COMPONENT" || kind_of(instance) != "INSTANCE" {
            return Ok(());
        }
        if let Some(parent) = truthy_id(&instance.parent_id)
            && !self.can_create_instance(component_id, parent)
        {
            return Ok(());
        }
        let previous = truthy_id(&instance.component_id)
            .and_then(|c| self.nodes.get(c))
            .cloned();
        self.record_nested_swap(instance_id, component_id)?;
        let (Some(instance), Some(component)) = (
            self.nodes.get(instance_id).cloned(),
            self.nodes.get(component_id).cloned(),
        ) else {
            return Ok(());
        };
        let mut updates = NodePatch(vec![NodeField::Componentid(Slot::Value(Some(
            component_id.clone(),
        )))]);
        let source =
            self.source_in_target_coordinates(&component, num(&instance.component_scale))?;
        let own = self_keys(&instance);
        let overridden = |field: &str| own.iter().any(|k| k == field);
        for key in INSTANCE_SYNC_PROPS {
            if *key == "variableModes" || overridden(key) {
                continue;
            }
            copy_prop(&mut updates, &source, key)?;
        }
        sync_variable_mode_fields(&instance, &source, &mut updates, &overridden);
        self.apply_synced_stroke_lines(instance_id, &mut updates, &overridden);
        let renames = !keep_name
            && previous.as_ref().is_none_or(|prev| {
                let name = self.instance_component_name(prev);
                deep_eq(get(&instance, "name").as_ref(), name.as_ref())
            });
        if renames && let Some(name) = self.instance_component_name(&component) {
            updates.put(name);
        }
        self.keep_copy_bound_paints(instance_id, &mut updates);
        let children = child_ids(&instance).to_vec();
        let parked = self.detach_owned_slot_content(instance_id)?;
        self.swap_instance_layers(
            instance_id,
            component_id,
            updates,
            &children,
            restore_overrides,
        )?;
        self.restore_owned_slot_content(instance_id, parked)
    }

    /// `swapInstanceLayers(...)` (instances/index.ts:205).
    fn swap_instance_layers(
        &mut self,
        instance_id: &JsString,
        component_id: &JsString,
        updates: NodePatch,
        children: &[JsString],
        restore_overrides: bool,
    ) -> GraphResult<()> {
        let captured = if restore_overrides {
            Some(self.capture_instance_overrides(instance_id))
        } else {
            None
        };
        for child in children {
            self.forget_overrides_of(child)?;
            self.delete_node(child)?;
        }
        self.update_node(instance_id, updates)?;
        self.clone_children_with_mapping(component_id, instance_id, super::CloneMode::Deep)?;
        self.apply_bound_paint_colors_in(instance_id)?;
        let Some(captured) = captured else {
            return Ok(());
        };
        if !self.nodes.contains_key(instance_id) {
            return Ok(());
        }
        self.restore_instance_overrides(instance_id, captured)?;
        self.refresh_bound_paints_in(instance_id)
    }

    // --- Swap overrides (swap-overrides.ts) -----------------------------------------------------

    /// `forEachChildPath(graph, parentId, parentPath, visit)` (swap-overrides.ts:30): every
    /// layer below `parent` with its name path, depth first.
    fn child_paths(&self, parent: &JsString, path: &str, out: &mut Vec<(JsString, String)>) {
        let mut seen: std::collections::HashMap<JsString, usize> = std::collections::HashMap::new();
        for child in self.get_children(parent) {
            let Some(node) = self.nodes.get(&child) else {
                continue;
            };
            let name = node.name.value().cloned().unwrap_or_default();
            let index = seen.get(&name).copied().unwrap_or(0);
            seen.insert(name.clone(), index + 1);
            let child_path = format!("{path}/{name}#{index}");
            out.push((child.clone(), child_path.clone()));
            self.child_paths(&child, &child_path, out);
        }
    }

    /// `captureInstanceOverrides(graph, instance)` (swap-overrides.ts:48).
    fn capture_instance_overrides(&self, instance_id: &JsString) -> Vec<Captured> {
        let Some(instance) = self.nodes.get(instance_id) else {
            return Vec::new();
        };
        let state = instance
            .instance_overrides
            .value()
            .cloned()
            .unwrap_or_else(empty_state);
        let mut paths = Vec::new();
        self.child_paths(instance_id, "", &mut paths);
        let mut captured: Vec<Captured> = Vec::new();
        for (child, path) in paths {
            let fields = override_keys(&state, instance_id, &child);
            if fields.is_empty() || child == *instance_id {
                continue;
            }
            let kept: Vec<JsString> = fields
                .into_iter()
                .filter(|f| {
                    let text = f.to_string();
                    crate::instance_fields::INSTANCE_OVERRIDE_FIELDS.contains(&text.as_str())
                        || !super::overrides::is_layer_reference_override(&text)
                })
                .collect();
            if kept.is_empty() {
                continue;
            }
            let Some(snapshot) = self.nodes.get(&child).cloned() else {
                continue;
            };
            match captured.iter_mut().find(|(p, _, _)| *p == path) {
                Some(slot) => *slot = (path, snapshot, kept),
                None => captured.push((path, snapshot, kept)),
            }
        }
        captured
    }

    /// `restoreInstanceOverrides(graph, instance, captured)` (swap-overrides.ts:103).
    fn restore_instance_overrides(
        &mut self,
        instance_id: &JsString,
        captured: Vec<Captured>,
    ) -> GraphResult<()> {
        if captured.is_empty() {
            return Ok(());
        }
        let mut paths = Vec::new();
        self.child_paths(instance_id, "", &mut paths);
        let found: Vec<(JsString, &Captured)> = paths
            .into_iter()
            .filter_map(|(child, path)| {
                captured
                    .iter()
                    .find(|(p, _, _)| *p == path)
                    .map(|layer| (child, layer))
            })
            .collect();
        if found.is_empty() {
            return Ok(());
        }
        let mut owned = self
            .nodes
            .get(instance_id)
            .and_then(|n| n.instance_overrides.value().cloned())
            .unwrap_or_else(empty_state);
        for (child, (_, snapshot, fields)) in found {
            let Some(node) = self.nodes.get(&child) else {
                continue;
            };
            let changes = changes_for(node, snapshot, fields)?;
            if !changes.0.is_empty() {
                self.update_node(&child, changes)?;
            }
            for field in fields {
                set_instance_override(&mut owned, instance_id, &child, field, JsValue::Bool(true));
            }
        }
        self.update_node(instance_id, overrides_patch(owned))
    }

    // --- Owned slot content (slots/frames.ts) ---------------------------------------------------

    /// `nestedInstances(graph, owner)` (frames.ts:68).
    fn nested_instances(&self, owner: &JsString) -> Vec<JsString> {
        let mut found = Vec::new();
        let mut stack: Vec<JsString> = self
            .nodes
            .get(owner)
            .map(|n| child_ids(n).iter().rev().cloned().collect())
            .unwrap_or_default();
        while let Some(id) = stack.pop() {
            let Some(child) = self.nodes.get(&id) else {
                continue;
            };
            if slot_property_id(child).is_some() {
                continue;
            }
            if kind_of(child) == "INSTANCE" {
                found.push(id);
            } else {
                stack.extend(child_ids(child).iter().rev().cloned());
            }
        }
        found
    }

    /// `slotName(graph, instance, propertyId)` (frames.ts:28).
    fn slot_name(&self, instance: &SceneNode, property: &JsString) -> Option<JsString> {
        let component = self
            .main_component_of(instance)
            .and_then(|c| self.nodes.get(&c));
        let set = component.and_then(|c| self.parent_node(c));
        [component, set].into_iter().flatten().find_map(|node| {
            node.component_property_definitions
                .value()?
                .iter()
                .find_map(|d| {
                    (d.id == *property && d.type_.as_str() == "SLOT").then(|| d.name.clone())
                })
        })
    }

    fn assigns(node: &SceneNode, property: &JsString) -> bool {
        node.component_property_assignments
            .value()
            .is_some_and(|a| a.0.iter().any(|(k, _)| k == property))
    }

    /// `detachOwnedSlotContent(graph, instance)` (frames.ts:101).
    fn detach_owned_slot_content(&mut self, instance_id: &JsString) -> GraphResult<Parked> {
        let mut parked = Parked::default();
        self.park_slots(instance_id, instance_id, &[], &mut parked)?;
        Ok(parked)
    }

    fn park_slots(
        &mut self,
        instance_id: &JsString,
        owner_id: &JsString,
        path: &[JsString],
        parked: &mut Parked,
    ) -> GraphResult<()> {
        for nested in self.nested_instances(owner_id) {
            let name = self
                .nodes
                .get(&nested)
                .and_then(|n| n.name.value().cloned())
                .unwrap_or_default();
            let mut next = path.to_vec();
            next.push(name);
            self.park_slots(instance_id, &nested, &next, parked)?;
        }
        let Some(owner) = self.nodes.get(owner_id) else {
            return Ok(());
        };
        let frames = self.instance_slot_frames(owner);
        for frame_id in frames {
            let (Some(owner), Some(frame)) = (self.nodes.get(owner_id), self.nodes.get(&frame_id))
            else {
                continue;
            };
            let Some(property) = slot_property_id(frame) else {
                continue;
            };
            if property.0.is_empty() || !Self::assigns(owner, &property) {
                continue;
            }
            if owner_id == instance_id {
                parked.property_ids.push(property.clone());
            }
            let name = self.slot_name(owner, &property);
            let Some(name) = name.filter(|n| !n.0.is_empty()) else {
                continue;
            };
            if parked
                .slots
                .iter()
                .any(|s| s.path == path && s.name == name)
            {
                continue;
            }
            let content = child_ids(frame).to_vec();
            for id in &content {
                let end = self
                    .nodes
                    .get(instance_id)
                    .map_or(0, |n| child_ids(n).len());
                #[expect(clippy::cast_precision_loss, reason = "a child index")]
                self.insert_child_at(id, instance_id, end as f64)?;
            }
            parked.slots.push(ParkedSlot {
                path: path.to_vec(),
                name,
                content,
            });
        }
        Ok(())
    }

    /// `instanceAtPath(graph, root, path)` (frames.ts:83).
    fn instance_at_path(&self, root: &JsString, path: &[JsString]) -> Option<JsString> {
        let mut current = Some(root.clone());
        for name in path {
            current = current.and_then(|c| {
                self.nested_instances(&c)
                    .into_iter()
                    .find(|id| self.nodes.get(id).and_then(|n| n.name.value()) == Some(name))
            });
        }
        current
    }

    /// `restoreOwnedSlotContent(graph, instance, parked)` (frames.ts:123).
    fn restore_owned_slot_content(
        &mut self,
        instance_id: &JsString,
        parked: Parked,
    ) -> GraphResult<()> {
        if parked.slots.is_empty() && parked.property_ids.is_empty() {
            return Ok(());
        }
        let Some(instance) = self.nodes.get(instance_id) else {
            return Ok(());
        };
        let mut assignments = instance
            .component_property_assignments
            .value()
            .cloned()
            .unwrap_or_default();
        assignments
            .0
            .retain(|(k, _)| !parked.property_ids.contains(k));
        self.update_node(
            instance_id,
            NodePatch(vec![NodeField::Componentpropertyassignments(Slot::Value(
                assignments,
            ))]),
        )?;
        for slot in parked.slots {
            let owner = self.instance_at_path(instance_id, &slot.path);
            let frame = owner.as_ref().and_then(|owner_id| {
                let owner = self.nodes.get(owner_id)?;
                self.instance_slot_frames(owner).into_iter().find(|f| {
                    self.nodes
                        .get(f)
                        .and_then(slot_property_id)
                        .filter(|p| !p.0.is_empty())
                        .is_some_and(|p| self.slot_name(owner, &p).as_ref() == Some(&slot.name))
                })
            });
            let property = frame
                .as_ref()
                .and_then(|f| self.nodes.get(f))
                .and_then(slot_property_id)
                .filter(|p| !p.0.is_empty());
            let target = match (&owner, &frame, &property) {
                (Some(owner), Some(frame), Some(property))
                    if self
                        .nodes
                        .get(owner)
                        .is_some_and(|o| !Self::assigns(o, property)) =>
                {
                    Some((owner.clone(), frame.clone(), property.clone()))
                }
                _ => None,
            };
            let Some((owner, frame, property)) = target else {
                for id in &slot.content {
                    self.delete_node(id)?;
                }
                continue;
            };
            let existing = self
                .nodes
                .get(&frame)
                .map(|n| child_ids(n).to_vec())
                .unwrap_or_default();
            for id in existing {
                self.delete_node(&id)?;
            }
            for (index, id) in slot.content.iter().enumerate() {
                #[expect(clippy::cast_precision_loss, reason = "a child index")]
                self.insert_child_at(id, &frame, index as f64)?;
            }
            let mut assignments = self
                .nodes
                .get(&owner)
                .and_then(|n| n.component_property_assignments.value().cloned())
                .unwrap_or_default();
            assignments.insert(property, JsString::default());
            self.update_node(
                &owner,
                NodePatch(vec![NodeField::Componentpropertyassignments(Slot::Value(
                    assignments,
                ))]),
            )?;
        }
        Ok(())
    }
}

/// Owned slot content parked while an instance's component changes (`ParkedSlotContent`).
#[derive(Default)]
struct Parked {
    slots: Vec<ParkedSlot>,
    property_ids: Vec<JsString>,
}

struct ParkedSlot {
    path: Vec<JsString>,
    name: JsString,
    content: Vec<JsString>,
}

/// A JavaScript truthy override value.
fn js_truthy(value: &JsValue) -> bool {
    match value {
        JsValue::Undefined | JsValue::Null => false,
        JsValue::Bool(b) => *b,
        JsValue::Number(n) => *n != 0.0 && !n.is_nan(),
        JsValue::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `changesFor(child, layer)` (swap-overrides.ts:66).
fn changes_for(
    child: &SceneNode,
    snapshot: &SceneNode,
    fields: &[JsString],
) -> GraphResult<NodePatch> {
    let mut changes = NodePatch::default();
    let (child_bound, _, child_modes) = records(child);
    let (snap_bound, _, snap_modes) = records(snapshot);
    let mut bindings = child_bound;
    let mut modes = child_modes;
    let (mut bindings_touched, mut modes_touched) = (false, false);
    for field in fields {
        let text = field.to_string();
        if let Some(binding) = overridden_binding_field(&text).filter(|b| !b.is_empty()) {
            bindings_touched = true;
            match snap_bound.get(binding) {
                Some(value) => {
                    bindings.insert(JsString(binding.encode_utf16().collect()), value.clone())
                }
                None => remove(&mut bindings, binding),
            }
            continue;
        }
        if let Some(collection) =
            super::overrides::overridden_variable_mode_collection(&text).filter(|c| !c.is_empty())
        {
            modes_touched = true;
            match snap_modes.get(collection) {
                Some(mode) => {
                    modes.insert(JsString(collection.encode_utf16().collect()), mode.clone())
                }
                None => remove(&mut modes, collection),
            }
            continue;
        }
        if crate::instance_fields::INSTANCE_OVERRIDE_FIELDS.contains(&text.as_str()) {
            copy_prop(&mut changes, snapshot, &text)?;
        }
    }
    if bindings_touched {
        changes.put(NodeField::Boundvariables(Slot::Value(bindings)));
    }
    if modes_touched {
        changes.put(NodeField::Variablemodes(Slot::Value(modes)));
    }
    Ok(changes)
}
