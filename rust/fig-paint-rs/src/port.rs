//! The Rust port of `packages/fig/src/node-change/paint.ts`: Scene Graph fills as `.fig` paints,
//! stroke alignment, and the effect types the scene graph models.
//!
//! The originals take typed values from TypeScript callers but run as plain JavaScript, so an
//! argument of any shape reaches them; [`jsv`] does what property reads and truthiness tests do to
//! it, so a malformed fill fails, or passes through, where the original does.

#![forbid(unsafe_code)]

mod jsv;

use serde_json::{Map, Value, json};

use crate::js;
use jsv::Kind;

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

/// `Number(v)` for the values the paint filter multiplies: numbers, else NaN.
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
    if units.len() % 2 != 0 {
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
}
