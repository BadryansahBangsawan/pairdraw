//! The Rust port of the plain-value helpers of `packages/core/src/io/formats/design-tokens/`.
//!
//! Everything that takes a `SceneGraph`, a `SceneNode` or a `Variable` stays in TypeScript.
//! `decodeColor` validates with the shared Valibot mirror, and the color helpers convert colors
//! with the shared `sg-color` crate. Arguments arrive as [`JsValue`]s so a malformed one fails, or is
//! converted, as JavaScript does it.

#![forbid(unsafe_code)]

mod read;

use js_object::Inherited;
use js_value::{JsObject, JsValue, ops, units};
use valibot as v;

use crate::js;

pub const PAIRDRAW_EXTENSION: &str = "dev.pairdraw";

pub(crate) fn value(arg: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&arg.to_string())
}

pub(crate) fn output(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

pub fn is_str(value: &JsValue, text: &str) -> bool {
    *value == JsValue::string(text)
}

pub(crate) fn is_space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(ops::is_js_space)
}

/// `s.trim()`.
pub fn trim(s: &[u16]) -> &[u16] {
    let start = s.iter().position(|u| !is_space(*u)).unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|u| !is_space(*u))
        .map_or(start, |i| i + 1);
    &s[start..end]
}

/// The own enumerable properties `{...value}` and `Object.entries(value)` list.
pub(crate) fn spread(value: &JsValue) -> Vec<(Vec<u16>, JsValue)> {
    let indexed = |n: usize| units(&n.to_string());
    match value {
        JsValue::Object(object) => object
            .iter()
            .map(|(k, v)| (k.to_vec(), v.clone()))
            .collect(),
        JsValue::String(s) => s
            .iter()
            .enumerate()
            .map(|(i, u)| (indexed(i), JsValue::String(vec![*u])))
            .collect(),
        JsValue::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (indexed(i), v.clone()))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .enumerate()
            .map(|(i, b)| (indexed(i), JsValue::Number(f64::from(*b))))
            .collect(),
        _ => Vec::new(),
    }
}

/// `Object.entries(value)`; `null` and `undefined` throw.
pub(crate) fn entries(value: &JsValue) -> Result<Vec<(Vec<u16>, JsValue)>, String> {
    if ops::nullish(value) {
        return Err("TypeError: Cannot convert undefined or null to object".into());
    }
    Ok(spread(value))
}

fn object_of(entries: Vec<(Vec<u16>, JsValue)>) -> JsObject {
    let mut object = JsObject::new();
    for (key, value) in entries {
        object.insert(&key, value);
    }
    object
}

/// The code points of UTF-16 text, as `for...of` walks a string.
fn code_points(text: &[u16]) -> Vec<JsValue> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let pair = (0xD800..0xDC00).contains(&text[i])
            && text
                .get(i + 1)
                .is_some_and(|u| (0xDC00..0xE000).contains(u));
        let len = if pair { 2 } else { 1 };
        out.push(JsValue::String(text[i..i + len].to_vec()));
        i += len;
    }
    out
}

/// The values `for...of` takes from `value`.
pub(crate) fn iterate(value: &JsValue, what: &str) -> Result<Vec<JsValue>, String> {
    Ok(match value {
        JsValue::Array(items) | JsValue::Set(items) => items.clone(),
        JsValue::String(s) => code_points(s),
        JsValue::Map(map) => map
            .iter()
            .map(|(k, v)| JsValue::Array(vec![k.clone(), v.clone()]))
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect(),
        _ => return Err(format!("TypeError: {what} is not iterable")),
    })
}

/// A `{group.token}` reference's path segments.
pub fn reference(value: &JsValue) -> Option<Vec<Vec<u16>>> {
    let JsValue::String(s) = value else {
        return None;
    };
    if s.first() != Some(&u16::from(b'{')) || s.last() != Some(&u16::from(b'}')) || s.len() < 2 {
        return None;
    }
    let inner = &s[1..s.len() - 1];
    if inner.is_empty() || inner.iter().any(|u| *u == 0x7B || *u == 0x7D) {
        return None;
    }
    Some(
        inner
            .split(|u| *u == u16::from(b'.'))
            .map(<[u16]>::to_vec)
            .collect(),
    )
}

/// Port of `referencePath` (`packages/core/src/io/formats/design-tokens/decode.ts:22`).
pub fn reference_path(value: serde_json::Value) -> Result<serde_json::Value, String> {
    let parts = reference(&self::value(&value)?);
    Ok(parts.map_or(serde_json::Value::Null, |parts| {
        serde_json::Value::Array(parts.iter().map(|p| js::utf16_string(p)).collect())
    }))
}

/// CSS Color 4 spaces DTCG names, as `color()` takes them.
const PREDEFINED_SPACES: [&str; 8] = [
    "srgb",
    "srgb-linear",
    "display-p3",
    "a98-rgb",
    "prophoto-rgb",
    "rec2020",
    "xyz-d65",
    "xyz-d50",
];

/// `colorObjectSchema` (`packages/core/src/io/formats/design-tokens/decode.ts:50`).
fn color_object_schema() -> v::Schema {
    let component = v::union([v::number(), v::literal(JsValue::string("none"))]);
    v::object([
        ("colorSpace", v::string()),
        (
            "components",
            v::pipe(v::array(component), [v::length(3.0).into()]),
        ),
        ("alpha", v::optional(v::number())),
        ("hex", v::optional(v::string())),
    ])
}

/// `tryParseColor(input, profile)`.
fn try_color(input: &str, profile: &JsValue) -> Result<JsValue, String> {
    let profile = match profile {
        JsValue::String(s) => Some(String::from_utf16_lossy(s)),
        _ => None,
    };
    match sg_color::try_parse_color(input.to_owned(), profile)? {
        Some(color) => value(&color),
        None => Ok(JsValue::Null),
    }
}

/// `FUNCTION_SPACES[colorSpace]?.(parts)`, `Object.prototype` members included.
fn function_space(space: &str, parts: &[String]) -> Result<Option<String>, String> {
    let [a, b, c] = parts else {
        return Ok(None);
    };
    // The members whose call with `parts` gives a string or throws; the rest return a falsy value.
    let [
        _,
        define_getter,
        define_setter,
        ..,
        to_string,
        value_of,
        _,
        to_locale_string,
    ] = js_object::OBJECT_PROTOTYPE_KEYS;
    Ok(match space {
        "hsl" | "hwb" => Some(format!("{space}({a} {b}% {c}%")),
        "lab" | "lch" | "oklab" | "oklch" => Some(format!("{space}({}", parts.join(" "))),
        _ => match js_object::inherited(space) {
            None => None,
            Some(Inherited::ObjectPrototype) => {
                return Err("TypeError: FUNCTION_SPACES[colorSpace] is not a function".into());
            }
            // `Object(parts)` is the array, which prints joined by commas.
            Some(Inherited::Function { name: "Object" }) => Some(parts.join(",")),
            Some(Inherited::Function { name })
                if [to_string, value_of, to_locale_string].contains(&name) =>
            {
                // `${FUNCTION_SPACES}`, which these return or print as.
                let spaces = ops::to_js_string(&JsValue::Object(JsObject::new()))?;
                Some(String::from_utf16_lossy(&spaces))
            }
            Some(Inherited::Function { name })
                if [define_getter, define_setter].contains(&name) =>
            {
                return Err(format!(
                    "TypeError: Object.prototype.{name}: Expecting function"
                ));
            }
            Some(Inherited::Function { .. }) => None,
        },
    })
}

/// Port of `decodeColor` (`packages/core/src/io/formats/design-tokens/decode.ts:62`).
pub fn decode_color(
    value: serde_json::Value,
    profile: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (value, profile) = (self::value(&value)?, self::value(&profile)?);
    output(&decode_color_value(value, &profile)?)
}

/// `decodeColor(value, profile)` on JavaScript values: the color, or `null`.
pub fn decode_color_value(value: JsValue, profile: &JsValue) -> Result<JsValue, String> {
    if let JsValue::String(s) = &value {
        return try_color(&String::from_utf16_lossy(s), profile);
    }
    let parsed = v::safe_parse(&color_object_schema(), value);
    if !parsed.success {
        return Ok(JsValue::Null);
    }
    let field = |key: &str| ops::get(&parsed.output, key);
    let text =
        |value: &JsValue| String::from_utf16_lossy(&ops::to_js_string(value).unwrap_or_default());
    let space = text(&field("colorSpace")?);
    let parts: Vec<String> = match field("components")? {
        JsValue::Array(items) => items.iter().map(text).collect(),
        _ => Vec::new(),
    };
    let alpha = match field("alpha")? {
        JsValue::Undefined => JsValue::Number(1.0),
        alpha => alpha,
    };
    let open = if PREDEFINED_SPACES.contains(&space.as_str()) {
        Some(format!("color({space} {}", parts.join(" ")))
    } else {
        function_space(&space, &parts)?
    };
    match open {
        Some(open) => try_color(&format!("{open} / {})", text(&alpha)), profile),
        None => match field("hex")? {
            hex @ JsValue::String(_) if ops::truthy(&hex) => try_color(&text(&hex), profile),
            _ => Ok(JsValue::Null),
        },
    }
}

const FONT_WEIGHTS: [(&str, f64); 18] = [
    ("thin", 100.0),
    ("hairline", 100.0),
    ("extra-light", 200.0),
    ("ultra-light", 200.0),
    ("light", 300.0),
    ("normal", 400.0),
    ("regular", 400.0),
    ("book", 400.0),
    ("medium", 500.0),
    ("semi-bold", 600.0),
    ("demi-bold", 600.0),
    ("bold", 700.0),
    ("extra-bold", 800.0),
    ("ultra-bold", 800.0),
    ("black", 900.0),
    ("heavy", 900.0),
    ("extra-black", 950.0),
    ("ultra-black", 950.0),
];

/// `decodeFontWeight(value)`: the weight, or `None` for `null`.
pub fn decode_font_weight_value(value: &JsValue) -> Option<f64> {
    match value {
        JsValue::Number(n) if (1.0..=1000.0).contains(n) => Some(*n),
        JsValue::String(s) => {
            let lower = String::from_utf16_lossy(s).to_lowercase();
            FONT_WEIGHTS
                .iter()
                .find(|(name, _)| *name == lower)
                .map(|(_, w)| *w)
        }
        _ => None,
    }
}

/// Port of `decodeFontWeight` (`packages/core/src/io/formats/design-tokens/decode.ts:115`).
pub fn decode_font_weight(value: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(decode_font_weight_value(&self::value(&value)?).map_or(serde_json::Value::Null, js::number))
}

/// `decodeFontFamily(value)`: the family, or `None` for `null`.
pub fn decode_font_family_value(value: &JsValue) -> Option<Vec<u16>> {
    let first = match value {
        JsValue::Array(items) => items.first().cloned().unwrap_or(JsValue::Undefined),
        other => other.clone(),
    };
    match &first {
        JsValue::String(s) if !trim(s).is_empty() => Some(trim(s).to_vec()),
        _ => None,
    }
}

/// Port of `decodeFontFamily` (`packages/core/src/io/formats/design-tokens/decode.ts:121`).
pub fn decode_font_family(value: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(decode_font_family_value(&self::value(&value)?)
        .map_or(serde_json::Value::Null, |family| js::utf16_string(&family)))
}

/// `variableTypeOf(token)`: a variable type, `unsupported-type`, or `None` for `undefined`.
pub fn variable_type_of_value(token: &JsValue) -> Result<Option<&'static str>, String> {
    let kind = ops::get(token, "type")?;
    let name = match &kind {
        JsValue::Undefined => {
            return Ok(if reference(&ops::get(token, "value")?).is_some() {
                None
            } else {
                Some("unsupported-type")
            });
        }
        JsValue::String(s) => String::from_utf16_lossy(s),
        _ => String::new(),
    };
    Ok(Some(match name.as_str() {
        _ if !matches!(kind, JsValue::String(_)) => "unsupported-type",
        "color" => "COLOR",
        "dimension" | "duration" | "fontWeight" => "FLOAT",
        "number" => {
            let extensions = ops::get(token, "extensions")?;
            if is_str(&ops::get(&extensions, "com.figma.type")?, "boolean") {
                "BOOLEAN"
            } else {
                "FLOAT"
            }
        }
        "boolean" => "BOOLEAN",
        "fontFamily" | "string" => "STRING",
        // A lone surrogate never names a type, so the lossy name above cannot match by mistake.
        _ => "unsupported-type",
    }))
}

/// Port of `variableTypeOf` (`packages/core/src/io/formats/design-tokens/decode.ts:168`).
pub fn variable_type_of(token: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(variable_type_of_value(&value(&token)?)?
        .map_or_else(js::undefined, |name| serde_json::json!(name)))
}

fn token_segment(segment: &str) -> String {
    let replaced: String = segment
        .chars()
        .map(|c| if matches!(c, '{' | '}' | '.') { '-' } else { c })
        .collect();
    let stripped = replaced.trim_start_matches('$');
    if stripped.is_empty() {
        "token".into()
    } else {
        stripped.into()
    }
}

/// Port of `tokenPath` (`packages/core/src/io/formats/design-tokens/paths.ts:13`).
pub fn token_path(name: String) -> Result<Vec<String>, String> {
    let segments: Vec<String> = name
        .split('/')
        .map(|s| s.trim_matches(ops::is_js_space))
        .filter(|s| !s.is_empty())
        .map(token_segment)
        .collect();
    Ok(if segments.is_empty() {
        vec!["token".into()]
    } else {
        segments
    })
}

pub fn path_name_units(path: &[Vec<u16>]) -> Vec<u16> {
    let kept: Vec<&[u16]> = path
        .iter()
        .filter(|s| **s != units("$root"))
        .map(Vec::as_slice)
        .collect();
    kept.join(&u16::from(b'/'))
}

/// Port of `pathName` (`packages/core/src/io/formats/design-tokens/paths.ts:19`).
pub fn path_name(path: Vec<String>) -> Result<String, String> {
    let kept: Vec<&str> = path
        .iter()
        .map(String::as_str)
        .filter(|s| *s != "$root")
        .collect();
    Ok(kept.join("/"))
}

/// Port of `fileSegment` (`packages/core/src/io/formats/design-tokens/paths.ts:27`).
pub fn file_segment(name: String) -> Result<String, String> {
    let safe: String = name
        .chars()
        .map(|c| {
            if matches!(
                c,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'..='\x1F'
            ) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let safe = safe.trim_start_matches(|c| c == '.' || ops::is_js_space(c));
    let trimmed = safe.trim_matches(ops::is_js_space);
    Ok(if trimmed.is_empty() {
        "Untitled".into()
    } else {
        trimmed.into()
    })
}

/// A tree value: a plain object lives in the arena, so a group that is also a placed token is
/// one object, as in JavaScript, and adding to it changes the caller's token too.
#[derive(Clone)]
enum Slot {
    Value(JsValue),
    Object(usize),
}

type Arena = Vec<Vec<(Vec<u16>, Slot)>>;

fn intern(arena: &mut Arena, value: &JsValue) -> Slot {
    let JsValue::Object(object) = value else {
        return Slot::Value(value.clone());
    };
    let entries = object
        .iter()
        .map(|(k, v)| (k.to_vec(), intern(arena, v)))
        .collect();
    arena.push(entries);
    Slot::Object(arena.len() - 1)
}

fn set(arena: &mut Arena, id: usize, key: &[u16], slot: Slot) {
    match arena[id].iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 = slot,
        None => arena[id].push((key.to_vec(), slot)),
    }
}

fn materialize(arena: &Arena, slot: &Slot) -> JsValue {
    match slot {
        Slot::Value(v) => v.clone(),
        Slot::Object(id) => {
            let mut object = JsObject::new();
            for (k, v) in &arena[*id] {
                object.insert(k.as_slice(), materialize(arena, v));
            }
            JsValue::Object(object)
        }
    }
}

/// Port of `tokenTree` (`packages/core/src/io/formats/design-tokens/paths.ts:68`).
pub fn token_tree(tokens: &mut serde_json::Value) -> Result<serde_json::Value, String> {
    let input = value(tokens)?;
    let mut arena: Arena = vec![Vec::new()];
    let mut placed = Vec::new();
    for (index, item) in iterate(&input, "tokens")?.into_iter().enumerate() {
        let path = ops::get(&item, "path")?;
        let token = ops::get(&item, "token")?;
        let (segments, last) = match &path {
            JsValue::Array(items) => {
                let init = items.get(..items.len().saturating_sub(1)).unwrap_or(&[]);
                let last = items.last().cloned().unwrap_or(JsValue::Undefined);
                (init.to_vec(), last)
            }
            JsValue::String(s) => {
                let init = s.get(..s.len().saturating_sub(1)).unwrap_or(&[]);
                let last = s
                    .last()
                    .map_or(JsValue::Undefined, |u| JsValue::String(vec![*u]));
                (code_points(init), last)
            }
            _ => {
                ops::check_readable(&path, "slice")?;
                return Err("TypeError: path.slice is not a function".into());
            }
        };
        let token = intern(&mut arena, &token);
        if let Slot::Object(_) = token {
            placed.push((index, token.clone()));
        }
        let mut group = 0;
        for segment in &segments {
            let segment = ops::to_js_string(segment)?;
            let next = arena[group]
                .iter()
                .find(|(k, _)| *k == segment)
                .map(|e| e.1.clone());
            let child = match next {
                Some(Slot::Object(id)) => id,
                _ => {
                    arena.push(Vec::new());
                    arena.len() - 1
                }
            };
            set(&mut arena, group, &segment, Slot::Object(child));
            group = child;
        }
        let last = if ops::nullish(&last) {
            units("token")
        } else {
            ops::to_js_string(&last)?
        };
        set(&mut arena, group, &last, token);
    }
    if let JsValue::Array(mut items) | JsValue::Set(mut items) = input.clone()
        && !placed.is_empty()
    {
        for (index, token) in &placed {
            if let Some(JsValue::Object(item)) = items.get_mut(*index) {
                item.insert("token", materialize(&arena, token));
            }
        }
        let after = match input {
            JsValue::Set(_) => JsValue::Set(items),
            _ => JsValue::Array(items),
        };
        *tokens = output(&after)?;
    }
    output(&materialize(&arena, &Slot::Object(0)))
}

/// Port of `tokenReference` (`packages/core/src/io/formats/design-tokens/paths.ts:86`).
pub fn token_reference(path: Vec<String>) -> Result<String, String> {
    Ok(format!("{{{}}}", path.join(".")))
}

/// Port of `confinedDesignSystemPath` (`packages/core/src/io/formats/design-tokens/project.ts:73`).
pub fn confined_design_system_path(path: String) -> Result<bool, String> {
    let path = units(&path);
    if trim(&path).is_empty() {
        return Ok(false);
    }
    let normalized = read::normalize(&path);
    if normalized == units(".") || read::is_absolute(&normalized) {
        return Ok(false);
    }
    Ok(!normalized
        .split(|u| *u == u16::from(b'/'))
        .any(|s| s == units("..").as_slice()))
}

/// Port of `documentTokens` (`packages/core/src/io/formats/design-tokens/read.ts:116`).
pub fn document_tokens(parsed: serde_json::Value) -> Result<serde_json::Value, String> {
    let tokens = read::document_tokens(&value(&parsed)?)?;
    output(&JsValue::Array(
        tokens.iter().map(read::Token::to_js).collect(),
    ))
}

/// Port of `readDesignTokens` (`packages/core/src/io/formats/design-tokens/read.ts:348`).
pub fn read_design_tokens(files: serde_json::Value) -> Result<serde_json::Value, String> {
    output(&read::read_design_tokens(&value(&files)?)?)
}

/// Port of `isShadow` (`packages/core/src/io/formats/design-tokens/styles.ts:129`).
pub fn is_shadow(effect: serde_json::Value) -> Result<bool, String> {
    let kind = ops::get(&value(&effect)?, "type")?;
    Ok(is_str(&kind, "DROP_SHADOW") || is_str(&kind, "INNER_SHADOW"))
}

/// Port of `withOriginalName` (`packages/core/src/io/formats/design-tokens/styles.ts:238`).
pub fn with_original_name(
    token: serde_json::Value,
    name: String,
    path: Vec<String>,
) -> Result<serde_json::Value, String> {
    if path_name(path)? == name {
        return Ok(token);
    }
    let token = value(&token)?;
    let extensions = ops::get(&token, "$extensions")?;
    let own = if ops::nullish(&extensions) {
        JsValue::Undefined
    } else {
        ops::get(&extensions, PAIRDRAW_EXTENSION)?
    };
    let mut named = match &own {
        JsValue::Object(object) => object.clone(),
        _ => JsObject::new(),
    };
    named.insert("name", JsValue::string(&name));
    let mut merged = object_of(spread(&extensions));
    merged.insert(PAIRDRAW_EXTENSION, JsValue::Object(named));
    let mut out = object_of(spread(&token));
    out.insert("$extensions", JsValue::Object(merged));
    output(&JsValue::Object(out))
}

/// Port of `designTokenIssueMessage` (`packages/core/src/io/formats/design-tokens/types.ts:45`).
pub fn design_token_issue_message(issue: serde_json::Value) -> Result<serde_json::Value, String> {
    let issue = value(&issue)?;
    let kind = ops::get(&issue, "kind")?;
    let field =
        |key: &str| -> Result<Vec<u16>, String> { ops::to_js_string(&ops::get(&issue, key)?) };
    let mut out = Vec::new();
    let mut push = |parts: Vec<Vec<u16>>| parts.into_iter().for_each(|p| out.extend(p));
    let s = units;
    if is_str(&kind, "unsupported-expression") {
        push(vec![
            field("collection")?,
            s(" / "),
            field("mode")?,
            s(": "),
            field("token")?,
            s(" uses an expression that token export does not support"),
        ]);
    } else if is_str(&kind, "missing-value") {
        push(vec![
            field("collection")?,
            s(" / "),
            field("mode")?,
            s(": "),
            field("token")?,
            s(" has no value in this mode"),
        ]);
    } else if is_str(&kind, "missing-alias") {
        push(vec![
            field("collection")?,
            s(" / "),
            field("mode")?,
            s(": "),
            field("token")?,
            s(" points at a variable that is gone"),
        ]);
    } else if is_str(&kind, "duplicate-path") {
        push(vec![
            field("collection")?,
            s(": "),
            field("token")?,
            s(" has the same token path as another variable"),
        ]);
    } else if is_str(&kind, "ambiguous-reference") {
        push(vec![
            field("style")?,
            s(": "),
            field("field")?,
            s(" refers to "),
            field("token")?,
            s(", a path several collections hold, so other tools may read another variable"),
        ]);
    } else {
        push(vec![
            field("style")?,
            s(": an effect style with no visible shadow has no token"),
        ]);
    }
    Ok(js::utf16_string(&out))
}

/// `value.toFixed(6)`: the exact decimal value, halves rounded away from zero.
fn to_fixed6(x: f64) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return js::number_to_string(x);
    }
    let exact = format!("{:.1100}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = format!("{int}{}", &frac[..6]).into_bytes();
    if frac.as_bytes().get(6).is_some_and(|d| *d >= b'5') {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let text = String::from_utf8_lossy(&digits).into_owned();
    let (int, frac) = text.split_at(text.len() - 6);
    let sign = if x < 0.0 { "-" } else { "" };
    format!("{sign}{int}.{frac}")
}

fn trim_value(value: &JsValue) -> Result<f64, String> {
    match value {
        JsValue::Number(n) => Ok(to_fixed6(*n).parse().unwrap_or(f64::NAN)),
        _ => {
            ops::check_readable(value, "toFixed")?;
            Err("TypeError: value.toFixed is not a function".into())
        }
    }
}

/// Port of `trimNumber` (`packages/core/src/io/formats/design-tokens/values.ts:9`).
pub fn trim_number(value: f64) -> Result<f64, String> {
    trim_value(&JsValue::Number(value))
}

/// A `profile = 'srgb'` argument.
fn profile_arg(profile: &serde_json::Value) -> Result<JsValue, String> {
    Ok(match value(profile)? {
        JsValue::Undefined => JsValue::string("srgb"),
        other => other,
    })
}

fn color_token(color: &JsValue, profile: &JsValue) -> Result<JsValue, String> {
    let color_json = output(color)?;
    let shown = if is_str(profile, "srgb") {
        color_json
    } else {
        // A profile that is not a string compares unequal to both, as "" does.
        let from = match profile {
            JsValue::String(units) => String::from_utf16_lossy(units),
            _ => String::new(),
        };
        sg_color::convert_color(color_json, from, "srgb".into(), None)?
    };
    let channel = |key: &str| Ok::<_, String>(JsValue::Number(trim_value(&ops::get(color, key)?)?));
    let components = JsValue::Array(vec![channel("r")?, channel("g")?, channel("b")?]);
    let alpha = channel("a")?;
    let hex = sg_color::color_to_hex(shown)?.to_lowercase();
    Ok(JsValue::Object(
        [
            ("colorSpace", profile.clone()),
            ("components", components),
            ("alpha", alpha),
            ("hex", JsValue::string(&hex)),
        ]
        .into_iter()
        .collect(),
    ))
}

/// Port of `colorTokenValue` (`packages/core/src/io/formats/design-tokens/values.ts:40`).
pub fn color_token_value(
    color: serde_json::Value,
    profile: serde_json::Value,
) -> Result<serde_json::Value, String> {
    output(&color_token(&value(&color)?, &profile_arg(&profile)?)?)
}

fn dimension(px: &JsValue) -> Result<JsValue, String> {
    Ok(JsValue::Object(
        [
            ("value", JsValue::Number(trim_value(px)?)),
            ("unit", JsValue::string("px")),
        ]
        .into_iter()
        .collect(),
    ))
}

/// Port of `dimensionTokenValue` (`packages/core/src/io/formats/design-tokens/values.ts:51`).
pub fn dimension_token_value(px: f64) -> Result<serde_json::Value, String> {
    output(&dimension(&JsValue::Number(px))?)
}

fn shadow_value(effect: &JsValue, profile: &JsValue) -> Result<JsValue, String> {
    let get = |key: &str| ops::get(effect, key);
    let mut shadow = JsObject::new();
    shadow.insert("color", color_token(&get("color")?, profile)?);
    shadow.insert("offsetX", dimension(&ops::get(&get("offset")?, "x")?)?);
    shadow.insert("offsetY", dimension(&ops::get(&get("offset")?, "y")?)?);
    shadow.insert("blur", dimension(&get("radius")?)?);
    shadow.insert("spread", dimension(&get("spread")?)?);
    if is_str(&get("type")?, "INNER_SHADOW") {
        shadow.insert("inset", JsValue::Bool(true));
    }
    Ok(JsValue::Object(shadow))
}

/// Port of `shadowTokenValue` (`packages/core/src/io/formats/design-tokens/styles.ts:145`).
pub fn shadow_token_value(
    effects: serde_json::Value,
    profile: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let JsValue::Array(effects) = value(&effects)? else {
        ops::check_readable(&value(&effects)?, "filter")?;
        return Err("TypeError: effects.filter is not a function".into());
    };
    let profile = profile_arg(&profile)?;
    let mut shadows = Vec::new();
    for effect in &effects {
        if is_shadow(output(effect)?)? && ops::truthy(&ops::get(effect, "visible")?) {
            shadows.push(effect);
        }
    }
    let mut values = shadows
        .into_iter()
        .map(|effect| shadow_value(effect, &profile))
        .collect::<Result<Vec<_>, _>>()?;
    match values.len() {
        0 => Ok(js::undefined()),
        1 => output(&values.remove(0)),
        _ => output(&JsValue::Array(values)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn paths_and_segments() {
        assert_eq!(
            token_path(" Brand / .x{y} / $$ ".into()),
            Ok(vec!["Brand".into(), "-x-y-".into(), "token".into()])
        );
        assert_eq!(token_path("//".into()), Ok(vec!["token".into()]));
        assert_eq!(file_segment("..a/b:c".into()), Ok("a-b-c".into()));
        assert_eq!(file_segment(" . ".into()), Ok("Untitled".into()));
        assert_eq!(confined_design_system_path("a/../../b".into()), Ok(false));
        assert_eq!(confined_design_system_path("a/./b".into()), Ok(true));
        assert_eq!(confined_design_system_path("/a".into()), Ok(false));
    }

    // Expected values from Node: `decodeColor` of the same arguments.
    #[test]
    fn colors_decode() {
        let p3 = json!("display-p3");
        let object = |space: &str, hex| json!({"colorSpace": space, "components": [0.5, "none", 1e-7], "alpha": 0.5, "hex": hex});
        assert_eq!(
            decode_color(json!("red"), json!({"$undefined": true})),
            Ok(json!({"r": 1, "g": 0, "b": 0, "a": 1}))
        );
        assert_eq!(
            decode_color(object("display-p3", "#ff0000"), p3.clone()),
            Ok(json!({"r": 0.5, "g": 0, "b": 1e-7, "a": 0.5}))
        );
        assert_eq!(
            decode_color(object("nope", "#ff0000"), p3.clone()),
            Ok(json!({"r": 1, "g": 0, "b": 0, "a": 1}))
        );
        assert_eq!(
            decode_color(object("hsl", "#ff0000"), p3.clone()),
            Ok(json!(null))
        );
        assert_eq!(
            decode_color(object("__proto__", "#ff0000"), p3.clone()),
            Err("TypeError: FUNCTION_SPACES[colorSpace] is not a function".into())
        );
        assert_eq!(
            decode_color(json!({"colorSpace": "srgb", "components": [1, 0]}), p3),
            Ok(json!(null))
        );
    }

    #[test]
    fn references() {
        assert_eq!(reference_path(json!("{a.b}")), Ok(json!(["a", "b"])));
        assert_eq!(reference_path(json!("{}")), Ok(json!(null)));
        assert_eq!(reference_path(json!("{a{b}")), Ok(json!(null)));
    }

    #[test]
    fn trees_nest_tokens() {
        let mut tokens = json!([{"path": ["a", "b"], "token": 1}, {"path": [], "token": 2}]);
        assert_eq!(
            token_tree(&mut tokens),
            Ok(json!({"a": {"b": 1}, "token": 2}))
        );
        // A group that is also a placed token is that token: adding to it changes the caller's.
        let mut shared = json!([{"path": ["g"], "token": {}}, {"path": ["g", "x"], "token": 1}]);
        assert_eq!(token_tree(&mut shared), Ok(json!({"g": {"x": 1}})));
        assert_eq!(shared[0]["token"], json!({"x": 1}));
    }

    #[test]
    fn keeps_original_names() {
        let token = json!({"$type": "color", "$extensions": {"x": 1}});
        assert_eq!(
            with_original_name(token, "a.b".into(), vec!["a-b".into()]),
            Ok(json!({"$type": "color", "$extensions": {"x": 1, "dev.pairdraw": {"name": "a.b"}}}))
        );
    }

    #[test]
    fn token_values_keep_six_decimals() {
        assert_eq!(trim_number(0.1 + 0.2), Ok(0.3));
        assert_eq!(trim_number(1.000_000_5), Ok(1.000_001));
        let px = dimension_token_value(2.5);
        assert_eq!(px, Ok(serde_json::json!({ "value": 2.5, "unit": "px" })));
        let red = serde_json::json!({ "r": 1, "g": 0, "b": 0, "a": 1 });
        let token = color_token_value(red, serde_json::json!({ "$undefined": true }));
        let expected = serde_json::json!({
            "colorSpace": "srgb", "components": [1, 0, 0], "alpha": 1, "hex": "#ff0000"
        });
        assert_eq!(token, Ok(expected));
        let none = shadow_token_value(serde_json::json!([]), serde_json::json!("srgb"));
        assert_eq!(none, Ok(js::undefined()));
    }
}
