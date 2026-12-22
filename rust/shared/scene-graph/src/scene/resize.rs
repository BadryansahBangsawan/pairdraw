//! Resizing: the graph- and node-taking exports of `resize.ts` (slice S5) — where constraints
//! place a container's children when it resizes, and the geometry a size change scales.

use std::collections::HashMap;

use super::layout::enforced_aspect_ratio;
use super::polygon::js_round;
use super::{Graph, GraphResult, fields, kind_of};
use crate::types::{
    ConstraintType, DerivedTextGlyph, Field, GeometryPath, JsString, NodeField, NodePatch, Rect,
    SceneNode, Slot, Stroke, Vector, VectorNetwork,
};

/// `CONSTRAINT_CONTAINER_TYPES` (resize.ts:42).
const CONTAINERS: [&str; 6] = [
    "FRAME",
    "COMPONENT",
    "COMPONENT_SET",
    "INSTANCE",
    "GROUP",
    "BOOLEAN_OPERATION",
];

/// The fields a `ResizeSnapshot` keeps (resize.ts:20), in `createResizeSnapshot` order.
const SNAPSHOT_FIELDS: [&str; 14] = [
    "type",
    "x",
    "y",
    "width",
    "height",
    "flipX",
    "flipY",
    "vectorNetwork",
    "fillGeometry",
    "strokeGeometry",
    "derivedTextGlyphs",
    "strokes",
    "textPathData",
    "textPathBox",
];

fn n(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn type_error(method: &str) -> String {
    format!("TypeError: Cannot read properties of undefined (reading '{method}')")
}

fn list<T>(field: &Field<Vec<T>>) -> GraphResult<&[T]> {
    field
        .value()
        .map(Vec::as_slice)
        .ok_or_else(|| type_error("map"))
}

/// `copyGeometryPaths` / `scaleGeometryPaths` (copy.ts:157, :213): each path keeps its winding,
/// blob and fills only.
pub(crate) fn paths(paths: &[GeometryPath], sx: f64, sy: f64) -> Vec<GeometryPath> {
    paths
        .iter()
        .map(|path| GeometryPath {
            winding_rule: path.winding_rule,
            commands_blob: if sx == 1.0 && sy == 1.0 {
                path.commands_blob.clone()
            } else {
                scaled_blob(&path.commands_blob, sx, sy)
            },
            fills: match &path.fills {
                Field::Value(fills) => Field::Value(fills.clone()),
                _ => Field::Absent,
            },
            fill_style_id: Field::Absent,
        })
        .collect()
}

/// `transformGeometryBlob(blob, sx, 0, 0, sy)` (copy.ts:167).
fn scaled_blob(blob: &[u8], sx: f64, sy: f64) -> Vec<u8> {
    let mut out = blob.to_vec();
    let mut offset = 0;
    while offset < out.len() {
        let command = out[offset];
        offset += 1;
        let coords = match command {
            0 => 0,
            1 | 2 => 1,
            3 => 2,
            4 => 3,
            _ => break,
        };
        for _ in 0..coords {
            if offset + 8 > out.len() {
                break;
            }
            let read = |at: usize| {
                let mut bytes = [0; 4];
                bytes.copy_from_slice(&out[at..at + 4]);
                f64::from(f32::from_le_bytes(bytes))
            };
            let (x, y) = (read(offset), read(offset + 4));
            #[expect(clippy::cast_possible_truncation, reason = "setFloat32 rounds to f32")]
            let (nx, ny) = (
                (sx * x + 0.0 * y + 0.0) as f32,
                (0.0 * x + sy * y + 0.0) as f32,
            );
            out[offset..offset + 4].copy_from_slice(&nx.to_le_bytes());
            out[offset + 4..offset + 8].copy_from_slice(&ny.to_le_bytes());
            offset += 8;
        }
    }
    out
}

/// `createResizeSnapshot(node)` (resize.ts:276), as a node holding only the snapshot's fields.
pub fn create_resize_snapshot(node: &SceneNode) -> GraphResult<SceneNode> {
    let fill_geometry = paths(list(&node.fill_geometry)?, 1.0, 1.0);
    let stroke_geometry = paths(list(&node.stroke_geometry)?, 1.0, 1.0);
    let strokes = list(&node.strokes)?.to_vec();
    let undefined_or = |field: &Field<f64>| match field {
        Field::Value(v) => Field::Value(*v),
        _ => Field::Undefined,
    };
    let bool_or = |field: &Field<bool>| match field {
        Field::Value(v) => Field::Value(*v),
        _ => Field::Undefined,
    };
    Ok(SceneNode {
        type_: match node.type_ {
            Field::Value(t) => Field::Value(t),
            _ => Field::Undefined,
        },
        x: undefined_or(&node.x),
        y: undefined_or(&node.y),
        width: undefined_or(&node.width),
        height: undefined_or(&node.height),
        flip_x: bool_or(&node.flip_x),
        flip_y: bool_or(&node.flip_y),
        vector_network: Field::Value(match &node.vector_network {
            Field::Value(Some(network)) => {
                let mut copy = network.clone();
                copy.rebuild_regions();
                Some(copy)
            }
            _ => None,
        }),
        fill_geometry: Field::Value(fill_geometry),
        stroke_geometry: Field::Value(stroke_geometry),
        derived_text_glyphs: Field::Value(match &node.derived_text_glyphs {
            Field::Value(Some(glyphs)) => Some(glyphs.clone()),
            _ => None,
        }),
        strokes: Field::Value(strokes),
        text_path_data: Field::Value(match &node.text_path_data {
            Field::Value(Some(data)) => Some(data.clone()),
            _ => None,
        }),
        text_path_box: Field::Value(match &node.text_path_box {
            Field::Value(Some(b)) => Some(b.clone()),
            _ => None,
        }),
        ..SceneNode::default()
    })
}

/// A snapshot's fields as a patch, in `ResizeSnapshot` order.
pub fn snapshot_fields(snapshot: &SceneNode) -> NodePatch {
    NodePatch(
        SNAPSHOT_FIELDS
            .iter()
            .filter_map(|name| {
                fields::get(snapshot, name).or_else(|| fields::undefined_field(name))
            })
            .collect(),
    )
}

/// `followsPath(node)` (text/path.ts:4).
fn follows_path(node: &SceneNode) -> bool {
    let glyphs: &[DerivedTextGlyph] = match &node.derived_text_glyphs {
        Field::Value(Some(glyphs)) => glyphs,
        _ => &[],
    };
    !glyphs.is_empty()
        && (matches!(node.text_path_data, Field::Value(Some(_)))
            || matches!(node.text_path_box, Field::Value(Some(_)))
            || glyphs
                .iter()
                .any(|g| g.rotation.value().copied().unwrap_or(0.0) != 0.0))
}

/// `scaleVectorNetworkForResize(network, ow, oh, w, h)` (resize.ts:240).
pub fn scale_vector_network(
    network: Option<&VectorNetwork>,
    original_width: f64,
    original_height: f64,
    width: f64,
    height: f64,
) -> Option<VectorNetwork> {
    let network = network?;
    if original_width <= 0.0 && original_height <= 0.0 {
        return None;
    }
    let sx = if original_width > 0.0 {
        width / original_width
    } else {
        1.0
    };
    let sy = if original_height > 0.0 {
        height / original_height
    } else {
        1.0
    };
    if sx == 1.0 && sy == 1.0 {
        return None;
    }
    let mut copy = network.clone();
    for vertex in &mut copy.vertices {
        vertex.x *= sx;
        vertex.y *= sy;
    }
    for segment in &mut copy.segments {
        segment.tangent_start = Vector {
            x: segment.tangent_start.x * sx,
            y: segment.tangent_start.y * sy,
        };
        segment.tangent_end = Vector {
            x: segment.tangent_end.x * sx,
            y: segment.tangent_end.y * sy,
        };
    }
    Some(copy)
}

/// `scaledPathTextChanges(orig, sx, sy)` (resize.ts:411).
fn scaled_path_text_changes(orig: &SceneNode, sx: f64, sy: f64, out: &mut Vec<NodeField>) {
    if !follows_path(orig) {
        return;
    }
    let glyphs = match &orig.derived_text_glyphs {
        Field::Value(Some(glyphs)) if !glyphs.is_empty() => Slot::Value(Some(
            glyphs
                .iter()
                .map(|g| DerivedTextGlyph {
                    x: g.x * sx,
                    y: g.y * sy,
                    scale_x: Field::Value(g.scale_x.value().copied().unwrap_or(1.0) * sx),
                    scale_y: Field::Value(g.scale_y.value().copied().unwrap_or(1.0) * sy),
                    ..g.clone()
                })
                .collect(),
        )),
        Field::Value(other) => Slot::Value(other.clone()),
        _ => Slot::Undefined,
    };
    push(out, NodeField::Derivedtextglyphs(glyphs));
    if let Field::Value(Some(b)) = &orig.text_path_box {
        push(
            out,
            NodeField::Textpathbox(Slot::Value(Some(Rect {
                x: b.x * sx,
                y: b.y * sy,
                width: b.width * sx,
                height: b.height * sy,
            }))),
        );
    }
}

/// `changes[field.name] = value`: in place when already set.
fn push(out: &mut Vec<NodeField>, field: NodeField) {
    match out.iter_mut().find(|f| f.name() == field.name()) {
        Some(slot) => *slot = field,
        None => out.push(field),
    }
}

/// `scaledGeometryChanges(orig, ow, oh, w, h)` (resize.ts:328).
pub fn scaled_geometry_changes(
    orig: &SceneNode,
    original_width: f64,
    original_height: f64,
    width: f64,
    height: f64,
) -> GraphResult<Vec<NodeField>> {
    let mut changes = Vec::new();
    if original_width <= 0.0 || original_height <= 0.0 {
        return Ok(changes);
    }
    let sx = width / original_width;
    let sy = height / original_height;
    if sx == 1.0 && sy == 1.0 {
        return Ok(changes);
    }
    let network = match &orig.vector_network {
        Field::Value(Some(network)) => Some(network),
        _ => None,
    };
    if let Some(resized) =
        scale_vector_network(network, original_width, original_height, width, height)
    {
        changes.push(NodeField::Vectornetwork(Slot::Value(Some(resized))));
    }
    let fill_geometry = orig
        .fill_geometry
        .value()
        .ok_or_else(|| type_error("length"))?;
    if !fill_geometry.is_empty() {
        changes.push(NodeField::Fillgeometry(Slot::Value(paths(
            fill_geometry,
            sx,
            sy,
        ))));
    }
    let has_path = network.is_some_and(|n| !n.segments.is_empty());
    let kind = kind_of(orig);
    let outline_only = kind == "TEXT" || (kind == "VECTOR" && !has_path);
    let stroke_geometry = orig
        .stroke_geometry
        .value()
        .ok_or_else(|| type_error("length"))?;
    if !stroke_geometry.is_empty() {
        changes.push(NodeField::Strokegeometry(Slot::Value(if outline_only {
            paths(stroke_geometry, sx, sy)
        } else {
            Vec::new()
        })));
    }
    scaled_path_text_changes(orig, sx, sy, &mut changes);
    let strokes = orig.strokes.value().ok_or_else(|| type_error("length"))?;
    if !strokes.is_empty() && follows_path(orig) {
        let weight = (sx.abs() + sy.abs()) / 2.0;
        let scaled: Vec<Stroke> = strokes
            .iter()
            .map(|s| Stroke {
                weight: s.weight * weight,
                ..s.clone()
            })
            .collect();
        push(&mut changes, NodeField::Strokes(Slot::Value(scaled)));
    }
    Ok(changes)
}

/// `shapeGeometryChanges(node, width, height)` (resize.ts:386).
pub fn shape_geometry_changes(node: &SceneNode, width: f64, height: f64) -> GraphResult<NodePatch> {
    let kind = kind_of(node);
    if kind == "VECTOR" || kind == "TEXT" {
        return Ok(NodePatch::default());
    }
    let fills = list(&node.fill_geometry).map_err(|_| type_error("length"))?;
    let strokes = list(&node.stroke_geometry).map_err(|_| type_error("length"))?;
    if fills.is_empty() && strokes.is_empty() {
        return Ok(NodePatch::default());
    }
    if n(&node.width) <= 0.0 || n(&node.height) <= 0.0 {
        return Ok(NodePatch(vec![
            NodeField::Fillgeometry(Slot::Value(Vec::new())),
            NodeField::Strokegeometry(Slot::Value(Vec::new())),
        ]));
    }
    let snapshot = create_resize_snapshot(node)?;
    let changes =
        scaled_geometry_changes(&snapshot, n(&node.width), n(&node.height), width, height)?;
    Ok(NodePatch(
        changes
            .into_iter()
            .filter(|f| matches!(f, NodeField::Fillgeometry(_) | NodeField::Strokegeometry(_)))
            .collect(),
    ))
}

/// One axis's place (`AxisPlacement`, resize.ts:52).
#[derive(Clone, Copy)]
struct Axis {
    position: f64,
    size: f64,
    flipped: bool,
}

fn axis(position: f64, size: f64) -> Axis {
    Axis {
        position,
        size,
        flipped: false,
    }
}

/// `constrainedAxis(...)` (resize.ts:65): `scale_step` snaps a scaled position, and without
/// `allow_flips` a stretched axis keeps its position and takes the absolute size.
fn constrained_axis(
    position: f64,
    size: f64,
    before: f64,
    after: f64,
    constraint: Option<ConstraintType>,
    scale_step: f64,
    allow_flips: bool,
) -> Axis {
    let delta = js_round(after) - js_round(before);
    match constraint {
        Some(ConstraintType::Max) => axis(position + delta, size),
        Some(ConstraintType::Center) => axis(
            position + js_round(after / 2.0) - js_round(before / 2.0),
            size,
        ),
        Some(ConstraintType::Stretch) => {
            let stretched = size + delta;
            if !allow_flips {
                axis(position, stretched.abs())
            } else if stretched == 0.0 {
                axis(position, size)
            } else if stretched > 0.0 {
                axis(position, stretched)
            } else {
                // Below zero, and NaN too, the box turns over.
                Axis {
                    position: position + stretched,
                    size: -stretched,
                    flipped: true,
                }
            }
        }
        Some(ConstraintType::Scale) if before > 0.0 => {
            let scale = after / before;
            let scaled = position * scale;
            let position = if scale_step > 0.0 {
                js_round(scaled / scale_step) * scale_step
            } else {
                scaled
            };
            axis(position, size * scale)
        }
        _ => axis(position, size),
    }
}

/// `resizedInPlace(placed, size, constraint)` (resize.ts:100).
fn resized_in_place(placed: Axis, size: f64, constraint: Option<ConstraintType>) -> Axis {
    match constraint {
        Some(ConstraintType::Max) => axis(placed.position + placed.size - size, size),
        Some(ConstraintType::Center) => axis(placed.position + (placed.size - size) / 2.0, size),
        _ => axis(placed.position, size),
    }
}

fn flexible(constraint: Option<ConstraintType>) -> bool {
    matches!(
        constraint,
        Some(ConstraintType::Stretch) | Some(ConstraintType::Scale)
    )
}

/// `limitedAxis(placed, constraint, min, max)` (resize.ts:159).
fn limited_axis(
    placed: Axis,
    constraint: Option<ConstraintType>,
    min: Option<f64>,
    max: Option<f64>,
) -> Axis {
    let size = super::coordinate::js_min(
        max.unwrap_or(f64::INFINITY),
        super::coordinate::js_max(min.unwrap_or(f64::NEG_INFINITY), placed.size),
    );
    if size == placed.size {
        return placed;
    }
    let limited = resized_in_place(placed, size, constraint);
    Axis {
        flipped: placed.flipped,
        ..limited
    }
}

/// A placed child box and its turns (`ConstrainedRect`, resize.ts:56).
struct Placed {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    flips_x: bool,
    flips_y: bool,
}

fn optional(field: &Field<Option<f64>>) -> Option<f64> {
    field.value().copied().flatten()
}

/// `constrainedChildRect(child, before, after, h, v, ratio, limits)` (resize.ts:223); a group
/// scales its children (`scaledChildRect`) with no ratio and no limits.
fn constrained_child_rect(
    child: (f64, f64, f64, f64),
    before: (f64, f64),
    after: (f64, f64),
    horizontal: Option<ConstraintType>,
    vertical: Option<ConstraintType>,
    ratio: Option<f64>,
    limits: Option<&SceneNode>,
) -> Placed {
    placed_child_rect(
        child, before, after, horizontal, vertical, ratio, limits, 0.0, true,
    )
}

/// `childRectPlacer(scaleStep, allowFlips)` (resize.ts:171) applied to one child.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors childRectPlacer's parameters"
)]
fn placed_child_rect(
    child: (f64, f64, f64, f64),
    before: (f64, f64),
    after: (f64, f64),
    horizontal: Option<ConstraintType>,
    vertical: Option<ConstraintType>,
    ratio: Option<f64>,
    limits: Option<&SceneNode>,
    scale_step: f64,
    allow_flips: bool,
) -> Placed {
    let (cx, cy, cw, ch) = child;
    let mut x = constrained_axis(
        cx,
        cw,
        before.0,
        after.0,
        horizontal,
        scale_step,
        allow_flips,
    );
    let mut y = constrained_axis(cy, ch, before.1, after.1, vertical, scale_step, allow_flips);
    let flexible_x = flexible(horizontal);
    if let Some(ratio) = ratio
        && flexible_x != flexible(vertical)
    {
        if flexible_x {
            y = resized_in_place(y, x.size / ratio, vertical);
        } else {
            x = resized_in_place(x, y.size * ratio, horizontal);
        }
    }
    let (min_w, max_w, min_h, max_h) = match limits {
        Some(node) => (
            optional(&node.min_width),
            optional(&node.max_width),
            optional(&node.min_height),
            optional(&node.max_height),
        ),
        None => (None, None, None, None),
    };
    let x = limited_axis(x, horizontal, min_w, max_w);
    let y = limited_axis(y, vertical, min_h, max_h);
    Placed {
        x: x.position,
        y: y.position,
        width: x.size,
        height: y.size,
        flips_x: x.flipped,
        flips_y: y.flipped,
    }
}

/// `layoutConstrainedChildRect(child, before, after, h, v, ratio, limits)` (resize.ts:230): where
/// layout places a child when it resizes the parent, a scaled position on 1/128 of a pixel and no
/// turns. Gives `(x, y, width, height)`.
pub fn layout_constrained_child_rect(
    child: (f64, f64, f64, f64),
    before: (f64, f64),
    after: (f64, f64),
    horizontal: Option<ConstraintType>,
    vertical: Option<ConstraintType>,
    ratio: Option<f64>,
    limits: Option<&SceneNode>,
) -> (f64, f64, f64, f64) {
    let placed = placed_child_rect(
        child,
        before,
        after,
        horizontal,
        vertical,
        ratio,
        limits,
        1.0 / 128.0,
        false,
    );
    (placed.x, placed.y, placed.width, placed.height)
}

/// `resizedChildRect(placed, size, horizontal, vertical)` (resize.ts:111): the box at `size`,
/// keeping the edge or centre each constraint pins. Gives `(x, y, width, height)`.
pub fn resized_child_rect(
    placed: (f64, f64, f64, f64),
    size: (f64, f64),
    horizontal: Option<ConstraintType>,
    vertical: Option<ConstraintType>,
) -> (f64, f64, f64, f64) {
    let x = resized_in_place(axis(placed.0, placed.2), size.0, horizontal);
    let y = resized_in_place(axis(placed.1, placed.3), size.1, vertical);
    (x.position, y.position, x.size, y.size)
}

/// `flipChanges(from, current, flipsX, flipsY)` (resize.ts:461).
fn flip_changes(
    from: &SceneNode,
    current: &SceneNode,
    flips_x: bool,
    flips_y: bool,
) -> Vec<NodeField> {
    let mut out = Vec::new();
    let differs = |field: &Field<bool>, flips: bool| field.value().is_none_or(|f| *f != flips);
    let flip_x = differs(&from.flip_x, flips_x);
    let flip_y = differs(&from.flip_y, flips_y);
    if current.flip_x.value() != Some(&flip_x) {
        out.push(NodeField::Flipx(Slot::Value(flip_x)));
    }
    if current.flip_y.value() != Some(&flip_y) {
        out.push(NodeField::Flipy(Slot::Value(flip_y)));
    }
    out
}

struct ResizeContext<'a> {
    originals: &'a [(JsString, SceneNode)],
    original_index: HashMap<JsString, usize>,
}

impl ResizeContext<'_> {
    fn original(&self, id: &JsString) -> Option<&SceneNode> {
        self.original_index
            .get(id)
            .and_then(|&at| self.originals.get(at))
            .map(|(_, node)| node)
    }
}

struct ResizeOutput {
    changes: Vec<(JsString, NodePatch)>,
    change_index: HashMap<JsString, usize>,
}

impl ResizeOutput {
    fn set(&mut self, child_id: &JsString, fields: Vec<NodeField>) {
        match self.change_index.get(child_id) {
            Some(&at) => self.changes[at].1 = NodePatch(fields),
            None => {
                self.change_index
                    .insert(child_id.clone(), self.changes.len());
                self.changes.push((child_id.clone(), NodePatch(fields)));
            }
        }
    }
}

impl Graph {
    /// `collectResizeDescendants(graph, rootId)` (resize.ts:434): `None` for a root that is not
    /// a container or has no layers below it.
    pub fn collect_resize_descendants(
        &self,
        root_id: &JsString,
    ) -> GraphResult<Option<Vec<(JsString, SceneNode)>>> {
        let Some(root) = self.nodes.get(root_id) else {
            return Ok(None);
        };
        if !CONTAINERS.contains(&kind_of(root)) {
            return Ok(None);
        }
        fn collect(
            graph: &Graph,
            parent: &JsString,
            out: &mut Vec<(JsString, SceneNode)>,
            index: &mut HashMap<JsString, usize>,
        ) -> GraphResult<()> {
            let Some(parent) = graph.nodes.get(parent) else {
                return Ok(());
            };
            for child_id in list(&parent.child_ids)? {
                let Some(child) = graph.nodes.get(child_id) else {
                    continue;
                };
                let snapshot = create_resize_snapshot(child)?;
                match index.get(child_id) {
                    Some(&at) => out[at].1 = snapshot,
                    None => {
                        index.insert(child_id.clone(), out.len());
                        out.push((child_id.clone(), snapshot));
                    }
                }
                collect(graph, child_id, out, index)?;
            }
            Ok(())
        }
        let mut out = Vec::new();
        let mut index = HashMap::new();
        collect(self, root_id, &mut out, &mut index)?;
        Ok((!out.is_empty()).then_some(out))
    }

    /// `computeConstrainedResizeChanges(graph, rootId, before, after, originals)`
    /// (resize.ts:475).
    pub fn compute_constrained_resize_changes(
        &self,
        root_id: &JsString,
        before: (f64, f64),
        after: (f64, f64),
        originals: &[(JsString, SceneNode)],
    ) -> GraphResult<Vec<(JsString, NodePatch)>> {
        let mut original_index: HashMap<JsString, usize> = HashMap::new();
        for (at, (id, _)) in originals.iter().enumerate() {
            original_index.entry(id.clone()).or_insert(at);
        }
        let context = ResizeContext {
            originals,
            original_index,
        };
        let mut out = ResizeOutput {
            changes: Vec::new(),
            change_index: HashMap::new(),
        };
        self.constrain(root_id, (before, after), &context, &mut out)?;
        Ok(out.changes)
    }

    fn constrain(
        &self,
        parent_id: &JsString,
        sizes: ((f64, f64), (f64, f64)),
        context: &ResizeContext<'_>,
        out: &mut ResizeOutput,
    ) -> GraphResult<()> {
        let (before, after) = sizes;
        let Some(parent) = self.nodes.get(parent_id) else {
            return Ok(());
        };
        let kind = kind_of(parent);
        let scales_children = kind == "GROUP" || kind == "BOOLEAN_OPERATION";
        let parent_flow = parent.layout_mode.value().map(|m| m.as_str()) != Some("NONE");
        for child_id in list(&parent.child_ids)? {
            let original = context.original(child_id);
            let child = self.nodes.get(child_id);
            let (Some(original), Some(child)) = (original, child) else {
                continue;
            };
            let size = |node: &SceneNode| (n(&node.width), n(&node.height));
            let absolute = child.layout_positioning.value().map(|p| p.as_str()) == Some("ABSOLUTE");
            if parent_flow && !absolute {
                self.constrain(child_id, (size(original), size(child)), context, out)?;
                continue;
            }
            let rect = (
                n(&original.x),
                n(&original.y),
                n(&original.width),
                n(&original.height),
            );
            let placed = if scales_children {
                let scale = Some(ConstraintType::Scale);
                constrained_child_rect(rect, before, after, scale, scale, None, None)
            } else {
                constrained_child_rect(
                    rect,
                    before,
                    after,
                    child.horizontal_constraint.value().copied(),
                    child.vertical_constraint.value().copied(),
                    enforced_aspect_ratio(child),
                    Some(child),
                )
            };
            let mut fields = vec![
                NodeField::X(Slot::Value(placed.x)),
                NodeField::Y(Slot::Value(placed.y)),
                NodeField::Width(Slot::Value(placed.width)),
                NodeField::Height(Slot::Value(placed.height)),
            ];
            fields.extend(flip_changes(
                original,
                child,
                placed.flips_x,
                placed.flips_y,
            ));
            for field in scaled_geometry_changes(
                original,
                n(&original.width),
                n(&original.height),
                placed.width,
                placed.height,
            )? {
                push(&mut fields, field);
            }
            out.set(child_id, fields);
            let next = if parent_layout_none(child) {
                (placed.width, placed.height)
            } else {
                size(child)
            };
            self.constrain(child_id, (size(original), next), context, out)?;
        }
        Ok(())
    }
}

fn parent_layout_none(node: &SceneNode) -> bool {
    node.layout_mode.value().map(|m| m.as_str()) == Some("NONE")
}
