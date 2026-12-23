//! The S4 and S6 operations of the scene-graph parity drivers (`instanceOps` of
//! `rust/parity/scene-graph/instances.ts`), on the graph's instance, component, slot and
//! variation commands in `rust/shared/scene-graph`. `sg-instances-graph-rs` chains them before the
//! S3 variable operations (`sg-variable-ops`); the pen reader's driver chains both.

use js_json::Json;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::components::{VariantProperty, compare_canvas_position};
use scene_graph::scene::instances::{
    CloneMode, copied_component_layer_id, copy_instance_component_props,
    for_each_instance_override, instance_override_fields,
};
use scene_graph::scene::plugin_data::schema as plugin_schema;
use scene_graph::scene::slots::{
    SlotClaimSnapshot, SlotPropertyPatch, SlotScope, SlotSettingsPatch, is_preferred_component,
    slot_property_id,
};
use scene_graph::scene::variations::{self, VariationSetView};
use scene_graph::types::{
    ComponentPropertyDefinition, Field, JsString, NodeField, NodePatch, SceneNode, Slot,
};
use sg_script::encode::{UNDEFINED, enc_ids, enc_js, enc_num, enc_patch, enc_str, enc_units};
use sg_script::read::{
    field, invalid, node_fields, num, op_list, optional_bool, optional_num, optional_text,
    refuse_clone_into_own_subtree, text, text_list,
};
use sg_script::{Op, Script};

type R<T> = Result<T, String>;

/// `swapOptions(op)`: `options`, an object of optional booleans, with the swap's defaults.
fn swap_options(op: Op<'_>) -> R<(bool, bool)> {
    match field(op, "options") {
        None => Ok((false, true)),
        Some(Json::Obj(given)) => Ok((
            optional_bool(given, "keepName")?.unwrap_or(false),
            optional_bool(given, "restoreOverrides")?.unwrap_or(true),
        )),
        Some(_) => Err(invalid("\"options\" must be an object")),
    }
}

/// `encode(value)` of `core/codec.ts`: JSON text with the marker objects for values JSON cannot
/// hold (`$undefined`, `$num`, `$map`, `$set`, `$bytes`, `$bigint`); a lone surrogate is escaped
/// in the string, as `JSON.stringify` writes it.
fn enc_codec(value: &JsValue, out: &mut Vec<u16>) {
    fn push(out: &mut Vec<u16>, text: &str) {
        out.extend(text.encode_utf16());
    }
    match value {
        JsValue::Undefined => push(out, r#"{"$undefined":true}"#),
        JsValue::Null => push(out, "null"),
        JsValue::Bool(true) => push(out, "true"),
        JsValue::Bool(false) => push(out, "false"),
        JsValue::Number(n) => scene_graph::types::value::enc_num(*n, out),
        JsValue::String(units) => js_json::quote(units, out),
        JsValue::Array(items) => {
            out.push(u16::from(b'['));
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                enc_codec(item, out);
            }
            out.push(u16::from(b']'));
        }
        JsValue::Object(object) => {
            out.push(u16::from(b'{'));
            for (i, (key, item)) in object.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                js_json::quote(key, out);
                out.push(u16::from(b':'));
                enc_codec(item, out);
            }
            out.push(u16::from(b'}'));
        }
        JsValue::Map(entries) => {
            push(out, r#"{"$map":["#);
            for (i, (key, item)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                out.push(u16::from(b'['));
                enc_codec(key, out);
                out.push(u16::from(b','));
                enc_codec(item, out);
                out.push(u16::from(b']'));
            }
            push(out, "]}");
        }
        JsValue::Set(items) => {
            push(out, r#"{"$set":["#);
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                enc_codec(item, out);
            }
            push(out, "]}");
        }
        JsValue::Bytes(bytes) | JsValue::Buffer(bytes) => {
            push(out, r#"{"$bytes":["#);
            for (i, byte) in bytes.iter().enumerate() {
                if i > 0 {
                    out.push(u16::from(b','));
                }
                push(out, &byte.to_string());
            }
            push(out, "]}");
        }
        JsValue::BigInt(text) => {
            push(out, r#"{"$bigint":"#);
            js_json::quote(&text.encode_utf16().collect::<Vec<u16>>(), out);
            push(out, "}");
        }
        // `encode` of a Date reads its own keys, which a Date has none of.
        JsValue::Date(_) => push(out, "{}"),
    }
}

fn undefined() -> R<String> {
    Ok(UNDEFINED.to_owned())
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

fn opt_id(id: Option<&JsString>) -> String {
    id.map_or_else(|| UNDEFINED.to_owned(), enc_js)
}

fn ids(list: Vec<String>) -> Vec<JsString> {
    list.iter().map(|s| JsString::from(s.as_str())).collect()
}

/// `nodeOf(graph, op, key)`: an id the graph holds.
fn node_of(g: &Graph, op: Op<'_>, key: &str) -> R<JsString> {
    let id = text(op, key)?;
    if g.node(&id).is_none() {
        return Err(invalid("no such node"));
    }
    Ok(id)
}

/// `cloneMode(op)`.
fn clone_mode(op: Op<'_>) -> R<CloneMode> {
    match field(op, "mode") {
        None => Ok(CloneMode::Deep),
        Some(Json::Str(s)) if String::from_utf16_lossy(s) == "deep" => Ok(CloneMode::Deep),
        Some(Json::Str(s)) if String::from_utf16_lossy(s) == "fig-import" => {
            Ok(CloneMode::FigImport)
        }
        Some(_) => Err(invalid("\"mode\" must be \"deep\" or \"fig-import\"")),
    }
}

/// `overrideState(op)`: the state checked as the `instanceOverrides` node field.
fn override_state(op: Op<'_>) -> R<scene_graph::types::InstanceOverrideState> {
    let refused = || invalid("\"overrides\" must be an InstanceOverrideState");
    let Some(value) = field(op, "overrides") else {
        return Err(refused());
    };
    let key = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let wrapper = vec![(
        key("fields"),
        Json::Obj(vec![(key("instanceOverrides"), value.clone())]),
    )];
    let patch = node_fields(&wrapper, "fields")?;
    match patch.0.into_iter().next() {
        Some(NodeField::Instanceoverrides(Slot::Value(state))) => Ok(state),
        _ => Err(refused()),
    }
}

/// `scopeList(scope)`: a slot scope as its kind, then the ids it names.
fn scope_list(scope: Option<SlotScope>) -> String {
    let words = |list: Vec<JsString>| enc_ids(&list);
    match scope {
        None => "null".to_owned(),
        Some(SlotScope::Free) => words(vec![JsString::from("free")]),
        Some(SlotScope::Locked { owner }) => words(vec![JsString::from("locked"), owner]),
        Some(SlotScope::Slot {
            frame,
            instance,
            property_id,
        }) => words(vec![JsString::from("slot"), frame, instance, property_id]),
    }
}

/// `objectField(op, key)`: an object field of an op, or `{}` when it is left out.
fn object_field<'a>(op: Op<'a>, key: &str) -> R<Op<'a>> {
    match field(op, key) {
        None => Ok(&[]),
        Some(Json::Obj(given)) => Ok(given),
        Some(_) => Err(invalid(format!("\"{key}\" must be an object"))),
    }
}

/// `slotPatch(op)`: the slot property patch in `patch`, only the fields it gives.
fn slot_patch(op: Op<'_>) -> R<SlotPropertyPatch> {
    let given = object_field(op, "patch")?;
    let mut patch = SlotPropertyPatch {
        name: optional_text(given, "name")?,
        description: optional_text(given, "description")?,
        ..SlotPropertyPatch::default()
    };
    if field(given, "preferredValues").is_some() {
        patch.preferred_values = Some(ids(text_list(given, "preferredValues")?));
    }
    if field(given, "slotSettings").is_some() {
        let settings = object_field(given, "slotSettings")?;
        patch.slot_settings = Some(SlotSettingsPatch {
            allow_preferred_values_only: optional_bool(settings, "allowPreferredValuesOnly")?,
            display_empty_by_default: optional_bool(settings, "displayEmptyByDefault")?,
            stretch_child_on_insert: optional_bool(settings, "stretchChildOnInsert")?,
            min_children: optional_num(settings, "minChildren")?.map(Slot::Value),
            max_children: optional_num(settings, "maxChildren")?.map(Slot::Value),
        });
    }
    Ok(patch)
}

fn nullable_text(text: Option<String>) -> String {
    text.map_or_else(|| "null".to_owned(), |t| enc_str(&t))
}

/// The S4 and S6 operations (`instanceOps`): the encoded result, or `None` for an op they leave
/// to S3 (`sg_variable_ops::variable_ops`) or S1.
pub fn instance_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<R<String>> {
    let result = match name {
        "restoreSlotClaim" => restore_slot_claim(script, g, op),
        _ => match run(g, name, op) {
            Err(e) if e.is_empty() => variation_ops(g, name, op),
            result => result,
        },
    };
    match result {
        Err(e) if e.is_empty() => None,
        result => Some(result),
    }
}

/// `restoreSlotClaim`: snapshots the slot `id` is in, runs the nested `ops`, then puts the
/// snapshot back.
fn restore_slot_claim(script: &mut Script, g: &mut Graph, op: Op<'_>) -> R<String> {
    let SlotScope::Slot {
        frame,
        instance,
        property_id,
    } = g.slot_scope(&text(op, "id")?)
    else {
        script.nested(g, op_list(op)?)?;
        return Ok(bool_text(false));
    };
    let snapshot = g.snapshot_slot_claim(&frame, &instance, &property_id)?;
    script.nested(g, op_list(op)?)?;
    if let Some(snapshot) = &snapshot {
        g.restore_slot_claim(snapshot)?;
    }
    Ok(enc_snapshot(snapshot.as_ref()))
}

/// `encodeSnapshot(snapshot)`: the instance, its assignments and overrides as node fields, its
/// edited fields, then each copy's `componentId` and each nested instance's overrides.
fn enc_snapshot(snapshot: Option<&SlotClaimSnapshot>) -> String {
    let Some(s) = snapshot else {
        return "null".to_owned();
    };
    let fields = NodePatch(vec![
        NodeField::Componentpropertyassignments(Slot::Value(s.assignments.clone())),
        NodeField::Instanceoverrides(Slot::Value(s.overrides.clone())),
    ]);
    let component_ids: Vec<String> = s
        .component_ids
        .iter()
        .map(|(id, component)| {
            let value = match component {
                Field::Value(Some(c)) => enc_js(c),
                Field::Value(None) => "null".to_owned(),
                Field::Absent | Field::Undefined => UNDEFINED.to_owned(),
            };
            format!("[{},{value}]", enc_js(id))
        })
        .collect();
    let nested: Vec<String> = s
        .nested_overrides
        .iter()
        .map(|(id, state)| {
            let fields = NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(
                state.clone(),
            ))]);
            format!("[{},{}]", enc_js(id), enc_patch(&fields))
        })
        .collect();
    format!(
        "{{\"instanceId\":{},\"fields\":{},\"editedFields\":{},\"componentIds\":[{}],\"nestedOverrides\":[{}]}}",
        enc_js(&s.instance_id),
        enc_patch(&fields),
        enc_ids(&s.edited_fields),
        component_ids.join(","),
        nested.join(",")
    )
}

fn run(g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        // Members of SceneGraph
        "createInstance" => {
            let component = text(op, "componentId")?;
            let parent = text(op, "parent")?;
            let overrides = node_fields(op, "overrides")?;
            Ok(g.create_instance(&component, &parent, &overrides)?
                .map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
        }
        "populateInstanceChildren" => {
            let id = text(op, "id")?;
            let component = text(op, "componentId")?;
            g.populate_instance_children(&id, &component, clone_mode(op)?)?;
            undefined()
        }
        "detachInstance" => {
            g.detach_instance(&text(op, "id")?)?;
            undefined()
        }
        "syncInstances" => {
            g.sync_instances(&text(op, "componentId")?)?;
            undefined()
        }
        "syncInstancesTogether" => {
            let ids: Vec<JsString> = text_list(op, "componentIds")?
                .iter()
                .map(|id| JsString(id.encode_utf16().collect()))
                .collect();
            g.sync_instances_together(&ids)?;
            undefined()
        }
        "syncInstance" => {
            g.sync_instance(&text(op, "id")?)?;
            undefined()
        }
        "swapInstanceComponent" => {
            let id = text(op, "id")?;
            let component = text(op, "componentId")?;
            let (keep_name, restore) = swap_options(op)?;
            g.swap_instance_component(&id, &component, keep_name, restore)?;
            undefined()
        }
        "restoreReplacedLayer" => Ok(bool_text(g.restore_replaced_layer(&text(op, "id")?)?)),
        "getMainComponent" => Ok(opt_id(g.get_main_component(&text(op, "id")?).as_ref())),
        "getInstances" => Ok(enc_ids(&g.get_instances(&text(op, "componentId")?))),
        // Helpers that take the graph
        "copyInstanceComponentProps" => {
            let id = node_of(g, op, "id")?;
            let node = g.node(&id).ok_or_else(|| invalid("no such node"))?;
            Ok(enc_patch(&copy_instance_component_props(node)?))
        }
        "takesOwnSize" => {
            let id = node_of(g, op, "id")?;
            Ok(bool_text(g.takes_own_size(&id)))
        }
        "hasInstanceOverride" => {
            let id = text(op, "id")?;
            let field = String::from_utf16_lossy(&text(op, "field")?.0);
            Ok(bool_text(g.has_instance_override_at(&id, &field)?))
        }
        "assignmentOverrideOwner" => Ok(opt_id(
            g.assignment_override_owner(&text(op, "id")?).as_ref(),
        )),
        "takeAssignmentOverrideState" => {
            match g.take_assignment_override_state(&text(op, "id")?)? {
                None => undefined(),
                Some((owner, state)) => {
                    let fields = NodePatch(vec![NodeField::Instanceoverrides(Slot::Value(state))]);
                    Ok(format!(
                        "{{\"ownerId\":{},\"fields\":{}}}",
                        enc_js(&owner),
                        enc_patch(&fields)
                    ))
                }
            }
        }
        "restoreAssignmentOverrideState" => {
            let owner = text(op, "ownerId")?;
            let state = override_state(op)?;
            g.restore_assignment_override_state(&owner, state)?;
            undefined()
        }
        "recordAssignmentOverride" => {
            let id = text(op, "id")?;
            let property = text(op, "propertyId")?;
            let value = text(op, "value")?;
            g.record_assignment_override(&id, &property, &value)?;
            undefined()
        }
        "canCreateInstance" => {
            let component = text(op, "componentId")?;
            Ok(bool_text(
                g.can_create_instance(&component, &text(op, "parent")?),
            ))
        }
        "createsComponentCycle" => {
            let id = text(op, "id")?;
            Ok(bool_text(
                g.creates_component_cycle(&id, &text(op, "parent")?),
            ))
        }
        "cycleSafeParent" => {
            let parent = text(op, "parent")?;
            let list = ids(text_list(op, "ids")?);
            Ok(enc_js(&g.cycle_safe_parent(&parent, &list)))
        }
        "instanceMainComponent" => {
            let id = node_of(g, op, "id")?;
            Ok(opt_id(g.instance_main_component(&id).as_ref()))
        }
        "owningInstance" => {
            let id = node_of(g, op, "id")?;
            Ok(opt_id(g.owning_instance(&id).as_ref()))
        }
        "replacedComponentLayerId" => {
            let id = node_of(g, op, "id")?;
            Ok(opt_id(g.replaced_component_layer_id(&id).as_ref()))
        }
        "isReplacedLayer" => {
            let id = node_of(g, op, "id")?;
            Ok(bool_text(g.is_replaced_layer(&id)))
        }
        "showsReplacedLayer" => {
            let id = node_of(g, op, "id")?;
            Ok(bool_text(g.shows_replaced_layer(&id)))
        }
        "isInShownReplacedLayer" => Ok(bool_text(g.is_in_shown_replaced_layer(&text(op, "id")?))),
        "replacedLayerMatch" => {
            let id = text(op, "id")?;
            let list = ids(text_list(op, "ids")?);
            Ok(opt_id(g.replaced_layer_match(&id, &list).as_ref()))
        }
        "replaceInstanceLayer" => {
            let id = text(op, "id")?;
            let replacement = text(op, "replacement")?;
            Ok(bool_text(g.replace_instance_layer(&id, &replacement)?))
        }
        "walkInstanceSources" => {
            let stop = optional_text(op, "stop")?;
            let id = node_of(g, op, "id")?;
            let strict = optional_bool(op, "strict")?.unwrap_or(false);
            let mut pairs: Vec<String> = Vec::new();
            g.walk_instance_sources(
                &id,
                &mut |source, target| {
                    pairs.push(format!("[{},{}]", enc_js(source), enc_js(target)));
                    stop.as_ref() != Some(source)
                },
                strict,
            )?;
            Ok(format!("[{}]", pairs.join(",")))
        }
        "copiedComponentLayerId" => {
            let instance = node_of(g, op, "instanceId")?;
            let id = node_of(g, op, "id")?;
            let (Some(owner), Some(node)) = (g.node(&instance), g.node(&id)) else {
                return Err(invalid("no such node"));
            };
            let Field::Value(state) = &owner.instance_overrides else {
                let member = if instance == id {
                    "self"
                } else {
                    "descendants"
                };
                return Err(format!(
                    "TypeError: Cannot read properties of undefined (reading '{member}')"
                ));
            };
            Ok(opt_id(
                copied_component_layer_id(state, &instance, node).as_ref(),
            ))
        }
        _ => component_and_slot_ops(g, name, op),
    }
}

/// `id(node)` of a reader that answers a node or null.
fn nullable_id(id: Option<&JsString>) -> String {
    id.map_or_else(|| "null".to_owned(), enc_js)
}

/// The node `key` names, which the graph must hold.
fn node_ref<'g>(g: &'g Graph, op: Op<'_>, key: &str) -> R<&'g SceneNode> {
    let id = node_of(g, op, key)?;
    g.node(&id).ok_or_else(|| invalid("no such node"))
}

/// `slotOf(graph, op)`: the slot definition `propertyId` of `ownerId`, and the `content` layers.
fn slot_of<'g>(
    g: &'g Graph,
    op: Op<'_>,
) -> R<(&'g ComponentPropertyDefinition, Vec<&'g SceneNode>)> {
    let property = text(op, "propertyId")?;
    let owner = node_ref(g, op, "ownerId")?;
    let definition = owner
        .component_property_definitions
        .value()
        .and_then(|list| list.iter().find(|d| d.id == property))
        .ok_or_else(|| invalid("no such definition"))?;
    let content = ids(text_list(op, "content")?)
        .iter()
        .map(|id| g.node(id).ok_or_else(|| invalid("no such node")))
        .collect::<R<Vec<_>>>()?;
    Ok((definition, content))
}

fn component_and_slot_ops(g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        // components/
        "propertyOwner" => Ok(enc_js(&g.property_owner(node_ref(g, op, "id")?))),
        "componentPropertyOwners" => Ok(enc_ids(
            &g.component_property_owners(node_ref(g, op, "id")?),
        )),
        "componentPropertyDefinitions" => {
            let definitions = g.component_property_definitions(node_ref(g, op, "id")?);
            Ok(enc_patch(&NodePatch(vec![
                NodeField::Componentpropertydefinitions(Slot::Value(definitions)),
            ])))
        }
        "resolveComponentPropertyValue" => Ok(nullable_id(
            g.resolve_component_property_value(&text(op, "value")?)?
                .as_ref(),
        )),
        "findComponentPropertyTargets" | "findComponentPropertyTarget" => {
            let id = node_of(g, op, "id")?;
            let property = text(op, "propertyId")?;
            let targets = g.find_component_property_targets(&id, &property)?;
            let shown: Vec<String> = targets
                .iter()
                .map(|t| {
                    format!(
                        "[{},{},{}]",
                        enc_js(&t.node),
                        enc_js(&JsString::from(t.field.as_str())),
                        enc_js(&t.source)
                    )
                })
                .collect();
            if name == "findComponentPropertyTarget" {
                return Ok(format!(
                    "[{}]",
                    shown.first().map_or("null", String::as_str)
                ));
            }
            Ok(format!("[{}]", shown.join(",")))
        }
        "exposableInstances" => Ok(enc_ids(&g.exposable_instances(&text(op, "componentId")?))),
        "exposedInstances" => {
            let id = node_of(g, op, "id")?;
            Ok(enc_ids(&g.exposed_instances(&id)?))
        }
        "instanceExposureIssue" => Ok(g
            .instance_exposure_issue(node_ref(g, op, "id")?)
            .map_or_else(
                || "null".to_owned(),
                |issue| enc_js(&JsString::from(issue.as_str())),
            )),
        "variantSetsAround" => Ok(enc_ids(&g.variant_sets_around(&text(op, "id")?))),
        "variantInstanceFor" => {
            let id = text(op, "id")?;
            let set = text(op, "setId")?;
            Ok(opt_id(g.variant_instance_for(&id, &set).as_ref()))
        }
        "compareCanvasPosition" => {
            let a = node_ref(g, op, "a")?;
            let b = node_ref(g, op, "b")?;
            Ok(enc_num(compare_canvas_position(a, b)))
        }
        "defaultVariant" => {
            let id = node_of(g, op, "id")?;
            Ok(opt_id(g.default_variant(&id).as_ref()))
        }
        "variantDefaultValue" => {
            let set = node_of(g, op, "id")?;
            let property = VariantProperty {
                name: text(op, "name")?,
                default_value: text(op, "defaultValue")?,
                variant_options: match field(op, "variantOptions") {
                    None => None,
                    Some(_) => Some(ids(text_list(op, "variantOptions")?)),
                },
            };
            Ok(enc_js(&g.variant_default_value(&set, &property)))
        }
        "restingVariant" => {
            let id = node_of(g, op, "id")?;
            Ok(opt_id(g.resting_variant(&id).as_ref()))
        }
        "libraryDefinitionsPage" => Ok(enc_js(&g.library_definitions_page()?)),
        // slots/
        "slotPropertyId" => Ok(opt_id(slot_property_id(node_ref(g, op, "id")?).as_ref())),
        "ownsSlotContent" => {
            let node = node_ref(g, op, "id")?;
            let property = optional_text(op, "propertyId")?;
            Ok(bool_text(g.owns_slot_content(node, property.as_ref())))
        }
        "instanceSlotFrames" => Ok(enc_ids(&g.instance_slot_frames(node_ref(g, op, "id")?))),
        "isPreferredComponent" => {
            let component = optional_text(op, "componentId")?;
            let preferred = match field(op, "preferredValues") {
                None => Vec::new(),
                Some(_) => ids(text_list(op, "preferredValues")?),
            };
            let node = component.and_then(|id| g.node(&id));
            Ok(bool_text(is_preferred_component(node, &preferred)))
        }
        "nonPreferredLayers" => {
            let (definition, content) = slot_of(g, op)?;
            Ok(enc_ids(&g.non_preferred_layers(definition, &content)))
        }
        "slotLimitViolations" => {
            let (definition, content) = slot_of(g, op)?;
            let shown: Vec<String> = g
                .slot_limit_violations(definition, &content)
                .iter()
                .map(|v| enc_js(&JsString::from(v.as_str())))
                .collect();
            Ok(format!("[{}]", shown.join(",")))
        }
        "slotOwner" => Ok(opt_id(g.slot_owner(node_ref(g, op, "id")?).as_ref())),
        "canCreateSlot" => Ok(bool_text(g.can_create_slot(node_ref(g, op, "id")?))),
        // Writers
        "applyComponentPropertyValue" => {
            let instance = node_of(g, op, "id")?;
            let property = text(op, "propertyId")?;
            let definition = g
                .node(&instance)
                .map(|node| g.component_property_definitions(node))
                .unwrap_or_default()
                .into_iter()
                .find(|d| d.id == property)
                .ok_or_else(|| invalid("no such definition"))?;
            let value = text(op, "value")?;
            Ok(nullable_id(
                g.apply_component_property_value(&instance, &definition, &value)?
                    .as_ref(),
            ))
        }
        "removeComponentProperty" => {
            let owner = text(op, "id")?;
            let property = text(op, "propertyId")?;
            Ok(bool_text(g.remove_component_property(&owner, &property)?))
        }
        "createSlotProperty" => {
            let frame = text(op, "id")?;
            let property = text(op, "propertyId")?;
            Ok(match g.create_slot_property(&frame, &property)? {
                Some(definition) => {
                    enc_patch(&NodePatch(vec![NodeField::Componentpropertydefinitions(
                        Slot::Value(vec![definition]),
                    )]))
                }
                None => "null".to_owned(),
            })
        }
        "updateSlotProperty" => {
            let owner = text(op, "ownerId")?;
            let property = text(op, "propertyId")?;
            let patch = slot_patch(op)?;
            Ok(bool_text(
                g.update_slot_property(&owner, &property, &patch)?,
            ))
        }
        "recordInstanceOverride" => {
            let node = text(op, "id")?;
            let fields = ids(text_list(op, "fields")?);
            g.record_instance_override(&node, &fields)?;
            undefined()
        }
        "instanceOverrideFields" => {
            let node = node_ref(g, op, "id")?;
            let changes = node_fields(op, "changes")?;
            Ok(enc_ids(&instance_override_fields(node, &changes)))
        }
        "forEachInstanceOverride" => {
            let state = override_state(op)?;
            let mut pairs: Vec<String> = Vec::new();
            for_each_instance_override(&state, |node_id, field, value| {
                let mut out = Vec::new();
                enc_codec(value, &mut out);
                pairs.push(format!(
                    "[{},{},{}]",
                    enc_js(node_id),
                    enc_js(field),
                    String::from_utf16_lossy(&out)
                ));
            });
            Ok(format!("[{}]", pairs.join(",")))
        }
        "canReplaceInstanceLayer" => Ok(bool_text(g.can_replace_instance_layer(&text(op, "id")?))),
        "slotScope" => Ok(scope_list(Some(g.slot_scope(&text(op, "id")?)))),
        "enclosingSlotScope" => Ok(scope_list(g.enclosing_slot_scope(&text(op, "id")?).map(
            |(frame, instance, property_id)| SlotScope::Slot {
                frame,
                instance,
                property_id,
            },
        ))),
        "claimSlotContent" | "resetSlotContent" | "clearSlotContent" => {
            let SlotScope::Slot {
                frame,
                instance,
                property_id,
            } = g.slot_scope(&text(op, "id")?)
            else {
                return Ok(bool_text(false));
            };
            match name {
                "claimSlotContent" => g.claim_slot_content(&frame, &instance, &property_id)?,
                "resetSlotContent" => g.reset_slot_content(&frame, &instance, &property_id)?,
                _ => g.clear_slot_content(&frame, &instance, &property_id)?,
            }
            Ok(bool_text(true))
        }
        "snapshotSlotClaim" => match g.slot_scope(&text(op, "id")?) {
            SlotScope::Slot {
                frame,
                instance,
                property_id,
            } => Ok(enc_snapshot(
                g.snapshot_slot_claim(&frame, &instance, &property_id)?
                    .as_ref(),
            )),
            _ => Ok(bool_text(false)),
        },
        "dropDuplicateSlotContentAssignments" => {
            let parts: Vec<String> = g
                .drop_duplicate_slot_content_assignments()?
                .iter()
                .map(|d| {
                    format!(
                        "{{\"instanceId\":{},\"propertyId\":{},\"frameId\":{}}}",
                        enc_js(&d.instance_id),
                        enc_js(&d.property_id),
                        enc_js(&d.frame_id)
                    )
                })
                .collect();
            Ok(format!("[{}]", parts.join(",")))
        }
        "childPlacementRefusal" => {
            let parent = text(op, "parentId")?;
            let method = String::from_utf16_lossy(&text(op, "method")?.0);
            Ok(nullable_text(g.child_placement_refusal(&parent, &method)))
        }
        "groupPlacementRefusal" => {
            let parent = text(op, "parentId")?;
            let members = ids(text_list(op, "memberIds")?);
            let method = String::from_utf16_lossy(&text(op, "method")?.0);
            Ok(nullable_text(
                g.group_placement_refusal(&parent, &members, &method),
            ))
        }
        "nodeMovementRefusal" => {
            let node = text(op, "id")?;
            let method = String::from_utf16_lossy(&text(op, "method")?.0);
            Ok(nullable_text(g.node_movement_refusal(&node, &method)))
        }
        "assertChildPlacement" => {
            let parent = text(op, "parentId")?;
            let method = String::from_utf16_lossy(&text(op, "method")?.0);
            g.assert_child_placement(&parent, &method)?;
            undefined()
        }
        "assertGroupPlacement" => {
            let parent = text(op, "parentId")?;
            let members = ids(text_list(op, "memberIds")?);
            let method = String::from_utf16_lossy(&text(op, "method")?.0);
            g.assert_group_placement(&parent, &members, &method)?;
            undefined()
        }
        "assertNodeMovable" => {
            let node = text(op, "id")?;
            let method = String::from_utf16_lossy(&text(op, "method")?.0);
            g.assert_node_movable(&node, &method)?;
            undefined()
        }
        _ => Err(String::new()),
    }
}

/// `viewList(view)` (instances/variations.ts): `[section, set as JSON text, original, versions]`.
fn view_list(view: Option<&VariationSetView>) -> String {
    let Some(view) = view else {
        return "null".to_owned();
    };
    format!(
        "[{},{},{},{}]",
        enc_js(&view.section),
        enc_units(&plugin_schema::stringify(&view.set)),
        nullable_id(view.original.as_ref()),
        enc_ids(&view.versions)
    )
}

/// `setOf(graph, op)`: the set holding `setOf`, which the op must name.
fn set_of(g: &Graph, op: Op<'_>) -> R<VariationSetView> {
    g.variation_set_of(&text(op, "setOf")?)?
        .ok_or_else(|| invalid("no such set"))
}

fn plugin_data_patch(entries: Vec<scene_graph::types::PluginDataEntry>) -> String {
    enc_patch(&NodePatch(vec![NodeField::Plugindata(Slot::Value(
        entries,
    ))]))
}

/// The S6 operations (`instances/variations.ts`); `Err("")` for any other name.
fn variation_ops(g: &mut Graph, name: &str, op: Op<'_>) -> R<String> {
    match name {
        "copyVersion" => {
            let source = text(op, "sourceId")?;
            let parent = text(op, "parent")?;
            let overrides = node_fields(op, "overrides")?;
            refuse_clone_into_own_subtree(g, &source, &parent)?;
            Ok(nullable_id(
                g.copy_version(&source, &parent, &overrides)?.as_ref(),
            ))
        }
        "matchLayers" => {
            let original = text(op, "originalId")?;
            let version = text(op, "versionId")?;
            let pairs: Vec<String> = g
                .match_layers(&original, &version)
                .iter()
                .map(|(v, o)| format!("[{},{}]", enc_js(v), enc_js(o)))
                .collect();
            Ok(format!("[{}]", pairs.join(",")))
        }
        "standsIn" => {
            let version = node_ref(g, op, "id")?;
            let original = node_ref(g, op, "originalId")?;
            Ok(bool_text(variations::stands_in(version, original)))
        }
        "readVariationSet" => Ok(variations::read_variation_set(node_ref(g, op, "id")?)
            .map_or_else(
                || "null".to_owned(),
                |set| enc_units(&plugin_schema::stringify(&set)),
            )),
        "withVariationSet" => {
            let original = optional_text(op, "originalId")?;
            let fingerprint = optional_text(op, "originalFingerprint")?;
            let node = node_ref(g, op, "id")?;
            let set = original.map(|id| {
                let mut set = JsObject::new();
                set.insert("version", JsValue::Number(1.0));
                set.insert("originalId", JsValue::String(id.0));
                if let Some(f) = fingerprint {
                    set.insert("originalFingerprint", JsValue::String(f.0));
                }
                JsValue::Object(set)
            });
            Ok(plugin_data_patch(variations::with_variation_set(
                node,
                set.as_ref(),
            )?))
        }
        "withStandIn" => {
            let node = node_ref(g, op, "id")?;
            let main = optional_text(op, "mainId")?;
            Ok(plugin_data_patch(variations::with_stand_in(
                node,
                main.as_ref(),
            )?))
        }
        "variationSetOf" => Ok(view_list(g.variation_set_of(&text(op, "id")?)?.as_ref())),
        "versionOf" => {
            let view = set_of(g, op)?;
            Ok(nullable_id(g.version_of(&view, &text(op, "id")?)?.as_ref()))
        }
        "variationSetsOnPage" => {
            let views = g.variation_sets_on_page(&text(op, "pageId")?);
            let shown: Vec<String> = views.iter().map(|v| view_list(Some(v))).collect();
            Ok(format!("[{}]", shown.join(",")))
        }
        "variationSetForOriginal" => Ok(view_list(
            g.variation_set_for_original(&text(op, "originalId")?)
                .as_ref(),
        )),
        "variationFingerprint" => Ok(enc_str(&g.variation_fingerprint(&text(op, "id")?)?)),
        "originalChangedSince" => {
            let view = set_of(g, op)?;
            Ok(bool_text(g.original_changed_since(&view)?))
        }
        "variationPickProblem" => {
            let view = set_of(g, op)?;
            let problem = g.variation_pick_problem(&view, &text(op, "versionId")?);
            Ok(problem.map_or_else(|| "null".to_owned(), |p| enc_str(p.as_str())))
        }
        "variationToPick" => {
            let (view, version, problem) = g.variation_to_pick(&text(op, "id")?)?;
            Ok(format!(
                "[{},{},{}]",
                enc_js(&view.section),
                enc_js(&version),
                problem.map_or_else(|| "null".to_owned(), |p| enc_str(p.as_str()))
            ))
        }
        "applyVariation" => Ok(enc_js(&g.apply_variation(&text(op, "id")?)?)),
        "discardVariations" => Ok(nullable_id(
            g.discard_variations(&text(op, "id")?)?.as_ref(),
        )),
        // scaling/ on layers inside instances
        "rescaleNodeTree" => {
            let root = text(op, "rootId")?;
            let scale = num(op, "scale")?;
            g.rescale_node_tree(&root, scale)?;
            undefined()
        }
        "rescaleNodeTreeChanges" => {
            let id = node_of(g, op, "id")?;
            let scale = num(op, "scale")?;
            let changes = g.rescale_node_tree_changes(&g.rescale_subtree(&id), &id, scale)?;
            let parts: Vec<String> = changes
                .iter()
                .map(|(id, fields)| format!("[{},{}]", enc_js(id), enc_patch(fields)))
                .collect();
            Ok(format!("[{}]", parts.join(",")))
        }
        _ => Err(String::new()),
    }
}
