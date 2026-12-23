//! The selected variant's own values (`VariantAuthoringSection.vue`) and what a component set's
//! variants use (`collectVariantOptions`, `getComponentSetVariantConflicts`).

use crate::shell::language::tr;
use scene_graph::scene::Graph;
use scene_graph::types::{ComponentPropertyDefinition, ComponentPropertyType, JsString, SceneNode};

use super::{
    CompState, View, children, definitions, gap, id_of, js, kind, node_id, parent_id, row,
};
use crate::CompRow;
use crate::shell::Shell;

/// The value `variant` has for the property `name`, empty without one.
pub(super) fn value_of(variant: &SceneNode, name: &JsString) -> JsString {
    variant
        .component_property_values
        .value()
        .and_then(|values| values.0.iter().find(|(key, _)| key == name))
        .map(|(_, value)| value.clone())
        .unwrap_or_default()
}

pub(super) fn variants_of<'g>(
    graph: &'g Graph,
    set: &'g SceneNode,
) -> impl Iterator<Item = &'g SceneNode> {
    children(graph, set).filter(|node| kind(node) == "COMPONENT")
}

pub(super) fn variant_definitions(
    set: &SceneNode,
) -> impl Iterator<Item = &ComponentPropertyDefinition> {
    definitions(set)
        .iter()
        .filter(|definition| definition.type_ == ComponentPropertyType::Variant)
}

/// The values variants use for the property `name`, in the order of the variants.
pub(super) fn used_values(graph: &Graph, set: &SceneNode, name: &JsString) -> Vec<JsString> {
    let mut used = Vec::new();
    for variant in variants_of(graph, set) {
        let value = value_of(variant, name);
        if !value.0.is_empty() && !used.contains(&value) {
            used.push(value);
        }
    }
    used
}

/// Variants with the same values: how the values read, and the variants that share them.
pub(super) fn conflicts(graph: &Graph, set: &SceneNode) -> Vec<(String, Vec<JsString>)> {
    let names: Vec<&JsString> = variant_definitions(set)
        .map(|definition| &definition.name)
        .collect();
    let mut groups: Vec<(Vec<JsString>, Vec<JsString>)> = Vec::new();
    for variant in variants_of(graph, set) {
        let values: Vec<JsString> = names.iter().map(|name| value_of(variant, name)).collect();
        match groups.iter_mut().find(|(held, _)| *held == values) {
            Some((_, ids)) => ids.push(node_id(variant)),
            None => groups.push((values, vec![node_id(variant)])),
        }
    }
    groups
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(values, ids)| {
            let label: Vec<String> = names
                .iter()
                .zip(&values)
                .map(|(name, value)| format!("{}={}", name.spelled(), value.spelled()))
                .collect();
            (label.join(", "), ids)
        })
        .collect()
}

/// The component set a variant is in.
fn set_of<'g>(graph: &'g Graph, variant: &SceneNode) -> Option<&'g SceneNode> {
    if kind(variant) != "COMPONENT" {
        return None;
    }
    graph
        .node(parent_id(variant)?)
        .filter(|parent| kind(parent) == "COMPONENT_SET")
}

pub(super) fn section(view: &View<'_>, state: &CompState) -> Option<Vec<CompRow>> {
    let variant = view.single()?;
    let set = set_of(view.graph, variant)?;
    let id = node_id(variant);
    let conflict = state.variant_conflict.contains(&id)
        || conflicts(view.graph, set)
            .iter()
            .any(|(_, ids)| ids.contains(&id));
    let mut rows = Vec::new();
    for definition in variant_definitions(set) {
        let name = definition.name.spelled();
        let label = row("label", "", name.as_str());
        rows.push(gap(label, if rows.is_empty() { 0.0 } else { 6.0 }));
        let held = value_of(variant, &definition.name);
        let value = if held.0.is_empty() {
            used_values(view.graph, set, &definition.name)
                .into_iter()
                .next()
                .unwrap_or_default()
        } else {
            held
        };
        let mut field = row(
            "field",
            id_of("variant", &[&definition.id.spelled()]),
            name.as_str(),
        );
        field.value = value.spelled().into();
        field.invalid = conflict;
        rows.push(field);
    }
    if rows.is_empty() {
        return None;
    }
    if conflict {
        rows.push(gap(
            row(
                "error",
                "",
                format!(
                    "{}. {}.",
                    tr(
                        "panels",
                        "duplicateVariantValues",
                        "Duplicate variant values"
                    ),
                    tr(
                        "panels",
                        "variantConflictHelp",
                        "Each variant needs a unique combination of property values"
                    )
                ),
            ),
            6.0,
        ));
    }
    Some(rows)
}

impl Shell {
    /// Gives the selected variant another value; one that would make two variants alike is
    /// refused and marked.
    pub(super) fn comp_set_variant(&self, property: &str, text: &str) {
        let value = text.trim();
        let Some(variant) = self.comp_node().filter(|_| !value.is_empty()) else {
            return;
        };
        let result = self.comp_edit(|editor, graph| {
            editor.set_variant_property_value(graph, &variant, &js(property), &js(value))
        });
        self.components.borrow_mut().variant_conflict = result
            .map(|result| conflict_ids(&result))
            .unwrap_or_default();
    }
}

/// The variants a refused change collided with; empty when it was not a conflict.
pub(super) fn conflict_ids(result: &str) -> Vec<JsString> {
    let Ok(result) = serde_json::from_str::<serde_json::Value>(result) else {
        return Vec::new();
    };
    if result["kind"] != "conflict" {
        return Vec::new();
    }
    result["componentIds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(js))
        .collect()
}
