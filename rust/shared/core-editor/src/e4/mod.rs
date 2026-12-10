//! Slice E4 of the Core engine (`MAP.md` row 2.1): the component actions of the editor
//! (components, instances, slots, variants, variations, statuses, play) and the parity driver's
//! operations for them (`rust/parity/core-engine/e4.ts`).

mod authoring;
mod behaviour_complete;
mod behaviours;
mod components;
mod figma;
mod key_order;
mod overrides;
mod play;
mod properties;
mod property_authoring;
mod push;
mod record;
mod slots;
mod statuses;
mod swap;
mod sync;
mod variants;
mod variations;

use std::rc::Rc;

use js_json::Json;
use scene_graph::scene::Graph;
use scene_graph::scene::slots::{SlotPropertyPatch, SlotSettingsPatch};
use scene_graph::types::JsString;
use sg_script::encode::enc_ids;
use sg_script::encode::{UNDEFINED, enc_js};
use sg_script::read::{field, invalid, optional_bool, optional_num, optional_text, text};
use sg_script::{Op, Script};

use crate::driver::with_editor;
use crate::{Editor, R};

/// The check of the editor's recorder that feeds the open edits (`recordSceneMutations`).
pub(crate) use record::note_event;
pub use record::{Change, Side, SubtreeStep};

/// What an undo step of this slice does.
#[derive(Clone, Debug)]
pub enum Act {
    /// A recorded edit's document change, put back to one side.
    Change(Rc<Change>, Side),
    /// A slot edit's subtrees, replaced by the after (`true`) or before (`false`) copies.
    Subtrees(Rc<SubtreeStep>, bool),
    /// Redo of an instance creation: its layers back under `parent`, selected.
    Recreate {
        id: JsString,
        parent: JsString,
        subtree: Rc<record::Subtree>,
    },
    /// Undo of an instance creation: the layer deleted, the selection restored.
    Remove { id: JsString, select: Vec<JsString> },
    /// `graph.detachInstance(id)`.
    Detach(JsString),
    /// The undo of a detach.
    Reattach(Rc<Detached>),
    /// A slot definition edit's property fields, put back.
    Fields(Rc<Vec<slots::PropertyFields>>),
    /// Statuses written to their layers.
    Statuses(Rc<statuses::Statuses>),
    /// An instance's component property edit, forward or back.
    Assign(Rc<properties::Assign>),
    /// An add-variant style edit: layers restored or deleted, fields written, selection set.
    VariantEdit(Rc<variants::VariantEdit>),
    /// A component set's definitions and variants put to one state.
    Variants(Rc<variants::VariantSnapshot>),
    /// A bound visibility edit's instance state, forward or back.
    Bound(Rc<authoring::BoundState>),
    /// A layer's plugin data written.
    PluginData(JsString, Rc<Vec<scene_graph::types::PluginDataEntry>>),
    /// The document's status workflow written, or removed.
    Workflow(Rc<Option<js_value::JsValue>>),
}

/// What undoing a detach puts back (instances.ts:117).
#[derive(Debug)]
pub struct Detached {
    pub id: JsString,
    pub component_id: Option<JsString>,
    pub overrides: scene_graph::types::InstanceOverrideState,
    pub nested: Vec<(JsString, scene_graph::types::InstanceOverrideState)>,
}

/// The slice's state on the editor.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// Property ids minted so far (`createComponentPropertyId`'s deterministic stand-in).
    pub minted: u64,
    /// Layers the component sync still has to look at.
    pub pending: Vec<JsString>,
    /// Whether the next batch of graph events came from a sync's own writes, which are results,
    /// not edits, so they schedule nothing.
    pub skip_drain: bool,
}

impl Editor {
    pub(crate) fn run_e4_act(&mut self, g: &mut Graph, act: &Act) -> R<()> {
        match act {
            Act::Change(change, side) => self.run_change(g, change, *side),
            Act::Subtrees(step, redo) => self.apply_subtrees(g, step, *redo),
            Act::Recreate {
                id,
                parent,
                subtree,
            } => self.recreate(g, id, parent, subtree),
            Act::Remove { id, select } => self.remove_and_select(g, id, select),
            Act::Detach(id) => {
                g.detach_instance(id)?;
                self.request_render();
                Ok(())
            }
            Act::Reattach(previous) => self.reattach(g, previous),
            Act::Fields(fields) => self.apply_property_fields(g, fields),
            Act::Statuses(values) => self.write_statuses(g, values),
            Act::Workflow(value) => self.write_workflow(g, value),
            Act::Assign(assign) => self.run_assign(g, assign),
            Act::VariantEdit(edit) => self.apply_variant_edit(g, edit),
            Act::Variants(snapshot) => self.restore_variants(g, snapshot),
            Act::Bound(state) => self.apply_bound_state(g, state),
            Act::PluginData(id, entries) => self.write_plugin_data(g, id, entries),
        }
    }
}

/// The slice's driver operations (`e4Ops`).
pub fn e4_ops(script: &mut Script, g: &mut Graph, name: &str, op: Op<'_>) -> Option<R<String>> {
    match name {
        "editorCreateComponent" => Some(with_editor(script, |e| {
            e.guard("createComponentFromSelection")?;
            e.create_component_from_selection(g)?;
            Ok(UNDEFINED.to_owned())
        })),
        "editorCreateComponentSet" => Some(with_editor(script, |e| {
            e.guard("createComponentSetFromComponents")?;
            e.create_component_set_from_components(g)?;
            Ok(UNDEFINED.to_owned())
        })),
        "editorCanCombineAsVariants" => Some((|| {
            let ids = text_list(op, "ids")?;
            let nodes = nodes_of(g, &ids)?;
            with_editor(script, |e| {
                e.guard("canCombineComponentsAsVariants")?;
                Ok(bool_text(e.can_combine_as_variants(g, &nodes)))
            })
        })()),
        "editorCreateInstance" => Some((|| {
            let component_id = text(op, "componentId")?;
            let x = optional_num(op, "x")?;
            let y = optional_num(op, "y")?;
            let parent_id = optional_text(op, "parentId")?;
            with_editor(script, |e| {
                e.guard("createInstanceFromComponent")?;
                let id = e.create_instance_from_component(g, &component_id, x, y, parent_id)?;
                Ok(id.map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorDetachInstance" => Some(with_editor(script, |e| {
            e.guard("detachInstance")?;
            e.detach_selected_instance(g)?;
            Ok(UNDEFINED.to_owned())
        })),
        "editorInstanceHasOverrides" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("instanceHasOverrides")?;
                Ok(bool_text(e.instance_has_overrides(g, &id)))
            })
        })()),
        "editorCanPushInstanceOverrides" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("canPushInstanceOverrides")?;
                Ok(bool_text(e.can_push_instance_overrides(g, &id)))
            })
        })()),
        "editorPushInstanceOverrides" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("pushInstanceOverrides")?;
                Ok(bool_text(e.push_instance_overrides(g, &id)?))
            })
        })()),
        "editorSwapInstance" => Some((|| {
            let instance = text(op, "instanceId")?;
            let component = text(op, "componentId")?;
            with_editor(script, |e| {
                e.guard("swapInstance")?;
                Ok(bool_text(e.swap_instance(g, &instance, &component)?))
            })
        })()),
        "editorReplaceableInstanceLayers" => Some((|| {
            let ids = text_list(op, "ids")?;
            with_editor(script, |e| {
                e.guard("replaceableInstanceLayers")?;
                Ok(sg_script::encode::enc_ids(
                    &e.replaceable_instance_layers(g, &ids),
                ))
            })
        })()),
        "editorReplaceInstanceLayersWith" => Some((|| {
            let targets = text_list(op, "targetIds")?;
            let layers = text_list(op, "layerIds")?;
            with_editor(script, |e| {
                e.guard("replaceInstanceLayersWith")?;
                Ok(sg_script::encode::enc_ids(
                    &e.replace_instance_layers_with(g, &targets, &layers)?,
                ))
            })
        })()),
        "editorRestoreReplacedInstanceLayer" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("restoreReplacedInstanceLayer")?;
                Ok(bool_text(e.restore_replaced_instance_layer(g, &id)?))
            })
        })()),
        "editorCanConvertToFrame" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("canConvertToFrame")?;
                Ok(bool_text(e.can_convert_to_frame(g, &id)))
            })
        })()),
        "editorComponentInstanceCount" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("componentInstanceCount")?;
                Ok(e.component_instance_count(g, &id).to_string())
            })
        })()),
        "editorRequestComponentToFrame" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("requestComponentToFrame")?;
                // `component:to-frame-requested` is not among the events the log reports.
                let _ = e.can_convert_to_frame(g, &id);
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorConvertComponentToFrame" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("convertComponentToFrame")?;
                Ok(bool_text(e.convert_component_to_frame(g, &id)?))
            })
        })()),
        "editorStatusWorkflow" => Some(with_editor(script, |e| {
            e.guard("statusWorkflow")?;
            Ok(statuses::enc(&e.status_workflow(g)))
        })),
        "editorGetShownStatus" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("getShownStatus")?;
                Ok(e.get_shown_status(g, &id)
                    .map_or_else(|| "null".to_owned(), |s| statuses::enc(&s)))
            })
        })()),
        "editorSetStatus" => Some((|| {
            let ids = text_list(op, "ids")?;
            let state = optional_text(op, "stateId")?;
            with_editor(script, |e| {
                e.guard("setStatus")?;
                Ok(e.set_status(g, &ids, state.as_ref())?.to_string())
            })
        })()),
        "editorSetStatusWorkflow" => Some((|| {
            let workflow = match field(op, "workflow") {
                Some(json @ Json::Obj(_)) => scene_graph::scene::plugin_data::schema::plain(json),
                _ => return Err(invalid("\"workflow\" must be an object")),
            };
            let moves = match field(op, "moves") {
                None | Some(Json::Null) => Vec::new(),
                Some(Json::Obj(entries)) => entries
                    .iter()
                    .map(|(key, value)| match value {
                        Json::Null => Ok((JsString(key.clone()), None)),
                        Json::Str(units) => {
                            Ok((JsString(key.clone()), Some(JsString(units.clone()))))
                        }
                        _ => Err(invalid("\"moves\" must map to strings or null")),
                    })
                    .collect::<R<Vec<_>>>()?,
                Some(_) => return Err(invalid("\"moves\" must be an object")),
            };
            with_editor(script, |e| {
                e.guard("setStatusWorkflow")?;
                e.set_status_workflow(g, workflow, &moves)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorSetBehaviour" => Some((|| {
            let owner = text(op, "ownerId")?;
            let behaviour = match field(op, "behaviour") {
                None | Some(Json::Null) => None,
                Some(json @ Json::Obj(_)) => {
                    Some(scene_graph::scene::plugin_data::schema::plain(json))
                }
                Some(_) => return Err(invalid("\"behaviour\" must be an object")),
            };
            with_editor(script, |e| {
                e.guard("setBehaviour")?;
                e.set_behaviour(g, &owner, behaviour)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "flushComponentSync" => Some(with_editor(script, |e| {
            e.guard("flushComponentSync")?;
            e.flush_component_sync(g)?;
            Ok(UNDEFINED.to_owned())
        })),
        "playIslandRoots" => Some((|| {
            let page = text(op, "pageId")?;
            Ok(sg_script::encode::enc_ids(&play::play_island_roots(
                g, &page,
            )))
        })()),
        "editorAddPropertyDefinition" => Some((|| {
            let set = text(op, "setId")?;
            let name = text(op, "name")?;
            use scene_graph::types::ComponentPropertyType as Kind;
            let type_ = match optional_text(op, "type")?.map(|t| String::from_utf16_lossy(&t.0)) {
                None => Kind::Variant,
                Some(t) => match t.as_str() {
                    "VARIANT" => Kind::Variant,
                    "TEXT" => Kind::Text,
                    "BOOLEAN" => Kind::Boolean,
                    "INSTANCE_SWAP" => Kind::InstanceSwap,
                    "SLOT" => Kind::Slot,
                    _ => return Err(invalid("\"type\" is not a property type")),
                },
            };
            let default_value = optional_text(op, "defaultValue")?.unwrap_or_default();
            with_editor(script, |e| {
                e.guard("addPropertyDefinition")?;
                Ok(
                    e.add_property_definition(g, &set, &name, type_, &default_value)?
                        .map_or_else(|| UNDEFINED.to_owned(), |id| enc_js(&id)),
                )
            })
        })()),
        "editorRemovePropertyDefinition" => Some((|| {
            let set = text(op, "setId")?;
            let property = text(op, "propertyId")?;
            with_editor(script, |e| {
                e.guard("removePropertyDefinition")?;
                Ok(bool_text(e.remove_property_definition(g, &set, &property)?))
            })
        })()),
        "editorRenamePropertyDefinition" => Some((|| {
            let set = text(op, "setId")?;
            let property = text(op, "propertyId")?;
            let name = text(op, "newName")?;
            with_editor(script, |e| {
                e.guard("renamePropertyDefinition")?;
                Ok(bool_text(
                    e.rename_property_definition(g, &set, &property, &name)?,
                ))
            })
        })()),
        "editorReorderPropertyDefinitions" => Some((|| {
            let set = text(op, "setId")?;
            let ids = text_list(op, "propertyIds")?;
            with_editor(script, |e| {
                e.guard("reorderPropertyDefinitions")?;
                Ok(bool_text(e.reorder_property_definitions(g, &set, &ids)?))
            })
        })()),
        "editorRenameVariantValue" => Some((|| {
            let set = text(op, "setId")?;
            let property = text(op, "propertyId")?;
            let previous = text(op, "previousValue")?;
            let value = text(op, "newValue")?;
            with_editor(script, |e| {
                e.guard("renameVariantValue")?;
                Ok(bool_text(e.rename_variant_value(
                    g, &set, &property, &previous, &value,
                )?))
            })
        })()),
        "editorReorderVariantValues" => Some((|| {
            let set = text(op, "setId")?;
            let property = text(op, "propertyId")?;
            let values = text_list(op, "values")?;
            with_editor(script, |e| {
                e.guard("reorderVariantValues")?;
                Ok(bool_text(
                    e.reorder_variant_values(g, &set, &property, &values)?,
                ))
            })
        })()),
        "editorSetVariantPropertyValue" => Some((|| {
            let variant = text(op, "variantId")?;
            let property = text(op, "propertyId")?;
            let value = text(op, "value")?;
            with_editor(script, |e| {
                e.guard("setVariantPropertyValue")?;
                e.set_variant_property_value(g, &variant, &property, &value)
            })
        })()),
        "editorAddVariantValue" => Some((|| {
            let set = text(op, "setId")?;
            let property = text(op, "propertyId")?;
            let value = text(op, "value")?;
            with_editor(script, |e| {
                e.guard("addVariantValue")?;
                Ok(bool_text(e.add_variant_value(g, &set, &property, &value)?))
            })
        })()),
        "editorRemoveVariantValue" => Some((|| {
            let set = text(op, "setId")?;
            let property = text(op, "propertyId")?;
            let value = text(op, "value")?;
            let replacement = optional_text(op, "replacement")?;
            with_editor(script, |e| {
                e.guard("removeVariantValue")?;
                e.remove_variant_value(g, &set, &property, &value, replacement.as_ref())
            })
        })()),
        "editorSwitchInstanceVariant" => Some((|| {
            let instance = text(op, "instanceId")?;
            let property = text(op, "propertyName")?;
            let value = text(op, "newValue")?;
            with_editor(script, |e| {
                e.guard("switchInstanceVariant")?;
                e.switch_instance_variant(g, &instance, &property, &value)
            })
        })()),
        "editorGetVariantOptions" => Some((|| {
            let set = text(op, "setId")?;
            let property = text(op, "propertyId")?;
            with_editor(script, |e| {
                e.guard("getVariantOptions")?;
                Ok(sg_script::encode::enc_ids(
                    &e.get_variant_options(g, &set, &property),
                ))
            })
        })()),
        "editorAddVariant" => Some((|| {
            let node = text(op, "nodeId")?;
            with_editor(script, |e| {
                e.guard("addVariant")?;
                Ok(e.add_variant(g, &node)?
                    .map_or_else(|| UNDEFINED.to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorDuplicateVariant" => Some((|| {
            let node = text(op, "variantId")?;
            with_editor(script, |e| {
                e.guard("duplicateVariant")?;
                Ok(e.duplicate_variant(g, &node)?
                    .map_or_else(|| UNDEFINED.to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorRemoveVariant" => Some((|| {
            let node = text(op, "variantId")?;
            with_editor(script, |e| {
                e.guard("removeVariant")?;
                Ok(bool_text(e.remove_variant(g, &node)?))
            })
        })()),
        "editorSetInstanceComponentProperty" => Some((|| {
            let instance = text(op, "instanceId")?;
            let property = text(op, "propertyId")?;
            let value = text(op, "value")?;
            with_editor(script, |e| {
                e.guard("setInstanceComponentProperty")?;
                e.set_instance_component_property(g, &instance, &property, &value)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorGetInstanceComponentPropertyValue" => Some((|| {
            let instance = text(op, "instanceId")?;
            let property = text(op, "propertyId")?;
            with_editor(script, |e| {
                e.guard("getInstanceComponentPropertyValue")?;
                Ok(
                    e.instance_component_property_value(g, &instance, &property)?
                        .map_or_else(|| UNDEFINED.to_owned(), |v| enc_js(&v)),
                )
            })
        })()),
        "editorGetVariationSet" => Some((|| {
            let id = text(op, "nodeId")?;
            with_editor(script, |e| {
                e.guard("getVariationSet")?;
                e.get_variation_set(g, &id)
            })
        })()),
        "editorIsVariationOriginalChanged" => Some((|| {
            let id = text(op, "nodeId")?;
            with_editor(script, |e| {
                e.guard("isVariationOriginalChanged")?;
                Ok(bool_text(e.is_variation_original_changed(g, &id)?))
            })
        })()),
        "editorCanCreateVariations" => Some((|| {
            let id = text(op, "nodeId")?;
            with_editor(script, |e| {
                e.guard("canCreateVariations")?;
                Ok(bool_text(e.can_create_variations(g, &id)?))
            })
        })()),
        "editorCreateVariations" => Some((|| {
            let id = text(op, "nodeId")?;
            let count = optional_num(op, "count")?.unwrap_or(f64::NAN);
            let labels = text_list(op, "labels")?;
            with_editor(script, |e| {
                e.guard("createVariations")?;
                Ok(variations::created_text(
                    &e.create_variations_of(g, &id, count, &labels)?,
                ))
            })
        })()),
        "editorDuplicateAsVariation" => Some((|| {
            let id = text(op, "nodeId")?;
            with_editor(script, |e| {
                e.guard("duplicateAsVariation")?;
                Ok(variations::created_text(&e.duplicate_as_variation(g, &id)?))
            })
        })()),
        "editorPickVariation" => Some((|| {
            let id = text(op, "versionId")?;
            with_editor(script, |e| {
                e.guard("pickVariation")?;
                Ok(enc_js(&e.pick_variation(g, &id)?))
            })
        })()),
        "editorDiscardVariations" => Some((|| {
            let id = text(op, "nodeId")?;
            with_editor(script, |e| {
                e.guard("discardVariations")?;
                Ok(e.discard_variations(g, &id)?
                    .map_or_else(|| "null".to_owned(), |v| enc_js(&v)))
            })
        })()),
        "editorGetComponentPropertyAuthoring" => Some((|| {
            let id = text(op, "nodeId")?;
            with_editor(script, |e| {
                e.guard("getComponentPropertyAuthoring")?;
                e.get_component_property_authoring(g, &id)
            })
        })()),
        "editorGetComponentPropertyBindings" => Some((|| {
            let owner = text(op, "ownerId")?;
            let property = text(op, "propertyId")?;
            with_editor(script, |e| {
                e.guard("getComponentPropertyBindings")?;
                Ok(e.get_component_property_bindings(g, &owner, &property))
            })
        })()),
        "editorGetExposableInstances" => Some((|| {
            let id = text(op, "componentId")?;
            with_editor(script, |e| {
                e.guard("getExposableInstances")?;
                Ok(enc_ids(&e.get_exposable_instances(g, &id)))
            })
        })()),
        "editorCreateComponentProperty" => Some((|| {
            let owner = text(op, "ownerId")?;
            let name = text(op, "name")?;
            let type_ = property_type(&text(op, "type")?)?;
            let default_value = text(op, "defaultValue")?;
            with_editor(script, |e| {
                e.guard("createComponentProperty")?;
                Ok(
                    e.create_component_property(g, &owner, &name, type_, &default_value)?
                        .map_or_else(|| "null".to_owned(), |id| enc_js(&id)),
                )
            })
        })()),
        "editorExposeComponentProperty" => Some((|| {
            let id = text(op, "nodeId")?;
            let field = reference_field(&text(op, "field")?)?;
            let name = text(op, "name")?;
            with_editor(script, |e| {
                e.guard("exposeComponentProperty")?;
                Ok(e.expose_component_property(g, &id, field, &name)?
                    .map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorBindComponentProperty" => Some((|| {
            let id = text(op, "nodeId")?;
            let field = reference_field(&text(op, "field")?)?;
            let property = optional_text(op, "propertyId")?;
            with_editor(script, |e| {
                e.guard("bindComponentProperty")?;
                Ok(bool_text(e.bind_component_property(
                    g,
                    &id,
                    field,
                    property.as_ref(),
                )?))
            })
        })()),
        "editorRenameComponentProperty" => Some((|| {
            let owner = text(op, "ownerId")?;
            let property = text(op, "propertyId")?;
            let name = text(op, "name")?;
            with_editor(script, |e| {
                e.guard("renameComponentProperty")?;
                Ok(bool_text(
                    e.rename_component_property(g, &owner, &property, &name)?,
                ))
            })
        })()),
        "editorSetComponentPropertyDefault" => Some((|| {
            let owner = text(op, "ownerId")?;
            let property = text(op, "propertyId")?;
            let value = text(op, "value")?;
            with_editor(script, |e| {
                e.guard("setComponentPropertyDefault")?;
                Ok(bool_text(e.set_component_property_default(
                    g, &owner, &property, &value,
                )?))
            })
        })()),
        "editorDeleteComponentProperty" => Some((|| {
            let owner = text(op, "ownerId")?;
            let property = text(op, "propertyId")?;
            with_editor(script, |e| {
                e.guard("deleteComponentProperty")?;
                Ok(bool_text(
                    e.delete_component_property(g, &owner, &property)?,
                ))
            })
        })()),
        "editorMoveComponentProperty" => Some((|| {
            let owner = text(op, "ownerId")?;
            let property = text(op, "propertyId")?;
            let index = optional_num(op, "index")?.unwrap_or(f64::NAN);
            with_editor(script, |e| {
                e.guard("moveComponentProperty")?;
                Ok(bool_text(
                    e.move_component_property(g, &owner, &property, index)?,
                ))
            })
        })()),
        "editorSetInstanceExposed" => Some((|| {
            let id = text(op, "nodeId")?;
            let exposed = optional_bool(op, "exposed")?.unwrap_or(false);
            with_editor(script, |e| {
                e.guard("setInstanceExposed")?;
                Ok(bool_text(e.set_instance_exposed(g, &id, exposed)?))
            })
        })()),
        "editorAddBehaviourText" => Some((|| {
            let owner = text(op, "ownerId")?;
            let value = text(op, "valueId")?;
            let name = text(op, "name")?;
            with_editor(script, |e| {
                e.guard("addBehaviourText")?;
                Ok(e.add_behaviour_text(g, &owner, &value, &name)?
                    .map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorAddBehaviourVariant" => Some((|| {
            let owner = text(op, "ownerId")?;
            let value = text(op, "valueId")?;
            let name = text(op, "name")?;
            with_editor(script, |e| {
                e.guard("addBehaviourVariant")?;
                Ok(e.add_behaviour_variant(g, &owner, &value, &name)?
                    .map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorAddBehaviourPart" => Some((|| {
            let owner = text(op, "ownerId")?;
            let part = text(op, "partId")?;
            let name = text(op, "name")?;
            with_editor(script, |e| {
                e.guard("addBehaviourPart")?;
                Ok(e.add_behaviour_part(g, &owner, &part, &name)?
                    .map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorAddBehaviourStates" => Some((|| {
            let owner = text(op, "ownerId")?;
            with_editor(script, |e| {
                e.guard("addBehaviourStates")?;
                Ok(e.add_behaviour_states(g, &owner)?
                    .map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorLayerHasOverrides" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("layerHasOverrides")?;
                Ok(bool_text(e.layer_has_overrides(g, &id)))
            })
        })()),
        "editorCanOverrideFields" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("canOverrideFields")?;
                Ok(bool_text(e.can_override_fields(g, &id)))
            })
        })()),
        "editorOverriddenFields" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("overriddenFields")?;
                Ok(sg_script::encode::enc_ids(&e.overridden_fields(g, &id)))
            })
        })()),
        "editorResetInstanceOverrides" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("resetInstanceOverrides")?;
                e.reset_instance_overrides(g, &id)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorResetLayerOverrides" => Some((|| {
            let id = text(op, "id")?;
            with_editor(script, |e| {
                e.guard("resetLayerOverrides")?;
                e.reset_layer_overrides(g, &id, None)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorResetLayerOverrideFields" => Some((|| {
            let id = text(op, "id")?;
            let fields: Vec<String> = text_list(op, "fields")?
                .iter()
                .map(|f| String::from_utf16_lossy(&f.0))
                .collect();
            with_editor(script, |e| {
                e.guard("resetLayerOverrideFields")?;
                e.reset_layer_overrides(g, &id, Some(&fields))?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorResetSlot" => Some((|| {
            let frame_id = text(op, "frameId")?;
            with_editor(script, |e| {
                e.guard("resetSlot")?;
                e.reset_slot(g, &frame_id)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorClearSlot" => Some((|| {
            let frame_id = text(op, "frameId")?;
            with_editor(script, |e| {
                e.guard("clearSlot")?;
                e.clear_slot(g, &frame_id)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorAddInstanceToSlot" => Some((|| {
            let frame_id = text(op, "frameId")?;
            let component_id = text(op, "componentId")?;
            with_editor(script, |e| {
                e.guard("addInstanceToSlot")?;
                let id = e.add_instance_to_slot(g, &frame_id, &component_id)?;
                Ok(id.map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorCreateSlot" => Some(with_editor(script, |e| {
            e.guard("createSlot")?;
            let id = e.create_slot(g)?;
            Ok(id.map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
        })),
        "editorConvertToSlot" => Some((|| {
            let frame_id = text(op, "frameId")?;
            with_editor(script, |e| {
                e.guard("convertToSlot")?;
                let id = e.convert_to_slot(g, &frame_id)?;
                Ok(id.map_or_else(|| "null".to_owned(), |id| enc_js(&id)))
            })
        })()),
        "editorUpdateSlot" => Some((|| {
            let owner_id = text(op, "ownerId")?;
            let property_id = text(op, "propertyId")?;
            let change = slot_patch(op)?;
            with_editor(script, |e| {
                e.guard("updateSlot")?;
                e.update_slot(g, &owner_id, &property_id, &change)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        "editorRemoveSlot" => Some((|| {
            let owner_id = text(op, "ownerId")?;
            let property_id = text(op, "propertyId")?;
            with_editor(script, |e| {
                e.guard("removeSlot")?;
                e.remove_slot(g, &owner_id, &property_id)?;
                Ok(UNDEFINED.to_owned())
            })
        })()),
        _ => None,
    }
}

/// `slotPatch`: the slot property patch in `patch`, an object that must be there.
fn slot_patch(op: Op<'_>) -> R<SlotPropertyPatch> {
    let Some(Json::Obj(given)) = field(op, "patch") else {
        return Err(invalid("\"patch\" must be an object"));
    };
    let mut change = SlotPropertyPatch {
        name: optional_text(given, "name")?,
        description: optional_text(given, "description")?,
        ..SlotPropertyPatch::default()
    };
    if field(given, "preferredValues").is_some() {
        change.preferred_values = Some(text_list(given, "preferredValues")?);
    }
    if field(given, "slotSettings").is_some() {
        let Some(Json::Obj(settings)) = field(given, "slotSettings") else {
            return Err(invalid("\"slotSettings\" must be an object"));
        };
        change.slot_settings = Some(SlotSettingsPatch {
            allow_preferred_values_only: optional_bool(settings, "allowPreferredValuesOnly")?,
            display_empty_by_default: optional_bool(settings, "displayEmptyByDefault")?,
            stretch_child_on_insert: optional_bool(settings, "stretchChildOnInsert")?,
            min_children: optional_num(settings, "minChildren")?,
            max_children: optional_num(settings, "maxChildren")?,
        });
    }
    Ok(change)
}

fn bool_text(b: bool) -> String {
    if b { "true" } else { "false" }.to_owned()
}

/// `textList(op, key)`: missing or null reads as an empty list.
fn text_list(op: Op<'_>, key: &str) -> R<Vec<JsString>> {
    let bad = || invalid(format!("\"{key}\" must be a list of strings"));
    match field(op, key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Json::Str(units) => Ok(JsString(units.clone())),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

/// `nodesOf(graph, ids)`: each id's layer, which must exist.
fn nodes_of(g: &Graph, ids: &[JsString]) -> R<Vec<scene_graph::types::SceneNode>> {
    ids.iter()
        .map(|id| g.node(id).cloned().ok_or_else(|| invalid("no such node")))
        .collect()
}

/// The property type a driver op names; the TS driver refuses any other.
fn property_type(text: &JsString) -> R<scene_graph::types::ComponentPropertyType> {
    use scene_graph::types::ComponentPropertyType as Kind;
    match text.spelled().as_str() {
        "VARIANT" => Ok(Kind::Variant),
        "TEXT" => Ok(Kind::Text),
        "BOOLEAN" => Ok(Kind::Boolean),
        "INSTANCE_SWAP" => Ok(Kind::InstanceSwap),
        "SLOT" => Ok(Kind::Slot),
        _ => Err(invalid("\"type\" is not a property type")),
    }
}

/// The layer field a driver op names; the TS driver refuses any other.
fn reference_field(text: &JsString) -> R<scene_graph::types::ComponentPropertyReferenceField> {
    use scene_graph::types::ComponentPropertyReferenceField as Kind;
    match text.spelled().as_str() {
        "TEXT" => Ok(Kind::Text),
        "VISIBLE" => Ok(Kind::Visible),
        "INSTANCE_SWAP" => Ok(Kind::InstanceSwap),
        _ => Err(invalid(
            "\"field\" is not a layer field a property can drive",
        )),
    }
}
