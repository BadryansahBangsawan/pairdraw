//! Scaling: `scaling/` (slice S5) — what Figma's Scale tool and `rescale()` change in a layer
//! (`node.ts`) and in a layer tree (`tree.ts`), with the variable binding scales a rescale keeps
//! (`variables/units.ts`).

use super::{Graph, GraphResult, kind_of};
use crate::types::{
    CharacterStyleOverrideVariableBindingScalesEntry as RunScale, DerivedTextGlyph, Effect, Field,
    GeometryPath, GridTrack, GridTrackSizing, JsString, KeyOrder, LayoutGrid, NodeField, NodePatch,
    OrderedLength, Record, Rect, SceneNode, Slot, StyleRun, TextBoundVariablesEntry as RunBound,
    TextLength, TextLengthUnit, TextParagraphStyle, Vector, VectorNetwork,
};

/// `MIN_RESCALE` (tree.ts:8).
pub const MIN_RESCALE: f64 = 0.01;

/// `RESCALABLE_NODE_TYPES` (tree.ts:9).
const RESCALABLE: [&str; 14] = [
    "BOOLEAN_OPERATION",
    "COMPONENT",
    "COMPONENT_SET",
    "ELLIPSE",
    "FRAME",
    "GROUP",
    "INSTANCE",
    "LINE",
    "POLYGON",
    "RECTANGLE",
    "STAR",
    "STICKY",
    "TEXT",
    "VECTOR",
];

/// `NUMERIC_FIELDS` (variables/fields.ts:3) less opacity, rotation and font weight, which a
/// rescale keeps.
const SCALED_FIELDS: [&str; 31] = [
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "x",
    "y",
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomLeftRadius",
    "bottomRightRadius",
    "strokeWeight",
    "borderTopWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "borderRightWeight",
    "fontSize",
    "letterSpacing",
    "lineHeight",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "paddingBottom",
    "itemSpacing",
    "counterAxisSpacing",
    "gridRowGap",
    "gridColumnGap",
    "paragraphSpacing",
    "paragraphIndent",
];

/// `isRescalable(node)` (tree.ts:28).
pub fn is_rescalable(node: &SceneNode) -> bool {
    RESCALABLE.contains(&kind_of(node))
}

/// `assertRescaleFactor(scale)` (tree.ts:72).
pub fn assert_rescale_factor(scale: f64) -> GraphResult<()> {
    if !scale.is_finite() {
        return Err("TypeError: Scale must be a finite number".into());
    }
    if scale < MIN_RESCALE {
        return Err("RangeError: Scale must be at least 0.01".into());
    }
    Ok(())
}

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

/// `scaledOptional(value, scale)` (node.ts:42): null stays null, as does `undefined`.
fn optional(field: &Field<Option<f64>>, scale: f64) -> Option<f64> {
    field.value().copied().flatten().map(|v| v * scale)
}

/// `scaledTextLength(length, factor)` (text/lengths.ts:37).
fn text_length(length: &TextLength, scale: f64) -> TextLength {
    if length.unit == TextLengthUnit::Pixels {
        TextLength {
            value: length.value * scale,
            unit: TextLengthUnit::Pixels,
        }
    } else {
        length.clone()
    }
}

/// `length && scaledTextLength(length, scale)` for a nullable length.
fn nullable_length(field: &Field<Option<TextLength>>, scale: f64) -> Field<Option<TextLength>> {
    match field {
        Field::Value(Some(length)) => Field::Value(Some(text_length(length, scale))),
        Field::Value(None) => Field::Value(None),
        _ => Field::Undefined,
    }
}

/// `value == null ? undefined : value * scale` for an optional paint or grid number.
fn or_undefined(field: &Field<f64>, scale: f64) -> Field<f64> {
    match field {
        Field::Value(v) => Field::Value(v * scale),
        _ => Field::Undefined,
    }
}

fn scaled_vector(field: &Field<Vector>, scale: f64) -> Field<Vector> {
    match field {
        Field::Value(v) => Field::Value(Vector {
            x: v.x * scale,
            y: v.y * scale,
        }),
        _ => Field::Undefined,
    }
}

fn scaled_style_runs(runs: &[StyleRun], scale: f64) -> Vec<StyleRun> {
    runs.iter()
        .map(|run| {
            let mut style = run.style.clone();
            style.font_size = or_undefined(&run.style.font_size, scale);
            if let Field::Value(length) = &run.style.letter_spacing {
                if length.unit == TextLengthUnit::Pixels {
                    style.text_length_orders.letter_spacing = KeyOrder(vec!["value", "unit"]);
                }
                style.letter_spacing = Field::Value(text_length(length, scale));
            } else {
                style.letter_spacing = Field::Undefined;
            }
            if let Field::Value(Some(length)) = &run.style.line_height
                && length.unit == TextLengthUnit::Pixels
            {
                style.text_length_orders.line_height = KeyOrder(vec!["value", "unit"]);
            }
            style.line_height = nullable_length(&run.style.line_height, scale);
            style.text_decoration_thickness =
                Field::Value(optional(&run.style.text_decoration_thickness, scale));
            style.text_underline_offset =
                Field::Value(optional(&run.style.text_underline_offset, scale));
            StyleRun {
                style,
                ..run.clone()
            }
        })
        .collect()
}

fn scaled_paragraphs(paragraphs: &[TextParagraphStyle], scale: f64) -> Vec<TextParagraphStyle> {
    let times = |field: &Field<f64>| match field {
        Field::Value(v) => Field::Value(v * scale),
        other => other.clone(),
    };
    paragraphs
        .iter()
        .map(|style| TextParagraphStyle {
            list_spacing: times(&style.list_spacing),
            paragraph_spacing: times(&style.paragraph_spacing),
            paragraph_indent: times(&style.paragraph_indent),
            ..style.clone()
        })
        .collect()
}

fn scaled_tracks(tracks: &[GridTrack], scale: f64) -> Vec<GridTrack> {
    tracks
        .iter()
        .map(|track| GridTrack {
            value: if track.sizing == GridTrackSizing::Fixed {
                track.value * scale
            } else {
                track.value
            },
            ..track.clone()
        })
        .collect()
}

fn scaled_effects(effects: &[Effect], scale: f64) -> Vec<Effect> {
    effects
        .iter()
        .map(|effect| match effect {
            Effect::ShadowEffect(shadow) => {
                let mut copy = shadow.clone();
                copy.offset = Vector {
                    x: shadow.offset.x * scale,
                    y: shadow.offset.y * scale,
                };
                copy.radius *= scale;
                copy.spread *= scale;
                Effect::ShadowEffect(copy)
            }
            Effect::TextureEffect(texture) => {
                let mut copy = texture.clone();
                copy.radius *= scale;
                Effect::TextureEffect(copy)
            }
            other => other.clone(),
        })
        .collect()
}

fn scaled_grids(grids: &[LayoutGrid], scale: f64) -> Vec<LayoutGrid> {
    grids
        .iter()
        .map(|grid| LayoutGrid {
            offset: or_undefined(&grid.offset, scale),
            section_size: or_undefined(&grid.section_size, scale),
            gutter_size: or_undefined(&grid.gutter_size, scale),
            ..grid.clone()
        })
        .collect()
}

/// `cloneVectorNetwork(network)` scaled (node.ts:132).
fn scaled_network(network: &VectorNetwork, scale: f64) -> VectorNetwork {
    let mut copy = network.clone();
    for vertex in &mut copy.vertices {
        vertex.x *= scale;
        vertex.y *= scale;
    }
    for segment in &mut copy.segments {
        segment.tangent_start.x *= scale;
        segment.tangent_start.y *= scale;
        segment.tangent_end.x *= scale;
        segment.tangent_end.y *= scale;
    }
    copy.rebuild_regions();
    copy
}

/// The coordinates each path command carries (`geometryCommandCoordCount`, geometry.ts:348).
fn coord_count(command: u8) -> Option<usize> {
    match command {
        0 => Some(0),
        1 | 2 => Some(1),
        3 => Some(2),
        4 => Some(3),
        _ => None,
    }
}

/// `transformGeometryBlob(blob, s, 0, 0, s)` (copy.ts:167).
fn scaled_blob(blob: &[u8], scale: f64) -> Vec<u8> {
    let mut out = blob.to_vec();
    let mut offset = 0;
    while offset < out.len() {
        let command = out[offset];
        offset += 1;
        let Some(coords) = coord_count(command) else {
            break;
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
                (scale * x + 0.0 * y + 0.0) as f32,
                (0.0 * x + scale * y + 0.0) as f32,
            );
            out[offset..offset + 4].copy_from_slice(&nx.to_le_bytes());
            out[offset + 4..offset + 8].copy_from_slice(&ny.to_le_bytes());
            offset += 8;
        }
    }
    out
}

/// `scaleGeometryPaths(paths, s, s)` (copy.ts:213): each path keeps its winding, blob and fills.
fn scaled_paths(paths: &[GeometryPath], scale: f64) -> Vec<GeometryPath> {
    paths
        .iter()
        .map(|path| GeometryPath {
            winding_rule: path.winding_rule,
            commands_blob: if scale == 1.0 {
                path.commands_blob.clone()
            } else {
                scaled_blob(&path.commands_blob, scale)
            },
            fills: match &path.fills {
                Field::Value(fills) => Field::Value(fills.clone()),
                _ => Field::Absent,
            },
            fill_style_id: Field::Absent,
        })
        .collect()
}

/// `followsPath(node)` (text/path.ts:4).
fn follows_path(node: &SceneNode) -> bool {
    let glyphs: &[DerivedTextGlyph] = match &node.derived_text_glyphs {
        Field::Value(Some(glyphs)) => glyphs,
        _ => &[],
    };
    if glyphs.is_empty() {
        return false;
    }
    matches!(node.text_path_data, Field::Value(Some(_)))
        || matches!(node.text_path_box, Field::Value(Some(_)))
        || glyphs
            .iter()
            .any(|g| g.rotation.value().copied().unwrap_or(0.0) != 0.0)
}

/// `scaledPathText(node, scale)` (node.ts:17).
fn scaled_path_text(node: &SceneNode, scale: f64, out: &mut Vec<NodeField>) {
    if !matches!(node.text_path_data, Field::Value(Some(_))) && !follows_path(node) {
        return;
    }
    let glyphs = match &node.derived_text_glyphs {
        Field::Value(Some(glyphs)) => Some(
            glyphs
                .iter()
                .map(|g| DerivedTextGlyph {
                    x: g.x * scale,
                    y: g.y * scale,
                    font_size: g.font_size * scale,
                    advance: match g.advance {
                        Field::Value(a) => Field::Value(a * scale),
                        ref other => other.clone(),
                    },
                    ..g.clone()
                })
                .collect(),
        ),
        _ => None,
    };
    out.push(NodeField::Derivedtextglyphs(Slot::Value(glyphs)));
    out.push(NodeField::Textpathbox(match &node.text_path_box {
        Field::Value(Some(b)) => Slot::Value(Some(Rect {
            x: b.x * scale,
            y: b.y * scale,
            width: b.width * scale,
            height: b.height * scale,
        })),
        Field::Value(None) => Slot::Value(None),
        _ => Slot::Undefined,
    }));
}

/// `scaleNodeChanges(node, scale, scalePosition)` (node.ts:150).
pub fn scale_node_changes(
    node: &SceneNode,
    scale: f64,
    scale_position: bool,
) -> GraphResult<NodePatch> {
    use NodeField as F;
    use Slot::Value as V;
    let s = |field: &Field<f64>| V(n(field) * scale);
    let position = |field: &Field<f64>| {
        V(if scale_position {
            n(field) * scale
        } else {
            n(field)
        })
    };
    let letter_spacing = node
        .letter_spacing
        .value()
        .ok_or_else(|| type_error("unit"))?;
    let strokes = list(&node.strokes)?
        .iter()
        .map(|stroke| {
            let mut copy = stroke.clone();
            copy.weight = stroke.weight * scale;
            copy.dash_pattern = match &stroke.dash_pattern {
                Field::Value(d) => Field::Value(d.iter().map(|v| v * scale).collect()),
                _ => Field::Undefined,
            };
            copy
        })
        .collect();
    let fills = list(&node.fills)?
        .iter()
        .map(|fill| {
            let mut copy = fill.clone();
            copy.scale = or_undefined(&fill.scale, scale);
            copy.spacing = or_undefined(&fill.spacing, scale);
            copy.pattern_spacing = scaled_vector(&fill.pattern_spacing, scale);
            copy.noise_size = scaled_vector(&fill.noise_size, scale);
            copy
        })
        .collect();
    let mut out = vec![
        F::X(position(&node.x)),
        F::Y(position(&node.y)),
        F::Width(s(&node.width)),
        F::Height(s(&node.height)),
        F::Minwidth(V(optional(&node.min_width, scale))),
        F::Maxwidth(V(optional(&node.max_width, scale))),
        F::Minheight(V(optional(&node.min_height, scale))),
        F::Maxheight(V(optional(&node.max_height, scale))),
        F::Cornerradius(s(&node.corner_radius)),
        F::Topleftradius(s(&node.top_left_radius)),
        F::Toprightradius(s(&node.top_right_radius)),
        F::Bottomrightradius(s(&node.bottom_right_radius)),
        F::Bottomleftradius(s(&node.bottom_left_radius)),
        F::Fontsize(s(&node.font_size)),
        F::Letterspacing(V(OrderedLength {
            key_order: if letter_spacing.unit == TextLengthUnit::Pixels {
                KeyOrder(vec!["value", "unit"])
            } else {
                node.text_length_orders.letter_spacing.clone()
            },
            length: text_length(letter_spacing, scale),
        })),
        F::Lineheight(match nullable_length(&node.line_height, scale) {
            Field::Value(v) => V(v.map(|length| OrderedLength {
                key_order: if length.unit == TextLengthUnit::Pixels {
                    KeyOrder(vec!["value", "unit"])
                } else {
                    node.text_length_orders.line_height.clone()
                },
                length,
            })),
            _ => Slot::Undefined,
        }),
        F::Textdecorationthickness(V(optional(&node.text_decoration_thickness, scale))),
        F::Textunderlineoffset(V(optional(&node.text_underline_offset, scale))),
        F::Styleruns(V(scaled_style_runs(list(&node.style_runs)?, scale))),
        F::Listspacing(s(&node.list_spacing)),
        F::Paragraphspacing(s(&node.paragraph_spacing)),
        F::Paragraphindent(s(&node.paragraph_indent)),
        F::Textparagraphs(V(scaled_paragraphs(list(&node.text_paragraphs)?, scale))),
        F::Derivedtextheight(V(optional(&node.derived_text_height, scale))),
        F::Itemspacing(s(&node.item_spacing)),
        F::Counteraxisspacing(s(&node.counter_axis_spacing)),
        F::Paddingtop(s(&node.padding_top)),
        F::Paddingright(s(&node.padding_right)),
        F::Paddingbottom(s(&node.padding_bottom)),
        F::Paddingleft(s(&node.padding_left)),
        F::Gridcolumngap(s(&node.grid_column_gap)),
        F::Gridrowgap(s(&node.grid_row_gap)),
        F::Gridtemplatecolumns(V(scaled_tracks(list(&node.grid_template_columns)?, scale))),
        F::Gridtemplaterows(V(scaled_tracks(list(&node.grid_template_rows)?, scale))),
        F::Strokes(V(strokes)),
        F::Strokeweight(s(&node.stroke_weight)),
        F::Dashpattern(V(list(&node.dash_pattern)?
            .iter()
            .map(|v| v * scale)
            .collect())),
        F::Bordertopweight(s(&node.border_top_weight)),
        F::Borderrightweight(s(&node.border_right_weight)),
        F::Borderbottomweight(s(&node.border_bottom_weight)),
        F::Borderleftweight(s(&node.border_left_weight)),
        F::Strokemiterlimit(V(n(&node.stroke_miter_limit))),
        F::Effects(V(scaled_effects(list(&node.effects)?, scale))),
        F::Fills(V(fills)),
        F::Layoutgrids(V(scaled_grids(list(&node.layout_grids)?, scale))),
        F::Vectornetwork(V(match &node.vector_network {
            Field::Value(Some(network)) => Some(scaled_network(network, scale)),
            _ => None,
        })),
        F::Fillgeometry(V(scaled_paths(list(&node.fill_geometry)?, scale))),
        F::Strokegeometry(V(scaled_paths(list(&node.stroke_geometry)?, scale))),
    ];
    scaled_path_text(node, scale, &mut out);
    Ok(NodePatch(out))
}

fn run_bound(style: &crate::types::CharacterStyleOverride, field: &str) -> bool {
    style.bound_variables.value().is_some_and(|bound| {
        bound.0.iter().any(|entry| {
            entry.key() == field
                && matches!(
                    entry,
                    RunBound::Fontsize(Slot::Value(v))
                        | RunBound::Letterspacing(Slot::Value(v))
                        | RunBound::Lineheight(Slot::Value(v))
                        if !v.0.is_empty()
                )
        })
    })
}

fn run_scale_entry(field: &str, scale: f64) -> RunScale {
    match field {
        "fontSize" => RunScale::Fontsize(Slot::Value(scale)),
        "letterSpacing" => RunScale::Letterspacing(Slot::Value(scale)),
        _ => RunScale::Lineheight(Slot::Value(scale)),
    }
}

fn run_scale_value(entry: &RunScale) -> Option<f64> {
    match entry {
        RunScale::Fontfamily(Slot::Value(v))
        | RunScale::Fontsize(Slot::Value(v))
        | RunScale::Fontstyle(Slot::Value(v))
        | RunScale::Fontweight(Slot::Value(v))
        | RunScale::Letterspacing(Slot::Value(v))
        | RunScale::Lineheight(Slot::Value(v))
        | RunScale::Paragraphindent(Slot::Value(v))
        | RunScale::Paragraphspacing(Slot::Value(v)) => Some(*v),
        _ => None,
    }
}

/// `record[key]` as a number, `undefined` (and a held `undefined`) as `None`.
fn record_number(record: &Record<Slot<f64>>, key: &str) -> Option<f64> {
    record
        .0
        .iter()
        .find(|(k, _)| *k == *key)
        .and_then(|(_, v)| match v {
            Slot::Value(n) => Some(*n),
            Slot::Undefined => None,
        })
}

/// `record[key] = value`, in place or appended.
fn record_set(record: &mut Record<Slot<f64>>, key: &str, value: f64) {
    match record.0.iter_mut().find(|(k, _)| *k == *key) {
        Some(entry) => entry.1 = Slot::Value(value),
        None => record.0.push((JsString::from(key), Slot::Value(value))),
    }
}

/// `runsWithBindingScales(node, runs, SCALED_RUN_BINDING_FIELD_LIST, s => s * factor)`
/// (variables/units.ts:44): `None` when no run changes.
fn runs_with_binding_scales(
    node: &SceneNode,
    runs: &[StyleRun],
    factor: f64,
) -> Option<Vec<StyleRun>> {
    let layer = node.variable_binding_scales.value();
    let mut changed = false;
    let next: Vec<StyleRun> = runs
        .iter()
        .map(|run| {
            if !matches!(run.style.bound_variables, Field::Value(_)) {
                return run.clone();
            }
            let mut scales = run.style.variable_binding_scales.clone();
            let mut run_changed = false;
            for field in ["fontSize", "letterSpacing", "lineHeight"] {
                if !run_bound(&run.style, field) {
                    continue;
                }
                let own = scales
                    .value()
                    .and_then(|s| s.0.iter().find(|e| e.key() == field))
                    .and_then(run_scale_value);
                let base = own
                    .unwrap_or_else(|| layer.and_then(|l| record_number(l, field)).unwrap_or(1.0));
                let scale = base * factor;
                let held = scales
                    .value()
                    .and_then(|s| s.0.iter().find(|e| e.key() == field))
                    .and_then(run_scale_value);
                if held != Some(scale) || scale.is_nan() {
                    let mut list = scales.value().map(|s| s.0.clone()).unwrap_or_default();
                    match list.iter_mut().find(|e| e.key() == field) {
                        Some(entry) => *entry = run_scale_entry(field, scale),
                        None => list.push(run_scale_entry(field, scale)),
                    }
                    scales = Field::Value(
                        crate::types::CharacterStyleOverrideVariableBindingScales(list),
                    );
                    run_changed = true;
                }
            }
            if !run_changed {
                return run.clone();
            }
            changed = true;
            let mut copy = run.clone();
            copy.style.variable_binding_scales = scales;
            copy
        })
        .collect();
    changed.then_some(next)
}

/// `scaleVariableBindingUnits(node, factor, styleRuns)` (variables/units.ts:83): the binding
/// scales, then the runs when they change.
pub fn scale_variable_binding_units(
    node: &SceneNode,
    factor: f64,
    runs: &[StyleRun],
) -> GraphResult<Vec<NodeField>> {
    let mut binding = node
        .variable_binding_scales
        .value()
        .cloned()
        .unwrap_or_default();
    let mut assignment = node
        .variable_assignment_scales
        .value()
        .cloned()
        .unwrap_or_default();
    let bound = node.bound_variables.value();
    let instance = kind_of(node) == "INSTANCE";
    for field in SCALED_FIELDS {
        if bound.is_some_and(|b| b.0.iter().any(|(k, _)| *k == *field)) {
            let current = record_number(&binding, field).unwrap_or(1.0);
            record_set(&mut binding, field, current * factor);
        }
        if instance {
            let current = record_number(&assignment, field).unwrap_or(1.0);
            record_set(&mut assignment, field, current * factor);
        }
    }
    let mut out = vec![
        NodeField::Variablebindingscales(Slot::Value(binding)),
        NodeField::Variableassignmentscales(Slot::Value(assignment)),
    ];
    if let Some(runs) = runs_with_binding_scales(node, runs, factor) {
        out.push(NodeField::Styleruns(Slot::Value(runs)));
    }
    Ok(out)
}

/// `{...a, ...b}` for patches: a key already in `a` takes `b`'s value in place.
fn merge(into: &mut Vec<NodeField>, fields: Vec<NodeField>) {
    for field in fields {
        match into.iter_mut().find(|f| f.name() == field.name()) {
            Some(slot) => *slot = field,
            None => into.push(field),
        }
    }
}

impl Graph {
    /// `rescaleSubtree(graph, root)` (tree.ts:33): the root and every layer below it, root first.
    pub fn rescale_subtree(&self, root: &JsString) -> Vec<JsString> {
        fn collect(graph: &Graph, id: &JsString, out: &mut Vec<JsString>) {
            let children = graph
                .nodes
                .get(id)
                .and_then(|n| n.child_ids.value())
                .cloned()
                .unwrap_or_default();
            for child in children {
                if graph.nodes.contains_key(&child) {
                    out.push(child.clone());
                    collect(graph, &child, out);
                }
            }
        }
        let mut out = vec![root.clone()];
        collect(self, root, &mut out);
        out
    }

    /// `rescaleNodeTreeChanges(graph, nodes, rootId, scale)` (tree.ts:52).
    pub fn rescale_node_tree_changes(
        &self,
        nodes: &[JsString],
        root_id: &JsString,
        scale: f64,
    ) -> GraphResult<Vec<(JsString, NodePatch)>> {
        let mut changes: Vec<(JsString, NodePatch)> = Vec::new();
        for id in nodes {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            let NodePatch(mut fields) = scale_node_changes(node, scale, id != root_id)?;
            let runs = fields
                .iter()
                .find_map(|f| match f {
                    NodeField::Styleruns(Slot::Value(runs)) => Some(runs.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            merge(
                &mut fields,
                scale_variable_binding_units(node, scale, &runs)?,
            );
            let own = n(&node.component_scale);
            let component_scale = if self.find_instance_ancestor(id).is_some() {
                own * scale
            } else {
                own
            };
            merge(
                &mut fields,
                vec![NodeField::Componentscale(Slot::Value(component_scale))],
            );
            match changes.iter_mut().find(|(k, _)| k == id) {
                Some(entry) => entry.1 = NodePatch(fields),
                None => changes.push((id.clone(), NodePatch(fields))),
            }
        }
        Ok(changes)
    }

    /// `rescaleNodeTree(graph, rootId, scale)` (tree.ts:78).
    pub fn rescale_node_tree(&mut self, root_id: &JsString, scale: f64) -> GraphResult<()> {
        assert_rescale_factor(scale)?;
        if !self.nodes.get(root_id).is_some_and(is_rescalable) {
            return Err("Error: rescale() is not supported on this node".into());
        }
        let nodes = self.rescale_subtree(root_id);
        for (id, changes) in self.rescale_node_tree_changes(&nodes, root_id, scale)? {
            self.update_node(&id, changes)?;
        }
        Ok(())
    }
}
