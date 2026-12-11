//! The draw.io import helpers of `packages/core/src/io/formats/drawio/` that take plain values: `labelPositionOf`, `dashOf`, `lineColor` (on the shared `sg-color` crate), `labelFormat` (also on `sg-css`) and `shapeName`. Styles cross as marker JSON and are read as [`JsValue`], with V8's property reads and `Number.parseFloat`.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue, ops, units};

fn arg(value: &serde_json::Value) -> Result<JsValue, String> {
    js_value::from_marker_json(&value.to_string())
}

fn out(value: &JsValue) -> Result<serde_json::Value, String> {
    serde_json::from_str(&js_value::to_marker_json(value)).map_err(|e| e.to_string())
}

/// `style.values`. An array inherits `Array.prototype.values`, a function whose own properties
/// read as `undefined`, as an empty object's do.
fn values_of(style: &JsValue) -> Result<JsValue, String> {
    match style {
        JsValue::Array(_) => Ok(JsValue::Object(JsObject::new())),
        _ => ops::get(style, "values"),
    }
}

/// The font draw.io labels take when a style names none (`DEFAULT_FONT_FAMILY`, `paint.ts:14`).
const DEFAULT_FONT_FAMILY: &str = "Inter";
/// draw.io's default label size (`paint.ts:16`).
const DEFAULT_FONT_SIZE: f64 = 12.0;

fn not_a_function(what: &str) -> String {
    format!("TypeError: {what} is not a function")
}

/// draw.io shapes, by their `shape` value or stylesheet name (`SHAPES` in `shapes.ts`).
const SHAPES: [&str; 50] = [
    "rectangle",
    "label",
    "ellipse",
    "doubleEllipse",
    "rhombus",
    "triangle",
    "parallelogram",
    "trapezoid",
    "hexagon",
    "cylinder",
    "cylinder3",
    "datastore",
    "document",
    "process",
    "manualInput",
    "internalStorage",
    "step",
    "note",
    "folder",
    "cross",
    "singleArrow",
    "callout",
    "sumEllipse",
    "orEllipse",
    "mxgraph.flowchart.process",
    "mxgraph.flowchart.decision",
    "mxgraph.flowchart.terminator",
    "mxgraph.flowchart.start_1",
    "mxgraph.flowchart.start_2",
    "mxgraph.flowchart.on-page_reference",
    "mxgraph.flowchart.data",
    "mxgraph.flowchart.database",
    "mxgraph.flowchart.stored_data",
    "mxgraph.flowchart.direct_data",
    "mxgraph.flowchart.document",
    "mxgraph.flowchart.multi-document",
    "mxgraph.flowchart.predefined_process",
    "mxgraph.flowchart.manual_input",
    "mxgraph.flowchart.internal_storage",
    "mxgraph.flowchart.summing_function",
    "mxgraph.flowchart.or",
    "mxgraph.flowchart.extract_or_measurement",
    "mxgraph.flowchart.merge_or_storage",
    "mxgraph.basic.pentagon",
    "mxgraph.basic.octagon2",
    "mxgraph.basic.star",
    "mxgraph.basic.plus",
    "mxgraph.basic.rectCallout",
    "mxgraph.basic.oval_callout",
    // `SHAPE_NAMES` adds these to the keys of `SHAPES`.
    "text",
];
const EXTRA_SHAPE_NAMES: [&str; 3] = ["swimlane", "group", "image"];

/// Port of `labelPositionOf` (`packages/core/src/io/formats/drawio/edges.ts:83`).
pub fn label_position_of(x: f64) -> Result<Option<serde_json::Value>, String> {
    if x == 0.0 {
        return Ok(None);
    }
    let mut position = JsObject::new();
    let section = if x < 0.0 {
        "MIDDLE_TO_START"
    } else {
        "MIDDLE_TO_END"
    };
    position.insert("section", JsValue::string(section));
    // `Math.min(1, NaN)` is NaN.
    let offset = if x.is_nan() { x } else { x.abs().min(1.0) };
    position.insert("offset", JsValue::Number(offset));
    position.insert("offAxis", JsValue::string("NONE"));
    out(&JsValue::Object(position)).map(Some)
}

/// `Number.parseFloat(text)`: the longest decimal literal after leading white space, else NaN.
fn parse_float(text: &[u16]) -> f64 {
    let start = text
        .iter()
        .position(|&u| !char::from_u32(u32::from(u)).is_some_and(ops::is_js_space))
        .unwrap_or(text.len());
    let s: Vec<u8> = text[start..]
        .iter()
        .map_while(|&u| u8::try_from(u).ok().filter(u8::is_ascii))
        .collect();
    let mut i = 0;
    if matches!(s.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    let negative = s.first() == Some(&b'-');
    if s[i..].starts_with(b"Infinity") {
        return if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let digits = |from: usize| s[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let whole = digits(i);
    let mut end = i + whole;
    let mut fraction = 0;
    if s.get(end) == Some(&b'.') {
        fraction = digits(end + 1);
        if whole > 0 || fraction > 0 {
            end += 1 + fraction;
        }
    }
    if whole == 0 && fraction == 0 {
        return f64::NAN;
    }
    if matches!(s.get(end), Some(b'e' | b'E')) {
        let mut e = end + 1;
        if matches!(s.get(e), Some(b'+' | b'-')) {
            e += 1;
        }
        let exponent = digits(e);
        if exponent > 0 {
            end = e + exponent;
        }
    }
    let literal = String::from_utf8_lossy(&s[..end]);
    literal.parse().unwrap_or(f64::NAN)
}

fn is_space_unit(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(ops::is_js_space)
}

/// `text.split(/\s+/)`.
fn split_spaces(text: &[u16]) -> Vec<&[u16]> {
    if text.is_empty() {
        return vec![text];
    }
    let mut parts = Vec::new();
    let mut from = 0;
    let mut i = 0;
    while i < text.len() {
        if is_space_unit(text[i]) {
            parts.push(&text[from..i]);
            while i < text.len() && is_space_unit(text[i]) {
                i += 1;
            }
            from = i;
        } else {
            i += 1;
        }
    }
    parts.push(&text[from..]);
    parts
}

/// Port of `dashOf` (`packages/core/src/io/formats/drawio/paint.ts:77`).
pub fn dash_of(style: serde_json::Value, weight: f64) -> Result<serde_json::Value, String> {
    let style = arg(&style)?;
    let values = values_of(&style)?;
    let dashed = ops::get(&values, "dashed")?;
    if !ops::strict_equals(&dashed, &JsValue::string("1")) {
        return out(&JsValue::Array(Vec::new()));
    }
    let pattern = match ops::get(&values, "dashPattern")? {
        JsValue::Undefined | JsValue::Null => units("3 3"),
        JsValue::String(s) => s,
        _ => {
            return Err(not_a_function(
                "(style.values.dashPattern ?? \"3 3\").split",
            ));
        }
    };
    let dash = split_spaces(&pattern)
        .into_iter()
        .map(parse_float)
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| JsValue::Number(n * weight))
        .collect();
    out(&JsValue::Array(dash))
}

/// Port of `shapeName` (`packages/core/src/io/formats/drawio/shapes.ts:75`).
pub fn shape_name(style: serde_json::Value) -> Result<serde_json::Value, String> {
    let style = arg(&style)?;
    let shape = ops::get(&values_of(&style)?, "shape")?;
    if !ops::nullish(&shape) {
        return out(&shape);
    }
    let names = ops::get(&style, "names")?;
    ops::check_readable(&names, "find")?;
    let JsValue::Array(names) = names else {
        return Err(not_a_function("style.names.find"));
    };
    let known = |name: &&JsValue| match name {
        JsValue::String(s) => SHAPES
            .iter()
            .chain(EXTRA_SHAPE_NAMES.iter())
            .any(|known| units(known) == *s),
        _ => false,
    };
    match names.iter().find(known) {
        Some(name) => out(name),
        None => out(&JsValue::string("rectangle")),
    }
}

fn black() -> serde_json::Value {
    serde_json::json!({ "r": 0, "g": 0, "b": 0, "a": 1 })
}

/// `styleColor(style, key, BLACK)` (`paint.ts:19`) on `style.values`: `none` is null, `default`
/// and an absent value black. culori reads only strings, so any other value falls back to black.
fn style_color(values: &JsValue, key: &str) -> Result<Option<serde_json::Value>, String> {
    let value = ops::get(values, key)?;
    let JsValue::String(text) = &value else {
        return Ok(Some(black()));
    };
    if *text == units("default") {
        return Ok(Some(black()));
    }
    if *text == units("none") {
        return Ok(None);
    }
    let parsed = sg_color::try_parse_color(String::from_utf16_lossy(text), None)?;
    Ok(Some(parsed.unwrap_or_else(black)))
}

/// `styleNumber(style, key, fallback)` (`packages/drawio/src/style.ts:25`) on `style.values`.
fn style_number(values: &JsValue, key: &str, fallback: f64) -> Result<f64, String> {
    let value = ops::get(values, key)?;
    let text = if ops::nullish(&value) {
        Vec::new()
    } else {
        ops::to_js_string(&value)?
    };
    let number = parse_float(&text);
    Ok(if number.is_finite() { number } else { fallback })
}

/// Port of `lineColor` (`packages/core/src/io/formats/drawio/paint.ts:87`): `strokeColor`,
/// black by default.
pub fn line_color(style: serde_json::Value) -> Result<Option<serde_json::Value>, String> {
    style_color(&values_of(&arg(&style)?)?, "strokeColor")
}

/// `parseCSSFontFamily(value)` on a style value: `value?.trimStart()` throws for anything but a
/// string or nullish value. `sg-css` reads Rust text, so a lone surrogate becomes U+FFFD.
fn font_family(value: &JsValue) -> Result<Option<String>, String> {
    match value {
        JsValue::Undefined | JsValue::Null => Ok(None),
        JsValue::String(text) => {
            sg_css::parse_css_font_family(Some(String::from_utf16_lossy(text)))
        }
        _ => Err(not_a_function("value?.trimStart")),
    }
}

/// Port of `labelFormat` (`packages/core/src/io/formats/drawio/paint.ts:92`).
pub fn label_format(style: serde_json::Value) -> Result<serde_json::Value, String> {
    let style = arg(&style)?;
    let font_style = ops::to_int32(style_number(&values_of(&style)?, "fontStyle", 0.0)?);
    let size = style_number(&values_of(&style)?, "fontSize", DEFAULT_FONT_SIZE)?;
    let color = style_color(&values_of(&style)?, "fontColor")?.unwrap_or_else(black);
    let family = ops::get(&values_of(&style)?, "fontFamily")?;
    let family = font_family(&family)?.unwrap_or_else(|| DEFAULT_FONT_FAMILY.to_string());
    Ok(serde_json::json!({
        "bold": font_style & 1 != 0,
        "italic": font_style & 2 != 0,
        "underline": font_style & 4 != 0,
        "size": out(&JsValue::Number(size))?,
        "color": color,
        "family": family,
    }))
}

/// The FigJam shape-with-text type a draw.io shape name draws (`SHAPES` in `shapes.ts:30`), or
/// `None` for a stencil FigJam has no shape for.
pub fn shape_with_text_type(name: &str) -> Option<&'static str> {
    Some(match name {
        "rectangle" | "label" | "mxgraph.flowchart.process" => "SQUARE",
        "ellipse"
        | "doubleEllipse"
        | "mxgraph.flowchart.start_1"
        | "mxgraph.flowchart.start_2"
        | "mxgraph.flowchart.on-page_reference" => "ELLIPSE",
        "rhombus" | "mxgraph.flowchart.decision" => "DIAMOND",
        "triangle" | "mxgraph.flowchart.extract_or_measurement" => "TRIANGLE_UP",
        "mxgraph.flowchart.merge_or_storage" => "TRIANGLE_DOWN",
        "parallelogram" | "mxgraph.flowchart.data" => "PARALLELOGRAM_RIGHT",
        "trapezoid" => "TRAPEZOID",
        "hexagon" => "HEXAGON",
        "cylinder"
        | "cylinder3"
        | "datastore"
        | "mxgraph.flowchart.database"
        | "mxgraph.flowchart.stored_data" => "ENG_DATABASE",
        "mxgraph.flowchart.direct_data" => "ENG_QUEUE",
        "document" | "mxgraph.flowchart.document" => "DOCUMENT_SINGLE",
        "mxgraph.flowchart.multi-document" => "DOCUMENT_MULTIPLE",
        "process" | "mxgraph.flowchart.predefined_process" => "PREDEFINED_PROCESS",
        "manualInput" | "mxgraph.flowchart.manual_input" => "MANUAL_INPUT",
        "internalStorage" | "mxgraph.flowchart.internal_storage" => "INTERNAL_STORAGE",
        "step" => "CHEVRON",
        "note" => "ENG_FILE",
        "folder" => "ENG_FOLDER",
        "cross" | "mxgraph.basic.plus" => "PLUS",
        "singleArrow" => "ARROW_RIGHT",
        "callout" | "mxgraph.basic.rectCallout" | "mxgraph.basic.oval_callout" => "SPEECH_BUBBLE",
        "sumEllipse" | "mxgraph.flowchart.summing_function" => "SUMMING_JUNCTION",
        "orEllipse" | "mxgraph.flowchart.or" => "OR",
        "mxgraph.flowchart.terminator" => "ROUNDED_RECTANGLE",
        "mxgraph.basic.pentagon" => "PENTAGON",
        "mxgraph.basic.octagon2" => "OCTAGON",
        "mxgraph.basic.star" => "STAR",
        _ => return None,
    })
}

/// Whether `SHAPES` has `name` among its keys (the stencil test of `vertexKind`).
pub fn is_known_shape(name: &str) -> bool {
    SHAPES.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn float(text: &str) -> f64 {
        parse_float(&units(text))
    }

    #[test]
    fn parse_float_reads_prefixes() {
        assert_eq!(float("3px"), 3.0);
        assert_eq!(float(" .5"), 0.5);
        assert_eq!(float("1e3x"), 1000.0);
        assert_eq!(float("1e"), 1.0);
        assert_eq!(float("-Infinityx"), f64::NEG_INFINITY);
        assert!(float(".").is_nan());
        assert!(float("").is_nan());
        assert_eq!(float("5."), 5.0);
    }

    #[test]
    fn split_matches_js() {
        assert_eq!(split_spaces(&units(" 3  4 ")).len(), 4);
        assert_eq!(split_spaces(&units("")).len(), 1);
    }

    #[test]
    fn dash_scales_by_weight() -> Result<(), String> {
        let style =
            serde_json::json!({"names": [], "values": {"dashed": "1", "dashPattern": "2 0 x 4"}});
        assert_eq!(dash_of(style, 2.0)?, serde_json::json!([4, 8]));
        Ok(())
    }

    #[test]
    fn shape_name_falls_back() -> Result<(), String> {
        let style = serde_json::json!({"names": ["foo", "ellipse"], "values": {}});
        assert_eq!(shape_name(style)?, serde_json::json!("ellipse"));
        let style = serde_json::json!({"names": "x", "values": {}});
        assert!(shape_name(style).is_err());
        Ok(())
    }

    #[test]
    fn line_color_reads_stroke_color() {
        let style = |v: serde_json::Value| serde_json::json!({ "names": [], "values": v });
        let black = serde_json::json!({ "r": 0, "g": 0, "b": 0, "a": 1 });
        let red = line_color(style(serde_json::json!({ "strokeColor": "#f00" })));
        assert_eq!(
            red,
            Ok(Some(serde_json::json!({ "r": 1, "g": 0, "b": 0, "a": 1 })))
        );
        assert_eq!(
            line_color(style(serde_json::json!({ "strokeColor": "none" }))),
            Ok(None)
        );
        assert_eq!(line_color(style(serde_json::json!({}))), Ok(Some(black)));
        assert!(line_color(serde_json::json!(null)).is_err());
    }

    #[test]
    fn label_format_reads_the_font() -> Result<(), String> {
        // Expected values recorded from the TS original under Node (`cases.jsonl`).
        let style = |v: serde_json::Value| serde_json::json!({ "names": [], "values": v });
        let noto = style(
            serde_json::json!({"fontFamily": "'Noto Sans KR', sans-serif",
            "fontStyle": "3", "fontSize": "14", "fontColor": "#ff0000"}),
        );
        assert_eq!(
            label_format(noto)?,
            serde_json::json!({"bold": true, "italic": true, "underline": false, "size": 14,
                "color": {"r": 1, "g": 0, "b": 0, "a": 1}, "family": "Noto Sans KR"})
        );
        let reilly = style(
            serde_json::json!({"fontFamily": "\"O'Reilly\"", "fontStyle": "7",
            "fontSize": "9.5px", "fontColor": "none"}),
        );
        assert_eq!(
            label_format(reilly)?,
            serde_json::json!({"bold": true, "italic": true, "underline": true, "size": 9.5,
                "color": {"r": 0, "g": 0, "b": 0, "a": 1}, "family": "O'Reilly"})
        );
        assert!(label_format(serde_json::json!(null)).is_err());
        assert!(label_format(style(serde_json::json!({"fontFamily": 12}))).is_err());
        Ok(())
    }
}
