//! The properties of the selected instances and of the nested instances they expose
//! (`ComponentPropertiesSection.vue`, `ExposedInstanceGroup.vue`, `controls/component-props`).

use crate::shell::language::tr;
use std::cmp::Ordering;

use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::types::{ComponentPropertyDefinition, ComponentPropertyType, JsString, SceneNode};

use super::{
    Choice, Choices, CompState, View, children, definitions, gap, id_of, js, kind, name_of,
    node_id, parent_id, parts, row, slots,
};
use crate::CompRow;
use crate::shell::Shell;

/// A property of the instances a group of rows is about: its value, or `None` when they differ.
struct Control {
    definition: ComponentPropertyDefinition,
    value: Option<JsString>,
}

/// The instances a row edits: the selection, or the nested instance `scope` names.
fn instances<'a>(view: &View<'a>, scope: &str) -> Vec<&'a SceneNode> {
    if !scope.is_empty() {
        return view.graph.node(&js(scope)).into_iter().collect();
    }
    if view.selection.iter().all(|node| kind(node) == "INSTANCE") {
        view.selection.clone()
    } else {
        Vec::new()
    }
}

/// The properties all of `instances` have, with the value they share.
fn controls(view: &View<'_>, instances: &[&SceneNode]) -> Vec<Control> {
    let mut sets = instances
        .iter()
        .map(|node| view.graph.component_property_definitions(node));
    let Some(first) = sets.next() else {
        return Vec::new();
    };
    let same = |set: &[ComponentPropertyDefinition]| {
        set.len() == first.len()
            && set
                .iter()
                .zip(&first)
                .all(|(a, b)| a.id == b.id && a.type_ == b.type_)
    };
    if !sets.all(|set| same(&set)) {
        return Vec::new();
    }
    first
        .into_iter()
        .filter(|definition| definition.type_ != ComponentPropertyType::Slot)
        .map(|definition| {
            let mut values = instances
                .iter()
                .map(|node| value_of(view, node, &definition.id));
            let shared = values.next().unwrap_or_default();
            let value = values.all(|value| value == shared).then_some(shared);
            Control { definition, value }
        })
        .collect()
}

fn value_of(view: &View<'_>, node: &SceneNode, property: &JsString) -> JsString {
    view.editor
        .instance_component_property_value(view.graph, &node_id(node), property)
        .ok()
        .flatten()
        .unwrap_or_default()
}

fn control_rows(view: &View<'_>, controls: &[Control], scope: &str, inset: f32) -> Vec<CompRow> {
    controls
        .iter()
        .map(|control| {
            let id = id_of("prop", &[scope, &control.definition.id.spelled()]);
            let value = control.value.as_ref();
            let kind = match control.definition.type_ {
                ComponentPropertyType::Boolean => "switch",
                ComponentPropertyType::Text => "text",
                ComponentPropertyType::InstanceSwap => "swap",
                _ => "select",
            };
            let mut row = row(kind, id, control.definition.name.spelled());
            row.inset = inset;
            row.mixed = value.is_none();
            match control.definition.type_ {
                ComponentPropertyType::Boolean => {
                    row.on = value.is_some_and(|value| *value == js("true"));
                }
                ComponentPropertyType::Text => {
                    row.value = value.map(JsString::spelled).unwrap_or_default().into();
                    if row.mixed {
                        row.placeholder = "—".into();
                    }
                }
                ComponentPropertyType::InstanceSwap => {
                    row.value = value
                        .map(|value| component_label(view.graph, value))
                        .unwrap_or_default()
                        .into();
                    row.placeholder = if row.mixed {
                        tr("panels", "mixed", "Mixed")
                    } else {
                        ""
                    }
                    .into();
                }
                _ => {
                    row.value = value
                        .map_or_else(
                            || tr("panels", "mixed", "Mixed").to_owned(),
                            JsString::spelled,
                        )
                        .into();
                }
            }
            row
        })
        .collect()
}

/// The section's title and rows, when the selected instances have something to set.
pub(super) fn section(view: &View<'_>, state: &CompState) -> Option<(String, Vec<CompRow>)> {
    if view.selection.is_empty() {
        return None;
    }
    let selected = instances(view, "");
    let controls = controls(view, &selected);
    let mut rows = control_rows(view, &controls, "", 0.0);
    let mut only_variants = controls
        .iter()
        .all(|control| control.definition.type_ == ComponentPropertyType::Variant);
    if let Some(instance) = view.single().filter(|node| kind(node) == "INSTANCE") {
        let exposed = view
            .graph
            .exposed_instances(&node_id(instance))
            .unwrap_or_default();
        only_variants &= exposed.is_empty();
        for id in exposed {
            let Some(node) = view.graph.node(&id) else {
                continue;
            };
            let nested = self::controls(view, &[node]);
            if nested.is_empty() {
                continue;
            }
            let id = id.spelled();
            let open = !state.folded.contains(&id);
            let mut head = row("group", id_of("group", &[&id]), name_of(node));
            head.on = open;
            rows.push(gap(head, 4.0));
            if open {
                for (index, row) in control_rows(view, &nested, &id, 16.0)
                    .into_iter()
                    .enumerate()
                {
                    rows.push(gap(row, if index == 0 { 0.0 } else { 4.0 }));
                }
            }
        }
        let slots = slots::instance_rows(view, instance);
        only_variants &= slots.is_empty();
        rows.extend(slots);
    }
    if rows.is_empty() {
        return None;
    }
    for (index, row) in rows.iter_mut().enumerate() {
        if index == 0 {
            row.gap = 0.0;
        } else if row.gap == 0.0 && row.inset == 0.0 && row.kind != "slot" {
            row.gap = 4.0;
        }
    }
    let title = if only_variants {
        tr("panels", "variants", "Variants")
    } else {
        tr("panels", "componentProperties", "Component properties")
    };
    Some((title.to_owned(), rows))
}

/// `swapOptionLabel`: a variant is named with its set.
pub(super) fn component_label(graph: &Graph, id: &JsString) -> String {
    let Some(node) = graph.node(id) else {
        return id.spelled();
    };
    match parent_id(node).and_then(|parent| graph.node(parent)) {
        Some(parent) if kind(parent) == "COMPONENT_SET" => {
            format!("{} / {}", name_of(parent), name_of(node))
        }
        _ => name_of(node),
    }
}

/// A component a swap can choose.
pub(super) struct Swap {
    pub(super) id: JsString,
    pub(super) label: String,
    pub(super) preferred: bool,
    /// The component is no longer in the document.
    pub(super) missing: bool,
}

/// `instanceSwapOptions`: every component that would not end up inside itself under `parents`,
/// the preferred ones first, and the value chosen now even when it is none of them.
pub(super) fn swap_options(
    graph: &Graph,
    preferred: &[JsString],
    value: Option<&JsString>,
    parents: &[JsString],
) -> Vec<Swap> {
    let mut options: Vec<Swap> = graph
        .nodes()
        .filter(|node| kind(node) == "COMPONENT")
        .filter(|node| {
            let id = node_id(node);
            parents
                .iter()
                .all(|parent| graph.can_create_instance(&id, parent))
        })
        .map(|node| {
            let id = node_id(node);
            let listed = |key: Option<&JsString>| key.is_some_and(|key| preferred.contains(key));
            Swap {
                label: component_label(graph, &id),
                preferred: listed(node.component_key.value().and_then(Option::as_ref))
                    || listed(node.source_library_key.value().and_then(Option::as_ref)),
                id,
                missing: false,
            }
        })
        .collect();
    options.sort_by(|a, b| {
        b.preferred
            .cmp(&a.preferred)
            .then_with(|| compare(&a.label, &b.label))
    });
    if let Some(value) = value.filter(|value| !value.0.is_empty())
        && !options.iter().any(|option| option.id == *value)
    {
        options.push(Swap {
            id: value.clone(),
            label: component_label(graph, value),
            preferred: false,
            missing: graph.node(value).is_none(),
        });
    }
    options
}

/// `localeCompare`.
pub(super) fn compare(a: &str, b: &str) -> Ordering {
    locale_compare(&js(a).0, &js(b).0)
        .partial_cmp(&0.0)
        .unwrap_or(Ordering::Equal)
}

/// The choices of an instance's swap, the value chosen now, and the property's name.
pub(super) fn property_swaps(
    view: &View<'_>,
    scope: &str,
    property: &str,
) -> Option<(String, Vec<Swap>, Option<JsString>)> {
    let nodes = instances(view, scope);
    let control = controls(view, &nodes)
        .into_iter()
        .find(|control| control.definition.id == js(property))?;
    let mut parents = Vec::new();
    for node in &nodes {
        for target in view
            .graph
            .find_component_property_targets(&node_id(node), &control.definition.id)
            .unwrap_or_default()
        {
            if let Some(parent) = view.graph.node(&target.node).and_then(parent_id) {
                parents.push(parent.clone());
            }
        }
    }
    let preferred = control
        .definition
        .preferred_values
        .value()
        .map_or(&[][..], Vec::as_slice);
    let options = swap_options(view.graph, preferred, control.value.as_ref(), &parents);
    Some((control.definition.name.spelled(), options, control.value))
}

/// The values of an instance's variant property; one no variant has beside the others is off.
pub(super) fn variant_list(view: &View<'_>, scope: &str, property: &str) -> Option<Choices> {
    let nodes = instances(view, scope);
    let control = controls(view, &nodes)
        .into_iter()
        .find(|control| control.definition.id == js(property))?;
    let main = view
        .graph
        .instance_main_component(&node_id(nodes.first()?))?;
    let main = view.graph.node(&main)?;
    let set = view.graph.node(parent_id(main)?)?;
    let name = &control.definition.name;
    let shared: Vec<&JsString> = definitions(set)
        .iter()
        .filter(|definition| definition.type_ == ComponentPropertyType::Variant)
        .map(|definition| &definition.name)
        .collect();
    let variants: Vec<&SceneNode> = children(view.graph, set)
        .filter(|node| kind(node) == "COMPONENT")
        .collect();
    let mut options: Vec<Choice> = Vec::new();
    if control.value.is_none() {
        options.push(Choice::new("MIXED", tr("panels", "mixed", "Mixed")));
    }
    for value in super::variants::used_values(view.graph, set, name) {
        let available = variants.iter().any(|variant| {
            shared.iter().all(|other| {
                let own = super::variants::value_of(variant, other);
                if *other == name {
                    own == value
                } else {
                    own == super::variants::value_of(main, other)
                }
            })
        });
        let value = value.spelled();
        options.push(Choice {
            label: value.clone(),
            value,
            enabled: available,
        });
    }
    Some(Choices {
        label: name.spelled(),
        options,
        current: Some(
            control
                .value
                .as_ref()
                .map_or_else(|| "MIXED".to_owned(), JsString::spelled),
        ),
    })
}

impl Shell {
    /// The property's name and the instances `id` edits.
    fn comp_property_targets(
        &self,
        scope: &str,
        property: &str,
    ) -> Option<(String, Vec<JsString>)> {
        self.comp_read(|view, _| {
            let nodes = instances(view, scope);
            let control = controls(view, &nodes)
                .into_iter()
                .find(|control| control.definition.id == js(property))?;
            Some((
                control.definition.name.spelled(),
                nodes.iter().map(|node| node_id(node)).collect(),
            ))
        })
    }

    pub(super) fn comp_set_property(&self, scope: &str, property: &str, value: &str) {
        let Some((name, targets)) = self.comp_property_targets(scope, property) else {
            return;
        };
        if value == "MIXED" {
            return;
        }
        let (property, value) = (js(property), js(value));
        self.comp_edit(|editor, graph| match targets.as_slice() {
            [one] => editor.set_instance_component_property(graph, one, &property, &value),
            all => editor.run_batch(graph, &js(&format!("Change {name}")), |editor, graph| {
                for id in all {
                    editor.set_instance_component_property(graph, id, &property, &value)?;
                }
                Ok(())
            }),
        });
    }

    pub(super) fn comp_switch_property(&self, id: &str) {
        let (_, args) = parts(id);
        let [scope, property] = args.as_slice() else {
            return;
        };
        let on = self.comp_read(|view, _| {
            let nodes = instances(view, scope);
            controls(view, &nodes)
                .into_iter()
                .find(|control| control.definition.id == js(property))
                .map(|control| control.value == Some(js("true")))
        });
        if let Some(on) = on {
            self.comp_set_property(scope, property, if on { "false" } else { "true" });
        }
    }

    /// Typed text shows on the instances at once; all of it is one undo step.
    pub(super) fn comp_type_property(&self, id: &str, text: &str) {
        let (_, args) = parts(id);
        let [scope, property] = args.as_slice() else {
            return;
        };
        let Some((name, targets)) = self.comp_property_targets(scope, property) else {
            return;
        };
        let (key, value) = (js(property), js(text));
        let unchanged = self.comp_read(|view, _| {
            Some(targets.iter().all(|id| {
                view.graph
                    .node(id)
                    .is_some_and(|node| value_of(view, node, &key) == value)
            }))
        });
        if unchanged != Some(false) {
            return;
        }
        self.comp_hold(id, &format!("Change {name}"));
        self.comp_edit(|editor, graph| {
            for id in &targets {
                editor.set_instance_component_property(graph, id, &key, &value)?;
            }
            Ok(())
        });
    }
}
