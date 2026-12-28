//! What a write also changes or refuses: page layout (`canvas-layout.ts`), grid values
//! (`grid-values.ts`), stroke lines (`strokes.ts`), generated frame sizes (`generated/index.ts`),
//! text caches (`text/picture.ts`), effect offsets (`effects.ts`) and stale bindings
//! (`bindings.ts`).

use super::defaults::FRAME_LAYOUT_DEFAULTS;
use super::fields::{PatchExt, get};
use super::values::{deep_eq, value_text};
use crate::types::{
    Effect, Field, GridTrack, GridTrackSizing, JsString, NodeField, NodePatch, SceneNode, Slot,
    Stroke, Vector,
};

fn type_is(node: &SceneNode, kind: &str) -> bool {
    node.type_.value().is_some_and(|t| t.as_str() == kind)
}

/// Whether `field` holds a value other than `undefined` that differs (`!==`) from `literal`.
fn set_and_differs(field: Option<&NodeField>, literal: &str) -> bool {
    let Some(field) = field else { return false };
    let text = value_text(field);
    match text.as_str() {
        r#"{"$undefined":true}"# => false,
        r#"{"$num":"-0"}"# => literal != "0",
        _ => text != literal,
    }
}

/// `pageLayoutOverrides(type, overrides)` (canvas-layout.ts:10).
pub fn page_layout_overrides(kind: &str, overrides: NodePatch) -> NodePatch {
    if kind != "CANVAS" {
        return overrides;
    }
    let mut kept = overrides;
    for (name, empty) in FRAME_LAYOUT_DEFAULTS {
        if set_and_differs(kept.field(name), empty) {
            kept.drop_key(name);
        }
    }
    kept
}

/// `finiteGeometry(changes)` (canvas-layout.ts:52).
pub fn finite_geometry(changes: NodePatch) -> NodePatch {
    let mut kept = changes;
    kept.0.retain(|field| match field {
        NodeField::X(Slot::Value(n))
        | NodeField::Y(Slot::Value(n))
        | NodeField::Width(Slot::Value(n))
        | NodeField::Height(Slot::Value(n)) => n.is_finite(),
        _ => true,
    });
    kept
}

/// `assertPageLayout(node, changes)` (canvas-layout.ts:69).
pub fn assert_page_layout(node: &SceneNode, changes: &NodePatch) -> Result<(), String> {
    if !type_is(node, "CANVAS") {
        return Ok(());
    }
    for (name, empty) in FRAME_LAYOUT_DEFAULTS {
        if set_and_differs(changes.field(name), empty) {
            let id = node.id.value().map(ToString::to_string).unwrap_or_default();
            return Err(format!(
                "CanvasLayoutError: A page cannot hold auto layout ({name} was set on {id}). Set auto layout on a frame inside the page."
            ));
        }
    }
    Ok(())
}

/// `safeTrack(track)`: `None` when the track can stay as it is (grid-values.ts:8).
fn safe_track(track: &GridTrack) -> Option<GridTrack> {
    let value = track.value;
    let finite = value.is_finite();
    let keep = match track.sizing {
        GridTrackSizing::Fr => finite && value > 0.0,
        GridTrackSizing::Fixed => finite && value >= 0.0,
        GridTrackSizing::Auto => finite && value == 0.0,
    };
    if keep {
        return None;
    }
    Some(match track.sizing {
        GridTrackSizing::Fr => GridTrack {
            sizing: GridTrackSizing::Fr,
            value: 1.0,
        },
        _ => GridTrack {
            sizing: GridTrackSizing::Auto,
            value: 0.0,
        },
    })
}

fn safe_tracks(tracks: &[GridTrack]) -> Option<Vec<GridTrack>> {
    let fixed: Vec<Option<GridTrack>> = tracks.iter().map(safe_track).collect();
    fixed.iter().any(Option::is_some).then(|| {
        tracks
            .iter()
            .zip(fixed)
            .map(|(track, fixed)| fixed.unwrap_or_else(|| track.clone()))
            .collect()
    })
}

fn unsafe_gap(gap: f64) -> bool {
    !(gap.is_finite() && gap >= 0.0)
}

/// `gridLayoutChanges(changes)` (grid-values.ts:32).
pub fn grid_layout_changes(changes: NodePatch) -> NodePatch {
    let mut fixed = Vec::new();
    for field in &changes.0 {
        match field {
            NodeField::Gridrowgap(Slot::Value(gap)) if unsafe_gap(*gap) => {
                fixed.push(NodeField::Gridrowgap(Slot::Value(0.0)));
            }
            NodeField::Gridcolumngap(Slot::Value(gap)) if unsafe_gap(*gap) => {
                fixed.push(NodeField::Gridcolumngap(Slot::Value(0.0)));
            }
            _ => {}
        }
    }
    if let Some(NodeField::Gridtemplaterows(Slot::Value(rows))) = changes.field("gridTemplateRows")
        && let Some(rows) = safe_tracks(rows)
    {
        fixed.push(NodeField::Gridtemplaterows(Slot::Value(rows)));
    }
    if let Some(NodeField::Gridtemplatecolumns(Slot::Value(columns))) =
        changes.field("gridTemplateColumns")
        && let Some(columns) = safe_tracks(columns)
    {
        fixed.push(NodeField::Gridtemplatecolumns(Slot::Value(columns)));
    }
    if fixed.is_empty() {
        return changes;
    }
    changes.spread(&NodePatch(fixed))
}

pub(crate) const STROKE_LINE_FIELDS: [&str; 5] = [
    "strokeWeight",
    "strokeAlign",
    "strokeCap",
    "strokeJoin",
    "dashPattern",
];

/// `strokeLine(first, key)` as the layer field it keeps; `None` when the stroke leaves it to the
/// layer.
pub(crate) fn stroke_line(stroke: &Stroke, field: &str) -> Option<NodeField> {
    Some(match field {
        "strokeWeight" => NodeField::Strokeweight(Slot::Value(stroke.weight)),
        "strokeAlign" => NodeField::Strokealign(Slot::Value(stroke.align)),
        "strokeCap" => NodeField::Strokecap(Slot::Value(*stroke.cap.value()?)),
        "strokeJoin" => NodeField::Strokejoin(Slot::Value(*stroke.join.value()?)),
        _ => NodeField::Dashpattern(Slot::Value(
            stroke.dash_pattern.value().cloned().unwrap_or_default(),
        )),
    })
}

/// Writes a layer line field into a stroke (`withStrokeLines`).
fn set_stroke_line(stroke: &mut Stroke, field: &NodeField) {
    match field {
        NodeField::Strokeweight(Slot::Value(v)) => stroke.weight = *v,
        NodeField::Strokealign(Slot::Value(v)) => stroke.align = *v,
        NodeField::Strokecap(Slot::Value(v)) => stroke.cap = Field::Value(*v),
        NodeField::Strokejoin(Slot::Value(v)) => stroke.join = Field::Value(*v),
        NodeField::Dashpattern(Slot::Value(v)) => stroke.dash_pattern = Field::Value(v.clone()),
        _ => {}
    }
}

fn strokes_field(strokes: Vec<Stroke>) -> NodeField {
    NodeField::Strokes(Slot::Value(strokes))
}

/// `strokeLineChanges(node, changes)` (strokes.ts:63).
pub fn stroke_line_changes(node: &SceneNode, changes: &NodePatch) -> NodePatch {
    let mut derived = NodePatch::default();
    if let Some(NodeField::Strokes(Slot::Value(strokes))) = changes.field("strokes") {
        let Some(first) = strokes.first() else {
            return derived;
        };
        for name in STROKE_LINE_FIELDS {
            let current = match changes.field(name) {
                Some(field) => Some(field.clone()),
                None => get(node, name),
            };
            let value = stroke_line(first, name).or_else(|| current.clone());
            if !deep_eq(current.as_ref(), value.as_ref())
                && let Some(value) = value
            {
                derived.put(value);
            }
        }
        let pick_cap = |patch: &NodePatch| match patch.field("strokeCap") {
            Some(NodeField::Strokecap(Slot::Value(cap))) => Some(*cap),
            _ => None,
        };
        let pick_join = |patch: &NodePatch| match patch.field("strokeJoin") {
            Some(NodeField::Strokejoin(Slot::Value(join))) => Some(*join),
            _ => None,
        };
        let cap = pick_cap(&derived)
            .or_else(|| pick_cap(changes))
            .or_else(|| node.stroke_cap.value().copied());
        let join = pick_join(&derived)
            .or_else(|| pick_join(changes))
            .or_else(|| node.stroke_join.value().copied());
        if strokes
            .iter()
            .any(|s| s.cap.value().is_none() || s.join.value().is_none())
        {
            let filled = strokes
                .iter()
                .map(|stroke| {
                    let mut next = stroke.clone();
                    if next.cap.value().is_none() {
                        next.cap = cap.map_or(Field::Undefined, Field::Value);
                    }
                    if next.join.value().is_none() {
                        next.join = join.map_or(Field::Undefined, Field::Value);
                    }
                    next
                })
                .collect();
            derived.put(strokes_field(filled));
        }
        return derived;
    }
    let Some(current) = node.strokes.value() else {
        return derived;
    };
    if current.is_empty() {
        return derived;
    }
    let values: Vec<&NodeField> = STROKE_LINE_FIELDS
        .iter()
        .filter_map(|name| changes.field(name))
        .filter(|field| !matches!(value_text(field).as_str(), r#"{"$undefined":true}"#))
        .collect();
    if values.is_empty() {
        return derived;
    }
    let strokes: Vec<Stroke> = current
        .iter()
        .map(|stroke| {
            let mut next = stroke.clone();
            for field in &values {
                set_stroke_line(&mut next, field);
            }
            next
        })
        .collect();
    let next = strokes_field(strokes);
    if !deep_eq(Some(&next), get(node, "strokes").as_ref()) {
        derived.put(next);
    }
    derived
}

/// `withStrokeLines(strokes, values)` (strokes.ts:37): each stroke with the line fields `lines`
/// holds.
pub fn with_stroke_lines(strokes: &[Stroke], lines: &NodePatch) -> Vec<Stroke> {
    strokes
        .iter()
        .map(|stroke| {
            let mut next = stroke.clone();
            for field in &lines.0 {
                set_stroke_line(&mut next, field);
            }
            next
        })
        .collect()
}

/// `changesMoreThanStrokeLines(node, changes)` (strokes.ts:103): whether the strokes `changes`
/// writes draw differently from the layer's own with only its line fields applied.
pub fn changes_more_than_stroke_lines(node: &SceneNode, changes: &NodePatch) -> bool {
    let Some(NodeField::Strokes(Slot::Value(next))) = changes.field("strokes") else {
        return false;
    };
    let current = node.strokes.value().map_or(&[][..], Vec::as_slice);
    if next.len() != current.len() {
        return true;
    }
    let lines = NodePatch(
        STROKE_LINE_FIELDS
            .iter()
            .filter_map(|name| changes.field(name))
            .filter(|field| !matches!(value_text(field).as_str(), r#"{"$undefined":true}"#))
            .cloned()
            .collect(),
    );
    let drawn = |strokes: &[Stroke]| -> NodeField {
        strokes_field(
            strokes
                .iter()
                .map(|stroke| {
                    let mut next = stroke.clone();
                    if next.cap.value().is_none() {
                        next.cap = node
                            .stroke_cap
                            .value()
                            .copied()
                            .map_or(Field::Undefined, Field::Value);
                    }
                    if next.join.value().is_none() {
                        next.join = node
                            .stroke_join
                            .value()
                            .copied()
                            .map_or(Field::Undefined, Field::Value);
                    }
                    if next.dash_pattern.value().is_none() {
                        next.dash_pattern = Field::Value(Vec::new());
                    }
                    next
                })
                .collect(),
        )
    };
    !deep_eq(
        Some(&drawn(&with_stroke_lines(current, &lines))),
        Some(&drawn(next)),
    )
}

/// `withGeneratedFrameSize(node, changes)` (generated/index.ts:55); only a shape with text sizes
/// anything (generated/shape-with-text.ts:111).
pub fn with_generated_frame_size(node: &SceneNode, changes: NodePatch) -> NodePatch {
    if !type_is(node, "SHAPE_WITH_TEXT") {
        return changes;
    }
    let size = |name: &str| match changes.field(name) {
        Some(NodeField::Width(Slot::Value(n)) | NodeField::Height(Slot::Value(n))) => Some(*n),
        _ => None,
    };
    let height = size("height");
    if size("width").is_none() && height.is_none() {
        return changes;
    }
    let sized = match height {
        Some(h) if node.height.value().is_none_or(|current| *current != h) => NodePatch(vec![
            NodeField::Shapeuserheight(Slot::Value(h)),
            NodeField::Shapetruncates(Slot::Value(true)),
        ]),
        _ => NodePatch::default(),
    };
    sized.spread(&changes)
}

pub(crate) const TEXT_SHAPING_FIELDS: [&str; 20] = [
    "text",
    "fontSize",
    "fontFamily",
    "fontWeight",
    "italic",
    "letterSpacing",
    "styleRuns",
    "fontVariations",
    "opticalSizeFromFontSize",
    "fontFeatures",
    "textParagraphs",
    "listSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "hangingList",
    "lineHeight",
    "textCase",
    "textDirection",
    "textAlignHorizontal",
    "textAlignVertical",
];
const TEXT_LAYOUT_FIELDS: [&str; 4] = ["width", "height", "textAutoResize", "maxLines"];

fn truthy_object(field: Option<NodeField>) -> bool {
    field.is_some_and(|f| !matches!(value_text(&f).as_str(), "null" | r#"{"$undefined":true}"#))
}

/// `textCacheInvalidationChanges(node, changes)` (text/picture.ts:25).
pub fn text_cache_invalidation_changes(node: &SceneNode, changes: &NodePatch) -> NodePatch {
    let mut invalidated = NodePatch::default();
    let picture_key = |key: &&str| {
        TEXT_SHAPING_FIELDS.contains(key)
            || matches!(*key, "textDecoration" | "fills" | "width" | "height")
    };
    let path_data = matches!(node.text_path_data, Field::Value(Some(_)));
    // Only text on a path asks whether anything else changed, and comparing takes the longest.
    let asked = |key: &str| {
        path_data || picture_key(&key) || TEXT_LAYOUT_FIELDS.contains(&key) || key == "textPathBox"
    };
    let keys: Vec<&str> = changes
        .0
        .iter()
        .filter(|field| asked(field.name()))
        .filter(|field| !deep_eq(get(node, field.name()).as_ref(), Some(field)))
        .map(NodeField::name)
        .collect();
    if matches!(node.text_picture, Field::Value(Some(_))) && keys.iter().any(picture_key) {
        invalidated.put(NodeField::Textpicture(Slot::Value(None)));
    }
    let glyphs = keys.iter().any(|k| TEXT_SHAPING_FIELDS.contains(k))
        || TEXT_LAYOUT_FIELDS.iter().any(|k| keys.contains(k));
    if glyphs && !changes.has("derivedLayout") {
        invalidated.put(NodeField::Derivedlayout(Slot::Value(None)));
    }
    if glyphs && !truthy_object(changes.field("derivedTextGlyphs").cloned()) {
        let only_box = path_data && keys.iter().all(|k| *k == "width" || *k == "height");
        let places_path =
            keys.contains(&"textPathBox") && truthy_object(changes.field("textPathBox").cloned());
        if matches!(node.derived_text_glyphs, Field::Value(Some(_))) && !only_box {
            invalidated.put(NodeField::Derivedtextglyphs(Slot::Value(None)));
        }
        if path_data && !only_box && !places_path {
            invalidated.put(NodeField::Textpathdata(Slot::Value(None)));
        }
    }
    invalidated
}

/// `normalizeEffects(effects)` on typed effects: a shadow or blur keeps a finite offset
/// (effects.ts:92).
pub fn normalize_effects(effects: &mut [Effect]) {
    for effect in effects {
        let Effect::ShadowEffect(shadow) = effect else {
            continue;
        };
        let fallback = match shadow.type_.as_str() {
            "DROP_SHADOW" | "INNER_SHADOW" => Vector { x: 0.0, y: 4.0 },
            _ => Vector { x: 0.0, y: 0.0 },
        };
        let Vector { x, y } = shadow.offset;
        shadow.offset = Vector {
            x: if x.is_finite() { x } else { fallback.x },
            y: if y.is_finite() { y } else { fallback.y },
        };
    }
}

/// `Number.parseInt(text, 10)`, NaN when no digit leads.
fn parse_int(text: &str) -> f64 {
    let trimmed = text.trim_start();
    let (sign, rest) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    sign * digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// `removeStaleBindings(node, field, changes)` (bindings.ts:5).
pub fn remove_stale_bindings(node: &mut SceneNode, list: &str, changes: &mut NodePatch) {
    let length = match list {
        "fills" => node.fills.value().map(Vec::len),
        _ => node.strokes.value().map(Vec::len),
    }
    .unwrap_or(0) as f64;
    let Field::Value(bound) = &mut node.bound_variables else {
        return;
    };
    let prefix = format!("{list}/");
    let before = bound.0.len();
    bound.0.retain(|(key, _)| {
        let key = key.to_string();
        if key == list {
            return false;
        }
        let Some(rest) = key.strip_prefix(&prefix) else {
            return true;
        };
        let index = parse_int(rest.split('/').next().unwrap_or(""));
        !(index.is_nan() || index < 0.0 || index >= length)
    });
    if bound.0.len() == before {
        return;
    }
    changes.put(NodeField::Boundvariables(Slot::Value(bound.clone())));
}

/// `slotPropertyId(node)` is set (slots/frames.ts:6).
pub fn has_slot_property(node: &SceneNode) -> bool {
    node.component_property_references
        .value()
        .is_some_and(|refs| refs.iter().any(|r| r.field.as_str() == "SLOT_CONTENT"))
}

/// `withPluginData(entries, PAIRDRAW_PLUGIN_DATA.variationStandIn, undefined)`
/// (plugin-data/field.ts:122).
pub fn without_variation_stand_in(node_patch: &mut NodePatch) {
    if let Some(NodeField::Plugindata(Slot::Value(entries))) =
        node_patch.0.iter_mut().find(|f| f.name() == "pluginData")
    {
        entries.retain(|entry| {
            let ours = entry.plugin_id == *"pairdraw" || entry.plugin_id == *"open-pencil";
            !(ours && entry.key == *"variationStandIn")
        });
    }
}

/// A string id field as text.
pub fn id_text(id: &JsString) -> String {
    id.to_string()
}
