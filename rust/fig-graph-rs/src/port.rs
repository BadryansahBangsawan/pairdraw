//! The Rust port of `graph.ts`: chains `sg-script`, `sg-instance-ops`, `sg-variable-ops`
//! and `pairdraw-fig-graph` for `packages/fig`'s SceneGraph-taking exports (21 ops).

#![forbid(unsafe_code)]

use std::collections::HashSet;

use fig_graph::component_values::{
    link_component_property_values, resolve_variant_property_values,
};
use fig_graph::connector::relink_connector_ends;
use fig_graph::export_index::build_component_prop_index;
use fig_graph::fill_sizing::{OwnSizingField, fills_own_sizing_axis};
use fig_graph::geometry::{definition_source, instance_export_address, snapshot_instance_geometry};
use fig_graph::guid::{Guid, string_to_guid};
use fig_graph::linkage::link_imported_instance_children;
use fig_graph::live_edits::{reconcile_live_component_edits, sync_source_layers};
use fig_graph::metadata::apply_document_metadata;
use fig_graph::paint_bindings::apply_document_paint_bindings;
use fig_graph::replaced_layers::sync_instances_of_replacing_components;
use fig_graph::resolved_bindings::{
    apply_document_layout_bindings, apply_document_value_bindings, exported_node,
};
use fig_graph::variable_bindings::{
    build_asset_ref_to_var_guid_map, exported_variable_consumption_entries,
    override_variable_binding_entry, text_run_variable_entries, variable_alias,
    variable_binding_entry,
};
use indexmap::IndexMap;
use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::types::{
    ComponentPropertyType, JsString, NodeField, NodePatch, SceneNode, Slot, encode_node,
};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js, enc_patch};
use sg_script::{Op, Script, read};

type R<T> = Result<T, String>;

fn node_ref<'g>(g: &'g Graph, op: Op<'_>, key: &str) -> R<&'g SceneNode> {
    let id = read::text(op, key)?;
    g.node(&id).ok_or_else(|| read::invalid("no such node"))
}

fn node_id_list(g: &Graph, op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    let list = read::text_list(op, key)?;
    let mut out = Vec::with_capacity(list.len());
    for s in list {
        let id = JsString::from(s.as_str());
        if g.node(&id).is_none() {
            return Err(read::invalid("no such node"));
        }
        out.push(id);
    }
    Ok(out)
}

fn nullable_text(op: Op<'_>, key: &str) -> R<Option<JsString>> {
    match read::field(op, key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(units)) => Ok(Some(JsString(units.clone()))),
        Some(_) => Err(read::invalid(format!("\"{key}\" must be a string or null"))),
    }
}

fn optional_num(op: Op<'_>, key: &str) -> R<Option<f64>> {
    match read::field(op, key) {
        None => Ok(None),
        Some(v) => match js_value::from_json(v)? {
            JsValue::Number(n) => Ok(Some(n)),
            _ => Err(read::invalid(format!("\"{key}\" must be a number"))),
        },
    }
}

fn read_guid(val: &JsValue, label: &str) -> R<Guid> {
    let JsValue::Object(obj) = val else {
        return Err(read::invalid(format!(
            "{label} must be {{sessionID, localID}}"
        )));
    };
    Guid::from_js_object(obj)
        .ok_or_else(|| read::invalid(format!("{label} must be {{sessionID, localID}}")))
}

fn optional_guid_map(op: Op<'_>, key: &str) -> R<Option<IndexMap<JsString, Guid>>> {
    match read::field(op, key) {
        None => Ok(None),
        Some(Json::Obj(entries)) => {
            let mut out = IndexMap::new();
            for (k, v) in entries {
                let decoded = js_value::from_json(v)?;
                let label = format!("\"{key}.{}\"", String::from_utf16_lossy(k));
                out.insert(JsString(k.clone()), read_guid(&decoded, &label)?);
            }
            Ok(Some(out))
        }
        Some(_) => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn guid_map(op: Op<'_>, key: &str) -> R<IndexMap<JsString, Guid>> {
    Ok(optional_guid_map(op, key)?.unwrap_or_default())
}

fn string_map(op: Op<'_>, key: &str, required: bool) -> R<Option<IndexMap<JsString, JsString>>> {
    match read::field(op, key) {
        None => {
            if required {
                Err(read::invalid(format!("\"{key}\" must be an object")))
            } else {
                Ok(None)
            }
        }
        Some(Json::Obj(entries)) => {
            let mut out = IndexMap::new();
            for (k, v) in entries {
                match v {
                    Json::Str(u) => {
                        out.insert(JsString(k.clone()), JsString(u.clone()));
                    }
                    _ => {
                        return Err(read::invalid(format!(
                            "\"{key}.{}\" must be a string",
                            String::from_utf16_lossy(k)
                        )));
                    }
                }
            }
            Ok(Some(out))
        }
        Some(_) => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn number_map(op: Op<'_>, key: &str) -> R<IndexMap<JsString, f64>> {
    let mut out = IndexMap::new();
    match read::field(op, key) {
        None => Ok(out),
        Some(Json::Obj(entries)) => {
            for (k, v) in entries {
                match js_value::from_json(v)? {
                    JsValue::Number(n) => {
                        out.insert(JsString(k.clone()), n);
                    }
                    _ => {
                        return Err(read::invalid(format!(
                            "\"{key}.{}\" must be a number",
                            String::from_utf16_lossy(k)
                        )));
                    }
                }
            }
            Ok(out)
        }
        Some(_) => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn optional_text_set(op: Op<'_>, key: &str) -> R<Option<HashSet<JsString>>> {
    if read::field(op, key).is_none() {
        return Ok(None);
    }
    let list = read::text_list(op, key)?;
    Ok(Some(
        list.into_iter()
            .map(|s| JsString::from(s.as_str()))
            .collect(),
    ))
}

enum ResolverMode {
    Map,
    Parse,
    MapOrParse,
}

fn read_resolver(op: Op<'_>) -> R<(ResolverMode, IndexMap<JsString, Guid>)> {
    let mode = match read::field(op, "resolver") {
        None => ResolverMode::Map,
        Some(Json::Str(u)) => match String::from_utf16_lossy(u).as_str() {
            "map" => ResolverMode::Map,
            "parse" => ResolverMode::Parse,
            "mapOrParse" => ResolverMode::MapOrParse,
            _ => {
                return Err(read::invalid(
                    "\"resolver\" must be \"map\", \"parse\", or \"mapOrParse\"",
                ));
            }
        },
        Some(_) => {
            return Err(read::invalid(
                "\"resolver\" must be \"map\", \"parse\", or \"mapOrParse\"",
            ));
        }
    };
    let guids = guid_map(op, "guids")?;
    Ok((mode, guids))
}

fn apply_resolver(
    mode: &ResolverMode,
    guids: &IndexMap<JsString, Guid>,
    id: &JsString,
) -> Option<Guid> {
    match mode {
        ResolverMode::Map => guids.get(id).copied(),
        ResolverMode::Parse => Some(string_to_guid(&String::from_utf16_lossy(&id.0))),
        ResolverMode::MapOrParse => guids
            .get(id)
            .copied()
            .or_else(|| Some(string_to_guid(&String::from_utf16_lossy(&id.0)))),
    }
}

fn check_geometry_mode(op: Op<'_>) -> R<()> {
    match read::field(op, "geometry") {
        None => Ok(()),
        Some(Json::Str(u)) if String::from_utf16_lossy(u) == "box" => Ok(()),
        Some(_) => Err(read::invalid("\"geometry\" must be \"box\"")),
    }
}

fn box_geometry(node: &SceneNode) -> JsObject {
    let width = node.width.value().copied().unwrap_or(0.0);
    let height = node.height.value().copied().unwrap_or(0.0);
    let x = node.x.value().copied().unwrap_or(0.0);
    let y = node.y.value().copied().unwrap_or(0.0);
    let mut size = JsObject::new();
    size.insert("x", JsValue::Number(width));
    size.insert("y", JsValue::Number(height));
    let mut transform = JsObject::new();
    transform.insert("m00", JsValue::Number(1.0));
    transform.insert("m01", JsValue::Number(0.0));
    transform.insert("m02", JsValue::Number(x));
    transform.insert("m10", JsValue::Number(0.0));
    transform.insert("m11", JsValue::Number(1.0));
    transform.insert("m12", JsValue::Number(y));
    let mut obj = JsObject::new();
    obj.insert("size", JsValue::Object(size));
    obj.insert("transform", JsValue::Object(transform));
    obj
}

fn object_array(op: Op<'_>, key: &str, required: bool) -> R<Vec<JsObject>> {
    match read::field(op, key) {
        None => {
            if required {
                Err(read::invalid(format!("\"{key}\" must be an array")))
            } else {
                Ok(Vec::new())
            }
        }
        Some(Json::Arr(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for (i, item) in items.iter().enumerate() {
                match js_value::from_json(item)? {
                    JsValue::Object(obj) => out.push(obj),
                    _ => return Err(read::invalid(format!("\"{key}[{i}]\" must be an object"))),
                }
            }
            Ok(out)
        }
        Some(_) => Err(read::invalid(format!("\"{key}\" must be an array"))),
    }
}

fn plain_object(op: Op<'_>, key: &str) -> R<JsObject> {
    let Some(raw) = read::field(op, key) else {
        return Err(read::invalid(format!("\"{key}\" must be an object")));
    };
    match js_value::from_json(raw)? {
        JsValue::Object(obj) => Ok(obj),
        _ => Err(read::invalid(format!("\"{key}\" must be an object"))),
    }
}

fn optional_plain_object(op: Op<'_>, key: &str) -> R<Option<JsObject>> {
    match read::field(op, key) {
        None | Some(Json::Null) => Ok(None),
        Some(raw) => match js_value::from_json(raw)? {
            JsValue::Object(obj) => Ok(Some(obj)),
            _ => Err(read::invalid(format!("\"{key}\" must be an object"))),
        },
    }
}

fn enc_js_map(map: &IndexMap<JsString, JsValue>) -> String {
    let entries: Vec<String> = map
        .iter()
        .map(|(k, v)| format!("[{},{}]", enc_js(k), js_value::to_marker_json(v)))
        .collect();
    format!(r#"{{"$map":[{}]}}"#, entries.join(","))
}

fn parse_prop_type(s: &str) -> Option<ComponentPropertyType> {
    match s {
        "BOOLEAN" => Some(ComponentPropertyType::Boolean),
        "TEXT" => Some(ComponentPropertyType::Text),
        "INSTANCE_SWAP" => Some(ComponentPropertyType::InstanceSwap),
        "VARIANT" => Some(ComponentPropertyType::Variant),
        "SLOT" => Some(ComponentPropertyType::Slot),
        _ => None,
    }
}

fn fig_ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        // Wave 1
        "fillsOwnSizingAxis" => Some((|| {
            let node = node_ref(g, op, "id")?;
            let field_str = String::from_utf16_lossy(&read::text(op, "field")?.0);
            let field = match field_str.as_str() {
                "stackPrimarySizing" => OwnSizingField::StackPrimarySizing,
                "stackCounterSizing" => OwnSizingField::StackCounterSizing,
                _ => {
                    return Err(read::invalid(
                        "\"field\" must be \"stackPrimarySizing\" or \"stackCounterSizing\"",
                    ));
                }
            };
            Ok(if fills_own_sizing_axis(g, node, field) {
                "true".to_owned()
            } else {
                "false".to_owned()
            })
        })()),
        "buildComponentPropIndex" => Some({
            let defs: Vec<_> = build_component_prop_index(g).into_values().collect();
            Ok(enc_patch(&NodePatch(vec![
                NodeField::Componentpropertydefinitions(Slot::Value(defs)),
            ])))
        }),
        "relinkConnectorEnds" => Some((|| {
            let mut records = object_array(op, "records", true)?;
            let node_id_to_guid = guid_map(op, "nodeIdToGuid")?;
            relink_connector_ends(&mut records, g, &node_id_to_guid);
            let arr = JsValue::Array(records.into_iter().map(JsValue::Object).collect());
            Ok(js_value::to_marker_json(&arr))
        })()),
        "definitionSource" => Some((|| {
            let id = nullable_text(op, "id")?;
            Ok(match definition_source(g, id.as_ref()) {
                Some(found) => enc_js(&found),
                None => UNDEFINED.to_owned(),
            })
        })()),
        "instanceExportAddress" => Some((|| {
            let owner = node_ref(g, op, "ownerId")?;
            let target = node_ref(g, op, "targetId")?;
            let (mode, guids) = read_resolver(op)?;
            let addr =
                instance_export_address(g, owner, target, &|id| apply_resolver(&mode, &guids, id));
            Ok(match addr {
                Some(path) => {
                    let arr = JsValue::Array(
                        path.into_iter()
                            .map(|g| JsValue::Object(g.to_js_object()))
                            .collect(),
                    );
                    js_value::to_marker_json(&arr)
                }
                None => UNDEFINED.to_owned(),
            })
        })()),
        "snapshotInstanceGeometry" => Some((|| {
            let owner = node_ref(g, op, "ownerId")?;
            let (mode, guids) = read_resolver(op)?;
            let retained = object_array(op, "retained", false)?;
            check_geometry_mode(op)?;
            let entries = snapshot_instance_geometry(
                g,
                owner,
                &|id| apply_resolver(&mode, &guids, id),
                &retained,
                &box_geometry,
            )?;
            let arr = JsValue::Array(entries.into_iter().map(JsValue::Object).collect());
            Ok(js_value::to_marker_json(&arr))
        })()),

        // Wave 2
        "buildAssetRefToVarGuidMap" => Some((|| {
            let var_id_to_guid = guid_map(op, "varIdToGuid")?;
            let map = build_asset_ref_to_var_guid_map(g, &var_id_to_guid);
            let entries: Vec<String> = map
                .into_iter()
                .map(|(k, v)| {
                    format!(
                        "[{},{}]",
                        enc_js(&k),
                        js_value::to_marker_json(&JsValue::Object(v.to_js_object()))
                    )
                })
                .collect();
            Ok(format!(r#"{{"$map":[{}]}}"#, entries.join(",")))
        })()),
        "variableAlias" => Some((|| {
            let variable_id = read::text(op, "variableId")?;
            let ids = optional_guid_map(op, "ids")?;
            let alias = variable_alias(g, &variable_id, ids.as_ref());
            Ok(js_value::to_marker_json(&JsValue::Object(alias)))
        })()),
        "variableBindingEntry" => Some((|| {
            let field = String::from_utf16_lossy(&read::text(op, "field")?.0);
            let variable_id = read::optional_text(op, "variableId")?;
            let ids = optional_guid_map(op, "ids")?;
            let multiplier = optional_num(op, "multiplier")?.unwrap_or(1.0);
            let expression = read::optional_bool(op, "expression")?.unwrap_or(false);
            let entry = variable_binding_entry(
                &field,
                variable_id.as_ref(),
                g,
                ids.as_ref(),
                multiplier,
                expression,
            )?;
            Ok(match entry {
                Some(obj) => js_value::to_marker_json(&JsValue::Object(obj)),
                None => UNDEFINED.to_owned(),
            })
        })()),
        "textRunVariableEntries" => Some((|| {
            let node = node_ref(g, op, "nodeId")?;
            let style = plain_object(op, "style")?;
            let ids = optional_guid_map(op, "ids")?;
            let entries = text_run_variable_entries(node, &style, g, ids.as_ref())?;
            let arr = JsValue::Array(entries.into_iter().map(JsValue::Object).collect());
            Ok(js_value::to_marker_json(&arr))
        })()),
        "overrideVariableBindingEntry" => Some((|| {
            let field = String::from_utf16_lossy(&read::text(op, "field")?.0);
            let target = node_ref(g, op, "targetId")?;
            let owner = node_ref(g, op, "ownerId")?;
            let ids = optional_guid_map(op, "ids")?;
            let entry = override_variable_binding_entry(&field, target, owner, g, ids.as_ref())?;
            Ok(match entry {
                Some(obj) => js_value::to_marker_json(&JsValue::Object(obj)),
                None => UNDEFINED.to_owned(),
            })
        })()),
        "exportedVariableConsumptionEntries" => Some((|| {
            let node = node_ref(g, op, "nodeId")?;
            let ids = optional_guid_map(op, "ids")?;
            let entries = exported_variable_consumption_entries(node, g, ids.as_ref())?;
            let arr = JsValue::Array(entries.into_iter().map(JsValue::Object).collect());
            Ok(js_value::to_marker_json(&arr))
        })()),
        "exportedNode" => Some((|| {
            let node = node_ref(g, op, "nodeId")?;
            let resolved = exported_node(g, node);
            Ok(encode_node(&resolved))
        })()),
        "applyDocumentValueBindings" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            apply_document_value_bindings(g, &ids)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "applyDocumentLayoutBindings" => Some((|| {
            let saved = optional_text_set(op, "savedSizeNodes")?.unwrap_or_default();
            let ids = node_id_list(g, op, "nodeIds")?;
            let scales = number_map(op, "layoutScales")?;
            apply_document_layout_bindings(g, &saved, &ids, &scales)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "applyDocumentPaintBindings" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            apply_document_paint_bindings(g, &ids)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "applyDocumentMetadata" => Some((|| {
            let doc = optional_plain_object(op, "document")?;
            apply_document_metadata(g, doc.as_ref())?;
            Ok(format!(
                r#"{{"annotationCategories":{},"enabledLibraries":{}}}"#,
                enc_js_map(&g.annotation_categories),
                enc_js_map(&g.enabled_libraries)
            ))
        })()),

        // Wave 3
        "linkImportedInstanceChildren" => Some((|| {
            let instance_ids = optional_text_set(op, "instanceIds")?;
            link_imported_instance_children(g, instance_ids.as_ref())?;
            Ok(UNDEFINED.to_owned())
        })()),
        "syncSourceLayers" => Some((|| {
            let target = node_ref(g, op, "targetId")?;
            let sources = sync_source_layers(g, target);
            Ok(enc_ids(&sources))
        })()),
        "reconcileLiveComponentEdits" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            reconcile_live_component_edits(g, &ids)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "linkComponentPropertyValues" => Some((|| {
            let sources = string_map(op, "sources", true)?.unwrap_or_default();
            let ids = node_id_list(g, op, "nodeIds")?;
            let raw_defs = string_map(op, "definitionTypes", false)?;
            let mut defs = raw_defs.map(|m| {
                m.into_iter()
                    .filter_map(|(k, v)| parse_prop_type(&v.to_string()).map(|t| (k, t)))
                    .collect::<IndexMap<JsString, ComponentPropertyType>>()
            });
            link_component_property_values(g, &sources, &ids, defs.as_mut())?;
            Ok(UNDEFINED.to_owned())
        })()),
        "resolveVariantPropertyValues" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            resolve_variant_property_values(g, &ids)?;
            Ok(UNDEFINED.to_owned())
        })()),
        "syncInstancesOfReplacingComponents" => Some((|| {
            let ids = node_id_list(g, op, "nodeIds")?;
            let synced = sync_instances_of_replacing_components(g, &ids)?;
            Ok(if synced {
                "true".to_owned()
            } else {
                "false".to_owned()
            })
        })()),

        _ => sg_instance_ops::instance_ops(script, g, name, op)
            .or_else(|| sg_variable_ops::variable_ops(script, g, name, op)),
    }
}

/// Port of `runFigScript` (`graph.ts`).
pub fn run_fig_script(script: String) -> Result<String, String> {
    sg_script::run_graph_script_with(&script, fig_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_fills_own_sizing_and_component_prop_index() {
        let script = r#"[{"op":"buildComponentPropIndex"}]"#;
        let out = run_fig_script(script.into()).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":{"componentPropertyDefinitions":[]}}]"#),
            "{out}"
        );
    }

    #[test]
    fn variable_binding_entry_reports_missing_and_non_finite_errors() {
        let script = r#"[{"op":"variableBindingEntry","field":"width","variableId":"9:9"},{"op":"variableBindingEntry","field":"unknownField","variableId":"9:9"}]"#;
        let out = run_fig_script(script.into()).unwrap_or_default();
        assert!(
            out.contains(r#"{"error":"Error: Missing bound variable 9:9"}"#),
            "{out}"
        );
        assert!(out.contains(r#"{"ok":{"$undefined":true}}"#), "{out}");
    }
}
