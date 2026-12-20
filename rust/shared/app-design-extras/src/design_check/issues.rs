//! `src/app/editor/design-check/issues.ts`: a lint finding with an identity that survives
//! re-checks, counts, grouping, range queries and the canvas highlight it maps to.

use std::collections::{HashMap, HashSet};

use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::{Map, Value, json};

use crate::text::js_string_of;

/// `DesignIssueSeverity` in the order the panel lists filters.
pub const DESIGN_ISSUE_SEVERITIES: [&str; 3] = ["error", "warning", "info"];

/// Identifies each finding by rule, layer and its position among that rule's findings on the
/// layer, so a row keeps its hover and focus state when an unrelated edit re-runs the check.
pub fn to_design_issues(messages: &[Value], page_id: &str) -> Vec<Value> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    messages
        .iter()
        .map(|message| {
            let rule_id = js_string_of(message.get("ruleId"));
            let node_id = js_string_of(message.get("nodeId"));
            let base = format!("{rule_id}:{node_id}");
            let index = *seen.get(&base).unwrap_or(&0);
            seen.insert(base.clone(), index + 1);
            let mut issue: Map<String, Value> = message.as_object().cloned().unwrap_or_default();
            issue.insert("id".into(), Value::String(format!("{base}:{index}")));
            issue.insert("pageId".into(), Value::String(page_id.to_owned()));
            Value::Object(issue)
        })
        .collect()
}

pub fn count_issues(issues: &[Value]) -> Value {
    let mut counts: Map<String, Value> = Map::new();
    for key in ["error", "warning", "info"] {
        counts.insert(key.to_owned(), json!(0));
    }
    for issue in issues {
        let key = js_string_of(issue.get("severity"));
        let current = counts.get(&key).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let next = current + 1.0;
        counts.insert(
            key,
            serde_json::Number::from_f64(next).map_or(Value::Null, Value::Number),
        );
    }
    Value::Object(counts)
}

/// Groups findings by rule, most severe and then most frequent first; rows keep layer order.
pub fn group_issues_by_rule(issues: &[Value]) -> Result<Vec<Value>, String> {
    struct Group {
        rule_id: Option<Value>,
        severity: Option<Value>,
        issues: Vec<Value>,
    }
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Group> = HashMap::new();
    for issue in issues {
        let rule_id = issue.get("ruleId").cloned();
        let key = js_string_of(rule_id.as_ref());
        let severity = issue.get("severity").cloned();
        if let Some(group) = groups.get_mut(&key) {
            group.issues.push(issue.clone());
        } else {
            order.push(key.clone());
            groups.insert(
                key,
                Group {
                    rule_id,
                    severity,
                    issues: vec![issue.clone()],
                },
            );
        }
    }
    let mut grouped: Vec<Group> = order
        .into_iter()
        .filter_map(|key| groups.remove(&key))
        .collect();
    let mut error: Option<String> = None;
    grouped.sort_by(|a, b| {
        if error.is_some() {
            return std::cmp::Ordering::Equal;
        }
        let rank = |severity: Option<&Value>| -> f64 {
            match severity.and_then(Value::as_str) {
                Some("error") => 3.0,
                Some("warning") => 2.0,
                Some("info") => 1.0,
                _ => f64::NAN,
            }
        };
        let diff = rank(b.severity.as_ref()) - rank(a.severity.as_ref());
        if !diff.is_nan() && diff != 0.0 {
            return if diff < 0.0 {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        let count = b.issues.len() as f64 - a.issues.len() as f64;
        if count != 0.0 {
            return if count > 0.0 {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Less
            };
        }
        match (
            a.rule_id.as_ref().and_then(Value::as_str),
            b.rule_id.as_ref().and_then(Value::as_str),
        ) {
            (Some(left), Some(right)) => left.encode_utf16().cmp(right.encode_utf16()),
            _ => {
                let bad = |value: &Option<Value>| match value {
                    Some(Value::Null) => {
                        "Cannot read properties of null (reading 'localeCompare')".to_owned()
                    }
                    Some(value) if !value.is_string() => {
                        "a.ruleId.localeCompare is not a function".to_owned()
                    }
                    _ => "Cannot read properties of undefined (reading 'localeCompare')".to_owned(),
                };
                error = Some(if !matches!(a.rule_id, Some(Value::String(_))) {
                    bad(&a.rule_id)
                } else {
                    bad(&b.rule_id)
                });
                std::cmp::Ordering::Equal
            }
        }
    });
    if let Some(error) = error {
        return Err(error);
    }
    Ok(grouped
        .into_iter()
        .map(|group| {
            let mut out = Map::new();
            if let Some(rule_id) = group.rule_id {
                out.insert("ruleId".into(), rule_id);
            }
            if let Some(severity) = group.severity {
                out.insert("severity".into(), severity);
            }
            out.insert("issues".into(), Value::Array(group.issues));
            Value::Object(out)
        })
        .collect())
}

/// Findings on the given layers or anywhere inside them.
pub fn issues_within(issues: &[Value], graph: &Graph, root_ids: &HashSet<String>) -> Vec<Value> {
    if root_ids.is_empty() {
        return Vec::new();
    }
    let mut inside: HashMap<String, bool> = HashMap::new();
    let is_inside = |node_id: &str, inside: &mut HashMap<String, bool>| -> bool {
        let mut trail: Vec<String> = Vec::new();
        let mut current = node_id.to_owned();
        let result = loop {
            if let Some(known) = inside.get(&current) {
                break *known;
            }
            if root_ids.contains(&current) {
                break true;
            }
            let parent = graph
                .node(&JsString::from(current.as_str()))
                .and_then(|node| match &node.parent_id {
                    scene_graph::types::Field::Value(Some(parent)) if !parent.0.is_empty() => {
                        Some(String::from_utf16_lossy(&parent.0))
                    }
                    _ => None,
                });
            trail.push(current);
            match parent {
                Some(parent) if !inside.contains_key(&parent) && !trail.contains(&parent) => {
                    current = parent;
                }
                Some(parent) => break inside.get(&parent).copied().unwrap_or(false),
                None => break false,
            }
        };
        for id in trail {
            inside.insert(id, result);
        }
        result
    };
    issues
        .iter()
        .filter(|issue| {
            let node_id = issue.get("nodeId").and_then(Value::as_str).unwrap_or("");
            is_inside(node_id, &mut inside)
        })
        .cloned()
        .collect()
}

/// `highlightForIssue`: the layer, severity and minimum target size the canvas marks.
pub fn highlight_for_issue(issue: &Value) -> Value {
    let min_size = if issue.get("ruleId").and_then(Value::as_str) == Some("touch-target-size") {
        issue
            .get("data")
            .and_then(|data| data.get("minSize"))
            .and_then(Value::as_f64)
    } else {
        None
    };
    let mut out = Map::new();
    if let Some(node_id) = issue.get("nodeId") {
        out.insert("nodeId".into(), node_id.clone());
    }
    if let Some(severity) = issue.get("severity") {
        out.insert("severity".into(), severity.clone());
    }
    if let Some(size) = min_size.filter(|size| *size != 0.0 && !size.is_nan()) {
        out.insert("minSize".into(), json!({ "width": size, "height": size }));
    }
    Value::Object(out)
}
