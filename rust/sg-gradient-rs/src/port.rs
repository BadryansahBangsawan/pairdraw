//! The Rust port of `packages/scene-graph/src/gradient.ts`. `defaultMeshGrid` and
//! `resampleMeshPoints` stay in TS (see `rust-anything.json`).

#![forbid(unsafe_code)]

mod jsv;

use jsv::J;
use serde_json::{Value, json};

use crate::js;

use sg_gradient::{DEFAULT_GRADIENT_SHADE, IDENTITY, KEYS};

fn transform(m: [f64; 6]) -> Value {
    let mut o = serde_json::Map::new();
    for (k, v) in KEYS.iter().zip(m) {
        o.insert((*k).into(), js::number(v));
    }
    Value::Object(o)
}

fn point(x: J, y: J) -> Value {
    json!({ "x": x.to_value(), "y": y.to_value() })
}

/// `invertGradientTransform` on a transform read field by field; the translation is read only
/// when the map is not singular.
fn invert(t: &J) -> Result<[f64; 6], String> {
    let (a, d, b, c) = (t.num("m00")?, t.num("m11")?, t.num("m01")?, t.num("m10")?);
    if (a * d - b * c).abs() < 1e-12 {
        return Ok(IDENTITY);
    }
    let (e, f) = (t.num("m02")?, t.num("m12")?);
    Ok(sg_gradient::invert_gradient_transform([a, b, e, c, d, f]))
}

fn apply(t: &J, p: &J) -> Result<Value, String> {
    let x = jsv::add(
        t.num("m00")? * p.num("x")? + t.num("m01")? * p.num("y")?,
        &t.get("m02")?,
    );
    let y = jsv::add(
        t.num("m10")? * p.num("x")? + t.num("m11")? * p.num("y")?,
        &t.get("m12")?,
    );
    Ok(point(x, y))
}

fn color_copy(color: &J) -> Value {
    Value::Object(color.spread())
}

/// Port of `meshPointCount` (`packages/scene-graph/src/gradient.ts:18`).
pub fn mesh_point_count(columns: f64, rows: f64) -> Result<f64, String> {
    Ok(sg_gradient::mesh_point_count(columns, rows))
}

/// Port of `isMeshFill` (`packages/scene-graph/src/gradient.ts:23`).
pub fn is_mesh_fill(fill: serde_json::Value) -> Result<bool, String> {
    let fill = J::from(&fill);
    if !fill.get("type")?.is_str("MESH") {
        return Ok(false);
    }
    let (columns, rows) = (fill.get("meshColumns")?, fill.get("meshRows")?);
    let points = fill.get("meshPoints")?;
    if !columns.truthy() || !rows.truthy() || !points.truthy() {
        return Ok(false);
    }
    let integer = |v: &J| matches!(v, J::Num(n) if n.is_finite() && n.trunc() == *n);
    if !integer(&columns) || !integer(&rows) {
        return Ok(false);
    }
    let count = mesh_point_count(columns.to_num(), rows.to_num())?;
    Ok(points.get("length")?.is_num(count))
}

/// Port of `defaultMeshPoints` (`packages/scene-graph/src/gradient.ts:32`).
pub fn default_mesh_points(color: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    let color = J::from(&color);
    let mut points = Vec::new();
    for row in 0..=1 {
        for column in 0..=1 {
            points.push(json!({
                "position": { "x": column, "y": row },
                "color": color_copy(&color),
            }));
        }
    }
    Ok(points)
}

/// Port of `isGradientFill` (`packages/scene-graph/src/gradient.ts:110`).
pub fn is_gradient_fill(r#type: serde_json::Value) -> Result<bool, String> {
    Ok(matches!(
        r#type.as_str(),
        Some("GRADIENT_LINEAR" | "GRADIENT_RADIAL" | "GRADIENT_ANGULAR" | "GRADIENT_DIAMOND")
    ))
}

/// Port of `gradientTransformRows` (`packages/scene-graph/src/gradient.ts:151`).
pub fn gradient_transform_rows(t: serde_json::Value) -> Result<serde_json::Value, String> {
    let t = J::from(&t);
    let mut row = Vec::new();
    for key in KEYS {
        row.push(t.get(key)?.to_value());
    }
    Ok(json!([row[..3], row[3..]]))
}

/// Port of `defaultGradientStops` (`packages/scene-graph/src/gradient.ts:162`).
pub fn default_gradient_stops(color: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    let color = J::from(&color);
    let first = json!({ "color": color_copy(&color), "position": 0 });
    let shade = |key: &str| -> Result<Value, String> {
        Ok(js::number(color.num(key)? * DEFAULT_GRADIENT_SHADE))
    };
    let (r, g, b) = (shade("r")?, shade("g")?, shade("b")?);
    let a = color.get("a")?.to_value();
    Ok(vec![
        first,
        json!({ "color": { "r": r, "g": g, "b": b, "a": a }, "position": 1 }),
    ])
}

/// Port of `isIdentityGradientTransform` (`packages/scene-graph/src/gradient.ts:177`).
pub fn is_identity_gradient_transform(t: serde_json::Value) -> Result<bool, String> {
    let t = J::from(&t);
    for (key, want) in KEYS.iter().zip(IDENTITY) {
        if !t.get(key)?.is_num(want) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Port of `invertGradientTransform` (`packages/scene-graph/src/gradient.ts:187`).
pub fn invert_gradient_transform(t: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(transform(invert(&J::from(&t))?))
}

/// Port of `applyGradientTransform` (`packages/scene-graph/src/gradient.ts:205`).
pub fn apply_gradient_transform(
    t: serde_json::Value,
    point: serde_json::Value,
) -> Result<serde_json::Value, String> {
    apply(&J::from(&t), &J::from(&point))
}

/// Port of `gradientPoint` (`packages/scene-graph/src/gradient.ts:213`).
pub fn gradient_point(
    t: serde_json::Value,
    point: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let inverse = J::Obj(transform(invert(&J::from(&t))?));
    apply(&inverse, &J::from(&point))
}

fn xy(v: &J) -> Result<(f64, f64), String> {
    Ok((v.num("x")?, v.num("y")?))
}

/// The three points read in the order the TS reads them first: `end`, `start`, `across`.
fn from_axes(start: &J, end: &J, across: &J) -> Result<Value, String> {
    let (ex, sx, cx) = (end.num("x")?, start.num("x")?, across.num("x")?);
    let (ey, sy, cy) = (end.num("y")?, start.num("y")?, across.num("y")?);
    Ok(transform(sg_gradient::linear_gradient_transform_from_axes(
        (sx, sy),
        (ex, ey),
        (cx, cy),
    )))
}

/// Port of `linearGradientTransformFromAxes` (`packages/scene-graph/src/gradient.ts:222`).
pub fn linear_gradient_transform_from_axes(
    start: serde_json::Value,
    end: serde_json::Value,
    across: serde_json::Value,
) -> Result<serde_json::Value, String> {
    from_axes(&J::from(&start), &J::from(&end), &J::from(&across))
}

/// Port of `linearGradientTransform` (`packages/scene-graph/src/gradient.ts:243`).
pub fn linear_gradient_transform(
    start: serde_json::Value,
    end: serde_json::Value,
    width: Option<f64>,
    height: Option<f64>,
    ratio: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (start, end) = (J::from(&start), J::from(&end));
    let (width, height) = (width.unwrap_or(1.0), height.unwrap_or(1.0));
    let ratio = match J::from(&ratio) {
        J::Undef => height / width,
        other => other.to_num(),
    };
    let (ex, sx) = (end.num("x")?, start.num("x")?);
    let (ey, sy) = (end.num("y")?, start.num("y")?);
    Ok(transform(sg_gradient::linear_gradient_transform(
        (sx, sy),
        (ex, ey),
        width,
        height,
        Some(ratio),
    )))
}

/// Port of `ellipticalGradientTransform` (`packages/scene-graph/src/gradient.ts:261`).
pub fn elliptical_gradient_transform(
    center: serde_json::Value,
    radius_x: serde_json::Value,
    radius_y: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (c, rx, ry) = (J::from(&center), J::from(&radius_x), J::from(&radius_y));
    let (rxx, cx) = (rx.num("x")?, c.num("x")?);
    let (rxy, cy) = (rx.num("y")?, c.num("y")?);
    let ry = xy(&ry)?;
    Ok(transform(sg_gradient::elliptical_gradient_transform(
        (cx, cy),
        (rxx, rxy),
        ry,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverts_and_applies() {
        let t = json!({ "m00": 2, "m01": 0, "m02": 1, "m10": 0, "m11": 4, "m12": 2 });
        let inv = invert_gradient_transform(t.clone()).unwrap_or_default();
        assert_eq!(inv["m00"], json!(0.5));
        // `-0 / det` stays negative zero, as in JS.
        assert_eq!(inv["m01"], js::number(-0.0));
        assert_eq!(inv["m12"], json!(-0.5));
        let p = gradient_point(t, json!({ "x": 1, "y": 2 })).unwrap_or_default();
        assert_eq!(p, json!({ "x": 0, "y": 0 }));
    }

    #[test]
    fn identity_and_errors() {
        let id = json!({ "m00": 1, "m01": 0, "m02": 0, "m10": 0, "m11": 1, "m12": 0 });
        assert_eq!(is_identity_gradient_transform(id), Ok(true));
        assert!(is_identity_gradient_transform(Value::Null).is_err());
        assert_eq!(jsv::string_to_number(" 0x1f "), 31.0);
    }
}
