//! The pure Rust port of `packages/scene-graph/src/parse-path.ts`, shared by `sg-parse-path-rs`
//! (its bindings) and the ports that parse SVG paths. Arguments and results are the bindings'
//! marker JSON (`emit::js`). The svgpath 2.6.0 code it calls lives in `rust/shared/svgpath`
//! (ADR-021).

use std::collections::HashMap;

use serde_json::{Value, json};
use svgpath::Seg;

use emit::js;

/// How far apart an end and its subpath's start can be from rounding alone.
const CLOSING_ROUNDING: f64 = 1e-6;

struct SubPath {
    start_vertex_index: usize,
    segment_indices: Vec<usize>,
    closed: bool,
}

type P = (f64, f64);

struct Segment {
    start: usize,
    end: usize,
    tangent_start: P,
    tangent_end: P,
}

/// JS truthiness of a value read from an argument.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Object(_) if js::is_undefined(value) => false,
        Value::Object(o) => match o.get("$num").and_then(Value::as_str) {
            Some(n) if o.len() == 1 => n != "NaN" && n != "-0",
            _ => true,
        },
        Value::Array(_) => true,
    }
}

/// `options.includeOpenRegions`; reading it from `null` or `undefined` throws.
fn include_open_regions(options: &Value) -> Result<Value, String> {
    if options.is_null() || js::is_undefined(options) {
        let what = if options.is_null() {
            "null"
        } else {
            "undefined"
        };
        return Err(format!(
            "TypeError: Cannot read properties of {what} (reading 'includeOpenRegions')"
        ));
    }
    Ok(match options {
        Value::Object(o) if o.get("$num").is_none() || o.len() != 1 => o
            .get("includeOpenRegions")
            .cloned()
            .unwrap_or_else(js::undefined),
        _ => js::undefined(),
    })
}

fn is_none_rule(rule: &Value) -> bool {
    rule.as_str() == Some("NONE")
}

struct Builder {
    vertices: Vec<(f64, f64)>,
    segments: Vec<Segment>,
    sub_paths: Vec<SubPath>,
    current: Option<usize>,
    vertex_map: HashMap<String, usize>,
    /// How many segment ends sit on each vertex: a JS array with holes (`None`).
    uses: Vec<Option<f64>>,
}

fn key(x: f64, y: f64) -> String {
    format!("{},{}", js::number_to_string(x), js::number_to_string(y))
}

impl Builder {
    fn use_at(&self, i: usize) -> Option<f64> {
        self.uses.get(i).copied().flatten()
    }

    fn set_use(&mut self, i: usize, v: f64) {
        if self.uses.len() <= i {
            self.uses.resize(i + 1, None);
        }
        self.uses[i] = Some(v);
    }

    fn vertex(&mut self, x: f64, y: f64) -> usize {
        let k = key(x, y);
        if let Some(&existing) = self.vertex_map.get(&k) {
            return existing;
        }
        let idx = self.vertices.len();
        self.vertices.push((x, y));
        self.vertex_map.insert(k, idx);
        idx
    }

    /// `addSegment(x1, y1, x2, y2, tx1, ty1, tx2, ty2)`.
    fn add_segment(&mut self, (x1, y1): P, (x2, y2): P, (tx1, ty1): P, (tx2, ty2): P) {
        let (start, end) = (self.vertex(x1, y1), self.vertex(x2, y2));
        for i in [start, end] {
            self.set_use(i, self.use_at(i).unwrap_or(0.0) + 1.0);
        }
        let seg_idx = self.segments.len();
        let (tangent_start, tangent_end) = ((tx1 - x1, ty1 - y1), (tx2 - x2, ty2 - y2));
        self.segments.push(Segment {
            start,
            end,
            tangent_start,
            tangent_end,
        });
        if let Some(c) = self.current {
            self.sub_paths[c].segment_indices.push(seg_idx);
        }
    }

    fn close_on_start(&mut self, sp: usize) {
        let Some(&last_index) = self.sub_paths[sp].segment_indices.last() else {
            return;
        };
        let start = self.sub_paths[sp].start_vertex_index;
        if self.segments[last_index].end == start {
            return;
        }
        let stray = self.segments[last_index].end;
        self.segments[last_index].end = start;
        // `undefined + 1` is NaN.
        self.set_use(start, self.use_at(start).map_or(f64::NAN, |u| u + 1.0));
        let left = self.use_at(stray).map_or(f64::NAN, |u| u - 1.0);
        self.set_use(stray, left);
        if left > 0.0 || stray + 1 != self.vertices.len() {
            return;
        }
        if let Some((x, y)) = self.vertices.pop() {
            self.uses.pop();
            self.vertex_map.remove(&key(x, y));
        }
    }
}

fn point(x: f64, y: f64) -> Value {
    json!({ "x": js::number(x), "y": js::number(y) })
}

fn parse_path(d: &str, winding_rule: &Value, include_open: bool, strict: bool) -> Value {
    let units: Vec<u16> = d.encode_utf16().collect();
    let mut parsed = match svgpath::path_parse(&units) {
        Ok(segments) => segments,
        Err(error) => return json!({ "ok": false, "error": js::utf16_string(&error) }),
    };
    if strict && let Some(bad) = parsed.iter().find(|s| !b"MLQCZ".contains(&s.cmd)) {
        return json!({ "ok": false, "error": format!("Unsupported path command {}", bad.cmd as char) });
    }
    svgpath::abs(&mut parsed);
    svgpath::unshort(&mut parsed);
    svgpath::unarc(&mut parsed);

    let mut b = Builder {
        vertices: Vec::new(),
        segments: Vec::new(),
        sub_paths: Vec::new(),
        current: None,
        vertex_map: HashMap::new(),
        uses: Vec::new(),
    };
    let (mut cx, mut cy) = (0.0, 0.0);
    for seg in &parsed {
        let Seg { cmd, params: p } = seg;
        let at = |i: usize| p.get(i).copied().unwrap_or(f64::NAN);
        match cmd {
            b'M' => {
                cx = at(0);
                cy = at(1);
                let start = b.vertex(cx, cy);
                b.sub_paths.push(SubPath {
                    start_vertex_index: start,
                    segment_indices: Vec::new(),
                    closed: false,
                });
                b.current = Some(b.sub_paths.len() - 1);
            }
            b'L' | b'H' | b'V' | b'C' | b'Q' => {
                let from = (cx, cy);
                let (to, t1, t2) = match cmd {
                    b'L' => ((at(0), at(1)), from, (at(0), at(1))),
                    b'H' => ((at(0), cy), from, (at(0), cy)),
                    b'V' => ((cx, at(0)), from, (cx, at(0))),
                    b'C' => ((at(4), at(5)), (at(0), at(1)), (at(2), at(3))),
                    _ => {
                        let (qx, qy, ex, ey) = (at(0), at(1), at(2), at(3));
                        let cp1 = (cx + (2.0 / 3.0) * (qx - cx), cy + (2.0 / 3.0) * (qy - cy));
                        let cp2 = (ex + (2.0 / 3.0) * (qx - ex), ey + (2.0 / 3.0) * (qy - ey));
                        ((ex, ey), cp1, cp2)
                    }
                };
                b.add_segment(from, to, t1, t2);
                (cx, cy) = to;
            }
            b'Z' | b'z' => {
                if let Some(c) = b.current {
                    let (sx, sy) = b.vertices[b.sub_paths[c].start_vertex_index];
                    let rounding =
                        (cx - sx).abs() <= CLOSING_ROUNDING && (cy - sy).abs() <= CLOSING_ROUNDING;
                    if rounding {
                        b.close_on_start(c);
                    } else {
                        b.add_segment((cx, cy), (sx, sy), (cx, cy), (sx, sy));
                    }
                    b.sub_paths[c].closed = true;
                    cx = sx;
                    cy = sy;
                }
            }
            _ => {}
        }
    }

    let mut regions = Vec::new();
    let loops: Vec<Value> = b
        .sub_paths
        .iter()
        .filter(|sp| {
            !is_none_rule(winding_rule)
                && !sp.segment_indices.is_empty()
                && (sp.closed || include_open)
        })
        .map(|sp| json!(sp.segment_indices))
        .collect();
    if !loops.is_empty() && !is_none_rule(winding_rule) {
        regions.push(json!({ "windingRule": winding_rule, "loops": loops }));
    }
    let vertices: Vec<Value> = b.vertices.iter().map(|&(x, y)| point(x, y)).collect();
    let segments: Vec<Value> = b
        .segments
        .iter()
        .map(|s| {
            json!({
                "start": s.start,
                "end": s.end,
                "tangentStart": point(s.tangent_start.0, s.tangent_start.1),
                "tangentEnd": point(s.tangent_end.0, s.tangent_end.1),
            })
        })
        .collect();
    json!({ "ok": true, "network": { "vertices": vertices, "segments": segments, "regions": regions } })
}

/// Port of `parseSVGPath` (`packages/scene-graph/src/parse-path.ts:32`).
pub fn parse_svg_path(
    d: String,
    winding_rule: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let winding_rule = if js::is_undefined(&winding_rule) {
        Value::from("NONZERO")
    } else {
        winding_rule
    };
    let options = if js::is_undefined(&options) {
        json!({})
    } else {
        options
    };
    let include = include_open_regions(&options)?;
    // `?? false` keeps every value but `undefined` and `null`.
    let parsed = parse_path(&d, &winding_rule, truthy(&include), false);
    if parsed["ok"] == Value::Bool(true) {
        Ok(parsed["network"].clone())
    } else {
        Ok(json!({ "vertices": [], "segments": [], "regions": [] }))
    }
}

/// Port of `parseSVGPathData` (`packages/scene-graph/src/parse-path.ts:49`).
pub fn parse_svg_path_data(
    d: String,
    winding_rule: String,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    // `{ ...options }` spreads any value; only an object can carry `includeOpenRegions`.
    let include = match &options {
        Value::Object(o)
            if !js::is_undefined(&options) && !(o.len() == 1 && o.contains_key("$num")) =>
        {
            o.get("includeOpenRegions").is_some_and(truthy)
        }
        _ => false,
    };
    Ok(parse_path(&d, &Value::from(winding_rule), include, false))
}

/// Port of `parsePluginVectorPath` (`packages/scene-graph/src/parse-path.ts:58`).
pub fn parse_plugin_vector_path(
    d: String,
    winding_rule: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let include = !is_none_rule(&winding_rule);
    Ok(parse_path(&d, &winding_rule, include, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_a_square() {
        let n = parse_svg_path(
            "M0 0H10V10H0Z".into(),
            Value::from("NONZERO"),
            js::undefined(),
        )
        .unwrap_or_default();
        assert_eq!(n["vertices"].as_array().map(Vec::len), Some(4));
        assert_eq!(n["regions"][0]["loops"], json!([[0, 1, 2, 3]]));
    }

    #[test]
    fn reports_parse_errors() {
        let r = parse_svg_path_data("M09 1".into(), "NONZERO".into(), json!({}));
        assert_eq!(
            r.unwrap_or_default()["error"],
            "SvgPath: numbers started with `0` such as `09` are illegal (at pos 1)"
        );
        let r = parse_plugin_vector_path("M0 0A5 5 0 0 1 10 0".into(), Value::from("NONE"));
        assert_eq!(r.unwrap_or_default()["error"], "Unsupported path command A");
    }

    #[test]
    fn null_options_throw() {
        assert!(parse_svg_path("M0 0".into(), Value::from("NONZERO"), Value::Null).is_err());
    }
}
