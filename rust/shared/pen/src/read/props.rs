//! `applyPenProperties` (`packages/pen/src/nodes.ts`) and the field mappers it calls: paints and
//! strokes (`paints.ts`), effects (`effects.ts`), corners, padding and sizing (`layout.ts`), text
//! (`text.ts`), arcs (`geometry.ts`) and plugin data (`plugin-data.ts`). The layer is a plain
//! object here, as in the TS reader, and the caller stores it on the graph.

use ferrigura_jsmath::node::{cos, sin};
use js_value::JsValue;

use super::js::{
    array_at, get, given, js_string, n, number_at, number_of_text, obj, s, set, stringify, text,
    text_at,
};
use super::vars::{
    VarContext, is_var_ref, resolve_boolean, resolve_color, resolve_number, resolve_string,
    theme_of,
};
use super::{Build, Placement};

/// `bindIfVar(node, field, value, ctx)`.
pub fn bind_if_var(node: &mut JsValue, field: &str, value: Option<&JsValue>, ctx: &VarContext) {
    let Some(value) = value.filter(|v| is_var_ref(v)) else {
        return;
    };
    let name = js_string(value);
    let Some(id) = ctx.variable_id(&name[1..]) else {
        return;
    };
    let mut bound = get(node, "boundVariables").cloned().unwrap_or(obj(vec![]));
    set(&mut bound, field, s(id));
    set(node, "boundVariables", bound);
}

fn blend_mode(value: Option<&JsValue>) -> JsValue {
    let name = value.and_then(text);
    let mapped = match name.as_deref() {
        Some("normal") => "NORMAL",
        Some("darken") => "DARKEN",
        Some("multiply") => "MULTIPLY",
        Some("colorBurn") => "COLOR_BURN",
        Some("light") => "LIGHTEN",
        Some("screen") => "SCREEN",
        Some("colorDodge") => "COLOR_DODGE",
        Some("overlay") => "OVERLAY",
        Some("softLight") => "SOFT_LIGHT",
        Some("hardLight") => "HARD_LIGHT",
        Some("difference") => "DIFFERENCE",
        Some("exclusion") => "EXCLUSION",
        Some("hue") => "HUE",
        Some("saturation") => "SATURATION",
        Some("color") => "COLOR",
        Some("luminosity") => "LUMINOSITY",
        _ => return JsValue::Undefined,
    };
    s(mapped)
}

fn matrix(m: [f64; 6]) -> JsValue {
    obj(vec![
        ("m00", n(m[0])),
        ("m01", n(m[1])),
        ("m02", n(m[2])),
        ("m10", n(m[3])),
        ("m11", n(m[4])),
        ("m12", n(m[5])),
    ])
}

/// `paint.center?.x ?? 0.5` as the arithmetic after it reads it: a string concatenates and the
/// transform comes out NaN.
fn center_coordinate(value: Option<&JsValue>) -> f64 {
    match value {
        None => 0.5,
        Some(JsValue::Number(x)) => *x,
        Some(JsValue::Bool(b)) => f64::from(u8::from(*b)),
        Some(_) => f64::NAN,
    }
}

fn gradient_transform(paint: &JsValue, type_: &str, ctx: &mut VarContext) -> JsValue {
    let center_value = get(paint, "center");
    let cx = center_coordinate(center_value.and_then(|c| given(c, "x")));
    let cy = center_coordinate(center_value.and_then(|c| given(c, "y")));
    let size = get(paint, "size");
    let width = resolve_number(size.and_then(|v| get(v, "width")), ctx, 1.0);
    let height = resolve_number(size.and_then(|v| get(v, "height")), ctx, 1.0);
    let angle = (resolve_number(get(paint, "rotation"), ctx, 0.0) * std::f64::consts::PI) / 180.0;
    let up = (-sin(angle), -cos(angle));
    let right = (cos(angle), -sin(angle));
    let along = |d: (f64, f64), length: f64| (cx + d.0 * length, cy + d.1 * length);
    let m = if type_ == "GRADIENT_LINEAR" {
        sg_gradient::linear_gradient_transform_from_axes(
            along(up, -height / 2.0),
            along(up, height / 2.0),
            (right.0 * height, right.1 * height),
        )
    } else if type_ == "GRADIENT_ANGULAR" {
        sg_gradient::elliptical_gradient_transform(
            (cx, cy),
            along(up, height / 2.0),
            along(right, width / 2.0),
        )
    } else {
        sg_gradient::elliptical_gradient_transform(
            (cx, cy),
            along(right, width / 2.0),
            (cx - up.0 * (height / 2.0), cy - up.1 * (height / 2.0)),
        )
    };
    matrix(m)
}

/// One paint, or `None` for one this reader draws nothing for.
/// Where image paints find their images: the read's store and `graph.images`.
pub struct Images<'a> {
    pub store: &'a mut crate::images::ImageStore,
    pub graph: &'a mut scene_graph::scene::images::Images,
}

fn convert_paint(
    paint: &JsValue,
    index: usize,
    field: &str,
    ctx: &mut VarContext,
    node: Option<&mut JsValue>,
    images: &mut Images<'_>,
) -> Result<Option<JsValue>, String> {
    let kind = text_at(paint, "type");
    if matches!(paint, JsValue::String(_)) || kind.as_deref() == Some("color") {
        let is_text = matches!(paint, JsValue::String(_));
        let raw = if is_text {
            Some(paint)
        } else {
            get(paint, "color")
        };
        let Some(raw) = raw.filter(|r| matches!(r, JsValue::String(_))) else {
            return Ok(None);
        };
        let color = resolve_color(&js_string(raw), ctx);
        if let Some(node) = node {
            bind_if_var(node, &format!("{field}/{index}/color"), Some(raw), ctx);
        }
        let opacity = get(&color, "a").cloned().unwrap_or(n(1.0));
        let visible = is_text || resolve_boolean(get(paint, "enabled"), ctx, true);
        return Ok(Some(obj(vec![
            ("type", s("SOLID")),
            ("color", color),
            ("opacity", opacity),
            ("visible", JsValue::Bool(visible)),
            (
                "blendMode",
                if is_text {
                    JsValue::Undefined
                } else {
                    blend_mode(get(paint, "blendMode"))
                },
            ),
        ])));
    }
    match kind.as_deref() {
        Some("gradient") => {
            let type_ = match text_at(paint, "gradientType")
                .as_deref()
                .unwrap_or("linear")
            {
                "radial" => "GRADIENT_RADIAL",
                "angular" => "GRADIENT_ANGULAR",
                "diamond" => "GRADIENT_DIAMOND",
                _ => "GRADIENT_LINEAR",
            };
            let opacity = resolve_number(get(paint, "opacity"), ctx, 1.0);
            let visible = resolve_boolean(get(paint, "enabled"), ctx, true);
            let blend = blend_mode(get(paint, "blendMode"));
            let mut stops = Vec::new();
            for stop in array_at(paint, "colors").unwrap_or(&[]) {
                let color_text = text_at(stop, "color").unwrap_or_default();
                let color = resolve_color(&color_text, ctx);
                let position = resolve_number(get(stop, "position"), ctx, 0.0);
                stops.push(obj(vec![("color", color), ("position", n(position))]));
            }
            let transform = gradient_transform(paint, type_, ctx);
            Ok(Some(obj(vec![
                ("type", s(type_)),
                ("color", super::js::color(0.0, 0.0, 0.0, 0.0)),
                ("opacity", n(opacity)),
                ("visible", JsValue::Bool(visible)),
                ("blendMode", blend),
                ("gradientStops", JsValue::Array(stops)),
                ("gradientTransform", transform),
            ])))
        }
        Some("image") => Ok(convert_image_paint(paint, ctx, node.as_deref(), images)),
        // Shaders come only from `shaders`, which the driver never passes.
        Some("shader") => Ok(None),
        Some("mesh_gradient") => Ok(convert_mesh_paint(paint, ctx)),
        _ => Ok(None),
    }
}

/// pen.dev's affine `[a, b, c, d, tx, ty]`, inverted (`invertAffine`), as `[m00, m01, m02, m10,
/// m11, m12]`.
fn invert_affine([a, b, c, d, tx, ty]: [f64; 6]) -> Option<[f64; 6]> {
    let det = a * d - b * c;
    if det.abs() < 1e-12 {
        return None;
    }
    Some([
        d / det,
        -c / det,
        (c * ty - d * tx) / det,
        -b / det,
        a / det,
        (b * tx - a * ty) / det,
    ])
}

fn compose(o: [f64; 6], i: [f64; 6]) -> [f64; 6] {
    [
        o[0] * i[0] + o[1] * i[3],
        o[0] * i[1] + o[1] * i[4],
        o[0] * i[2] + o[1] * i[5] + o[2],
        o[3] * i[0] + o[4] * i[3],
        o[3] * i[1] + o[4] * i[4],
        o[3] * i[2] + o[4] * i[5] + o[5],
    ]
}

/// `coverImageTransform(width, height, imageWidth, imageHeight)`.
fn cover_image_transform(width: f64, height: f64, image_width: f64, image_height: f64) -> [f64; 6] {
    let scale = js_max(width / image_width, height / image_height);
    let m00 = width / scale / image_width;
    let m11 = height / scale / image_height;
    [m00, 0.0, (1.0 - m00) / 2.0, 0.0, m11, (1.0 - m11) / 2.0]
}

/// `convertImagePaint(paint, ctx, node, images)` with `imagePaint` and its `placement`.
fn convert_image_paint(
    paint: &JsValue,
    ctx: &mut VarContext,
    node: Option<&JsValue>,
    images: &mut Images<'_>,
) -> Option<JsValue> {
    let url = get(paint, "url").filter(|u| js_value::ops::truthy(u))?;
    let image = images.store.get(images.graph, &js_string(url))?;
    let box_size = |key: &str| node.and_then(|n| number_at(n, key)).unwrap_or(0.0);
    let (width, height) = (box_size("width"), box_size("height"));
    let mode = text_at(paint, "mode").unwrap_or_else(|| "cover".into());
    let transform = array_at(paint, "transform").map(|items| {
        let mut out = [0.0; 6];
        for (slot, item) in out.iter_mut().zip(items) {
            // Arithmetic converts a null entry to 0 and anything else as `Number()` does.
            *slot = js_value::ops::to_number(item).unwrap_or(f64::NAN);
        }
        out
    });
    let crop = transform.and_then(invert_affine);
    let (scale_mode, image_transform) = match crop {
        None if mode == "stretch" => ("CROP", Some([1.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
        None => (if mode == "contain" { "FIT" } else { "FILL" }, None),
        Some(crop) => match image.size {
            Some((iw, ih)) if mode != "stretch" => {
                let crop_width = iw * crop[0].hypot(crop[3]);
                let crop_height = ih * crop[1].hypot(crop[4]);
                let covered = cover_image_transform(width, height, crop_width, crop_height);
                ("CROP", Some(compose(crop, covered)))
            }
            _ => ("CROP", Some(crop)),
        },
    };
    let opacity = resolve_number(get(paint, "opacity"), ctx, 1.0);
    let visible = resolve_boolean(get(paint, "enabled"), ctx, true);
    let mut entries = vec![
        ("type", s("IMAGE")),
        ("color", super::js::black()),
        ("opacity", n(opacity)),
        ("visible", JsValue::Bool(visible)),
        ("imageHash", image.hash.clone()),
        ("imageScaleMode", s(scale_mode)),
    ];
    if let Some(m) = image_transform {
        entries.push(("imageTransform", matrix(m)));
    }
    entries.push(("blendMode", blend_mode(get(paint, "blendMode"))));
    Some(obj(entries))
}

/// `imagePaint(paint, image, box, opacity)` (`images.ts:107`).
pub fn image_paint_direct(
    paint: &JsValue,
    image: &crate::images::PenImage,
    width: f64,
    height: f64,
    opacity: f64,
) -> JsValue {
    let mode = text_at(paint, "mode").unwrap_or_else(|| "cover".into());
    let transform = array_at(paint, "transform").and_then(|items| {
        if items.len() < 6 {
            return None;
        }
        let mut out = [0.0; 6];
        for (slot, item) in out.iter_mut().zip(items) {
            *slot = js_value::ops::to_number(item).unwrap_or(f64::NAN);
        }
        Some(out)
    });
    let crop = transform.and_then(invert_affine);
    let (scale_mode, image_transform) = match crop {
        None if mode == "stretch" => ("CROP", Some([1.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
        None => (if mode == "contain" { "FIT" } else { "FILL" }, None),
        Some(crop) => match image.size {
            Some((iw, ih)) if mode != "stretch" => {
                let crop_width = iw * crop[0].hypot(crop[3]);
                let crop_height = ih * crop[1].hypot(crop[4]);
                let covered = cover_image_transform(width, height, crop_width, crop_height);
                ("CROP", Some(compose(crop, covered)))
            }
            _ => ("CROP", Some(crop)),
        },
    };
    let mut entries = vec![
        ("type", s("IMAGE")),
        ("color", super::js::black()),
        ("opacity", n(opacity)),
        ("visible", JsValue::Bool(true)),
        ("imageHash", image.hash.clone()),
        ("imageScaleMode", s(scale_mode)),
    ];
    if let Some(m) = image_transform {
        entries.push(("imageTransform", matrix(m)));
    }
    obj(entries)
}

/// `convertMeshPaint(raw, ctx)`.
fn convert_mesh_paint(raw: &JsValue, ctx: &mut VarContext) -> Option<JsValue> {
    let parsed = valibot::safe_parse(&crate::schema::mesh_paint(), raw.clone());
    if parsed.issues.is_some() {
        return None;
    }
    let paint = parsed.output;
    let columns = js_max(
        1.0,
        resolve_number(get(&paint, "columns"), ctx, 1.0).floor(),
    );
    let rows = js_max(1.0, resolve_number(get(&paint, "rows"), ctx, 1.0).floor());
    let colors = array_at(&paint, "colors").unwrap_or(&[]);
    let positions = array_at(&paint, "points").unwrap_or(&[]);
    let points = mesh_points(colors, positions, ctx)?;
    let count = |c: f64, r: f64| (c + 1.0) * (r + 1.0);
    let length = points.len() as f64;
    let (mut mesh_columns, mut mesh_rows) = (columns, rows);
    if length != count(mesh_columns, mesh_rows) {
        if columns > 1.0 && rows > 1.0 && length == columns * rows {
            mesh_columns = columns - 1.0;
            mesh_rows = rows - 1.0;
        } else {
            return None;
        }
    }
    let opacity = resolve_number(get(&paint, "opacity"), ctx, 1.0);
    let visible = resolve_boolean(get(&paint, "enabled"), ctx, true);
    let is_mesh = mesh_columns != 0.0
        && mesh_rows != 0.0
        && !mesh_columns.is_nan()
        && !mesh_rows.is_nan()
        && mesh_columns.fract() == 0.0
        && mesh_rows.fract() == 0.0
        && length == count(mesh_columns, mesh_rows);
    is_mesh.then(|| {
        obj(vec![
            ("type", s("MESH")),
            ("color", super::js::color(0.0, 0.0, 0.0, 0.0)),
            ("opacity", n(opacity)),
            ("visible", JsValue::Bool(visible)),
            ("blendMode", blend_mode(get(&paint, "blendMode"))),
            ("meshColumns", n(mesh_columns)),
            ("meshRows", n(mesh_rows)),
            ("meshPoints", JsValue::Array(points)),
        ])
    })
}

/// `meshPoints(colors, positions, ctx)`.
fn mesh_points(
    colors: &[JsValue],
    positions: &[JsValue],
    ctx: &mut VarContext,
) -> Option<Vec<JsValue>> {
    if colors.is_empty() || colors.len() != positions.len() {
        return None;
    }
    let mut points = Vec::new();
    for (raw_color, raw_position) in colors.iter().zip(positions) {
        let JsValue::String(_) = raw_color else {
            return None;
        };
        let position = match raw_position {
            JsValue::Object(o) if o.contains_key("position") => {
                o.get("position").cloned().unwrap_or(JsValue::Undefined)
            }
            other => other.clone(),
        };
        let JsValue::Array(pair) = &position else {
            return None;
        };
        let (Some(JsValue::Number(x)), Some(JsValue::Number(y))) = (pair.first(), pair.get(1))
        else {
            return None;
        };
        let (x, y) = (*x, *y);
        let color = resolve_color(&js_string(raw_color), ctx);
        points.push(obj(vec![
            ("position", obj(vec![("x", n(x)), ("y", n(y))])),
            ("color", color),
        ]));
    }
    Some(points)
}

/// `convertPaints(paints, field, ctx, node)`.
pub fn convert_paints(
    paints: Option<&JsValue>,
    field: &str,
    ctx: &mut VarContext,
    mut node: Option<&mut JsValue>,
    images: &mut Images<'_>,
) -> Result<Vec<JsValue>, String> {
    let Some(paints) = paints else {
        return Ok(Vec::new());
    };
    let list: Vec<&JsValue> = match paints {
        JsValue::Array(items) => items.iter().collect(),
        other => vec![other],
    };
    let mut result = Vec::new();
    for paint in list {
        if let Some(converted) =
            convert_paint(paint, result.len(), field, ctx, node.as_deref_mut(), images)?
        {
            result.push(converted);
        }
    }
    Ok(result)
}

/// `PenStrokeFields`.
struct StrokeFields<'a> {
    paints: Option<&'a JsValue>,
    width: Option<&'a JsValue>,
    alignment: Option<String>,
    cap: Option<String>,
    join: Option<String>,
}

fn stroke_fields(pen: &JsValue) -> StrokeFields<'_> {
    if let Some(stroke @ JsValue::Object(o)) = get(pen, "stroke")
        && o.contains_key("thickness")
    {
        return StrokeFields {
            paints: get(stroke, "fill"),
            width: get(stroke, "thickness"),
            alignment: text_at(stroke, "align"),
            cap: text_at(stroke, "cap"),
            join: text_at(stroke, "join"),
        };
    }
    StrokeFields {
        paints: get(pen, "stroke"),
        width: get(pen, "strokeWidth"),
        alignment: text_at(pen, "strokeAlignment"),
        cap: text_at(pen, "strokeLinecap"),
        join: text_at(pen, "strokeLinejoin"),
    }
}

/// `applyStroke(node, fields, ctx, images)` (`paints.ts:383`) taking a `PenStrokeFields` JS object.
pub fn apply_stroke_fields(
    node: &mut JsValue,
    fields_obj: &JsValue,
    ctx: &mut VarContext,
    images: &mut Images<'_>,
) -> Result<(), String> {
    let fields = StrokeFields {
        paints: get(fields_obj, "paints").filter(|v| !matches!(v, JsValue::Undefined)),
        width: get(fields_obj, "width").filter(|v| !matches!(v, JsValue::Undefined)),
        alignment: text_at(fields_obj, "alignment"),
        cap: text_at(fields_obj, "cap"),
        join: text_at(fields_obj, "join"),
    };
    apply_stroke_inner(node, fields, ctx, images)
}

fn apply_stroke(
    node: &mut JsValue,
    pen: &JsValue,
    ctx: &mut VarContext,
    images: &mut Images<'_>,
) -> Result<(), String> {
    let fields = stroke_fields(pen);
    apply_stroke_inner(node, fields, ctx, images)
}

fn apply_stroke_inner(
    node: &mut JsValue,
    fields: StrokeFields<'_>,
    ctx: &mut VarContext,
    images: &mut Images<'_>,
) -> Result<(), String> {
    set(node, "strokes", JsValue::Array(Vec::new()));
    set(node, "independentStrokeWeights", JsValue::Bool(false));
    let (Some(paints), Some(width)) = (fields.paints, fields.width) else {
        return Ok(());
    };
    let weight = if let JsValue::Object(_) = width {
        set(node, "independentStrokeWeights", JsValue::Bool(true));
        let mut weight = 0.0;
        for (side, field) in [
            ("top", "borderTopWeight"),
            ("right", "borderRightWeight"),
            ("bottom", "borderBottomWeight"),
            ("left", "borderLeftWeight"),
        ] {
            let value = resolve_number(get(width, side), ctx, 0.0);
            set(node, field, n(value));
            bind_if_var(node, field, get(width, side), ctx);
            if value > weight {
                weight = value;
            }
        }
        weight
    } else {
        let weight = resolve_number(Some(width), ctx, 0.0);
        bind_if_var(node, "strokeWeight", Some(width), ctx);
        weight
    };
    if weight.is_nan() || weight <= 0.0 {
        return Ok(());
    }
    let align = match fields.alignment.as_deref().unwrap_or("center") {
        "inner" | "inside" => "INSIDE",
        "outer" | "outside" => "OUTSIDE",
        _ => "CENTER",
    };
    let cap = match fields.cap.as_deref().unwrap_or("butt") {
        "round" => "ROUND",
        "square" => "SQUARE",
        _ => "NONE",
    };
    let join = match fields.join.as_deref().unwrap_or("miter") {
        "bevel" => "BEVEL",
        "round" => "ROUND",
        _ => "MITER",
    };
    set(node, "strokeCap", s(cap));
    set(node, "strokeJoin", s(join));
    let strokes = convert_paints(Some(paints), "strokes", ctx, Some(node), images)?
        .into_iter()
        .map(|mut paint| {
            set(&mut paint, "weight", n(weight));
            set(&mut paint, "align", s(align));
            set(&mut paint, "cap", s(cap));
            set(&mut paint, "join", s(join));
            set(&mut paint, "dashPattern", JsValue::Array(Vec::new()));
            paint
        })
        .collect();
    set(node, "strokes", JsValue::Array(strokes));
    Ok(())
}

pub fn convert_effects(value: Option<&JsValue>, ctx: &mut VarContext) -> Vec<JsValue> {
    convert_effects_with_shaders(value, ctx, &[]).unwrap_or_default()
}

pub fn convert_effects_with_shaders(
    value: Option<&JsValue>,
    ctx: &mut VarContext,
    shaders: &[(String, String)],
) -> Result<Vec<JsValue>, String> {
    let Some(value) = value.filter(|v| js_value::ops::truthy(v)) else {
        return Ok(Vec::new());
    };
    let list: Vec<&JsValue> = match value {
        JsValue::Array(items) => items.iter().collect(),
        other => vec![other],
    };
    let mut out = Vec::new();
    for effect in list {
        let kind = text_at(effect, "type").unwrap_or_default();
        if kind == "shader" {
            let source = text_at(effect, "url").and_then(|url| {
                shaders
                    .iter()
                    .rfind(|(u, _)| u == &url)
                    .map(|(_, s)| s.clone())
            });
            if let Some(source) = source {
                let visible = super::vars::try_resolve_boolean(get(effect, "enabled"), ctx, true)?;
                let blend = match blend_mode(get(effect, "blendMode")) {
                    JsValue::Undefined => s("NORMAL"),
                    other => other,
                };
                out.push(obj(vec![
                    ("type", s("SHADER")),
                    ("source", s(&source)),
                    ("uniforms", obj(vec![])),
                    ("visible", JsValue::Bool(visible)),
                    ("blendMode", blend),
                ]));
            }
            continue;
        }
        let visible = super::vars::try_resolve_boolean(get(effect, "enabled"), ctx, true)?;
        let blend = match blend_mode(get(effect, "blendMode")) {
            JsValue::Undefined => s("NORMAL"),
            other => other,
        };
        let mut base = vec![
            ("visible", JsValue::Bool(visible)),
            ("color", super::js::color(0.0, 0.0, 0.0, 0.25)),
            ("offset", obj(vec![("x", n(0.0)), ("y", n(0.0))])),
            ("spread", n(0.0)),
            ("blendMode", blend),
        ];
        if kind == "blur" || kind == "background_blur" {
            let radius = resolve_number(get(effect, "radius"), ctx, 0.0);
            base.push((
                "type",
                s(if kind == "blur" {
                    "LAYER_BLUR"
                } else {
                    "BACKGROUND_BLUR"
                }),
            ));
            base.push(("radius", n(radius)));
            out.push(obj(base));
            continue;
        }
        if kind != "shadow" {
            continue;
        }
        let inner = text_at(effect, "shadowType").as_deref() == Some("inner");
        base.push((
            "type",
            s(if inner { "INNER_SHADOW" } else { "DROP_SHADOW" }),
        ));
        if let Some(color) = get(effect, "color").filter(|c| js_value::ops::truthy(c)) {
            let resolved = resolve_color(&js_string(color), ctx);
            base[1].1 = resolved;
        }
        let offset = get(effect, "offset");
        let x = resolve_number(offset.and_then(|o| get(o, "x")), ctx, 0.0);
        let y = resolve_number(offset.and_then(|o| get(o, "y")), ctx, 0.0);
        base[2].1 = obj(vec![("x", n(x)), ("y", n(y))]);
        let radius = resolve_number(get(effect, "blur"), ctx, 0.0);
        base.push(("radius", n(radius)));
        let spread = resolve_number(get(effect, "spread"), ctx, 0.0);
        base[3].1 = n(spread);
        out.push(obj(base));
    }
    Ok(out)
}

pub fn apply_corner_radius(node: &mut JsValue, radius: Option<&JsValue>, ctx: &mut VarContext) {
    let Some(radius) = radius else {
        return;
    };
    if let JsValue::Array(items) = radius {
        set(node, "independentCorners", JsValue::Bool(true));
        for (index, field) in [
            "topLeftRadius",
            "topRightRadius",
            "bottomRightRadius",
            "bottomLeftRadius",
        ]
        .into_iter()
        .enumerate()
        {
            let value = items
                .get(index)
                .filter(|v| !matches!(v, JsValue::Undefined));
            let resolved = resolve_number(value, ctx, 0.0);
            set(node, field, n(resolved));
            bind_if_var(node, field, value, ctx);
        }
        return;
    }
    let value = resolve_number(Some(radius), ctx, 0.0);
    set(node, "cornerRadius", n(value));
    bind_if_var(node, "cornerRadius", Some(radius), ctx);
}

pub fn apply_padding(node: &mut JsValue, padding: Option<&JsValue>, ctx: &mut VarContext) {
    let Some(padding) = padding else {
        return;
    };
    let sides: Vec<Option<&JsValue>> = match padding {
        JsValue::Array(items) if items.len() == 2 => {
            vec![items.first(), items.get(1), items.first(), items.get(1)]
        }
        JsValue::Array(items) => (0..4).map(|i| items.get(i)).collect(),
        other => vec![Some(other); 4],
    };
    for (index, field) in ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"]
        .into_iter()
        .enumerate()
    {
        let value = sides[index].filter(|v| !matches!(v, JsValue::Undefined));
        let resolved = resolve_number(value, ctx, 0.0);
        set(node, field, n(resolved));
        bind_if_var(node, field, value, ctx);
    }
}

/// `ParsedSize`.
pub struct ParsedSize {
    pub value: f64,
    pub sizing: &'static str,
    pub fit_content_fallback: Option<f64>,
}

fn parameterized_fallback(value: &str, behavior: &str) -> Option<f64> {
    let inner = value
        .strip_prefix(behavior)?
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let raw = inner.trim_matches(|c: char| js_value::ops::is_js_space(c));
    if raw.is_empty() {
        return None;
    }
    let parsed = number_of_text(raw);
    parsed.is_finite().then_some(parsed)
}

/// `parseSize(value, fallback, ctx)`.
pub fn parse_size(value: Option<&JsValue>, fallback: f64, ctx: &mut VarContext) -> ParsedSize {
    let fixed = |value| ParsedSize {
        value,
        sizing: "FIXED",
        fit_content_fallback: None,
    };
    let Some(value) = value else {
        return fixed(fallback);
    };
    let text_value = match value {
        JsValue::Number(x) => return fixed(*x),
        other => js_string(other),
    };
    let sized = |value, sizing| ParsedSize {
        value,
        sizing,
        fit_content_fallback: None,
    };
    match text_value.as_str() {
        "fill_container" => return sized(fallback, "FILL"),
        "fit_content" | "hug_content" => return sized(fallback, "HUG"),
        _ => {}
    }
    if let Some(fill) = parameterized_fallback(&text_value, "fill_container") {
        return sized(fill, "FILL");
    }
    if let Some(fit) = parameterized_fallback(&text_value, "fit_content")
        .or_else(|| parameterized_fallback(&text_value, "hug_content"))
    {
        return ParsedSize {
            value: fit,
            sizing: "HUG",
            fit_content_fallback: Some(fit),
        };
    }
    if is_var_ref(value) {
        return fixed(ctx.resolve_number_ref(&text_value));
    }
    let parsed = number_of_text(&text_value);
    fixed(if parsed.is_finite() { parsed } else { fallback })
}

/// `mapLayoutMode(pen)`.
pub fn map_layout_mode(pen: &JsValue) -> &'static str {
    let layout = text_at(pen, "layout");
    let keyword = layout.as_deref().map(|l| {
        l.trim_matches(|c: char| js_value::ops::is_js_space(c))
            .to_lowercase()
    });
    match keyword.as_deref() {
        Some("row" | "horizontal") => "HORIZONTAL",
        Some("column" | "col" | "vertical") => "VERTICAL",
        _ if text_at(pen, "type").as_deref() == Some("frame") && get(pen, "layout").is_none() => {
            "HORIZONTAL"
        }
        _ => "NONE",
    }
}

/// `resolveSizing(pen, ctx)`.
pub fn resolve_sizing(
    pen: &JsValue,
    ctx: &mut VarContext,
) -> (ParsedSize, ParsedSize, &'static str, bool) {
    let kind = text_at(pen, "type").unwrap_or_default();
    let is_text_like = kind == "text" || kind == "icon_font";
    let default_size = if is_text_like { 20.0 } else { 100.0 };
    let default_w = if is_text_like && get(pen, "width").is_none() {
        0.0
    } else {
        default_size
    };
    let mut w = parse_size(get(pen, "width"), default_w, ctx);
    let mut h = parse_size(get(pen, "height"), default_size, ctx);
    let layout = map_layout_mode(pen);
    if get(pen, "width").is_none() && layout != "NONE" {
        w.sizing = "HUG";
    }
    if get(pen, "height").is_none() && layout != "NONE" {
        h.sizing = "HUG";
    }
    (w, h, layout, is_text_like)
}

fn apply_auto_layout(
    node: &mut JsValue,
    layout: &str,
    pen: &JsValue,
    width_sizing: &str,
    height_sizing: &str,
    ctx: &mut VarContext,
) {
    set(node, "layoutMode", s(layout));
    let primary = match text_at(pen, "justifyContent").as_deref().unwrap_or("start") {
        "center" => "CENTER",
        "end" => "MAX",
        "space_between" => "SPACE_BETWEEN",
        "space_around" => "SPACE_AROUND",
        _ => "MIN",
    };
    let counter = match text_at(pen, "alignItems").as_deref().unwrap_or("start") {
        "center" => "CENTER",
        "end" => "MAX",
        _ => "MIN",
    };
    set(node, "primaryAxisAlign", s(primary));
    set(node, "counterAxisAlign", s(counter));
    let gap = resolve_number(get(pen, "gap"), ctx, 0.0);
    set(node, "itemSpacing", n(gap));
    bind_if_var(node, "itemSpacing", get(pen, "gap"), ctx);
    let include = match get(pen, "layoutIncludeStroke") {
        Some(JsValue::Bool(b)) => *b,
        _ => false,
    };
    set(node, "strokesIncludedInLayout", JsValue::Bool(include));
    let own = |sizing: &str| if sizing == "HUG" { "HUG" } else { "FIXED" };
    let (primary_sizing, counter_sizing) = if layout == "VERTICAL" {
        (own(height_sizing), own(width_sizing))
    } else {
        (own(width_sizing), own(height_sizing))
    };
    set(node, "primaryAxisSizing", s(primary_sizing));
    set(node, "counterAxisSizing", s(counter_sizing));
    if primary == "SPACE_BETWEEN" && primary_sizing == "HUG" {
        set(node, "primaryAxisAlign", s("MIN"));
    }
}

fn font_weight(value: Option<&JsValue>, ctx: &mut VarContext) -> f64 {
    let Some(value) = value else {
        return 400.0;
    };
    if let JsValue::Number(x) = value {
        return *x;
    }
    let named = if is_var_ref(value) {
        let reference = js_string(value);
        let text_value = ctx.resolve_string_ref(&reference);
        if text_value.is_empty() {
            n(ctx.resolve_number_ref(&reference))
        } else {
            s(&text_value)
        }
    } else {
        value.clone()
    };
    let numeric = match &named {
        JsValue::Number(x) => *x,
        other => number_of_text(&js_string(other)),
    };
    if numeric.is_finite() && numeric > 0.0 {
        return numeric;
    }
    match js_string(&named).to_lowercase().as_str() {
        "thin" => 100.0,
        "extralight" => 200.0,
        "light" => 300.0,
        "normal" | "regular" => 400.0,
        "medium" => 500.0,
        "semibold" => 600.0,
        "bold" => 700.0,
        "extrabold" => 800.0,
        "black" => 900.0,
        _ => 400.0,
    }
}

pub fn apply_text_props(
    node: &mut JsValue,
    pen: &JsValue,
    ctx: &mut VarContext,
    fonts: &[(String, super::FontFamilyStyle)],
) {
    let is_icon_font = text_at(pen, "type").as_deref() == Some("icon_font");
    let content = if is_icon_font {
        text_at(pen, "iconFontName")
    } else {
        text_at(pen, "content")
    }
    .unwrap_or_default();
    set(node, "text", s(&content));
    let family = if is_icon_font {
        text_at(pen, "iconFontFamily").unwrap_or_else(|| "Material Symbols Sharp".into())
    } else {
        resolve_string(get(pen, "fontFamily"), ctx).unwrap_or_else(|| "Inter".into())
    };
    set(node, "fontFamily", s(&family));
    bind_if_var(node, "fontFamily", get(pen, "fontFamily"), ctx);
    let size = resolve_number(get(pen, "fontSize"), ctx, 14.0);
    set(node, "fontSize", n(size));
    bind_if_var(node, "fontSize", get(pen, "fontSize"), ctx);
    let weight_value = get(pen, "fontWeight").or(if is_icon_font {
        get(pen, "weight")
    } else {
        None
    });
    let weight = font_weight(weight_value, ctx);
    set(node, "fontWeight", n(weight));
    bind_if_var(node, "fontWeight", weight_value, ctx);
    let italic = resolve_string(get(pen, "fontStyle"), ctx)
        .is_some_and(|style| style.to_lowercase() == "italic");
    set(node, "italic", JsValue::Bool(italic));
    if !is_icon_font && let Some((_, bundled)) = fonts.iter().rfind(|(name, _)| name == &family) {
        let (parsed_weight, parsed_italic) = sg_font_style::parse(&bundled.style);
        set(node, "fontFamily", s(&bundled.family));
        set(node, "fontStyle", s(&bundled.style));
        set(node, "fontWeight", n(parsed_weight));
        set(node, "italic", JsValue::Bool(parsed_italic));
        if let Some(JsValue::Object(bound)) = get(node, "boundVariables") {
            let mut omitted = js_value::JsObject::new();
            let skip = super::js::text_units("fontFamily");
            for (k, v) in bound.iter() {
                if k != skip.as_slice() {
                    omitted.insert(k, v.clone());
                }
            }
            set(node, "boundVariables", JsValue::Object(omitted));
        }
    }
    let align = match text_at(pen, "textAlign").as_deref().unwrap_or("left") {
        "center" => "CENTER",
        "right" => "RIGHT",
        "justify" => "JUSTIFIED",
        _ => "LEFT",
    };
    set(node, "textAlignHorizontal", s(align));
    let vertical = match text_at(pen, "textAlignVertical")
        .as_deref()
        .unwrap_or("top")
    {
        "middle" => "CENTER",
        "bottom" => "BOTTOM",
        _ => "TOP",
    };
    set(node, "textAlignVertical", s(vertical));
    if let Some(line_height) = get(pen, "lineHeight") {
        let value = resolve_number(Some(line_height), ctx, 0.0) * 100.0;
        set(
            node,
            "lineHeight",
            obj(vec![("value", n(value)), ("unit", s("PERCENT"))]),
        );
    }
    if let Some(spacing) = get(pen, "letterSpacing") {
        let value = resolve_number(Some(spacing), ctx, 0.0);
        set(
            node,
            "letterSpacing",
            obj(vec![("value", n(value)), ("unit", s("PIXELS"))]),
        );
    }
    let growth = match text_at(pen, "textGrowth").as_deref().unwrap_or("auto") {
        "fixed-width" => "HEIGHT",
        "fixed-width-height" => "NONE",
        _ => "WIDTH_AND_HEIGHT",
    };
    set(node, "textAutoResize", s(growth));
    set(node, "opticalSizeFromFontSize", JsValue::Bool(false));
    set(node, "strokes", JsValue::Array(Vec::new()));
    let href = if text_at(pen, "type").as_deref() == Some("text") {
        resolve_string(given(pen, "href"), ctx).map(|h| {
            h.trim_matches(|c: char| js_value::ops::is_js_space(c))
                .to_owned()
        })
    } else {
        None
    };
    let length = content.encode_utf16().count();
    let runs = match href {
        Some(href) if !href.is_empty() && length > 0 => vec![obj(vec![
            ("start", n(0.0)),
            ("length", n(length as f64)),
            (
                "style",
                obj(vec![(
                    "hyperlink",
                    obj(vec![("type", s("URL")), ("value", s(&href))]),
                )]),
            ),
        ])],
        _ => Vec::new(),
    };
    set(node, "styleRuns", JsValue::Array(runs));
}

pub fn ellipse_arc(pen: &JsValue, ctx: &mut VarContext) -> JsValue {
    if get(pen, "innerRadius").is_none()
        && get(pen, "startAngle").is_none()
        && get(pen, "sweepAngle").is_none()
    {
        return JsValue::Null;
    }
    let degrees = std::f64::consts::PI / 180.0;
    let start = resolve_number(get(pen, "startAngle"), ctx, 0.0);
    let sweep = js_min(360.0, resolve_number(get(pen, "sweepAngle"), ctx, 360.0));
    let sweep = js_max(-360.0, sweep);
    let inner = js_max(
        0.0,
        js_min(1.0, resolve_number(get(pen, "innerRadius"), ctx, 0.0)),
    );
    obj(vec![
        ("startingAngle", n(-start * degrees)),
        ("endingAngle", n(-(start + sweep) * degrees)),
        ("innerRadius", n(inner)),
    ])
}

/// `Math.min(a, b)`: NaN wins.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// `Math.max(a, b)`: NaN wins.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

const PLACEMENT_FIELDS: &[&str] = &["x", "y", "rotation", "flipX", "flipY"];
const STROKE_WRITES: &[&str] = &[
    "strokes",
    "independentStrokeWeights",
    "borderTopWeight",
    "borderRightWeight",
    "borderBottomWeight",
    "borderLeftWeight",
    "strokeCap",
    "strokeJoin",
];
const CORNER_FIELDS: &[&str] = &[
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "independentCorners",
    "cornerSmoothing",
];
const PLUGIN_DATA: &[&str] = &["pluginData"];
const ARC: &[&str] = &["arcData"];
const NETWORK: &[&str] = &["vectorNetwork"];

/// `PROPERTY_FIELDS[key]` (nodes.ts): the layer fields a pen property writes.
fn property_fields(key: &str) -> Option<Vec<&'static str>> {
    let one = |f: &'static str| Some(vec![f]);
    match key {
        "name" => one("name"),
        "context" | "metadata" | "placeholder" | "slot" | "model" | "scriptUri" | "inputs"
        | "url" | "deviceId" | "zoom" | "scrollX" | "scrollY" => Some(PLUGIN_DATA.to_vec()),
        "x" | "y" | "flipX" | "flipY" | "rotation" => Some(PLACEMENT_FIELDS.to_vec()),
        "width" => one("width"),
        "height" => one("height"),
        "reusable" | "underline" | "strikethrough" | "library" | "icon" | "weight"
        | "iconFontName" | "iconFontFamily" | "ref" => Some(Vec::new()),
        "theme" => one("variableModes"),
        "enabled" => one("visible"),
        "opacity" => one("opacity"),
        "layoutPosition" => one("layoutPositioning"),
        "fill" => one("fills"),
        "stroke" => Some(STROKE_WRITES.to_vec()),
        "strokeWidth" => {
            let mut list = STROKE_WRITES.to_vec();
            list.push("strokeWeight");
            Some(list)
        }
        "strokeLinecap" => Some(vec!["strokes", "strokeCap"]),
        "strokeLinejoin" => Some(vec!["strokes", "strokeJoin"]),
        "strokeAlignment" => Some(vec!["strokes", "strokeAlign"]),
        "effect" => one("effects"),
        "cornerRadius" => Some(CORNER_FIELDS.to_vec()),
        "layout" => one("layoutMode"),
        "gap" => one("itemSpacing"),
        "layoutIncludeStroke" => one("strokesIncludedInLayout"),
        "padding" => Some(vec![
            "paddingTop",
            "paddingRight",
            "paddingBottom",
            "paddingLeft",
        ]),
        "justifyContent" => one("primaryAxisAlign"),
        "alignItems" => one("counterAxisAlign"),
        "clip" => one("clipsContent"),
        "status" => one("status"),
        "innerRadius" | "startAngle" | "sweepAngle" => Some(ARC.to_vec()),
        "polygonCount" => one("pointCount"),
        "geometry" | "fillRule" | "viewBox" => Some(NETWORK.to_vec()),
        "content" => one("text"),
        "textGrowth" => one("textAutoResize"),
        "fontFamily" => one("fontFamily"),
        "fontSize" => one("fontSize"),
        "fontWeight" => one("fontWeight"),
        "fontStyle" => one("italic"),
        "letterSpacing" => one("letterSpacing"),
        "lineHeight" => one("lineHeight"),
        "textAlign" => one("textAlignHorizontal"),
        "textAlignVertical" => one("textAlignVertical"),
        "href" => one("styleRuns"),
        _ => None,
    }
}

/// `fieldsSetBy(pen)`.
pub fn fields_set_by(pen: &JsValue) -> Vec<String> {
    super::js::keys(pen)
        .iter()
        .filter_map(|key| property_fields(key))
        .flatten()
        .map(str::to_owned)
        .collect()
}

const PEN_PLUGIN_DATA_KEYS: [&str; 15] = [
    "type",
    "ref",
    "context",
    "metadata",
    "placeholder",
    "slot",
    "model",
    "scriptUri",
    "inputs",
    "url",
    "deviceId",
    "zoom",
    "scrollX",
    "scrollY",
    "generated",
];

fn plugin_entry(key: &str, value: &JsValue) -> JsValue {
    obj(vec![
        ("pluginId", s("pen")),
        ("key", s(&format!("pen/{key}"))),
        ("value", s(&stringify(value))),
    ])
}

/// `unresolvedRef(pen)`: the ID a placeholder for a missing component names.
pub fn unresolved_ref(pen: &JsValue) -> Option<JsValue> {
    get(pen, "unresolvedRef")
        .filter(|v| matches!(v, JsValue::String(_)))
        .cloned()
}

/// `isPlaceholder(pen)`.
pub fn is_placeholder(pen: &JsValue) -> bool {
    matches!(text_at(pen, "type").as_deref(), Some("script" | "browser"))
        || unresolved_ref(pen).is_some()
}

/// `applyPlaceholderLook(node, pen)`.
pub fn apply_placeholder_look(node: &mut JsValue, pen: &JsValue) {
    if get(pen, "fill").is_none() {
        set(
            node,
            "fills",
            JsValue::Array(vec![obj(vec![
                ("type", s("SOLID")),
                ("color", super::js::color(0.96, 0.96, 0.96, 1.0)),
                ("opacity", n(1.0)),
                ("visible", JsValue::Bool(true)),
            ])]),
        );
    }
    if array_at(node, "strokes").is_none_or(<[JsValue]>::is_empty) {
        set(
            node,
            "strokes",
            JsValue::Array(vec![obj(vec![
                ("type", s("SOLID")),
                ("color", super::js::color(0.62, 0.62, 0.62, 1.0)),
                ("opacity", n(1.0)),
                ("visible", JsValue::Bool(true)),
                ("weight", n(1.0)),
                ("align", s("INSIDE")),
                ("dashPattern", JsValue::Array(vec![n(4.0), n(4.0)])),
            ])]),
        );
    }
    if get(pen, "padding").is_none() && text_at(node, "layoutMode").as_deref() != Some("NONE") {
        for field in ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"] {
            set(node, field, n(8.0));
        }
    }
    if matches!(text_at(pen, "type").as_deref(), Some("script" | "browser"))
        && get(pen, "clip").is_none()
    {
        set(node, "clipsContent", JsValue::Bool(true));
    }
}

/// The fields `build.effective` keeps of a layer. TS keeps the document's own object; a copy with
/// all the layers below it would grow with the square of the nesting, and its readers ask only
/// whether there are children, so each child stands as `null`.
fn own_fields(pen: &JsValue) -> JsValue {
    let JsValue::Object(object) = pen else {
        return pen.clone();
    };
    let mut own = js_value::JsObject::new();
    for (key, value) in object.iter() {
        let value = match value {
            JsValue::Array(layers) if key.iter().copied().eq("children".encode_utf16()) => {
                JsValue::Array(vec![JsValue::Null; layers.len()])
            }
            _ => value.clone(),
        };
        own.insert(key, value);
    }
    JsValue::Object(own)
}

/// `placeholderLabel(pen, nodeId)`.
pub fn placeholder_label(pen: &JsValue, node_id: &str) -> Option<JsValue> {
    if !is_placeholder(pen) || array_at(pen, "children").is_some_and(|c| !c.is_empty()) {
        return None;
    }
    let kind = text_at(pen, "type").unwrap_or_default();
    let name = || given(pen, "name").cloned();
    let text_value = if let Some(missing) = unresolved_ref(pen) {
        if matches!(&missing, JsValue::String(u) if u.is_empty()) {
            name().unwrap_or_else(|| s("ref"))
        } else {
            missing
        }
    } else if let Some(uri) =
        get(pen, "scriptUri").filter(|v| kind == "script" && js_value::ops::truthy(v))
    {
        uri.clone()
    } else if let Some(url) =
        get(pen, "url").filter(|v| kind == "browser" && js_value::ops::truthy(v))
    {
        url.clone()
    } else {
        name().unwrap_or_else(|| get(pen, "type").cloned().unwrap_or(JsValue::Undefined))
    };
    Some(obj(vec![
        ("id", s(&format!("{node_id}#label"))),
        ("type", s("text")),
        ("name", text_value.clone()),
        ("content", text_value),
        ("fontSize", n(12.0)),
        ("fill", s("#737373")),
        ("x", n(8.0)),
        ("y", n(8.0)),
        ("generated", s("placeholder")),
    ]))
}

/// `applyPenPluginData(node, pen)`.
pub fn apply_pen_plugin_data(node: &mut JsValue, pen: &JsValue) {
    let kind = text_at(pen, "type").unwrap_or_default();
    let missing = unresolved_ref(pen);
    let mut own = Vec::new();
    for key in PEN_PLUGIN_DATA_KEYS {
        if key == "type" {
            if missing.is_some() {
                own.push(plugin_entry(key, &s("ref")));
            } else if matches!(kind.as_str(), "prompt" | "context" | "script" | "browser") {
                own.push(plugin_entry(key, &s(&kind)));
            }
            continue;
        }
        if key == "ref" {
            if let Some(missing) = &missing {
                own.push(plugin_entry(key, missing));
            }
            continue;
        }
        if let Some(value) = get(pen, key) {
            own.push(plugin_entry(key, value));
        }
    }
    let current = array_at(node, "pluginData")
        .map(<[JsValue]>::to_vec)
        .unwrap_or_default();
    let others: Vec<JsValue> = current
        .iter()
        .filter(|item| text_at(item, "pluginId").as_deref() != Some("pen"))
        .cloned()
        .collect();
    if own.is_empty() && others.len() == current.len() {
        return;
    }
    let mut all = others;
    all.extend(own);
    set(node, "pluginData", JsValue::Array(all));
}

/// `applyPenProperties(node, pen, build)` for the layers this port reads: no sticky, icon or
/// placeholder (the reader refuses documents with them before building).
/// `resolveSizing(pen, ctx)` for `redrawIconAtLaidOutSize`.
pub fn resolve_icon_sizing(pen: &JsValue, ctx: &mut VarContext) -> (ParsedSize, ParsedSize) {
    let kind = text_at(pen, "type").unwrap_or_default();
    let default_size = if kind == "text" || kind == "icon_font" {
        0.0
    } else {
        100.0
    };
    let w = parse_size(get(pen, "width"), default_size, ctx);
    let h = parse_size(get(pen, "height"), default_size, ctx);
    (w, h)
}

/// `writeIconOrigin(node, origin)` (`plugin-data.ts:73`).
pub fn write_icon_origin(node: &mut JsValue, origin: &JsValue) {
    let key_name = "pen/pen/iconOrigin";
    let mut plugin: Vec<JsValue> = array_at(node, "pluginData")
        .unwrap_or(&[])
        .iter()
        .filter(|item| text_at(item, "key").as_deref() != Some(key_name))
        .cloned()
        .collect();
    plugin.push(obj(vec![
        ("pluginId", s("pen")),
        ("key", s(key_name)),
        ("value", s(&super::js::stringify(origin))),
    ]));
    set(node, "pluginData", JsValue::Array(plugin));
}

/// `readIconOrigin(node)` (`plugin-data.ts:84`).
pub fn read_icon_origin(node: Option<&JsValue>) -> JsValue {
    let Some(node) = node else {
        return JsValue::Undefined;
    };
    let key_name = "pen/pen/iconOrigin";
    let stored = array_at(node, "pluginData")
        .unwrap_or(&[])
        .iter()
        .find(|item| {
            text_at(item, "pluginId").as_deref() == Some("pen")
                && text_at(item, "key").as_deref() == Some(key_name)
        });
    let Some(raw) = stored.and_then(|item| text_at(item, "value")) else {
        return JsValue::Undefined;
    };
    let units: Vec<u16> = raw.encode_utf16().collect();
    let Some(parsed) = js_json::parse(&units) else {
        return JsValue::Undefined;
    };
    let Ok(val) = js_value::from_json(&parsed) else {
        return JsValue::Undefined;
    };
    let Some(icon) = text_at(&val, "icon").filter(|i| !i.is_empty()) else {
        return JsValue::Undefined;
    };
    let mut out = Vec::new();
    if let Some(lib) = get(&val, "library").filter(|v| !matches!(v, JsValue::Undefined)) {
        match lib {
            JsValue::String(u) if !u.is_empty() => out.push(("library", lib.clone())),
            _ => return JsValue::Undefined,
        }
    }
    out.push(("icon", s(&icon)));
    if let Some(w) = get(&val, "weight").filter(|v| !matches!(v, JsValue::Undefined)) {
        match w {
            JsValue::Number(x) if !x.is_nan() => out.push(("weight", n(*x))),
            _ => return JsValue::Undefined,
        }
    }
    obj(out)
}

pub fn apply_pen_properties(
    g: &mut scene_graph::scene::Graph,
    node: &mut JsValue,
    pen: &JsValue,
    parent_layout: &str,
    build: &mut Build,
) -> Result<(), String> {
    let ctx = &mut build.ctx;
    let (w, h, layout, is_text_like) = resolve_sizing(pen, ctx);
    let kind = text_at(pen, "type").unwrap_or_default();
    let has_children = array_at(pen, "children").is_some_and(|c| !c.is_empty())
        || array_at(node, "childIds").is_some_and(|c| !c.is_empty());
    let absolute =
        text_at(pen, "layoutPosition").as_deref() == Some("absolute") && parent_layout != "NONE";
    let flow_layout = if absolute { "NONE" } else { parent_layout };

    let name = match given(pen, "name") {
        Some(name) => name.clone(),
        None if kind == "icon_font" => given(pen, "iconFontName")
            .cloned()
            .unwrap_or_else(|| s("Icon")),
        None => get(pen, "type").cloned().unwrap_or(JsValue::Undefined),
    };
    let x = given(pen, "x").cloned().unwrap_or(n(0.0));
    let y = given(pen, "y").cloned().unwrap_or(n(0.0));
    let min_width = match w.fit_content_fallback {
        Some(v) if !has_children => n(v),
        _ => JsValue::Null,
    };
    let min_height = match h.fit_content_fallback {
        Some(v) if !has_children => n(v),
        _ => JsValue::Null,
    };
    let visible = resolve_boolean(get(pen, "enabled"), ctx, true);
    let opacity = resolve_number(get(pen, "opacity"), ctx, 1.0);
    let clips = resolve_boolean(get(pen, "clip"), ctx, false);
    let status = given(pen, "status").cloned().unwrap_or(JsValue::Null);
    let modes = match get(pen, "theme").filter(|t| js_value::ops::truthy(t)) {
        Some(theme) => ctx.variable_modes(&theme_of(theme)),
        None => obj(vec![]),
    };
    for (key, value) in [
        ("name", name),
        ("x", x),
        ("y", y),
        ("rotation", n(0.0)),
        ("flipX", JsValue::Bool(false)),
        ("flipY", JsValue::Bool(false)),
        ("width", n(w.value)),
        ("height", n(h.value)),
        ("minWidth", min_width),
        ("minHeight", min_height),
        ("visible", JsValue::Bool(visible)),
        ("opacity", n(opacity)),
        ("clipsContent", JsValue::Bool(clips)),
        ("status", status),
        (
            "layoutPositioning",
            s(if absolute { "ABSOLUTE" } else { "AUTO" }),
        ),
        ("layoutGrow", n(0.0)),
        ("layoutAlignSelf", s("AUTO")),
        ("boundVariables", obj(vec![])),
        ("variableModes", modes),
    ] {
        set(node, key, value);
    }
    bind_if_var(node, "visible", get(pen, "enabled"), ctx);
    bind_if_var(node, "opacity", get(pen, "opacity"), ctx);
    bind_if_var(node, "width", get(pen, "width"), ctx);
    bind_if_var(node, "height", get(pen, "height"), ctx);

    set(node, "layoutMode", s("NONE"));
    if layout != "NONE" {
        let width_sizing = if flow_layout == "NONE" && w.sizing == "FILL" {
            "FIXED"
        } else {
            w.sizing
        };
        let height_sizing = if flow_layout == "NONE" && h.sizing == "FILL" {
            "FIXED"
        } else {
            h.sizing
        };
        apply_auto_layout(node, layout, pen, width_sizing, height_sizing, ctx);
    }

    let rotation = resolve_number(get(pen, "rotation"), ctx, 0.0);
    let placement = Placement {
        x: number_at(pen, "x").unwrap_or(0.0),
        y: number_at(pen, "y").unwrap_or(0.0),
        rotation,
        rotation_is_zero: rotation == 0.0,
        flip_x: resolve_boolean(get(pen, "flipX"), ctx, false),
        flip_y: resolve_boolean(get(pen, "flipY"), ctx, false),
    };
    let id = text_at(node, "id").unwrap_or_default();
    if kind == "group" && !build.group_ids.contains(&id) {
        build.group_ids.push(id.clone());
    }
    if kind == "group" || !placement.is_plain() {
        match build.placements.iter_mut().find(|(k, _)| *k == id) {
            Some(entry) => entry.1 = placement,
            None => build.placements.push((id.clone(), placement)),
        }
    } else {
        build.placements.retain(|(k, _)| *k != id);
    }
    let ctx = &mut build.ctx;
    let mut images = Images {
        store: &mut build.images,
        graph: &mut g.images,
    };

    let fills = convert_paints(get(pen, "fill"), "fills", ctx, Some(node), &mut images)?;
    set(node, "fills", JsValue::Array(fills));
    apply_stroke(node, pen, ctx, &mut images)?;
    if text_at(node, "type").as_deref() == Some("LINE") {
        let strokes = array_at(node, "strokes")
            .map(<[JsValue]>::to_vec)
            .unwrap_or_default();
        let centred = strokes
            .into_iter()
            .map(|mut paint| {
                set(&mut paint, "align", s("CENTER"));
                paint
            })
            .collect();
        set(node, "strokes", JsValue::Array(centred));
    }
    let effects = convert_effects(get(pen, "effect"), ctx);
    set(node, "effects", JsValue::Array(effects));
    apply_corner_radius(node, get(pen, "cornerRadius"), ctx);
    apply_padding(node, get(pen, "padding"), ctx);
    if is_text_like {
        apply_text_props(node, pen, ctx, &build.fonts);
    }
    if kind == "icon" {
        // drawIconLayer works on the graph's layer, as the TS reader's live object.
        let id = text_at(node, "id").unwrap_or_default();
        super::store(g, node)?;
        super::icons::draw_icon_layer(g, &id, pen, build)?;
        *node = super::load(g, &id)?;
    }
    let ctx = &mut build.ctx;
    if kind == "ellipse" {
        let arc = ellipse_arc(pen, ctx);
        set(node, "arcData", arc);
    }
    if kind == "polygon" {
        let count = js_max(3.0, resolve_number(get(pen, "polygonCount"), ctx, 3.0));
        set(node, "pointCount", n(count));
    }
    if flow_layout != "NONE" {
        let primary = if flow_layout == "VERTICAL" {
            "VERTICAL"
        } else {
            "HORIZONTAL"
        };
        for (sizing, axis) in [(w.sizing, "HORIZONTAL"), (h.sizing, "VERTICAL")] {
            if sizing != "FILL" {
                continue;
            }
            if axis == primary {
                set(node, "layoutGrow", n(1.0));
            } else {
                set(node, "layoutAlignSelf", s("STRETCH"));
            }
        }
    }
    if is_placeholder(pen) {
        apply_placeholder_look(node, pen);
    }
    apply_pen_plugin_data(node, pen);
    match build.effective.iter_mut().find(|(k, _)| *k == id) {
        Some(entry) => entry.1 = own_fields(pen),
        None => build.effective.push((id, own_fields(pen))),
    }
    Ok(())
}
