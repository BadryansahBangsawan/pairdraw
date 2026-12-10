//! The Rust port of `packages/core/src/editor/alignment/`: Tidy Up and Pack. Boxes cross as JSON
//! and are read with JS semantics (`port/v.rs`): fields pass through untouched where the original
//! copies them, and `undefined` fields turn into NaN where it computes with them.

#![forbid(unsafe_code)]

mod v;

use js_value::{JsObject, ops};

use crate::js;
use v::{R, V, add, arg, get, max_of, min_of, number, or, out};

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Horizontal,
    Vertical,
}

fn start_of(b: &V, axis: Axis) -> V {
    get(b, if axis == Axis::Horizontal { "x" } else { "y" })
}

fn size_of(b: &V, axis: Axis) -> V {
    get(
        b,
        if axis == Axis::Horizontal {
            "width"
        } else {
            "height"
        },
    )
}

fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `start + size / 2`, as a number for comparing.
fn middle(b: &V, axis: Axis) -> R<f64> {
    Ok(number(&add(
        &start_of(b, axis),
        &V::Number(number(&size_of(b, axis)) / 2.0),
    )?))
}

fn sorted_by(items: &[V], key: impl Fn(&V) -> R<f64>) -> R<Vec<V>> {
    let mut keyed = items
        .iter()
        .map(|b| Ok((key(b)?, b.clone())))
        .collect::<R<Vec<_>>>()?;
    js::sort(&mut keyed, |a, b| a.0 - b.0);
    Ok(keyed.into_iter().map(|(_, b)| b).collect())
}

struct Band {
    boxes: Vec<V>,
    min: V,
    max: V,
}

fn bands(boxes: &[V], axis: Axis) -> R<Vec<Vec<V>>> {
    let mut result: Vec<Band> = Vec::new();
    for b in sorted_by(boxes, |b| middle(b, axis))? {
        let mid = middle(&b, axis)?;
        let found = result
            .iter()
            .position(|c| mid >= number(&c.min) && mid <= number(&c.max));
        let min = start_of(&b, axis);
        let max = add(&min, &size_of(&b, axis))?;
        match found {
            Some(i) => {
                let band = &mut result[i];
                band.boxes.push(b);
                band.min = V::Number(min_of([number(&band.min), number(&min)]));
                band.max = V::Number(max_of([number(&band.max), number(&max)]));
            }
            None => result.push(Band {
                boxes: vec![b],
                min,
                max,
            }),
        }
    }
    Ok(result.into_iter().map(|band| band.boxes).collect())
}

fn even_starts(starts: &[V], sizes: &[V]) -> R<Vec<V>> {
    let Some(last_index) = starts.len().checked_sub(1).filter(|&i| i >= 2) else {
        return Ok(starts.to_vec());
    };
    let (first, last) = (&starts[0], &starts[last_index]);
    let mut total = V::Number(0.0);
    for size in &sizes[..last_index.min(sizes.len())] {
        total = add(&total, size)?;
    }
    let spread = number(last) - number(first) - number(&total);
    let gap = V::Number(round_half_up(spread / last_index as f64));
    let mut cursor = first.clone();
    let mut placed = Vec::with_capacity(sizes.len());
    for size in sizes {
        placed.push(cursor.clone());
        cursor = add(&cursor, &add(size, &gap)?)?;
    }
    Ok(placed)
}

fn gaps_even(starts: &[V], sizes: &[V]) -> bool {
    let zero = || V::Number(0.0);
    let gaps: Vec<f64> = (1..starts.len())
        .map(|i| {
            number(&starts[i])
                - number(&or(&starts[i - 1], zero()))
                - number(&or(sizes.get(i - 1).unwrap_or(&V::Undefined), zero()))
        })
        .collect();
    gaps.len() < 2 || max_of(gaps.iter().copied()) - min_of(gaps.iter().copied()) <= 2.0
}

/// Positions by box id, in the `Map`'s insertion order.
type Placed = Vec<(V, V)>;

fn key_of(axis: Axis) -> &'static str {
    if axis == Axis::Horizontal { "x" } else { "y" }
}

fn position(placed: &Placed, id: &V) -> Option<usize> {
    placed.iter().position(|(k, _)| ops::same_value_zero(k, id))
}

fn set(placed: &mut Placed, id: V, value: V) {
    match position(placed, &id) {
        Some(i) => placed[i].1 = value,
        None => placed.push((id, value)),
    }
}

fn xy(b: &V) -> JsObject {
    [("x", get(b, "x")), ("y", get(b, "y"))]
        .into_iter()
        .collect()
}

fn move_along(placed: &mut Placed, b: &V, axis: Axis, value: V) {
    let id = get(b, "id");
    let mut at = match position(placed, &id).map(|i| &placed[i].1) {
        Some(V::Object(object)) => object.clone(),
        _ => xy(b),
    };
    at.insert(key_of(axis), value);
    set(placed, id, V::Object(at));
}

fn spread_line(boxes: &[V], axis: Axis, placed: &mut Placed) -> R<()> {
    let line = sorted_by(boxes, |b| Ok(number(&start_of(b, axis))))?;
    let starts: Vec<V> = line.iter().map(|b| start_of(b, axis)).collect();
    let sizes: Vec<V> = line.iter().map(|b| size_of(b, axis)).collect();
    let spaced = even_starts(&starts, &sizes)?;
    for (i, b) in line.iter().enumerate() {
        let value = or(spaced.get(i).unwrap_or(&V::Undefined), start_of(b, axis));
        move_along(placed, b, axis, value);
    }
    Ok(())
}

fn align_bands(groups: &[Vec<V>], axis: Axis, placed: &mut Placed) -> R<()> {
    let midranges: Vec<Option<f64>> = groups
        .iter()
        .map(|group| {
            let values: Vec<f64> = group.iter().map(|b| number(&start_of(b, axis))).collect();
            let (min, max) = (
                min_of(values.iter().copied()),
                max_of(values.iter().copied()),
            );
            (max - min > 1.0 || (max - min).is_nan()).then(|| round_half_up((min + max) / 2.0))
        })
        .collect();
    let starts: Vec<V> = groups
        .iter()
        .zip(&midranges)
        .map(|(group, mid)| mid.map_or_else(|| start_of(&group[0], axis), V::Number))
        .collect();
    let sizes: Vec<V> = groups
        .iter()
        .map(|group| V::Number(max_of(group.iter().map(|b| number(&size_of(b, axis))))))
        .collect();
    let respaced = !gaps_even(&starts, &sizes);
    let targets = if respaced {
        even_starts(&starts, &sizes)?
    } else {
        starts
    };
    for ((group, mid), target) in groups.iter().zip(&midranges).zip(targets) {
        if mid.is_none() && !respaced {
            continue;
        }
        for b in group {
            move_along(placed, b, axis, target.clone());
        }
    }
    Ok(())
}

fn placed_value(placed: Placed) -> R<serde_json::Value> {
    out(&V::Map(placed))
}

/// Port of `tidyPositions` (`packages/core/src/editor/alignment/tidy.ts:115`).
pub fn tidy_positions(boxes: serde_json::Value) -> Result<serde_json::Value, String> {
    let boxes = match arg(&boxes)? {
        V::Array(items) => items,
        other => {
            ops::check_readable(&other, "map")?;
            return Err("TypeError: boxes.map is not a function".into());
        }
    };
    let mut placed = Placed::new();
    for b in &boxes {
        ops::check_readable(b, "id")?;
        set(&mut placed, get(b, "id"), V::Object(xy(b)));
    }
    if boxes.len() < 2 {
        return placed_value(placed);
    }
    let rows = bands(&boxes, Axis::Vertical)?;
    let columns = bands(&boxes, Axis::Horizontal)?;
    if rows.len() == 1 {
        spread_line(&boxes, Axis::Horizontal, &mut placed)?;
    } else if columns.len() == 1 {
        spread_line(&boxes, Axis::Vertical, &mut placed)?;
    } else {
        align_bands(&columns, Axis::Horizontal, &mut placed)?;
        align_bands(&rows, Axis::Vertical, &mut placed)?;
    }
    placed_value(placed)
}

/// `KEY[axis]` as a computed property key.
fn axis_key(axis: &str) -> String {
    match axis {
        "horizontal" => "x".into(),
        "vertical" => "y".into(),
        other => js_object::inherited(other).map_or("undefined".into(), |i| i.to_js_string()),
    }
}

/// Port of `packPositions` (`packages/core/src/editor/alignment/tidy.ts:136`).
pub fn pack_positions(boxes: serde_json::Value, axis: String) -> Result<serde_json::Value, String> {
    let items = v::iterate(&arg(&boxes)?)?;
    let along = if axis == "horizontal" {
        Axis::Horizontal
    } else {
        Axis::Vertical
    };
    if items.len() >= 2
        && let Some(b) = items.iter().find(|b| ops::nullish(b))
    {
        ops::check_readable(b, "x")?;
    }
    let line = sorted_by(&items, |b| Ok(number(&start_of(b, along))))?;
    let mut placed = Placed::new();
    let mut cursor = match line.first() {
        Some(b) if ops::truthy(b) => start_of(b, along),
        _ => V::Number(0.0),
    };
    let key = axis_key(&axis);
    for b in &line {
        ops::check_readable(b, "id")?;
        let mut position = xy(b);
        position.insert(key.as_str(), cursor.clone());
        set(&mut placed, get(b, "id"), V::Object(position));
        cursor = add(&cursor, &size_of(b, along))?;
    }
    placed_value(placed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn packs_edge_to_edge() {
        let boxes = json!([
            { "id": "b", "x": 50, "y": 0, "width": 10, "height": 10 },
            { "id": "a", "x": 0, "y": 5, "width": 20, "height": 10 }
        ]);
        let packed = pack_positions(boxes, "horizontal".into());
        let expected = json!({ "$map": [["a", { "x": 0, "y": 5 }], ["b", { "x": 20, "y": 0 }]] });
        assert_eq!(packed, Ok(expected));
    }

    #[test]
    fn tidies_a_row_evenly() {
        let boxes = json!([
            { "id": "a", "x": 0, "y": 0, "width": 10, "height": 10 },
            { "id": "b", "x": 13, "y": 0, "width": 10, "height": 10 },
            { "id": "c", "x": 40, "y": 0, "width": 10, "height": 10 }
        ]);
        let tidy = tidy_positions(boxes);
        let expected = json!({ "$map": [
            ["a", { "x": 0, "y": 0 }],
            ["b", { "x": 20, "y": 0 }],
            ["c", { "x": 40, "y": 0 }]
        ] });
        assert_eq!(tidy, Ok(expected));
    }
}
