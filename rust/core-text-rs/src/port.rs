//! The Rust port of `packages/core/src/text/`: the exports that take plain values.

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::sync::LazyLock;

use js_value::{JsValue, ops};
use regex::Regex;
use serde_json::{Value, json};

/// A fixed pattern; `None` only if the literal were invalid, which matches nothing.
struct Pattern(Option<Regex>);

impl Pattern {
    fn is_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|re| re.is_match(text))
    }
    fn find<'t>(&self, text: &'t str) -> Option<regex::Match<'t>> {
        self.0.as_ref()?.find(text)
    }
    fn replace_all<'t>(
        &self,
        text: &'t str,
        replace: impl FnMut(&regex::Captures) -> String,
    ) -> std::borrow::Cow<'t, str> {
        match &self.0 {
            Some(re) => re.replace_all(text, replace),
            None => std::borrow::Cow::Borrowed(text),
        }
    }
}

fn regex(pattern: &str) -> Pattern {
    Pattern(Regex::new(pattern).ok())
}

static WORD: LazyLock<Pattern> = LazyLock::new(|| regex(r"[\p{L}\p{N}][\p{L}\p{M}\p{N}]*"));
static WORD_REST: LazyLock<Pattern> = LazyLock::new(|| regex(r"^[\p{L}\p{M}\p{N}]+"));
static POSSIBLE_EMOJI: LazyLock<Pattern> =
    LazyLock::new(|| regex(r"[\p{Extended_Pictographic}\p{Regional_Indicator}]"));

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    let first = chars.next().map(|c| c.to_uppercase().collect::<String>());
    first.unwrap_or_default() + &chars.as_str().to_lowercase()
}

/// Port of `transformTextCase` (`packages/core/src/text/case.ts:19`).
pub fn transform_text_case(
    text: String,
    text_case: String,
    continues_word: Option<bool>,
) -> Result<String, String> {
    Ok(match text_case.as_str() {
        "UPPER" => text.to_uppercase(),
        "LOWER" => text.to_lowercase(),
        "TITLE" => {
            let rest = if continues_word.unwrap_or(false) {
                WORD_REST.find(&text).map_or("", |m| m.as_str())
            } else {
                ""
            };
            let tail = WORD.replace_all(&text[rest.len()..], |caps| capitalized(&caps[0]));
            rest.to_lowercase() + &tail
        }
        _ => text,
    })
}

/// `String.fromCodePoint(...points)`.
fn from_code_points(points: &JsValue) -> Result<Vec<u16>, String> {
    let items: Vec<JsValue> = match points {
        JsValue::Array(items) | JsValue::Set(items) => items.clone(),
        JsValue::String(units) => char::decode_utf16(units.iter().copied())
            .map(|c| match c {
                Ok(c) => JsValue::string(&c.to_string()),
                Err(e) => JsValue::String(vec![e.unpaired_surrogate()]),
            })
            .collect(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect(),
        JsValue::Map(entries) => entries
            .iter()
            .map(|(k, v)| JsValue::Array(vec![k.clone(), v.clone()]))
            .collect(),
        _ => return Err("TypeError: Spread syntax requires an iterable".into()),
    };
    let mut out = Vec::new();
    for item in &items {
        let n = ops::to_number(item)?;
        if n.fract() != 0.0 || !(0.0..=f64::from(u32::from(char::MAX))).contains(&n) {
            return Err(format!(
                "RangeError: Invalid code point {}",
                String::from_utf16_lossy(&ops::to_js_string(item)?)
            ));
        }
        let point = n as u32;
        match char::from_u32(point) {
            Some(c) => out.extend(c.encode_utf16(&mut [0; 2]).iter()),
            None => out.push(point as u16),
        }
    }
    Ok(out)
}

/// Port of `emojiText` (`packages/core/src/text/emoji.ts:14`).
pub fn emoji_text(glyph: Value) -> Result<Value, String> {
    let glyph = js_value::from_marker_json(&glyph.to_string())?;
    let points = ops::get(&glyph, "emojiCodePoints")?;
    if !ops::truthy(&points) {
        return Ok(Value::String(String::new()));
    }
    let units = from_code_points(&points)?;
    Ok(match String::from_utf16(&units) {
        Ok(text) => Value::String(text),
        Err(_) => crate::js::utf16_string(&units),
    })
}

/// Port of `mayHoldEmoji` (`packages/core/src/text/emoji.ts:26`).
pub fn may_hold_emoji(text: String) -> Result<bool, String> {
    Ok(POSSIBLE_EMOJI.is_match(&text))
}

fn icu4x_boundaries(units: &[u16]) -> Vec<usize> {
    icu_segmenter::GraphemeClusterSegmenter::new()
        .segment_utf16(units)
        .collect()
}

/// Whether ICU4X keeps `text` as one grapheme cluster.
fn one_cluster(text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    icu4x_boundaries(&units) == [0, units.len()]
}

/// Indic conjunct classes (`InCB`), read from ICU4X's own rule GB9c: a linker joins two
/// consonants, a consonant follows a linker, and extenders and linkers go on between them.
fn is_linker(c: char) -> bool {
    one_cluster(&format!("\u{915}{c}\u{915}"))
}
fn is_consonant(c: char) -> bool {
    one_cluster(&format!("\u{915}\u{94d}{c}"))
}
fn extends_conjunct(c: char) -> bool {
    one_cluster(&format!("\u{915}\u{94d}{c}\u{915}"))
}

/// The grapheme boundaries of `text`, in UTF-16 code units, the text's end included, as V8's
/// ICU4C finds them. ICU4C applies GB9c from the linker on, without asking for a consonant
/// before it, so a consonant after any run of extenders holding a linker joins its cluster.
fn grapheme_boundaries(units: &[u16]) -> Vec<usize> {
    let boundaries = icu4x_boundaries(units);
    let chars: Vec<(usize, char)> = char::decode_utf16(units.iter().copied())
        .scan(0, |at, c| {
            let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
            let start = *at;
            *at += c.len_utf16();
            Some((start, c))
        })
        .collect();
    boundaries
        .into_iter()
        .filter(|&b| {
            let Some(next) = chars.iter().position(|&(start, _)| start == b) else {
                return true;
            };
            if b == 0 || !is_consonant(chars[next].1) {
                return true;
            }
            let run = chars[..next]
                .iter()
                .rev()
                .take_while(|&&(_, c)| extends_conjunct(c));
            !run.clone().any(|&(_, c)| is_linker(c))
        })
        .collect()
}

/// `segment.containing(index)` as `(start, end)`, after `ToIntegerOrInfinity`.
fn containing(units: &[u16], index: f64) -> Option<(usize, usize)> {
    let index = if index.is_nan() { 0.0 } else { index.trunc() };
    if index < 0.0 || index >= units.len() as f64 {
        return None;
    }
    let at = index as usize;
    let boundaries = grapheme_boundaries(units);
    boundaries
        .windows(2)
        .find(|pair| pair[0] <= at && at < pair[1])
        .map(|pair| (pair[0], pair[1]))
}

/// Port of `nextGraphemeBoundary` (`packages/core/src/text/graphemes.ts:8`).
pub fn next_grapheme_boundary(text: String, index: f64) -> Result<f64, String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let length = units.len() as f64;
    if index >= length {
        return Ok(length);
    }
    Ok(containing(&units, index).map_or(length, |(_, end)| end as f64))
}

/// Port of `previousGraphemeBoundary` (`packages/core/src/text/graphemes.ts:15`).
pub fn previous_grapheme_boundary(text: String, index: f64) -> Result<f64, String> {
    if index <= 0.0 {
        return Ok(0.0);
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    // `Math.min` keeps NaN, where `f64::min` drops it.
    let length = units.len() as f64;
    let at = if index > length { length } else { index } - 1.0;
    Ok(containing(&units, at).map_or(0.0, |(start, _)| start as f64))
}

fn js_space(c: char) -> bool {
    ops::is_js_space(c)
}

/// `/^([a-z][a-z\d+.-]*):(?!\d)/i`, ASCII only.
fn has_scheme_prefix(text: &str) -> bool {
    let bytes = text.as_bytes();
    if !bytes.first().is_some_and(u8::is_ascii_alphabetic) {
        return false;
    }
    let end = bytes
        .iter()
        .position(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-')))
        .unwrap_or(bytes.len());
    // The run is greedy, and backing off only ends it at a scheme character, never a colon.
    bytes.get(end) == Some(&b':') && !bytes.get(end + 1).is_some_and(u8::is_ascii_digit)
}

/// `/^[^\s@/:]+@[^\s@/:]+\.[^\s@/:]+$/`.
fn is_bare_email(text: &str) -> bool {
    let plain = |part: &str| {
        !part
            .chars()
            .any(|c| js_space(c) || matches!(c, '@' | '/' | ':'))
    };
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && plain(local)
        && plain(domain)
        && domain
            .char_indices()
            .any(|(i, c)| c == '.' && i > 0 && i + 1 < domain.len())
}

/// Port of `normalizeLinkURL` (`packages/core/src/text/hyperlink.ts:26`).
pub fn normalize_link_url(input: String) -> Result<Option<String>, String> {
    let typed = input.trim_matches(js_space);
    if typed.is_empty() || typed.chars().any(js_space) {
        return Ok(None);
    }
    let candidate = if typed.starts_with("//") {
        format!("https:{typed}")
    } else if !has_scheme_prefix(typed) {
        if is_bare_email(typed) {
            format!("mailto:{typed}")
        } else {
            format!("https://{typed}")
        }
    } else {
        typed.to_string()
    };
    Ok(is_openable_link_url(candidate.clone())?.then_some(candidate))
}

/// Port of `isOpenableLinkURL` (`packages/core/src/text/hyperlink.ts:38`).
pub fn is_openable_link_url(url: String) -> Result<bool, String> {
    let Ok(parsed) = url::Url::parse(&url) else {
        return Ok(false);
    };
    Ok(match parsed.scheme() {
        "mailto" => !parsed.path().is_empty(),
        "http" | "https" => parsed.host_str().is_some_and(|host| !host.is_empty()),
        _ => false,
    })
}

// Port of `packages/core/src/text/fallbacks.ts` and `textHasFallbackScript` from `coverage.ts`.

static ARABIC: LazyLock<Pattern> = LazyLock::new(|| regex(r"\p{Script=Arabic}"));
static HEBREW: LazyLock<Pattern> = LazyLock::new(|| regex(r"\p{Script=Hebrew}"));
static THAI: LazyLock<Pattern> = LazyLock::new(|| regex(r"\p{Script=Thai}"));
static DEVANAGARI: LazyLock<Pattern> = LazyLock::new(|| regex(r"\p{Script=Devanagari}"));
static HANGUL: LazyLock<Pattern> = LazyLock::new(|| regex(r"\p{Script=Hangul}"));
static KANA: LazyLock<Pattern> =
    LazyLock::new(|| regex(r"[\p{Script=Hiragana}\p{Script=Katakana}]"));
static HAN: LazyLock<Pattern> = LazyLock::new(|| regex(r"\p{Script=Han}"));
static CJK: LazyLock<Pattern> = LazyLock::new(|| {
    regex(r"[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]")
});
static CJK_FALLBACK: LazyLock<Pattern> = LazyLock::new(|| {
    regex(
        r"[\p{scx=Han}\p{scx=Hiragana}\p{scx=Katakana}\p{scx=Hangul}\p{scx=Bopomofo}\x{3000}\x{fe10}-\x{fe1f}\x{fe30}-\x{fe4f}\x{ff00}-\x{ffef}]",
    )
});

/// opencc-js 1.4.2 `dict/TSCharacters`, byte for byte: OpenCC's Traditional-to-Simplified table.
const TS_CHARACTERS: &str = include_str!("port/ts-characters.txt");

static TRADITIONAL_ONLY_HAN: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    TS_CHARACTERS
        .split('|')
        .filter_map(|entry| {
            let mut parts = entry.split(' ');
            let traditional = parts.next().unwrap_or("");
            (!parts.any(|simplified| simplified == traditional)).then_some(traditional)
        })
        .collect()
});

/// Port of `textHasFallbackScript` (`packages/core/src/text/coverage.ts:43`).
pub fn text_has_fallback_script(text: String) -> Result<bool, String> {
    Ok([&*ARABIC, &*HEBREW, &*THAI, &*DEVANAGARI, &*CJK]
        .iter()
        .any(|re| re.is_match(&text)))
}

/// Port of `fallbackDrawsCharacter` (`packages/core/src/text/fallbacks.ts:56`).
pub fn fallback_draws_character(script: String, character: String) -> Result<bool, String> {
    let letters = match script.as_str() {
        "arabic" => Some(&*ARABIC),
        "hebrew" => Some(&*HEBREW),
        "thai" => Some(&*THAI),
        "devanagari" => Some(&*DEVANAGARI),
        _ => None,
    };
    if let Some(re) = letters {
        return Ok(re.is_match(&character));
    }
    if !CJK_FALLBACK.is_match(&character) {
        return Ok(false);
    }
    if script == "cjk" {
        return Ok(true);
    }
    if HANGUL.is_match(&character) {
        return Ok(script == "cjk-kr");
    }
    if KANA.is_match(&character) {
        return Ok(script == "cjk-jp");
    }
    Ok(true)
}

/// Port of `isTraditionalOnlyHan` (`packages/core/src/text/fallbacks.ts:85`).
pub fn is_traditional_only_han(character: String) -> Result<bool, String> {
    Ok(TRADITIONAL_ONLY_HAN.contains(character.as_str()))
}

/// Port of `fontFallbackScriptForCharacter` (`packages/core/src/text/fallbacks.ts:90`).
pub fn font_fallback_script_for_character(
    char: String,
    language: Option<String>,
) -> Result<Option<String>, String> {
    let named = [
        (&*ARABIC, "arabic"),
        (&*HEBREW, "hebrew"),
        (&*THAI, "thai"),
        (&*DEVANAGARI, "devanagari"),
        (&*HANGUL, "cjk-kr"),
        (&*KANA, "cjk-jp"),
    ];
    if let Some((_, script)) = named.iter().find(|(re, _)| re.is_match(&char)) {
        return Ok(Some((*script).to_string()));
    }
    let script = language.as_deref().and_then(language_fallback);
    if let Some(script) = script.filter(|_| HAN.is_match(&char)) {
        return Ok(Some(script.to_string()));
    }
    if TRADITIONAL_ONLY_HAN.contains(char.as_str()) {
        return Ok(Some("cjk-tc".into()));
    }
    Ok(HAN.is_match(&char).then(|| "cjk-sc".to_string()))
}

/// The CJK fallback a language tag's likely script asks for, as `Intl.Locale` maximizes it.
fn language_fallback(language: &str) -> Option<&'static str> {
    use icu_locale::{LocaleCanonicalizer, LocaleExpander, langid, subtags::script};
    if language.is_empty() {
        return None;
    }
    let mut locale = icu_locale::Locale::try_from_str(&language.replace('_', "-")).ok()?;
    LocaleCanonicalizer::new_extended().canonicalize(&mut locale);
    let mut id = locale.id;
    if id.script == Some(script!("Hani")) {
        let mut plain = langid!("und");
        plain.language = id.language;
        plain.region = id.region;
        id = plain;
    }
    LocaleExpander::new_extended().maximize(&mut id);
    match id.script?.as_str() {
        "Hans" => Some("cjk-sc"),
        "Hant" => Some("cjk-tc"),
        "Jpan" => Some("cjk-jp"),
        "Kore" => Some("cjk-kr"),
        _ => None,
    }
}

/// Port of `cjkFallbackScriptForLanguage` (`packages/core/src/text/fallbacks.ts:111`).
pub fn cjk_fallback_script_for_language(language: Option<String>) -> Result<Option<Value>, String> {
    Ok(language
        .as_deref()
        .and_then(language_fallback)
        .map(|script| Value::String(script.into())))
}

const CJK_MACOS: [&str; 6] = [
    "PingFang SC",
    "PingFang TC",
    "Hiragino Sans",
    "Apple SD Gothic Neo",
    "Heiti SC",
    "Heiti TC",
];
const CJK_WINDOWS: [&str; 7] = [
    "Microsoft YaHei",
    "Microsoft YaHei UI",
    "Microsoft JhengHei",
    "Yu Gothic",
    "Malgun Gothic",
    "SimHei",
    "SimSun",
];
const CJK_LINUX: [&str; 6] = [
    "Noto Sans CJK SC",
    "Noto Sans CJK TC",
    "Noto Sans CJK JP",
    "Noto Sans CJK KR",
    "WenQuanYi Micro Hei",
    "Droid Sans Fallback",
];

/// Which platform's families a user agent picks: `[mac, windows, linux]` index.
fn platform<'a>(user_agent: Option<&str>, families: [&'a [&'a str]; 3]) -> Vec<String> {
    let index = match user_agent {
        Some(ua) if ua.contains("Mac") => 0,
        Some(ua) if ua.contains("Windows") => 1,
        _ => 2,
    };
    families[index].iter().map(|s| (*s).to_string()).collect()
}

/// Port of `cjkLocalFallbackFamilies` (`packages/core/src/text/fallbacks.ts:160`).
pub fn cjk_local_fallback_families(user_agent: Option<String>) -> Result<Vec<String>, String> {
    Ok(platform(
        user_agent.as_deref(),
        [&CJK_MACOS, &CJK_WINDOWS, &CJK_LINUX],
    ))
}

fn entry(script: &str, local: Vec<String>, remote: &[&str]) -> Value {
    json!({ "script": script, "localFamilies": local, "remoteFamilies": remote })
}

/// Port of `fontFallbackManifest` (`packages/core/src/text/fallbacks.ts:265`).
pub fn font_fallback_manifest(user_agent: Option<String>) -> Result<Value, String> {
    let ua = user_agent.as_deref();
    let p = |families: [&[&str]; 3]| platform(ua, families);
    let pairs = [
        (
            "cjk",
            p([&CJK_MACOS, &CJK_WINDOWS, &CJK_LINUX]),
            &[
                "Noto Sans SC",
                "Noto Sans TC",
                "Noto Sans JP",
                "Noto Sans KR",
            ][..],
        ),
        (
            "cjk-sc",
            p([
                &["PingFang SC", "Heiti SC", "PingFang TC", "Hiragino Sans"],
                &["Microsoft YaHei", "Microsoft YaHei UI", "SimHei", "SimSun"],
                &[
                    "Noto Sans CJK SC",
                    "WenQuanYi Micro Hei",
                    "Droid Sans Fallback",
                ],
            ]),
            &["Noto Sans SC"][..],
        ),
        (
            "cjk-tc",
            p([
                &["PingFang TC", "Heiti TC", "PingFang SC", "Hiragino Sans"],
                &[
                    "Microsoft JhengHei",
                    "Microsoft YaHei",
                    "Microsoft YaHei UI",
                    "SimSun",
                ],
                &[
                    "Noto Sans CJK TC",
                    "Noto Sans CJK SC",
                    "Droid Sans Fallback",
                ],
            ]),
            &["Noto Sans TC", "Noto Sans SC"][..],
        ),
        (
            "cjk-jp",
            p([
                &["Hiragino Sans", "PingFang SC", "PingFang TC"],
                &["Yu Gothic", "Microsoft YaHei", "Microsoft JhengHei"],
                &[
                    "Noto Sans CJK JP",
                    "Noto Sans CJK SC",
                    "Droid Sans Fallback",
                ],
            ]),
            &["Noto Sans JP", "Noto Sans SC"][..],
        ),
        (
            "cjk-kr",
            p([
                &["Apple SD Gothic Neo", "PingFang SC", "Hiragino Sans"],
                &["Malgun Gothic", "Microsoft YaHei", "Yu Gothic"],
                &[
                    "Noto Sans CJK KR",
                    "Noto Sans CJK SC",
                    "Droid Sans Fallback",
                ],
            ]),
            &["Noto Sans KR", "Noto Sans SC"][..],
        ),
        (
            "arabic",
            [
                "Noto Naskh Arabic",
                "Noto Sans Arabic",
                "Geeza Pro",
                "Arial",
                "Tahoma",
                "Amiri",
            ]
            .map(String::from)
            .to_vec(),
            &["Noto Naskh Arabic", "Noto Sans Arabic"][..],
        ),
        (
            "hebrew",
            p([
                &["Arial Hebrew", "Lucida Grande"],
                &["Segoe UI", "Arial", "David"],
                &["Noto Sans Hebrew", "DejaVu Sans"],
            ]),
            &["Noto Sans Hebrew"][..],
        ),
        (
            "thai",
            p([
                &["Thonburi", "Sukhumvit Set", "Ayuthaya"],
                &["Leelawadee UI", "Tahoma"],
                &["Noto Sans Thai", "Loma"],
            ]),
            &["Noto Sans Thai"][..],
        ),
        (
            "devanagari",
            p([
                &[
                    "Kohinoor Devanagari",
                    "Devanagari Sangam MN",
                    "Devanagari MT",
                ],
                &["Nirmala UI", "Mangal"],
                &["Noto Sans Devanagari", "Lohit Devanagari"],
            ]),
            &["Noto Sans Devanagari"][..],
        ),
    ];
    let mut manifest = serde_json::Map::new();
    for (script, local, remote) in pairs {
        manifest.insert(script.into(), entry(script, local, remote));
    }
    Ok(Value::Object(manifest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_case() {
        assert_eq!(
            transform_text_case("hello wORLD ΣΑΣ".into(), "TITLE".into(), None),
            Ok("Hello World Σας".into())
        );
        assert_eq!(
            transform_text_case("ABC def".into(), "TITLE".into(), Some(true)),
            Ok("abc Def".into())
        );
    }

    #[test]
    fn graphemes() {
        assert_eq!(next_grapheme_boundary("👍🏽a".into(), 0.0), Ok(4.0));
        assert_eq!(previous_grapheme_boundary("👍🏽a".into(), 4.0), Ok(0.0));
    }

    #[test]
    fn links() {
        assert_eq!(
            normalize_link_url("hello@example.com".into()),
            Ok(Some("mailto:hello@example.com".into()))
        );
        assert_eq!(
            normalize_link_url("example.com:8080".into()),
            Ok(Some("https://example.com:8080".into()))
        );
        assert_eq!(normalize_link_url("javascript:alert(1)".into()), Ok(None));
    }

    #[test]
    fn emoji() {
        let text = emoji_text(serde_json::json!({ "emojiCodePoints": [128512] }));
        assert_eq!(text, Ok(Value::String("😀".into())));
        assert_eq!(may_hold_emoji("a🇺".into()), Ok(true));
    }

    #[test]
    fn traditional_han() {
        assert_eq!(is_traditional_only_han("們".into()), Ok(true));
        assert_eq!(is_traditional_only_han("们".into()), Ok(false));
    }

    #[test]
    fn languages() {
        assert_eq!(language_fallback("zh-TW"), Some("cjk-tc"));
        assert_eq!(language_fallback("zh_Hani"), Some("cjk-sc"));
        assert_eq!(language_fallback("ja"), Some("cjk-jp"));
        assert_eq!(language_fallback("x"), None);
    }

    #[test]
    fn scripts() {
        assert_eq!(
            fallback_draws_character("cjk-jp".into(), "あ".into()),
            Ok(true)
        );
        assert_eq!(text_has_fallback_script("abc".into()), Ok(false));
    }
}
