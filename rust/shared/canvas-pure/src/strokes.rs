//! Port of `packages/core/src/canvas/strokes/sides.ts` pure helpers.

use serde_json::{Map, Value};

use crate::js_helpers::{js_math_round, js_max, js_min, js_num_value};

/// `strokeAlignShare` (`strokes/sides.ts:28`).
pub fn stroke_align_share_str(align: &str) -> f64 {
    if align == "OUTSIDE" {
        1.0
    } else if align == "CENTER" {
        0.5
    } else {
        0.0
    }
}

pub fn stroke_align_share_value(align: &Value) -> f64 {
    align.as_str().map_or(0.0, stroke_align_share_str)
}

/// Result of `fittedDashPattern`.
#[derive(Debug, Clone, PartialEq)]
pub struct FittedDashPattern {
    pub intervals: Vec<f64>,
    pub offset: f64,
}

/// `fittedDashPattern` (`strokes/sides.ts:140`).
pub fn fitted_dash_pattern(length: f64, pattern: &[f64]) -> Option<FittedDashPattern> {
    let period = pattern.iter().fold(0.0, |sum, &size| sum + size);
    if period <= 0.0 || length <= 0.0 {
        return None;
    }
    let scale = length / (js_max(1.0, js_math_round(length / period)) * period);
    let intervals = pattern.iter().map(|&size| size * scale).collect();
    let offset = (pattern[0] * scale) / 2.0;
    Some(FittedDashPattern { intervals, offset })
}

pub fn fitted_dash_pattern_value(length: f64, pattern: &[f64]) -> Option<Value> {
    let fitted = fitted_dash_pattern(length, pattern)?;
    let mut map = Map::new();
    map.insert(
        "intervals".to_owned(),
        Value::Array(fitted.intervals.into_iter().map(js_num_value).collect()),
    );
    map.insert("offset".to_owned(), js_num_value(fitted.offset));
    Some(Value::Object(map))
}

/// `sideDashSpans` (`strokes/sides.ts:151`).
pub fn side_dash_spans(length: f64, pattern: &[f64]) -> Vec<(f64, f64)> {
    let Some(fitted) = fitted_dash_pattern(length, pattern) else {
        return vec![(0.0, js_max(0.0, length))];
    };
    let intervals = &fitted.intervals;
    let mut spans = Vec::new();
    let mut position = -fitted.offset;
    let mut index = 0usize;
    while position < length {
        let size = intervals[index % intervals.len()];
        let start = js_max(0.0, position);
        let end = js_min(length, position + size);
        if index.is_multiple_of(2) && end > start {
            spans.push((start, end));
        }
        let next = position + size;
        if next <= position {
            break;
        }
        position = next;
        index += 1;
    }
    spans
}

pub fn side_dash_spans_value(length: f64, pattern: &[f64]) -> Vec<Value> {
    side_dash_spans(length, pattern)
        .into_iter()
        .map(|(s, e)| Value::Array(vec![js_num_value(s), js_num_value(e)]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_and_dashes() {
        assert_eq!(stroke_align_share_str("OUTSIDE"), 1.0);
        assert_eq!(stroke_align_share_str("CENTER"), 0.5);
        assert_eq!(stroke_align_share_str("INSIDE"), 0.0);
        assert!(fitted_dash_pattern(0.0, &[10.0, 5.0]).is_none());
        let spans = side_dash_spans(100.0, &[10.0, 5.0]);
        assert!(!spans.is_empty());
    }
}
