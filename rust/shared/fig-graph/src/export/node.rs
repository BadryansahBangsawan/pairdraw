//! Main node serializer (`sceneNodeToKiwiWithContext` and `overridableNodeFields`).
//! Ports `packages/fig/src/node-change/export/node.ts` and `basics.ts`.

use std::collections::HashMap;

use emit::js;
use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::coordinate::node_local_matrix;
use scene_graph::scene::layout::layout_grid_count;
use scene_graph::scene::plugin_data::{fields as pd_fields, with_plugin_data};
use scene_graph::types::{
    BlendMode, BooleanOperation, ComponentPropertyReferenceField, ComponentPropertyType, Effect,
    Field, JsString, LayoutGrid, LayoutGridAlignment, LayoutGridAxis, LayoutGridPattern, Matrix,
    NodeType, NoiseEffectParams, NoiseType, OverflowDirection, SceneNode, SceneNodeStrokeAlign,
    ScrollBehavior, ShadowEffectType, StrokeCap, StrokeJoin, TextureEffectParams, Vector,
};

use crate::export::context::{
    SceneNodeToKiwiContext, apply_color_variable_binding, bytes_to_hex, color_to_js,
    create_fill_paints, create_stroke_paints, exported_style_reference, get_or_create_node_guid,
    get_or_create_property_guid, parse_guid_or_null, resolve_instance_component_id,
    resolve_instance_guid, vector_to_js,
};
use crate::export::generated::{
    annotation_to_change, apply_export_settings_plugin_data, apply_library_source_plugin_data,
    apply_text_path_box_plugin_data, export_canvas_guides, generated_frame_record,
    is_generated_frame, measurement_to_change, merge_plugin_data, serialize_node_status,
    serialize_plugin_relaunch_data, writes_generated_frame,
};
use crate::export::layout::{
    has_unmodeled_effects, serialize_corner_radii, serialize_geometry, serialize_grid_layout,
    serialize_layout_props, serialize_variable_bindings,
};
use crate::export::overrides::{
    apply_mesh_fills_plugin_data, component_prop_assignment, component_property_value,
    component_property_variable_value, merge_overrides, serialize_runtime_property_overrides,
    slot_definition_fields,
};
use crate::export::prototype::{
    apply_prototype_destination, apply_prototype_reactions, scroll_behavior_to_figma,
};
use crate::export::text::serialize_text;
use crate::geometry::snapshot_instance_geometry;
use crate::guid::{Guid, string_to_guid};
use crate::resolved_bindings::exported_node;
use crate::source_metadata::{effective_figma_raw_node_fields, effective_figma_source_payload};
use crate::variable_bindings::variable_alias;

const DEFAULT_STROKE_WEIGHT: f64 = 1.0;
const DEFAULT_STROKE_MITER_LIMIT: f64 = 4.0;

pub fn map_to_figma_type(t: NodeType) -> &'static str {
    match t {
        NodeType::Frame | NodeType::Group | NodeType::ComponentSet | NodeType::Script => "FRAME",
        NodeType::Rectangle => "RECTANGLE",
        NodeType::RoundedRectangle => "ROUNDED_RECTANGLE",
        NodeType::Ellipse => "ELLIPSE",
        NodeType::Text => "TEXT",
        NodeType::Line => "LINE",
        NodeType::Star => "STAR",
        NodeType::Polygon => "REGULAR_POLYGON",
        NodeType::Vector => "VECTOR",
        NodeType::BooleanOperation => "BOOLEAN_OPERATION",
        NodeType::Section => "SECTION",
        NodeType::Component => "SYMBOL",
        NodeType::Instance => "INSTANCE",
        NodeType::Connector => "CONNECTOR",
        NodeType::ShapeWithText => "SHAPE_WITH_TEXT",
        NodeType::Slice => "SLICE",
        NodeType::Sticky => "STICKY",
        _ => "RECTANGLE",
    }
}

pub(super) fn compute_export_transform(node: &SceneNode) -> Matrix {
    let m = node_local_matrix(node);
    Matrix {
        m00: m[0],
        m01: m[1],
        m02: m[2],
        m10: m[3],
        m11: m[4],
        m12: m[5],
    }
}

fn export_order_key(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    child_index: usize,
) -> String {
    let node_id = node.id.value().cloned().unwrap_or_default();
    if let Some(decided) = ctx.order_keys.as_ref().and_then(|m| m.get(&node_id)) {
        return decided.to_string();
    }
    let Some(parent_id) = node
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .filter(|p| !p.0.is_empty())
        .cloned()
    else {
        return sg_order_keys::fractional_position(child_index as f64).unwrap_or_default();
    };
    let Some(parent) = ctx.graph.node(&parent_id) else {
        return sg_order_keys::fractional_position(child_index as f64).unwrap_or_default();
    };
    if parent.type_.value().copied() == Some(NodeType::Canvas) {
        return sg_order_keys::fractional_position(child_index as f64).unwrap_or_default();
    }
    if !ctx.sibling_order_key_cache.contains_key(&parent_id) {
        let siblings: Vec<&SceneNode> = ctx
            .graph
            .get_children(&parent_id)
            .into_iter()
            .filter_map(|cid| ctx.graph.node(&cid))
            .filter(|c| c.internal_only.value().copied() != Some(true))
            .collect();
        let source_keys: Vec<Option<Vec<u16>>> = siblings
            .iter()
            .map(|s| {
                s.source
                    .value()
                    .and_then(|src| src.order_key.as_ref())
                    .map(|k| k.0.clone())
            })
            .collect();
        let keys = sibling_order_keys_units(&source_keys);
        let mut by_id = HashMap::with_capacity(siblings.len());
        for (sib, key) in siblings.into_iter().zip(keys) {
            if let Some(id) = sib.id.value() {
                by_id.insert(id.clone(), String::from_utf16_lossy(&key));
            }
        }
        ctx.sibling_order_key_cache.insert(parent_id.clone(), by_id);
    }
    ctx.sibling_order_key_cache
        .get(&parent_id)
        .and_then(|m| m.get(&node_id))
        .cloned()
        .unwrap_or_else(|| {
            sg_order_keys::fractional_position(child_index as f64).unwrap_or_default()
        })
}

fn sibling_order_keys_units(source_keys: &[Option<Vec<u16>>]) -> Vec<Vec<u16>> {
    // `siblingOrderKeys(keys)` without a suffix, through the shared port.
    let items: Vec<serde_json::Value> = source_keys
        .iter()
        .map(|key| {
            key.as_deref()
                .map_or(serde_json::Value::Null, js::utf16_string)
        })
        .collect();
    sg_order_keys::sibling_order_keys(serde_json::Value::Array(items), js::undefined())
        .unwrap_or_default()
        .iter()
        .map(|key| js::string_units(key).unwrap_or_default())
        .collect()
}

fn to_kiwi_boolean_operation(op: Option<BooleanOperation>) -> &'static str {
    match op {
        Some(BooleanOperation::Exclude) => "XOR",
        Some(BooleanOperation::Subtract) => "SUBTRACT",
        Some(BooleanOperation::Intersect) => "INTERSECT",
        _ => "UNION",
    }
}

fn component_property_type_for_kiwi(t: ComponentPropertyType) -> &'static str {
    if t == ComponentPropertyType::Boolean {
        "BOOL"
    } else {
        t.as_str()
    }
}

fn serialize_variable_modes(
    node: &SceneNode,
    var_id_to_guid: Option<&IndexMap<JsString, Guid>>,
    mode_id_to_guid: Option<&IndexMap<JsString, Guid>>,
) -> Option<JsObject> {
    let modes = node.variable_modes.value()?;
    let mut entries = Vec::new();
    for (col_id, mode_id) in &modes.0 {
        let col_guid = var_id_to_guid
            .and_then(|m| m.get(col_id))
            .copied()
            .or_else(|| parse_guid_or_null(&col_id.to_string()));
        let mode_guid = mode_id_to_guid
            .and_then(|m| m.get(mode_id))
            .copied()
            .or_else(|| parse_guid_or_null(&mode_id.to_string()));
        if let (Some(cg), Some(mg)) = (col_guid, mode_guid) {
            let mut set_id = JsObject::new();
            set_id.insert("guid", JsValue::Object(cg.to_js_object()));
            let mut entry = JsObject::new();
            entry.insert("variableSetID", JsValue::Object(set_id));
            entry.insert("variableModeID", JsValue::Object(mg.to_js_object()));
            entries.push(JsValue::Object(entry));
        }
    }
    if entries.is_empty() {
        None
    } else {
        let mut obj = JsObject::new();
        obj.insert("entries", JsValue::Array(entries));
        Some(obj)
    }
}

fn apply_variable_modes(ctx: &SceneNodeToKiwiContext<'_>, node: &SceneNode, nc: &mut JsObject) {
    if let Some(modes) = serialize_variable_modes(
        node,
        ctx.var_id_to_guid.as_ref(),
        ctx.mode_id_to_guid.as_ref(),
    ) {
        nc.insert("variableModeBySetMap", JsValue::Object(modes));
    }
}

fn is_supported_variable_map_entry(val: &JsValue) -> bool {
    let JsValue::Object(obj) = val else {
        return false;
    };
    let Some(JsValue::Object(vd)) = obj.get("variableData") else {
        return false;
    };
    if let Some(JsValue::String(u)) = vd.get("dataType")
        && matches!(
            String::from_utf16_lossy(u).as_str(),
            "BOOLEAN"
                | "FLOAT"
                | "STRING"
                | "ALIAS"
                | "COLOR"
                | "SYMBOL_ID"
                | "TEXT_DATA"
                | "PROP_REF"
        )
    {
        return true;
    }
    if let Some(JsValue::Object(v)) = vd.get("value")
        && let Some(pr) = v.get("propRefValue")
        && !matches!(
            pr,
            JsValue::Undefined | JsValue::Null | JsValue::Bool(false)
        )
    {
        return true;
    }
    false
}

fn is_prop_ref_variable_map_entry(val: &JsValue) -> bool {
    let JsValue::Object(obj) = val else {
        return false;
    };
    let Some(JsValue::Object(vd)) = obj.get("variableData") else {
        return false;
    };
    if let Some(JsValue::String(u)) = vd.get("dataType")
        && String::from_utf16_lossy(u) == "PROP_REF"
    {
        return true;
    }
    if let Some(JsValue::Object(v)) = vd.get("value")
        && let Some(pr) = v.get("propRefValue")
        && !matches!(
            pr,
            JsValue::Undefined | JsValue::Null | JsValue::Bool(false)
        )
    {
        return true;
    }
    false
}

fn normalize_figma_payload_value(key: &str, val: JsValue) -> JsValue {
    let JsValue::String(ref u) = val else {
        return val;
    };
    let s = String::from_utf16_lossy(u);
    if key == "stackCounterAlignItems" && s == "STRETCH" {
        return JsValue::string("MIN");
    }
    if matches!(
        key,
        "stackJustify" | "stackPrimaryAlignItems" | "stackCounterAlign" | "stackCounterAlignItems"
    ) && s == "SPACE_EVENLY"
    {
        return JsValue::string("SPACE_BETWEEN");
    }
    val
}

fn materialize_figma_payload(
    val: &JsValue,
    blobs: &mut Vec<Vec<u8>>,
    blob_index_by_hex: Option<&mut HashMap<String, usize>>,
    include_paint_vars: bool,
    include_var_maps: bool,
) -> JsValue {
    match val {
        JsValue::Bytes(_) => val.clone(),
        JsValue::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            let mut bibh = blob_index_by_hex;
            for item in items {
                out.push(materialize_figma_payload(
                    item,
                    blobs,
                    bibh.as_deref_mut(),
                    include_paint_vars,
                    include_var_maps,
                ));
            }
            JsValue::Array(out)
        }
        JsValue::Object(obj) => {
            if let Some(blob_val) = obj.get("__pairdrawFigmaBlob") {
                let bytes = match blob_val {
                    JsValue::Bytes(b) => b.clone(),
                    JsValue::Object(bo) => bo
                        .iter()
                        .map(|(_, v)| match v {
                            JsValue::Number(n) => {
                                #[expect(
                                    clippy::cast_possible_truncation,
                                    clippy::cast_sign_loss,
                                    reason = "Uint8Array coercion"
                                )]
                                {
                                    (*n as i64 & 0xff) as u8
                                }
                            }
                            _ => 0u8,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let key = bytes_to_hex(&bytes);
                if let Some(ref map) = blob_index_by_hex
                    && let Some(&existing) = map.get(&key)
                {
                    return JsValue::Number(existing as f64);
                }
                let idx = blobs.len();
                blobs.push(bytes);
                if let Some(map) = blob_index_by_hex {
                    map.insert(key, idx);
                }
                return JsValue::Number(idx as f64);
            }
            let mut out = JsObject::new();
            let mut bibh = blob_index_by_hex;
            for (k, child) in obj.iter() {
                let ks = String::from_utf16_lossy(k);
                if (ks == "colorVar" || ks == "opacityVar") && !include_paint_vars {
                    continue;
                }
                if ks == "variableConsumptionMap" || ks == "parameterConsumptionMap" {
                    if let JsValue::Object(vmo) = child
                        && let Some(JsValue::Array(entries)) = vmo.get("entries")
                    {
                        let filtered: Vec<JsValue> = entries
                            .iter()
                            .filter(|e| {
                                if include_var_maps {
                                    is_supported_variable_map_entry(e)
                                } else {
                                    is_prop_ref_variable_map_entry(e)
                                }
                            })
                            .map(|e| {
                                materialize_figma_payload(
                                    e,
                                    blobs,
                                    bibh.as_deref_mut(),
                                    include_paint_vars,
                                    include_var_maps,
                                )
                            })
                            .collect();
                        if !filtered.is_empty() {
                            let mut vm = JsObject::new();
                            vm.insert("entries", JsValue::Array(filtered));
                            out.insert(k, JsValue::Object(vm));
                        }
                    }
                    continue;
                }
                let mat = materialize_figma_payload(
                    child,
                    blobs,
                    bibh.as_deref_mut(),
                    include_paint_vars,
                    include_var_maps,
                );
                out.insert(k, normalize_figma_payload_value(&ks, mat));
            }
            JsValue::Object(out)
        }
        _ => val.clone(),
    }
}

fn is_raw_blocklisted(key: &str) -> bool {
    matches!(
        key,
        "pageType"
            | "derivedSymbolData"
            | "derivedSymbolDataLayoutVersion"
            | "sourceLibraryKey"
            | "minSize"
            | "maxSize"
            | "variableConsumptionMap"
            | "parameterConsumptionMap"
    )
}

fn is_reflowed_stroked_path_text(node: &SceneNode) -> bool {
    if node.type_.value().copied() != Some(NodeType::Text) {
        return false;
    }
    if node.text_path_data.value().is_none_or(Option::is_none) {
        return false;
    }
    if node
        .derived_text_glyphs
        .value()
        .and_then(|g| g.as_ref())
        .is_none_or(Vec::is_empty)
        || node.text_path_box.value().is_none_or(Option::is_none)
    {
        return false;
    }
    if node.stroke_geometry.value().is_some_and(|g| !g.is_empty()) {
        return false;
    }
    node.strokes.value().is_some_and(|s| !s.is_empty())
}

fn is_edited_path_text(node: &SceneNode) -> bool {
    node.type_.value().copied() == Some(NodeType::Text)
        && node.text_path_data.value().is_some_and(Option::is_some)
        && effective_figma_source_payload(node).raw_transform.is_none()
        && node
            .derived_text_glyphs
            .value()
            .and_then(|g| g.as_ref())
            .is_some_and(|g| !g.is_empty())
}

fn convert_color_var_asset_refs(val: JsValue, map: &IndexMap<JsString, Guid>) -> JsValue {
    let JsValue::Array(items) = val else {
        return val;
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let JsValue::Object(mut obj) = item {
            let replaced = (|| {
                let JsValue::Object(cv) = obj.get("colorVar")? else {
                    return None;
                };
                let JsValue::Object(v) = cv.get("value")? else {
                    return None;
                };
                let JsValue::Object(alias) = v.get("alias")? else {
                    return None;
                };
                if alias
                    .get("guid")
                    .is_some_and(|g| !matches!(g, JsValue::Undefined | JsValue::Null))
                {
                    return None;
                }
                let JsValue::Object(ar) = alias.get("assetRef")? else {
                    return None;
                };
                let JsValue::String(key_u) = ar.get("key")? else {
                    return None;
                };
                let key = JsString(key_u.clone());
                let ver = match ar.get("version") {
                    Some(JsValue::String(vu)) if !vu.is_empty() => {
                        Some(String::from_utf16_lossy(vu))
                    }
                    _ => None,
                };
                let guid = ver
                    .and_then(|version| {
                        map.get(&JsString::from(format!("{key}@{version}").as_str()))
                            .copied()
                    })
                    .or_else(|| map.get(&key).copied())?;
                let mut new_alias = JsObject::new();
                new_alias.insert("guid", JsValue::Object(guid.to_js_object()));
                let mut new_v = v.clone();
                new_v.insert("alias", JsValue::Object(new_alias));
                let mut new_cv = cv.clone();
                new_cv.insert("value", JsValue::Object(new_v));
                Some(new_cv)
            })();
            if let Some(new_cv) = replaced {
                obj.insert("colorVar", JsValue::Object(new_cv));
            }
            out.push(JsValue::Object(obj));
        } else {
            out.push(item);
        }
    }
    JsValue::Array(out)
}

fn apply_raw_figma_node_fields(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &mut JsObject,
) {
    let mut raw_fields = effective_figma_raw_node_fields(node);
    if is_reflowed_stroked_path_text(node) || is_edited_path_text(node) {
        raw_fields.remove("strokeGeometry");
        raw_fields.remove("derivedTextData");
    }
    let mat_val = materialize_figma_payload(
        &JsValue::Object(raw_fields),
        &mut ctx.blobs,
        ctx.blob_index_by_hex.as_mut(),
        true,
        true,
    );
    let JsValue::Object(materialized) = mat_val else {
        return;
    };
    let has_source_id = node
        .source
        .value()
        .and_then(|s| s.id.as_ref())
        .is_some_and(|s| !s.0.is_empty());

    for (k, v) in materialized.iter() {
        let ks = String::from_utf16_lossy(k);
        if is_raw_blocklisted(&ks) {
            continue;
        }
        if (ks == "fillPaints" || ks == "strokePaints") && has_source_id {
            if let JsValue::Array(paints) = v {
                let mut out = Vec::with_capacity(paints.len());
                for (idx, p) in paints.iter().enumerate() {
                    if let JsValue::Object(po) = p {
                        let prefix = if ks == "fillPaints" {
                            "fills"
                        } else {
                            "strokes"
                        };
                        let field = format!("{prefix}/{idx}/color");
                        let mut bound = apply_color_variable_binding(ctx, node, po.clone(), &field);
                        if crate::export::context::bound_variable_of(node, &field).is_some() {
                            if ks == "fillPaints" {
                                if let Some(f) = node.fills.value().and_then(|fs| fs.get(idx)) {
                                    bound.insert("color", JsValue::Object(color_to_js(&f.color)));
                                    bound.insert("opacity", JsValue::Number(f.opacity));
                                }
                            } else if let Some(s) = node.strokes.value().and_then(|ss| ss.get(idx))
                            {
                                bound.insert("color", JsValue::Object(color_to_js(&s.color)));
                                bound.insert("opacity", JsValue::Number(s.opacity));
                            }
                        }
                        out.push(JsValue::Object(bound));
                    } else {
                        out.push(p.clone());
                    }
                }
                nc.insert(k, JsValue::Array(out));
            } else {
                nc.insert(k, JsValue::Undefined);
            }
            continue;
        }
        if ks == "effects"
            && has_source_id
            && let Some(ref map) = ctx.asset_ref_to_var_guid
            && !map.is_empty()
        {
            nc.insert(k, convert_color_var_asset_refs(v.clone(), map));
            continue;
        }
        if (ks == "derivedTextData" || ks == "textDecorationFillPaints") && has_source_id {
            nc.insert(k, v.clone());
            continue;
        }
        if nc.get(k).is_some() {
            continue;
        }
        nc.insert(k, v.clone());
    }
}

fn saved_in_figma_box(node: &SceneNode) -> bool {
    let payload = effective_figma_source_payload(node);
    payload.raw_size.is_some() && payload.raw_transform.is_some()
}

fn export_node_size(node: &SceneNode) -> Vector {
    let payload = effective_figma_source_payload(node);
    if let Some(rs) = payload.raw_size
        && payload.raw_transform.is_some()
    {
        rs
    } else {
        Vector {
            x: node.width.value().copied().unwrap_or(0.0),
            y: node.height.value().copied().unwrap_or(0.0),
        }
    }
}

fn export_node_transform(node: &SceneNode) -> Matrix {
    effective_figma_source_payload(node)
        .raw_transform
        .unwrap_or_else(|| compute_export_transform(node))
}

fn apply_instance_payload(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &mut JsObject,
    local_id_counter: &mut f64,
) -> Result<(), String> {
    if node.type_.value().copied() != Some(NodeType::Instance) {
        return Ok(());
    }
    let Some(comp_id) = node
        .component_id
        .value()
        .and_then(|c| c.as_ref())
        .filter(|c| !c.0.is_empty())
    else {
        return Ok(());
    };
    let resolved_comp = resolve_instance_component_id(ctx.graph, comp_id);
    if let Some(symbol_id) = get_or_create_node_guid(ctx, &resolved_comp, local_id_counter) {
        let mut symbol_data = JsObject::new();
        symbol_data.insert("symbolID", JsValue::Object(symbol_id.to_js_object()));
        let mut symbol_overrides: Vec<JsObject> = Vec::new();
        if let Some(src_ovs) = node
            .source
            .value()
            .map(|s| &s.fig.symbol_overrides)
            .filter(|v| !v.is_empty())
        {
            let mat = materialize_figma_payload(
                &JsValue::Array(src_ovs.clone()),
                &mut ctx.blobs,
                ctx.blob_index_by_hex.as_mut(),
                true,
                true,
            );
            if let JsValue::Array(arr) = mat {
                for item in arr {
                    if let JsValue::Object(o) = item {
                        symbol_overrides.push(o);
                    }
                }
            }
        }
        let runtime_ovs = serialize_runtime_property_overrides(ctx, node, local_id_counter)?;
        merge_overrides(&mut symbol_overrides, runtime_ovs);
        if !symbol_overrides.is_empty() {
            symbol_data.insert(
                "symbolOverrides",
                JsValue::Array(symbol_overrides.into_iter().map(JsValue::Object).collect()),
            );
        }
        let scale = node.component_scale.value().copied().unwrap_or(1.0);
        if !scale.is_finite() || scale <= 0.0 {
            return Err("Error: Invalid instance uniform scale".to_string());
        }
        let has_raw_usf = node
            .source
            .value()
            .is_some_and(|s| s.fig.uniform_scale_factor.is_some());
        if scale != 1.0 || has_raw_usf {
            symbol_data.insert("uniformScaleFactor", JsValue::Number(scale));
        }
        nc.insert("symbolData", JsValue::Object(symbol_data));
    }

    if let Some(src) = node.source.value() {
        let edited_cpa = src
            .edited_fields
            .iter()
            .any(|f| f == "componentPropertyAssignments");
        if !src.fig.component_prop_assignments.is_empty() && !edited_cpa {
            let mat = materialize_figma_payload(
                &JsValue::Array(src.fig.component_prop_assignments.clone()),
                &mut ctx.blobs,
                ctx.blob_index_by_hex.as_mut(),
                true,
                true,
            );
            nc.insert("componentPropAssignments", mat);
        }
        let mat_dsd = materialize_figma_payload(
            &JsValue::Array(src.fig.derived_symbol_data.clone()),
            &mut ctx.blobs,
            ctx.blob_index_by_hex.as_mut(),
            true,
            true,
        );
        let retained: Vec<JsObject> = match mat_dsd {
            JsValue::Array(arr) => arr
                .into_iter()
                .filter_map(|v| match v {
                    JsValue::Object(o) => Some(o),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        // `instanceGuidResolver`: each call may mint a GUID, so it runs once per address segment.
        let graph = ctx.graph;
        let resolver_state = std::cell::RefCell::new((&mut *ctx, &mut *local_id_counter));
        let resolve = |id: &JsString| {
            let mut state = resolver_state.borrow_mut();
            let (ctx, counter) = &mut *state;
            resolve_instance_guid(ctx, id, counter)
        };
        let dsd = snapshot_instance_geometry(graph, node, &resolve, &retained, &|target| {
            let mut o = JsObject::new();
            if matches!(
                target.type_.value().copied(),
                Some(NodeType::Instance | NodeType::Text)
            ) {
                o.insert(
                    "size",
                    JsValue::Object(vector_to_js(&export_node_size(target))),
                );
            }
            o.insert(
                "transform",
                JsValue::Object(crate::export::context::matrix_to_js(
                    &export_node_transform(target),
                )),
            );
            o
        })?;
        nc.insert(
            "derivedSymbolData",
            JsValue::Array(dsd.into_iter().map(JsValue::Object).collect()),
        );
        if let Some(ver) = src.fig.derived_symbol_data_layout_version {
            nc.insert("derivedSymbolDataLayoutVersion", JsValue::Number(ver));
        }
    }
    Ok(())
}

fn should_serialize_raw_backed_field(
    node: &SceneNode,
    raw_field: &str,
    has_value: bool,
    already_serialized: bool,
) -> bool {
    has_value
        && !effective_figma_raw_node_fields(node).contains_key(raw_field)
        && !already_serialized
}

fn writes_publish_flag(node: &SceneNode) -> bool {
    node.type_.value().copied() == Some(NodeType::ComponentSet)
        || node.is_publishable.value().copied() == Some(true)
        || node.shared_style_type.value().is_some_and(Option::is_some)
}

fn apply_parameter_references(nc: &mut JsObject, refs: &[(Guid, &'static str)]) {
    if refs.is_empty() {
        return;
    }
    let fields: std::collections::HashSet<&str> = refs.iter().map(|(_, f)| *f).collect();
    let mut entries: Vec<JsValue> = match nc.get("parameterConsumptionMap") {
        Some(JsValue::Object(pm)) => match pm.get("entries") {
            Some(JsValue::Array(arr)) => arr
                .iter()
                .filter(|e| match e {
                    JsValue::Object(eo) => match eo.get("variableField") {
                        Some(JsValue::String(u)) => {
                            !fields.contains(String::from_utf16_lossy(u).as_str())
                        }
                        _ => true,
                    },
                    _ => true,
                })
                .cloned()
                .collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    for &(def_id, field) in refs {
        let resolved_type = match field {
            "VISIBLE" => "BOOLEAN",
            "TEXT_DATA" => "STRING",
            "OVERRIDDEN_SYMBOL_ID" => "SYMBOL_ID",
            _ => "SLOT_CONTENT_ID",
        };
        let mut pr = JsObject::new();
        pr.insert("defId", JsValue::Object(def_id.to_js_object()));
        let mut val = JsObject::new();
        val.insert("propRefValue", JsValue::Object(pr));
        let mut vd = JsObject::new();
        vd.insert("value", JsValue::Object(val));
        vd.insert("dataType", JsValue::string("PROP_REF"));
        vd.insert("resolvedDataType", JsValue::string(resolved_type));
        let mut entry = JsObject::new();
        entry.insert("variableField", JsValue::string(field));
        entry.insert("variableData", JsValue::Object(vd));
        entries.push(JsValue::Object(entry));
    }
    let mut pm = JsObject::new();
    pm.insert("entries", JsValue::Array(entries));
    nc.insert("parameterConsumptionMap", JsValue::Object(pm));
}

fn merge_parameter_bindings(nc: &mut JsObject) {
    let variables = match nc.get("variableConsumptionMap") {
        Some(JsValue::Object(vm)) => match vm.get("entries") {
            Some(JsValue::Array(arr)) if !arr.is_empty() => arr.clone(),
            _ => return,
        },
        _ => return,
    };
    let existing = match nc.get("parameterConsumptionMap") {
        Some(JsValue::Object(pm)) => match pm.get("entries") {
            Some(JsValue::Array(arr)) => arr.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    let fields: std::collections::HashSet<Option<Vec<u16>>> = existing
        .iter()
        .map(|e| match e {
            JsValue::Object(eo) => match eo.get("variableField") {
                Some(JsValue::String(u)) => Some(u.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let mut merged: Vec<JsValue> = variables
        .into_iter()
        .filter(|e| {
            let f = match e {
                JsValue::Object(eo) => match eo.get("variableField") {
                    Some(JsValue::String(u)) => Some(u.clone()),
                    _ => None,
                },
                _ => None,
            };
            !fields.contains(&f)
        })
        .collect();
    merged.extend(existing);
    let mut pm = JsObject::new();
    pm.insert("entries", JsValue::Array(merged));
    nc.insert("parameterConsumptionMap", JsValue::Object(pm));
}

fn apply_component_metadata(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &mut JsObject,
    local_id_counter: &mut f64,
) -> Result<(), String> {
    if let Some(Some(ck)) = node.component_key.value()
        && !ck.0.is_empty()
    {
        nc.insert("componentKey", JsValue::String(ck.0.clone()));
    }
    if let Some(Some(slk)) = node.source_library_key.value()
        && !slk.0.is_empty()
    {
        nc.insert("sourceLibraryKey", JsValue::String(slk.0.clone()));
    }
    if let Some(Some(pid)) = node.publish_id.value()
        && !pid.0.is_empty()
        && let Some(g) = parse_guid_or_null(&pid.to_string())
    {
        nc.insert("publishID", JsValue::Object(g.to_js_object()));
    }
    if let Some(Some(ok)) = node.override_key.value()
        && !ok.0.is_empty()
        && let Some(g) = parse_guid_or_null(&ok.to_string())
    {
        nc.insert("overrideKey", JsValue::Object(g.to_js_object()));
    }
    if let Some(Some(ssv)) = node.shared_symbol_version.value()
        && !ssv.0.is_empty()
    {
        nc.insert("sharedSymbolVersion", JsValue::String(ssv.0.clone()));
    }
    if let Some(Some(pv)) = node.published_version.value()
        && !pv.0.is_empty()
    {
        nc.insert("publishedVersion", JsValue::String(pv.0.clone()));
    }
    if writes_publish_flag(node) {
        nc.insert(
            "isPublishable",
            JsValue::Bool(node.is_publishable.value().copied().unwrap_or(false)),
        );
    }
    if node.type_.value().copied() == Some(NodeType::Component)
        || node.is_symbol_publishable.value().copied() == Some(true)
    {
        nc.insert(
            "isSymbolPublishable",
            JsValue::Bool(node.is_symbol_publishable.value().copied().unwrap_or(false)),
        );
    }
    if node.is_exposed_instance.value().copied() == Some(true) {
        nc.insert("propsAreBubbled", JsValue::Bool(true));
    }
    if let Some(desc) = node.symbol_description.value().filter(|s| !s.0.is_empty()) {
        nc.insert("symbolDescription", JsValue::String(desc.0.clone()));
    }
    if let Some(links) = node.symbol_links.value().filter(|l| !l.is_empty()) {
        nc.insert(
            "symbolLinks",
            JsValue::Array(
                links
                    .iter()
                    .map(|l| {
                        let mut o = JsObject::new();
                        o.insert("uri", JsValue::String(l.uri.0.clone()));
                        JsValue::Object(o)
                    })
                    .collect(),
            ),
        );
    }

    let defs = node
        .component_property_definitions
        .value()
        .map_or(&[][..], Vec::as_slice);
    let mut prop_defs = Vec::with_capacity(defs.len());
    for def in defs {
        let mut rec = JsObject::new();
        let id_guid = get_or_create_property_guid(ctx, &def.id, local_id_counter);
        rec.insert("id", JsValue::Object(id_guid.to_js_object()));
        rec.insert("name", JsValue::String(def.name.0.clone()));
        rec.insert(
            "type",
            JsValue::string(component_property_type_for_kiwi(def.type_)),
        );
        let pv = if matches!(
            def.type_,
            ComponentPropertyType::InstanceSwap | ComponentPropertyType::Slot
        ) && let Some(pvs) = def.preferred_values.value().filter(|v| !v.is_empty())
        {
            let arr: Vec<JsValue> = pvs
                .iter()
                .map(|val| {
                    let target = ctx.graph.node(val);
                    let key = target
                        .and_then(|t| {
                            t.component_key
                                .value()
                                .and_then(|k| k.as_ref())
                                .filter(|k| !k.0.is_empty())
                        })
                        .or_else(|| {
                            target.and_then(|t| {
                                t.source_library_key
                                    .value()
                                    .and_then(|k| k.as_ref())
                                    .filter(|k| !k.0.is_empty())
                            })
                        })
                        .unwrap_or(val);
                    let mut o = JsObject::new();
                    o.insert("type", JsValue::string("COMPONENT"));
                    o.insert("key", JsValue::String(key.0.clone()));
                    JsValue::Object(o)
                })
                .collect();
            let mut o = JsObject::new();
            o.insert("instanceSwapValues", JsValue::Array(arr));
            JsValue::Object(o)
        } else if def.type_ == ComponentPropertyType::Variant
            && let Some(opts) = def.variant_options.value().filter(|v| !v.is_empty())
        {
            let mut o = JsObject::new();
            o.insert(
                "stringValues",
                JsValue::Array(opts.iter().map(|s| JsValue::String(s.0.clone())).collect()),
            );
            JsValue::Object(o)
        } else {
            JsValue::Undefined
        };
        rec.insert("preferredValues", pv);
        if def.type_ == ComponentPropertyType::Slot {
            for (k, v) in slot_definition_fields(def).iter() {
                rec.insert(k, v.clone());
            }
        } else {
            rec.insert(
                "initialValue",
                JsValue::Object(component_property_value(
                    def.type_,
                    &def.default_value,
                    ctx,
                    local_id_counter,
                )),
            );
            rec.insert(
                "varValue",
                JsValue::Object(component_property_variable_value(
                    def.type_,
                    &def.default_value,
                    ctx,
                    local_id_counter,
                )),
            );
        }
        if let Some(desc) = def.description.value().filter(|s| !s.0.is_empty()) {
            rec.insert("description", JsValue::String(desc.0.clone()));
        }
        prop_defs.push(JsValue::Object(rec));
    }
    if should_serialize_raw_backed_field(node, "componentPropDefs", !prop_defs.is_empty(), false) {
        nc.insert("componentPropDefs", JsValue::Array(prop_defs));
    }

    let refs = node
        .component_property_references
        .value()
        .map_or(&[][..], Vec::as_slice);
    let mut param_refs = Vec::with_capacity(refs.len());
    let mut legacy_refs = Vec::new();
    for r in refs {
        let def_id = get_or_create_property_guid(ctx, &r.property_id, local_id_counter);
        let field = match r.field {
            ComponentPropertyReferenceField::Text => "TEXT_DATA",
            ComponentPropertyReferenceField::InstanceSwap => "OVERRIDDEN_SYMBOL_ID",
            ComponentPropertyReferenceField::SlotContent => "SLOT_CONTENT_ID",
            ComponentPropertyReferenceField::Visible => "VISIBLE",
        };
        param_refs.push((def_id, field));
        if field != "SLOT_CONTENT_ID" {
            let mut o = JsObject::new();
            o.insert("defID", JsValue::Object(def_id.to_js_object()));
            o.insert("componentPropNodeField", JsValue::string(field));
            legacy_refs.push(JsValue::Object(o));
        }
    }
    if should_serialize_raw_backed_field(node, "componentPropRefs", !legacy_refs.is_empty(), false)
    {
        nc.insert("componentPropRefs", JsValue::Array(legacy_refs));
    }
    apply_parameter_references(nc, &param_refs);

    let assignments: Vec<(JsString, JsString)> = node
        .component_property_assignments
        .value()
        .map(|m| m.0.clone())
        .unwrap_or_default();
    let mut cpa = Vec::new();
    for (pid, val) in &assignments {
        if let Some(a) = component_prop_assignment(ctx, node, pid, val, local_id_counter)? {
            cpa.push(JsValue::Object(a));
        }
    }
    let already_cpa = nc
        .get("componentPropAssignments")
        .is_some_and(|v| !matches!(v, JsValue::Undefined | JsValue::Null));
    if should_serialize_raw_backed_field(
        node,
        "componentPropAssignments",
        !cpa.is_empty(),
        already_cpa,
    ) {
        nc.insert("componentPropAssignments", JsValue::Array(cpa));
    }

    let vspecs = node
        .variant_prop_specs
        .value()
        .map_or(&[][..], Vec::as_slice);
    let mut vs_out = Vec::with_capacity(vspecs.len());
    for sp in vspecs {
        let g = get_or_create_property_guid(ctx, &sp.prop_def_id, local_id_counter);
        let mut o = JsObject::new();
        o.insert("propDefId", JsValue::Object(g.to_js_object()));
        o.insert("value", JsValue::String(sp.value.0.clone()));
        vs_out.push(JsValue::Object(o));
    }
    if should_serialize_raw_backed_field(node, "variantPropSpecs", !vs_out.is_empty(), false) {
        nc.insert("variantPropSpecs", JsValue::Array(vs_out));
    }
    Ok(())
}

fn float_alias(
    ctx: &SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    field: &str,
) -> Option<JsObject> {
    let var_id = crate::export::context::bound_variable_of(node, field)?;
    let alias = variable_alias(ctx.graph, var_id, ctx.var_id_to_guid.as_ref());
    let mut val = JsObject::new();
    val.insert("alias", JsValue::Object(alias));
    let mut out = JsObject::new();
    out.insert("dataType", JsValue::string("ALIAS"));
    out.insert("resolvedDataType", JsValue::string("FLOAT"));
    out.insert("value", JsValue::Object(val));
    Some(out)
}

fn figma_effect(effect: &Effect) -> Option<JsObject> {
    match effect {
        Effect::ShaderEffect(_) => None,
        Effect::ShadowEffect(e) => {
            let kt = match e.type_ {
                ShadowEffectType::DropShadow => "DROP_SHADOW",
                ShadowEffectType::InnerShadow => "INNER_SHADOW",
                ShadowEffectType::LayerBlur | ShadowEffectType::ForegroundBlur => "FOREGROUND_BLUR",
                ShadowEffectType::BackgroundBlur => "BACKGROUND_BLUR",
            };
            let mut o = JsObject::new();
            o.insert("type", JsValue::string(kt));
            o.insert("color", JsValue::Object(color_to_js(&e.color)));
            o.insert("visible", JsValue::Bool(e.visible));
            o.insert(
                "blendMode",
                JsValue::string(
                    e.blend_mode
                        .value()
                        .copied()
                        .map_or("NORMAL", BlendMode::as_str),
                ),
            );
            o.insert("offset", JsValue::Object(vector_to_js(&e.offset)));
            o.insert("radius", JsValue::Number(e.radius));
            o.insert("spread", JsValue::Number(e.spread));
            o.insert(
                "showShadowBehindNode",
                e.show_shadow_behind_node
                    .value()
                    .copied()
                    .map_or(JsValue::Undefined, JsValue::Bool),
            );
            Some(o)
        }
        Effect::NoiseEffect(e) => {
            let mut o = JsObject::new();
            o.insert("type", JsValue::string("NOISE"));
            o.insert("color", JsValue::Object(color_to_js(&e.color)));
            o.insert("visible", JsValue::Bool(e.visible));
            o.insert(
                "blendMode",
                JsValue::string(
                    e.blend_mode
                        .value()
                        .copied()
                        .map_or("NORMAL", BlendMode::as_str),
                ),
            );
            let n: &NoiseEffectParams = &e.noise;
            o.insert("noiseType", JsValue::string(n.noise_type.as_str()));
            o.insert("noiseSize", JsValue::Object(vector_to_js(&n.noise_size)));
            o.insert("density", JsValue::Number(n.density));
            if n.noise_type == NoiseType::Duotone {
                let sec = n.secondary_color.value().unwrap_or(&e.color);
                o.insert("secondaryColor", JsValue::Object(color_to_js(sec)));
            }
            if n.noise_type == NoiseType::Multitone {
                o.insert(
                    "opacity",
                    JsValue::Number(n.opacity.value().copied().unwrap_or(1.0)),
                );
            }
            if let Some(seed) = n.seed.value().copied() {
                o.insert("seed", JsValue::Number(seed));
            }
            Some(o)
        }
        Effect::TextureEffect(e) => {
            let mut o = JsObject::new();
            o.insert("type", JsValue::string("GRAIN"));
            o.insert("color", JsValue::Object(color_to_js(&e.color)));
            o.insert("visible", JsValue::Bool(e.visible));
            o.insert(
                "blendMode",
                JsValue::string(
                    e.blend_mode
                        .value()
                        .copied()
                        .map_or("NORMAL", BlendMode::as_str),
                ),
            );
            o.insert("radius", JsValue::Number(e.radius));
            let t: &TextureEffectParams = &e.texture;
            o.insert("noiseSize", JsValue::Object(vector_to_js(&t.noise_size)));
            o.insert("clipToShape", JsValue::Bool(t.clip_to_shape));
            if let Some(seed) = t.seed.value().copied() {
                o.insert("seed", JsValue::Number(seed));
            }
            Some(o)
        }
    }
}

fn with_effect_variable_bindings(
    ctx: &SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    mut effect: JsObject,
    index: usize,
) -> JsObject {
    let is_shadow = node
        .effects
        .value()
        .and_then(|e| e.get(index))
        .is_some_and(|e| {
            matches!(
                e,
                Effect::ShadowEffect(se)
                    if matches!(se.type_, ShadowEffectType::DropShadow | ShadowEffectType::InnerShadow)
            )
        });
    let color_var = if is_shadow {
        crate::export::context::bound_variable_of(node, &format!("effects/{index}/color")).map(
            |vid| {
                let alias = variable_alias(ctx.graph, vid, ctx.var_id_to_guid.as_ref());
                let mut val = JsObject::new();
                val.insert("alias", JsValue::Object(alias));
                let mut o = JsObject::new();
                o.insert("dataType", JsValue::string("ALIAS"));
                o.insert("resolvedDataType", JsValue::string("COLOR"));
                o.insert("value", JsValue::Object(val));
                o
            },
        )
    } else {
        None
    };
    let radius_var = float_alias(ctx, node, &format!("effects/{index}/radius"));
    let spread_var = if is_shadow {
        float_alias(ctx, node, &format!("effects/{index}/spread"))
    } else {
        None
    };
    let x_var = if is_shadow {
        float_alias(ctx, node, &format!("effects/{index}/offsetX"))
    } else {
        None
    };
    let y_var = if is_shadow {
        float_alias(ctx, node, &format!("effects/{index}/offsetY"))
    } else {
        None
    };
    if color_var.is_none()
        && radius_var.is_none()
        && spread_var.is_none()
        && x_var.is_none()
        && y_var.is_none()
    {
        return effect;
    }
    effect.insert(
        "colorVar",
        color_var.map_or(JsValue::Undefined, JsValue::Object),
    );
    effect.insert(
        "radiusVar",
        radius_var.map_or(JsValue::Undefined, JsValue::Object),
    );
    effect.insert(
        "spreadVar",
        spread_var.map_or(JsValue::Undefined, JsValue::Object),
    );
    effect.insert("xVar", x_var.map_or(JsValue::Undefined, JsValue::Object));
    effect.insert("yVar", y_var.map_or(JsValue::Undefined, JsValue::Object));
    effect
}

fn kiwi_layout_grid(
    ctx: &SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    grid: &LayoutGrid,
    index: usize,
) -> JsObject {
    let rows = grid.pattern.value().copied() == Some(LayoutGridPattern::Rows)
        || (grid.pattern.value().copied() != Some(LayoutGridPattern::Columns)
            && grid.axis.value().copied() == Some(LayoutGridAxis::Y));
    let mut o = JsObject::new();
    let ty = grid
        .type_
        .value()
        .or_else(|| grid.alignment.value())
        .copied()
        .unwrap_or(LayoutGridAlignment::Stretch);
    o.insert("type", JsValue::string(ty.as_str()));
    o.insert("axis", JsValue::string(if rows { "Y" } else { "X" }));
    o.insert(
        "visible",
        JsValue::Bool(grid.visible.value().copied().unwrap_or(true)),
    );
    o.insert("numSections", JsValue::Number(layout_grid_count(grid)));
    o.insert(
        "offset",
        JsValue::Number(grid.offset.value().copied().unwrap_or(0.0)),
    );
    let default_sec = if grid.pattern.value().copied() == Some(LayoutGridPattern::Grid) {
        10.0
    } else {
        0.0
    };
    o.insert(
        "sectionSize",
        JsValue::Number(grid.section_size.value().copied().unwrap_or(default_sec)),
    );
    o.insert(
        "gutterSize",
        JsValue::Number(grid.gutter_size.value().copied().unwrap_or(0.0)),
    );
    let col = grid
        .color
        .value()
        .cloned()
        .unwrap_or(scene_graph::types::Color {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 0.1,
        });
    o.insert("color", JsValue::Object(color_to_js(&col)));
    o.insert(
        "pattern",
        JsValue::string(
            if grid.pattern.value().copied() == Some(LayoutGridPattern::Grid) {
                "GRID"
            } else {
                "STRIPES"
            },
        ),
    );
    o.insert(
        "numSectionsVar",
        float_alias(ctx, node, &format!("layoutGrids/{index}/count"))
            .map_or(JsValue::Undefined, JsValue::Object),
    );
    o.insert(
        "offsetVar",
        float_alias(ctx, node, &format!("layoutGrids/{index}/offset"))
            .map_or(JsValue::Undefined, JsValue::Object),
    );
    o.insert(
        "sectionSizeVar",
        float_alias(ctx, node, &format!("layoutGrids/{index}/sectionSize"))
            .map_or(JsValue::Undefined, JsValue::Object),
    );
    o.insert(
        "gutterSizeVar",
        float_alias(ctx, node, &format!("layoutGrids/{index}/gutterSize"))
            .map_or(JsValue::Undefined, JsValue::Object),
    );
    o
}

fn apply_shared_style_props(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &SceneNode,
    nc: &mut JsObject,
) {
    if let Some(Some(id)) = node.fill_style_id.value()
        && !id.0.is_empty()
    {
        let r = exported_style_reference(ctx, id);
        nc.insert("styleIdForFill", JsValue::Object(r));
    }
    if let Some(Some(id)) = node.stroke_style_id.value()
        && !id.0.is_empty()
    {
        let r = exported_style_reference(ctx, id);
        nc.insert("styleIdForStrokeFill", JsValue::Object(r));
    }
    if let Some(Some(id)) = node.text_style_id.value()
        && !id.0.is_empty()
    {
        let r = exported_style_reference(ctx, id);
        nc.insert("styleIdForText", JsValue::Object(r));
    }
    if let Some(Some(id)) = node.effect_style_id.value()
        && !id.0.is_empty()
    {
        let r = exported_style_reference(ctx, id);
        nc.insert("styleIdForEffect", JsValue::Object(r));
    }
    if let Some(Some(id)) = node.grid_style_id.value()
        && !id.0.is_empty()
    {
        let r = exported_style_reference(ctx, id);
        nc.insert("styleIdForGrid", JsValue::Object(r));
    }
    if let Some(grids) = node.layout_grids.value().filter(|g| !g.is_empty()) {
        nc.insert(
            "layoutGrids",
            JsValue::Array(
                grids
                    .iter()
                    .enumerate()
                    .map(|(i, g)| JsValue::Object(kiwi_layout_grid(ctx, node, g, i)))
                    .collect(),
            ),
        );
    }
    if let Some(guides) = node.guides.value().filter(|g| !g.is_empty()) {
        nc.insert("guides", JsValue::Array(export_canvas_guides(guides)));
    }
}

fn apply_node_state_props(node: &SceneNode, nc: &mut JsObject) {
    if let Some(first) = node.strokes.value().and_then(|s| s.first()) {
        nc.insert("strokeWeight", JsValue::Number(first.weight));
        nc.insert("strokeAlign", JsValue::string(first.align.as_str()));
    } else {
        let raw = effective_figma_raw_node_fields(node);
        let sw = node
            .stroke_weight
            .value()
            .copied()
            .unwrap_or(DEFAULT_STROKE_WEIGHT);
        if sw != DEFAULT_STROKE_WEIGHT || raw.contains_key("strokeWeight") {
            nc.insert("strokeWeight", JsValue::Number(sw));
        }
        let sa = node
            .stroke_align
            .value()
            .copied()
            .unwrap_or(SceneNodeStrokeAlign::Center);
        if sa != SceneNodeStrokeAlign::Center || raw.contains_key("strokeAlign") {
            nc.insert("strokeAlign", JsValue::string(sa.as_str()));
        }
    }
    if node.locked.value().copied() == Some(true) {
        nc.insert("locked", JsValue::Bool(true));
    }
}

fn apply_node_visual_props(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    node: &mut SceneNode,
    nc: &mut JsObject,
) -> Result<(), String> {
    if node.independent_stroke_weights.value().copied() == Some(true) {
        nc.insert("borderStrokeWeightsIndependent", JsValue::Bool(true));
        nc.insert(
            "borderTopWeight",
            JsValue::Number(node.border_top_weight.value().copied().unwrap_or(0.0)),
        );
        nc.insert(
            "borderRightWeight",
            JsValue::Number(node.border_right_weight.value().copied().unwrap_or(0.0)),
        );
        nc.insert(
            "borderBottomWeight",
            JsValue::Number(node.border_bottom_weight.value().copied().unwrap_or(0.0)),
        );
        nc.insert(
            "borderLeftWeight",
            JsValue::Number(node.border_left_weight.value().copied().unwrap_or(0.0)),
        );
    }
    if node.fills.value().is_some_and(|f| !f.is_empty()) {
        nc.insert("fillPaints", JsValue::Array(create_fill_paints(ctx, node)?));
    }
    serialize_corner_radii(node, nc);
    if matches!(
        node.type_.value().copied(),
        Some(NodeType::Polygon | NodeType::Star)
    ) {
        nc.insert(
            "count",
            JsValue::Number(node.point_count.value().copied().unwrap_or(5.0)),
        );
    }
    if node.type_.value().copied() == Some(NodeType::Star) {
        nc.insert(
            "starInnerScale",
            JsValue::Number(node.star_inner_radius.value().copied().unwrap_or(0.38)),
        );
    }
    if let Some(effects) = node.effects.value()
        && !has_unmodeled_effects(node)
    {
        let kiwi_effects: Vec<(usize, JsObject)> = effects
            .iter()
            .enumerate()
            .filter_map(|(i, e)| figma_effect(e).map(|ke| (i, ke)))
            .collect();
        if !kiwi_effects.is_empty() {
            nc.insert(
                "effects",
                JsValue::Array(
                    kiwi_effects
                        .into_iter()
                        .map(|(i, ke)| {
                            JsValue::Object(with_effect_variable_bindings(ctx, node, ke, i))
                        })
                        .collect(),
                ),
            );
        }
    }
    if node.type_.value().copied() == Some(NodeType::Text) {
        serialize_text(ctx, node, nc)?;
    }
    if node.type_.value().copied() != Some(NodeType::Vector) {
        nc.insert(
            "frameMaskDisabled",
            JsValue::Bool(!node.clips_content.value().copied().unwrap_or(false)),
        );
    }
    if matches!(
        node.type_.value().copied(),
        Some(NodeType::Frame | NodeType::Component | NodeType::Instance)
    ) && let Some(ov) = node.overflow_direction.value().copied()
        && ov != OverflowDirection::None
    {
        nc.insert("scrollDirection", JsValue::string(ov.as_str()));
    }
    match node
        .scroll_behavior
        .value()
        .copied()
        .unwrap_or(ScrollBehavior::Scrolls)
    {
        ScrollBehavior::Scrolls => {
            nc.remove("scrollBehavior");
        }
        other => {
            nc.insert(
                "scrollBehavior",
                JsValue::string(scroll_behavior_to_figma(other)),
            );
        }
    }
    apply_shared_style_props(ctx, node, nc);
    if let Some(hc) = node.horizontal_constraint.value().copied()
        && hc != scene_graph::types::ConstraintType::Min
    {
        nc.insert("horizontalConstraint", JsValue::string(hc.as_str()));
    }
    if let Some(vc) = node.vertical_constraint.value().copied()
        && vc != scene_graph::types::ConstraintType::Min
    {
        nc.insert("verticalConstraint", JsValue::string(vc.as_str()));
    }
    if let Some(cap) = node.stroke_cap.value().copied()
        && cap != StrokeCap::None
    {
        nc.insert("strokeCap", JsValue::string(cap.as_str()));
    }
    let raw = effective_figma_raw_node_fields(node);
    let join = node
        .stroke_join
        .value()
        .copied()
        .unwrap_or(StrokeJoin::Miter);
    if join != StrokeJoin::Miter || raw.contains_key("strokeJoin") {
        nc.insert("strokeJoin", JsValue::string(join.as_str()));
    }
    let miter = node
        .stroke_miter_limit
        .value()
        .copied()
        .unwrap_or(DEFAULT_STROKE_MITER_LIMIT);
    if miter != DEFAULT_STROKE_MITER_LIMIT || raw.contains_key("miterLimit") {
        nc.insert("miterLimit", JsValue::Number(miter));
    }
    let dash = match node.strokes.value().and_then(|s| s.first()) {
        Some(first) => first.dash_pattern.value().map_or(&[][..], Vec::as_slice),
        None => node.dash_pattern.value().map_or(&[][..], Vec::as_slice),
    };
    if !dash.is_empty() || raw.contains_key("dashPattern") {
        nc.insert(
            "dashPattern",
            JsValue::Array(dash.iter().copied().map(JsValue::Number).collect()),
        );
    }
    if let Some(Some(arc)) = node.arc_data.value() {
        let mut ao = JsObject::new();
        ao.insert("startingAngle", JsValue::Number(arc.starting_angle));
        ao.insert("endingAngle", JsValue::Number(arc.ending_angle));
        ao.insert("innerRadius", JsValue::Number(arc.inner_radius));
        nc.insert("arcData", JsValue::Object(ao));
    }
    if node.auto_rename.value().copied() == Some(false) {
        nc.insert("autoRename", JsValue::Bool(false));
    }
    Ok(())
}

fn node_to_serialize(ctx: &SceneNodeToKiwiContext<'_>, source: &SceneNode) -> SceneNode {
    let mut resolved = exported_node(ctx.graph, source);
    if let Some(id) = source.id.value()
        && let Some(ov_pd) = ctx.plugin_data_overrides.as_ref().and_then(|m| m.get(id))
    {
        resolved.plugin_data = Field::Value(ov_pd.clone());
    }
    resolved
}

pub fn overridable_node_fields(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    source: &SceneNode,
) -> Result<JsObject, String> {
    let mut node = node_to_serialize(ctx, source);
    let mut nc = JsObject::new();
    if let Some(bm) = node.blend_mode.value().copied()
        && bm != BlendMode::PassThrough
    {
        nc.insert("blendMode", JsValue::string(bm.as_str()));
    }
    apply_node_state_props(&node, &mut nc);
    let saved_digests = ctx.font_digest_map.take();
    let visual_res = apply_node_visual_props(ctx, &mut node, &mut nc);
    ctx.font_digest_map = saved_digests;
    visual_res?;
    serialize_layout_props(&mut node, &mut nc, ctx.graph)?;
    apply_variable_modes(ctx, &node, &mut nc);
    Ok(nc)
}

fn export_kiwi_node_type(ctx: &SceneNodeToKiwiContext<'_>, node: &SceneNode) -> &'static str {
    let is_path_text = node.text_path_data.value().is_some_and(Option::is_some)
        && node.type_.value().copied() == Some(NodeType::Text)
        && node
            .derived_text_glyphs
            .value()
            .and_then(|g| g.as_ref())
            .is_some_and(|g| !g.is_empty());
    if is_path_text {
        return "TEXT_PATH";
    }
    if is_generated_frame(node) && !writes_generated_frame(ctx.graph, node) {
        return "FRAME";
    }
    map_to_figma_type(node.type_.value().copied().unwrap_or(NodeType::Rectangle))
}

fn node_for_geometry_export(node: &SceneNode) -> SceneNode {
    let raw = effective_figma_raw_node_fields(node);
    let has_raw_geom = raw.contains_key("fillGeometry") || raw.contains_key("strokeGeometry");
    let has_raw_vec = raw.contains_key("vectorData");
    if !has_raw_geom && !has_raw_vec {
        return node.clone();
    }
    let mut copy = node.clone();
    if has_raw_geom {
        copy.fill_geometry = Field::Value(Vec::new());
        copy.stroke_geometry = Field::Value(Vec::new());
    }
    if has_raw_vec {
        copy.vector_network = Field::Value(None);
    }
    copy
}

pub fn scene_node_to_kiwi_with_context(
    source: &SceneNode,
    parent_guid: Guid,
    child_index: usize,
    local_id_counter: &mut f64,
    ctx: &mut SceneNodeToKiwiContext<'_>,
) -> Result<Vec<JsObject>, String> {
    let mut node = node_to_serialize(ctx, source);
    apply_mesh_fills_plugin_data(&mut node);
    let node_id = node.id.value().cloned().unwrap_or_default();
    let guid = get_or_create_node_guid(ctx, &node_id, local_id_counter).unwrap_or_else(|| {
        let g = Guid {
            session_id: 1.0,
            local_id: *local_id_counter,
        };
        *local_id_counter += 1.0;
        g
    });

    let stroke_paints = create_stroke_paints(ctx, &node)?;
    let export_type = export_kiwi_node_type(ctx, &node);
    let position = export_order_key(ctx, &node, child_index);

    let mut parent_index = JsObject::new();
    parent_index.insert("guid", JsValue::Object(parent_guid.to_js_object()));
    parent_index.insert("position", JsValue::string(&position));

    let mut nc = JsObject::new();
    nc.insert("guid", JsValue::Object(guid.to_js_object()));
    nc.insert("parentIndex", JsValue::Object(parent_index));
    nc.insert("type", JsValue::string(export_type));
    nc.insert(
        "name",
        JsValue::String(node.name.value().map_or_else(Vec::new, |s| s.0.clone())),
    );
    nc.insert(
        "visible",
        JsValue::Bool(node.visible.value().copied().unwrap_or(true)),
    );
    nc.insert(
        "opacity",
        JsValue::Number(node.opacity.value().copied().unwrap_or(1.0)),
    );
    nc.insert("phase", JsValue::string("CREATED"));
    nc.insert(
        "size",
        JsValue::Object(vector_to_js(&export_node_size(&node))),
    );
    nc.insert(
        "transform",
        JsValue::Object(crate::export::context::matrix_to_js(
            &export_node_transform(&node),
        )),
    );

    if let Some(Some(sst)) = node.shared_style_type.value() {
        nc.insert("styleType", JsValue::string(sst.as_str()));
    }
    if let Some(bm) = node.blend_mode.value().copied()
        && bm != BlendMode::PassThrough
    {
        nc.insert("blendMode", JsValue::string(bm.as_str()));
    }
    if node.type_.value().copied() == Some(NodeType::Group) {
        nc.insert("resizeToFit", JsValue::Bool(true));
    }
    apply_node_state_props(&node, &mut nc);
    apply_node_visual_props(ctx, &mut node, &mut nc)?;
    apply_component_metadata(ctx, &node, &mut nc, local_id_counter)?;
    apply_instance_payload(ctx, &node, &mut nc, local_id_counter)?;
    crate::export::replaced::apply_replaced_layers_plugin_data(ctx, &mut node, local_id_counter)?;

    if matches!(
        node.type_.value().copied(),
        Some(NodeType::ComponentSet | NodeType::Script)
    ) {
        let nt_str = node
            .type_
            .value()
            .copied()
            .map_or("FRAME", NodeType::as_str);
        let updated = with_plugin_data(
            node.plugin_data.value().map(Vec::as_slice),
            &pd_fields::NODE_TYPE,
            Some(&JsValue::string(nt_str)),
        );
        node.plugin_data = Field::Value(updated?);
    }
    if export_type == "CANVAS" {
        nc.insert("pageType", JsValue::string("DESIGN"));
    }
    if node.type_.value().copied() == Some(NodeType::BooleanOperation) {
        nc.insert(
            "booleanOperation",
            JsValue::string(to_kiwi_boolean_operation(
                node.boolean_operation.value().copied(),
            )),
        );
    }
    if !stroke_paints.is_empty() {
        nc.insert("strokePaints", JsValue::Array(stroke_paints));
    }

    serialize_layout_props(&mut node, &mut nc, ctx.graph)?;
    serialize_grid_layout(&node, &mut nc, guid, parent_guid, ctx.graph);
    let geom_node = node_for_geometry_export(&node);
    serialize_geometry(&geom_node, &mut nc, &mut ctx.blobs)?;
    serialize_variable_bindings(&mut node, &mut nc, ctx.graph, ctx.var_id_to_guid.as_ref())?;
    merge_parameter_bindings(&mut nc);

    apply_prototype_reactions(ctx, &node, &mut nc, local_id_counter);
    if let Some(anns) = node.annotations.value().filter(|a| !a.is_empty()) {
        nc.insert(
            "annotations",
            JsValue::Array(
                anns.iter()
                    .map(|a| JsValue::Object(annotation_to_change(a)))
                    .collect(),
            ),
        );
    }
    if let Some(meas) = node.measurements.value().filter(|m| !m.is_empty()) {
        let map_ref = ctx.node_id_to_guid.as_ref();
        nc.insert(
            "measurements",
            JsValue::Array(
                meas.iter()
                    .map(|m| {
                        JsValue::Object(measurement_to_change(m, &|id| {
                            map_ref
                                .and_then(|map| map.get(id).copied())
                                .unwrap_or_else(|| string_to_guid(&id.to_string()))
                        }))
                    })
                    .collect(),
            ),
        );
    }

    apply_raw_figma_node_fields(ctx, &node, &mut nc);
    apply_prototype_destination(ctx, &node, &mut nc);
    apply_variable_modes(ctx, &node, &mut nc);

    apply_export_settings_plugin_data(&mut node);
    apply_library_source_plugin_data(&mut node);
    serialize_node_status(&mut node, &mut nc)?;
    let in_figma_box = saved_in_figma_box(&node);
    apply_text_path_box_plugin_data(&mut node, in_figma_box);
    if let Some(pd) = node.plugin_data.value().filter(|p| !p.is_empty()) {
        nc.insert("pluginData", JsValue::Array(merge_plugin_data(pd)));
    }
    if let Some(prd) = node.plugin_relaunch_data.value().filter(|p| !p.is_empty()) {
        nc.insert(
            "pluginRelaunchData",
            JsValue::Array(serialize_plugin_relaunch_data(prd)),
        );
    }

    let first_record = generated_frame_record(ctx, &node, &nc)?.unwrap_or(nc);
    let mut result = vec![first_record];

    let skip_children = node.type_.value().copied() == Some(NodeType::Instance)
        || writes_generated_frame(ctx.graph, &node)
        || ctx.write_children == Some(false);
    if !skip_children {
        let children: Vec<SceneNode> = ctx
            .graph
            .get_children(&node_id)
            .into_iter()
            .filter_map(|cid| ctx.graph.node(&cid))
            .filter(|c| {
                c.internal_only.value().copied() != Some(true)
                    && c.shared_style_type.value().is_none_or(Option::is_none)
            })
            .cloned()
            .collect();
        for (i, child) in children.iter().enumerate() {
            let sub = scene_node_to_kiwi_with_context(child, guid, i, local_id_counter, ctx)?;
            result.extend(sub);
        }
    }
    Ok(result)
}
