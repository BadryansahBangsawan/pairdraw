//! `writePenDocument(graph, options)` (`packages/pen/src/write.ts`): a graph as `.pen` text, with
//! the warnings for what the file cannot hold.
//!
//! Layers are read as the JavaScript objects the driver encodes (`encode_node`), so each field is
//! written under the name and in the order `write.ts` gives it. Library components resolved
//! through `imports` (`importedComponentIds`) are written from the graph's library links. Image
//! bytes come from `Graph::images` and enabled libraries from `Graph::enabled_libraries`. The
//! graph's colour space is always sRGB, so the Display P3 warning is never given.

use std::collections::HashSet;

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::fields::get as field;
use scene_graph::scene::plugin_data::schema as pd;
use scene_graph::scene::values::bool_truthy;
use scene_graph::types::{JsString, NodePatch, SceneNode};

use crate::read::js::{array_at, get, js_string, n, number_at, obj, s, set, text_at};

const PEN_VERSION: &str = "2.21";

const PEN_PLUGIN_FIELDS: [(&str, &str); 15] = [
    ("pen/type", "type"),
    ("pen/ref", "ref"),
    ("pen/generated", "generated"),
    ("pen/context", "context"),
    ("pen/metadata", "metadata"),
    ("pen/placeholder", "placeholder"),
    ("pen/slot", "slot"),
    ("pen/model", "model"),
    ("pen/scriptUri", "scriptUri"),
    ("pen/inputs", "inputs"),
    ("pen/url", "url"),
    ("pen/deviceId", "deviceId"),
    ("pen/zoom", "zoom"),
    ("pen/scrollX", "scrollX"),
    ("pen/scrollY", "scrollY"),
];

/// `PEN_PROPERTY_FIELDS` (nodes.ts), in its key order.
const PEN_PROPERTY_FIELDS: &[&str] = &[
    "name",
    "context",
    "metadata",
    "x",
    "y",
    "width",
    "height",
    "reusable",
    "theme",
    "enabled",
    "opacity",
    "flipX",
    "flipY",
    "layoutPosition",
    "rotation",
    "fill",
    "stroke",
    "strokeWidth",
    "strokeLinecap",
    "strokeLinejoin",
    "strokeAlignment",
    "effect",
    "cornerRadius",
    "layout",
    "gap",
    "layoutIncludeStroke",
    "padding",
    "justifyContent",
    "alignItems",
    "clip",
    "status",
    "placeholder",
    "slot",
    "innerRadius",
    "startAngle",
    "sweepAngle",
    "polygonCount",
    "geometry",
    "fillRule",
    "viewBox",
    "content",
    "textGrowth",
    "fontFamily",
    "fontSize",
    "fontWeight",
    "fontStyle",
    "letterSpacing",
    "lineHeight",
    "textAlign",
    "textAlignVertical",
    "underline",
    "strikethrough",
    "href",
    "library",
    "icon",
    "weight",
    "iconFontName",
    "iconFontFamily",
    "ref",
    "model",
    "scriptUri",
    "inputs",
    "url",
    "deviceId",
    "zoom",
    "scrollX",
    "scrollY",
];

/// `PEN_DENIED_OVERRIDE_FIELDS`.
const PEN_DENIED_OVERRIDE_FIELDS: [&str; 23] = [
    "x",
    "y",
    "rotation",
    "flipX",
    "flipY",
    "layoutPosition",
    "layout",
    "gap",
    "padding",
    "justifyContent",
    "alignItems",
    "layoutIncludeStroke",
    "viewBox",
    "geometry",
    "fillRule",
    "reusable",
    "slot",
    "placeholder",
    "ref",
    "innerRadius",
    "startAngle",
    "sweepAngle",
    "polygonCount",
];

#[derive(Clone, Copy, Default)]
struct Drops {
    images: u32,
    tile_images: u32,
    constraints: u32,
    effects: u32,
    filters: u32,
    scroll: u32,
    font_features: u32,
    layout_grids: u32,
    overrides: u32,
    swaps: u32,
}

struct State<'g> {
    graph: &'g Graph,
    /// Live variables by id, in the graph's order: `(id, variable)`.
    variables: Vec<(String, JsValue)>,
    /// Live collections by id, in the graph's order.
    collections: Vec<(String, JsValue)>,
    written: HashSet<String>,
    imported: Vec<String>,
    warnings: Vec<String>,
    details: Vec<JsValue>,
    drops: Drops,
}

/// Ids in the order they were met, each once.
#[derive(Default)]
struct WrittenIds {
    list: Vec<String>,
    seen: HashSet<String>,
}

/// What `writePenDocument` returns with its options' warnings: `{text, warnings, details}`.
pub struct Written {
    /// UTF-16 code units, lone surrogates included.
    pub text: Vec<u16>,
    pub warnings: Vec<String>,
    pub details: Vec<JsValue>,
}

fn js(id: &str) -> JsString {
    crate::read::js::key(id)
}

fn load(g: &Graph, id: &str) -> Option<JsValue> {
    load_key(g, &js(id))
}

/// Every field of a layer this file reads; a field read here has to be in it. The others, more than half, are not
/// made into JavaScript values: that was most of what writing a large document took.
const READ_FIELDS: [&str; 65] = [
    "arcData",
    "blendMode",
    "borderBottomWeight",
    "borderLeftWeight",
    "borderRightWeight",
    "borderTopWeight",
    "bottomLeftRadius",
    "bottomRightRadius",
    "boundVariables",
    "clipsContent",
    "componentId",
    "cornerRadius",
    "counterAxisAlign",
    "effects",
    "fills",
    "flipX",
    "flipY",
    "fontFamily",
    "fontFeatures",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "height",
    "horizontalConstraint",
    "id",
    "independentCorners",
    "independentStrokeWeights",
    "instanceOverrides",
    "internalOnly",
    "italic",
    "itemSpacing",
    "layoutGrids",
    "layoutMode",
    "letterSpacing",
    "lineHeight",
    "name",
    "opacity",
    "overflowDirection",
    "paddingBottom",
    "paddingLeft",
    "paddingRight",
    "paddingTop",
    "pluginData",
    "pointCount",
    "primaryAxisAlign",
    "rotation",
    "status",
    "strokeWeight",
    "strokes",
    "strokesIncludedInLayout",
    "styleRuns",
    "text",
    "textAlignHorizontal",
    "textAlignVertical",
    "textAutoResize",
    "topLeftRadius",
    "topRightRadius",
    "type",
    "variableModes",
    "vectorNetwork",
    "verticalConstraint",
    "visible",
    "width",
    "x",
    "y",
];

/// A layer by its id's UTF-16 code units, which may hold a lone surrogate, with its [`READ_FIELDS`].
fn load_key(g: &Graph, id: &JsString) -> Option<JsValue> {
    let node = g.node(id)?;
    let fields = READ_FIELDS.iter().filter_map(|name| field(node, name));
    let read = NodePatch(fields.collect());
    js_value::from_marker_json(&scene_graph::types::encode_node_patch(&read)).ok()
}

fn children(g: &Graph, id: &JsString) -> Vec<JsValue> {
    g.get_children(id)
        .iter()
        .filter_map(|c| load_key(g, c))
        .collect()
}

fn id_of(node: &JsValue) -> String {
    text_at(node, "id").unwrap_or_default()
}

/// A layer's id as UTF-16 code units, exactly.
fn key_of(node: &JsValue) -> JsString {
    match get(node, "id") {
        Some(JsValue::String(units)) => JsString(units.clone()),
        _ => JsString::default(),
    }
}

fn kind(node: &JsValue) -> String {
    text_at(node, "type").unwrap_or_default()
}

fn num(node: &JsValue, key: &str) -> f64 {
    number_at(node, key).unwrap_or(f64::NAN)
}

fn truthy(value: Option<&JsValue>) -> bool {
    value.is_some_and(js_value::ops::truthy)
}

fn bool_at(node: &JsValue, key: &str) -> bool {
    truthy(get(node, key))
}

fn internal_only(node: &JsValue) -> bool {
    bool_at(node, "internalOnly")
}

/// `rounded(value)`: `Number(value.toFixed(3))`, or 0 when not finite.
fn rounded(value: f64) -> f64 {
    if value.is_finite() {
        crate::read::js::number_of_text(&sg_color::to_fixed3(value))
    } else {
        0.0
    }
}

fn snap_coordinate(value: f64) -> f64 {
    let r = js_round(value);
    if (value - r).abs() < 1e-9 { r } else { value }
}

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

fn serde_of(value: &JsValue) -> serde_json::Value {
    serde_json::from_str(&crate::read::js::stringify(value)).unwrap_or(serde_json::Value::Null)
}

/// `colorValue(color)`.
fn color_value(color: &JsValue) -> JsValue {
    let text = if number_at(color, "a") == Some(1.0) {
        sg_color::color_to_hex(serde_of(color))
    } else {
        sg_color::color_to_hex8(serde_of(color), None)
    };
    s(&text.unwrap_or_default())
}

impl State<'_> {
    fn variable(&self, id: &str) -> Option<&JsValue> {
        self.variables.iter().find(|(k, _)| k == id).map(|(_, v)| v)
    }

    fn collection(&self, id: &str) -> Option<&JsValue> {
        self.collections
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, v)| v)
    }

    fn emit(&mut self, warning: JsValue) {
        self.warnings.push(warning_text(&warning));
        self.details.push(warning);
    }

    /// `variableReference(state, id)`.
    fn reference(&self, id: Option<&JsValue>) -> Option<JsValue> {
        let JsValue::String(id) = id? else {
            return None;
        };
        let variable = self.variable(&crate::read::js::units_text(id))?;
        Some(s(&format!("${}", js_string(get(variable, "name")?))))
    }

    /// `variableOr(state, node, field, value)`.
    fn variable_or(&self, node: &JsValue, field: &str, value: JsValue) -> JsValue {
        let bound = get(node, "boundVariables").and_then(|b| get(b, field));
        self.reference(bound).unwrap_or(value)
    }
}

fn kind_count(kind: &str, count: u32) -> JsValue {
    obj(vec![("kind", s(kind)), ("count", n(f64::from(count)))])
}

/// `penWriteWarningText(warning)`.
fn warning_text(warning: &JsValue) -> String {
    let count = number_at(warning, "count").unwrap_or(0.0);
    let c = js_string(get(warning, "count").unwrap_or(&JsValue::Undefined));
    let plural = |one: &'static str, many: &'static str| if count == 1.0 { one } else { many };
    match text_at(warning, "kind").as_deref() {
        Some("merged-pages") => format!(
            "Pencil.dev files hold one page; {} pages were merged into “{}”.",
            js_string(get(warning, "pages").unwrap_or(&JsValue::Undefined)),
            js_string(get(warning, "name").unwrap_or(&JsValue::Undefined))
        ),
        Some("display-p3-colors") => "Colors are written as sRGB hex, the only form a Pencil.dev file holds; a Display P3 color outside sRGB comes out as the nearest sRGB color.".into(),
        Some("library-definitions") => format!(
            "Library components came from {c} enabled {}, whose definitions Pencil.dev files do not hold; re-enable those libraries after reopening to restore them.",
            plural("library", "libraries")
        ),
        Some("missing-image-fills") => format!(
            "Image fills with missing image data were left out ({c}); Pencil.dev files cannot hold a paint without its image."
        ),
        Some("flattened-image-tiles") => format!(
            "Tiled image fills were written as filled images ({c}); Pencil.dev files cannot hold tiling."
        ),
        Some("dropped-constraints") => format!(
            "Resize constraints were left out of {c} {}; Pencil.dev files do not hold them.",
            plural("layer", "layers")
        ),
        Some("dropped-effects") => format!(
            "Noise and texture effects were left out ({c}); Pencil.dev files have no form for them."
        ),
        Some("dropped-filters") => format!(
            "Image adjustment filters were left out ({c}); Pencil.dev files have no form for them."
        ),
        Some("dropped-scroll") => format!(
            "Scroll overflow was left out ({c}); Pencil.dev files have no form for it."
        ),
        Some("dropped-font-features") => format!(
            "OpenType font features were left out ({c}); Pencil.dev files have no form for them."
        ),
        Some("dropped-layout-grids") => format!(
            "Layout grids were left out ({c} {}); Pencil.dev files have no form for them.",
            plural("frame", "frames")
        ),
        Some("dropped-overrides") => format!(
            "Instance overrides a Pencil.dev file cannot name were left out ({c}); the instance still links to its component."
        ),
        Some("flattened-swaps") => format!(
            "Instance swaps a Pencil.dev file cannot name were written as the layers they show ({c}); they reopen detached from their components."
        ),
        _ => String::new(),
    }
}

/// `penCoordinates(node)`.
fn pen_coordinates(g: &Graph, node: &JsValue) -> (f64, f64) {
    let (x, y) = (num(node, "x"), num(node, "y"));
    if num(node, "rotation") == 0.0 && !bool_at(node, "flipX") && !bool_at(node, "flipY") {
        return (x, y);
    }
    let Some(typed) = g.node(&key_of(node)) else {
        return (x, y);
    };
    let mut at_origin = typed.clone();
    at_origin.x = scene_graph::types::Field::Value(0.0);
    at_origin.y = scene_graph::types::Field::Value(0.0);
    let matrix = scene_graph::scene::coordinate::node_local_matrix(&at_origin);
    (
        snap_coordinate(x + matrix[2]),
        snap_coordinate(y + matrix[5]),
    )
}

fn blend_mode_name(mode: &str) -> Option<&'static str> {
    Some(match mode {
        "NORMAL" => "normal",
        "DARKEN" => "darken",
        "MULTIPLY" => "multiply",
        "COLOR_BURN" => "colorBurn",
        "LIGHTEN" => "light",
        "SCREEN" => "screen",
        "COLOR_DODGE" => "colorDodge",
        "OVERLAY" => "overlay",
        "SOFT_LIGHT" => "softLight",
        "HARD_LIGHT" => "hardLight",
        "DIFFERENCE" => "difference",
        "EXCLUSION" => "exclusion",
        "HUE" => "hue",
        "SATURATION" => "saturation",
        "COLOR" => "color",
        "LUMINOSITY" => "luminosity",
        _ => return None,
    })
}

/// `paintBase(fill)`, as entries to spread.
fn paint_base(fill: &JsValue) -> Vec<(&'static str, JsValue)> {
    let mut out = Vec::new();
    if !bool_at(fill, "visible") {
        out.push(("enabled", JsValue::Bool(false)));
    }
    let opacity = num(fill, "opacity");
    if opacity != 1.0 {
        out.push(("opacity", n(rounded(opacity))));
    }
    if let Some(name) = text_at(fill, "blendMode")
        .as_deref()
        .and_then(blend_mode_name)
        && name != "normal"
    {
        out.push(("blendMode", s(name)));
    }
    out
}

fn gradient_transform(fill: &JsValue) -> Option<[f64; 6]> {
    let t = get(fill, "gradientTransform")?;
    if matches!(t, JsValue::Undefined) {
        return None;
    }
    let mut out = [0.0; 6];
    for (slot, key) in out.iter_mut().zip(sg_gradient::KEYS) {
        *slot = number_at(t, key).unwrap_or(f64::NAN);
    }
    Some(out)
}

/// `gradientPaint(fill)`.
fn gradient_paint(fill: &JsValue) -> JsValue {
    let inverse = gradient_transform(fill).map(sg_gradient::invert_gradient_transform);
    let point = |p: (f64, f64)| match inverse {
        Some(t) => sg_gradient::apply_gradient_transform(t, p),
        None => p,
    };
    let center = point((0.5, 0.5));
    let first = point((1.0, 0.5));
    let second = point((0.5, 1.0));
    let first_length = 2.0 * (first.0 - center.0).hypot(first.1 - center.1);
    let second_length = 2.0 * (second.0 - center.0).hypot(second.1 - center.1);
    let rotation_of = |axis: (f64, f64), offset: f64| {
        offset - (axis.0.atan2(-axis.1) * 180.0) / std::f64::consts::PI
    };
    let kind = kind(fill);
    let (rotation, width, height) = if kind == "GRADIENT_LINEAR" {
        let axis = match inverse {
            None => (0.0, -1.0),
            Some(t) => {
                let p = sg_gradient::apply_gradient_transform(t, (1.0, 0.5));
                (p.0 - center.0, p.1 - center.1)
            }
        };
        (rotation_of(axis, 0.0), second_length, first_length)
    } else if kind == "GRADIENT_RADIAL" || kind == "GRADIENT_DIAMOND" {
        let axis = (second.0 - center.0, second.1 - center.1);
        (rotation_of(axis, 180.0), first_length, second_length)
    } else {
        let axis = (first.0 - center.0, first.1 - center.1);
        (rotation_of(axis, 0.0), second_length, first_length)
    };
    let name = match kind.as_str() {
        "GRADIENT_RADIAL" => "radial",
        "GRADIENT_ANGULAR" => "angular",
        "GRADIENT_DIAMOND" => "diamond",
        _ => "linear",
    };
    let stops: Vec<JsValue> = array_at(fill, "gradientStops")
        .unwrap_or(&[])
        .iter()
        .map(|stop| {
            obj(vec![
                (
                    "color",
                    color_value(get(stop, "color").unwrap_or(&JsValue::Undefined)),
                ),
                ("position", n(rounded(num(stop, "position")))),
            ])
        })
        .collect();
    let mut entries = vec![("type", s("gradient")), ("gradientType", s(name))];
    entries.extend(paint_base(fill));
    entries.push((
        "center",
        obj(vec![
            ("x", n(rounded(center.0))),
            ("y", n(rounded(center.1))),
        ]),
    ));
    entries.push((
        "size",
        obj(vec![
            ("width", n(rounded(width))),
            ("height", n(rounded(height))),
        ]),
    ));
    entries.push(("rotation", n(rounded(rotation))));
    entries.push(("colors", JsValue::Array(stops)));
    obj(entries)
}

/// `penCropTransform(crop)`: a crop's window as pen.dev's affine.
fn pen_crop_transform(crop: &JsValue) -> Option<JsValue> {
    let m = |key: &str| num(crop, key);
    let (a, b, c, d, tx, ty) = (m("m00"), m("m10"), m("m01"), m("m11"), m("m02"), m("m12"));
    let det = a * d - b * c;
    if det.abs() < 1e-12 {
        return None;
    }
    let inverse = [
        d / det,
        -c / det,
        (c * ty - d * tx) / det,
        -b / det,
        a / det,
        (b * tx - a * ty) / det,
    ];
    Some(JsValue::Array(
        [
            inverse[0], inverse[3], inverse[1], inverse[4], inverse[2], inverse[5],
        ]
        .into_iter()
        .map(n)
        .collect(),
    ))
}

/// `imagePaint(state, fill)`.
fn image_paint(state: &mut State<'_>, fill: &JsValue) -> Option<JsValue> {
    let bytes = text_at(fill, "imageHash")
        .filter(|h| !h.is_empty())
        .and_then(|hash| {
            state
                .graph
                .images
                .get(&crate::read::js::key(hash.as_str()))
                .cloned()
        });
    let Some(bytes) = bytes else {
        state.drops.images += 1;
        return None;
    };
    if bool_at(fill, "filters") {
        state.drops.filters += 1;
    }
    let url = format!(
        "data:{};base64,{}",
        crate::images::image_mime_type(&bytes),
        crate::images::encode_base64(&bytes)
    );
    let mut entries = vec![("type", s("image"))];
    entries.extend(paint_base(fill));
    entries.push(("url", s(&url)));
    let mut paint = obj(entries);
    match text_at(fill, "imageScaleMode").as_deref() {
        Some("TILE") => state.drops.tile_images += 1,
        Some("FIT") => set(&mut paint, "mode", s("contain")),
        Some("CROP") => {
            set(&mut paint, "mode", s("stretch"));
            if let Some(transform) = get(fill, "imageTransform")
                .filter(|t| js_value::ops::truthy(t))
                .and_then(pen_crop_transform)
            {
                set(&mut paint, "transform", transform);
            }
        }
        _ => {}
    }
    Some(paint)
}

/// `penPaint(state, node, field, fill, index)`.
fn pen_paint(
    state: &mut State<'_>,
    node: &JsValue,
    field: &str,
    fill: &JsValue,
    index: usize,
) -> Option<JsValue> {
    let kind = kind(fill);
    if kind == "SOLID" {
        let bound =
            get(node, "boundVariables").and_then(|b| get(b, &format!("{field}/{index}/color")));
        let color = state
            .reference(bound)
            .unwrap_or_else(|| color_value(get(fill, "color").unwrap_or(&JsValue::Undefined)));
        let mut entries = vec![("type", s("color")), ("color", color)];
        entries.extend(paint_base(fill));
        return Some(obj(entries));
    }
    if kind.starts_with("GRADIENT_") {
        return Some(gradient_paint(fill));
    }
    if kind == "IMAGE" {
        return image_paint(state, fill);
    }
    let mut entries = vec![("type", s(&kind.to_lowercase()))];
    entries.extend(paint_base(fill));
    Some(obj(entries))
}

/// `paintsOf(state, node, field, paints)`.
fn paints_of(
    state: &mut State<'_>,
    node: &JsValue,
    field: &str,
    paints: &[JsValue],
) -> Option<JsValue> {
    if paints.is_empty() {
        return None;
    }
    let mut result: Vec<JsValue> = paints
        .iter()
        .enumerate()
        .filter_map(|(i, p)| pen_paint(state, node, field, p, i))
        .collect();
    match result.len() {
        0 => None,
        1 => result.pop(),
        _ => Some(JsValue::Array(result)),
    }
}

/// `strokesOf(state, node)`, as entries to assign.
fn strokes_of(state: &mut State<'_>, node: &JsValue) -> Vec<(&'static str, JsValue)> {
    let strokes = array_at(node, "strokes").unwrap_or(&[]).to_vec();
    if strokes.is_empty() {
        return Vec::new();
    }
    let Some(paints) = paints_of(state, node, "strokes", &strokes) else {
        return Vec::new();
    };
    let first = &strokes[0];
    let side = |key: &str| state.variable_or(node, key, n(rounded(num(node, key))));
    let stroke_width = if bool_at(node, "independentStrokeWeights") {
        obj(vec![
            ("top", side("borderTopWeight")),
            ("right", side("borderRightWeight")),
            ("bottom", side("borderBottomWeight")),
            ("left", side("borderLeftWeight")),
        ])
    } else {
        state.variable_or(node, "strokeWeight", n(rounded(num(first, "weight"))))
    };
    let cap = text_at(first, "cap").map(|c| match c.as_str() {
        "ROUND" => "round",
        "SQUARE" => "square",
        _ => "butt",
    });
    let join = text_at(first, "join").map(|j| match j.as_str() {
        "BEVEL" => "bevel",
        "ROUND" => "round",
        _ => "miter",
    });
    let undefined_unless = |v: Option<&str>, default: &str| match v {
        Some(v) if v != default => s(v),
        _ => JsValue::Undefined,
    };
    vec![
        ("stroke", paints),
        ("strokeWidth", stroke_width),
        (
            "strokeAlignment",
            s(&text_at(first, "align").unwrap_or_default().to_lowercase()),
        ),
        ("strokeLinecap", undefined_unless(cap, "butt")),
        ("strokeLinejoin", undefined_unless(join, "miter")),
    ]
}

/// `effectOf(effect)`.
fn effect_of(effect: &JsValue) -> JsValue {
    let kind = kind(effect);
    let visible = get(effect, "visible")
        .cloned()
        .unwrap_or(JsValue::Undefined);
    if kind == "LAYER_BLUR" || kind == "BACKGROUND_BLUR" {
        return obj(vec![
            (
                "type",
                s(if kind == "LAYER_BLUR" {
                    "blur"
                } else {
                    "background_blur"
                }),
            ),
            ("radius", n(rounded(num(effect, "radius")))),
            ("enabled", visible),
        ]);
    }
    let offset = get(effect, "offset").cloned().unwrap_or(JsValue::Undefined);
    obj(vec![
        ("type", s("shadow")),
        (
            "shadowType",
            if kind == "INNER_SHADOW" {
                s("inner")
            } else {
                JsValue::Undefined
            },
        ),
        (
            "color",
            color_value(get(effect, "color").unwrap_or(&JsValue::Undefined)),
        ),
        (
            "offset",
            obj(vec![
                ("x", n(rounded(num(&offset, "x")))),
                ("y", n(rounded(num(&offset, "y")))),
            ]),
        ),
        ("blur", n(rounded(num(effect, "radius")))),
        ("spread", n(rounded(num(effect, "spread")))),
        ("enabled", visible),
    ])
}

/// `layoutFields(state, node)`.
fn layout_fields(state: &State<'_>, node: &JsValue) -> Vec<(&'static str, JsValue)> {
    let mode = text_at(node, "layoutMode").unwrap_or_default();
    if mode == "NONE" {
        let k = kind(node);
        return if k == "FRAME" || k == "COMPONENT" {
            vec![("layout", s("none"))]
        } else {
            Vec::new()
        };
    }
    let mut fields = vec![(
        "layout",
        s(if mode == "HORIZONTAL" {
            "horizontal"
        } else {
            "vertical"
        }),
    )];
    let gap = get(node, "boundVariables").and_then(|b| get(b, "itemSpacing"));
    if let Some(binding) = state.reference(gap) {
        fields.push(("gap", binding));
    } else if num(node, "itemSpacing") != 0.0 {
        fields.push(("gap", n(rounded(num(node, "itemSpacing")))));
    }
    let primary = text_at(node, "primaryAxisAlign").unwrap_or_default();
    if primary != "MIN" {
        let value = match primary.as_str() {
            "CENTER" => s("center"),
            "MAX" => s("end"),
            "SPACE_BETWEEN" => s("space_between"),
            "SPACE_AROUND" => s("space_around"),
            _ => JsValue::Undefined,
        };
        fields.push(("justifyContent", value));
    }
    let counter = text_at(node, "counterAxisAlign").unwrap_or_default();
    if counter != "MIN" {
        let value = match counter.as_str() {
            "CENTER" => s("center"),
            "MAX" => s("end"),
            "STRETCH" => s("stretch"),
            "BASELINE" => s("baseline"),
            _ => JsValue::Undefined,
        };
        fields.push(("alignItems", value));
    }
    let padding: Vec<JsValue> = ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"]
        .iter()
        .map(|key| {
            state.variable_or(
                node,
                key,
                get(node, key).cloned().unwrap_or(JsValue::Undefined),
            )
        })
        .collect();
    if padding
        .iter()
        .any(|v| !matches!(v, JsValue::Number(x) if *x == 0.0))
    {
        fields.push(("padding", JsValue::Array(padding)));
    }
    if bool_at(node, "strokesIncludedInLayout") {
        fields.push(("layoutIncludeStroke", JsValue::Bool(true)));
    }
    fields
}

/// `sizing(state, node, axis)`.
fn sizing(state: &State<'_>, node: &JsValue, axis: &str) -> Option<JsValue> {
    let typed = state.graph.node(&key_of(node))?;
    match state.graph.layout_sizing(typed, axis) {
        "FILL" => Some(s("fill_container")),
        "HUG" => Some(s("fit_content")),
        _ => None,
    }
}

fn layout_sizing(state: &State<'_>, node: &JsValue, axis: &str) -> &'static str {
    state
        .graph
        .node(&key_of(node))
        .map_or("FIXED", |typed| state.graph.layout_sizing(typed, axis))
}

/// `penPluginFields(node, result)`.
fn pen_plugin_fields(node: &JsValue, result: &mut JsValue) {
    for entry in array_at(node, "pluginData").unwrap_or(&[]) {
        if text_at(entry, "pluginId").as_deref() != Some("pen") {
            continue;
        }
        let key = text_at(entry, "key").unwrap_or_default();
        let Some((_, field)) = PEN_PLUGIN_FIELDS.iter().find(|(k, _)| *k == key) else {
            continue;
        };
        let JsValue::String(text) = get(entry, "value").unwrap_or(&JsValue::Undefined) else {
            continue;
        };
        // A corrupt field is skipped (TS logs a console warning).
        let Some(value) = pd::parse_json(text) else {
            continue;
        };
        set(result, field, value);
    }
}

/// `nodeType(node)`.
fn node_type(kind: &str) -> &'static str {
    match kind {
        "RECTANGLE" | "ROUNDED_RECTANGLE" => "rectangle",
        "ELLIPSE" => "ellipse",
        "POLYGON" | "STAR" => "polygon",
        "GROUP" | "BOOLEAN_OPERATION" => "group",
        "TEXT" => "text",
        "VECTOR" => "path",
        "LINE" => "line",
        "STICKY" => "note",
        _ => "frame",
    }
}

/// `textFields(state, node)`.
fn text_fields(state: &State<'_>, node: &JsValue) -> Vec<(&'static str, JsValue)> {
    if kind(node) != "TEXT" {
        return Vec::new();
    }
    let mut fields = vec![(
        "content",
        get(node, "text").cloned().unwrap_or(JsValue::Undefined),
    )];
    let family = get(node, "fontFamily")
        .cloned()
        .unwrap_or(JsValue::Undefined);
    if text_at(node, "fontFamily").as_deref() != Some("Inter") {
        fields.push(("fontFamily", state.variable_or(node, "fontFamily", family)));
    }
    let size = num(node, "fontSize");
    if size != 14.0 {
        fields.push((
            "fontSize",
            state.variable_or(node, "fontSize", n(rounded(size))),
        ));
    }
    let weight = state.variable_or(
        node,
        "fontWeight",
        get(node, "fontWeight")
            .cloned()
            .unwrap_or(JsValue::Undefined),
    );
    if matches!(weight, JsValue::String(_)) || num(node, "fontWeight") != 400.0 {
        fields.push(("fontWeight", weight));
    }
    if bool_at(node, "italic") {
        fields.push(("fontStyle", s("italic")));
    }
    let horizontal = text_at(node, "textAlignHorizontal").unwrap_or_default();
    if horizontal != "LEFT" {
        let value = match horizontal.as_str() {
            "CENTER" => s("center"),
            "RIGHT" => s("right"),
            "JUSTIFIED" => s("justify"),
            _ => JsValue::Undefined,
        };
        fields.push(("textAlign", value));
    }
    let vertical = text_at(node, "textAlignVertical").unwrap_or_default();
    if vertical != "TOP" {
        let value = match vertical.as_str() {
            "CENTER" => s("middle"),
            "BOTTOM" => s("bottom"),
            _ => JsValue::Undefined,
        };
        fields.push(("textAlignVertical", value));
    }
    let font_size = num(node, "fontSize");
    if let Some(line_height) = get(node, "lineHeight").filter(|l| js_value::ops::truthy(l)) {
        let value = num(line_height, "value");
        let multiple = if text_at(line_height, "unit").as_deref() != Some("PIXELS") {
            Some(rounded(value / 100.0))
        } else if font_size > 0.0 {
            Some(rounded(value / font_size))
        } else {
            None
        };
        if let Some(m) = multiple {
            fields.push(("lineHeight", n(m)));
        }
    }
    let spacing = get(node, "letterSpacing")
        .cloned()
        .unwrap_or(JsValue::Undefined);
    let spacing_value = num(&spacing, "value");
    if spacing_value != 0.0 {
        let pixels = if text_at(&spacing, "unit").as_deref() == Some("PIXELS") {
            spacing_value
        } else {
            (spacing_value / 100.0) * font_size
        };
        fields.push(("letterSpacing", n(rounded(pixels))));
    }
    match text_at(node, "textAutoResize").as_deref() {
        Some("HEIGHT") => fields.push(("textGrowth", s("fixed-width"))),
        Some("NONE" | "TRUNCATE") => fields.push(("textGrowth", s("fixed-width-height"))),
        _ => {}
    }
    let link = array_at(node, "styleRuns")
        .unwrap_or(&[])
        .iter()
        .find_map(|run| {
            let hyperlink = get(run, "style").and_then(|st| get(st, "hyperlink"))?;
            (text_at(hyperlink, "type").as_deref() == Some("URL")).then(|| {
                get(hyperlink, "value")
                    .cloned()
                    .unwrap_or(JsValue::Undefined)
            })
        });
    if let Some(href) = link {
        fields.push(("href", href));
    }
    fields
}

/// `cornerFields(state, node)`.
fn corner_fields(state: &State<'_>, node: &JsValue) -> Vec<(&'static str, JsValue)> {
    let corner = |key: &str| state.variable_or(node, key, n(rounded(num(node, key))));
    if bool_at(node, "independentCorners") {
        return vec![(
            "cornerRadius",
            JsValue::Array(vec![
                corner("topLeftRadius"),
                corner("topRightRadius"),
                corner("bottomRightRadius"),
                corner("bottomLeftRadius"),
            ]),
        )];
    }
    let radius = corner("cornerRadius");
    if matches!(radius, JsValue::Number(x) if x == 0.0) {
        Vec::new()
    } else {
        vec![("cornerRadius", radius)]
    }
}

/// `shapeFields(node)`.
fn shape_fields(node: &JsValue) -> Vec<(&'static str, JsValue)> {
    let k = kind(node);
    if k == "ELLIPSE"
        && let Some(arc) = get(node, "arcData").filter(|a| js_value::ops::truthy(a))
    {
        let start = num(arc, "startingAngle");
        let end = num(arc, "endingAngle");
        let pi = std::f64::consts::PI;
        return vec![
            ("innerRadius", n(rounded(num(arc, "innerRadius")))),
            ("startAngle", n(rounded((-start * 180.0) / pi))),
            ("sweepAngle", n(rounded(-((end - start) * 180.0) / pi))),
        ];
    }
    if (k == "POLYGON" || k == "STAR") && num(node, "pointCount") != 3.0 {
        return vec![(
            "polygonCount",
            get(node, "pointCount")
                .cloned()
                .unwrap_or(JsValue::Undefined),
        )];
    }
    Vec::new()
}

/// `themeFields(state, node)`.
fn theme_fields(state: &State<'_>, node: &JsValue) -> Option<JsValue> {
    let mut theme = JsObject::new();
    for (collection_id, mode_id) in crate::read::js::entries(get(node, "variableModes")?) {
        let Some(collection) = state.collection(&collection_id) else {
            continue;
        };
        let mode = array_at(collection, "modes")
            .unwrap_or(&[])
            .iter()
            .find(|m| get(m, "modeId") == Some(mode_id));
        if let Some(mode) = mode {
            let name = js_string(get(collection, "name").unwrap_or(&JsValue::Undefined));
            theme.insert(
                &crate::read::js::text_units(&name)[..],
                get(mode, "name").cloned().unwrap_or(JsValue::Undefined),
            );
        }
    }
    (!theme.is_empty()).then_some(JsValue::Object(theme))
}

fn assign(result: &mut JsValue, entries: Vec<(&'static str, JsValue)>) {
    for (key, value) in entries {
        set(result, key, value);
    }
}

/// `basicNodeFields(state, node, result)`.
fn basic_node_fields(state: &mut State<'_>, node: &JsValue, result: &mut JsValue) {
    if bool_at(node, "name") {
        set(
            result,
            "name",
            get(node, "name").cloned().unwrap_or(JsValue::Undefined),
        );
    }
    let (x, y) = pen_coordinates(state.graph, node);
    if x != 0.0 {
        set(result, "x", n(rounded(x)));
    }
    if y != 0.0 {
        set(result, "y", n(rounded(y)));
    }
    let width = sizing(state, node, "HORIZONTAL").unwrap_or_else(|| n(rounded(num(node, "width"))));
    let width = state.variable_or(node, "width", width);
    set(result, "width", width);
    let height = sizing(state, node, "VERTICAL").unwrap_or_else(|| n(rounded(num(node, "height"))));
    let height = state.variable_or(node, "height", height);
    set(result, "height", height);
    if !bool_at(node, "visible") {
        set(result, "enabled", JsValue::Bool(false));
    }
    let opacity = num(node, "opacity");
    if opacity != 1.0 {
        set(result, "opacity", n(rounded(opacity)));
    }
    let rotation = num(node, "rotation");
    let (flip_x, flip_y) = (bool_at(node, "flipX"), bool_at(node, "flipY"));
    if rotation != 0.0 {
        set(
            result,
            "rotation",
            n(rounded(if flip_x != flip_y {
                rotation
            } else {
                -rotation
            })),
        );
    }
    if flip_x {
        set(result, "flipX", JsValue::Bool(true));
    }
    if flip_y {
        set(result, "flipY", JsValue::Bool(true));
    }
    if let Some(theme) = theme_fields(state, node) {
        set(result, "theme", theme);
    }
    let fills = array_at(node, "fills").unwrap_or(&[]).to_vec();
    if let Some(fill) = paints_of(state, node, "fills", &fills) {
        set(result, "fill", fill);
    }
    if bool_at(node, "clipsContent") {
        set(result, "clip", JsValue::Bool(true));
    }
    let strokes = strokes_of(state, node);
    assign(result, strokes);
    assign(result, layout_fields(state, node));
    assign(result, corner_fields(state, node));
    assign(result, text_fields(state, node));
    assign(result, shape_fields(node));
}

/// `readIconOrigin(node)`.
fn icon_override(g: &Graph, component_id: Option<String>) -> Option<JsValue> {
    let node = load(g, &component_id?)?;
    let key = "pen/pen/iconOrigin";
    let stored = array_at(&node, "pluginData")?.iter().find(|e| {
        text_at(e, "pluginId").as_deref() == Some("pen")
            && text_at(e, "key").as_deref() == Some(key)
    })?;
    let JsValue::String(text) = get(stored, "value")? else {
        return None;
    };
    let origin = pd::parse_json(text)?;
    let JsValue::Object(fields) = &origin else {
        return None;
    };
    let non_empty = |v: &JsValue| matches!(v, JsValue::String(t) if !t.is_empty());
    let library = fields.get("library");
    if library.is_some_and(|l| !matches!(l, JsValue::Undefined) && !non_empty(l)) {
        return None;
    }
    let icon = fields.get("icon").filter(|i| non_empty(i))?;
    let weight = fields.get("weight");
    if weight.is_some_and(|w| !matches!(w, JsValue::Undefined | JsValue::Number(_))) {
        return None;
    }
    let mut out = obj(vec![("icon", icon.clone())]);
    if let Some(l) = library.filter(|l| js_value::ops::truthy(l)) {
        set(&mut out, "library", l.clone());
    }
    if let Some(w @ JsValue::Number(_)) = weight {
        set(&mut out, "weight", w.clone());
    }
    Some(out)
}

/// The fields of an override's `Set` (or `Map`) of field names.
fn field_names(value: &JsValue) -> Vec<String> {
    match value {
        JsValue::Set(items) => items.iter().map(js_string).collect(),
        JsValue::Map(entries) => entries.iter().map(|(k, _)| js_string(k)).collect(),
        JsValue::Object(o) => o.keys().map(crate::read::js::units_text).collect(),
        _ => Vec::new(),
    }
}

/// `instanceOverrides.descendants` of a node: `(copy id, fields)` in insertion order.
fn descendant_overrides(node: &JsValue) -> Vec<(String, Vec<String>)> {
    let Some(descendants) = get(node, "instanceOverrides").and_then(|o| get(o, "descendants"))
    else {
        return Vec::new();
    };
    match descendants {
        JsValue::Map(entries) => entries
            .iter()
            .map(|(k, v)| (js_string(k), field_names(v)))
            .collect(),
        JsValue::Object(o) => o
            .iter()
            .map(|(k, v)| (crate::read::js::units_text(k), field_names(v)))
            .collect(),
        _ => Vec::new(),
    }
}

/// `overrideFieldsFor(state, copy, overrides)`.
fn override_fields_for(state: &mut State<'_>, copy: &JsValue, overrides: &[String]) -> JsValue {
    let saved = state.drops;
    let warnings = state.warnings.len();
    let details = state.details.len();
    let own = write_node(state, copy);
    state.drops = saved;
    state.warnings.truncate(warnings);
    state.details.truncate(details);
    let mut out = obj(vec![]);
    let JsValue::Object(own_fields) = &own else {
        return out;
    };
    for &field in PEN_PROPERTY_FIELDS {
        if PEN_DENIED_OVERRIDE_FIELDS.contains(&field) || !own_fields.contains_key(field) {
            continue;
        }
        if field == "width" || field == "height" {
            let axis = if field == "width" {
                "HORIZONTAL"
            } else {
                "VERTICAL"
            };
            if layout_sizing(state, copy, axis) != "FIXED" {
                continue;
            }
        }
        let value = own_fields.get(field).cloned().unwrap_or(JsValue::Undefined);
        let probe = obj(vec![(field, value.clone())]);
        if !crate::read::props::fields_set_by(&probe)
            .iter()
            .any(|key| overrides.contains(key))
        {
            continue;
        }
        set(&mut out, field, value);
    }
    out
}

fn merge_override(entries: &mut JsValue, path: &str, fields: &JsValue) {
    let mut merged = get(entries, path)
        .filter(|e| matches!(e, JsValue::Object(_)))
        .cloned()
        .unwrap_or_else(|| obj(vec![]));
    for (key, value) in crate::read::js::entries(fields) {
        set(&mut merged, &key, value.clone());
    }
    set(entries, path, merged);
}

fn copy_paths(
    g: &Graph,
    component_id: &str,
    instance_id: &str,
    base: &str,
) -> Option<Vec<(String, String)>> {
    load(g, component_id)?;
    let definition = children(g, &js(component_id));
    let copies = children(g, &js(instance_id));
    if definition.len() != copies.len() {
        return None;
    }
    let mut paths = Vec::new();
    for (authored, copy) in definition.iter().zip(&copies) {
        let path = format!("{base}{}", id_of(authored));
        crate::read::set_entry(&mut paths, &id_of(copy), path.clone());
        if kind(copy) != "INSTANCE" {
            for (id, value) in copy_paths(g, &id_of(authored), &id_of(copy), &format!("{path}/"))? {
                crate::read::set_entry(&mut paths, &id, value);
            }
        }
    }
    Some(paths)
}

fn authored_component_id(g: &Graph, component_id: &str) -> Option<String> {
    let mut node = load(g, component_id);
    for _ in 0..8 {
        let current = node?;
        match kind(&current).as_str() {
            "COMPONENT" => return Some(id_of(&current)),
            "INSTANCE" => {}
            _ => return None,
        }
        let next = text_at(&current, "componentId").filter(|c| !c.is_empty())?;
        node = load(g, &next);
    }
    None
}

/// `collect(instance, componentId)` of `instanceDescendants`: the entries, or None when a
/// layer cannot be named.
fn collect(state: &mut State<'_>, instance: &JsValue, component_id: &str) -> Option<JsValue> {
    let authored = authored_component_id(state.graph, component_id)?;
    let paths = copy_paths(state.graph, &authored, &id_of(instance), "")?;
    let mut entries = obj(vec![]);
    let mut swapped: Vec<String> = Vec::new();
    let mut unrepresentable = false;
    for (copy_id, overrides) in descendant_overrides(instance) {
        let path = paths
            .iter()
            .find(|(k, _)| *k == copy_id)
            .map(|(_, v)| v.clone());
        let copy = load(state.graph, &copy_id);
        let (Some(path), Some(copy)) = (path, copy) else {
            state.drops.overrides += 1;
            continue;
        };
        if overrides.iter().any(|o| o == "componentId") {
            let Some(icon) = icon_override(state.graph, text_at(&copy, "componentId")) else {
                unrepresentable = true;
                continue;
            };
            state.drops.overrides += u32::try_from(descendant_overrides(&copy).len()).unwrap_or(0);
            let mut entry = icon;
            let fields = override_fields_for(state, &copy, &overrides);
            for (key, value) in crate::read::js::entries(&fields) {
                set(&mut entry, &key, value.clone());
            }
            set(&mut entries, &path, entry);
            swapped.push(copy_id);
            continue;
        }
        let fields = override_fields_for(state, &copy, &overrides);
        if !crate::read::js::keys(&fields).is_empty() {
            merge_override(&mut entries, &path, &fields);
        }
    }
    for (copy_id, path) in &paths {
        if swapped.contains(copy_id) {
            continue;
        }
        let Some(copy) = load(state.graph, copy_id) else {
            continue;
        };
        let Some(copy_component) = text_at(&copy, "componentId").filter(|c| !c.is_empty()) else {
            continue;
        };
        if kind(&copy) != "INSTANCE" {
            continue;
        }
        let nested = authored_component_id(state.graph, &copy_component);
        if !nested.is_some_and(|n| state.written.contains(&n)) {
            state.drops.overrides += u32::try_from(descendant_overrides(&copy).len()).unwrap_or(0);
            continue;
        }
        let Some(deeper) = collect(state, &copy, &copy_component) else {
            unrepresentable = true;
            continue;
        };
        for (sub, value) in crate::read::js::entries(&deeper) {
            merge_override(&mut entries, &format!("{path}/{sub}"), value);
        }
    }
    (!unrepresentable).then_some(entries)
}

/// `semanticNodeFields(state, node, result)`: true when the node is written as a ref.
fn semantic_node_fields(state: &mut State<'_>, node: &JsValue, result: &mut JsValue) -> bool {
    let k = kind(node);
    if k == "TEXT"
        && text_at(node, "textAutoResize").as_deref() == Some("WIDTH_AND_HEIGHT")
        && layout_sizing(state, node, "HORIZONTAL") == "HUG"
    {
        set(result, "width", s("fit_content"));
    }
    if k == "STICKY" {
        let body = state
            .graph
            .sticky_sublayers(&key_of(node))
            .and_then(|(body, _)| load_key(state.graph, &body));
        let content = body
            .and_then(|b| get(&b, "text").cloned())
            .unwrap_or_else(|| s(""));
        set(result, "content", content);
    }
    pen_plugin_fields(node, result);
    let mut effects = Vec::new();
    for effect in array_at(node, "effects").unwrap_or(&[]) {
        match kind(effect).as_str() {
            "DROP_SHADOW" | "INNER_SHADOW" | "LAYER_BLUR" | "BACKGROUND_BLUR" => {
                effects.push(effect_of(effect))
            }
            "NOISE" | "TEXTURE" => state.drops.effects += 1,
            _ => {}
        }
    }
    if effects.len() == 1 {
        set(result, "effect", effects.remove(0));
    } else if !effects.is_empty() {
        set(result, "effect", JsValue::Array(effects));
    }
    if k == "COMPONENT" || k == "COMPONENT_SET" {
        set(result, "reusable", JsValue::Bool(true));
    }
    let component = text_at(node, "componentId").filter(|c| !c.is_empty());
    if k == "INSTANCE"
        && let Some(component) = component
        && (state.written.contains(&component) || state.imported.contains(&component))
    {
        let Some(descendants) = collect(state, node, &component) else {
            state.drops.swaps += 1;
            return false;
        };
        set(result, "type", s("ref"));
        set(result, "ref", s(&component));
        if !crate::read::js::keys(&descendants).is_empty() {
            set(result, "descendants", descendants);
        }
        return true;
    }
    false
}

fn path_number(value: f64) -> String {
    let value = if value == 0.0 { 0.0 } else { value };
    js_json::number_to_string(value)
}

struct Network<'a> {
    vertices: &'a [JsValue],
    segments: &'a [JsValue],
}

impl Network<'_> {
    fn segment(&self, index: usize) -> (usize, usize, (f64, f64), (f64, f64)) {
        let seg = self
            .segments
            .get(index)
            .cloned()
            .unwrap_or(JsValue::Undefined);
        let at = |key: &str| number_at(&seg, key).map_or(0, |v| v as usize);
        let point = |key: &str| {
            let p = get(&seg, key).cloned().unwrap_or(JsValue::Undefined);
            (num(&p, "x"), num(&p, "y"))
        };
        (
            at("start"),
            at("end"),
            point("tangentStart"),
            point("tangentEnd"),
        )
    }

    fn vertex(&self, index: usize) -> (f64, f64) {
        let v = self
            .vertices
            .get(index)
            .cloned()
            .unwrap_or(JsValue::Undefined);
        (num(&v, "x"), num(&v, "y"))
    }

    fn directed(&self, index: usize, forward: bool) -> (String, usize) {
        let (start, end, ts, te) = self.segment(index);
        let (from, to) = if forward { (start, end) } else { (end, start) };
        let a = self.vertex(from);
        let b = self.vertex(to);
        let (t0, t1) = if forward { (ts, te) } else { (te, ts) };
        if t0.0 == 0.0 && t0.1 == 0.0 && t1.0 == 0.0 && t1.1 == 0.0 {
            return (format!("L{} {}", path_number(b.0), path_number(b.1)), to);
        }
        (
            format!(
                "C{} {} {} {} {} {}",
                path_number(a.0 + t0.0),
                path_number(a.1 + t0.1),
                path_number(b.0 + t1.0),
                path_number(b.1 + t1.1),
                path_number(b.0),
                path_number(b.1)
            ),
            to,
        )
    }
}

/// `networkToSVGPath(network)` (geometry.ts:106).
fn network_to_svg_path(network: &JsValue) -> String {
    let net = Network {
        vertices: array_at(network, "vertices").unwrap_or(&[]),
        segments: array_at(network, "segments").unwrap_or(&[]),
    };
    let mut parts: Vec<String> = Vec::new();
    let mut in_region: Vec<usize> = Vec::new();
    for region in array_at(network, "regions").unwrap_or(&[]) {
        for loop_ in array_at(region, "loops").unwrap_or(&[]) {
            let JsValue::Array(indexes) = loop_ else {
                continue;
            };
            let indexes: Vec<usize> = indexes
                .iter()
                .map(|i| match i {
                    JsValue::Number(x) => *x as usize,
                    _ => 0,
                })
                .collect();
            let Some(&first_index) = indexes.first() else {
                continue;
            };
            let (fs, fe, _, _) = net.segment(first_index);
            let mut current = if indexes.len() == 1 {
                fs
            } else {
                let (ss, se, _, _) = net.segment(indexes[1]);
                if fe == ss || fe == se { fs } else { fe }
            };
            let start = net.vertex(current);
            parts.push(format!(
                "M{} {}",
                path_number(start.0),
                path_number(start.1)
            ));
            for &index in &indexes {
                let (s0, _, _, _) = net.segment(index);
                let (command, end) = net.directed(index, s0 == current);
                parts.push(command);
                current = end;
                in_region.push(index);
            }
            parts.push("Z".into());
        }
    }
    let mut used = in_region.clone();
    let mut degree: Vec<(usize, Vec<usize>)> = Vec::new();
    for index in 0..net.segments.len() {
        if in_region.contains(&index) {
            continue;
        }
        let (start, end, _, _) = net.segment(index);
        for vertex in [start, end] {
            match degree.iter_mut().find(|(v, _)| *v == vertex) {
                Some((_, list)) => list.push(index),
                None => degree.push((vertex, vec![index])),
            }
        }
    }
    loop {
        let unused: Vec<&(usize, Vec<usize>)> = degree
            .iter()
            .filter(|(_, indexes)| indexes.iter().any(|i| !used.contains(i)))
            .collect();
        let Some(first) = unused.first() else {
            break;
        };
        let start = unused
            .iter()
            .find(|(_, indexes)| indexes.len() == 1)
            .unwrap_or(first)
            .0;
        let vertex = net.vertex(start);
        parts.push(format!(
            "M{} {}",
            path_number(vertex.0),
            path_number(vertex.1)
        ));
        let mut current = start;
        loop {
            let next = degree
                .iter()
                .find(|(v, _)| *v == current)
                .and_then(|(_, list)| list.iter().find(|i| !used.contains(i)).copied());
            let Some(next) = next else {
                break;
            };
            used.push(next);
            let (s0, _, _, _) = net.segment(next);
            let (command, end) = net.directed(next, s0 == current);
            parts.push(command);
            current = end;
        }
    }
    parts.concat()
}

/// `writeNode(state, node)`.
fn write_node(state: &mut State<'_>, node: &JsValue) -> JsValue {
    if text_at(node, "horizontalConstraint").as_deref() != Some("MIN")
        || text_at(node, "verticalConstraint").as_deref() != Some("MIN")
    {
        state.drops.constraints += 1;
    }
    if text_at(node, "overflowDirection").as_deref() != Some("NONE") {
        state.drops.scroll += 1;
    }
    if !array_at(node, "layoutGrids").unwrap_or(&[]).is_empty() {
        state.drops.layout_grids += 1;
    }
    if !array_at(node, "fontFeatures").unwrap_or(&[]).is_empty() {
        state.drops.font_features += 1;
    }
    let k = kind(node);
    let mut result = obj(vec![
        ("id", JsValue::String(key_of(node).0)),
        ("type", s(node_type(&k))),
    ]);
    if let Some(status) = get(node, "status").filter(|st| !matches!(st, JsValue::Null)) {
        set(&mut result, "status", status.clone());
    }
    basic_node_fields(state, node, &mut result);
    if semantic_node_fields(state, node, &mut result) {
        return result;
    }
    if k == "VECTOR"
        && let Some(network) = get(node, "vectorNetwork").filter(|v| js_value::ops::truthy(v))
        && !array_at(network, "segments").unwrap_or(&[]).is_empty()
    {
        let geometry = network_to_svg_path(network);
        if !geometry.is_empty() {
            set(&mut result, "geometry", s(&geometry));
            set(
                &mut result,
                "viewBox",
                JsValue::Array(vec![
                    n(0.0),
                    n(0.0),
                    n(rounded(num(node, "width"))),
                    n(rounded(num(node, "height"))),
                ]),
            );
            let winding = array_at(network, "regions")
                .and_then(|r| r.first())
                .and_then(|r| text_at(r, "windingRule"));
            if winding.as_deref() == Some("EVENODD") {
                set(&mut result, "fillRule", s("evenodd"));
            }
        }
    }
    if k != "STICKY" {
        let list: Vec<JsValue> = children(state.graph, &key_of(node))
            .iter()
            .filter(|c| !internal_only(c))
            .map(|c| write_node(state, c))
            .collect();
        if !list.is_empty() {
            set(&mut result, "children", JsValue::Array(list));
        }
    }
    result
}

/// `writtenNodeIds(graph)`.
pub fn written_node_ids(g: &Graph) -> Vec<String> {
    fn visit(g: &Graph, node: &SceneNode, ids: &mut WrittenIds) {
        if bool_truthy(&node.internal_only) {
            return;
        }
        let id = node.id.value().map(|id| crate::read::js::units_text(&id.0));
        let id = id.unwrap_or_default();
        if ids.seen.insert(id.clone()) {
            ids.list.push(id);
        }
        let kind = node.type_.value().map_or("", |kind| kind.as_str());
        if kind == "STICKY" || kind == "INSTANCE" {
            return;
        }
        for child in node
            .id
            .value()
            .map(|id| g.get_children(id))
            .unwrap_or_default()
        {
            if let Some(child) = g.node(&child) {
                visit(g, child, ids);
            }
        }
    }
    let mut ids = WrittenIds::default();
    for page in g.get_pages(false) {
        for id in g.get_children(&page) {
            if let Some(node) = g.node(&id) {
                visit(g, node, &mut ids);
            }
        }
    }
    ids.list
}

fn variable_value(v: &scene_graph::scene::variables::model::Variable) -> JsValue {
    let mut values = JsObject::new();
    for (mode, value) in &v.values_by_mode.0 {
        values.insert(&mode.0[..], var_value(value));
    }
    let mut out = obj(vec![
        ("id", JsValue::String(v.id.0.clone())),
        ("name", JsValue::String(v.name.0.clone())),
        ("type", s(v.type_.as_str())),
        ("collectionId", JsValue::String(v.collection_id.0.clone())),
        ("valuesByMode", JsValue::Object(values)),
    ]);
    for (key, value) in &v.rest {
        if let JsValue::Object(o) = &mut out {
            o.insert(&key.0[..], value.clone());
        }
    }
    out
}

/// A variable value as `variableScalar` reads it: an alias, a colour or a scalar; anything else
/// is a `{}` that writes as `''`.
fn var_value(value: &scene_graph::scene::variables::model::VarValue) -> JsValue {
    use scene_graph::scene::variables::model::VarValue;
    match value {
        VarValue::Undefined => JsValue::Undefined,
        VarValue::Num(x) => n(*x),
        VarValue::Str(t) => JsValue::String(t.0.clone()),
        VarValue::Bool(b) => JsValue::Bool(*b),
        VarValue::Color(c) => js_value::from_marker_json(&crate::read::js::stringify(&color_js(c)))
            .unwrap_or(JsValue::Undefined),
        VarValue::Alias(id) => obj(vec![("aliasId", JsValue::String(id.0.clone()))]),
        _ => obj(vec![]),
    }
}

fn color_js(c: &scene_graph::types::Color) -> JsValue {
    crate::read::js::color(c.r, c.g, c.b, c.a)
}

fn collection_value(c: &scene_graph::scene::variables::model::Collection) -> JsValue {
    let modes: Vec<JsValue> = c
        .modes
        .iter()
        .map(|m| {
            let mut mode = obj(vec![
                ("modeId", JsValue::String(m.mode_id.0.clone())),
                ("name", JsValue::String(m.name.0.clone())),
            ]);
            if let scene_graph::types::Field::Value(cond) = &m.condition {
                set(&mut mode, "condition", JsValue::String(cond.0.clone()));
            }
            mode
        })
        .collect();
    obj(vec![
        ("id", JsValue::String(c.id.0.clone())),
        ("name", JsValue::String(c.name.0.clone())),
        ("modes", JsValue::Array(modes)),
    ])
}

/// `variableScalar(value, state)`.
fn variable_scalar(state: &State<'_>, value: Option<&JsValue>) -> JsValue {
    match value {
        None | Some(JsValue::Undefined) => s(""),
        Some(JsValue::Object(o)) if o.contains_key("aliasId") => {
            let id = js_string(o.get("aliasId").unwrap_or(&JsValue::Undefined));
            state.variable(&id).map_or_else(
                || s(""),
                |v| {
                    s(&format!(
                        "${}",
                        js_string(get(v, "name").unwrap_or(&JsValue::Undefined))
                    ))
                },
            )
        }
        Some(color @ JsValue::Object(o)) => {
            if o.contains_key("r") {
                color_value(color)
            } else {
                s("")
            }
        }
        Some(other) => other.clone(),
    }
}

fn locale_sorted(list: &[(String, JsValue)]) -> Vec<JsValue> {
    let mut items: Vec<JsValue> = list.iter().map(|(_, v)| v.clone()).collect();
    let name = |v: &JsValue| match get(v, "name") {
        Some(JsValue::String(t)) => t.clone(),
        _ => Vec::new(),
    };
    items.sort_by(|a, b| {
        let order = scene_graph::scene::components::locale_compare(&name(a), &name(b));
        order.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
    });
    items
}

fn variable_type(kind: &str) -> &'static str {
    match kind {
        "COLOR" => "color",
        "FLOAT" => "number",
        "BOOLEAN" => "boolean",
        _ => "string",
    }
}

/// `variablesOf(state)`.
fn variables_of(state: &State<'_>) -> Option<JsValue> {
    if state.variables.is_empty() {
        return None;
    }
    let mut out = JsObject::new();
    for variable in locale_sorted(&state.variables) {
        let collection = state.collection(&text_at(&variable, "collectionId").unwrap_or_default());
        let modes = collection.and_then(|c| array_at(c, "modes")).unwrap_or(&[]);
        let values = get(&variable, "valuesByMode")
            .cloned()
            .unwrap_or(JsValue::Undefined);
        let syntax = get(&variable, "codeSyntax")
            .filter(|c| js_value::ops::truthy(c))
            .cloned();
        let kind = s(variable_type(
            &text_at(&variable, "type").unwrap_or_default(),
        ));
        let mut entry = if modes.len() <= 1 {
            let mode_id = modes
                .first()
                .and_then(|m| text_at(m, "modeId"))
                .unwrap_or_default();
            obj(vec![
                ("type", kind),
                ("value", variable_scalar(state, get(&values, &mode_id))),
            ])
        } else {
            let collection_name = collection
                .and_then(|c| get(c, "name"))
                .cloned()
                .unwrap_or_else(|| s("Mode"));
            let list: Vec<JsValue> = modes
                .iter()
                .enumerate()
                .map(|(index, mode)| {
                    let mode_id = text_at(mode, "modeId").unwrap_or_default();
                    let mut item = obj(vec![(
                        "value",
                        variable_scalar(state, get(&values, &mode_id)),
                    )]);
                    if index > 0 {
                        let mut theme = JsObject::new();
                        theme.insert(
                            &crate::read::js::text_units(&js_string(&collection_name))[..],
                            get(mode, "name").cloned().unwrap_or(JsValue::Undefined),
                        );
                        set(&mut item, "theme", JsValue::Object(theme));
                    }
                    item
                })
                .collect();
            obj(vec![("type", kind), ("value", JsValue::Array(list))])
        };
        if let Some(syntax) = syntax {
            set(&mut entry, "codeSyntax", syntax);
        }
        out.insert(
            &crate::read::js::text_units(&js_string(
                get(&variable, "name").unwrap_or(&JsValue::Undefined),
            ))[..],
            entry,
        );
    }
    Some(JsValue::Object(out))
}

/// `themesOf(state)`.
fn themes_of(state: &State<'_>) -> Option<JsValue> {
    if state.collections.is_empty() {
        return None;
    }
    let mut out = JsObject::new();
    for collection in locale_sorted(&state.collections) {
        let names: Vec<JsValue> = array_at(&collection, "modes")
            .unwrap_or(&[])
            .iter()
            .map(|m| get(m, "name").cloned().unwrap_or(JsValue::Undefined))
            .collect();
        out.insert(
            &crate::read::js::text_units(&js_string(
                get(&collection, "name").unwrap_or(&JsValue::Undefined),
            ))[..],
            JsValue::Array(names),
        );
    }
    Some(JsValue::Object(out))
}

/// `modeConditionsOf(state)`.
fn mode_conditions_of(state: &State<'_>) -> Option<JsValue> {
    let mut out = JsObject::new();
    for (_, collection) in &state.collections {
        let mut modes = JsObject::new();
        for mode in array_at(collection, "modes").unwrap_or(&[]) {
            if let Some(condition) = get(mode, "condition").filter(|c| js_value::ops::truthy(c)) {
                modes.insert(
                    &crate::read::js::text_units(&js_string(
                        get(mode, "name").unwrap_or(&JsValue::Undefined),
                    ))[..],
                    condition.clone(),
                );
            }
        }
        if !modes.is_empty() {
            out.insert(
                &crate::read::js::text_units(&js_string(
                    get(collection, "name").unwrap_or(&JsValue::Undefined),
                ))[..],
                JsValue::Object(modes),
            );
        }
    }
    (!out.is_empty()).then_some(JsValue::Object(out))
}

fn root_plugin_value(g: &Graph, key: &str) -> Option<JsValue> {
    let root = load_key(g, g.root_id())?;
    let entry = array_at(&root, "pluginData")?.iter().find(|e| {
        matches!(
            text_at(e, "pluginId").as_deref(),
            Some("pairdraw" | "open-pencil")
        ) && text_at(e, "key").as_deref() == Some(key)
    })?;
    let JsValue::String(text) = get(entry, "value")? else {
        return None;
    };
    pd::parse_json(text)
}

/// `readPenImports(graph)`.
pub fn read_pen_imports(g: &Graph) -> Option<JsValue> {
    let value = root_plugin_value(g, "penImports")?;
    let JsValue::Object(o) = &value else {
        return None;
    };
    if o.iter().any(|(_, v)| !matches!(v, JsValue::String(_))) || o.is_empty() {
        return None;
    }
    Some(value)
}

/// `readSourceLibraryPublication(graph)`.
pub fn read_source_library_publication(g: &Graph) -> Option<JsValue> {
    let value = crate::schema::source_library_publication_of(&root_plugin_value(
        g,
        "sourceLibraryPublication",
    )?);
    (!matches!(value, JsValue::Undefined)).then_some(value)
}

/// `penDocumentFromGraph(graph, options)`: the document and its warnings, as text and kinds.
pub fn pen_document_from_graph(g: &Graph) -> Result<(JsValue, Vec<String>, Vec<JsValue>), String> {
    let vars = g.vars();
    let variables: Vec<(String, JsValue)> = g
        .live_variables()
        .iter()
        .filter_map(|id| vars.variables().get(id))
        .map(|v| (crate::read::js::units_text(&v.id.0), variable_value(v)))
        .collect();
    let collections: Vec<(String, JsValue)> = g
        .live_collections()
        .iter()
        .filter_map(|id| vars.collections().get(id))
        .map(|c| (crate::read::js::units_text(&c.id.0), collection_value(c)))
        .collect();
    let imports = read_pen_imports(g);
    let imported = crate::library::imported_component_ids(g, imports.as_ref());
    let mut state = State {
        graph: g,
        variables,
        collections,
        written: written_node_ids(g).into_iter().collect(),
        imported,
        warnings: Vec::new(),
        details: Vec::new(),
        drops: Drops::default(),
    };
    let pages = g.get_pages(false);
    let mut list = Vec::new();
    for page in &pages {
        for node in children(g, page) {
            if !internal_only(&node) {
                list.push(write_node(&mut state, &node));
            }
        }
    }
    let first_name = pages
        .first()
        .and_then(|p| load_key(g, p))
        .and_then(|p| get(&p, "name").cloned())
        .unwrap_or(JsValue::Undefined);
    let mut document = obj(vec![
        ("version", s(PEN_VERSION)),
        ("name", first_name.clone()),
        ("children", JsValue::Array(list)),
    ]);
    if let Some(v) = variables_of(&state) {
        set(&mut document, "variables", v);
    }
    if let Some(t) = themes_of(&state) {
        set(&mut document, "themes", t);
    }
    if let Some(c) = mode_conditions_of(&state) {
        set(&mut document, "modeConditions", c);
    }
    let sources = token_sources(&state);
    if !sources.is_empty() {
        set(&mut document, "tokenSources", JsValue::Array(sources));
    }
    if let Some(memory) = g.read_design_memory() {
        set(&mut document, "designMemory", memory);
    }
    if let Some(statuses) = g.read_stored_status_workflow() {
        set(&mut document, "statuses", statuses);
    }
    if let Some(imports) = imports {
        set(&mut document, "imports", imports);
    }
    if !g.enabled_libraries.is_empty() {
        let bindings: Vec<JsValue> = g.enabled_libraries.values().cloned().collect();
        let enabled = bindings.iter().filter(|b| bool_at(b, "enabled")).count();
        if enabled > 0 {
            state.emit(kind_count(
                "library-definitions",
                u32::try_from(enabled).unwrap_or(0),
            ));
        }
        set(&mut document, "enabledLibraries", JsValue::Array(bindings));
    }
    if let Some(publication) = read_source_library_publication(g) {
        set(&mut document, "sourceLibraryPublication", publication);
    }
    if pages.len() > 1 {
        let name = if matches!(first_name, JsValue::Undefined | JsValue::Null) {
            s("Page 1")
        } else {
            first_name
        };
        state.emit(obj(vec![
            ("kind", s("merged-pages")),
            ("pages", n(pages.len() as f64)),
            ("name", name),
        ]));
    }
    if String::from_utf16_lossy(&g.document_color_space.0) == "display-p3" {
        state.emit(obj(vec![("kind", s("display-p3-colors"))]));
    }
    report_drops(&mut state);
    Ok((document, state.warnings, state.details))
}

/// The token sources `penDocumentFromGraph` refreshes with the graph's current names and modes.
fn token_sources(state: &State<'_>) -> Vec<JsValue> {
    scene_graph::scene::token_sources::read_token_sources(state.graph)
        .into_iter()
        .map(|source| {
            let mut current = JsObject::new();
            if let Some(names) = get(&source, "names") {
                for id in crate::read::js::keys(names) {
                    let Some(variable) = state.variable(&id) else {
                        continue;
                    };
                    let Some(collection) =
                        state.collection(&text_at(variable, "collectionId").unwrap_or_default())
                    else {
                        continue;
                    };
                    current.insert(
                        &crate::read::js::text_units(&id)[..],
                        s(&format!(
                            "{}/{}",
                            js_string(get(collection, "name").unwrap_or(&JsValue::Undefined)),
                            js_string(get(variable, "name").unwrap_or(&JsValue::Undefined))
                        )),
                    );
                }
            }
            let mut modes = match get(&source, "modes") {
                Some(JsValue::Object(o)) => o.clone(),
                _ => JsObject::new(),
            };
            for (_, collection) in &state.collections {
                let mut by_id = JsObject::new();
                for mode in array_at(collection, "modes").unwrap_or(&[]) {
                    by_id.insert(
                        &crate::read::js::text_units(&js_string(
                            get(mode, "modeId").unwrap_or(&JsValue::Undefined),
                        ))[..],
                        get(mode, "name").cloned().unwrap_or(JsValue::Undefined),
                    );
                }
                modes.insert(
                    &crate::read::js::text_units(&js_string(
                        get(collection, "name").unwrap_or(&JsValue::Undefined),
                    ))[..],
                    JsValue::Object(by_id),
                );
            }
            let mut refreshed = source.clone();
            if !current.is_empty() {
                set(&mut refreshed, "currentNames", JsValue::Object(current));
            }
            if !modes.is_empty() {
                set(&mut refreshed, "modes", JsValue::Object(modes));
            }
            refreshed
        })
        .collect()
}

/// `reportDrops(state)`.
fn report_drops(state: &mut State<'_>) {
    let d = state.drops;
    for (kind, count) in [
        ("missing-image-fills", d.images),
        ("flattened-image-tiles", d.tile_images),
        ("dropped-constraints", d.constraints),
        ("dropped-effects", d.effects),
        ("dropped-filters", d.filters),
        ("dropped-scroll", d.scroll),
        ("dropped-font-features", d.font_features),
        ("dropped-layout-grids", d.layout_grids),
        ("dropped-overrides", d.overrides),
        ("flattened-swaps", d.swaps),
    ] {
        if count > 0 {
            state.emit(kind_count(kind, count));
        }
    }
}

fn compare_code_points(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    a.cmp(b)
}

/// `sortKeys(value)`.
fn sort_keys(value: &JsValue) -> JsValue {
    match value {
        JsValue::Array(items) => JsValue::Array(items.iter().map(sort_keys).collect()),
        JsValue::Object(o) => {
            let mut entries: Vec<(&[u16], &JsValue)> = o.iter().collect();
            entries.sort_by(|a, b| compare_code_points(a.0, b.0));
            let mut out = JsObject::new();
            for (key, entry) in entries {
                out.insert(key, sort_keys(entry));
            }
            JsValue::Object(out)
        }
        other => other.clone(),
    }
}

fn leaf(value: &JsValue) -> Vec<u16> {
    match value {
        JsValue::String(units) => {
            let mut out = Vec::new();
            js_json::quote(units, &mut out);
            out
        }
        JsValue::Number(x) if x.is_finite() => {
            js_json::number_to_string(*x).encode_utf16().collect()
        }
        JsValue::Number(_) | JsValue::Null => "null".encode_utf16().collect(),
        other => js_json::stringify(&js_value::to_json(other)),
    }
}

/// `JSON.stringify(value, null, 2)` of a JSON-shaped value, as UTF-16 code units.
fn pretty(value: &JsValue, indent: usize, out: &mut Vec<u16>) {
    let push = |out: &mut Vec<u16>, text: &str| out.extend(text.encode_utf16());
    let pad = |out: &mut Vec<u16>, level: usize| out.extend("  ".repeat(level).encode_utf16());
    match value {
        JsValue::Array(items) => {
            if items.is_empty() {
                push(out, "[]");
                return;
            }
            push(out, "[");
            for (i, item) in items.iter().enumerate() {
                push(out, if i > 0 { ",\n" } else { "\n" });
                pad(out, indent + 1);
                match item {
                    JsValue::Undefined => push(out, "null"),
                    other => pretty(other, indent + 1, out),
                }
            }
            push(out, "\n");
            pad(out, indent);
            push(out, "]");
        }
        JsValue::Object(o) => {
            let kept: Vec<(&[u16], &JsValue)> = o
                .iter()
                .filter(|(_, v)| !matches!(v, JsValue::Undefined))
                .collect();
            if kept.is_empty() {
                push(out, "{}");
                return;
            }
            push(out, "{");
            for (i, (key, item)) in kept.iter().enumerate() {
                push(out, if i > 0 { ",\n" } else { "\n" });
                pad(out, indent + 1);
                out.extend(leaf(&JsValue::String(key.to_vec())));
                push(out, ": ");
                pretty(item, indent + 1, out);
            }
            push(out, "\n");
            pad(out, indent);
            push(out, "}");
        }
        other => out.extend(leaf(other)),
    }
}

/// `stringifyPenDocument(document)` (`write.ts:1161`).
pub fn stringify_pen_document(document: &JsValue) -> Vec<u16> {
    let mut text = Vec::new();
    pretty(&sort_keys(document), 0, &mut text);
    text.push(u16::from(b'\n'));
    text
}

/// `writePenDocument(graph, {warnings, warningDetails})`.
pub fn write_pen_document(g: &Graph) -> Result<Written, String> {
    let (document, warnings, details) = pen_document_from_graph(g)?;
    let text = stringify_pen_document(&document);
    Ok(Written {
        text,
        warnings,
        details,
    })
}
