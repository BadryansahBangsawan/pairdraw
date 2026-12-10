//! The Rust port of `packages/core/src/text/resolver/`: the demand builders.

#![forbid(unsafe_code)]

use std::cmp::Ordering;

use serde_json::{Value, json};

/// `text.trim().toLocaleLowerCase()`, trimming JavaScript's white space.
fn trimmed_lower(text: &str) -> String {
    text.trim_matches(js_value::ops::is_js_space).to_lowercase()
}

fn face_candidate(family: &str, style: &str, source: &str) -> Value {
    json!({ "id": format!("{source}:{family}:{style}"), "family": family, "style": style, "source": source })
}

/// Port of `fontFaceDemand` (`packages/core/src/text/resolver/index.ts:22`).
pub fn font_face_demand(
    family: String,
    style: String,
    characters: Option<String>,
) -> Result<Value, String> {
    let candidates: Vec<Value> = ["registered", "local", "cache", "remote"]
        .iter()
        .map(|source| face_candidate(&family, &style, source))
        .collect();
    Ok(json!({
        "key": format!("face:{}:{}", trimmed_lower(&family), style.to_lowercase()),
        "characters": characters.unwrap_or_default(),
        "candidates": candidates,
    }))
}

/// Port of `fontRemoteCoverageDemand` (`packages/core/src/text/resolver/index.ts:39`).
pub fn font_remote_coverage_demand(
    family: String,
    style: String,
    characters: Vec<String>,
) -> Result<Value, String> {
    let mut unique: Vec<String> = Vec::with_capacity(characters.len());
    for character in characters {
        if !unique.contains(&character) {
            unique.push(character);
        }
    }
    // `localeCompare` with V8's default collator; the compiled data always holds the root one.
    match icu_collator::Collator::try_new(Default::default(), Default::default()) {
        Ok(collator) => unique.sort_by(|a, b| collator.compare(a, b)),
        Err(_) => unique.sort_by(|_, _| Ordering::Equal),
    }
    let coverage_key = unique.concat();
    Ok(json!({
        "key": format!(
            "remote-coverage:{}:{}:{coverage_key}",
            trimmed_lower(&family),
            style.to_lowercase()
        ),
        "characters": coverage_key,
        "candidates": [face_candidate(&family, &style, "remote")],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_demand_key() {
        let demand = font_face_demand(" Inter\u{feff}".into(), "Bold".into(), None);
        assert_eq!(
            demand.map(|d| d["key"].clone()),
            Ok(json!("face:inter:bold"))
        );
    }

    #[test]
    fn coverage_key_collates() {
        let demand = font_remote_coverage_demand(
            "A".into(),
            "B".into(),
            vec!["b".into(), "A".into(), "a".into(), "b".into()],
        );
        assert_eq!(demand.map(|d| d["characters"].clone()), Ok(json!("aAb")));
    }
}
