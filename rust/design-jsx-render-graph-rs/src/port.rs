//! The Rust port of `render-graph.ts`: the tree -> layers renderer of
//! `rust/shared/design-jsx` on a fresh `scene_graph::scene::Graph`, dumped the way the
//! scene-graph drivers dump a graph (every node as its canonical text, in creation order).
//!
//! The script is `{"tree": TreeNode, "options"?: {...}}`; validation mirrors the TS Valibot
//! schema, so a malformed script is `{"error":"invalid script"}` on both sides. Host work — icon,
//! SVG artwork, vector bounds, layout — has no implementation here: a tree that needs it fails
//! with the same message the TS driver's stand-ins throw, so the boundary is proven rather than
//! faked.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use scene_graph::scene::variables::model::{VarType, VarValue};
use scene_graph::types::Color;

use design_jsx::renderer::{
    NoLayout, RenderOptions, RenderResult, TreeChild, TreeNode, render_tree, tree_from_json,
};
use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, encode_node};

/// One property of a parsed script, or `None` when the script is not one.
struct VarFixture {
    collection: String,
    name: String,
    type_: VarType,
    value: JsValue,
}

struct Script {
    tree: TreeNode,
    options: RenderOptions,
    vars: Vec<VarFixture>,
}

/// JavaScript's `ToUint32` for the seed, which the TS driver applies with `>>> 0`.
fn to_uint32(number: f64) -> u32 {
    if !number.is_finite() {
        return 0;
    }
    let modulo = number.trunc().rem_euclid(4_294_967_296.0);
    modulo as u32
}

fn entries_of(value: &Json) -> Option<&Vec<(Vec<u16>, Json)>> {
    match value {
        Json::Obj(entries) => Some(entries),
        _ => None,
    }
}

fn field<'j>(entries: &'j [(Vec<u16>, Json)], key: &str) -> Option<&'j Json> {
    entries
        .iter()
        .find(|(name, _)| String::from_utf16(name).is_ok_and(|name| name == key))
        .map(|(_, value)| value)
}

fn string_of(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(units)) => String::from_utf16(units).ok(),
        _ => None,
    }
}

fn optional_number(entries: &[(Vec<u16>, Json)], key: &str) -> Result<Option<f64>, String> {
    match field(entries, key) {
        None => Ok(None),
        Some(Json::Num(number)) => Ok(Some(*number)),
        Some(_) => Err("invalid script".to_owned()),
    }
}

fn optional_bool(entries: &[(Vec<u16>, Json)], key: &str) -> Result<bool, String> {
    match field(entries, key) {
        None => Ok(false),
        Some(Json::Bool(value)) => Ok(*value),
        Some(_) => Err("invalid script".to_owned()),
    }
}

fn options_of(entries: &[(Vec<u16>, Json)]) -> Result<RenderOptions, String> {
    let Some(value) = field(entries, "options") else {
        return Ok(RenderOptions::default());
    };
    let Some(options) = entries_of(value) else {
        return Err("invalid script".to_owned());
    };
    let parent_id = match field(options, "parentId") {
        None => None,
        Some(value) => Some(JsString::from(
            string_of(Some(value))
                .ok_or_else(|| "invalid script".to_owned())?
                .as_str(),
        )),
    };
    let positions = match field(options, "positions") {
        None => Vec::new(),
        Some(Json::Arr(items)) => {
            let mut positions = Vec::with_capacity(items.len());
            for item in items {
                let Some(entry) = entries_of(item) else {
                    return Err("invalid script".to_owned());
                };
                positions.push((optional_number(entry, "x")?, optional_number(entry, "y")?));
            }
            positions
        }
        Some(_) => return Err("invalid script".to_owned()),
    };
    Ok(RenderOptions {
        parent_id,
        x: optional_number(options, "x")?,
        y: optional_number(options, "y")?,
        positions,
        defer_layout: optional_bool(options, "deferLayout")?,
        property_seed: None,
        property_counter: None,
    })
}

fn script_of(script: &str) -> Result<Script, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Obj(entries)) = &parsed else {
        return Err("invalid script".to_owned());
    };
    let tree = field(entries, "tree").and_then(tree_from_json);
    let Some(tree) = tree else {
        return Err("invalid script".to_owned());
    };
    let mut options = options_of(entries)?;
    options.property_seed = Some(match field(entries, "seed") {
        None => 20_261_212,
        Some(Json::Num(number)) => to_uint32(*number),
        Some(_) => return Err("invalid script".to_owned()),
    });
    Ok(Script {
        tree,
        options,
        vars: vars_of(entries)?,
    })
}

const FILL_TYPES: [&str; 11] = [
    "SOLID",
    "GRADIENT_LINEAR",
    "GRADIENT_RADIAL",
    "GRADIENT_ANGULAR",
    "GRADIENT_DIAMOND",
    "MESH",
    "IMAGE",
    "VIDEO",
    "PATTERN",
    "NOISE",
    "CUSTOM",
];

const FILL_KEYS: [&str; 27] = [
    "blendMode",
    "color",
    "customEffectId",
    "density",
    "filters",
    "gradientStops",
    "gradientTransform",
    "horizontalAlignment",
    "imageHash",
    "imageRotation",
    "imageScaleMode",
    "imageTransform",
    "meshColumns",
    "meshPoints",
    "meshRows",
    "noiseSize",
    "noiseType",
    "opacity",
    "patternSpacing",
    "patternTileType",
    "scale",
    "shader",
    "sourceNodeId",
    "spacing",
    "type",
    "verticalAlignment",
    "visible",
];

const FILTER_KEYS: [&str; 7] = [
    "exposure",
    "contrast",
    "saturation",
    "temperature",
    "tint",
    "highlights",
    "shadows",
];

const MATRIX_KEYS: [&str; 6] = ["m00", "m01", "m02", "m10", "m11", "m12"];

const PAINT_KEYS: [&str; 10] = [
    "fills",
    "strokes",
    "bg",
    "fill",
    "background",
    "backgroundColor",
    "color",
    "stroke",
    "border",
    "borderColor",
];

fn key_text(key: &[u16]) -> String {
    String::from_utf16_lossy(key)
}

fn object_of(value: &JsValue) -> Option<&JsObject> {
    match value {
        JsValue::Object(object) => Some(object),
        _ => None,
    }
}

fn is_number(value: &JsValue) -> bool {
    matches!(value, JsValue::Number(_))
}

fn is_string(value: &JsValue) -> bool {
    matches!(value, JsValue::String(_))
}

fn is_color(value: &JsValue) -> bool {
    let Some(object) = object_of(value) else {
        return false;
    };
    if object.iter().count() != 4 {
        return false;
    }
    ["r", "g", "b", "a"]
        .iter()
        .all(|key| object.get(*key).is_some_and(is_number))
}

fn is_vector(value: &JsValue) -> bool {
    let Some(object) = object_of(value) else {
        return false;
    };
    object.get("x").is_some_and(is_number) && object.get("y").is_some_and(is_number)
}

fn is_matrix(value: &JsValue) -> bool {
    match value {
        JsValue::Array(rows) => {
            rows.len() == 2
                && rows.iter().all(|row| match row {
                    JsValue::Array(cells) => cells.len() == 3 && cells.iter().all(is_number),
                    _ => false,
                })
        }
        JsValue::Object(object) => object
            .iter()
            .all(|(key, item)| MATRIX_KEYS.contains(&key_text(key).as_str()) && is_number(item)),
        _ => false,
    }
}

fn fill_enum(key: &str) -> Option<&'static [&'static str]> {
    Some(match key {
        "blendMode" => &[
            "NORMAL",
            "DARKEN",
            "MULTIPLY",
            "LINEAR_BURN",
            "COLOR_BURN",
            "LIGHTEN",
            "SCREEN",
            "LINEAR_DODGE",
            "COLOR_DODGE",
            "OVERLAY",
            "SOFT_LIGHT",
            "HARD_LIGHT",
            "DIFFERENCE",
            "EXCLUSION",
            "HUE",
            "SATURATION",
            "COLOR",
            "LUMINOSITY",
            "PASS_THROUGH",
        ],
        "imageScaleMode" => &["FILL", "FIT", "CROP", "TILE"],
        "noiseType" => &["MULTITONE", "MONOTONE", "DUOTONE"],
        "patternTileType" => &["RECTANGULAR", "HORIZONTAL_HEXAGONAL", "VERTICAL_HEXAGONAL"],
        "horizontalAlignment" => &["START", "CENTER", "END"],
        "verticalAlignment" => &["START", "CENTER", "END"],
        _ => return None,
    })
}

fn paint_problem(value: &JsValue, path: &str, top: bool) -> Option<String> {
    if is_string(value) {
        return None;
    }
    if let JsValue::Array(items) = value {
        if !top {
            return Some(format!("{path}: expected a colour or a paint"));
        }
        for (index, item) in items.iter().enumerate() {
            if let Some(problem) = paint_problem(item, &format!("{path}[{index}]"), false) {
                return Some(problem);
            }
        }
        return None;
    }
    let Some(object) = object_of(value) else {
        return Some(format!("{path}: expected a colour or a paint"));
    };
    if object.get("$var").is_some_and(is_string) || object.get("$mode").is_some_and(is_string) {
        return None;
    }
    if is_color(value) {
        return None;
    }
    let Some(JsValue::String(kind)) = object.get("type") else {
        return Some(format!("{path}: expected a colour or a paint"));
    };
    if !FILL_TYPES.contains(&String::from_utf16_lossy(kind).as_str()) {
        return Some(format!("{path}: expected a colour or a paint"));
    }
    for (key, item) in object.iter() {
        let key = key_text(key);
        if !FILL_KEYS.contains(&key.as_str()) {
            return Some(format!("{path}.{key}: unknown fill field"));
        }
        if key == "color" && !is_color(item) {
            return Some(format!("{path}.color: expected a colour"));
        }
        if key == "opacity" && !is_number(item) {
            return Some(format!("{path}.opacity: expected a number"));
        }
        if key == "visible" && !matches!(item, JsValue::Bool(_)) {
            return Some(format!("{path}.visible: expected a boolean"));
        }
        if [
            "blendMode",
            "imageHash",
            "imageScaleMode",
            "sourceNodeId",
            "customEffectId",
            "noiseType",
            "patternTileType",
            "horizontalAlignment",
            "verticalAlignment",
        ]
        .contains(&key.as_str())
            && !is_string(item)
        {
            return Some(format!("{path}.{key}: expected a string"));
        }
        if let (Some(values), JsValue::String(text)) = (fill_enum(&key), item)
            && !values.contains(&String::from_utf16_lossy(text).as_str())
        {
            return Some(format!("{path}.{key}: expected an enum value"));
        }
        if [
            "density",
            "imageRotation",
            "meshColumns",
            "meshRows",
            "scale",
            "spacing",
        ]
        .contains(&key.as_str())
            && !is_number(item)
        {
            return Some(format!("{path}.{key}: expected a number"));
        }
        if key == "gradientStops" {
            let JsValue::Array(stops) = item else {
                return Some(format!("{path}.gradientStops: expected a list"));
            };
            for (index, stop) in stops.iter().enumerate() {
                let stop_path = format!("{path}.gradientStops[{index}]");
                let Some(stop) = object_of(stop) else {
                    return Some(format!("{stop_path}: expected a stop"));
                };
                for (stop_key, _) in stop.iter() {
                    let stop_key = key_text(stop_key);
                    if stop_key != "color" && stop_key != "position" {
                        return Some(format!("{stop_path}.{stop_key}: unknown stop field"));
                    }
                }
                if !stop.get("color").is_some_and(is_color) {
                    return Some(format!("{stop_path}.color: expected a colour"));
                }
                if !stop.get("position").is_some_and(is_number) {
                    return Some(format!("{stop_path}.position: expected a number"));
                }
            }
        }
        if (key == "gradientTransform" || key == "imageTransform") && !is_matrix(item) {
            return Some(format!("{path}.{key}: expected a matrix"));
        }
        if key == "meshPoints" {
            let JsValue::Array(points) = item else {
                return Some(format!("{path}.meshPoints: expected a list"));
            };
            for (index, point) in points.iter().enumerate() {
                let point_path = format!("{path}.meshPoints[{index}]");
                let Some(point) = object_of(point) else {
                    return Some(format!("{point_path}: expected a point"));
                };
                for (point_key, _) in point.iter() {
                    let point_key = key_text(point_key);
                    if point_key != "color" && point_key != "position" {
                        return Some(format!("{point_path}.{point_key}: unknown point field"));
                    }
                }
                if !point.get("color").is_some_and(is_color) {
                    return Some(format!("{point_path}.color: expected a colour"));
                }
                if !point.get("position").is_some_and(is_vector) {
                    return Some(format!("{point_path}.position: expected {{x, y}}"));
                }
            }
        }
        if (key == "patternSpacing" || key == "noiseSize") && !is_vector(item) {
            return Some(format!("{path}.{key}: expected {{x, y}}"));
        }
        if key == "filters" {
            let Some(filters) = object_of(item) else {
                return Some(format!("{path}.filters: expected an object"));
            };
            for (filter_key, filter_value) in filters.iter() {
                let filter_key = key_text(filter_key);
                if !FILTER_KEYS.contains(&filter_key.as_str()) {
                    return Some(format!("{path}.filters.{filter_key}: unknown filter"));
                }
                if !is_number(filter_value) {
                    return Some(format!("{path}.filters.{filter_key}: expected a number"));
                }
            }
        }
    }
    None
}

fn handle_problem(value: &JsValue, path: &str) -> Option<String> {
    match value {
        JsValue::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                if let Some(problem) = handle_problem(item, &format!("{path}[{index}]")) {
                    return Some(problem);
                }
            }
            None
        }
        JsValue::Object(object) => {
            if let Some(reference) = object.get("$ref") {
                return if is_string(reference) {
                    None
                } else {
                    Some(format!("{path}: expected a ref()"))
                };
            }
            if let Some(property) = object.get("$property") {
                let valid = object_of(property).is_some_and(|handle| {
                    handle.get("name").is_some_and(is_string)
                        && handle.get("defaultValue").is_some_and(|value| {
                            matches!(
                                value,
                                JsValue::String(_) | JsValue::Bool(_) | JsValue::Number(_)
                            )
                        })
                });
                return if valid {
                    None
                } else {
                    Some(format!("{path}: expected a component property"))
                };
            }
            let handle = object.get("$var").or_else(|| object.get("$mode"));
            if let Some(handle) = handle {
                if !is_string(handle) {
                    return None;
                }
                if object.get("$mode").is_some_and(is_string) && object.get("collection").is_none()
                {
                    return Some(format!("{path}: expected a variable handle"));
                }
                return match object.get("collection") {
                    None | Some(JsValue::String(_)) => None,
                    Some(JsValue::Object(collection)) => {
                        let name_ok = collection.get("name").is_some_and(is_string);
                        let modes_ok = match collection.get("modes") {
                            Some(JsValue::Array(modes)) => modes.iter().all(|mode| {
                                object_of(mode).is_some_and(|mode| {
                                    mode.get("name").is_some_and(is_string)
                                        && object_of(
                                            mode.get("values").unwrap_or(&JsValue::Undefined),
                                        )
                                        .is_some()
                                })
                            }),
                            _ => false,
                        };
                        if name_ok && modes_ok {
                            None
                        } else {
                            Some(format!("{path}: expected a variable handle"))
                        }
                    }
                    Some(_) => Some(format!("{path}: expected a variable handle")),
                };
            }
            for (key, item) in object.iter() {
                if let Some(problem) = handle_problem(item, &format!("{path}.{}", key_text(key))) {
                    return Some(problem);
                }
            }
            None
        }
        _ => None,
    }
}

const SCALAR_PROPS: [&str; 27] = [
    "w",
    "h",
    "width",
    "height",
    "p",
    "px",
    "py",
    "pt",
    "pr",
    "pb",
    "pl",
    "gap",
    "rowGap",
    "columnGap",
    "grow",
    "rotate",
    "rounded",
    "roundedTL",
    "roundedTR",
    "roundedBL",
    "roundedBR",
    "strokeWidth",
    "opacity",
    "fontSize",
    "size",
    "lineHeight",
    "letterSpacing",
];

fn marker_object(value: &JsValue) -> bool {
    let JsValue::Object(object) = value else {
        return false;
    };
    object.get("$var").is_some_and(is_string)
        || object.get("$mode").is_some_and(is_string)
        || object
            .get("$property")
            .is_some_and(|property| object_of(property).is_some())
}

fn tree_problem(tree: &TreeNode, path: &str) -> Option<String> {
    if let Some(props) = object_of(&tree.props) {
        if let Some(problem) = handle_problem(&tree.props, path) {
            return Some(problem);
        }
        for (key, item) in props.iter() {
            let key = key_text(key);
            if SCALAR_PROPS.contains(&key.as_str())
                && !marker_object(item)
                && !is_number(item)
                && !is_string(item)
            {
                return Some(format!("{path}.props.{key}: expected a number"));
            }
            if PAINT_KEYS.contains(&key.as_str())
                && let Some(problem) = paint_problem(item, &format!("{path}.props.{key}"), true)
            {
                return Some(problem);
            }
            if key == "style"
                && let Some(style) = object_of(item)
            {
                for (style_key, style_value) in style.iter() {
                    let style_key = key_text(style_key);
                    if PAINT_KEYS.contains(&style_key.as_str())
                        && let Some(problem) = paint_problem(
                            style_value,
                            &format!("{path}.props.style.{style_key}"),
                            true,
                        )
                    {
                        return Some(problem);
                    }
                }
            }
        }
    }
    for (index, child) in tree.children.iter().enumerate() {
        if let TreeChild::Node(child) = child
            && let Some(problem) = tree_problem(child, &format!("{path}.children[{index}]"))
        {
            return Some(problem);
        }
    }
    None
}

fn vars_of(entries: &[(Vec<u16>, Json)]) -> Result<Vec<VarFixture>, String> {
    let Some(Json::Arr(items)) = field(entries, "vars") else {
        return if field(entries, "vars").is_none() {
            Ok(Vec::new())
        } else {
            Err("invalid script".to_owned())
        };
    };
    let mut vars = Vec::with_capacity(items.len());
    for item in items {
        let Some(entry) = entries_of(item) else {
            return Err("invalid script".to_owned());
        };
        let collection = string_of(field(entry, "collection")).ok_or("invalid script")?;
        let name = string_of(field(entry, "name")).ok_or("invalid script")?;
        let type_ = match string_of(field(entry, "type")).as_deref() {
            Some("FLOAT") => VarType::Float,
            Some("BOOLEAN") => VarType::Boolean,
            Some("COLOR") => VarType::Color,
            Some("STRING") => VarType::String,
            _ => return Err("invalid script".to_owned()),
        };
        let value = match field(entry, "value") {
            Some(Json::Num(number)) => JsValue::Number(*number),
            Some(Json::Bool(flag)) => JsValue::Bool(*flag),
            Some(Json::Str(units)) => JsValue::String(units.clone()),
            _ => return Err("invalid script".to_owned()),
        };
        vars.push(VarFixture {
            collection,
            name,
            type_,
            value,
        });
    }
    Ok(vars)
}

/// The driver's colour parse: `/^#([0-9a-f]{6})$/i` or, when it does not match, `parseInt('',
/// 16)`'s NaN in every channel as `seedVariables` stores them.
fn hex_color(text: &str) -> Color {
    let digits = text
        .strip_prefix('#')
        .filter(|rest| rest.len() == 6 && rest.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let channel = |range: std::ops::Range<usize>| match digits {
        Some(digits) => u8::from_str_radix(&digits[range], 16)
            .map_or(f64::NAN, |value| f64::from(value) / 255.0),
        None => f64::NAN,
    };
    Color {
        r: channel(0..2),
        g: channel(2..4),
        b: channel(4..6),
        a: 1.0,
    }
}

fn seed_variables(graph: &mut Graph, vars: &[VarFixture]) -> Result<(), String> {
    let mut collections: Vec<(String, JsString)> = Vec::new();
    for variable in vars {
        let collection_id = match collections
            .iter()
            .find(|(name, _)| name == &variable.collection)
        {
            Some((_, id)) => id.clone(),
            None => {
                let id = graph.create_collection(JsString::from(variable.collection.as_str()))?;
                collections.push((variable.collection.clone(), id.clone()));
                id
            }
        };
        let value = match (&variable.type_, &variable.value) {
            (VarType::Float, JsValue::Number(number)) => VarValue::Num(*number),
            (VarType::Boolean, JsValue::Bool(flag)) => VarValue::Bool(*flag),
            (VarType::String, JsValue::String(units)) => VarValue::Str(JsString(units.clone())),
            (VarType::Color, JsValue::String(units)) => {
                let text = String::from_utf16_lossy(units);
                VarValue::Color(hex_color(&text))
            }
            _ => return Err("invalid script".to_owned()),
        };
        graph.create_variable(
            JsString::from(variable.name.as_str()),
            variable.type_,
            collection_id,
            Some(value),
        )?;
    }
    Ok(())
}

fn text_json(value: &str) -> Json {
    Json::Str(units(value))
}

fn units(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

fn result_json(result: &RenderResult) -> Json {
    let mut entries = vec![
        (units("id"), text_json(&result.id)),
        (units("name"), text_json(&result.name)),
        (units("type"), text_json(&result.node_type)),
        (
            units("childIds"),
            Json::Arr(result.child_ids.iter().map(|id| text_json(id)).collect()),
        ),
    ];
    if !result.warnings.is_empty() {
        entries.push((
            units("warnings"),
            Json::Arr(
                result
                    .warnings
                    .iter()
                    .map(|warning| text_json(warning))
                    .collect(),
            ),
        ));
    }
    Json::Obj(entries)
}

fn encode(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(value))
}

fn fresh_graph() -> Result<Graph, String> {
    let mut counter = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("0:{counter}")
    }));
    Graph::new(ids)
}

/// Port of `runRenderGraphScript` (`render-graph.ts:66`).
pub async fn run_render_graph_script(script: String) -> Result<String, String> {
    let script = match script_of(&script) {
        Ok(script) => script,
        Err(error) => return Ok(encode(&error_json(&error))),
    };
    if let Some(problem) = tree_problem(&script.tree, "tree") {
        return Ok(encode(&error_json(&format!("InvalidOp: {problem}"))));
    }
    let mut graph = match fresh_graph() {
        Ok(graph) => graph,
        Err(error) => return Ok(encode(&error_json(&error))),
    };
    if let Err(error) = seed_variables(&mut graph, &script.vars) {
        return Ok(encode(&error_json(&format!("InvalidOp: {error}"))));
    }
    let host = NoLayout;
    let reply = match render_tree(&host, &mut graph, &script.tree, &script.options) {
        Ok(result) => {
            let nodes = graph
                .nodes()
                .map(|node| text_json(&encode_node(node)))
                .collect();
            success_json(&result, nodes)
        }
        Err(error) => error_json(error.strip_prefix("Error: ").unwrap_or(&error)),
    };
    Ok(encode(&reply))
}

fn success_json(result: &RenderResult, nodes: Vec<Json>) -> Json {
    Json::Obj(vec![(
        units("ok"),
        Json::Obj(vec![
            (units("result"), result_json(result)),
            (units("nodes"), Json::Arr(nodes)),
        ]),
    )])
}

fn error_json(message: &str) -> Json {
    Json::Obj(vec![(units("error"), text_json(message))])
}
