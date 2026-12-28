//! The editor's left sidebar (slice U3): the view switcher and pages list of `LayersPanel.vue`
//! and `PagesPanel.vue`, the layer tree (`LayerTreeRoot.vue`, `useLayerDrag.ts`), the design
//! panel (`DesignPanel.vue` and its sections), the colour picker and the font picker. The Slint
//! side is `ui/panels.slint`; this module fills its `Panels` global from the editor and answers
//! its callbacks with editor commands (ADR-028).

use crate::shell::language::{fill as fill_slots, native, tr, tr_count};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use core_editor::panel::{
    evaluate_number_expression, panel_number, panel_position, panel_position_change,
    panel_rotation, panel_rotation_change,
};
use scene_graph::types::{
    CharacterStyleOverride, Color, Effect, ExportFormatId, ExportSetting, Field, Fill, JsString,
    LayoutGrid, LayoutGridAlignment, LayoutGridAxis, LayoutGridPattern, NodeField, NodePatch,
    PluginDataEntry, Record, SceneNode, Slot,
};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

use crate::list_rows::ListRows;

use super::paint::{Category, paint_of_stroke};
use super::settings::SettingsPage;
use super::{Shell, layer_icons, layer_tree};
use crate::{
    App, EffectRowData, Fonts, LayerRowData, LayoutGridRowData, Memory, Num, PageRowData,
    PaintRowData, Panels, Typing,
};

/// A row of the layer tree.
const ROW_HEIGHT: f64 = layer_tree::ROW_HEIGHT as f64;

/// What the sidebar keeps between refreshes.
#[derive(Default)]
pub struct PanelState {
    /// `leftPanelView`: `file` or `design`.
    pub(super) view: String,
    /// Where a new frame lands in the canvas (`commands::landing_place`), read before an action.
    pub(super) landing: (f64, f64),
    /// The properties were not on the screen at the last refresh, so they show something older.
    properties_old: bool,
    /// The layers whose children show (`expanded`).
    expanded: HashSet<String>,
    rename_page: Option<String>,
    rename_layer: Option<String>,
    /// The layer whose name is open for typing in the Design panel's header.
    rename_heading: Option<String>,
    /// `selectionAnchorId`: where a Shift-click range starts.
    pub(super) anchor: Option<String>,
    /// What the search over the layers looks for.
    pub(super) layers_query: String,
    /// The visible rows, top first.
    pub(super) rows: Vec<String>,
    /// The row the arrow keys are on.
    pub(super) focused_layer: Option<String>,
    /// The row to bring into view once the rows are known.
    pub(super) reveal: Option<String>,
    /// The selection the tree last saw, so a new one opens its ancestors once.
    seen_selection: Vec<String>,
    signature: Option<Signature>,
    /// The layers that changed since the rows were last looked at.
    row_changes: RowChanges,
    /// What the colour picker edits (`paint::Target`): `fill:<i>`, `stroke:<i>`, `page`, …
    pub(super) picker: Option<String>,
    /// The open select menu: its field and the value of each option.
    pub(super) menu: Option<(String, Vec<String>)>,
    /// Which layout guide row is expanded in `LayoutGridSection`.
    grid_expanded: Option<usize>,
    /// Which effect row is expanded in `EffectsSection`.
    pub(super) effect_expanded: Option<usize>,
    /// Whether `Individual padding` is toggled on in `PaddingControls`.
    pub(super) individual_padding: bool,
    /// Whether `Stroke sides` (`T`/`R`/`B`/`L`) is open in `StrokeSection`.
    pub(super) stroke_sides_open: bool,
    /// Whether `Stroke settings` popover/section is open in `StrokeSection`.
    pub(super) stroke_settings_open: bool,
    /// Active inline style creation kind (`fill`, `stroke`, `effect`, `text`, `grid`).
    pub(super) creating_style: Option<String>,
    /// Cached selection colors for row-indexed edits.
    pub(super) selection_colors: Vec<super::dp::SelColor>,
    /// While a selection colour's picker is open the list keeps its order.
    pub(super) selection_frozen: bool,
    /// Open categories in `FramePresetsSection`.
    pub(super) preset_open_cats: HashSet<String>,
    /// Active 3x3 anchor index in `ScaleSection` (0..=8).
    pub(super) scale_anchor: i32,
}

/// Which layers changed since the last look, and `content_changes` at that look.
struct RowChanges {
    layers: crate::stale::Stale,
    content: u64,
}

impl Default for RowChanges {
    fn default() -> Self {
        Self {
            layers: crate::stale::Stale::watch(),
            content: crate::stale::content_changes(),
        }
    }
}

impl RowChanges {
    /// The layers that changed since the last look when they only moved, or got another size or paint: the rows are the
    /// same but for their glyphs. `None` when more than that may have changed.
    fn looks(&mut self) -> Option<HashSet<JsString>> {
        let layers = self.layers.apply(&mut []);
        let content = crate::stale::content_changes();
        let before = std::mem::replace(&mut self.content, content);
        layers.filter(|_| before == content)
    }
}

/// What the panels show depends on; a refresh with the same one changes nothing.
#[derive(Clone, PartialEq)]
struct Signature {
    app: usize,
    page: String,
    changes: u64,
    selection: Vec<String>,
    view: String,
    expanded: usize,
    rename: [Option<String>; 3],
    editing_text: bool,
    active_tool: String,
    /// The connector being drawn, which is no undo step yet.
    drawn: Option<JsString>,
    geometry: Vec<u64>,
    /// Whoever set it: an agent's call is no edit of this window.
    page_color: [u64; 4],
}

thread_local! {
    static ICONS: RefCell<Vec<(&'static str, slint::Image)>> = const { RefCell::new(Vec::new()) };
}

/// A lucide glyph from `ui/icons`, decoded once.
pub(super) fn icon(name: &'static str) -> slint::Image {
    ICONS.with(|cache| {
        if let Some((_, image)) = cache.borrow().iter().find(|(n, _)| *n == name) {
            return image.clone();
        }
        macro_rules! icons {
            ($($name:literal),*) => {
                match name {
                    $($name => include_bytes!(concat!("../../ui/icons/", $name, ".svg")).as_slice(),)*
                    _ => include_bytes!("../../ui/icons/square.svg").as_slice(),
                }
            };
        }
        let bytes = icons!(
            "frame",
            "group",
            "circle",
            "square",
            "type",
            "minus",
            "pen-tool",
            "diamond",
            "component",
            "layout-grid",
            "rows-3",
            "columns-3",
            "grid-3x3",
            "squares-intersect",
            "star",
            "triangle",
            "image",
            "scan",
            "sticky-note",
            "spline",
            "code",
            "square-dashed",
            "layers-3",
            "smile",
            "folder-plus",
            "folder-input",
            "arrow-up-from-line",
            "arrow-down-to-line",
            "trash-2",
            "toggle-left",
            "palette",
            "hash",
            "copy",
            "pin",
            "pencil",
            "braces",
            "wind",
            "file-archive",
            "file-input",
            "unlink",
            "eye",
            "plus",
            "trash",
            "crosshair",
            "rotate-ccw",
            "mouse-pointer-click",
            "file-image",
            "arrow-down",
            "arrow-up",
            "blend",
            "box-select",
            "clipboard",
            "combine",
            "copy-plus",
            "crop",
            "diamond-plus",
            "ellipsis",
            "eraser",
            "external-link",
            "file",
            "file-code",
            "flip-horizontal-2",
            "flip-vertical-2",
            "layers",
            "link",
            "list-filter",
            "locate-fixed",
            "lock",
            "maximize-2",
            "message-circle",
            "minimize-2",
            "paintbrush",
            "replace",
            "settings-2",
            "share",
            "sparkles",
            "wand-sparkles",
            "app-window",
            "folder-open",
            "folder-search",
            "pin-off"
        );
        let image = slint::Image::load_from_svg_data(bytes).unwrap_or_default();
        cache.borrow_mut().push((name, image.clone()));
        image
    })
}

/// The glyph `layer_icon_name` named, for a list that keeps the name.
pub(super) fn layer_icon(name: &str) -> Option<slint::Image> {
    LAYER_ICONS
        .iter()
        .find(|known| **known == name)
        .map(|known| icon(known))
}

const LAYER_ICONS: [&str; 22] = [
    "scan",
    "layout-grid",
    "circle",
    "frame",
    "group",
    "diamond",
    "component",
    "minus",
    "type",
    "pen-tool",
    "star",
    "triangle",
    "sticky-note",
    "spline",
    "code",
    "square",
    "rows-3",
    "columns-3",
    "grid-3x3",
    "squares-intersect",
    "square-dashed",
    "smile",
];

pub(super) fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn layout_mode(node: &SceneNode) -> &'static str {
    node.layout_mode.value().map_or("NONE", |m| m.as_str())
}

/// `sceneNodeIcon(node)` (`src/components/icons/index.ts:127`) without the drawn outlines.
fn node_icon(node: &SceneNode) -> slint::Image {
    icon(layer_icon_name(node))
}

/// The glyph `sceneNodeIcon` gives a layer: a slot's and an icon frame's, else its kind's.
pub(super) fn layer_icon_name(node: &SceneNode) -> &'static str {
    if scene_graph::scene::slots::slot_property_id(node).is_some() {
        return "square-dashed";
    }
    if node.is_mask.value() != Some(&true)
        && kind(node) == "FRAME"
        && scene_graph::scene::icons::read_icon(node).is_some()
    {
        return "smile";
    }
    node_icon_name(node)
}

fn node_icon_name(node: &SceneNode) -> &'static str {
    if node.is_mask.value() == Some(&true) {
        return "squares-intersect";
    }
    let auto = match layout_mode(node) {
        "VERTICAL" => Some("rows-3"),
        "HORIZONTAL" => Some("columns-3"),
        "GRID" => Some("grid-3x3"),
        _ => None,
    };
    if let Some(name) = auto
        && matches!(kind(node), "FRAME" | "COMPONENT" | "INSTANCE")
        && kind(node) == "FRAME"
    {
        return name;
    }
    match kind(node) {
        "SLICE" => "scan",
        "SECTION" => "layout-grid",
        "ELLIPSE" => "circle",
        "FRAME" => "frame",
        "GROUP" => "group",
        "COMPONENT" | "INSTANCE" => "diamond",
        "COMPONENT_SET" => "component",
        "LINE" => "minus",
        "TEXT" => "type",
        "VECTOR" => "pen-tool",
        "STAR" => "star",
        "POLYGON" => "triangle",
        "STICKY" => "sticky-note",
        "CONNECTOR" => "spline",
        "SCRIPT" => "code",
        _ => "square",
    }
}

pub(super) fn name_of(node: &SceneNode) -> String {
    node.name.value().map(JsString::spelled).unwrap_or_default()
}

fn id_of(node: &SceneNode) -> String {
    node.id.value().map(JsString::spelled).unwrap_or_default()
}

pub(super) fn num(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn child_ids(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
}

/// `listsChildrenInFlow(node)` (`LayerTree/model.ts:77`).
fn lists_children_in_flow(node: &SceneNode) -> bool {
    matches!(layout_mode(node), "HORIZONTAL" | "VERTICAL")
}

/// A generated frame (a sticky note, a shape with text, a connector) is one layer.
fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(kind(node), "SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
}

/// A number as a panel field writes it (`String(number)` for the usual values).
pub(super) fn number_text(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    let value = value + 0.0;
    format!("{value}")
}

/// The shared value of every node, or `Mixed`.
pub(super) fn shared(values: impl IntoIterator<Item = String>) -> String {
    let mut iter = values.into_iter();
    let Some(first) = iter.next() else {
        return String::new();
    };
    if iter.all(|v| v == first) {
        first
    } else {
        "Mixed".to_owned()
    }
}

pub(super) fn hex(color: &Color) -> String {
    let byte = |c: f64| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "{:02X}{:02X}{:02X}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    )
}

pub(super) fn slint_color(color: &Color, opacity: f64) -> slint::Color {
    let byte = |c: f64| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    slint::Color::from_argb_u8(
        byte(color.a * opacity),
        byte(color.r),
        byte(color.g),
        byte(color.b),
    )
}

/// A node field patch from JSON (`{"fills": [...]}`), through the script reader's checker.
fn patch_from_json(json: &str) -> Option<NodePatch> {
    let units: Vec<u16> = format!(r#"{{"p":{json}}}"#).encode_utf16().collect();
    let js_json::Json::Obj(ref entries) = js_json::parse(&units)? else {
        return None;
    };
    sg_script::read::node_fields(entries, "p").ok()
}

/// `DEFAULT_SHAPE_FILL` (`packages/core/src/constants.ts:223`).
const DEFAULT_FILL: &str = r#"{"type":"SOLID","color":{"r":0.8509803921568627,"g":0.8509803921568627,"b":0.8509803921568627,"a":1},"opacity":1,"visible":true}"#;
/// `DEFAULT_STROKE` (`packages/vue/src/controls/stroke/helpers.ts:36`).
const DEFAULT_STROKE: &str = r#"{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"weight":1,"opacity":1,"visible":true,"align":"CENTER"}"#;
/// `createDefaultEffect()` (`packages/vue/src/controls/effects/helpers.ts:94`).
const DEFAULT_EFFECT: &str = r#"{"type":"DROP_SHADOW","color":{"r":0,"g":0,"b":0,"a":0.25},"offset":{"x":0,"y":4},"radius":4,"spread":0,"visible":true}"#;

/// `fontWeight` as the weight menu names it.
fn weight_name(weight: f64) -> &'static str {
    match weight as i64 {
        100 => "Thin",
        200 => "ExtraLight",
        300 => "Light",
        400 => "Regular",
        500 => "Medium",
        600 => "SemiBold",
        700 => "Bold",
        800 => "ExtraBold",
        900 => "Black",
        _ => "Regular",
    }
}

/// `useBlendModeGroups(true)` (`src/components/properties/blend-mode/use.ts`), in menu order.
pub(super) fn blend_modes() -> [(&'static str, &'static str); 19] {
    [
        (
            "PASS_THROUGH",
            tr("panels", "blendModePassThrough", "Pass through"),
        ),
        ("NORMAL", tr("panels", "blendModeNormal", "Normal")),
        ("DARKEN", tr("panels", "blendModeDarken", "Darken")),
        ("MULTIPLY", tr("panels", "blendModeMultiply", "Multiply")),
        (
            "LINEAR_BURN",
            tr("panels", "blendModeLinearBurn", "Plus darker"),
        ),
        (
            "COLOR_BURN",
            tr("panels", "blendModeColorBurn", "Color burn"),
        ),
        ("LIGHTEN", tr("panels", "blendModeLighten", "Lighten")),
        ("SCREEN", tr("panels", "blendModeScreen", "Screen")),
        (
            "LINEAR_DODGE",
            tr("panels", "blendModeLinearDodge", "Plus lighter"),
        ),
        (
            "COLOR_DODGE",
            tr("panels", "blendModeColorDodge", "Color dodge"),
        ),
        ("OVERLAY", tr("panels", "blendModeOverlay", "Overlay")),
        (
            "SOFT_LIGHT",
            tr("panels", "blendModeSoftLight", "Soft light"),
        ),
        (
            "HARD_LIGHT",
            tr("panels", "blendModeHardLight", "Hard light"),
        ),
        (
            "DIFFERENCE",
            tr("panels", "blendModeDifference", "Difference"),
        ),
        ("EXCLUSION", tr("panels", "blendModeExclusion", "Exclusion")),
        ("HUE", tr("panels", "blendModeHue", "Hue")),
        (
            "SATURATION",
            tr("panels", "blendModeSaturation", "Saturation"),
        ),
        ("COLOR", tr("panels", "blendModeColor", "Color")),
        (
            "LUMINOSITY",
            tr("panels", "blendModeLuminosity", "Luminosity"),
        ),
    ]
}

pub(super) fn blend_label(mode: &str) -> &str {
    blend_modes()
        .iter()
        .find(|(value, _)| *value == mode)
        .map_or(mode, |(_, label)| label)
}

/// `EFFECT_OPTIONS` (`packages/vue/src/controls/effects/helpers.ts`).
fn effect_types() -> [(&'static str, &'static str); 8] {
    [
        ("DROP_SHADOW", tr("panels", "dropShadow", "Drop shadow")),
        ("INNER_SHADOW", tr("panels", "innerShadow", "Inner shadow")),
        ("LAYER_BLUR", tr("panels", "layerBlur", "Layer blur")),
        (
            "BACKGROUND_BLUR",
            tr("panels", "backgroundBlur", "Background blur"),
        ),
        (
            "FOREGROUND_BLUR",
            tr("panels", "foregroundBlur", "Foreground blur"),
        ),
        ("NOISE", tr("panels", "noise", "Noise")),
        ("TEXTURE", tr("panels", "texture", "Texture")),
        ("SHADER", tr("panels", "shader", "Shader")),
    ]
}

/// `DEFAULT_SHADER_SOURCE` (`packages/vue/src/controls/effects/helpers.ts`).
const DEFAULT_SHADER_SOURCE: &str = "uniform sampler2D layer; /* @object */\nuniform vec2 resolution; /* @resolution */\nuniform vec4 tint; /* @color @default #ff7a45 */\n\nvoid main() {\n  vec2 uv = gl_FragCoord.xy / resolution;\n  vec4 color = texture2D(layer, uv);\n  gl_FragColor = vec4(mix(color.rgb, tint.rgb, tint.a), color.a);\n}";

/// `EXPORT_FORMAT_OPTIONS` without the extra formats a build leaves out (`ExportSection.vue`).
const EXPORT_FORMATS: [(&str, &str); 8] = [
    ("png", "PNG"),
    ("jpg", "JPG"),
    ("webp", "WEBP"),
    ("svg", "SVG"),
    ("pdf", "PDF"),
    ("html", "HTML"),
    ("pptx", "PPTX"),
    ("drawio", "draw.io"),
];

fn json_color(c: &Color) -> String {
    format!(r#"{{"r":{},"g":{},"b":{},"a":{}}}"#, c.r, c.g, c.b, c.a)
}

/// Whether the layers' lists differ (`isNodeArrayMixed` over the shown layers), and the layer
/// whose list shows: a mixed list shows an empty one.
pub(super) fn shown_list<'a, T: PartialEq>(
    nodes: &[&'a SceneNode],
    get: impl Fn(&SceneNode) -> Option<Vec<T>>,
    strokes: bool,
) -> (bool, &'a SceneNode) {
    let list = |n: &SceneNode| get(n).unwrap_or_default();
    let mut shown: Vec<&'a SceneNode> = nodes.to_vec();
    if strokes {
        let stroked: Vec<&'a SceneNode> = nodes
            .iter()
            .copied()
            .filter(|n| !list(n).is_empty())
            .collect();
        if !stroked.is_empty() {
            shown = stroked;
        }
    }
    let first = shown[0];
    let mixed = shown.iter().skip(1).any(|n| list(n) != list(first));
    (mixed, first)
}

fn effect_type_name(effect: &Effect) -> &'static str {
    match effect {
        Effect::ShadowEffect(shadow) => shadow.type_.as_str(),
        Effect::NoiseEffect(_) => "NOISE",
        Effect::ShaderEffect(_) => "SHADER",
        Effect::TextureEffect(_) => "TEXTURE",
    }
}

/// `effectOfType(type, previous)` merged over each target's effect as `patch` does
/// (`{ ...current, ...changes }`). Within shadows and blurs the effect keeps its other keys; a
/// change of kind starts the new kind from its defaults.
fn effect_of_type(to: &str, previous: &Effect, current: &Effect) -> Option<Effect> {
    let (blend, visible) = match previous {
        Effect::ShadowEffect(e) => (e.blend_mode.clone(), e.visible),
        Effect::NoiseEffect(e) => (e.blend_mode.clone(), e.visible),
        Effect::ShaderEffect(e) => (e.blend_mode.clone(), e.visible),
        Effect::TextureEffect(e) => (e.blend_mode.clone(), e.visible),
    };
    let shadow_type =
        scene_graph::types::ShadowEffectType::from_units(&to.encode_utf16().collect::<Vec<u16>>());
    let offset_y = if matches!(to, "DROP_SHADOW" | "INNER_SHADOW") {
        4.0
    } else {
        0.0
    };
    // `color`: black after a shader, else the previous colour; `radius`: 8 after a shader or a
    // noise, else the previous one.
    let (color, radius) = match previous {
        Effect::ShadowEffect(e) => (e.color.clone(), e.radius),
        Effect::TextureEffect(e) => (e.color.clone(), e.radius),
        Effect::NoiseEffect(e) => (e.color.clone(), 8.0),
        Effect::ShaderEffect(_) => (
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            8.0,
        ),
    };
    if let (Some(kind), Effect::ShadowEffect(current)) = (shadow_type, current) {
        let mut next = current.clone();
        next.type_ = kind;
        next.color = color;
        next.radius = radius;
        next.spread = 0.0;
        next.offset.x = 0.0;
        next.offset.y = offset_y;
        next.visible = visible;
        next.blend_mode = match blend {
            Field::Absent => Field::Undefined,
            other => other,
        };
        for key in [
            "type",
            "color",
            "radius",
            "spread",
            "offset",
            "visible",
            "blendMode",
        ] {
            next.key_order.saw(key);
        }
        return Some(Effect::ShadowEffect(next));
    }
    let blend_json = blend
        .value()
        .map(|b| format!(r#","blendMode":"{}""#, b.as_str()))
        .unwrap_or_default();
    let json = match to {
        "NOISE" => format!(
            r#"{{"type":"NOISE","color":{{"r":0,"g":0,"b":0,"a":0.25}},"visible":{visible}{blend_json},"noise":{{"noiseType":"MONOTONE","noiseSize":{{"x":0.5,"y":0.5}},"density":1}}}}"#
        ),
        "TEXTURE" => format!(
            r#"{{"type":"TEXTURE","color":{{"r":0,"g":0,"b":0,"a":1}},"radius":4,"visible":{visible}{blend_json},"texture":{{"noiseSize":{{"x":4,"y":4}},"clipToShape":false}}}}"#
        ),
        "SHADER" => format!(
            r#"{{"type":"SHADER","source":{},"uniforms":{{}},"visible":{visible}{blend_json}}}"#,
            serde_json::Value::from(DEFAULT_SHADER_SOURCE)
        ),
        _ => format!(
            r#"{{"type":"{to}","color":{},"radius":{radius},"spread":0,"offset":{{"x":0,"y":{offset_y}}},"visible":{visible}{blend_json}}}"#,
            json_color(&color)
        ),
    };
    match patch_from_json(&format!(r#"{{"effects":[{json}]}}"#))?
        .0
        .into_iter()
        .next()
    {
        Some(NodeField::Effects(Slot::Value(mut list))) => list.pop(),
        _ => None,
    }
}

fn effect_label(effect: &Effect) -> (&'static str, bool) {
    match effect {
        Effect::ShadowEffect(shadow) => (
            match shadow.type_.as_str() {
                "DROP_SHADOW" => tr("panels", "dropShadow", "Drop shadow"),
                "INNER_SHADOW" => tr("panels", "innerShadow", "Inner shadow"),
                "LAYER_BLUR" => tr("panels", "layerBlur", "Layer blur"),
                "BACKGROUND_BLUR" => tr("panels", "backgroundBlur", "Background blur"),
                _ => tr("panels", "foregroundBlur", "Foreground blur"),
            },
            shadow.visible,
        ),
        Effect::NoiseEffect(noise) => (tr("panels", "noise", "Noise"), noise.visible),
        Effect::ShaderEffect(shader) => (tr("panels", "shader", "Shader"), shader.visible),
        Effect::TextureEffect(texture) => (tr("panels", "texture", "Texture"), texture.visible),
    }
}

pub(super) fn parse_hex(text: &str) -> Option<Color> {
    let digits = text.trim().trim_start_matches('#');
    let value = |s: &str| u8::from_str_radix(s, 16).ok().map(|v| f64::from(v) / 255.0);
    let (r, g, b) = match digits.len() {
        3 => {
            let d: Vec<String> = digits.chars().map(|c| format!("{c}{c}")).collect();
            (value(&d[0])?, value(&d[1])?, value(&d[2])?)
        }
        6 => (
            value(&digits[0..2])?,
            value(&digits[2..4])?,
            value(&digits[4..6])?,
        ),
        _ => return None,
    };
    Some(Color { r, g, b, a: 1.0 })
}

/// Puts `rows` in the model `current` holds, row by row, so unchanged rows keep their elements
/// (a rebuilt row would drop a click in progress and its hover); a new model only when the
/// count changes.
pub(super) fn sync_rows<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    rows: Vec<T>,
    set: impl FnOnce(ModelRc<T>),
) {
    use slint::Model as _;
    let any = current.as_any();
    if (any.is::<ListRows<T>>() || any.is::<VecModel<T>>()) && current.row_count() == rows.len() {
        for (index, row) in rows.into_iter().enumerate() {
            if current.row_data(index).as_ref() != Some(&row) {
                current.set_row_data(index, row);
            }
        }
        return;
    }
    set(ModelRc::new(ListRows::from(rows)));
}

/// Draws the glyphs of `changed` layers anew in the rows they have.
fn show_glyphs(
    panels: &Panels<'_>,
    graph: &scene_graph::scene::Graph,
    rows: &[String],
    changed: &HashSet<JsString>,
) {
    use slint::Model as _;
    let changed: HashMap<String, &JsString> = changed.iter().map(|id| (id.spelled(), id)).collect();
    if changed.is_empty() {
        return;
    }
    let layers = panels.get_layers();
    for (index, id) in rows.iter().enumerate() {
        let Some(node) = changed.get(id).and_then(|id| graph.node(id)) else {
            continue;
        };
        let Some(row) = layers.row_data(index) else {
            continue;
        };
        let icon = layer_icons::row_icon(node);
        if row.icon != icon {
            layers.set_row_data(index, LayerRowData { icon, ..row });
        }
    }
}

fn page_color_key(app: &App) -> [u64; 4] {
    let color = app.page_color();
    [color.r, color.g, color.b, color.a].map(f64::to_bits)
}

impl Shell {
    pub(super) fn panels_state(&self) -> std::cell::RefMut<'_, PanelState> {
        self.panels.borrow_mut()
    }

    /// Fills the sidebar from the editor, when what it shows may have changed.
    pub fn refresh_panels(&self, force: bool) {
        let Some(window) = self.window() else { return };
        let panels = window.global::<Panels>();
        let Some(app) = self.app() else {
            return;
        };
        let Ok(app) = app.try_borrow() else { return };
        let mut state = self.panels_state();
        if state.view.is_empty() {
            state.view = "file".to_owned();
        }
        let graph = app.document.graph();
        let signature = Signature {
            app: std::ptr::from_ref::<App>(&app) as usize,
            page: app.page_id.spelled(),
            // Set without an undo step.
            page_color: page_color_key(&app),
            changes: app.editor.undo.changes(),
            selection: app
                .editor
                .state
                .selected_ids
                .iter()
                .map(JsString::spelled)
                .collect(),
            view: state.view.clone(),
            expanded: state.expanded.len(),
            rename: [
                state.rename_page.clone(),
                state.rename_layer.clone(),
                state.rename_heading.clone(),
            ],
            editing_text: app.input.text.is_some(),
            active_tool: app.editor.view.active_tool.to_string(),
            drawn: app.editor.drawn_connector().cloned(),
            // A canvas drag previews without an undo step: the selection's geometry still shows.
            geometry: app
                .editor
                .state
                .selected_ids
                .iter()
                .filter_map(|id| graph.node(id))
                .flat_map(|n| {
                    [&n.x, &n.y, &n.width, &n.height, &n.rotation].map(|f| num(f).to_bits())
                })
                .collect(),
        };
        if !force && state.signature.as_ref() == Some(&signature) {
            return;
        }
        // A new selection opens the layers above it (`expandSelectionAncestors`).
        let selection_changed = signature.selection != state.seen_selection;
        if selection_changed {
            for id in &app.editor.state.selected_ids {
                let mut node = graph.node(id);
                while let Some(parent) = node
                    .and_then(|n| n.parent_id.value().cloned().flatten())
                    .filter(|p| *p != app.page_id)
                {
                    state.expanded.insert(parent.spelled());
                    node = graph.node(&parent);
                }
            }
            state.seen_selection = signature.selection.clone();
        }
        // Dragging a layer changes only its geometry, and this walks the layers under it.
        let same_document = state.signature.as_ref().is_some_and(|before| {
            before.app == signature.app
                && before.page == signature.page
                && before.changes == signature.changes
                && before.selection == signature.selection
        });
        if force || !same_document {
            let choices = super::variables::variable_mode_choices(&app);
            panels.set_has_mode_choices(!choices.is_empty());
        }
        // A drag tells its moves without an undo step: the list of ten thousand layers stays, and only the glyph of a
        // layer that changed is looked at.
        let same_rows = !force
            && state.reveal.is_none()
            && state.signature.as_ref().is_some_and(|before| {
                let geometry = signature.geometry.clone();
                Signature {
                    geometry,
                    ..before.clone()
                } == signature
            });
        let looks = state.row_changes.looks().filter(|_| same_rows);
        state.signature = Some(Signature {
            expanded: state.expanded.len(),
            ..signature
        });
        if let Some(changed) = looks {
            show_glyphs(&panels, graph, &state.rows, &changed);
        } else {
            self.show_lists(&panels, &app, &mut state, selection_changed);
        }

        state.properties_old = !self.properties_shown();
        if !state.properties_old {
            fill_design(&panels, &app, &mut state);
        }
        drop(app);
        drop(state);
        self.follow_empty_page();
        self.refresh_styles();
        self.refresh_paint();
        self.refresh_u4();
        self.refresh_u7();
        self.refresh_u9();
        self.refresh_u9p2();
        self.refresh_ui5();
        self.refresh_icons();
        self.refresh_fonts();
        self.refresh_boards();
        self.refresh_props();
        self.refresh_selection_bar();
    }

    /// The pages and the layers of the shown page.
    fn show_lists(
        &self,
        panels: &Panels<'_>,
        app: &App,
        state: &mut PanelState,
        selection_changed: bool,
    ) {
        let graph = app.document.graph();
        panels.set_view(SharedString::from(state.view.as_str()));

        // Pages (`PagesPanel.vue`).
        let mut top = 0.0;
        let pages: Vec<PageRowData> = graph
            .get_pages(false)
            .into_iter()
            .map(|id| {
                let name = graph.node(&id).map(name_of).unwrap_or_default();
                let editing = state.rename_page.as_deref() == Some(id.spelled().as_str());
                let divider = !editing && layer_tree::is_divider(graph, &id, &name);
                let height = layer_tree::page_row_height(divider);
                top += height;
                PageRowData {
                    id: id.spelled().into(),
                    name: name.into(),
                    current: id == app.page_id,
                    editing,
                    divider,
                    top: top - height,
                    height,
                }
            })
            .collect();
        panels.set_pages_height(top);
        sync_rows(panels.get_pages(), pages, |m| panels.set_pages(m));

        // Layers (`buildLayerTreeModel`, `visibleLayerRows`).
        let selected: HashSet<String> = app
            .editor
            .state
            .selected_ids
            .iter()
            .map(JsString::spelled)
            .collect();
        /// The rows shown and their layer ids, top first.
        type Rows = (Vec<LayerRowData>, Vec<String>);
        let mut out: Rows = (Vec::new(), Vec::new());
        let found = layer_tree::found_layers(graph, &app.page_id, &state.layers_query);
        struct Asked<'a> {
            state: &'a PanelState,
            selected: &'a HashSet<String>,
            found: Option<&'a HashSet<String>>,
            /// By whether the layer is locked. Looked up once: a page can list many thousand rows, and this runs at
            /// every move of a drag.
            lock: [&'static str; 2],
            /// By whether the layer is visible.
            hide: [&'static str; 2],
        }
        fn visit(
            graph: &scene_graph::scene::Graph,
            parent: &SceneNode,
            level: i32,
            asked: &Asked<'_>,
            out: &mut Rows,
        ) {
            let Asked {
                state,
                selected,
                found,
                lock,
                hide,
            } = asked;
            let children = child_ids(parent);
            let order: Vec<&JsString> = if lists_children_in_flow(parent) {
                children.iter().collect()
            } else {
                children.iter().rev().collect()
            };
            for child in order {
                let Some(node) = graph.node(child) else {
                    continue;
                };
                if node.internal_only.value() == Some(&true) {
                    continue;
                }
                let id = id_of(node);
                if found.is_some_and(|found| !found.contains(&id)) {
                    continue;
                }
                let has_children = !child_ids(node).is_empty() && !is_generated_frame(node);
                // A search opens the way to what it found.
                let leads = |found: &HashSet<String>| {
                    child_ids(node)
                        .iter()
                        .any(|child| found.contains(&child.spelled()))
                };
                let expanded =
                    has_children && found.map_or_else(|| state.expanded.contains(&id), leads);
                let visible = node.visible.value() != Some(&false);
                let locked = node.locked.value() == Some(&true);
                let name = name_of(node);
                let lock_label = lock[usize::from(locked)];
                let hide_label = hide[usize::from(visible)];
                out.0.push(LayerRowData {
                    id: id.as_str().into(),
                    name: name.as_str().into(),
                    level,
                    icon: layer_icons::row_icon(node),
                    icon_tone: layer_icons::tone(node),
                    agent: SharedString::new(),
                    has_children,
                    expanded,
                    selected: selected.contains(&id),
                    visible,
                    locked,
                    editing: state.rename_layer.as_deref() == Some(id.as_str()),
                    label: format!("{name} {lock_label} {hide_label}").into(),
                    lock_label: lock_label.into(),
                    hide_label: hide_label.into(),
                });
                out.1.push(id);
                if expanded {
                    visit(graph, node, level + 1, asked, out);
                }
            }
        }
        if let Some(page) = graph.node(&app.page_id) {
            let asked = Asked {
                state,
                selected: &selected,
                found: found.as_ref(),
                lock: [tr("menu", "lock", "Lock"), tr("menu", "unlock", "Unlock")],
                hide: [tr("menu", "show", "Show"), tr("menu", "hide", "Hide")],
            };
            visit(graph, page, 1, &asked, &mut out);
        }
        let (rows, ids) = out;
        let listed: Vec<JsString> = ids.iter().map(|id| JsString::from(id.as_str())).collect();
        layer_icons::keep_outlines(&listed.iter().collect());
        state.rows = ids;
        // `onSelectionChanged`: a selection made elsewhere scrolls to its first row.
        if selection_changed && state.reveal.is_none() {
            let shown = |id: &&String| state.rows.contains(id);
            let first = state.seen_selection.iter().find(shown).cloned();
            state.anchor.clone_from(&first);
            state.focused_layer.clone_from(&first);
            state.reveal = first;
        }
        let deepest = rows.iter().map(|row| row.level).max().unwrap_or(1);
        sync_rows(panels.get_layers(), rows, |m| panels.set_layers(m));
        layer_tree::show_rows(panels, state, deepest);
    }

    /// The properties came on the screen, also because the window grew: they are filled when something
    /// changed while they were away.
    pub(super) fn properties_came(&self) {
        let old = self.panels_state().properties_old;
        if old && self.properties_shown() {
            self.refresh_panels(true);
        }
    }

    /// Refreshes the design panel alone, as a picker's drag previews its changes.
    pub(super) fn refresh_design(&self) {
        let Some(window) = self.window() else { return };
        let Some(app) = self.app() else { return };
        let Ok(app) = app.try_borrow() else { return };
        let mut state = self.panels_state();
        if self.properties_shown() {
            fill_design(&window.global::<Panels>(), &app, &mut state);
        }
    }

    /// After an edit from the sidebar: the canvas follows the editor's page, then everything that
    /// shows the document refreshes.
    pub(super) fn after_panel_edit(&mut self) {
        if let Some(app) = self.app() {
            let mut app = app.borrow_mut();
            app.follow_page();
            app.follow_edit();
            app.dirty = true;
        }
        let gen_before = self.u4.borrow().refresh_gen;
        self.refresh_workspace();
        if self.u4.borrow().refresh_gen == gen_before {
            self.refresh_u4();
        }
        (self.redraw)();
    }

    pub(super) fn with_app<T>(&self, f: impl FnOnce(&mut App) -> T) -> Option<T> {
        let app = self.app()?;
        let mut app = app.try_borrow_mut().ok()?;
        // Text layers re-measure as their style changes (`App::format_text`).
        let _measurer = app.render.font_host().map(|host| host.install());
        Some(f(&mut app))
    }

    pub(super) fn choose_panel_view(&mut self, view: &str) {
        // The properties are a panel of their own, at the right.
        if view == "design" {
            self.show_properties();
            self.refresh_panels(true);
            return;
        }
        match view {
            // The variables are a table over the canvas; the list behind it stays.
            "variables" => {
                self.open_variables_dialog();
                return;
            }
            _ => view.clone_into(&mut self.panels_state().view),
        }
        self.refresh_panels(true);
    }

    /// Lists only the layers whose name holds `query`, with those they lie in; an empty one lists all.
    pub(super) fn search_layers(&mut self, query: &str) {
        self.panels_state().layers_query = query.to_owned();
        if let Some(window) = self.window() {
            window.global::<Panels>().set_layers_query(query.into());
        }
        self.refresh_panels(true);
    }

    // -- pages ----------------------------------------------------------------------------------

    pub(super) fn page_click(&mut self, id: &str) {
        crate::diagnostics_events::begin_preparation("page-switch");
        let page = JsString::from(id);
        if self
            .with_app(|app| app.switch_page(&page).unwrap_or(false))
            .unwrap_or(false)
        {
            crate::diagnostics_events::page_switch_completed(self);
            self.after_panel_edit();
        }
    }

    pub(super) fn page_rename_start(&mut self, id: &str) {
        self.panels_state().rename_page = Some(id.to_owned());
        self.refresh_panels(true);
    }

    /// `useInlineRename().commit`: a trimmed, changed name renames the page.
    pub(super) fn page_rename(&mut self, id: &str, name: &str) {
        {
            let mut state = self.panels_state();
            if state.rename_page.as_deref() != Some(id) {
                return;
            }
            state.rename_page = None;
        }
        let name = name.trim();
        let page = JsString::from(id);
        self.with_app(|app| {
            let current = app.document.graph().node(&page).map(name_of);
            if !name.is_empty() && current.as_deref() != Some(name) {
                let App {
                    document, editor, ..
                } = app;
                let _ = editor.rename_page(document.graph_mut(), &page, &JsString::from(name));
            }
        });
        self.after_panel_edit();
        self.focus_canvas();
    }

    pub(super) fn rename_cancel(&mut self) {
        {
            let mut state = self.panels_state();
            state.rename_page = None;
            state.rename_layer = None;
            state.rename_heading = None;
        }
        self.refresh_panels(true);
        self.focus_canvas();
    }

    /// `addAndRename`: a page after the last one, shown, its name open for typing.
    pub(super) fn add_page(&mut self) {
        let added = self.with_app(|app| {
            let page = {
                let App {
                    document, editor, ..
                } = app;
                editor.add_page(document.graph_mut(), None).ok()?
            };
            let _ = app.switch_page(&page);
            Some(page.spelled())
        });
        if let Some(Some(page)) = added {
            self.panels_state().rename_page = Some(page);
            self.after_panel_edit();
        }
    }

    pub(super) fn delete_page(&mut self, id: &str) {
        let page = JsString::from(id);
        let deleted = self.with_app(|app| {
            let name = app.document.graph().node(&page).map(name_of)?;
            app.delete_page(&page).ok()?;
            app.document.graph().node(&page).is_none().then_some(name)
        });
        self.after_panel_edit();
        if let Some(Some(name)) = deleted {
            self.toast_undo(&native("deletedName").replace("{name}", &name));
        }
    }

    /// A page row dropped `y` px into the list (`useFlatReorderDrag` with the list-item hitbox,
    /// `getReorderDestinationIndex`): the half of the row under the pointer decides the edge.
    pub(super) fn page_drop(&mut self, id: &str, y: f64) {
        let page = JsString::from(id);
        let heights: Vec<f32> = self
            .window()
            .map(|window| {
                use slint::Model as _;
                let pages = window.global::<Panels>().get_pages();
                pages.iter().map(|page| page.height).collect()
            })
            .unwrap_or_default();
        self.with_app(|app| {
            let pages = app.document.graph().get_pages(false);
            let count = pages.len();
            if count == 0 {
                return;
            }
            let Some((target, after)) = layer_tree::page_at(&heights, y) else {
                return;
            };
            let Some(start) = pages.iter().position(|p| *p == page) else {
                return;
            };
            if start == target {
                return;
            }
            let index = if target > start {
                if after { target } else { target - 1 }
            } else if after {
                target + 1
            } else {
                target
            };
            let App {
                document, editor, ..
            } = app;
            let _ = editor.move_page(document.graph_mut(), &page, index as f64);
        });
        self.after_panel_edit();
    }

    /// `switchToAdjacentPage(step)`: the page before or after the current one, stopping at the
    /// ends.
    pub(super) fn adjacent_page(app: &mut App, step: i64) -> bool {
        let pages = app.document.graph().get_pages(false);
        let Some(index) = pages.iter().position(|p| *p == app.page_id) else {
            return false;
        };
        let next = index as i64 + step;
        if next < 0 || next >= pages.len() as i64 {
            return false;
        }
        let page = pages[next as usize].clone();
        app.switch_page(&page).unwrap_or(false)
    }

    // -- layers ---------------------------------------------------------------------------------

    /// A row click (`select(id, mode)` in `LayerTreeRoot.vue`, `layerSelectionForTarget`).
    pub(super) fn layer_click(&mut self, id: &str, range: bool, additive: bool) {
        let (rows, anchor) = {
            let state = self.panels_state();
            (state.rows.clone(), state.anchor.clone())
        };
        let target = JsString::from(id);
        self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let graph = document.graph_mut();
            let current: Vec<String> = editor
                .state
                .selected_ids
                .iter()
                .map(JsString::spelled)
                .collect();
            let next: Vec<String> = match anchor.as_ref().filter(|_| range) {
                Some(anchor) => {
                    let a = rows.iter().position(|r| r == anchor);
                    let t = rows.iter().position(|r| r == id);
                    match (a, t) {
                        (Some(a), Some(t)) => {
                            let mut next = if additive { current } else { Vec::new() };
                            for row in &rows[a.min(t)..=a.max(t)] {
                                if !next.contains(row) {
                                    next.push(row.clone());
                                }
                            }
                            next
                        }
                        _ => vec![id.to_owned()],
                    }
                }
                None if additive => {
                    let _ = editor.select(graph, std::slice::from_ref(&target), true);
                    return;
                }
                None => vec![id.to_owned()],
            };
            let ids: Vec<JsString> = next.iter().map(|s| JsString::from(s.as_str())).collect();
            let _ = editor.select(graph, &ids, false);
            if !additive && !range {
                editor.enter_container_of(graph, &target);
            }
        });
        {
            let mut state = self.panels_state();
            if !range {
                state.anchor = Some(id.to_owned());
            }
            state.focused_layer = Some(id.to_owned());
            state.reveal = Some(id.to_owned());
        }
        self.after_panel_edit();
    }

    pub(super) fn layer_rename_start(&mut self, id: &str) {
        self.panels_state().rename_layer = Some(id.to_owned());
        self.refresh_panels(true);
    }

    pub(super) fn layer_rename(&mut self, id: &str, name: &str) {
        {
            let mut state = self.panels_state();
            if state.rename_layer.as_deref() != Some(id) {
                return;
            }
            state.rename_layer = None;
        }
        self.rename_node(id, name);
        self.focus_canvas();
    }

    /// `startRename` of the Design panel's header.
    fn heading_rename_start(&mut self) {
        let id =
            self.app().and_then(
                |app| match app.borrow().editor.state.selected_ids.as_slice() {
                    [id] => Some(id.spelled()),
                    _ => None,
                },
            );
        self.panels_state().rename_heading = id;
        self.refresh_panels(true);
    }

    fn heading_rename(&mut self, id: &str, name: &str, by_key: bool) {
        {
            let mut state = self.panels_state();
            if state.rename_heading.as_deref() != Some(id) {
                return;
            }
            state.rename_heading = None;
        }
        self.rename_node(id, name);
        if by_key {
            self.focus_canvas();
        }
    }

    /// Commits the name being typed in the header, if one is.
    pub(super) fn heading_rename_end(&mut self) {
        let id = self.panels_state().rename_heading.clone();
        if let (Some(id), Some(window)) = (id, self.window()) {
            let name = window.global::<Panels>().get_heading_draft();
            self.heading_rename(&id, &name, false);
        }
    }

    /// What is typed in a field of the panels, kept while its document is still in front: a
    /// page's or a layer's name, a value that commits when the caret leaves it.
    pub(super) fn keep_typed(&mut self) {
        let Some(window) = self.window() else { return };
        let typing = window.global::<Typing>();
        let text = typing.get_text();
        let (page, layer) = {
            let state = self.panels_state();
            (state.rename_page.clone(), state.rename_layer.clone())
        };
        if let Some(id) = page {
            self.page_rename(&id, &text);
        }
        if let Some(id) = layer {
            self.layer_rename(&id, &text);
        }
        let field = typing.get_id();
        if field.is_empty() {
            return;
        }
        typing.set_id(SharedString::new());
        typing.set_kept(field.clone());
        if text != typing.get_before() {
            self.design_field(&field, &text);
        }
    }

    /// `setLayoutSpacingPreview`: the padding and gap bands of the selected layer on the canvas.
    pub(super) fn spacing_preview(&mut self, on: bool) {
        self.with_app(|app| {
            let id = match app.editor.state.selected_ids.as_slice() {
                [id] if on => Some(id.clone()),
                _ => None,
            };
            app.editor.set_overlay_id("setLayoutSpacingPreview", id);
            app.dirty = true;
        });
        (self.redraw)();
    }

    /// A trimmed, changed name renames the layer.
    fn rename_node(&mut self, id: &str, name: &str) {
        let name = name.trim();
        let node = JsString::from(id);
        self.with_app(|app| {
            let current = app.document.graph().node(&node).map(name_of);
            if !name.is_empty() && current.as_deref() != Some(name) {
                let App {
                    document, editor, ..
                } = app;
                let _ = editor.rename_node(document.graph_mut(), &node, &JsString::from(name));
            }
        });
        self.after_panel_edit();
    }

    pub(super) fn layer_toggle_expand(&mut self, id: &str) {
        {
            let mut state = self.panels_state();
            if !state.expanded.remove(id) {
                state.expanded.insert(id.to_owned());
            }
        }
        self.refresh_panels(true);
    }

    pub(super) fn layer_toggle_visible(&mut self, id: &str) {
        let node = JsString::from(id);
        self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let _ = editor.toggle_node_visibility(document.graph_mut(), &node);
        });
        self.after_panel_edit();
    }

    pub(super) fn layer_toggle_lock(&mut self, id: &str) {
        let node = JsString::from(id);
        self.with_app(|app| {
            let App {
                document, editor, ..
            } = app;
            let _ = editor.toggle_node_lock(document.graph_mut(), &node);
        });
        self.after_panel_edit();
    }

    /// A layer row dropped `y` px into the tree: the tree-item hitbox (`@atlaskit/pragmatic-drag-
    /// and-drop-hitbox/tree-item`) and `useLayerDrag`'s drop.
    pub(super) fn layer_drop(&mut self, source: &str, y: f64) {
        let rows = self.panels_state().rows.clone();
        let row = (y / ROW_HEIGHT).floor();
        if row < 0.0 || row >= rows.len() as f64 {
            return;
        }
        let target_id = rows[row as usize].clone();
        let offset = y - row * ROW_HEIGHT;
        let expanded_target = {
            let state = self.panels_state();
            state.expanded.contains(&target_id)
        };
        let dropped =
            self.with_app(|app| layer_drop_on(app, source, &target_id, offset, expanded_target));
        if let Some(Some(container)) = dropped {
            // `onMakeChildDrop`: the container opens.
            self.panels_state().expanded.insert(container);
        }
        self.after_panel_edit();
    }

    // -- design ---------------------------------------------------------------------------------

    /// A design field committed with `text` (`NumberField`'s `commitEdit`).
    pub(super) fn design_field(&mut self, id: &str, text: &str) {
        if self.comp_commit_number(id, text)
            || self.paint_field(id, text)
            || self.commit_u4_field(id, text)
            || self.commit_icon_field(id, text)
        {
            return;
        }
        let id = id.to_owned();
        let text = text.to_owned();
        let mut handled = false;
        self.with_app(|app| {
            let mut state = self.panels_state();
            if let Ok(done) = super::dp::commit_dp_field(app, &mut state, &id, &text) {
                handled = done;
            }
            if !handled && let Ok(done) = super::dp2::commit_dp2_field(app, &mut state, &id, &text)
            {
                handled = done;
            }
            if !handled {
                let _ = commit_field(app, &id, &text);
            }
        });
        self.after_panel_edit();
    }

    /// A design panel button.
    pub(super) fn design_action(&mut self, action: &str) {
        match action {
            "add-auto-layout" => {
                self.dispatch("toggle-auto-layout");
                return;
            }
            "remove-auto-layout" => {
                self.dispatch("remove-auto-layout");
                return;
            }
            "toggle-visible" => {
                self.dispatch("selection.toggleVisibility");
                return;
            }
            "font-settings" => {
                self.open_settings_at(SettingsPage::Fonts);
                return;
            }
            _ => {}
        }
        if let Some(kind) = action.strip_prefix("style-edit:") {
            self.toggle_style_definition(kind);
            return;
        }
        if action.starts_with("effect-expand:")
            || action == "individual-padding"
            || action == "stroke-settings-toggle"
            || action.starts_with("style-create-start:")
            || action == "style-create-cancel"
            || action.starts_with("preset-cat-toggle:")
            || action.starts_with("scale-anchor:")
        {
            let action = action.to_owned();
            self.with_app(|app| {
                let mut state = self.panels_state();
                if !super::dp2::run_dp2_action(app, &mut state, &action).unwrap_or(false) {
                    let _ = super::dp::run_dp_action(app, &mut state, &action);
                }
            });
            self.refresh_panels(true);
            return;
        }
        if let Some(rest) = action.strip_prefix("grid-expand:") {
            if let Ok(index) = rest.parse::<usize>() {
                let mut state = self.panels_state();
                state.grid_expanded = if state.grid_expanded == Some(index) {
                    None
                } else {
                    Some(index)
                };
            }
            self.refresh_panels(true);
            return;
        }
        if action.starts_with("grid-remove:") {
            self.panels_state().grid_expanded = None;
        }
        let action = action.to_owned();
        self.with_app(|app| {
            let landing = super::commands::landing_place(self, app);
            let mut state = self.panels_state();
            state.landing = landing;
            if !super::dp2::run_dp2_action(app, &mut state, &action).unwrap_or(false)
                && !super::dp::run_dp_action(app, &mut state, &action).unwrap_or(false)
            {
                let _ = run_action(app, &action);
            }
        });
        self.after_panel_edit();
    }

    pub(super) fn focus_canvas(&self) {
        let Some(window) = self.window() else { return };
        let vars = window.global::<crate::Vars>();
        if vars.get_open() {
            // The dialog over the canvas has the keyboard.
            vars.set_keys_seq(vars.get_keys_seq() + 1);
            return;
        }
        if self.settings_is_open() {
            window.invoke_focus_settings();
            return;
        }
        if window.global::<Memory>().get_open() || window.global::<Fonts>().get_replacing() {
            let num = window.global::<Num>();
            num.set_dialog_focus(num.get_dialog_focus() + 1);
            return;
        }
        let editing = self
            .app()
            .and_then(|app| app.try_borrow().ok().map(|app| app.input.text.is_some()))
            .unwrap_or(false);
        if editing {
            window.invoke_focus_text();
        } else {
            window.invoke_focus_canvas();
        }
    }

    pub(super) fn panels_picker_target(&self) -> Option<String> {
        self.panels_state().picker.clone()
    }

    /// Opens the option menu of the select field `field` under it (`AppSelect`).
    pub(super) fn open_menu(&mut self, field: &str, x: f32, y: f32, width: f32) {
        if field == "align-more" {
            self.open_alignment_menu(x, y, width);
            return;
        }
        let Some(window) = self.window() else { return };
        let panels = window.global::<Panels>();
        // Read before the document is borrowed below.
        let paint_menu = self.paint_menu(field);
        let Some(app) = self.app() else { return };
        let app = app.borrow();
        let own = self.board_menu(&app, field);
        if let Some(menu) = own.or_else(|| self.memory_menu(&app, field)) {
            let place = (x, y, width);
            self.show_menu(
                field,
                &menu.label,
                menu.options,
                menu.current,
                menu.icons,
                place,
            );
            return;
        }
        let nodes = selected_nodes(&app);
        let (menu, rest) = field.split_once(':').unwrap_or((field, ""));
        let index: usize = rest.parse().unwrap_or(0);
        let (label, options, current): (&str, Vec<(String, String)>, Option<String>) = match menu {
            "color-model" | "gradient-type" | "image-mode" => {
                let Some((label, options, current)) = paint_menu else {
                    return;
                };
                (label, options, Some(current))
            }
            "code-source" => (
                tr("code", "source", "Source"),
                super::code::code_sources(),
                Some(self.u6.code_source.clone()),
            ),
            "code-icons" => (
                tr("code", "iconPackage", "Icons"),
                self.code_icon_options(),
                Some(self.code_icon_package()),
            ),
            "blend" => {
                let modes: Vec<&str> = nodes
                    .iter()
                    .map(|n| n.blend_mode.value().map_or("PASS_THROUGH", |m| m.as_str()))
                    .collect();
                let mixed = modes.windows(2).any(|w| w[0] != w[1]);
                let mut options: Vec<(String, String)> = Vec::new();
                if mixed {
                    options.push((String::new(), tr("panels", "mixed", "Mixed").to_owned()));
                }
                options.extend(
                    blend_modes()
                        .iter()
                        .map(|(v, l)| ((*v).to_owned(), (*l).to_owned())),
                );
                let current = if mixed {
                    Some(String::new())
                } else {
                    modes.first().map(|m| (*m).to_owned())
                };
                (tr("panels", "blendMode", "Blend mode"), options, current)
            }
            "effect-type" => {
                let current = nodes
                    .first()
                    .and_then(|n| n.effects.value().and_then(|l| l.get(index)).cloned())
                    .map(|e| effect_type_name(&e).to_owned());
                let options = effect_types()
                    .iter()
                    .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
                    .collect();
                (tr("panels", "effects", "Effects"), options, current)
            }
            "grid-pattern" => {
                let current = nodes
                    .first()
                    .and_then(|n| n.layout_grids.value().and_then(|l| l.get(index)))
                    .map(|g| match grid_pattern_of(g) {
                        LayoutGridPattern::Grid => "GRID",
                        LayoutGridPattern::Rows => "ROWS",
                        LayoutGridPattern::Columns | LayoutGridPattern::Stripes => "COLUMNS",
                    })
                    .unwrap_or("GRID")
                    .to_owned();
                let options = vec![
                    (
                        "GRID".to_owned(),
                        tr("panels", "gridGrid", "Grid").to_owned(),
                    ),
                    (
                        "COLUMNS".to_owned(),
                        tr("panels", "gridColumns", "Columns").to_owned(),
                    ),
                    (
                        "ROWS".to_owned(),
                        tr("panels", "gridRows", "Rows").to_owned(),
                    ),
                ];
                (
                    tr("panels", "layoutGrids", "Layout guide"),
                    options,
                    Some(current),
                )
            }
            "grid-type" => {
                let grid = nodes
                    .first()
                    .and_then(|n| n.layout_grids.value().and_then(|l| l.get(index)));
                let is_rows = grid.is_some_and(|g| grid_pattern_of(g) == LayoutGridPattern::Rows);
                let current = grid
                    .map(|g| match grid_alignment_of(g) {
                        LayoutGridAlignment::Min => "MIN",
                        LayoutGridAlignment::Center => "CENTER",
                        LayoutGridAlignment::Max => "MAX",
                        LayoutGridAlignment::Stretch => "STRETCH",
                    })
                    .unwrap_or("STRETCH")
                    .to_owned();
                let (start, end) = if is_rows {
                    (
                        tr("panels", "gridAlignTop", "Top"),
                        tr("panels", "gridAlignBottom", "Bottom"),
                    )
                } else {
                    (
                        tr("panels", "gridAlignLeft", "Left"),
                        tr("panels", "gridAlignRight", "Right"),
                    )
                };
                let options = vec![
                    ("MIN".to_owned(), start.to_owned()),
                    (
                        "CENTER".to_owned(),
                        tr("panels", "gridAlignCenter", "Center").to_owned(),
                    ),
                    ("MAX".to_owned(), end.to_owned()),
                    (
                        "STRETCH".to_owned(),
                        tr("panels", "gridAlignStretch", "Stretch").to_owned(),
                    ),
                ];
                (tr("panels", "gridType", "Type"), options, Some(current))
            }
            "export-scale" => {
                let graph = app.document.graph();
                let setting = nodes
                    .first()
                    .or_else(|| graph.node(&app.editor.state.current_page_id))
                    .and_then(|node| node.export_settings.value()?.get(index).cloned());
                let options = super::exports::EXPORT_SCALES
                    .iter()
                    .map(|scale| {
                        let scale = number_text(*scale);
                        (scale.clone(), format!("{scale}x"))
                    })
                    .collect();
                (
                    tr("panels", "exportScale", "Export scale"),
                    options,
                    setting.map(|setting| number_text(setting.scale)),
                )
            }
            "export-format" => {
                let target = nodes.first().cloned().or_else(|| {
                    app.document
                        .graph()
                        .node(&app.editor.state.current_page_id)
                        .cloned()
                });
                let current = target.and_then(|n| {
                    n.export_settings
                        .value()
                        .and_then(|l| l.get(index))
                        .map(|e| e.format.as_str().to_owned())
                });
                let options = EXPORT_FORMATS
                    .iter()
                    .filter(|(v, _)| {
                        !matches!(*v, "pptx" | "drawio") || current.as_deref() == Some(*v)
                    })
                    .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
                    .collect();
                (
                    tr("panels", "exportFormat", "Export format"),
                    options,
                    current,
                )
            }
            // `sizingOptionsForNode`: the sizings the layer can take, plus Add/Remove min/max.
            "sizing" => {
                let Some(node) = nodes.first() else { return };
                let graph = app.document.graph();
                let mut allowed = graph.layout_sizing_options(node);
                if allowed.is_empty() {
                    allowed.push("FIXED");
                }
                let axis = if rest == "width" {
                    "HORIZONTAL"
                } else {
                    "VERTICAL"
                };
                let current = graph.layout_sizing(node, axis).to_owned();
                let mut options: Vec<(String, String)> = allowed
                    .into_iter()
                    .map(|v| {
                        let label = match v {
                            "HUG" => tr("panels", "sizingHug", "Hug"),
                            "FILL" => tr("panels", "sizingFill", "Fill"),
                            _ => tr("panels", "sizingFixed", "Fixed"),
                        };
                        (v.to_owned(), label.to_owned())
                    })
                    .collect();
                if rest == "width" {
                    let has_min = node.min_width.value().and_then(|o| *o).is_some();
                    let has_max = node.max_width.value().and_then(|o| *o).is_some();
                    options.push((
                        if has_min {
                            "remove:minWidth"
                        } else {
                            "add:minWidth"
                        }
                        .to_owned(),
                        if has_min {
                            tr("panels", "removeMinWidth", "Remove min width")
                        } else {
                            tr("panels", "addMinWidth", "Add min width")
                        }
                        .to_owned(),
                    ));
                    options.push((
                        if has_max {
                            "remove:maxWidth"
                        } else {
                            "add:maxWidth"
                        }
                        .to_owned(),
                        if has_max {
                            tr("panels", "removeMaxWidth", "Remove max width")
                        } else {
                            tr("panels", "addMaxWidth", "Add max width")
                        }
                        .to_owned(),
                    ));
                } else {
                    let has_min = node.min_height.value().and_then(|o| *o).is_some();
                    let has_max = node.max_height.value().and_then(|o| *o).is_some();
                    options.push((
                        if has_min {
                            "remove:minHeight"
                        } else {
                            "add:minHeight"
                        }
                        .to_owned(),
                        if has_min {
                            tr("panels", "removeMinHeight", "Remove min height")
                        } else {
                            tr("panels", "addMinHeight", "Add min height")
                        }
                        .to_owned(),
                    ));
                    options.push((
                        if has_max {
                            "remove:maxHeight"
                        } else {
                            "add:maxHeight"
                        }
                        .to_owned(),
                        if has_max {
                            tr("panels", "removeMaxHeight", "Remove max height")
                        } else {
                            tr("panels", "addMaxHeight", "Add max height")
                        }
                        .to_owned(),
                    ));
                }
                (
                    if rest == "width" {
                        tr("panels", "width", "Width")
                    } else {
                        tr("panels", "height", "Height")
                    },
                    options,
                    Some(current),
                )
            }
            "font-weight" => {
                let faces = self.face_options(&app);
                if faces.is_empty() {
                    return;
                }
                let current = panels.get_font_weight().to_string();
                let options = faces.into_iter().map(|s| (s.clone(), s)).collect();
                (
                    tr("panels", "fontWeight", "Font weight"),
                    options,
                    Some(current),
                )
            }
            "replace-style" => {
                let Some((styles, current)) = self.replace_style_menu(index) else {
                    return;
                };
                let options = styles.into_iter().map(|s| (s.clone(), s)).collect();
                (
                    tr("fonts", "fontStyle", "Font style"),
                    options,
                    Some(current),
                )
            }
            _ => {
                if let Some((label, options, current)) =
                    super::dp2::open_dp2_menu(menu, index, &app, &nodes)
                        .or_else(|| super::dp::open_dp_menu(menu, rest, index, &app, &nodes))
                {
                    (label, options, current)
                } else {
                    drop(app);
                    let Some((label, options, current)) = self.open_u4_menu(field) else {
                        return;
                    };
                    self.show_menu(field, label, options, current, Vec::new(), (x, y, width));
                    return;
                }
            }
        };
        drop(app);
        self.show_menu(field, label, options, current, Vec::new(), (x, y, width));
    }

    /// Lists the options over the field at `place` (its left, top and width), each with its icon
    /// when it has one.
    pub(super) fn show_menu(
        &self,
        field: &str,
        label: &str,
        options: Vec<(String, String)>,
        current: Option<String>,
        icons: Vec<slint::Image>,
        place: (f32, f32, f32),
    ) {
        let Some(window) = self.window() else { return };
        let panels = window.global::<Panels>();
        let current_index = current
            .and_then(|c| options.iter().position(|(v, l)| *v == c || *l == c))
            .map_or(-1, |i| i as i32);
        let labels: Vec<SharedString> = options.iter().map(|(_, l)| l.as_str().into()).collect();
        let values = options.into_iter().map(|(v, _)| v).collect();
        self.panels_state().menu = Some((field.to_owned(), values));
        panels.set_menu_label(label.into());
        panels.set_menu_off(ModelRc::default());
        panels.set_menu_items(ModelRc::new(VecModel::from(labels)));
        panels.set_menu_icons(ModelRc::new(VecModel::from(icons)));
        panels.set_menu_current(current_index);
        panels.set_menu_x(place.0);
        panels.set_menu_y(place.1);
        panels.set_menu_width(place.2);
        panels.set_menu_open(true);
        window.global::<Num>().set_list_open(true);
    }

    /// Applies the option at `index` of the open menu, then closes it.
    pub(super) fn menu_pick(&mut self, index: i32) {
        let picked = self.panels_state().menu.take().and_then(|(field, values)| {
            let value = values.get(usize::try_from(index).ok()?)?.clone();
            Some((field, value))
        });
        self.menu_close();
        let Some((field, value)) = picked else { return };
        if let Some(id) = field.strip_prefix("comp:") {
            self.comp_select_pick(id, &value);
            return;
        }
        if let Some(id) = field.strip_prefix("settings:") {
            self.settings_choose(id, &value);
            return;
        }
        if value.is_empty() {
            return;
        }
        let (kind, rest) = field.split_once(':').unwrap_or((field.as_str(), ""));
        let action = match kind {
            super::keymap::FILTER_LIST => {
                self.pick_shortcut_filter(&value);
                return;
            }
            "color-model" => {
                self.set_color_format(&value);
                return;
            }
            "gradient-type" => {
                self.set_gradient_type(&value);
                return;
            }
            "image-mode" => {
                self.set_image_mode(&value);
                return;
            }
            "code-source" => {
                self.set_code_source(&value);
                return;
            }
            "code-icons" => {
                self.set_code_icon_package(&value);
                return;
            }
            "blend" => format!("blend:{value}"),
            "effect-type" => format!("effect-type:{rest}:{value}"),
            "grid-pattern" => format!("grid-pattern:{rest}:{value}"),
            "grid-type" => format!("grid-type:{rest}:{value}"),
            "export-scale" => {
                self.design_field(&format!("export-scale:{rest}"), &value);
                return;
            }
            "export-format" => format!("export-format:{rest}:{value}"),
            "sizing" => {
                if let Some(prop) = value.strip_prefix("add:") {
                    self.with_app(|app| {
                        let _ = super::dp::pick_dp_menu(app, "size-limit-add", "", prop);
                    });
                    self.after_panel_edit();
                    return;
                }
                if let Some(prop) = value.strip_prefix("remove:") {
                    self.with_app(|app| {
                        let _ = super::dp::pick_dp_menu(
                            app,
                            "size-limit-menu",
                            "",
                            &format!("REMOVE:{prop}"),
                        );
                    });
                    self.after_panel_edit();
                    return;
                }
                format!("sizing:{rest}:{value}")
            }
            "font-weight" => {
                self.choose_face(&value);
                self.after_panel_edit();
                return;
            }
            field if field.starts_with("board-") => {
                self.pick_board_menu(field, &value);
                return;
            }
            "memory-enforce" => {
                self.pick_memory_menu(&field, &value);
                return;
            }
            "replace-style" => {
                self.pick_replace_style(rest.parse().unwrap_or(0), &value);
                return;
            }
            _ => {
                let mut handled = false;
                self.with_app(|app| {
                    handled = super::dp2::pick_dp2_menu(app, kind, rest, &value).unwrap_or(false);
                    if !handled {
                        handled = super::dp::pick_dp_menu(app, kind, rest, &value).unwrap_or(false);
                    }
                });
                if handled {
                    self.after_panel_edit();
                    return;
                }
                let _ = self.pick_u4_menu(kind, rest, &value);
                return;
            }
        };
        self.design_action(&action);
    }

    pub(super) fn menu_close(&mut self) {
        self.panels_state().menu = None;
        let Some(window) = self.window() else { return };
        let panels = window.global::<Panels>();
        if !panels.get_menu_open() {
            return;
        }
        panels.set_menu_open(false);
        // The list had the keyboard. The field it belongs to takes it (`SelectKeys`); when the
        // choice removed that field, it stays where this puts it.
        self.focus_canvas();
        let num = window.global::<Num>();
        num.set_list_open(false);
        num.set_list_closed(num.get_list_closed() + 1);
    }
}

/// The drop of `source` on the row of `target_id`, `offset` px into it (`useLayerDrag` onDrop).
/// The container a make-child drop went into, for the tree to open.
fn layer_drop_on(
    app: &mut App,
    source: &str,
    target_id: &str,
    offset: f64,
    _expanded: bool,
) -> Option<String> {
    let source_id = JsString::from(source);
    let target = JsString::from(target_id);
    if source_id == target {
        return None;
    }
    let App {
        document,
        editor,
        page_id,
        ..
    } = app;
    let graph = document.graph_mut();
    let target_node = graph.node(&target)?;
    let has_children = !child_ids(target_node).is_empty() && !is_generated_frame(target_node);
    let parent_of = |node: &SceneNode| -> JsString {
        match node.parent_id.value() {
            Some(Some(p)) => p.clone(),
            _ => page_id.clone(),
        }
    };
    let accepts = |graph: &scene_graph::scene::Graph, id: &JsString| -> bool {
        if graph.node(id).is_some_and(|n| kind(n) == "SLICE") {
            return false;
        }
        !matches!(
            graph.slot_scope(id),
            scene_graph::scene::slots::SlotScope::Locked { .. }
        )
    };
    let accepts_children = graph.is_container(&target) && accepts(graph, &target);
    let target_parent_id = parent_of(target_node);
    let accepts_siblings = accepts(graph, &target_parent_id);
    // `getInstruction` (tree-item hitbox): a quarter of the row at each edge reorders, the middle
    // makes a child; an expanded row with children only reorders above itself.
    let quarter = ROW_HEIGHT / 4.0;
    let instruction = if has_children {
        if offset <= quarter {
            "reorder-above"
        } else {
            "make-child"
        }
    } else if offset <= quarter {
        "reorder-above"
    } else if offset >= ROW_HEIGHT - quarter {
        "reorder-below"
    } else {
        "make-child"
    };
    let blocked = match instruction {
        "make-child" => !accepts_children,
        _ => !accepts_siblings,
    };
    if blocked {
        return None;
    }
    // The source's own row is not a drop target, nor is a layer inside it.
    if graph.is_descendant(&target, &source_id) {
        return None;
    }
    let target_parent = graph.node(&target_parent_id)?;
    let siblings = child_ids(target_parent).to_vec();
    let target_index = siblings.iter().position(|c| *c == target)? as f64;
    let at = |index: f64| -> f64 {
        match siblings.iter().position(|c| *c == source_id) {
            Some(source_index) if (source_index as f64) < index => index - 1.0,
            _ => index,
        }
    };
    let in_flow = lists_children_in_flow(target_parent);
    match instruction {
        "reorder-above" => {
            let index = at(target_index + if in_flow { 0.0 } else { 1.0 });
            let _ = editor.reorder_child_with_undo(graph, &source_id, &target_parent_id, index);
            None
        }
        "reorder-below" => {
            let index = at(target_index + if in_flow { 1.0 } else { 0.0 });
            let _ = editor.reorder_child_with_undo(graph, &source_id, &target_parent_id, index);
            None
        }
        _ => {
            if !graph.is_container(&target) {
                return None;
            }
            let count = graph.node(&target).map_or(0, |n| child_ids(n).len()) as f64;
            let _ = editor.reorder_child_with_undo(graph, &source_id, &target, count);
            Some(target_id.to_owned())
        }
    }
}

/// Fills the Design panel from the selection (`DesignPanel.vue`).
fn fill_design(panels: &Panels<'_>, app: &App, state: &mut PanelState) {
    let graph = app.document.graph();
    let nodes: Vec<&SceneNode> = app
        .editor
        .state
        .selected_ids
        .iter()
        .filter_map(|id| graph.node(id))
        .collect();
    let heading = match nodes.as_slice() {
        [node] => node.id.value().map(JsString::spelled),
        _ => None,
    };
    panels.set_heading_id(heading.unwrap_or_default().into());
    panels.set_heading_editing(state.rename_heading.clone().unwrap_or_default().into());
    let mode = match nodes.len() {
        0 => 0,
        1 => 1,
        _ => 2,
    };
    panels.set_design_mode(mode);
    let shows = mode != 0;
    panels.set_show_position(shows);
    panels.set_show_layout(shows);
    // `TextResizingControl`: the texts' shared mode (`textResizeMode`), -1 when they differ.
    let resize_modes: Vec<i32> = nodes
        .iter()
        .filter(|n| kind(n) == "TEXT")
        .map(|n| match n.text_auto_resize.value().map(|m| m.as_str()) {
            Some("WIDTH_AND_HEIGHT") => 0,
            Some("HEIGHT") => 1,
            _ => 2,
        })
        .collect();
    panels.set_show_text_resize(!resize_modes.is_empty());
    panels.set_text_resize(match resize_modes.first() {
        Some(first) if resize_modes.iter().all(|m| m == first) => *first,
        _ => -1,
    });
    panels.set_multi_layout(nodes.len() > 1);
    panels.set_show_appearance(shows);
    panels.set_show_fill(shows);
    panels.set_show_stroke(shows);
    panels.set_show_effects(shows);
    if mode == 0 {
        let color = app.page_color();
        panels.set_page_swatch(slint_color(&color, 1.0));
        panels.set_page_hex(hex(&color).into());
        panels.set_page_opacity(number_text((color.a * 100.0).round()).into());
        panels.set_show_typography(false);
        super::exports::fill_exports(panels, app, &[]);
        super::dp::fill_dp(panels, app, state);
        super::dp2::fill_dp2(panels, app, state);
        return;
    }
    if let [node] = nodes.as_slice() {
        panels.set_header_name(name_of(node).into());
        panels.set_header_type(kind(node).into());
        panels.set_header_icon(node_icon(node));
    } else {
        panels.set_header_name(
            tr_count(
                "statuses",
                "layerCount",
                nodes.len(),
                "{count} layer",
                "{count} layers",
            )
            .into(),
        );
        panels.set_header_type(SharedString::new());
        panels.set_header_icon(icon("layers-3"));
    }
    let field = |f: &dyn Fn(&SceneNode) -> f64| -> SharedString {
        shared(nodes.iter().map(|n| number_text(panel_number(f(n))))).into()
    };
    panels.set_x(field(&|n| panel_position(n, graph).0));
    panels.set_y(field(&|n| panel_position(n, graph).1));
    panels.set_rotation(field(&|n| panel_rotation(n, graph)));
    panels.set_width(field(&|n| num(&n.width)));
    panels.set_height(field(&|n| num(&n.height)));
    // `SizeAxisField`'s sizing label: `Hug` or `Fill`, nothing for a fixed size.
    let sizing_label = |axis: &str| -> SharedString {
        match nodes.first() {
            Some(node) if nodes.len() == 1 => match graph.layout_sizing(node, axis) {
                "HUG" => tr("panels", "sizingHugShort", "Hug").into(),
                "FILL" => tr("panels", "sizingFillShort", "Fill").into(),
                _ => SharedString::new(),
            },
            _ => SharedString::new(),
        }
    };
    panels.set_width_sizing(sizing_label("HORIZONTAL"));
    panels.set_height_sizing(sizing_label("VERTICAL"));
    let single = (mode == 1).then(|| nodes[0]);
    let auto = single.is_some_and(|n| layout_mode(n) != "NONE");
    panels.set_auto_layout(auto);
    if let Some(node) = single.filter(|_| auto) {
        let flow = match layout_mode(node) {
            "VERTICAL" => 1,
            "HORIZONTAL" => 2,
            "GRID" => 3,
            _ => 0,
        };
        panels.set_layout_flow(flow);
        panels.set_gap(number_text(panel_number(num(&node.item_spacing))).into());
        panels.set_gap_label(
            if flow == 2 {
                tr("panels", "horizontalGap", "Horizontal gap")
            } else {
                tr("panels", "verticalGap", "Vertical gap")
            }
            .into(),
        );
        panels.set_pad_h(number_text(panel_number(num(&node.padding_left))).into());
        panels.set_pad_v(number_text(panel_number(num(&node.padding_top))).into());
        panels.set_clip(node.clips_content.value() == Some(&true));
    }
    panels.set_ratio_locked(
        nodes
            .first()
            .is_some_and(|n| n.target_aspect_ratio.value().is_some_and(Option::is_some)),
    );
    panels.set_layer_visible(nodes.iter().all(|n| n.visible.value() != Some(&false)));
    panels.set_blend(
        shared(nodes.iter().map(|n| {
            let mode = n.blend_mode.value().map_or("PASS_THROUGH", |m| m.as_str());
            blend_label(mode).to_owned()
        }))
        .into(),
    );
    panels.set_opacity(field(&|n| num(&n.opacity) * 100.0));
    let supports_corner = |n: &&&SceneNode| {
        matches!(
            kind(n),
            "RECTANGLE"
                | "FRAME"
                | "COMPONENT"
                | "INSTANCE"
                | "COMPONENT_SET"
                | "SECTION"
                | "POLYGON"
                | "STAR"
        )
    };
    let corner_nodes: Vec<&&SceneNode> = nodes.iter().filter(supports_corner).collect();
    let radius = nodes.len() > 1 || !corner_nodes.is_empty();
    let radius_disabled = nodes.len() > 1 && corner_nodes.is_empty();
    panels.set_show_radius(radius);
    panels.set_radius_disabled(radius_disabled);
    if radius {
        let cf = |f: &dyn Fn(&SceneNode) -> f64| -> SharedString {
            if corner_nodes.is_empty() {
                SharedString::new()
            } else {
                shared(corner_nodes.iter().map(|n| number_text(panel_number(f(n))))).into()
            }
        };
        panels.set_radius(cf(&|n| num(&n.corner_radius)));
        panels.set_independent_corners(
            corner_nodes
                .first()
                .is_some_and(|n| n.independent_corners.value() == Some(&true)),
        );
        panels.set_radius_tl(cf(&|n| num(&n.top_left_radius)));
        panels.set_radius_tr(cf(&|n| num(&n.top_right_radius)));
        panels.set_radius_bl(cf(&|n| num(&n.bottom_left_radius)));
        panels.set_radius_br(cf(&|n| num(&n.bottom_right_radius)));
        panels.set_corner_smoothing(cf(&|n| num(&n.corner_smoothing) * 100.0));
    }
    let supports_grids = !nodes.is_empty()
        && nodes.iter().all(|n| {
            matches!(
                kind(n),
                "FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
            )
        });
    panels.set_show_layout_grids(supports_grids);
    if supports_grids {
        let grids_mixed = nodes.len() > 1
            && nodes
                .windows(2)
                .any(|w| w[0].layout_grids.value() != w[1].layout_grids.value());
        panels.set_layout_grids_mixed(grids_mixed);
        let grid_rows: Vec<LayoutGridRowData> = if grids_mixed {
            Vec::new()
        } else {
            nodes
                .first()
                .and_then(|n| n.layout_grids.value())
                .map(|list| {
                    list.iter()
                        .enumerate()
                        .rev()
                        .map(|(index, grid)| {
                            let pattern = grid_pattern_of(grid);
                            let align = grid_alignment_of(grid);
                            let color = grid.color.value().cloned().unwrap_or(Color {
                                r: 1.0,
                                g: 0.0,
                                b: 0.0,
                                a: 0.1,
                            });
                            let pattern_code = match pattern {
                                LayoutGridPattern::Grid => 0,
                                LayoutGridPattern::Rows => 2,
                                LayoutGridPattern::Columns | LayoutGridPattern::Stripes => 1,
                            };
                            let align_label = match (pattern, align) {
                                (LayoutGridPattern::Rows, LayoutGridAlignment::Min) => {
                                    tr("panels", "gridAlignTop", "Top")
                                }
                                (_, LayoutGridAlignment::Min) => {
                                    tr("panels", "gridAlignLeft", "Left")
                                }
                                (_, LayoutGridAlignment::Center) => {
                                    tr("panels", "gridAlignCenter", "Center")
                                }
                                (LayoutGridPattern::Rows, LayoutGridAlignment::Max) => {
                                    tr("panels", "gridAlignBottom", "Bottom")
                                }
                                (_, LayoutGridAlignment::Max) => {
                                    tr("panels", "gridAlignRight", "Right")
                                }
                                (_, LayoutGridAlignment::Stretch) => {
                                    tr("panels", "gridAlignStretch", "Stretch")
                                }
                            };
                            let count_val = grid_count_of(grid);
                            LayoutGridRowData {
                                index: index as i32,
                                pattern: pattern_code,
                                summary: grid_summary(grid).into(),
                                visible: grid.visible.value() != Some(&false),
                                expanded: state.grid_expanded == Some(index),
                                count: if count_val == -1.0 {
                                    "Auto".into()
                                } else {
                                    number_text(count_val).into()
                                },
                                align_label: align_label.into(),
                                is_stretch: align == LayoutGridAlignment::Stretch,
                                section_size: number_text(
                                    grid.section_size.value().copied().unwrap_or(10.0),
                                )
                                .into(),
                                offset: number_text(grid.offset.value().copied().unwrap_or(0.0))
                                    .into(),
                                gutter: number_text(
                                    grid.gutter_size.value().copied().unwrap_or(20.0),
                                )
                                .into(),
                                swatch: slint_color(&color, 1.0),
                                hex: hex(&color).into(),
                                opacity: number_text((color.a * 100.0).round()).into(),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        sync_rows(panels.get_layout_grids(), grid_rows, |m| {
            panels.set_layout_grids(m)
        });
    } else {
        panels.set_layout_grids_mixed(false);
        sync_rows(panels.get_layout_grids(), Vec::new(), |m| {
            panels.set_layout_grids(m)
        });
    }
    let texts: Vec<&SceneNode> = (nodes.iter())
        .filter_map(|n| typography_text(graph, n))
        .collect();
    panels.set_show_typography(!texts.is_empty());
    if !texts.is_empty() {
        // While text is edited, the panel shows the selected characters' style
        // (`selectionStyle`, selection-style.ts:113).
        let range_style = app.input.text.as_ref().and_then(|session| {
            let node = graph.node(&session.node_id)?;
            let (from, _) = session.range();
            let runs = node.style_runs.value()?;
            runs.iter()
                .find(|run| {
                    let start = run.start as usize;
                    from >= start && from < start + run.length as usize
                })
                .map(|run| run.style.clone())
        });
        let style = range_style.as_ref();
        panels.set_font_family(
            shared(texts.iter().map(|n| {
                style
                    .and_then(|s| s.font_family.value().map(JsString::spelled))
                    .or_else(|| n.font_family.value().map(JsString::spelled))
                    .unwrap_or_default()
            }))
            .into(),
        );
        panels.set_font_weight(
            shared(texts.iter().map(|n| {
                weight_name(
                    style
                        .and_then(|s| s.font_weight.value().copied())
                        .unwrap_or_else(|| num(&n.font_weight)),
                )
                .to_owned()
            }))
            .into(),
        );
        panels.set_font_size(
            shared(texts.iter().map(|n| {
                number_text(panel_number(
                    style
                        .and_then(|s| s.font_size.value().copied())
                        .unwrap_or_else(|| num(&n.font_size)),
                ))
            }))
            .into(),
        );
        panels.set_line_height(
            shared(texts.iter().map(|n| match n.line_height.value() {
                Some(Some(length)) if length.unit.as_str() == "PERCENT" => {
                    format!("{}%", number_text(panel_number(length.value)))
                }
                Some(Some(length)) => number_text(panel_number(length.value)),
                _ => "Auto".to_owned(),
            }))
            .into(),
        );
        panels.set_letter_spacing(
            // The unit stands beside the field.
            shared(texts.iter().map(|n| {
                let length = n.letter_spacing.value();
                length.map_or_else(|| "0".to_owned(), |l| number_text(panel_number(l.value)))
            }))
            .into(),
        );
        let align = texts
            .first()
            .and_then(|n| n.text_align_horizontal.value())
            .map_or("LEFT", |a| a.as_str());
        panels.set_text_align(match align {
            "CENTER" => 1,
            "RIGHT" => 2,
            "JUSTIFIED" => 3,
            _ => 0,
        });
    }
    // `useEditorPropertyList`: a list the layers do not share shows none, with a hint; strokes
    // compare only the stroked layers.
    let (fills_mixed, fill_node) = shown_list(&nodes, |n| n.fills.value().cloned(), false);
    let (strokes_mixed, stroke_node) = shown_list(&nodes, |n| n.strokes.value().cloned(), true);
    let (effects_mixed, effect_node) = shown_list(&nodes, |n| n.effects.value().cloned(), false);
    panels.set_fills_mixed(fills_mixed);
    panels.set_strokes_mixed(strokes_mixed);
    panels.set_effects_mixed(effects_mixed);
    let fills: Vec<PaintRowData> = fill_node
        .fills
        .value()
        .map(|fills| {
            fills
                .iter()
                .enumerate()
                .map(|(index, fill)| {
                    let label = super::dp2::fill_blend_label(fill.blend_mode.value());
                    paint_row(graph, index, fill, label)
                })
                .collect()
        })
        .unwrap_or_default();
    let fills = if fills_mixed { Vec::new() } else { fills };
    sync_rows(panels.get_fills(), fills, |m| panels.set_fills(m));
    let strokes: Vec<PaintRowData> = stroke_node
        .strokes
        .value()
        .map(|strokes| {
            strokes
                .iter()
                .enumerate()
                .map(|(index, stroke)| {
                    paint_row(
                        graph,
                        index,
                        &paint_of_stroke(stroke),
                        blend_label("NORMAL"),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let strokes = if strokes_mixed { Vec::new() } else { strokes };
    sync_rows(panels.get_strokes(), strokes, |m| panels.set_strokes(m));
    panels.set_stroke_weight(field(&drawn_stroke_weight));
    let effects: Vec<EffectRowData> = effect_node
        .effects
        .value()
        .map(|effects| {
            effects
                .iter()
                .enumerate()
                .map(|(index, effect)| {
                    let (label, visible) = effect_label(effect);
                    EffectRowData {
                        index: index as i32,
                        label: label.into(),
                        visible,
                        expanded: state.effect_expanded == Some(index),
                        ..super::dp::effect_row(effect)
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let effects = if effects_mixed { Vec::new() } else { effects };
    sync_rows(panels.get_effects(), effects, |m| panels.set_effects(m));
    super::exports::fill_exports(panels, app, &nodes);
    super::dp::fill_dp(panels, app, state);
    super::dp2::fill_dp2(panels, app, state);
    super::boards::hide_sections(panels, &nodes);
}

/// A paint's row: its swatch (`fillSwatchBackground`), its name or hex code and its opacity.
fn paint_row(
    graph: &scene_graph::scene::Graph,
    index: usize,
    paint: &Fill,
    blend_label: &str,
) -> PaintRowData {
    let category = Category::of(paint.type_);
    let text = match category {
        Category::Solid => hex(&paint.color),
        Category::Gradient => match paint.type_.as_str() {
            "GRADIENT_RADIAL" => tr("panels", "radialGradient", "Radial"),
            "GRADIENT_ANGULAR" => native("angular"),
            "GRADIENT_DIAMOND" => tr("shapes", "diamond", "Diamond"),
            _ => tr("panels", "linearGradient", "Linear"),
        }
        .to_owned(),
        Category::Mesh => tr("panels", "mesh", "Mesh").to_owned(),
        Category::Image => tr("panels", "image", "Image").to_owned(),
    };
    PaintRowData {
        index: index as i32,
        kind: category.tab(),
        swatch: slint_color(&paint.color, paint.opacity),
        preview: super::paint::swatch(graph, paint),
        hex: text.into(),
        opacity: number_text((paint.opacity * 100.0).round()).into(),
        visible: paint.visible,
        kind_label: category.swatch_label().into(),
        blend_label: blend_label.into(),
    }
}

/// `useTextLength`: a typed line height or letter spacing with its unit. A bare number keeps the
/// unit the texts share, and is in pixels when they share none.
fn text_length<'a>(
    app: &App,
    typed: &'a str,
    unit_of: impl Fn(&SceneNode) -> Option<&'static str>,
) -> (&'a str, &'static str) {
    if let Some(number) = typed.strip_suffix('%') {
        return (number, "PERCENT");
    }
    if let Some(number) = typed.strip_suffix("px") {
        return (number, "PIXELS");
    }
    let texts = selected_texts(app);
    let mut units = texts.iter().filter_map(unit_of);
    let unit = units.next().unwrap_or("PIXELS");
    if units.all(|other| other == unit) {
        (typed, unit)
    } else {
        (typed, "PIXELS")
    }
}

/// `typographyTargets`: the text a layer's typography edits, its own or its label's when it is a
/// shape with text.
pub(super) fn typography_text<'g>(
    graph: &'g scene_graph::scene::Graph,
    node: &'g SceneNode,
) -> Option<&'g SceneNode> {
    if kind(node) == "TEXT" {
        Some(node)
    } else {
        design_jsx::shapes::label(graph, node)
    }
}

/// The texts the Typography section shows and edits.
pub(super) fn selected_texts(app: &App) -> Vec<SceneNode> {
    let graph = app.document.graph();
    (selected_nodes(app).iter())
        .filter_map(|node| typography_text(graph, node).cloned())
        .collect()
}

pub(super) fn selected_text_ids(app: &App) -> Vec<JsString> {
    (selected_texts(app).iter())
        .filter_map(|text| text.id.value().cloned())
        .collect()
}

pub(super) fn selected_nodes(app: &App) -> Vec<SceneNode> {
    let graph = app.document.graph();
    app.editor
        .state
        .selected_ids
        .iter()
        .filter_map(|id| graph.node(id).cloned())
        .collect()
}

/// A typed value read as a number field reads it (`commitEdit`): `None` leaves the field alone.
pub(super) fn typed(text: &str, current: &str) -> Option<f64> {
    let mixed = current == "Mixed";
    let current = current
        .trim_end_matches(['%', '°'])
        .parse()
        .unwrap_or(f64::NAN);
    evaluate_number_expression(
        text.trim_end_matches(['%', '°']),
        current,
        f64::INFINITY,
        mixed,
    )
    .ok()
    .map(|(value, _)| core_editor::panel::normalize_number_value(value))
}

fn single(field: NodeField) -> NodePatch {
    NodePatch(vec![field])
}

/// The stroke weight the canvas draws, `strokes[0].weight`. A `.pen` file gives a layer that weight alone and leaves
/// `strokeWeight` at 1.
pub(super) fn drawn_stroke_weight(node: &SceneNode) -> f64 {
    let first = node.strokes.value().and_then(|strokes| strokes.first());
    first.map_or_else(|| num(&node.stroke_weight), |stroke| stroke.weight)
}

/// A field committed in the Design panel: its preview and commit as the TS control does.
fn commit_field(app: &mut App, id: &str, text: &str) -> Result<(), String> {
    let nodes = selected_nodes(app);
    if nodes.is_empty() && !id.starts_with("page") {
        return Ok(());
    }
    let graph_value = |f: &dyn Fn(&SceneNode, &scene_graph::scene::Graph) -> f64| -> String {
        shared(
            nodes
                .iter()
                .map(|n| number_text(panel_number(f(n, app.document.graph())))),
        )
    };
    if let Some((prefix, rest)) = id.split_once(':')
        && prefix.starts_with("grid-")
        && let Ok(index) = rest.parse::<usize>()
    {
        return commit_grid_field(app, prefix, index, text);
    }
    match id {
        "x" | "y" | "rotation" => {
            let current = graph_value(&|n, g| match id {
                "x" => panel_position(n, g).0,
                "y" => panel_position(n, g).1,
                _ => panel_rotation(n, g),
            });
            let Some(value) = typed(text, &current) else {
                return Ok(());
            };
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.begin_node_preview(g, JsString::from(format!("Change {id}").as_str()))?;
            for node in &nodes {
                let Some(fresh) = g.node(&JsString::from(id_of(node).as_str())).cloned() else {
                    continue;
                };
                let patch = if id == "rotation" {
                    single(NodeField::Rotation(Slot::Value(panel_rotation_change(
                        &fresh, g, value,
                    ))))
                } else {
                    let (x, y) = panel_position_change(&fresh, g, id == "x", value);
                    NodePatch(vec![
                        NodeField::X(Slot::Value(x)),
                        NodeField::Y(Slot::Value(y)),
                    ])
                };
                editor.preview_update(g, &JsString::from(id_of(node).as_str()), patch)?;
            }
            editor.commit_preview(g)
        }
        "width" | "height" => {
            let current = graph_value(&|n, _| {
                if id == "width" {
                    num(&n.width)
                } else {
                    num(&n.height)
                }
            });
            let Some(value) = typed(text, &current) else {
                return Ok(());
            };
            let value = core_editor::panel::clamp_number_value(value, 0.01, f64::INFINITY);
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from(format!("Change {id}").as_str());
            editor.begin_node_preview(g, label)?;
            for node in &nodes {
                let node_id = JsString::from(id_of(node).as_str());
                let axis = if id == "width" {
                    "HORIZONTAL"
                } else {
                    "VERTICAL"
                };
                let mut patch = if g.layout_sizing(node, axis) == "FIXED" {
                    NodePatch::default()
                } else {
                    g.layout_sizing_updates(node, axis, "FIXED")
                };
                let (w, h) = (num(&node.width), num(&node.height));
                let size = match scene_graph::scene::layout::enforced_aspect_ratio(node) {
                    Some(ratio) if id == "width" => (value, value / ratio),
                    Some(ratio) => (value * ratio, value),
                    None if id == "width" => (value, h),
                    None => (w, value),
                };
                patch.0.push(NodeField::Width(Slot::Value(size.0)));
                patch.0.push(NodeField::Height(Slot::Value(size.1)));
                let originals = g.collect_resize_descendants(&node_id).ok().flatten();
                let placed = originals
                    .as_ref()
                    .and_then(|o| {
                        g.compute_constrained_resize_changes(&node_id, (w, h), size, o)
                            .ok()
                    })
                    .unwrap_or_default();
                let mut updates = Vec::with_capacity(placed.len() + 1);
                updates.push((node_id, patch));
                updates.extend(placed);
                editor.preview_update_many(g, updates)?;
            }
            editor.commit_preview(g)
        }
        "gap" | "pad-h" | "pad-v" | "opacity" | "radius" | "radius-tl" | "radius-tr"
        | "radius-bl" | "radius-br" | "corner-smoothing" | "stroke-weight" => {
            let current = match id {
                "gap" => graph_value(&|n, _| num(&n.item_spacing)),
                "pad-h" => graph_value(&|n, _| num(&n.padding_left)),
                "pad-v" => graph_value(&|n, _| num(&n.padding_top)),
                "opacity" => graph_value(&|n, _| num(&n.opacity) * 100.0),
                "radius" => graph_value(&|n, _| num(&n.corner_radius)),
                "radius-tl" => graph_value(&|n, _| num(&n.top_left_radius)),
                "radius-tr" => graph_value(&|n, _| num(&n.top_right_radius)),
                "radius-bl" => graph_value(&|n, _| num(&n.bottom_left_radius)),
                "radius-br" => graph_value(&|n, _| num(&n.bottom_right_radius)),
                "corner-smoothing" => graph_value(&|n, _| num(&n.corner_smoothing) * 100.0),
                _ => graph_value(&|n, _| drawn_stroke_weight(n)),
            };
            let Some(value) = typed(text, &current) else {
                return Ok(());
            };
            let (label, patch) = match id {
                "gap" => (
                    "Change itemSpacing",
                    single(NodeField::Itemspacing(Slot::Value(value))),
                ),
                "pad-h" => (
                    "Change horizontal padding",
                    NodePatch(vec![
                        NodeField::Paddingleft(Slot::Value(value)),
                        NodeField::Paddingright(Slot::Value(value)),
                    ]),
                ),
                "pad-v" => (
                    "Change vertical padding",
                    NodePatch(vec![
                        NodeField::Paddingtop(Slot::Value(value)),
                        NodeField::Paddingbottom(Slot::Value(value)),
                    ]),
                ),
                "opacity" => (
                    "Change opacity",
                    single(NodeField::Opacity(Slot::Value(
                        core_editor::panel::clamp_number_value(value, 0.0, 100.0) / 100.0,
                    ))),
                ),
                "radius" => {
                    let v = core_editor::panel::clamp_number_value(value, 0.0, f64::INFINITY);
                    (
                        "Change cornerRadius",
                        NodePatch(vec![
                            NodeField::Cornerradius(Slot::Value(v)),
                            NodeField::Topleftradius(Slot::Value(v)),
                            NodeField::Toprightradius(Slot::Value(v)),
                            NodeField::Bottomleftradius(Slot::Value(v)),
                            NodeField::Bottomrightradius(Slot::Value(v)),
                        ]),
                    )
                }
                "radius-tl" | "radius-tr" | "radius-bl" | "radius-br" => {
                    let v = core_editor::panel::clamp_number_value(value, 0.0, f64::INFINITY);
                    let field = match id {
                        "radius-tl" => NodeField::Topleftradius(Slot::Value(v)),
                        "radius-tr" => NodeField::Toprightradius(Slot::Value(v)),
                        "radius-bl" => NodeField::Bottomleftradius(Slot::Value(v)),
                        _ => NodeField::Bottomrightradius(Slot::Value(v)),
                    };
                    (
                        "Change corner radius",
                        NodePatch(vec![
                            NodeField::Independentcorners(Slot::Value(true)),
                            field,
                        ]),
                    )
                }
                "corner-smoothing" => {
                    let v = core_editor::panel::clamp_number_value(value, 0.0, 100.0) / 100.0;
                    (
                        "Change corner smoothing",
                        single(NodeField::Cornersmoothing(Slot::Value(v))),
                    )
                }
                _ => (
                    "Change strokeWeight",
                    single(NodeField::Strokeweight(Slot::Value(
                        core_editor::panel::clamp_number_value(value, 0.0, f64::INFINITY),
                    ))),
                ),
            };
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.begin_node_preview(g, JsString::from(label))?;
            let targets: Vec<&SceneNode> = if matches!(id, "gap" | "pad-h" | "pad-v") {
                nodes.iter().take(1).collect()
            } else {
                nodes.iter().collect()
            };
            for node in targets {
                editor.preview_update(g, &JsString::from(id_of(node).as_str()), patch.clone())?;
            }
            editor.commit_preview(g)
        }
        "font-size" => {
            let current =
                shared((selected_texts(app).iter()).map(|n| number_text(num(&n.font_size))));
            let Some(value) = typed(text, &current) else {
                return Ok(());
            };
            let value = core_editor::panel::clamp_number_value(value, 1.0, f64::INFINITY);
            set_text_style(app, "fontSize", &format!("{{\"fontSize\":{value}}}"))
        }
        "line-height" => {
            let trimmed = text.trim();
            let json = if trimmed.eq_ignore_ascii_case("auto") || trimmed.is_empty() {
                r#"{"lineHeight":null}"#.to_owned()
            } else {
                let (number, unit) = text_length(app, trimmed, |node| {
                    let length = node.line_height.value()?.as_ref();
                    length.map(|length| length.unit.as_str())
                });
                let Some(value) = typed(number, "") else {
                    return Ok(());
                };
                format!(r#"{{"lineHeight":{{"unit":"{unit}","value":{value}}}}}"#)
            };
            set_text_style(app, "lineHeight", &json)
        }
        "letter-spacing" => {
            let trimmed = text.trim();
            let (number, unit) = text_length(app, trimmed, |node| {
                node.letter_spacing
                    .value()
                    .map(|length| length.unit.as_str())
            });
            let Some(value) = typed(number, "") else {
                return Ok(());
            };
            set_text_style(
                app,
                "letterSpacing",
                &format!(r#"{{"letterSpacing":{{"unit":"{unit}","value":{value}}}}}"#),
            )
        }
        other => {
            if let Some(index) = other.strip_prefix("fill-hex:").and_then(|i| i.parse().ok()) {
                let Some(color) = parse_hex(text) else {
                    return Ok(());
                };
                return edit_paints(app, true, index, "Change fills", |paint| {
                    paint.0.r = color.r;
                    paint.0.g = color.g;
                    paint.0.b = color.b;
                });
            }
            if let Some(index) = other
                .strip_prefix("stroke-hex:")
                .and_then(|i| i.parse().ok())
            {
                let Some(color) = parse_hex(text) else {
                    return Ok(());
                };
                return edit_paints(app, false, index, "Change strokes", |paint| {
                    paint.0.r = color.r;
                    paint.0.g = color.g;
                    paint.0.b = color.b;
                });
            }
            for (prefix, fills) in [("fill-opacity:", true), ("stroke-opacity:", false)] {
                if let Some(index) = other.strip_prefix(prefix).and_then(|i| i.parse().ok()) {
                    let Some(value) = typed(text, "") else {
                        return Ok(());
                    };
                    let opacity = core_editor::panel::clamp_number_value(value, 0.0, 100.0) / 100.0;
                    let label = if fills {
                        "Change fills"
                    } else {
                        "Change strokes"
                    };
                    return edit_paints(app, fills, index, label, |paint| *paint.1 = opacity);
                }
            }
            if let Some(index) = other
                .strip_prefix("export-scale:")
                .and_then(|i| i.parse::<usize>().ok())
            {
                let Some(value) = super::exports::typed_scale(text) else {
                    return Ok(());
                };
                let App {
                    document, editor, ..
                } = app;
                let g = document.graph_mut();
                let targets: Vec<JsString> = if nodes.is_empty() {
                    vec![editor.state.current_page_id.clone()]
                } else {
                    nodes
                        .iter()
                        .map(|n| JsString::from(id_of(n).as_str()))
                        .collect()
                };
                edit_exports(editor, g, &targets, "Update export scale", |list| {
                    if let Some(setting) = list.get_mut(index) {
                        setting.scale = clamp_export_scale(value);
                    }
                })?;
            }
            if let Some(index) = other
                .strip_prefix("export-quality:")
                .and_then(|i| i.parse::<usize>().ok())
            {
                let Some(value) = typed(text.trim_end_matches('%'), "") else {
                    return Ok(());
                };
                let App {
                    document, editor, ..
                } = app;
                let g = document.graph_mut();
                let targets: Vec<JsString> = if nodes.is_empty() {
                    vec![editor.state.current_page_id.clone()]
                } else {
                    nodes
                        .iter()
                        .map(|n| JsString::from(id_of(n).as_str()))
                        .collect()
                };
                edit_exports(editor, g, &targets, "Update export quality", |list| {
                    if let Some(setting) = list.get_mut(index) {
                        setting.quality = Field::Value(value.round().clamp(1.0, 100.0));
                    }
                })?;
            }
            if let Some(field) = other.strip_prefix("page-hex:") {
                let _ = field;
                let Some(mut color) = parse_hex(text) else {
                    return Ok(());
                };
                color.a = app.page_color().a;
                let App {
                    document, editor, ..
                } = app;
                editor.set_page_color(document.graph_mut(), &color)?;
                app.mark_changed();
                let page = app.page_id.clone();
                let _ = app.render.prepare(app.document.graph(), &page);
            }
            Ok(())
        }
    }
}

/// A text style the panel sets, with the page's fonts resolved before it (so the measure that
/// resizes the layer has the faces its runs ask for) and after it: a face the change asked for
/// lays its texts out again once loaded, as the TS font status does (`fonts/status.ts`).
fn set_text_style(app: &mut App, key: &str, json: &str) -> Result<(), String> {
    with_measured_text(app, |app| apply_text_style(app, key, json))
}

/// Runs an edit of the selected texts with their faces loaded, and measures them after it.
pub(super) fn with_measured_text(
    app: &mut App,
    edit: impl FnOnce(&mut App) -> Result<(), String>,
) -> Result<(), String> {
    let page = app.page_id.clone();
    let _ = app.render.prepare(app.document.graph(), &page);
    let result = {
        // The measure takes the faces loaded when it is installed.
        let _measurer = app.render.font_host().map(|host| host.install());
        edit(app)
    };
    let _ = app.render.prepare(app.document.graph(), &page);
    let _measurer = app.render.font_host().map(|host| host.install());
    for id in &selected_text_ids(app) {
        let _ = core_editor::e6::size_auto_resizing_text(app.document.graph_mut(), id, false);
    }
    result
}

/// A text style the panel sets (`updateEach` / the editing range, `createTextSelectionStyle`).
fn apply_text_style(app: &mut App, key: &str, json: &str) -> Result<(), String> {
    // `setFamily` records `Change font`, `setFace` `Change font style`; a typed field
    // `Change <key>` (`controls/typography/actions.ts`).
    let label = JsString::from(
        match key {
            "fontFamily" => "Change font".to_owned(),
            "fontStyle" => "Change font style".to_owned(),
            _ => format!("Change {key}"),
        }
        .as_str(),
    );
    let Some(patch) = patch_from_json(json) else {
        return Ok(());
    };
    // While text is edited with characters selected, the style goes to them.
    if app.input.text.is_some() {
        let mut style = CharacterStyleOverride::default();
        for field in &patch.0 {
            match field {
                NodeField::Fontsize(Slot::Value(v)) => style.font_size = Field::Value(*v),
                NodeField::Fontfamily(Slot::Value(v)) => {
                    style.font_family = Field::Value(v.clone());
                }
                NodeField::Letterspacing(Slot::Value(v)) => {
                    style.letter_spacing = Field::Value(v.length.clone());
                }
                _ => {}
            }
        }
        let App {
            document,
            editor,
            input,
            ..
        } = app;
        if input.style_selected_text(editor, document.graph_mut(), &style, label.clone())? {
            return Ok(());
        }
    }
    let targets = selected_texts(app);
    if targets.is_empty() {
        return Ok(());
    }
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    editor.run_batch(g, &label, |editor, g| {
        for target in &targets {
            let id = JsString::from(id_of(target).as_str());
            let changes = editor.layer_changes(g, &id, &patch);
            editor.update_node_with_undo(g, &id, &changes, label.clone())?;
        }
        Ok(())
    })
}

/// Edits paint `index` of every selected layer's fills or strokes in one step.
fn edit_paints(
    app: &mut App,
    fills: bool,
    index: usize,
    label: &str,
    edit: impl Fn((&mut Color, &mut f64)),
) -> Result<(), String> {
    let nodes = selected_nodes(app);
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    let label = JsString::from(label);
    editor.run_batch(g, &label, |editor, g| {
        for node in &nodes {
            let id = JsString::from(id_of(node).as_str());
            let field = if fills {
                let Some(mut list) = node.fills.value().cloned() else {
                    continue;
                };
                let Some(paint) = list.get_mut(index) else {
                    continue;
                };
                edit((&mut paint.color, &mut paint.opacity));
                NodeField::Fills(Slot::Value(list))
            } else {
                let Some(mut list) = node.strokes.value().cloned() else {
                    continue;
                };
                let Some(paint) = list.get_mut(index) else {
                    continue;
                };
                edit((&mut paint.color, &mut paint.opacity));
                NodeField::Strokes(Slot::Value(list))
            };
            editor.update_node_with_undo(g, &id, &single(field), label.clone())?;
        }
        Ok(())
    })
}

/// A Design panel button's action on the selection.
fn run_action(app: &mut App, action: &str) -> Result<(), String> {
    let points = match action {
        "align-left" => Some(("horizontal", "min")),
        "align-center-h" => Some(("horizontal", "center")),
        "align-right" => Some(("horizontal", "max")),
        "align-top" => Some(("vertical", "min")),
        "align-center-v" => Some(("vertical", "center")),
        "align-bottom" => Some(("vertical", "max")),
        _ => None,
    };
    if points.is_some_and(|(axis, edge)| app.align_path(axis, edge)) {
        return Ok(());
    }
    let nodes = selected_nodes(app);
    let texts = selected_texts(app);
    let ids: Vec<JsString> = nodes
        .iter()
        .map(|n| JsString::from(id_of(n).as_str()))
        .collect();
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    let (kind_name, rest) = action.split_once(':').unwrap_or((action, ""));
    let index: usize = rest.split(':').next().unwrap_or("").parse().unwrap_or(0);
    match kind_name {
        "align-left" => editor.align_nodes(g, &ids, true, "min"),
        "align-center-h" => editor.align_nodes(g, &ids, true, "center"),
        "align-right" => editor.align_nodes(g, &ids, true, "max"),
        "align-top" => editor.align_nodes(g, &ids, false, "min"),
        "align-center-v" => editor.align_nodes(g, &ids, false, "center"),
        "align-bottom" => editor.align_nodes(g, &ids, false, "max"),
        "flip-h" => editor.flip_nodes(g, &ids, true),
        "flip-v" => editor.flip_nodes(g, &ids, false),
        "rotate-90" => editor.rotate_nodes(g, &ids, 90.0),
        "flow" => {
            let Some(node) = nodes.first() else {
                return Ok(());
            };
            let to = match index {
                1 => "VERTICAL",
                2 => "HORIZONTAL",
                3 => "GRID",
                _ => "NONE",
            };
            editor.set_layout_mode(g, &JsString::from(id_of(node).as_str()), to)
        }
        // `setAxisSizing(axis, sizing)` (`controls/layout/helpers.ts`).
        "sizing" => {
            let mut parts = rest.split(':');
            let axis = parts.next().unwrap_or("");
            let Some(value) = parts.next() else {
                return Ok(());
            };
            let Some(node) = nodes.first() else {
                return Ok(());
            };
            let sizing_axis = if axis == "width" {
                "HORIZONTAL"
            } else {
                "VERTICAL"
            };
            let patch = g.layout_sizing_updates(node, sizing_axis, value);
            editor.update_node_with_undo(
                g,
                &JsString::from(id_of(node).as_str()),
                &patch,
                JsString::from(format!("Set {axis} sizing").as_str()),
            )
        }
        // `setTextResize` (`controls/selection-layout/use.ts`): every selected text, one step.
        "text-resize" => {
            let value = ["WIDTH_AND_HEIGHT", "HEIGHT", "NONE"][index.min(2)];
            let Some(patch) = patch_from_json(&format!(r#"{{"textAutoResize":"{value}"}}"#)) else {
                return Ok(());
            };
            let texts: Vec<JsString> = nodes
                .iter()
                .filter(|n| kind(n) == "TEXT")
                .map(|n| JsString::from(id_of(n).as_str()))
                .collect();
            let label = JsString::from("Set text resizing");
            editor.run_batch(g, &label, |editor, g| {
                for id in &texts {
                    editor.update_node_with_undo(g, id, &patch, JsString::from("Update"))?;
                    core_editor::e6::size_auto_resizing_text(g, id, false)?;
                }
                Ok(())
            })
        }
        // `setBlendMode` (`controls/appearance/helpers.ts`).
        "blend" => {
            let Some(mode) = scene_graph::types::BlendMode::from_units(
                &rest.encode_utf16().collect::<Vec<u16>>(),
            ) else {
                return Ok(());
            };
            let targets: Vec<&SceneNode> = if nodes.len() > 1 {
                nodes.iter().collect()
            } else {
                nodes.first().into_iter().collect()
            };
            let changed: Vec<JsString> = targets
                .iter()
                .filter(|n| n.blend_mode.value() != Some(&mode))
                .map(|n| JsString::from(id_of(n).as_str()))
                .collect();
            if changed.is_empty() {
                return Ok(());
            }
            let label = JsString::from("Change blend mode");
            editor.run_batch(g, &label, |editor, g| {
                for id in &changed {
                    editor.update_node_with_undo(
                        g,
                        id,
                        &single(NodeField::Blendmode(Slot::Value(mode))),
                        label.clone(),
                    )?;
                }
                Ok(())
            })
        }
        // `updateType` (`controls/effects/helpers.ts`): the active layer's effect as the new
        // type, patched onto that effect of every target (`Change effects`).
        "effect-type" => {
            let Some(to) = rest.split_once(':').map(|(_, t)| t.to_owned()) else {
                return Ok(());
            };
            let Some(previous) = nodes
                .first()
                .and_then(|n| n.effects.value().and_then(|l| l.get(index)).cloned())
            else {
                return Ok(());
            };
            if effect_type_name(&previous) == to {
                return Ok(());
            }
            let targets: Vec<&SceneNode> = if nodes.len() > 1 {
                nodes.iter().collect()
            } else {
                nodes.first().into_iter().collect()
            };
            let label = JsString::from("Change effects");
            editor.run_batch(g, &label, |editor, g| {
                for node in &targets {
                    let mut list = node.effects.value().cloned().unwrap_or_default();
                    let Some(current) = list.get(index) else {
                        continue;
                    };
                    let Some(next) = effect_of_type(&to, &previous, current) else {
                        continue;
                    };
                    list[index] = next;
                    let id = JsString::from(id_of(node).as_str());
                    let patch = editor.layer_changes(
                        g,
                        &id,
                        &single(NodeField::Effects(Slot::Value(list))),
                    );
                    editor.update_node_with_undo(g, &id, &patch, label.clone())?;
                }
                Ok(())
            })
        }
        // `selection.toggleMask` (`SelectionActionsControl.vue`): `editor.maskSelected()`.
        "mask" => editor.mask_selected(g).map(|_| ()),
        "toggle-independent-corners" => {
            let Some(node) = nodes.first() else {
                return Ok(());
            };
            let current = node.independent_corners.value() == Some(&true);
            let next = !current;
            let uniform = num(&node.corner_radius);
            let patch = if next {
                NodePatch(vec![
                    NodeField::Independentcorners(Slot::Value(true)),
                    NodeField::Topleftradius(Slot::Value(
                        node.top_left_radius.value().copied().unwrap_or(uniform),
                    )),
                    NodeField::Toprightradius(Slot::Value(
                        node.top_right_radius.value().copied().unwrap_or(uniform),
                    )),
                    NodeField::Bottomleftradius(Slot::Value(
                        node.bottom_left_radius.value().copied().unwrap_or(uniform),
                    )),
                    NodeField::Bottomrightradius(Slot::Value(
                        node.bottom_right_radius.value().copied().unwrap_or(uniform),
                    )),
                ])
            } else {
                let first_r = node.top_left_radius.value().copied().unwrap_or(uniform);
                NodePatch(vec![
                    NodeField::Independentcorners(Slot::Value(false)),
                    NodeField::Cornerradius(Slot::Value(first_r)),
                    NodeField::Topleftradius(Slot::Value(first_r)),
                    NodeField::Toprightradius(Slot::Value(first_r)),
                    NodeField::Bottomleftradius(Slot::Value(first_r)),
                    NodeField::Bottomrightradius(Slot::Value(first_r)),
                ])
            };
            let label = JsString::from("Toggle independent corners");
            let id = JsString::from(id_of(node).as_str());
            editor.update_node_with_undo(g, &id, &patch, label)
        }
        "grid-add" => {
            let grid = LayoutGrid {
                visible: Field::Value(true),
                color: Field::Value(Color {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.1,
                }),
                pattern: Field::Value(LayoutGridPattern::Grid),
                alignment: Field::Value(LayoutGridAlignment::Stretch),
                count: Field::Value(Some(5.0)),
                gutter_size: Field::Value(20.0),
                offset: Field::Value(0.0),
                section_size: Field::Value(10.0),
                ..LayoutGrid::default()
            };
            let mixed = nodes.len() > 1
                && nodes
                    .windows(2)
                    .any(|w| w[0].layout_grids.value() != w[1].layout_grids.value());
            let label = JsString::from("Add layout guide");
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    let mut list = if mixed {
                        Vec::new()
                    } else {
                        g.node(id)
                            .and_then(|n| n.layout_grids.value().cloned())
                            .unwrap_or_default()
                    };
                    list.push(grid.clone());
                    editor.update_node_with_undo(
                        g,
                        id,
                        &single(NodeField::Layoutgrids(Slot::Value(list))),
                        label.clone(),
                    )?;
                }
                Ok(())
            })
        }
        "grid-remove" => {
            let label = JsString::from("Remove layout guide");
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    let mut list = g
                        .node(id)
                        .and_then(|n| n.layout_grids.value().cloned())
                        .unwrap_or_default();
                    if index < list.len() {
                        list.remove(index);
                        editor.update_node_with_undo(
                            g,
                            id,
                            &single(NodeField::Layoutgrids(Slot::Value(list))),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })
        }
        "grid-visible" => {
            let label = JsString::from("Toggle layout guide");
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    let mut list = g
                        .node(id)
                        .and_then(|n| n.layout_grids.value().cloned())
                        .unwrap_or_default();
                    if let Some(grid) = list.get_mut(index) {
                        let next = grid.visible.value() == Some(&false);
                        grid.visible = Field::Value(next);
                        editor.update_node_with_undo(
                            g,
                            id,
                            &single(NodeField::Layoutgrids(Slot::Value(list))),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })
        }
        "grid-pattern" => {
            let Some(to) = rest.split_once(':').map(|(_, p)| p.to_owned()) else {
                return Ok(());
            };
            let pattern = match to.as_str() {
                "COLUMNS" => LayoutGridPattern::Columns,
                "ROWS" => LayoutGridPattern::Rows,
                _ => LayoutGridPattern::Grid,
            };
            let label = JsString::from("Change grid pattern");
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    let mut list = g
                        .node(id)
                        .and_then(|n| n.layout_grids.value().cloned())
                        .unwrap_or_default();
                    if let Some(grid) = list.get_mut(index) {
                        grid.pattern = Field::Value(pattern);
                        grid.axis = Field::Value(if pattern == LayoutGridPattern::Rows {
                            LayoutGridAxis::Y
                        } else {
                            LayoutGridAxis::X
                        });
                        if pattern == LayoutGridPattern::Grid {
                            let s = grid.section_size.value().copied().unwrap_or(10.0);
                            grid.section_size = Field::Value(if s > 0.0 { s } else { 10.0 });
                        } else {
                            let c = grid_count_of(grid);
                            grid.count = Field::Value(Some(if c > 1.0 { c } else { 5.0 }));
                            if grid.gutter_size.value().is_none() {
                                grid.gutter_size = Field::Value(20.0);
                            }
                            if grid.offset.value().is_none() {
                                grid.offset = Field::Value(0.0);
                            }
                            grid.alignment = Field::Value(grid_alignment_of(grid));
                        }
                        editor.update_node_with_undo(
                            g,
                            id,
                            &single(NodeField::Layoutgrids(Slot::Value(list))),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })
        }
        "grid-type" => {
            let Some(to) = rest.split_once(':').map(|(_, a)| a.to_owned()) else {
                return Ok(());
            };
            let align = match to.as_str() {
                "MIN" => LayoutGridAlignment::Min,
                "CENTER" => LayoutGridAlignment::Center,
                "MAX" => LayoutGridAlignment::Max,
                _ => LayoutGridAlignment::Stretch,
            };
            let label = JsString::from("Change grid type");
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    let mut list = g
                        .node(id)
                        .and_then(|n| n.layout_grids.value().cloned())
                        .unwrap_or_default();
                    if let Some(grid) = list.get_mut(index) {
                        grid.alignment = Field::Value(align);
                        grid.type_ = Field::Value(align);
                        if align == LayoutGridAlignment::Stretch && grid_count_of(grid) == -1.0 {
                            grid.count = Field::Value(Some(5.0));
                        }
                        editor.update_node_with_undo(
                            g,
                            id,
                            &single(NodeField::Layoutgrids(Slot::Value(list))),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })
        }
        // `toggleAspectRatioLock` (`controls/layout/helpers.ts`).
        "lock-ratio" => {
            let Some(node) = nodes.first() else {
                return Ok(());
            };
            if !g.aspect_ratio_lock_editable(node) {
                return Ok(());
            }
            let locked = node
                .target_aspect_ratio
                .value()
                .is_some_and(Option::is_some);
            let json = if locked {
                r#"{"targetAspectRatio":null}"#.to_owned()
            } else {
                format!(
                    r#"{{"targetAspectRatio":{{"x":{},"y":{}}}}}"#,
                    node.width.value().copied().unwrap_or(0.0),
                    node.height.value().copied().unwrap_or(0.0)
                )
            };
            let Some(patch) = patch_from_json(&json) else {
                return Ok(());
            };
            editor.update_node_with_undo(
                g,
                &JsString::from(id_of(node).as_str()),
                &patch,
                JsString::from("Toggle aspect ratio lock"),
            )
        }
        "clip" => {
            for node in &nodes {
                let clips = node.clips_content.value() == Some(&true);
                editor.update_node_with_undo(
                    g,
                    &JsString::from(id_of(node).as_str()),
                    &single(NodeField::Clipscontent(Slot::Value(!clips))),
                    JsString::from("Toggle clip content"),
                )?;
            }
            Ok(())
        }
        "text-align" => {
            let value = ["LEFT", "CENTER", "RIGHT", "JUSTIFIED"][index.min(3)];
            let json = format!(r#"{{"textAlignHorizontal":"{value}"}}"#);
            let Some(patch) = patch_from_json(&json) else {
                return Ok(());
            };
            let label = JsString::from("Change text alignment");
            editor.run_batch(g, &label, |editor, g| {
                for node in &texts {
                    editor.update_node_with_undo(
                        g,
                        &JsString::from(id_of(node).as_str()),
                        &patch,
                        label.clone(),
                    )?;
                }
                Ok(())
            })
        }
        "fill-add" | "stroke-add" | "effect-add" | "fill-remove" | "stroke-remove"
        | "effect-remove" | "fill-visible" | "stroke-visible" | "effect-visible" | "fill-move"
        | "stroke-move" | "effect-move" => {
            let (list, op) = kind_name.split_once('-').unwrap_or((kind_name, ""));
            // `fill-move:<from>:<to>`.
            let to = rest.split_once(':').and_then(|(_, to)| to.parse().ok());
            match list {
                "fill" => {
                    let kind = ListKind {
                        key: "fills",
                        get: |n: &SceneNode| n.fills.value().cloned().unwrap_or_default(),
                        field: |l| NodeField::Fills(Slot::Value(l)),
                        toggle: |paint| paint.visible = !paint.visible,
                    };
                    let item = match patch_from_json(&format!(r#"{{"fills":[{DEFAULT_FILL}]}}"#))
                        .and_then(|p| p.0.into_iter().next())
                    {
                        Some(NodeField::Fills(Slot::Value(mut l))) => l.pop(),
                        _ => None,
                    };
                    let Some(op) = list_op(op, index, to, item) else {
                        return Ok(());
                    };
                    edit_property_list(editor, g, &nodes, &kind, op)
                }
                "stroke" => {
                    let kind = ListKind {
                        key: "strokes",
                        get: |n: &SceneNode| n.strokes.value().cloned().unwrap_or_default(),
                        field: |l| NodeField::Strokes(Slot::Value(l)),
                        toggle: |paint| paint.visible = !paint.visible,
                    };
                    let item =
                        match patch_from_json(&format!(r#"{{"strokes":[{DEFAULT_STROKE}]}}"#))
                            .and_then(|p| p.0.into_iter().next())
                        {
                            Some(NodeField::Strokes(Slot::Value(mut l))) => l.pop(),
                            _ => None,
                        };
                    let Some(op) = list_op(op, index, to, item) else {
                        return Ok(());
                    };
                    edit_property_list(editor, g, &nodes, &kind, op)
                }
                _ => {
                    let kind = ListKind {
                        key: "effects",
                        get: |n: &SceneNode| n.effects.value().cloned().unwrap_or_default(),
                        field: |l| NodeField::Effects(Slot::Value(l)),
                        toggle: |effect| match effect {
                            Effect::ShadowEffect(e) => e.visible = !e.visible,
                            Effect::NoiseEffect(e) => e.visible = !e.visible,
                            Effect::ShaderEffect(e) => e.visible = !e.visible,
                            Effect::TextureEffect(e) => e.visible = !e.visible,
                        },
                    };
                    let item =
                        match patch_from_json(&format!(r#"{{"effects":[{DEFAULT_EFFECT}]}}"#))
                            .and_then(|p| p.0.into_iter().next())
                        {
                            Some(NodeField::Effects(Slot::Value(mut l))) => l.pop(),
                            _ => None,
                        };
                    let Some(op) = list_op(op, index, to, item) else {
                        return Ok(());
                    };
                    edit_property_list(editor, g, &nodes, &kind, op)
                }
            }
        }
        "export-add" | "export-remove" | "export-format" => {
            let targets: Vec<JsString> = if ids.is_empty() {
                vec![editor.state.current_page_id.clone()]
            } else {
                ids.clone()
            };
            match kind_name {
                "export-add" => edit_exports(editor, g, &targets, "Add export setting", |list| {
                    // `nextExportSetting`: each added row doubles the previous scale.
                    let next = match list.last() {
                        None => ExportSetting {
                            scale: 1.0,
                            format: ExportFormatId::Png,
                            quality: Field::Absent,
                        },
                        Some(last) => ExportSetting {
                            scale: clamp_export_scale(last.scale * 2.0),
                            format: last.format,
                            quality: last.quality.clone(),
                        },
                    };
                    list.push(next);
                }),
                "export-remove" => {
                    edit_exports(editor, g, &targets, "Remove export setting", |list| {
                        if index < list.len() {
                            list.remove(index);
                        }
                    })
                }
                _ => {
                    let Some(format) = rest.split_once(':').and_then(|(_, f)| {
                        ExportFormatId::from_units(&f.encode_utf16().collect::<Vec<u16>>())
                    }) else {
                        return Ok(());
                    };
                    edit_exports(editor, g, &targets, "Update export format", |list| {
                        if let Some(setting) = list.get_mut(index) {
                            if !format_supports_quality(format.as_str()) {
                                setting.quality = Field::Absent;
                            }
                            setting.format = format;
                        }
                    })
                }
            }
        }
        _ => Ok(()),
    }
}

/// What a property-list edit does (`controls/property-list/use.ts`).
enum ListOp<T> {
    Add(T),
    Remove(usize),
    Toggle(usize),
    Move(usize, usize),
}

fn list_op<T>(op: &str, index: usize, to: Option<usize>, item: Option<T>) -> Option<ListOp<T>> {
    match op {
        "add" => item.map(ListOp::Add),
        "remove" => Some(ListOp::Remove(index)),
        "move" => to.map(|to| ListOp::Move(index, to)),
        _ => Some(ListOp::Toggle(index)),
    }
}

/// One list `useEditorPropertyList` edits: its key, how to read and write it, and how an
/// item's eye toggles.
struct ListKind<T> {
    key: &'static str,
    get: fn(&SceneNode) -> Vec<T>,
    field: fn(Vec<T>) -> NodeField,
    toggle: fn(&mut T),
}

/// `useEditorPropertyList(propKey)`'s `add`, `remove` and `toggleVisibility`: a multi-selection
/// edits every layer (an add replaces each list with the one item, `Set <key>`), one layer edits
/// the active one; a layer without items takes the shown ones; bindings follow their items.
fn edit_property_list<T: Clone + PartialEq>(
    editor: &mut core_editor::Editor,
    g: &mut scene_graph::scene::Graph,
    selected: &[SceneNode],
    kind: &ListKind<T>,
    op: ListOp<T>,
) -> Result<(), String> {
    let multi = selected.len() > 1;
    // Figma leaves layers without strokes out when it compares strokes.
    let mut shown: Vec<&SceneNode> = selected.iter().collect();
    if kind.key == "strokes" {
        let stroked: Vec<&SceneNode> = selected
            .iter()
            .filter(|n| !(kind.get)(n).is_empty())
            .collect();
        if !stroked.is_empty() {
            shown = stroked;
        }
    }
    let mixed = shown.len() > 1
        && shown
            .iter()
            .skip(1)
            .any(|n| (kind.get)(n) != (kind.get)(shown[0]));
    let items = if mixed {
        Vec::new()
    } else {
        shown.first().map(|n| (kind.get)(n)).unwrap_or_default()
    };
    let prop_array = |node: &SceneNode| {
        let own = (kind.get)(node);
        if own.is_empty() && !mixed {
            items.clone()
        } else {
            own
        }
    };
    let targets: Vec<&SceneNode> = if multi {
        selected.iter().collect()
    } else {
        selected.first().into_iter().collect()
    };
    let key = kind.key;
    let label = JsString::from(
        match &op {
            ListOp::Add(_) if multi => format!("Set {key}"),
            ListOp::Add(_) => format!("Add {key}"),
            ListOp::Remove(_) => format!("Remove {key}"),
            ListOp::Toggle(_) => format!("Toggle {key} visibility"),
            ListOp::Move(..) => format!("Reorder {key}"),
        }
        .as_str(),
    );
    let batch = targets.len() > 1;
    let apply = |editor: &mut core_editor::Editor, g: &mut scene_graph::scene::Graph| {
        for node in &targets {
            let id = JsString::from(id_of(node).as_str());
            let (list, sources): (Vec<T>, Option<Vec<Option<usize>>>) = match &op {
                ListOp::Add(item) if multi => (vec![item.clone()], Some(vec![None])),
                ListOp::Add(item) => {
                    let mut list = prop_array(node);
                    let sources = (0..list.len()).map(Some).chain([None]).collect();
                    list.push(item.clone());
                    (list, Some(sources))
                }
                ListOp::Remove(index) => {
                    let current = prop_array(node);
                    let kept: Vec<usize> = (0..current.len()).filter(|i| i != index).collect();
                    let list = kept.iter().map(|&i| current[i].clone()).collect();
                    (list, Some(kept.into_iter().map(Some).collect()))
                }
                // `moveItem` over the list's positions.
                ListOp::Move(from, to) => {
                    let current = prop_array(node);
                    let mut order: Vec<usize> = (0..current.len()).collect();
                    if *from < order.len() {
                        let moved = order.remove(*from);
                        order.insert((*to).min(order.len()), moved);
                    }
                    let list = order.iter().map(|&i| current[i].clone()).collect();
                    (list, Some(order.into_iter().map(Some).collect()))
                }
                ListOp::Toggle(index) => {
                    let Some(live) = g.node(&id) else { continue };
                    let mut list = prop_array(live);
                    let Some(item) = list.get_mut(*index) else {
                        continue;
                    };
                    (kind.toggle)(item);
                    (list, None)
                }
            };
            let mut changes = vec![(kind.field)(list)];
            if let Some(sources) = sources {
                let bound = node.bound_variables.value().cloned().unwrap_or_default();
                changes.push(NodeField::Boundvariables(Slot::Value(
                    list_bindings_after_edit(&bound, key, &sources),
                )));
            }
            let patch = editor.layer_changes(g, &id, &NodePatch(changes));
            editor.update_node_with_undo(g, &id, &patch, label.clone())?;
        }
        Ok(())
    };
    if batch {
        editor.run_batch(g, &label, apply)
    } else {
        apply(editor, g)
    }
}

/// `listBindingsAfterEdit(boundVariables, list, sources)` (`scene-graph/src/variables/bindings.ts`):
/// a binding on `<list>/<i>/...` moves with its item and goes with a removed one.
fn list_bindings_after_edit(
    bound: &Record<JsString>,
    list: &str,
    sources: &[Option<usize>],
) -> Record<JsString> {
    let prefix: Vec<u16> = format!("{list}/").encode_utf16().collect();
    let mut moved = Vec::new();
    for (field, variable) in &bound.0 {
        let Some(rest) = field.0.strip_prefix(prefix.as_slice()) else {
            moved.push((field.clone(), variable.clone()));
            continue;
        };
        let mut parts = rest.split(|&u| u == u16::from(b'/'));
        let index = parts.next().unwrap_or_default();
        let property: Vec<&[u16]> = parts.collect();
        let next = js_number(index).and_then(|n| {
            sources
                .iter()
                .position(|s| s.is_some_and(|s| s as f64 == n))
        });
        if let Some(next) = next
            && !property.is_empty()
        {
            let mut name = prefix.clone();
            name.extend(next.to_string().encode_utf16());
            for part in property {
                name.push(u16::from(b'/'));
                name.extend_from_slice(part);
            }
            moved.push((JsString(name), variable.clone()));
        }
    }
    Record(moved)
}

/// `Number(text)` for the index part of a binding path: `None` for NaN.
fn js_number(units: &[u16]) -> Option<f64> {
    let text = String::from_utf16(units).ok()?;
    let text = text.trim();
    if text.is_empty() {
        return Some(0.0);
    }
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return u64::from_str_radix(hex, 16).ok().map(|n| n as f64);
    }
    if !text
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
    {
        return None;
    }
    text.parse::<f64>().ok()
}

/// `clampExportScale(scale)` (`scene-graph/src/export-scale.ts`).
fn clamp_export_scale(scale: f64) -> f64 {
    scale.clamp(0.01, 1024.0)
}

/// `formatSupportsQuality(format)`: the formats that compress with a quality (JPG, WEBP).
fn format_supports_quality(format: &str) -> bool {
    matches!(format, "jpg" | "webp")
}

/// `updateEveryTarget` (`packages/vue/src/document/export/helpers.ts`): every target's export
/// settings changed in one undo step, the `exportSettings` plugin data kept in step.
fn edit_exports(
    editor: &mut core_editor::Editor,
    g: &mut scene_graph::scene::Graph,
    targets: &[JsString],
    label: &str,
    update: impl Fn(&mut Vec<ExportSetting>),
) -> Result<(), String> {
    let label = JsString::from(label);
    editor.run_batch(g, &label, |editor, g| {
        for id in targets {
            let Some(node) = g.node(id) else { continue };
            let mut settings = node.export_settings.value().cloned().unwrap_or_default();
            update(&mut settings);
            let entries = node.plugin_data.value().cloned().unwrap_or_default();
            let mut plugin_data = scene_graph::scene::plugin_data::without_plugin_data(
                Some(&entries),
                &["exportSettings"],
            )?;
            if !settings.is_empty() {
                plugin_data.push(PluginDataEntry {
                    key: "exportSettings".into(),
                    plugin_id: "pairdraw".into(),
                    value: export_settings_json(&settings).as_str().into(),
                });
            }
            let patch = NodePatch(vec![
                NodeField::Exportsettings(Slot::Value(settings)),
                NodeField::Plugindata(Slot::Value(plugin_data)),
            ]);
            editor.update_node_with_undo(g, id, &patch, label.clone())?;
        }
        Ok(())
    })
}

/// `JSON.stringify(settings)` for the settings the panel writes (`{ scale, format, quality? }`).
fn export_settings_json(settings: &[ExportSetting]) -> String {
    let rows: Vec<String> = settings
        .iter()
        .map(|s| {
            let quality = s
                .quality
                .value()
                .map(|q| format!(r#","quality":{q}"#))
                .unwrap_or_default();
            format!(
                r#"{{"scale":{},"format":"{}"{quality}}}"#,
                s.scale,
                s.format.as_str()
            )
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// `toggleAutoLayout(editor)` (`src/app/shell/keyboard/actions.ts`): one frame turns its auto
/// layout on or off; other layers are wrapped in a new auto layout frame.
pub fn toggle_auto_layout(app: &mut App) -> bool {
    let nodes = selected_nodes(app);
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    if let [node] = nodes.as_slice()
        && kind(node) == "FRAME"
    {
        let to = if layout_mode(node) == "NONE" {
            "VERTICAL"
        } else {
            "NONE"
        };
        return editor
            .set_layout_mode(g, &JsString::from(id_of(node).as_str()), to)
            .is_ok();
    }
    if nodes.is_empty() {
        return false;
    }
    editor.wrap_in_auto_layout(g, &nodes).is_ok()
}

/// `removeSelectionAutoLayout(editor)` (`src/app/shell/keyboard/auto-layout.ts:10`).
pub fn remove_selection_auto_layout(app: &mut App) -> bool {
    let ids: Vec<JsString> = selected_nodes(app)
        .into_iter()
        .filter(|n| layout_mode(n) != "NONE")
        .map(|n| JsString::from(id_of(&n).as_str()))
        .collect();
    if ids.is_empty() {
        return false;
    }
    let App {
        document, editor, ..
    } = app;
    editor
        .run_batch(
            document.graph_mut(),
            &JsString::from("Remove auto layout"),
            |editor, g| {
                for id in &ids {
                    editor.set_layout_mode(g, id, "NONE")?;
                }
                Ok(())
            },
        )
        .is_ok()
}

/// Wires the `Panels` callbacks to the shell.
pub(super) fn install(window: &crate::MainWindow, shell: &std::rc::Rc<RefCell<Shell>>) {
    let panels = window.global::<Panels>();
    let weak = std::rc::Rc::downgrade(shell);
    // A panel callback may fire while the shell is busy (a field losing focus as the panel
    // rebuilds); such a call is dropped rather than re-entering it.
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    {
        let with = with.clone();
        panels.on_choose_view(move |view| with(&|s| s.choose_panel_view(&view)));
    }
    {
        let with = with.clone();
        panels.on_search_layers(move |query| with(&|s| s.search_layers(&query)));
    }
    {
        let with = with.clone();
        panels.on_page_click(move |id| with(&|s| s.page_click(&id)));
    }
    {
        let with = with.clone();
        panels.on_page_rename_start(move |id| with(&|s| s.page_rename_start(&id)));
    }
    {
        let with = with.clone();
        panels.on_page_rename(move |id, name| with(&|s| s.page_rename(&id, &name)));
    }
    {
        let with = with.clone();
        panels.on_rename_cancel(move || with(&|s| s.rename_cancel()));
    }
    {
        let with = with.clone();
        panels.on_add_page(move || with(&|s| s.add_page()));
    }
    {
        let with = with.clone();
        panels.on_delete_page(move |id| with(&|s| s.delete_page(&id)));
    }
    {
        let with = with.clone();
        panels.on_page_drop(move |id, y| with(&|s| s.page_drop(&id, f64::from(y))));
    }
    {
        let with = with.clone();
        panels.on_page_context(move |id, x, y| {
            with(&|s| s.open_page_context_menu(&id, f64::from(x), f64::from(y)));
        });
    }
    {
        let with = with.clone();
        panels.on_layer_context(move |id, x, y| {
            with(&|s| s.open_layer_context_menu(&id, f64::from(x), f64::from(y)));
        });
    }
    {
        let with = with.clone();
        panels.on_layer_click(move |id, range, additive| {
            with(&|s| s.layer_click(&id, range, additive))
        });
    }
    {
        let with = with.clone();
        panels.on_layer_rename_start(move |id| with(&|s| s.layer_rename_start(&id)));
    }
    {
        let with = with.clone();
        panels.on_layer_rename(move |id, name| with(&|s| s.layer_rename(&id, &name)));
    }
    {
        let with = with.clone();
        panels.on_heading_rename_start(move || with(&Shell::heading_rename_start));
    }
    {
        let with = with.clone();
        panels.on_heading_rename(move |id, name, by_key| {
            with(&|s| s.heading_rename(&id, &name, by_key));
        });
    }
    {
        let with = with.clone();
        panels.on_spacing_preview(move |on| with(&|s| s.spacing_preview(on)));
    }
    {
        let with = with.clone();
        panels.on_layer_toggle_expand(move |id| with(&|s| s.layer_toggle_expand(&id)));
    }
    {
        let with = with.clone();
        panels.on_layer_toggle_visible(move |id| with(&|s| s.layer_toggle_visible(&id)));
    }
    {
        let with = with.clone();
        panels.on_layer_toggle_lock(move |id| with(&|s| s.layer_toggle_lock(&id)));
    }
    {
        let with = with.clone();
        panels.on_layer_drop(move |id, y| with(&|s| s.layer_drop(&id, f64::from(y))));
    }
    {
        let with = with.clone();
        panels.on_field(move |id, text| with(&|s| s.design_field(&id, &text)));
    }
    {
        let with = with.clone();
        panels.on_action(move |id| with(&|s| s.design_action(&id)));
    }
    {
        let with = with.clone();
        panels.on_open_color(move |target, y| with(&|s| s.open_color(&target, y)));
    }
    {
        let with = with.clone();
        panels.on_picker_close(move || with(&|s| s.picker_close()));
    }
    {
        let with = with.clone();
        panels.on_open_fonts(move |y| with(&|s| s.open_fonts(y)));
    }
    {
        let with = with.clone();
        panels.on_open_menu(move |field, x, y, width| {
            with(&|s| s.open_menu(&field, x, y, width));
        });
    }
    {
        let with = with.clone();
        panels.on_menu_pick(move |index| with(&|s| s.menu_pick(index)));
    }
    {
        let with = with.clone();
        panels.on_menu_close(move || with(&|s| s.menu_close()));
    }
    {
        let with = with.clone();
        panels.on_focus_canvas(move || with(&|s| s.focus_canvas()));
    }
}

fn grid_pattern_of(grid: &LayoutGrid) -> LayoutGridPattern {
    match grid.pattern.value() {
        Some(
            p @ (LayoutGridPattern::Grid | LayoutGridPattern::Columns | LayoutGridPattern::Rows),
        ) => *p,
        _ if grid.axis.value() == Some(&LayoutGridAxis::Y) => LayoutGridPattern::Rows,
        _ => LayoutGridPattern::Columns,
    }
}

fn grid_alignment_of(grid: &LayoutGrid) -> LayoutGridAlignment {
    match grid.alignment.value().or_else(|| grid.type_.value()) {
        Some(
            a @ (LayoutGridAlignment::Min
            | LayoutGridAlignment::Center
            | LayoutGridAlignment::Max
            | LayoutGridAlignment::Stretch),
        ) => *a,
        _ => LayoutGridAlignment::Stretch,
    }
}

fn grid_count_of(grid: &LayoutGrid) -> f64 {
    grid.count.value().and_then(|v| *v).unwrap_or(5.0)
}

fn grid_summary(grid: &LayoutGrid) -> String {
    let pattern = grid_pattern_of(grid);
    if pattern == LayoutGridPattern::Grid {
        let size = grid.section_size.value().copied().unwrap_or(10.0);
        return fill_slots(
            tr("panels", "gridSummaryGrid", "Grid {size}px"),
            &[("size", &number_text(size))],
        );
    }
    let count = grid_count_of(grid);
    let align = grid_alignment_of(grid);
    let text = if count == -1.0 {
        if pattern == LayoutGridPattern::Rows {
            tr("panels", "gridRows", "Rows").to_owned()
        } else {
            tr("panels", "gridColumns", "Columns").to_owned()
        }
    } else if pattern == LayoutGridPattern::Rows {
        fill_slots(
            tr("panels", "gridSummaryRows", "{count} rows"),
            &[("count", &number_text(count))],
        )
    } else {
        fill_slots(
            tr("panels", "gridSummaryColumns", "{count} columns"),
            &[("count", &number_text(count))],
        )
    };
    if align == LayoutGridAlignment::Stretch {
        text
    } else {
        let size = grid.section_size.value().copied().unwrap_or(0.0);
        fill_slots(
            tr("panels", "gridSummaryFixed", "{summary} ({size}px)"),
            &[("summary", &text), ("size", &number_text(size))],
        )
    }
}

fn commit_grid_field(app: &mut App, prefix: &str, index: usize, text: &str) -> Result<(), String> {
    let nodes = selected_nodes(app);
    let ids: Vec<JsString> = nodes
        .iter()
        .map(|n| JsString::from(id_of(n).as_str()))
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let trimmed = text.trim().trim_end_matches('%').trim();
    let Some((parsed, _)) = evaluate_number_expression(trimmed, 0.0, f64::INFINITY, false)
        .ok()
        .filter(|(v, _)| v.is_finite())
    else {
        return Ok(());
    };
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    let label = JsString::from("Edit layout guide");
    editor.run_batch(g, &label, |editor, g| {
        for id in &ids {
            let mut list = g
                .node(id)
                .and_then(|n| n.layout_grids.value().cloned())
                .unwrap_or_default();
            let Some(grid) = list.get_mut(index) else {
                continue;
            };
            match prefix {
                "grid-size" => {
                    grid.section_size = Field::Value(parsed.max(1.0));
                }
                "grid-count" => {
                    grid.count = Field::Value(Some(parsed.round().max(1.0)));
                }
                "grid-offset" => {
                    grid.offset = Field::Value(parsed);
                }
                "grid-gutter" => {
                    grid.gutter_size = Field::Value(parsed.max(0.0));
                }
                "grid-opacity" => {
                    let mut c = grid.color.value().cloned().unwrap_or(Color {
                        r: 1.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.1,
                    });
                    c.a = (parsed / 100.0).clamp(0.0, 1.0);
                    grid.color = Field::Value(c);
                }
                _ => continue,
            }
            editor.update_node_with_undo(
                g,
                id,
                &single(NodeField::Layoutgrids(Slot::Value(list))),
                label.clone(),
            )?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod xy_equiv_tests {
    use super::*;
    use scene_graph::types::ConstraintType;
    use scene_graph::types::encode_node;

    fn dump_graph(app: &App) -> Vec<(String, String)> {
        let mut raw_ids: Vec<(u64, String)> = app
            .document
            .graph()
            .nodes()
            .map(|n| {
                let id = id_of(n);
                let seq = id
                    .split_once(':')
                    .and_then(|(_, s)| s.parse::<u64>().ok())
                    .unwrap_or(0);
                (seq, id)
            })
            .collect();
        raw_ids.sort_by_key(|(seq, _)| *seq);
        let id_map: Vec<(String, String)> = raw_ids
            .iter()
            .enumerate()
            .map(|(idx, (_, id))| (id.clone(), format!("N{idx}")))
            .collect();
        let remap = |mut s: String| -> String {
            // Longest first prevents prefix collisions (e.g. N1 vs N10).
            for (raw, norm) in id_map.iter().rev() {
                s = s.replace(raw, norm);
            }
            s
        };
        let mut rows: Vec<(String, String)> = app
            .document
            .graph()
            .nodes()
            .map(|n| (remap(id_of(n)), remap(encode_node(n))))
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    }

    fn assert_dumps_eq(left: &[(String, String)], right: &[(String, String)], ctx: &str) {
        assert_eq!(left.len(), right.len(), "{ctx}: node count differs");
        for ((lk, lv), (rk, rv)) in left.iter().zip(right.iter()) {
            assert_eq!(lk, rk, "{ctx}: node id differs");
            if lv != rv {
                let pos = lv
                    .chars()
                    .zip(rv.chars())
                    .position(|(a, b)| a != b)
                    .unwrap_or(lv.len().min(rv.len()));
                let l_slice: String = lv.chars().skip(pos.saturating_sub(40)).take(120).collect();
                let r_slice: String = rv.chars().skip(pos.saturating_sub(40)).take(120).collect();
                panic!(
                    "{ctx}: node {lk} differs at char {pos}:\n  fast: {l_slice}\n  gen : {r_slice}"
                );
            }
        }
    }

    fn undo_labels(app: &App) -> Vec<String> {
        let mut out = Vec::new();
        let mut depth = 0.0;
        while let Some(entry) = app.editor.undo.peek_undo(depth) {
            out.push(entry.label.spelled());
            depth += 1.0;
        }
        out
    }

    fn build_fixture() -> (App, Vec<(&'static str, JsString)>) {
        let mut app = App::blank(800.0, 600.0, None).unwrap();
        let (frame_id, child_id, group_id, rotated_id, constrained_parent_id) = {
            let App {
                document, editor, ..
            } = &mut app;
            let g = document.graph_mut();
            let frame_id = editor
                .create_shape(g, "FRAME", 20.0, 30.0, 200.0, 150.0, None, None)
                .unwrap();
            let child_id = editor
                .create_shape(
                    g,
                    "RECTANGLE",
                    10.0,
                    15.0,
                    60.0,
                    40.0,
                    Some(&frame_id),
                    None,
                )
                .unwrap();
            let g1 = editor
                .create_shape(g, "RECTANGLE", 260.0, 40.0, 40.0, 40.0, None, None)
                .unwrap();
            let g2 = editor
                .create_shape(g, "RECTANGLE", 320.0, 40.0, 40.0, 40.0, None, None)
                .unwrap();
            editor.set_selected_ids(vec![g1, g2]);
            let group_id = editor
                .wrap_selection(g, core_editor::ContainerType::Group)
                .unwrap()
                .unwrap();
            let rotated_id = editor
                .create_shape(g, "RECTANGLE", 50.0, 220.0, 80.0, 50.0, None, None)
                .unwrap();
            editor
                .update_node_with_undo(
                    g,
                    &rotated_id,
                    &single(NodeField::Rotation(Slot::Value(35.0))),
                    JsString::from("Rotate"),
                )
                .unwrap();
            let constrained_parent_id = editor
                .create_shape(g, "FRAME", 260.0, 200.0, 220.0, 160.0, None, None)
                .unwrap();
            let c_child = editor
                .create_shape(
                    g,
                    "RECTANGLE",
                    20.0,
                    20.0,
                    80.0,
                    40.0,
                    Some(&constrained_parent_id),
                    None,
                )
                .unwrap();
            editor
                .update_node_with_undo(
                    g,
                    &c_child,
                    &NodePatch(vec![
                        NodeField::Horizontalconstraint(Slot::Value(ConstraintType::Stretch)),
                        NodeField::Verticalconstraint(Slot::Value(ConstraintType::Max)),
                    ]),
                    JsString::from("Constraints"),
                )
                .unwrap();
            (
                frame_id,
                child_id,
                group_id,
                rotated_id,
                constrained_parent_id,
            )
        };
        let targets = vec![
            ("frame", frame_id),
            ("child_of_non_layout_frame", child_id),
            ("group", group_id),
            ("rotated_node", rotated_id),
            ("node_with_constraints_children", constrained_parent_id),
        ];
        (app, targets)
    }

    /// Typing X, then Y, then the same X again: the layer moves to what the panel shows, nothing
    /// else changes, the repeat is no edit, and two undos put the document and history back.
    #[test]
    fn typed_position_edits_move_only_the_layer_and_undo() {
        let (mut app, targets) = build_fixture();
        for (case, target) in targets {
            app.editor.set_selected_ids(vec![target.clone()]);
            let before = dump_graph(&app);
            let labels = undo_labels(&app);
            let shown = |app: &App| {
                let graph = app.document.graph();
                let (x, y) = panel_position(graph.node(&target).unwrap(), graph);
                (panel_number(x), panel_number(y))
            };
            let start = shown(&app);

            commit_field(&mut app, "x", "137").unwrap();
            assert_eq!(shown(&app), (137.0, start.1), "{case}: after x");
            commit_field(&mut app, "y", "249").unwrap();
            assert_eq!(shown(&app), (137.0, 249.0), "{case}: after y");
            let moved = dump_graph(&app);
            let changed: Vec<&str> = before
                .iter()
                .zip(&moved)
                .filter(|(a, b)| a != b)
                .map(|(a, _)| a.0.as_str())
                .collect();
            assert_eq!(before.len(), moved.len(), "{case}: layers");
            assert_eq!(changed.len(), 1, "{case}: changed layers {changed:?}");

            // Newest first.
            let mut expected = vec!["Change y".to_owned(), "Change x".to_owned()];
            expected.extend(labels.iter().cloned());
            assert_eq!(undo_labels(&app), expected, "{case}: undo labels");
            commit_field(&mut app, "x", "137").unwrap();
            assert_eq!(undo_labels(&app), expected, "{case}: repeated x");
            assert_dumps_eq(&dump_graph(&app), &moved, &format!("{case}: repeated x"));

            for _ in 0..2 {
                let App {
                    document, editor, ..
                } = &mut app;
                editor.undo_or_redo(document.graph_mut(), false).unwrap();
            }
            assert_dumps_eq(&dump_graph(&app), &before, &format!("{case}: undone"));
            assert_eq!(undo_labels(&app), labels, "{case}: undone labels");
        }
    }
}
