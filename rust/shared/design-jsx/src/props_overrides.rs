//! `applyEffectOverrides` (`packages/design-jsx/src/overrides/effects.ts:105`) and
//! `propsToOverrides` (`packages/design-jsx/src/props-overrides.ts:501`).

use indexmap::IndexSet;
use js_value::{JsObject, JsValue, ops};
use serde_json::Value;
use valibot::{self as vb, Item, Schema};

use crate::enums::{
    BLEND_MODE, TEXT_ALIGN, TEXT_ALIGN_VERTICAL, TEXT_CASE, TEXT_DECORATION, parse_lowercase,
};
use crate::overrides::{
    apply_size_overrides, apply_state_overrides, apply_stroke_overrides, design_jsx_prop,
};
use crate::overrides_fills::{
    AUTO, apply_text_detail_overrides, fill_from_value, is_color, is_fill_value,
};
use crate::schema::parse_script_input;
use crate::values::{get, n, s};

const TEXT_AUTO_RESIZE: &[&str] = &["NONE", "HEIGHT", "WIDTH_AND_HEIGHT", "TRUNCATE"];
const TEXT_DIRECTION: &[&str] = &["AUTO", "LTR", "RTL"];
const SHADOW_TYPES: &[&str] = &["DROP_SHADOW", "INNER_SHADOW"];
const BLUR_TYPES: &[&str] = &["LAYER_BLUR", "BACKGROUND_BLUR", "FOREGROUND_BLUR"];

fn js_from_serde(v: &Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&v.to_string())
}

fn serde_from_js(v: &JsValue) -> Result<Value, String> {
    serde_json::from_str(&js_value::to_marker_json(v)).map_err(|e| e.to_string())
}

fn finite() -> Schema {
    vb::pipe(vb::number(), [vb::finite().into()])
}

fn color_schema() -> Schema {
    vb::object([
        ("r", finite()),
        ("g", finite()),
        ("b", finite()),
        ("a", finite()),
    ])
}

fn text_length_prop(value: &JsValue) -> JsValue {
    match value {
        JsValue::Number(v) if v.is_finite() => {
            let mut obj = JsObject::new();
            obj.insert("value", n(*v));
            obj.insert("unit", s("PIXELS"));
            JsValue::Object(obj)
        }
        JsValue::String(units) => {
            let text = String::from_utf16_lossy(units);
            if let Some(prefix) = text.strip_suffix('%')
                && let Ok(v) = prefix.trim().parse::<f64>()
                && v.is_finite()
            {
                let mut obj = JsObject::new();
                obj.insert("value", n(v));
                obj.insert("unit", s("PERCENT"));
                return JsValue::Object(obj);
            }
            JsValue::Undefined
        }
        _ => JsValue::Undefined,
    }
}

fn truthy(v: &JsValue) -> bool {
    match v {
        JsValue::Undefined | JsValue::Null => false,
        JsValue::Bool(b) => *b,
        JsValue::Number(x) => *x != 0.0 && !x.is_nan(),
        JsValue::String(u) => !u.is_empty(),
        _ => true,
    }
}

fn enum_prop(table: &'static [&'static str]) -> Schema {
    let check = vb::check(move |value| parse_lowercase(table, value).is_some());
    let map = vb::transform(move |value| parse_lowercase(table, &value).map_or(value, s));
    vb::pipe(vb::unknown(), [Item::Action(check), Item::Action(map)])
}

fn offset_schema() -> Schema {
    vb::object([("x", vb::optional(finite())), ("y", vb::optional(finite()))])
}

fn shadow_effect_schema(kind: &'static str) -> Schema {
    vb::object([
        ("type", vb::literal(s(kind))),
        ("color", color_schema()),
        ("radius", finite()),
        ("offset", vb::optional(offset_schema())),
        ("spread", vb::optional_with(finite(), n(0.0))),
        (
            "visible",
            vb::optional_with(vb::boolean(), JsValue::Bool(true)),
        ),
        ("blendMode", vb::optional(enum_prop(BLEND_MODE))),
        ("showShadowBehindNode", vb::optional(vb::boolean())),
    ])
}

fn blur_effect_schema(kind: &'static str) -> Schema {
    vb::object([
        ("type", vb::literal(s(kind))),
        ("color", vb::optional(color_schema())),
        ("radius", finite()),
        ("offset", vb::optional(offset_schema())),
        ("spread", vb::optional_with(finite(), n(0.0))),
        (
            "visible",
            vb::optional_with(vb::boolean(), JsValue::Bool(true)),
        ),
        ("blendMode", vb::optional(enum_prop(BLEND_MODE))),
        ("showShadowBehindNode", vb::optional(vb::boolean())),
    ])
}

fn shader_effect_schema() -> Schema {
    let source = vb::pipe(vb::string(), vec![vb::min_length(1.0).into()]);
    vb::object([
        ("type", vb::literal(s("SHADER"))),
        ("source", source),
        (
            "uniforms",
            vb::optional(vb::record(
                vb::string(),
                sg_shaders::shader_uniform_value_schema(),
            )),
        ),
        (
            "uniformBindings",
            vb::optional(vb::record(vb::string(), vb::string())),
        ),
        (
            "visible",
            vb::optional_with(vb::boolean(), JsValue::Bool(true)),
        ),
        ("blendMode", vb::optional(enum_prop(BLEND_MODE))),
    ])
}

fn effects_schema() -> Schema {
    vb::array(vb::variant(
        "type",
        [
            shadow_effect_schema("DROP_SHADOW"),
            shadow_effect_schema("INNER_SHADOW"),
            blur_effect_schema("LAYER_BLUR"),
            blur_effect_schema("BACKGROUND_BLUR"),
            blur_effect_schema("FOREGROUND_BLUR"),
            shader_effect_schema(),
        ],
    ))
}

fn transparent_color() -> JsValue {
    let mut c = JsObject::new();
    c.insert("r", n(0.0));
    c.insert("g", n(0.0));
    c.insert("b", n(0.0));
    c.insert("a", n(0.0));
    JsValue::Object(c)
}

fn black_color() -> JsValue {
    let mut c = JsObject::new();
    c.insert("r", n(0.0));
    c.insert("g", n(0.0));
    c.insert("b", n(0.0));
    c.insert("a", n(1.0));
    JsValue::Object(c)
}

fn make_offset(x: f64, y: f64) -> JsValue {
    let mut o = JsObject::new();
    o.insert("x", n(x));
    o.insert("y", n(y));
    JsValue::Object(o)
}

fn for_normalize_and_normalize(effect: &JsValue) -> Result<JsValue, String> {
    let kind = match get(effect, "type")? {
        JsValue::String(u) => String::from_utf16_lossy(&u),
        _ => String::new(),
    };
    let mut out = JsObject::new();
    out.insert("type", s(&kind));

    if kind == "SHADER" {
        out.insert("source", get(effect, "source")?);
        out.insert("visible", get(effect, "visible")?);
        let uniforms = get(effect, "uniforms")?;
        if !matches!(uniforms, JsValue::Undefined) {
            out.insert("uniforms", uniforms);
        }
        let bindings = get(effect, "uniformBindings")?;
        if !matches!(bindings, JsValue::Undefined) {
            out.insert("uniformBindings", bindings);
        }
        let blend = get(effect, "blendMode")?;
        if !matches!(blend, JsValue::Undefined) {
            out.insert("blendMode", blend);
        }
        return Ok(JsValue::Object(out));
    }

    let color = get(effect, "color")?;
    out.insert(
        "color",
        if matches!(color, JsValue::Undefined) {
            transparent_color()
        } else {
            color
        },
    );
    out.insert("radius", get(effect, "radius")?);
    out.insert("spread", get(effect, "spread")?);
    out.insert("visible", get(effect, "visible")?);

    let is_shadow = SHADOW_TYPES.contains(&kind.as_str());
    let (fx, fy) = if is_shadow { (0.0, 4.0) } else { (0.0, 0.0) };
    let offset = get(effect, "offset")?;
    let (ox, oy) = if let JsValue::Object(map) = &offset {
        let x = match map.get("x") {
            Some(JsValue::Number(v)) if v.is_finite() => *v,
            _ => fx,
        };
        let y = match map.get("y") {
            Some(JsValue::Number(v)) if v.is_finite() => *v,
            _ => fy,
        };
        (x, y)
    } else {
        (fx, fy)
    };
    out.insert("offset", make_offset(ox, oy));

    let blend = get(effect, "blendMode")?;
    if !matches!(blend, JsValue::Undefined) {
        out.insert("blendMode", blend);
    }
    let behind = get(effect, "showShadowBehindNode")?;
    if !matches!(behind, JsValue::Undefined) {
        out.insert("showShadowBehindNode", behind);
    }
    let _ = BLUR_TYPES;
    Ok(JsValue::Object(out))
}

fn split_layers(value: &str) -> Vec<String> {
    let mut layers = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, character) in value.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                layers.push(value[start..index].trim().to_owned());
                start = index + 1;
            }
            _ => {}
        }
    }
    let last = value[start..].trim();
    if !last.is_empty() {
        layers.push(last.to_owned());
    }
    layers
}

fn parse_css_shadows(value: &str, profile: &str) -> Result<Vec<JsValue>, String> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for layer in split_layers(value) {
        let Ok(words) = sg_css::split_css_value(layer) else {
            continue;
        };
        let mut inset = false;
        let mut color: Option<JsValue> = None;
        let mut lengths: Vec<f64> = Vec::new();
        let mut valid = true;
        for word in words {
            if word.eq_ignore_ascii_case("inset") {
                inset = true;
                continue;
            }
            if let Some(len) = sg_css::parse_css_number(Some(word.clone()))? {
                lengths.push(len);
                continue;
            }
            let parsed_color = sg_color::try_parse_color(word, Some(profile.to_owned()))?;
            let Some(c_val) = parsed_color else {
                valid = false;
                break;
            };
            if color.is_some() {
                valid = false;
                break;
            }
            color = Some(js_from_serde(&c_val)?);
        }
        if !valid || lengths.len() < 2 || lengths.len() > 4 {
            continue;
        }
        if let Some(ref c) = color
            && let JsValue::Number(a) = get(c, "a")?
            && a == 0.0
        {
            continue;
        }
        let x = lengths.first().copied().unwrap_or(0.0);
        let y = lengths.get(1).copied().unwrap_or(0.0);
        let radius = lengths.get(2).copied().unwrap_or(0.0);
        let spread = lengths.get(3).copied().unwrap_or(0.0);
        let mut eff = JsObject::new();
        eff.insert(
            "type",
            s(if inset { "INNER_SHADOW" } else { "DROP_SHADOW" }),
        );
        eff.insert("color", color.unwrap_or_else(black_color));
        eff.insert("offset", make_offset(x, y));
        eff.insert("radius", n(radius));
        eff.insert("spread", n(spread));
        eff.insert("visible", JsValue::Bool(true));
        out.push(JsValue::Object(eff));
    }
    Ok(out)
}

/// `applyEffectOverrides(props, o, profile)` (`packages/design-jsx/src/overrides/effects.ts:105`).
pub fn apply_effect_overrides(
    props: &JsValue,
    o: &mut JsObject,
    profile: &str,
) -> Result<(), String> {
    let effects = get(props, "effects")?;
    if let JsValue::Array(items) = &effects
        && !items.is_empty()
    {
        let parsed = parse_script_input("effects", &effects_schema(), effects)?;
        if let JsValue::Array(list) = parsed {
            let mut normalized = Vec::with_capacity(list.len());
            for item in &list {
                normalized.push(for_normalize_and_normalize(item)?);
            }
            o.insert("effects", JsValue::Array(normalized));
        }
    }

    if let JsValue::String(units) = get(props, "shadow")? {
        let shadow_str = String::from_utf16(&units)
            .map_err(|_| "TypeError: invalid UTF-16 in shadow".to_owned())?;
        let shadows = parse_css_shadows(&shadow_str, profile)?;
        if !shadows.is_empty() {
            let mut existing = match o.get("effects") {
                Some(JsValue::Array(arr)) => arr.clone(),
                _ => Vec::new(),
            };
            existing.extend(shadows);
            o.insert("effects", JsValue::Array(existing));
        }
    }

    if let JsValue::Number(blur) = get(props, "blur")? {
        let mut existing = match o.get("effects") {
            Some(JsValue::Array(arr)) => arr.clone(),
            _ => Vec::new(),
        };
        let mut eff = JsObject::new();
        eff.insert("type", s("LAYER_BLUR"));
        eff.insert("radius", n(blur));
        eff.insert("visible", JsValue::Bool(true));
        eff.insert("color", transparent_color());
        eff.insert("offset", make_offset(0.0, 0.0));
        eff.insert("spread", n(0.0));
        existing.push(JsValue::Object(eff));
        o.insert("effects", JsValue::Array(existing));
    }

    Ok(())
}

// --- propsToOverrides ---

struct StyleRule {
    name: &'static str,
    aliases: &'static [&'static str],
    style_keys: &'static [&'static str],
    px: bool,
}

const STYLE_RULES: [StyleRule; 10] = [
    StyleRule {
        name: "bg",
        aliases: &["bg", "fill", "background", "backgroundColor"],
        style_keys: &["background", "backgroundColor"],
        px: false,
    },
    StyleRule {
        name: "color",
        aliases: &["color"],
        style_keys: &["color"],
        px: false,
    },
    StyleRule {
        name: "stroke",
        aliases: &["stroke", "border", "borderColor"],
        style_keys: &["borderColor"],
        px: false,
    },
    StyleRule {
        name: "strokeWidth",
        aliases: &["strokeWidth"],
        style_keys: &["borderWidth"],
        px: true,
    },
    StyleRule {
        name: "rounded",
        aliases: &["rounded", "cornerRadius", "borderRadius"],
        style_keys: &["borderRadius"],
        px: true,
    },
    StyleRule {
        name: "size",
        aliases: &["size", "fontSize"],
        style_keys: &["fontSize"],
        px: true,
    },
    StyleRule {
        name: "weight",
        aliases: &["weight", "fontWeight"],
        style_keys: &["fontWeight"],
        px: false,
    },
    StyleRule {
        name: "w",
        aliases: &["w", "width"],
        style_keys: &["width"],
        px: true,
    },
    StyleRule {
        name: "h",
        aliases: &["h", "height"],
        style_keys: &["height"],
        px: true,
    },
    StyleRule {
        name: "opacity",
        aliases: &["opacity"],
        style_keys: &["opacity"],
        px: false,
    },
];

pub fn spread_js(value: &JsValue) -> JsObject {
    let mut out = JsObject::new();
    match value {
        JsValue::Object(o) => {
            for (k, v) in o.iter() {
                out.insert(k, v.clone());
            }
        }
        JsValue::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                out.insert(&i.to_string(), item.clone());
            }
        }
        JsValue::String(units) => {
            for (i, &unit) in units.iter().enumerate() {
                out.insert(&i.to_string(), JsValue::String(vec![unit]));
            }
        }
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => {
            for (i, &b) in bytes.iter().enumerate() {
                out.insert(&i.to_string(), n(f64::from(b)));
            }
        }
        _ => {}
    }
    out
}

fn is_style_object(value: &JsValue) -> bool {
    matches!(
        value,
        JsValue::Object(_)
            | JsValue::Map(_)
            | JsValue::Set(_)
            | JsValue::Date(_)
            | JsValue::Bytes(_)
            | JsValue::Buffer(_)
    )
}

fn has_prop(props: &JsObject, aliases: &[&str]) -> bool {
    aliases
        .iter()
        .any(|key| props.get(*key).is_some_and(|v| !ops::nullish(v)))
}

fn number_from_px(value: &JsValue) -> Result<JsValue, String> {
    Ok(match value {
        JsValue::Number(v) => JsValue::Number(*v),
        JsValue::String(units) => {
            match sg_css::parse_css_number(Some(String::from_utf16_lossy(units)))? {
                Some(v) => JsValue::Number(v),
                None => JsValue::Undefined,
            }
        }
        _ => JsValue::Undefined,
    })
}

pub(crate) fn normalize_style_props(props: &JsValue) -> Result<JsValue, String> {
    let style = ops::get(props, "style")?;
    if !is_style_object(&style) {
        return Ok(props.clone());
    }
    let mut normalized = spread_js(props);
    for rule in &STYLE_RULES {
        if has_prop(&normalized, rule.aliases) {
            continue;
        }
        for key in rule.style_keys {
            let val = ops::get(&style, key)?;
            if val != JsValue::Undefined {
                let value = if rule.px { number_from_px(&val)? } else { val };
                normalized.insert(rule.name, value);
                break;
            }
        }
    }
    Ok(JsValue::Object(normalized))
}

fn layout_length_schema() -> Schema {
    let clamp = vb::transform(|v| match v {
        JsValue::Number(x) => n(x.clamp(0.0, 1_000_000.0)),
        _ => v,
    });
    vb::pipe(finite(), vec![Item::Action(clamp)])
}

fn share_schema() -> Schema {
    let clamp = vb::transform(|v| match v {
        JsValue::Number(x) => n(x.clamp(0.0, 1.0)),
        _ => v,
    });
    vb::pipe(finite(), vec![Item::Action(clamp)])
}

fn max_lines_schema() -> Schema {
    let integer =
        vb::check(|v| matches!(v, JsValue::Number(x) if x.is_finite() && x.fract() == 0.0));
    vb::pipe(
        vb::number(),
        vec![integer.into(), vb::min_value(1.0).into()],
    )
}

fn read_layer_props(props: &JsValue) -> JsValue {
    let mut out = spread_js(props);
    let fields: [(&str, Schema); 16] = [
        ("name", vb::optional(vb::string())),
        ("label", vb::optional(vb::string())),
        ("opacity", vb::optional(finite())),
        ("rotate", vb::optional(finite())),
        ("rotation", vb::optional(finite())),
        ("rounded", vb::optional(layout_length_schema())),
        ("cornerRadius", vb::optional(layout_length_schema())),
        ("borderRadius", vb::optional(layout_length_schema())),
        ("roundedTL", vb::optional(layout_length_schema())),
        ("roundedTR", vb::optional(layout_length_schema())),
        ("roundedBL", vb::optional(layout_length_schema())),
        ("roundedBR", vb::optional(layout_length_schema())),
        ("cornerSmoothing", vb::optional(share_schema())),
        ("strokeWidth", vb::optional(layout_length_schema())),
        ("borderWidth", vb::optional(layout_length_schema())),
        ("maxLines", vb::optional(max_lines_schema())),
    ];
    for (key, schema) in &fields {
        if let Some(val) = out.get(*key)
            && !matches!(val, JsValue::Undefined)
        {
            let res = vb::safe_parse(schema, val.clone());
            if res.success {
                out.insert(*key, res.output);
            } else {
                out.insert(*key, JsValue::Undefined);
            }
        }
    }
    JsValue::Object(out)
}

fn set_fills(values: &[JsValue], o: &mut JsObject, profile: &str) -> Result<(), String> {
    let mut usable: Vec<&JsValue> = Vec::new();
    for value in values {
        if let JsValue::String(units) = value {
            let text = String::from_utf16_lossy(units);
            let parsed = sg_color::try_parse_color(text, Some(profile.to_owned()))?;
            if parsed.is_none() {
                continue;
            }
        }
        usable.push(value);
    }

    let mut fills: Vec<JsValue> = Vec::new();
    let mut shaders: Vec<JsValue> = Vec::new();
    let shader_key: Vec<u16> = "shader".encode_utf16().collect();
    for value in usable {
        let fill = fill_from_value(value, profile)?;
        if let JsValue::Object(map) = &fill
            && let Some(shader) = map.get("shader")
        {
            let mut paint = JsObject::new();
            for (k, v) in map.iter() {
                if k != shader_key.as_slice() {
                    paint.insert(k, v.clone());
                }
            }
            if let Some(JsValue::String(hash)) = paint.get("imageHash")
                && !hash.is_empty()
            {
                shaders.push(shader.clone());
            }
            fills.push(JsValue::Object(paint));
        } else {
            fills.push(fill);
        }
    }

    if fills.is_empty() {
        return Ok(());
    }
    o.insert("fills", JsValue::Array(fills.clone()));
    if !shaders.is_empty() {
        let mut shown: IndexSet<Vec<u16>> = IndexSet::new();
        for paint in &fills {
            if let JsValue::Object(map) = paint
                && map.get("type") == Some(&s("IMAGE"))
                && let Some(JsValue::String(hash)) = map.get("imageHash")
                && !hash.is_empty()
            {
                shown.insert(hash.clone());
            }
        }
        let mut kept: Vec<Value> = Vec::new();
        for sh in &shaders {
            if let JsValue::Object(map) = sh
                && let Some(JsValue::String(img)) = map.get("image")
                && shown.contains(img)
            {
                kept.push(serde_from_js(sh)?);
            }
        }
        if !kept.is_empty() {
            // `withShaderPaints` keeps every other field's entries and writes one entry per
            // shader, its `value` the shader's JSON.
            let mut entries: Vec<JsValue> = match o.get("pluginData") {
                Some(JsValue::Array(items)) => items
                    .iter()
                    .filter(|item| match item {
                        JsValue::Object(map) => map.get("key") != Some(&s("shader")),
                        _ => true,
                    })
                    .cloned()
                    .collect(),
                _ => Vec::new(),
            };
            for shader in &kept {
                let json_val = serde_json::to_string(shader).map_err(|e| e.to_string())?;
                let mut entry = JsObject::new();
                entry.insert("pluginId", s("pairdraw"));
                entry.insert("key", s("shader"));
                entry.insert("value", s(&json_val));
                entries.push(JsValue::Object(entry));
            }
            o.insert("pluginData", JsValue::Array(entries));
        }
    }
    Ok(())
}

fn apply_fill_override(props: &JsValue, o: &mut JsObject, profile: &str) -> Result<(), String> {
    if let JsValue::Array(items) = get(props, "fills")? {
        if items.is_empty() {
            o.insert("fills", JsValue::Array(Vec::new()));
            return Ok(());
        }
        let filtered: Vec<JsValue> = items.into_iter().filter(is_fill_value).collect();
        set_fills(&filtered, o, profile)?;
        return Ok(());
    }
    let bg = design_jsx_prop(props, "bg")?;
    if is_fill_value(&bg) {
        set_fills(&[bg], o, profile)?;
    }
    Ok(())
}

fn first_defined(vals: &[JsValue]) -> Option<&JsValue> {
    vals.iter().find(|v| !matches!(v, JsValue::Undefined))
}

fn apply_corner_overrides(props: &JsValue, o: &mut JsObject) -> Result<(), String> {
    let r1 = get(props, "rounded")?;
    let r2 = get(props, "cornerRadius")?;
    let r3 = get(props, "borderRadius")?;
    if let Some(r) = first_defined(&[r1, r2, r3]) {
        // `??` in TS: also treats null as nullish
        if !matches!(r, JsValue::Null) {
            o.insert("cornerRadius", r.clone());
        }
    }
    let tl = get(props, "roundedTL")?;
    let tr = get(props, "roundedTR")?;
    let bl = get(props, "roundedBL")?;
    let br = get(props, "roundedBR")?;
    let def = |v: &JsValue| !matches!(v, JsValue::Undefined);
    if def(&tl) || def(&tr) || def(&bl) || def(&br) {
        o.insert("independentCorners", JsValue::Bool(true));
        if def(&tl) {
            o.insert("topLeftRadius", tl);
        }
        if def(&tr) {
            o.insert("topRightRadius", tr);
        }
        if def(&bl) {
            o.insert("bottomLeftRadius", bl);
        }
        if def(&br) {
            o.insert("bottomRightRadius", br);
        }
    }
    let cs = get(props, "cornerSmoothing")?;
    if def(&cs) {
        o.insert("cornerSmoothing", cs);
    }
    Ok(())
}

fn apply_visual_overrides(props: &JsValue, o: &mut JsObject, profile: &str) -> Result<(), String> {
    apply_fill_override(props, o, profile)?;
    apply_stroke_overrides(props, o, profile)?;
    apply_corner_overrides(props, o)?;

    let opacity = get(props, "opacity")?;
    if !matches!(opacity, JsValue::Undefined) {
        o.insert("opacity", opacity);
    }
    let rot1 = get(props, "rotate")?;
    let rot2 = get(props, "rotation")?;
    if !ops::nullish(&rot1) {
        o.insert("rotation", rot1);
    } else if !ops::nullish(&rot2) {
        o.insert("rotation", rot2);
    }
    let fx = get(props, "flipX")?;
    if !matches!(fx, JsValue::Undefined) {
        o.insert("flipX", JsValue::Bool(fx == JsValue::Bool(true)));
    }
    let fy = get(props, "flipY")?;
    if !matches!(fy, JsValue::Undefined) {
        o.insert("flipY", JsValue::Bool(fy == JsValue::Bool(true)));
    }
    if let Some(bm) = parse_lowercase(BLEND_MODE, &get(props, "blendMode")?) {
        o.insert("blendMode", s(bm));
    }
    if get(props, "overflow")? == s("hidden") {
        o.insert("clipsContent", JsValue::Bool(true));
    }
    Ok(())
}

fn apply_padding_overrides(props: &JsValue, o: &mut JsObject) -> Result<(), String> {
    if let JsValue::Number(p) = design_jsx_prop(props, "p")? {
        o.insert("paddingTop", n(p));
        o.insert("paddingRight", n(p));
        o.insert("paddingBottom", n(p));
        o.insert("paddingLeft", n(p));
    }
    let px = get(props, "px")?;
    if !matches!(px, JsValue::Undefined) {
        o.insert("paddingLeft", px.clone());
        o.insert("paddingRight", px);
    }
    let py = get(props, "py")?;
    if !matches!(py, JsValue::Undefined) {
        o.insert("paddingTop", py.clone());
        o.insert("paddingBottom", py);
    }
    for (prop_name, field_name) in [
        ("pt", "paddingTop"),
        ("pr", "paddingRight"),
        ("pb", "paddingBottom"),
        ("pl", "paddingLeft"),
    ] {
        let v = get(props, prop_name)?;
        if !matches!(v, JsValue::Undefined) {
            o.insert(field_name, v);
        }
    }
    Ok(())
}

const AUTO_LAYOUT_TRIGGER_KEYS: &[&str] = &[
    "p",
    "padding",
    "px",
    "py",
    "pt",
    "pr",
    "pb",
    "pl",
    "justify",
    "justifyContent",
    "items",
    "align",
    "alignItems",
];

fn fr_tracks(count: f64) -> JsValue {
    let len = if count.is_finite() && count > 0.0 {
        count.floor() as usize
    } else {
        0
    };
    let mut items = Vec::with_capacity(len);
    for _ in 0..len {
        let mut obj = JsObject::new();
        obj.insert("sizing", s("FR"));
        obj.insert("value", n(1.0));
        items.push(JsValue::Object(obj));
    }
    JsValue::Array(items)
}

fn apply_grid_overrides(
    props: &JsValue,
    o: &mut JsObject,
    w: &JsValue,
    h: &JsValue,
) -> Result<(), String> {
    o.insert("layoutMode", s("GRID"));
    if matches!(w, JsValue::Number(_)) {
        o.insert("width", w.clone());
    }
    if matches!(h, JsValue::Number(_)) {
        o.insert("height", h.clone());
    }
    match get(props, "columns")? {
        JsValue::String(u) => {
            let tracks = sg_css::parse_css_grid_tracks(String::from_utf16_lossy(&u))?;
            let mut arr = Vec::with_capacity(tracks.len());
            for t in tracks {
                arr.push(js_from_serde(&t)?);
            }
            o.insert("gridTemplateColumns", JsValue::Array(arr));
        }
        JsValue::Number(c) => {
            o.insert("gridTemplateColumns", fr_tracks(c));
        }
        _ => {}
    }
    let rows = get(props, "rows")?;
    match &rows {
        JsValue::String(u) => {
            let tracks = sg_css::parse_css_grid_tracks(String::from_utf16_lossy(u))?;
            let mut arr = Vec::with_capacity(tracks.len());
            for t in tracks {
                arr.push(js_from_serde(&t)?);
            }
            o.insert("gridTemplateRows", JsValue::Array(arr));
        }
        JsValue::Number(r) => {
            o.insert("gridTemplateRows", fr_tracks(*r));
        }
        _ => {}
    }
    if let JsValue::Number(cg) = get(props, "columnGap")? {
        o.insert("gridColumnGap", n(cg));
    }
    if let JsValue::Number(rg) = get(props, "rowGap")? {
        o.insert("gridRowGap", n(rg));
    }
    if let JsValue::Number(g) = get(props, "gap")? {
        o.insert("gridColumnGap", n(g));
        o.insert("gridRowGap", n(g));
    }
    if matches!(rows, JsValue::Undefined) && !matches!(h, JsValue::Number(_)) {
        o.insert("height", n(0.0));
    }
    Ok(())
}

fn apply_grid_child_overrides(props: &JsValue, o: &mut JsObject) -> Result<(), String> {
    let col = design_jsx_prop(props, "colStart")?;
    let row = design_jsx_prop(props, "rowStart")?;
    let col_span = design_jsx_prop(props, "colSpan")?;
    let row_span = design_jsx_prop(props, "rowSpan")?;
    let def = |v: &JsValue| !matches!(v, JsValue::Undefined);
    if !def(&col) && !def(&row) && !def(&col_span) && !def(&row_span) {
        return Ok(());
    }
    let mut gp = JsObject::new();
    gp.insert("column", if ops::nullish(&col) { n(0.0) } else { col });
    gp.insert("row", if ops::nullish(&row) { n(0.0) } else { row });
    gp.insert(
        "columnSpan",
        if ops::nullish(&col_span) {
            n(1.0)
        } else {
            col_span
        },
    );
    gp.insert(
        "rowSpan",
        if ops::nullish(&row_span) {
            n(1.0)
        } else {
            row_span
        },
    );
    o.insert("gridPosition", JsValue::Object(gp));
    Ok(())
}

fn auto_layout_sizing_fields<'a>(
    layout_mode: &str,
    width: &'a str,
    height: &'a str,
) -> (&'a str, &'a str) {
    if layout_mode == "HORIZONTAL" {
        (width, height)
    } else {
        (height, width)
    }
}

fn parse_auto_layout_direction(v: &str) -> Option<&'static str> {
    match v {
        "row" | "horizontal" | "HORIZONTAL" => Some("HORIZONTAL"),
        "col" | "column" | "vertical" | "VERTICAL" => Some("VERTICAL"),
        _ => None,
    }
}

fn parse_primary_axis_align(v: &str) -> Option<&'static str> {
    match v {
        "start" | "flex-start" | "MIN" => Some("MIN"),
        "center" | "CENTER" => Some("CENTER"),
        "end" | "flex-end" | "MAX" => Some("MAX"),
        "between" | "space-between" | "SPACE_BETWEEN" => Some("SPACE_BETWEEN"),
        _ => None,
    }
}

fn parse_counter_axis_align(v: &str) -> Option<&'static str> {
    match v {
        "start" | "flex-start" | "MIN" => Some("MIN"),
        "center" | "CENTER" => Some("CENTER"),
        "end" | "flex-end" | "MAX" => Some("MAX"),
        "stretch" | "STRETCH" => Some("STRETCH"),
        "baseline" | "BASELINE" => Some("BASELINE"),
        _ => None,
    }
}

fn apply_layout_overrides(
    props: &JsValue,
    o: &mut JsObject,
    w: &JsValue,
    h: &JsValue,
    is_text: bool,
    parent_layout: &JsValue,
) -> Result<(), String> {
    if truthy(&get(props, "grid")?) {
        apply_grid_overrides(props, o, w, h)?;
        apply_padding_overrides(props, o)?;
        let grow = get(props, "grow")?;
        if !matches!(grow, JsValue::Undefined) {
            o.insert("layoutGrow", grow);
        }
        return Ok(());
    }

    if *parent_layout == s("GRID") {
        apply_grid_child_overrides(props, o)?;
    }

    let has_flex = !matches!(get(props, "flex")?, JsValue::Undefined);
    let has_trigger = !is_text
        && AUTO_LAYOUT_TRIGGER_KEYS
            .iter()
            .any(|k| get(props, k).is_ok_and(|v| !matches!(v, JsValue::Undefined)));
    if has_flex || has_trigger {
        let flex = match get(props, "flex")? {
            JsValue::String(u) => String::from_utf16_lossy(&u),
            _ => "col".to_owned(),
        };
        let mode = parse_auto_layout_direction(&flex).unwrap_or("HORIZONTAL");
        o.insert("layoutMode", s(mode));
        let own = |dim: &JsValue| {
            if matches!(dim, JsValue::Number(_)) {
                "FIXED"
            } else {
                "HUG"
            }
        };
        let (primary_sizing, counter_sizing) = auto_layout_sizing_fields(mode, own(w), own(h));
        o.insert("primaryAxisSizing", s(primary_sizing));
        o.insert("counterAxisSizing", s(counter_sizing));
    }

    let flow = get(props, "flow")?;
    let dir_src = if !matches!(flow, JsValue::Undefined) {
        flow
    } else if !is_text {
        get(props, "dir")?
    } else {
        JsValue::Undefined
    };
    let parsed_dir = if let JsValue::String(_) = &dir_src {
        Some(parse_lowercase(TEXT_DIRECTION, &dir_src).unwrap_or("AUTO"))
    } else {
        None
    };
    if let Some(d) = parsed_dir {
        o.insert("layoutDirection", s(d));
    } else if o.get("layoutDirection").is_none() {
        o.insert("layoutDirection", JsValue::Undefined);
    }

    let gap = get(props, "gap")?;
    if !matches!(gap, JsValue::Undefined) {
        o.insert("itemSpacing", gap);
    }

    if truthy(&get(props, "wrap")?) {
        o.insert("layoutWrap", s("WRAP"));
        let rg = get(props, "rowGap")?;
        if !matches!(rg, JsValue::Undefined) {
            o.insert("counterAxisSpacing", rg);
        }
    }

    if let JsValue::String(u) = design_jsx_prop(props, "justify")? {
        let str_val = String::from_utf16_lossy(&u);
        if !str_val.is_empty() {
            o.insert(
                "primaryAxisAlign",
                s(parse_primary_axis_align(&str_val).unwrap_or("MIN")),
            );
        }
    }
    if let JsValue::String(u) = design_jsx_prop(props, "items")? {
        let str_val = String::from_utf16_lossy(&u);
        if !str_val.is_empty() {
            o.insert(
                "counterAxisAlign",
                s(parse_counter_axis_align(&str_val).unwrap_or("MIN")),
            );
        }
    }

    apply_padding_overrides(props, o)?;

    let grow = get(props, "grow")?;
    if !matches!(grow, JsValue::Undefined) {
        o.insert("layoutGrow", grow);
    }

    Ok(())
}

fn first_font_family(value: &str) -> Result<String, String> {
    let trimmed = value.trim_start();
    if !value.contains(',') && !trimmed.starts_with(['\'', '"']) {
        return Ok(value.to_owned());
    }
    let families = sg_css::parse_css_font_families(Some(value.to_owned()))?;
    Ok(families
        .into_iter()
        .next()
        .unwrap_or_else(|| value.to_owned()))
}

fn apply_text_overrides(
    props: &JsValue,
    o: &mut JsObject,
    parent_layout: &JsValue,
    profile: &str,
) -> Result<(), String> {
    if let JsValue::Number(fs) = design_jsx_prop(props, "size")? {
        o.insert("fontSize", n(fs));
    }
    if let JsValue::String(u) = design_jsx_prop(props, "font")? {
        let ff = String::from_utf16_lossy(&u);
        o.insert("fontFamily", s(&first_font_family(&ff)?));
    }
    if let JsValue::Bool(b) = get(props, "italic")? {
        o.insert("italic", JsValue::Bool(b));
    }
    match design_jsx_prop(props, "weight")? {
        JsValue::Number(w) => {
            o.insert("fontWeight", n(w));
        }
        JsValue::String(u) => {
            let w_str = String::from_utf16_lossy(&u);
            let mapped = match w_str.as_str() {
                "normal" => 400.0,
                "medium" => 500.0,
                "bold" => 700.0,
                _ => 400.0,
            };
            o.insert("fontWeight", n(mapped));
        }
        _ => {}
    }

    let color = get(props, "color")?;
    if matches!(color, JsValue::String(_)) || is_color(&color) {
        let color_val = serde_from_js(&color)?;
        let fill = sg_color::color_to_fill(color_val, Some(profile.to_owned()))?;
        o.insert("fills", JsValue::Array(vec![js_from_serde(&fill)?]));
    }

    let lh_prop = get(props, "lineHeight")?;
    let lh = if lh_prop == s(AUTO) {
        JsValue::Null
    } else {
        text_length_prop(&lh_prop)
    };
    if !matches!(lh, JsValue::Undefined) {
        o.insert("lineHeight", lh);
    }
    let ls = text_length_prop(&get(props, "letterSpacing")?);
    if truthy(&ls) {
        o.insert("letterSpacing", ls);
    }
    if let Some(td) = parse_lowercase(TEXT_DECORATION, &get(props, "textDecoration")?) {
        o.insert("textDecoration", s(td));
    }
    apply_text_detail_overrides(props, o, profile)?;
    if let Some(tc) = parse_lowercase(TEXT_CASE, &get(props, "textCase")?) {
        o.insert("textCase", s(tc));
    }
    let max_lines = get(props, "maxLines")?;
    if !matches!(max_lines, JsValue::Undefined) {
        o.insert("maxLines", max_lines);
        o.insert("textTruncation", s("ENDING"));
    }
    if truthy(&get(props, "truncate")?) {
        o.insert("textTruncation", s("ENDING"));
    }

    let ta = design_jsx_prop(props, "textAlign")?;
    if matches!(ta, JsValue::String(_)) {
        let parsed = parse_lowercase(TEXT_ALIGN, &ta).unwrap_or("LEFT");
        o.insert("textAlignHorizontal", s(parsed));
    }
    let tav = design_jsx_prop(props, "textAlignVertical")?;
    if matches!(tav, JsValue::String(_)) {
        let parsed = parse_lowercase(TEXT_ALIGN_VERTICAL, &tav).unwrap_or("TOP");
        o.insert("textAlignVertical", s(parsed));
    }

    let dir = get(props, "dir")?;
    if matches!(dir, JsValue::String(_)) {
        let parsed = parse_lowercase(TEXT_DIRECTION, &dir).unwrap_or("AUTO");
        o.insert("textDirection", s(parsed));
    }

    let w = design_jsx_prop(props, "w")?;
    let has_explicit_width = !matches!(w, JsValue::Undefined);
    let grow = get(props, "grow")?;
    let fills_parent = w == s("fill") || matches!(grow, JsValue::Number(g) if g > 0.0);
    let is_inside_auto_layout = *parent_layout != s("NONE");
    let tar = get(props, "textAutoResize")?;
    if truthy(&tar) {
        let parsed = parse_lowercase(TEXT_AUTO_RESIZE, &tar).unwrap_or("NONE");
        o.insert("textAutoResize", s(parsed));
    } else if has_explicit_width || (is_inside_auto_layout && fills_parent) {
        o.insert("textAutoResize", s("HEIGHT"));
    } else {
        o.insert("textAutoResize", s("WIDTH_AND_HEIGHT"));
    }

    Ok(())
}

/// `propsToOverrides(props, isText, parentLayout, profile)`
/// (`packages/design-jsx/src/props-overrides.ts:501`).
pub fn props_to_overrides(
    props: &JsValue,
    is_text: bool,
    parent_layout: &JsValue,
    profile: &str,
) -> Result<JsObject, String> {
    let normalized = normalize_style_props(props)?;
    let layer = read_layer_props(&normalized);
    let mut o = JsObject::new();

    let name = get(&layer, "name")?;
    if truthy(&name) {
        o.insert("name", name);
    }

    let (w, h) = apply_size_overrides(&layer, &mut o, parent_layout)?;
    apply_visual_overrides(&layer, &mut o, profile)?;
    apply_layout_overrides(&layer, &mut o, &w, &h, is_text, parent_layout)?;
    if is_text {
        apply_text_overrides(&layer, &mut o, parent_layout, profile)?;
    }
    apply_effect_overrides(&layer, &mut o, profile)?;
    apply_state_overrides(&layer, &mut o)?;

    Ok(o)
}
