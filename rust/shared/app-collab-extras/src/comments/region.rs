//! `src/app/comments/region.ts`: a stroke drawn on the canvas as a thread keeps it (simplified,
//! relative to its pin, with its box), and as the overlay draws it (a screen box, SVG path and CSS
//! mask).

use serde_json::{Map, Value, json};

/// Points a stored stroke keeps; enough for a hand-drawn ring, small enough to save with a comment.
const REGION_POINT_LIMIT: f64 = 128.0;
/// Screen pixels a stroke is drawn at, before zoom turns it into canvas units.
const STROKE_SCREEN_WIDTH: f64 = 2.0;
/// A stroke never gets thinner or thicker than this in canvas units, however far the person zoomed.
const STROKE_MIN_WIDTH: f64 = 0.5;
const STROKE_MAX_WIDTH: f64 = 8.0;

/// JS `Math.round`: halves toward positive infinity, `-0` for negative halves.
fn js_round(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let floor = (value + 0.5).floor();
    if floor == 0.0 && value < 0.0 {
        -0.0
    } else {
        floor
    }
}

fn round100(value: f64) -> f64 {
    js_round(value * 100.0) / 100.0
}

/// JS `Math.max` over two numbers (NaN wins).
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// JS `Math.min` over two numbers (NaN wins).
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}

fn distance_to_segment(point: (f64, f64), start: (f64, f64), end: (f64, f64)) -> f64 {
    let dx = end.0 - start.0;
    let dy = end.1 - start.1;
    let length_squared = dx * dx + dy * dy;
    if length_squared == 0.0 {
        return (point.0 - start.0).hypot(point.1 - start.1);
    }
    let raw = ((point.0 - start.0) * dx + (point.1 - start.1) * dy) / length_squared;
    let t = js_max(0.0, js_min(1.0, raw));
    (point.0 - (start.0 + t * dx)).hypot(point.1 - (start.1 + t * dy))
}

fn dedupe(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut kept: Vec<(f64, f64)> = Vec::with_capacity(points.len());
    let mut last: Option<(f64, f64)> = None;
    for &point in points {
        if last != Some(point) {
            kept.push(point);
        }
        last = Some(point);
    }
    kept
}

fn reduce(points: &[(f64, f64)], tolerance: f64) -> Vec<(f64, f64)> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack: Vec<(usize, usize)> = vec![(0, points.len() - 1)];
    while let Some((first, last)) = stack.pop() {
        let start = points[first];
        let end = points[last];
        let mut worst: Option<usize> = None;
        let mut worst_distance = tolerance;
        for (index, point) in points.iter().enumerate().take(last).skip(first + 1) {
            let distance = distance_to_segment(*point, start, end);
            if distance > worst_distance {
                worst = Some(index);
                worst_distance = distance;
            }
        }
        let Some(worst) = worst else { continue };
        keep[worst] = true;
        stack.push((first, worst));
        stack.push((worst, last));
    }
    points
        .iter()
        .enumerate()
        .filter(|(index, _)| keep[*index])
        .map(|(_, point)| *point)
        .collect()
}

/// A stroke as the thread stores it: its points thinned to what a person would still recognise as
/// the shape they drew. Tolerances grow until the stroke fits `max_points`, so a long freehand
/// ring stays bounded without losing its ends.
pub fn simplify_stroke(points: &[(f64, f64)], tolerance: f64, max_points: f64) -> Vec<(f64, f64)> {
    let unique = dedupe(points);
    if unique.len() <= 2 {
        return unique;
    }
    let mut simplified = reduce(&unique, js_max(tolerance, 0.0));
    let mut step = js_max(tolerance, 0.01);
    let mut guard = 0;
    while (simplified.len() as f64) > max_points && guard < 32 {
        step *= 2.0;
        simplified = reduce(&unique, step);
        guard += 1;
    }
    if (simplified.len() as f64) <= max_points {
        return simplified;
    }
    vec![unique[0], unique[unique.len() - 1]]
}

/// The simplified stroke with its default point limit.
pub fn simplify_stroke_default(points: &[(f64, f64)], tolerance: f64) -> Vec<(f64, f64)> {
    simplify_stroke(points, tolerance, REGION_POINT_LIMIT)
}

/// A stroke drawn on the canvas, as a thread keeps it.
pub struct StrokeComment {
    pub at: (f64, f64),
    pub region: Value,
}

fn number(value: f64) -> Value {
    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
}

/// A stroke drawn on the canvas, as a thread keeps it: its points relative to the pin at the
/// stroke's top-left corner, its width in canvas units, and the box it spans. Null when the
/// stroke is too small to be a region — a click, not a circle.
pub fn stroke_to_comment(points: &[(f64, f64)], zoom: f64) -> Option<StrokeComment> {
    let tolerance = if zoom > 0.0 { 1.0 / zoom } else { 1.0 };
    let simplified = simplify_stroke_default(points, tolerance);
    if simplified.len() < 2 {
        return None;
    }
    let denominator = if zoom == 0.0 || zoom.is_nan() {
        1.0
    } else {
        zoom
    };
    let width = round100(js_min(
        STROKE_MAX_WIDTH,
        js_max(STROKE_MIN_WIDTH, STROKE_SCREEN_WIDTH / denominator),
    ));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for &(x, y) in &simplified {
        if x < min_x {
            min_x = x;
        }
        if y < min_y {
            min_y = y;
        }
        if x > max_x {
            max_x = x;
        }
        if y > max_y {
            max_y = y;
        }
    }
    if max_x - min_x == 0.0 && max_y - min_y == 0.0 {
        return None;
    }
    let pad = width / 2.0;
    let at = (round100(min_x - pad), round100(min_y - pad));
    let points: Vec<Value> = simplified
        .iter()
        .map(|&(x, y)| json!([number(round100(x - at.0)), number(round100(y - at.1))]))
        .collect();
    let mut bounds = Map::new();
    bounds.insert("minX".into(), number(0.0));
    bounds.insert("minY".into(), number(0.0));
    bounds.insert("maxX".into(), number(round100(max_x - at.0 + pad)));
    bounds.insert("maxY".into(), number(round100(max_y - at.1 + pad)));
    let mut region = Map::new();
    region.insert("points".into(), Value::Array(points));
    region.insert("width".into(), number(width));
    region.insert("bounds".into(), Value::Object(bounds));
    Some(StrokeComment {
        at,
        region: Value::Object(region),
    })
}

/// `VisualBounds` (`packages/scene-graph/src/geometry`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisualBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl VisualBounds {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("minX".into(), number(self.min_x));
        map.insert("minY".into(), number(self.min_y));
        map.insert("maxX".into(), number(self.max_x));
        map.insert("maxY".into(), number(self.max_y));
        Value::Object(map)
    }
}

/// The region's box on the page, in canvas units, for a pin at `origin`.
pub fn region_canvas_bounds(region: &Value, origin: (f64, f64)) -> Option<VisualBounds> {
    let bounds = region.get("bounds")?.as_object()?;
    let min_x = bounds.get("minX")?.as_f64()?;
    let min_y = bounds.get("minY")?.as_f64()?;
    let max_x = bounds.get("maxX")?.as_f64()?;
    let max_y = bounds.get("maxY")?.as_f64()?;
    Some(VisualBounds {
        min_x: origin.0 + min_x,
        min_y: origin.1 + min_y,
        max_x: origin.0 + max_x,
        max_y: origin.1 + max_y,
    })
}

/// A stroke as the overlay draws it: a box in screen pixels and the path inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct StrokeBox {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    /// Path points relative to the box's top-left corner.
    pub d: String,
    /// Stroke width in screen pixels.
    pub stroke: f64,
}

impl StrokeBox {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("left".into(), number(self.left));
        map.insert("top".into(), number(self.top));
        map.insert("width".into(), number(self.width));
        map.insert("height".into(), number(self.height));
        map.insert("d".into(), Value::String(self.d.clone()));
        map.insert("stroke".into(), number(self.stroke));
        Value::Object(map)
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        Some(Self {
            left: object.get("left")?.as_f64()?,
            top: object.get("top")?.as_f64()?,
            width: object.get("width")?.as_f64()?,
            height: object.get("height")?.as_f64()?,
            d: object.get("d")?.as_str()?.to_owned(),
            stroke: object.get("stroke")?.as_f64()?,
        })
    }
}

/// JS number formatting for template strings (`${n}`).
pub fn js_number_text(value: f64) -> String {
    crate::number_to_string(value)
}

fn stroke_box(points: &[(f64, f64)], zoom: f64, stroke: f64) -> Option<StrokeBox> {
    if points.is_empty() {
        return None;
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for &(x, y) in points {
        if x < min_x {
            min_x = x;
        }
        if y < min_y {
            min_y = y;
        }
        if x > max_x {
            max_x = x;
        }
        if y > max_y {
            max_y = y;
        }
    }
    let pad = stroke / 2.0;
    let left = min_x * zoom - pad;
    let top = min_y * zoom - pad;
    let d = points
        .iter()
        .enumerate()
        .map(|(index, &(x, y))| {
            format!(
                "{}{} {}",
                if index == 0 { "M" } else { "L" },
                js_number_text(round100(x * zoom - left)),
                js_number_text(round100(y * zoom - top))
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    Some(StrokeBox {
        left: round100(left),
        top: round100(top),
        width: js_max(1.0, round100((max_x - min_x) * zoom + stroke)),
        height: js_max(1.0, round100((max_y - min_y) * zoom + stroke)),
        d,
        stroke: round100(stroke),
    })
}

/// The box a thread's region covers on screen, for a pin at `origin` (canvas units) and `zoom`.
pub fn region_stroke_box(region: &Value, origin: (f64, f64), zoom: f64) -> Option<StrokeBox> {
    let points = region.get("points")?.as_array()?;
    let mut absolute: Vec<(f64, f64)> = Vec::with_capacity(points.len());
    for point in points {
        let pair = point.as_array()?;
        let x = pair.first()?.as_f64()?;
        let y = pair.get(1)?.as_f64()?;
        absolute.push((x + origin.0, y + origin.1));
    }
    let width = region.get("width")?.as_f64()?;
    stroke_box(&absolute, zoom, js_max(1.0, width * zoom))
}

/// The box a stroke still being drawn covers on screen, from its canvas points and `zoom`.
pub fn live_stroke_box(points: &[(f64, f64)], zoom: f64) -> Option<StrokeBox> {
    stroke_box(points, zoom, STROKE_SCREEN_WIDTH)
}

/// `encodeURIComponent` as V8 runs it.
fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
            );
        if keep {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

/// A CSS mask that paints `box` in the current color, so the stroke is drawn without an `<svg>`
/// element and without scripts running in the page.
pub fn stroke_mask_url(stroke_box: &StrokeBox) -> String {
    let width = js_number_text(stroke_box.width);
    let height = js_number_text(stroke_box.height);
    let stroke = js_number_text(stroke_box.stroke);
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\"><path d=\"{}\" fill=\"none\" \
         stroke=\"#fff\" stroke-width=\"{stroke}\" stroke-linecap=\"round\" \
         stroke-linejoin=\"round\"/></svg>",
        stroke_box.d
    );
    format!("url(\"data:image/svg+xml,{}\")", encode_uri_component(&svg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simplifies_collinear_points() {
        let points = vec![(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 1.0)];
        let simplified = simplify_stroke_default(&points, 1.0);
        assert_eq!(simplified, vec![(0.0, 0.0), (3.0, 1.0)]);
    }

    #[test]
    fn builds_a_stroke_region() {
        let stroke = stroke_to_comment(&[(10.0, 20.0), (30.0, 40.0)], 1.0).expect("stroke");
        assert_eq!(stroke.at, (9.0, 19.0));
        assert_eq!(stroke.region["width"], json!(2.0));
    }

    #[test]
    fn encodes_a_mask() {
        let box_ = StrokeBox {
            left: 0.0,
            top: 0.0,
            width: 10.0,
            height: 10.0,
            d: "M0 0 L1 1".into(),
            stroke: 2.0,
        };
        assert!(stroke_mask_url(&box_).starts_with("url(\"data:image/svg+xml,%3Csvg"));
    }
}
