//! The Rust port of `packages/fig/src/node-change/font/`, shared by `fig-font-rs` and the
//! `importStyleRuns` port (`fig-style-runs`).
//!
//! The originals are typed, but run as plain JavaScript, so an argument of any shape reaches
//! them: property reads, `String()`, `Number()`, truthiness and iteration follow JavaScript here.
//! The module is strict code, so assigning a property on a primitive throws.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use emit::js;

type Res<T> = Result<T, String>;

/// JS `Math.round`: the nearest integer, halves toward positive infinity (`-2.5` gives `-2`,
/// where Rust's `round` gives `-3`), and `-0` for negatives that round to zero.
fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x == x.trunc() {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

const BOOLEAN_FEATURES: [(&str, &str); 6] = [
    ("fontVariantCommonLigatures", "LIGA"),
    ("fontVariantContextualLigatures", "CALT"),
    ("fontVariantDiscretionaryLigatures", "DLIG"),
    ("fontVariantHistoricalLigatures", "HLIG"),
    ("fontVariantOrdinal", "ORDN"),
    ("fontVariantSlashedZero", "ZERO"),
];

type EnumValues = &'static [(&'static str, &'static [&'static str])];

const ENUM_FEATURES: [(&str, EnumValues); 4] = [
    (
        "fontVariantNumericFigure",
        &[("LINING", &["LNUM"]), ("OLDSTYLE", &["ONUM"])],
    ),
    (
        "fontVariantNumericSpacing",
        &[("PROPORTIONAL", &["PNUM"]), ("TABULAR", &["TNUM"])],
    ),
    (
        "fontVariantNumericFraction",
        &[("DIAGONAL", &["FRAC"]), ("STACKED", &["AFRC"])],
    ),
    (
        "fontVariantCaps",
        &[
            ("SMALL", &["SMCP"]),
            ("PETITE", &["PCAP"]),
            ("ALL_SMALL", &["SMCP", "C2SC"]),
            ("ALL_PETITE", &["PCAP", "C2PC"]),
            ("UNICASE", &["UNIC"]),
            ("TITLING", &["TITL"]),
        ],
    ),
];

/// `ENUM_FEATURE_EXPORT` (`packages/fig/src/node-change/font/features.ts:49`).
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

fn enum_feature_export(tag: &str) -> Option<(&'static str, &'static str)> {
    ENUM_FEATURE_EXPORT
        .iter()
        .find(|(t, _, _)| *t == tag)
        .map(|(_, field, value)| (*field, *value))
}

/// The `OpenTypeFeature` enum of Figma's schema (`packages/kiwi/src/fig/schema/fig.kiwi:694`).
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
    // SS01..SS20 and CV01..CV99.
    let numbered = |prefix: &str, max: u32| {
        tag.strip_prefix(prefix).is_some_and(|n| {
            n.len() == 2
                && n.bytes().all(|b| b.is_ascii_digit())
                && n.parse::<u32>().is_ok_and(|n| (1..=max).contains(&n))
        })
    };
    numbered("SS", 20) || numbered("CV", 99)
}

// ---- JavaScript values ----

pub fn marker(o: &Map<String, Value>) -> Option<(&str, &Value)> {
    if o.len() != 1 {
        return None;
    }
    let (key, value) = o.iter().next()?;
    key.starts_with('$').then_some((key.as_str(), value))
}

/// The value with `undefined` read as absent.
pub fn defined(v: &Value) -> Option<&Value> {
    (!js::is_undefined(v)).then_some(v)
}

fn type_name(v: Option<&Value>) -> &'static str {
    match v {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(_) => "value",
    }
}

/// `v[key]`: a `TypeError` on `null` and `undefined`, own keys of plain objects, and nothing on
/// any other value for the keys these functions read.
pub fn prop<'a>(v: Option<&'a Value>, key: &str) -> Res<Option<&'a Value>> {
    match v {
        None | Some(Value::Null) => Err(format!(
            "TypeError: Cannot read properties of {} (reading '{key}')",
            type_name(v)
        )),
        Some(Value::Object(o)) => match marker(o) {
            None => Ok(o.get(key).and_then(defined)),
            Some(("$object", inner)) => Ok(inner.get(key).and_then(defined)),
            Some(_) => Ok(None),
        },
        Some(_) => Ok(None),
    }
}

pub fn number_of(v: &Value) -> Option<f64> {
    js::as_number(v)
}

pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(v) => match number_of(v) {
            Some(n) => n != 0.0 && !n.is_nan(),
            None => !matches!(v.as_object().and_then(marker), Some(("$bigint", b)) if b == "0"),
        },
    }
}

/// `String(v)`.
pub fn to_js_string(v: Option<&Value>) -> String {
    let Some(v) = v else {
        return "undefined".into();
    };
    if let Some(n) = number_of(v) {
        return js::number_to_string(n);
    }
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match defined(item) {
                None | Some(Value::Null) => String::new(),
                Some(item) => to_js_string(Some(item)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(o) => match marker(o) {
            Some(("$bigint", b)) => b.as_str().unwrap_or_default().to_owned(),
            Some(("$bytes" | "$buffer", b)) => b
                .as_array()
                .map(|b| {
                    b.iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_default(),
            Some(("$utf16", _)) => js::string_units(v)
                .map(|u| String::from_utf16_lossy(&u))
                .unwrap_or_default(),
            Some(("$map", _)) => "[object Map]".into(),
            Some(("$set", _)) => "[object Set]".into(),
            _ => "[object Object]".into(),
        },
        Value::Number(_) => String::new(),
    }
}

fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

/// `Number(string)`.
fn string_to_number(text: &str) -> f64 {
    let s = text.trim_matches(is_js_space);
    if s.is_empty() {
        return 0.0;
    }
    let radix = match s.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => 10,
    };
    if radix != 10 {
        let rest = &s[2..];
        if rest.is_empty() || !rest.chars().all(|c| c.is_digit(radix)) {
            return f64::NAN;
        }
        let digit = |c: char| f64::from(c.to_digit(radix).unwrap_or(0));
        return rest
            .chars()
            .fold(0.0, |acc, c| acc * f64::from(radix) + digit(c));
    }
    let (sign, body) = match s.as_bytes()[0] {
        b'-' => (-1.0, &s[1..]),
        b'+' => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    if body == js::number_to_string(f64::INFINITY) {
        return sign * f64::INFINITY;
    }
    let decimal = |b: u8| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-');
    if body.starts_with(['+', '-']) || !body.bytes().all(decimal) {
        return f64::NAN;
    }
    body.parse::<f64>().map_or(f64::NAN, |n| sign * n)
}

/// `Number(v)`, a `TypeError` for a bigint, as arithmetic with numbers throws.
pub fn to_number(v: Option<&Value>) -> Res<f64> {
    let Some(v) = v else {
        return Ok(f64::NAN);
    };
    if let Some(n) = number_of(v) {
        return Ok(n);
    }
    Ok(match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) => string_to_number(s),
        Value::Array(_) => string_to_number(&to_js_string(Some(v))),
        Value::Object(o) => match marker(o) {
            Some(("$bigint", _)) => {
                return Err("TypeError: Cannot mix BigInt and other types".into());
            }
            Some(("$bytes" | "$buffer" | "$utf16", _)) => string_to_number(&to_js_string(Some(v))),
            _ => f64::NAN,
        },
        Value::Number(_) => f64::NAN,
    })
}

/// `a === b` for values that arrived separately: objects are never the same one.
pub fn strict_equals(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) | (Some(Value::Null), Some(Value::Null)) => true,
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        (Some(x), Some(y)) => match (number_of(x), number_of(y)) {
            (Some(x), Some(y)) => x == y,
            _ => match (
                x.as_object().and_then(marker),
                y.as_object().and_then(marker),
            ) {
                (Some(("$bigint", x)), Some(("$bigint", y))) => x == y,
                _ => false,
            },
        },
        _ => false,
    }
}

/// What `for (const x of v)` visits.
///
/// An empty `name` is a loop over an expression V8 cannot name, as `for (const x of a.b ?? [])`:
/// it words the error with the value's type, as `number 5 is not iterable (cannot read property
/// Symbol(Symbol.iterator))`.
pub fn iterate(v: Option<&Value>, name: &str) -> Res<Vec<Value>> {
    let not_iterable = || {
        if !name.is_empty() {
            return Err(format!("TypeError: {name} is not iterable"));
        }
        let what = match v {
            Some(v) if number_of(v).is_some() => format!("number {}", to_js_string(Some(v))),
            Some(Value::Bool(b)) => format!("boolean {b}"),
            _ => "object".to_owned(),
        };
        Err(format!(
            "TypeError: {what} is not iterable (cannot read property Symbol(Symbol.iterator))"
        ))
    };
    let Some(v) = v else {
        return not_iterable();
    };
    match v {
        Value::Array(items) => Ok(items.clone()),
        Value::String(s) => Ok(s.chars().map(|c| Value::String(c.into())).collect()),
        Value::Object(o) => match marker(o) {
            Some(("$set" | "$bytes" | "$buffer", items)) => {
                Ok(items.as_array().cloned().unwrap_or_default())
            }
            Some(("$map", entries)) => Ok(entries.as_array().cloned().unwrap_or_default()),
            _ => not_iterable(),
        },
        _ => not_iterable(),
    }
}

/// `tag.toUpperCase()`.
fn to_upper_case(tag: Option<&Value>, name: &str) -> Res<String> {
    match tag {
        Some(Value::String(s)) => Ok(s.to_uppercase()),
        None | Some(Value::Null) => Err(format!(
            "TypeError: Cannot read properties of {} (reading 'toUpperCase')",
            type_name(tag)
        )),
        Some(_) => Err(format!("TypeError: {name}.toUpperCase is not a function")),
    }
}

// ---- features.ts ----

fn add_feature(features: &mut Vec<Value>, tag: Option<&Value>, enabled: Value) -> Res<()> {
    let normalized = to_upper_case(tag, "tag")?;
    if features.iter().any(|f| f["tag"] == normalized.as_str()) {
        return Ok(());
    }
    features.push(json!({ "tag": normalized, "enabled": enabled }));
    Ok(())
}

/// Port of `convertFontFeatures` (`packages/fig/src/node-change/font/features.ts:70`).
pub fn convert_font_features(nc: &Value) -> Result<Vec<Value>, String> {
    let nc = defined(nc);
    let mut features = Vec::new();
    for (field, tag) in BOOLEAN_FEATURES {
        if let Some(enabled) = prop(nc, field)? {
            add_feature(&mut features, Some(&json!(tag)), enabled.clone())?;
        }
    }
    for (field, values) in ENUM_FEATURES {
        let key = to_js_string(prop(nc, field)?);
        if js_object::is_object_prototype_key(&key) {
            // The table is a plain object, so it also finds what `Object.prototype` holds: an
            // inherited method or the prototype itself, neither of which has `toUpperCase`.
            return Err("TypeError: tag.toUpperCase is not a function".into());
        }
        if let Some((_, tags)) = values.iter().find(|(value, _)| *value == key) {
            for tag in *tags {
                add_feature(&mut features, Some(&json!(tag)), json!(true))?;
            }
        }
    }
    for (list, enabled) in [
        ("toggledOnOTFeatures", true),
        ("toggledOffOTFeatures", false),
    ] {
        let tags = match prop(nc, list)? {
            None | Some(Value::Null) => Vec::new(),
            tags => iterate(tags, "")?,
        };
        for tag in &tags {
            add_feature(&mut features, defined(tag), json!(enabled))?;
        }
    }
    Ok(features)
}

/// Writes `nc[key] = value` as strict code does. Named properties of arrays and other exotic
/// objects are not part of their recorded shape, so they go to `hidden`, where reads find them.
fn assign(nc: &mut Value, hidden: &mut Map<String, Value>, key: &str, value: Value) -> Res<()> {
    if js::is_undefined(nc) || nc.is_null() {
        let kind = if nc.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot set properties of {kind} (setting '{key}')"
        ));
    }
    if number_of(nc).is_some() || matches!(nc, Value::Bool(_) | Value::String(_)) {
        return Err(format!(
            "TypeError: Cannot create property '{key}' on a primitive"
        ));
    }
    match nc {
        Value::Object(o) => match marker(o).map(|(k, _)| k) {
            None => {
                o.insert(key.to_owned(), value);
            }
            Some("$object") => {
                if let Some(Value::Object(inner)) = o.get_mut("$object") {
                    inner.insert(key.to_owned(), value);
                }
            }
            Some("$utf16" | "$bigint") => {
                return Err(format!(
                    "TypeError: Cannot create property '{key}' on a primitive"
                ));
            }
            Some(_) => {
                hidden.insert(key.to_owned(), value);
            }
        },
        _ => {
            hidden.insert(key.to_owned(), value);
        }
    }
    Ok(())
}

fn read<'a>(nc: &'a Value, hidden: &'a Map<String, Value>, key: &str) -> Res<Option<&'a Value>> {
    match hidden.get(key) {
        Some(v) => Ok(defined(v)),
        None => prop(defined(nc), key),
    }
}

/// Port of `applyFontFeaturesToKiwi` (`packages/fig/src/node-change/font/features.ts:122`).
///
/// The original changes `nc` in place: this port takes it by `&mut` and must leave it as the original does. `record` keeps the arguments after each call and the output; `diff` compares both.
pub fn apply_font_features_to_kiwi(nc: &mut Value, features: Value) -> Result<(), String> {
    let mut hidden = Map::new();
    let mut toggled_on: Vec<String> = Vec::new();
    let mut toggled_off: Vec<String> = Vec::new();
    let mut cleared: Vec<&'static str> = Vec::new();

    for feature in iterate(defined(&features), "features")? {
        let tag = to_upper_case(prop(defined(&feature), "tag")?, "feature.tag")?;
        let enabled = prop(defined(&feature), "enabled")?.cloned();
        let on = truthy(enabled.as_ref());
        if let Some((field, _)) = BOOLEAN_FEATURES.iter().find(|(_, t)| *t == tag) {
            assign(
                nc,
                &mut hidden,
                field,
                enabled.unwrap_or_else(js::undefined),
            )?;
            continue;
        }
        if let Some((field, value)) = enum_feature_export(&tag) {
            if on {
                assign(nc, &mut hidden, field, json!(value))?;
                cleared.retain(|f| *f != field);
            } else if read(nc, &hidden, field)?.is_none() && !cleared.contains(&field) {
                cleared.push(field);
            }
            continue;
        }
        if !is_ot_feature_tag(&tag) {
            continue;
        }
        if on {
            toggled_on.push(tag);
        } else {
            toggled_off.push(tag);
        }
    }
    for field in cleared {
        assign(nc, &mut hidden, field, json!("NORMAL"))?;
    }
    if !toggled_on.is_empty() {
        assign(nc, &mut hidden, "toggledOnOTFeatures", json!(toggled_on))?;
    }
    if !toggled_off.is_empty() {
        assign(nc, &mut hidden, "toggledOffOTFeatures", json!(toggled_off))?;
    }
    Ok(())
}

// ---- style.ts ----

/// `FONT_WEIGHT_NAMES` (`packages/scene-graph/src/font-style.ts:15`), for 100 to 900.
const FONT_WEIGHT_NAMES: &str =
    "Thin ExtraLight Light Regular Medium SemiBold Bold ExtraBold Black";

/// `FONT_WEIGHT_ALIASES` (`packages/scene-graph/src/font-style.ts:27`).
const FONT_WEIGHT_ALIASES: [(f64, &[&str]); 9] = [
    (100.0, &["thin", "hairline", "extrathin", "ultrathin"]),
    (200.0, &["extralight", "ultralight"]),
    (300.0, &["light"]),
    (400.0, &["regular", "normal", "book", "roman", "plain"]),
    (500.0, &["medium"]),
    (600.0, &["semibold", "demibold"]),
    (700.0, &["bold"]),
    (800.0, &["extrabold", "ultrabold"]),
    (900.0, &["black", "heavy"]),
];

/// `FONT_WIDTH_NAMES` (`packages/scene-graph/src/font-style.ts:49`).
const FONT_WIDTH_NAMES: &str = "ultracondensed ultracompressed extracompressed extracondensed \
compressed condensed narrow semicompressed semicondensed demicondensed semiexpanded semiextended \
expanded extended wide extraexpanded extraextended ultraexpanded ultraextended";

/// `standardStyleName` (`packages/scene-graph/src/font-style.ts:117`).
fn standard_style_name(weight: Option<&Value>, italic: Option<&Value>) -> Res<String> {
    let rounded = math_round(to_number(weight)? / 100.0) * 100.0;
    let label = FONT_WEIGHT_NAMES
        .split(' ')
        .zip(1u8..)
        .find(|(_, n)| f64::from(*n) * 100.0 == rounded)
        .map_or("Regular", |(label, _)| label);
    if !truthy(italic) {
        return Ok(label.to_owned());
    }
    Ok(if label == "Regular" {
        "Italic".to_owned()
    } else {
        format!("{label} Italic")
    })
}

/// Removes the first match of the alternatives, tried longest first at each position.
fn remove_first(text: &str, names: &[&str]) -> String {
    let mut sorted = names.to_vec();
    sorted.sort_by_key(|n| std::cmp::Reverse(n.len()));
    for (at, _) in text.char_indices() {
        if let Some(name) = sorted.iter().find(|n| text[at..].starts_with(**n)) {
            return format!("{}{}", &text[..at], &text[at + name.len()..]);
        }
    }
    text.to_owned()
}

/// `weightOfStyleName` (`packages/scene-graph/src/font-style.ts:76`), on `[a-z0-9]` text.
fn weight_of_style_name(name: &str) -> f64 {
    let b = name.as_bytes();
    for i in 0..b.len().saturating_sub(2) {
        let hundreds = matches!(b[i], b'1'..=b'9') && b[i + 1] == b'0' && b[i + 2] == b'0';
        let before = i == 0 || !b[i - 1].is_ascii_digit();
        let after = i + 3 == b.len() || !b[i + 3].is_ascii_digit();
        if hundreds && before && after {
            return f64::from(b[i] - b'0') * 100.0;
        }
    }
    FONT_WEIGHT_ALIASES
        .iter()
        .find(|(_, names)| names.contains(&name))
        .map_or(400.0, |(w, _)| *w)
}

/// `parseFontStyle` (`packages/scene-graph/src/font-style.ts:81`).
fn parse_font_style(style: Option<&Value>) -> Res<(f64, bool)> {
    let raw = match style {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err("TypeError: style.toLowerCase is not a function".into()),
    };
    let lower = raw.to_lowercase();
    let without_slant = remove_first(&lower, &["italic", "oblique"]);
    let normalized: String = without_slant
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect();
    let weight = weight_of_style_name(&remove_first(
        &normalized,
        &FONT_WIDTH_NAMES.split(' ').collect::<Vec<_>>(),
    ));
    let ascii = raw.to_ascii_lowercase();
    Ok((
        weight,
        ascii.contains("italic") || ascii.contains("oblique"),
    ))
}

/// Port of `standardStyleNamer` (`packages/fig/src/node-change/font/style.ts:14`).
pub fn standard_style_namer(_family: Value, weight: Value, italic: Value) -> Result<Value, String> {
    standard_style_name(defined(&weight), defined(&italic)).map(Value::String)
}

/// Port of `savedFace` (`packages/fig/src/node-change/font/style.ts:54`).
pub fn saved_face(text: Value, font_name: Value) -> Result<Value, String> {
    let font_name = defined(&font_name);
    let metas = match prop(defined(&text), "derivedTextData")? {
        None | Some(Value::Null) => None,
        data => prop(data, "fontMetaData")?,
    };
    let meta = match metas {
        None | Some(Value::Null) => None,
        Some(Value::Array(items)) => {
            let mut found = None;
            for item in items {
                // `({ key }) => ...` destructures its parameter.
                match defined(item) {
                    None => {
                        return Err("TypeError: Cannot destructure property 'key' of 'undefined' as it is undefined.".into());
                    }
                    Some(Value::Null) => {
                        return Err("TypeError: Cannot destructure property 'key' of 'object null' as it is null.".into());
                    }
                    Some(_) => {}
                }
                let key = prop(defined(item), "key")?;
                if strict_equals(prop(key, "family")?, prop(font_name, "family")?)
                    && strict_equals(prop(key, "style")?, prop(font_name, "style")?)
                {
                    found = Some(item);
                    break;
                }
            }
            found
        }
        Some(Value::Object(o)) if matches!(marker(o), Some(("$bytes" | "$buffer", b)) if b.as_array().is_some_and(Vec::is_empty)) => {
            None
        }
        Some(_) => {
            return Err(
                "TypeError: text.derivedTextData?.fontMetaData?.find is not a function".into(),
            );
        }
    };
    if let Some(meta) = meta
        && let Some(weight) = prop(Some(meta), "fontWeight")?
    {
        let italic = prop(Some(meta), "fontStyle")? == Some(&json!("ITALIC"));
        return Ok(json!({ "fontWeight": weight, "italic": italic }));
    }
    let (weight, italic) = parse_font_style(prop(font_name, "style")?)?;
    Ok(json!({ "fontWeight": js::number(weight), "italic": italic }))
}

// ---- variations.ts ----

fn to_int32(n: f64) -> i32 {
    if !n.is_finite() {
        return 0;
    }
    (n.trunc().rem_euclid(4_294_967_296.0) as u32).cast_signed()
}

fn axis_tag_string(axis_tag: f64) -> String {
    let t = to_int32(axis_tag);
    [t >> 24, t >> 16, t >> 8, t]
        .iter()
        .map(|b| char::from((b & 0xff) as u8))
        .collect()
}

/// Port of `figmaAxisTagToString` (`packages/fig/src/node-change/font/variations.ts:4`).
pub fn figma_axis_tag_to_string(axis_tag: f64) -> Result<String, String> {
    Ok(axis_tag_string(axis_tag))
}

/// Port of `stringToFigmaAxisTag` (`packages/fig/src/node-change/font/variations.ts:13`).
pub fn string_to_figma_axis_tag(axis: String) -> Result<Option<f64>, String> {
    let units: Vec<u16> = axis.encode_utf16().collect();
    let [a, b, c, d] = units[..] else {
        return Ok(None);
    };
    let tag = (u32::from(a) << 24) | (u32::from(b) << 16) | (u32::from(c) << 8) | u32::from(d);
    Ok(Some(f64::from(tag)))
}

/// Port of `convertFontVariations` (`packages/fig/src/node-change/font/variations.ts:24`).
pub fn convert_font_variations(nc: &Value) -> Result<Vec<Value>, String> {
    let list = match prop(defined(nc), "fontVariations")? {
        None | Some(Value::Null) => Vec::new(),
        list => iterate(list, "")?,
    };
    let mut result = Vec::new();
    for variation in &list {
        let variation = defined(variation);
        let Some(value) = prop(variation, "value")?.filter(|v| number_of(v).is_some()) else {
            continue;
        };
        let axis = match prop(variation, "axisTag")?.and_then(number_of) {
            Some(tag) => Some(Value::String(axis_tag_string(tag))),
            None => prop(variation, "axisName")?
                .filter(|n| truthy(Some(n)))
                .cloned(),
        };
        if let Some(axis) = axis.filter(|a| truthy(Some(a))) {
            result.push(json!({ "axis": axis, "value": value }));
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_round_trip() {
        let nc = json!({ "fontVariantCaps": "ALL_SMALL", "fontVariantCommonLigatures": false,
            "toggledOnOTFeatures": ["ss01", "SMCP"] });
        let features = convert_font_features(&nc).unwrap_or_default();
        assert_eq!(
            features,
            vec![
                json!({ "tag": "LIGA", "enabled": false }),
                json!({ "tag": "SMCP", "enabled": true }),
                json!({ "tag": "C2SC", "enabled": true }),
                json!({ "tag": "SS01", "enabled": true }),
            ]
        );
        for key in js_object::OBJECT_PROTOTYPE_KEYS {
            assert!(convert_font_features(&json!({ "fontVariantCaps": key })).is_err());
        }
        let mut out = json!({});
        let tags = json!([{ "tag": "pnum", "enabled": false }, { "tag": "tnum", "enabled": true },
            { "tag": "ss02", "enabled": 0 }, { "tag": "xxxx", "enabled": true }]);
        assert_eq!(apply_font_features_to_kiwi(&mut out, tags), Ok(()));
        assert_eq!(
            out,
            json!({ "fontVariantNumericSpacing": "TABULAR", "toggledOffOTFeatures": ["SS02"] })
        );
    }

    #[test]
    fn faces_and_axes() {
        assert_eq!(
            saved_face(
                json!({}),
                json!({ "family": "X", "style": "Semi Bold Italic" })
            ),
            Ok(json!({ "fontWeight": 600, "italic": true }))
        );
        assert_eq!(
            standard_style_namer(json!("X"), json!(350), json!(true)),
            Ok(json!("Italic"))
        );
        assert_eq!(figma_axis_tag_to_string(2003265652.0), Ok("wght".into()));
        assert_eq!(
            string_to_figma_axis_tag("wght".into()),
            Ok(Some(2003265652.0))
        );
        assert_eq!(string_to_figma_axis_tag("abc".into()), Ok(None));
    }
}
