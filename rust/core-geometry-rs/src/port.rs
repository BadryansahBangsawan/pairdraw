//! The Rust port of `packages/core/src/geometry/`: the exports that take plain values. Arguments
//! that cross as JSON are read with JS semantics (`port/v.rs`), so malformed input fails or
//! converts where the original does.

#![forbid(unsafe_code)]

mod v;

use ferrigura_jsmath::{hypot, node};
use js_value::JsObject;
use scene_graph::matrix::{Mat3, invert, map_point, multiply};
use serde_json::Value;

use crate::js;
use v::{
    R, V, arg, at, clamp, first_four, get, index, iterate, max, min, n, num, obj, out, s, sign,
};

const EPSILON: f64 = 1e-4;
const MIN_CROP_SIZE: f64 = 1.0;
const MIN_IMAGE_SCALE: f64 = 0.01;

/// Port of `panelNumber` (`packages/core/src/geometry/figma.ts:11`).
pub fn panel_number(value: f64) -> Result<f64, String> {
    Ok(js::math_round(value * 100.0) / 100.0 + 0.0)
}

fn entry(matrix: &[f64], i: usize) -> f64 {
    matrix.get(i).copied().unwrap_or(f64::NAN)
}

/// Port of `figmaRotation` (`packages/core/src/geometry/figma.ts:20`).
pub fn figma_rotation(matrix: Vec<f64>) -> Result<f64, String> {
    let degrees =
        (node::atan2(-entry(&matrix, 3), entry(&matrix, 0)) * 180.0) / std::f64::consts::PI;
    let rounded = js::math_round(degrees * 1e6) / 1e6;
    Ok(if (degrees - rounded).abs() < 1e-9 {
        rounded + 0.0
    } else {
        degrees
    })
}

/// Port of `hitTestGradientHandles` (`packages/core/src/geometry/gradient.ts:280`).
pub fn hit_test_gradient_handles(
    layout: serde_json::Value,
    screen: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let (layout, screen) = (arg(&layout)?, arg(&screen)?);
    let half = 12.0;
    let stop_hit = |stop: &V| -> R<Option<V>> {
        Ok(Some(obj(vec![
            ("kind", s("stop")),
            ("index", get(stop, "index")?),
        ])))
    };
    let mut i = num(&get(&layout, "stops")?, "length")? - 1.0;
    while i >= 0.0 {
        let stop = at(&get(&layout, "stops")?, i)?;
        let center = get(&stop, "center")?;
        if (num(&screen, "x")? - num(&center, "x")?).abs() <= half
            && (num(&screen, "y")? - num(&center, "y")?).abs() <= half
        {
            return stop_hit(&stop)?.map(|hit| out(&hit)).transpose();
        }
        i -= 1.0;
    }
    for dot in iterate(&get(&layout, "dots")?)? {
        let sx = num(&screen, "x")?;
        let p = get(&dot, "point")?;
        let px = num(&p, "x")?;
        let sy = num(&screen, "y")?;
        if hypot(sx - px, sy - num(&p, "y")?) <= 4.0 + 3.0 {
            let hit = obj(vec![
                ("kind", s("handle")),
                ("handle", get(&dot, "handle")?),
            ]);
            return out(&hit).map(Some);
        }
    }
    for stop in iterate(&get(&layout, "stops")?)? {
        let sx = num(&screen, "x")?;
        let a = get(&stop, "anchor")?;
        let ax = num(&a, "x")?;
        let sy = num(&screen, "y")?;
        if hypot(sx - ax, sy - num(&a, "y")?) <= half {
            return stop_hit(&stop)?.map(|hit| out(&hit)).transpose();
        }
    }
    Ok(None)
}

fn scaled(sx: f64, sy: f64) -> Mat3 {
    [
        sx,
        0.0,
        0.0 - sx * 0.0,
        0.0,
        sy,
        0.0 - sy * 0.0,
        0.0,
        0.0,
        1.0,
    ]
}

fn translated(dx: f64, dy: f64) -> Mat3 {
    [1.0, 0.0, dx, 0.0, 1.0, dy, 0.0, 0.0, 1.0]
}

fn to_matrix(t: &V) -> R<Mat3> {
    let f = |k: &str| num(t, k);
    Ok([
        f("m00")?,
        f("m01")?,
        f("m02")?,
        f("m10")?,
        f("m11")?,
        f("m12")?,
        0.0,
        0.0,
        1.0,
    ])
}

fn from_matrix(m: &Mat3) -> V {
    obj(vec![
        ("m00", n(m[0])),
        ("m01", n(m[1])),
        ("m02", n(m[2])),
        ("m10", n(m[3])),
        ("m11", n(m[4])),
        ("m12", n(m[5])),
    ])
}

fn layer_to_image(t: &V, width: f64, height: f64) -> R<Mat3> {
    Ok(multiply(&to_matrix(t)?, &scaled(1.0 / width, 1.0 / height)))
}

fn transform_for(to_image: &Mat3, width: f64, height: f64) -> V {
    from_matrix(&multiply(to_image, &scaled(width, height)))
}

/// Port of `imageTransformFromLocalMatrix` (`packages/core/src/geometry/image-crop.ts:67`).
pub fn image_transform_from_local_matrix(
    local: Vec<f64>,
    width: f64,
    height: f64,
    image_width: f64,
    image_height: f64,
) -> Result<Option<serde_json::Value>, String> {
    let local: Mat3 = std::array::from_fn(|i| entry(&local, i));
    let unit = multiply(
        &multiply(&scaled(1.0 / width, 1.0 / height), &local),
        &scaled(image_width, image_height),
    );
    invert(&unit).map(|m| out(&from_matrix(&m))).transpose()
}

type Quad = [(f64, f64); 4];

fn crop_quad(t: &V, width: f64, height: f64) -> R<Option<Quad>> {
    if width <= 0.0 || height <= 0.0 {
        return Ok(None);
    }
    let Some(to_layer) = invert(&layer_to_image(t, width, height)?) else {
        return Ok(None);
    };
    let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    Ok(Some(corners.map(|(x, y)| map_point(&to_layer, x, y))))
}

fn quad_value(quad: &Quad) -> V {
    V::Array(quad.iter().map(|&(x, y)| v::point(x, y)).collect())
}

/// Port of `imageCropQuad` (`packages/core/src/geometry/image-crop.ts:84`).
pub fn image_crop_quad(
    t: serde_json::Value,
    width: f64,
    height: f64,
) -> Result<Option<serde_json::Value>, String> {
    crop_quad(&arg(&t)?, width, height)?
        .map(|q| out(&quad_value(&q)))
        .transpose()
}

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rect {
    fn value(self) -> V {
        obj(vec![
            ("x", n(self.x)),
            ("y", n(self.y)),
            ("width", n(self.width)),
            ("height", n(self.height)),
        ])
    }
}

/// `computeBounds` over zero-size boxes at the quad's corners.
fn bounds_of(quad: &Quad) -> Rect {
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &(x, y) in quad {
        for (px, py) in [(x, y), (x + 0.0, y + 0.0)] {
            min_x = min(min_x, px);
            min_y = min(min_y, py);
            max_x = max(max_x, px);
            max_y = max(max_y, py);
        }
    }
    if min_x == f64::INFINITY {
        return Rect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
    }
    Rect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    }
}

fn axis_aligned_bounds(quad: &Quad) -> Option<Rect> {
    let [a, b, c, d] = *quad;
    let near = |p: f64, q: f64| (p - q).abs() < EPSILON;
    let upright = near(a.1, b.1) && near(d.1, c.1) && near(a.0, d.0) && near(b.0, c.0);
    let quarter = near(a.0, b.0) && near(d.0, c.0) && near(a.1, d.1) && near(b.1, c.1);
    (upright || quarter).then(|| bounds_of(quad))
}

fn covering(t: &V, width: f64, height: f64) -> R<Option<Rect>> {
    let Some(bounds) = crop_quad(t, width, height)?.and_then(|q| axis_aligned_bounds(&q)) else {
        return Ok(None);
    };
    let covers = bounds.x <= EPSILON
        && bounds.y <= EPSILON
        && bounds.x + bounds.width >= width - EPSILON
        && bounds.y + bounds.height >= height - EPSILON;
    Ok(covers.then_some(bounds))
}

/// Port of `coveringImageBounds` (`packages/core/src/geometry/image-crop.ts:117`).
pub fn covering_image_bounds(
    t: serde_json::Value,
    width: f64,
    height: f64,
) -> Result<Option<serde_json::Value>, String> {
    covering(&arg(&t)?, width, height)?
        .map(|b| out(&b.value()))
        .transpose()
}

/// Port of `croppedImageTransform` (`packages/core/src/geometry/image-crop.ts:134`).
pub fn cropped_image_transform(
    t: serde_json::Value,
    width: f64,
    height: f64,
    rect: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (t, rect) = (arg(&t)?, arg(&rect)?);
    let to_image = layer_to_image(&t, width, height)?;
    let moved = multiply(&to_image, &translated(num(&rect, "x")?, num(&rect, "y")?));
    out(&transform_for(
        &moved,
        num(&rect, "width")?,
        num(&rect, "height")?,
    ))
}

/// Port of `pannedImageTransform` (`packages/core/src/geometry/image-crop.ts:148`).
pub fn panned_image_transform(
    t: serde_json::Value,
    width: f64,
    height: f64,
    delta: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (t, delta) = (arg(&t)?, arg(&delta)?);
    if let V::Undefined | V::Null = delta {
        let kind = if matches!(delta, V::Undefined) {
            "undefined"
        } else {
            "null"
        };
        return Err(format!(
            "TypeError: Cannot destructure property 'x' of 'delta' as it is {kind}."
        ));
    }
    let (mut dx, mut dy) = v::xy(&delta)?;
    if let Some(b) = covering(&t, width, height)? {
        dx = clamp(dx, width - (b.x + b.width), -b.x);
        dy = clamp(dy, height - (b.y + b.height), -b.y);
    }
    let moved = multiply(&layer_to_image(&t, width, height)?, &translated(-dx, -dy));
    out(&transform_for(&moved, width, height))
}

fn min_cover_scale(bounds: Rect, anchor: (f64, f64), width: f64, height: f64) -> f64 {
    let mut scale = MIN_IMAGE_SCALE;
    let sides = [
        (anchor.0, bounds.x, 0.0),
        (anchor.0, bounds.x + bounds.width, width),
        (anchor.1, bounds.y, 0.0),
        (anchor.1, bounds.y + bounds.height, height),
    ];
    for (from, to, edge) in sides {
        let span = to - from;
        if span.abs() > EPSILON {
            scale = max(scale, (edge - from) / span);
        }
    }
    scale
}

/// `(corner + 2) % 4`.
fn opposite(corner: &V) -> R<f64> {
    let sum = match corner {
        V::Number(c) => c + 2.0,
        V::Bool(b) => f64::from(u8::from(*b)) + 2.0,
        V::Null => 2.0,
        V::Undefined => f64::NAN,
        other => {
            let mut text = js_value::ops::to_js_string(other)?;
            text.push(u16::from(b'2'));
            js_value::ops::string_to_number(&text)
        }
    };
    Ok(sum % 4.0)
}

/// Port of `scaledImageTransform` (`packages/core/src/geometry/image-crop.ts:194`).
pub fn scaled_image_transform(
    t: serde_json::Value,
    width: f64,
    height: f64,
    corner: serde_json::Value,
    pointer: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (t_value, corner, pointer) = (arg(&t)?, arg(&corner)?, arg(&pointer)?);
    let options = v::or_empty(arg(&options)?);
    let Some(quad) = crop_quad(&t_value, width, height)? else {
        return Ok(t);
    };
    let quad_js = quad_value(&quad);
    let dragged = index(&quad_js, &corner)?;
    let anchor = if v::truthy(&options, "fromCenter")? {
        ((quad[0].0 + quad[2].0) / 2.0, (quad[0].1 + quad[2].1) / 2.0)
    } else {
        v::xy(&at(&quad_js, opposite(&corner)?)?)?
    };
    let dx = num(&dragged, "x")? - anchor.0;
    let dy = num(&dragged, "y")? - anchor.1;
    let length = dx * dx + dy * dy;
    if length < EPSILON {
        return Ok(t);
    }
    let (px, py) = v::xy(&pointer)?;
    let mut scale = max(
        MIN_IMAGE_SCALE,
        ((px - anchor.0) * dx + (py - anchor.1) * dy) / length,
    );
    if let Some(bounds) = covering(&t_value, width, height)? {
        scale = max(scale, min_cover_scale(bounds, anchor, width, height));
    }
    let about = multiply(
        &multiply(
            &translated(anchor.0, anchor.1),
            &scaled(1.0 / scale, 1.0 / scale),
        ),
        &translated(-anchor.0, -anchor.1),
    );
    let moved = multiply(&layer_to_image(&t_value, width, height)?, &about);
    out(&transform_for(&moved, width, height))
}

fn handle_sides(handle: &str) -> Option<(f64, f64)> {
    Some(match handle {
        "nw" => (-1.0, -1.0),
        "n" => (0.0, -1.0),
        "ne" => (1.0, -1.0),
        "e" => (1.0, 0.0),
        "se" => (1.0, 1.0),
        "s" => (0.0, 1.0),
        "sw" => (-1.0, 1.0),
        "w" => (-1.0, 0.0),
        _ => return None,
    })
}

fn max_extent(anchor: f64, fraction: f64, low: f64, high: f64) -> f64 {
    let mut most = f64::INFINITY;
    if fraction > 0.0 {
        most = min(most, (anchor - low) / fraction);
    }
    if fraction < 1.0 {
        most = min(most, (high - anchor) / (1.0 - fraction));
    }
    max(MIN_CROP_SIZE, most)
}

/// Port of `resizedCropRect` (`packages/core/src/geometry/image-crop.ts:265`).
pub fn resized_crop_rect(
    handle: String,
    width: f64,
    height: f64,
    pointer: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let pointer = arg(&pointer)?;
    let options = v::or_empty(arg(&options)?);
    let (sx, sy) = handle_sides(&handle).ok_or(
        "TypeError: undefined is not iterable (cannot read property Symbol(Symbol.iterator))",
    )?;
    let fraction = |side: f64| -> R<f64> {
        if v::truthy(&options, "fromCenter")? || side == 0.0 {
            return Ok(0.5);
        }
        Ok(if side < 0.0 { 1.0 } else { 0.0 })
    };
    let (fx, fy) = (fraction(sx)?, fraction(sy)?);
    let (ax, ay) = (fx * width, fy * height);
    let extent = |side: f64, f: f64, anchor: f64, value: f64, size: f64| {
        if side == 0.0 {
            size
        } else {
            max(
                MIN_CROP_SIZE,
                (side * (value - anchor)) / (if side < 0.0 { f } else { 1.0 - f }),
            )
        }
    };
    let mut w = extent(sx, fx, ax, num(&pointer, "x")?, width);
    let mut h = extent(sy, fy, ay, num(&pointer, "y")?, height);
    if v::truthy(&options, "keepRatio")? && width > 0.0 && height > 0.0 {
        if sx != 0.0 && sy != 0.0 {
            let k = max(w / width, h / height);
            w = width * k;
            h = height * k;
        } else if sx != 0.0 {
            h = (w * height) / width;
        } else {
            w = (h * width) / height;
        }
    }
    let limit = get(&options, "limit")?;
    if js_value::ops::truthy(&limit) {
        let (lx, lw) = (num(&limit, "x")?, num(&limit, "width")?);
        let max_w = max_extent(ax, fx, lx, lx + lw);
        let (ly, lh) = (num(&limit, "y")?, num(&limit, "height")?);
        let max_h = max_extent(ay, fy, ly, ly + lh);
        if v::truthy(&options, "keepRatio")? {
            let k = min(min(1.0, max_w / w), max_h / h);
            w *= k;
            h *= k;
        } else {
            w = min(w, max_w);
            h = min(h, max_h);
        }
    }
    let rect = Rect {
        x: ax - fx * w,
        y: ay - fy * h,
        width: w,
        height: h,
    };
    out(&rect.value())
}

fn midpoint(a: &V, b: &V) -> R<V> {
    let (ax, bx) = (num(a, "x")?, num(b, "x")?);
    let (ay, by) = (num(a, "y")?, num(b, "y")?);
    Ok(v::point((ax + bx) / 2.0, (ay + by) / 2.0))
}

const HANDLES: [&str; 8] = ["nw", "ne", "se", "sw", "n", "e", "s", "w"];

fn crop_handles(frame: &V) -> R<Vec<(&'static str, V)>> {
    if !matches!(
        frame,
        V::Array(_) | V::String(_) | V::Bytes(_) | V::Buffer(_)
    ) {
        return Err("TypeError: frame is not iterable".into());
    }
    let [nw, ne, se, sw] = first_four(frame)?;
    let middles = [
        midpoint(&nw, &ne)?,
        midpoint(&ne, &se)?,
        midpoint(&se, &sw)?,
        midpoint(&sw, &nw)?,
    ];
    let points = [nw, ne, se, sw].into_iter().chain(middles);
    Ok(HANDLES.into_iter().zip(points).collect())
}

/// Port of `imageCropHandles` (`packages/core/src/geometry/image-crop.ts:354`).
pub fn image_crop_handles(frame: serde_json::Value) -> Result<serde_json::Value, String> {
    let handles = crop_handles(&arg(&frame)?)?;
    let items = handles
        .into_iter()
        .map(|(handle, point)| obj(vec![("handle", s(handle)), ("point", point)]));
    out(&V::Array(items.collect()))
}

fn contains(quad: &V, point: &V) -> R<bool> {
    let mut direction = 0.0;
    for i in 0..4 {
        let a = at(quad, f64::from(i))?;
        let b = at(quad, f64::from((i + 1) % 4))?;
        let (bx, ax) = (num(&b, "x")?, num(&a, "x")?);
        let py = num(point, "y")?;
        let ay = num(&a, "y")?;
        let by = num(&b, "y")?;
        let px = num(point, "x")?;
        let cross = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
        if cross.abs() < EPSILON {
            continue;
        }
        if direction == 0.0 {
            direction = sign(cross);
        } else if sign(cross) != direction {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Port of `quadContains` (`packages/core/src/geometry/image-crop.ts:379`).
pub fn quad_contains(quad: serde_json::Value, point: serde_json::Value) -> Result<bool, String> {
    contains(&arg(&quad)?, &arg(&point)?)
}

fn distance_to_segment(point: &V, a: &V, b: &V) -> R<f64> {
    let dx = num(b, "x")? - num(a, "x")?;
    let dy = num(b, "y")? - num(a, "y")?;
    let (px, py) = v::xy(point)?;
    let (ax, ay) = v::xy(a)?;
    let length = dx * dx + dy * dy;
    let along = if length > 0.0 {
        clamp(((px - ax) * dx + (py - ay) * dy) / length, 0.0, 1.0)
    } else {
        0.0
    };
    Ok(hypot(px - (ax + along * dx), py - (ay + along * dy)))
}

const EDGES: [(&str, f64, f64); 4] = [
    ("n", 0.0, 1.0),
    ("e", 1.0, 2.0),
    ("s", 2.0, 3.0),
    ("w", 3.0, 0.0),
];

/// Port of `hitTestImageCrop` (`packages/core/src/geometry/image-crop.ts:403`).
pub fn hit_test_image_crop(
    layout: serde_json::Value,
    point: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let (layout, point) = (arg(&layout)?, arg(&point)?);
    let near = |target: &V| -> R<bool> {
        let px = num(&point, "x")?;
        let tx = num(target, "x")?;
        let py = num(&point, "y")?;
        Ok(hypot(px - tx, py - num(target, "y")?) <= 8.0)
    };
    let crop = |handle: &str| obj(vec![("kind", s("crop")), ("handle", s(handle))]);
    if v::truthy(&layout, "croppable")? {
        for (handle, corner) in crop_handles(&get(&layout, "frame")?)?.into_iter().take(4) {
            if near(&corner)? {
                return out(&crop(handle)).map(Some);
            }
        }
    }
    for corner in 0..4 {
        if near(&at(&get(&layout, "image")?, f64::from(corner))?)? {
            let hit = obj(vec![("kind", s("scale")), ("corner", n(f64::from(corner)))]);
            return out(&hit).map(Some);
        }
    }
    if v::truthy(&layout, "croppable")? {
        for (handle, from, to) in EDGES {
            let a = at(&get(&layout, "frame")?, from)?;
            let b = at(&get(&layout, "frame")?, to)?;
            if distance_to_segment(&point, &a, &b)? <= 5.0 {
                return out(&crop(handle)).map(Some);
            }
        }
    }
    if contains(&get(&layout, "image")?, &point)? || contains(&get(&layout, "frame")?, &point)? {
        return out(&obj(vec![("kind", s("pan"))])).map(Some);
    }
    Ok(None)
}

/// Port of `imageCropHitDirection` (`packages/core/src/geometry/image-crop.ts:426`).
pub fn image_crop_hit_direction(
    layout: serde_json::Value,
    hit: serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let (layout, hit) = (arg(&layout)?, arg(&hit)?);
    let kind = get(&hit, "kind")?;
    let is = |name: &str| kind == s(name);
    if is("pan") {
        return Ok(None);
    }
    let quad = get(&layout, if is("crop") { "frame" } else { "image" })?;
    let center = midpoint(&at(&quad, 0.0)?, &at(&quad, 2.0)?)?;
    let target = if is("crop") {
        let wanted = get(&hit, "handle")?;
        let found = crop_handles(&quad)?
            .into_iter()
            .find(|(handle, _)| wanted == s(handle))
            .map_or(V::Undefined, |(_, point)| point);
        if js_value::ops::nullish(&found) {
            center.clone()
        } else {
            found
        }
    } else {
        index(&quad, &get(&hit, "corner")?)?
    };
    let (tx, cx) = (num(&target, "x")?, num(&center, "x")?);
    let (ty, cy) = (num(&target, "y")?, num(&center, "y")?);
    out(&v::point(tx - cx, ty - cy)).map(Some)
}

/// Port of `draggedLineEnds` (`packages/core/src/geometry/line-ends.ts:58`).
pub fn dragged_line_ends(
    ends: serde_json::Value,
    end: String,
    delta: serde_json::Value,
    modifiers: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (ends, delta) = (arg(&ends)?, arg(&delta)?);
    let modifiers = v::or_empty(arg(&modifiers)?);
    let moving = if end == "end" { 1.0 } else { 0.0 };
    let fixed = at(&ends, 1.0 - moving)?;
    let alt = v::truthy(&modifiers, "alt")?;
    let anchor = if alt {
        let (x0, x1) = (num(&at(&ends, 0.0)?, "x")?, num(&at(&ends, 1.0)?, "x")?);
        let (y0, y1) = (num(&at(&ends, 0.0)?, "y")?, num(&at(&ends, 1.0)?, "y")?);
        v::point((x0 + x1) / 2.0, (y0 + y1) / 2.0)
    } else {
        fixed.clone()
    };
    let moved = at(&ends, moving)?;
    let rx = num(&moved, "x")? + num(&delta, "x")? - num(&anchor, "x")?;
    let ry = num(&at(&ends, moving)?, "y")? + num(&delta, "y")? - num(&anchor, "y")?;
    let (mut rx, mut ry) = (rx, ry);
    if v::truthy(&modifiers, "shift")? {
        let step = std::f64::consts::PI / 4.0;
        let angle = js::math_round(node::atan2(ry, rx) / step) * step;
        let (cos, sin) = (ferrigura_jsmath::cos(angle), ferrigura_jsmath::sin(angle));
        let reach = rx * cos + ry * sin;
        (rx, ry) = (cos * reach, sin * reach);
    }
    let (anchor_x, anchor_y) = v::xy(&anchor)?;
    let dragged = v::point(anchor_x + rx, anchor_y + ry);
    let other = if alt {
        v::point(anchor_x - rx, anchor_y - ry)
    } else {
        fixed
    };
    let pair = if moving == 1.0 {
        vec![other, dragged]
    } else {
        vec![dragged, other]
    };
    out(&V::Array(pair))
}

/// Port of `viewportMatrix` (`packages/core/src/geometry/scene.ts:23`).
pub fn viewport_matrix(viewport: serde_json::Value) -> Result<serde_json::Value, String> {
    let viewport = arg(&viewport)?;
    let (pan_x, pan_y) = (num(&viewport, "panX")?, num(&viewport, "panY")?);
    let zoom = num(&viewport, "zoom")?;
    let m = multiply(&translated(pan_x, pan_y), &scaled(zoom, zoom));
    Ok(Value::Array(m.iter().map(|&x| js::number(x)).collect()))
}

/// Port of `hasTransformHandles` (`packages/core/src/geometry/transform-zones.ts:113`).
pub fn has_transform_handles(width: f64, height: f64) -> Result<bool, String> {
    Ok(width >= 10.0 || height >= 10.0)
}

#[derive(Clone, Copy, PartialEq)]
enum Edge {
    W,
    E,
    N,
    S,
}

struct Frame {
    width: f64,
    height: f64,
    x: f64,
    y: f64,
    small: bool,
}

impl Frame {
    fn outside(&self, edge: Edge) -> f64 {
        match edge {
            Edge::W => -self.x,
            Edge::E => self.x - self.width,
            Edge::N => -self.y,
            Edge::S => self.y - self.height,
        }
    }

    fn inner_reach(&self, edge: Edge) -> f64 {
        if self.small {
            return 0.0;
        }
        let side = if matches!(edge, Edge::W | Edge::E) {
            self.width
        } else {
            self.height
        };
        min(8.0, side * 0.1)
    }

    fn in_band(&self, edge: Edge) -> bool {
        let vertical = matches!(edge, Edge::W | Edge::E);
        let along = if vertical { self.y } else { self.x };
        let across = self.outside(edge);
        let limit = self.inner_reach(edge);
        let starts_beyond = if matches!(edge, Edge::E | Edge::S) {
            across >= 0.0
        } else {
            across > 0.0
        };
        across <= 7.5
            && (if limit == 0.0 {
                starts_beyond
            } else {
                -across < limit
            })
            && along >= 0.0
            && along <= (if vertical { self.height } else { self.width })
    }

    fn resizes_corner(&self, (_, cx, cy): Corner) -> bool {
        let (dx, dy) = (self.outside(cx), self.outside(cy));
        let distance = hypot(dx, dy);
        if self.small {
            return dx > 0.0 && dy > 0.0 && distance <= 7.5;
        }
        distance <= 7.5
            || (self.in_band(cx) && dy.abs() <= 7.5)
            || (self.in_band(cy) && dx.abs() <= 7.5)
    }

    fn rotated_corner(&self) -> Option<&'static str> {
        if [Edge::W, Edge::E, Edge::N, Edge::S]
            .iter()
            .all(|&e| self.outside(e) <= 0.0)
        {
            return None;
        }
        let distance = |(_, cx, cy): Corner| hypot(self.outside(cx), self.outside(cy));
        // es-toolkit `minBy`: the first NaN wins, else the first smallest.
        let mut nearest = CORNERS[0];
        let mut least = f64::INFINITY;
        for corner in CORNERS {
            let d = distance(corner);
            if d.is_nan() {
                nearest = corner;
                break;
            }
            if d < least {
                least = d;
                nearest = corner;
            }
        }
        (distance(nearest) <= 16.0).then_some(nearest.0)
    }
}

type Corner = (&'static str, Edge, Edge);

const CORNERS: [Corner; 4] = [
    ("nw", Edge::W, Edge::N),
    ("ne", Edge::E, Edge::N),
    ("se", Edge::E, Edge::S),
    ("sw", Edge::W, Edge::S),
];

/// The layer's size on screen and the point's offset in it, read in the original's order.
fn screen_frame(point: &V, rect: &V, zoom: f64, handles: bool) -> R<Option<(f64, f64, f64, f64)>> {
    let width = num(rect, "width")? * zoom;
    let height = num(rect, "height")? * zoom;
    if has_transform_handles(width, height)? != handles {
        return Ok(None);
    }
    let x = (num(point, "x")? - num(rect, "x")?) * zoom;
    let y = (num(point, "y")? - num(rect, "y")?) * zoom;
    Ok(Some((width, height, x, y)))
}

/// Port of `transformZoneAt` (`packages/core/src/geometry/transform-zones.ts:121`).
pub fn transform_zone_at(
    point: serde_json::Value,
    rect: serde_json::Value,
    zoom: f64,
) -> Result<Option<serde_json::Value>, String> {
    let Some((width, height, x, y)) = screen_frame(&arg(&point)?, &arg(&rect)?, zoom, true)? else {
        return Ok(None);
    };
    let frame = Frame {
        width,
        height,
        x,
        y,
        small: width < 24.0 || height < 24.0,
    };
    let resize = |handle: &str| obj(vec![("kind", s("resize")), ("handle", s(handle))]);
    if let Some(corner) = CORNERS.into_iter().find(|&c| frame.resizes_corner(c)) {
        return out(&resize(corner.0)).map(Some);
    }
    let edges = [
        (Edge::W, "w"),
        (Edge::E, "e"),
        (Edge::N, "n"),
        (Edge::S, "s"),
    ];
    if let Some((_, name)) = edges.into_iter().find(|&(e, _)| frame.in_band(e)) {
        return out(&resize(name)).map(Some);
    }
    frame
        .rotated_corner()
        .map(|corner| out(&obj(vec![("kind", s("rotate")), ("corner", s(corner))])))
        .transpose()
}

/// Port of `pressesTinyLayer` (`packages/core/src/geometry/transform-zones.ts:148`).
pub fn presses_tiny_layer(
    point: serde_json::Value,
    rect: serde_json::Value,
    zoom: f64,
) -> Result<bool, String> {
    let Some((width, height, x, y)) = screen_frame(&arg(&point)?, &arg(&rect)?, zoom, false)?
    else {
        return Ok(false);
    };
    let across = |offset: f64, side: f64| (offset - side / 2.0).abs() <= max(8.0, side / 2.0);
    let within = |offset: f64, side: f64| offset >= 0.0 && offset <= side;
    Ok((across(x, width) && within(y, height)) || (within(x, width) && across(y, height)))
}

/// The fields of a `GradientTransform`, as arithmetic converts them.
fn gradient_fields(t: &V) -> R<sg_gradient::GradientTransform> {
    let mut out = [0.0; 6];
    for (slot, key) in out.iter_mut().zip(sg_gradient::KEYS) {
        *slot = num(t, key)?;
    }
    Ok(out)
}

fn gradient_value(t: &sg_gradient::GradientTransform) -> V {
    V::Object(
        sg_gradient::KEYS
            .iter()
            .zip(t)
            .map(|(k, x)| (*k, n(*x)))
            .collect(),
    )
}

/// `x + value` as JS `+` runs it: a value whose primitive is a string concatenates.
fn plus(x: f64, value: &V) -> R<f64> {
    match value {
        V::Undefined | V::Null | V::Bool(_) | V::Number(_) | V::BigInt(_) => {
            Ok(x + js_value::ops::to_number(value)?)
        }
        _ => {
            let mut text = js_value::units(&js::number_to_string(x));
            text.extend(js_value::ops::to_js_string(value)?);
            Ok(js_value::ops::string_to_number(&text))
        }
    }
}

/// `point` in gradient.ts: a point of gradient space in a `width` x `height` layer.
fn layer_point(
    to_layer: sg_gradient::GradientTransform,
    w: f64,
    h: f64,
    x: f64,
    y: f64,
) -> (f64, f64) {
    let (ux, uy) = sg_gradient::apply_gradient_transform(to_layer, (x, y));
    (ux * w, uy * h)
}

/// `gradientHandles`: start, end, center and the optional second axis.
type Handles = ((f64, f64), (f64, f64), (f64, f64), Option<(f64, f64)>);

fn handles_of(ty: &V, t: &V, w: f64, h: f64) -> R<Handles> {
    let to_layer = sg_gradient::invert_gradient_transform(gradient_fields(t)?);
    if js_value::ops::strict_equals(ty, &s("GRADIENT_LINEAR")) {
        let start = layer_point(to_layer, w, h, 0.0, 0.5);
        let end = layer_point(to_layer, w, h, 1.0, 0.5);
        let center = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
        return Ok((start, end, center, None));
    }
    let center = layer_point(to_layer, w, h, 0.5, 0.5);
    let end = layer_point(to_layer, w, h, 1.0, 0.5);
    Ok((
        center,
        end,
        center,
        Some(layer_point(to_layer, w, h, 0.5, 1.0)),
    ))
}

fn pt(p: (f64, f64)) -> V {
    obj(vec![("x", n(p.0)), ("y", n(p.1))])
}

/// Port of `gradientHandles` (`packages/core/src/geometry/gradient.ts:36`).
pub fn gradient_handles(
    r#type: serde_json::Value,
    t: serde_json::Value,
    width: f64,
    height: f64,
) -> Result<serde_json::Value, String> {
    let (start, end, center, radius_y) = handles_of(&arg(&r#type)?, &arg(&t)?, width, height)?;
    let mut fields = vec![
        ("start", pt(start)),
        ("end", pt(end)),
        ("center", pt(center)),
    ];
    if let Some(r) = radius_y {
        fields.push(("radiusY", pt(r)));
    }
    out(&obj(fields))
}

fn stop_point(ty: &V, t: &V, w: f64, h: f64, position: f64) -> R<(f64, f64)> {
    if js_value::ops::strict_equals(ty, &s("GRADIENT_ANGULAR")) {
        let angle = position * 2.0 * std::f64::consts::PI;
        let to_layer = sg_gradient::invert_gradient_transform(gradient_fields(t)?);
        let (x, y) = (0.5 + 0.5 * node::cos(angle), 0.5 + 0.5 * node::sin(angle));
        return Ok(layer_point(to_layer, w, h, x, y));
    }
    let (start, end, _, _) = handles_of(ty, t, w, h)?;
    Ok((
        start.0 + (end.0 - start.0) * position,
        start.1 + (end.1 - start.1) * position,
    ))
}

/// Port of `gradientStopPoint` (`packages/core/src/geometry/gradient.ts:58`).
pub fn gradient_stop_point(
    r#type: serde_json::Value,
    t: serde_json::Value,
    width: f64,
    height: f64,
    position: f64,
) -> Result<serde_json::Value, String> {
    out(&pt(stop_point(
        &arg(&r#type)?,
        &arg(&t)?,
        width,
        height,
        position,
    )?))
}

/// Port of `gradientStopPosition` (`packages/core/src/geometry/gradient.ts:80`).
pub fn gradient_stop_position(
    r#type: serde_json::Value,
    t: serde_json::Value,
    width: f64,
    height: f64,
    local: serde_json::Value,
) -> Result<f64, String> {
    let (ty, t, local) = (arg(&r#type)?, arg(&t)?, arg(&local)?);
    if js_value::ops::strict_equals(&ty, &s("GRADIENT_ANGULAR")) {
        if width <= 0.0 || height <= 0.0 {
            return Ok(0.0);
        }
        let (x, y) = (num(&local, "x")? / width, num(&local, "y")? / height);
        let gx = plus(num(&t, "m00")? * x + num(&t, "m01")? * y, &get(&t, "m02")?)?;
        let gy = plus(num(&t, "m10")? * x + num(&t, "m11")? * y, &get(&t, "m12")?)?;
        let turn = node::atan2(gy - 0.5, gx - 0.5) / (2.0 * std::f64::consts::PI);
        return Ok(if turn < 0.0 { turn + 1.0 } else { turn });
    }
    let (start, end, _, _) = handles_of(&ty, &t, width, height)?;
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let length = dx * dx + dy * dy;
    if length < 1e-12 {
        return Ok(0.0);
    }
    let along = ((num(&local, "x")? - start.0) * dx + (num(&local, "y")? - start.1) * dy) / length;
    Ok(min(1.0, max(0.0, along)))
}

fn snap_direction(origin: (f64, f64), position: (f64, f64), snap: bool) -> (f64, f64) {
    if !snap {
        return position;
    }
    let step = std::f64::consts::PI / 12.0;
    let (dx, dy) = (position.0 - origin.0, position.1 - origin.1);
    let angle = js::math_round(node::atan2(dy, dx) / step) * step;
    let length = hypot(dx, dy);
    (
        origin.0 + node::cos(angle) * length,
        origin.1 + node::sin(angle) * length,
    )
}

/// `{ ...value }`: the own enumerable properties a spread copies.
fn spread(value: &V) -> JsObject {
    let indexed = |items: Vec<V>| -> JsObject {
        let mut object = JsObject::new();
        for (i, item) in items.into_iter().enumerate() {
            object.insert(i.to_string().as_str(), item);
        }
        object
    };
    match value {
        V::Object(o) => o.clone(),
        V::Array(items) => indexed(items.clone()),
        V::String(units) => indexed(units.iter().map(|u| V::String(vec![*u])).collect()),
        V::Bytes(b) | V::Buffer(b) => indexed(b.iter().map(|x| n(f64::from(*x))).collect()),
        _ => JsObject::new(),
    }
}

/// Port of `moveGradientHandle` (`packages/core/src/geometry/gradient.ts:119`).
pub fn move_gradient_handle(
    r#type: serde_json::Value,
    original: serde_json::Value,
    width: f64,
    height: f64,
    handle: String,
    position: serde_json::Value,
    snap: Option<bool>,
) -> Result<serde_json::Value, String> {
    let snap = snap.unwrap_or(false);
    if width <= 0.0 || height <= 0.0 {
        return Ok(original);
    }
    let (ty, t, position) = (arg(&r#type)?, arg(&original)?, arg(&position)?);
    let (start, end, center, radius_y) = handles_of(&ty, &t, width, height)?;
    let p = || -> R<(f64, f64)> { Ok((num(&position, "x")?, num(&position, "y")?)) };
    let unit = |q: (f64, f64)| (q.0 / width, q.1 / height);
    if handle == "center" {
        let mut moved = spread(&t);
        let p = p()?;
        let (dx, dy) = ((p.0 - center.0) / width, (p.1 - center.1) / height);
        let m02 = num(&t, "m02")? - (num(&t, "m00")? * dx + num(&t, "m01")? * dy);
        moved.insert("m02", n(m02));
        let m12 = num(&t, "m12")? - (num(&t, "m10")? * dx + num(&t, "m11")? * dy);
        moved.insert("m12", n(m12));
        return out(&V::Object(moved));
    }
    if js_value::ops::strict_equals(&ty, &s("GRADIENT_LINEAR")) {
        let a = if handle == "start" {
            snap_direction(end, p()?, snap)
        } else {
            start
        };
        let b = if handle == "end" {
            snap_direction(start, p()?, snap)
        } else {
            end
        };
        if hypot(a.0 - b.0, a.1 - b.1) < 0.001 {
            return Ok(original);
        }
        let to_layer = sg_gradient::invert_gradient_transform(gradient_fields(&t)?);
        let along = hypot(to_layer[0] * width, to_layer[3] * height);
        let across = hypot(to_layer[1] * width, to_layer[4] * height);
        let ratio = if along > 1e-9 {
            across / along
        } else {
            height / width
        };
        let m =
            sg_gradient::linear_gradient_transform(unit(a), unit(b), width, height, Some(ratio));
        return out(&gradient_value(&m));
    }
    let mut radius_x = end;
    let mut radius_y = radius_y.unwrap_or(center);
    if handle == "radius-x" || handle == "end" {
        radius_x = snap_direction(center, p()?, snap);
        let angle = node::atan2(radius_x.1 - center.1, radius_x.0 - center.0)
            - node::atan2(end.1 - center.1, end.0 - center.0);
        let (dx, dy) = (radius_y.0 - center.0, radius_y.1 - center.1);
        radius_y = (
            center.0 + dx * node::cos(angle) - dy * node::sin(angle),
            center.1 + dx * node::sin(angle) + dy * node::cos(angle),
        );
    } else if handle == "radius-y" {
        radius_y = snap_direction(center, p()?, snap);
    }
    let (ax, ay) = (radius_x.0 - center.0, radius_x.1 - center.1);
    let (bx, by) = (radius_y.0 - center.0, radius_y.1 - center.1);
    if (ax * by - ay * bx).abs() < 1e-6 {
        return Ok(original);
    }
    let m =
        sg_gradient::elliptical_gradient_transform(unit(center), unit(radius_x), unit(radius_y));
    out(&gradient_value(&m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn panel_number_reads_two_decimals_without_negative_zero() {
        assert_eq!(panel_number(33.333), Ok(33.33));
        assert_eq!(panel_number(-0.001).map(f64::is_sign_negative), Ok(false));
    }

    #[test]
    fn zones_resize_at_corners_and_rotate_outside() {
        let rect = json!({ "x": 0, "y": 0, "width": 100, "height": 100 });
        let corner = transform_zone_at(json!({ "x": 0, "y": 0 }), rect.clone(), 1.0);
        assert_eq!(
            corner,
            Ok(Some(json!({ "kind": "resize", "handle": "nw" })))
        );
        let outside = transform_zone_at(json!({ "x": -10, "y": -10 }), rect, 1.0);
        assert_eq!(
            outside,
            Ok(Some(json!({ "kind": "rotate", "corner": "nw" })))
        );
    }

    #[test]
    fn crop_resize_keeps_the_opposite_corner() {
        let rect = resized_crop_rect(
            "se".into(),
            10.0,
            10.0,
            json!({ "x": 5, "y": 4 }),
            json!({}),
        );
        assert_eq!(rect, Ok(json!({ "x": 0, "y": 0, "width": 5, "height": 4 })));
        assert!(resized_crop_rect("x".into(), 1.0, 1.0, json!({}), json!({})).is_err());
    }

    #[test]
    fn gradient_handles_follow_the_transform() {
        let identity = json!({ "m00": 1, "m01": 0, "m02": 0, "m10": 0, "m11": 1, "m12": 0 });
        let handles = gradient_handles(json!("GRADIENT_LINEAR"), identity.clone(), 200.0, 140.0);
        let expected = json!({
            "start": { "x": 0, "y": 70 },
            "end": { "x": 200, "y": 70 },
            "center": { "x": 100, "y": 70 }
        });
        assert_eq!(handles, Ok(expected));
        let local = json!({ "x": 100, "y": 130 });
        let turn = gradient_stop_position(json!("GRADIENT_ANGULAR"), identity, 200.0, 140.0, local);
        assert_eq!(turn, Ok(0.25));
    }
}
