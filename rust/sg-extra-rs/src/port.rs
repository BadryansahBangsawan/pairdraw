//! The Rust port of `extra.ts` (lane SG2): the S1 interpreter (`sg-script`) plus S4
//! (`sg-instance-ops`), S3 (`sg-variable-ops`), and the 53 portable scene-graph exports in
//! `scene_graph::scene::extra`.

#![forbid(unsafe_code)]

use std::collections::HashMap;

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::extra::{
    self, AUTO_LAYOUT_FIELDS, CONNECTOR_LABEL_FONT_FAMILY, CONNECTOR_LABEL_FONT_WEIGHT,
    DEFAULT_GRADIENT_TRANSFORM, DESIGN_DECISION_AUTHORS, DESIGN_MEMORY_ENFORCEMENTS,
    EXPORT_FORMAT_IDS, FIGMA_DEV_STATUSES, FIGMA_STATUS_STATE_IDS, FITTED_CONTAINER_TYPES,
    GENERIC_FONT_FAMILIES_MONOSPACE, GENERIC_FONT_FAMILIES_SANS_SERIF, GENERIC_FONT_FAMILIES_SERIF,
    GeneratedFrameKindName, PAINT_FIELDS, POINT_COUNT_MAX, POINT_COUNT_MIN,
    SHAPE_WITH_TEXT_LABEL_ALIGN_SELF, SHAPE_WITH_TEXT_LABEL_TEXT_AUTO_RESIZE, SIZE_FIELDS,
    SRGB_SYNTAX_MODES, STYLE_LINK_FIELDS, TEXT_CONTENT_VARIABLE_TYPES, VARIATION_LABEL_MAX_LENGTH,
    VARIATION_MAX_COUNT, VARIATION_MAX_LAYERS, VISIBILITY_VARIABLE_TYPES,
};
use scene_graph::scene::variables::Fallback;
use scene_graph::types::{
    DerivedTextGlyph, Field, JsString, NodeField, NodePatch, NodeType, PluginDataEntry, SceneNode,
    Slot, Stroke, TextListType, TextParagraphStyle, decode_node_patch, encode_node_patch,
};
use sg_script::encode::{UNDEFINED, enc_js, enc_num, enc_str, enc_units};
use sg_script::read::{field, invalid, num, optional_num, optional_text, text, text_list};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

fn enc(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => UNDEFINED.into(),
        JsValue::Null => "null".into(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => enc_num(*n),
        JsValue::String(s) => enc_units(s),
        JsValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(enc).collect();
            format!("[{}]", parts.join(","))
        }
        JsValue::Object(object) => {
            let parts: Vec<String> = object
                .iter()
                .map(|(key, item)| format!("{}:{}", enc_units(key), enc(item)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        _ => UNDEFINED.into(),
    }
}

fn json_to_js(value: &Json) -> JsValue {
    match value {
        Json::Null => JsValue::Null,
        Json::Bool(b) => JsValue::Bool(*b),
        Json::Num(n) => JsValue::Number(*n),
        Json::Str(s) => JsValue::String(s.clone()),
        Json::Arr(items) => JsValue::Array(items.iter().map(json_to_js).collect()),
        Json::Obj(entries) => {
            if entries.len() == 1 {
                let (k, v) = &entries[0];
                let ks = String::from_utf16_lossy(k);
                if ks == "$undefined" && matches!(v, Json::Bool(true)) {
                    return JsValue::Undefined;
                }
                if ks == "$num"
                    && let Json::Str(s) = v
                {
                    let n = match String::from_utf16_lossy(s).as_str() {
                        "NaN" => f64::NAN,
                        "Infinity" => f64::INFINITY,
                        "-Infinity" => f64::NEG_INFINITY,
                        "-0" => -0.0,
                        _ => f64::NAN,
                    };
                    return JsValue::Number(n);
                }
                if ks == "$utf16"
                    && let Json::Arr(arr) = v
                {
                    let units: Vec<u16> = arr
                        .iter()
                        .filter_map(|u| match u {
                            Json::Num(n) => Some(*n as u16),
                            _ => None,
                        })
                        .collect();
                    return JsValue::String(units);
                }
            }
            let mut obj = js_value::JsObject::default();
            for (k, v) in entries {
                obj.insert(k.as_slice(), json_to_js(v));
            }
            JsValue::Object(obj)
        }
    }
}

/// `String(value)` for a JavaScript value (`undefined` is "undefined", `null` is "null", an
/// array joins its items with commas).
fn js_string_of(value: Option<&JsValue>) -> String {
    match value {
        None | Some(JsValue::Undefined) => "undefined".into(),
        Some(JsValue::Null) => "null".into(),
        Some(JsValue::Bool(flag)) => flag.to_string(),
        Some(JsValue::Number(number)) => js_json::number_to_string(*number),
        Some(JsValue::String(units)) => String::from_utf16_lossy(units),
        Some(JsValue::BigInt(text)) => text.clone(),
        Some(JsValue::Array(items)) => items
            .iter()
            .map(|item| match item {
                JsValue::Undefined | JsValue::Null => String::new(),
                other => js_string_of(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(_) => "[object Object]".into(),
    }
}

fn json_to_marker_text(value: &Json) -> String {
    match value {
        Json::Null => "null".into(),
        Json::Bool(b) => b.to_string(),
        Json::Num(n) => enc_num(*n),
        Json::Str(s) => enc_units(s),
        Json::Arr(items) => {
            let parts: Vec<String> = items.iter().map(json_to_marker_text).collect();
            format!("[{}]", parts.join(","))
        }
        Json::Obj(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("{}:{}", enc_units(k), json_to_marker_text(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

fn decode_strokes_field(value: &Json) -> R<Vec<Stroke>> {
    let wrapped = format!("{{\"strokes\":{}}}", json_to_marker_text(value));
    let patch = decode_node_patch(&wrapped)?;
    for f in patch.0 {
        if let NodeField::Strokes(Slot::Value(strokes)) = f {
            return Ok(strokes);
        }
    }
    Err(invalid("expected strokes array"))
}

fn encode_strokes_field(strokes: Vec<Stroke>) -> String {
    let patch = NodePatch(vec![NodeField::Strokes(Slot::Value(strokes))]);
    encode_node_patch(&patch)
}

fn decode_glyphs_field(value: &Json) -> R<Vec<DerivedTextGlyph>> {
    let wrapped = format!("{{\"derivedTextGlyphs\":{}}}", json_to_marker_text(value));
    let patch = decode_node_patch(&wrapped)?;
    for f in patch.0 {
        if let NodeField::Derivedtextglyphs(Slot::Value(Some(glyphs))) = f {
            return Ok(glyphs);
        }
    }
    Err(invalid("expected derivedTextGlyphs array"))
}

fn encode_glyphs_field(glyphs: Vec<DerivedTextGlyph>) -> String {
    let patch = NodePatch(vec![NodeField::Derivedtextglyphs(Slot::Value(Some(
        glyphs,
    )))]);
    encode_node_patch(&patch)
}

fn decode_paragraphs_field(value: &Json) -> R<Option<Vec<TextParagraphStyle>>> {
    if matches!(json_to_js(value), JsValue::Undefined) {
        return Ok(None);
    }
    let wrapped = format!("{{\"textParagraphs\":{}}}", json_to_marker_text(value));
    let patch = decode_node_patch(&wrapped)?;
    for f in patch.0 {
        if let NodeField::Textparagraphs(Slot::Value(styles)) = f {
            return Ok(Some(styles));
        }
    }
    Err(invalid("expected textParagraphs array"))
}

fn encode_paragraphs_field(styles: Option<Vec<TextParagraphStyle>>) -> String {
    let Some(styles) = styles else {
        return UNDEFINED.into();
    };
    let patch = NodePatch(vec![NodeField::Textparagraphs(Slot::Value(styles))]);
    encode_node_patch(&patch)
}

fn decode_plugin_data_field(value: &Json) -> R<Option<Vec<PluginDataEntry>>> {
    if matches!(json_to_js(value), JsValue::Undefined) {
        return Ok(None);
    }
    let wrapped = format!("{{\"pluginData\":{}}}", json_to_marker_text(value));
    let patch = decode_node_patch(&wrapped)?;
    for f in patch.0 {
        if let NodeField::Plugindata(Slot::Value(entries)) = f {
            return Ok(Some(entries));
        }
    }
    Err(invalid("expected pluginData array"))
}

fn enc_entries(list: &[PluginDataEntry]) -> String {
    let parts: Vec<String> = list
        .iter()
        .map(|e| {
            format!(
                "{{\"pluginId\":{},\"key\":{},\"value\":{}}}",
                enc_js(&e.plugin_id),
                enc_js(&e.key),
                enc_js(&e.value)
            )
        })
        .collect();
    format!("[{}]", parts.join(","))
}

fn node<'a>(g: &'a Graph, op: Op<'_>) -> R<&'a SceneNode> {
    let id = text(op, "id")?;
    g.node(&id)
        .ok_or_else(|| invalid(format!("missing node \"{id}\"")))
}

fn enc_str_list(items: &[&str]) -> String {
    let parts: Vec<String> = items.iter().map(|s| enc_str(s)).collect();
    format!("[{}]", parts.join(","))
}

fn node_type_name(t: NodeType) -> &'static str {
    match t {
        NodeType::Group => "GROUP",
        NodeType::BooleanOperation => "BOOLEAN_OPERATION",
        _ => "",
    }
}

fn enc_constants() -> String {
    let fitted: Vec<String> = FITTED_CONTAINER_TYPES
        .iter()
        .map(|t| enc_str(node_type_name(*t)))
        .collect();
    let figma_status_ids: Vec<String> = FIGMA_STATUS_STATE_IDS
        .iter()
        .map(|(k, v)| format!("{}:{}", enc_str(k), enc_str(v)))
        .collect();
    format!(
        "{{\
        \"DESIGN_MEMORY_ENFORCEMENTS\":{},\
        \"DESIGN_DECISION_AUTHORS\":{},\
        \"CONNECTOR_LABEL_FONT\":{{\"family\":{},\"weight\":{}}},\
        \"VARIATION_MAX_COUNT\":{},\
        \"VARIATION_LABEL_MAX_LENGTH\":{},\
        \"VARIATION_MAX_LAYERS\":{},\
        \"SRGB_SYNTAX_MODES\":{},\
        \"GENERIC_FONT_FAMILIES_BY_CLASS\":{{\"sans-serif\":{},\"serif\":{},\"monospace\":{}}},\
        \"PAINT_FIELDS\":{},\
        \"SIZE_FIELDS\":{},\
        \"AUTO_LAYOUT_FIELDS\":{},\
        \"SHAPE_WITH_TEXT_LABEL_LAYOUT\":{{\"textAutoResize\":{},\"layoutAlignSelf\":{}}},\
        \"FITTED_CONTAINER_TYPES\":[{}],\
        \"POINT_COUNT_RANGE\":{{\"min\":{},\"max\":{}}},\
        \"STYLE_LINK_FIELDS\":{},\
        \"FIGMA_DEV_STATUSES\":{},\
        \"FIGMA_STATUS_STATE_IDS\":{{{}}},\
        \"EXPORT_FORMAT_IDS\":{},\
        \"DEFAULT_GRADIENT_TRANSFORM\":{{\"m00\":{},\"m01\":{},\"m02\":{},\"m10\":{},\"m11\":{},\"m12\":{}}},\
        \"TEXT_CONTENT_VARIABLE_TYPES\":{},\
        \"VISIBILITY_VARIABLE_TYPES\":{}\
        }}",
        enc_str_list(&DESIGN_MEMORY_ENFORCEMENTS),
        enc_str_list(&DESIGN_DECISION_AUTHORS),
        enc_str(CONNECTOR_LABEL_FONT_FAMILY),
        enc_num(CONNECTOR_LABEL_FONT_WEIGHT),
        VARIATION_MAX_COUNT,
        VARIATION_LABEL_MAX_LENGTH,
        VARIATION_MAX_LAYERS,
        enc_str_list(&SRGB_SYNTAX_MODES),
        enc_str_list(&GENERIC_FONT_FAMILIES_SANS_SERIF),
        enc_str_list(&GENERIC_FONT_FAMILIES_SERIF),
        enc_str_list(&GENERIC_FONT_FAMILIES_MONOSPACE),
        enc_str_list(&PAINT_FIELDS),
        enc_str_list(&SIZE_FIELDS),
        enc_str_list(&AUTO_LAYOUT_FIELDS),
        enc_str(SHAPE_WITH_TEXT_LABEL_TEXT_AUTO_RESIZE),
        enc_str(SHAPE_WITH_TEXT_LABEL_ALIGN_SELF),
        fitted.join(","),
        enc_num(POINT_COUNT_MIN),
        enc_num(POINT_COUNT_MAX),
        enc_str_list(&STYLE_LINK_FIELDS),
        enc_str_list(&FIGMA_DEV_STATUSES),
        figma_status_ids.join(","),
        enc_str_list(&EXPORT_FORMAT_IDS),
        enc_num(DEFAULT_GRADIENT_TRANSFORM[0]),
        enc_num(DEFAULT_GRADIENT_TRANSFORM[1]),
        enc_num(DEFAULT_GRADIENT_TRANSFORM[2]),
        enc_num(DEFAULT_GRADIENT_TRANSFORM[3]),
        enc_num(DEFAULT_GRADIENT_TRANSFORM[4]),
        enc_num(DEFAULT_GRADIENT_TRANSFORM[5]),
        enc_str_list(&TEXT_CONTENT_VARIABLE_TYPES),
        enc_str_list(&VISIBILITY_VARIABLE_TYPES),
    )
}

fn parse_list_type(s: &str) -> R<TextListType> {
    match s {
        "NONE" => Ok(TextListType::None),
        "ORDERED" => Ok(TextListType::Ordered),
        "UNORDERED" => Ok(TextListType::Unordered),
        _ => Err(invalid(format!("unknown listType \"{s}\""))),
    }
}

fn parse_spacing_field(op: Op<'_>) -> R<String> {
    let f = String::from_utf16_lossy(&text(op, "field")?.0);
    if f != "listSpacing" && f != "paragraphSpacing" && f != "paragraphIndent" {
        return Err(invalid(format!("unknown spacing field \"{f}\"")));
    }
    Ok(f)
}

fn run_extra_op(g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        "constants" => Ok(enc_constants()),

        "copyStroke" => {
            let raw = field(op, "stroke").ok_or_else(|| invalid("missing \"stroke\""))?;
            let wrapped = Json::Arr(vec![raw.clone()]);
            let strokes = decode_strokes_field(&wrapped)?;
            let copy = extra::copy_stroke(&strokes[0]);
            Ok(encode_strokes_field(vec![copy]))
        }

        "copyStrokes" => {
            let raw = field(op, "strokes").ok_or_else(|| invalid("missing \"strokes\""))?;
            let strokes = decode_strokes_field(raw)?;
            Ok(encode_strokes_field(extra::copy_strokes(&strokes)))
        }

        "copyDerivedGlyphs" => {
            let raw = field(op, "glyphs").ok_or_else(|| invalid("missing \"glyphs\""))?;
            let glyphs = decode_glyphs_field(raw)?;
            Ok(encode_glyphs_field(extra::copy_derived_glyphs(&glyphs)))
        }

        "isShapeWithTextType" => {
            let v = field(op, "value")
                .map(json_to_js)
                .unwrap_or(JsValue::Undefined);
            let res = match &v {
                JsValue::String(u) => extra::is_shape_with_text_type(&String::from_utf16_lossy(u)),
                _ => false,
            };
            Ok(res.to_string())
        }

        "figmaDevStatusOf" => {
            let v = field(op, "stateId")
                .map(json_to_js)
                .unwrap_or(JsValue::Undefined);
            let res = match &v {
                JsValue::String(u) => {
                    let s = String::from_utf16_lossy(u);
                    extra::figma_dev_status_of(&s)
                }
                _ => None,
            };
            Ok(res.map_or_else(|| "null".into(), enc_str))
        }

        "percentLength" => {
            let len = extra::percent_length(num(op, "value")?);
            Ok(format!(
                "{{\"value\":{},\"unit\":\"PERCENT\"}}",
                enc_num(len.value)
            ))
        }

        "isUnsupportedVariableValue" => {
            let raw = field(op, "value");
            if matches!(raw, Some(Json::Null)) {
                return Err(
                    "TypeError: Cannot use 'in' operator to search for 'expression' in null".into(),
                );
            }
            // The TS check reads the `expression` property only, so a value whose other fields
            // do not fit `VariableValue` still answers.
            let is_unsup = raw.is_some_and(|j| extra::is_unsupported_js_value(&json_to_js(j)));
            Ok(is_unsup.to_string())
        }

        "generatedFrameKind" => {
            let n = node(g, op)?;
            let kind = n
                .type_
                .value()
                .copied()
                .and_then(extra::generated_frame_kind);
            Ok(match kind {
                Some(GeneratedFrameKindName::ShapeWithText) => {
                    "{\"rotates\":true,\"resizes\":true,\"strokesAndEffects\":true,\"namedByText\":true}"
                        .into()
                }
                Some(GeneratedFrameKindName::Sticky) => {
                    "{\"rotates\":false,\"resizes\":false,\"strokesAndEffects\":false,\"namedByText\":true}"
                        .into()
                }
                Some(GeneratedFrameKindName::Connector) => {
                    "{\"rotates\":false,\"resizes\":false,\"strokesAndEffects\":true,\"namedByText\":false}"
                        .into()
                }
                None => "null".into(),
            })
        }

        "generatedFrameText" => {
            let n = node(g, op)?;
            Ok(g.generated_frame_text(n)
                .map_or_else(|| UNDEFINED.into(), |id| enc_js(&id)))
        }

        "layerResizes" => {
            let n = node(g, op)?;
            let resizes = n.type_.value().copied().is_none_or(extra::layer_resizes);
            Ok(resizes.to_string())
        }

        "partBinding" => {
            let behaviour =
                json_to_js(field(op, "behaviour").ok_or_else(|| invalid("missing \"behaviour\""))?);
            let has_parts = matches!(
                &behaviour,
                JsValue::Object(o) if matches!(o.get("parts"), Some(JsValue::Object(_)))
            );
            if !has_parts {
                return Err(invalid("\"behaviour\" must have parts object"));
            }
            let part = text(op, "part")?;
            let part_s = String::from_utf16_lossy(&part.0);
            Ok(extra::part_binding(&behaviour, &part_s)
                .map_or_else(|| UNDEFINED.into(), |v| enc(&v)))
        }

        "textBinding" => {
            let behaviour =
                json_to_js(field(op, "behaviour").ok_or_else(|| invalid("missing \"behaviour\""))?);
            let has_texts = matches!(
                &behaviour,
                JsValue::Object(o) if matches!(o.get("texts"), Some(JsValue::Object(_)))
            );
            if !has_texts {
                return Err(invalid("\"behaviour\" must have texts object"));
            }
            let part = text(op, "part")?;
            let part_s = String::from_utf16_lossy(&part.0);
            Ok(extra::text_binding(&behaviour, &part_s)
                .map_or_else(|| UNDEFINED.into(), |v| enc(&v)))
        }

        "renameBehaviourProperties" => {
            let behaviour =
                json_to_js(field(op, "behaviour").ok_or_else(|| invalid("missing \"behaviour\""))?);
            let map_raw = json_to_js(field(op, "map").ok_or_else(|| invalid("missing \"map\""))?);
            if !matches!(&behaviour, JsValue::Object(_)) || !matches!(&map_raw, JsValue::Object(_))
            {
                return Err(invalid("\"behaviour\" and \"map\" must be objects"));
            }
            let mut map: HashMap<String, String> = HashMap::new();
            if let JsValue::Object(obj) = map_raw {
                for (k, v) in obj.iter() {
                    if let JsValue::String(vs) = v {
                        map.insert(String::from_utf16_lossy(k), String::from_utf16_lossy(vs));
                    }
                }
            }
            let out = extra::rename_behaviour_properties(&behaviour, |id| {
                map.get(id).cloned().unwrap_or_else(|| id.to_owned())
            });
            Ok(out.as_ref().map_or_else(|| UNDEFINED.into(), enc))
        }

        "editCommentThread" => {
            let raw_threads = field(op, "threads").ok_or_else(|| invalid("missing \"threads\""))?;
            let JsValue::Array(threads) = json_to_js(raw_threads) else {
                return Err(invalid("\"threads\" must be an array"));
            };
            let id = String::from_utf16_lossy(&text(op, "threadId")?.0);
            let now = String::from_utf16_lossy(&text(op, "now")?.0);
            let mode = String::from_utf16_lossy(&text(op, "mode")?.0);
            let mut err: Option<String> = None;
            let out = extra::edit_comment_thread(&threads, &id, &now, |thread| {
                let mut next = thread.clone();
                if let JsValue::Object(ref mut obj) = next {
                    match mode.as_str() {
                        "resolve" => {
                            obj.insert("resolved", JsValue::Bool(true));
                        }
                        "reopen" => {
                            obj.insert("resolved", JsValue::Bool(false));
                        }
                        "rename" => {
                            // `${thread.text}!` is `String()`: a missing, null, false or a
                            // number keeps its JS text rather than becoming empty.
                            let cur = js_string_of(obj.get("text"));
                            obj.insert(
                                "text",
                                JsValue::String(format!("{cur}!").encode_utf16().collect()),
                            );
                        }
                        _ => {
                            err = Some(invalid(format!(
                                "unknown editCommentThread mode \"{mode}\""
                            )));
                        }
                    }
                }
                next
            });
            if let Some(e) = err {
                return Err(e);
            }
            Ok(enc(&JsValue::Array(out)))
        }

        "normalizeDesignValue" => {
            let group = String::from_utf16_lossy(&text(op, "group")?.0);
            let value = field(op, "value")
                .map(json_to_js)
                .unwrap_or(JsValue::Undefined);
            let res = extra::normalize_design_value(&group, &value, |s| {
                sg_color::try_parse_color(s.to_owned(), None)
                    .ok()
                    .flatten()
                    .and_then(|c| sg_color::color_to_hex(c).ok())
            });
            Ok(res.map_or_else(|| "null".into(), |v| enc(&v)))
        }

        "addDesignDecision" => {
            let memory =
                json_to_js(field(op, "memory").ok_or_else(|| invalid("missing \"memory\""))?);
            let has_decisions = matches!(
                &memory,
                JsValue::Object(o) if matches!(o.get("decisions"), Some(JsValue::Array(_)))
            );
            if !has_decisions {
                return Err(invalid("\"memory\" must have decisions array"));
            }
            let decision_text = String::from_utf16_lossy(&text(op, "text")?.0);
            let author = String::from_utf16_lossy(&text(op, "author")?.0);
            let out = extra::add_design_decision(&memory, &decision_text, &author, "<hex8>");
            Ok(enc(&out))
        }

        "pinDesignExample" => {
            let memory =
                json_to_js(field(op, "memory").ok_or_else(|| invalid("missing \"memory\""))?);
            let has_examples = matches!(
                &memory,
                JsValue::Object(o) if matches!(o.get("examples"), Some(JsValue::Array(_)))
            );
            if !has_examples {
                return Err(invalid("\"memory\" must have examples array"));
            }
            let node_id = String::from_utf16_lossy(&text(op, "nodeId")?.0);
            Ok(enc(&extra::pin_design_example(&memory, &node_id)))
        }

        "clearInstanceOverrides" => {
            let id = text(op, "id")?;
            let n = g
                .node_mut(&id)
                .ok_or_else(|| invalid(format!("missing node \"{id}\"")))?;
            let Field::Value(state) = &mut n.instance_overrides else {
                return Err(invalid("node has no instanceOverrides"));
            };
            extra::clear_instance_overrides(state);
            Ok(format!(
                "{{\"selfSize\":{},\"descendantsSize\":{}}}",
                state.self_.len(),
                state.descendants.len()
            ))
        }

        "contentPluginData" => {
            let raw = field(op, "entries").ok_or_else(|| invalid("missing \"entries\""))?;
            let entries = decode_plugin_data_field(raw)?;
            let out = extra::content_plugin_data(entries.as_deref().unwrap_or(&[]));
            Ok(enc_entries(&out))
        }

        "presetAnimates" => {
            let preset =
                json_to_js(field(op, "preset").ok_or_else(|| invalid("missing \"preset\""))?);
            let motion_raw =
                json_to_js(field(op, "motion").ok_or_else(|| invalid("missing \"motion\""))?);
            let has_components = matches!(
                &preset,
                JsValue::Object(o) if matches!(o.get("components"), Some(JsValue::Array(_)))
            );
            if !has_components {
                return Err(invalid("\"preset\" must have components array"));
            }
            if !matches!(&motion_raw, JsValue::Object(_)) {
                return Err(invalid("\"motion\" must be an object"));
            }
            let mut table: HashMap<String, (bool, bool)> = HashMap::new();
            if let JsValue::Object(obj) = motion_raw {
                for (k, v) in obj.iter() {
                    if let JsValue::Object(m) = v {
                        let animates = matches!(m.get("animates"), Some(JsValue::Bool(true)));
                        let speed = matches!(m.get("speed"), Some(JsValue::Bool(true)));
                        table.insert(String::from_utf16_lossy(k), (animates, speed));
                    }
                }
            }
            Ok(extra::preset_animates(&preset, |t| table.get(t).copied()).to_string())
        }

        "paragraphIndexAt" => {
            let s = text(op, "text")?;
            let idx = extra::paragraph_index_at(&s.0, num(op, "offset")?);
            Ok(idx.to_string())
        }

        "withParagraphSpacing" => {
            let raw = field(op, "style").ok_or_else(|| invalid("missing \"style\""))?;
            let wrapped = Json::Arr(vec![raw.clone()]);
            let styles = decode_paragraphs_field(&wrapped)?.unwrap_or_default();
            let spacing_field = parse_spacing_field(op)?;
            let value = optional_num(op, "value")?;
            let out = extra::with_paragraph_spacing(&styles[0], &spacing_field, value);
            Ok(encode_paragraphs_field(Some(vec![out])))
        }

        "sharedParagraphSpacing" => {
            // The driver validates `field` before it reads the node.
            let spacing_field = parse_spacing_field(op)?;
            let n = node(g, op)?;
            let first = optional_num(op, "first")?;
            let last = optional_num(op, "last")?;
            Ok(
                extra::shared_paragraph_spacing(n, &spacing_field, first, last)
                    .map_or_else(|| "null".into(), enc_num),
            )
        }

        "paragraphStylesAfterEdit" => {
            let raw = field(op, "paragraphs").ok_or_else(|| invalid("missing \"paragraphs\""))?;
            let paragraphs = decode_paragraphs_field(raw)?.unwrap_or_default();
            let t = text(op, "text")?;
            let start = num(op, "start")?;
            let end = num(op, "end")?;
            let inserted = text(op, "inserted")?;
            let out =
                extra::paragraph_styles_after_edit(&paragraphs, &t.0, start, end, &inserted.0);
            Ok(encode_paragraphs_field(Some(out)))
        }

        "paragraphStylesInRange" => {
            let raw = field(op, "paragraphs").ok_or_else(|| invalid("missing \"paragraphs\""))?;
            let paragraphs = decode_paragraphs_field(raw)?.unwrap_or_default();
            let t = text(op, "text")?;
            let start = num(op, "start")?;
            let end = num(op, "end")?;
            let mode = String::from_utf16_lossy(&text(op, "mode")?.0);
            let spacing = if mode == "setSpacing" {
                Some(num(op, "spacing")?)
            } else {
                None
            };
            let mut err: Option<String> = None;
            let out = extra::paragraph_styles_in_range(&paragraphs, &t.0, start, end, |style| {
                let mut next = style.clone();
                match mode.as_str() {
                    "setSpacing" => {
                        next.paragraph_spacing = Field::Value(spacing.unwrap_or(0.0));
                    }
                    "clearSpacing" => {
                        next.paragraph_spacing = Field::Absent;
                    }
                    "setBullet" => {
                        next.list_type = TextListType::Unordered;
                        next.indentation = 1.0;
                    }
                    _ => {
                        err = Some(invalid(format!(
                            "unknown paragraphStylesInRange mode \"{mode}\""
                        )));
                    }
                }
                next
            });
            if let Some(e) = err {
                return Err(e);
            }
            Ok(encode_paragraphs_field(Some(out)))
        }

        "withListType" => {
            let raw = field(op, "style").ok_or_else(|| invalid("missing \"style\""))?;
            let wrapped = Json::Arr(vec![raw.clone()]);
            let styles = decode_paragraphs_field(&wrapped)?.unwrap_or_default();
            let lt = parse_list_type(&String::from_utf16_lossy(&text(op, "listType")?.0))?;
            let out = extra::with_list_type(&styles[0], lt);
            Ok(encode_paragraphs_field(Some(vec![out])))
        }

        "withIndentation" => {
            let raw = field(op, "style").ok_or_else(|| invalid("missing \"style\""))?;
            let wrapped = Json::Arr(vec![raw.clone()]);
            let styles = decode_paragraphs_field(&wrapped)?.unwrap_or_default();
            let indent = num(op, "indentation")?;
            let out = extra::with_indentation(&styles[0], indent);
            Ok(encode_paragraphs_field(Some(vec![out])))
        }

        "paragraphStylesWithoutSpacing" => {
            let raw = field(op, "paragraphs").ok_or_else(|| invalid("missing \"paragraphs\""))?;
            let paragraphs = decode_paragraphs_field(raw)?.unwrap_or_default();
            let spacing_field = parse_spacing_field(op)?;
            Ok(encode_paragraphs_field(Some(
                extra::paragraph_styles_without_spacing(&paragraphs, &spacing_field),
            )))
        }

        "paragraphStylesAfterTextChange" => {
            let raw = field(op, "paragraphs").ok_or_else(|| invalid("missing \"paragraphs\""))?;
            let paragraphs = decode_paragraphs_field(raw)?.unwrap_or_default();
            let before = text(op, "before")?;
            let after = text(op, "after")?;
            Ok(encode_paragraphs_field(Some(
                extra::paragraph_styles_after_text_change(&paragraphs, &before.0, &after.0),
            )))
        }

        "connectorLineEnds" => {
            let n = node(g, op)?;
            Ok(match g.connector_line_ends(n) {
                Some((line_id, start, end)) => format!(
                    "{{\"lineId\":{},\"start\":{{\"x\":{},\"y\":{}}},\"end\":{{\"x\":{},\"y\":{}}}}}",
                    enc_js(&line_id),
                    enc_num(start.x),
                    enc_num(start.y),
                    enc_num(end.x),
                    enc_num(end.y),
                ),
                None => "null".into(),
            })
        }

        "resolvedIconBinding" => {
            let n = node(g, op)?;
            let fb = match optional_text(op, "fallback")?
                .map(|s| String::from_utf16_lossy(&s.0))
                .as_deref()
            {
                Some("default") => Fallback::Default,
                _ => Fallback::Active,
            };
            Ok(g.resolved_icon_binding(n, fb)
                .map_or_else(|| UNDEFINED.into(), |s| enc_str(&s)))
        }

        "collectionsBoundIn" => {
            let roots: Vec<JsString> = text_list(op, "roots")?
                .into_iter()
                .map(|s| JsString(s.encode_utf16().collect()))
                .collect();
            let cols = g.collections_bound_in(&roots);
            let parts: Vec<String> = cols.iter().map(enc_js).collect();
            Ok(format!("[{}]", parts.join(",")))
        }

        _ => unreachable!(),
    }
}

const EXTRA_OPS: [&str; 33] = [
    "constants",
    "copyStroke",
    "copyStrokes",
    "copyDerivedGlyphs",
    "isShapeWithTextType",
    "figmaDevStatusOf",
    "percentLength",
    "isUnsupportedVariableValue",
    "generatedFrameKind",
    "generatedFrameText",
    "layerResizes",
    "partBinding",
    "textBinding",
    "renameBehaviourProperties",
    "editCommentThread",
    "normalizeDesignValue",
    "addDesignDecision",
    "pinDesignExample",
    "clearInstanceOverrides",
    "contentPluginData",
    "presetAnimates",
    "paragraphIndexAt",
    "withParagraphSpacing",
    "sharedParagraphSpacing",
    "paragraphStylesAfterEdit",
    "paragraphStylesInRange",
    "withListType",
    "withIndentation",
    "paragraphStylesWithoutSpacing",
    "paragraphStylesAfterTextChange",
    "connectorLineEnds",
    "resolvedIconBinding",
    "collectionsBoundIn",
];

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    if EXTRA_OPS.contains(&name) {
        return Some(run_extra_op(g, name, op));
    }
    sg_instance_ops::instance_ops(script, g, name, op)
        .or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// Port of `runExtraScript` (`extra.ts:370`).
pub fn run_extra_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, ops)
}
