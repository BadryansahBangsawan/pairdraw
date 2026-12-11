//! `get_style` (`tools/styles/get.ts`, `catalog.ts`): the curated style directions. They are data,
//! written by `rust/parity/core-engine/e10/styles-data.ts` from the TypeScript catalog into
//! `styles.json`.

use js_value::JsValue;
use regex::Regex;
use serde_json::Value;

use super::args;
use super::host::Host;
use super::vector::from_serde;
use crate::R;
use crate::e8::value::{V, obj, s};

const DATA: &str = include_str!("styles.json");

fn catalog() -> R<Value> {
    serde_json::from_str(DATA).map_err(|e| format!("TypeError: {e}"))
}

/// The ids `STYLE_ARCHETYPE_IDS` lists, in order.
pub const STYLE_IDS: [&str; 21] = [
    "swiss-grid",
    "editorial-serif",
    "scholarly",
    "poster-bold",
    "luxury-noir",
    "architectural-mono",
    "soft-minimal",
    "enterprise-trust",
    "analytics-console",
    "bento-showcase",
    "nordic-light",
    "wellness-calm",
    "fintech-night",
    "neo-brutalist",
    "playful-pop",
    "frosted-aurora",
    "neon-night",
    "risograph-print",
    "sketchbook",
    "terminal",
    "warm-organic",
];

fn text(style: &Value, key: &str) -> String {
    style
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn list(style: &Value, key: &str) -> Vec<String> {
    style
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// `queryWords(query)`: lower-cased words of more than two units, without punctuation.
fn query_words(query: &str) -> R<Vec<String>> {
    let separator = Regex::new(r"[^\p{L}\p{N}]+").map_err(|e| format!("SyntaxError: {e}"))?;
    Ok(separator
        .split(&query.to_lowercase())
        .filter(|word| word.encode_utf16().count() > 2)
        .map(str::to_owned)
        .collect())
}

/// `matchScore(archetype, words)`.
fn match_score(style: &Value, words: &[String]) -> usize {
    let fields = [
        (text(style, "name").to_lowercase(), 3),
        (list(style, "tags").join(" ").to_lowercase(), 3),
        (list(style, "bestFor").join(" ").to_lowercase(), 2),
        (text(style, "summary").to_lowercase(), 1),
    ];
    let mut score = 0;
    for word in words {
        for (field, weight) in &fields {
            if field.contains(word.as_str()) {
                score += weight;
            }
        }
    }
    score
}

pub fn get_style(_host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let data = catalog()?;
    let styles = data
        .get("styles")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if let Some(id) = args::text(input, "id").filter(|id| !id.is_empty()) {
        let id = String::from_utf16_lossy(&id);
        let Some(style) = styles.iter().find(|style| text(style, "id") == id) else {
            return Ok(obj(vec![("error", s(&format!("No style \"{id}\"")))]));
        };
        return Ok(obj(vec![
            ("style", from_serde(style)),
            (
                "apply",
                from_serde(data.get("apply").unwrap_or(&Value::Null)),
            ),
        ]));
    }
    let appearance = args::text(input, "appearance").map(|a| String::from_utf16_lossy(&a));
    let pool: Vec<&Value> = styles
        .iter()
        .filter(|style| {
            appearance
                .as_ref()
                .is_none_or(|wanted| text(style, "appearance") == *wanted)
        })
        .collect();
    let words = match args::text(input, "query").filter(|q| !q.is_empty()) {
        Some(query) => query_words(&String::from_utf16_lossy(&query))?,
        None => Vec::new(),
    };
    let mut matched = false;
    let mut chosen = pool.clone();
    if !words.is_empty() {
        let mut scored: Vec<(usize, usize, &Value)> = pool
            .iter()
            .enumerate()
            .map(|(index, style)| (match_score(style, &words), index, *style))
            .filter(|(score, _, _)| *score > 0)
            .collect();
        if !scored.is_empty() {
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            matched = true;
            chosen = scored.into_iter().map(|(_, _, style)| style).collect();
        }
    }
    let summaries = chosen
        .iter()
        .map(|style| {
            obj(vec![
                ("id", from_serde(&style["id"])),
                ("name", from_serde(&style["name"])),
                ("summary", from_serde(&style["summary"])),
                ("appearance", from_serde(&style["appearance"])),
                ("best_for", from_serde(&style["bestFor"])),
                ("tags", from_serde(&style["tags"])),
            ])
        })
        .collect();
    Ok(obj(vec![
        ("matched", V::Bool(matched)),
        ("styles", V::Arr(summaries)),
        (
            "next",
            s("Call get_style with one id for its palette, fonts, tokens, and guide."),
        ),
    ]))
}
