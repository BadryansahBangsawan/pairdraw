//! Instance overrides, component property assignments, slots, mesh fills, and replaced layers
//! for `sceneNodeToKiwi`.
//! Ports `export/override-claims.ts`, `export/slots.ts`, `export/mesh.ts`,
//! `export/assignments/{values,nested}.ts`.

use std::collections::HashMap;

use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::instances::copied_component_layer_id;
use scene_graph::scene::scaling::scale_node_changes;
use scene_graph::types::{
    AxisSizingMode, ComponentPropertyDefinition, ComponentPropertyType, Field, FillType, JsString,
    NodeType, SceneNode,
};

use crate::export::context::{
    DEFAULT_SLOT_CONTENT, SceneNodeToKiwiContext, UNSET_GUID, color_to_js, create_fill_paints,
    create_stroke_paints, exported_style_reference, get_or_create_node_guid,
    get_or_create_property_guid, is_descendant_of, parse_guid_or_null, resolve_instance_guid,
    set_plugin_data_raw, vector_to_js,
};
use crate::export::node::{overridable_node_fields, scene_node_to_kiwi_with_context};
use crate::fill_sizing::{OwnSizingField, fills_own_sizing_axis};
use crate::geometry::instance_export_address;
use crate::guid::{Guid, guid_to_string};
use crate::resolved_bindings::exported_node;
use crate::variable_bindings::{merge_variable_consumption_maps, override_variable_binding_entry};

fn cleared_style() -> JsObject {
    let mut obj = JsObject::new();
    obj.insert("guid", JsValue::Object(UNSET_GUID.to_js_object()));
    obj
}

fn slot_content_value(guid: Guid) -> JsObject {
    let mut inner = JsObject::new();
    inner.insert("guid", JsValue::Object(guid.to_js_object()));
    let mut val = JsObject::new();
    val.insert("slotContentIdValue", JsValue::Object(inner));
    let mut obj = JsObject::new();
    obj.insert("value", JsValue::Object(val));
    obj.insert("dataType", JsValue::string("SLOT_CONTENT_ID"));
    obj.insert("resolvedDataType", JsValue::string("SLOT_CONTENT_ID"));
    obj
}

pub fn slot_definition_fields(def: &ComponentPropertyDefinition) -> JsObject {
    let mut fields = JsObject::new();
    fields.insert(
        "varValue",
        JsValue::Object(slot_content_value(DEFAULT_SLOT_CONTENT)),
    );
    if let Some(settings) = def.slot_settings.value() {
        let mut config = JsObject::new();
        config.insert(
            "stretchChildOnInsert",
            JsValue::Bool(settings.stretch_child_on_insert),
        );
        config.insert(
            "displayByDefault",
            JsValue::Bool(settings.display_empty_by_default),
        );
        config.insert(
            "allowPreferredValuesOnly",
            JsValue::Bool(settings.allow_preferred_values_only),
        );
        if let Some(min_c) = settings.min_children.value().copied() {
            config.insert("minChildren", JsValue::Number(min_c));
        }
        if let Some(max_c) = settings.max_children.value().copied() {
            config.insert("maxChildren", JsValue::Number(max_c));
        }
        fields.insert("slotPropConfig", JsValue::Object(config));
    }
    fields
}

fn slot_property_id(node: &SceneNode) -> Option<JsString> {
    node.component_property_references
        .value()?
        .iter()
        .find(|r| r.field == scene_graph::types::ComponentPropertyReferenceField::SlotContent)
        .map(|r| r.property_id.clone())
}

fn owned_slot_frame(
    graph: &Graph,
    instance: &SceneNode,
    property_id: &JsString,
) -> Option<JsString> {
    fn visit(graph: &Graph, node_id: &JsString, property_id: &JsString) -> Option<JsString> {
        for cid in graph.get_children(node_id) {
            let Some(child) = graph.node(&cid) else {
                continue;
            };
            if slot_property_id(child).as_ref() == Some(property_id)
                && graph.owns_slot_content(child, None)
            {
                return Some(cid);
            }
            if child.type_.value().copied() == Some(NodeType::Instance) {
                continue;
            }
            if let Some(found) = visit(graph, &cid, property_id) {
                return Some(found);
            }
        }
        None
    }
    let inst_id = instance.id.value()?;
    visit(graph, inst_id, property_id)
}

fn mark_slot_content(record: &mut JsObject) {
    record.insert("isSlotContent", JsValue::Bool(true));
    record.remove("componentPropRefs");
    if let Some(JsValue::Object(params)) = record.get("parameterConsumptionMap").cloned()
        && let Some(JsValue::Array(entries)) = params.get("entries")
    {
        let kept: Vec<JsValue> = entries
            .iter()
            .filter(|e| match e {
                JsValue::Object(eo) => match eo.get("variableField") {
                    Some(JsValue::String(u)) => String::from_utf16_lossy(u) != "SLOT_CONTENT_ID",
                    _ => true,
                },
                _ => true,
            })
            .cloned()
            .collect();
        if kept.is_empty() {
            record.remove("parameterConsumptionMap");
        } else {
            let mut new_pm = JsObject::new();
            new_pm.insert("entries", JsValue::Array(kept));
            record.insert("parameterConsumptionMap", JsValue::Object(new_pm));
        }
    }
}

pub fn slot_content_assignment(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    instance: &SceneNode,
    property_id: &JsString,
    def_id: Guid,
    local_id_counter: &mut f64,
) -> Result<Option<JsObject>, String> {
    if ctx.slot_content_records.is_none() {
        return Ok(None);
    }
    let Some(frame_id) = owned_slot_frame(ctx.graph, instance, property_id) else {
        return Ok(None);
    };
    let Some(frame) = ctx.graph.node(&frame_id).cloned() else {
        return Ok(None);
    };
    let prev_wc = ctx.write_children;
    ctx.write_children = Some(true);
    let mut records =
        scene_node_to_kiwi_with_context(&frame, DEFAULT_SLOT_CONTENT, 0, local_id_counter, ctx)?;
    ctx.write_children = prev_wc;
    let Some(root) = records.first_mut() else {
        return Ok(None);
    };
    let root_guid = match root.get("guid") {
        Some(JsValue::Object(g)) => Guid::from_js_object(g),
        _ => None,
    };
    let Some(root_guid) = root_guid else {
        return Ok(None);
    };
    mark_slot_content(root);
    if let Some(sink) = ctx.slot_content_records.as_mut() {
        sink.extend(records);
    }
    let mut out = JsObject::new();
    out.insert("defID", JsValue::Object(def_id.to_js_object()));
    out.insert("varValue", JsValue::Object(slot_content_value(root_guid)));
    Ok(Some(out))
}

pub fn component_property_value(
    prop_type: ComponentPropertyType,
    value: &JsString,
    ctx: &mut SceneNodeToKiwiContext<'_>,
    local_id_counter: &mut f64,
) -> JsObject {
    let mut obj = JsObject::new();
    let s = value.to_string();
    if prop_type == ComponentPropertyType::Boolean {
        obj.insert("boolValue", JsValue::Bool(s == "true"));
        return obj;
    }
    if prop_type == ComponentPropertyType::InstanceSwap {
        let guid = if ctx.graph.node(value).is_some() {
            get_or_create_node_guid(ctx, value, local_id_counter)
        } else {
            parse_guid_or_null(&s)
        };
        if let Some(g) = guid {
            obj.insert("guidValue", JsValue::Object(g.to_js_object()));
            return obj;
        }
    }
    let mut tv = JsObject::new();
    tv.insert("characters", JsValue::String(value.0.clone()));
    obj.insert("textValue", JsValue::Object(tv));
    obj
}

pub fn component_property_variable_value(
    prop_type: ComponentPropertyType,
    value: &JsString,
    ctx: &mut SceneNodeToKiwiContext<'_>,
    local_id_counter: &mut f64,
) -> JsObject {
    let legacy = component_property_value(prop_type, value, ctx, local_id_counter);
    let mut obj = JsObject::new();
    if prop_type == ComponentPropertyType::Boolean {
        let mut v = JsObject::new();
        v.insert("boolValue", JsValue::Bool(value == "true"));
        obj.insert("value", JsValue::Object(v));
        obj.insert("dataType", JsValue::string("BOOLEAN"));
        obj.insert("resolvedDataType", JsValue::string("BOOLEAN"));
        return obj;
    }
    if prop_type == ComponentPropertyType::InstanceSwap
        && let Some(gv) = legacy.get("guidValue").cloned()
    {
        let mut sym = JsObject::new();
        sym.insert("guid", gv);
        let mut v = JsObject::new();
        v.insert("symbolIdValue", JsValue::Object(sym));
        obj.insert("value", JsValue::Object(v));
        obj.insert("dataType", JsValue::string("SYMBOL_ID"));
        obj.insert("resolvedDataType", JsValue::string("SYMBOL_ID"));
        return obj;
    }
    let mut v = JsObject::new();
    v.insert("textValue", JsValue::String(value.0.clone()));
    obj.insert("value", JsValue::Object(v));
    obj.insert("dataType", JsValue::string("STRING"));
    obj.insert("resolvedDataType", JsValue::string("STRING"));
    obj
}

pub fn component_prop_assignment(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    instance: &SceneNode,
    property_id: &JsString,
    value: &JsString,
    local_id_counter: &mut f64,
) -> Result<Option<JsObject>, String> {
    let Some(def) = ctx
        .component_property_definitions_by_id
        .get(property_id)
        .cloned()
    else {
        return Ok(None);
    };
    let def_id = get_or_create_property_guid(ctx, property_id, local_id_counter);
    if def.type_ == ComponentPropertyType::Slot {
        return slot_content_assignment(ctx, instance, property_id, def_id, local_id_counter);
    }
    let mut out = JsObject::new();
    out.insert("defID", JsValue::Object(def_id.to_js_object()));
    out.insert(
        "value",
        JsValue::Object(component_property_value(
            def.type_,
            value,
            ctx,
            local_id_counter,
        )),
    );
    out.insert(
        "varValue",
        JsValue::Object(component_property_variable_value(
            def.type_,
            value,
            ctx,
            local_id_counter,
        )),
    );
    Ok(Some(out))
}

/// `isMeshFill` once the paint has its grid: nonzero whole columns and rows, and a point for
/// every grid corner.
fn is_complete_mesh(columns: f64, rows: f64, points: usize) -> bool {
    columns != 0.0
        && rows != 0.0
        && columns.fract() == 0.0
        && rows.fract() == 0.0
        && points as f64 == (columns + 1.0) * (rows + 1.0)
}

pub fn apply_mesh_fills_plugin_data(node: &mut SceneNode) {
    let mut entries = Vec::new();
    if let Some(fills) = node.fills.value() {
        for (idx, f) in fills.iter().enumerate() {
            if f.type_ == FillType::Mesh
                && let (Some(cols), Some(rows), Some(pts)) = (
                    f.mesh_columns.value().copied(),
                    f.mesh_rows.value().copied(),
                    f.mesh_points.value(),
                )
                && is_complete_mesh(cols, rows, pts.len())
            {
                let mut o = JsObject::new();
                o.insert("kind", JsValue::string("fill"));
                o.insert("index", JsValue::Number(idx as f64));
                o.insert("columns", JsValue::Number(cols));
                o.insert("rows", JsValue::Number(rows));
                o.insert(
                    "points",
                    JsValue::Array(
                        pts.iter()
                            .map(|p| {
                                let mut po = JsObject::new();
                                po.insert("position", JsValue::Object(vector_to_js(&p.position)));
                                po.insert("color", JsValue::Object(color_to_js(&p.color)));
                                JsValue::Object(po)
                            })
                            .collect(),
                    ),
                );
                entries.push(JsValue::Object(o));
            }
        }
    }
    if let Some(strokes) = node.strokes.value() {
        for (idx, s) in strokes.iter().enumerate() {
            if s.type_ == FillType::Mesh
                && let (Some(cols), Some(rows), Some(pts)) = (
                    s.mesh_columns.value().copied(),
                    s.mesh_rows.value().copied(),
                    s.mesh_points.value(),
                )
                && is_complete_mesh(cols, rows, pts.len())
            {
                let mut o = JsObject::new();
                o.insert("kind", JsValue::string("stroke"));
                o.insert("index", JsValue::Number(idx as f64));
                o.insert("columns", JsValue::Number(cols));
                o.insert("rows", JsValue::Number(rows));
                o.insert(
                    "points",
                    JsValue::Array(
                        pts.iter()
                            .map(|p| {
                                let mut po = JsObject::new();
                                po.insert("position", JsValue::Object(vector_to_js(&p.position)));
                                po.insert("color", JsValue::Object(color_to_js(&p.color)));
                                JsValue::Object(po)
                            })
                            .collect(),
                    ),
                );
                entries.push(JsValue::Object(o));
            }
        }
    }
    if entries.is_empty() {
        return;
    }
    let encoded = crate::export::context::js_stringify(&JsValue::Array(entries));
    let mut pd = node.plugin_data.value().cloned().unwrap_or_default();
    set_plugin_data_raw(&mut pd, "meshFills", Some(encoded));
    node.plugin_data = Field::Value(pd);

    if let Some(fills) = node.fills.value().cloned() {
        let updated = fills
            .into_iter()
            .map(|mut f| {
                if f.type_ == FillType::Mesh
                    && is_complete_mesh(
                        f.mesh_columns.value().copied().unwrap_or(0.0),
                        f.mesh_rows.value().copied().unwrap_or(0.0),
                        f.mesh_points.value().map_or(usize::MAX, Vec::len),
                    )
                {
                    f.type_ = FillType::Solid;
                    f.mesh_columns = Field::Absent;
                    f.mesh_rows = Field::Absent;
                    f.mesh_points = Field::Absent;
                }
                f
            })
            .collect();
        node.fills = Field::Value(updated);
    }
    if let Some(strokes) = node.strokes.value().cloned() {
        let updated = strokes
            .into_iter()
            .map(|mut s| {
                if s.type_ == FillType::Mesh
                    && is_complete_mesh(
                        s.mesh_columns.value().copied().unwrap_or(0.0),
                        s.mesh_rows.value().copied().unwrap_or(0.0),
                        s.mesh_points.value().map_or(usize::MAX, Vec::len),
                    )
                {
                    s.type_ = FillType::Solid;
                    s.mesh_columns = Field::Absent;
                    s.mesh_rows = Field::Absent;
                    s.mesh_points = Field::Absent;
                }
                s
            })
            .collect();
        node.strokes = Field::Value(updated);
    }
}

fn override_path_key(payload: &JsObject) -> Option<String> {
    let JsValue::Object(gp) = payload.get("guidPath")? else {
        return None;
    };
    let JsValue::Array(guids) = gp.get("guids")? else {
        return None;
    };
    if guids.is_empty() {
        return None;
    }
    let mut parts = Vec::with_capacity(guids.len());
    for g in guids {
        let JsValue::Object(go) = g else {
            return None;
        };
        let guid = Guid::from_js_object(go)?;
        parts.push(guid_to_string(&guid));
    }
    Some(parts.join("/"))
}

pub fn merge_overrides(symbol_overrides: &mut Vec<JsObject>, new_overrides: Vec<JsObject>) {
    let mut last_at: HashMap<String, usize> = HashMap::new();
    for (idx, existing) in symbol_overrides.iter().enumerate() {
        if let Some(key) = override_path_key(existing) {
            last_at.insert(key, idx);
        }
    }
    for ov in new_overrides {
        let path_key = override_path_key(&ov);
        let existing_idx = path_key.as_ref().and_then(|k| last_at.get(k).copied());
        if let Some(idx) = existing_idx {
            let mut merged = symbol_overrides[idx].clone();
            for (k, v) in ov.iter() {
                merged.insert(k, v.clone());
            }
            let var_merged = merge_variable_consumption_maps(&symbol_overrides[idx], &ov);
            for (k, v) in var_merged.iter() {
                merged.insert(k, v.clone());
            }
            symbol_overrides[idx] = merged;
        } else {
            if let Some(key) = path_key {
                last_at.insert(key, symbol_overrides.len());
            }
            symbol_overrides.push(ov);
        }
    }
}

fn unscaled_node_fields(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    instance: &SceneNode,
    target: &SceneNode,
) -> Result<JsObject, String> {
    let scale = instance.component_scale.value().copied().unwrap_or(1.0);
    if !scale.is_finite() || scale <= 0.0 {
        return Err("Error: Invalid instance uniform scale".to_string());
    }
    let unscaled = if scale == 1.0 {
        target.clone()
    } else {
        let mut copy = target.clone();
        let patch = scale_node_changes(target, 1.0 / scale, false)?;
        for nf in patch.0 {
            scene_graph::scene::fields::set(&mut copy, nf);
        }
        copy
    };
    overridable_node_fields(ctx, &unscaled)
}

fn overridden_binding_field(field: &str) -> Option<&str> {
    field.strip_prefix("boundVariables/")
}

fn overridden_variable_mode_collection(field: &str) -> Option<&str> {
    field.strip_prefix("variableModes/")
}

fn layout_mode_claim(
    raw: &str,
    target: &SceneNode,
    field: &str,
    graph: &Graph,
) -> Option<JsObject> {
    let mut out = JsObject::new();
    match field {
        "primaryAxisSizing" => {
            let v = target.primary_axis_sizing.value().copied()?;
            let hugs = v == AxisSizingMode::Hug
                && !fills_own_sizing_axis(graph, target, OwnSizingField::StackPrimarySizing);
            out.insert(
                raw,
                JsValue::string(if hugs {
                    "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
                } else {
                    "FIXED"
                }),
            );
            Some(out)
        }
        "counterAxisSizing" => {
            let v = target.counter_axis_sizing.value().copied()?;
            let hugs = v == AxisSizingMode::Hug
                && !fills_own_sizing_axis(graph, target, OwnSizingField::StackCounterSizing);
            out.insert(
                raw,
                JsValue::string(if hugs {
                    "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
                } else {
                    "FIXED"
                }),
            );
            Some(out)
        }
        "textAutoResize" => {
            let v = target.text_auto_resize.value().copied()?;
            if v == scene_graph::types::TextAutoResize::Truncate {
                out.insert("textAutoResize", JsValue::string("NONE"));
                out.insert("textTruncation", JsValue::string("ENDING"));
            } else {
                out.insert(raw, JsValue::string(v.as_str()));
            }
            Some(out)
        }
        "layoutGrow" => {
            let v = target.layout_grow.value().copied()?;
            out.insert(raw, JsValue::Number(v));
            Some(out)
        }
        "layoutAlignSelf" => {
            let v = target.layout_align_self.value().copied()?;
            out.insert(raw, JsValue::string(v.as_str()));
            Some(out)
        }
        _ => None,
    }
}

fn layout_distance_claim(
    raw: &str,
    target: &SceneNode,
    field: &str,
    instance: &SceneNode,
) -> Result<Option<JsObject>, String> {
    let val = match field {
        "itemSpacing" => target.item_spacing.value().copied(),
        "counterAxisSpacing" => target.counter_axis_spacing.value().copied(),
        "paddingLeft" => target.padding_left.value().copied(),
        "paddingTop" => target.padding_top.value().copied(),
        "paddingRight" => target.padding_right.value().copied(),
        "paddingBottom" => target.padding_bottom.value().copied(),
        _ => None,
    };
    let Some(v) = val else {
        return Ok(None);
    };
    let scale = instance.component_scale.value().copied().unwrap_or(1.0);
    if !scale.is_finite() || scale <= 0.0 {
        return Err("Error: Invalid instance uniform scale".to_string());
    }
    let mut out = JsObject::new();
    out.insert(raw, JsValue::Number(v / scale));
    Ok(Some(out))
}

fn node_claim(
    raw: &str,
    absent: Option<JsValue>,
    ctx: &mut SceneNodeToKiwiContext<'_>,
    instance: &SceneNode,
    target: &SceneNode,
    records: &mut HashMap<JsString, JsObject>,
) -> Result<Option<JsObject>, String> {
    let tid = target.id.value().cloned().unwrap_or_default();
    if !records.contains_key(&tid) {
        let rec = unscaled_node_fields(ctx, instance, target)?;
        records.insert(tid.clone(), rec);
    }
    let record = records.get(&tid);
    let claimed = record.and_then(|r| r.get(raw).cloned()).or(absent);
    Ok(claimed.map(|v| {
        let mut o = JsObject::new();
        o.insert(raw, v);
        o
    }))
}

#[expect(
    clippy::too_many_arguments,
    reason = "mirrors the TS helper's parameter list"
)]
fn override_claim(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    instance: &SceneNode,
    raw_target: &SceneNode,
    value: &JsValue,
    field: &str,
    path: Vec<Guid>,
    local_id_counter: &mut f64,
    records: &mut HashMap<JsString, JsObject>,
) -> Result<Option<JsObject>, String> {
    let target = exported_node(ctx.graph, raw_target);
    let gp = {
        let mut o = JsObject::new();
        o.insert(
            "guids",
            JsValue::Array(
                path.into_iter()
                    .map(|g| JsValue::Object(g.to_js_object()))
                    .collect(),
            ),
        );
        o
    };

    if field == "componentId" {
        if target.type_.value().copied() != Some(NodeType::Instance) {
            return Ok(None);
        }
        let Some(cid) = target
            .component_id
            .value()
            .and_then(|c| c.as_ref())
            .filter(|c| !c.0.is_empty())
        else {
            return Ok(None);
        };
        let Some(comp) = get_or_create_node_guid(ctx, cid, local_id_counter) else {
            return Ok(None);
        };
        let mut out = JsObject::new();
        out.insert("guidPath", JsValue::Object(gp));
        out.insert("overriddenSymbolID", JsValue::Object(comp.to_js_object()));
        return Ok(Some(out));
    }

    let claim: Option<JsObject> = if let Some(binding_field) = overridden_binding_field(field) {
        let paint_list = if binding_field.starts_with("fills/") && binding_field.ends_with("/color")
        {
            Some("fills")
        } else if binding_field.starts_with("strokes/") && binding_field.ends_with("/color") {
            Some("strokes")
        } else {
            None
        };
        if let Some(list) = paint_list {
            let mut o = JsObject::new();
            if list == "fills" {
                o.insert(
                    "fillPaints",
                    JsValue::Array(create_fill_paints(ctx, &target)?),
                );
            } else {
                o.insert(
                    "strokePaints",
                    JsValue::Array(create_stroke_paints(ctx, &target)?),
                );
            }
            Some(o)
        } else {
            override_variable_binding_entry(
                binding_field,
                &target,
                instance,
                ctx.graph,
                ctx.var_id_to_guid.as_ref(),
            )?
            .map(|entry| {
                let mut pm = JsObject::new();
                pm.insert("entries", JsValue::Array(vec![JsValue::Object(entry)]));
                let mut o = JsObject::new();
                o.insert("parameterConsumptionMap", JsValue::Object(pm));
                o
            })
        }
    } else {
        let scene_field = if overridden_variable_mode_collection(field).is_some() {
            "variableModes"
        } else {
            field
        };
        match scene_field {
            "name" => {
                let mut o = JsObject::new();
                o.insert(
                    "name",
                    JsValue::String(target.name.value().map_or_else(Vec::new, |s| s.0.clone())),
                );
                Some(o)
            }
            "opacity" => {
                let mut o = JsObject::new();
                o.insert(
                    "opacity",
                    JsValue::Number(target.opacity.value().copied().unwrap_or(1.0)),
                );
                Some(o)
            }
            "fontSize" => {
                let mut o = JsObject::new();
                o.insert(
                    "fontSize",
                    JsValue::Number(target.font_size.value().copied().unwrap_or(14.0)),
                );
                Some(o)
            }
            "visible" => {
                let mut o = JsObject::new();
                o.insert(
                    "visible",
                    JsValue::Bool(target.visible.value().copied().unwrap_or(true)),
                );
                Some(o)
            }
            "text" | "styleRuns" | "textParagraphs" => {
                let tid = target.id.value().cloned().unwrap_or_default();
                if !records.contains_key(&tid) {
                    let rec = unscaled_node_fields(ctx, instance, &target)?;
                    records.insert(tid.clone(), rec);
                }
                let mut td = match records.get(&tid).and_then(|r| r.get("textData")) {
                    Some(JsValue::Object(o)) => o.clone(),
                    _ => JsObject::new(),
                };
                let chars = if scene_field == "text"
                    && let JsValue::String(u) = value
                {
                    u.clone()
                } else {
                    target.text.value().map_or_else(Vec::new, |t| t.0.clone())
                };
                td.insert("characters", JsValue::String(chars));
                let mut o = JsObject::new();
                o.insert("textData", JsValue::Object(td));
                Some(o)
            }
            "textStyleId" => {
                let r = match target
                    .text_style_id
                    .value()
                    .and_then(|s| s.as_ref())
                    .filter(|s| !s.0.is_empty())
                {
                    Some(id) => exported_style_reference(ctx, id),
                    None => cleared_style(),
                };
                let mut o = JsObject::new();
                o.insert("styleIdForText", JsValue::Object(r));
                Some(o)
            }
            "fills" => {
                let mut o = JsObject::new();
                o.insert(
                    "fillPaints",
                    JsValue::Array(create_fill_paints(ctx, &target)?),
                );
                Some(o)
            }
            "strokes" => {
                let mut o = JsObject::new();
                o.insert(
                    "strokePaints",
                    JsValue::Array(create_stroke_paints(ctx, &target)?),
                );
                Some(o)
            }
            "width" | "height" => {
                let scale = instance.component_scale.value().copied().unwrap_or(1.0);
                if !scale.is_finite() || scale <= 0.0 {
                    return Err("Error: Invalid instance uniform scale".to_string());
                }
                let mut sz = JsObject::new();
                sz.insert(
                    "x",
                    JsValue::Number(target.width.value().copied().unwrap_or(0.0) / scale),
                );
                sz.insert(
                    "y",
                    JsValue::Number(target.height.value().copied().unwrap_or(0.0) / scale),
                );
                let mut o = JsObject::new();
                o.insert("size", JsValue::Object(sz));
                Some(o)
            }
            "itemSpacing" => layout_distance_claim("stackSpacing", &target, scene_field, instance)?,
            "counterAxisSpacing" => {
                layout_distance_claim("stackCounterSpacing", &target, scene_field, instance)?
            }
            "paddingLeft" => {
                layout_distance_claim("stackHorizontalPadding", &target, scene_field, instance)?
            }
            "paddingTop" => {
                layout_distance_claim("stackVerticalPadding", &target, scene_field, instance)?
            }
            "paddingRight" => {
                layout_distance_claim("stackPaddingRight", &target, scene_field, instance)?
            }
            "paddingBottom" => {
                layout_distance_claim("stackPaddingBottom", &target, scene_field, instance)?
            }
            "textAutoResize" => {
                layout_mode_claim("textAutoResize", &target, scene_field, ctx.graph)
            }
            "layoutGrow" => {
                layout_mode_claim("stackChildPrimaryGrow", &target, scene_field, ctx.graph)
            }
            "primaryAxisSizing" => {
                layout_mode_claim("stackPrimarySizing", &target, scene_field, ctx.graph)
            }
            "counterAxisSizing" => {
                layout_mode_claim("stackCounterSizing", &target, scene_field, ctx.graph)
            }
            "layoutAlignSelf" => {
                layout_mode_claim("stackChildAlignSelf", &target, scene_field, ctx.graph)
            }
            "variableModes" => {
                let mut empty = JsObject::new();
                empty.insert("entries", JsValue::Array(Vec::new()));
                node_claim(
                    "variableModeBySetMap",
                    Some(JsValue::Object(empty)),
                    ctx,
                    instance,
                    &target,
                    records,
                )?
            }
            "cornerRadius" => node_claim(
                "cornerRadius",
                Some(JsValue::Number(0.0)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "topLeftRadius" => node_claim(
                "rectangleTopLeftCornerRadius",
                Some(JsValue::Number(0.0)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "topRightRadius" => node_claim(
                "rectangleTopRightCornerRadius",
                Some(JsValue::Number(0.0)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "bottomRightRadius" => node_claim(
                "rectangleBottomRightCornerRadius",
                Some(JsValue::Number(0.0)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "bottomLeftRadius" => node_claim(
                "rectangleBottomLeftCornerRadius",
                Some(JsValue::Number(0.0)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "independentCorners" => node_claim(
                "rectangleCornerRadiiIndependent",
                Some(JsValue::Bool(false)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "cornerSmoothing" => node_claim(
                "cornerSmoothing",
                Some(JsValue::Number(0.0)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "strokeWeight" => node_claim("strokeWeight", None, ctx, instance, &target, records)?,
            "strokeAlign" => node_claim(
                "strokeAlign",
                Some(JsValue::string("CENTER")),
                ctx,
                instance,
                &target,
                records,
            )?,
            "borderTopWeight" => {
                node_claim("borderTopWeight", None, ctx, instance, &target, records)?
            }
            "borderRightWeight" => {
                node_claim("borderRightWeight", None, ctx, instance, &target, records)?
            }
            "borderBottomWeight" => {
                node_claim("borderBottomWeight", None, ctx, instance, &target, records)?
            }
            "borderLeftWeight" => {
                node_claim("borderLeftWeight", None, ctx, instance, &target, records)?
            }
            "independentStrokeWeights" => node_claim(
                "borderStrokeWeightsIndependent",
                Some(JsValue::Bool(false)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "strokeCap" => node_claim(
                "strokeCap",
                Some(JsValue::string("NONE")),
                ctx,
                instance,
                &target,
                records,
            )?,
            "strokeJoin" => node_claim(
                "strokeJoin",
                Some(JsValue::string("MITER")),
                ctx,
                instance,
                &target,
                records,
            )?,
            "strokeMiterLimit" => node_claim("miterLimit", None, ctx, instance, &target, records)?,
            "dashPattern" => node_claim(
                "dashPattern",
                Some(JsValue::Array(Vec::new())),
                ctx,
                instance,
                &target,
                records,
            )?,
            "blendMode" => node_claim(
                "blendMode",
                Some(JsValue::string("PASS_THROUGH")),
                ctx,
                instance,
                &target,
                records,
            )?,
            "effects" => node_claim(
                "effects",
                Some(JsValue::Array(Vec::new())),
                ctx,
                instance,
                &target,
                records,
            )?,
            "locked" => node_claim(
                "locked",
                Some(JsValue::Bool(false)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "layoutGrids" => node_claim(
                "layoutGrids",
                Some(JsValue::Array(Vec::new())),
                ctx,
                instance,
                &target,
                records,
            )?,
            "fillStyleId" => node_claim(
                "styleIdForFill",
                Some(JsValue::Object(cleared_style())),
                ctx,
                instance,
                &target,
                records,
            )?,
            "strokeStyleId" => node_claim(
                "styleIdForStrokeFill",
                Some(JsValue::Object(cleared_style())),
                ctx,
                instance,
                &target,
                records,
            )?,
            "effectStyleId" => node_claim(
                "styleIdForEffect",
                Some(JsValue::Object(cleared_style())),
                ctx,
                instance,
                &target,
                records,
            )?,
            "primaryAxisAlign" => node_claim(
                "stackPrimaryAlignItems",
                None,
                ctx,
                instance,
                &target,
                records,
            )?,
            "counterAxisAlign" => node_claim(
                "stackCounterAlignItems",
                None,
                ctx,
                instance,
                &target,
                records,
            )?,
            "layoutPositioning" => {
                node_claim("stackPositioning", None, ctx, instance, &target, records)?
            }
            "fontFamily" | "fontWeight" | "italic" | "fontStyle" => {
                node_claim("fontName", None, ctx, instance, &target, records)?
            }
            "fontVariations" => node_claim(
                "fontVariations",
                Some(JsValue::Array(Vec::new())),
                ctx,
                instance,
                &target,
                records,
            )?,
            "opticalSizeFromFontSize" => node_claim(
                "detachOpticalSizeFromFontSize",
                Some(JsValue::Bool(false)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "lineHeight" => {
                let mut auto_lh = JsObject::new();
                auto_lh.insert("value", JsValue::Number(100.0));
                auto_lh.insert("units", JsValue::string("PERCENT"));
                node_claim(
                    "lineHeight",
                    Some(JsValue::Object(auto_lh)),
                    ctx,
                    instance,
                    &target,
                    records,
                )?
            }
            "letterSpacing" => node_claim("letterSpacing", None, ctx, instance, &target, records)?,
            "paragraphSpacing" => node_claim(
                "paragraphSpacing",
                Some(JsValue::Number(0.0)),
                ctx,
                instance,
                &target,
                records,
            )?,
            "textCase" => node_claim(
                "textCase",
                Some(JsValue::string("ORIGINAL")),
                ctx,
                instance,
                &target,
                records,
            )?,
            "textDecoration" => node_claim(
                "textDecoration",
                Some(JsValue::string("NONE")),
                ctx,
                instance,
                &target,
                records,
            )?,
            "textAlignHorizontal" => {
                node_claim("textAlignHorizontal", None, ctx, instance, &target, records)?
            }
            "textAlignVertical" => {
                node_claim("textAlignVertical", None, ctx, instance, &target, records)?
            }
            "textTruncation" => node_claim(
                "textTruncation",
                Some(JsValue::string("DISABLED")),
                ctx,
                instance,
                &target,
                records,
            )?,
            "maxLines" => node_claim("maxLines", None, ctx, instance, &target, records)?,
            _ => None,
        }
    };

    Ok(claim.map(|c| {
        let mut out = JsObject::new();
        out.insert("guidPath", JsValue::Object(gp));
        for (k, v) in c.iter() {
            out.insert(k, v.clone());
        }
        out
    }))
}

fn nested_property_assignments(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    owner: &SceneNode,
    nested: &SceneNode,
    local_id_counter: &mut f64,
) -> Result<Vec<JsValue>, String> {
    let source_owner = nested
        .parent_id
        .value()
        .and_then(|p| p.as_ref())
        .filter(|p| !p.0.is_empty())
        .and_then(|p| ctx.graph.find_instance_ancestor(p))
        .and_then(|id| ctx.graph.node(&id))
        .unwrap_or(owner);
    let source = source_owner
        .instance_overrides
        .value()
        .and_then(|st| {
            let soid = source_owner.id.value()?;
            copied_component_layer_id(st, soid, nested)
        })
        .and_then(|id| ctx.graph.node(&id));

    let assignments: Vec<(JsString, JsString)> = nested
        .component_property_assignments
        .value()
        .map(|m| m.0.clone())
        .unwrap_or_default();
    let mut out = Vec::new();
    for (prop_id, val) in assignments {
        let Some(def) = ctx
            .component_property_definitions_by_id
            .get(&prop_id)
            .cloned()
        else {
            continue;
        };
        if def.type_ == ComponentPropertyType::Slot {
            let frame_id = owned_slot_frame(ctx.graph, nested, &prop_id);
            if frame_id.is_none() {
                continue;
            }
        } else {
            let shown =
                if source.is_some_and(|s| s.type_.value().copied() == Some(NodeType::Instance)) {
                    source
                        .and_then(|s| s.component_property_assignments.value())
                        .and_then(|m| {
                            m.0.iter()
                                .find(|(k, _)| k == &prop_id)
                                .map(|(_, v)| v.clone())
                        })
                        .unwrap_or_else(|| def.default_value.clone())
                } else {
                    def.default_value.clone()
                };
            if val == shown {
                continue;
            }
        }
        if let Some(a) = component_prop_assignment(ctx, nested, &prop_id, &val, local_id_counter)? {
            out.push(JsValue::Object(a));
        }
    }
    Ok(out)
}

pub fn serialize_runtime_property_overrides(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    instance: &SceneNode,
    local_id_counter: &mut f64,
) -> Result<Vec<JsObject>, String> {
    let mut result = Vec::new();
    let mut targets: IndexMap<JsString, Option<Vec<Guid>>> = IndexMap::new();
    let mut records: HashMap<JsString, JsObject> = HashMap::new();
    let inst_id = instance.id.value().cloned().unwrap_or_default();

    fn resolve_target(
        ctx: &mut SceneNodeToKiwiContext<'_>,
        instance: &SceneNode,
        inst_id: &JsString,
        owner_id: &JsString,
        node_id: &JsString,
        local_id_counter: &mut f64,
        targets: &mut IndexMap<JsString, Option<Vec<Guid>>>,
    ) -> Option<(SceneNode, Vec<Guid>)> {
        let tid = if node_id.0.is_empty() {
            owner_id.clone()
        } else {
            node_id.clone()
        };
        if !targets.contains_key(&tid) {
            let found = (|| {
                let target = ctx.graph.node(&tid)?;
                if &tid != inst_id && !is_descendant_of(ctx.graph, &tid, inst_id) {
                    return None;
                }
                if ctx.graph.is_in_shown_replaced_layer(&tid) {
                    return None;
                }
                let mut resolved_guids: HashMap<JsString, Option<Guid>> = HashMap::new();
                // Pre-resolve via resolve_instance_guid using a two-step closure is tricky with &mut ctx,
                // so we collect path by resolving IDs with RefCell-like mutability? No, we can resolve via a
                // small helper on `instance_export_address`!
                let path = instance_export_address_mut(
                    ctx,
                    instance,
                    target,
                    local_id_counter,
                    &mut resolved_guids,
                )?;
                Some(path)
            })();
            targets.insert(tid.clone(), found);
        }
        let path = targets.get(&tid).and_then(|o| o.clone())?;
        let target = ctx.graph.node(&tid)?.clone();
        Some((target, path))
    }

    #[allow(clippy::too_many_arguments)]
    fn visit(
        ctx: &mut SceneNodeToKiwiContext<'_>,
        instance: &SceneNode,
        inst_id: &JsString,
        node_id: &JsString,
        local_id_counter: &mut f64,
        targets: &mut IndexMap<JsString, Option<Vec<Guid>>>,
        records: &mut HashMap<JsString, JsObject>,
        result: &mut Vec<JsObject>,
    ) -> Result<(), String> {
        let Some(node) = ctx.graph.node(node_id).cloned() else {
            return Ok(());
        };
        if node_id != inst_id && ctx.graph.shows_replaced_layer(node_id) {
            return Ok(());
        }
        if node.type_.value().copied() == Some(NodeType::Instance) {
            if let Some(ov_state) = node.instance_overrides.value() {
                let mut pairs: Vec<(JsString, JsString, JsValue)> = Vec::new();
                for (f, v) in &ov_state.self_ {
                    pairs.push((JsString::default(), f.clone(), v.clone()));
                }
                for (nid, fields) in &ov_state.descendants {
                    for (f, v) in fields {
                        pairs.push((nid.clone(), f.clone(), v.clone()));
                    }
                }
                for (nid, field, val) in pairs {
                    if let Some((target, path)) = resolve_target(
                        ctx,
                        instance,
                        inst_id,
                        node_id,
                        &nid,
                        local_id_counter,
                        targets,
                    ) && let Some(claim) = override_claim(
                        ctx,
                        instance,
                        &target,
                        &val,
                        &field.to_string(),
                        path,
                        local_id_counter,
                        records,
                    )? {
                        result.push(claim);
                    }
                }
            }
            if node_id != inst_id
                && let Some((_, path)) = resolve_target(
                    ctx,
                    instance,
                    inst_id,
                    node_id,
                    node_id,
                    local_id_counter,
                    targets,
                )
            {
                let assignments =
                    nested_property_assignments(ctx, instance, &node, local_id_counter)?;
                if !assignments.is_empty() {
                    let mut gp = JsObject::new();
                    gp.insert(
                        "guids",
                        JsValue::Array(
                            path.into_iter()
                                .map(|g| JsValue::Object(g.to_js_object()))
                                .collect(),
                        ),
                    );
                    let mut obj = JsObject::new();
                    obj.insert("guidPath", JsValue::Object(gp));
                    obj.insert("componentPropAssignments", JsValue::Array(assignments));
                    result.push(obj);
                }
            }
        }
        if ctx.graph.owns_slot_content(&node, None) {
            return Ok(());
        }
        let child_ids = ctx.graph.get_children(node_id);
        for cid in child_ids {
            visit(
                ctx,
                instance,
                inst_id,
                &cid,
                local_id_counter,
                targets,
                records,
                result,
            )?;
        }
        Ok(())
    }

    visit(
        ctx,
        instance,
        &inst_id,
        &inst_id,
        local_id_counter,
        &mut targets,
        &mut records,
        &mut result,
    )?;
    Ok(result)
}

fn instance_export_address_mut(
    ctx: &mut SceneNodeToKiwiContext<'_>,
    owner: &SceneNode,
    target: &SceneNode,
    local_id_counter: &mut f64,
    _cache: &mut HashMap<JsString, Option<Guid>>,
) -> Option<Vec<Guid>> {
    let ids = std::cell::RefCell::new(Vec::<JsString>::new());
    // First pass: collect the source IDs in order, then resolve each with &mut ctx.
    let _ = instance_export_address(ctx.graph, owner, target, &|id| {
        ids.borrow_mut().push(id.clone());
        Some(Guid {
            session_id: 0.0,
            local_id: 0.0,
        })
    })?;
    let mut out = Vec::new();
    for id in ids.into_inner() {
        out.push(resolve_instance_guid(ctx, &id, local_id_counter)?);
    }
    Some(out)
}
