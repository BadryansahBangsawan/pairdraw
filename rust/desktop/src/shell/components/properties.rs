//! A main component's own properties (`ComponentPropertyListSection.vue`, `PropertyRow.vue`,
//! `VariantValueList.vue`, `PropertyBindings.vue`, `controls/component-props/authoring.ts`).

use crate::shell::language::{fill as fill_slots, tr};
use std::collections::HashSet;

use scene_graph::scene::Graph;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReferenceField, ComponentPropertyType, JsString,
    SceneNode,
};
use serde_json::Value;

use super::instance::{Swap, component_label, swap_options};
use super::variants::{conflict_ids, conflicts, used_values, variants_of};
use super::{
    Choice, Choices, CompState, FormView, View, children, definitions, gap, id_of, js, kind,
    menu_item, name_of, node_id, parent_id, property_icon, row, unused_name,
};
use crate::shell::Shell;
use crate::shell::panels::{layer_icon, layer_icon_name};
use crate::{CompMenuItem, CompRow};

/// Where the selected layer's component keeps its properties (`getComponentPropertyAuthoring`).
pub(super) struct Context<'a> {
    pub(super) node: &'a SceneNode,
    pub(super) owner: &'a SceneNode,
    owners: Vec<&'a SceneNode>,
    /// The layer's fields a property can decide.
    pub(super) fields: Vec<String>,
    pub(super) editable: bool,
}

/// A property and the component that holds it: a set, or one of its variants.
pub(super) struct Authored<'a> {
    owner: JsString,
    pub(super) definition: &'a ComponentPropertyDefinition,
}

fn authored(kind: &ComponentPropertyType) -> bool {
    matches!(
        kind,
        ComponentPropertyType::Text
            | ComponentPropertyType::Boolean
            | ComponentPropertyType::InstanceSwap
    )
}

impl<'a> Context<'a> {
    pub(super) fn of(view: &View<'a>) -> Option<Self> {
        let node = view.single()?;
        let found = view
            .editor
            .get_component_property_authoring(view.graph, &node_id(node))
            .ok()?;
        let found: Value = serde_json::from_str(&found).ok()?;
        let list = |key: &str| -> Vec<String> {
            found[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        };
        let owner = view.graph.node(&js(found["ownerId"].as_str()?))?;
        let owners = if kind(node) == "COMPONENT_SET" {
            std::iter::once(owner)
                .chain(variants_of(view.graph, owner))
                .collect()
        } else {
            list("ownerIds")
                .iter()
                .filter_map(|id| view.graph.node(&js(id)))
                .collect()
        };
        Some(Self {
            node,
            owner,
            owners,
            fields: list("fields"),
            editable: found["editable"].as_bool().unwrap_or(false),
        })
    }

    fn set(&self) -> Option<&'a SceneNode> {
        Some(self.owner).filter(|owner| kind(owner) == "COMPONENT_SET")
    }

    /// The text, boolean and swap properties of the component and its set.
    pub(super) fn properties(&self) -> Vec<Authored<'a>> {
        self.owners
            .iter()
            .flat_map(|owner| {
                let id = node_id(owner);
                definitions(owner)
                    .iter()
                    .filter(|definition| authored(&definition.type_))
                    .map(move |definition| Authored {
                        owner: id.clone(),
                        definition,
                    })
            })
            .collect()
    }

    /// The rows of the list: what the owner holds, in its order, then what variants hold.
    fn rows(&self) -> Vec<Authored<'a>> {
        let own = node_id(self.owner);
        let mut rows: Vec<Authored<'a>> = definitions(self.owner)
            .iter()
            .filter(|definition| {
                authored(&definition.type_)
                    || (self.set().is_some() && definition.type_ == ComponentPropertyType::Variant)
            })
            .map(|definition| Authored {
                owner: own.clone(),
                definition,
            })
            .collect();
        rows.extend(
            self.properties()
                .into_iter()
                .filter(|property| property.owner != own),
        );
        rows
    }

    fn find(&self, id: &str) -> Option<Authored<'a>> {
        self.rows()
            .into_iter()
            .find(|property| property.definition.id == js(id))
    }

    /// The nested instances the component could show the properties of.
    fn nested(&self, view: &View<'a>) -> Vec<&'a SceneNode> {
        let sources: Vec<&SceneNode> = match kind(self.node) {
            "COMPONENT_SET" => variants_of(view.graph, self.owner).collect(),
            "COMPONENT" => vec![self.node],
            _ => return Vec::new(),
        };
        let mut seen = HashSet::new();
        sources
            .into_iter()
            .flat_map(|source| {
                view.editor
                    .get_exposable_instances(view.graph, &node_id(source))
            })
            .filter(|id| seen.insert(id.clone()))
            .filter_map(|id| view.graph.node(&id))
            .collect()
    }

    /// The components a swap property can start with.
    fn swaps(&self, view: &View<'a>, property: Option<&Authored<'a>>) -> Vec<Swap> {
        let mut parents: Vec<JsString> = property
            .map(|property| bindings(view, property))
            .unwrap_or_default()
            .iter()
            .filter_map(|binding| parent_id(binding.node).cloned())
            .collect();
        let owners: Vec<&SceneNode> = match self.set() {
            Some(set) => variants_of(view.graph, set).collect(),
            None => self.owners.clone(),
        };
        parents.extend(
            owners
                .into_iter()
                .filter(|owner| kind(owner) == "COMPONENT")
                .map(node_id),
        );
        let definition = property.map(|property| property.definition);
        swap_options(
            view.graph,
            definition
                .and_then(|definition| definition.preferred_values.value())
                .map_or(&[], Vec::as_slice),
            definition.map(|definition| &definition.default_value),
            &parents,
        )
    }

    /// The names the text, boolean and swap properties have.
    pub(super) fn taken(&self) -> HashSet<String> {
        self.properties()
            .iter()
            .map(|property| property.definition.name.spelled())
            .collect()
    }
}

fn is_owner(node: &SceneNode) -> bool {
    matches!(kind(node), "COMPONENT" | "COMPONENT_SET")
}

/// A layer a property decides, and the variant it is in.
struct Binding<'a> {
    node: &'a SceneNode,
    field: String,
    variant: Option<&'a SceneNode>,
}

fn bindings<'a>(view: &View<'a>, property: &Authored<'_>) -> Vec<Binding<'a>> {
    let found = view.editor.get_component_property_bindings(
        view.graph,
        &property.owner,
        &property.definition.id,
    );
    let Ok(Value::Array(found)) = serde_json::from_str(&found) else {
        return Vec::new();
    };
    found
        .iter()
        .filter_map(|binding| {
            let node = view.graph.node(&js(binding["nodeId"].as_str()?))?;
            Some(Binding {
                node,
                field: binding["field"].as_str()?.to_owned(),
                variant: variant_around(view.graph, node),
            })
        })
        .collect()
}

/// The variant a layer is in.
fn variant_around<'g>(graph: &'g Graph, node: &'g SceneNode) -> Option<&'g SceneNode> {
    let mut current = Some(node);
    while let Some(node) = current {
        let parent = parent_id(node).and_then(|parent| graph.node(parent));
        if kind(node) == "COMPONENT" && parent.is_some_and(|parent| kind(parent) == "COMPONENT_SET")
        {
            return Some(node);
        }
        current = parent;
    }
    None
}

/// Where a layer sits in its variant: the kind, name and place among its likes of each layer on
/// the way down (`bindingPath`).
fn path_in(graph: &Graph, node: &SceneNode, variant: &SceneNode) -> String {
    let mut path = Vec::new();
    let mut current = Some(node);
    while let Some(node) = current {
        if node.id.value() == variant.id.value() {
            break;
        }
        let parent = parent_id(node).and_then(|parent| graph.node(parent));
        let place = parent.map_or(0, |parent| {
            children(graph, parent)
                .filter(|peer| kind(peer) == kind(node) && peer.name.value() == node.name.value())
                .position(|peer| peer.id.value() == node.id.value())
                .unwrap_or_default()
        });
        path.push(format!(
            "{}\u{1e}{}\u{1e}{place}",
            kind(node),
            name_of(node)
        ));
        current = parent;
    }
    path.reverse();
    path.join("\u{1d}")
}

/// The same layer of several variants is one group.
fn grouped<'a>(view: &View<'a>, property: &Authored<'_>) -> Vec<(String, Vec<Binding<'a>>)> {
    let mut groups: Vec<(String, Vec<Binding<'a>>)> = Vec::new();
    for binding in bindings(view, property) {
        let key = match binding.variant {
            Some(variant) => format!(
                "{}:{}",
                binding.field,
                path_in(view.graph, binding.node, variant)
            ),
            None => node_id(binding.node).spelled(),
        };
        match groups.iter_mut().find(|(held, _)| *held == key) {
            Some((_, list)) => list.push(binding),
            None => groups.push((key, vec![binding])),
        }
    }
    groups
}

/// The property's value as the list shows it.
fn value_label(view: &View<'_>, property: &Authored<'_>) -> String {
    let definition = property.definition;
    match definition.type_ {
        ComponentPropertyType::Boolean => if definition.default_value == js("true") {
            tr("panels", "propertyOn", "On")
        } else {
            tr("panels", "propertyOff", "Off")
        }
        .to_owned(),
        ComponentPropertyType::InstanceSwap => {
            component_label(view.graph, &definition.default_value)
        }
        ComponentPropertyType::Variant => {
            let values: Vec<String> = view
                .editor
                .get_variant_options(view.graph, &property.owner, &definition.id)
                .iter()
                .map(JsString::spelled)
                .collect();
            values.join(", ")
        }
        _ => definition.default_value.spelled(),
    }
}

pub(super) fn section(view: &View<'_>, state: &CompState) -> Option<(bool, Vec<CompRow>)> {
    if !view.single().is_some_and(is_owner) {
        return None;
    }
    let context = Context::of(view)?;
    let mut rows = Vec::new();
    if let Some(set) = context.set() {
        for (index, (label, ids)) in conflicts(view.graph, set).into_iter().enumerate() {
            let mut warning = row(
                "warning",
                id_of("select-variants", &[&index.to_string()]),
                fill_slots(
                    tr(
                        "panels",
                        "variantsShareValues",
                        "{count} variants share {values}",
                    ),
                    &[("count", &ids.len().to_string()), ("values", &label)],
                ),
            );
            warning.detail = tr("panels", "selectVariants", "Select").into();
            rows.push(gap(warning, if index == 0 { 0.0 } else { 6.0 }));
        }
    }
    let own = node_id(context.owner);
    for property in context.rows() {
        let id = property.definition.id.spelled();
        let mut line = row("property", id.as_str(), property.definition.name.spelled());
        line.value = value_label(view, &property).into();
        line.icon = property_icon(&property.definition.type_);
        line.enabled = context.editable;
        line.on = property.owner == own;
        line.open = state.form == Some(super::Form::Property(id));
        rows.push(line);
    }
    let exposed: Vec<&SceneNode> = context
        .nested(view)
        .into_iter()
        .filter(|node| node.is_exposed_instance.value() == Some(&true))
        .collect();
    if !exposed.is_empty() {
        let label = row(
            "note",
            "",
            tr("panels", "nestedInstances", "Nested instances"),
        );
        rows.push(gap(label, if rows.is_empty() { 0.0 } else { 6.0 }));
        for (index, node) in exposed.iter().enumerate() {
            let mut line = row("nested", node_id(node).spelled(), name_of(node));
            line.enabled = context.editable;
            rows.push(gap(line, if index == 0 { 2.0 } else { 0.0 }));
        }
    }
    Some((context.editable, rows))
}

/// The + of the section: the kinds of property, then the nested instances.
pub(super) fn create_menu(view: &View<'_>) -> Option<Vec<CompMenuItem>> {
    let context = Context::of(view)?;
    let mut items = vec![
        menu_item(
            id_of("create", &["TEXT"]),
            tr("panels", "componentPropertyText", "Text"),
            "type",
        ),
        menu_item(
            id_of("create", &["BOOLEAN"]),
            tr("panels", "componentPropertyBoolean", "Boolean"),
            "eye",
        ),
        menu_item(
            id_of("create", &["INSTANCE_SWAP"]),
            tr("panels", "componentPropertySwap", "Instance swap"),
            "component",
        ),
    ];
    if context.set().is_some() {
        items.push(menu_item(
            id_of("create", &["VARIANT"]),
            tr("panels", "componentPropertyVariant", "Variant"),
            "diamond",
        ));
    }
    if !context.nested(view).is_empty() {
        items.push(CompMenuItem::default());
        items.push(menu_item(
            "nested",
            &format!("{}…", tr("panels", "nestedInstances", "Nested instances")),
            "component",
        ));
    }
    Some(items)
}

/// A property's settings.
pub(super) fn form(view: &View<'_>, state: &CompState, id: &str) -> Option<FormView> {
    let context = Context::of(view)?;
    let property = context.find(id)?;
    let definition = property.definition;
    let name = definition.name.spelled();
    let mut rows = vec![row(
        "label",
        "",
        tr("panels", "componentPropertyName", "Name"),
    )];
    let mut field = row(
        "field",
        id_of("property-name", &[id]),
        tr("panels", "componentPropertyName", "Name"),
    );
    field.value = name.as_str().into();
    field.enabled = context.editable;
    rows.push(field);
    if definition.type_ == ComponentPropertyType::Variant {
        rows.push(gap(
            row("label", "", tr("panels", "variantValues", "Values")),
            12.0,
        ));
        value_rows(view, state, &context, &property, &mut rows);
    } else {
        rows.push(gap(
            row(
                "label",
                "",
                tr("panels", "componentPropertyDefault", "Default value"),
            ),
            12.0,
        ));
        let kind = match definition.type_ {
            ComponentPropertyType::Boolean => "wide-switch",
            ComponentPropertyType::Text => "field",
            _ => "wide-select",
        };
        let mut value = row(
            kind,
            id_of("default", &[id]),
            tr("panels", "componentPropertyDefault", "Default value"),
        );
        value.on = definition.default_value == js("true");
        value.enabled = context.editable;
        value.value = if definition.type_ == ComponentPropertyType::InstanceSwap {
            component_label(view.graph, &definition.default_value)
        } else {
            definition.default_value.spelled()
        }
        .into();
        rows.push(value);
        let groups = grouped(view, &property);
        if !groups.is_empty() {
            rows.push(gap(
                row("label", "", tr("panels", "layers", "Layers")),
                12.0,
            ));
            layer_rows(view, state, &context, &groups, &mut rows);
        }
    }
    let mut form = FormView::new(name, rows);
    form.icon = Some((property_icon(&definition.type_), 0));
    form.delete = Some(context.editable);
    Some(form)
}

fn value_rows(
    view: &View<'_>,
    state: &CompState,
    context: &Context<'_>,
    property: &Authored<'_>,
    rows: &mut Vec<CompRow>,
) {
    let id = property.definition.id.spelled();
    let name = property.definition.name.spelled();
    let values =
        view.editor
            .get_variant_options(view.graph, &property.owner, &property.definition.id);
    for (index, value) in values.iter().enumerate() {
        let value = value.spelled();
        let mut line = row(
            "value",
            id_of("value", &[&id, &value]),
            format!("{name}: {value}"),
        );
        line.value = value.as_str().into();
        line.detail = fill_slots(
            tr("panels", "removeVariantValue", "Remove {value}"),
            &[("value", &value)],
        )
        .into();
        line.enabled = context.editable;
        line.on = context.editable && values.len() > 1;
        rows.push(gap(line, if index == 0 { 0.0 } else { 4.0 }));
        if state.replacing.as_ref() == Some(&value) {
            let label = fill_slots(
                tr("panels", "moveVariantsTo", "Move variants with {value} to"),
                &[("value", &value)],
            );
            let inset = |mut row: CompRow| {
                row.inset = 20.0;
                gap(row, 4.0)
            };
            rows.push(inset(row("note", "", label.as_str())));
            rows.push(inset(row(
                "wide-select",
                id_of("value-move", &[&value]),
                label.as_str(),
            )));
            if state.replace_conflict {
                let mut warning = row(
                    "note",
                    "",
                    tr(
                        "panels",
                        "duplicateVariantValues",
                        "Duplicate variant values",
                    ),
                );
                warning.invalid = true;
                rows.push(inset(warning));
            }
        }
    }
    let mut add = row(
        "value-add",
        id_of("value-add", &[&id]),
        tr("panels", "addVariantValue", "Add value"),
    );
    add.enabled = context.editable;
    rows.push(gap(add, 4.0));
}

fn layer_rows(
    view: &View<'_>,
    state: &CompState,
    context: &Context<'_>,
    groups: &[(String, Vec<Binding<'_>>)],
    rows: &mut Vec<CompRow>,
) {
    let total = context
        .set()
        .map_or(0, |set| variants_of(view.graph, set).count());
    let glyph = |node: &SceneNode| layer_icon(layer_icon_name(node)).unwrap_or_default();
    let binding_row = |binding: &Binding<'_>, inset: f32| {
        let id = node_id(binding.node).spelled();
        let name = name_of(binding.node);
        let variant = binding.variant.map(name_of);
        let mut line = row(
            "layer",
            id.as_str(),
            variant
                .as_ref()
                .map_or_else(|| name.clone(), |variant| format!("{variant}: {name}")),
        );
        line.value = variant
            .map_or_else(|| name.clone(), |variant| format!("{variant} / {name}"))
            .into();
        line.icon = glyph(binding.node);
        line.detail = id_of("unbind", &[&id, &binding.field]).into();
        line.enabled = context.editable;
        line.inset = inset;
        line
    };
    for (index, (key, list)) in groups.iter().enumerate() {
        let above = if index == 0 { 0.0 } else { 2.0 };
        let [first, _, ..] = list.as_slice() else {
            rows.extend(
                list.iter()
                    .map(|binding| gap(binding_row(binding, 0.0), above)),
            );
            continue;
        };
        let mut head = row("layers", id_of("bindings", &[key]), name_of(first.node));
        head.icon = glyph(first.node);
        head.on = state.unfolded.contains(key);
        head.detail = if list.len() == total {
            tr("panels", "allVariants", "All variants").to_owned()
        } else {
            fill_slots(
                tr("panels", "usedInVariants", "{count} of {total} variants"),
                &[
                    ("count", &list.len().to_string()),
                    ("total", &total.to_string()),
                ],
            )
        }
        .into();
        let open = head.on;
        rows.push(gap(head, above));
        if open {
            for (index, binding) in list.iter().enumerate() {
                let above = if index == 0 { 0.0 } else { 4.0 };
                rows.push(gap(binding_row(binding, 12.0), above));
            }
        }
    }
}

/// Which nested instances show their properties on the component's instances.
pub(super) fn nested_form(view: &View<'_>) -> Option<FormView> {
    let context = Context::of(view)?;
    let rows: Vec<CompRow> = context
        .nested(view)
        .into_iter()
        .enumerate()
        .map(|(index, node)| {
            let available = view.graph.instance_exposure_issue(node).is_none();
            let mut line = row(
                "expose",
                id_of("expose", &[&node_id(node).spelled()]),
                name_of(node),
            );
            line.on = node.is_exposed_instance.value() == Some(&true);
            line.enabled = context.editable && available;
            if !available {
                line.detail = tr(
                    "panels",
                    "nothingToExpose",
                    "Its component has no properties to expose",
                )
                .into();
            }
            gap(line, if index == 0 { 0.0 } else { 2.0 })
        })
        .collect();
    if rows.is_empty() {
        return None;
    }
    let mut form = FormView::new(tr("panels", "nestedInstances", "Nested instances"), rows);
    form.width = 260.0;
    form.padding = 6.0;
    Some(form)
}

/// The components a swap property can start with.
pub(super) fn default_list(view: &View<'_>, id: &str) -> Option<Choices> {
    let context = Context::of(view)?;
    let property = context.find(id)?;
    Some(Choices {
        label: tr("panels", "componentPropertyDefault", "Default value").to_owned(),
        options: context
            .swaps(view, Some(&property))
            .into_iter()
            .map(|swap| Choice::new(swap.id.spelled(), swap.label))
            .collect(),
        current: Some(property.definition.default_value.spelled()),
    })
}

/// The values the variants of a removed value can move to.
pub(super) fn move_list(view: &View<'_>, property: &str, value: &str) -> Option<Choices> {
    let context = Context::of(view)?;
    let property = context.find(property)?;
    Some(Choices {
        label: fill_slots(
            tr("panels", "moveVariantsTo", "Move variants with {value} to"),
            &[("value", value)],
        ),
        options: view
            .editor
            .get_variant_options(view.graph, &property.owner, &property.definition.id)
            .iter()
            .map(JsString::spelled)
            .filter(|other| other != value)
            .map(|other| Choice::new(other.clone(), other))
            .collect(),
        current: None,
    })
}

fn field_of(field: &str) -> Option<ComponentPropertyReferenceField> {
    match field {
        "TEXT" => Some(ComponentPropertyReferenceField::Text),
        "VISIBLE" => Some(ComponentPropertyReferenceField::Visible),
        "INSTANCE_SWAP" => Some(ComponentPropertyReferenceField::InstanceSwap),
        _ => None,
    }
}

impl Shell {
    /// The component that holds a property, and its kind and name.
    fn comp_property(&self, id: &str) -> Option<(JsString, ComponentPropertyDefinition)> {
        self.comp_read(|view, _| {
            let property = Context::of(view)?.find(id)?;
            Some((property.owner, property.definition.clone()))
        })
    }

    pub(super) fn comp_create_property(&self, wanted: &str) {
        let (type_, label) = match wanted {
            "TEXT" => (ComponentPropertyType::Text, "Text"),
            "BOOLEAN" => (ComponentPropertyType::Boolean, "Boolean"),
            "INSTANCE_SWAP" => (ComponentPropertyType::InstanceSwap, "Instance swap"),
            _ => {
                self.comp_create_variant_property();
                return;
            }
        };
        let Some((owner, name, value)) = self.comp_read(|view, _| {
            let context = Context::of(view)?;
            let name = unused_name(label, &context.taken());
            let value = match type_ {
                ComponentPropertyType::Boolean => js("true"),
                ComponentPropertyType::Text => js(&name),
                _ => context
                    .swaps(view, None)
                    .into_iter()
                    .next()
                    .map(|swap| swap.id)
                    .unwrap_or_default(),
            };
            Some((node_id(context.owner), name, value))
        }) else {
            return;
        };
        self.comp_edit(|editor, graph| {
            editor.create_component_property(graph, &owner, &js(&name), type_, &value)
        });
    }

    fn comp_create_variant_property(&self) {
        let Some((set, name)) = self.comp_read(|view, _| {
            let set = Context::of(view)?.set()?;
            let name = (1..)
                .map(|index| format!("Property {index}"))
                .find(|name| {
                    !definitions(set)
                        .iter()
                        .any(|definition| definition.name == js(name))
                })?;
            Some((node_id(set), name))
        }) else {
            return;
        };
        self.comp_edit(|editor, graph| {
            editor.add_property_definition(
                graph,
                &set,
                &js(&name),
                ComponentPropertyType::Variant,
                &js("Default"),
            )
        });
    }

    pub(super) fn comp_rename_property(&self, id: &str, text: &str) {
        let name = text.trim();
        let Some((owner, definition)) = self.comp_property(id) else {
            return;
        };
        if name.is_empty() || definition.name == js(name) {
            return;
        }
        let (id, name) = (js(id), js(name));
        self.comp_edit(|editor, graph| {
            if definition.type_ == ComponentPropertyType::Variant {
                editor.rename_property_definition(graph, &owner, &id, &name)
            } else {
                editor.rename_component_property(graph, &owner, &id, &name)
            }
        });
    }

    pub(super) fn comp_set_default(&self, id: &str, value: &str) {
        let Some((owner, definition)) = self.comp_property(id) else {
            return;
        };
        if definition.default_value == js(value) {
            return;
        }
        self.comp_edit(|editor, graph| {
            editor.set_component_property_default(graph, &owner, &js(id), &js(value))
        });
    }

    pub(super) fn comp_switch_default(&self, id: &str) {
        if let Some((_, definition)) = self.comp_property(id) {
            let on = definition.default_value == js("true");
            self.comp_set_default(id, if on { "false" } else { "true" });
        }
    }

    pub(super) fn comp_delete_property(&self) {
        let Some(id) = self.comp_form_id() else {
            return;
        };
        let Some((owner, definition)) = self.comp_property(&id) else {
            return;
        };
        self.comp_edit(|editor, graph| {
            if definition.type_ == ComponentPropertyType::Variant {
                editor.remove_property_definition(graph, &owner, &js(&id))
            } else {
                editor.delete_component_property(graph, &owner, &js(&id))
            }
        });
    }

    pub(super) fn comp_rename_value(&self, property: &str, value: &str, text: &str) {
        let next = text.trim();
        let Some((set, _)) = self.comp_property(property) else {
            return;
        };
        if next.is_empty() || next == value {
            return;
        }
        self.comp_edit(|editor, graph| {
            editor.rename_variant_value(graph, &set, &js(property), &js(value), &js(next))
        });
    }

    pub(super) fn comp_add_value(&self, property: &str, text: &str) {
        let value = text.trim();
        let Some((set, _)) = self.comp_property(property).filter(|_| !value.is_empty()) else {
            return;
        };
        self.comp_edit(|editor, graph| {
            editor.add_variant_value(graph, &set, &js(property), &js(value))
        });
    }

    /// Removes a value; variants that use it need another one first.
    pub(super) fn comp_remove_value(&self, value: &str, replacement: Option<&str>) {
        let Some(id) = self.comp_form_id() else {
            return;
        };
        let Some((set, definition)) = self.comp_property(&id) else {
            return;
        };
        let used = self.comp_read(|view, _| {
            let node = view.graph.node(&set)?;
            Some(used_values(view.graph, node, &definition.name).contains(&js(value)))
        });
        if replacement.is_none() && used == Some(true) {
            let mut state = self.components.borrow_mut();
            state.replacing = Some(value.to_owned());
            state.replace_conflict = false;
            return;
        }
        let replacement = replacement.map(js);
        let result = self.comp_edit(|editor, graph| {
            editor.remove_variant_value(graph, &set, &js(&id), &js(value), replacement.as_ref())
        });
        let conflict = result
            .as_deref()
            .is_some_and(|result| !conflict_ids(result).is_empty() || is_kind(result, "conflict"));
        let changed = result
            .as_deref()
            .is_some_and(|result| is_kind(result, "changed"));
        let mut state = self.components.borrow_mut();
        state.replace_conflict = conflict;
        if changed {
            state.replacing = None;
        }
    }

    /// Drops a value of the open property at another place in its list.
    pub(in crate::shell) fn comp_move_value(&mut self, source: &str, target: &str, before: bool) {
        let Some(id) = self.comp_form_id() else {
            return;
        };
        let Some((set, _)) = self.comp_property(&id) else {
            return;
        };
        let Some(mut values) = self
            .comp_read(|view, _| Some(view.editor.get_variant_options(view.graph, &set, &js(&id))))
        else {
            return;
        };
        let place = |value: &str| values.iter().position(|held| *held == js(value));
        let (Some(from), Some(over)) = (place(source), place(target)) else {
            return;
        };
        let to = crate::shell::reorder::destination_index(from, over, before);
        if to == from {
            return;
        }
        let moved = values.remove(from);
        values.insert(to.min(values.len()), moved);
        self.comp_edit(|editor, graph| {
            editor.reorder_variant_values(graph, &set, &js(&id), &values)
        });
        self.after_panel_edit();
    }

    /// Drops a property at another place among those its owner holds.
    pub(in crate::shell) fn comp_move_property(
        &mut self,
        source: &str,
        target: &str,
        before: bool,
    ) {
        let Some((owner, ids)) = self.comp_read(|view, _| {
            let context = Context::of(view)?;
            let owner = node_id(context.owner);
            let ids: Vec<JsString> = context
                .rows()
                .iter()
                .filter(|property| property.owner == owner)
                .map(|property| property.definition.id.clone())
                .collect();
            Some((owner, ids))
        }) else {
            return;
        };
        let place = |id: &str| ids.iter().position(|held| *held == js(id));
        let (Some(from), Some(over)) = (place(source), place(target)) else {
            return;
        };
        let to = crate::shell::reorder::destination_index(from, over, before);
        if to == from {
            return;
        }
        self.comp_edit(|editor, graph| {
            editor.move_component_property(graph, &owner, &js(source), to as f64)
        });
        self.after_panel_edit();
    }

    pub(super) fn comp_select_conflict(&mut self, index: &str) {
        let ids = self.comp_read(|view, _| {
            let set = Context::of(view)?.set()?;
            let index: usize = index.parse().ok()?;
            let (_, ids) = conflicts(view.graph, set).into_iter().nth(index)?;
            Some(ids)
        });
        if let Some(ids) = ids {
            self.comp_edit(|editor, graph| editor.select(graph, &ids, false));
        }
    }

    pub(super) fn comp_expose(&self, node: &str, exposed: Option<bool>) {
        let node = js(node);
        self.comp_edit(|editor, graph| {
            let exposed = exposed.unwrap_or_else(|| {
                graph
                    .node(&node)
                    .is_some_and(|node| node.is_exposed_instance.value() != Some(&true))
            });
            editor.set_instance_exposed(graph, &node, exposed)
        });
    }

    /// Links a layer's field to a property, or lets go of the one it follows.
    pub(super) fn comp_bind(&self, node: &str, field: &str, property: Option<&str>) {
        let Some(field) = field_of(field) else { return };
        let property = property.map(js);
        self.comp_edit(|editor, graph| {
            editor.bind_component_property(graph, &js(node), field, property.as_ref())
        });
    }
}

fn is_kind(result: &str, kind: &str) -> bool {
    serde_json::from_str::<Value>(result).is_ok_and(|result| result["kind"] == kind)
}
