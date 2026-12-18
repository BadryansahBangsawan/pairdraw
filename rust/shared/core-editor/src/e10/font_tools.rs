//! The font and text range tools (`tools/modify/text.ts`, `tools/modify/fonts.ts`):
//! `set_font`, `set_font_range`, `set_text_range_style`, `replace_fonts`, and the `loadFonts`
//! step `defineTool` runs before each tool (`tools/schema.ts:115`).

use std::cell::RefCell;
use std::rc::Rc;

use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::fields;
use scene_graph::types::{
    CharacterStyleOverride, Field, FontFeature, FontVariation, JsString, NodeField, NodePatch,
    SceneNode, Slot, StyleRun, TextCase, TextDecoration, TextLength, TextLengthUnit,
};
use sg_font_style::parse;

use super::args;
use super::font_state::{
    Axis, FamilyVariation, FontManager, NamedInstance, collect_node_font_faces, font_name_value,
    node_text_style_name, text_font_face,
};
use super::host::Host;
use super::json::not_found;
use super::text_edit::{
    apply_range_style, assert_text_range, edit_text_patch, pairdraw_edit, text_node_for,
    text_range_error,
};
use crate::R;
use crate::driver::with_editor;
use crate::e8::value::{self, V, obj, s, units};
use crate::kind;

fn text_str(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn strip_error(error: &str) -> String {
    crate::error::message_text(error).to_owned()
}

fn font_manager(script: &mut sg_script::Script) -> R<Rc<RefCell<FontManager>>> {
    with_editor(script, |e| Ok(e.e10.font_manager.clone()))
}

fn js_truthy_string(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|text| !text.is_empty())
}

/// `assertTextFontsLoaded(method, node)` (`figma-api/fonts/loaded.ts:55`).
pub(super) fn assert_node_text_fonts(
    script: &mut sg_script::Script,
    method: &str,
    node: &SceneNode,
) -> Result<(), String> {
    let fonts = with_editor(script, |e| Ok(e.e10.font_manager.clone()))?;
    let fonts = fonts.borrow();
    assert_text_fonts_loaded(&fonts, method, node)
}

fn push_loaded(script: &mut sg_script::Script, family: &str, style: &str) -> R<()> {
    with_editor(script, |e| {
        let pair = (family.to_owned(), style.to_owned());
        if !e.e10.loaded_fonts.contains(&pair) {
            e.e10.loaded_fonts.push(pair);
        }
        Ok(())
    })
}

fn load_face(
    script: &mut sg_script::Script,
    fonts: &Rc<RefCell<FontManager>>,
    family: &str,
    style: Option<&str>,
) -> R<()> {
    let before: Vec<String> = fonts.borrow().loaded_styles(family);
    let loaded = fonts.borrow_mut().load_figma_font(family, style);
    super::sync_shared_fonts(script);
    let after = fonts.borrow().loaded_styles(family);
    for loaded in after {
        if !before.contains(&loaded) {
            push_loaded(script, family, &loaded)?;
        }
    }
    if let Some(style) = style
        && fonts.borrow().is_style_loaded(family, style)
    {
        push_loaded(script, family, style)?;
    }
    super::sync_shared_fonts(script);
    loaded.map_err(|error| format!("Error: {error}"))
}

fn load_faces(
    script: &mut sg_script::Script,
    fonts: &Rc<RefCell<FontManager>>,
    faces: &[(String, Option<String>)],
) -> R<()> {
    for (family, style) in faces {
        load_face(script, fonts, family, style.as_deref())?;
    }
    Ok(())
}

/// One face's family, display name, and the style key it loads as (`faceOf`).
#[derive(Clone)]
struct FaceOf {
    family: String,
    name: String,
    load_style: String,
}

fn face_of(fonts: &FontManager, node: &SceneNode, style: &CharacterStyleOverride) -> FaceOf {
    let (family, load_style) = text_font_face(node, style);
    let name = node_text_style_name(fonts, node, style);
    FaceOf {
        family,
        name,
        load_style,
    }
}

fn face_key(family: &str, style: &str) -> String {
    format!("{family}\u{0}{}", style.to_lowercase())
}

#[derive(Clone)]
pub(crate) struct CurrentFont {
    family: String,
    style: String,
    variations: Vec<FontVariation>,
    variation_settings: Option<Vec<(String, f64)>>,
}

#[derive(Clone, Default)]
pub(crate) struct FontNameInput {
    pub(crate) family: String,
    pub(crate) style: Option<String>,
    pub(crate) variations: Option<Vec<(String, f64)>>,
}

pub(crate) fn current_font(fonts: &FontManager, node: &SceneNode, index: f64) -> CurrentFont {
    let length = node.text.value().map_or(0, |t| t.0.len()) as f64;
    let at = index.min(length - 1.0);
    let style = if at < 0.0 {
        crate::e6::node_style(node)
    } else {
        crate::e6::character_styles(node, at, at + 1.0)
            .into_iter()
            .next()
            .unwrap_or_else(|| crate::e6::node_style(node))
    };
    let family = match &style.font_family {
        Field::Value(family) if !family.0.is_empty() => text_str(&family.0),
        _ => match node.font_family.value() {
            Some(family) if !family.0.is_empty() => text_str(&family.0),
            _ => "Inter".to_owned(),
        },
    };
    let name = node_text_style_name(fonts, node, &style);
    let variations = match &style.font_variations {
        Field::Value(list) => list.clone(),
        _ => node.font_variations.value().cloned().unwrap_or_default(),
    };
    let optical = match style.optical_size_from_font_size {
        Field::Value(value) => value,
        _ => node
            .optical_size_from_font_size
            .value()
            .copied()
            .unwrap_or(false),
    };
    let variation_settings = fonts.read_variation_settings(&family, &name, &variations, optical);
    CurrentFont {
        family,
        style: name,
        variations,
        variation_settings,
    }
}

fn string_arg(input: &JsValue, key: &str) -> Option<String> {
    args::text(input, key).map(|units| text_str(&units))
}

fn variations_arg(input: &JsValue, key: &str) -> Option<Vec<(String, f64)>> {
    match args::raw(input, key) {
        Some(JsValue::Object(map)) => Some(
            map.iter()
                .filter_map(|(tag, value)| match value {
                    JsValue::Number(n) => Some((text_str(tag), *n)),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    }
}

fn normalized(axis: &Axis, value: f64) -> f64 {
    if value < axis.default {
        let span = axis.default - axis.min;
        (value - axis.default) / if span == 0.0 { 1.0 } else { span }
    } else {
        let span = axis.max - axis.default;
        (value - axis.default) / if span == 0.0 { 1.0 } else { span }
    }
}

fn nearest_instance(
    axes: &[Axis],
    instances: &[NamedInstance],
    target: &[(String, f64)],
) -> Option<String> {
    let mut nearest: Option<(String, f64)> = None;
    for instance in instances {
        let mut distance = 0.0;
        for (axis_tag, value) in &instance.variations {
            let Some(found) = axes.iter().find(|entry| entry.tag == *axis_tag) else {
                continue;
            };
            let Some((_, wanted)) = target.iter().find(|(tag, _)| tag == axis_tag) else {
                continue;
            };
            let diff = normalized(found, *wanted) - normalized(found, *value);
            distance += diff * diff;
        }
        if nearest
            .as_ref()
            .is_none_or(|(_, prior)| distance <= prior + 1e-9)
        {
            nearest = Some((instance.name.clone(), distance));
        }
    }
    nearest.map(|(name, _)| name)
}

fn json_string_list(values: &[String]) -> String {
    let items: Vec<String> = values.iter().map(|value| format!("\"{value}\"")).collect();
    format!("[{}]", items.join(","))
}

struct VariantData {
    axes: Vec<Axis>,
    instances: Vec<NamedInstance>,
}

fn checked_variation(
    fonts: &FontManager,
    method: &str,
    family: &str,
    slanted: bool,
    tags: &[String],
) -> Result<Option<VariantData>, String> {
    let variation = fonts.family_variation(family, Some(slanted));
    if !tags.is_empty() && matches!(variation, FamilyVariation::NotLoaded) {
        return Err(format!(
            "in {method}: Font family \"{family}\" is not loaded, so its variation axes are unknown. Call loadFontAsync first."
        ));
    }
    if !tags.is_empty() && matches!(variation, FamilyVariation::Static) {
        return Err(format!(
            "in {method}: \"{}\" is not a valid variation setting. Font \"{family}\" has no variation axes.",
            tags[0]
        ));
    }
    if let FamilyVariation::Variable {
        axes, instances, ..
    } = variation
    {
        let mut valid: Vec<String> = axes.iter().map(|axis| axis.tag.clone()).collect();
        valid.sort();
        if let Some(invalid) = tags.iter().find(|tag| !valid.contains(tag)) {
            return Err(format!(
                "in {method}: \"{invalid}\" is not a valid variation setting. Valid settings are {}.",
                json_string_list(&valid)
            ));
        }
        return Ok(Some(VariantData { axes, instances }));
    }
    Ok(None)
}

pub(crate) fn font_name_input_style(
    fonts: &FontManager,
    method: &str,
    input: &FontNameInput,
    current: &CurrentFont,
) -> Result<CharacterStyleOverride, String> {
    let settings = input.variations.clone().unwrap_or_default();
    let tags: Vec<String> = settings.iter().map(|(tag, _)| tag.clone()).collect();
    let style_for_slant = input.style.as_deref().unwrap_or(&current.style);
    let (_, slanted) = parse(if style_for_slant.is_empty() {
        "Regular"
    } else {
        style_for_slant
    });
    let variation = checked_variation(fonts, method, &input.family, slanted, &tags)?;
    let mut style_name = input.style.clone();
    if style_name.is_none()
        && !tags.is_empty()
        && let Some(variation) = &variation
    {
        let mut target: Vec<(String, f64)> = current.variation_settings.clone().unwrap_or_default();
        for (tag, value) in &settings {
            match target.iter_mut().find(|(key, _)| key == tag) {
                Some(slot) => slot.1 = *value,
                None => target.push((tag.clone(), *value)),
            }
        }
        style_name = nearest_instance(&variation.axes, &variation.instances, &target);
    }
    let style_name = style_name
        .or_else(|| Some(current.style.clone()))
        .unwrap_or_else(|| "Regular".to_owned());
    let face = fonts.face_for_style(&input.family, &style_name, None);
    let inherited: Vec<FontVariation> = if input.style.is_some() {
        Vec::new()
    } else {
        current.variations.clone()
    };
    let mut variations: Vec<FontVariation> = inherited
        .into_iter()
        .filter(|entry| {
            let axis = String::from_utf16_lossy(&entry.axis.0);
            !tags.contains(&axis)
        })
        .collect();
    for tag in &tags {
        let value = settings
            .iter()
            .find(|(key, _)| key == tag)
            .map_or(0.0, |(_, value)| *value);
        variations.push(FontVariation {
            axis: JsString(units(tag)),
            value,
        });
    }
    let font_style = if input.style.is_some() || face.italic == slanted {
        Field::Value(Some(JsString(units(&face.style))))
    } else {
        Field::Value(None)
    };
    Ok(crate::e6::with_order(
        CharacterStyleOverride {
            font_family: Field::Value(JsString(units(&input.family))),
            font_weight: Field::Value(face.weight),
            italic: Field::Value(if input.style.is_some() {
                face.italic
            } else {
                slanted
            }),
            font_style,
            font_variations: Field::Value(variations),
            ..Default::default()
        },
        &[
            "fontFamily",
            "fontWeight",
            "italic",
            "fontStyle",
            "fontVariations",
        ],
    ))
}

fn bad_variation_tag(variations: Option<&[(String, f64)]>) -> Option<String> {
    variations
        .and_then(|list| list.iter().find(|(tag, _)| tag.encode_utf16().count() != 4))
        .map(|(tag, _)| format!("\"{tag}\" is not a four-letter OpenType axis tag"))
}

enum RequestedFont {
    Whole(FontNameInput),
    PerRange(FontNameInput),
}

fn requested_font(
    fonts: &FontManager,
    node: &SceneNode,
    touch_family: Option<String>,
    touch_style: Option<String>,
    touch_variations: Option<Vec<(String, f64)>>,
) -> RequestedFont {
    let length = node.text.value().map_or(0, |t| t.0.len());
    let current = if length > 0 {
        current_font(fonts, node, 0.0)
    } else {
        current_font(fonts, node, -1.0)
    };
    let family = touch_family.unwrap_or_else(|| current.family.clone());
    if touch_variations.is_some() && !js_truthy_string(&touch_style) && length > 0 {
        return RequestedFont::PerRange(FontNameInput {
            family,
            style: None,
            variations: touch_variations,
        });
    }
    let style = touch_style.unwrap_or_else(|| current.style.clone());
    RequestedFont::Whole(FontNameInput {
        family,
        style: Some(style),
        variations: touch_variations,
    })
}

fn whole_font_name(fonts: &FontManager, node: &SceneNode) -> Option<(String, String)> {
    let length = node.text.value().map_or(0, |t| t.0.len());
    if length == 0 {
        let current = current_font(fonts, node, -1.0);
        return Some((current.family, current.style));
    }
    let styles = crate::e6::character_styles(node, 0.0, length as f64);
    let first = font_name_value(fonts, node, &styles[0]);
    if styles
        .iter()
        .skip(1)
        .any(|style| !font_name_value(fonts, node, style).same(&first))
    {
        return None;
    }
    let family = first.get("family").js_string();
    let style = first.get("style").js_string();
    Some((family, style))
}

fn range_font(
    fonts: &FontManager,
    node: &SceneNode,
    start: f64,
    family: Option<String>,
    style: Option<String>,
    variations: Option<Vec<(String, f64)>>,
) -> FontNameInput {
    let length = node.text.value().map_or(0, |t| t.0.len());
    let current = if start < length as f64 {
        let current = current_font(fonts, node, start);
        Some((current.family, current.style))
    } else {
        whole_font_name(fonts, node)
    };
    let family = family
        .or_else(|| current.as_ref().map(|(family, _)| family.clone()))
        .unwrap_or_default();
    let style = if variations.is_some() {
        style
    } else {
        style.or_else(|| current.as_ref().map(|(_, style)| style.clone()))
    };
    let style = if variations.is_some() {
        style
    } else {
        Some(style.unwrap_or_else(|| "Regular".to_owned()))
    };
    FontNameInput {
        family,
        style,
        variations,
    }
}

pub(crate) fn assert_font_loaded(
    fonts: &FontManager,
    method: &str,
    node: &SceneNode,
    style: &CharacterStyleOverride,
) -> Result<(), String> {
    let (family, load_style) = text_font_face(node, style);
    if fonts.is_style_loaded(&family, &load_style) {
        return Ok(());
    }
    let name = node_text_style_name(fonts, node, style);
    Err(format!(
        "in {method}: Cannot use unloaded font \"{family} {name}\". Please call figma.loadFontAsync({{ family: \"{family}\", style: \"{name}\" }}) and await the returned promise first."
    ))
}

pub(crate) fn assert_text_fonts_loaded(
    fonts: &FontManager,
    method: &str,
    node: &SceneNode,
) -> Result<(), String> {
    let mut seen: Vec<(String, String)> = Vec::new();
    let default_style = CharacterStyleOverride::default();
    let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
    for style in std::iter::once(&default_style).chain(runs.iter().map(|run| &run.style)) {
        let face = face_of(fonts, node, style);
        let key = (face.family.clone(), face.load_style.clone());
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        if !fonts.is_style_loaded(&face.family, &face.load_style) {
            return Err(format!(
                "in {method}: Cannot write to node with unloaded font \"{} {}\". Please call figma.loadFontAsync({{ family: \"{}\", style: \"{}\" }}) and await the returned promise first.",
                face.family, face.name, face.family, face.name
            ));
        }
    }
    Ok(())
}

fn apply_style_change(
    host: &mut Host<'_>,
    node_id: &JsString,
    node: &SceneNode,
    patch: &CharacterStyleOverride,
) -> R<()> {
    let changes = crate::e6::style_fields(patch);
    let styled = crate::e6::text_style_changes(node, &changes);
    edit_text_patch(host, node_id, styled)
}

/// `set_font` (`tools/modify/text.ts:166`).
pub fn set_font(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let Some(node_id) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.fresh()?;
    let family = string_arg(input, "family");
    let style_arg = string_arg(input, "style");
    let size = args::num(input, "size");
    let variations = variations_arg(input, "variations");
    if let Some(bad) = bad_variation_tag(variations.as_deref()) {
        return Ok(obj(vec![("error", s(&bad))]));
    }
    let fonts_rc = font_manager(host.script)?;
    let Some(node) = host.g.node(&node_id).cloned() else {
        return Ok(not_found(&id));
    };
    let requested =
        if !js_truthy_string(&family) && !js_truthy_string(&style_arg) && variations.is_none() {
            None
        } else {
            Some(requested_font(
                &fonts_rc.borrow(),
                &node,
                family,
                style_arg,
                variations,
            ))
        };
    let outcome: Result<(), String> = (|| {
        if let Some(font) = &requested {
            match font {
                RequestedFont::Whole(input_font) => {
                    let node = host
                        .g
                        .node(&node_id)
                        .cloned()
                        .ok_or_else(|| "Node removed".to_owned())?;
                    let current = current_font(&fonts_rc.borrow(), &node, 0.0);
                    let patch = font_name_input_style(
                        &fonts_rc.borrow(),
                        "set_fontName",
                        input_font,
                        &current,
                    )?;
                    assert_font_loaded(&fonts_rc.borrow(), "set_fontName", &node, &patch)?;
                    apply_style_change(host, &node_id, &node, &patch)
                        .map_err(|error| strip_error(&error))?;
                }
                RequestedFont::PerRange(input_font) => {
                    let node = host
                        .g
                        .node(&node_id)
                        .cloned()
                        .ok_or_else(|| "Node removed".to_owned())?;
                    let length = node.text.value().map_or(0, |t| t.0.len()) as f64;
                    assert_text_range("setRangeFontName", &node, 0.0, length)?;
                    let current = current_font(&fonts_rc.borrow(), &node, 0.0);
                    let patch = font_name_input_style(
                        &fonts_rc.borrow(),
                        "setRangeFontName",
                        input_font,
                        &current,
                    )?;
                    assert_font_loaded(&fonts_rc.borrow(), "setRangeFontName", &node, &patch)?;
                    assert_text_fonts_loaded(&fonts_rc.borrow(), "setRangeFontName", &node)?;
                    apply_range_style(host, &node_id, 0.0, length, &patch)
                        .map_err(|error| strip_error(&error))?;
                }
            }
        }
        if let Some(size) = size {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    font_size: Field::Value(size),
                    ..Default::default()
                },
                &["fontSize"],
            );
            assert_text_fonts_loaded(&fonts_rc.borrow(), "set_fontSize", &node)?;
            apply_style_change(host, &node_id, &node, &patch)
                .map_err(|error| strip_error(&error))?;
        }
        Ok(())
    })();
    if let Err(message) = outcome {
        return Ok(obj(vec![("error", s(&message))]));
    }
    let node = host.g.node(&node_id).cloned();
    let font_name = match &node {
        Some(node) => {
            let fonts = fonts_rc.borrow();
            let length = node.text.value().map_or(0, |t| t.0.len());
            if length == 0 {
                font_name_value(&fonts, node, &crate::e6::node_style(node))
            } else {
                let styles = crate::e6::character_styles(node, 0.0, length as f64);
                let first = font_name_value(&fonts, node, &styles[0]);
                let mixed = styles
                    .iter()
                    .skip(1)
                    .any(|style| !font_name_value(&fonts, node, style).same(&first));
                if mixed { V::Mixed } else { first }
            }
        }
        None => V::Undef,
    };
    let font_size = match &node {
        Some(node) => {
            let length = node.text.value().map_or(0, |t| t.0.len());
            if length == 0 {
                let style = crate::e6::node_style(node);
                style.font_size.value().copied().map_or(V::Undef, V::Num)
            } else {
                let styles = crate::e6::character_styles(node, 0.0, length as f64);
                let first = styles[0].font_size.value().copied().unwrap_or(f64::NAN);
                if styles
                    .iter()
                    .skip(1)
                    .any(|style| style.font_size.value().copied() != Some(first))
                {
                    V::Mixed
                } else {
                    V::Num(first)
                }
            }
        }
        None => V::Undef,
    };
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("fontName", font_name),
        ("fontSize", font_size),
    ]))
}

/// `set_font_range` (`tools/modify/text.ts:272`).
pub fn set_font_range(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let node_id = match text_node_for(host, &id)? {
        Ok(node_id) => node_id,
        Err(error) => return Ok(error),
    };
    host.fresh()?;
    let start = args::num(input, "start").unwrap_or(f64::NAN);
    let end = args::num(input, "end").unwrap_or(f64::NAN);
    let family = string_arg(input, "family");
    let style_arg = string_arg(input, "style");
    let size = args::num(input, "size");
    let variations = variations_arg(input, "variations");
    let features_present = args::raw(input, "font_features").is_some();
    let color = string_arg(input, "color");
    let hyperlink_arg = args::raw(input, "hyperlink").is_some();
    // `badVariationTag` before `badFeatureEntry` before `rangeEdit` (`tools/modify/text.ts:302`).
    if let Some(bad) = bad_variation_tag(variations.as_deref()) {
        return Ok(obj(vec![("error", s(&bad))]));
    }
    let font_features = match super::text::parse_font_features(args::raw(input, "font_features")) {
        Ok(features) => features,
        Err(error) => return Ok(obj(vec![("error", s(&error))])),
    };
    if !js_truthy_string(&family)
        && size.is_none()
        && !js_truthy_string(&style_arg)
        && variations.is_none()
        && !features_present
        && !js_truthy_string(&color)
        && !hyperlink_arg
    {
        return Ok(obj(vec![(
            "error",
            s(
                "set_font_range needs at least one of family, size, style, variations, font_features, color, or hyperlink",
            ),
        )]));
    }
    let requested_link = match super::text::requested_hyperlink(args::raw(input, "hyperlink")) {
        super::text::RequestedLink::Error(error) => {
            return Ok(obj(vec![("error", s(&error))]));
        }
        super::text::RequestedLink::Link(link) => Some(link),
        super::text::RequestedLink::None => None,
    };
    let parsed_color = match args::raw(input, "color") {
        Some(raw) => {
            let profile = text_str(&host.g.document_color_space.0);
            let resolved = core_tool_color::tool_color(raw, Some(profile))
                .map_err(|error| format!("Error: {error}"))?;
            if matches!(&resolved, JsValue::Object(o) if o.contains_key("error")) {
                return Ok(value::decode(&js_value::to_json(&resolved), false));
            }
            Some(value::order_color_object(value::decode(
                &js_value::to_json(&resolved),
                false,
            )))
        }
        None => None,
    };
    let Some(node) = host.g.node(&node_id).cloned() else {
        return Ok(not_found(&id));
    };
    let text_units = node.text.value().map_or_else(Vec::new, |t| t.0.clone());
    if let Some(error) = text_range_error(&text_units, start, end) {
        return Ok(obj(vec![("error", s(&error))]));
    }
    let fonts_rc = font_manager(host.script)?;
    let outcome: Result<(), String> = (|| {
        if let Some(size) = size.filter(|value| *value != 0.0) {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeFontSize", &node, start, end)?;
            assert_node_text_fonts(host.script, "setRangeFontSize", &node)?;
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    font_size: Field::Value(size),
                    ..Default::default()
                },
                &["fontSize"],
            );
            apply_range_style(host, &node_id, start, end, &patch)
                .map_err(|error| strip_error(&error))?;
        }
        if js_truthy_string(&family) || js_truthy_string(&style_arg) || variations.is_some() {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeFontName", &node, start, end)?;
            let fonts = fonts_rc.borrow();
            let input_font = range_font(
                &fonts,
                &node,
                start,
                family.clone(),
                style_arg.clone(),
                variations.clone(),
            );
            let current = current_font(&fonts, &node, start);
            let patch = font_name_input_style(&fonts, "setRangeFontName", &input_font, &current)?;
            assert_font_loaded(&fonts, "setRangeFontName", &node, &patch)?;
            assert_text_fonts_loaded(&fonts, "setRangeFontName", &node)?;
            drop(fonts);
            apply_range_style(host, &node_id, start, end, &patch)
                .map_err(|error| strip_error(&error))?;
        }
        if let Some(color_v) = parsed_color {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeFills", &node, start, end)?;
            let r = match color_v.get("r") {
                V::Num(n) => n,
                _ => 0.0,
            };
            let g = match color_v.get("g") {
                V::Num(n) => n,
                _ => 0.0,
            };
            let b = match color_v.get("b") {
                V::Num(n) => n,
                _ => 0.0,
            };
            let a = match color_v.get("a") {
                V::Num(n) => n,
                _ => 1.0,
            };
            let fill = obj(vec![
                ("type", s("SOLID")),
                ("visible", V::Bool(true)),
                ("opacity", V::Num(a)),
                (
                    "color",
                    obj(vec![
                        ("r", V::Num(r)),
                        ("g", V::Num(g)),
                        ("b", V::Num(b)),
                        ("a", V::Num(1.0)),
                    ]),
                ),
            ]);
            let patch = value::to_patch(&obj(vec![("fills", V::Arr(vec![fill]))]))?;
            let mut style = CharacterStyleOverride::default();
            for field in patch.0 {
                if let NodeField::Fills(Slot::Value(fills)) = field {
                    style.fills = Field::Value(fills);
                }
            }
            let style = crate::e6::with_order(style, &["fills"]);
            apply_range_style(host, &node_id, start, end, &style)
                .map_err(|error| strip_error(&error))?;
        }
        if let Some(link) = &requested_link {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeHyperlink", &node, start, end)?;
            let style = crate::e6::with_order(
                CharacterStyleOverride {
                    hyperlink: Field::Value(link.clone()),
                    ..Default::default()
                },
                &["hyperlink"],
            );
            apply_range_style(host, &node_id, start, end, &style)
                .map_err(|error| strip_error(&error))?;
        }
        if let Some(features) = &font_features {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeFontFeatures", &node, start, end)?;
            let first = crate::e6::character_styles(&node, start, start + 1.0)
                .into_iter()
                .next()
                .unwrap_or_else(|| crate::e6::node_style(&node));
            let mut merged: Vec<(String, bool)> = Vec::new();
            if let Field::Value(existing) = &first.font_features {
                for feature in existing {
                    merged.push((text_str(&feature.tag.0), feature.enabled));
                }
            }
            for (tag, enabled) in features {
                let upper = tag.to_uppercase();
                match merged.iter_mut().find(|(key, _)| *key == upper) {
                    Some(slot) => slot.1 = *enabled,
                    None => merged.push((upper, *enabled)),
                }
            }
            let next: Vec<FontFeature> = merged
                .into_iter()
                .map(|(tag, enabled)| FontFeature {
                    tag: JsString(units(&tag)),
                    enabled,
                    key_order: scene_graph::types::KeyOrder(vec!["tag", "enabled"]),
                })
                .collect();
            let style_patch = crate::e6::with_order(
                CharacterStyleOverride {
                    font_features: Field::Value(next),
                    ..Default::default()
                },
                &["fontFeatures"],
            );
            let runs = crate::e6::style_runs_with_patch(&node, start, end, &style_patch);
            let patch = NodePatch(vec![NodeField::Styleruns(Slot::Value(runs))]);
            pairdraw_edit(host, &node_id, patch).map_err(|error| strip_error(&error))?;
        }
        Ok(())
    })();
    if let Err(message) = outcome {
        return Ok(obj(vec![("error", s(&message))]));
    }
    let mut fields = vec![
        ("id", V::Str(id.0)),
        (
            "range",
            obj(vec![("start", V::Num(start)), ("end", V::Num(end))]),
        ),
    ];
    if let Some(link) = &requested_link {
        let value = match link {
            Some(target) => V::Str(target.value.0.clone()),
            None => V::Null,
        };
        fields.push(("hyperlink", value));
    }
    Ok(obj(fields))
}

/// `set_text_range_style` (`tools/modify/text.ts:333`).
pub fn set_text_range_style(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = JsString(args::text(input, "id").unwrap_or_default());
    let node_id = match text_node_for(host, &id)? {
        Ok(node_id) => node_id,
        Err(error) => return Ok(error),
    };
    host.fresh()?;
    let start = args::num(input, "start").unwrap_or(f64::NAN);
    let end = args::num(input, "end").unwrap_or(f64::NAN);
    let line_height = args::num(input, "line_height");
    let letter_spacing = args::num(input, "letter_spacing");
    let text_case = string_arg(input, "text_case");
    let text_decoration = string_arg(input, "text_decoration");
    let mut updated: Vec<V> = Vec::new();
    if line_height.is_some() {
        updated.push(s("lineHeight"));
    }
    if letter_spacing.is_some() {
        updated.push(s("letterSpacing"));
    }
    if text_case.is_some() {
        updated.push(s("textCase"));
    }
    if text_decoration.is_some() {
        updated.push(s("textDecoration"));
    }
    if updated.is_empty() {
        return Ok(obj(vec![(
            "error",
            s(
                "set_text_range_style needs at least one of line_height, letter_spacing, text_case, or text_decoration",
            ),
        )]));
    }
    let Some(node) = host.g.node(&node_id).cloned() else {
        return Ok(not_found(&id));
    };
    let text_units = node.text.value().map_or_else(Vec::new, |t| t.0.clone());
    if let Some(error) = text_range_error(&text_units, start, end) {
        return Ok(obj(vec![("error", s(&error))]));
    }
    let outcome: Result<(), String> = (|| {
        if let Some(value) = line_height {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeLineHeight", &node, start, end)?;
            assert_node_text_fonts(host.script, "setRangeLineHeight", &node)?;
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    line_height: Field::Value(Some(TextLength {
                        unit: TextLengthUnit::Pixels,
                        value,
                    })),
                    text_length_orders: scene_graph::types::TextLengthOrders {
                        line_height: scene_graph::types::KeyOrder(vec!["unit", "value"]),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                &["lineHeight"],
            );
            apply_range_style(host, &node_id, start, end, &patch)
                .map_err(|error| strip_error(&error))?;
        }
        if let Some(value) = letter_spacing {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeLetterSpacing", &node, start, end)?;
            assert_node_text_fonts(host.script, "setRangeLetterSpacing", &node)?;
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    letter_spacing: Field::Value(TextLength {
                        unit: TextLengthUnit::Pixels,
                        value,
                    }),
                    text_length_orders: scene_graph::types::TextLengthOrders {
                        letter_spacing: scene_graph::types::KeyOrder(vec!["unit", "value"]),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                &["letterSpacing"],
            );
            apply_range_style(host, &node_id, start, end, &patch)
                .map_err(|error| strip_error(&error))?;
        }
        if let Some(case) = &text_case {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeTextCase", &node, start, end)?;
            let parsed = TextCase::from_units(&units(case)).ok_or_else(|| {
                format!(
                    "in setRangeTextCase: Property \"value\" failed validation: Invalid enum value. Expected 'ORIGINAL' | 'UPPER' | 'LOWER' | 'TITLE' | 'SMALL_CAPS' | 'SMALL_CAPS_FORCED', received '{case}'"
                )
            })?;
            assert_node_text_fonts(host.script, "setRangeTextCase", &node)?;
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    text_case: Field::Value(parsed),
                    ..Default::default()
                },
                &["textCase"],
            );
            apply_range_style(host, &node_id, start, end, &patch)
                .map_err(|error| strip_error(&error))?;
        }
        if let Some(decoration) = &text_decoration {
            let node = host
                .g
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "Node removed".to_owned())?;
            assert_text_range("setRangeTextDecoration", &node, start, end)?;
            let parsed = TextDecoration::from_units(&units(decoration)).ok_or_else(|| {
                format!(
                    "in setRangeTextDecoration: Property \"value\" failed validation: Invalid enum value. Expected 'NONE' | 'UNDERLINE' | 'STRIKETHROUGH', received '{decoration}'"
                )
            })?;
            assert_node_text_fonts(host.script, "setRangeTextDecoration", &node)?;
            let patch = crate::e6::with_order(
                CharacterStyleOverride {
                    text_decoration: Field::Value(parsed),
                    ..Default::default()
                },
                &["textDecoration"],
            );
            apply_range_style(host, &node_id, start, end, &patch)
                .map_err(|error| strip_error(&error))?;
        }
        Ok(())
    })();
    if let Err(message) = outcome {
        return Ok(obj(vec![("error", s(&message))]));
    }
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        (
            "range",
            obj(vec![("start", V::Num(start)), ("end", V::Num(end))]),
        ),
        ("updated", V::Arr(updated)),
    ]))
}

struct FaceFields {
    family: String,
    weight: f64,
    italic: bool,
    style_name: String,
}

fn face_fields(fonts: &FontManager, target: &(String, String)) -> FaceFields {
    let resolved = fonts.face_for_style(&target.0, &target.1, None);
    FaceFields {
        family: target.0.clone(),
        weight: resolved.weight,
        italic: resolved.italic,
        style_name: resolved.style,
    }
}

fn face_fields_patch(fields: &FaceFields) -> Vec<(Vec<u16>, V)> {
    vec![
        (units("fontFamily"), V::Str(units(&fields.family))),
        (units("fontWeight"), V::Num(fields.weight)),
        (units("italic"), V::Bool(fields.italic)),
        (units("fontStyle"), V::Str(units(&fields.style_name))),
    ]
}

fn apply_face_fields(fields: &FaceFields, style: &mut CharacterStyleOverride) {
    style.font_family = Field::Value(JsString(units(&fields.family)));
    style.font_weight = Field::Value(fields.weight);
    style.italic = Field::Value(fields.italic);
    style.font_style = Field::Value(Some(JsString(units(&fields.style_name))));
}

fn has_face_override(style: &CharacterStyleOverride) -> bool {
    matches!(style.font_family, Field::Value(_))
        || matches!(style.font_weight, Field::Value(_))
        || matches!(style.italic, Field::Value(_))
        || matches!(style.font_style, Field::Value(_))
}

fn fields_patch(fields: &[(Vec<u16>, V)]) -> R<NodePatch> {
    value::to_patch(&V::Obj(fields.to_vec()))
}

struct ReplacedRuns {
    runs: Vec<StyleRun>,
    changed: usize,
    updated: bool,
}

fn replaced_runs(
    fonts: &FontManager,
    node: &SceneNode,
    targets: &[(String, (String, String))],
    own_patch: Option<&FaceFields>,
) -> R<ReplacedRuns> {
    let mut changed = 0usize;
    let mut updated = false;
    let mut next_node = node.clone();
    if let Some(fields) = own_patch {
        let patch = fields_patch(&face_fields_patch(fields))?;
        fields::assign(&mut next_node, &patch);
    }
    let mut runs_out: Vec<StyleRun> = Vec::new();
    for run in node.style_runs.value().map_or(&[][..], Vec::as_slice) {
        let face = face_of(fonts, node, &run.style);
        let to = targets
            .iter()
            .find(|(key, _)| *key == face_key(&face.family, &face.name))
            .map(|(_, target)| target);
        if let Some(target) = to {
            if own_patch.is_some() && !has_face_override(&run.style) {
                runs_out.push(run.clone());
                continue;
            }
            changed += 1;
            updated = true;
            let fields = face_fields(fonts, target);
            let mut style = run.style.clone();
            apply_face_fields(&fields, &mut style);
            runs_out.push(StyleRun {
                start: run.start,
                length: run.length,
                style,
            });
            continue;
        }
        if own_patch.is_none() {
            runs_out.push(run.clone());
            continue;
        }
        let after = face_of(fonts, &next_node, &run.style);
        if face_key(&after.family, &after.name) == face_key(&face.family, &face.name)
            && after.load_style == face.load_style
        {
            runs_out.push(run.clone());
            continue;
        }
        updated = true;
        let (orig_family, _) = text_font_face(node, &run.style);
        let weight = match run.style.font_weight {
            Field::Value(weight) => weight,
            _ => match node.font_weight {
                Field::Value(weight) if weight != 0.0 && !weight.is_nan() => weight,
                _ => 400.0,
            },
        };
        let italic = match run.style.italic {
            Field::Value(italic) => italic,
            _ => node.italic.value().copied().unwrap_or(false),
        };
        let mut style = run.style.clone();
        style.font_family = Field::Value(JsString(units(&orig_family)));
        style.font_weight = Field::Value(weight);
        style.italic = Field::Value(italic);
        style.font_style = Field::Value(Some(JsString(units(&face.name))));
        runs_out.push(StyleRun {
            start: run.start,
            length: run.length,
            style,
        });
    }
    Ok(ReplacedRuns {
        runs: runs_out,
        changed,
        updated,
    })
}

/// `replace_fonts` (`tools/modify/fonts.ts:16`).
pub fn replace_fonts(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let replacements = parse_replacements(args::raw(input, "replacements"));
    let mut targets: Vec<(String, (String, String))> = Vec::new();
    for (from, to) in replacements {
        let key = face_key(&from.0, &from.1);
        if targets.iter().any(|(existing, _)| *existing == key) {
            return Err(format!(
                "Error: Font \"{} {}\" is replaced twice",
                from.0, from.1
            ));
        }
        targets.push((key, to));
    }
    let fonts_rc = font_manager(host.script)?;
    let fonts = fonts_rc.borrow();
    let node_ids: Vec<JsString> = host
        .g
        .nodes()
        .filter_map(|node| node.id.value().cloned())
        .collect();
    let mut layer_ids: Vec<JsString> = Vec::new();
    let mut runs = 0usize;
    let mut styles = 0usize;
    for node_id in &node_ids {
        // TS iterates `graph.getAllNodes()` live and mutates each node in place, so a shared
        // TEXT style's new face is what the same node's layer edit reads (`replace-fonts.ts:184`).
        let Some(mut node) = host.g.node(node_id).cloned() else {
            continue;
        };
        let default_style = CharacterStyleOverride::default();
        let shared_text = matches!(
            node.shared_style_type.value(),
            Some(Some(scene_graph::types::SharedStyleType::Text))
        );
        if shared_text {
            let face = face_of(&fonts, &node, &default_style);
            if let Some((_, target)) = targets
                .iter()
                .find(|(key, _)| *key == face_key(&face.family, &face.name))
            {
                let patch = fields_patch(&face_fields_patch(&face_fields(&fonts, target)))?;
                host.g.update_node(node_id, patch)?;
                styles += 1;
                if let Some(updated) = host.g.node(node_id) {
                    node = updated.clone();
                }
            }
            if node.internal_only.value() == Some(&true) {
                continue;
            }
        }
        if kind(&node) != "TEXT" {
            continue;
        }
        let own_face = face_of(&fonts, &node, &default_style);
        let own_target = targets
            .iter()
            .find(|(key, _)| *key == face_key(&own_face.family, &own_face.name))
            .map(|(_, target)| face_fields(&fonts, target));
        let next = replaced_runs(&fonts, &node, &targets, own_target.as_ref())?;
        if own_target.is_some() || next.updated {
            let mut patch_fields: Vec<(Vec<u16>, V)> = Vec::new();
            if let Some(fields) = &own_target {
                patch_fields.extend(face_fields_patch(fields));
            }
            if next.updated {
                let patch = NodePatch(vec![NodeField::Styleruns(Slot::Value(next.runs.clone()))]);
                let V::Obj(fields) = value::from_patch(&patch) else {
                    return Err("Error: styleRuns patch".to_owned());
                };
                patch_fields.extend(fields);
            }
            let patch = fields_patch(&patch_fields)?;
            host.g.update_node(node_id, patch)?;
            if own_target.is_some() || next.changed > 0 {
                layer_ids.push(node_id.clone());
            }
            runs += next.changed;
        }
    }
    Ok(obj(vec![
        ("layers", V::Num(layer_ids.len() as f64)),
        ("runs", V::Num(runs as f64)),
        ("styles", V::Num(styles as f64)),
    ]))
}

fn js_member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(map) => map.get(key),
        _ => None,
    }
}

fn parse_replacements(raw: Option<&JsValue>) -> Vec<((String, String), (String, String))> {
    let mut out = Vec::new();
    let Some(JsValue::Array(items)) = raw else {
        return out;
    };
    let face = |value: &JsValue| -> (String, String) {
        let family = match js_member(value, "family") {
            Some(JsValue::String(units)) => text_str(units),
            _ => String::new(),
        };
        let style = match js_member(value, "style") {
            Some(JsValue::String(units)) => text_str(units),
            _ => String::new(),
        };
        (family, style)
    };
    for item in items {
        let from = match js_member(item, "from") {
            Some(from) => face(from),
            None => (String::new(), String::new()),
        };
        let to = match js_member(item, "to") {
            Some(to) => face(to),
            None => (String::new(), String::new()),
        };
        out.push((from, to));
    }
    out
}

/// `tool.loadFonts(figma, args)` (`tools/schema.ts:115`) before a tool runs.
pub fn load_tool_fonts(
    script: &mut sg_script::Script,
    g: &mut Graph,
    name: &str,
    input: &JsValue,
) -> R<()> {
    let fonts = font_manager(script)?;
    let id = args::text(input, "id").map(JsString);
    let node = id.as_ref().and_then(|id| g.node(id).cloned());
    match name {
        "set_text" | "set_text_properties" | "set_text_resize" | "set_text_range_style" => {
            let Some(node) = node else { return Ok(()) };
            let faces: Vec<(String, Option<String>)> = collect_node_font_faces(&node)
                .into_iter()
                .map(|(family, style)| (family, Some(style)))
                .collect();
            load_faces(script, &fonts, &faces)
        }
        "create_connector" => {
            // TS `createConnectorTool.fonts`: a label loads the connector label face.
            if args::text(input, "label").is_some_and(|label| !label.is_empty()) {
                let family = scene_graph::scene::extra::CONNECTOR_LABEL_FONT_FAMILY.to_owned();
                let style = super::font_state::face_style_key(
                    scene_graph::scene::extra::CONNECTOR_LABEL_FONT_WEIGHT,
                    false,
                    None,
                );
                load_faces(script, &fonts, &[(family, Some(style))])
            } else {
                Ok(())
            }
        }
        "set_font" => {
            let Some(node) = node else { return Ok(()) };
            let family = string_arg(input, "family");
            let style = string_arg(input, "style");
            let variations = variations_arg(input, "variations");
            let mut faces: Vec<(String, Option<String>)> = Vec::new();
            if js_truthy_string(&family) || js_truthy_string(&style) || variations.is_some() {
                match requested_font(&fonts.borrow(), &node, family, style, variations) {
                    RequestedFont::Whole(font) => {
                        faces.push((font.family, font.style));
                    }
                    RequestedFont::PerRange(font) => {
                        faces.push((font.family, None));
                        faces.extend(
                            collect_node_font_faces(&node)
                                .into_iter()
                                .map(|(family, style)| (family, Some(style))),
                        );
                    }
                }
            } else {
                faces.extend(
                    collect_node_font_faces(&node)
                        .into_iter()
                        .map(|(family, style)| (family, Some(style))),
                );
            }
            load_faces(script, &fonts, &faces)
        }
        "set_font_range" => {
            let Some(node) = node else { return Ok(()) };
            let start = args::num(input, "start").unwrap_or(0.0);
            let family = string_arg(input, "family");
            let style = string_arg(input, "style");
            let variations = variations_arg(input, "variations");
            let has_font =
                js_truthy_string(&family) || js_truthy_string(&style) || variations.is_some();
            let lays_out = has_font
                || args::num(input, "size").is_some()
                || args::raw(input, "font_features").is_some();
            let mut faces: Vec<(String, Option<String>)> = Vec::new();
            if has_font {
                let font = range_font(&fonts.borrow(), &node, start, family, style, variations);
                faces.push((font.family, font.style));
            }
            if lays_out {
                faces.extend(
                    collect_node_font_faces(&node)
                        .into_iter()
                        .map(|(family, style)| (family, Some(style))),
                );
            }
            load_faces(script, &fonts, &faces)
        }
        "batch_update" => {
            // TS `batchUpdate.fonts`: every operation whose props sets `auto_resize` loads the
            // fonts of the text it resizes. Wrong operations answer in `execute`, so no load.
            let operations = args::raw(input, "operations")
                .cloned()
                .unwrap_or(JsValue::Undefined);
            let Ok(ops) = super::modify::parse_operations(&operations) else {
                return Ok(());
            };
            let mut faces: Vec<(String, Option<String>)> = Vec::new();
            for (id, props) in ops {
                let resizes = matches!(
                    &props,
                    JsValue::Object(map)
                        if !matches!(map.get("auto_resize"), None | Some(JsValue::Undefined))
                );
                if !resizes {
                    continue;
                }
                if let Some(node) = g.node(&id) {
                    faces.extend(
                        collect_node_font_faces(node)
                            .into_iter()
                            .map(|(family, style)| (family, Some(style))),
                    );
                }
            }
            load_faces(script, &fonts, &faces)
        }
        _ => Ok(()),
    }
}
