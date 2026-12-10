//! The Rust port of the plain-value helpers of `packages/core/src/tools/analyze/overlaps/`.
//!
//! Everything that takes a `SceneGraph` or a `SceneNode` stays in TypeScript. `passesThresholds`
//! runs as plain JavaScript on whatever `item` it gets, so the item is read as a [`JsValue`] and
//! compared with JavaScript's `<` rules.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use serde_json::json;

const SCOPES: [&str; 5] = [
    "all",
    "same-parent",
    "cross-parent",
    "top-level",
    "inside-parent",
];
const CATEGORIES: [&str; 3] = ["sibling-overlap", "parent-overflow", "overlay"];
const SEVERITIES: [&str; 4] = ["critical", "major", "minor", "info"];

/// `s.trim()` with JavaScript's whitespace set.
fn js_trim(s: &str) -> &str {
    s.trim_matches(ops::is_js_space)
}

/// `raw.split(',').map(trim + case).filter(nonEmpty)`.
fn split_list(raw: &str, upper: bool) -> Vec<String> {
    raw.split(',')
        .map(|v| {
            let v = js_trim(v);
            if upper {
                v.to_uppercase()
            } else {
                v.to_lowercase()
            }
        })
        .filter(|v| !v.is_empty())
        .collect()
}

/// `SEVERITY_RANK[key]` for an own key.
fn rank(key: &str) -> Option<f64> {
    match key {
        "critical" => Some(4.0),
        "major" => Some(3.0),
        "minor" => Some(2.0),
        "info" => Some(1.0),
        _ => None,
    }
}

/// Port of `parseNodeTypes` (`packages/core/src/tools/analyze/overlaps/helpers.ts:30`).
pub fn parse_node_types(raw: Option<String>) -> Result<Option<serde_json::Value>, String> {
    let Some(raw) = raw.filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let mut set: Vec<String> = Vec::new();
    for t in split_list(&raw, true) {
        if !set.contains(&t) {
            set.push(t);
        }
    }
    Ok((!set.is_empty()).then(|| json!({ "$set": set })))
}

/// Port of `matchesParentOverflowScope` (`packages/core/src/tools/analyze/overlaps/helpers.ts:128`).
pub fn matches_parent_overflow_scope(scope: String) -> Result<bool, String> {
    Ok(scope == "all" || scope == "inside-parent")
}

/// Port of `scoredSeverity` (`packages/core/src/tools/analyze/overlaps/helpers.ts:152`).
pub fn scored_severity(severity: String) -> Result<Option<f64>, String> {
    Ok(rank(&severity))
}

/// `ToNumber(ToPrimitive(value))` as `<` against a number converts it; a bigint keeps its value.
fn relational_number(value: &JsValue) -> Result<f64, String> {
    match value {
        JsValue::BigInt(digits) => Ok(digits.parse::<f64>().unwrap_or(f64::NAN)),
        other => ops::to_number(other),
    }
}

/// `scoredSeverity(value)`: the rank under `String(value)` as a property key, NaN when absent.
fn severity_rank(value: &JsValue) -> f64 {
    ops::to_js_string(value)
        .ok()
        .and_then(|key| rank(&String::from_utf16_lossy(&key)))
        .unwrap_or(f64::NAN)
}

/// Port of `passesThresholds` (`packages/core/src/tools/analyze/overlaps/helpers.ts:566`).
pub fn passes_thresholds(
    item: serde_json::Value,
    min_area: f64,
    min_ratio: f64,
    category_filter: Option<Vec<String>>,
    severity_filter: Option<String>,
) -> Result<bool, String> {
    let item = js_value::from_marker_json(&item.to_string())?;
    if relational_number(&ops::get(&item, "area")?)? < min_area {
        return Ok(false);
    }
    if relational_number(&ops::get(&item, "ratio")?)? < min_ratio {
        return Ok(false);
    }
    if let Some(filter) = &category_filter {
        let category = ops::get(&item, "category")?;
        let found = filter
            .iter()
            .any(|c| ops::same_value_zero(&JsValue::string(c), &category));
        if !found {
            return Ok(false);
        }
    }
    if let Some(filter) = severity_filter.filter(|f| !f.is_empty()) {
        let wanted = rank(&filter).unwrap_or(f64::NAN);
        if severity_rank(&ops::get(&item, "severity")?) < wanted {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `LIST.find((v) => v === normalized)` after `trim().toLowerCase()`.
fn parse_one(raw: Option<String>, list: &[&str]) -> Option<String> {
    let raw = raw.filter(|r| !r.is_empty())?;
    let normalized = js_trim(&raw).to_lowercase();
    list.iter()
        .find(|v| **v == normalized)
        .map(|v| (*v).to_string())
}

/// Port of `parseOverlapScope` (`packages/core/src/tools/analyze/overlaps/params.ts:24`).
pub fn parse_overlap_scope(raw: Option<String>) -> Result<Option<String>, String> {
    Ok(parse_one(raw, &SCOPES))
}

/// Port of `parseOverlapCategories` (`packages/core/src/tools/analyze/overlaps/params.ts:31`).
pub fn parse_overlap_categories(raw: Option<String>) -> Result<Option<Vec<String>>, String> {
    let Some(raw) = raw.filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let values = split_list(&raw, false);
    let categories: Vec<String> = values
        .into_iter()
        .filter(|v| CATEGORIES.contains(&v.as_str()))
        .collect();
    Ok((!categories.is_empty()).then_some(categories))
}

/// Port of `parseOverlapSeverity` (`packages/core/src/tools/analyze/overlaps/params.ts:44`).
pub fn parse_overlap_severity(raw: Option<String>) -> Result<Option<String>, String> {
    Ok(parse_one(raw, &SEVERITIES))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn item(area: Value, ratio: Value, category: &str, severity: &str) -> Value {
        json!({ "area": area, "ratio": ratio, "category": category, "severity": severity })
    }

    #[test]
    fn thresholds_follow_js_comparison() {
        let it = item(json!(10), json!(0.5), "overlay", "minor");
        assert_eq!(
            passes_thresholds(it.clone(), 5.0, 0.1, None, None),
            Ok(true)
        );
        assert_eq!(
            passes_thresholds(it.clone(), 50.0, 0.1, None, None),
            Ok(false)
        );
        assert_eq!(
            passes_thresholds(it.clone(), 5.0, 0.1, None, Some("major".into())),
            Ok(false)
        );
        assert_eq!(
            passes_thresholds(it.clone(), 5.0, 0.1, Some(vec!["overlay".into()]), None),
            Ok(true)
        );
        assert_eq!(
            passes_thresholds(it, 5.0, 0.1, Some(vec![]), None),
            Ok(false)
        );
        let text = item(json!("20"), json!([1]), "overlay", "minor");
        assert_eq!(passes_thresholds(text, 15.0, 0.5, None, None), Ok(true));
        assert_eq!(
            passes_thresholds(Value::Null, 0.0, 0.0, None, None),
            Err("TypeError: Cannot read properties of null (reading 'area')".into())
        );
    }

    #[test]
    fn parsers_normalize() {
        assert_eq!(
            parse_node_types(Some(" frame, text ,frame,".into())),
            Ok(Some(json!({ "$set": ["FRAME", "TEXT"] })))
        );
        assert_eq!(parse_node_types(Some(",".into())), Ok(None));
        assert_eq!(
            parse_overlap_scope(Some(" Top-Level ".into())),
            Ok(Some("top-level".into()))
        );
        assert_eq!(
            parse_overlap_categories(Some("overlay,bogus".into())),
            Ok(Some(vec!["overlay".into()]))
        );
        assert_eq!(parse_overlap_severity(Some("x".into())), Ok(None));
        assert_eq!(scored_severity("info".into()), Ok(Some(1.0)));
        assert_eq!(matches_parent_overflow_scope("all".into()), Ok(true));
    }
}
