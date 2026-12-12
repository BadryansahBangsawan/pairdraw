//! Rust port of `rust/parity/yoga/index.ts`: a JSON op script builds a tree in `shared/yoga`,
//! lays it out, and returns the computed layouts and measure calls.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map, Value, json};
use yoga::algorithm::calculate::calculate_layout;
use yoga::enums::{
    Align, Dimension, Direction, Display, Edge, FlexDirection, Gutter, Justify, MeasureMode,
    Overflow, PhysicalEdge, PositionType, Wrap,
};
use yoga::style::{GridLine, GridTrackSize, StyleLength, StyleSizeLength};
use yoga::{Config, NodeId, Size, Tree};

type Calls = Rc<RefCell<Vec<Value>>>;

fn number(key: &str, value: &Value) -> Result<f32, String> {
    value
        .as_f64()
        .map(|n| n as f32)
        .ok_or_else(|| format!("Invalid {key}"))
}

/// The JS wrapper's `dispatchSetter` for a length-percentage value.
fn length(key: &str, setter: &str, value: &Value) -> Result<StyleLength, String> {
    let _ = key;
    let setter_name = format!("set{setter}");
    if let Some(n) = value.as_f64() {
        return Ok(StyleLength::points(n as f32));
    }
    match value {
        Value::String(text) => {
            if text == "auto" {
                return Ok(StyleLength::auto());
            }
            if text.starts_with("max-content")
                || text.starts_with("fit-content")
                || text.starts_with("stretch")
            {
                return Err(format!(
                    "Failed to execute \"{setter_name}\": Unsupported unit '{text}'"
                ));
            }
            let (unit_percent, number_text) = if let Some(percent) = text.strip_suffix('%') {
                (true, percent)
            } else {
                (false, text.as_str())
            };
            let parsed = parse_float(number_text);
            if parsed.is_nan() {
                return Err(format!("Invalid value {text} for {setter_name}"));
            }
            Ok(if unit_percent {
                StyleLength::percent(parsed)
            } else {
                StyleLength::points(parsed)
            })
        }
        Value::Bool(boolean) => Err(format!("Invalid value {boolean} for {setter_name}")),
        Value::Null => Err("Cannot read properties of null (reading 'unit')".to_string()),
        Value::Array(_) | Value::Object(_) => Err(format!(
            "Failed to execute \"{setter_name}\": Unsupported unit '[object Object]'"
        )),
        Value::Number(_) => Ok(StyleLength::points(0.0)),
    }
}

/// JS `Number(value)` for the wasm numeric parameters (travels through `js-value`'s V8 rules).
fn js_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Bool(boolean) => f64::from(u8::from(*boolean)),
        Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
        Value::String(text) => {
            js_value::ops::string_to_number(&text.encode_utf16().collect::<Vec<_>>())
        }
        Value::Array(items) => match items.as_slice() {
            [] => 0.0,
            [single] => js_number(single),
            _ => f64::NAN,
        },
        Value::Object(_) => f64::NAN,
    }
}

/// The driver's `ensureSize`/`ensureLength` type gate.
fn ensure_type(key: &str, value: &Value) -> Result<(), String> {
    if value.is_number() || value.is_string() {
        Ok(())
    } else {
        Err(format!("Invalid {key}"))
    }
}

/// JS `parseFloat`: the longest numeric prefix, or NaN.
fn parse_float(text: &str) -> f32 {
    let trimmed = text.trim_start();
    let end = trimmed
        .bytes()
        .take_while(|byte| {
            byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+' | b'e' | b'E')
        })
        .count();
    trimmed[..end].parse::<f32>().unwrap_or(f32::NAN)
}

/// The JS wrapper's `dispatchSetter` for a size value (the keywords it accepts).
/// `set` + the key with its first letter uppercased.
fn setter_suffix(key: &str) -> String {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The JS wrapper's `dispatchSetter` for a size value (the keywords it accepts).
fn size_length(key: &str, value: &Value) -> Result<StyleSizeLength, String> {
    let setter_name = format!("set{}", setter_suffix(key));
    if let Some(n) = value.as_f64() {
        return Ok(StyleSizeLength::points(n as f32));
    }
    match value {
        Value::String(text) => match text.as_str() {
            "auto" => Ok(StyleSizeLength::auto()),
            "max-content" => Ok(StyleSizeLength::max_content()),
            "fit-content" => Ok(StyleSizeLength::fit_content()),
            "stretch" => Ok(StyleSizeLength::of_stretch()),
            _ => {
                let (unit_percent, number_text) = if let Some(percent) = text.strip_suffix('%') {
                    (true, percent)
                } else {
                    (false, text.as_str())
                };
                let parsed = parse_float(number_text);
                if parsed.is_nan() {
                    return Err(format!("Invalid value {text} for {setter_name}"));
                }
                Ok(if unit_percent {
                    StyleSizeLength::percent(parsed)
                } else {
                    StyleSizeLength::points(parsed)
                })
            }
        },
        Value::Bool(boolean) => Err(format!("Invalid value {boolean} for {setter_name}")),
        Value::Null => Err("Cannot read properties of null (reading 'unit')".to_string()),
        Value::Array(_) | Value::Object(_) => Err(format!(
            "Failed to execute \"{setter_name}\": Unsupported unit '[object Object]'"
        )),
        Value::Number(_) => Ok(StyleSizeLength::points(0.0)),
    }
}

fn edge(name: &str) -> Option<Edge> {
    Some(match name {
        "Left" => Edge::Left,
        "Top" => Edge::Top,
        "Right" => Edge::Right,
        "Bottom" => Edge::Bottom,
        "Start" => Edge::Start,
        "End" => Edge::End,
        "Horizontal" => Edge::Horizontal,
        "Vertical" => Edge::Vertical,
        "All" => Edge::All,
        _ => return None,
    })
}

fn gutter(name: &str) -> Option<Gutter> {
    Some(match name {
        "Column" => Gutter::Column,
        "Row" => Gutter::Row,
        "All" => Gutter::All,
        _ => return None,
    })
}

fn flex_direction(name: &str) -> Option<FlexDirection> {
    Some(match name {
        "Column" => FlexDirection::Column,
        "ColumnReverse" => FlexDirection::ColumnReverse,
        "Row" => FlexDirection::Row,
        "RowReverse" => FlexDirection::RowReverse,
        _ => return None,
    })
}

fn justify(name: &str) -> Option<Justify> {
    Some(match name {
        "Auto" => Justify::Auto,
        "FlexStart" => Justify::FlexStart,
        "Center" => Justify::Center,
        "FlexEnd" => Justify::FlexEnd,
        "SpaceBetween" => Justify::SpaceBetween,
        "SpaceAround" => Justify::SpaceAround,
        "SpaceEvenly" => Justify::SpaceEvenly,
        "Stretch" => Justify::Stretch,
        "Start" => Justify::Start,
        "End" => Justify::End,
        _ => return None,
    })
}

fn align(name: &str) -> Option<Align> {
    Some(match name {
        "Auto" => Align::Auto,
        "FlexStart" => Align::FlexStart,
        "Center" => Align::Center,
        "FlexEnd" => Align::FlexEnd,
        "Stretch" => Align::Stretch,
        "Baseline" => Align::Baseline,
        "SpaceBetween" => Align::SpaceBetween,
        "SpaceAround" => Align::SpaceAround,
        "SpaceEvenly" => Align::SpaceEvenly,
        "Start" => Align::Start,
        "End" => Align::End,
        _ => return None,
    })
}

fn required_id<'a>(op: &'a Value, key: &str, message: &str) -> Result<&'a str, String> {
    match op.get(key).and_then(Value::as_str) {
        Some(id) if !id.is_empty() => Ok(id),
        _ => Err(message.to_string()),
    }
}

fn enum_name<'a>(key: &str, value: &'a Value) -> Result<&'a str, String> {
    value
        .as_str()
        .ok_or_else(|| format!("enum {key} needs a name"))
}

fn unknown_enum(enum_name: &str, value: &str) -> String {
    format!("Unknown {enum_name} value {value}")
}

fn direction_name(name: &str) -> Option<Direction> {
    Some(match name {
        "Inherit" => Direction::Inherit,
        "LTR" | "Ltr" => Direction::Ltr,
        "RTL" | "Rtl" => Direction::Rtl,
        _ => return None,
    })
}

fn display_name(name: &str) -> Option<Display> {
    Some(match name {
        "Flex" => Display::Flex,
        "None" => Display::None,
        "Contents" => Display::Contents,
        "Grid" => Display::Grid,
        _ => return None,
    })
}

fn overflow_name(name: &str) -> Option<Overflow> {
    Some(match name {
        "Visible" => Overflow::Visible,
        "Hidden" => Overflow::Hidden,
        "Scroll" => Overflow::Scroll,
        _ => return None,
    })
}

fn wrap_name(name: &str) -> Option<Wrap> {
    Some(match name {
        "NoWrap" => Wrap::NoWrap,
        "Wrap" => Wrap::Wrap,
        "WrapReverse" => Wrap::WrapReverse,
        _ => return None,
    })
}

fn position_type_name(name: &str) -> Option<PositionType> {
    Some(match name {
        "Static" => PositionType::Static,
        "Relative" => PositionType::Relative,
        "Absolute" => PositionType::Absolute,
        _ => return None,
    })
}

/// A `GridTrackSize` sizing function as the driver's `trackValue` sends it: a bare number, a CSS
/// string, or a `{type, value}` record (`fr` becomes the stretch sizing function).
fn sizing_function(value: &Value) -> Result<StyleSizeLength, String> {
    if let Some(n) = value.as_f64() {
        return Ok(StyleSizeLength::points(n as f32));
    }
    if let Some(text) = value.as_str() {
        return size_length("grid track", &Value::String(text.to_string()));
    }
    let record = value
        .as_object()
        .ok_or_else(|| "Invalid grid track".to_string())?;
    let kind = record
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| "grid track needs a type".to_string())?;
    match kind {
        "points" => Ok(StyleSizeLength::points(js_number(
            record.get("value").unwrap_or(&Value::Null),
        ) as f32)),
        "percent" => Ok(StyleSizeLength::percent(js_number(
            record.get("value").unwrap_or(&Value::Null),
        ) as f32)),
        "fr" => Ok(StyleSizeLength::stretch(
            js_number(record.get("value").unwrap_or(&Value::Null)) as f32,
        )),
        "auto" => Ok(StyleSizeLength::auto()),
        other => Err(format!("Invalid grid track type {other}")),
    }
}

fn track(value: &Value) -> Result<GridTrackSize, String> {
    if let Some(n) = value.as_f64() {
        return Ok(GridTrackSize::length(n as f32));
    }
    let record = value
        .as_object()
        .ok_or_else(|| "Invalid grid track".to_string())?;
    let kind = record
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| "grid track needs a type".to_string())?;
    match kind {
        "points" => Ok(GridTrackSize::length(
            js_number(record.get("value").unwrap_or(&Value::Null)) as f32,
        )),
        "percent" => Ok(GridTrackSize::percent(js_number(
            record.get("value").unwrap_or(&Value::Null),
        ) as f32)),
        "fr" => Ok(GridTrackSize::fr(
            js_number(record.get("value").unwrap_or(&Value::Null)) as f32,
        )),
        "auto" => Ok(GridTrackSize::auto()),
        "minmax" => Ok(GridTrackSize::minmax(
            sizing_function(record.get("min").unwrap_or(&Value::Null))?,
            sizing_function(record.get("max").unwrap_or(&Value::Null))?,
        )),
        other => Err(format!("Invalid grid track type {other}")),
    }
}

fn grid_line(value: &Value) -> Result<GridLine, String> {
    if let Some(text) = value.as_str()
        && let Some(span) = text.strip_prefix("span:")
    {
        let span = span.parse::<f64>().unwrap_or(f64::NAN);
        return Ok(GridLine::span(yoga::style::js_to_int32(span)));
    }
    // The wrapper forwards the value to the wasm `int32_t` parameter, whose JS conversion is
    // `Number(value) | 0`: a non-numeric string becomes NaN and then 0, not an error.
    Ok(GridLine::from_integer(yoga::style::js_to_int32(js_number(
        value,
    ))))
}

macro_rules! set_enum {
    ($style:ident, $setting:ident, $parser:ident, $enum_name:literal, $value:expr, $key:expr) => {{
        let name = enum_name($key, $value)?;
        $style.$setting($parser(name).ok_or_else(|| unknown_enum($enum_name, name))?);
    }};
}

fn apply_style(
    tree: &mut Tree<'static>,
    id: NodeId,
    style: &Map<String, Value>,
) -> Result<(), String> {
    for (key, value) in style {
        let Some(node) = tree.node_mut(id) else {
            return Err("missing node".into());
        };
        let style = node.style_mut();
        match key.as_str() {
            "width" => style.set_dimension(Dimension::Width, {
                ensure_type("width", value)?;
                size_length("width", value)?
            }),
            "height" => style.set_dimension(Dimension::Height, {
                ensure_type("height", value)?;
                size_length("height", value)?
            }),
            "minWidth" => style.set_min_dimension(Dimension::Width, {
                ensure_type("minWidth", value)?;
                size_length("minWidth", value)?
            }),
            "minHeight" => style.set_min_dimension(Dimension::Height, {
                ensure_type("minHeight", value)?;
                size_length("minHeight", value)?
            }),
            "maxWidth" => style.set_max_dimension(Dimension::Width, {
                ensure_type("maxWidth", value)?;
                size_length("maxWidth", value)?
            }),
            "maxHeight" => style.set_max_dimension(Dimension::Height, {
                ensure_type("maxHeight", value)?;
                size_length("maxHeight", value)?
            }),
            "flexBasis" => style.set_flex_basis({
                ensure_type("flexBasis", value)?;
                size_length("flexBasis", value)?
            }),
            "flex" => style.set_flex(yoga::FloatOptional::new({
                ensure_type("flex", value)?;
                number("flex", value)?
            })),
            "flexGrow" => style.set_flex_grow(yoga::FloatOptional::new({
                ensure_type("flexGrow", value)?;
                number("flexGrow", value)?
            })),
            "flexShrink" => style.set_flex_shrink(yoga::FloatOptional::new({
                ensure_type("flexShrink", value)?;
                number("flexShrink", value)?
            })),
            "aspectRatio" => style.set_aspect_ratio(yoga::FloatOptional::new({
                ensure_type("aspectRatio", value)?;
                number("aspectRatio", value)?
            })),
            "direction" => set_enum!(
                style,
                set_direction,
                direction_name,
                "Direction",
                value,
                key
            ),
            "flexDirection" => set_enum!(
                style,
                set_flex_direction,
                flex_direction,
                "FlexDirection",
                value,
                key
            ),
            "justifyContent" => {
                set_enum!(style, set_justify_content, justify, "Justify", value, key)
            }
            "justifyItems" => set_enum!(style, set_justify_items, justify, "Justify", value, key),
            "justifySelf" => set_enum!(style, set_justify_self, justify, "Justify", value, key),
            "alignItems" => set_enum!(style, set_align_items, align, "Align", value, key),
            "alignSelf" => set_enum!(style, set_align_self, align, "Align", value, key),
            "alignContent" => set_enum!(style, set_align_content, align, "Align", value, key),
            "flexWrap" => set_enum!(style, set_flex_wrap, wrap_name, "Wrap", value, key),
            "positionType" => set_enum!(
                style,
                set_position_type,
                position_type_name,
                "PositionType",
                value,
                key
            ),
            "display" => set_enum!(style, set_display, display_name, "Display", value, key),
            "overflow" => set_enum!(style, set_overflow, overflow_name, "Overflow", value, key),
            "widthStretch" => {
                if value.as_bool() == Some(true) {
                    style.set_dimension(Dimension::Width, StyleSizeLength::of_stretch());
                }
            }
            "heightStretch" => {
                if value.as_bool() == Some(true) {
                    style.set_dimension(Dimension::Height, StyleSizeLength::of_stretch());
                }
            }
            "gridTemplateColumns" => {
                let tracks = value
                    .as_array()
                    .ok_or_else(|| "gridTemplateColumns needs an array".to_string())?
                    .iter()
                    .map(track)
                    .collect::<Result<Vec<_>, _>>()?;
                style.set_grid_template_columns(tracks);
            }
            "gridTemplateRows" => {
                let tracks = value
                    .as_array()
                    .ok_or_else(|| "gridTemplateRows needs an array".to_string())?
                    .iter()
                    .map(track)
                    .collect::<Result<Vec<_>, _>>()?;
                style.set_grid_template_rows(tracks);
            }
            "gridAutoColumns" => {
                let tracks = value
                    .as_array()
                    .ok_or_else(|| "gridAutoColumns needs an array".to_string())?
                    .iter()
                    .map(track)
                    .collect::<Result<Vec<_>, _>>()?;
                style.set_grid_auto_columns(tracks);
            }
            "gridAutoRows" => {
                let tracks = value
                    .as_array()
                    .ok_or_else(|| "gridAutoRows needs an array".to_string())?
                    .iter()
                    .map(track)
                    .collect::<Result<Vec<_>, _>>()?;
                style.set_grid_auto_rows(tracks);
            }
            "left" => {
                ensure_type("left", value)?;
                style.set_position(Edge::Left, length("left", "Position", value)?)
            }
            "top" => {
                ensure_type("top", value)?;
                style.set_position(Edge::Top, length("top", "Position", value)?)
            }
            "right" => {
                ensure_type("right", value)?;
                style.set_position(Edge::Right, length("right", "Position", value)?)
            }
            "bottom" => {
                ensure_type("bottom", value)?;
                style.set_position(Edge::Bottom, length("bottom", "Position", value)?)
            }
            "gridColumnStart" => style.set_grid_column_start(grid_line(value)?),
            "gridColumnEnd" => style.set_grid_column_end(grid_line(value)?),
            "gridRowStart" => style.set_grid_row_start(grid_line(value)?),
            "gridRowEnd" => style.set_grid_row_end(grid_line(value)?),
            _ => {
                if let Some(edge_name) = key
                    .strip_prefix("margin")
                    .filter(|rest| edge(rest).is_some())
                {
                    let edge = edge(edge_name).ok_or_else(|| "bad edge".to_string())?;
                    ensure_type(key, value)?;
                    if value.as_str() == Some("auto") {
                        let auto = StyleLength::auto();
                        style.set_margin(edge, auto);
                    } else {
                        style.set_margin(edge, length(key, "Margin", value)?);
                    }
                } else if let Some(edge_name) = key
                    .strip_prefix("padding")
                    .filter(|rest| edge(rest).is_some())
                {
                    let edge = edge(edge_name).ok_or_else(|| "bad edge".to_string())?;
                    ensure_type(key, value)?;
                    style.set_padding(edge, length(key, "Padding", value)?);
                } else if let Some(edge_name) = key
                    .strip_prefix("border")
                    .filter(|rest| edge(rest).is_some())
                {
                    let edge = edge(edge_name).ok_or_else(|| "bad edge".to_string())?;
                    ensure_type(key, value)?;
                    // `setBorder` ignores anything that is not a number (the JS wrapper only
                    // forwards numbers), unlike the other edge setters.
                    if let Some(n) = value.as_f64() {
                        style.set_border(edge, StyleLength::points(n as f32));
                    }
                } else if let Some(edge_name) = key
                    .strip_prefix("position")
                    .filter(|rest| edge(rest).is_some())
                {
                    let edge = edge(edge_name).ok_or_else(|| "bad edge".to_string())?;
                    ensure_type(key, value)?;
                    style.set_position(edge, length(key, "Position", value)?);
                } else if let Some(gap_name) = key.strip_prefix("gap") {
                    if gap_name.is_empty() {
                        return Err(format!("Unknown style property {key}"));
                    }
                    let gutter_name =
                        gutter(gap_name).ok_or_else(|| format!("Unknown gutter {key}"))?;
                    ensure_type(key, value)?;
                    style.set_gap(gutter_name, length(key, "Gap", value)?);
                } else if key == "gridTemplateColumns"
                    || key == "gridTemplateRows"
                    || key == "gridAutoColumns"
                    || key == "gridAutoRows"
                {
                    unreachable!()
                } else {
                    return Err(format!("Unknown style property {key}"));
                }
            }
        }
    }
    Ok(())
}

type MeasureFunction = fn(f32, f32) -> (f32, f32);

fn measure_kind(kind: &str) -> Result<MeasureFunction, String> {
    Ok(match kind {
        "halfWidth" => |width, _height| (width / 2.0 + 3.0, 11.0),
        "constant" => |_width, _height| (17.0, 9.0),
        "aspect" => |width, _height| (width, width / 2.0),
        "heightOnly" => |_width, height| (5.0, height),
        other => return Err(format!("unknown measure kind {other}")),
    })
}

fn computed_layout(tree: &Tree<'_>, id: NodeId) -> Value {
    let Some(node) = tree.node(id) else {
        return Value::Null;
    };
    let layout = node.layout();
    let mut map = Map::new();
    map.insert("left".into(), json!(layout.position(PhysicalEdge::Left)));
    map.insert("right".into(), json!(layout.position(PhysicalEdge::Right)));
    map.insert("top".into(), json!(layout.position(PhysicalEdge::Top)));
    map.insert(
        "bottom".into(),
        json!(layout.position(PhysicalEdge::Bottom)),
    );
    map.insert("width".into(), json!(layout.dimension(Dimension::Width)));
    map.insert("height".into(), json!(layout.dimension(Dimension::Height)));
    Value::Object(map)
}

/// The Rust port of `runYogaScript`.
pub fn run_yoga_script(script_json: String) -> Result<String, String> {
    let Ok(script) = serde_json::from_str::<Vec<Value>>(&script_json) else {
        return Ok(
            json!({"results": [{"err": "Invalid script JSON"}], "measureCalls": []}).to_string(),
        );
    };
    let mut results: Vec<Value> = Vec::new();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_ops(script, &mut results)
    }));
    match outcome {
        Ok(Ok(calls)) => {
            let value = json!({"results": results, "measureCalls": calls});
            Ok(stringify_js(&value))
        }
        Ok(Err(())) | Err(_) => {
            // The wasm build aborts on the same assertion; the driver reports the same marker.
            results.push(json!({"err": "Yoga aborted"}));
            Ok(stringify_js(
                &json!({"results": results, "measureCalls": []}),
            ))
        }
    }
}

fn run_ops(script: Vec<Value>, results: &mut Vec<Value>) -> Result<Vec<Value>, ()> {
    let mut tree: Tree<'static> = Tree::new(Config::default());
    let mut nodes: Vec<(String, NodeId)> = Vec::new();
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));

    for op in script {
        let result = (|| -> Result<NodeId, String> {
            let kind = match op.get("op") {
                Some(Value::String(name)) => name.as_str(),
                Some(other) => {
                    return Err(format!("Unknown op {}", js_string(other)));
                }
                None => return Err("Unknown op undefined".to_string()),
            };
            match kind {
                "node" => {
                    let id = required_id(&op, "id", "node needs an id")?.to_string();
                    let node = tree.new_node();
                    if let Some(parent_value) = op.get("parent") {
                        // `if (op.parent)` in the driver: any JS falsy value means no parent.
                        let is_falsy = match parent_value {
                            Value::Null => true,
                            Value::Bool(boolean) => !boolean,
                            Value::Number(number) => {
                                number.as_f64() == Some(0.0)
                                    || number.as_f64().is_some_and(f64::is_nan)
                            }
                            Value::String(text) => text.is_empty(),
                            Value::Array(_) | Value::Object(_) => false,
                        };
                        if !is_falsy {
                            let parent_id = match parent_value {
                                Value::String(text) => text.as_str(),
                                other => {
                                    return Err(format!("Missing parent {}", js_string(other)));
                                }
                            };
                            let parent = nodes
                                .iter()
                                .find(|(name, _)| name == parent_id)
                                .map(|(_, node)| *node)
                                .ok_or_else(|| format!("Missing parent {parent_id}"))?;
                            tree.append_child(parent, node);
                        }
                    }
                    if let Some(style) = op.get("style").and_then(Value::as_object) {
                        apply_style(&mut tree, node, style)?;
                    }
                    nodes.push((id, node));
                    Ok(node)
                }
                "measure" => {
                    let id = required_id(&op, "id", "measure needs an id")?;
                    let node = nodes
                        .iter()
                        .find(|(name, _)| name == id)
                        .map(|(_, node)| *node)
                        .ok_or_else(|| format!("Missing node {id}"))?;
                    let kind = op.get("kind").and_then(Value::as_str).unwrap_or("constant");
                    let function = measure_kind(kind)?;
                    let calls = Rc::clone(&calls);
                    let call_id = id.to_string();
                    let accepted = tree.set_measure_func(
                        node,
                        Some(Box::new(move |width, width_mode, height, height_mode| {
                            calls.borrow_mut().push(json!([
                                call_id,
                                width,
                                measure_mode_number(width_mode),
                                height,
                                measure_mode_number(height_mode)
                            ]));
                            let (width, height) = function(width, height);
                            Size { width, height }
                        })),
                    );
                    if !accepted {
                        return Err("measure function refused".into());
                    }
                    Ok(node)
                }
                "calculate" => {
                    let id = required_id(&op, "root", "calculate needs a root")?;
                    let node = nodes
                        .iter()
                        .find(|(name, _)| name == id)
                        .map(|(_, node)| *node)
                        .ok_or_else(|| format!("Missing node {id}"))?;
                    let available_width = match op.get("availableWidth") {
                        None => f32::NAN,
                        Some(value) => {
                            ensure_type("availableWidth", value)?;
                            number("availableWidth", value)?
                        }
                    };
                    let available_height = match op.get("availableHeight") {
                        None => f32::NAN,
                        Some(value) => {
                            ensure_type("availableHeight", value)?;
                            number("availableHeight", value)?
                        }
                    };
                    // The JS wrapper's `calculateLayout(width, height, direction = LTR)` default.
                    let direction = match op.get("direction") {
                        None => Direction::Ltr,
                        Some(value) => {
                            ensure_type("direction", value)?;
                            match number("direction", value)? as i64 {
                                0 => Direction::Inherit,
                                2 => Direction::Rtl,
                                _ => Direction::Ltr,
                            }
                        }
                    };
                    calculate_layout(
                        &mut tree,
                        node,
                        available_width,
                        available_height,
                        direction,
                    );
                    Ok(node)
                }
                "layout" => {
                    let id = required_id(&op, "id", "layout needs an id")?;
                    let node = nodes
                        .iter()
                        .find(|(name, _)| name == id)
                        .map(|(_, node)| *node)
                        .ok_or_else(|| format!("Missing node {id}"))?;
                    results.push(json!({"ok": computed_layout(&tree, node)}));
                    Err(String::new())
                }
                "free" => {
                    nodes.clear();
                    tree = Tree::new(Config::default());
                    results.push(json!({"ok": true}));
                    Err(String::new())
                }
                other => Err(format!("Unknown op {other}")),
            }
        })();

        match result {
            Ok(node) => {
                let id = nodes
                    .iter()
                    .find(|(_, candidate)| *candidate == node)
                    .map(|(name, _)| name.clone())
                    .unwrap_or_default();
                if !id.is_empty() {
                    results.push(json!({"ok": id}));
                }
            }
            Err(message) if message.is_empty() => {}
            Err(message) => {
                results.push(json!({"err": message}));
                break;
            }
        }
    }

    Ok(calls.borrow().clone())
}

/// `JSON.stringify` number formatting: the C++ floats reach JS as numbers, and JS prints them with
/// the shortest round-tripping form (`0`, not `0.0`). `js_json::number_to_string` is the JS rule.
fn stringify_js(value: &Value) -> String {
    let mut out = String::new();
    write_js(value, &mut out);
    out
}

fn write_js(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => {
            let n = number.as_f64().unwrap_or(f64::NAN);
            out.push_str(&js_json::number_to_string(n));
        }
        Value::String(text) => {
            // `serde_json` escapes strings exactly as JSON.stringify does for the characters here
            // (quotes, backslashes and control characters); the driver emits ASCII only.
            out.push_str(&Value::String(text.clone()).to_string());
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_js(item, out);
            }
            out.push(']');
        }
        Value::Object(entries) => {
            out.push('{');
            for (index, (key, item)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                write_js(item, out);
            }
            out.push('}');
        }
    }
}

fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(boolean) => boolean.to_string(),
        Value::Number(number) => js_json::number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => text.clone(),
        Value::Array(_) | Value::Object(_) => "[object Object]".to_string(),
    }
}

fn measure_mode_number(mode: MeasureMode) -> i64 {
    match mode {
        MeasureMode::Undefined => 0,
        MeasureMode::Exactly => 1,
        MeasureMode::AtMost => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixed_row_lays_out() {
        let script = json!([
            {"op": "node", "id": "r", "style": {"width": 100.0, "height": 50.0, "flexDirection": "Row"}},
            {"op": "node", "id": "a", "parent": "r", "style": {"width": 40.0, "height": 10.0}},
            {"op": "node", "id": "b", "parent": "r", "style": {"flexGrow": 1.0, "height": 10.0}},
            {"op": "calculate", "root": "r", "availableWidth": 100.0, "availableHeight": 50.0},
            {"op": "layout", "id": "b"}
        ])
        .to_string();
        let out = run_yoga_script(script).expect("the script runs");
        assert!(
            out.contains("\"width\":60.0") || out.contains("\"width\":60"),
            "{out}"
        );
    }

    #[test]
    fn an_unknown_op_reports_an_error() {
        let out = run_yoga_script(json!([{"op": "nope"}]).to_string()).expect("runs");
        assert!(out.contains("Unknown op nope"), "{out}");
    }

    #[test]
    fn measure_calls_are_recorded() {
        let script = json!([
            {"op": "node", "id": "t", "style": {"width": 30.0}},
            {"op": "measure", "id": "t", "kind": "halfWidth"},
            {"op": "calculate", "root": "t"},
            {"op": "layout", "id": "t"}
        ])
        .to_string();
        let out = run_yoga_script(script).expect("runs");
        assert!(
            out.contains("\"measureCalls\":[[\"t\",30,1,null,0"),
            "{out}"
        );
    }
}
