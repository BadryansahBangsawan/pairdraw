//! The E10 render tool's icon provider and artwork placement: Iconify and Material Symbols over
//! the process fetch (`packages/core/src/icons/{index,provider,api,material-symbols}.ts`,
//! `svg.ts`), inline `<svg>` artwork, and `placeIcon` reused from E7.

use std::collections::HashMap;
use std::sync::Mutex;

use core_svg_paint::normalize_svg_paint;
use core_web_font::{FetchInit, FetchResponse, WebFontFetch, process_web_font_fetch, sfnt_font};
use design_jsx::renderer::{
    Artwork, ArtworkPath, ArtworkPlacement, RenderHost, SvgSource, TreeChild, TreeNode,
};
use ferrigura_jsmath::node::hypot;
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
    let mut fetcher = process_fetch()?;
    fetcher.fetch(url, &init).map_err(|error| error.to_string())
}

fn fetch_get(url: &str) -> Result<FetchResponse, String> {
    fetch(url, FetchInit::none())
}

/// `fetch(url, { headers: { 'user-agent': ... } })`.
fn fetch_with_u(req: &str) -> Result<FetchResponse, String> {
    fetch(
        req,
        FetchInit {
            headers: vec![(
                "user-agent".to_owned(),
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36".to_owned(),
            )],
        },
    )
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
fn parse_icon_name(name: &str) -> Option<(&str, &str)> {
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
struct IconSet {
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
/// to sfnt bytes.
fn fetch_material_symbols_font(prefix: &str, names: &[String]) -> Result<Vec<u8>, String> {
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
    let css = fetch_with_u(&url)?;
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
    let file = fetch_get(&font_url)?;
    if !file.ok() {
        return Err(format!(
            "Google Fonts answered {} for {font_url}",
            file.status
        ));
    }
    let bytes = sfnt_font(file.body)?;
    if !has_glyphs(&bytes) {
        return Err(format!(
            "Google Fonts served a font for {prefix} that cannot be read"
        ));
    }
    Ok(bytes)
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
    let axes: Vec<(String, f64)> = material_options()
        .into_iter()
        .map(|(axis, value)| (axis.to_owned(), value))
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
