//! The plain values the E8 driver passes in and out (`rust/parity/core-engine/e8.ts`): script
//! arguments as `decode` revives them, with `{"$node": id}` made a proxy, and results as
//! `encodeResult` writes them (proxies as `{"$node": id}`, object keys sorted by UTF-16 units).

use js_json::Json;
use scene_graph::types::{
    CharacterStyleOverride, Effect, Fill, FontFeature, GradientStop, JsString, NodePatch,
    SceneNode, Slot, Stroke, StyleRun, TextBoundVariablesEntry, decode_node_patch, encode_node,
};
use sg_script::encode::{UNDEFINED, enc_num, enc_units};

use crate::R;

/// Which value with no object form an argument is.
#[derive(Clone, Debug)]
pub enum OtherKind {
    BigInt(String),
    Date(String),
    Set(Vec<V>),
    Map(Vec<(V, V)>),
    Other,
}

/// A JavaScript value as the driver sees it.
#[derive(Clone, Debug)]
pub enum V {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<V>),
    /// Own keys in JavaScript property order.
    Obj(Vec<(Vec<u16>, V)>),
    /// A layer proxy (`FigmaNodeProxy`).
    Node(JsString),
    /// `figma.mixed`.
    Mixed,
    /// A function value.
    Func,
    Bytes(Vec<u8>),
    /// A `Map`, `Set`, `BigInt` or `Date` argument.
    Other(OtherKind),
}

pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub fn s(text: &str) -> V {
    V::Str(units(text))
}

pub fn obj(fields: Vec<(&str, V)>) -> V {
    V::Obj(fields.into_iter().map(|(k, v)| (units(k), v)).collect())
}

impl V {
    /// `es-toolkit`'s `isEqual`: deep, with `NaN` equal to itself.
    pub fn same(&self, other: &V) -> bool {
        match (self, other) {
            (V::Undef, V::Undef) | (V::Null, V::Null) | (V::Mixed, V::Mixed) => true,
            (V::Bool(a), V::Bool(b)) => a == b,
            (V::Num(a), V::Num(b)) => a == b || (a.is_nan() && b.is_nan()),
            (V::Str(a), V::Str(b)) => a == b,
            (V::Node(a), V::Node(b)) => a == b,
            (V::Bytes(a), V::Bytes(b)) => a == b,
            (V::Arr(a), V::Arr(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y)),
            (V::Obj(a), V::Obj(b)) => {
                a.len() == b.len()
                    && a.iter().all(|(k, x)| {
                        b.iter()
                            .find(|(kb, _)| kb == k)
                            .is_some_and(|(_, y)| x.same(y))
                    })
            }
            _ => false,
        }
    }

    /// The own property `key` of an object (`undefined` otherwise).
    pub fn get(&self, key: &str) -> V {
        match self {
            V::Obj(fields) => {
                let key = units(key);
                fields
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map_or(V::Undef, |(_, v)| v.clone())
            }
            V::Arr(items) => key
                .parse::<usize>()
                .ok()
                .filter(|i| i.to_string() == key)
                .and_then(|i| items.get(i).cloned())
                .unwrap_or(V::Undef),
            _ => V::Undef,
        }
    }

    pub fn as_str(&self) -> Option<JsString> {
        match self {
            V::Str(u) => Some(JsString(u.clone())),
            _ => None,
        }
    }

    /// JavaScript truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            V::Undef | V::Null => false,
            V::Bool(b) => *b,
            V::Num(n) => *n != 0.0 && !n.is_nan(),
            V::Str(u) => !u.is_empty(),
            _ => true,
        }
    }

    /// `String(value)` for the values a setter message prints.
    pub fn js_string(&self) -> String {
        match self {
            V::Undef => "undefined".into(),
            V::Null => "null".into(),
            V::Bool(b) => b.to_string(),
            V::Num(n) => js_json::number_to_string(*n),
            V::Str(u) => String::from_utf16_lossy(u),
            V::Arr(items) => items
                .iter()
                .map(|v| match v {
                    V::Undef | V::Null => String::new(),
                    other => other.js_string(),
                })
                .collect::<Vec<_>>()
                .join(","),
            V::Mixed => "Symbol(mixed)".into(),
            V::Func => "function".into(),
            V::Bytes(b) => b.iter().map(u8::to_string).collect::<Vec<_>>().join(","),
            V::Other(OtherKind::BigInt(digits)) => digits.clone(),
            V::Obj(_) | V::Node(_) | V::Other(_) => "[object Object]".into(),
        }
    }

    /// `typeof value` as `received()` names it.
    pub fn type_name(&self) -> &'static str {
        match self {
            V::Undef => "undefined",
            V::Null => "object",
            V::Bool(_) => "boolean",
            V::Num(_) => "number",
            V::Str(_) => "string",
            V::Func => "function",
            V::Other(OtherKind::BigInt(_)) => "bigint",
            V::Mixed => "symbol",
            _ => "object",
        }
    }
}

fn marker<'a>(entries: &'a [(Vec<u16>, Json)], key: &str) -> Option<&'a Json> {
    match entries {
        [(k, v)] if *k == units(key) => Some(v),
        _ => None,
    }
}

/// `decode(value)` of `core/codec.ts`, then `revive` of `e8.ts` when `revive` is set.
pub fn decode(value: &Json, revive: bool) -> V {
    match value {
        Json::Null => V::Null,
        Json::Bool(b) => V::Bool(*b),
        Json::Num(n) => V::Num(*n),
        Json::Str(u) => V::Str(u.clone()),
        Json::Arr(items) => V::Arr(items.iter().map(|i| decode(i, revive)).collect()),
        Json::Obj(entries) => {
            if let Some(inner) = marker(entries, "$undefined")
                && *inner == Json::Bool(true)
            {
                return V::Undef;
            }
            if let Some(Json::Str(n)) = marker(entries, "$num") {
                match String::from_utf16_lossy(n).as_str() {
                    "NaN" => return V::Num(f64::NAN),
                    "Infinity" => return V::Num(f64::INFINITY),
                    "-Infinity" => return V::Num(f64::NEG_INFINITY),
                    "-0" => return V::Num(-0.0),
                    _ => {}
                }
            }
            for key in ["$bytes", "$buffer"] {
                if let Some(Json::Arr(items)) = marker(entries, key) {
                    let bytes: Option<Vec<u8>> = items
                        .iter()
                        .map(|i| match i {
                            Json::Num(n) if n.fract() == 0.0 && (0.0..=255.0).contains(n) =>
                            {
                                #[expect(
                                    clippy::cast_possible_truncation,
                                    clippy::cast_sign_loss,
                                    reason = "checked byte"
                                )]
                                Some(*n as u8)
                            }
                            _ => None,
                        })
                        .collect();
                    if let Some(bytes) = bytes {
                        // `revive` rebuilds every non-array object from its own keys: a byte
                        // array's are its indices (`e8.ts` `revive`, not `decode`).
                        if revive {
                            return V::Obj(
                                bytes
                                    .iter()
                                    .enumerate()
                                    .map(|(index, byte)| {
                                        (units(&index.to_string()), V::Num(*byte as f64))
                                    })
                                    .collect(),
                            );
                        }
                        return V::Bytes(bytes);
                    }
                }
            }
            if let Some(Json::Arr(items)) = marker(entries, "$utf16") {
                let unit_list: Option<Vec<u16>> = items
                    .iter()
                    .map(|i| match i {
                        Json::Num(n) if n.fract() == 0.0 && (0.0..=65535.0).contains(n) =>
                        {
                            #[expect(
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss,
                                reason = "checked unit"
                            )]
                            Some(*n as u16)
                        }
                        _ => None,
                    })
                    .collect();
                if let Some(u) = unit_list {
                    return V::Str(u);
                }
            }
            if let Some(Json::Obj(inner)) = marker(entries, "$object") {
                return V::Obj(
                    inner
                        .iter()
                        .map(|(k, v)| (k.clone(), decode(v, revive)))
                        .collect(),
                );
            }
            if let Some(Json::Str(digits)) = marker(entries, "$bigint") {
                return V::Other(OtherKind::BigInt(String::from_utf16_lossy(digits)));
            }
            // `revive` (`e8.ts`) rebuilds every non-array object from its own enumerable keys:
            // a Set, a Map and a Date have none, so the API sees a plain empty object there.
            if let Some(Json::Str(text)) = marker(entries, "$date") {
                if revive {
                    return V::Obj(Vec::new());
                }
                return V::Other(OtherKind::Date(String::from_utf16_lossy(text)));
            }
            if let Some(Json::Arr(items)) = marker(entries, "$set") {
                if revive {
                    return V::Obj(Vec::new());
                }
                return V::Other(OtherKind::Set(
                    items.iter().map(|item| decode(item, revive)).collect(),
                ));
            }
            if let Some(Json::Obj(pairs)) = marker(entries, "$map") {
                if revive {
                    return V::Obj(Vec::new());
                }
                let mut entries = Vec::new();
                for (_, pair) in pairs {
                    if let Json::Arr(items) = pair
                        && let [key, value] = items.as_slice()
                    {
                        entries.push((decode(key, revive), decode(value, revive)));
                    }
                }
                return V::Other(OtherKind::Map(entries));
            }
            if revive && let Some(Json::Str(id)) = marker(entries, "$node") {
                return V::Node(JsString(id.clone()));
            }
            V::Obj(
                entries
                    .iter()
                    .map(|(k, v)| (k.clone(), decode(v, revive)))
                    .collect(),
            )
        }
    }
}

/// `JSON.stringify` of a tool result's value, with each object's keys in the order the value holds
/// them (TS's insertion order): undefined object properties are omitted, `-0` is `0` and NaN or
/// an infinity is `null`.
pub fn encode_ordered(value: &V) -> Result<String, String> {
    Ok(match value {
        V::Undef | V::Null => "null".to_owned(),
        V::Bool(b) => b.to_string(),
        V::Num(n) => {
            let clean = if *n == 0.0 { 0.0 } else { *n };
            if clean.is_nan() || clean.is_infinite() {
                "null".to_owned()
            } else {
                enc_num(clean)
            }
        }
        V::Str(u) => enc_units(u),
        V::Arr(items) => format!(
            "[{}]",
            items
                .iter()
                .map(encode_ordered)
                .collect::<Result<Vec<_>, _>>()?
                .join(",")
        ),
        V::Obj(fields) => {
            let mut parts: Vec<String> = Vec::new();
            for (k, v) in fields {
                if matches!(v, V::Undef) {
                    continue;
                }
                parts.push(format!("{}:{}", enc_units(k), encode_ordered(v)?));
            }
            format!("{{{}}}", parts.join(","))
        }
        V::Node(id) => format!("{{\"$node\":{}}}", enc_units(&id.0)),
        V::Mixed => r#"{"$mixed":true}"#.to_owned(),
        V::Func => r#"{"$function":true}"#.to_owned(),
        V::Bytes(b) => format!(
            "[{}]",
            b.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
        ),
        V::Other(OtherKind::Date(text)) => {
            if text == "Invalid" {
                "null".to_owned()
            } else {
                match serde_json::to_string(text) {
                    Ok(quoted) => quoted,
                    Err(_) => "null".to_owned(),
                }
            }
        }
        V::Other(OtherKind::Set(_) | OtherKind::Map(_)) => "{}".to_owned(),
        V::Other(OtherKind::BigInt(_)) => {
            return Err("TypeError: Do not know how to serialize a BigInt".to_owned());
        }
        V::Other(OtherKind::Other) => "null".to_owned(),
    })
}

/// `encodeResult(api, value)` of `e8.ts`.
pub fn encode(value: &V) -> String {
    match value {
        V::Undef => UNDEFINED.into(),
        V::Null => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Num(n) => enc_num(*n),
        V::Str(u) => enc_units(u),
        V::Arr(items) => format!(
            "[{}]",
            items.iter().map(encode).collect::<Vec<_>>().join(",")
        ),
        V::Obj(fields) => {
            let mut sorted: Vec<&(Vec<u16>, V)> = fields.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            let parts: Vec<String> = sorted
                .iter()
                .map(|(k, v)| format!("{}:{}", enc_units(k), encode(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        V::Node(id) => format!("{{\"$node\":{}}}", enc_units(&id.0)),
        V::Mixed => r#"{"$mixed":true}"#.into(),
        V::Func => r#"{"$function":true}"#.into(),
        V::Bytes(b) => format!(
            "{{\"$bytes\":[{}]}}",
            b.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
        ),
        V::Other(_) => "{}".into(),
    }
}

/// `value` as marker JSON text in its own key order, for the typed patch decoder.
pub fn marker_json(value: &V) -> String {
    match value {
        V::Undef => UNDEFINED.into(),
        V::Null | V::Other(_) | V::Mixed | V::Func | V::Node(_) => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Num(n) => enc_num(*n),
        V::Str(u) => enc_units(u),
        V::Arr(items) => format!(
            "[{}]",
            items.iter().map(marker_json).collect::<Vec<_>>().join(",")
        ),
        V::Obj(fields) => {
            let parts: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{}:{}", enc_units(k), marker_json(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        V::Bytes(b) => format!(
            "{{\"$bytes\":[{}]}}",
            b.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
        ),
    }
}

/// The order TS's `CharacterStyleOverride` interface declares its fields in.
const STYLE_ORDER: [&str; 24] = [
    "fontWeight",
    "italic",
    "fontStyle",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationThickness",
    "textDecorationFills",
    "textDecorationSkipInk",
    "textUnderlineOffset",
    "fontSize",
    "fontFamily",
    "letterSpacing",
    "lineHeight",
    "fills",
    "fontVariations",
    "opticalSizeFromFontSize",
    "fontFeatures",
    "textLanguage",
    "textCase",
    "hyperlink",
    "textStyleId",
    "fillStyleId",
    "boundVariables",
    "variableBindingScales",
];

/// The order TS's `Fill` interface declares its fields in.
const FILL_ORDER: [&str; 26] = [
    "type",
    "color",
    "opacity",
    "visible",
    "blendMode",
    "gradientStops",
    "gradientTransform",
    "meshColumns",
    "meshRows",
    "meshPoints",
    "imageHash",
    "imageScaleMode",
    "imageTransform",
    "imageRotation",
    "filters",
    "sourceNodeId",
    "scale",
    "spacing",
    "patternSpacing",
    "patternTileType",
    "verticalAlignment",
    "horizontalAlignment",
    "noiseType",
    "density",
    "noiseSize",
    "customEffectId",
];

const SHADOW_ORDER: [&str; 8] = [
    "type",
    "color",
    "offset",
    "radius",
    "spread",
    "visible",
    "blendMode",
    "showShadowBehindNode",
];
const NOISE_ORDER: [&str; 5] = ["type", "color", "visible", "blendMode", "noise"];
const TEXTURE_ORDER: [&str; 6] = ["type", "color", "radius", "visible", "blendMode", "texture"];
const SHADER_ORDER: [&str; 6] = [
    "type",
    "source",
    "uniforms",
    "uniformBindings",
    "visible",
    "blendMode",
];
const NOISE_PARAMS_ORDER: [&str; 6] = [
    "noiseType",
    "noiseSize",
    "density",
    "secondaryColor",
    "opacity",
    "seed",
];
const TEXTURE_PARAMS_ORDER: [&str; 3] = ["noiseSize", "clipToShape", "seed"];
const PARAGRAPH_ORDER: [&str; 5] = [
    "listType",
    "indentation",
    "listSpacing",
    "paragraphSpacing",
    "paragraphIndent",
];

fn static_order(stored: &[&'static str], fallback: &[&'static str]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for key in stored.iter().chain(fallback) {
        if !out.contains(key) {
            out.push(*key);
        }
    }
    out
}

/// Reorders an object's own keys to `order`, then the rest in their existing order.
fn reorder(value: V, order: &[&str]) -> V {
    let V::Obj(fields) = value else {
        return value;
    };
    let mut old: Vec<(Vec<u16>, Option<V>)> = fields
        .into_iter()
        .map(|(key, value)| (key, Some(value)))
        .collect();
    let mut out: Vec<(Vec<u16>, V)> = Vec::with_capacity(old.len());
    for key in order {
        let name = units(key);
        if let Some(entry) = old
            .iter_mut()
            .find(|(name2, v)| *name2 == name && v.is_some())
            && let Some(value) = entry.1.take()
        {
            out.push((entry.0.clone(), value));
        }
    }
    for (key, value) in old {
        if let Some(value) = value {
            out.push((key, value));
        }
    }
    V::Obj(out)
}

fn map_field(value: V, field: &str, f: impl FnOnce(V) -> V) -> V {
    let V::Obj(mut fields) = value else {
        return value;
    };
    let name = units(field);
    if let Some(slot) = fields.iter_mut().find(|(key, _)| *key == name) {
        let inner = std::mem::replace(&mut slot.1, V::Undef);
        slot.1 = f(inner);
    }
    V::Obj(fields)
}

pub(crate) fn order_color_object(value: V) -> V {
    reorder(value, &["r", "g", "b", "a"])
}

fn order_vector(value: V) -> V {
    reorder(value, &["x", "y"])
}

fn order_text_length_value(value: V, order: &scene_graph::types::KeyOrder) -> V {
    if matches!(value, V::Obj(_)) {
        reorder(value, &static_order(&order.0, &["value", "unit"]))
    } else {
        value
    }
}

fn order_gradient_stop(value: V, stop: &GradientStop) -> V {
    let value = reorder(
        value,
        &static_order(&stop.key_order.0, &["color", "position"]),
    );
    map_field(value, "color", order_color_object)
}

fn order_fill(value: V, fill: &Fill) -> V {
    let value = reorder(value, &static_order(&fill.key_order.0, &FILL_ORDER));
    order_paint_members(value, fill.gradient_stops.value())
}

/// A stroke is its paint, then the keys of its line.
fn order_stroke(value: V, stroke: &Stroke) -> V {
    let mut order = FILL_ORDER.to_vec();
    order.extend(["weight", "align", "cap", "join", "dashPattern"]);
    let value = reorder(value, &static_order(&stroke.key_order.0, &order));
    order_paint_members(value, stroke.gradient_stops.value())
}

fn order_strokes(value: V, strokes: Option<&[Stroke]>) -> V {
    let V::Arr(mut items) = value else {
        return value;
    };
    for (item, stroke) in items.iter_mut().zip(strokes.unwrap_or_default()) {
        let inner = std::mem::replace(item, V::Undef);
        *item = order_stroke(inner, stroke);
    }
    V::Arr(items)
}

/// The objects a fill's or a stroke's paint holds, in their own orders.
fn order_paint_members(value: V, stops: Option<&Vec<GradientStop>>) -> V {
    let V::Obj(mut fields) = value else {
        return value;
    };
    for (key, slot) in &mut fields {
        let name = String::from_utf16_lossy(key);
        match name.as_str() {
            "color" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_color_object(inner);
            }
            "gradientStops" => {
                if let (V::Arr(items), Some(stops)) = (&mut *slot, stops) {
                    for (item, stop) in items.iter_mut().zip(stops.iter()) {
                        let inner = std::mem::replace(item, V::Undef);
                        *item = order_gradient_stop(inner, stop);
                    }
                }
            }
            "patternSpacing" | "noiseSize" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_vector(inner);
            }
            _ => {}
        }
    }
    V::Obj(fields)
}

fn order_fill_list(value: V, fills: Option<&[Fill]>) -> V {
    let V::Arr(mut items) = value else {
        return value;
    };
    if let Some(fills) = fills {
        for (item, fill) in items.iter_mut().zip(fills.iter()) {
            let inner = std::mem::replace(item, V::Undef);
            *item = order_fill(inner, fill);
        }
    }
    V::Arr(items)
}

fn order_font_feature(value: V, feature: Option<&FontFeature>) -> V {
    let order = match feature {
        Some(feature) => static_order(&feature.key_order.0, &["tag", "enabled"]),
        None => vec!["tag", "enabled"],
    };
    reorder(value, &order)
}

fn order_font_features(value: V, features: Option<&[FontFeature]>) -> V {
    let V::Arr(mut items) = value else {
        return value;
    };
    for (index, item) in items.iter_mut().enumerate() {
        let inner = std::mem::replace(item, V::Undef);
        *item = order_font_feature(inner, features.and_then(|list| list.get(index)));
    }
    V::Arr(items)
}

fn bound_key(entry: &TextBoundVariablesEntry) -> &'static str {
    match entry {
        TextBoundVariablesEntry::Fontfamily(_) => "fontFamily",
        TextBoundVariablesEntry::Fontsize(_) => "fontSize",
        TextBoundVariablesEntry::Fontstyle(_) => "fontStyle",
        TextBoundVariablesEntry::Fontweight(_) => "fontWeight",
        TextBoundVariablesEntry::Letterspacing(_) => "letterSpacing",
        TextBoundVariablesEntry::Lineheight(_) => "lineHeight",
        TextBoundVariablesEntry::Paragraphindent(_) => "paragraphIndent",
        TextBoundVariablesEntry::Paragraphspacing(_) => "paragraphSpacing",
    }
}

fn order_style_value(value: V, style: &CharacterStyleOverride) -> V {
    let mut keys = style.key_order.0.clone();
    for key in STYLE_ORDER {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let value = reorder(value, &keys);
    let V::Obj(mut fields) = value else {
        return value;
    };
    for (key, slot) in &mut fields {
        let name = String::from_utf16_lossy(key);
        match name.as_str() {
            "letterSpacing" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_text_length_value(inner, &style.text_length_orders.letter_spacing);
            }
            "lineHeight" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_text_length_value(inner, &style.text_length_orders.line_height);
            }
            "fills" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_fill_list(inner, style.fills.value().map(Vec::as_slice));
            }
            "textDecorationFills" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_fill_list(
                    inner,
                    style.text_decoration_fills.value().map(Vec::as_slice),
                );
            }
            "fontFeatures" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_font_features(inner, style.font_features.value().map(Vec::as_slice));
            }
            "fontVariations" => {
                let inner = std::mem::replace(slot, V::Undef);
                if let V::Arr(mut items) = inner {
                    for item in &mut items {
                        let value = std::mem::replace(item, V::Undef);
                        *item = reorder(value, &["axis", "value"]);
                    }
                    *slot = V::Arr(items);
                }
            }
            "hyperlink" => {
                let inner = std::mem::replace(slot, V::Undef);
                if matches!(inner, V::Obj(_)) {
                    *slot = reorder(inner, &["type", "value"]);
                }
            }
            "boundVariables" => {
                let inner = std::mem::replace(slot, V::Undef);
                if let (V::Obj(_), Some(bound)) = (&inner, style.bound_variables.value()) {
                    let order: Vec<&str> = bound.0.iter().map(|entry| bound_key(entry)).collect();
                    *slot = reorder(inner, &order);
                }
            }
            "variableBindingScales" => {
                let inner = std::mem::replace(slot, V::Undef);
                if let (V::Obj(_), Some(scales)) = (&inner, style.variable_binding_scales.value()) {
                    let order: Vec<&str> = scales.0.iter().map(|entry| entry.key()).collect();
                    *slot = reorder(inner, &order);
                }
            }
            _ => {}
        }
    }
    V::Obj(fields)
}

fn order_style_run(value: V, run: &StyleRun) -> V {
    let value = reorder(value, &["start", "length", "style"]);
    map_field(value, "style", |style| order_style_value(style, &run.style))
}

fn order_style_runs(value: V, runs: Option<&[StyleRun]>) -> V {
    let V::Arr(mut items) = value else {
        return value;
    };
    for (index, item) in items.iter_mut().enumerate() {
        if let Some(run) = runs.and_then(|list| list.get(index)) {
            let inner = std::mem::replace(item, V::Undef);
            *item = order_style_run(inner, run);
        } else {
            let inner = std::mem::replace(item, V::Undef);
            *item = reorder(inner, &["start", "length", "style"]);
        }
    }
    V::Arr(items)
}

fn order_paragraph(value: V) -> V {
    reorder(value, &PARAGRAPH_ORDER)
}

fn order_noise_params(value: V, params: &scene_graph::types::NoiseEffectParams) -> V {
    let value = reorder(
        value,
        &static_order(&params.key_order.0, &NOISE_PARAMS_ORDER),
    );
    let value = map_field(value, "noiseSize", order_vector);
    map_field(value, "secondaryColor", order_color_object)
}

fn order_texture_params(value: V, params: &scene_graph::types::TextureEffectParams) -> V {
    let value = reorder(
        value,
        &static_order(&params.key_order.0, &TEXTURE_PARAMS_ORDER),
    );
    map_field(value, "noiseSize", order_vector)
}

fn order_effect(value: V, effect: &Effect) -> V {
    match effect {
        Effect::ShadowEffect(effect) => {
            let value = reorder(value, &static_order(&effect.key_order.0, &SHADOW_ORDER));
            let value = map_field(value, "color", order_color_object);
            map_field(value, "offset", order_vector)
        }
        Effect::NoiseEffect(effect) => {
            let value = reorder(value, &static_order(&effect.key_order.0, &NOISE_ORDER));
            let value = map_field(value, "color", order_color_object);
            map_field(value, "noise", |noise| {
                order_noise_params(noise, &effect.noise)
            })
        }
        Effect::TextureEffect(effect) => {
            let value = reorder(value, &static_order(&effect.key_order.0, &TEXTURE_ORDER));
            let value = map_field(value, "color", order_color_object);
            map_field(value, "texture", |texture| {
                order_texture_params(texture, &effect.texture)
            })
        }
        Effect::ShaderEffect(effect) => {
            reorder(value, &static_order(&effect.key_order.0, &SHADER_ORDER))
        }
    }
}

fn order_effects(value: V, effects: Option<&[Effect]>) -> V {
    let V::Arr(mut items) = value else {
        return value;
    };
    for (index, item) in items.iter_mut().enumerate() {
        if let Some(effect) = effects.and_then(|list| list.get(index)) {
            let inner = std::mem::replace(item, V::Undef);
            *item = order_effect(inner, effect);
        }
    }
    V::Arr(items)
}

/// Puts the node's plain-object fields in TS's insertion order.
fn order_node_value(value: &mut V, node: &SceneNode) {
    let V::Obj(fields) = value else {
        return;
    };
    for (key, slot) in fields {
        let name = String::from_utf16_lossy(key);
        match name.as_str() {
            "effects" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_effects(inner, node.effects.value().map(Vec::as_slice));
            }
            "fills" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_fill_list(inner, node.fills.value().map(Vec::as_slice));
            }
            "strokes" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_strokes(inner, node.strokes.value().map(Vec::as_slice));
            }
            "textDecorationFills" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot =
                    order_fill_list(inner, node.text_decoration_fills.value().map(Vec::as_slice));
            }
            "fontFeatures" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_font_features(inner, node.font_features.value().map(Vec::as_slice));
            }
            "styleRuns" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_style_runs(inner, node.style_runs.value().map(Vec::as_slice));
            }
            "textParagraphs" => {
                let inner = std::mem::replace(slot, V::Undef);
                if let V::Arr(items) = inner {
                    *slot = V::Arr(items.into_iter().map(order_paragraph).collect());
                }
            }
            "lineHeight" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_text_length_value(inner, &node.text_length_orders.line_height);
            }
            "letterSpacing" => {
                let inner = std::mem::replace(slot, V::Undef);
                *slot = order_text_length_value(inner, &node.text_length_orders.letter_spacing);
            }
            _ => {}
        }
    }
}

/// Every field of `node` as a plain object, as the TS node object holds them.
pub fn node_object(node: &SceneNode) -> V {
    let text: Vec<u16> = encode_node(node).encode_utf16().collect();
    let mut value = js_json::parse(&text).map_or(V::Undef, |json| decode(&json, false));
    order_node_value(&mut value, node);
    value
}

/// The field `name` of `node` (`node[name]`).
pub fn node_field(node: &SceneNode, name: &str) -> V {
    node_object(node).get(name)
}

/// A patch object as the typed `NodePatch`; a value the node types reject fails the checker's way.
pub fn to_patch(fields: &V) -> R<NodePatch> {
    decode_node_patch(&marker_json(fields))
}

/// A typed patch as a plain object in its key order.
pub fn from_patch(patch: &NodePatch) -> V {
    let text: Vec<u16> = scene_graph::types::encode_node_patch(patch)
        .encode_utf16()
        .collect();
    let mut value = js_json::parse(&text).map_or(V::Obj(Vec::new()), |json| decode(&json, false));
    for field in &patch.0 {
        match field {
            scene_graph::types::NodeField::Styleruns(Slot::Value(runs)) => {
                transform_field(&mut value, "styleRuns", |v| {
                    order_style_runs(v, Some(runs.as_slice()))
                });
            }
            scene_graph::types::NodeField::Fills(Slot::Value(fills)) => {
                transform_field(&mut value, "fills", |v| {
                    order_fill_list(v, Some(fills.as_slice()))
                });
            }
            scene_graph::types::NodeField::Strokes(Slot::Value(strokes)) => {
                transform_field(&mut value, "strokes", |v| {
                    order_strokes(v, Some(strokes.as_slice()))
                });
            }
            scene_graph::types::NodeField::Textdecorationfills(Slot::Value(fills)) => {
                transform_field(&mut value, "textDecorationFills", |v| {
                    order_fill_list(v, Some(fills.as_slice()))
                });
            }
            scene_graph::types::NodeField::Effects(Slot::Value(effects)) => {
                transform_field(&mut value, "effects", |v| {
                    order_effects(v, Some(effects.as_slice()))
                });
            }
            scene_graph::types::NodeField::Fontfeatures(Slot::Value(features)) => {
                transform_field(&mut value, "fontFeatures", |v| {
                    order_font_features(v, Some(features.as_slice()))
                });
            }
            scene_graph::types::NodeField::Lineheight(Slot::Value(Some(ordered))) => {
                let order = ordered.key_order.clone();
                transform_field(&mut value, "lineHeight", |inner| {
                    order_text_length_value(inner, &order)
                });
            }
            scene_graph::types::NodeField::Letterspacing(Slot::Value(ordered)) => {
                let order = ordered.key_order.clone();
                transform_field(&mut value, "letterSpacing", |inner| {
                    order_text_length_value(inner, &order)
                });
            }
            _ => {}
        }
    }
    value
}

fn transform_field(value: &mut V, key: &str, f: impl FnOnce(V) -> V) {
    let V::Obj(fields) = value else {
        return;
    };
    let name = units(key);
    if let Some(slot) = fields.iter_mut().find(|(k, _)| *k == name) {
        let inner = std::mem::replace(&mut slot.1, V::Undef);
        slot.1 = f(inner);
    }
}

/// `Object.assign(into, from)`: existing keys keep their place, new ones go last.
pub fn assign(into: &mut Vec<(Vec<u16>, V)>, from: &V) {
    let V::Obj(fields) = from else { return };
    for (k, v) in fields {
        match into.iter_mut().find(|(key, _)| key == k) {
            Some(slot) => slot.1 = v.clone(),
            None => into.push((k.clone(), v.clone())),
        }
    }
}
