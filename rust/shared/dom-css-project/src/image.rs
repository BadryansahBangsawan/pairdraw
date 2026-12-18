//! Image paints (`export/projection.ts`, `images.ts`): data URLs, background placement of a
//! crop or tile, the `<img>` tag and its object fit.

use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::{Fill, FillType, JsString, Matrix, SceneNode};
use sg_images::{image_header, image_mime_type};

use crate::layout::Style;
use crate::project::{number, text_of};

pub struct ImagePlacement {
    pub url: String,
    pub mode: String,
}

/// The shader an image fill draws, if any (`shaderOfPaint`).
pub fn shader_of_paint(node: &SceneNode, fill: &Fill) -> Option<js_value::JsObject> {
    if !matches!(fill.type_, FillType::Image) {
        return None;
    }
    let image = fill.image_hash.value()?;
    let image = String::from_utf16_lossy(&image.0);
    scene_graph::scene::plugin_data::read_all_plugin_data(
        node.plugin_data.value().map(Vec::as_slice),
        &scene_graph::scene::plugin_data::fields::SHADER,
    )
    .into_iter()
    .find(|shader| {
        let js_value::JsValue::Object(object) = shader else {
            return false;
        };
        object
            .get("image")
            .and_then(|value| match value {
                js_value::JsValue::String(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            })
            .is_some_and(|name| name == image)
    })
    .and_then(|shader| match shader {
        js_value::JsValue::Object(object)
            if sg_shaders::is_shader_preset_paint(&object)
                || sg_shaders::is_shader_source_paint(&object) =>
        {
            Some(object)
        }
        _ => None,
    })
}

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn image_data_url(bytes: &[u8]) -> String {
    format!("data:{};base64,{}", image_mime_type(bytes), base64(bytes))
}

fn bytes<'a>(graph: &'a Graph, hash: &JsString) -> Option<&'a [u8]> {
    graph.images.get(hash).map(Vec::as_slice)
}

fn first_fill(node: &SceneNode) -> Option<&Fill> {
    node.fills.value().and_then(|fills| fills.first())
}

/// The data URL of the layer's first image fill, when it draws one directly.
pub fn image_source(node: &SceneNode, graph: &Graph) -> Option<String> {
    let fill = first_fill(node)?;
    if !matches!(fill.type_, FillType::Image) || shader_of_paint(node, fill).is_some() {
        return None;
    }
    let hash = fill.image_hash.value()?;
    bytes(graph, hash).map(image_data_url)
}

fn scaled(x: f64, y: f64) -> Matrix {
    // `Matrix.scaled(sx, sy)` with px = py = 0 computes `0 - sx * 0`, which is NaN for an
    // infinite or NaN scale, as JavaScript computes it.
    let translate = |scale: f64| if scale.is_finite() { 0.0 } else { f64::NAN };
    Matrix {
        m00: x,
        m01: 0.0,
        m02: translate(x),
        m10: 0.0,
        m11: y,
        m12: translate(y),
    }
}

fn translated(x: f64, y: f64) -> Matrix {
    Matrix {
        m00: 1.0,
        m01: 0.0,
        m02: x,
        m10: 0.0,
        m11: 1.0,
        m12: y,
    }
}

fn rotated(radians: f64) -> Matrix {
    let (sin, cos) = radians.sin_cos();
    // `Matrix.rotated(radians)` with px = py = 0 computes `sin * 0 + (1 - cos) * 0`, which is
    // NaN for an infinite or NaN angle (its sine and cosine are NaN).
    let translate = if radians.is_finite() { 0.0 } else { f64::NAN };
    Matrix {
        m00: cos,
        m01: -sin,
        m02: translate,
        m10: sin,
        m11: cos,
        m12: translate,
    }
}

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    Matrix {
        m00: a.m00 * b.m00 + a.m01 * b.m10,
        m01: a.m00 * b.m01 + a.m01 * b.m11,
        m02: a.m00 * b.m02 + a.m01 * b.m12 + a.m02,
        m10: a.m10 * b.m00 + a.m11 * b.m10,
        m11: a.m10 * b.m01 + a.m11 * b.m11,
        m12: a.m10 * b.m02 + a.m11 * b.m12 + a.m12,
    }
}

fn invert(m: &Matrix) -> Option<Matrix> {
    let det = m.m00 * m.m11 - m.m01 * m.m10;
    // `Matrix.invert`: falsy determinant (`0` or `NaN`), not an infinite one.
    if det == 0.0 || det.is_nan() {
        return None;
    }
    Some(Matrix {
        m00: m.m11 / det,
        m01: -m.m01 / det,
        m02: (m.m01 * m.m12 - m.m11 * m.m02) / det,
        m10: -m.m10 / det,
        m11: m.m00 / det,
        m12: (m.m10 * m.m02 - m.m00 * m.m12) / det,
    })
}

/// `makeImageFillLocalMatrix` (`images.ts`), on the plain scale/rotate/translate products the
/// projection reads.
fn local_matrix(fill: &Fill, node: &SceneNode, img_w: f64, img_h: f64) -> Matrix {
    let mode = fill
        .image_scale_mode
        .value()
        .map(|mode| mode.as_str())
        .unwrap_or("FILL");
    let width = number(&node.width);
    let height = number(&node.height);
    if mode == "CROP" {
        if let Some(transform) = fill.image_transform.value()
            && let Some(inverse) = invert(transform)
        {
            return multiply(
                &multiply(&scaled(width, height), &inverse),
                &scaled(1.0 / img_w, 1.0 / img_h),
            );
        }
        return scaled(width / img_w, height / img_h);
    }
    let radians =
        fill.image_rotation.value().copied().unwrap_or(0.0) * std::f64::consts::PI / 180.0;
    let cos = radians.cos().abs();
    let sin = radians.sin().abs();
    let turned_w = img_w * cos + img_h * sin;
    let turned_h = img_w * sin + img_h * cos;
    // `size.width / imgW` with `size` the image's own size: 1, or NaN for a zero or non-finite
    // image dimension.
    let self_ratio = |span: f64| {
        if span.is_finite() && span != 0.0 {
            1.0
        } else {
            f64::NAN
        }
    };
    let turned = multiply(
        &multiply(
            &multiply(
                &translated(turned_w / 2.0, turned_h / 2.0),
                &rotated(radians),
            ),
            &translated(-img_w / 2.0, -img_h / 2.0),
        ),
        &scaled(self_ratio(img_w), self_ratio(img_h)),
    );
    if mode == "TILE" {
        let scale = fill
            .scale
            .value()
            .copied()
            .filter(|scale| *scale > 0.0)
            .unwrap_or(1.0);
        return multiply(&scaled(scale, scale), &turned);
    }
    let fit = mode == "FIT";
    let scale = if fit {
        (width / turned_w).min(height / turned_h)
    } else {
        (width / turned_w).max(height / turned_h)
    };
    multiply(
        &multiply(
            &translated(
                (width - turned_w * scale) / 2.0,
                (height - turned_h * scale) / 2.0,
            ),
            &scaled(scale, scale),
        ),
        &turned,
    )
}

/// `backgroundImagePlacement`: a crop or tile CSS can place, with the style it writes.
pub fn background_image_placement(
    graph: &Graph,
    node: &SceneNode,
) -> Option<(ImagePlacement, IndexMap<String, String>)> {
    let fill = first_fill(node)?;
    if !matches!(fill.type_, FillType::Image) || !fill.visible {
        return None;
    }
    if shader_of_paint(node, fill).is_some() {
        return None;
    }
    let hash = fill.image_hash.value()?;
    let mode = fill
        .image_scale_mode
        .value()
        .map(|mode| mode.as_str())
        .unwrap_or("FILL");
    if mode != "CROP" && mode != "TILE" {
        return None;
    }
    let data = bytes(graph, hash)?;
    let (_, natural_w, natural_h) = image_header(data)?;
    let matrix = local_matrix(fill, node, natural_w, natural_h);
    let straightened =
        matrix.m01.abs() < 1e-6 && matrix.m10.abs() < 1e-6 && matrix.m00 > 0.0 && matrix.m11 > 0.0;
    if !straightened {
        return None;
    }
    let url = image_data_url(data);
    let mut css = IndexMap::new();
    css.insert("background-image".to_owned(), format!("url(\"{url}\")"));
    css.insert(
        "background-size".to_owned(),
        format!(
            "{}px {}px",
            js_json::number_to_string(matrix.m00 * natural_w),
            js_json::number_to_string(matrix.m11 * natural_h)
        ),
    );
    css.insert(
        "background-position".to_owned(),
        format!(
            "{}px {}px",
            js_json::number_to_string(matrix.m02),
            js_json::number_to_string(matrix.m12)
        ),
    );
    css.insert(
        "background-repeat".to_owned(),
        if mode == "TILE" {
            "repeat"
        } else {
            "no-repeat"
        }
        .to_owned(),
    );
    Some((
        ImagePlacement {
            url,
            mode: mode.to_owned(),
        },
        css,
    ))
}

/// `addImageStyle`.
pub fn add_image_style(style: &mut Style, node: &SceneNode, placement: bool) {
    let Some(fill) = first_fill(node) else {
        return;
    };
    if !matches!(fill.type_, FillType::Image)
        || !fill.visible
        || shader_of_paint(node, fill).is_some()
    {
        return;
    }
    let width = number(&node.width);
    let height = number(&node.height);
    if width > 0.0 && height > 0.0 {
        style.insert(
            "aspect-ratio".to_owned(),
            format!(
                "{} / {}",
                js_json::number_to_string(width),
                js_json::number_to_string(height)
            ),
        );
    }
    if placement {
        return;
    }
    match fill.image_scale_mode.value().map(|mode| mode.as_str()) {
        Some("FIT") => {
            style.insert("object-fit".to_owned(), "contain".to_owned());
        }
        Some("FILL") => {
            style.insert("object-fit".to_owned(), "cover".to_owned());
        }
        Some("CROP" | "TILE") => {
            style.insert("object-fit".to_owned(), "cover".to_owned());
        }
        _ => {}
    }
}

/// Whether the layer draws through its first image fill (or the recorded source URL).
pub fn is_image(node: &SceneNode) -> bool {
    image_source_url_is_set(node)
        || first_fill(node).is_some_and(|fill| matches!(fill.type_, FillType::Image))
}

fn image_source_url_is_set(node: &SceneNode) -> bool {
    node.plugin_data
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .any(|entry| {
            text_of(Some(&entry.plugin_id)) == "pairdraw-dom-css"
                && text_of(Some(&entry.key)) == "image-source-url"
        })
}
