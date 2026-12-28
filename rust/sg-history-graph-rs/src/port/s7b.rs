//! Driver operations for checkpoints (`checkpoint.ts`), transfer (`transfer/`), document
//! metadata/assets, and `collectSceneMutation` (`mutation-impact.ts:70`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use indexmap::IndexMap;
use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::checkpoint::{
    EditCheckpoint, GraphCheckpoint, capture_edit_checkpoint, capture_graph_checkpoint,
};
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::mutation_impact::SceneMutationImpact;
use scene_graph::scene::transfer::{
    GraphTransferInput, GraphTransferPlan, NodeTransferReferences, VariableTransferReferences,
    apply_graph_transfer, capture_transferred_state, prepare_graph_transfer, prepare_node_transfer,
    prepare_variable_transfer, remap_copied_references, remove_graph_transfer,
};
use scene_graph::scene::variables::{VarType, VarValue};
use scene_graph::scene::{Graph, NodeEvent};
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyType, Field, InstanceOverrideState, JsString,
    NodeField, NodePatch, NodeType, Record, SceneNode, Slot, encode_node, read_spelled,
};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js, enc_num, enc_str};
use sg_script::read::{
    field, invalid, node_fields, num, op_list, optional_bool, optional_text, text, text_list,
    text_or_null, units_text,
};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

pub(super) enum StoredCheckpoint {
    Graph(GraphCheckpoint),
    Edit(EditCheckpoint),
}

#[derive(Default)]
pub(super) struct S7bState {
    checkpoints: HashMap<JsString, StoredCheckpoint>,
    sources: HashMap<JsString, Graph>,
    plans: HashMap<JsString, GraphTransferPlan>,
    next_transfer: u64,
}

thread_local! {
    static CAPTURED_SOURCE: RefCell<Option<Graph>> = const { RefCell::new(None) };
    static COLLECT_INPUT: RefCell<Option<Vec<Json>>> = const { RefCell::new(None) };
    static COLLECT_OUTPUT: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn undefined() -> R<String> {
    Ok(UNDEFINED.to_owned())
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

fn enc_bytes(bytes: &[u8]) -> String {
    let items: Vec<String> = bytes.iter().map(|b| b.to_string()).collect();
    format!("[{}]", items.join(","))
}

fn enc_node_map<'a>(map: impl Iterator<Item = (&'a JsString, &'a SceneNode)>) -> String {
    let items: Vec<String> = map
        .map(|(id, node)| format!("[{},{}]", enc_js(id), encode_node(node)))
        .collect();
    format!("[{}]", items.join(","))
}

fn enc_str_record(record: &Record<JsString>) -> String {
    let items: Vec<String> = record
        .0
        .iter()
        .map(|(k, v)| format!("{}:{}", enc_js(k), enc_js(v)))
        .collect();
    format!("{{{}}}", items.join(","))
}

fn enc_plan(plan: &GraphTransferPlan) -> String {
    let node_ids: Vec<String> = plan
        .node_ids
        .iter()
        .map(|(k, v)| format!("[{},{}]", enc_js(k), enc_js(v)))
        .collect();
    let nodes: Vec<String> = plan
        .nodes
        .iter()
        .map(|n| {
            format!(
                "{{\"id\":{},\"type\":{},\"parentId\":{}}}",
                enc_js(&n.id),
                enc_js(&n.type_),
                enc_js(&n.parent_id)
            )
        })
        .collect();
    let vars = enc_ids(plan.variables.iter().map(|v| &v.id));
    let cols = enc_ids(plan.collections.iter().map(|c| &c.id));
    let active: Vec<String> = plan
        .active_modes
        .iter()
        .map(|(k, v)| format!("[{},{}]", enc_js(k), enc_js(v)))
        .collect();
    let images: Vec<String> = plan
        .images
        .iter()
        .map(|(h, b)| format!("[{},{}]", enc_js(h), enc_bytes(b)))
        .collect();
    format!(
        "{{\"nodeIds\":[{}],\"rootIds\":{},\"dependencyPageIds\":{},\"nodes\":[{}],\"variables\":{},\"collections\":{},\"activeModes\":[{}],\"images\":[{}]}}",
        node_ids.join(","),
        enc_ids(&plan.root_ids),
        enc_ids(&plan.dependency_page_ids),
        nodes.join(","),
        vars,
        cols,
        active.join(","),
        images.join(",")
    )
}

fn byte_array(op: Op<'_>, key: &str) -> R<Vec<u8>> {
    let Some(Json::Arr(items)) = field(op, key) else {
        return Err(invalid(format!("\"{key}\" must be a byte list")));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Json::Num(n) = item else {
            return Err(invalid(format!("\"{key}\" must be a byte list")));
        };
        if !n.is_finite() || n.fract() != 0.0 || *n < 0.0 || *n > 255.0 {
            return Err(invalid(format!("\"{key}\" must be a byte list")));
        }
        out.push(*n as u8);
    }
    Ok(out)
}

fn string_pairs(op: Op<'_>, key: &str) -> R<IndexMap<JsString, JsString>> {
    let mut out = IndexMap::new();
    let Some(val) = field(op, key) else {
        return Ok(out);
    };
    if matches!(val, Json::Null) {
        return Ok(out);
    }
    let Json::Arr(items) = val else {
        return Err(invalid(format!("\"{key}\" must be a list of string pairs")));
    };
    for item in items {
        let Json::Arr(pair) = item else {
            return Err(invalid(format!("\"{key}\" must be a list of string pairs")));
        };
        if pair.len() != 2 {
            return Err(invalid(format!("\"{key}\" must be a list of string pairs")));
        }
        let (Json::Str(a), Json::Str(b)) = (&pair[0], &pair[1]) else {
            return Err(invalid(format!("\"{key}\" must be a list of string pairs")));
        };
        out.insert(JsString(a.clone()), JsString(b.clone()));
    }
    Ok(out)
}

fn parse_node_type(s: &str) -> R<NodeType> {
    let units: Vec<u16> = s.encode_utf16().collect();
    NodeType::from_units(&units).ok_or_else(|| invalid("unsupported node type"))
}

fn parse_prop_type(s: &str) -> R<ComponentPropertyType> {
    match s {
        "BOOLEAN" => Ok(ComponentPropertyType::Boolean),
        "TEXT" => Ok(ComponentPropertyType::Text),
        "INSTANCE_SWAP" => Ok(ComponentPropertyType::InstanceSwap),
        "VARIANT" => Ok(ComponentPropertyType::Variant),
        "SLOT" => Ok(ComponentPropertyType::Slot),
        _ => Err(invalid("unsupported property type")),
    }
}

fn put_patch_field(patch: &mut NodePatch, field: NodeField) {
    patch.put(field);
}

fn tamper_plan(plan: &mut GraphTransferPlan, op: Op<'_>) -> R<()> {
    let kind_js = text(op, "kind")?;
    let kind = units_text(&kind_js.0);
    let idx = |op: Op<'_>| -> R<usize> {
        let n = num(op, "index")?;
        if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
            return Err(invalid("no such plan entry"));
        }
        Ok(n as usize)
    };
    match kind.as_str() {
        "addRoot" => plan.root_ids.push(text(op, "id")?),
        "addDependencyPage" => plan.dependency_page_ids.push(text(op, "id")?),
        "setNodeParent" => {
            let i = idx(op)?;
            let parent = text(op, "parentId")?;
            let entry = plan
                .nodes
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan node"))?;
            entry.parent_id = parent;
        }
        "setNodeId" => {
            let i = idx(op)?;
            let id = text(op, "id")?;
            let entry = plan
                .nodes
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan node"))?;
            entry.id = id;
        }
        "setNodeType" => {
            let i = idx(op)?;
            let ty = text(op, "type")?;
            let entry = plan
                .nodes
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan node"))?;
            entry.type_ = ty;
        }
        "setNodeProps" => {
            let i = idx(op)?;
            let changes = node_fields(op, "changes")?;
            let entry = plan
                .nodes
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan node"))?;
            for f in changes.0 {
                put_patch_field(&mut entry.props, f);
            }
        }
        "setNodeHierarchyProp" => {
            let i = idx(op)?;
            let key_js = text(op, "key")?;
            let key = units_text(&key_js.0);
            let field = match key.as_str() {
                "id" => NodeField::Id(Slot::Value(text(op, "value")?)),
                "parentId" => NodeField::Parentid(Slot::Value(text_or_null(op, "value")?)),
                "childIds" => NodeField::Childids(Slot::Value(
                    text_list(op, "value")?
                        .into_iter()
                        .map(|s| JsString::from(s.as_str()))
                        .collect(),
                )),
                _ => return Err(invalid("unknown hierarchy key")),
            };
            let entry = plan
                .nodes
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan node"))?;
            put_patch_field(&mut entry.props, field);
        }
        "addDescendantOverride" => {
            let i = idx(op)?;
            let target_id = text(op, "targetId")?;
            let field_name = optional_text(op, "field")?;
            let val = optional_text(op, "value")?;
            let entry = plan
                .nodes
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan node"))?;
            let mut overrides = entry
                .props
                .0
                .iter()
                .find_map(|f| match f {
                    NodeField::Instanceoverrides(Slot::Value(o)) => Some(o.clone()),
                    _ => None,
                })
                .unwrap_or(InstanceOverrideState {
                    self_: Vec::new(),
                    descendants: Vec::new(),
                });
            let map = match overrides
                .descendants
                .iter_mut()
                .find(|(k, _)| *k == target_id)
            {
                Some((_, m)) => m,
                None => {
                    overrides.descendants.push((target_id, Vec::new()));
                    let last = overrides.descendants.len() - 1;
                    &mut overrides.descendants[last].1
                }
            };
            if let Some(fname) = field_name {
                let jval = JsValue::String(val.unwrap_or_default().0);
                if let Some(slot) = map.iter_mut().find(|(k, _)| *k == fname) {
                    slot.1 = jval;
                } else {
                    map.push((fname, jval));
                }
            }
            put_patch_field(
                &mut entry.props,
                NodeField::Instanceoverrides(Slot::Value(overrides)),
            );
        }
        "setVariableCollection" => {
            let i = idx(op)?;
            let col = text(op, "collectionId")?;
            let v = plan
                .variables
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan variable"))?;
            v.collection_id = col;
        }
        "duplicateVariable" => {
            let i = idx(op)?;
            let v = plan
                .variables
                .get(i)
                .ok_or_else(|| invalid("no such plan variable"))?
                .clone();
            plan.variables.push(v);
        }
        "duplicateCollection" => {
            let i = idx(op)?;
            let c = plan
                .collections
                .get(i)
                .ok_or_else(|| invalid("no such plan collection"))?
                .clone();
            plan.collections.push(c);
        }
        "setCollectionDefaultMode" => {
            let i = idx(op)?;
            let mode_id = text(op, "modeId")?;
            let c = plan
                .collections
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan collection"))?;
            c.default_mode_id = mode_id;
        }
        "duplicateCollectionMode" => {
            let i = idx(op)?;
            let c = plan
                .collections
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan collection"))?;
            let first = c
                .modes
                .first()
                .ok_or_else(|| invalid("collection has no modes"))?
                .clone();
            c.modes.push(first);
        }
        "removeCollectionVariableId" => {
            let i = idx(op)?;
            let var_id = text(op, "varId")?;
            let c = plan
                .collections
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan collection"))?;
            c.variable_ids.retain(|id| *id != var_id);
        }
        "addCollectionVariableId" => {
            let i = idx(op)?;
            let var_id = text(op, "varId")?;
            let c = plan
                .collections
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan collection"))?;
            c.variable_ids.push(var_id);
        }
        "addVariableValueMode" => {
            let i = idx(op)?;
            let mode_id = text(op, "modeId")?;
            let val = num(op, "value")?;
            let v = plan
                .variables
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan variable"))?;
            v.values_by_mode.insert(mode_id, VarValue::Num(val));
        }
        "setActiveMode" => {
            let col_id = text(op, "collectionId")?;
            let mode_id = text(op, "modeId")?;
            plan.active_modes.insert(col_id, mode_id);
        }
        "setImage" => {
            let hash = text(op, "hash")?;
            let bytes = byte_array(op, "bytes")?;
            plan.images.insert(hash, bytes);
        }
        "setNodePropDefs" => {
            let i = idx(op)?;
            let Some(Json::Arr(raw)) = field(op, "defs") else {
                return Err(invalid("\"defs\" must be a list"));
            };
            let mut defs = Vec::with_capacity(raw.len());
            for item in raw {
                let Json::Obj(entries) = item else {
                    return Err(invalid("def must be an object"));
                };
                let id = text(entries, "id")?;
                let name = text(entries, "name")?;
                let type_str = units_text(&text(entries, "type")?.0);
                let type_ = parse_prop_type(&type_str)?;
                let default_value = text(entries, "defaultValue")?;
                defs.push(ComponentPropertyDefinition {
                    default_value,
                    description: Field::Absent,
                    id,
                    name,
                    preferred_values: Field::Absent,
                    slot_settings: Field::Absent,
                    type_,
                    variant_options: Field::Absent,
                });
            }
            let entry = plan
                .nodes
                .get_mut(i)
                .ok_or_else(|| invalid("no such plan node"))?;
            put_patch_field(
                &mut entry.props,
                NodeField::Componentpropertydefinitions(Slot::Value(defs)),
            );
        }
        _ => return Err(invalid(format!("unknown tamper kind \"{kind}\""))),
    }
    Ok(())
}

fn source_capture_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<R<String>> {
    if name == "__captureSource" {
        let mut counter = 0u64;
        let ids = Rc::new(RefCell::new(move |_: &Graph| {
            counter += 1;
            format!("placeholder:{counter}")
        }));
        let dummy = match Graph::new(ids) {
            Ok(d) => d,
            Err(e) => return Some(Err(e)),
        };
        let stolen = std::mem::replace(g, dummy);
        CAPTURED_SOURCE.with(|cell| *cell.borrow_mut() = Some(stolen));
        return Some(Ok("null".to_owned()));
    }
    super::history_ops(script, g, name, op)
}

pub(super) fn run_s7b(
    g: &mut Graph,
    s7b: &mut S7bState,
    name: &str,
    op: Op<'_>,
) -> Option<R<String>> {
    run_s7b_inner(g, s7b, name, op)
}

fn run_s7b_inner(g: &mut Graph, s7b: &mut S7bState, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        "setDocumentMeta" => Some((|| {
            if field(op, "documentKind").is_some() {
                g.document_kind = text(op, "documentKind")?;
            }
            if field(op, "documentColorSpace").is_some() {
                g.document_color_space = text(op, "documentColorSpace")?;
            }
            if let Some(val) = field(op, "figKiwiVersion") {
                g.fig_kiwi_version = if matches!(val, Json::Null) {
                    None
                } else {
                    Some(num(op, "figKiwiVersion")?)
                };
            }
            if let Some(val) = field(op, "figSchemaDeflated") {
                g.fig_schema_deflated = if matches!(val, Json::Null) {
                    None
                } else {
                    Some(byte_array(op, "figSchemaDeflated")?)
                };
            }
            if field(op, "rootId").is_some() {
                g.set_root_id(text(op, "rootId")?);
            }
            undefined()
        })()),
        "getDocumentMeta" => Some(Ok(format!(
            "{{\"rootId\":{},\"documentKind\":{},\"documentColorSpace\":{},\"figKiwiVersion\":{},\"figSchemaDeflated\":{}}}",
            enc_js(g.root_id()),
            enc_js(&g.document_kind),
            enc_js(&g.document_color_space),
            g.fig_kiwi_version
                .map_or_else(|| "null".to_owned(), enc_num),
            g.fig_schema_deflated
                .as_deref()
                .map_or_else(|| "null".to_owned(), enc_bytes)
        ))),
        "setImage" => Some((|| {
            let hash = text(op, "hash")?;
            let bytes = byte_array(op, "bytes")?;
            g.set_image(hash, bytes);
            undefined()
        })()),
        "deleteImage" => Some((|| {
            let hash = text(op, "hash")?;
            Ok(bool_text(g.delete_image(&hash)))
        })()),
        "getImages" => {
            let items: Vec<String> = g
                .images
                .iter()
                .map(|(h, b)| format!("[{},{}]", enc_js(h), enc_bytes(b)))
                .collect();
            Some(Ok(format!("[{}]", items.join(","))))
        }
        "setEnabledLibrary" => Some((|| {
            let id = text(op, "id")?;
            let val = text(op, "value")?;
            g.enabled_libraries.insert(id, JsValue::String(val.0));
            undefined()
        })()),
        "deleteEnabledLibrary" => Some((|| {
            let id = text(op, "id")?;
            Ok(bool_text(g.enabled_libraries.shift_remove(&id).is_some()))
        })()),
        "mutateNodeDirect" => Some((|| {
            let id = text(op, "id")?;
            let field_name = units_text(&text(op, "field")?.0);
            let node = g.node_mut(&id).ok_or_else(|| invalid("no such node"))?;
            match field_name.as_str() {
                "opacity" => node.opacity = Field::Value(num(op, "value")?),
                "x" => node.x = Field::Value(num(op, "value")?),
                "name" => node.name = Field::Value(text(op, "value")?),
                "id" => node.id = Field::Value(text(op, "value")?),
                "type" => {
                    let s = units_text(&text(op, "value")?.0);
                    node.type_ = Field::Value(parse_node_type(&s)?);
                }
                "parentId" => node.parent_id = Field::Value(text_or_null(op, "value")?),
                "componentId" => node.component_id = Field::Value(text_or_null(op, "value")?),
                "sourceId" => {
                    let v = text_or_null(op, "value")?;
                    if let Field::Value(src) = &mut node.source {
                        src.id = v;
                    }
                }
                _ => {
                    return Err(invalid(format!(
                        "unsupported direct field \"{field_name}\""
                    )));
                }
            }
            undefined()
        })()),
        "mutateVariableDirect" => Some((|| {
            let id = text(op, "id")?;
            let field_name = units_text(&text(op, "field")?.0);
            let var = g
                .variable_mut(&id)
                .ok_or_else(|| invalid("no such variable"))?;
            match field_name.as_str() {
                "id" => var.id = text(op, "value")?,
                "collectionId" => var.collection_id = text(op, "value")?,
                "type" => {
                    let v = text(op, "value")?;
                    var.type_ =
                        VarType::parse(&v.0).ok_or_else(|| invalid("unsupported variable type"))?;
                }
                "name" => var.name = text(op, "value")?,
                _ => {
                    return Err(invalid(format!(
                        "unsupported direct variable field \"{field_name}\""
                    )));
                }
            }
            undefined()
        })()),
        "replaceNodeObject" => Some((|| {
            let id = text(op, "id")?;
            Ok(bool_text(g.replace_node_object(&id)))
        })()),
        "replaceVariableObject" => Some((|| {
            let id = text(op, "id")?;
            Ok(bool_text(g.replace_variable_object(&id)))
        })()),
        // Checkpoints
        "checkpointCapture" => Some((|| {
            let cp_name = text(op, "name")?;
            let kind = optional_text(op, "kind")?
                .map(|k| units_text(&k.0))
                .unwrap_or_else(|| "graph".to_owned());
            if s7b.checkpoints.contains_key(&cp_name) {
                return Err(invalid(format!(
                    "checkpoint \"{}\" already exists",
                    cp_name.spelled()
                )));
            }
            let stored = match kind.as_str() {
                "graph" => StoredCheckpoint::Graph(capture_graph_checkpoint(g)),
                "edit" => StoredCheckpoint::Edit(capture_edit_checkpoint(g)),
                _ => return Err(invalid(format!("unknown checkpoint kind \"{kind}\""))),
            };
            s7b.checkpoints.insert(cp_name, stored);
            undefined()
        })()),
        "checkpointAssertPropertiesOnly" => Some((|| {
            let cp_name = text(op, "name")?;
            let stored = s7b
                .checkpoints
                .get(&cp_name)
                .ok_or_else(|| invalid("no such checkpoint"))?;
            match stored {
                StoredCheckpoint::Graph(cp) => {
                    cp.assert_properties_only(g)?;
                    undefined()
                }
                StoredCheckpoint::Edit(cp) => {
                    let changed = cp.assert_properties_only(g)?;
                    Ok(enc_node_map(changed.iter()))
                }
            }
        })()),
        "checkpointChangedNodes" => Some((|| {
            let cp_name = text(op, "name")?;
            let stored = s7b
                .checkpoints
                .get(&cp_name)
                .ok_or_else(|| invalid("no such checkpoint"))?;
            match stored {
                StoredCheckpoint::Edit(cp) => Ok(enc_node_map(cp.changed_nodes(g).iter())),
                StoredCheckpoint::Graph(_) => Err(invalid("not an edit checkpoint")),
            }
        })()),
        "checkpointRestore" => Some((|| {
            let cp_name = text(op, "name")?;
            let stored = s7b
                .checkpoints
                .get(&cp_name)
                .ok_or_else(|| invalid("no such checkpoint"))?;
            match stored {
                StoredCheckpoint::Graph(cp) => cp.restore(g)?,
                StoredCheckpoint::Edit(cp) => cp.restore(g)?,
            }
            undefined()
        })()),
        "checkpointRelease" => Some((|| {
            let cp_name = text(op, "name")?;
            let stored = s7b
                .checkpoints
                .get(&cp_name)
                .ok_or_else(|| invalid("no such checkpoint"))?;
            match stored {
                StoredCheckpoint::Edit(cp) => {
                    cp.release(g);
                    undefined()
                }
                StoredCheckpoint::Graph(_) => Err(invalid("not an edit checkpoint")),
            }
        })()),
        "checkpointSnapshot" => Some((|| {
            let cp_name = text(op, "name")?;
            let stored = s7b
                .checkpoints
                .get(&cp_name)
                .ok_or_else(|| invalid("no such checkpoint"))?;
            match stored {
                StoredCheckpoint::Graph(cp) => Ok(format!(
                    "{{\"nodes\":{},\"variables\":{}}}",
                    enc_node_map(cp.nodes().iter()),
                    enc_ids(cp.variables().keys())
                )),
                StoredCheckpoint::Edit(cp) => Ok(format!(
                    "{{\"variables\":{}}}",
                    enc_ids(cp.variables().keys())
                )),
            }
        })()),
        // Transfer
        "transferSourceCreate" => Some((|| {
            let src_name = text(op, "name")?;
            let mut ops = op_list(op)?.to_vec();
            ops.push(Json::Obj(vec![(
                "op".encode_utf16().collect(),
                Json::Str("__captureSource".encode_utf16().collect()),
            )]));
            let script_str = String::from_utf16_lossy(&js_json::stringify(&Json::Arr(ops)));
            CAPTURED_SOURCE.with(|cell| *cell.borrow_mut() = None);
            let _ = sg_script::run_graph_script_with(&script_str, source_capture_ops)?;
            let captured = CAPTURED_SOURCE
                .with(|cell| cell.borrow_mut().take())
                .ok_or_else(|| invalid("failed to capture source graph"))?;
            s7b.sources.insert(src_name, captured);
            undefined()
        })()),
        "transferPrepare" => Some((|| {
            let plan_name = text(op, "name")?;
            let src_name = text(op, "source")?;
            let source = s7b
                .sources
                .get(&src_name)
                .ok_or_else(|| invalid("no such source"))?;
            let root_ids: Vec<JsString> = text_list(op, "rootIds")?
                .into_iter()
                .map(|s| JsString::from(s.as_str()))
                .collect();
            let dep_ids: Vec<JsString> = text_list(op, "dependencyPageIds")?
                .into_iter()
                .map(|s| JsString::from(s.as_str()))
                .collect();
            let parent_id = text(op, "parentId")?;
            let ns = match optional_text(op, "namespace")? {
                Some(n) => units_text(&n.0),
                None => {
                    s7b.next_transfer += 1;
                    format!("xfer-{}", s7b.next_transfer)
                }
            };
            let plan = prepare_graph_transfer(&GraphTransferInput {
                source,
                root_ids: &root_ids,
                dependency_page_ids: &dep_ids,
                target: g,
                parent_id: &parent_id,
                namespace: &ns,
            })?;
            let encoded = enc_plan(&plan);
            s7b.plans.insert(plan_name, plan);
            Ok(encoded)
        })()),
        "transferTamper" => Some((|| {
            let plan_name = text(op, "plan")?;
            let plan = s7b
                .plans
                .get_mut(&plan_name)
                .ok_or_else(|| invalid("no such plan"))?;
            tamper_plan(plan, op)?;
            undefined()
        })()),
        "transferApply" => Some((|| {
            let plan_name = text(op, "plan")?;
            let plan = s7b
                .plans
                .get(&plan_name)
                .ok_or_else(|| invalid("no such plan"))?
                .clone();
            apply_graph_transfer(g, &plan)?;
            undefined()
        })()),
        "transferRemove" => Some((|| {
            let plan_name = text(op, "plan")?;
            let plan = s7b
                .plans
                .get(&plan_name)
                .ok_or_else(|| invalid("no such plan"))?
                .clone();
            remove_graph_transfer(g, &plan)?;
            undefined()
        })()),
        "transferCaptureState" => Some((|| {
            let out_name = text(op, "name")?;
            let plan_name = text(op, "plan")?;
            let plan = s7b
                .plans
                .get(&plan_name)
                .ok_or_else(|| invalid("no such plan"))?;
            let snap = capture_transferred_state(g, plan)?;
            let encoded = enc_plan(&snap);
            s7b.plans.insert(out_name, snap);
            Ok(encoded)
        })()),
        "transferPrepareVariables" => Some((|| {
            let src_name = text(op, "source")?;
            let source = s7b
                .sources
                .get(&src_name)
                .ok_or_else(|| invalid("no such source"))?;
            let refs = VariableTransferReferences {
                variables: string_pairs(op, "variablesMap")?,
                collections: string_pairs(op, "collectionsMap")?,
                modes: string_pairs(op, "modesMap")?,
            };
            let src_vars: Vec<_> = source.vars().variables().values().cloned().collect();
            let src_cols: Vec<_> = source.vars().collections().values().cloned().collect();
            let (vars, cols) = prepare_variable_transfer(&src_vars, &src_cols, &refs)?;
            let enc_vars: Vec<String> = vars
                .iter()
                .map(|v| {
                    let modes = enc_ids(v.values_by_mode.0.iter().map(|(k, _)| k));
                    format!("[{},{},{}]", enc_js(&v.id), enc_js(&v.collection_id), modes)
                })
                .collect();
            let enc_cols: Vec<String> = cols
                .iter()
                .map(|c| {
                    let modes = enc_ids(c.modes.iter().map(|m| &m.mode_id));
                    format!(
                        "[{},{},{},{}]",
                        enc_js(&c.id),
                        enc_js(&c.default_mode_id),
                        modes,
                        enc_ids(&c.variable_ids)
                    )
                })
                .collect();
            Ok(format!(
                "{{\"variables\":[{}],\"collections\":[{}]}}",
                enc_vars.join(","),
                enc_cols.join(",")
            ))
        })()),
        "transferPrepareNode" => Some((|| {
            let id = text(op, "id")?;
            let node = g.node(&id).ok_or_else(|| invalid("no such node"))?;
            let raw_types = string_pairs(op, "propertyTypesMap")?;
            let mut property_types = IndexMap::new();
            for (k, v) in raw_types {
                property_types.insert(k, parse_prop_type(&units_text(&v.0))?);
            }
            let refs = NodeTransferReferences {
                variables: VariableTransferReferences {
                    variables: string_pairs(op, "variablesMap")?,
                    collections: string_pairs(op, "collectionsMap")?,
                    modes: string_pairs(op, "modesMap")?,
                },
                nodes: string_pairs(op, "nodesMap")?,
                styles: string_pairs(op, "stylesMap")?,
                properties: string_pairs(op, "propertiesMap")?,
                property_types,
            };
            let patch = prepare_node_transfer(node, &refs)?;
            let comp_id = patch.0.iter().find_map(|f| match f {
                NodeField::Componentid(Slot::Value(Some(c))) => Some(enc_js(c)),
                _ => None,
            });
            let bv = patch
                .0
                .iter()
                .find_map(|f| match f {
                    NodeField::Boundvariables(Slot::Value(r)) => Some(enc_str_record(r)),
                    _ => None,
                })
                .unwrap_or_else(|| "{}".to_owned());
            let vm = patch
                .0
                .iter()
                .find_map(|f| match f {
                    NodeField::Variablemodes(Slot::Value(r)) => Some(enc_str_record(r)),
                    _ => None,
                })
                .unwrap_or_else(|| "{}".to_owned());
            let fill_style = patch.0.iter().find_map(|f| match f {
                NodeField::Fillstyleid(Slot::Value(Some(s))) => Some(enc_js(s)),
                _ => None,
            });
            Ok(format!(
                "{{\"componentId\":{},\"boundVariables\":{},\"variableModes\":{},\"fillStyleId\":{}}}",
                comp_id.unwrap_or_else(|| "null".to_owned()),
                bv,
                vm,
                fill_style.unwrap_or_else(|| "null".to_owned())
            ))
        })()),
        "remapCopiedReferences" => Some((|| {
            let mapped = string_pairs(op, "mappedIds")?;
            remap_copied_references(g, &mapped)?;
            undefined()
        })()),
        _ => None,
    }
}

fn accept_event(_: &NodeEvent) -> R<()> {
    Ok(())
}

fn recorder_list(impact: &SceneMutationImpact) -> String {
    format!(
        "[{},{},{},{},{}]",
        enc_ids(&impact.changed_node_ids),
        enc_ids(&impact.previous_parent_ids),
        enc_ids(&impact.current_parent_ids),
        enc_ids(&impact.created_node_ids),
        enc_ids(&impact.deleted_node_ids)
    )
}

fn enc_err(message: &str) -> String {
    enc_js(&JsString(read_spelled(message)))
}

fn collect_driver_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<R<String>> {
    if name != "__runCollect" {
        return super::history_ops(script, g, name, op);
    }
    let items = COLLECT_INPUT
        .with(|cell| cell.borrow_mut().take())
        .unwrap_or_default();
    let mut results: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        let is_collect = match &item {
            Json::Obj(entries) => field(entries, "op").is_some_and(
                |v| matches!(v, Json::Str(s) if units_text(s) == "collectSceneMutation"),
            ),
            _ => false,
        };
        if is_collect && let Json::Obj(entries) = &item {
            let run_one: R<String> = (|| {
                let ops = op_list(entries)?.to_vec();
                let result_val = optional_text(entries, "result")?;
                let _async_op = optional_bool(entries, "asyncOp")?.unwrap_or(false);
                let reject = optional_text(entries, "reject")?;
                let handle = script.record_node_events(
                    &["created", "updated", "deleted", "reparented", "reordered"],
                    accept_event,
                );
                let ran = script.nested(g, &ops);
                let recorded = script.take_recorded(handle);
                ran?;
                if let Some(msg) = reject {
                    return Err(format!("Error: {}", msg.spelled()));
                }
                let mut impact = SceneMutationImpact::new();
                for entry in &recorded {
                    impact.record(&entry.event);
                }
                let res_enc = result_val
                    .as_ref()
                    .map_or_else(|| "null".to_owned(), enc_js);
                Ok(format!(
                    "{{\"ok\":{{\"result\":{},\"impact\":{},\"layoutScope\":{}}}}}",
                    res_enc,
                    recorder_list(&impact),
                    enc_ids(&impact.layout_scope_ids())
                ))
            })();
            match run_one {
                Ok(ok) => results.push(ok),
                Err(e) => results.push(format!("{{\"err\":{}}}", enc_err(&e))),
            }
        } else {
            match script.nested(g, &[item]) {
                Ok(()) => results.push("{\"ok\":true}".to_owned()),
                Err(e) => results.push(format!("{{\"err\":{}}}", enc_err(&e))),
            }
        }
    }
    let nodes: Vec<String> = g.nodes().map(encode_node).collect();
    let out = format!(
        "{{\"results\":[{}],\"nodes\":[{}]}}",
        results.join(","),
        nodes.join(",")
    );
    COLLECT_OUTPUT.with(|cell| *cell.borrow_mut() = Some(out));
    Some(Ok(enc_str("done")))
}

/// Port of `runCollectSceneMutation` (`history.ts:802`).
pub(super) fn run_collect_scene_mutation_sync(script: &str) -> R<String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = match js_json::parse(&units) {
        Some(Json::Arr(ref items)) => items.clone(),
        _ => return Ok("{\"error\":\"script is not a JSON list\"}".to_owned()),
    };
    COLLECT_INPUT.with(|cell| *cell.borrow_mut() = Some(parsed));
    COLLECT_OUTPUT.with(|cell| *cell.borrow_mut() = None);
    let _ = sg_script::run_graph_script_with("[{\"op\":\"__runCollect\"}]", collect_driver_ops)?;
    COLLECT_OUTPUT
        .with(|cell| cell.borrow_mut().take())
        .ok_or_else(|| "Error: failed to produce collectSceneMutation output".to_owned())
}
