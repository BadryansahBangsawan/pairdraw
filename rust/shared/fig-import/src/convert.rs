//! Port of `nodeChangeToProps` (`packages/fig/src/node-change/convert.ts`): a `.fig` record as
//! the props of a scene node, in the key order the original builds them.

use std::cmp::Ordering;

use ferrigura_jsmath::node::atan2;
use scene_graph::scene::coordinate::Placement;
use serde_json::{Map, Value, json};

use crate::js;
use crate::plugin_data_keep::js_trim;
use crate::prototype::Placements;
use crate::rec::{self, Res, chain, clamp, finite, get, gn, js_max, js_min, list, n, num, truthy};
use crate::{effects, guides, meta, path_text, plugin_data, prototype, text, variable};

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    get(v, key).and_then(Value::as_str)
}

/// `v.key ?? fallback`.
fn or(v: &Value, key: &str, fallback: Value) -> Value {
    gn(v, key).cloned().unwrap_or(fallback)
}

fn or_undefined(v: &Value, key: &str) -> Value {
    get(v, key).cloned().unwrap_or_else(js::undefined)
}

fn nan_of(v: Option<&Value>) -> f64 {
    v.and_then(num).unwrap_or(f64::NAN)
}

/// `Number(v)` for the scalars a record holds.
pub(crate) fn to_number(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        other => nan_of(other),
    }
}

fn guid_string(guid: &Value) -> Res<String> {
    fig_paint::guid_to_string(guid)
}

fn map_node_type(kind: Option<&str>) -> &'static str {
    match kind {
        Some("DOCUMENT") => "DOCUMENT",
        Some("VARIABLE") => "VARIABLE",
        Some("CANVAS") => "CANVAS",
        Some("FRAME") => "FRAME",
        Some("ROUNDED_RECTANGLE") => "ROUNDED_RECTANGLE",
        Some("ELLIPSE") => "ELLIPSE",
        Some("TEXT" | "TEXT_PATH") => "TEXT",
        Some("LINE") => "LINE",
        Some("STAR") => "STAR",
        Some("REGULAR_POLYGON") => "POLYGON",
        Some("VECTOR") => "VECTOR",
        Some("BOOLEAN_OPERATION") => "BOOLEAN_OPERATION",
        Some("GROUP") => "GROUP",
        Some("SECTION") => "SECTION",
        Some("COMPONENT" | "SYMBOL") => "COMPONENT",
        Some("COMPONENT_SET") => "COMPONENT_SET",
        Some("INSTANCE") => "INSTANCE",
        Some("CONNECTOR") => "CONNECTOR",
        Some("SHAPE_WITH_TEXT") => "SHAPE_WITH_TEXT",
        Some("STICKY") => "STICKY",
        Some("SLICE") => "SLICE",
        _ => "RECTANGLE",
    }
}

/// `isComponentSetRecord(nc)` (`convert.ts:1284`).
pub fn is_component_set_record(nc: &Value) -> bool {
    if map_node_type(s(nc, "type")) == "COMPONENT_SET" {
        return true;
    }
    list(get(nc, "componentPropDefs"))
        .iter()
        .any(|d| s(d, "type") == Some("VARIANT"))
        || plugin_data::node_type(nc).as_deref() == Some("COMPONENT_SET")
}

fn resolve_node_type(nc: &Value) -> &'static str {
    let node_type = map_node_type(s(nc, "type"));
    if plugin_data::node_type(nc).as_deref() == Some("SCRIPT") {
        return "SCRIPT";
    }
    if node_type == "FRAME" && is_component_set_record(nc) {
        return "COMPONENT_SET";
    }
    let stack = s(nc, "stackMode");
    if node_type == "FRAME"
        && get(nc, "resizeToFit") == Some(&Value::Bool(true))
        && (get(nc, "stackMode").is_none() || stack == Some("NONE"))
    {
        return "GROUP";
    }
    node_type
}

fn shared_style_type(nc: &Value) -> Value {
    match s(nc, "styleType") {
        Some(t @ ("FILL" | "TEXT" | "EFFECT" | "GRID")) => json!(t),
        _ => Value::Null,
    }
}

fn map_boolean_operation(nc: &Value) -> Value {
    if s(nc, "type") != Some("BOOLEAN_OPERATION") {
        return js::undefined();
    }
    match s(nc, "booleanOperation") {
        Some(op @ ("SUBTRACT" | "INTERSECT")) => json!(op),
        Some("EXCLUDE" | "XOR") => json!("EXCLUDE"),
        _ => json!("UNION"),
    }
}

fn map_stack_mode(mode: Option<&str>) -> &'static str {
    match mode {
        Some("HORIZONTAL") => "HORIZONTAL",
        Some("VERTICAL") => "VERTICAL",
        Some("GRID") => "GRID",
        _ => "NONE",
    }
}

fn map_stack_sizing(sizing: Option<&str>) -> &'static str {
    match sizing {
        Some("RESIZE_TO_FIT" | "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE") => "HUG",
        _ => "FIXED",
    }
}

fn map_stack_justify(justify: Option<&str>) -> &'static str {
    match justify {
        Some("CENTER") => "CENTER",
        Some("MAX") => "MAX",
        Some("SPACE_BETWEEN" | "SPACE_EVENLY") => "SPACE_BETWEEN",
        _ => "MIN",
    }
}

fn map_stack_counter_align(align: Option<&str>) -> &'static str {
    match align {
        Some("CENTER") => "CENTER",
        Some("MAX") => "MAX",
        Some("STRETCH") => "STRETCH",
        Some("BASELINE") => "BASELINE",
        _ => "MIN",
    }
}

fn map_align_self(align: Option<&str>) -> &'static str {
    match align {
        Some("MIN") => "MIN",
        Some("CENTER") => "CENTER",
        Some("MAX") => "MAX",
        Some("STRETCH") => "STRETCH",
        Some("BASELINE") => "BASELINE",
        _ => "AUTO",
    }
}

fn map_constraint(c: Option<&str>) -> &'static str {
    match c {
        Some("CENTER") => "CENTER",
        Some("MAX") => "MAX",
        Some("STRETCH") => "STRETCH",
        Some("SCALE") => "SCALE",
        _ => "MIN",
    }
}

/// `mapGridChildAlign(value)`.
pub fn map_grid_child_align(value: &Value) -> &'static str {
    const ALIGNS: [&str; 4] = ["AUTO", "MIN", "CENTER", "MAX"];
    if let Some(name) = value.as_str() {
        return ALIGNS
            .iter()
            .find(|a| **a == name)
            .copied()
            .unwrap_or("AUTO");
    }
    match num(value) {
        Some(i) if i >= 0.0 && i == i.trunc() && (i as usize) < ALIGNS.len() => ALIGNS[i as usize],
        _ => "AUTO",
    }
}

// ---- grid ---------------------------------------------------------------------------------

fn utf16_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `orderedGridTracks(map)`: the entries with an id, in position order.
fn ordered_grid_tracks(map: Option<&Value>) -> Vec<&Value> {
    let entries = map.and_then(|m| gn(m, "entries"));
    let mut out: Vec<&Value> = Vec::new();
    for entry in list(entries)
        .iter()
        .filter(|e| get(e, "id").is_some_and(truthy))
    {
        let key = gn(entry, "position").and_then(Value::as_str).unwrap_or("");
        let at = out.iter().position(|o| {
            let other = gn(o, "position").and_then(Value::as_str).unwrap_or("");
            utf16_cmp(key, other) == Ordering::Less
        });
        out.insert(at.unwrap_or(out.len()), entry);
    }
    out
}

/// `gridPositionFromAnchors(child, parent)`: where a grid child sits, from the track GUIDs its
/// record anchors it to; `None` outside a grid or when an anchor names no track.
pub fn grid_position_from_anchors(child: &Value, parent: &Value) -> Res<Option<Value>> {
    if get(parent, "stackMode").and_then(Value::as_str) != Some("GRID") {
        return Ok(None);
    }
    let find = |tracks: Vec<&Value>, anchor: Option<&Value>| -> Res<Option<usize>> {
        for (index, track) in tracks.iter().enumerate() {
            if let Some(anchor) = anchor.filter(|a| truthy(a))
                && guid_string(get(track, "id").unwrap_or(&Value::Null))? == guid_string(anchor)?
            {
                return Ok(Some(index));
            }
        }
        Ok(None)
    };
    let row = find(
        ordered_grid_tracks(get(parent, "gridRows")),
        get(child, "gridRowAnchor"),
    )?;
    let column = find(
        ordered_grid_tracks(get(parent, "gridColumns")),
        get(child, "gridColumnAnchor"),
    )?;
    let (Some(row), Some(column)) = (row, column) else {
        return Ok(None);
    };
    let span = |key: &str| clamp_min_one(gn(child, key));
    Ok(Some(json!({
        "row": row, "column": column, "rowSpan": span("gridRowSpan"), "columnSpan": span("gridColumnSpan"),
    })))
}

/// `Math.max(1, value ?? 1)`.
fn clamp_min_one(value: Option<&Value>) -> Value {
    n(js_max(1.0, value.map_or(1.0, |v| to_number(Some(v)))))
}

fn convert_grid_track(id: &Value, sizing: Option<&Value>) -> Res<Value> {
    let want = guid_string(id)?;
    let mut found = None;
    for entry in list(sizing.and_then(|m| gn(m, "entries"))) {
        if let Some(entry_id) = get(entry, "id").filter(|g| truthy(g))
            && guid_string(entry_id)? == want
        {
            found = Some(entry);
            break;
        }
    }
    let size = found
        .and_then(|f| gn(f, "trackSize"))
        .and_then(|t| gn(t, "maxSizing").or_else(|| gn(t, "minSizing")));
    let value = |fallback: f64| {
        size.and_then(|s| gn(s, "value"))
            .cloned()
            .unwrap_or_else(|| n(fallback))
    };
    Ok(
        match size.and_then(|s| s.get("type")).and_then(Value::as_str) {
            Some("FLEX") => json!({ "sizing": "FR", "value": value(1.0) }),
            Some("HUG") => json!({ "sizing": "AUTO", "value": value(0.0) }),
            _ => json!({ "sizing": "FIXED", "value": value(0.0) }),
        },
    )
}

/// `safeTrack(track)` of `grid-values.ts`.
fn safe_track(track: Value) -> Value {
    let value = nan_of(get(&track, "value"));
    let finite = value.is_finite();
    match s(&track, "sizing") {
        Some("FR") if finite && value > 0.0 => track,
        Some("FR") => json!({ "sizing": "FR", "value": 1 }),
        Some("FIXED") if finite && value >= 0.0 => track,
        Some("AUTO") if finite && value == 0.0 => track,
        _ => json!({ "sizing": "AUTO", "value": 0 }),
    }
}

fn safe_gap(gap: &Value) -> Value {
    let value = nan_of(Some(gap));
    if value.is_finite() && value >= 0.0 {
        gap.clone()
    } else {
        json!(0)
    }
}

fn convert_grid_layout(nc: &Value) -> Res<Vec<(&'static str, Value)>> {
    if s(nc, "stackMode") != Some("GRID") {
        return Ok(Vec::new());
    }
    let mut rows = Vec::new();
    for track in ordered_grid_tracks(get(nc, "gridRows")) {
        rows.push(safe_track(convert_grid_track(
            &or_undefined(track, "id"),
            get(nc, "gridRowsSizing"),
        )?));
    }
    let mut columns = Vec::new();
    for track in ordered_grid_tracks(get(nc, "gridColumns")) {
        columns.push(safe_track(convert_grid_track(
            &or_undefined(track, "id"),
            get(nc, "gridColumnsSizing"),
        )?));
    }
    Ok(vec![
        ("gridTemplateRows", Value::Array(rows)),
        ("gridTemplateColumns", Value::Array(columns)),
        ("gridRowGap", safe_gap(&or(nc, "gridRowGap", json!(0)))),
        (
            "gridColumnGap",
            safe_gap(&or(nc, "gridColumnGap", json!(0))),
        ),
    ])
}

// ---- transform ----------------------------------------------------------------------------

struct Transform {
    x: f64,
    y: f64,
    width: Value,
    height: Value,
    rotation: f64,
    flip_x: bool,
}

fn figma_transform(nc: &Value) -> Transform {
    let width = or(nc, "size", Value::Null);
    let width_v = gn(&width, "x").cloned().unwrap_or_else(|| json!(100));
    let height_v = gn(&width, "y").cloned().unwrap_or_else(|| json!(100));
    let transform = gn(nc, "transform");
    let mut x = nan_of(transform.and_then(|t| gn(t, "m02")).or(Some(&json!(0))));
    let mut y = nan_of(transform.and_then(|t| gn(t, "m12")).or(Some(&json!(0))));
    let mut rotation = 0.0;
    let mut flip_x = false;
    let kind = map_node_type(s(nc, "type"));
    if let Some(t) = transform.filter(|t| truthy(t))
        && kind != "DOCUMENT"
        && kind != "VARIABLE"
    {
        let m = |k: &str| to_number(get(t, k));
        let det = m("m00") * m("m11") - m("m01") * m("m10");
        if det < 0.0 {
            flip_x = true;
        }
        rotation = atan2(m("m10"), if flip_x { m("m11") } else { m("m00") })
            * (180.0 / std::f64::consts::PI);
        let placed = Placement {
            rotation: if rotation != 0.0 && !rotation.is_nan() {
                rotation
            } else {
                0.0
            },
            flip_x,
            flip_y: false,
            width: nan_of(Some(&width_v)),
            height: nan_of(Some(&height_v)),
            line: kind == "LINE",
        }
        .local_matrix(0.0, 0.0);
        x = m("m02") - placed[2];
        y = m("m12") - placed[5];
    }
    Transform {
        x,
        y,
        width: width_v,
        height: height_v,
        rotation,
        flip_x,
    }
}

fn put_transform(props: &mut Map<String, Value>, t: &Transform) {
    props.insert("x".into(), n(t.x));
    props.insert("y".into(), n(t.y));
    props.insert("width".into(), t.width.clone());
    props.insert("height".into(), t.height.clone());
    props.insert("rotation".into(), n(t.rotation));
    props.insert("flipX".into(), json!(t.flip_x));
    props.insert("flipY".into(), json!(false));
}

// ---- text ---------------------------------------------------------------------------------

fn pixel_length(v: &Value) -> Value {
    json!({ "value": v, "unit": "PIXELS" })
}

fn range_sets_line_height(nc: &Value, start: Option<&Value>, end: Option<&Value>) -> bool {
    let text_data = gn(nc, "textData");
    let ids: Vec<f64> = list(text_data.and_then(|t| gn(t, "styleOverrideTable")))
        .iter()
        .filter(|style| get(style, "lineHeight").is_some_and(truthy))
        .map(|style| nan_of(get(style, "styleID")))
        .collect();
    let all = list(text_data.and_then(|t| gn(t, "characterStyleIDs")));
    let len = all.len() as f64;
    let relative = |v: Option<&Value>, default: f64| -> f64 {
        let Some(v) = v else { return default };
        let x = nan_of(Some(v));
        let x = if x.is_nan() { 0.0 } else { x.trunc() };
        if x < 0.0 {
            js_max(len + x, 0.0)
        } else {
            js_min(x, len)
        }
    };
    let from = relative(start, 0.0) as usize;
    let to = relative(end, len) as usize;
    all.iter().take(to).skip(from).any(|id| {
        let id = nan_of(Some(id));
        id != 0.0 && ids.iter().any(|i| *i == id || (i.is_nan() && id.is_nan()))
    })
}

fn imported_text_line_height(nc: &Value) -> Res<Value> {
    let Some(line_height) = get(nc, "lineHeight").filter(|l| truthy(l)) else {
        return Ok(Value::Null);
    };
    if text::is_figma_auto_line_height(Some(line_height.clone()))? {
        return Ok(Value::Null);
    }
    let first = chain(Some(nc), &["derivedTextData", "baselines"])
        .and_then(|b| b.as_array())
        .and_then(|b| b.first());
    if s(line_height, "units") == Some("PIXELS")
        && let Some(first) = first
    {
        let height = nan_of(get(first, "lineHeight"));
        if height.is_finite()
            && height < nan_of(get(line_height, "value"))
            && !range_sets_line_height(nc, get(first, "firstCharacter"), get(first, "endCharacter"))
        {
            return Ok(pixel_length(&n(height)));
        }
    }
    text::convert_line_height(Some(line_height.clone()))
}

fn saved_lines_height(nc: &Value) -> Res<Value> {
    let baselines = list(chain(Some(nc), &["derivedTextData", "baselines"]));
    if baselines.is_empty() {
        return Ok(Value::Null);
    }
    let mut tops = Vec::new();
    for line in baselines {
        let top = match gn(line, "lineY") {
            Some(y) => nan_of(Some(y)),
            None => {
                let position = get(line, "position").filter(|p| !p.is_null());
                let Some(position) = position else {
                    return Err(
                        "TypeError: Cannot read properties of undefined (reading 'y')".to_owned(),
                    );
                };
                nan_of(get(position, "y")) - nan_of(get(line, "lineAscent"))
            }
        };
        tops.push(top);
    }
    let mut max = f64::NEG_INFINITY;
    let mut min = f64::INFINITY;
    for (line, top) in baselines.iter().zip(&tops) {
        max = js_max(max, top + nan_of(get(line, "lineHeight")));
        min = js_min(min, *top);
    }
    Ok(n(max - min))
}

fn derived_layout_size(nc: &Value) -> Value {
    match chain(Some(nc), &["derivedTextData", "layoutSize"]) {
        Some(size) if truthy(size) => {
            json!({ "width": or_undefined(size, "x"), "height": or_undefined(size, "y") })
        }
        _ => Value::Null,
    }
}

/// What `saved_face` reads of the node change: only `derivedTextData.fontMetaData`.
/// Copying the whole record per text node made large instance trees quadratic.
fn face_source(nc: &Value) -> Value {
    let mut slim = Map::new();
    match nc.get("derivedTextData") {
        Some(Value::Object(data))
            if !["$undefined", "$bytes", "$buffer"]
                .iter()
                .any(|marker| data.contains_key(*marker)) =>
        {
            let mut kept = Map::new();
            if let Some(meta) = data.get("fontMetaData") {
                kept.insert("fontMetaData".to_owned(), meta.clone());
            }
            slim.insert("derivedTextData".to_owned(), Value::Object(kept));
        }
        Some(other) => {
            slim.insert("derivedTextData".to_owned(), other.clone());
        }
        None => {}
    }
    Value::Object(slim)
}

fn put_text_props(props: &mut Map<String, Value>, nc: &Value, blobs: &Value) -> Res<()> {
    let colors = Value::Null;
    let font_name = get(nc, "fontName").filter(|f| truthy(f));
    let face = match font_name {
        Some(font) => fig_font::saved_face(face_source(nc), font.clone())?,
        None => json!({ "fontWeight": 400, "italic": false }),
    };
    let characters = chain(Some(nc), &["textData", "characters"])
        .cloned()
        .unwrap_or_else(|| json!(""));
    props.insert("text".into(), characters.clone());
    props.insert("fontSize".into(), or(nc, "fontSize", json!(14)));
    props.insert(
        "fontFamily".into(),
        font_name
            .and_then(|f| gn(f, "family"))
            .cloned()
            .unwrap_or_else(|| json!("Inter")),
    );
    props.insert(
        "fontWeight".into(),
        face.get("fontWeight")
            .cloned()
            .unwrap_or_else(js::undefined),
    );
    props.insert(
        "italic".into(),
        face.get("italic").cloned().unwrap_or_else(js::undefined),
    );
    props.insert(
        "fontStyle".into(),
        font_name
            .and_then(|f| get(f, "style"))
            .filter(|v| truthy(v))
            .cloned()
            .unwrap_or(Value::Null),
    );
    props.insert(
        "textAlignHorizontal".into(),
        or(nc, "textAlignHorizontal", json!("LEFT")),
    );
    props.insert(
        "textAlignVertical".into(),
        or(nc, "textAlignVertical", json!("TOP")),
    );
    props.insert(
        "textAutoResize".into(),
        or(nc, "textAutoResize", json!("NONE")),
    );
    props.insert("textCase".into(), or(nc, "textCase", json!("ORIGINAL")));
    props.insert(
        "textDecoration".into(),
        json!(text::map_text_decoration(
            s(nc, "textDecoration").map(str::to_owned)
        )?),
    );
    props.insert(
        "textDecorationStyle".into(),
        or(nc, "textDecorationStyle", json!("SOLID")),
    );
    props.insert(
        "textDecorationThickness".into(),
        gn(nc, "textDecorationThickness")
            .and_then(|t| gn(t, "value"))
            .cloned()
            .unwrap_or(Value::Null),
    );
    props.insert(
        "textDecorationFills".into(),
        Value::Array(fig_paint::convert_fills_with(
            or_undefined(nc, "textDecorationFillPaints"),
            colors.clone(),
        )?),
    );
    props.insert(
        "textDecorationSkipInk".into(),
        or(nc, "textDecorationSkipInk", json!(true)),
    );
    props.insert(
        "textUnderlineOffset".into(),
        gn(nc, "textUnderlineOffset")
            .and_then(|t| gn(t, "value"))
            .cloned()
            .unwrap_or(Value::Null),
    );
    props.insert("leadingTrim".into(), or(nc, "leadingTrim", json!("NONE")));
    props.insert("lineHeight".into(), imported_text_line_height(nc)?);
    props.insert(
        "letterSpacing".into(),
        text::convert_letter_spacing(get(nc, "letterSpacing").cloned())?,
    );
    props.insert("maxLines".into(), or(nc, "maxLines", Value::Null));
    let text_data = gn(nc, "textData");
    props.insert(
        "textParagraphs".into(),
        Value::Array(text::import_paragraph_styles(
            text_data.and_then(|t| get(t, "lines")).cloned(),
            text_data
                .and_then(|t| get(t, "styleOverrideTable"))
                .cloned()
                .unwrap_or_else(js::undefined),
        )?),
    );
    props.insert("listSpacing".into(), or(nc, "listSpacing", json!(0)));
    props.insert(
        "paragraphSpacing".into(),
        or(nc, "paragraphSpacing", json!(0)),
    );
    props.insert(
        "paragraphIndent".into(),
        or(nc, "paragraphIndent", json!(0)),
    );
    props.insert("hangingList".into(), or(nc, "hangingList", json!(false)));
    props.insert(
        "styleRuns".into(),
        fig_style_runs::import_style_runs(nc, &colors)?,
    );
    props.insert(
        "fontVariations".into(),
        Value::Array(fig_font::convert_font_variations(nc.clone())?),
    );
    props.insert(
        "opticalSizeFromFontSize".into(),
        json!(get(nc, "detachOpticalSizeFromFontSize") != Some(&Value::Bool(true))),
    );
    props.insert(
        "fontFeatures".into(),
        Value::Array(fig_font::convert_font_features(nc.clone())?),
    );
    props.insert(
        "textTruncation".into(),
        json!(if s(nc, "textTruncation") == Some("ENDING") {
            "ENDING"
        } else {
            "DISABLED"
        }),
    );
    props.insert(
        "textDirection".into(),
        json!(plugin_data::text_direction(nc).unwrap_or_else(|| "AUTO".into())),
    );
    props.insert("derivedLayout".into(), derived_layout_size(nc));
    let sizes_to_lines = matches!(s(nc, "textAutoResize"), Some("HEIGHT" | "WIDTH_AND_HEIGHT"));
    props.insert(
        "derivedTextHeight".into(),
        if sizes_to_lines {
            Value::Null
        } else {
            saved_lines_height(nc)?
        },
    );
    props.insert(
        "derivedTextGlyphs".into(),
        Value::Array(crate::derived_text::convert_glyphs_ref(
            or_undefined(nc, "derivedTextData"),
            blobs,
            characters,
        )?),
    );
    Ok(())
}

const SHAPE_WITH_TEXT_TYPES: [&str; 30] = [
    "SQUARE",
    "ELLIPSE",
    "DIAMOND",
    "TRIANGLE_UP",
    "TRIANGLE_DOWN",
    "ROUNDED_RECTANGLE",
    "PARALLELOGRAM_RIGHT",
    "PARALLELOGRAM_LEFT",
    "ENG_DATABASE",
    "ENG_QUEUE",
    "ENG_FILE",
    "ENG_FOLDER",
    "TRAPEZOID",
    "PREDEFINED_PROCESS",
    "SHIELD",
    "DOCUMENT_SINGLE",
    "DOCUMENT_MULTIPLE",
    "MANUAL_INPUT",
    "HEXAGON",
    "CHEVRON",
    "PENTAGON",
    "OCTAGON",
    "STAR",
    "PLUS",
    "ARROW_LEFT",
    "ARROW_RIGHT",
    "SUMMING_JUNCTION",
    "OR",
    "SPEECH_BUBBLE",
    "INTERNAL_STORAGE",
];

fn put_shape_with_text(props: &mut Map<String, Value>, nc: &Value) {
    if s(nc, "type") != Some("SHAPE_WITH_TEXT") {
        return;
    }
    let kind = s(nc, "shapeWithTextType")
        .filter(|k| SHAPE_WITH_TEXT_TYPES.contains(k))
        .unwrap_or("SQUARE");
    let size = get(nc, "shapeUserHeight")
        .and_then(num)
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(0.0);
    props.insert("shapeWithTextType".into(), json!(kind));
    props.insert("shapeUserHeight".into(), n(size));
    props.insert(
        "shapeTruncates".into(),
        json!(get(nc, "shapeTruncates") == Some(&Value::Bool(true))),
    );
}

// ---- layout -------------------------------------------------------------------------------

fn put_layout_props(props: &mut Map<String, Value>, nc: &Value, transform: &Transform) -> Res<()> {
    let layout_mode = map_stack_mode(s(nc, "stackMode"));
    let primary_sizing = if get(nc, "stackPrimarySizing").is_none()
        && (layout_mode == "HORIZONTAL" || layout_mode == "VERTICAL")
    {
        "HUG"
    } else {
        map_stack_sizing(s(nc, "stackPrimarySizing"))
    };
    let counter_sizing = map_stack_sizing(s(nc, "stackCounterSizing"));
    let has_hug = primary_sizing == "HUG" || counter_sizing == "HUG";
    let visible = |key: &str| {
        list(get(nc, key))
            .iter()
            .any(|p| get(p, "visible") != Some(&Value::Bool(false)))
    };
    let derived =
        (layout_mode != "NONE" && has_hug && (visible("fillPaints") || visible("strokePaints")))
            .then(|| {
                json!({
                    "x": n(transform.x), "y": n(transform.y),
                    "width": transform.width.clone(), "height": transform.height.clone(),
                })
            });
    props.insert("layoutMode".into(), json!(layout_mode));
    if let Some(v) = get(nc, "gridChildHorizontalAlign") {
        props.insert(
            "gridChildHorizontalAlign".into(),
            json!(map_grid_child_align(v)),
        );
    }
    if let Some(v) = get(nc, "gridChildVerticalAlign") {
        props.insert(
            "gridChildVerticalAlign".into(),
            json!(map_grid_child_align(v)),
        );
    }
    props.insert("itemSpacing".into(), or(nc, "stackSpacing", json!(0)));
    let base = or(nc, "stackPadding", json!(0));
    let pad = |key: &str| gn(nc, key).cloned().unwrap_or_else(|| base.clone());
    props.insert("paddingTop".into(), pad("stackVerticalPadding"));
    props.insert("paddingBottom".into(), pad("stackPaddingBottom"));
    props.insert("paddingLeft".into(), pad("stackHorizontalPadding"));
    props.insert("paddingRight".into(), pad("stackPaddingRight"));
    props.insert("primaryAxisSizing".into(), json!(primary_sizing));
    props.insert("counterAxisSizing".into(), json!(counter_sizing));
    let justify = gn(nc, "stackPrimaryAlignItems")
        .or_else(|| gn(nc, "stackJustify"))
        .and_then(Value::as_str);
    let mut align = map_stack_justify(justify).to_owned();
    if align == "SPACE_BETWEEN"
        && let Some(stored) = plugin_data::primary_axis_align(nc)
    {
        align = stored;
    }
    props.insert("primaryAxisAlign".into(), json!(align));
    let counter = gn(nc, "stackCounterAlignItems")
        .or_else(|| gn(nc, "stackCounterAlign"))
        .and_then(Value::as_str);
    props.insert(
        "counterAxisAlign".into(),
        json!(map_stack_counter_align(counter)),
    );
    for (key, value) in convert_grid_layout(nc)? {
        props.insert(key.into(), value);
    }
    props.insert(
        "layoutWrap".into(),
        json!(if s(nc, "stackWrap") == Some("WRAP") {
            "WRAP"
        } else {
            "NO_WRAP"
        }),
    );
    props.insert(
        "counterAxisSpacing".into(),
        or(nc, "stackCounterSpacing", json!(0)),
    );
    props.insert(
        "layoutPositioning".into(),
        json!(if s(nc, "stackPositioning") == Some("ABSOLUTE") {
            "ABSOLUTE"
        } else {
            "AUTO"
        }),
    );
    props.insert(
        "layoutGrow".into(),
        or(nc, "stackChildPrimaryGrow", json!(0)),
    );
    props.insert(
        "layoutAlignSelf".into(),
        json!(map_align_self(s(nc, "stackChildAlignSelf"))),
    );
    props.insert(
        "counterAxisAlignContent".into(),
        json!(
            if s(nc, "stackCounterAlignContent") == Some("SPACE_BETWEEN") {
                "SPACE_BETWEEN"
            } else {
                "AUTO"
            }
        ),
    );
    props.insert(
        "itemReverseZIndex".into(),
        or(nc, "stackReverseZIndex", json!(false)),
    );
    props.insert(
        "strokesIncludedInLayout".into(),
        or(nc, "strokesIncludedInLayout", json!(false)),
    );
    props.insert(
        "layoutDirection".into(),
        json!(plugin_data::layout_direction(nc).unwrap_or_else(|| "AUTO".into())),
    );
    if let Some(derived) = derived {
        props.insert("derivedLayout".into(), derived);
    }
    Ok(())
}

// ---- vector -------------------------------------------------------------------------------

fn text_path_data(nc: &Value, blobs: &Value) -> Option<Value> {
    if s(nc, "type") != Some("TEXT_PATH") {
        return None;
    }
    let vector_data = gn(nc, "vectorData");
    let index = vector_data
        .and_then(|v| get(v, "vectorNetworkBlob"))
        .filter(|v| num(v).is_some())?;
    let size = vector_data
        .and_then(|v| get(v, "normalizedSize"))
        .filter(|v| truthy(v))?;
    if nan_of(get(size, "x")) <= 0.0 || nan_of(get(size, "y")) <= 0.0 {
        return None;
    }
    let i = num(index)?;
    let blob = (i >= 0.0 && i == i.trunc())
        .then(|| blobs.as_array().and_then(|b| b.get(i as usize)))
        .flatten()
        .cloned()
        .unwrap_or_else(js::undefined);
    let start = gn(nc, "textPathStart");
    let network = fig_vector::decode_vector_network_blob(
        blob.clone(),
        vector_data
            .and_then(|v| get(v, "styleOverrideTable"))
            .cloned(),
    )
    .ok()?;
    let segment = fig_vector::text_path_start_segment(blob).ok()?;
    Some(json!({
        "network": network,
        "normalizedSize": { "x": or_undefined(size, "x"), "y": or_undefined(size, "y") },
        "tValue": start.and_then(|t| gn(t, "tValue")).cloned().unwrap_or(json!(0)),
        "forward": start.and_then(|t| gn(t, "forward")).cloned().unwrap_or(json!(true)),
        "startSegment": n(segment),
    }))
}

fn put_vector_props(props: &mut Map<String, Value>, nc: &Value, blobs: &Value) -> Res<()> {
    let network = fig_vector::resolve_vector_network_ref(nc, blobs)?;
    let join = gn(nc, "strokeJoin").cloned().or_else(|| {
        network
            .as_ref()
            .and_then(|n| get(n, "vertices"))
            .and_then(Value::as_array)
            .and_then(|vs| vs.iter().find(|v| get(v, "strokeJoin").is_some_and(truthy)))
            .and_then(|v| gn(v, "strokeJoin").cloned())
    });
    let join = join.unwrap_or_else(|| json!("MITER"));
    let override_fills =
        fig_vector::resolve_vector_style_override_fills_with(nc.clone(), Value::Null)?;
    let fill = fig_vector::resolve_geometry_paths_ref(
        or_undefined(nc, "fillGeometry"),
        blobs,
        override_fills,
    )?;
    let fill_geometry =
        fig_vector::align_geometry_winding_rules(Value::Array(fill), network.clone())?;
    props.insert("vectorNetwork".into(), network.unwrap_or(Value::Null));
    props.insert("fillGeometry".into(), fill_geometry);
    props.insert(
        "strokeGeometry".into(),
        Value::Array(fig_vector::resolve_geometry_paths_ref(
            or_undefined(nc, "strokeGeometry"),
            blobs,
            js::undefined(),
        )?),
    );
    props.insert(
        "arcData".into(),
        match get(nc, "arcData").filter(|a| truthy(a)) {
            None => Value::Null,
            Some(arc) => json!({
                "startingAngle": or(arc, "startingAngle", json!(0)),
                "endingAngle": or(arc, "endingAngle", n(2.0 * std::f64::consts::PI)),
                "innerRadius": or(arc, "innerRadius", json!(0)),
            }),
        },
    );
    props.insert("strokeCap".into(), or(nc, "strokeCap", json!("NONE")));
    props.insert("strokeJoin".into(), join);
    props.insert("dashPattern".into(), or(nc, "dashPattern", json!([])));
    props.insert(
        "borderTopWeight".into(),
        or(nc, "borderTopWeight", json!(0)),
    );
    props.insert(
        "borderRightWeight".into(),
        or(nc, "borderRightWeight", json!(0)),
    );
    props.insert(
        "borderBottomWeight".into(),
        or(nc, "borderBottomWeight", json!(0)),
    );
    props.insert(
        "borderLeftWeight".into(),
        or(nc, "borderLeftWeight", json!(0)),
    );
    props.insert(
        "independentStrokeWeights".into(),
        or(nc, "borderStrokeWeightsIndependent", json!(false)),
    );
    props.insert("strokeMiterLimit".into(), or(nc, "miterLimit", json!(4)));
    Ok(())
}

// ---- size limits --------------------------------------------------------------------------

fn size_dimension(size: Option<&Value>, axis: &str, min: bool) -> Value {
    let value = size
        .and_then(|s| gn(s, "value"))
        .and_then(|v| gn(v, axis))
        .and_then(num);
    match value {
        Some(v) if v.is_finite() && (if min { v > 0.0 } else { v >= 0.0 }) => n(v),
        _ => Value::Null,
    }
}

fn target_aspect_ratio(nc: &Value) -> Value {
    let Some(value) = gn(nc, "targetAspectRatio")
        .and_then(|t| get(t, "value"))
        .filter(|v| truthy(v))
    else {
        return Value::Null;
    };
    if !finite(get(value, "x")) || !finite(get(value, "y")) {
        return Value::Null;
    }
    json!({ "x": or_undefined(value, "x"), "y": or_undefined(value, "y") })
}

// ---- variables ----------------------------------------------------------------------------

fn extract_variable_modes(nc: &Value) -> Res<Value> {
    let mut modes = Map::new();
    for entry in list(gn(nc, "variableModeBySetMap").and_then(|m| gn(m, "entries"))) {
        let collection = chain(Some(entry), &["variableSetID", "guid"]).filter(|g| truthy(g));
        let mode = get(entry, "variableModeID").filter(|g| truthy(g));
        let (Some(collection), Some(mode)) = (collection, mode) else {
            continue;
        };
        modes.insert(guid_string(collection)?, json!(guid_string(mode)?));
    }
    Ok(Value::Object(rec::js_key_order(modes)))
}

const NUMERIC_FIELDS: [&str; 34] = [
    "opacity",
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "x",
    "y",
    "rotation",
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
    "fontWeight",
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

fn indexed_target(field: &str, prefix: &str, names: &[&str]) -> bool {
    let Some(rest) = field.strip_prefix(prefix) else {
        return false;
    };
    let Some((digits, tail)) = rest.split_once('/') else {
        return false;
    };
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && names.contains(&tail)
}

fn is_numeric_binding_field(field: &str) -> bool {
    NUMERIC_FIELDS.contains(&field)
        || indexed_target(
            field,
            "effects/",
            &["radius", "spread", "offsetX", "offsetY"],
        )
        || indexed_target(
            field,
            "layoutGrids/",
            &["count", "gutterSize", "offset", "sectionSize"],
        )
}

fn source_variable_binding_scales(nc: &Value) -> Res<Value> {
    let mut scales = Map::new();
    for entry in variable::variable_consumption_entries(nc.clone())? {
        let Some(binding) = variable::resolve_variable_consumption_entry(entry)? else {
            continue;
        };
        let field = s(&binding, "field").unwrap_or_default();
        if is_numeric_binding_field(field) {
            let unit = if field == "opacity" { 0.01 } else { 1.0 };
            scales.insert(
                field.to_owned(),
                n(nan_of(get(&binding, "multiplier")) * unit),
            );
        }
    }
    Ok(Value::Object(rec::js_key_order(scales)))
}

// ---- components ---------------------------------------------------------------------------

fn prop_type(kind: Option<&str>) -> &'static str {
    match kind.unwrap_or("") {
        "TEXT" => "TEXT",
        "BOOL" | "BOOLEAN" => "BOOLEAN",
        "INSTANCE_SWAP" => "INSTANCE_SWAP",
        "SLOT" => "SLOT",
        _ => "VARIANT",
    }
}

fn component_prop_value_to_string(value: Option<&Value>) -> Res<String> {
    let Some(value) = value.filter(|v| v.is_object() && truthy(v)) else {
        return Ok(String::new());
    };
    if let Some(b) = get(value, "boolValue").and_then(Value::as_bool) {
        return Ok(b.to_string());
    }
    match get(value, "textValue") {
        Some(Value::String(t)) => return Ok(t.clone()),
        Some(t) if t.is_object() && truthy(t) => {
            return Ok(gn(t, "characters")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned());
        }
        _ => {}
    }
    match get(value, "guidValue").filter(|g| truthy(g)) {
        Some(g) => guid_string(g),
        None => Ok(String::new()),
    }
}

fn slot_settings(config: &Value) -> Value {
    let mut out = Map::new();
    out.insert(
        "allowPreferredValuesOnly".into(),
        or(config, "allowPreferredValuesOnly", json!(false)),
    );
    out.insert(
        "displayEmptyByDefault".into(),
        or(config, "displayByDefault", json!(false)),
    );
    out.insert(
        "stretchChildOnInsert".into(),
        or(config, "stretchChildOnInsert", json!(false)),
    );
    for key in ["minChildren", "maxChildren"] {
        if let Some(v) = get(config, key) {
            out.insert(key.into(), v.clone());
        }
    }
    Value::Object(out)
}

fn component_property_defs(nc: &Value) -> Res<Vec<Value>> {
    let mut result = Vec::new();
    for def in list(get(nc, "componentPropDefs")) {
        let (Some(id), Some(name)) = (
            get(def, "id").filter(|v| truthy(v)),
            get(def, "name").filter(|v| truthy(v)),
        ) else {
            continue;
        };
        let kind = prop_type(gn(def, "type").and_then(Value::as_str));
        let preferred = gn(def, "preferredValues");
        let mut definition = Map::new();
        definition.insert("id".into(), json!(guid_string(id)?));
        definition.insert("name".into(), name.clone());
        definition.insert("type".into(), json!(kind));
        definition.insert(
            "defaultValue".into(),
            json!(component_prop_value_to_string(get(def, "initialValue"))?),
        );
        definition.insert(
            "variantOptions".into(),
            if kind == "VARIANT" {
                preferred
                    .and_then(|p| get(p, "stringValues"))
                    .cloned()
                    .unwrap_or_else(js::undefined)
            } else {
                js::undefined()
            },
        );
        definition.insert(
            "preferredValues".into(),
            if kind == "INSTANCE_SWAP" || kind == "SLOT" {
                match preferred.and_then(|p| gn(p, "instanceSwapValues")) {
                    Some(values) => Value::Array(
                        list(Some(values))
                            .iter()
                            .filter_map(|v| get(v, "key"))
                            .cloned()
                            .collect(),
                    ),
                    None => js::undefined(),
                }
            } else {
                js::undefined()
            },
        );
        if let Some(d) = get(def, "description").filter(|d| truthy(d)) {
            definition.insert("description".into(), d.clone());
        }
        if kind == "SLOT"
            && let Some(config) = get(def, "slotPropConfig").filter(|c| truthy(c))
        {
            definition.insert("slotSettings".into(), slot_settings(config));
        }
        result.push(Value::Object(definition));
    }
    Ok(result)
}

fn component_property_refs(nc: &Value) -> Res<Vec<Value>> {
    let mut out = Vec::new();
    for reference in list(get(nc, "componentPropRefs")) {
        let key = match get(reference, "componentPropNodeField") {
            Some(Value::String(t)) => t.clone(),
            Some(v) => num(v).map_or_else(|| "undefined".into(), js::number_to_string),
            None => "undefined".into(),
        };
        let field = match key.as_str() {
            "0" | "VISIBLE" => "VISIBLE",
            "1" | "TEXT_DATA" => "TEXT",
            "2" | "OVERRIDDEN_SYMBOL_ID" => "INSTANCE_SWAP",
            "4" | "SLOT_CONTENT_ID" => "SLOT_CONTENT",
            _ => continue,
        };
        let deleted = get(reference, "isDeleted").is_some_and(truthy);
        if let Some(id) = get(reference, "defID").filter(|v| truthy(v))
            && !deleted
        {
            out.push(json!({ "propertyId": guid_string(id)?, "field": field }));
        }
    }
    Ok(out)
}

fn assignment_value(assignment: &Value) -> Res<String> {
    if let Some(value) = get(assignment, "value").filter(|v| truthy(v))
        && (get(value, "boolValue").is_some()
            || get(value, "textValue").is_some()
            || get(value, "guidValue").is_some())
    {
        return component_prop_value_to_string(Some(value));
    }
    let variable = chain(Some(assignment), &["varValue", "value"]);
    if let Some(guid) = variable
        .and_then(|v| gn(v, "symbolIdValue"))
        .and_then(|s| gn(s, "guid"))
        .filter(|g| truthy(g))
    {
        return guid_string(guid);
    }
    let variable = variable.unwrap_or(&Value::Null);
    if let Some(b) = get(variable, "boolValue") {
        return Ok(match b {
            Value::Bool(b) => b.to_string(),
            other => String::from_utf16_lossy(&js::string_units(other).unwrap_or_default()),
        });
    }
    if let Some(t) = get(variable, "textValue") {
        return Ok(t.as_str().unwrap_or_default().to_owned());
    }
    Ok(gn(variable, "textDataValue")
        .and_then(|t| gn(t, "characters"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned())
}

fn component_property_assignments(nc: &Value) -> Res<Value> {
    let mut out = Map::new();
    for assignment in list(get(nc, "componentPropAssignments")) {
        if let Some(id) = get(assignment, "defID").filter(|v| truthy(v)) {
            out.insert(guid_string(id)?, json!(assignment_value(assignment)?));
        }
    }
    Ok(Value::Object(rec::js_key_order(out)))
}

fn variant_prop_specs(nc: &Value) -> Res<Vec<(String, Value)>> {
    let mut specs = Vec::new();
    for spec in list(get(nc, "variantPropSpecs")) {
        if let Some(id) = get(spec, "propDefId").filter(|v| truthy(v)) {
            specs.push((guid_string(id)?, or(spec, "value", json!(""))));
        }
    }
    Ok(specs)
}

fn parse_variant_name(name: &str) -> Map<String, Value> {
    let mut values = Map::new();
    for part in name.split(',').map(js_trim) {
        if let Some((key, value)) = part.split_once('=') {
            let key = js_trim(key);
            // `values.__proto__ = text` sets nothing on a plain object.
            if key != "__proto__" {
                values.insert(key.to_owned(), json!(js_trim(value)));
            }
        }
    }
    rec::js_key_order(values)
}

fn component_property_values(nc: &Value) -> Res<Value> {
    let specs = variant_prop_specs(nc)?;
    let defs: Vec<(String, Value)> = component_property_defs(nc)?
        .iter()
        .map(|d| {
            (
                s(d, "id").unwrap_or_default().to_owned(),
                or_undefined(d, "name"),
            )
        })
        .collect();
    if !specs.is_empty() && !defs.is_empty() {
        let mut values = Map::new();
        for (id, value) in specs {
            let key = defs
                .iter()
                .rev()
                .find(|(d, _)| *d == id)
                .and_then(|(_, name)| name.as_str().map(str::to_owned))
                .unwrap_or(id);
            values.insert(key, value);
        }
        return Ok(Value::Object(rec::js_key_order(values)));
    }
    match get(nc, "name").and_then(Value::as_str) {
        Some(name) if name.contains('=') => Ok(Value::Object(parse_variant_name(name))),
        _ => Ok(json!({})),
    }
}

fn guid_or_null(value: Option<&Value>) -> Res<Value> {
    let Some(guid) = value.filter(|v| v.is_object()) else {
        return Ok(Value::Null);
    };
    let (Some(session), Some(local)) = (
        get(guid, "sessionID").and_then(num),
        get(guid, "localID").and_then(num),
    ) else {
        return Ok(Value::Null);
    };
    if session == 4_294_967_295.0 && local == 4_294_967_295.0 {
        return Ok(Value::Null);
    }
    Ok(json!(guid_string(
        &json!({ "sessionID": n(session), "localID": n(local) })
    )?))
}

fn string_or(nc: &Value, key: &str, fallback: Value) -> Value {
    match get(nc, key) {
        Some(v) if v.is_string() => v.clone(),
        _ => fallback,
    }
}

fn bool_or_false(nc: &Value, key: &str) -> Value {
    json!(get(nc, key) == Some(&Value::Bool(true)))
}

fn put_component_metadata(props: &mut Map<String, Value>, nc: &Value) -> Res<()> {
    props.insert(
        "componentKey".into(),
        string_or(nc, "componentKey", Value::Null),
    );
    props.insert(
        "sourceLibraryKey".into(),
        string_or(nc, "sourceLibraryKey", Value::Null),
    );
    props.insert("publishId".into(), guid_or_null(get(nc, "publishID"))?);
    props.insert("overrideKey".into(), guid_or_null(get(nc, "overrideKey"))?);
    props.insert(
        "sharedSymbolVersion".into(),
        string_or(nc, "sharedSymbolVersion", Value::Null),
    );
    props.insert(
        "publishedVersion".into(),
        string_or(nc, "publishedVersion", Value::Null),
    );
    props.insert("isPublishable".into(), bool_or_false(nc, "isPublishable"));
    props.insert(
        "isSymbolPublishable".into(),
        bool_or_false(nc, "isSymbolPublishable"),
    );
    props.insert(
        "isExposedInstance".into(),
        bool_or_false(nc, "propsAreBubbled"),
    );
    props.insert(
        "symbolDescription".into(),
        string_or(nc, "symbolDescription", json!("")),
    );
    let links: Vec<Value> = list(gn(nc, "symbolLinks"))
        .iter()
        .filter(|l| get(l, "uri").is_some_and(Value::is_string))
        .map(|l| {
            json!({
                "uri": or_undefined(l, "uri"),
                "displayName": or_undefined(l, "displayName"),
                "displayText": or_undefined(l, "displayText"),
            })
        })
        .collect();
    props.insert("symbolLinks".into(), Value::Array(links));
    let specs: Vec<Value> = variant_prop_specs(nc)?
        .into_iter()
        .map(|(id, value)| json!({ "propDefId": id, "value": value }))
        .collect();
    props.insert("variantPropSpecs".into(), Value::Array(specs));
    Ok(())
}

// ---- mesh fills ---------------------------------------------------------------------------

fn apply_mesh_fills(props: &mut Map<String, Value>, nc: &Value) {
    for entry in plugin_data::mesh_fills(nc) {
        let key = if entry.kind == "fill" {
            "fills"
        } else {
            "strokes"
        };
        let Some(Value::Array(paints)) = props.get_mut(key) else {
            continue;
        };
        let Some(paint) = paints.get(entry.index as usize).filter(|p| truthy(p)) else {
            continue;
        };
        let mut mesh = paint.as_object().cloned().unwrap_or_default();
        mesh.insert("type".into(), json!("MESH"));
        mesh.insert("meshColumns".into(), n(entry.columns));
        mesh.insert("meshRows".into(), n(entry.rows));
        mesh.insert("meshPoints".into(), Value::Array(entry.points));
        paints[entry.index as usize] = Value::Object(mesh);
    }
}

// ---- entry --------------------------------------------------------------------------------

/// `nodeChangeToProps(nc, blobs, metadata, placementOf)`.
pub fn node_change_to_props(
    nc: &Value,
    blobs: &Value,
    metadata: &str,
    placements: Option<&Placements>,
) -> Res<Map<String, Value>> {
    let node_type = resolve_node_type(nc);
    let blob_list: &[Value] = blobs.as_array().map_or(&[], Vec::as_slice);
    let mut props = Map::new();
    // `convertVectorAndStrokeProps` runs first, so its errors win.
    let mut vector = Map::new();
    put_vector_props(&mut vector, nc, blobs)?;
    let text_path = text_path_data(nc, blobs);

    props.insert("nodeType".into(), json!(node_type));
    props.insert(
        "name".into(),
        gn(nc, "name").cloned().unwrap_or_else(|| json!(node_type)),
    );
    props.insert(
        "source".into(),
        if metadata == "source" {
            meta::source_metadata(nc, blob_list)?
        } else {
            meta::occurrence_metadata(nc)
        },
    );
    let transform = figma_transform(nc);
    put_transform(&mut props, &transform);
    props.insert("opacity".into(), or(nc, "opacity", json!(1)));
    props.insert("visible".into(), or(nc, "visible", json!(true)));
    props.insert("locked".into(), or(nc, "locked", json!(false)));
    props.insert(
        "internalOnly".into(),
        json!(
            get(nc, "internalOnly") == Some(&Value::Bool(true)) || !shared_style_type(nc).is_null()
        ),
    );
    props.insert(
        "blendMode".into(),
        or(nc, "blendMode", json!("PASS_THROUGH")),
    );
    props.insert("booleanOperation".into(), map_boolean_operation(nc));
    let colors = Value::Null;
    props.insert(
        "fills".into(),
        Value::Array(fig_paint::convert_fills_with(
            or_undefined(nc, "fillPaints"),
            colors.clone(),
        )?),
    );
    props.insert(
        "strokes".into(),
        Value::Array(fig_paint::convert_strokes_with(
            or_undefined(nc, "strokePaints"),
            or_undefined(nc, "strokeWeight"),
            s(nc, "strokeAlign").map(str::to_owned),
            vector
                .get("strokeCap")
                .cloned()
                .unwrap_or_else(js::undefined),
            vector
                .get("strokeJoin")
                .cloned()
                .unwrap_or_else(js::undefined),
            or(nc, "dashPattern", json!([])),
            colors,
        )?),
    );
    props.insert("strokeWeight".into(), or(nc, "strokeWeight", json!(1)));
    props.insert(
        "strokeAlign".into(),
        fig_paint::convert_stroke_align(s(nc, "strokeAlign").map(str::to_owned))?,
    );
    props.insert(
        "effects".into(),
        Value::Array(effects::convert_effects(get(nc, "effects"))?),
    );
    props.insert(
        "layoutGrids".into(),
        match get(nc, "layoutGrids") {
            Some(grids @ Value::Array(_)) => grids.clone(),
            _ => json!([]),
        },
    );
    props.insert(
        "guides".into(),
        Value::Array(guides::import_canvas_guides(get(nc, "guides"))),
    );
    for (key, source) in [
        ("fillStyleId", "styleIdForFill"),
        ("strokeStyleId", "styleIdForStrokeFill"),
        ("textStyleId", "styleIdForText"),
        ("effectStyleId", "styleIdForEffect"),
        ("gridStyleId", "styleIdForGrid"),
    ] {
        let id = fig_style_runs::style_ref_id(get(nc, source))?;
        props.insert(key.into(), id.map_or(Value::Null, Value::from));
    }
    props.insert("sharedStyleType".into(), shared_style_type(nc));
    // Corners.
    let corner = or(nc, "cornerRadius", json!(0));
    props.insert("cornerRadius".into(), corner.clone());
    for (key, source) in [
        ("topLeftRadius", "rectangleTopLeftCornerRadius"),
        ("topRightRadius", "rectangleTopRightCornerRadius"),
        ("bottomRightRadius", "rectangleBottomRightCornerRadius"),
        ("bottomLeftRadius", "rectangleBottomLeftCornerRadius"),
    ] {
        props.insert(
            key.into(),
            gn(nc, source).cloned().unwrap_or_else(|| corner.clone()),
        );
    }
    props.insert(
        "independentCorners".into(),
        or(nc, "rectangleCornerRadiiIndependent", json!(false)),
    );
    props.insert(
        "cornerSmoothing".into(),
        or(nc, "cornerSmoothing", json!(0)),
    );
    // Polygons and stars.
    if let Some(count) = get(nc, "count") {
        props.insert(
            "pointCount".into(),
            n(clamp(to_number(Some(count)), 3.0, 60.0)),
        );
    }
    if let Some(scale) = get(nc, "starInnerScale").filter(|v| finite(Some(v))) {
        props.insert(
            "starInnerRadius".into(),
            n(clamp(nan_of(Some(scale)), 0.0, 1.0)),
        );
    }
    put_text_props(&mut props, nc, blobs)?;
    put_shape_with_text(&mut props, nc);
    props.insert(
        "horizontalConstraint".into(),
        json!(map_constraint(s(nc, "horizontalConstraint"))),
    );
    props.insert(
        "verticalConstraint".into(),
        json!(map_constraint(s(nc, "verticalConstraint"))),
    );
    put_layout_props(&mut props, nc, &transform)?;
    for (key, value) in vector {
        props.insert(key, value);
    }
    props.insert(
        "minWidth".into(),
        size_dimension(get(nc, "minSize"), "x", true),
    );
    props.insert(
        "maxWidth".into(),
        size_dimension(get(nc, "maxSize"), "x", false),
    );
    props.insert(
        "minHeight".into(),
        size_dimension(get(nc, "minSize"), "y", true),
    );
    props.insert(
        "maxHeight".into(),
        size_dimension(get(nc, "maxSize"), "y", false),
    );
    props.insert("targetAspectRatio".into(), target_aspect_ratio(nc));
    props.insert("isMask".into(), or(nc, "mask", json!(false)));
    props.insert(
        "maskType".into(),
        if s(nc, "maskType") == Some("OUTLINE") {
            json!("VECTOR")
        } else {
            or(nc, "maskType", json!("ALPHA"))
        },
    );
    props.insert(
        "maskIsOutline".into(),
        or(nc, "maskIsOutline", json!(false)),
    );
    props.insert("expanded".into(), json!(true));
    props.insert("autoRename".into(), or(nc, "autoRename", json!(true)));
    props.insert(
        "prototypeReactions".into(),
        Value::Array(prototype::extract_prototype_reactions(nc, placements)?),
    );
    props.insert("boundVariables".into(), plugin_data::bound_variables(nc)?);
    props.insert("variableAssignmentScales".into(), json!({}));
    props.insert(
        "variableBindingScales".into(),
        source_variable_binding_scales(nc)?,
    );
    props.insert("variableModes".into(), extract_variable_modes(nc)?);
    props.insert("exportSettings".into(), plugin_data::export_settings(nc));
    props.insert("status".into(), plugin_data::node_status(nc));
    props.insert(
        "pluginData".into(),
        Value::Array(plugin_data::settle_browser_node_data(
            plugin_data::plugin_data(nc),
        )),
    );
    props.insert("librarySource".into(), plugin_data::library_source(nc));
    props.insert(
        "pluginRelaunchData".into(),
        Value::Array(plugin_data::plugin_relaunch_data(nc)),
    );
    props.insert(
        "clipsContent".into(),
        json!(
            get(nc, "frameMaskDisabled") == Some(&Value::Bool(false))
                && get(nc, "resizeToFit") != Some(&Value::Bool(true))
        ),
    );
    props.insert(
        "overflowDirection".into(),
        json!(prototype::overflow_from_figma(get(nc, "scrollDirection"))),
    );
    props.insert(
        "scrollBehavior".into(),
        json!(prototype::scroll_behavior_from_figma(get(
            nc,
            "scrollBehavior"
        ))),
    );
    props.insert(
        "componentId".into(),
        match chain(Some(nc), &["symbolData", "symbolID"]).filter(|g| truthy(g)) {
            Some(guid) => json!(guid_string(guid)?),
            None => json!(""),
        },
    );
    props.insert(
        "componentPropertyDefinitions".into(),
        Value::Array(if node_type == "INSTANCE" {
            Vec::new()
        } else {
            component_property_defs(nc)?
        }),
    );
    props.insert(
        "componentPropertyReferences".into(),
        Value::Array(component_property_refs(nc)?),
    );
    props.insert(
        "componentPropertyAssignments".into(),
        component_property_assignments(nc)?,
    );
    props.insert(
        "componentPropertyValues".into(),
        component_property_values(nc)?,
    );
    put_component_metadata(&mut props, nc)?;

    path_text::expand_path_text_layout_box(&mut props, text_path.as_ref())?;
    if let Some([x, y, width, height]) = plugin_data::text_path_box(nc)
        && let Some(existing) = props.get("textPathBox").cloned()
    {
        props.insert(
            "textPathBox".into(),
            json!({
                "x": n(x + nan_of(get(&existing, "x"))),
                "y": n(y + nan_of(get(&existing, "y"))),
                "width": n(width),
                "height": n(height),
            }),
        );
    }
    apply_mesh_fills(&mut props, nc);
    let annotations = list(get(nc, "annotations"));
    if !annotations.is_empty() {
        let mut out = Vec::new();
        for a in annotations {
            out.push(crate::annotations::annotation_from_change(a.clone())?);
        }
        props.insert("annotations".into(), Value::Array(out));
    }
    let measurements = list(get(nc, "measurements"));
    if !measurements.is_empty() {
        let mut out = Vec::new();
        for m in measurements {
            out.push(crate::annotations::measurement_from_change(m.clone())?);
        }
        props.insert("measurements".into(), Value::Array(out));
    }
    Ok(props)
}

#[cfg(test)]
mod tests {
    use super::parse_variant_name;

    /// Results of TS `parseVariantName` (`packages/scene-graph/src/variant-name.ts`).
    #[test]
    fn variant_names_trim_as_javascript() {
        for (name, expected) in [
            ("Size=Large", r#"{"Size":"Large"}"#),
            ("\u{feff}Size = Large\u{feff}", r#"{"Size":"Large"}"#),
            ("Size\u{85}=\u{85}Large", "{\"Size\u{85}\":\"\u{85}Large\"}"),
            ("__proto__=x, Size=L", r#"{"Size":"L"}"#),
        ] {
            let values = serde_json::Value::Object(parse_variant_name(name));
            assert_eq!(values.to_string(), expected, "{name:?}");
        }
    }
}
