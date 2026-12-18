//! Text serialization for `sceneNodeToKiwi`.
//! Ports `serializeTextProps`, `export/text.ts`, `text/data-export.ts`, `text/lines.ts`,
//! `text/run-references.ts`, `text/values.ts`, `font/features.ts`, `font/style.ts`,
//! `font/variations.ts`, and `derived-text/build.ts` (saved glyphs path).

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::plugin_data::{fields as pd_fields, with_plugin_data};
use scene_graph::types::{
    CharacterStyleOverride, CharacterStyleOverrideVariableBindingScalesEntry, DerivedTextGlyph,
    Field, FontFeature, FontVariation, HyperlinkTargetType, JsString, LeadingTrim, SceneNode,
    SceneNodeTextTruncation, Slot, TextBoundVariablesEntry, TextCase, TextDecoration,
    TextDecorationStyle, TextLength, TextLengthUnit, TextListType, TextParagraphStyle,
};

use crate::export::context::{
    SceneNodeToKiwiContext, UNSET_GUID, bytes_to_hex, exported_style_reference, fill_to_kiwi_paint,
};
use crate::guid::string_to_guid;
use crate::source_metadata::effective_figma_raw_node_fields;
use crate::variable_bindings::text_run_variable_entries;

const BOOLEAN_FEATURES: [(&str, &str); 6] = [
    ("LIGA", "fontVariantCommonLigatures"),
    ("CALT", "fontVariantContextualLigatures"),
    ("DLIG", "fontVariantDiscretionaryLigatures"),
    ("HLIG", "fontVariantHistoricalLigatures"),
    ("ORDN", "fontVariantOrdinal"),
    ("ZERO", "fontVariantSlashedZero"),
];

const ENUM_FEATURE_EXPORT: [(&str, &str, &str); 12] = [
    ("LNUM", "fontVariantNumericFigure", "LINING"),
    ("ONUM", "fontVariantNumericFigure", "OLDSTYLE"),
    ("PNUM", "fontVariantNumericSpacing", "PROPORTIONAL"),
    ("TNUM", "fontVariantNumericSpacing", "TABULAR"),
    ("FRAC", "fontVariantNumericFraction", "DIAGONAL"),
    ("AFRC", "fontVariantNumericFraction", "STACKED"),
    ("SMCP", "fontVariantCaps", "SMALL"),
    ("PCAP", "fontVariantCaps", "PETITE"),
    ("C2SC", "fontVariantCaps", "ALL_SMALL"),
    ("C2PC", "fontVariantCaps", "ALL_PETITE"),
    ("UNIC", "fontVariantCaps", "UNICASE"),
    ("TITL", "fontVariantCaps", "TITLING"),
];

const OT_FEATURE_TAGS: &str = "PCAP C2PC CASE CPSP TITL UNIC ZERO SINF ORDN AFRC DNOM NUMR LIGA \
CLIG DLIG HLIG RLIG AALT CALT RCLT SALT RVRN VERT SWSH CSWH NALT CCMP STCH HIST SIZE ORNM ITAL \
RAND DTLS FLAC MGRK SSTY KERN FWID HWID HALT TWID QWID PWID JUST LFBD OPBD RTBD PALT PKNA LTRA \
LTRM RTLA RTLM ABRV ABVM ABVS VALT VHAL BLWF BLWM BLWS AKHN CJCT CFAR CPCT CURS DIST EXPT FALT \
FINA FIN2 FIN3 HALF HALN HKNA HNGL HOJO INIT ISOL JP78 JP83 JP90 JP04 LJMO LOCL MARK MEDI MED2 \
MKMK NLCK NUKT PREF PRES VPAL PSTF PSTS RKRF RPHF RUBY SMPL TJMO TNAM TRAD VATU VJMO VKNA VKRN \
VRTR VRT2";

fn is_ot_feature_tag(tag: &str) -> bool {
    if OT_FEATURE_TAGS.split(' ').any(|t| t == tag) {
        return true;
    }
    let b = tag.as_bytes();
    if b.len() == 4 && b[2].is_ascii_digit() && b[3].is_ascii_digit() {
        let num = (b[2] - b'0') * 10 + (b[3] - b'0');
        if b[0] == b'S' && b[1] == b'S' && (1..=20).contains(&num) {
            return true;
        }
        if b[0] == b'C' && b[1] == b'V' && (1..=99).contains(&num) {
            return true;
        }
    }
    false
}

pub fn apply_font_features_to_kiwi(target: &mut JsObject, features: &[FontFeature]) {
    let mut toggled_on: Vec<JsValue> = Vec::new();
    let mut toggled_off: Vec<JsValue> = Vec::new();
    for feat in features {
        let tag = feat.tag.to_string().to_ascii_uppercase();
        if let Some(&(_, field)) = BOOLEAN_FEATURES.iter().find(|(t, _)| *t == tag) {
            target.insert(field, JsValue::Bool(feat.enabled));
        } else if feat.enabled
            && let Some(&(_, field, val)) = ENUM_FEATURE_EXPORT.iter().find(|(t, _, _)| *t == tag)
        {
            target.insert(field, JsValue::string(val));
        } else if is_ot_feature_tag(&tag) {
            if feat.enabled {
                toggled_on.push(JsValue::string(&tag));
            } else {
                toggled_off.push(JsValue::string(&tag));
            }
        }
    }
    if !toggled_on.is_empty() {
        target.insert("toggledOnOTFeatures", JsValue::Array(toggled_on));
    }
    if !toggled_off.is_empty() {
        target.insert("toggledOffOTFeatures", JsValue::Array(toggled_off));
    }
}

pub fn string_to_figma_axis_tag(axis: &str) -> Option<f64> {
    let bytes = axis.as_bytes();
    if bytes.len() != 4 || !bytes.iter().all(|b| (0x20..=0x7e).contains(b)) {
        return None;
    }
    let word = ((u32::from(bytes[0]) << 24)
        | (u32::from(bytes[1]) << 16)
        | (u32::from(bytes[2]) << 8)
        | u32::from(bytes[3])) as i32;
    Some(f64::from(word))
}

pub fn font_variation_to_kiwi(v: &FontVariation) -> JsObject {
    let mut obj = JsObject::new();
    let axis = v.axis.to_string();
    if let Some(tag) = string_to_figma_axis_tag(&axis) {
        obj.insert("axisTag", JsValue::Number(tag));
    }
    obj.insert("axisName", JsValue::String(v.axis.0.clone()));
    obj.insert("value", JsValue::Number(v.value));
    obj
}

pub fn figma_line_height(lh: Option<&TextLength>) -> JsObject {
    let mut obj = JsObject::new();
    match lh {
        None => {
            obj.insert("value", JsValue::Number(100.0));
            obj.insert("units", JsValue::string("PERCENT"));
        }
        Some(l) if l.unit == TextLengthUnit::Pixels => {
            obj.insert("value", JsValue::Number(l.value));
            obj.insert("units", JsValue::string("PIXELS"));
        }
        Some(l) => {
            obj.insert("value", JsValue::Number(l.value / 100.0));
            obj.insert("units", JsValue::string("RAW"));
        }
    }
    obj
}

pub fn figma_letter_spacing(ls: &TextLength) -> JsObject {
    let mut obj = JsObject::new();
    obj.insert("value", JsValue::Number(ls.value));
    obj.insert("units", JsValue::string(ls.unit.as_str()));
    obj
}

/// `figmaStyleName(node, style, standardStyleNamer)` (`font/style.ts`): the face name the
/// characters with `style` are saved under (`None` is the node's own text).
pub fn figma_style_name(node: &SceneNode, style: Option<&CharacterStyleOverride>) -> String {
    let weight = style
        .and_then(|s| s.font_weight.value().copied())
        .or_else(|| node.font_weight.value().copied())
        .unwrap_or(400.0);
    let italic = style
        .and_then(|s| s.italic.value().copied())
        .or_else(|| node.italic.value().copied())
        .unwrap_or(false);
    let node_style = node.font_style.value().and_then(|fs| fs.as_ref());
    // `rangeFontStyle`: the style's own face, none where it sets another face without one,
    // else the node's.
    let own: Option<&JsString> = match style {
        None => node_style,
        Some(s) => match s.font_style.value() {
            Some(face) => face.as_ref(),
            None if s.font_family.value().is_some()
                || s.font_weight.value().is_some()
                || s.italic.value().is_some() =>
            {
                None
            }
            None => node_style,
        },
    };
    let name = own.map_or_else(
        || sg_font_style::standard_style_name(weight, italic),
        ToString::to_string,
    );
    let family = style
        .and_then(|s| s.font_family.value())
        .or_else(|| node.font_family.value())
        .map_or_else(String::new, ToString::to_string);
    if sg_font_style::normalize_font_family(&family) == "Inter" {
        let spaced = match name.as_str() {
            "ExtraLight" => Some("Extra Light"),
            "ExtraLight Italic" => Some("Extra Light Italic"),
            "SemiBold" => Some("Semi Bold"),
            "SemiBold Italic" => Some("Semi Bold Italic"),
            "ExtraBold" => Some("Extra Bold"),
            "ExtraBold Italic" => Some("Extra Bold Italic"),
            _ => None,
        };
        if let Some(spaced) = spaced {
            return spaced.to_string();
        }
    }
    name
}

fn text_paragraph_ranges(text: &[u16]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0usize;
    for (i, &u) in text.iter().enumerate() {
        if u == 0x0a {
            ranges.push((start, i));
            start = i + 1;
        }
    }
    ranges.push((start, text.len()));
    ranges
}

fn paragraph_style_at(styles: &[TextParagraphStyle], index: usize) -> TextParagraphStyle {
    styles.get(index).cloned().unwrap_or(TextParagraphStyle {
        indentation: 0.0,
        list_spacing: scene_graph::types::Field::Absent,
        list_type: TextListType::None,
        paragraph_indent: scene_graph::types::Field::Absent,
        paragraph_spacing: scene_graph::types::Field::Absent,
    })
}

fn list_start_paragraphs(text: &[u16], styles: &[TextParagraphStyle]) -> HashSet<usize> {
    let ranges = text_paragraph_ranges(text);
    let mut starts = HashSet::new();
    let mut prev_list_type = TextListType::None;
    let mut prev_indent = 0.0;
    for (idx, _) in ranges.iter().enumerate() {
        let style = paragraph_style_at(styles, idx);
        if style.list_type == TextListType::None {
            prev_list_type = TextListType::None;
            prev_indent = 0.0;
            continue;
        }
        let indent = style.indentation.clamp(1.0, 5.0);
        if prev_list_type == TextListType::None
            || style.list_type != prev_list_type
            || indent > prev_indent
        {
            starts.insert(idx);
        }
        prev_list_type = style.list_type;
        prev_indent = indent;
    }
    starts
}

fn export_text_lines(node: &SceneNode, first_style_id: usize) -> (Vec<JsValue>, Vec<JsObject>) {
    let text = node.text.value().map_or(&[][..], |t| t.0.as_slice());
    let styles = node.text_paragraphs.value().map_or(&[][..], Vec::as_slice);
    let dir = node
        .text_direction
        .value()
        .copied()
        .map_or("AUTO", |d| d.as_str());
    let starts = list_start_paragraphs(text, styles);
    let mut overrides: Vec<JsObject> = Vec::new();
    let mut ids: HashMap<JsString, usize> = HashMap::new();
    let ranges = text_paragraph_ranges(text);
    let mut lines = Vec::with_capacity(ranges.len());

    for (paragraph, _) in ranges.iter().enumerate() {
        let style = paragraph_style_at(styles, paragraph);
        let mut fields = JsObject::new();
        if let Some(v) = style.list_spacing.value().copied() {
            fields.insert("listSpacing", JsValue::Number(v));
        }
        if let Some(v) = style.paragraph_spacing.value().copied() {
            fields.insert("paragraphSpacing", JsValue::Number(v));
        }
        if let Some(v) = style.paragraph_indent.value().copied() {
            fields.insert("paragraphIndent", JsValue::Number(v));
        }
        let style_id = if fields.is_empty() {
            0
        } else {
            let key = crate::export::context::js_stringify(&JsValue::Object(fields.clone()));
            if let Some(&id) = ids.get(&key) {
                id
            } else {
                let id = first_style_id + overrides.len();
                ids.insert(key, id);
                let mut entry = JsObject::new();
                entry.insert("styleID", JsValue::Number(id as f64));
                for (k, v) in fields.iter() {
                    entry.insert(k, v.clone());
                }
                overrides.push(entry);
                id
            }
        };
        let line_type = match style.list_type {
            TextListType::None => "PLAIN",
            TextListType::Ordered => "ORDERED_LIST",
            TextListType::Unordered => "UNORDERED_LIST",
        };
        let mut line = JsObject::new();
        line.insert("lineType", JsValue::string(line_type));
        line.insert("styleId", JsValue::Number(style_id as f64));
        line.insert("indentationLevel", JsValue::Number(style.indentation));
        line.insert("sourceDirectionality", JsValue::string(dir));
        line.insert("listStartOffset", JsValue::Number(0.0));
        line.insert(
            "isFirstLineOfList",
            JsValue::Bool(starts.contains(&paragraph)),
        );
        lines.push(JsValue::Object(line));
    }
    (lines, overrides)
}

fn text_bound_entry(entry: &TextBoundVariablesEntry) -> (&'static str, JsValue) {
    use TextBoundVariablesEntry as E;
    let (E::Fontfamily(slot)
    | E::Fontsize(slot)
    | E::Fontstyle(slot)
    | E::Fontweight(slot)
    | E::Letterspacing(slot)
    | E::Lineheight(slot)
    | E::Paragraphindent(slot)
    | E::Paragraphspacing(slot)) = entry;
    let value = match slot {
        Slot::Value(v) => JsValue::String(v.0.clone()),
        Slot::Undefined => JsValue::Undefined,
    };
    (entry.key(), value)
}

fn text_scale_entry(
    entry: &CharacterStyleOverrideVariableBindingScalesEntry,
) -> (&'static str, JsValue) {
    use CharacterStyleOverrideVariableBindingScalesEntry as E;
    let (E::Fontfamily(slot)
    | E::Fontsize(slot)
    | E::Fontstyle(slot)
    | E::Fontweight(slot)
    | E::Letterspacing(slot)
    | E::Lineheight(slot)
    | E::Paragraphindent(slot)
    | E::Paragraphspacing(slot)) = entry;
    let value = match slot {
        Slot::Value(v) => JsValue::Number(*v),
        Slot::Undefined => JsValue::Undefined,
    };
    (entry.key(), value)
}

pub fn style_override_to_js(style: &CharacterStyleOverride) -> JsObject {
    let mut obj = JsObject::new();
    if let Some(v) = style.font_family.value() {
        obj.insert("fontFamily", JsValue::String(v.0.clone()));
    }
    if let Some(v) = style.font_size.value().copied() {
        obj.insert("fontSize", JsValue::Number(v));
    }
    if let Some(v) = style.font_weight.value().copied() {
        obj.insert("fontWeight", JsValue::Number(v));
    }
    if let Some(v) = style.italic.value().copied() {
        obj.insert("italic", JsValue::Bool(v));
    }
    if let Some(v) = style.font_style.value() {
        obj.insert(
            "fontStyle",
            v.as_ref()
                .map_or(JsValue::Null, |s| JsValue::String(s.0.clone())),
        );
    }
    if let Some(v) = style.letter_spacing.value() {
        let mut o = JsObject::new();
        o.insert("value", JsValue::Number(v.value));
        o.insert("unit", JsValue::string(v.unit.as_str()));
        obj.insert("letterSpacing", JsValue::Object(o));
    }
    if let Some(v) = style.line_height.value() {
        obj.insert(
            "lineHeight",
            v.as_ref().map_or(JsValue::Null, |lh| {
                let mut o = JsObject::new();
                o.insert("value", JsValue::Number(lh.value));
                o.insert("unit", JsValue::string(lh.unit.as_str()));
                JsValue::Object(o)
            }),
        );
    }
    if let Some(v) = style.text_decoration.value() {
        obj.insert("textDecoration", JsValue::string(v.as_str()));
    }
    if let Some(v) = style.text_decoration_style.value() {
        obj.insert("textDecorationStyle", JsValue::string(v.as_str()));
    }
    if let Some(v) = style.text_decoration_thickness.value() {
        obj.insert(
            "textDecorationThickness",
            v.map_or(JsValue::Null, JsValue::Number),
        );
    }
    if let Some(v) = style.text_decoration_skip_ink.value().copied() {
        obj.insert("textDecorationSkipInk", JsValue::Bool(v));
    }
    if let Some(v) = style.text_underline_offset.value() {
        obj.insert(
            "textUnderlineOffset",
            v.map_or(JsValue::Null, JsValue::Number),
        );
    }
    if let Some(v) = style.text_case.value() {
        obj.insert("textCase", JsValue::string(v.as_str()));
    }
    if let Some(v) = style.optical_size_from_font_size.value().copied() {
        obj.insert("opticalSizeFromFontSize", JsValue::Bool(v));
    }
    if let Some(v) = style.fills.value() {
        obj.insert("fillsLen", JsValue::Number(v.len() as f64));
        for (i, f) in v.iter().enumerate() {
            if let Ok(p) = fill_to_kiwi_paint(f) {
                obj.insert(&format!("fill_{i}"), JsValue::Object(p));
            }
        }
    }
    if let Some(v) = style.text_decoration_fills.value() {
        for (i, f) in v.iter().enumerate() {
            if let Ok(p) = fill_to_kiwi_paint(f) {
                obj.insert(&format!("dfill_{i}"), JsValue::Object(p));
            }
        }
    }
    if let Some(v) = style.font_variations.value() {
        let arr: Vec<JsValue> = v
            .iter()
            .map(|fv| JsValue::Object(font_variation_to_kiwi(fv)))
            .collect();
        obj.insert("fontVariations", JsValue::Array(arr));
    }
    if let Some(v) = style.font_features.value() {
        let mut ff = JsObject::new();
        for f in v {
            ff.insert(f.tag.0.as_slice(), JsValue::Bool(f.enabled));
        }
        obj.insert("fontFeatures", JsValue::Object(ff));
    }
    if let Some(v) = style.hyperlink.value() {
        obj.insert(
            "hyperlink",
            v.as_ref().map_or(JsValue::Null, |h| {
                let mut o = JsObject::new();
                o.insert("type", JsValue::string(h.type_.as_str()));
                o.insert("value", JsValue::String(h.value.0.clone()));
                JsValue::Object(o)
            }),
        );
    }
    if let Some(v) = style.text_style_id.value() {
        obj.insert(
            "textStyleId",
            v.as_ref()
                .map_or(JsValue::Null, |s| JsValue::String(s.0.clone())),
        );
    }
    if let Some(v) = style.fill_style_id.value() {
        obj.insert(
            "fillStyleId",
            v.as_ref()
                .map_or(JsValue::Null, |s| JsValue::String(s.0.clone())),
        );
    }
    if let Some(v) = style.bound_variables.value() {
        let mut bv = JsObject::new();
        for entry in &v.0 {
            let (key, value) = text_bound_entry(entry);
            bv.insert(key, value);
        }
        obj.insert("boundVariables", JsValue::Object(bv));
    }
    if let Some(v) = style.variable_binding_scales.value() {
        let mut bs = JsObject::new();
        for entry in &v.0 {
            let (key, value) = text_scale_entry(entry);
            bs.insert(key, value);
        }
        obj.insert("variableBindingScales", JsValue::Object(bs));
    }
    obj
}

fn style_override_json_key(style: &CharacterStyleOverride) -> JsString {
    // Stable JSON key for deduplicating identical CharacterStyleOverrides in `styleRuns`.
    crate::export::context::js_stringify(&JsValue::Object(style_override_to_js(style)))
}

fn collect_text_style_overrides(
    node: &SceneNode,
) -> (Vec<usize>, Vec<(usize, CharacterStyleOverride)>) {
    let text_len = node.text.value().map_or(0, |t| t.0.len());
    let mut char_ids = vec![0usize; text_len];
    let mut style_map: IndexMap<JsString, (usize, CharacterStyleOverride)> = IndexMap::new();
    let mut next_id = 1usize;
    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            let key = style_override_json_key(&run.style);
            let id = if let Some((existing_id, _)) = style_map.get(&key) {
                *existing_id
            } else {
                let id = next_id;
                next_id += 1;
                style_map.insert(key, (id, run.style.clone()));
                id
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "run indices"
            )]
            let start = run.start.max(0.0) as usize;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "run length"
            )]
            let end = (run.start + run.length).max(0.0) as usize;
            for slot in char_ids.iter_mut().take(end.min(text_len)).skip(start) {
                *slot = id;
            }
        }
    }
    (char_ids, style_map.into_values().collect())
}

/// `textStyleOverrides(node)` (`packages/fig/src/node-change/text/data-export.ts:96`).
pub fn text_style_overrides(node: &SceneNode) -> Vec<(usize, CharacterStyleOverride)> {
    collect_text_style_overrides(node).1
}

fn text_style_override_to_kiwi(
    id: usize,
    style: &CharacterStyleOverride,
    node: &SceneNode,
) -> Result<JsObject, String> {
    let mut ov = JsObject::new();
    ov.insert("styleID", JsValue::Number(id as f64));
    let family = style
        .font_family
        .value()
        .or_else(|| node.font_family.value())
        .map_or_else(String::new, ToString::to_string);
    let mut font_name = JsObject::new();
    font_name.insert(
        "family",
        JsValue::string(&sg_font_style::normalize_font_family(&family)),
    );
    font_name.insert(
        "style",
        JsValue::string(&figma_style_name(node, Some(style))),
    );
    font_name.insert("postscript", JsValue::string(""));
    ov.insert("fontName", JsValue::Object(font_name));

    if let Some(fs) = style.font_size.value().copied() {
        ov.insert("fontSize", JsValue::Number(fs));
    }
    if let Some(fvs) = style.font_variations.value().filter(|v| !v.is_empty()) {
        ov.insert(
            "fontVariations",
            JsValue::Array(
                fvs.iter()
                    .map(|v| JsValue::Object(font_variation_to_kiwi(v)))
                    .collect(),
            ),
        );
    }
    if let Some(opt) = style.optical_size_from_font_size.value().copied() {
        ov.insert("detachOpticalSizeFromFontSize", JsValue::Bool(!opt));
    }
    if let Some(ffs) = style.font_features.value().filter(|v| !v.is_empty()) {
        apply_font_features_to_kiwi(&mut ov, ffs);
    }
    if let Some(ls) = style.letter_spacing.value() {
        ov.insert("letterSpacing", JsValue::Object(figma_letter_spacing(ls)));
    }
    if let Some(lh) = style.line_height.value() {
        ov.insert(
            "lineHeight",
            JsValue::Object(figma_line_height(lh.as_ref())),
        );
    }
    if let Some(td) = style.text_decoration.value() {
        ov.insert("textDecoration", JsValue::string(td.as_str()));
    }
    if let Some(tds) = style.text_decoration_style.value() {
        ov.insert("textDecorationStyle", JsValue::string(tds.as_str()));
    }
    if let Some(Some(t)) = style.text_decoration_thickness.value() {
        let mut o = JsObject::new();
        o.insert("value", JsValue::Number(*t));
        o.insert("units", JsValue::string("PIXELS"));
        ov.insert("textDecorationThickness", JsValue::Object(o));
    }
    if let Some(skip) = style.text_decoration_skip_ink.value().copied() {
        ov.insert("textDecorationSkipInk", JsValue::Bool(skip));
    }
    if let Some(Some(off)) = style.text_underline_offset.value() {
        let mut o = JsObject::new();
        o.insert("value", JsValue::Number(*off));
        o.insert("units", JsValue::string("PIXELS"));
        ov.insert("textUnderlineOffset", JsValue::Object(o));
    }
    if let Some(df) = style
        .text_decoration_fills
        .value()
        .filter(|v| !v.is_empty())
    {
        let mut arr = Vec::with_capacity(df.len());
        for f in df {
            arr.push(JsValue::Object(fill_to_kiwi_paint(f)?));
        }
        ov.insert("textDecorationFillPaints", JsValue::Array(arr));
    }
    if let Some(tc) = style.text_case.value() {
        ov.insert("textCase", JsValue::string(tc.as_str()));
    }
    if let Some(fills) = style.fills.value().filter(|v| !v.is_empty()) {
        let mut arr = Vec::with_capacity(fills.len());
        for f in fills {
            arr.push(JsValue::Object(fill_to_kiwi_paint(f)?));
        }
        ov.insert("fillPaints", JsValue::Array(arr));
    }
    Ok(ov)
}

fn export_text_data(
    node: &SceneNode,
) -> Result<(JsObject, Vec<(usize, CharacterStyleOverride)>), String> {
    let (char_ids, styles) = collect_text_style_overrides(node);
    let mut character_overrides = Vec::with_capacity(styles.len());
    for (id, style) in &styles {
        character_overrides.push(text_style_override_to_kiwi(*id, style, node)?);
    }
    let (lines, para_overrides) = export_text_lines(node, styles.len() + 1);
    let mut override_table: Vec<JsValue> = character_overrides
        .into_iter()
        .chain(para_overrides)
        .map(JsValue::Object)
        .collect();
    let mut data = JsObject::new();
    data.insert(
        "characters",
        JsValue::String(node.text.value().map_or_else(Vec::new, |t| t.0.clone())),
    );
    data.insert("lines", JsValue::Array(lines));
    if node.style_runs.value().is_some_and(|r| !r.is_empty()) {
        data.insert(
            "characterStyleIDs",
            JsValue::Array(
                char_ids
                    .into_iter()
                    .map(|i| JsValue::Number(i as f64))
                    .collect(),
            ),
        );
    }
    if !override_table.is_empty() {
        data.insert(
            "styleOverrideTable",
            JsValue::Array(std::mem::take(&mut override_table)),
        );
    }
    Ok((data, styles))
}

fn apply_text_run_references(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    text_data: &mut JsObject,
    styles: &[(usize, CharacterStyleOverride)],
) -> Result<(), String> {
    let Some(JsValue::Array(table)) = text_data.get_mut("styleOverrideTable") else {
        return Ok(());
    };
    let by_id: HashMap<usize, &CharacterStyleOverride> =
        styles.iter().map(|(id, s)| (*id, s)).collect();
    for item in table.iter_mut() {
        let JsValue::Object(ov) = item else {
            continue;
        };
        let Some(JsValue::Number(sid)) = ov.get("styleID") else {
            continue;
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "styleID is uint"
        )]
        let Some(style) = by_id.get(&(*sid as usize)) else {
            continue;
        };
        if let Some(Some(link)) = style.hyperlink.value() {
            let mut h = JsObject::new();
            if link.type_ == HyperlinkTargetType::Url {
                h.insert("url", JsValue::String(link.value.0.clone()));
            } else {
                let g = ctx
                    .node_id_to_guid
                    .as_ref()
                    .and_then(|m| m.get(&link.value))
                    .copied()
                    .unwrap_or_else(|| string_to_guid(&link.value.to_string()));
                h.insert("guid", JsValue::Object(g.to_js_object()));
            }
            ov.insert("hyperlink", JsValue::Object(h));
        }
        if let Some(ts_id) = style.text_style_id.value() {
            let r = match ts_id.as_ref().filter(|s| !s.0.is_empty()) {
                Some(id) => exported_style_reference(ctx, id),
                None => {
                    let mut u = JsObject::new();
                    u.insert("guid", JsValue::Object(UNSET_GUID.to_js_object()));
                    u
                }
            };
            ov.insert("styleIdForText", JsValue::Object(r));
        }
        if let Some(fs_id) = style.fill_style_id.value() {
            let r = match fs_id.as_ref().filter(|s| !s.0.is_empty()) {
                Some(id) => exported_style_reference(ctx, id),
                None => {
                    let mut u = JsObject::new();
                    u.insert("guid", JsValue::Object(UNSET_GUID.to_js_object()));
                    u
                }
            };
            ov.insert("styleIdForFill", JsValue::Object(r));
        }
        let mut style_obj = JsObject::new();
        if let Some(bv) = style.bound_variables.value() {
            let mut m = JsObject::new();
            for entry in &bv.0 {
                let (key, value) = text_bound_entry(entry);
                m.insert(key, value);
            }
            style_obj.insert("boundVariables", JsValue::Object(m));
        }
        if let Some(bs) = style.variable_binding_scales.value() {
            let mut m = JsObject::new();
            for entry in &bs.0 {
                let (key, value) = text_scale_entry(entry);
                m.insert(key, value);
            }
            style_obj.insert("variableBindingScales", JsValue::Object(m));
        }
        let entries =
            text_run_variable_entries(node, &style_obj, ctx.graph, ctx.var_id_to_guid.as_ref())?;
        if !entries.is_empty() {
            let mut pm = JsObject::new();
            pm.insert(
                "entries",
                JsValue::Array(entries.into_iter().map(JsValue::Object).collect()),
            );
            ov.insert("parameterConsumptionMap", JsValue::Object(pm));
        }
    }
    Ok(())
}

/// `bakeGlyphScale(blob, scaleX, scaleY, rotation)` (`node-change/path/commands.ts`): resize scale
/// baked into the outline as `R(theta)·S·R(-theta)`, through `transformGeometryBlob`
/// (`scene-graph/src/copy.ts`). Unit scale leaves the blob as it is, whatever the rotation.
fn bake_glyph_scale(blob: &[u8], scale_x: f64, scale_y: f64, rotation: f64) -> Vec<u8> {
    if scale_x == 1.0 && scale_y == 1.0 {
        return blob.to_vec();
    }
    let cos = rotation.cos();
    let sin = rotation.sin();
    let m00 = scale_x * cos * cos + scale_y * sin * sin;
    let m01 = (scale_y - scale_x) * sin * cos;
    let m11 = scale_x * sin * sin + scale_y * cos * cos;
    let mut out = blob.to_vec();
    let mut offset = 0usize;
    while offset < out.len() {
        let cmd = out[offset];
        offset += 1;
        let coords = match cmd {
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
            let x = f64::from(f32::from_le_bytes([
                out[offset],
                out[offset + 1],
                out[offset + 2],
                out[offset + 3],
            ]));
            let y = f64::from(f32::from_le_bytes([
                out[offset + 4],
                out[offset + 5],
                out[offset + 6],
                out[offset + 7],
            ]));
            #[expect(
                clippy::cast_possible_truncation,
                reason = "Kiwi glyph commands are f32"
            )]
            {
                out[offset..offset + 4]
                    .copy_from_slice(&((m00 * x + m01 * y + 0.0) as f32).to_le_bytes());
                out[offset + 4..offset + 8]
                    .copy_from_slice(&((m01 * x + m11 * y + 0.0) as f32).to_le_bytes());
            }
            offset += 8;
        }
    }
    out
}

fn append_glyph_blob(ctx: &mut SceneNodeToKiwiContext<'_>, blob: Vec<u8>) -> usize {
    let key = bytes_to_hex(&blob);
    if let Some(&idx) = ctx.glyph_blob_map.get(&key) {
        return idx;
    }
    let idx = ctx.blobs.len();
    ctx.blobs.push(blob);
    ctx.glyph_blob_map.insert(key, idx);
    idx
}

/// One command of a shaped glyph's outline, in pixels at the glyph's size with y down
/// (`OutlineCommand` of `packages/fig/src/node-change/path/commands.ts`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeCommand {
    Move {
        x: f64,
        y: f64,
    },
    Line {
        x: f64,
        y: f64,
    },
    Quad {
        x1: f64,
        y1: f64,
        x: f64,
        y: f64,
    },
    Cubic {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        x: f64,
        y: f64,
    },
    Close,
}

/// One glyph of a laid-out text (`ShapedTextGlyph`, `node-change/export/runtime.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShapedGlyph {
    pub commands: Option<Vec<ShapeCommand>>,
    pub x: f64,
    pub y: f64,
    pub font_size: f64,
    pub first_character: Option<f64>,
    pub advance: f64,
    pub emoji_code_points: Option<Vec<f64>>,
}

/// One line of a laid-out text (`DerivedTextBaseline`, `derived-text/build.ts`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedBaseline {
    pub first_character: f64,
    pub end_character: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub line_y: f64,
    pub line_height: f64,
    pub line_ascent: f64,
}

/// `TextDecorationRecord` (`packages/fig/src/node-change/export/runtime.ts`): one underline or
/// strikethrough on one line, by the first character it decorates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedDecoration {
    pub first_character: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `ShapedText` (`packages/fig/src/node-change/export/runtime.ts`): text laid out at the node's
/// width, as the renderer draws it, with the decorations Figma saves for it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapedText {
    pub glyphs: Vec<ShapedGlyph>,
    pub baselines: Vec<ShapedBaseline>,
    /// One entry per UTF-16 character: its x offset from the start of its line.
    pub logical_index_to_character_offset_map: Vec<f64>,
    pub decorations: Vec<ShapedDecoration>,
}

/// `encodePathCommandsBlob(commands, scale)` (`node-change/path/commands.ts`): close 0, move 1,
/// line 2, cubic 4; a quadratic becomes the cubic that draws it; y is stored up.
fn encode_path_commands_blob(commands: &[ShapeCommand], scale: f64) -> Vec<u8> {
    const CMD_CLOSE: u8 = 0;
    const CMD_MOVE_TO: u8 = 1;
    const CMD_LINE_TO: u8 = 2;
    const CMD_CUBIC_TO: u8 = 4;
    let mut bytes = Vec::with_capacity(commands.len() * 9);
    let push_float = |bytes: &mut Vec<u8>, value: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the blob stores float32 as Figma reads it"
        )]
        let value = (value / scale) as f32;
        bytes.extend_from_slice(&value.to_le_bytes());
    };
    let (mut cur_x, mut cur_y) = (0.0_f64, 0.0_f64);
    for command in commands {
        match *command {
            ShapeCommand::Move { x, y } => {
                bytes.push(CMD_MOVE_TO);
                push_float(&mut bytes, x);
                push_float(&mut bytes, -y);
                cur_x = x;
                cur_y = y;
            }
            ShapeCommand::Line { x, y } => {
                bytes.push(CMD_LINE_TO);
                push_float(&mut bytes, x);
                push_float(&mut bytes, -y);
                cur_x = x;
                cur_y = y;
            }
            ShapeCommand::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                bytes.push(CMD_CUBIC_TO);
                push_float(&mut bytes, x1);
                push_float(&mut bytes, -y1);
                push_float(&mut bytes, x2);
                push_float(&mut bytes, -y2);
                push_float(&mut bytes, x);
                push_float(&mut bytes, -y);
                cur_x = x;
                cur_y = y;
            }
            ShapeCommand::Quad { x1, y1, x, y } => {
                bytes.push(CMD_CUBIC_TO);
                push_float(&mut bytes, cur_x + (2.0 / 3.0) * (x1 - cur_x));
                push_float(&mut bytes, -(cur_y + (2.0 / 3.0) * (y1 - cur_y)));
                push_float(&mut bytes, x + (2.0 / 3.0) * (x1 - x));
                push_float(&mut bytes, -(y + (2.0 / 3.0) * (y1 - y)));
                push_float(&mut bytes, x);
                push_float(&mut bytes, -y);
                cur_x = x;
                cur_y = y;
            }
            ShapeCommand::Close => bytes.push(CMD_CLOSE),
        }
    }
    bytes
}

/// `fontMetaData(node, digestMap, nameFace)` (`derived-text/build.ts`): the faces the text asks
/// for, each with its digest when the export settled one.
fn derived_font_meta(node: &SceneNode, digest_map: &IndexMap<JsString, Vec<u8>>) -> Vec<JsValue> {
    let mut fonts = Vec::new();
    let mut seen = HashSet::new();
    let mut add_font = |style: Option<&CharacterStyleOverride>| {
        let fam_raw = style
            .and_then(|s| s.font_family.value())
            .or_else(|| node.font_family.value())
            .map_or_else(String::new, ToString::to_string);
        let normalized = sg_font_style::normalize_font_family(&fam_raw);
        let weight = style
            .and_then(|s| s.font_weight.value().copied())
            .or_else(|| node.font_weight.value().copied())
            .unwrap_or(400.0);
        let italic = style
            .and_then(|s| s.italic.value().copied())
            .or_else(|| node.italic.value().copied())
            .unwrap_or(false);
        let name = figma_style_name(node, style);
        let dedup_key = format!("{normalized}|{name}");
        if !seen.insert(dedup_key) {
            return;
        }
        let range_fs = style
            .and_then(|s| s.font_style.value())
            .and_then(|fs| fs.as_ref())
            .or_else(|| {
                let same_fam = style
                    .and_then(|s| s.font_family.value())
                    .is_none_or(|f| Some(f) == node.font_family.value());
                if same_fam {
                    node.font_style.value().and_then(|fs| fs.as_ref())
                } else {
                    None
                }
            })
            .map(ToString::to_string);
        // `documentFontKeys` (`kiwi/fig/node-change/font/digests.ts`): the family as the node
        // spells it and the style `textFontFace` names.
        let style = range_fs.as_deref().map_or_else(
            || sg_font_style::face_load_key(weight, italic),
            sg_font_style::style_spelling,
        );
        let digest_key = JsString::from(format!("{fam_raw}|{style}").as_str());
        let mut key_obj = JsObject::new();
        key_obj.insert("family", JsValue::string(&normalized));
        key_obj.insert("style", JsValue::string(&name));
        key_obj.insert("postscript", JsValue::string(""));
        let mut f_obj = JsObject::new();
        f_obj.insert("key", JsValue::Object(key_obj));
        f_obj.insert("fontLineHeight", JsValue::Number(1.2));
        if let Some(d) = digest_map.get(&digest_key) {
            f_obj.insert("fontDigest", JsValue::Bytes(d.clone()));
        } else {
            f_obj.insert("fontDigest", JsValue::Undefined);
        }
        f_obj.insert(
            "fontStyle",
            JsValue::string(if italic { "ITALIC" } else { "NORMAL" }),
        );
        f_obj.insert("fontWeight", JsValue::Number(weight));
        fonts.push(JsValue::Object(f_obj));
    };
    add_font(None);
    if let Some(runs) = node.style_runs.value() {
        for r in runs {
            add_font(Some(&r.style));
        }
    }
    fonts
}

/// `shapedGlyphRecords` + `buildDerivedTextData` for text the export runtime shaped.
fn build_shaped_derived_text_data(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    shaped: &ShapedText,
) -> JsObject {
    let fonts = derived_font_meta(node, &ctx.font_digest_map.clone().unwrap_or_default());
    // Figma stores a whitespace glyph as a lone close command.
    const EMPTY_GLYPH_COMMANDS: [ShapeCommand; 1] = [ShapeCommand::Close];
    let mut glyph_records = Vec::with_capacity(shaped.glyphs.len());
    for glyph in &shaped.glyphs {
        let mut rec = JsObject::new();
        if let Some(commands) = &glyph.commands {
            let commands: &[ShapeCommand] = if commands.is_empty() {
                &EMPTY_GLYPH_COMMANDS
            } else {
                commands
            };
            let blob = encode_path_commands_blob(commands, glyph.font_size);
            let index = append_glyph_blob(ctx, blob);
            rec.insert("commandsBlob", JsValue::Number(index as f64));
        }
        let mut pos = JsObject::new();
        pos.insert("x", JsValue::Number(glyph.x));
        pos.insert("y", JsValue::Number(glyph.y));
        rec.insert("position", JsValue::Object(pos));
        rec.insert("fontSize", JsValue::Number(glyph.font_size));
        rec.insert(
            "firstCharacter",
            glyph
                .first_character
                .map_or(JsValue::Undefined, JsValue::Number),
        );
        rec.insert(
            "advance",
            JsValue::Number(if glyph.font_size > 0.0 {
                glyph.advance / glyph.font_size
            } else {
                0.0
            }),
        );
        rec.insert("rotation", JsValue::Number(0.0));
        if let Some(code_points) = glyph.emoji_code_points.as_ref().filter(|c| !c.is_empty()) {
            rec.insert(
                "emojiCodePoints",
                JsValue::Array(code_points.iter().copied().map(JsValue::Number).collect()),
            );
        }
        glyph_records.push(JsValue::Object(rec));
    }
    let baselines = shaped
        .baselines
        .iter()
        .map(|line| {
            let mut pos = JsObject::new();
            pos.insert("x", JsValue::Number(line.x));
            pos.insert("y", JsValue::Number(line.y));
            let mut b = JsObject::new();
            b.insert("position", JsValue::Object(pos));
            b.insert("width", JsValue::Number(line.width));
            b.insert("lineY", JsValue::Number(line.line_y));
            b.insert("lineHeight", JsValue::Number(line.line_height));
            b.insert("lineAscent", JsValue::Number(line.line_ascent));
            b.insert("firstCharacter", JsValue::Number(line.first_character));
            b.insert("endCharacter", JsValue::Number(line.end_character));
            JsValue::Object(b)
        })
        .collect();
    build_derived_text_data(
        node,
        baselines,
        glyph_records,
        shaped_decorations(node, shaped),
        fonts,
        shaped.logical_index_to_character_offset_map.clone(),
    )
}

/// `derivedDecorations` (`derived-text/build.ts:261`): the underlines and strikethroughs Figma
/// draws a shaped text with, grouped by the style of the character each starts at.
fn shaped_decorations(node: &SceneNode, shaped: &ShapedText) -> Option<JsValue> {
    if shaped.decorations.is_empty() {
        return None;
    }
    let style_ids = collect_text_style_overrides(node).0;
    let mut by_style: IndexMap<usize, Vec<JsValue>> = IndexMap::new();
    for record in &shaped.decorations {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a character index"
        )]
        let character = record.first_character.max(0.0) as usize;
        let style_id = style_ids.get(character).copied().unwrap_or(0);
        let mut rect = JsObject::new();
        rect.insert("x", JsValue::Number(record.x));
        rect.insert("y", JsValue::Number(record.y));
        rect.insert("w", JsValue::Number(record.width));
        rect.insert("h", JsValue::Number(record.height));
        by_style
            .entry(style_id)
            .or_default()
            .push(JsValue::Object(rect));
    }
    Some(JsValue::Array(
        by_style
            .into_iter()
            .map(|(style_id, rects)| {
                let mut group = JsObject::new();
                group.insert("rects", JsValue::Array(rects));
                group.insert("styleID", JsValue::Number(style_id as f64));
                JsValue::Object(group)
            })
            .collect(),
    ))
}

/// Port of `buildNodeDerivedTextData` (`packages/fig/src/node-change/derived-text/build.ts`): the
/// derived-text record of a node whose saved glyphs are written back unchanged.
fn build_saved_derived_text_data(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    saved: &[DerivedTextGlyph],
) -> JsObject {
    let fonts = derived_font_meta(node, &ctx.font_digest_map.clone().unwrap_or_default());

    let has_list = node
        .text_paragraphs
        .value()
        .is_some_and(|p| p.iter().any(|s| s.list_type != TextListType::None));
    let indexed = has_list || saved.iter().any(|g| g.first_character.value().is_some());
    let characters: Vec<Option<f64>> = saved
        .iter()
        .enumerate()
        .map(|(idx, g)| {
            g.first_character
                .value()
                .copied()
                .or(if indexed { None } else { Some(idx as f64) })
        })
        .collect();

    let mut glyph_records = Vec::with_capacity(saved.len());
    for (idx, g) in saved.iter().enumerate() {
        let next = saved.get(idx + 1);
        let same_line = next.is_some_and(|n| {
            n.y == g.y
                && n.rotation.value().copied().unwrap_or(0.0)
                    == g.rotation.value().copied().unwrap_or(0.0)
        });
        let baked = bake_glyph_scale(
            &g.commands_blob,
            g.scale_x.value().copied().unwrap_or(1.0),
            g.scale_y.value().copied().unwrap_or(1.0),
            g.rotation.value().copied().unwrap_or(0.0),
        );
        let blob_idx = append_glyph_blob(ctx, baked);
        let adv = if g.font_size <= 0.0 {
            0.0
        } else if let Some(a) = g.advance.value().copied() {
            (a * g.scale_x.value().copied().unwrap_or(1.0)) / g.font_size
        } else if same_line {
            next.map_or(0.0, |n| (n.x - g.x).max(0.0) / g.font_size)
        } else {
            0.0
        };
        let mut pos = JsObject::new();
        pos.insert("x", JsValue::Number(g.x));
        pos.insert("y", JsValue::Number(g.y));
        let mut rec = JsObject::new();
        rec.insert("commandsBlob", JsValue::Number(blob_idx as f64));
        rec.insert("position", JsValue::Object(pos));
        rec.insert("fontSize", JsValue::Number(g.font_size));
        rec.insert(
            "firstCharacter",
            characters[idx].map_or(JsValue::Undefined, JsValue::Number),
        );
        rec.insert("advance", JsValue::Number(adv));
        rec.insert(
            "rotation",
            JsValue::Number(g.rotation.value().copied().unwrap_or(0.0)),
        );
        if let Some(cps) = g.emoji_code_points.value().filter(|c| !c.is_empty()) {
            rec.insert(
                "emojiCodePoints",
                JsValue::Array(cps.iter().copied().map(JsValue::Number).collect()),
            );
            rec.insert("styleID", JsValue::Number(0.0));
        }
        glyph_records.push(JsValue::Object(rec));
    }

    let font_size = node.font_size.value().copied().unwrap_or(14.0);
    let line_height = match node.line_height.value().and_then(|lh| lh.as_ref()) {
        Some(lh) if lh.unit == TextLengthUnit::Pixels => lh.value,
        Some(lh) => (lh.value / 100.0) * font_size,
        None => (font_size * 1.2).ceil(),
    };
    let text_units = node.text.value().map_or(&[][..], |t| t.0.as_slice());
    let mut offsets = vec![0.0; text_units.len()];

    let any_rotated = saved
        .iter()
        .any(|g| g.rotation.value().copied().unwrap_or(0.0) != 0.0);
    let lines: Vec<Vec<(usize, &DerivedTextGlyph)>> = if any_rotated {
        vec![saved.iter().enumerate().collect()]
    } else {
        let mut grouped: IndexMap<String, Vec<(usize, &DerivedTextGlyph)>> = IndexMap::new();
        for (idx, g) in saved.iter().enumerate() {
            let key = js_json::number_to_string(g.y);
            grouped.entry(key).or_default().push((idx, g));
        }
        let mut v: Vec<_> = grouped.into_values().collect();
        v.sort_by(|a, b| a[0].1.y.total_cmp(&b[0].1.y));
        v
    };

    let ranges = text_paragraph_ranges(text_units);
    let mut starts: Vec<f64> = Vec::with_capacity(lines.len());
    let mut previous_end: Option<f64> = None;
    for line in &lines {
        let chars: Vec<f64> = line.iter().filter_map(|(i, _)| characters[*i]).collect();
        let st = if !chars.is_empty() {
            chars.iter().copied().fold(f64::INFINITY, f64::min)
        } else if let Some(pe) = previous_end {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "char idx"
            )]
            let p_idx = ranges
                .iter()
                .position(|&(s, e)| (pe as usize) >= s && (pe as usize) <= e)
                .unwrap_or(ranges.len().saturating_sub(1));
            ranges
                .get(p_idx + 1)
                .map_or(text_units.len() as f64, |r| r.0 as f64)
        } else {
            0.0
        };
        starts.push(st);
        for &c in &chars {
            previous_end = Some(previous_end.map_or(c, |p| p.max(c)));
        }
        if chars.is_empty() {
            previous_end = starts.last().copied();
        }
    }

    let mut baselines = Vec::with_capacity(lines.len());
    for (line_idx, line) in lines.iter().enumerate() {
        let text_glyphs: Vec<(usize, &DerivedTextGlyph)> = line
            .iter()
            .copied()
            .filter(|(i, _)| characters[*i].is_some())
            .collect();
        let start_x = if !text_glyphs.is_empty() {
            text_glyphs
                .iter()
                .map(|(_, g)| g.x)
                .fold(f64::INFINITY, f64::min)
        } else {
            line.iter()
                .map(|(_, g)| g.x + g.advance.value().copied().unwrap_or(0.0))
                .fold(f64::NEG_INFINITY, f64::max)
        };
        for &(i, g) in &text_glyphs {
            if let Some(c) = characters[i] {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "char idx"
                )]
                let ci = c as usize;
                if ci < offsets.len() {
                    offsets[ci] = g.x - start_x;
                }
            }
        }
        let mut pos = JsObject::new();
        pos.insert("x", JsValue::Number(start_x));
        pos.insert("y", JsValue::Number(line[0].1.y));
        let mut b = JsObject::new();
        b.insert("firstCharacter", JsValue::Number(starts[line_idx]));
        b.insert(
            "endCharacter",
            JsValue::Number(
                starts
                    .get(line_idx + 1)
                    .copied()
                    .unwrap_or(text_units.len() as f64),
            ),
        );
        b.insert("position", JsValue::Object(pos));
        b.insert(
            "width",
            JsValue::Number(node.width.value().copied().unwrap_or(0.0)),
        );
        b.insert("lineY", JsValue::Number((line_idx as f64) * line_height));
        b.insert("lineHeight", JsValue::Number(line_height));
        b.insert(
            "lineAscent",
            JsValue::Number((line_height - font_size * 0.2).max(0.0)),
        );
        baselines.push(JsValue::Object(b));
    }

    build_derived_text_data(node, baselines, glyph_records, None, fonts, offsets)
}

/// Port of `buildDerivedTextData` (`packages/fig/src/node-change/derived-text/data.ts`): the
/// record Figma reads saved glyphs from. `decorations` stays `None` because the export runtime
/// answers no decoration ranges (`EMPTY_EXPORT_RUNTIME.textDecorations` in
/// `packages/fig/src/node-change/export/runtime.ts`), as TS writes it.
pub fn build_derived_text_data(
    node: &SceneNode,
    baselines: Vec<JsValue>,
    glyph_records: Vec<JsValue>,
    decorations: Option<JsValue>,
    fonts: Vec<JsValue>,
    offsets: Vec<f64>,
) -> JsObject {
    let text = node.text.value().map_or(&[][..], |t| t.0.as_slice());
    let dir = core_text::resolve_text_direction(
        node.text_direction.value().copied().map(|d| d.as_str()),
        text,
    );
    let mut dl = JsObject::new();
    dl.insert("directionality", JsValue::string(dir));

    let mut layout_size = JsObject::new();
    layout_size.insert(
        "x",
        JsValue::Number(node.width.value().copied().unwrap_or(0.0)),
    );
    layout_size.insert(
        "y",
        JsValue::Number(node.height.value().copied().unwrap_or(0.0)),
    );

    let mut dtd = JsObject::new();
    dtd.insert("layoutSize", JsValue::Object(layout_size));
    dtd.insert("baselines", JsValue::Array(baselines));
    dtd.insert("glyphs", JsValue::Array(glyph_records));
    if let Some(decorations) = decorations {
        dtd.insert("decorations", decorations);
    }
    dtd.insert("fontMetaData", JsValue::Array(fonts));
    dtd.insert(
        "logicalIndexToCharacterOffsetMap",
        JsValue::Array(offsets.into_iter().map(JsValue::Number).collect()),
    );
    dtd.insert("derivedLines", JsValue::Array(vec![JsValue::Object(dl)]));
    dtd.insert("truncationStartIndex", JsValue::Number(-1.0));
    dtd.insert("truncatedHeight", JsValue::Number(-1.0));
    dtd
}

pub fn serialize_text(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &mut SceneNode,
    nc: &mut JsObject,
) -> Result<(), String> {
    let dir = node
        .text_direction
        .value()
        .copied()
        .map_or("AUTO", |d| d.as_str());
    let updated_pd = with_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &pd_fields::TEXT_DIRECTION,
        Some(&JsValue::string(dir)),
    );
    node.plugin_data = Field::Value(updated_pd?);

    nc.insert(
        "fontSize",
        JsValue::Number(node.font_size.value().copied().unwrap_or(14.0)),
    );
    let fam = node
        .font_family
        .value()
        .map_or_else(String::new, ToString::to_string);
    let mut font_name = JsObject::new();
    font_name.insert(
        "family",
        JsValue::string(&sg_font_style::normalize_font_family(&fam)),
    );
    font_name.insert("style", JsValue::string(&figma_style_name(node, None)));
    font_name.insert("postscript", JsValue::string(""));
    nc.insert("fontName", JsValue::Object(font_name));

    let (mut text_data, styles) = export_text_data(node)?;
    apply_text_run_references(ctx, node, &mut text_data, &styles)?;
    nc.insert("textData", JsValue::Object(text_data));
    if let Some(fvs) = node.font_variations.value().filter(|v| !v.is_empty()) {
        nc.insert(
            "fontVariations",
            JsValue::Array(
                fvs.iter()
                    .map(|v| JsValue::Object(font_variation_to_kiwi(v)))
                    .collect(),
            ),
        );
    }
    if node.optical_size_from_font_size.value().copied() == Some(false) {
        nc.insert("detachOpticalSizeFromFontSize", JsValue::Bool(true));
    }
    let raw = effective_figma_raw_node_fields(node);
    let raw_auto = node.text_auto_resize.value().map_or("NONE", |a| a.as_str());
    let auto_resize = if raw_auto == "TRUNCATE" {
        "NONE"
    } else {
        raw_auto
    };
    let has_source_id = node
        .source
        .value()
        .and_then(|s| s.id.as_ref())
        .is_some_and(|s| !s.0.is_empty());
    if !has_source_id || auto_resize != "NONE" || raw.contains_key("textAutoResize") {
        nc.insert("textAutoResize", JsValue::string(auto_resize));
    }
    nc.insert(
        "textAlignHorizontal",
        JsValue::string(
            node.text_align_horizontal
                .value()
                .map_or("LEFT", |a| a.as_str()),
        ),
    );
    nc.insert(
        "textAlignVertical",
        JsValue::string(
            node.text_align_vertical
                .value()
                .map_or("TOP", |a| a.as_str()),
        ),
    );
    nc.insert("textUserLayoutVersion", JsValue::Number(4.0));
    nc.insert("textExplicitLayoutVersion", JsValue::Number(1.0));
    nc.insert("textBidiVersion", JsValue::Number(1.0));
    nc.insert(
        "textDecorationSkipInk",
        JsValue::Bool(
            node.text_decoration_skip_ink
                .value()
                .copied()
                .unwrap_or(true),
        ),
    );
    nc.insert("fontVariantCommonLigatures", JsValue::Bool(true));
    nc.insert("fontVariantContextualLigatures", JsValue::Bool(true));
    if let Some(ffs) = node.font_features.value() {
        apply_font_features_to_kiwi(nc, ffs);
    }
    nc.insert("fontVersion", JsValue::string(""));
    if !raw.contains_key("emojiImageSet") {
        nc.insert("emojiImageSet", JsValue::string("APPLE"));
    }
    if let Some(tc) = node.text_case.value().copied()
        && tc != TextCase::Original
    {
        nc.insert("textCase", JsValue::string(tc.as_str()));
    }
    if node.text_truncation.value().copied() == Some(SceneNodeTextTruncation::Ending)
        || raw_auto == "TRUNCATE"
    {
        nc.insert("textTruncation", JsValue::string("ENDING"));
    }
    if let Some(Some(ml)) = node.max_lines.value() {
        nc.insert("maxLines", JsValue::Number(*ml));
    }
    let ps = node.paragraph_spacing.value().copied().unwrap_or(0.0);
    if ps != 0.0 {
        nc.insert("paragraphSpacing", JsValue::Number(ps));
    }
    let pi = node.paragraph_indent.value().copied().unwrap_or(0.0);
    if pi != 0.0 {
        nc.insert("paragraphIndent", JsValue::Number(pi));
    }
    let ls_p = node.list_spacing.value().copied().unwrap_or(0.0);
    if ls_p != 0.0 {
        nc.insert("listSpacing", JsValue::Number(ls_p));
    }
    if node.hanging_list.value().copied() == Some(true) {
        nc.insert("hangingList", JsValue::Bool(true));
    }
    if ctx.font_digest_map.is_some() {
        match node.derived_text_glyphs.value() {
            Some(Some(saved)) if !saved.is_empty() => {
                let dtd = build_saved_derived_text_data(ctx, node, saved);
                nc.insert("derivedTextData", JsValue::Object(dtd));
            }
            _ => {
                // No saved glyphs: `buildNodeDerivedTextData` shapes at the node's width, unless
                // the text is laid along a path or a glyph has no outline — such text is written
                // without derived data at all, so Figma lays it out itself instead of drawing
                // holes.
                let path_text = node.text_path_data.value().is_some_and(Option::is_some);
                let shaped = if path_text {
                    None
                } else {
                    ctx.shape_text.and_then(|shape| shape(node))
                };
                match shaped {
                    Some(shaped) if shaped.glyphs.iter().all(|glyph| glyph.commands.is_some()) => {
                        let dtd = build_shaped_derived_text_data(ctx, node, &shaped);
                        nc.insert("derivedTextData", JsValue::Object(dtd));
                    }
                    _ => {
                        nc.insert("derivedTextData", JsValue::Undefined);
                    }
                }
            }
        }
    }
    if let Some(lt) = node.leading_trim.value().copied()
        && lt != LeadingTrim::None
    {
        nc.insert("leadingTrim", JsValue::string(lt.as_str()));
    }
    let lh = node.line_height.value().and_then(|v| v.as_ref());
    nc.insert("lineHeight", JsValue::Object(figma_line_height(lh)));
    let ls = node.letter_spacing.value().cloned().unwrap_or(TextLength {
        unit: TextLengthUnit::Percent,
        value: 0.0,
    });
    nc.insert("letterSpacing", JsValue::Object(figma_letter_spacing(&ls)));
    if let Some(td) = node.text_decoration.value().copied()
        && td != TextDecoration::None
    {
        nc.insert(
            "textDecoration",
            JsValue::string(if td == TextDecoration::Underline {
                "UNDERLINE"
            } else {
                "STRIKETHROUGH"
            }),
        );
    }
    if let Some(tds) = node.text_decoration_style.value().copied()
        && tds != TextDecorationStyle::Solid
    {
        nc.insert("textDecorationStyle", JsValue::string(tds.as_str()));
    }
    if let Some(Some(thick)) = node.text_decoration_thickness.value() {
        let mut o = JsObject::new();
        o.insert("value", JsValue::Number(*thick));
        o.insert("units", JsValue::string("PIXELS"));
        nc.insert("textDecorationThickness", JsValue::Object(o));
    }
    if let Some(Some(off)) = node.text_underline_offset.value() {
        let mut o = JsObject::new();
        o.insert("value", JsValue::Number(*off));
        o.insert("units", JsValue::string("PIXELS"));
        nc.insert("textUnderlineOffset", JsValue::Object(o));
    }
    if let Some(df) = node.text_decoration_fills.value().filter(|v| !v.is_empty()) {
        let mut arr = Vec::with_capacity(df.len());
        for f in df {
            arr.push(JsValue::Object(fill_to_kiwi_paint(f)?));
        }
        nc.insert("textDecorationFillPaints", JsValue::Array(arr));
    }

    Ok(())
}

#[cfg(test)]
mod shaped_decoration_tests {
    use super::{ShapedDecoration, ShapedText, shaped_decorations};
    use js_value::JsValue;
    use scene_graph::types::{CharacterStyleOverride, Field, JsString, SceneNode, StyleRun};

    #[test]
    fn decorations_group_by_the_style_of_their_first_character() {
        let node = SceneNode {
            text: Field::Value(JsString("ab".encode_utf16().collect())),
            style_runs: Field::Value(vec![StyleRun {
                start: 1.0,
                length: 1.0,
                style: CharacterStyleOverride::default(),
            }]),
            ..SceneNode::default()
        };
        let shaped = ShapedText {
            glyphs: Vec::new(),
            baselines: Vec::new(),
            logical_index_to_character_offset_map: vec![0.0, 0.0],
            decorations: vec![
                ShapedDecoration {
                    first_character: 0.0,
                    x: 1.0,
                    y: 2.0,
                    width: 3.0,
                    height: 4.0,
                },
                ShapedDecoration {
                    first_character: 1.0,
                    x: 5.0,
                    y: 6.0,
                    width: 7.0,
                    height: 8.0,
                },
            ],
        };
        let JsValue::Array(groups) = shaped_decorations(&node, &shaped).expect("decorations")
        else {
            panic!("an array");
        };
        assert_eq!(groups.len(), 2);
        let ids: Vec<f64> = groups
            .iter()
            .map(|group| match group {
                JsValue::Object(object) => match object.get("styleID") {
                    Some(JsValue::Number(id)) => *id,
                    other => panic!("styleID: {other:?}"),
                },
                other => panic!("an object: {other:?}"),
            })
            .collect();
        assert_eq!(ids, vec![0.0, 1.0]);
        let JsValue::Object(group) = &groups[0] else {
            panic!("an object");
        };
        let JsValue::Array(rects) = group.get("rects").expect("rects") else {
            panic!("rects array");
        };
        let JsValue::Object(rect) = &rects[0] else {
            panic!("a rect object");
        };
        assert_eq!(rect.get("w"), Some(&JsValue::Number(3.0)));
        assert_eq!(rect.get("h"), Some(&JsValue::Number(4.0)));
    }
}
