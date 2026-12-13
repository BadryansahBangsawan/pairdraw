//! The Rust port of the plain-value helpers of `packages/core/src/icons/`.
//!
//! Providers, the Iconify client and everything that takes a `SceneGraph` stay in TypeScript.
//! `scalePathInfos` runs on the shared `svgpath`, `sg-parse-path` and `core-svg-paint` crates; the
//! SVG extractors (`port/extract.rs`) on the element walkers of the shared `core-svg-element`.

#![forbid(unsafe_code)]

use core_svg_paint::normalize_svg_paint;
use ferrigura_jsmath::node::hypot;
use js_value::{JsValue, ops};
use serde_json::json;
use sg_parse_path::parse_svg_path;
use svgpath::SvgPath;

use crate::js;

use core_svg_element::extract;

fn value(arg: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&arg.to_string())
}

/// Port of `createPathStroke` (`packages/core/src/icons/path-style.ts:16`).
pub fn create_path_stroke(
    color: serde_json::Value,
    weight: f64,
    stroke_cap: String,
    stroke_join: String,
) -> Result<serde_json::Value, String> {
    let cap = match stroke_cap.as_str() {
        "round" => "ROUND",
        "square" => "SQUARE",
        _ => "NONE",
    };
    let join = match stroke_join.as_str() {
        "round" => "ROUND",
        "bevel" => "BEVEL",
        _ => "MITER",
    };
    Ok(json!({
        "type": "SOLID",
        "color": color,
        "weight": js::number(weight),
        "opacity": 1,
        "visible": true,
        "align": "CENTER",
        "cap": cap,
        "join": join,
    }))
}

/// Port of `parseIconName` (`packages/core/src/icons/provider.ts:44`).
pub fn parse_icon_name(name: String) -> Result<Option<serde_json::Value>, String> {
    let Some(colon) = name.find(':') else {
        return Ok(None);
    };
    if colon == 0 || colon == name.len() - 1 {
        return Ok(None);
    }
    Ok(Some(
        json!({ "prefix": &name[..colon], "iconName": &name[colon + 1..] }),
    ))
}

/// Port of `extractPathsFromElements` (`packages/core/src/icons/svg.ts:306`).
pub fn extract_paths_from_elements(
    elements: serde_json::Value,
    root_props: serde_json::Value,
) -> Result<Vec<serde_json::Value>, String> {
    // `rootProps = {}` applies to `undefined` only: `null` reaches `Object.entries` and throws.
    let root_props = match value(&root_props)? {
        JsValue::Undefined => JsValue::Object(js_value::JsObject::new()),
        props => props,
    };
    extract::paths_from_elements(&value(&elements)?, root_props)
}

/// Port of `extractSVGContent` (`packages/core/src/icons/svg.ts:317`).
pub fn extract_svg_content(svg_body: String) -> Result<serde_json::Value, String> {
    let (paths, texts) = extract::try_svg_content(&svg_body)?;
    Ok(json!({ "paths": paths, "texts": texts }))
}

/// Port of `isSVGPathShown` (`packages/core/src/icons/svg.ts:323`).
pub fn is_svg_path_shown(path: serde_json::Value) -> Result<bool, String> {
    let elements = ops::get(&value(&path)?, "elements")?;
    let items: Vec<JsValue> = match &elements {
        JsValue::Array(items) => items.clone(),
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => bytes
            .iter()
            .map(|b| JsValue::Number(f64::from(*b)))
            .collect(),
        JsValue::Undefined | JsValue::Null => {
            ops::check_readable(&elements, "every")?;
            Vec::new()
        }
        _ => return Err("TypeError: path.elements.every is not a function".into()),
    };
    for element in &items {
        if !ops::truthy(&ops::get(element, "visible")?) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Port of `extractPaths` (`packages/core/src/icons/svg.ts:328`).
pub fn extract_paths(svg_body: String) -> Result<Vec<serde_json::Value>, String> {
    extract::try_shown_paths(&svg_body)
}

/// `svgpath(d)` for `path.d`: a string parses; `undefined` and `null` throw reading `length`.
fn svg_path(d: &JsValue) -> Result<SvgPath, String> {
    match d {
        JsValue::String(units) => Ok(SvgPath::new(units)),
        JsValue::Undefined | JsValue::Null => {
            Err("TypeError: Cannot read properties of undefined (reading 'length')".into())
        }
        _ => Err("TypeError: Cannot read properties of undefined (reading 'trim')".into()),
    }
}

/// `path.transform` when `transform && transform !== 'none'` applies it.
fn applied_transform(path: &JsValue) -> Result<Option<String>, String> {
    let transform = ops::get(path, "transform")?;
    if !ops::truthy(&transform) {
        return Ok(None);
    }
    match transform {
        JsValue::String(units) if units != js_value::units("none") => {
            Ok(Some(String::from_utf16_lossy(&units)))
        }
        JsValue::String(_) => Ok(None),
        _ => Err("TypeError: transformString.split is not a function".into()),
    }
}

/// `transformStrokeScale` (`packages/core/src/icons/svg.ts:359`).
fn transform_stroke_scale(transform: Option<&str>) -> f64 {
    let Some(transform) = transform else {
        return 1.0;
    };
    let mut probe = SvgPath::new(&js_value::units("M0 0 L1 0 M0 0 L0 1"));
    probe.transform(transform).abs();
    let points: Vec<(f64, f64)> = probe
        .segments
        .iter()
        .filter(|s| s.cmd == b'M' || s.cmd == b'L')
        .map(|s| {
            let at = |i: usize| s.params.get(i).copied().unwrap_or(f64::NAN);
            (at(0), at(1))
        })
        .collect();
    if points.len() < 4 {
        return 1.0;
    }
    let x_scale = hypot(points[1].0 - points[0].0, points[1].1 - points[0].1);
    let y_scale = hypot(points[3].0 - points[2].0, points[3].1 - points[2].1);
    js_min(x_scale, y_scale)
}

/// `Math.min(a, b)`: NaN wins, and -0 is below 0.
fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// `normalizeSVGPaint(value)`: `null` stays `null`; anything but a string throws on `trim`.
fn paint(value: &JsValue) -> Result<Option<String>, String> {
    match value {
        JsValue::Null => Ok(None),
        JsValue::String(units) => Ok(normalize_svg_paint(
            Some(&String::from_utf16_lossy(units)),
            None,
        )),
        _ => Err("TypeError: value.trim is not a function".into()),
    }
}

/// Port of `scalePathInfos` (`packages/core/src/icons/svg.ts:379`).
pub fn scale_path_infos(
    path_infos: serde_json::Value,
    scale_x: f64,
    scale_y: f64,
    offset_x: Option<f64>,
    offset_y: Option<f64>,
) -> Result<serde_json::Value, String> {
    let (offset_x, offset_y) = (offset_x.unwrap_or(0.0), offset_y.unwrap_or(0.0));
    if path_infos.is_null() {
        return Err("TypeError: Cannot read properties of null (reading 'map')".into());
    }
    if path_infos
        .as_object()
        .is_some_and(|object| object.len() == 1 && object.get("$undefined").is_some())
    {
        return Err("TypeError: Cannot read properties of undefined (reading 'map')".into());
    }
    let Some(path_infos) = path_infos.as_array() else {
        return Err("TypeError: pathInfos.map is not a function".into());
    };
    let mut out = Vec::with_capacity(path_infos.len());
    for raw in path_infos {
        let path = value(raw)?;
        let mut transformed = svg_path(&ops::get(&path, "d")?)?;
        let transform = applied_transform(&path)?;
        if let Some(transform) = &transform {
            transformed.transform(transform);
        }
        if scale_x != 1.0 || scale_y != 1.0 {
            transformed.scale(scale_x, Some(scale_y));
        }
        if offset_x != 0.0 || offset_y != 0.0 {
            transformed.translate(offset_x, Some(offset_y));
        }
        // Arcs become curves before rounding, as `parseSVGPath` would turn them anyway.
        transformed.abs();
        svgpath::unshort(&mut transformed.segments);
        svgpath::unarc(&mut transformed.segments);
        let scaled_d = transformed.round(2).to_js_string();
        let fill = paint(&ops::get(&path, "fill")?)?;
        let stroke = paint(&ops::get(&path, "stroke")?)?;
        let field = |key: &str| raw.get(key).cloned().unwrap_or_else(js::undefined);
        let vector_network = parse_svg_path(
            scaled_d,
            field("fillRule"),
            json!({ "includeOpenRegions": fill.is_some() && stroke.is_none() }),
        )?;
        let stroke_width = ops::to_number(&ops::get(&path, "strokeWidth")?)?
            * transform_stroke_scale(transform.as_deref())
            * js_min(scale_x, scale_y);
        out.push(json!({
            "vectorNetwork": vector_network,
            "fill": fill,
            "stroke": stroke,
            "strokeWidth": js::number(stroke_width),
            "strokeCap": field("strokeCap"),
            "strokeJoin": field("strokeJoin"),
        }));
    }
    Ok(serde_json::Value::Array(out))
}

/// Port of `buildIconData` (`packages/core/src/icons/svg.ts:336`): an Iconify icon at `size`,
/// rendered by `iconToSVG`, its paths extracted and scaled into the icon box.
pub fn build_icon_data(
    icon: serde_json::Value,
    prefix: String,
    icon_name: String,
    size: f64,
) -> Result<serde_json::Value, String> {
    let rendered = core_svg_element::icon_data::iconify_svg(&value(&icon)?)?;
    let [x, y, width, height] = rendered.view_box;
    let scale = js_min(size / width, size / height);
    let offset_x = -x * scale + (size - width * scale) / 2.0;
    let offset_y = -y * scale + (size - height * scale) / 2.0;
    let paths = extract_paths(rendered.body)?;
    let paths = scale_path_infos(
        serde_json::Value::Array(paths),
        scale,
        scale,
        Some(offset_x),
        Some(offset_y),
    )?;
    Ok(json!({
        "prefix": prefix,
        "name": icon_name,
        "width": js::number(size),
        "height": js::number(size),
        "paths": paths,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_icon_names() {
        assert_eq!(
            parse_icon_name("mdi:home".into()),
            Ok(Some(json!({"prefix": "mdi", "iconName": "home"})))
        );
        assert_eq!(parse_icon_name(":home".into()), Ok(None));
        assert_eq!(parse_icon_name("mdi:".into()), Ok(None));
    }

    #[test]
    fn shows_paths_with_visible_elements() {
        let shown = json!({"elements": [{"visible": true}, {"visible": 1}]});
        assert_eq!(is_svg_path_shown(shown), Ok(true));
        let hidden = json!({"elements": [{"visible": true}, {"visible": false}]});
        assert_eq!(is_svg_path_shown(hidden), Ok(false));
        assert!(is_svg_path_shown(json!({})).is_err());
    }

    #[test]
    fn scales_stroke_width_with_transform_and_scale() {
        let path = json!({
            "d": "M0 0L10 0", "fill": "red", "stroke": null, "strokeWidth": 2,
            "strokeCap": "round", "strokeJoin": "miter", "fillRule": "NONZERO",
            "transform": "scale(2)", "elements": []
        });
        let out = scale_path_infos(json!([path]), 0.5, 0.25, None, None).unwrap_or_default();
        assert_eq!(out[0]["strokeWidth"].as_f64(), Some(1.0));
        assert_eq!(out[0]["fill"], json!("red"));
        assert_eq!(out[0]["strokeCap"], json!("round"));
        assert!(scale_path_infos(json!([{"fill": null}]), 1.0, 1.0, None, None).is_err());
    }

    #[test]
    fn extracts_shapes_text_and_clips() {
        let svg = r##"<g id="g" opacity="0.5" clip-path="url(#c)"><circle cx="2" cy="2" r="1"/></g>
            <clipPath id="c"><rect width="4" height="4"/></clipPath>
            <text x="1" y="2">Hi <tspan dy="3">there</tspan></text>"##;
        let content = extract_svg_content(svg.into()).unwrap_or_default();
        let paths = content["paths"].as_array().cloned().unwrap_or_default();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0]["d"], json!("M1,2A1,1,0,1,0,3,2A1,1,0,1,0,1,2Z"));
        assert_eq!(paths[0]["elements"][0]["name"], json!("g"));
        assert_eq!(
            paths[0]["clipPaths"][0]["paths"][0]["d"],
            json!("M0,0H4V4H0Z")
        );
        let texts = content["texts"].as_array().cloned().unwrap_or_default();
        assert_eq!(texts[0]["pieces"][1]["runs"][0]["text"], json!("there"));
        assert_eq!(texts[0]["pathIndex"], json!(1));
        assert_eq!(extract_paths("<path".into()), Ok(Vec::new()));
    }

    #[test]
    fn extracts_paths_from_elements() {
        let elements =
            json!([{ "type": "path", "props": { "body": "M0 0h1v1z" }, "children": [] }]);
        let props = json!({ "strokeWidth": 2, "stroke": "red" });
        let paths = extract_paths_from_elements(elements.clone(), props).unwrap_or_default();
        assert_eq!(paths[0]["d"], json!("M0 0h1v1z"));
        assert_eq!(paths[0]["strokeWidth"], json!(2));
        assert!(extract_paths_from_elements(elements, json!(null)).is_err());
        let bad = json!([{ "type": "a:b:c", "props": {}, "children": [] }]);
        assert!(
            extract_paths_from_elements(bad, js::undefined())
                .is_err_and(|e| e.starts_with("DOMException"))
        );
    }
}
