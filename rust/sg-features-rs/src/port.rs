//! The Rust port of `features.ts`: the S1 interpreter of `rust/shared/sg-script` with the S5
//! part-1 ops, which call `scene_graph::scene::{plugin_data, statuses, design_memory, behaviours,
//! icons, color, figjam}`.

#![forbid(unsafe_code)]

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::plugin_data::{self as pd, PluginDataField, fields, node_entries, schema};
use scene_graph::scene::{Graph, behaviours, color, figjam, icons};
use scene_graph::types::{JsString, PluginDataEntry, SceneNode};
use sg_script::encode::{UNDEFINED, enc_js, enc_num, enc_str, enc_units};
use sg_script::read::{field, invalid, num, text, text_list};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

/// `encode(value)` of `core/codec.ts` for a plain value.
fn enc(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => UNDEFINED.into(),
        JsValue::Null => "null".into(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => enc_num(*n),
        JsValue::String(s) => enc_units(s),
        JsValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(enc).collect();
            format!("[{}]", parts.join(","))
        }
        JsValue::Object(object) => {
            let parts: Vec<String> = object
                .iter()
                .map(|(key, item)| format!("{}:{}", enc_units(key), enc(item)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        // Plain JSON never holds the other kinds.
        _ => UNDEFINED.into(),
    }
}

fn enc_opt(value: Option<JsValue>) -> String {
    value.as_ref().map_or_else(|| UNDEFINED.into(), enc)
}

fn enc_or_null(value: Option<JsValue>) -> String {
    value.as_ref().map_or_else(|| "null".into(), enc)
}

/// `entries(list)`: `{key, pluginId, value}` objects.
fn enc_entries(list: &[PluginDataEntry]) -> String {
    let parts: Vec<String> = list
        .iter()
        .map(|e| {
            format!(
                "{{\"key\":{},\"pluginId\":{},\"value\":{}}}",
                enc_js(&e.key),
                enc_js(&e.plugin_id),
                enc_js(&e.value)
            )
        })
        .collect();
    format!("[{}]", parts.join(","))
}

/// `field(name)`: a ported field by its key.
fn plugin_field(name: &JsString) -> R<&'static PluginDataField> {
    name.to_rust()
        .and_then(|n| fields::by_name(&n))
        .ok_or_else(|| invalid(format!("unknown plugin-data field \"{name}\"")))
}

const TEXT_FIELDS: [&str; 5] = [
    "textDirection",
    "layoutDirection",
    "primaryAxisAlign",
    "nodeType",
    "figCompression",
];

/// `fieldValue(name, value)`: a text field takes only strings.
fn field_value(name: &JsString, value: Option<&Json>) -> R<Option<JsValue>> {
    plugin_field(name)?;
    let value = value.map(schema::plain);
    if TEXT_FIELDS.iter().any(|t| name == *t)
        && value
            .as_ref()
            .is_some_and(|v| !matches!(v, JsValue::String(_)))
    {
        return Err(invalid(format!("\"{name}\" stores strings")));
    }
    Ok(value)
}

/// `node(op, run)`.
fn node<'g>(graph: &'g Graph, op: Op<'_>) -> R<&'g SceneNode> {
    let id = text(op, "id")?;
    graph
        .node(&id)
        .ok_or_else(|| invalid(format!("no node \"{id}\"")))
}

/// `list(op, key)`.
fn list<'a>(op: Op<'a>, key: &str) -> R<&'a [Json]> {
    match field(op, key) {
        Some(Json::Arr(items)) => Ok(items),
        _ => Err(invalid(format!("\"{key}\" must be a list"))),
    }
}

fn given(op: Op<'_>, key: &str) -> Option<JsValue> {
    field(op, key).map(schema::plain)
}

/// `featureOps(name, op, run)` (features.ts:135).
fn feature_ops(_: &mut Script, graph: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    Some(match name {
        "readPluginData" | "readAllPluginData" | "hasPluginData" => (|| {
            let id = text(op, "id")?;
            let found = node_entries(graph, &id);
            let field = plugin_field(&text(op, "field")?)?;
            Ok(match name {
                "readPluginData" => enc_opt(pd::read_plugin_data(found, field)),
                "readAllPluginData" => enc(&JsValue::Array(pd::read_all_plugin_data(found, field))),
                _ => pd::has_plugin_data(found, field.key).to_string(),
            })
        })(),
        "withPluginData" => (|| {
            let name = text(op, "field")?;
            let found = node(graph, op)?;
            let known = plugin_field(&name)?;
            let value = field_value(&name, field(op, "value"))?;
            let entries = found.plugin_data.value().map(Vec::as_slice);
            Ok(enc_entries(&pd::with_plugin_data(
                entries,
                known,
                value.as_ref(),
            )?))
        })(),
        "withAllPluginData" => (|| {
            let name = text(op, "field")?;
            let values = list(op, "values")?
                .iter()
                .map(|v| field_value(&name, Some(v)).map(|v| v.unwrap_or(JsValue::Undefined)))
                .collect::<R<Vec<JsValue>>>()?;
            let found = node(graph, op)?;
            let field = plugin_field(&name)?;
            let entries = found.plugin_data.value().map(Vec::as_slice);
            Ok(enc_entries(&pd::with_all_plugin_data(
                entries, field, &values,
            )?))
        })(),
        "withoutPluginData" => (|| {
            let found = node(graph, op)?;
            let keys = text_list(op, "fields")?
                .iter()
                .map(|n| plugin_field(&JsString::from(n.as_str())).map(|f| f.key))
                .collect::<R<Vec<&str>>>()?;
            let entries = found.plugin_data.value().map(Vec::as_slice);
            Ok(enc_entries(&pd::without_plugin_data(entries, &keys)?))
        })(),
        // statuses/
        "readStatusWorkflow" | "cachedStatusWorkflow" => Ok(enc(&graph.read_status_workflow())),
        "readStoredStatusWorkflow" => Ok(enc_opt(graph.read_stored_status_workflow())),
        "writeStatusWorkflow" => graph
            .write_status_workflow(given(op, "workflow").as_ref())
            .map(|()| UNDEFINED.into()),
        "shownStatusState" => node(graph, op).map(|n| enc_or_null(graph.shown_status_state(n))),
        "statusPlacement" => node(graph, op).map(|n| enc_str(graph.status_placement(n))),
        "effectiveStatus" => node(graph, op).map(|n| {
            graph
                .effective_status(n)
                .map_or_else(|| "null".into(), |s| enc_js(&s))
        }),
        // design-memory/
        "readDesignMemory" | "cachedDesignMemory" => Ok(enc_or_null(graph.read_design_memory())),
        "writeDesignMemory" => graph
            .write_design_memory(given(op, "memory").as_ref())
            .map(|()| UNDEFINED.into()),
        // behaviours/
        "hasBehaviour" => node(graph, op).map(|n| graph.has_behaviour(n).to_string()),
        "layerPath" => (|| {
            let root = text(op, "rootId")?;
            let id = text(op, "id")?;
            Ok(enc_js(&graph.layer_path(&root, &id)?))
        })(),
        "findLayerByPath" => (|| {
            let root = text(op, "rootId")?;
            let path = text(op, "path")?;
            Ok(graph
                .find_layer_by_path(&root, &path)?
                .map_or_else(|| UNDEFINED.into(), |id| enc_js(&id)))
        })(),
        "behaviourOwner" => node(graph, op).map(|n| {
            graph
                .behaviour_owner(n)
                .and_then(|o| o.id.value())
                .map_or_else(|| UNDEFINED.into(), enc_js)
        }),
        "readBehaviour" => node(graph, op).map(|n| enc_or_null(behaviours::read_behaviour(n))),
        "withBehaviour" => node(graph, op).and_then(|n| {
            behaviours::with_behaviour(n, given(op, "behaviour").as_ref()).map(|e| enc_entries(&e))
        }),
        // icons/
        "readIcon" => node(graph, op).map(|n| enc_or_null(icons::read_icon(n))),
        "acceptsContent" => node(graph, op).map(|n| icons::accepts_content(n).to_string()),
        "withIcon" => node(graph, op)
            .and_then(|n| icons::with_icon(n, given(op, "icon").as_ref()).map(|e| enc_entries(&e))),
        "iconNames" => (|| {
            let nodes: Vec<&SceneNode> = if field(op, "ids").is_none() {
                graph.nodes().collect()
            } else {
                let mut out = Vec::new();
                for id in text_list(op, "ids")? {
                    let id = JsString::from(id.as_str());
                    out.push(
                        graph
                            .node(&id)
                            .ok_or_else(|| invalid(format!("no node \"{id}\"")))?,
                    );
                }
                out
            };
            Ok(enc(&JsValue::Array(icons::icon_names(nodes))))
        })(),
        "readIconTint" => node(graph, op).map(|n| enc(&icons::read_icon_tint(n))),
        "withIconTint" => (|| {
            let paints = list(op, "paints")?
                .iter()
                .map(|p| {
                    let p = schema::plain(p);
                    schema::picklist(&p, &["fill", "stroke"])
                        .ok_or_else(|| invalid("\"paints\" must list \"fill\" and \"stroke\""))
                })
                .collect::<R<Vec<JsValue>>>()?;
            let found = node(graph, op)?;
            Ok(enc_entries(&icons::with_icon_tint(found, &paints)?))
        })(),
        // color/okhcl.ts
        "getNodeOkHCLPayloads" => {
            node(graph, op).map(|n| enc(&JsValue::Array(color::get_node_okhcl_payloads(n))))
        }
        "getFillOkHCL" | "getStrokeOkHCL" => node(graph, op).and_then(|n| {
            let kind = if name == "getFillOkHCL" {
                "fill"
            } else {
                "stroke"
            };
            Ok(enc_or_null(color::get_paint_okhcl(
                n,
                kind,
                num(op, "index")?,
            )))
        }),
        "clearNodeFillOkHCL" | "clearNodeStrokeOkHCL" => node(graph, op).and_then(|n| {
            let kind = if name == "clearNodeFillOkHCL" {
                "fill"
            } else {
                "stroke"
            };
            Ok(enc_entries(&color::clear_node_okhcl(
                n,
                kind,
                num(op, "index")?,
            )?))
        }),
        // figjam/
        "figJamTextSize" => node(graph, op).map(|n| enc_str(figjam::fig_jam_text_size(n))),
        "figJamTypeface" => node(graph, op)
            .map(|n| figjam::fig_jam_typeface(n).map_or_else(|| "null".into(), enc_str)),
        "figJamLineStyle" => {
            node(graph, op).and_then(|n| figjam::fig_jam_line_style(n).map(enc_str))
        }
        _ => return None,
    })
}

/// Port of `runFeaturesScript` (`features.ts:249`).
pub fn run_features_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, feature_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn results(script: &str) -> String {
        let out = run_features_script(script.into()).unwrap_or_default();
        let end = out.find(",\"events\"").unwrap_or(out.len());
        out[..end].to_owned()
    }

    #[test]
    fn a_document_without_a_workflow_reads_the_handoff_preset() {
        let out = results(r#"[{"op":"readStoredStatusWorkflow"},{"op":"readDesignMemory"}]"#);
        assert_eq!(
            out,
            r#"{"results":[{"ok":{"$undefined":true}},{"ok":null}]"#
        );
        let out = results(r#"[{"op":"readStatusWorkflow"}]"#);
        assert!(out.contains(r#""preset":"handoff""#), "{out}");
    }

    #[test]
    fn a_written_status_shows_on_a_frame_on_the_page() {
        let out = results(
            r#"[{"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"status":"completed"}},{"op":"effectiveStatus","id":"0:3"},{"op":"statusPlacement","id":"0:3"},{"op":"statusPlacement","id":"0:2"}]"#,
        );
        assert_eq!(
            out,
            r#"{"results":[{"ok":"0:3"},{"ok":"completed"},{"ok":"ok"},{"ok":"type"}]"#
        );
    }

    #[test]
    fn errors_name_the_argument() {
        let out = results(
            r#"[{"op":"readIcon"},{"op":"readIcon","id":"x"},{"op":"readPluginData","id":"0:1","field":"nope"}]"#,
        );
        assert_eq!(
            out,
            r#"{"results":[{"error":"InvalidOp: \"id\" must be a string"},{"error":"InvalidOp: no node \"x\""},{"error":"InvalidOp: unknown plugin-data field \"nope\""}]"#
        );
    }
}
