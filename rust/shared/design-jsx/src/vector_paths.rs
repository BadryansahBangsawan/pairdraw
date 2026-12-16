//! `overrides/vector.ts`: place a `<Vector>`'s `d` or `paths` as its network.

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::types::{NodePatch, SceneNode, decode_node_patch, encode_node};
use serde_json::{Value as Json, json};
use valibot::{self as vb, Item};

use crate::overrides::design_jsx_prop;
use crate::schema::parse_script_input;

fn sized(props: &JsValue, key: &str) -> Result<bool, String> {
    // `normalizeStyleProps(props)` (`overrides/vector.ts:71`): `style.width`/`style.height`
    // size the layer as `w`/`h` do.
    let normalized = crate::props_overrides::normalize_style_props(props)?;
    let short = design_jsx_prop(&normalized, key)?;
    if !matches!(short, JsValue::Undefined) {
        return Ok(true);
    }
    let long = design_jsx_prop(&normalized, if key == "w" { "width" } else { "height" })?;
    Ok(!matches!(long, JsValue::Undefined))
}

fn fills_open_subpaths(node: &SceneNode) -> bool {
    let Ok(Json::Object(encoded)) = serde_json::from_str::<Json>(&encode_node(node)) else {
        return false;
    };
    let visible = |key: &str| {
        encoded
            .get(key)
            .and_then(Json::as_array)
            .is_some_and(|items| {
                items
                    .iter()
                    .any(|item| item.get("visible").and_then(Json::as_bool) == Some(true))
            })
    };
    visible("fills") && !visible("strokes")
}

fn network(json: &Json, which: &str) -> Result<Json, String> {
    match json.get("ok").and_then(Json::as_bool) {
        Some(true) => json
            .get("network")
            .cloned()
            .ok_or_else(|| format!("Invalid <Vector> {which}: no network")),
        _ => Err(format!(
            "Invalid <Vector> {which}: {}",
            json.get("error")
                .and_then(Json::as_str)
                .unwrap_or("invalid path")
        )),
    }
}

/// `vectorPropsSchema` (`packages/design-jsx/src/overrides/vector.ts`): the props a `<Vector>`'s
/// `d` or `paths` read, and the rule that only one of them is written.
fn vector_props_schema() -> vb::Schema {
    vb::pipe(
        vb::object([
            (
                "d",
                vb::optional(vb::pipe(
                    vb::string(),
                    [vb::trim().into(), vb::non_empty().into()],
                )),
            ),
            (
                "fillRule",
                vb::optional(vb::picklist_str(["nonzero", "evenodd"])),
            ),
            (
                "paths",
                vb::optional(vb::array(vb::object([
                    (
                        "windingRule",
                        vb::picklist_str(["NONZERO", "EVENODD", "NONE"]),
                    ),
                    ("data", vb::string()),
                ]))),
            ),
        ]),
        [Item::Action(
            vb::check(|props| {
                let written = |key: &str| match ops::get(props, key) {
                    Ok(value) => ops::truthy(&value),
                    Err(_) => false,
                };
                !(written("d") && written("paths"))
            })
            .message("Expected `d` or `paths`, not both"),
        )],
    )
}

fn text_field(value: &JsValue, key: &str) -> String {
    match ops::get(value, key) {
        Ok(JsValue::String(units)) => String::from_utf16_lossy(&units),
        _ => String::new(),
    }
}

fn vector_network(props: &JsValue, fills_open: bool) -> Result<Option<Json>, String> {
    // The schema is the original's: a missing or ill-typed prop is Valibot's issue, and the
    // parsed output carries only the four props it names.
    let parsed = parse_script_input(
        "Invalid <Vector> props",
        &vector_props_schema(),
        props.clone(),
    )?;
    let d = match ops::get(&parsed, "d")? {
        JsValue::String(units) => Some(String::from_utf16_lossy(&units)),
        _ => None,
    };
    let paths = match ops::get(&parsed, "paths")? {
        JsValue::Array(items) => Some(items),
        _ => None,
    };
    if let Some(d) = d {
        let fill_rule = match ops::get(&parsed, "fillRule")? {
            JsValue::String(units) => String::from_utf16_lossy(&units),
            _ => "nonzero".to_owned(),
        };
        let rule = if fill_rule == "evenodd" {
            "EVENODD"
        } else {
            "NONZERO"
        };
        let parsed = sg_parse_path::parse_svg_path_data(
            d,
            rule.to_owned(),
            json!({ "includeOpenRegions": fills_open }),
        )?;
        return Ok(Some(network(&parsed, "`d`")?));
    }
    let Some(paths) = paths else {
        return Ok(None);
    };
    let mut networks = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let rule = text_field(path, "windingRule");
        let data = text_field(path, "data");
        let parsed = sg_parse_path::parse_plugin_vector_path(data, Json::String(rule))?;
        networks.push(network(&parsed, &format!("paths[{index}]"))?);
    }
    Ok(Some(sg_vector_network::merge_vector_networks(
        Json::Array(networks),
    )?))
}
/// `placeVectorPaths(graph, node, props, vectorBounds)`.
///
/// `bounds` is the original's `vectorBounds(network)` result; its properties are read only on
/// the axes the layer does not size, and reading `.x` of `undefined` throws as it does there.
pub fn place_vector_paths<F>(
    graph: &mut Graph,
    node: &SceneNode,
    props: &JsValue,
    bounds: F,
) -> Result<(), String>
where
    F: FnOnce() -> JsValue,
{
    if node.type_.value().map_or("", |kind| kind.as_str()) != "VECTOR" {
        return Ok(());
    }
    let Some(network) = vector_network(props, fills_open_subpaths(node))? else {
        return Ok(());
    };
    place_with_network(graph, node, props, network, bounds())
}

/// `placeVectorPaths` with the engine's `computeAccurateBounds`: a `<Vector>`'s `d` or `paths`
/// placed on the graph, sized to its network's tight bounds.
pub fn place_vector_paths_computed(
    graph: &mut Graph,
    node: &SceneNode,
    props: &JsValue,
) -> Result<(), String> {
    if node.type_.value().map_or("", |kind| kind.as_str()) != "VECTOR" {
        return Ok(());
    }
    let Some(network) = vector_network(props, fills_open_subpaths(node))? else {
        return Ok(());
    };
    let bounds = core_vector::compute_accurate_bounds(network.clone())?;
    let bounds =
        js_value::from_marker_json(&bounds.to_string()).map_err(|error| error.to_string())?;
    place_with_network(graph, node, props, network, bounds)
}

fn place_with_network(
    graph: &mut Graph,
    node: &SceneNode,
    props: &JsValue,
    network: Json,
    bounds: JsValue,
) -> Result<(), String> {
    let width_sized = sized(props, "w")?;
    let height_sized = sized(props, "h")?;
    // `bounds.x` is `undefined` when the key is absent; adding it is NaN, which
    // `finiteGeometry` drops. `size.width ?? bounds.width` keeps a null out of a size.
    let read = |key: &str| ops::get(&bounds, key);
    let dx = if width_sized {
        0.0
    } else {
        ops::to_number(&read("x")?)?
    };
    let dy = if height_sized {
        0.0
    } else {
        ops::to_number(&read("y")?)?
    };
    let size = |key: &str| -> Result<Option<f64>, String> {
        let value = read(key)?;
        if ops::nullish(&value) {
            Ok(None)
        } else {
            Ok(Some(ops::to_number(&value)?))
        }
    };
    let x = node.x.value().copied().unwrap_or(0.0) + dx;
    let y = node.y.value().copied().unwrap_or(0.0) + dy;
    let width = if width_sized {
        node.width.value().copied()
    } else {
        size("width")?
    };
    let height = if height_sized {
        node.height.value().copied()
    } else {
        size("height")?
    };
    let network = sg_vector_network::transform_vector_network(
        vec![1.0, 0.0, -dx, 0.0, 1.0, -dy, 0.0, 0.0, 1.0],
        network,
    )?;
    let mut patch = serde_json::Map::new();
    let mut put = |key: &str, value: Option<f64>| {
        if let Some(value) = value.filter(|value| value.is_finite()) {
            patch.insert(key.to_owned(), json!(value));
        }
    };
    put("x", Some(x));
    put("y", Some(y));
    put("width", width);
    put("height", height);
    patch.insert("vectorNetwork".to_owned(), network);
    let patch: NodePatch = decode_node_patch(&serde_json::Value::Object(patch).to_string())?;
    graph
        .update_node(&node.id.value().cloned().unwrap_or_default(), patch)
        .map_err(|error| error.to_string())?;
    Ok(())
}
