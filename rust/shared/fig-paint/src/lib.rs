//! The Rust port of `packages/fig/src/node-change/paint.ts`: Scene Graph fills/strokes as `.fig`
//! paints, `.fig` paints/strokes as Scene Graph fills/strokes, stroke alignment, and modeled
//! effects.

#![forbid(unsafe_code)]

pub mod jsv;

use emit::js;
use jsv::Kind;
use serde_json::{Map, Value, json};

/// `fill.filters` keys and the paint filter's names for them, in the paint filter's key order.
const IMAGE_FILTER_FIELDS: [(&str, &str); 7] = [
    ("exposure", "exposure"),
    ("contrast", "contrast"),
    ("vibrance", "saturation"),
    ("temperature", "temperature"),
    ("tint", "tint"),
    ("highlights", "highlights"),
    ("shadows", "shadows"),
];

/// `p.paintFilter` keys and `fill.filters` names for them, in `fill.filters` key order.
const PAINT_FILTER_FIELDS: [(&str, &str); 7] = [
    ("exposure", "exposure"),
    ("contrast", "contrast"),
    ("saturation", "vibrance"),
    ("temperature", "temperature"),
    ("tint", "tint"),
    ("highlights", "highlights"),
    ("shadows", "shadows"),
];

const PAINT_FILTER_CONTRAST: f64 = 0.3;

const MODELED_EFFECT_TYPES: [(&str, &str); 7] = [
    ("DROP_SHADOW", "DROP_SHADOW"),
    ("INNER_SHADOW", "INNER_SHADOW"),
    ("LAYER_BLUR", "LAYER_BLUR"),
    ("BACKGROUND_BLUR", "BACKGROUND_BLUR"),
    ("FOREGROUND_BLUR", "FOREGROUND_BLUR"),
    ("NOISE", "NOISE"),
    ("GRAIN", "TEXTURE"),
];

/// `Number(v)` for the values the paint filter multiplies/divides: numbers, else NaN.
fn number_of(v: &Value) -> f64 {
    match jsv::kind(v) {
        Kind::Num => js::as_number(v).unwrap_or(f64::NAN),
        Kind::Bool => f64::from(u8::from(v.as_bool() == Some(true))),
        Kind::Null => 0.0,
        _ => f64::NAN,
    }
}

/// `renameAdjustments(names, adjustments)`: each name's truthy value, under the new name.
fn rename_adjustments(
    names: impl Iterator<Item = (&'static str, &'static str)>,
    adjustments: Option<&Value>,
) -> Option<Map<String, Value>> {
    let adjustments = adjustments.filter(|a| jsv::truthy(a))?;
    let mut renamed = Map::new();
    for (to, from) in names {
        let value = jsv::get(Some(adjustments), from).ok().flatten();
        if let Some(value) = value.filter(|v| jsv::truthy(v)) {
            renamed.insert(to.to_owned(), value.clone());
        }
    }
    (!renamed.is_empty()).then_some(renamed)
}

/// Port of `safeColor` (`packages/fig/src/node-change/paint.ts:59`).
pub fn safe_color(color: Value) -> Result<Value, String> {
    let c = Some(&color);
    let r = jsv::get_value(c, "r")?;
    let g = jsv::get_value(c, "g")?;
    let b = jsv::get_value(c, "b")?;
    let a = if jsv::has(c, "a")? {
        jsv::get_value(c, "a")?
    } else {
        json!(1)
    };
    Ok(json!({ "r": r, "g": g, "b": b, "a": a }))
}

/// `hexToBytes` (`packages/fig/src/node-change/bytes.ts`).
fn hex_to_bytes(hex: &Value) -> Result<Value, String> {
    const ODD: &str = "Hex string must contain an even number of characters";
    let units = js::string_units(hex).ok_or_else(|| ODD.to_owned())?;
    if !units.len().is_multiple_of(2) {
        return Err(ODD.to_owned());
    }
    let mut bytes = Vec::with_capacity(units.len() / 2);
    for pair in units.chunks(2) {
        let byte = jsv::parse_int(pair, 16);
        if byte.is_nan() {
            return Err("Hex string contains invalid characters".to_owned());
        }
        // `uint8Array[i] = byte` keeps the low eight bits of the integer.
        bytes.push((byte.trunc().rem_euclid(256.0)) as u8);
    }
    Ok(json!({ "$bytes": bytes }))
}

/// Whether `units` is `\d+:\d+` with ASCII digits.
fn is_digit_pair(units: &[u16]) -> bool {
    let digits = |s: &[u16]| !s.is_empty() && s.iter().all(|&u| (0x30..=0x39).contains(&u));
    let mut parts = units.splitn(2, |&u| u == u16::from(b':'));
    matches!((parts.next(), parts.next()), (Some(a), Some(b)) if digits(a) && digits(b))
}

/// `stringToGuid` (`packages/kiwi/src/fig/guid.ts`).
fn string_to_guid(value: &Value) -> Result<Value, String> {
    let Some(units) = js::string_units(value) else {
        return Err("TypeError: str.match is not a function".to_owned());
    };
    let colon = u16::from(b':');
    let prefixes: [Vec<u16>; 2] = [
        "VariableID:".encode_utf16().collect(),
        "VariableCollectionId:".encode_utf16().collect(),
    ];
    let rest = prefixes
        .iter()
        .find_map(|p| {
            units
                .strip_prefix(p.as_slice())
                .filter(|r| is_digit_pair(r))
        })
        .or_else(|| is_digit_pair(&units).then_some(units.as_slice()));
    let mut parts = match rest {
        Some(rest) => rest.splitn(2, |&u| u == colon).collect::<Vec<_>>(),
        None => units.split(|&u| u == colon).take(2).collect::<Vec<_>>(),
    }
    .into_iter()
    .map(|part| jsv::parse_int(part, 10));
    let session = parts.next().unwrap_or(f64::NAN);
    let local = parts.next().unwrap_or(f64::NAN);
    Ok(json!({ "sessionID": js::number(session), "localID": js::number(local) }))
}

/// `guidToString` (`packages/kiwi/src/fig/guid.ts:13`).
pub fn guid_to_string(guid: &Value) -> Result<String, String> {
    let session = jsv::get_value(Some(guid), "sessionID")?;
    let local = jsv::get_value(Some(guid), "localID")?;
    Ok(format!(
        "{}:{}",
        jsv::to_display(Some(&session)),
        jsv::to_display(Some(&local))
    ))
}

/// `list.map(f)`, throwing as V8 does for a value without `map`.
fn map_array<T>(
    list: &Value,
    name: &str,
    f: impl FnMut(&Value) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    match jsv::kind(list) {
        Kind::Arr => list.as_array().into_iter().flatten().map(f).collect(),
        Kind::Undefined | Kind::Null => Err(jsv::read_error(Some(list), "map")),
        _ => Err(format!("TypeError: {name}.map is not a function")),
    }
}

/// Port of `fillToKiwiPaint` (`packages/fig/src/node-change/paint.ts:75`).
pub fn fill_to_kiwi_paint(fill: Value) -> Result<Value, String> {
    let f = Some(&fill);
    let field = |key: &str| jsv::get(f, key).ok().flatten();
    let set = |key: &str| field(key).filter(|v| jsv::truthy(v));

    let fill_type = jsv::get_value(f, "type")?;
    let paint_type = if fill_type.as_str() == Some("MESH") {
        json!("SOLID")
    } else {
        fill_type
    };
    let mut paint = Map::new();
    paint.insert("type".into(), paint_type);
    paint.insert("color".into(), safe_color(jsv::get_value(f, "color")?)?);
    paint.insert("opacity".into(), jsv::get_value(f, "opacity")?);
    paint.insert("visible".into(), jsv::get_value(f, "visible")?);
    let blend = field("blendMode").filter(|v| !jsv::is_nullish(Some(v)));
    paint.insert(
        "blendMode".into(),
        blend.cloned().unwrap_or(json!("NORMAL")),
    );

    if let Some(stops) = set("gradientStops") {
        let stops = map_array(stops, "fill.gradientStops", |stop| {
            let s = Some(stop);
            let color = safe_color(jsv::get_value(s, "color")?)?;
            Ok(json!({ "color": color, "position": jsv::get_value(s, "position")? }))
        })?;
        paint.insert("stops".into(), Value::Array(stops));
    }
    if let Some(t) = set("gradientTransform") {
        paint.insert("transform".into(), t.clone());
    }
    if let Some(hash) = set("imageHash") {
        paint.insert("image".into(), json!({ "hash": hex_to_bytes(hash)? }));
    }
    if let Some(mode) = set("imageScaleMode") {
        let mode = if mode.as_str() == Some("CROP") {
            json!("STRETCH")
        } else {
            mode.clone()
        };
        paint.insert("imageScaleMode".into(), mode);
    }
    if let Some(t) = set("imageTransform") {
        paint.insert("transform".into(), t.clone());
    }
    if let Some(r) = set("imageRotation") {
        paint.insert("rotation".into(), r.clone());
    }
    if let Some(mut filter) = rename_adjustments(IMAGE_FILTER_FIELDS.into_iter(), field("filters"))
    {
        if let Some(contrast) = filter.get_mut("contrast").filter(|c| jsv::truthy(c)) {
            *contrast = js::number(number_of(contrast) * PAINT_FILTER_CONTRAST);
        }
        paint.insert("paintFilter".into(), Value::Object(filter));
    }
    if let Some(id) = set("sourceNodeId") {
        paint.insert("sourceNodeId".into(), string_to_guid(id)?);
    }
    for key in [
        "scale",
        "spacing",
        "patternSpacing",
        "patternTileType",
        "verticalAlignment",
        "horizontalAlignment",
        "noiseType",
    ] {
        if let Some(v) = set(key) {
            paint.insert(key.into(), v.clone());
        }
    }
    if let Some(density) = field("density").filter(|v| !jsv::is_undef(Some(v))) {
        paint.insert("density".into(), density.clone());
    }
    if let Some(size) = set("noiseSize") {
        paint.insert("noiseSize".into(), size.clone());
    }
    if let Some(id) = set("customEffectId") {
        paint.insert(
            "customEffectId".into(),
            json!({ "guid": string_to_guid(id)? }),
        );
    }
    Ok(Value::Object(paint))
}

/// Port of `convertStrokeAlign` (`packages/fig/src/node-change/paint.ts:225`).
pub fn convert_stroke_align(align: Option<String>) -> Result<Value, String> {
    Ok(match align.as_deref() {
        Some(a @ ("INSIDE" | "OUTSIDE")) => json!(a),
        _ => json!("CENTER"),
    })
}

fn modeled(r#type: &str) -> Option<&'static str> {
    MODELED_EFFECT_TYPES
        .iter()
        .find(|(fig, _)| *fig == r#type)
        .map(|(_, scene)| *scene)
}

/// Port of `modeledEffectType` (`packages/fig/src/node-change/paint.ts:262`).
pub fn modeled_effect_type(r#type: String) -> Result<Option<Value>, String> {
    Ok(modeled(&r#type).map(|t| json!(t)))
}

/// Port of `modeledEffectIndexes` (`packages/fig/src/node-change/paint.ts:271`).
pub fn modeled_effect_indexes(effects: Value) -> Result<Vec<Option<f64>>, String> {
    let mut next = 0.0;
    map_array(&effects, "effects", |effect| {
        let type_units = match jsv::kind(effect) {
            Kind::Obj => effect.get("type").and_then(js::string_units),
            _ => None,
        };
        let modeled_type = type_units
            .and_then(|u| String::from_utf16(&u).ok())
            .and_then(|t| modeled(&t));
        Ok(modeled_type.map(|_| {
            next += 1.0;
            next - 1.0
        }))
    })
}

// ---------------------------------------------------------------------------------------------
// convertFills / convertStrokes (`packages/fig/src/node-change/paint.ts:110-248`)

fn nullish_or(value: Option<&Value>, fallback: Value) -> Value {
    match value {
        Some(v) if !jsv::is_nullish(Some(v)) => v.clone(),
        _ => fallback,
    }
}

pub fn convert_color(color: Option<&Value>) -> Result<Value, String> {
    let Some(color) = color.filter(|c| jsv::truthy(c)) else {
        return Ok(json!({ "r": 0, "g": 0, "b": 0, "a": 1 }));
    };
    let read = |key: &str, default: i64| -> Result<Value, String> {
        Ok(nullish_or(jsv::get(Some(color), key)?, json!(default)))
    };
    Ok(json!({
        "r": read("r", 0)?,
        "g": read("g", 0)?,
        "b": read("b", 0)?,
        "a": read("a", 1)?,
    }))
}

fn convert_gradient_transform(t: &Value) -> Result<Value, String> {
    let mut out = Map::new();
    for key in ["m00", "m01", "m02", "m10", "m11", "m12"] {
        out.insert(key.into(), jsv::get_value(Some(t), key)?);
    }
    Ok(Value::Object(out))
}

fn color_table(colors: Option<&Value>) -> Option<&Map<String, Value>> {
    let c = colors.filter(|c| jsv::truthy(c))?;
    let o = c.as_object()?;
    if o.len() == 1
        && let Some(inner) = o.get("$object").and_then(Value::as_object)
    {
        return Some(inner);
    }
    if jsv::marker_key(o).is_some() {
        return None;
    }
    Some(o)
}

fn resolve_color_var(
    paint: &Value,
    colors: Option<&Map<String, Value>>,
) -> Result<Option<Value>, String> {
    let Some(color_var) = jsv::get(Some(paint), "colorVar")?.filter(|v| !jsv::is_nullish(Some(v)))
    else {
        return Ok(None);
    };
    let Some(val) = jsv::get(Some(color_var), "value")?.filter(|v| !jsv::is_nullish(Some(v)))
    else {
        return Ok(None);
    };
    let Some(alias) = jsv::get(Some(val), "alias")?.filter(|v| jsv::truthy(v)) else {
        return Ok(None);
    };
    let Some(table) = colors else {
        return Ok(None);
    };
    let lookup = |key: &str| {
        table
            .get(key)
            .filter(|v| !jsv::is_nullish(Some(v)))
            .cloned()
    };
    if let Some(guid) = jsv::get(Some(alias), "guid")?.filter(|v| jsv::truthy(v)) {
        let key = guid_to_string(guid)?;
        return Ok(lookup(&key));
    }
    if let Some(asset_ref) =
        jsv::get(Some(alias), "assetRef")?.filter(|v| !jsv::is_nullish(Some(v)))
        && let Some(raw_key) = jsv::get(Some(asset_ref), "key")?.filter(|v| jsv::truthy(v))
    {
        let base_key = jsv::to_display(Some(raw_key));
        if let Some(version) = jsv::get(Some(asset_ref), "version")?.filter(|v| jsv::truthy(v)) {
            let versioned = format!("{base_key}@{}", jsv::to_display(Some(version)));
            if let Some(found) = lookup(&versioned) {
                return Ok(Some(found));
            }
        }
        return Ok(lookup(&base_key));
    }
    Ok(None)
}

fn spread_object(v: &Value) -> Map<String, Value> {
    match v {
        Value::Object(o) => {
            if o.len() == 1
                && let Some(Value::Object(inner)) = o.get("$object")
            {
                return inner.clone();
            }
            if jsv::marker_key(o).is_some() {
                return Map::new();
            }
            o.clone()
        }
        _ => Map::new(),
    }
}

fn resolved_paint_color(
    paint: &Value,
    colors: Option<&Map<String, Value>>,
) -> Result<(Value, Value), String> {
    let resolved = resolve_color_var(paint, colors)?;
    let paint_color = jsv::get(Some(paint), "color")?;
    let paint_opacity = jsv::get(Some(paint), "opacity")?;
    let Some(resolved) = resolved else {
        return Ok((
            convert_color(paint_color)?,
            nullish_or(paint_opacity, json!(1)),
        ));
    };
    let mut color = spread_object(&resolved);
    let alpha = match paint_color.filter(|c| !jsv::is_nullish(Some(c))) {
        Some(c) => nullish_or(jsv::get(Some(c), "a")?, json!(1)),
        None => json!(1),
    };
    color.insert("a".into(), alpha);
    let opacity = match paint_opacity.filter(|v| !jsv::is_nullish(Some(v))) {
        Some(o) => o.clone(),
        None => jsv::get_value(Some(&resolved), "a")?,
    };
    Ok((Value::Object(color), opacity))
}

fn image_hash_to_string(hash: &Value) -> Result<String, String> {
    match jsv::kind(hash) {
        Kind::Null | Kind::Undefined => {
            Err("TypeError: Cannot convert undefined or null to object".into())
        }
        Kind::Other => {
            let Some(o) = hash.as_object() else {
                return Ok(String::new());
            };
            if let Some(Value::Array(items)) = o.get("$bytes").or_else(|| o.get("$buffer")) {
                return Ok(items
                    .iter()
                    .map(|b| format!("{:02x}", b.as_u64().unwrap_or(0) & 0xff))
                    .collect());
            }
            Ok(String::new())
        }
        Kind::Obj => {
            let o = spread_object(hash);
            let mut entries: Vec<(f64, &Value)> = o
                .iter()
                .map(|(k, v)| (jsv::parse_int(&k.encode_utf16().collect::<Vec<_>>(), 10), v))
                .collect();
            // `Object.keys(hash).sort((a, b) => Number(a) - Number(b))` with `hash[Number(k)]`.
            let parse_num = |s: &str| -> f64 {
                let t = s.trim();
                if t.is_empty() {
                    0.0
                } else {
                    t.parse::<f64>().unwrap_or(f64::NAN)
                }
            };
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort_by(|a, b| {
                let diff = parse_num(a) - parse_num(b);
                if diff < 0.0 {
                    std::cmp::Ordering::Less
                } else if diff > 0.0 {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            });
            let _ = &mut entries;
            let mut out = String::new();
            for k in keys {
                let n = parse_num(k);
                let num_key = js::number_to_string(n);
                let Some(val) = o.get(&num_key) else {
                    return Err(
                        "TypeError: Cannot read properties of undefined (reading 'toString')"
                            .into(),
                    );
                };
                if jsv::is_nullish(Some(val)) {
                    let what = if val.is_null() { "null" } else { "undefined" };
                    return Err(format!(
                        "TypeError: Cannot read properties of {what} (reading 'toString')"
                    ));
                }
                let byte = match js::as_number(val) {
                    Some(x) if x.is_finite() => (x.trunc().rem_euclid(256.0)) as u8,
                    Some(_) => {
                        return Ok(format!(
                            "{}{}",
                            out,
                            js::number_to_string(js::as_number(val).unwrap_or(f64::NAN))
                        ));
                    }
                    None => {
                        let s = jsv::to_display(Some(val));
                        out.push_str(&s);
                        continue;
                    }
                };
                out.push_str(&format!("{byte:02x}"));
            }
            Ok(out)
        }
        Kind::Arr => {
            let Some(items) = hash.as_array() else {
                return Ok(String::new());
            };
            let mut out = String::new();
            for val in items {
                if jsv::is_nullish(Some(val)) {
                    let what = if val.is_null() { "null" } else { "undefined" };
                    return Err(format!(
                        "TypeError: Cannot read properties of {what} (reading 'toString')"
                    ));
                }
                if let Some(x) = js::as_number(val) {
                    if x.is_finite() {
                        let b = (x.trunc().rem_euclid(256.0)) as u8;
                        out.push_str(&format!("{b:02x}"));
                    } else {
                        out.push_str(&js::number_to_string(x));
                    }
                } else {
                    out.push_str(&jsv::to_display(Some(val)));
                }
            }
            Ok(out)
        }
        _ => Ok(String::new()),
    }
}

fn convert_paint(
    p: &Value,
    colors: Option<&Map<String, Value>>,
) -> Result<Map<String, Value>, String> {
    let p_ref = Some(p);
    let field = |key: &str| jsv::get(p_ref, key);
    let (color, opacity) = resolved_paint_color(p, colors)?;
    let p_type = jsv::get_value(p_ref, "type")?;
    let visible = nullish_or(field("visible")?, json!(true));
    let blend_mode = nullish_or(field("blendMode")?, json!("NORMAL"));

    let mut fill = Map::new();
    fill.insert("type".into(), p_type.clone());
    fill.insert("color".into(), color);
    fill.insert("opacity".into(), opacity);
    fill.insert("visible".into(), visible);
    fill.insert("blendMode".into(), blend_mode);

    // applyGradientPaintFields
    let starts_with_gradient = match js::string_units(&p_type) {
        Some(u) => String::from_utf16_lossy(&u).starts_with("GRADIENT"),
        None => {
            if jsv::is_nullish(Some(&p_type)) {
                return Err(jsv::read_error(Some(&p_type), "startsWith"));
            }
            return Err("TypeError: p.type.startsWith is not a function".into());
        }
    };
    if starts_with_gradient && let Some(stops) = field("stops")?.filter(|v| jsv::truthy(v)) {
        let converted_stops = map_array(stops, "p.stops", |s| {
            let color = convert_color(jsv::get(Some(s), "color")?)?;
            let position = jsv::get_value(Some(s), "position")?;
            Ok(json!({ "color": color, "position": position }))
        })?;
        fill.insert("gradientStops".into(), Value::Array(converted_stops));
        if let Some(t) = field("transform")?.filter(|v| jsv::truthy(v)) {
            fill.insert("gradientTransform".into(), convert_gradient_transform(t)?);
        }
    }

    // applyImagePaintFields
    if p_type.as_str() == Some("IMAGE") {
        if let Some(img) = field("image")?.filter(|v| jsv::truthy(v))
            && matches!(jsv::kind(img), Kind::Obj | Kind::Arr | Kind::Other)
            && let Some(hash) = jsv::get(Some(img), "hash")?
        {
            match jsv::kind(hash) {
                Kind::Str => {
                    fill.insert("imageHash".into(), hash.clone());
                }
                Kind::Obj | Kind::Arr | Kind::Other | Kind::Null => {
                    fill.insert("imageHash".into(), json!(image_hash_to_string(hash)?));
                }
                _ => {}
            }
        }
        let scale_mode = match field("imageScaleMode")? {
            Some(m) if m.as_str() == Some("STRETCH") => json!("CROP"),
            other => nullish_or(other, json!("FILL")),
        };
        let is_crop = scale_mode.as_str() == Some("CROP");
        fill.insert("imageScaleMode".into(), scale_mode);
        if is_crop && let Some(t) = field("transform")?.filter(|v| jsv::truthy(v)) {
            fill.insert("imageTransform".into(), convert_gradient_transform(t)?);
        }
        if let Some(rot) = field("rotation")?.filter(|v| jsv::truthy(v)) {
            fill.insert("imageRotation".into(), rot.clone());
        }
        if let Some(mut filters) =
            rename_adjustments(PAINT_FILTER_FIELDS.into_iter(), field("paintFilter")?)
        {
            if let Some(contrast) = filters.get_mut("contrast").filter(|c| jsv::truthy(c)) {
                *contrast = js::number(number_of(contrast) / PAINT_FILTER_CONTRAST);
            }
            fill.insert("filters".into(), Value::Object(filters));
        }
    }

    // applySchemaPaintFields
    if let Some(id) = field("sourceNodeId")?.filter(|v| jsv::truthy(v)) {
        fill.insert("sourceNodeId".into(), json!(guid_to_string(id)?));
    }
    for key in [
        "scale",
        "spacing",
        "patternSpacing",
        "patternTileType",
        "verticalAlignment",
        "horizontalAlignment",
        "noiseType",
    ] {
        if let Some(v) = field(key)?.filter(|v| jsv::truthy(v)) {
            fill.insert(key.into(), v.clone());
        }
    }
    if let Some(density) = field("density")?.filter(|v| !jsv::is_undef(Some(v))) {
        fill.insert("density".into(), density.clone());
    }
    if let Some(size) = field("noiseSize")?.filter(|v| jsv::truthy(v)) {
        fill.insert("noiseSize".into(), size.clone());
    }
    if let Some(ce) = field("customEffectId")?.filter(|v| jsv::truthy(v))
        && let Some(guid) = jsv::get(Some(ce), "guid")?.filter(|v| jsv::truthy(v))
    {
        fill.insert("customEffectId".into(), json!(guid_to_string(guid)?));
    }

    Ok(fill)
}

/// Port of `convertFillsWith` (`rust/parity/fig/paints.ts`).
pub fn convert_fills_with(paints: Value, colors: Value) -> Result<Vec<Value>, String> {
    if !jsv::truthy(&paints) {
        return Ok(Vec::new());
    }
    let table = color_table(Some(&colors));
    map_array(&paints, "paints", |p| {
        Ok(Value::Object(convert_paint(p, table)?))
    })
}

/// Port of `convertStrokesWith` (`rust/parity/fig/paints.ts`).
pub fn convert_strokes_with(
    paints: Value,
    weight: Value,
    align: Option<String>,
    cap: Value,
    join: Value,
    dash_pattern: Value,
    colors: Value,
) -> Result<Vec<Value>, String> {
    if !jsv::truthy(&paints) {
        return Ok(Vec::new());
    }
    let stroke_align = convert_stroke_align(align)?;
    let weight = nullish_or(Some(&weight), json!(1));
    let cap = nullish_or(Some(&cap), json!("NONE"));
    let join = nullish_or(Some(&join), json!("MITER"));
    let dash_pattern = nullish_or(Some(&dash_pattern), json!([]));
    let table = color_table(Some(&colors));
    map_array(&paints, "paints", |p| {
        let mut stroke = convert_paint(p, table)?;
        stroke.insert("weight".into(), weight.clone());
        stroke.insert("align".into(), stroke_align.clone());
        stroke.insert("cap".into(), cap.clone());
        stroke.insert("join".into(), join.clone());
        stroke.insert("dashPattern".into(), dash_pattern.clone());
        Ok(Value::Object(stroke))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_prefixes_as_parse_int() {
        assert_eq!(
            hex_to_bytes(&json!("e\u{301}")),
            Ok(json!({ "$bytes": [14] }))
        );
        assert_eq!(
            hex_to_bytes(&json!("-f0a")),
            Ok(json!({ "$bytes": [241, 10] }))
        );
        assert!(hex_to_bytes(&json!("zz")).is_err());
        assert!(hex_to_bytes(&json!("abc")).is_err());
    }

    #[test]
    fn reads_guids() {
        assert_eq!(
            string_to_guid(&json!("VariableID:12:3")),
            Ok(json!({ "sessionID": 12, "localID": 3 }))
        );
        assert_eq!(
            string_to_guid(&json!(" 4x:-0")),
            Ok(json!({ "sessionID": 4, "localID": { "$num": "-0" } }))
        );
        assert_eq!(
            string_to_guid(&json!("a")),
            Ok(json!({ "sessionID": { "$num": "NaN" }, "localID": { "$num": "NaN" } }))
        );
    }

    #[test]
    fn counts_modeled_effects() {
        let effects = json!([{ "type": "GRAIN" }, { "type": "REPEAT" }, 3, { "type": "NOISE" }]);
        assert_eq!(
            modeled_effect_indexes(effects),
            Ok(vec![Some(0.0), None, None, Some(1.0)])
        );
        assert!(modeled_effect_indexes(json!("x")).is_err());
    }

    #[test]
    fn safe_color_checks_like_in() {
        assert_eq!(
            safe_color(json!({ "r": 1, "g": 2, "b": 3 })),
            Ok(json!({ "r": 1, "g": 2, "b": 3, "a": 1 }))
        );
        assert!(safe_color(json!(true)).is_err());
        assert!(safe_color(Value::Null).is_err());
    }

    #[test]
    fn converts_fills_and_strokes_with_variable_colors() {
        let paint = json!({
            "type": "SOLID",
            "color": { "r": 0, "g": 0, "b": 0, "a": 1 },
            "colorVar": { "value": { "alias": { "guid": { "sessionID": 1, "localID": 2 } } } }
        });
        let colors = json!({ "1:2": { "r": 1, "g": 0, "b": 0, "a": 0.4 } });
        let fills = convert_fills_with(json!([paint]), colors.clone()).unwrap();
        assert_eq!(fills[0]["color"], json!({ "r": 1, "g": 0, "b": 0, "a": 1 }));
        assert_eq!(fills[0]["opacity"], json!(0.4));
        let strokes = convert_strokes_with(
            json!([paint]),
            json!(2),
            Some("OUTSIDE".into()),
            js::undefined(),
            js::undefined(),
            js::undefined(),
            colors,
        )
        .unwrap();
        assert_eq!(strokes[0]["weight"], json!(2));
        assert_eq!(strokes[0]["align"], json!("OUTSIDE"));
        assert_eq!(strokes[0]["cap"], json!("NONE"));
    }
}
