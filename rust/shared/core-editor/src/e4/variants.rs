//! `components/variants/{model,history,definitions,options,index}.ts`: variant authoring on
//! component sets (property definitions and values) and switching an instance between variants.
//! Each edit is one undo step holding the set's definitions and its variants' values and names.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::components::compare_canvas_position;
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyType, Field, JsString, NodeField, Record,
    SceneNode, Slot,
};

use super::Act;
use super::record::{Subtree, restore_subtree, snapshot_subtree};
use crate::slot;
use crate::{
    Act as RootAct, Editor, R, assert_node_editable, child_ids, kind, node_id, patch, truthy_parent,
};

/// A component set's property definitions and its variants' values and names, for undo.
#[derive(Clone, Debug)]
pub struct VariantSnapshot {
    set: JsString,
    definitions: Vec<ComponentPropertyDefinition>,
    variants: Vec<(JsString, Record<JsString>, JsString)>,
}

fn run(act: Act) -> Program<RootAct> {
    Program::Run(RootAct::E4(act))
}

fn component_set<'a>(g: &'a Graph, id: &JsString) -> Option<&'a SceneNode> {
    g.node(id).filter(|n| kind(n) == "COMPONENT_SET")
}

fn definitions_of(node: &SceneNode) -> Vec<ComponentPropertyDefinition> {
    node.component_property_definitions
        .value()
        .cloned()
        .unwrap_or_default()
}

fn variant_definitions(g: &Graph, set: &JsString) -> Vec<ComponentPropertyDefinition> {
    component_set(g, set)
        .map(definitions_of)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.type_ == ComponentPropertyType::Variant)
        .collect()
}

fn set_variants(g: &Graph, set: &JsString) -> Vec<SceneNode> {
    component_set(g, set)
        .map(|n| {
            child_ids(n)
                .iter()
                .filter_map(|c| g.node(c))
                .filter(|c| kind(c) == "COMPONENT")
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn values_of(node: &SceneNode) -> Record<JsString> {
    node.component_property_values
        .value()
        .cloned()
        .unwrap_or_default()
}

fn lookup<'a>(record: &'a Record<JsString>, key: &JsString) -> Option<&'a JsString> {
    record.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `variantValues(graph, setId, variant)`.
fn variant_values(g: &Graph, set: &JsString, variant: &SceneNode) -> Record<JsString> {
    let values = values_of(variant);
    let mut out = Record::default();
    for definition in variant_definitions(g, set) {
        let value = lookup(&values, &definition.name)
            .cloned()
            .unwrap_or_default();
        out.insert(definition.name.clone(), value);
    }
    out
}

fn push_unique(list: &mut Vec<JsString>, value: &JsString) {
    if !list.contains(value) {
        list.push(value.clone());
    }
}

/// `collectVariantOptions(graph, setId)`: the values variants use, by property name.
fn collect_options(g: &Graph, set: &JsString) -> Vec<(JsString, Vec<JsString>)> {
    let definitions = variant_definitions(g, set);
    let mut options: Vec<(JsString, Vec<JsString>)> = Vec::new();
    for definition in &definitions {
        if !options.iter().any(|(n, _)| *n == definition.name) {
            options.push((definition.name.clone(), Vec::new()));
        }
    }
    for variant in set_variants(g, set) {
        let values = values_of(&variant);
        for definition in &definitions {
            if let Some(value) = lookup(&values, &definition.name).filter(|v| !v.0.is_empty())
                && let Some((_, list)) = options.iter_mut().find(|(n, _)| *n == definition.name)
            {
                push_unique(list, value);
            }
        }
    }
    options
}

/// `getVariantOptions(graph, setId, propertyId)`: declared values stay available.
fn variant_options(g: &Graph, set: &JsString, property: &JsString) -> Vec<JsString> {
    let Some(definition) = variant_definitions(g, set)
        .into_iter()
        .find(|d| d.id == *property)
    else {
        return Vec::new();
    };
    let mut out: Vec<JsString> = Vec::new();
    for option in definition.variant_options.value().into_iter().flatten() {
        push_unique(&mut out, option);
    }
    for (name, list) in collect_options(g, set) {
        if name == definition.name {
            for option in &list {
                push_unique(&mut out, option);
            }
        }
    }
    out
}

/// `editor.findVariantByValues(setId, values)` (`variants/model.ts:99`).
impl Editor {
    pub fn find_variant_by_values(
        &self,
        g: &Graph,
        set: &JsString,
        values: &Record<JsString>,
    ) -> Option<SceneNode> {
        let wanted: Vec<(JsString, JsString)> = values.0.clone();
        find_variant_by_values(g, set, &wanted)
    }
}

/// `findVariantByValues(graph, setId, values)`.
fn find_variant_by_values(
    g: &Graph,
    set: &JsString,
    values: &[(JsString, JsString)],
) -> Option<SceneNode> {
    let mut variants = set_variants(g, set);
    variants.sort_by(|a, b| {
        compare_canvas_position(a, b)
            .partial_cmp(&0.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    variants.into_iter().find(|variant| {
        let own = values_of(variant);
        values.iter().all(|(k, v)| lookup(&own, k) == Some(v))
    })
}

/// `findExactVariant(graph, setId, values)`.
fn find_exact_variant(g: &Graph, set: &JsString, values: &Record<JsString>) -> Option<SceneNode> {
    let mut wanted: Vec<(JsString, JsString)> = Vec::new();
    for definition in variant_definitions(g, set) {
        let value = lookup(values, &definition.name)?;
        wanted.push((definition.name.clone(), value.clone()));
    }
    find_variant_by_values(g, set, &wanted)
}

/// `buildVariantName(values)`.
fn build_variant_name(values: &Record<JsString>) -> JsString {
    let mut out: Vec<u16> = Vec::new();
    for (index, (key, value)) in values.0.iter().enumerate() {
        if index > 0 {
            out.extend(", ".encode_utf16());
        }
        out.extend(&key.0);
        out.push(u16::from(b'='));
        out.extend(&value.0);
    }
    JsString(out)
}

/// `updateVariantName(graph, setId, variant)`.
fn update_variant_name(g: &mut Graph, set: &JsString, variant: &JsString) -> R<()> {
    let Some(node) = g.node(variant).cloned() else {
        return Ok(());
    };
    let values = variant_values(g, set, &node);
    if values.0.is_empty() {
        return Ok(());
    }
    g.update_node(
        variant,
        patch(vec![NodeField::Name(Slot::Value(build_variant_name(
            &values,
        )))]),
    )?;
    Ok(())
}

/// `setVariantValues(graph, setId, variantId, values)`.
fn set_variant_values(
    g: &mut Graph,
    set: &JsString,
    variant: &JsString,
    values: Record<JsString>,
) -> R<()> {
    g.update_node(
        variant,
        patch(vec![NodeField::Componentpropertyvalues(Slot::Value(
            values,
        ))]),
    )?;
    update_variant_name(g, set, variant)
}

fn write_definitions(
    g: &mut Graph,
    set: &JsString,
    definitions: Vec<ComponentPropertyDefinition>,
) -> R<()> {
    g.update_node(
        set,
        patch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
            definitions,
        ))]),
    )?;
    Ok(())
}

/// `refreshVariantOptions(graph, setId)` without `dropUnused`: adds the values variants use to
/// each axis's list.
fn refresh_variant_options(g: &mut Graph, set: &JsString) -> R<()> {
    let Some(node) = component_set(g, set) else {
        return Ok(());
    };
    let collected = collect_options(g, set);
    let definitions: Vec<ComponentPropertyDefinition> = definitions_of(node)
        .into_iter()
        .map(|definition| {
            if definition.type_ != ComponentPropertyType::Variant {
                return definition;
            }
            let present: Vec<JsString> = collected
                .iter()
                .find(|(n, _)| *n == definition.name)
                .map(|(_, l)| l.clone())
                .unwrap_or_default();
            let kept: Vec<JsString> = definition
                .variant_options
                .value()
                .cloned()
                .unwrap_or_default();
            let mut options = kept.clone();
            for value in present {
                if !kept.contains(&value) {
                    options.push(value);
                }
            }
            let default_value = if options.contains(&definition.default_value) {
                definition.default_value.clone()
            } else {
                options.first().cloned().unwrap_or_default()
            };
            ComponentPropertyDefinition {
                default_value,
                variant_options: Field::Value(options),
                ..definition
            }
        })
        .collect();
    write_definitions(g, set, definitions)
}

/// Variants sharing one set of values: the values and the variants' ids.
type Combination = (Vec<(JsString, JsString)>, Vec<JsString>);

fn mutation(kind: &str, ids: &[JsString]) -> String {
    if ids.is_empty() {
        format!("{{\"kind\":\"{kind}\"}}")
    } else {
        format!(
            "{{\"kind\":\"{kind}\",\"componentIds\":{}}}",
            sg_script::encode::enc_ids(ids)
        )
    }
}

impl Editor {
    /// `getVariantOptions(setId, propertyId)`.
    pub fn get_variant_options(
        &self,
        g: &Graph,
        set: &JsString,
        property: &JsString,
    ) -> Vec<JsString> {
        variant_options(g, set, property)
    }

    /// `assertComponentSetEditable(ctx, setId)`.
    fn assert_set_editable(&self, g: &Graph, set: &JsString) -> R<()> {
        assert_node_editable(g, set)?;
        for variant in set_variants(g, set) {
            assert_node_editable(g, &node_id(&variant))?;
        }
        Ok(())
    }

    /// `captureVariantSnapshot(ctx, setId)`.
    fn capture_variants(&self, g: &Graph, set: &JsString) -> Option<VariantSnapshot> {
        let node = component_set(g, set)?;
        Some(VariantSnapshot {
            set: set.clone(),
            definitions: definitions_of(node),
            variants: set_variants(g, set)
                .iter()
                .map(|v| {
                    (
                        node_id(v),
                        values_of(v),
                        v.name.value().cloned().unwrap_or_default(),
                    )
                })
                .collect(),
        })
    }

    /// `restoreVariantSnapshot(ctx, setId, snapshot)`.
    pub(super) fn restore_variants(&mut self, g: &mut Graph, snapshot: &VariantSnapshot) -> R<()> {
        if component_set(g, &snapshot.set).is_none() {
            return Ok(());
        }
        write_definitions(g, &snapshot.set, snapshot.definitions.clone())?;
        for (id, values, name) in &snapshot.variants {
            if g.node(id).is_none() {
                continue;
            }
            g.update_node(
                id,
                patch(vec![
                    NodeField::Componentpropertyvalues(Slot::Value(values.clone())),
                    NodeField::Name(Slot::Value(name.clone())),
                ]),
            )?;
        }
        self.request_render();
        Ok(())
    }

    /// `recordSnapshotChange(ctx, setId, label, before, after)`.
    fn record_snapshot_change(
        &mut self,
        g: &mut Graph,
        label: &str,
        before: VariantSnapshot,
        after: Option<VariantSnapshot>,
    ) {
        let Some(after) = after else {
            return;
        };
        self.push(
            g,
            &JsString::from(label),
            run(Act::Variants(Rc::new(after))),
            run(Act::Variants(Rc::new(before))),
        );
        self.request_render();
    }

    /// `reorderPropertyDefinitions(ctx, setId, propertyIds)`.
    pub fn reorder_property_definitions(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        ids: &[JsString],
    ) -> R<bool> {
        self.assert_set_editable(g, set)?;
        let Some(node) = component_set(g, set) else {
            return Ok(false);
        };
        let Some(before) = self.capture_variants(g, set) else {
            return Ok(false);
        };
        let current = definitions_of(node);
        let mut distinct: Vec<&JsString> = Vec::new();
        for id in ids {
            if !distinct.contains(&id) {
                distinct.push(id);
            }
        }
        if ids.len() != current.len()
            || distinct.len() != current.len()
            || ids.iter().any(|id| !current.iter().any(|d| d.id == *id))
        {
            return Ok(false);
        }
        if ids.iter().zip(&current).all(|(id, d)| d.id == *id) {
            return Ok(true);
        }
        let reordered: Vec<ComponentPropertyDefinition> = ids
            .iter()
            .filter_map(|id| current.iter().find(|d| d.id == *id).cloned())
            .collect();
        write_definitions(g, set, reordered)?;
        for variant in set_variants(g, set) {
            update_variant_name(g, set, &node_id(&variant))?;
        }
        let after = self.capture_variants(g, set);
        self.record_snapshot_change(g, "Reorder properties", before, after);
        Ok(true)
    }

    /// `reorderVariantValues(ctx, setId, propertyId, values)`.
    pub fn reorder_variant_values(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        property: &JsString,
        values: &[JsString],
    ) -> R<bool> {
        self.assert_set_editable(g, set)?;
        let node = component_set(g, set).cloned();
        let definition = variant_definitions(g, set)
            .into_iter()
            .find(|d| d.id == *property);
        let current = variant_options(g, set, property);
        let before = self.capture_variants(g, set);
        let (Some(node), Some(_), Some(before)) = (node, definition, before) else {
            return Ok(false);
        };
        let mut distinct: Vec<&JsString> = Vec::new();
        for value in values {
            if !distinct.contains(&value) {
                distinct.push(value);
            }
        }
        if values.len() != current.len()
            || distinct.len() != current.len()
            || values.iter().any(|v| !current.contains(v))
        {
            return Ok(false);
        }
        if values.iter().zip(&current).all(|(a, b)| a == b) {
            return Ok(true);
        }
        let next = definitions_of(&node)
            .into_iter()
            .map(|item| {
                if item.id == *property {
                    ComponentPropertyDefinition {
                        variant_options: Field::Value(values.to_vec()),
                        default_value: values.first().cloned().unwrap_or_default(),
                        ..item
                    }
                } else {
                    item
                }
            })
            .collect();
        write_definitions(g, set, next)?;
        let after = self.capture_variants(g, set);
        self.record_snapshot_change(g, "Reorder variant values", before, after);
        Ok(true)
    }

    /// `appendPropertyDefinition(graph, setId, name, type, defaultValue)`.
    fn append_property_definition(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        name: &JsString,
        type_: ComponentPropertyType,
        default_value: &JsString,
    ) -> R<JsString> {
        let Some(node) = component_set(g, set) else {
            return Err(format!("Error: No component set {}", set.spelled()));
        };
        let id = self.mint_property_id();
        let definition = ComponentPropertyDefinition {
            default_value: default_value.clone(),
            description: Field::Absent,
            id: id.clone(),
            name: name.clone(),
            preferred_values: Field::Absent,
            slot_settings: Field::Absent,
            type_,
            variant_options: if type_ == ComponentPropertyType::Variant {
                Field::Value(vec![default_value.clone()])
            } else {
                Field::Undefined
            },
        };
        let mut definitions = definitions_of(node);
        definitions.push(definition);
        write_definitions(g, set, definitions)?;
        if type_ == ComponentPropertyType::Variant {
            for variant in set_variants(g, set) {
                let mut values = values_of(&variant);
                values.insert(name.clone(), default_value.clone());
                set_variant_values(g, set, &node_id(&variant), values)?;
            }
            refresh_variant_options(g, set)?;
        }
        Ok(id)
    }

    /// `addPropertyDefinition(ctx, setId, name, type, defaultValue)`.
    pub fn add_property_definition(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        name: &JsString,
        type_: ComponentPropertyType,
        default_value: &JsString,
    ) -> R<Option<JsString>> {
        self.assert_set_editable(g, set)?;
        let Some(node) = component_set(g, set) else {
            return Ok(None);
        };
        let name = JsString(crate::text::js_trim(&name.0).to_vec());
        if name.0.is_empty() {
            return Ok(None);
        }
        if definitions_of(node).iter().any(|d| d.name == name) {
            return Ok(None);
        }
        let Some(before) = self.capture_variants(g, set) else {
            return Ok(None);
        };
        let id = self.append_property_definition(g, set, &name, type_, default_value)?;
        let after = self.capture_variants(g, set);
        self.record_snapshot_change(g, "Add property", before, after);
        Ok(Some(id))
    }

    /// `removePropertyDefinition(ctx, setId, propertyId)`.
    pub fn remove_property_definition(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        property: &JsString,
    ) -> R<bool> {
        self.assert_set_editable(g, set)?;
        let Some(node) = component_set(g, set) else {
            return Ok(false);
        };
        let current = definitions_of(node);
        let Some(definition) = current.iter().find(|d| d.id == *property).cloned() else {
            return Ok(false);
        };
        let Some(before) = self.capture_variants(g, set) else {
            return Ok(false);
        };
        write_definitions(
            g,
            set,
            current.into_iter().filter(|d| d.id != *property).collect(),
        )?;
        if definition.type_ == ComponentPropertyType::Variant {
            for variant in set_variants(g, set) {
                let mut values = values_of(&variant);
                values.0.retain(|(k, _)| *k != definition.name);
                set_variant_values(g, set, &node_id(&variant), values)?;
            }
            refresh_variant_options(g, set)?;
        }
        let after = self.capture_variants(g, set);
        self.record_snapshot_change(g, "Remove property", before, after);
        Ok(true)
    }

    /// `renamePropertyDefinition(ctx, setId, propertyId, newName)`.
    pub fn rename_property_definition(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        property: &JsString,
        new_name: &JsString,
    ) -> R<bool> {
        self.assert_set_editable(g, set)?;
        let node = component_set(g, set).cloned();
        let name = JsString(crate::text::js_trim(&new_name.0).to_vec());
        let definition = node
            .as_ref()
            .and_then(|n| definitions_of(n).into_iter().find(|d| d.id == *property));
        let before = self.capture_variants(g, set);
        let (Some(node), Some(definition), Some(before)) = (node, definition, before) else {
            return Ok(false);
        };
        if name.0.is_empty() {
            return Ok(false);
        }
        let current = definitions_of(&node);
        if current.iter().any(|d| d.id != *property && d.name == name) {
            return Ok(false);
        }
        if definition.name == name {
            return Ok(true);
        }
        // `renameProperty(graph, setId, propertyId, name)`.
        write_definitions(
            g,
            set,
            current
                .into_iter()
                .map(|item| {
                    if item.id == *property {
                        ComponentPropertyDefinition {
                            name: name.clone(),
                            ..item
                        }
                    } else {
                        item
                    }
                })
                .collect(),
        )?;
        if definition.type_ == ComponentPropertyType::Variant {
            for variant in set_variants(g, set) {
                let own = values_of(&variant);
                let value = lookup(&own, &definition.name).cloned().unwrap_or_default();
                let mut values = own;
                values.0.retain(|(k, _)| *k != definition.name);
                values.insert(name.clone(), value);
                set_variant_values(g, set, &node_id(&variant), values)?;
            }
        }
        let after = self.capture_variants(g, set);
        self.record_snapshot_change(g, "Rename property", before, after);
        Ok(true)
    }

    /// `renameVariantValue(ctx, setId, propertyId, previousValue, newValue)`.
    pub fn rename_variant_value(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        property: &JsString,
        previous: &JsString,
        new_value: &JsString,
    ) -> R<bool> {
        self.assert_set_editable(g, set)?;
        let definition = variant_definitions(g, set)
            .into_iter()
            .find(|d| d.id == *property);
        let value = JsString(crate::text::js_trim(&new_value.0).to_vec());
        let before = self.capture_variants(g, set);
        let node = component_set(g, set).cloned();
        let (Some(definition), Some(node), Some(before)) = (definition, node, before) else {
            return Ok(false);
        };
        if value.0.is_empty() || previous == &value {
            return Ok(false);
        }
        let options = variant_options(g, set, property);
        if !options.contains(previous) || options.contains(&value) {
            return Ok(false);
        }
        write_definitions(
            g,
            set,
            definitions_of(&node)
                .into_iter()
                .map(|item| {
                    if item.id == *property {
                        ComponentPropertyDefinition {
                            default_value: if item.default_value == *previous {
                                value.clone()
                            } else {
                                item.default_value.clone()
                            },
                            variant_options: Field::Value(
                                options
                                    .iter()
                                    .map(|o| {
                                        if o == previous {
                                            value.clone()
                                        } else {
                                            o.clone()
                                        }
                                    })
                                    .collect(),
                            ),
                            ..item
                        }
                    } else {
                        item
                    }
                })
                .collect(),
        )?;
        for variant in set_variants(g, set) {
            let mut values = values_of(&variant);
            if lookup(&values, &definition.name) != Some(previous) {
                continue;
            }
            values.insert(definition.name.clone(), value.clone());
            set_variant_values(g, set, &node_id(&variant), values)?;
        }
        refresh_variant_options(g, set)?;
        let after = self.capture_variants(g, set);
        self.record_snapshot_change(g, "Rename variant value", before, after);
        Ok(true)
    }

    /// `setVariantPropertyValue(ctx, variantId, propertyId, value)`: the encoded result.
    pub fn set_variant_property_value(
        &mut self,
        g: &mut Graph,
        variant_id: &JsString,
        property: &JsString,
        value: &JsString,
    ) -> R<String> {
        assert_node_editable(g, variant_id)?;
        let variant = g.node(variant_id).cloned();
        let set = variant.as_ref().and_then(truthy_parent).cloned();
        let (Some(variant), Some(set)) = (variant, set) else {
            return Ok(mutation("invalid", &[]));
        };
        if kind(&variant) != "COMPONENT" {
            return Ok(mutation("invalid", &[]));
        }
        let definition = variant_definitions(g, &set)
            .into_iter()
            .find(|d| d.id == *property);
        let value = JsString(crate::text::js_trim(&value.0).to_vec());
        let before = self.capture_variants(g, &set);
        let (Some(definition), Some(before)) = (definition, before) else {
            return Ok(mutation("invalid", &[]));
        };
        if value.0.is_empty() {
            return Ok(mutation("invalid", &[]));
        }
        let own = values_of(&variant);
        if lookup(&own, &definition.name) == Some(&value) {
            return Ok(mutation("unchanged", &[]));
        }
        let mut requested = variant_values(g, &set, &variant);
        requested.insert(definition.name.clone(), value.clone());
        if let Some(conflicting) = find_exact_variant(g, &set, &requested)
            && node_id(&conflicting) != *variant_id
        {
            return Ok(mutation(
                "conflict",
                &[variant_id.clone(), node_id(&conflicting)],
            ));
        }
        let mut values = own;
        values.insert(definition.name.clone(), value);
        set_variant_values(g, &set, variant_id, values)?;
        refresh_variant_options(g, &set)?;
        let after = self.capture_variants(g, &set);
        let label = format!("Change {}", definition.name.spelled());
        self.record_snapshot_change(g, &label, before, after);
        Ok(mutation("changed", &[]))
    }

    /// `addVariantValue(ctx, setId, propertyId, value)`.
    pub fn add_variant_value(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        property: &JsString,
        value: &JsString,
    ) -> R<bool> {
        self.assert_set_editable(g, set)?;
        let node = component_set(g, set).cloned();
        let definition = node.as_ref().and_then(|n| {
            definitions_of(n)
                .into_iter()
                .find(|d| d.id == *property && d.type_ == ComponentPropertyType::Variant)
        });
        let normalized = JsString(crate::text::js_trim(&value.0).to_vec());
        let options = variant_options(g, set, property);
        let before = self.capture_variants(g, set);
        let (Some(node), Some(_), Some(before)) = (node, definition, before) else {
            return Ok(false);
        };
        if normalized.0.is_empty() || options.contains(&normalized) {
            return Ok(false);
        }
        let mut next = options;
        next.push(normalized);
        write_definitions(
            g,
            set,
            definitions_of(&node)
                .into_iter()
                .map(|item| {
                    if item.id == *property {
                        ComponentPropertyDefinition {
                            variant_options: Field::Value(next.clone()),
                            ..item
                        }
                    } else {
                        item
                    }
                })
                .collect(),
        )?;
        let after = self.capture_variants(g, set);
        self.record_snapshot_change(g, "Add variant value", before, after);
        Ok(true)
    }

    /// `removeVariantValue(ctx, setId, propertyId, value, replacement)`: the encoded result.
    pub fn remove_variant_value(
        &mut self,
        g: &mut Graph,
        set: &JsString,
        property: &JsString,
        value: &JsString,
        replacement: Option<&JsString>,
    ) -> R<String> {
        self.assert_set_editable(g, set)?;
        let node = component_set(g, set).cloned();
        let definition = node.as_ref().and_then(|n| {
            definitions_of(n)
                .into_iter()
                .find(|d| d.id == *property && d.type_ == ComponentPropertyType::Variant)
        });
        let before = self.capture_variants(g, set);
        let options = variant_options(g, set, property);
        let (Some(node), Some(definition), Some(before)) = (node, definition, before) else {
            return Ok(mutation("invalid", &[]));
        };
        if !options.contains(value) {
            return Ok(mutation("invalid", &[]));
        }
        let remaining: Vec<JsString> = options.iter().filter(|o| *o != value).cloned().collect();
        let variants = set_variants(g, set);
        let affected: Vec<&SceneNode> = variants
            .iter()
            .filter(|v| lookup(&values_of(v), &definition.name) == Some(value))
            .collect();
        let replacement = replacement.filter(|r| !r.0.is_empty());
        if !affected.is_empty() && !replacement.is_some_and(|r| remaining.contains(r)) {
            return Ok(mutation("invalid", &[]));
        }
        if !affected.is_empty() {
            let affected_ids: Vec<JsString> = affected.iter().map(|n| node_id(n)).collect();
            let mut combinations: Vec<Combination> = Vec::new();
            for variant in &variants {
                let mut values = variant_values(g, set, variant);
                if affected_ids.contains(&node_id(variant))
                    && let Some(replacement) = replacement
                {
                    values.insert(definition.name.clone(), replacement.clone());
                }
                let key = values.0.clone();
                match combinations.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, ids)) => ids.push(node_id(variant)),
                    None => combinations.push((key, vec![node_id(variant)])),
                }
            }
            let conflicts: Vec<JsString> = combinations
                .iter()
                .filter(|(_, ids)| ids.len() > 1 && ids.iter().any(|i| affected_ids.contains(i)))
                .flat_map(|(_, ids)| ids.clone())
                .collect();
            if !conflicts.is_empty() {
                return Ok(mutation("conflict", &conflicts));
            }
        }
        write_definitions(
            g,
            set,
            definitions_of(&node)
                .into_iter()
                .map(|item| {
                    if item.id == *property {
                        let default_value = if item.default_value == *value {
                            replacement
                                .cloned()
                                .or_else(|| remaining.first().cloned())
                                .unwrap_or_default()
                        } else {
                            item.default_value.clone()
                        };
                        ComponentPropertyDefinition {
                            variant_options: Field::Value(remaining.clone()),
                            default_value,
                            ..item
                        }
                    } else {
                        item
                    }
                })
                .collect(),
        )?;
        if let Some(replacement) = replacement {
            for variant in &affected {
                let mut values = values_of(variant);
                values.insert(definition.name.clone(), replacement.clone());
                set_variant_values(g, set, &node_id(variant), values)?;
            }
        }
        let after = self.capture_variants(g, set);
        self.record_snapshot_change(g, "Remove variant value", before, after);
        Ok(mutation("changed", &[]))
    }

    /// `switchInstanceVariant(instanceId, propertyName, newValue)`: the encoded result.
    pub fn switch_instance_variant(
        &mut self,
        g: &mut Graph,
        instance_id: &JsString,
        property_name: &JsString,
        new_value: &JsString,
    ) -> R<String> {
        assert_node_editable(g, instance_id)?;
        let invalid = || "{\"kind\":\"invalid\"}".to_owned();
        let instance = g.node(instance_id).cloned();
        let Some(instance) = instance.filter(|i| kind(i) == "INSTANCE") else {
            return Ok(invalid());
        };
        let Some(component_id) = instance
            .component_id
            .value()
            .cloned()
            .flatten()
            .filter(|c| !c.0.is_empty())
        else {
            return Ok(invalid());
        };
        let component = g.node(&component_id).cloned();
        let set = component.as_ref().and_then(truthy_parent).cloned();
        let (Some(component), Some(set)) = (component, set) else {
            return Ok(invalid());
        };
        if kind(&component) != "COMPONENT" || component_set(g, &set).is_none() {
            return Ok(invalid());
        }
        let mut requested = variant_values(g, &set, &component);
        requested.insert(property_name.clone(), new_value.clone());
        let Some(target) = find_exact_variant(g, &set, &requested) else {
            let parts: Vec<String> = requested
                .0
                .iter()
                .map(|(k, v)| {
                    format!(
                        "{}:{}",
                        sg_script::encode::enc_js(k),
                        sg_script::encode::enc_js(v)
                    )
                })
                .collect();
            return Ok(format!(
                "{{\"kind\":\"unavailable\",\"requested\":{{{}}}}}",
                parts.join(",")
            ));
        };
        let target_id = node_id(&target);
        let result = |kind: &str| {
            format!(
                "{{\"kind\":\"{kind}\",\"componentId\":{}}}",
                sg_script::encode::enc_js(&target_id)
            )
        };
        if target_id == component_id {
            return Ok(result("unchanged"));
        }
        self.record_edit(g, "Switch variant", false, false, |e, g| {
            g.swap_instance_component(instance_id, &target_id, false, true)?;
            e.reapply_component_properties(g, instance_id)?;
            e.run_layout_for_node(g, instance_id)
        })?;
        self.request_render();
        Ok(result("changed"))
    }
}

/// An add-variant style undo step: layers restored or deleted, fields written, selection set.
#[derive(Clone, Debug, Default)]
pub struct VariantEdit {
    /// A layer tree restored under its parent first.
    restore: Option<(JsString, JsString, Subtree)>,
    /// A layer deleted first.
    delete: Option<JsString>,
    writes: Vec<(JsString, Vec<NodeField>)>,
    /// A set the layout runs for after the writes.
    layout: Option<JsString>,
    select: Option<Vec<JsString>>,
}

fn num(field: &Field<f64>) -> f64 {
    field.value().copied().unwrap_or(f64::NAN)
}

fn set_fields(
    node: &SceneNode,
    definitions: Vec<ComponentPropertyDefinition>,
    width: f64,
    height: f64,
    derived: Option<&Field<Option<scene_graph::types::SceneNodeDerivedLayout>>>,
) -> Vec<NodeField> {
    vec![
        NodeField::Componentpropertydefinitions(Slot::Value(definitions)),
        NodeField::Width(Slot::Value(width)),
        NodeField::Height(Slot::Value(height)),
        NodeField::Derivedlayout(slot(derived.unwrap_or(&node.derived_layout))),
    ]
}

impl VariantEdit {
    /// An edit that writes fields and runs a layout.
    pub(super) fn writes(
        writes: Vec<(JsString, Vec<NodeField>)>,
        layout: Option<JsString>,
    ) -> Self {
        VariantEdit {
            writes,
            layout,
            ..VariantEdit::default()
        }
    }
}

impl Editor {
    pub(super) fn apply_variant_edit(&mut self, g: &mut Graph, edit: &VariantEdit) -> R<()> {
        if let Some((id, parent, subtree)) = &edit.restore
            && let Some(root) = subtree.0.get(id)
        {
            restore_subtree(g, root, parent, subtree)?;
        }
        if let Some(id) = &edit.delete {
            g.delete_node(id)?;
        }
        for (id, fields) in &edit.writes {
            g.update_node(id, patch(fields.clone()))?;
        }
        if let Some(set) = &edit.layout {
            self.run_layout_for_node(g, set)?;
        }
        if let Some(select) = &edit.select {
            self.set_selected_ids(select.clone());
        }
        self.request_render();
        Ok(())
    }

    /// `wrapInVariantSet(ctx, component)` (add.ts:50).
    fn wrap_in_variant_set(&mut self, g: &mut Graph, component: &SceneNode) -> R<Option<JsString>> {
        let parent = truthy_parent(component)
            .cloned()
            .unwrap_or_else(|| self.state.current_page_id.clone());
        let props = self.variant_set_props(g, std::slice::from_ref(component), &parent)?;
        let set_id = self.wrap_nodes_with(
            g,
            crate::ContainerType::ComponentSet,
            vec![component.clone()],
            &props,
        )?;
        let Some(set_id) = set_id else {
            return Ok(None);
        };
        let Some(set) = g.node(&set_id).cloned() else {
            return Ok(None);
        };
        let before_set = set_fields(
            &set,
            definitions_of(&set),
            num(&set.width),
            num(&set.height),
            None,
        );
        let component_id = node_id(component);
        let before_component = vec![
            NodeField::Name(slot(&component.name)),
            NodeField::Componentpropertyvalues(slot(&component.component_property_values)),
            NodeField::Componentpropertydefinitions(Slot::Value(definitions_of(component))),
        ];
        let first = JsString::from("Property 1");
        let default = JsString::from("Default");
        let mut definitions = vec![ComponentPropertyDefinition {
            default_value: default.clone(),
            description: Field::Absent,
            id: self.mint_property_id(),
            name: first.clone(),
            preferred_values: Field::Absent,
            slot_settings: Field::Absent,
            type_: ComponentPropertyType::Variant,
            variant_options: Field::Value(vec![default.clone()]),
        }];
        definitions.extend(definitions_of(component));
        let after_set = set_fields(&set, definitions, num(&set.width), num(&set.height), None);
        let mut values = Record::default();
        values.insert(first.clone(), default.clone());
        let after_component = vec![
            NodeField::Name(Slot::Value(build_variant_name(&values))),
            NodeField::Componentpropertyvalues(Slot::Value(values)),
            NodeField::Componentpropertydefinitions(Slot::Value(Vec::new())),
        ];
        let step = |set_f: Vec<NodeField>, comp_f: Vec<NodeField>| {
            run(Act::VariantEdit(Rc::new(VariantEdit {
                writes: vec![(set_id.clone(), set_f), (component_id.clone(), comp_f)],
                ..VariantEdit::default()
            })))
        };
        let forward = step(after_set, after_component);
        let inverse = step(before_set, before_component);
        // `ctx.undo.execute`: run the forward, then record it.
        if let RootAct::E4(Act::VariantEdit(edit)) = match &forward {
            Program::Run(a) => a.clone(),
            _ => unreachable!(),
        } {
            self.apply_variant_edit(g, &edit)?;
        }
        self.push(g, &JsString::from("Add variant"), forward, inverse);
        Ok(Some(set_id))
    }

    /// `nextVariantValue(options)` (add.ts:92).
    fn next_variant_value(options: &[JsString]) -> JsString {
        let mut index = 2;
        loop {
            let value = JsString::from(format!("Variant{index}").as_str());
            if !options.contains(&value) {
                return value;
            }
            index += 1;
        }
    }

    /// `appendVariant(ctx, setId, source, nextValue)` (add.ts:111).
    fn append_variant(
        &mut self,
        g: &mut Graph,
        set_id: &JsString,
        source: &SceneNode,
        next_value: bool,
    ) -> R<Option<JsString>> {
        let Some(set) = component_set(g, set_id).cloned() else {
            return Ok(None);
        };
        let definition = variant_definitions(g, set_id).into_iter().next();
        if next_value && definition.is_none() {
            return Ok(None);
        }
        assert_node_editable(g, &node_id(source))?;
        // The TS node is the graph's live object, so a wrap just before shows in it.
        let source = &g
            .node(&node_id(source))
            .cloned()
            .unwrap_or_else(|| source.clone());
        let variants = set_variants(g, set_id);
        let bottom = variants
            .iter()
            .map(|v| num(&v.y) + num(&v.height))
            .fold(f64::NEG_INFINITY, f64::max);
        let value = match (&definition, next_value) {
            (Some(d), true) => Some(Self::next_variant_value(&variant_options(g, set_id, &d.id))),
            _ => None,
        };
        let mut values = values_of(source);
        if let (Some(d), Some(v)) = (&definition, &value) {
            values.insert(d.name.clone(), v.clone());
        }
        let mut ordered = Record::default();
        for item in variant_definitions(g, set_id) {
            ordered.insert(
                item.name.clone(),
                lookup(&values, &item.name).cloned().unwrap_or_default(),
            );
        }
        let laid_out = set
            .layout_mode
            .value()
            .is_some_and(|m| m.as_str() != "NONE");
        let mut fields = vec![
            NodeField::Name(Slot::Value(build_variant_name(&ordered))),
            NodeField::Componentpropertyvalues(Slot::Value(values)),
            NodeField::Derivedlayout(Slot::Value(None)),
        ];
        if !laid_out {
            fields.push(NodeField::X(slot(&source.x)));
            fields.push(NodeField::Y(Slot::Value(bottom + 20.0)));
        }
        let Some(clone_id) = g.clone_tree(&node_id(source), set_id, &patch(fields))? else {
            return Ok(None);
        };
        let Some(clone) = g.node(&clone_id).cloned() else {
            return Ok(None);
        };
        let before = set_fields(
            &set,
            definitions_of(&set),
            num(&set.width),
            num(&set.height),
            None,
        );
        let after_definitions: Vec<ComponentPropertyDefinition> = definitions_of(&set)
            .into_iter()
            .map(|item| match (&value, &definition) {
                (Some(v), Some(d)) if item.id == d.id => {
                    let mut options = item.variant_options.value().cloned().unwrap_or_default();
                    options.push(v.clone());
                    ComponentPropertyDefinition {
                        variant_options: Field::Value(options),
                        ..item
                    }
                }
                _ => item,
            })
            .collect();
        let (width, height) = if laid_out {
            (num(&set.width), num(&set.height))
        } else {
            (
                num(&set.width).max(num(&clone.x) + num(&clone.width) + 20.0),
                num(&set.height).max(num(&clone.y) + num(&clone.height) + 20.0),
            )
        };
        let mut after = set_fields(&set, after_definitions, width, height, None);
        if laid_out {
            after[3] = NodeField::Derivedlayout(Slot::Value(None));
        }
        let layout = laid_out.then(|| set_id.clone());
        let apply = VariantEdit {
            writes: vec![(set_id.clone(), after.clone())],
            layout: layout.clone(),
            ..VariantEdit::default()
        };
        self.apply_variant_edit(g, &apply)?;
        let subtree = snapshot_subtree(g, &clone_id);
        self.set_selected_ids(vec![clone_id.clone()]);
        let forward = VariantEdit {
            restore: Some((clone_id.clone(), set_id.clone(), subtree)),
            writes: vec![(set_id.clone(), after)],
            layout: layout.clone(),
            select: Some(vec![clone_id.clone()]),
            ..VariantEdit::default()
        };
        let inverse = VariantEdit {
            delete: Some(clone_id.clone()),
            writes: vec![(set_id.clone(), before)],
            layout,
            select: Some(vec![node_id(source)]),
            ..VariantEdit::default()
        };
        self.push(
            g,
            &JsString::from("Add variant"),
            run(Act::VariantEdit(Rc::new(forward))),
            run(Act::VariantEdit(Rc::new(inverse))),
        );
        self.request_render();
        Ok(Some(clone_id))
    }

    /// `addVariant(ctx, nodeId)` (add.ts:178).
    pub fn add_variant(&mut self, g: &mut Graph, node_id_: &JsString) -> R<Option<JsString>> {
        let Some(node) = g.node(node_id_).cloned() else {
            return Ok(None);
        };
        let is_set = kind(&node) == "COMPONENT_SET";
        if kind(&node) != "COMPONENT" && !is_set {
            return Ok(None);
        }
        assert_node_editable(g, node_id_)?;
        let mut result = None;
        self.run_batch(g, &JsString::from("Add variant"), |e, g| {
            let mut set_id = if is_set {
                Some(node_id(&node))
            } else {
                truthy_parent(&node).cloned()
            };
            if !is_set
                && !set_id
                    .as_ref()
                    .is_some_and(|s| component_set(g, s).is_some())
            {
                set_id = e.wrap_in_variant_set(g, &node)?;
            }
            let Some(set_id) = set_id else { return Ok(()) };
            let source = if is_set {
                set_variants(g, &set_id).pop()
            } else {
                Some(node.clone())
            };
            if let Some(source) = source {
                result = e.append_variant(g, &set_id, &source, true)?;
            }
            Ok(())
        })?;
        Ok(result)
    }

    /// `duplicateVariant(variantId)` (index.ts:112).
    pub fn duplicate_variant(&mut self, g: &mut Graph, id: &JsString) -> R<Option<JsString>> {
        let variant = g.node(id).cloned();
        let set = variant.as_ref().and_then(truthy_parent).cloned();
        let (Some(variant), Some(set)) = (variant, set) else {
            return Ok(None);
        };
        if kind(&variant) != "COMPONENT" || component_set(g, &set).is_none() {
            return Ok(None);
        }
        self.append_variant(g, &set, &variant, false)
    }

    /// `removeVariant(variantId)` (index.ts:120).
    pub fn remove_variant(&mut self, g: &mut Graph, id: &JsString) -> R<bool> {
        assert_node_editable(g, id)?;
        let variant = g.node(id).cloned();
        let set = variant.as_ref().and_then(truthy_parent).cloned();
        let (Some(variant), Some(set)) = (variant, set) else {
            return Ok(false);
        };
        if kind(&variant) != "COMPONENT" || set_variants(g, &set).len() <= 1 {
            return Ok(false);
        }
        let subtree = snapshot_subtree(g, id);
        g.delete_node(id)?;
        self.set_selected_ids(vec![set.clone()]);
        self.push(
            g,
            &JsString::from("Remove variant"),
            run(Act::Remove {
                id: id.clone(),
                select: vec![set.clone()],
            }),
            run(Act::Recreate {
                id: id.clone(),
                parent: set,
                subtree: Rc::new(subtree),
            }),
        );
        self.request_render();
        Ok(true)
    }
}
