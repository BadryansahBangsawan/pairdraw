//! `backgroundPaint` (`packages/dom-css/src/import/background-pictures.ts`) as a driver op: the
//! fills and picture layers an element's `background` declarations paint. The computation is
//! `core_html_import::background`, the same port the HTML import uses; this module reads the style
//! and writes the result as the parity driver's value text.

use core_html_import::background::{BackgroundLayerPaint, Size, background_paint};
use dom_css_import::StyleMap;
use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::Fill;
use scene_graph::types::JsString;
use sg_script::read::{invalid, num};

type R<T> = Result<T, String>;

/// `DesignStyleDeclaration` as the maps the import uses: text values only.
fn style_map(style: &JsObject) -> StyleMap {
    let mut map = StyleMap::new();
    for (key, value) in style.iter() {
        if let JsValue::String(text) = value {
            map.insert(
                String::from_utf16_lossy(key),
                String::from_utf16_lossy(text),
            );
        }
    }
    map
}

/// The parity codec's text for a color and its fields.
fn color_text(color: &scene_graph::types::Color) -> String {
    format!(
        "{{\"r\":{},\"g\":{},\"b\":{},\"a\":{}}}",
        number(color.r),
        number(color.g),
        number(color.b),
        number(color.a)
    )
}

fn matrix_text(matrix: &scene_graph::types::Matrix) -> String {
    format!(
        "{{\"m00\":{},\"m01\":{},\"m02\":{},\"m10\":{},\"m11\":{},\"m12\":{}}}",
        number(matrix.m00),
        number(matrix.m01),
        number(matrix.m02),
        number(matrix.m10),
        number(matrix.m11),
        number(matrix.m12)
    )
}

fn text(value: &JsString) -> String {
    sg_script::encode::enc_units(&value.0)
}

/// One fill as JavaScript constructs it, in the key order its constructor uses.
fn fill_text(fill: &Fill) -> String {
    let kind = fill.type_.as_str();
    let mut fields: Vec<String> = vec![format!("\"type\":{}", text(&JsString::from(kind)))];
    if kind == "IMAGE" || kind == "VIDEO" {
        if let Some(hash) = fill.image_hash.value() {
            fields.push(format!("\"imageHash\":{}", text(hash)));
        }
        if let Some(mode) = fill.image_scale_mode.value() {
            fields.push(format!(
                "\"imageScaleMode\":{}",
                text(&JsString::from(mode.as_str()))
            ));
        }
        if let Some(transform) = fill.image_transform.value() {
            fields.push(format!("\"imageTransform\":{}", matrix_text(transform)));
        }
    }
    fields.push(format!("\"color\":{}", color_text(&fill.color)));
    if kind.starts_with("GRADIENT") {
        if let Some(stops) = fill.gradient_stops.value() {
            let stops: Vec<String> = stops
                .iter()
                .map(|stop| {
                    format!(
                        "{{\"color\":{},\"position\":{}}}",
                        color_text(&stop.color),
                        number(stop.position)
                    )
                })
                .collect();
            fields.push(format!("\"gradientStops\":[{}]", stops.join(",")));
        }
        if let Some(transform) = fill.gradient_transform.value() {
            fields.push(format!("\"gradientTransform\":{}", matrix_text(transform)));
        }
    }
    fields.push(format!("\"opacity\":{}", number(fill.opacity)));
    fields.push(format!("\"visible\":{}", fill.visible));
    format!("{{{}}}", fields.join(","))
}

fn number(value: f64) -> String {
    sg_script::encode::enc_num(value)
}

fn layer_text(layer: &BackgroundLayerPaint) -> String {
    let fill = fill_text(&layer.fill);
    match &layer.area {
        Some(area) => format!(
            "{{\"area\":{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}},\"fill\":{},\"picture\":{}}}",
            number(area.x),
            number(area.y),
            number(area.width),
            number(area.height),
            fill,
            layer.picture
        ),
        None => format!("{{\"fill\":{},\"picture\":{}}}", fill, layer.picture),
    }
}

fn op_number(op: sg_script::Op<'_>, key: &str) -> R<f64> {
    let Some(item) = sg_script::read::field(op, key) else {
        return Err(invalid(format!("\"{key}\" must be a number")));
    };
    let wrapper = vec![(js_value::units(key), item.clone())];
    num(&wrapper, key).map_err(|_| invalid(format!("\"{key}\" must be a number")))
}

fn op_style(op: sg_script::Op<'_>) -> R<JsObject> {
    let mut style = JsObject::new();
    match sg_script::read::field(op, "style") {
        None => {}
        Some(Json::Obj(entries)) => {
            for (key, value) in entries {
                let Json::Str(text) = value else {
                    return Err(invalid("\"style\" values must be text"));
                };
                style.insert(key, JsValue::String(text.clone()));
            }
        }
        Some(_) => return Err(invalid("\"style\" must be an object")),
    }
    Ok(style)
}

/// `backgroundPaint(graph, style, node)`: `{"fills":[...],"layers":[...]}`.
pub fn background_paint_op(g: &mut Graph, op: sg_script::Op<'_>) -> R<String> {
    let style = op_style(op)?;
    let width = op_number(op, "width")?;
    let height = op_number(op, "height")?;
    let paint = background_paint(g, &style_map(&style), Size { width, height })
        .map_err(|error| error.to_string())?;
    let fills: Vec<String> = paint.fills.iter().map(fill_text).collect();
    let layers: Vec<String> = paint.layers.iter().map(layer_text).collect();
    Ok(format!(
        "{{\"fills\":[{}],\"layers\":[{}]}}",
        fills.join(","),
        layers.join(",")
    ))
}
