//! `text/path/{sampling,fitting}.ts` and `geometry/selection.ts`'s `selectionPath`: the curve a
//! path text's lettering follows, sampled by arc length, and the box fitted to its glyph
//! baselines.

use crate::types::{DerivedTextGlyph, Rect, SceneNode, TextPathData, Vector};

/// A path segment as one cubic in the box's space.
#[derive(Clone)]
pub struct Cubic {
    pub p0: Vector,
    pub p1: Vector,
    pub p2: Vector,
    pub p3: Vector,
}

/// The layout path flattened once into points about half a pixel apart (`SampledPath`).
pub struct SampledPath {
    pub curves: Vec<Cubic>,
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    /// Arc lengths corresponding to the sampled points.
    pub cum: Vec<f64>,
    pub curve_index: Vec<usize>,
    pub ts: Vec<f64>,
    pub length: f64,
    pub closed: bool,
}

/// A node-local point and its unit tangent at an arc length (`PathPoint`).
pub struct PathPoint {
    pub x: f64,
    pub y: f64,
    pub tx: f64,
    pub ty: f64,
    pub s: f64,
}

const MIN_SAMPLES: f64 = 64.0;
const MAX_SAMPLES: f64 = 2048.0;
const MIN_CURVE_STEPS: f64 = 4.0;

fn hypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// `pathCurves(data, box)` (`sampling.ts:44`).
fn path_curves(data: &TextPathData, box_: &Rect) -> Option<Vec<Cubic>> {
    if data.normalized_size.x <= 0.0
        || data.normalized_size.x.is_nan()
        || data.normalized_size.y <= 0.0
        || data.normalized_size.y.is_nan()
    {
        return None;
    }
    let sx = box_.width / data.normalized_size.x;
    let sy = box_.height / data.normalized_size.y;
    let at = |x: f64, y: f64| Vector {
        x: box_.x + x * sx,
        y: box_.y + y * sy,
    };
    let mut curves = Vec::new();
    for segment in &data.network.segments {
        let start = data.network.vertices.get(segment.start as usize)?;
        let end = data.network.vertices.get(segment.end as usize)?;
        curves.push(Cubic {
            p0: at(start.x, start.y),
            p1: at(
                start.x + segment.tangent_start.x,
                start.y + segment.tangent_start.y,
            ),
            p2: at(end.x + segment.tangent_end.x, end.y + segment.tangent_end.y),
            p3: at(end.x, end.y),
        });
    }
    (!curves.is_empty()).then_some(curves)
}

fn cubic_point(curve: &Cubic, t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    (
        a * curve.p0.x + b * curve.p1.x + c * curve.p2.x + d * curve.p3.x,
        a * curve.p0.y + b * curve.p1.y + c * curve.p2.y + d * curve.p3.y,
    )
}

fn cubic_derivative(curve: &Cubic, t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let a = 3.0 * u * u;
    let b = 6.0 * u * t;
    let c = 3.0 * t * t;
    (
        a * (curve.p1.x - curve.p0.x)
            + b * (curve.p2.x - curve.p1.x)
            + c * (curve.p3.x - curve.p2.x),
        a * (curve.p1.y - curve.p0.y)
            + b * (curve.p2.y - curve.p1.y)
            + c * (curve.p3.y - curve.p2.y),
    )
}

fn hull_length(curve: &Cubic) -> f64 {
    hypot(curve.p1.x - curve.p0.x, curve.p1.y - curve.p0.y)
        + hypot(curve.p2.x - curve.p1.x, curve.p2.y - curve.p1.y)
        + hypot(curve.p3.x - curve.p2.x, curve.p3.y - curve.p2.y)
}

/// `sampleTextPath(data, box)` (`sampling.ts:96`).
pub fn sample_text_path(data: &TextPathData, box_: &Rect) -> Option<SampledPath> {
    let curves = path_curves(data, box_)?;
    let hulls: Vec<f64> = curves.iter().map(hull_length).collect();
    let hull: f64 = hulls.iter().sum();
    if hull <= 0.0 || hull.is_nan() || !hull.is_finite() {
        return None;
    }
    let target = (hull * 2.0).ceil().clamp(MIN_SAMPLES, MAX_SAMPLES);
    let steps: Vec<f64> = hulls
        .iter()
        .map(|value| (target * value / hull).round().max(MIN_CURVE_STEPS))
        .collect();
    let count: usize = steps.iter().map(|value| *value as usize + 1).sum();
    let mut xs = vec![0.0f64; count];
    let mut ys = vec![0.0f64; count];
    let mut cum = vec![0.0f64; count];
    let mut curve_index = vec![0usize; count];
    let mut ts = vec![0.0f64; count];

    let mut index = 0usize;
    let mut length = 0.0f64;
    for (curve_index_value, curve) in curves.iter().enumerate() {
        let steps_for_curve = steps[curve_index_value];
        for step in 0..=steps_for_curve as usize {
            let t = step as f64 / steps_for_curve;
            let (x, y) = cubic_point(curve, t);
            // A segment that does not start where the last one ended jumps there without adding
            // length.
            if step > 0 {
                length += hypot(x - xs[index - 1], y - ys[index - 1]);
            }
            xs[index] = x;
            ys[index] = y;
            cum[index] = length;
            curve_index[index] = curve_index_value;
            ts[index] = t;
            index += 1;
        }
    }
    if length <= 0.0 || length.is_nan() {
        return None;
    }
    let closed = hypot(xs[count - 1] - xs[0], ys[count - 1] - ys[0]) < length / 1024.0 + 1e-6;
    Some(SampledPath {
        curves,
        xs,
        ys,
        cum,
        curve_index,
        ts,
        length,
        closed,
    })
}

/// `pointAtArc(path, sIn)` (`sampling.ts:133`).
pub fn point_at_arc(path: &SampledPath, s_in: f64) -> PathPoint {
    let s = if path.closed {
        ((s_in % path.length) + path.length) % path.length
    } else {
        s_in.clamp(0.0, path.length)
    };
    let (mut lo, mut hi) = (0usize, path.cum.len() - 1);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if path.cum[mid] < s {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let span = path.cum[hi] - path.cum[lo];
    let same_curve = path.curve_index[lo] == path.curve_index[hi];
    let curve = &path.curves[if same_curve {
        path.curve_index[lo]
    } else {
        path.curve_index[hi]
    }];
    let t = if same_curve && span > 0.0 {
        path.ts[lo] + ((path.ts[hi] - path.ts[lo]) * (s - path.cum[lo])) / span
    } else {
        path.ts[hi]
    };
    let (x, y) = cubic_point(curve, t);
    // A straight segment with no handles has no derivative at its ends; take the samples'
    // direction.
    let (mut dx, mut dy) = cubic_derivative(curve, t);
    if hypot(dx, dy) < 1e-9 {
        dx = path.xs[hi] - path.xs[lo];
        dy = path.ys[hi] - path.ys[lo];
    }
    if hypot(dx, dy) < 1e-9 {
        dx = curve.p3.x - curve.p0.x;
        dy = curve.p3.y - curve.p0.y;
    }
    let norm = {
        let value = hypot(dx, dy);
        if value == 0.0 { 1.0 } else { value }
    };
    PathPoint {
        x,
        y,
        tx: dx / norm,
        ty: dy / norm,
        s,
    }
}

/// `textPathStartDistance(data, path)` (`sampling.ts:174`).
fn text_path_start_distance(data: &TextPathData, path: &SampledPath) -> Option<f64> {
    let start_segment = data.start_segment.value().copied().unwrap_or(0.0);
    if start_segment < 0.0 || start_segment >= path.curves.len() as f64 {
        return None;
    }
    let t = data.t_value.clamp(0.0, 1.0);
    for index in 1..path.cum.len() {
        if path.curve_index[index] as f64 != start_segment || path.ts[index] < t {
            continue;
        }
        let span = path.ts[index] - path.ts[index - 1];
        let f = if span > 0.0 {
            (t - path.ts[index - 1]) / span
        } else {
            0.0
        };
        return Some(path.cum[index - 1] + (path.cum[index] - path.cum[index - 1]) * f);
    }
    None
}

/// `textPathStartArc(data, path)` (`sampling.ts:205`).
pub fn text_path_start_arc(data: &TextPathData, path: &SampledPath) -> f64 {
    let start = data
        .start_segment
        .value()
        .copied()
        .and_then(|_| text_path_start_distance(data, path));
    (start.unwrap_or(data.t_value * path.length)).clamp(0.0, path.length)
}

/// `fitTextPathBoxToGlyphs(data, box0, glyphs)` (`fitting.ts:24`).
pub fn fit_text_path_box_to_glyphs(
    data: &TextPathData,
    box0: &Rect,
    glyphs: &[DerivedTextGlyph],
) -> Option<Rect> {
    if glyphs.is_empty() {
        return None;
    }
    let bw = box0.width;
    let bh = box0.height;
    if bw <= 0.0 || bw.is_nan() || bh <= 0.0 || bh.is_nan() {
        return None;
    }
    let reference = sample_text_path(data, box0)?;
    let cx0 = box0.x + bw / 2.0;
    let cy0 = box0.y + bh / 2.0;
    let (mut c, mut tx, mut ty) = (1.0f64, 0.0f64, 0.0f64);
    for _ in 0..8 {
        // Least-squares uniform-scale + translation over the current correspondence:
        // P = centre + c·(ref − centre) + t.
        let (mut saa, mut sab, mut sax, mut say, mut sbx, mut sby) =
            (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for glyph in glyphs {
            let mut best_d = f64::INFINITY;
            let (mut ai, mut aj) = (0.0f64, 0.0f64);
            for index in 0..reference.xs.len() {
                let px = cx0 + c * (reference.xs[index] - cx0) + tx;
                let py = cy0 + c * (reference.ys[index] - cy0) + ty;
                let d = (px - glyph.x).powi(2) + (py - glyph.y).powi(2);
                if d < best_d {
                    best_d = d;
                    ai = reference.xs[index] - cx0;
                    aj = reference.ys[index] - cy0;
                }
            }
            let bx = glyph.x - cx0;
            let by = glyph.y - cy0;
            saa += ai * ai + aj * aj;
            sab += ai * bx + aj * by;
            sax += ai;
            say += aj;
            sbx += bx;
            sby += by;
        }
        let n = glyphs.len() as f64;
        let a_bar_x = sax / n;
        let a_bar_y = say / n;
        let b_bar_x = sbx / n;
        let b_bar_y = sby / n;
        let var_a = saa - n * (a_bar_x * a_bar_x + a_bar_y * a_bar_y);
        let cov_ab = sab - n * (a_bar_x * b_bar_x + a_bar_y * b_bar_y);
        // Clamp before deriving translation so a degenerate fit cannot pair an unbounded scale's
        // tx/ty with the clamped scale and shift the box.
        let fitted_c = if var_a > 1e-6 { cov_ab / var_a } else { c };
        let new_c = fitted_c.clamp(0.5, 2.0);
        let new_tx = b_bar_x - new_c * a_bar_x;
        let new_ty = b_bar_y - new_c * a_bar_y;
        let converged =
            (new_c - c).abs() < 1e-4 && (new_tx - tx).abs() < 0.05 && (new_ty - ty).abs() < 0.05;
        c = new_c;
        tx = new_tx;
        ty = new_ty;
        if converged {
            break;
        }
    }
    Some(Rect {
        x: cx0 - (bw * c) / 2.0 + tx,
        y: cy0 - (bh * c) / 2.0 + ty,
        width: bw * c,
        height: bh * c,
    })
}

/// `selectionPath(node)` (`geometry/selection.ts:15`): the fitted box, the sampled curve and
/// where the lettering starts, or `None` when the path cannot be sampled.
pub fn selection_path(node: &SceneNode) -> Option<(Rect, SampledPath, f64)> {
    let data = node.text_path_data.value().and_then(Option::as_ref)?;
    let box0 = node.text_path_box.value().and_then(Option::as_ref)?;
    let glyphs = node.derived_text_glyphs.value().and_then(Option::as_ref);
    let box_ = glyphs
        .and_then(|glyphs| fit_text_path_box_to_glyphs(data, box0, glyphs))
        .unwrap_or_else(|| box0.clone());
    let sampled = sample_text_path(data, &box_)?;
    let start = text_path_start_arc(data, &sampled);
    Some((box_, sampled, start))
}

/// `selectionHandleRect(node)` (`geometry/selection.ts:25`): the box the resize and rotation
/// handles sit on, in the layer's own space. Text on a path has them around its lettering.
pub fn selection_handle_rect(node: &SceneNode) -> Rect {
    let side = |size: Option<&f64>| size.copied().unwrap_or(0.0);
    selection_path(node).map_or_else(
        || Rect {
            x: 0.0,
            y: 0.0,
            width: side(node.width.value()),
            height: side(node.height.value()),
        },
        |(rect, ..)| rect,
    )
}

#[cfg(test)]
mod tests {
    use super::{fit_text_path_box_to_glyphs, point_at_arc, sample_text_path, text_path_start_arc};
    use crate::types::{
        DerivedTextGlyph, Field, Rect, TextPathData, Vector, VectorNetwork, VectorSegment,
        VectorVertex,
    };

    fn straight_path_data() -> TextPathData {
        TextPathData {
            forward: true,
            network: VectorNetwork {
                vertices: vec![
                    VectorVertex {
                        corner_radius: Field::Absent,
                        handle_mirroring: Field::Absent,
                        stroke_cap: Field::Absent,
                        stroke_join: Field::Absent,
                        x: 20.0,
                        y: 90.0,
                    },
                    VectorVertex {
                        corner_radius: Field::Absent,
                        handle_mirroring: Field::Absent,
                        stroke_cap: Field::Absent,
                        stroke_join: Field::Absent,
                        x: 360.0,
                        y: 90.0,
                    },
                ],
                segments: vec![VectorSegment {
                    start: 0.0,
                    end: 1.0,
                    tangent_start: Vector { x: 0.0, y: 0.0 },
                    tangent_end: Vector { x: 0.0, y: 0.0 },
                }],
                regions: Vec::new(),
            },
            normalized_size: Vector { x: 400.0, y: 130.0 },
            start_segment: Field::Absent,
            t_value: 0.5,
        }
    }

    fn glyph(x: f64, y: f64) -> DerivedTextGlyph {
        DerivedTextGlyph {
            advance: Field::Absent,
            commands_blob: Vec::new(),
            emoji_code_points: Field::Absent,
            emoji_image_set: Field::Absent,
            first_character: Field::Absent,
            font_size: 44.0,
            rotation: Field::Absent,
            scale_x: Field::Absent,
            scale_y: Field::Absent,
            x,
            y,
        }
    }

    #[test]
    fn a_straight_path_samples_by_arc_length() {
        let data = straight_path_data();
        let box_ = Rect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 130.0,
        };
        let path = sample_text_path(&data, &box_).expect("a straight path samples");
        assert!((path.length - 340.0).abs() < 1e-6);
        assert!(!path.closed);
        let start = point_at_arc(&path, 0.0);
        assert!((start.x - 20.0).abs() < 1e-6);
        assert!((start.y - 90.0).abs() < 1e-6);
        assert!((start.tx - 1.0).abs() < 1e-9);
        let middle = point_at_arc(&path, 170.0);
        assert!((middle.x - 190.0).abs() < 1e-6);
        // With no start segment marked, the text starts `tValue` along the whole path.
        assert!((text_path_start_arc(&data, &path) - 170.0).abs() < 1e-9);
    }

    #[test]
    fn fitting_recovers_a_known_similarity() {
        let data = straight_path_data();
        let box0 = Rect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 130.0,
        };
        let reference = sample_text_path(&data, &box0).expect("a straight path samples");
        let (cx, cy) = (200.0, 65.0);
        let (scale, tx, ty) = (1.1, 5.0, -3.0);
        // The two ends sit on the path unambiguously, so the similarity is the exact solution.
        let glyphs: Vec<DerivedTextGlyph> = [0.0, reference.length]
            .into_iter()
            .map(|at| {
                let point = point_at_arc(&reference, at);
                glyph(
                    cx + scale * (point.x - cx) + tx,
                    cy + scale * (point.y - cy) + ty,
                )
            })
            .collect();
        let fitted = fit_text_path_box_to_glyphs(&data, &box0, &glyphs).expect("a fit");
        assert!((fitted.width - 440.0).abs() < 1e-3, "{fitted:?}");
        assert!((fitted.height - 143.0).abs() < 1e-3, "{fitted:?}");
        assert!((fitted.x + 15.0).abs() < 1e-3, "{fitted:?}");
        assert!((fitted.y + 9.5).abs() < 1e-3, "{fitted:?}");
    }
}
