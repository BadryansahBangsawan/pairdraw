//! `overrides/vector.ts`: place a `<Vector>`'s `d` or `paths` as its network.

use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{NodePatch, SceneNode, decode_node_patch, encode_node};
use serde_json::{Value as Json, json};
use valibot as vb;

use crate::overrides::design_jsx_prop;
use crate::schema::parse_script_input;

fn sized(props: &JsValue, key: &str) -> Result<bool, String> {
    let short = design_jsx_prop(props, key)?;
    if !matches!(short, JsValue::Undefined) {
        return Ok(true);
    }
    let long = design_jsx_prop(props, if key == "w" { "width" } else { "height" })?;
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

/// `vectorPropsSchema` (`overrides/vector.ts`), checked through the shared Valibot port so a
/// malformed prop reports the same issues and summary as the original.
fn vector_props_schema() -> vb::Schema {
    let path = vb::object([
        (
            "windingRule",
            vb::picklist_str(["NONZERO", "EVENODD", "NONE"]),
        ),
        ("data", vb::string()),
    ]);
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
            ("paths", vb::optional(vb::array(path))),
        ]),
        [vb::check(|props| {
            let JsValue::Object(fields) = props else {
                return true;
            };
            fields.get("d").is_none() || fields.get("paths").is_none()
        })
        .message("Expected `d` or `paths`, not both")
        .into()],
    )
}

fn string_field(object: &JsObject, key: &str) -> Option<String> {
    object.get(key).and_then(|value| match value {
        JsValue::String(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    })
}

fn vector_network(props: &JsValue, fills_open: bool) -> Result<Option<Json>, String> {
    let parsed = parse_script_input(
        "Invalid <Vector> props",
        &vector_props_schema(),
        props.clone(),
    )?;
    let JsValue::Object(fields) = &parsed else {
        return Ok(None);
    };
    if let Some(d) = string_field(fields, "d") {
        let fill_rule = string_field(fields, "fillRule").unwrap_or_else(|| "nonzero".to_owned());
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
    let Some(JsValue::Array(paths)) = fields.get("paths") else {
        return Ok(None);
    };
    let mut networks = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let JsValue::Object(fields) = path else {
            continue;
        };
        let rule = string_field(fields, "windingRule").unwrap_or_default();
        let data = string_field(fields, "data").unwrap_or_default();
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
    let width_sized = sized(props, "w")?;
    let height_sized = sized(props, "h")?;
    let bounds = bounds();
    let read = |key: &str| -> Result<f64, String> {
        match &bounds {
            JsValue::Undefined => Err(format!(
                "Cannot read properties of undefined (reading '{key}')"
            )),
            JsValue::Null => Err(format!("Cannot read properties of null (reading '{key}')")),
            JsValue::Object(fields) => Ok(fields
                .get(key)
                .and_then(|value| match value {
                    JsValue::Number(number) => Some(*number),
                    _ => None,
                })
                .unwrap_or(f64::NAN)),
            _ => Ok(f64::NAN),
        }
    };
    let dx = if width_sized { 0.0 } else { read("x")? };
    let dy = if height_sized { 0.0 } else { read("y")? };
    let x = node.x.value().copied().unwrap_or(0.0);
    let y = node.y.value().copied().unwrap_or(0.0);
    let width = if width_sized {
        node.width.value().copied().unwrap_or(f64::NAN)
    } else {
        read("width")?
    };
    let height = if height_sized {
        node.height.value().copied().unwrap_or(f64::NAN)
    } else {
        read("height")?
    };
    let network = sg_vector_network::transform_vector_network(
        vec![1.0, 0.0, -dx, 0.0, 1.0, -dy, 0.0, 0.0, 1.0],
        network,
    )?;
    let patch = json!({
        "x": x + dx,
        "y": y + dy,
        "width": width,
        "height": height,
        "vectorNetwork": network,
    });
    let patch: NodePatch = decode_node_patch(&patch.to_string())?;
    graph
        .update_node(&node.id.value().cloned().unwrap_or_default(), patch)
        .map_err(|error| error.to_string())?;
    Ok(())
}
