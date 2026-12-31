//! The E10 render tool's icon provider and artwork placement: Iconify and Material Symbols over
//! the process fetch (`packages/core/src/icons/{index,provider,api,material-symbols}.ts`,
//! `svg.ts`), inline `<svg>` artwork, and `placeIcon` reused from E7.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Mutex;

use core_svg_paint::normalize_svg_paint;
pub use core_web_font::{FetchError, FetchInit, FetchResponse, WebFontFetch};
use core_web_font::{process_web_font_fetch, sfnt_font};
use design_jsx::renderer::{
    Artwork, ArtworkPath, ArtworkPlacement, RenderHost, SvgSource, TreeChild, TreeNode,
};
use ferrigura_jsmath::node::hypot;
use indexmap::IndexMap;
use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, VectorNetwork};
use sg_parse_path::parse_svg_path;
use svgpath::SvgPath;

/// One glyph command of the Material Symbols shaper, in font units (`core-font-host` outline).
#[derive(Clone, Copy, Debug)]
pub struct GlyphCommand {
    pub kind: u8,
    pub coords: [f64; 6],
    pub count: u8,
}

/// A Material Symbols glyph outline: the face's units per em and its commands.
#[derive(Clone, Debug)]
pub struct GlyphOutline {
    pub upem: f64,
    pub commands: Vec<GlyphCommand>,
}

/// `shapeText(font, text)`: the glyph ids the font shapes `text` into.
pub type ShapeTextHook = fn(&[u8], &str) -> Option<Vec<u16>>;
/// `glyphCommands(font, fontInstance(font, variations), glyph, size, size)`: a glyph's outline.
pub type GlyphOutlineHook = fn(&[u8], &[(String, f64)], u16) -> Option<GlyphOutline>;

type Hooks = (ShapeTextHook, GlyphOutlineHook);
static MATERIAL_HOOKS: Mutex<Option<Hooks>> = Mutex::new(None);

/// Installs HarfBuzz shaping and outlines for Material Symbols (the host that links the font
/// host supplies them through `core-font-host`'s public `shape_segment_data` /
/// `glyph_outline_data` / `font_units_per_em_data`).
pub fn set_material_symbols_hooks(shape: ShapeTextHook, outline: GlyphOutlineHook) {
    *MATERIAL_HOOKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((shape, outline));
}

fn material_hooks() -> Result<Hooks, String> {
    MATERIAL_HOOKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .ok_or_else(|| "Material Symbols needs the font host's HarfBuzz shaper".to_owned())
}

/// The process's configured fetch (`FontHost::configure_*`), so icon requests answer from the
/// live network or recorded responses exactly as the web font fetch does.
fn process_fetch() -> Result<Box<dyn WebFontFetch>, String> {
    process_web_font_fetch().ok_or_else(|| "web font fetch is offline for this process".to_owned())
}

fn fetch(url: &str, init: FetchInit) -> Result<FetchResponse, String> {
    ProcessFetch
        .fetch(url, &init)
        .map_err(|error| error.to_string())
}

fn fetch_get(url: &str) -> Result<FetchResponse, String> {
    fetch(url, FetchInit::none())
}

/// The process's configured fetch as a [`WebFontFetch`], for providers the app builds.
pub struct ProcessFetch;

impl WebFontFetch for ProcessFetch {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        let (address, asked) = (url.to_owned(), init.clone());
        core_web_font::later::need(format!("fetch {url} {:?}", init.headers), move || {
            process_fetch().map_err(FetchError)?.fetch(&address, &asked)
        })
        .unwrap_or_else(|| Err(FetchError(format!("no answer from {url} yet"))))
    }
}

fn fetch_via(
    fetcher: &mut dyn WebFontFetch,
    url: &str,
    init: FetchInit,
) -> Result<FetchResponse, String> {
    fetcher.fetch(url, &init).map_err(|error| error.to_string())
}

/// `encodeURIComponent` as ofetch's query value encoder writes it (space `+`, comma kept).
fn encode_ofetch_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')'
            | b',' => out.push(char::from(*byte)),
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// `new URLSearchParams({...}).toString()` (application/x-www-form-urlencoded).
fn encode_form(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(char::from(*byte));
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn undefined_marker() -> serde_json::Value {
    serde_json::json!({ "$undefined": true })
}

fn json_field(raw: &serde_json::Value, key: &str) -> serde_json::Value {
    raw.get(key).cloned().unwrap_or_else(undefined_marker)
}

/// `parseIconName(name)`: `prefix:name`, or `None` when the name has no set.
pub fn parse_icon_name(name: &str) -> Option<(&str, &str)> {
    let colon = name.find(':')?;
    if colon == 0 || colon == name.len() - 1 {
        return None;
    }
    Some((&name[..colon], &name[colon + 1..]))
}

const INVALID_ICON_NAME: &str = "Use prefix:name format (e.g. lucide:heart, mdi:home)";

fn invalid_name(name: &str) -> String {
    format!("Invalid icon name \"{name}\". {INVALID_ICON_NAME}")
}

// ---------------------------------------------------------------------------------------------
// Iconify (`packages/core/src/icons/{provider,api,svg}.ts`)

#[derive(Clone, Debug, Default)]
struct IconProps {
    left: Option<f64>,
    top: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    rotate: Option<f64>,
    h_flip: Option<bool>,
    v_flip: Option<bool>,
    body: Option<String>,
}

fn number_field(value: &serde_json::Value, key: &str) -> Result<Option<f64>, String> {
    match value.get(key) {
        None => Ok(None),
        Some(serde_json::Value::Number(number)) => Ok(number.as_f64()),
        Some(_) => Err(format!("invalid number {key}")),
    }
}

fn bool_field(value: &serde_json::Value, key: &str) -> Result<Option<bool>, String> {
    match value.get(key) {
        None => Ok(None),
        Some(serde_json::Value::Bool(flag)) => Ok(Some(*flag)),
        Some(_) => Err(format!("invalid boolean {key}")),
    }
}

fn icon_props(value: &serde_json::Value, alias: bool) -> Result<IconProps, String> {
    if !value.is_object() {
        return Err("icon entry is not an object".to_owned());
    }
    if alias {
        let parent = value.get("parent").and_then(|v| v.as_str());
        if parent.is_none() {
            return Err("alias has no parent".to_owned());
        }
    }
    let body = match value.get("body") {
        Some(serde_json::Value::String(text)) => Some(text.clone()),
        None if alias => None,
        Some(_) => return Err("icon body is not a string".to_owned()),
        None => return Err("icon body is missing".to_owned()),
    };
    Ok(IconProps {
        left: number_field(value, "left")?,
        top: number_field(value, "top")?,
        width: number_field(value, "width")?,
        height: number_field(value, "height")?,
        rotate: number_field(value, "rotate")?,
        h_flip: bool_field(value, "hFlip")?,
        v_flip: bool_field(value, "vFlip")?,
        body,
    })
}

/// A validated Iconify set (`iconSetSchema`).
pub struct IconSet {
    data: serde_json::Value,
    icons: HashMap<String, IconProps>,
    aliases: HashMap<String, (String, IconProps)>,
}

fn parse_icon_set(text: &str, prefix: &str) -> Result<IconSet, String> {
    let bad = || format!("Iconify API returned unexpected icons for \"{prefix}\"");
    let data: serde_json::Value = serde_json::from_str(text).map_err(|_| bad())?;
    let object = data.as_object().ok_or_else(bad)?;
    if !matches!(object.get("prefix"), Some(serde_json::Value::String(_))) {
        return Err(bad());
    }
    for key in ["left", "top", "width", "height"] {
        match object.get(key) {
            None | Some(serde_json::Value::Number(_)) => {}
            Some(_) => return Err(bad()),
        }
    }
    let icons_json = object
        .get("icons")
        .and_then(|value| value.as_object())
        .ok_or_else(bad)?;
    let mut icons = HashMap::new();
    for (name, value) in icons_json {
        icons.insert(name.clone(), icon_props(value, false).map_err(|_| bad())?);
    }
    let mut aliases = HashMap::new();
    if let Some(value) = object.get("aliases") {
        let aliases_json = value.as_object().ok_or_else(bad)?;
        for (name, alias) in aliases_json {
            let parent = alias
                .get("parent")
                .and_then(|value| value.as_str())
                .ok_or_else(bad)?
                .to_owned();
            aliases.insert(
                name.clone(),
                (parent, icon_props(alias, true).map_err(|_| bad())?),
            );
        }
    }
    Ok(IconSet {
        data,
        icons,
        aliases,
    })
}

/// `mergeIconData(parent, child)` (`@iconify/utils/lib/icon/merge.js`).
fn merge_icon_data(parent: &IconProps, child: &IconProps) -> IconProps {
    let h_flip = match (
        parent.h_flip.unwrap_or(false),
        child.h_flip.unwrap_or(false),
    ) {
        (a, b) if a != b => Some(true),
        _ => None,
    };
    let v_flip = match (
        parent.v_flip.unwrap_or(false),
        child.v_flip.unwrap_or(false),
    ) {
        (a, b) if a != b => Some(true),
        _ => None,
    };
    let rotate = (parent.rotate.unwrap_or(0.0) + child.rotate.unwrap_or(0.0)) % 4.0;
    let rotate = if rotate != 0.0 { Some(rotate) } else { None };
    IconProps {
        left: child.left.or(parent.left),
        top: child.top.or(parent.top),
        width: child.width.or(parent.width),
        height: child.height.or(parent.height),
        rotate: {
            if parent.rotate.is_some() && rotate.is_none() {
                Some(0.0)
            } else {
                rotate
            }
        },
        h_flip: {
            if parent.h_flip.is_some() && h_flip.is_none() {
                Some(false)
            } else {
                h_flip
            }
        },
        v_flip: {
            if parent.v_flip.is_some() && v_flip.is_none() {
                Some(false)
            } else {
                v_flip
            }
        },
        body: child.body.clone().or_else(|| parent.body.clone()),
    }
}

fn set_props(data: &serde_json::Value) -> IconProps {
    IconProps {
        left: data.get("left").and_then(|v| v.as_f64()),
        top: data.get("top").and_then(|v| v.as_f64()),
        width: data.get("width").and_then(|v| v.as_f64()),
        height: data.get("height").and_then(|v| v.as_f64()),
        ..IconProps::default()
    }
}

/// `getIconData(data, name)` (`@iconify/utils/lib/icon-set/get-icon.js`).
fn get_icon_data(set: &IconSet, name: &str) -> Option<IconProps> {
    let mut tree: Vec<String> = Vec::new();
    if !set.icons.contains_key(name) {
        let mut seen = Vec::new();
        let mut current = name.to_owned();
        loop {
            if seen.contains(&current) {
                return None;
            }
            seen.push(current.clone());
            if set.icons.contains_key(&current) {
                break;
            }
            let (parent, _) = set.aliases.get(&current)?;
            tree.push(parent.clone());
            current = parent.clone();
        }
    }
    let mut current = IconProps::default();
    let mut parse = |name: &str| {
        let props = if let Some(icon) = set.icons.get(name) {
            icon.clone()
        } else if let Some((_, alias)) = set.aliases.get(name) {
            alias.clone()
        } else {
            return;
        };
        current = merge_icon_data(&props, &current);
    };
    parse(name);
    for parent in &tree {
        parse(parent);
    }
    Some(merge_icon_data(&set_props(&set.data), &current))
}

fn icon_props_js(props: &IconProps) -> JsValue {
    let mut object = JsObject::new();
    if let Some(body) = &props.body {
        object.insert("body", JsValue::String(body.encode_utf16().collect()));
    }
    if let Some(left) = props.left {
        object.insert("left", JsValue::Number(left));
    }
    if let Some(top) = props.top {
        object.insert("top", JsValue::Number(top));
    }
    if let Some(width) = props.width {
        object.insert("width", JsValue::Number(width));
    }
    if let Some(height) = props.height {
        object.insert("height", JsValue::Number(height));
    }
    if let Some(rotate) = props.rotate {
        object.insert("rotate", JsValue::Number(rotate));
    }
    if let Some(flag) = props.h_flip {
        object.insert("hFlip", JsValue::Bool(flag));
    }
    if let Some(flag) = props.v_flip {
        object.insert("vFlip", JsValue::Bool(flag));
    }
    JsValue::Object(object)
}

/// `client.fetchCollection(prefix, [iconName])`: `GET /{prefix}.json?icons={iconName}`.
fn iconify_icon(prefix: &str, icon_name: &str) -> Result<Option<IconProps>, String> {
    let url = format!(
        "https://api.iconify.design/{prefix}.json?icons={}",
        encode_ofetch_query(icon_name)
    );
    let response = fetch_get(&url)?;
    if !response.ok() {
        return Err(format!(
            "Iconify API error: {} for prefix \"{prefix}\"",
            response.status
        ));
    }
    let set = parse_icon_set(&response.text(), prefix)?;
    Ok(get_icon_data(&set, icon_name))
}

// ---------------------------------------------------------------------------------------------
// Material Symbols (`packages/core/src/icons/material-symbols/{font,catalogue,provider}.ts`)

const MATERIAL_PREFIXES: [&str; 3] = [
    "material-symbols-outlined",
    "material-symbols-rounded",
    "material-symbols-sharp",
];

fn is_material_prefix(prefix: &str) -> bool {
    MATERIAL_PREFIXES.contains(&prefix)
}

fn material_set(prefix: &str) -> &'static str {
    match prefix {
        "material-symbols-rounded" => "Material Symbols Rounded",
        "material-symbols-sharp" => "Material Symbols Sharp",
        _ => "Material Symbols Outlined",
    }
}

/// `materialSymbolsOptions(options)`: each axis clamped and defaulted.
fn material_options() -> Vec<(&'static str, f64)> {
    vec![
        ("opsz", 24.0),
        ("wght", 400.0),
        ("FILL", 0.0),
        ("GRAD", 0.0),
    ]
}

/// `fetchMaterialSymbolsFont(fetcher, prefix, names)`: Google's variable font, as WOFF2 decoded
/// to sfnt bytes, over the given fetch.
fn fetch_material_symbols_font_via(
    fetcher: &mut dyn WebFontFetch,
    prefix: &str,
    names: &[String],
) -> Result<Vec<u8>, String> {
    let mut sorted: Vec<String> = names.to_vec();
    sorted.sort();
    let family = format!(
        "{}:opsz,wght,FILL,GRAD@20..48,100..700,0..1,-50..200",
        material_set(prefix)
    );
    let query = format!(
        "family={}&icon_names={}",
        encode_form(&family),
        encode_form(&sorted.join(","))
    );
    let url = format!("https://fonts.googleapis.com/css2?{query}");
    let css = fetch_via(
        fetcher,
        &url,
        FetchInit {
            headers: vec![(
                "user-agent".to_owned(),
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36".to_owned(),
            )],
        },
    )?;
    if !css.ok() {
        return Err(format!("Google Fonts answered {} for {prefix}", css.status));
    }
    let text = css.text();
    let font_url = regex::Regex::new(r"src:\s*url\((https:[^)]+)\)")
        .ok()
        .and_then(|pattern| pattern.captures(&text))
        .and_then(|captures| captures.get(1))
        .map(|matched| matched.as_str().to_owned())
        .ok_or_else(|| format!("Google Fonts served no font for {prefix}"))?;
    let file = fetch_via(fetcher, &font_url, FetchInit::none())?;
    if !file.ok() {
        return Err(format!(
            "Google Fonts answered {} for {font_url}",
            file.status
        ));
    }
    let bytes =
        sfnt_font(file.body).map_err(|_| "Failed to decompress the font data.".to_owned())?;
    if !has_glyphs(&bytes) {
        return Err(format!(
            "Google Fonts served a font for {prefix} that cannot be read"
        ));
    }
    Ok(bytes)
}

/// `fetchMaterialSymbolsFont(fetcher, prefix, names)` over the process fetch.
fn fetch_material_symbols_font(prefix: &str, names: &[String]) -> Result<Vec<u8>, String> {
    fetch_material_symbols_font_via(&mut ProcessFetch, prefix, names)
}

/// `harfBuzzFont(bytes) !== null`: the font maps at least one glyph (`maxp.numGlyphs`).
fn has_glyphs(data: &[u8]) -> bool {
    let u16_at = |offset: usize| -> Option<u16> {
        let bytes = data.get(offset..offset.checked_add(2)?)?;
        Some(u16::from_be_bytes([bytes[0], bytes[1]]))
    };
    let u32_at = |offset: usize| -> Option<u32> {
        let bytes = data.get(offset..offset.checked_add(4)?)?;
        Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    let tables = u16_at(4).map(usize::from).unwrap_or(0);
    for index in 0..tables {
        let record = 12 + index * 16;
        let Some(tag) = data.get(record..record + 4) else {
            return false;
        };
        if tag == b"maxp" {
            let Some(offset) = u32_at(record + 8).map(|value| value as usize) else {
                return false;
            };
            let Some(glyphs) = u16_at(offset + 4) else {
                return false;
            };
            return glyphs > 0;
        }
    }
    false
}

/// `materialSymbolsGlyph(font, name)`: the ligature's glyph when the name shapes to one glyph.
fn material_glyph(data: &[u8], name: &str) -> Result<Option<u16>, String> {
    let (shape, _) = material_hooks()?;
    let Some(glyphs) = shape(data, name) else {
        return Ok(None);
    };
    let codepoints = name.chars().count();
    if glyphs.len() == 1 && codepoints > 1 {
        Ok(glyphs.first().copied())
    } else {
        Ok(None)
    }
}

/// `pathData(glyphCommands(font, fontInstance(font, variations), glyph, size, size))`.
fn material_path_data(data: &[u8], glyph: u16, size: f64) -> Result<String, String> {
    material_path_data_axes(data, glyph, size, &material_options())
}

fn material_path_data_axes(
    data: &[u8],
    glyph: u16,
    size: f64,
    axes: &[(&str, f64)],
) -> Result<String, String> {
    let axes: Vec<(String, f64)> = axes
        .iter()
        .map(|(axis, value)| ((*axis).to_owned(), *value))
        .collect();
    let (_, outline) = material_hooks()?;
    let Some(outline) = outline(data, &axes, glyph) else {
        return Ok(String::new());
    };
    let scale = if outline.upem > 0.0 {
        size / outline.upem
    } else {
        0.0
    };
    let coordinate = |value: f64| -> String {
        let fixed = svgpath::to_fixed(value, 3);
        let parsed = ops::string_to_number(&fixed.encode_utf16().collect::<Vec<u16>>());
        js_json::number_to_string(parsed)
    };
    let x = |value: f64| value * scale;
    let y = |value: f64| size - value * scale;
    let mut out = String::new();
    for command in &outline.commands {
        let letter = match command.kind {
            0 => "Z",
            1 => "M",
            2 => "L",
            3 => "Q",
            4 => "C",
            _ => continue,
        };
        out.push_str(letter);
        let mut points: Vec<String> = Vec::new();
        let pairs = usize::from(command.count / 2);
        for pair in 0..pairs {
            let px = command.coords.get(pair * 2).copied().unwrap_or(0.0);
            let py = command.coords.get(pair * 2 + 1).copied().unwrap_or(0.0);
            points.push(coordinate(x(px)));
            points.push(coordinate(y(py)));
        }
        if !points.is_empty() {
            out.push_str(&points.join(" "));
        }
    }
    Ok(out)
}

fn decode_network(value: &serde_json::Value) -> Result<VectorNetwork, String> {
    let text = value.to_string();
    let Some(json) = js_json::parse(&text.encode_utf16().collect::<Vec<u16>>()) else {
        return Err("InvalidOp: \"vectorNetwork\" must be a vector network".to_owned());
    };
    crate::e7::decode_icon_network(&json)
}

fn material_path(
    prefix: &str,
    name: &str,
    size: f64,
) -> Result<Option<crate::e7::IconData>, String> {
    let bytes = fetch_material_symbols_font(prefix, &[name.to_owned()])?;
    let Some(glyph) = material_glyph(&bytes, name)? else {
        return Ok(None);
    };
    let data = material_path_data(&bytes, glyph, size)?;
    let network = parse_svg_path(data, serde_json::json!("NONZERO"), serde_json::json!({}))?;
    let axes = material_options();
    let mut options = JsObject::new();
    for (key, value) in axes {
        options.insert(key, JsValue::Number(value));
    }
    Ok(Some(crate::e7::IconData {
        prefix: prefix.to_owned(),
        name: name.to_owned(),
        width: size,
        paths: vec![crate::e7::IconPath {
            vector_network: decode_network(&network)?,
            fill: Some("currentColor".to_owned()),
            fill_opacity: 1.0,
            stroke: None,
            stroke_width: 0.0,
            stroke_cap: "butt".to_owned(),
            stroke_join: "miter".to_owned(),
        }],
        options: Some(JsValue::Object(options)),
    }))
}

// ---------------------------------------------------------------------------------------------
// `buildIconData` and inline `<svg>` (`svg.ts`, `core/src/design-jsx/renderer.ts`)

/// `svgpath(d)` for `path.d`.
fn svg_path(d: &JsValue) -> Result<SvgPath, String> {
    match d {
        JsValue::String(units) => Ok(SvgPath::new(units)),
        JsValue::Undefined | JsValue::Null => {
            Err("TypeError: Cannot read properties of undefined (reading 'length')".into())
        }
        _ => Err("TypeError: Cannot read properties of undefined (reading 'trim')".into()),
    }
}

/// `path.transform` when `transform && transform !== 'none'` applies it.
fn applied_transform(path: &JsValue) -> Result<Option<String>, String> {
    let transform = ops::get(path, "transform")?;
    if !ops::truthy(&transform) {
        return Ok(None);
    }
    match transform {
        JsValue::String(units) if units != js_value::units("none") => {
            Ok(Some(String::from_utf16_lossy(&units)))
        }
        JsValue::String(_) => Ok(None),
        _ => Err("TypeError: transformString.split is not a function".into()),
    }
}

/// `Math.min(a, b)`: NaN wins, and -0 is below 0.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// `transformStrokeScale` (`packages/core/src/icons/svg.ts:359`).
fn transform_stroke_scale(transform: Option<&str>) -> f64 {
    let Some(transform) = transform else {
        return 1.0;
    };
    let mut probe = SvgPath::new(&js_value::units("M0 0 L1 0 M0 0 L0 1"));
    probe.transform(transform).abs();
    let points: Vec<(f64, f64)> = probe
        .segments
        .iter()
        .filter(|s| s.cmd == b'M' || s.cmd == b'L')
        .map(|s| {
            let at = |i: usize| s.params.get(i).copied().unwrap_or(f64::NAN);
            (at(0), at(1))
        })
        .collect();
    if points.len() < 4 {
        return 1.0;
    }
    let x_scale = hypot(points[1].0 - points[0].0, points[1].1 - points[0].1);
    let y_scale = hypot(points[3].0 - points[2].0, points[3].1 - points[2].1);
    js_min(x_scale, y_scale)
}

/// `normalizeSVGPaint(value)`: `null` stays `null`; anything but a string throws on `trim`.
fn paint(value: &JsValue) -> Result<Option<String>, String> {
    match value {
        JsValue::Null => Ok(None),
        JsValue::String(units) => Ok(normalize_svg_paint(
            Some(&String::from_utf16_lossy(units)),
            None,
        )),
        _ => Err("TypeError: value.trim is not a function".into()),
    }
}

/// `scalePathInfos` (`packages/core/src/icons/svg.ts:379`) as artwork paths.
fn scale_path_infos(
    path_infos: &[serde_json::Value],
    scale_x: f64,
    scale_y: f64,
    offset_x: f64,
    offset_y: f64,
) -> Result<Vec<ArtworkPath>, String> {
    let mut out = Vec::with_capacity(path_infos.len());
    for raw in path_infos {
        let path = js_value::from_marker_json(&raw.to_string())?;
        let mut transformed = svg_path(&ops::get(&path, "d")?)?;
        let transform = applied_transform(&path)?;
        if let Some(transform) = &transform {
            transformed.transform(transform);
        }
        if scale_x != 1.0 || scale_y != 1.0 {
            transformed.scale(scale_x, Some(scale_y));
        }
        if offset_x != 0.0 || offset_y != 0.0 {
            transformed.translate(offset_x, Some(offset_y));
        }
        transformed.abs();
        svgpath::unshort(&mut transformed.segments);
        svgpath::unarc(&mut transformed.segments);
        let scaled_d = transformed.round(2).to_js_string();
        let fill = paint(&ops::get(&path, "fill")?)?;
        let stroke = paint(&ops::get(&path, "stroke")?)?;
        let network = parse_svg_path(
            scaled_d,
            json_field(raw, "fillRule"),
            serde_json::json!({ "includeOpenRegions": fill.is_some() && stroke.is_none() }),
        )?;
        let stroke_width = ops::to_number(&ops::get(&path, "strokeWidth")?)?
            * transform_stroke_scale(transform.as_deref())
            * js_min(scale_x, scale_y);
        let text_field = |key: &str| {
            raw.get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        out.push(ArtworkPath {
            vector_network: decode_network(&network)?,
            fill,
            // TS `scalePathInfos` drops `fillOpacity`; `placeIcon` uses the default opacity 1.
            fill_opacity: 1.0,
            stroke,
            stroke_width,
            stroke_cap: text_field("strokeCap"),
            stroke_join: text_field("strokeJoin"),
        });
    }
    Ok(out)
}

/// `buildIconData(icon, prefix, iconName, size)`.
fn build_icon_data(
    props: &IconProps,
    prefix: &str,
    name: &str,
    size: f64,
) -> Result<Artwork, String> {
    let rendered = core_svg_element::icon_data::iconify_svg(&icon_props_js(props))?;
    let [x, y, width, height] = rendered.view_box;
    let scale = js_min(size / width, size / height);
    let offset_x = -x * scale + (size - width * scale) / 2.0;
    let offset_y = -y * scale + (size - height * scale) / 2.0;
    let paths = core_svg_element::extract::try_shown_paths(&rendered.body)?;
    let paths = scale_path_infos(&paths, scale, scale, offset_x, offset_y)?;
    Ok(Artwork {
        prefix: prefix.to_owned(),
        name: name.to_owned(),
        width: size,
        height: size,
        paths,
        options: None,
    })
}

fn artwork_from_icon(data: crate::e7::IconData, size: f64) -> Artwork {
    Artwork {
        prefix: data.prefix,
        name: data.name,
        width: size,
        height: size,
        paths: data
            .paths
            .into_iter()
            .map(|path| ArtworkPath {
                vector_network: path.vector_network,
                fill: path.fill,
                fill_opacity: path.fill_opacity,
                stroke: path.stroke,
                stroke_width: path.stroke_width,
                stroke_cap: path.stroke_cap,
                stroke_join: path.stroke_join,
            })
            .collect(),
        options: data.options,
    }
}

/// `services.icon(name, size)`: `defaultIcons.icons([name], size).get(name)` through the process
/// fetch, Material Symbols for its three sets and Iconify for everything else.
pub fn icon(name: &str, size: f64) -> Result<Option<Artwork>, String> {
    let Some((prefix, icon_name)) = parse_icon_name(name) else {
        return Err(invalid_name(name));
    };
    if is_material_prefix(prefix) {
        let Some(data) = material_path(prefix, icon_name, size)? else {
            return Ok(None);
        };
        if data.paths.is_empty() {
            return Ok(None);
        }
        return Ok(Some(artwork_from_icon(data, size)));
    }
    let Some(props) = iconify_icon(prefix, icon_name)? else {
        return Ok(None);
    };
    let artwork = build_icon_data(&props, prefix, icon_name, size)?;
    if artwork.paths.is_empty() {
        return Ok(None);
    }
    Ok(Some(artwork))
}

fn tree_node_input(node: &TreeNode) -> JsValue {
    let mut object = JsObject::new();
    object.insert("type", JsValue::String(node.kind.encode_utf16().collect()));
    object.insert("props", node.props.clone());
    let children: Vec<JsValue> = node
        .children
        .iter()
        .map(|child| match child {
            TreeChild::Text(text) => JsValue::String(text.encode_utf16().collect()),
            TreeChild::Node(node) => tree_node_input(node),
        })
        .collect();
    object.insert("children", JsValue::Array(children));
    JsValue::Object(object)
}

fn parse_view_box(value: Option<&str>) -> (f64, f64) {
    let Some(value) = value else {
        return (0.0, 0.0);
    };
    let trimmed = design_jsx::renderer::js_trim(value);
    let parts: Vec<&str> = trimmed
        .split(|c: char| c == ',' || ops::is_js_space(c))
        .filter(|part| !part.is_empty())
        .collect();
    let number = |index: usize| -> f64 {
        parts.get(index).map_or(0.0, |part| {
            ops::to_number(&JsValue::String(part.encode_utf16().collect())).unwrap_or(f64::NAN)
        })
    };
    (number(2), number(3))
}

/// `services.svg(source, size)` (`svgIconData`, core/src/design-jsx/renderer.ts:19).
pub fn svg(source: &SvgSource, size: f64) -> Result<Option<Artwork>, String> {
    let mut path_infos = if !design_jsx::renderer::js_trim(&source.body).is_empty() {
        core_svg_element::extract::try_shown_paths(&source.body)?
    } else {
        Vec::new()
    };
    if path_infos.is_empty() {
        let elements: Vec<JsValue> = source.elements.iter().map(tree_node_input).collect();
        path_infos = core_svg_element::extract::paths_from_elements(
            &JsValue::Array(elements),
            source.props.clone(),
        )?;
    }
    if path_infos.is_empty() {
        return Ok(None);
    }
    let props = match &source.props {
        JsValue::Object(props) => Some(props),
        _ => None,
    };
    let view_box = props
        .and_then(|props| props.get("viewBox"))
        .and_then(|value| match value {
            JsValue::String(units) => Some(String::from_utf16_lossy(units)),
            _ => None,
        });
    let (width, height) = parse_view_box(view_box.as_deref());
    let scale_x = if width > 0.0 { size / width } else { 1.0 };
    let scale_y = if height > 0.0 { size / height } else { 1.0 };
    let name = match props.and_then(|props| props.get("name")) {
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        Some(JsValue::Undefined) | Some(JsValue::Null) | None => "custom".to_owned(),
        Some(other) => String::from_utf16_lossy(&ops::to_js_string(other).unwrap_or_default()),
    };
    let paths = scale_path_infos(&path_infos, scale_x, scale_y, 0.0, 0.0)?;
    Ok(Some(Artwork {
        prefix: "svg".to_owned(),
        name,
        width: size,
        height: size,
        paths,
        options: None,
    }))
}

/// `placeArtwork`'s `services.createArtwork` over E7's `placeIcon`.
pub fn create_artwork(
    g: &mut Graph,
    artwork: &Artwork,
    placement: &ArtworkPlacement,
) -> Result<JsString, String> {
    let identity = artwork.prefix != "svg";
    let overrides_value = JsValue::Object(placement.overrides.clone());
    let overrides_json = js_value::to_json(&overrides_value);
    let overrides = crate::e8::value::to_patch(&crate::e8::value::decode(&overrides_json, true))?;
    let data = crate::e7::IconData {
        prefix: artwork.prefix.clone(),
        name: artwork.name.clone(),
        width: artwork.width,
        paths: artwork
            .paths
            .iter()
            .map(|path| crate::e7::IconPath {
                vector_network: path.vector_network.clone(),
                fill: path.fill.clone(),
                fill_opacity: path.fill_opacity,
                stroke: path.stroke.clone(),
                stroke_width: path.stroke_width,
                stroke_cap: path.stroke_cap.clone(),
                stroke_join: path.stroke_join.clone(),
            })
            .collect(),
        options: artwork.options.clone(),
    };
    crate::e7::place_icon(
        g,
        &placement.parent_id,
        &data,
        placement.size,
        &placement.color,
        &overrides,
        identity,
    )
}

/// The E10 render tool's host: the process icon provider, inline `<svg>` artwork and placement;
/// layout is deferred to the tool after placement.
pub struct RenderArtworkHost;

impl RenderHost for RenderArtworkHost {
    fn layout(&self, _: &mut Graph, _: &[JsString]) -> Result<(), String> {
        Err("layout needs the renderer host".to_owned())
    }

    fn icon(&self, name: &str, size: f64) -> Result<Option<Artwork>, String> {
        icon(name, size)
    }

    fn svg(&self, source: &SvgSource, size: f64) -> Result<Option<Artwork>, String> {
        svg(source, size)
    }

    fn create_artwork(
        &self,
        graph: &mut Graph,
        artwork: &Artwork,
        placement: &ArtworkPlacement,
    ) -> Result<JsString, String> {
        create_artwork(graph, artwork, placement)
    }
}

// ---------------------------------------------------------------------------------------------
// The public icon provider (`icons/{api,provider,sets,schema}.ts`, `material-symbols/*`)

/// A control for how a set's icons are drawn (`IconOption`, `icons/types.ts:31`).
#[derive(Clone, Debug, PartialEq)]
pub enum IconOption {
    Range {
        key: String,
        name: String,
        min: f64,
        max: f64,
        default: f64,
        step: f64,
    },
    Choice {
        key: String,
        name: String,
        values: Vec<String>,
        default: String,
    },
}

impl IconOption {
    pub fn key(&self) -> &str {
        match self {
            IconOption::Range { key, .. } | IconOption::Choice { key, .. } => key,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            IconOption::Range { name, .. } | IconOption::Choice { name, .. } => name,
        }
    }

    pub fn default_value(&self) -> JsValue {
        match self {
            IconOption::Range { default, .. } => JsValue::Number(*default),
            IconOption::Choice { default, .. } => JsValue::string(default),
        }
    }
}

/// An icon set in the catalogue (`IconCollection`, `icons/types.ts:43`).
#[derive(Clone, Debug, PartialEq)]
pub struct IconCollection {
    pub prefix: String,
    pub name: String,
    pub total: f64,
    pub category: Option<String>,
    pub license: Option<String>,
    pub multicolor: bool,
    pub options: Option<Vec<IconOption>>,
}

/// A search answer (`IconSearchResult`, `icons/types.ts:39`): the raw collections object as the
/// API sent it, and the number of icons returned.
#[derive(Clone, Debug, PartialEq)]
pub struct IconSearchResult {
    pub icons: Vec<String>,
    pub total: f64,
    pub collections: serde_json::Value,
}

#[derive(Clone, Debug, Default)]
pub struct IconSearchOptions {
    pub limit: Option<f64>,
    pub prefix: Option<String>,
}

/// Where icons come from: search, paths and previews. Fetching is blocking; run it off the UI
/// thread.
pub trait IconProvider {
    fn search(
        &mut self,
        query: &str,
        options: &IconSearchOptions,
    ) -> Result<IconSearchResult, String>;
    /// Each named icon at `size`; names the source lacks are left out.
    fn icons(
        &mut self,
        names: &[String],
        size: f64,
        options: Option<&JsValue>,
    ) -> Result<IndexMap<String, crate::e7::IconData>, String>;
    fn previews(&mut self, names: &[String]) -> Result<IndexMap<String, String>, String>;
    fn collections(&mut self) -> Result<Vec<IconCollection>, String>;
    fn browse(&mut self, prefix: &str) -> Result<Vec<String>, String>;
}

/// `ICONIFY_API` (`icons/api.ts:8`).
pub const ICONIFY_API: &str = "https://api.iconify.design";

/// A request failure and whether `fetch` itself threw before a `Response` existed.
///
/// The batches in `createIconifyProvider` run together under `Promise.all`, which rejects with the
/// first promise to reject: a throwing `fetch` settles before an HTTP or parse failure, and equal
/// failures follow request order.
#[derive(Clone, Debug)]
struct RequestFailure {
    message: String,
    immediate: bool,
}

fn invalid_icon_name(name: &str) -> String {
    format!("Invalid icon name \"{name}\". Use prefix:name format (e.g. lucide:heart, mdi:home)")
}

fn js_number_text(value: f64) -> String {
    String::from_utf16_lossy(&ops::to_js_string(&JsValue::Number(value)).unwrap_or_default())
}

/// `Array.prototype.slice` end bound with a numeric argument; `None` is no bound.
fn slice_bound(limit: Option<f64>, len: usize) -> usize {
    let Some(limit) = limit else {
        return len;
    };
    if limit.is_nan() {
        return 0;
    }
    let len_f = len as f64;
    let mut bound = if limit.is_infinite() {
        if limit > 0.0 { len_f } else { 0.0 }
    } else {
        limit.trunc()
    };
    if bound < 0.0 {
        bound = (len_f + bound).max(0.0);
    }
    bound.min(len_f) as usize
}

fn parse_collections(text: &str) -> Result<Vec<IconCollection>, String> {
    let bad = || "Iconify API returned an unexpected set list".to_owned();
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| bad())?;
    let object = value.as_object().ok_or_else(bad)?;
    let mut out = Vec::new();
    for (prefix, info) in object {
        let info = info.as_object().ok_or_else(bad)?;
        let name = info
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(bad)?;
        let total = info
            .get("total")
            .and_then(serde_json::Value::as_f64)
            .ok_or_else(bad)?;
        let category = match info.get("category") {
            None => None,
            Some(serde_json::Value::String(value)) => Some(value.clone()),
            Some(_) => return Err(bad()),
        };
        let license = match info.get("license") {
            None => None,
            Some(serde_json::Value::Object(license)) => match license.get("title") {
                Some(serde_json::Value::String(title)) => Some(title.clone()),
                _ => return Err(bad()),
            },
            Some(_) => return Err(bad()),
        };
        let palette = match info.get("palette") {
            None => false,
            Some(serde_json::Value::Bool(flag)) => *flag,
            Some(_) => return Err(bad()),
        };
        let hidden = match info.get("hidden") {
            None => false,
            Some(serde_json::Value::Bool(flag)) => *flag,
            Some(_) => return Err(bad()),
        };
        if hidden {
            continue;
        }
        out.push(IconCollection {
            prefix: prefix.clone(),
            name: name.to_owned(),
            total,
            category,
            license,
            multicolor: palette,
            options: None,
        });
    }
    Ok(out)
}

fn parse_collection_icons(prefix: &str, text: &str) -> Result<Vec<String>, String> {
    let bad = || format!("Iconify API returned an unexpected list for \"{prefix}\"");
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| bad())?;
    let object = value.as_object().ok_or_else(bad)?;
    let strings = |key: &str| -> Result<Vec<String>, String> {
        match object.get(key) {
            None => Ok(Vec::new()),
            Some(serde_json::Value::Array(items)) => items
                .iter()
                .map(|item| item.as_str().map(str::to_owned).ok_or_else(bad))
                .collect(),
            Some(_) => Err(bad()),
        }
    };
    let mut names = strings("uncategorized")?;
    match object.get("categories") {
        None => {}
        Some(serde_json::Value::Object(categories)) => {
            for list in categories.values() {
                let list = list.as_array().ok_or_else(bad)?;
                for item in list {
                    names.push(item.as_str().map(str::to_owned).ok_or_else(bad)?);
                }
            }
        }
        Some(_) => return Err(bad()),
    }
    match object.get("hidden") {
        None => {}
        Some(serde_json::Value::Array(items)) => {
            for item in items {
                item.as_str().ok_or_else(bad)?;
            }
        }
        Some(_) => return Err(bad()),
    }
    let mut unique: Vec<String> = Vec::new();
    for name in names {
        if !unique.contains(&name) {
            unique.push(name);
        }
    }
    Ok(unique
        .into_iter()
        .map(|name| format!("{prefix}:{name}"))
        .collect())
}

/// The Iconify API client (`createIconifyAPIClient`, `icons/api.ts:11`).
pub struct IconifyApiClient {
    fetcher: Box<dyn WebFontFetch>,
    base_url: String,
}

impl Default for IconifyApiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl IconifyApiClient {
    pub fn new() -> Self {
        Self::with_base_url(Box::new(ProcessFetch), ICONIFY_API)
    }

    pub fn with_fetcher(fetcher: Box<dyn WebFontFetch>) -> Self {
        Self::with_base_url(fetcher, ICONIFY_API)
    }

    pub fn with_base_url(fetcher: Box<dyn WebFontFetch>, base_url: &str) -> Self {
        Self {
            fetcher,
            base_url: base_url.trim_end_matches('/').to_owned(),
        }
    }

    fn url(&self, path: &str, query: &[(&str, String)]) -> String {
        let mut url = format!("{}{}", self.base_url, path);
        if !query.is_empty() {
            url.push('?');
            let parts: Vec<String> = query
                .iter()
                .map(|(key, value)| format!("{key}={}", encode_ofetch_query(value)))
                .collect();
            url.push_str(&parts.join("&"));
        }
        url
    }

    fn response(&mut self, path: &str, query: &[(&str, String)]) -> Result<FetchResponse, String> {
        let url = self.url(path, query);
        fetch_via(&mut *self.fetcher, &url, FetchInit::none())
            .map_err(|error| format!("[GET] \"{url}\": <no response> {error}"))
    }

    fn text_outcome(
        &mut self,
        path: &str,
        query: &[(&str, String)],
        what: &str,
    ) -> Result<String, RequestFailure> {
        let response = self
            .response(path, query)
            .map_err(|message| RequestFailure {
                message,
                immediate: true,
            })?;
        if !response.ok() {
            return Err(RequestFailure {
                message: format!("Iconify API error: {} for {what}", response.status),
                immediate: false,
            });
        }
        Ok(response.text())
    }

    fn text(&mut self, path: &str, query: &[(&str, String)], what: &str) -> Result<String, String> {
        self.text_outcome(path, query, what)
            .map_err(|error| error.message)
    }

    fn fetch_collection_outcome(
        &mut self,
        prefix: &str,
        icon_names: &[String],
    ) -> Result<IconSet, RequestFailure> {
        let body = self.text_outcome(
            &format!("/{prefix}.json"),
            &[("icons", icon_names.join(","))],
            &format!("prefix \"{prefix}\""),
        )?;
        parse_icon_set(&body, prefix).map_err(|message| RequestFailure {
            message,
            immediate: false,
        })
    }

    pub fn fetch_collection(
        &mut self,
        prefix: &str,
        icon_names: &[String],
    ) -> Result<IconSet, String> {
        self.fetch_collection_outcome(prefix, icon_names)
            .map_err(|error| error.message)
    }

    pub fn collections(&mut self) -> Result<Vec<IconCollection>, String> {
        let body = self.text("/collections", &[], "the icon set list")?;
        parse_collections(&body)
    }

    pub fn collection_icons(&mut self, prefix: &str) -> Result<Vec<String>, String> {
        let body = self.text(
            "/collection",
            &[("prefix", prefix.to_owned())],
            &format!("prefix \"{prefix}\""),
        )?;
        parse_collection_icons(prefix, &body)
    }

    pub fn search(
        &mut self,
        query: &str,
        options: &IconSearchOptions,
    ) -> Result<IconSearchResult, String> {
        let mut params: Vec<(&str, String)> = vec![("query", query.to_owned())];
        if let Some(limit) = options.limit {
            params.push(("limit", js_number_text(limit)));
        }
        if let Some(prefix) = &options.prefix {
            params.push(("prefix", prefix.clone()));
        }
        let response = self.response("/search", &params)?;
        if !response.ok() {
            return Err(format!("Iconify search error: {}", response.status));
        }
        let body = response.text();
        let data: serde_json::Value =
            serde_json::from_str(&body).unwrap_or(serde_json::Value::String(body));
        let limit = options.limit.unwrap_or(5.0);
        let (icons, total, collections) = match &data {
            serde_json::Value::Null => (
                Vec::new(),
                0.0,
                serde_json::Value::Object(serde_json::Map::new()),
            ),
            serde_json::Value::Object(object) => {
                let icons = match object.get("icons") {
                    Some(serde_json::Value::Array(items)) => {
                        let bound = slice_bound(Some(limit), items.len());
                        let mut out = Vec::with_capacity(bound);
                        for item in &items[..bound] {
                            if let serde_json::Value::String(name) = item {
                                out.push(name.clone());
                            }
                        }
                        out
                    }
                    Some(serde_json::Value::Null) => {
                        return Err(
                            "TypeError: Cannot read properties of null (reading 'slice')"
                                .to_owned(),
                        );
                    }
                    Some(_) => {
                        return Err("TypeError: data.icons.slice is not a function".to_owned());
                    }
                    None => {
                        return Err(
                            "TypeError: Cannot read properties of undefined (reading 'slice')"
                                .to_owned(),
                        );
                    }
                };
                let total = object
                    .get("total")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.0);
                let collections = match object.get("collections") {
                    None | Some(serde_json::Value::Null) => {
                        serde_json::Value::Object(serde_json::Map::new())
                    }
                    Some(value) => value.clone(),
                };
                (icons, total, collections)
            }
            _ => {
                return Err(
                    "TypeError: Cannot read properties of undefined (reading 'slice')".to_owned(),
                );
            }
        };
        Ok(IconSearchResult {
            icons,
            total,
            collections,
        })
    }
}

/// `createIconifyProvider` (`icons/provider.ts:57`).
pub struct IconifyProvider {
    client: IconifyApiClient,
    entries: HashMap<String, IconProps>,
    built: HashMap<String, crate::e7::IconData>,
    catalogue: Option<Vec<IconCollection>>,
    sets: HashMap<String, Vec<String>>,
    absent: HashSet<String>,
}

impl Default for IconifyProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl IconifyProvider {
    pub fn new() -> Self {
        Self::with_client(IconifyApiClient::new())
    }

    pub fn with_fetcher(fetcher: Box<dyn WebFontFetch>) -> Self {
        Self::with_client(IconifyApiClient::with_fetcher(fetcher))
    }

    pub fn with_client(client: IconifyApiClient) -> Self {
        Self {
            client,
            entries: HashMap::new(),
            built: HashMap::new(),
            catalogue: None,
            sets: HashMap::new(),
            absent: HashSet::new(),
        }
    }

    fn load(&mut self, names: &[String]) -> Result<(), String> {
        let mut needed: IndexMap<String, Vec<String>> = IndexMap::new();
        for name in names {
            if self.entries.contains_key(name) || self.absent.contains(name) {
                continue;
            }
            let Some((prefix, icon_name)) = parse_icon_name(name) else {
                return Err(invalid_icon_name(name));
            };
            needed
                .entry(prefix.to_owned())
                .or_default()
                .push(icon_name.to_owned());
        }
        let mut winner: Option<(u8, usize, String)> = None;
        let mut request_index = 0usize;
        for (prefix, icon_names) in needed {
            let mut start = 0;
            while start < icon_names.len() {
                let end = (start + 100).min(icon_names.len());
                let part = &icon_names[start..end];
                match self.client.fetch_collection_outcome(&prefix, part) {
                    Ok(collection) => {
                        for icon_name in part {
                            let icon = get_icon_data(&collection, icon_name);
                            let name = format!("{prefix}:{icon_name}");
                            if let Some(icon) = icon {
                                self.entries.insert(name, icon);
                            } else {
                                self.absent.insert(name);
                            }
                        }
                    }
                    Err(error) => {
                        let immediate = if error.immediate { 0 } else { 1 };
                        let candidate = (immediate, request_index, error.message);
                        if winner.as_ref().is_none_or(|current| {
                            (candidate.0, candidate.1) < (current.0, current.1)
                        }) {
                            winner = Some(candidate);
                        }
                    }
                }
                request_index += 1;
                start = end;
            }
        }
        if let Some((_, _, error)) = winner {
            return Err(error);
        }
        Ok(())
    }

    fn preview_html(props: &IconProps) -> Result<String, String> {
        let rendered = core_svg_element::icon_data::iconify_svg(&icon_props_js(props))?;
        let [left, top, width, height] = rendered.view_box;
        let ratio = width / height;
        let width_attr = if ratio == 1.0 {
            "1em".to_owned()
        } else {
            format!("{}em", js_number_text((ratio * 100.0).ceil() / 100.0))
        };
        let mut attributes = format!(
            " width=\"{width_attr}\" height=\"1em\" viewBox=\"{} {} {} {}\"",
            js_number_text(left),
            js_number_text(top),
            js_number_text(width),
            js_number_text(height)
        );
        if rendered.body.contains("xlink:") {
            attributes.push_str(" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
        }
        Ok(format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"{attributes}>{}</svg>",
            rendered.body
        ))
    }
}

impl IconProvider for IconifyProvider {
    fn search(
        &mut self,
        query: &str,
        options: &IconSearchOptions,
    ) -> Result<IconSearchResult, String> {
        self.client.search(query, options)
    }

    fn icons(
        &mut self,
        names: &[String],
        size: f64,
        _options: Option<&JsValue>,
    ) -> Result<IndexMap<String, crate::e7::IconData>, String> {
        self.load(names)?;
        let mut found = IndexMap::new();
        for name in names {
            let Some(entry) = self.entries.get(name) else {
                continue;
            };
            let Some((prefix, icon_name)) = parse_icon_name(name) else {
                continue;
            };
            let key = format!("{name}@{}", js_number_text(size));
            let icon = if let Some(built) = self.built.get(&key) {
                built.clone()
            } else {
                let artwork = build_icon_data(entry, prefix, icon_name, size)?;
                let data = icon_data_from_artwork(artwork);
                self.built.insert(key, data.clone());
                data
            };
            found.insert(name.clone(), icon);
        }
        Ok(found)
    }

    fn previews(&mut self, names: &[String]) -> Result<IndexMap<String, String>, String> {
        self.load(names)?;
        let mut found = IndexMap::new();
        for name in names {
            let Some(entry) = self.entries.get(name) else {
                continue;
            };
            found.insert(name.clone(), Self::preview_html(entry)?);
        }
        Ok(found)
    }

    fn collections(&mut self) -> Result<Vec<IconCollection>, String> {
        if let Some(catalogue) = &self.catalogue {
            return Ok(catalogue.clone());
        }
        let catalogue = self.client.collections()?;
        self.catalogue = Some(catalogue.clone());
        Ok(catalogue)
    }

    fn browse(&mut self, prefix: &str) -> Result<Vec<String>, String> {
        if let Some(listed) = self.sets.get(prefix) {
            return Ok(listed.clone());
        }
        let listed = self.client.collection_icons(prefix)?;
        self.sets.insert(prefix.to_owned(), listed.clone());
        Ok(listed)
    }
}

fn icon_data_from_artwork(artwork: Artwork) -> crate::e7::IconData {
    crate::e7::IconData {
        prefix: artwork.prefix,
        name: artwork.name,
        width: artwork.width,
        paths: artwork
            .paths
            .into_iter()
            .map(|path| crate::e7::IconPath {
                vector_network: path.vector_network,
                fill: path.fill,
                fill_opacity: path.fill_opacity,
                stroke: path.stroke,
                stroke_width: path.stroke_width,
                stroke_cap: path.stroke_cap,
                stroke_join: path.stroke_join,
            })
            .collect(),
        options: artwork.options,
    }
}

/// `MATERIAL_SYMBOLS_PREFIXES` (`material-symbols/font.ts:12`).
pub const MATERIAL_SYMBOLS_PREFIXES: [&str; 3] = MATERIAL_PREFIXES;

/// `MATERIAL_SYMBOLS_OPTIONS` as the picker shows them (`material-symbols/font.ts:27`).
pub fn material_symbols_option_controls() -> Vec<IconOption> {
    vec![
        IconOption::Range {
            key: "opsz".to_owned(),
            name: "Optical size".to_owned(),
            min: 20.0,
            max: 48.0,
            default: 24.0,
            step: 1.0,
        },
        IconOption::Range {
            key: "wght".to_owned(),
            name: "Weight".to_owned(),
            min: 100.0,
            max: 700.0,
            default: 400.0,
            step: 1.0,
        },
        IconOption::Range {
            key: "FILL".to_owned(),
            name: "Fill".to_owned(),
            min: 0.0,
            max: 1.0,
            default: 0.0,
            step: 1.0,
        },
        IconOption::Range {
            key: "GRAD".to_owned(),
            name: "Grade".to_owned(),
            min: -50.0,
            max: 200.0,
            default: 0.0,
            step: 1.0,
        },
    ]
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b || (a == 0.0 && b == 0.0 && a.is_sign_positive()) {
        a
    } else {
        b
    }
}

/// `materialSymbolsOptions(options)`: each axis clamped and defaulted.
fn material_axes(options: Option<&JsValue>) -> Vec<(&'static str, f64)> {
    let defaults = [
        ("opsz", 24.0, 20.0, 48.0),
        ("wght", 400.0, 100.0, 700.0),
        ("FILL", 0.0, 0.0, 1.0),
        ("GRAD", 0.0, -50.0, 200.0),
    ];
    let object = match options {
        Some(JsValue::Object(object)) => Some(object),
        _ => None,
    };
    defaults
        .iter()
        .map(|(key, fallback, min, max)| {
            let value = match object.and_then(|object| object.get(*key)) {
                Some(JsValue::Number(value)) => js_min(*max, js_max(*min, *value)),
                _ => *fallback,
            };
            (*key, value)
        })
        .collect()
}

fn axes_object(axes: &[(&'static str, f64)]) -> JsValue {
    let mut object = JsObject::new();
    for (key, value) in axes {
        object.insert(*key, JsValue::Number(*value));
    }
    JsValue::Object(object)
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => out.push(char::from(*byte)),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

const MATERIAL_REPOSITORY: &str = "https://cdn.jsdelivr.net/gh/google/material-design-icons@10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7/variablefont";
const MATERIAL_CSS_API: &str = "https://fonts.googleapis.com/css2";
const WOFF2_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36";

#[derive(Clone, Debug)]
struct MaterialEntry {
    name: String,
    sets: Vec<&'static str>,
}

#[derive(Clone, Debug)]
struct MaterialGlyph {
    font: Rc<Vec<u8>>,
    glyph: Option<u16>,
}

/// `fetchMaterialSymbolsCatalogue` (`material-symbols/catalogue.ts:21`) over `fetcher`.
fn fetch_material_catalogue(fetcher: &mut dyn WebFontFetch) -> Result<Vec<MaterialEntry>, String> {
    let fetch_set_names =
        |fetcher: &mut dyn WebFontFetch, prefix: &'static str| -> Result<Vec<String>, String> {
            let file = format!(
                "{}[FILL,GRAD,opsz,wght].codepoints",
                material_set(prefix).replace(' ', "")
            );
            let url = format!("{MATERIAL_REPOSITORY}/{}", encode_uri_component(&file));
            let response = fetch_via(fetcher, &url, FetchInit::none())?;
            if !response.ok() {
                return Err(format!(
                    "Material Symbols answered {} for {prefix}",
                    response.status
                ));
            }
            let text = response.text();
            let names: Vec<String> = text
                .split('\n')
                .map(|line| line.split(' ').next().unwrap_or_default().to_owned())
                .filter(|name| !name.is_empty())
                .collect();
            Ok(names)
        };
    let mut lists = Vec::with_capacity(3);
    for prefix in MATERIAL_PREFIXES {
        lists.push(fetch_set_names(fetcher, prefix)?);
    }
    let mut sets: IndexMap<String, Vec<&'static str>> = IndexMap::new();
    for (index, prefix) in MATERIAL_PREFIXES.iter().enumerate() {
        for name in &lists[index] {
            let entry = sets.entry(name.clone()).or_default();
            if !entry.contains(prefix) {
                entry.push(prefix);
            }
        }
    }
    let mut entries: Vec<MaterialEntry> = sets
        .into_iter()
        .map(|(name, sets)| MaterialEntry { name, sets })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

/// `createMaterialSymbolsProvider` (`material-symbols/provider.ts:37`).
pub struct MaterialSymbolsProvider {
    fetcher: Box<dyn WebFontFetch>,
    catalogue: Option<Vec<MaterialEntry>>,
    loaded: HashMap<String, Option<MaterialGlyph>>,
}

impl Default for MaterialSymbolsProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl MaterialSymbolsProvider {
    pub fn new() -> Self {
        Self::with_fetcher(Box::new(ProcessFetch))
    }

    pub fn with_fetcher(fetcher: Box<dyn WebFontFetch>) -> Self {
        Self {
            fetcher,
            catalogue: None,
            loaded: HashMap::new(),
        }
    }

    fn entries(&mut self) -> Result<Vec<MaterialEntry>, String> {
        if let Some(catalogue) = &self.catalogue {
            return Ok(catalogue.clone());
        }
        let catalogue = fetch_material_catalogue(&mut *self.fetcher)?;
        self.catalogue = Some(catalogue.clone());
        Ok(catalogue)
    }

    fn fetch_font(&mut self, prefix: &str, names: &[String]) -> Result<Vec<u8>, String> {
        let mut sorted = names.to_vec();
        sorted.sort();
        let family = format!(
            "{}:opsz,wght,FILL,GRAD@20..48,100..700,0..1,-50..200",
            material_set(prefix)
        );
        let query = format!(
            "family={}&icon_names={}",
            encode_form(&family),
            encode_form(&sorted.join(","))
        );
        let url = format!("{MATERIAL_CSS_API}?{query}");
        let css = fetch_via(
            &mut *self.fetcher,
            &url,
            FetchInit::user_agent(WOFF2_USER_AGENT),
        )?;
        if !css.ok() {
            return Err(format!("Google Fonts answered {} for {prefix}", css.status));
        }
        let text = css.text();
        let font_url = regex::Regex::new(r"src:\s*url\((https:[^)]+)\)")
            .ok()
            .and_then(|pattern| pattern.captures(&text))
            .and_then(|captures| captures.get(1))
            .map(|matched| matched.as_str().to_owned())
            .ok_or_else(|| format!("Google Fonts served no font for {prefix}"))?;
        let file = fetch_via(&mut *self.fetcher, &font_url, FetchInit::none())?;
        if !file.ok() {
            return Err(format!(
                "Google Fonts answered {} for {font_url}",
                file.status
            ));
        }
        let bytes =
            sfnt_font(file.body).map_err(|_| "Failed to decompress the font data.".to_owned())?;
        if !has_glyphs(&bytes) {
            return Err(format!(
                "Google Fonts served a font for {prefix} that cannot be read"
            ));
        }
        Ok(bytes)
    }

    fn load(&mut self, names: &[String]) -> Result<(), String> {
        let mut wanted: IndexMap<&'static str, Vec<String>> = IndexMap::new();
        for name in names {
            let Some((prefix, icon_name)) = parse_icon_name(name) else {
                continue;
            };
            if !is_material_prefix(prefix) || self.loaded.contains_key(name) {
                continue;
            }
            let known = MATERIAL_PREFIXES.into_iter().find(|known| *known == prefix);
            if let Some(prefix) = known {
                let entry = wanted.entry(prefix).or_default();
                if !entry.contains(&icon_name.to_owned()) {
                    entry.push(icon_name.to_owned());
                }
            }
        }
        let mut successes = 0usize;
        let mut failures = 0usize;
        let mut first_error: Option<String> = None;
        for (prefix, icon_names) in wanted {
            let mut start = 0;
            while start < icon_names.len() {
                let end = (start + 150).min(icon_names.len());
                let part: Vec<String> = icon_names[start..end].to_vec();
                match self.fetch_font(prefix, &part) {
                    Ok(bytes) => {
                        let bytes = Rc::new(bytes);
                        let mut failed = false;
                        for icon_name in part {
                            let key = format!("{prefix}:{icon_name}");
                            match material_glyph(&bytes, &icon_name) {
                                Ok(Some(glyph)) => {
                                    self.loaded.insert(
                                        key,
                                        Some(MaterialGlyph {
                                            font: Rc::clone(&bytes),
                                            glyph: Some(glyph),
                                        }),
                                    );
                                }
                                Ok(None) => {
                                    self.loaded.insert(key, None);
                                }
                                Err(error) => {
                                    failed = true;
                                    if first_error.is_none() {
                                        first_error = Some(error);
                                    }
                                }
                            }
                        }
                        if failed {
                            failures += 1;
                        } else {
                            successes += 1;
                        }
                    }
                    Err(error) => {
                        failures += 1;
                        if first_error.is_none() {
                            first_error = Some(error);
                        }
                    }
                }
                start = end;
            }
        }
        if failures > 0 && successes == 0 {
            return Err(first_error.unwrap_or_default());
        }
        Ok(())
    }

    fn icon_data(
        &self,
        name: &str,
        size: f64,
        options: Option<&JsValue>,
    ) -> Result<Option<crate::e7::IconData>, String> {
        let Some(Some(glyph)) = self.loaded.get(name) else {
            return Ok(None);
        };
        let Some((prefix, icon_name)) = parse_icon_name(name) else {
            return Ok(None);
        };
        let Some(glyph_id) = glyph.glyph else {
            return Ok(None);
        };
        let axes = material_axes(options);
        let data = material_path_data_axes(&glyph.font, glyph_id, size, &axes)?;
        let network = parse_svg_path(data, serde_json::json!("NONZERO"), serde_json::json!({}))?;
        Ok(Some(crate::e7::IconData {
            prefix: prefix.to_owned(),
            name: icon_name.to_owned(),
            width: size,
            paths: vec![crate::e7::IconPath {
                vector_network: decode_network(&network)?,
                fill: Some("currentColor".to_owned()),
                fill_opacity: 1.0,
                stroke: None,
                stroke_width: 0.0,
                stroke_cap: "butt".to_owned(),
                stroke_join: "miter".to_owned(),
            }],
            options: Some(axes_object(&axes)),
        }))
    }
}

impl IconProvider for MaterialSymbolsProvider {
    fn search(
        &mut self,
        query: &str,
        options: &IconSearchOptions,
    ) -> Result<IconSearchResult, String> {
        let trimmed = query.trim().to_lowercase();
        let term = regex::Regex::new(r"\s+")
            .ok()
            .map_or(trimmed.clone(), |pattern| {
                pattern.replace_all(&trimmed, "_").into_owned()
            });
        let prefixes: Vec<&'static str> = match &options.prefix {
            None => MATERIAL_PREFIXES.to_vec(),
            Some(prefix) => MATERIAL_PREFIXES
                .into_iter()
                .filter(|known| known == prefix)
                .collect(),
        };
        let entries = self.entries()?;
        let mut found: Vec<String> = Vec::new();
        for entry in &entries {
            if !entry.name.contains(&term) {
                continue;
            }
            for prefix in &prefixes {
                if entry.sets.contains(prefix) {
                    found.push(format!("{prefix}:{}", entry.name));
                }
            }
        }
        let bound = slice_bound(options.limit, found.len());
        let icons = found[..bound].to_vec();
        let mut collections = serde_json::Map::new();
        for prefix in &prefixes {
            let mut map = serde_json::Map::new();
            map.insert(
                "name".to_owned(),
                serde_json::Value::String(material_set(prefix).to_owned()),
            );
            let count = icons
                .iter()
                .filter(|name| name.starts_with(&format!("{prefix}:")))
                .count();
            map.insert("total".to_owned(), serde_json::json!(count));
            collections.insert((*prefix).to_owned(), serde_json::Value::Object(map));
        }
        Ok(IconSearchResult {
            total: icons.len() as f64,
            icons,
            collections: serde_json::Value::Object(collections),
        })
    }

    fn icons(
        &mut self,
        names: &[String],
        size: f64,
        options: Option<&JsValue>,
    ) -> Result<IndexMap<String, crate::e7::IconData>, String> {
        self.load(names)?;
        let mut found = IndexMap::new();
        for name in names {
            if let Some(icon) = self.icon_data(name, size, options)? {
                found.insert(name.clone(), icon);
            }
        }
        Ok(found)
    }

    fn previews(&mut self, names: &[String]) -> Result<IndexMap<String, String>, String> {
        self.load(names)?;
        let mut found = IndexMap::new();
        for name in names {
            let Some(Some(glyph)) = self.loaded.get(name) else {
                continue;
            };
            let Some(glyph_id) = glyph.glyph else {
                continue;
            };
            let axes = material_options();
            let data = material_path_data_axes(&glyph.font, glyph_id, 24.0, &axes)?;
            found.insert(
                name.clone(),
                format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1em\" height=\"1em\" viewBox=\"0 0 24 24\"><path fill=\"currentColor\" d=\"{data}\"/></svg>"
                ),
            );
        }
        Ok(found)
    }

    fn collections(&mut self) -> Result<Vec<IconCollection>, String> {
        let listed = self.entries()?;
        let options = material_symbols_option_controls();
        Ok(MATERIAL_PREFIXES
            .into_iter()
            .map(|prefix| IconCollection {
                prefix: prefix.to_owned(),
                name: material_set(prefix).to_owned(),
                total: listed
                    .iter()
                    .filter(|entry| entry.sets.contains(&prefix))
                    .count() as f64,
                category: Some("Material".to_owned()),
                license: Some("Apache 2.0".to_owned()),
                multicolor: false,
                options: Some(options.clone()),
            })
            .collect())
    }

    fn browse(&mut self, prefix: &str) -> Result<Vec<String>, String> {
        let Some(known) = MATERIAL_PREFIXES.into_iter().find(|known| *known == prefix) else {
            return Ok(Vec::new());
        };
        let listed = self.entries()?;
        Ok(listed
            .iter()
            .filter(|entry| entry.sets.contains(&known))
            .map(|entry| format!("{prefix}:{}", entry.name))
            .collect())
    }
}

/// A provider of its own for some sets (`IconSetSource`, `icons/sets.ts:6`).
pub struct IconSetSource {
    pub prefixes: Vec<String>,
    pub provider: Box<dyn IconProvider>,
}

/// `createIconSetsProvider` (`icons/sets.ts:28`): one provider over several.
pub struct IconSetsProvider {
    sources: Vec<IconSetSource>,
    fallback: Box<dyn IconProvider>,
    replaced: Vec<String>,
}

impl IconSetsProvider {
    pub fn new(
        sources: Vec<IconSetSource>,
        fallback: Box<dyn IconProvider>,
        replaced: Vec<String>,
    ) -> Self {
        Self {
            sources,
            fallback,
            replaced,
        }
    }

    fn shows(&self, name: &str) -> bool {
        let prefix = parse_icon_name(name).map_or("", |(prefix, _)| prefix);
        !self.replaced.iter().any(|replaced| replaced == prefix)
    }

    fn owner_index(&self, prefix: &str) -> usize {
        self.sources
            .iter()
            .position(|source| source.prefixes.iter().any(|p| p == prefix))
            .unwrap_or(self.sources.len())
    }

    fn by_provider(&self, names: &[String]) -> IndexMap<usize, Vec<String>> {
        let mut parts: IndexMap<usize, Vec<String>> = IndexMap::new();
        for name in names {
            let prefix = parse_icon_name(name).map_or("", |(prefix, _)| prefix);
            let owner = self.owner_index(prefix);
            parts.entry(owner).or_default().push(name.clone());
        }
        parts
    }

    fn ask<T>(
        &mut self,
        owner: usize,
        names: &[String],
        ask: &mut impl FnMut(&mut dyn IconProvider, &[String]) -> Result<IndexMap<String, T>, String>,
    ) -> Result<IndexMap<String, T>, String> {
        if owner < self.sources.len() {
            ask(self.sources[owner].provider.as_mut(), names)
        } else {
            ask(self.fallback.as_mut(), names)
        }
    }

    fn answered<T>(
        &mut self,
        names: &[String],
        mut ask: impl FnMut(&mut dyn IconProvider, &[String]) -> Result<IndexMap<String, T>, String>,
    ) -> Result<IndexMap<String, T>, String> {
        let parts: Vec<(usize, Vec<String>)> = self.by_provider(names).into_iter().collect();
        let mut results: Vec<Result<IndexMap<String, T>, String>> = Vec::new();
        for (owner, names) in parts {
            results.push(self.ask(owner, &names, &mut ask));
        }
        if !results.is_empty() && results.iter().all(Result::is_err) {
            let first = results
                .iter()
                .find_map(|result| result.as_ref().err().cloned())
                .unwrap_or_default();
            return Err(first);
        }
        let mut merged = IndexMap::new();
        for map in results.into_iter().flatten() {
            for (key, value) in map {
                merged.insert(key, value);
            }
        }
        Ok(merged)
    }
}

impl IconProvider for IconSetsProvider {
    fn search(
        &mut self,
        query: &str,
        options: &IconSearchOptions,
    ) -> Result<IconSearchResult, String> {
        if let Some(prefix) = &options.prefix
            && self.replaced.iter().any(|replaced| replaced == prefix)
        {
            return Ok(IconSearchResult {
                icons: Vec::new(),
                total: 0.0,
                collections: serde_json::Value::Object(serde_json::Map::new()),
            });
        }
        if let Some(prefix) = &options.prefix {
            let owner = self.owner_index(prefix);
            return if owner < self.sources.len() {
                self.sources[owner].provider.search(query, options)
            } else {
                self.fallback.search(query, options)
            };
        }
        let mut results: Vec<Result<IconSearchResult, String>> = Vec::new();
        results.push(self.fallback.search(query, options));
        for source in &mut self.sources {
            results.push(source.provider.search(query, options));
        }
        let found: Vec<&IconSearchResult> =
            results.iter().filter_map(|r| r.as_ref().ok()).collect();
        if found.is_empty()
            && let Some(Err(error)) = results.first()
        {
            return Err(error.clone());
        }
        let lists: Vec<Vec<String>> = found
            .iter()
            .map(|result| {
                result
                    .icons
                    .iter()
                    .filter(|name| self.shows(name))
                    .cloned()
                    .collect()
            })
            .collect();
        let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
        let mut icons: Vec<String> = Vec::new();
        for index in 0..longest {
            for list in &lists {
                if let Some(name) = list.get(index) {
                    icons.push(name.clone());
                }
            }
        }
        let bound = slice_bound(options.limit, icons.len());
        icons.truncate(bound);
        let total = icons.len() as f64;
        let mut collections = serde_json::Map::new();
        for result in &found {
            if let serde_json::Value::Object(entries) = &result.collections {
                for (prefix, info) in entries {
                    if !self.replaced.contains(prefix) {
                        collections.insert(prefix.clone(), info.clone());
                    }
                }
            }
        }
        Ok(IconSearchResult {
            icons,
            total,
            collections: serde_json::Value::Object(collections),
        })
    }

    fn icons(
        &mut self,
        names: &[String],
        size: f64,
        options: Option<&JsValue>,
    ) -> Result<IndexMap<String, crate::e7::IconData>, String> {
        self.answered(names, |provider, part| provider.icons(part, size, options))
    }

    fn previews(&mut self, names: &[String]) -> Result<IndexMap<String, String>, String> {
        self.answered(names, |provider, part| provider.previews(part))
    }

    fn collections(&mut self) -> Result<Vec<IconCollection>, String> {
        let mut lists: Vec<Result<Vec<IconCollection>, String>> = Vec::new();
        lists.push(self.fallback.collections());
        let mut source_lists = Vec::new();
        for source in &mut self.sources {
            source_lists.push(source.provider.collections());
        }
        if lists[0].is_err()
            && source_lists.iter().all(Result::is_err)
            && let Err(error) = &lists[0]
        {
            return Err(error.clone());
        }
        let mut listed: Vec<IconCollection> = Vec::new();
        if let Ok(list) = lists.remove(0) {
            listed.extend(list);
        }
        for list in source_lists.into_iter().flatten() {
            listed.extend(list);
        }
        Ok(listed
            .into_iter()
            .filter(|info| {
                !self
                    .replaced
                    .iter()
                    .any(|replaced| replaced == &info.prefix)
            })
            .collect())
    }

    fn browse(&mut self, prefix: &str) -> Result<Vec<String>, String> {
        if self.replaced.iter().any(|replaced| replaced == prefix) {
            return Ok(Vec::new());
        }
        let owner = self.owner_index(prefix);
        if owner < self.sources.len() {
            self.sources[owner].provider.browse(prefix)
        } else {
            self.fallback.browse(prefix)
        }
    }
}

/// `createIconifyProvider()` over the process fetch.
pub fn create_iconify_provider() -> IconifyProvider {
    IconifyProvider::new()
}

/// `createMaterialSymbolsProvider()` over the process fetch.
pub fn create_material_symbols_provider() -> MaterialSymbolsProvider {
    MaterialSymbolsProvider::new()
}

/// `defaultIcons` (`icons/index.ts`): Iconify with Material Symbols from Google's variable fonts,
/// replacing Iconify's copies of Material Symbols.
pub fn default_icon_provider() -> IconSetsProvider {
    IconSetsProvider::new(
        vec![IconSetSource {
            prefixes: MATERIAL_PREFIXES.iter().map(|p| (*p).to_owned()).collect(),
            provider: Box::new(MaterialSymbolsProvider::new()),
        }],
        Box::new(IconifyProvider::new()),
        vec![
            "material-symbols".to_owned(),
            "material-symbols-light".to_owned(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::{parse_icon_set, scale_path_infos};

    #[test]
    fn scale_path_infos_drops_fill_opacity_like_ts() {
        let raw = serde_json::json!([{
            "d": "M0 0 L10 10 Z",
            "fill": "#ff0000",
            "fillOpacity": 0.5,
            "stroke": null,
            "strokeWidth": 0,
            "strokeCap": "butt",
            "strokeJoin": "miter",
            "fillRule": "NONZERO"
        }]);
        let paths = scale_path_infos(raw.as_array().expect("array"), 1.0, 1.0, 0.0, 0.0)
            .expect("path scales");
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].fill_opacity, 1.0);
    }

    #[test]
    fn icon_fetch_follows_the_process_web_font_fetch() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses");
        core_web_font::configure_process_fetch_offline();
        assert!(super::icon("lucide:star", 24.0).is_err());
        core_web_font::configure_process_fetch_recorded(&root).expect("the recorded root");
        let artwork = super::icon("lucide:star", 24.0)
            .expect("the process fetch serves the icon")
            .expect("the icon exists");
        assert_eq!(artwork.name, "star");
        let missing = super::fetch_get("https://api.iconify.design/lucide.json?icons=unrecorded")
            .expect("an unrecorded icon URL answers");
        assert_eq!(missing.status, 404);
        core_web_font::configure_process_fetch_offline();
    }

    #[test]
    fn parse_icon_set_rejects_null_optional_properties_like_icon_set_schema() {
        let null_width =
            r#"{"prefix":"lucide","icons":{"a":{"body":"<path d=\"M0 0\"/>","width":null}}}"#;
        assert!(parse_icon_set(null_width, "lucide").is_err());
        let null_flip =
            r#"{"prefix":"lucide","icons":{"a":{"body":"<path d=\"M0 0\"/>","hFlip":null}}}"#;
        assert!(parse_icon_set(null_flip, "lucide").is_err());
        let null_alias = r#"{"prefix":"lucide","icons":{"a":{"body":"<path d=\"M0 0\"/>"}},"aliases":{"b":{"parent":"a","vFlip":null}}}"#;
        assert!(parse_icon_set(null_alias, "lucide").is_err());
        let absent = r#"{"prefix":"lucide","icons":{"a":{"body":"<path d=\"M0 0\"/>"}}}"#;
        assert!(parse_icon_set(absent, "lucide").is_ok());
    }
}
