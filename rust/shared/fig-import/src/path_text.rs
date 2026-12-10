//! `expandPathTextLayoutBox` (`packages/fig/src/node-change/path/text-layout.ts`) with the
//! geometry helpers it uses: `geometryBlobBounds` and `transformGeometryPaths`.

use serde_json::{Map, Value, json};

use crate::js;
use crate::rec::{Res, get, js_max, js_min, n, num, truthy};

fn coord_count(command: u8) -> Option<usize> {
    match command {
        0 => Some(0),
        1 | 2 => Some(1),
        3 => Some(2),
        4 => Some(3),
        _ => None,
    }
}

fn blob_of(path: &Value) -> Vec<u8> {
    get(path, "commandsBlob")
        .and_then(crate::rec::bytes_of)
        .unwrap_or_default()
}

fn f32_at(blob: &[u8], at: usize) -> f64 {
    let mut raw = [0u8; 4];
    raw.copy_from_slice(&blob[at..at + 4]);
    f64::from(f32::from_le_bytes(raw))
}

/// `geometryBlobBounds(paths)`: `(x, y, width, height)`, or `None` without a point.
fn geometry_blob_bounds(paths: &[&Value]) -> Option<(f64, f64, f64, f64)> {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for path in paths {
        let blob = blob_of(path);
        let mut offset = 0;
        while offset < blob.len() {
            let command = blob[offset];
            offset += 1;
            let Some(coords) = coord_count(command) else {
                break;
            };
            for _ in 0..coords {
                if offset + 8 > blob.len() {
                    break;
                }
                let (x, y) = (f32_at(&blob, offset), f32_at(&blob, offset + 4));
                min_x = js_min(min_x, x);
                min_y = js_min(min_y, y);
                max_x = js_max(max_x, x);
                max_y = js_max(max_y, y);
                offset += 8;
            }
        }
    }
    (min_x != f64::INFINITY).then_some((min_x, min_y, max_x - min_x, max_y - min_y))
}

/// `transformGeometryBlob(blob, m00, m01, m10, m11, tx, ty)`.
fn transform_blob(blob: &[u8], m: [f64; 6]) -> Vec<u8> {
    let mut out = blob.to_vec();
    let mut offset = 0;
    while offset < out.len() {
        let command = out[offset];
        offset += 1;
        let Some(coords) = coord_count(command) else {
            break;
        };
        for _ in 0..coords {
            if offset + 8 > out.len() {
                break;
            }
            let (x, y) = (f32_at(&out, offset), f32_at(&out, offset + 4));
            let nx = (m[0] * x + m[1] * y + m[4]) as f32;
            let ny = (m[2] * x + m[3] * y + m[5]) as f32;
            out[offset..offset + 4].copy_from_slice(&nx.to_le_bytes());
            out[offset + 4..offset + 8].copy_from_slice(&ny.to_le_bytes());
            offset += 8;
        }
    }
    out
}

/// `scaleGeometryPaths(paths, sx, sy)`.
pub fn scale_geometry_paths(paths: &Value, sx: f64, sy: f64) -> Res<Value> {
    // A scale of one copies the blobs: the transform would turn `-0` into `0`.
    let m = if sx == 1.0 && sy == 1.0 {
        None
    } else {
        Some([sx, 0.0, 0.0, sy, 0.0, 0.0])
    };
    transform_paths_with(paths, m)
}

/// `transformGeometryPaths(paths, 1, 0, 0, 1, dx, dy)`.
fn translate_paths(paths: &Value, dx: f64, dy: f64) -> Res<Value> {
    transform_paths(paths, [1.0, 0.0, 0.0, 1.0, dx, dy])
}

fn transform_paths(paths: &Value, m: [f64; 6]) -> Res<Value> {
    transform_paths_with(paths, Some(m))
}

fn transform_paths_with(paths: &Value, m: Option<[f64; 6]>) -> Res<Value> {
    let Some(items) = paths.as_array() else {
        return Ok(paths.clone());
    };
    let mut out = Vec::new();
    for path in items {
        let mut copy = Map::new();
        copy.insert(
            "windingRule".into(),
            get(path, "windingRule")
                .cloned()
                .unwrap_or_else(js::undefined),
        );
        copy.insert(
            "commandsBlob".into(),
            json!({ "$bytes": match m {
                Some(m) => transform_blob(&blob_of(path), m),
                None => blob_of(path),
            } }),
        );
        if let Some(fills) = get(path, "fills").filter(|f| truthy(f)) {
            copy.insert("fills".into(), fig_vector::copy_fills(fills)?);
        }
        out.push(Value::Object(copy));
    }
    Ok(Value::Array(out))
}

fn number_of(props: &Map<String, Value>, key: &str) -> f64 {
    props.get(key).and_then(num).unwrap_or(f64::NAN)
}

/// `expandPathTextLayoutBox(props, data)`.
pub fn expand_path_text_layout_box(
    props: &mut Map<String, Value>,
    data: Option<&Value>,
) -> Res<()> {
    let Some(data) = data else { return Ok(()) };
    if props.get("nodeType").and_then(Value::as_str) != Some("TEXT") {
        return Ok(());
    }
    props.insert("textPathData".into(), data.clone());
    let width = number_of(props, "width");
    let height = number_of(props, "height");
    props.insert(
        "textPathBox".into(),
        json!({ "x": 0, "y": 0, "width": n(width), "height": n(height) }),
    );

    let mut paths: Vec<&Value> = Vec::new();
    for key in ["fillGeometry", "strokeGeometry"] {
        paths.extend(
            props
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten(),
        );
    }
    let geom = if paths.is_empty() {
        None
    } else {
        geometry_blob_bounds(&paths)
    };
    let mut min_x = geom.map_or(0.0, |g| g.0);
    let mut min_y = geom.map_or(0.0, |g| g.1);
    let mut max_x = geom.map_or(width, |g| g.0 + g.2);
    let mut max_y = geom.map_or(height, |g| g.1 + g.3);
    for glyph in props
        .get("derivedTextGlyphs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let pad = get(glyph, "fontSize")
            .filter(|v| truthy(v))
            .map_or(0.0, |v| crate::convert::to_number(Some(v)));
        let (gx, gy) = (
            crate::convert::to_number(get(glyph, "x")),
            crate::convert::to_number(get(glyph, "y")),
        );
        min_x = js_min(min_x, gx - pad * 0.25);
        min_y = js_min(min_y, gy - pad);
        max_x = js_max(max_x, gx + pad);
        max_y = js_max(max_y, gy + pad * 0.35);
    }
    let pad = 1.0;
    let left = js_max(0.0, -min_x + if min_x < 0.0 { pad } else { 0.0 });
    let top = js_max(0.0, -min_y + if min_y < 0.0 { pad } else { 0.0 });
    let right = js_max(0.0, max_x - width + if max_x > width { pad } else { 0.0 });
    let bottom = js_max(0.0, max_y - height + if max_y > height { pad } else { 0.0 });
    if left == 0.0 && top == 0.0 && right == 0.0 && bottom == 0.0 {
        return Ok(());
    }
    let (dx, dy) = (left, top);
    props.insert("x".into(), n(number_of(props, "x") - dx));
    props.insert("y".into(), n(number_of(props, "y") - dy));
    props.insert("width".into(), n(width + left + right));
    props.insert("height".into(), n(height + top + bottom));
    if dx != 0.0 || dy != 0.0 {
        props.insert(
            "textPathBox".into(),
            json!({ "x": n(dx), "y": n(dy), "width": n(width), "height": n(height) }),
        );
        for key in ["strokeGeometry", "fillGeometry"] {
            let moved = match props.get(key) {
                Some(v) if v.as_array().is_some_and(|a| !a.is_empty()) => {
                    Some(translate_paths(v, dx, dy)?)
                }
                _ => None,
            };
            if let Some(moved) = moved {
                props.insert(key.into(), moved);
            }
        }
        let glyphs = match props.get("derivedTextGlyphs") {
            Some(Value::Array(items)) if !items.is_empty() => Some(items.clone()),
            _ => None,
        };
        if let Some(items) = glyphs {
            let moved: Vec<Value> = items
                .into_iter()
                .map(|g| match g {
                    Value::Object(mut o) => {
                        let gx = crate::convert::to_number(o.get("x"));
                        let gy = crate::convert::to_number(o.get("y"));
                        o.insert("x".into(), n(gx + dx));
                        o.insert("y".into(), n(gy + dy));
                        Value::Object(o)
                    }
                    other => other,
                })
                .collect();
            props.insert("derivedTextGlyphs".into(), Value::Array(moved));
        }
    }
    Ok(())
}
