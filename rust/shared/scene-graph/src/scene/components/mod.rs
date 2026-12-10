//! Components (`components/`: properties.ts, exposure.ts, variants.ts and library-page.ts): who
//! defines an instance's properties, which layers a property drives, applying and removing
//! properties (`properties`), which nested instances a component exposes, the component sets a
//! prototype's Change to may show, and the hidden page library components live on.
//!
//! Not ported: `createComponentPropertyId`, a random id (ADR-024): callers pass property ids in.

mod properties;

use super::fields::PatchExt;
use super::instances::id_of;
use super::values::num;
use super::{Graph, GraphResult, kind_of, truthy_id};
use crate::types::{
    ComponentPropertyDefinition, ComponentPropertyReferenceField, Field, JsString, NodeField,
    NodePatch, SceneNode, Slot,
};

/// `LIBRARY_DEFINITIONS_PAGE_NAME` (constants.ts:21).
pub const LIBRARY_DEFINITIONS_PAGE_NAME: &str = "Pairdraw library definitions";

/// One layer a component property drives (`ComponentPropertyTarget`, properties.ts:17).
#[derive(Clone, Debug, PartialEq)]
pub struct ComponentPropertyTarget {
    pub node: JsString,
    pub field: ComponentPropertyReferenceField,
    pub source: JsString,
}

/// Why Figma refuses to expose an instance (`InstanceExposureIssue`, exposure.ts:39).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceExposureIssue {
    NotInComponent,
    NotPrimary,
    NothingToExpose,
}

impl InstanceExposureIssue {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotInComponent => "not-in-component",
            Self::NotPrimary => "not-primary",
            Self::NothingToExpose => "nothing-to-expose",
        }
    }
}

/// `a.localeCompare(b)` with V8's default (ICU root) collator: -1, 0 or 1.
pub fn locale_compare(a: &[u16], b: &[u16]) -> f64 {
    let order = match icu_collator::Collator::try_new(Default::default(), Default::default()) {
        Ok(collator) => collator.compare_utf16(a, b),
        Err(_) => a.cmp(b),
    };
    match order {
        std::cmp::Ordering::Less => -1.0,
        std::cmp::Ordering::Equal => 0.0,
        std::cmp::Ordering::Greater => 1.0,
    }
}

/// `compareCanvasPosition(a, b)` (variants.ts:6): top to bottom, then left to right, then by name.
pub fn compare_canvas_position(a: &SceneNode, b: &SceneNode) -> f64 {
    let truthy = |n: f64| n != 0.0 && !n.is_nan();
    let dy = num(&a.y) - num(&b.y);
    if truthy(dy) {
        return dy;
    }
    let dx = num(&a.x) - num(&b.x);
    if truthy(dx) {
        return dx;
    }
    let name = |n: &SceneNode| n.name.value().map(|t| t.0.clone()).unwrap_or_default();
    locale_compare(&name(a), &name(b))
}

/// A variant property as `variantDefaultValue` reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct VariantProperty {
    pub name: JsString,
    pub default_value: JsString,
    pub variant_options: Option<Vec<JsString>>,
}

const OWNER_TYPES: [&str; 3] = ["INSTANCE", "COMPONENT", "COMPONENT_SET"];

fn definitions(node: &SceneNode) -> &[ComponentPropertyDefinition] {
    node.component_property_definitions
        .value()
        .map_or(&[], Vec::as_slice)
}

impl Graph {
    /// `propertyOwner(graph, component)` (properties.ts:27): its set when it is a variant.
    pub fn property_owner(&self, component: &SceneNode) -> JsString {
        match self.parent_node(component) {
            Some(parent)
                if kind_of(component) == "COMPONENT" && kind_of(parent) == "COMPONENT_SET" =>
            {
                id_of(parent)
            }
            _ => id_of(component),
        }
    }

    /// `componentPropertyOwners(graph, instance)` (properties.ts:32): the set, then the component.
    pub fn component_property_owners(&self, instance: &SceneNode) -> Vec<JsString> {
        if kind_of(instance) != "INSTANCE" {
            return Vec::new();
        }
        let Some(component) = self
            .main_component_of(instance)
            .and_then(|id| self.nodes.get(&id))
        else {
            return Vec::new();
        };
        match self.parent_node(component) {
            Some(parent) if kind_of(parent) == "COMPONENT_SET" => {
                vec![id_of(parent), id_of(component)]
            }
            _ => vec![id_of(component)],
        }
    }

    /// `componentPropertyDefinitions(graph, instance)` (properties.ts:40): by id, first owner wins.
    pub fn component_property_definitions(
        &self,
        instance: &SceneNode,
    ) -> Vec<ComponentPropertyDefinition> {
        let mut found: Vec<ComponentPropertyDefinition> = Vec::new();
        for owner in self.component_property_owners(instance) {
            let Some(owner) = self.nodes.get(&owner) else {
                continue;
            };
            for definition in definitions(owner) {
                if !found.iter().any(|seen| seen.id == definition.id) {
                    found.push(definition.clone());
                }
            }
        }
        found
    }

    /// `resolveComponentPropertyValue(graph, value)` (properties.ts:53): the component an
    /// instance-swap value names, by id, set id, component key, library key or source id.
    pub fn resolve_component_property_value(
        &self,
        value: &JsString,
    ) -> GraphResult<Option<JsString>> {
        match self.nodes.get(value) {
            Some(direct) if kind_of(direct) == "COMPONENT" => return Ok(Some(id_of(direct))),
            Some(direct) if kind_of(direct) == "COMPONENT_SET" => {
                let first = direct.child_ids.value().and_then(|ids| {
                    ids.iter().find(|id| {
                        self.nodes
                            .get(*id)
                            .is_some_and(|n| kind_of(n) == "COMPONENT")
                    })
                });
                return Ok(first.cloned());
            }
            _ => {}
        }
        for node in self.nodes.values() {
            if kind_of(node) != "COMPONENT" {
                continue;
            }
            let keyed = |field: &Field<Option<JsString>>| field.value().cloned().flatten();
            if keyed(&node.component_key).as_ref() == Some(value)
                || keyed(&node.source_library_key).as_ref() == Some(value)
            {
                return Ok(Some(id_of(node)));
            }
            let source = node.source.value().ok_or(
                "TypeError: Cannot read properties of undefined (reading 'id')".to_string(),
            )?;
            if source.id.as_ref() == Some(value) {
                return Ok(Some(id_of(node)));
            }
        }
        Ok(None)
    }

    /// `findComponentPropertyTargets(graph, instance, propertyId)` (properties.ts:79): every
    /// layer of the instance whose source references the property, through a strict walk.
    pub fn find_component_property_targets(
        &self,
        instance: &JsString,
        property_id: &JsString,
    ) -> GraphResult<Vec<ComponentPropertyTarget>> {
        let mut targets = Vec::new();
        self.walk_instance_sources(
            instance,
            &mut |source, target| {
                let reference = self.nodes.get(source).and_then(|node| {
                    node.component_property_references
                        .value()
                        .and_then(|refs| refs.iter().find(|r| r.property_id == *property_id))
                });
                if let Some(reference) = reference {
                    targets.push(ComponentPropertyTarget {
                        node: target.clone(),
                        field: reference.field,
                        source: source.clone(),
                    });
                }
                true
            },
            true,
        )?;
        Ok(targets)
    }

    /// `exposableInstances(graph, componentId)` (exposure.ts:11): the instances in the
    /// component's own layers, not inside another instance.
    pub fn exposable_instances(&self, component: &JsString) -> Vec<JsString> {
        let mut found = Vec::new();
        self.collect_exposable(component, &mut found, 0);
        found
    }

    fn collect_exposable(&self, parent: &JsString, found: &mut Vec<JsString>, depth: usize) {
        if depth > self.nodes.len() {
            return;
        }
        for child in self.get_children(parent) {
            match self.nodes.get(&child) {
                Some(node) if kind_of(node) == "INSTANCE" => found.push(child),
                Some(_) => self.collect_exposable(&child, found, depth + 1),
                None => {}
            }
        }
    }

    /// `exposedInstances(graph, instance)` (exposure.ts:27): the instance's layers standing for
    /// the exposed nested instances of its component.
    pub fn exposed_instances(&self, instance: &JsString) -> GraphResult<Vec<JsString>> {
        let mut found = Vec::new();
        self.walk_instance_sources(
            instance,
            &mut |source, target| {
                let Some(source) = self.nodes.get(source) else {
                    return true;
                };
                if kind_of(source) != "INSTANCE" {
                    return true;
                }
                if source.is_exposed_instance.value() == Some(&true) {
                    found.push(target.clone());
                }
                false
            },
            false,
        )?;
        Ok(found)
    }

    /// `instanceExposureIssue(graph, instance)` (exposure.ts:47).
    pub fn instance_exposure_issue(&self, instance: &SceneNode) -> Option<InstanceExposureIssue> {
        let owner = truthy_id(&instance.parent_id)
            .and_then(|parent| self.closest_node(parent, |n| OWNER_TYPES.contains(&kind_of(n))));
        let Some(owner) = owner else {
            return Some(InstanceExposureIssue::NotInComponent);
        };
        if kind_of(owner) == "INSTANCE" {
            return Some(InstanceExposureIssue::NotPrimary);
        }
        let exposes = !self.component_property_definitions(instance).is_empty()
            || self.main_component_of(instance).is_some_and(|component| {
                self.exposable_instances(&component).iter().any(|id| {
                    self.nodes
                        .get(id)
                        .is_some_and(|n| n.is_exposed_instance.value() == Some(&true))
                })
            });
        (!exposes).then_some(InstanceExposureIssue::NothingToExpose)
    }

    /// `defaultVariant(graph, set)` (variants.ts:14): the variant in the set's top-left corner.
    pub fn default_variant(&self, set: &JsString) -> Option<JsString> {
        let mut variants: Vec<&SceneNode> = self
            .get_children(set)
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .filter(|n| kind_of(n) == "COMPONENT")
            .collect();
        variants.sort_by(|a, b| {
            compare_canvas_position(a, b)
                .partial_cmp(&0.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        variants.first().map(|n| id_of(n))
    }

    /// `variantDefaultValue(graph, set, property)` (variants.ts:25).
    pub fn variant_default_value(&self, set: &JsString, property: &VariantProperty) -> JsString {
        if property
            .variant_options
            .as_ref()
            .is_some_and(|options| options.contains(&property.default_value))
        {
            return property.default_value.clone();
        }
        self.default_variant(set)
            .and_then(|id| self.nodes.get(&id))
            .and_then(|variant| variant.component_property_values.value())
            .and_then(|values| values.0.iter().find(|(k, _)| *k == property.name))
            .map_or_else(|| property.default_value.clone(), |(_, v)| v.clone())
    }

    /// `restingVariant(graph, set)` (variants.ts:38): every property at its default value.
    pub fn resting_variant(&self, set: &JsString) -> Option<JsString> {
        let node = self.nodes.get(set)?;
        let values: Vec<(JsString, JsString)> = definitions(node)
            .iter()
            .filter(|d| d.type_ == crate::types::ComponentPropertyType::Variant)
            .map(|d| {
                let property = VariantProperty {
                    name: d.name.clone(),
                    default_value: d.default_value.clone(),
                    variant_options: d.variant_options.value().cloned(),
                };
                (d.name.clone(), self.variant_default_value(set, &property))
            })
            .collect();
        let resting = self.get_children(set).into_iter().find(|id| {
            self.nodes.get(id).is_some_and(|child| {
                kind_of(child) == "COMPONENT"
                    && values.iter().all(|(name, value)| {
                        child
                            .component_property_values
                            .value()
                            .and_then(|map| map.0.iter().find(|(k, _)| k == name))
                            .is_some_and(|(_, v)| v == value)
                    })
            })
        });
        resting.or_else(|| self.default_variant(set))
    }

    /// `variantSetOf(graph, node)` (variants.ts:58): the set of a variant, or of the variant an
    /// instance shows.
    fn variant_set_of(&self, node: &SceneNode) -> Option<JsString> {
        let variant = if kind_of(node) == "INSTANCE" {
            self.main_component_of(node)
                .and_then(|id| self.nodes.get(&id))
        } else {
            Some(node)
        }?;
        if kind_of(variant) != "COMPONENT" {
            return None;
        }
        let set = truthy_id(&variant.parent_id).and_then(|id| self.nodes.get(id))?;
        (kind_of(set) == "COMPONENT_SET").then(|| id_of(set))
    }

    /// `variantSetsAround(graph, nodeId)` (variants.ts:68): nearest first.
    pub fn variant_sets_around(&self, node_id: &JsString) -> Vec<JsString> {
        let mut sets: Vec<JsString> = Vec::new();
        self.closest_node(node_id, |node| {
            if let Some(set) = self.variant_set_of(node)
                && !sets.contains(&set)
            {
                sets.push(set);
            }
            false
        });
        sets
    }

    /// `variantInstanceFor(graph, nodeId, setId)` (variants.ts:83).
    pub fn variant_instance_for(&self, node_id: &JsString, set_id: &JsString) -> Option<JsString> {
        self.closest_node(node_id, |node| {
            kind_of(node) == "INSTANCE" && self.variant_set_of(node).as_ref() == Some(set_id)
        })
        .map(id_of)
    }

    /// `libraryDefinitionsPage(graph)` (library-page.ts:9): the hidden page, made on first need.
    pub fn library_definitions_page(&mut self) -> GraphResult<JsString> {
        let name = JsString::from(LIBRARY_DEFINITIONS_PAGE_NAME);
        let existing = self.get_pages(true).into_iter().find(|id| {
            self.nodes.get(id).is_some_and(|page| {
                page.internal_only.value() == Some(&true) && page.name.value() == Some(&name)
            })
        });
        if let Some(page) = existing {
            return Ok(page);
        }
        let page = self.add_page(&name)?;
        let mut changes = NodePatch::default();
        changes.put(NodeField::Internalonly(Slot::Value(true)));
        changes.put(NodeField::Visible(Slot::Value(false)));
        changes.put(NodeField::Locked(Slot::Value(true)));
        self.update_node(&page, changes)?;
        Ok(page)
    }
}
