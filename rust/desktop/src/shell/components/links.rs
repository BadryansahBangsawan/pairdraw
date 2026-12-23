//! What decides a layer's field: a component property or a variable (`FieldBindingPicker.vue`,
//! `PropertyBindButton.vue`, `PropertyBoundField.vue`, `VariableBoundRow.vue`,
//! `usePropertyBinding.ts`).

use crate::shell::language::{fill as fill_slots, tr};
use core_editor::e7::Scope;
use scene_graph::scene::variables::{Fallback, VarType, VarValue};
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReferenceField, ComponentPropertyType, JsString,
    NodeField, NodePatch, SceneNode, Slot,
};

use super::picker::Item;
use super::properties::Context;
use super::{
    View, gap, id_of, js, kind, menu_item, name_of, node_id, property_icon, row, unused_name,
};
use crate::shell::Shell;
use crate::shell::panels::{icon, number_text};
use crate::{Comp, CompMenuItem, CompRow};

/// A field of a layer that a property or a variable can decide.
struct LinkField {
    id: &'static str,
    reference: ComponentPropertyReferenceField,
    property: ComponentPropertyType,
    /// The field a variable binds, and the variables it takes.
    path: &'static str,
    variables: &'static [VarType],
    /// The field's name, and its name on the row that shows what it follows.
    name: (&'static str, &'static str),
    row_name: (&'static str, &'static str),
    undo: &'static str,
}

const TEXT: LinkField = LinkField {
    id: "TEXT",
    reference: ComponentPropertyReferenceField::Text,
    property: ComponentPropertyType::Text,
    path: "text",
    variables: &[VarType::String, VarType::Float],
    name: ("textContent", "Text content"),
    row_name: ("content", "Content"),
    undo: "Bind text content",
};
const VISIBLE: LinkField = LinkField {
    id: "VISIBLE",
    reference: ComponentPropertyReferenceField::Visible,
    property: ComponentPropertyType::Boolean,
    path: "visible",
    variables: &[VarType::Boolean, VarType::String],
    name: ("layerVisibility", "Visibility"),
    row_name: ("layerVisibility", "Visibility"),
    undo: "Bind visibility",
};
const SWAP: LinkField = LinkField {
    id: "INSTANCE_SWAP",
    reference: ComponentPropertyReferenceField::InstanceSwap,
    property: ComponentPropertyType::InstanceSwap,
    path: "",
    variables: &[],
    name: ("nestedInstance", "Instance"),
    row_name: ("nestedInstance", "Instance"),
    undo: "",
};

fn field(id: &str) -> Option<LinkField> {
    [TEXT, VISIBLE, SWAP]
        .into_iter()
        .find(|field| field.id == id)
}

/// How a field of the selected layer stands to its component's properties.
struct Link<'a> {
    context: Context<'a>,
    /// The property the field follows.
    bound: Option<&'a ComponentPropertyDefinition>,
}

/// `None` for a layer whose field no property can decide.
fn link<'a>(view: &View<'a>, field: &LinkField) -> Option<Link<'a>> {
    let context = Context::of(view)?;
    if !context.fields.iter().any(|id| id == field.id) {
        return None;
    }
    let id = context
        .node
        .component_property_references
        .value()
        .into_iter()
        .flatten()
        .find(|reference| reference.field == field.reference)
        .map(|reference| reference.property_id.clone());
    let bound = id.and_then(|id| {
        context
            .properties()
            .into_iter()
            .map(|property| property.definition)
            .find(|definition| definition.id == id)
    });
    Some(Link { context, bound })
}

impl<'a> Link<'a> {
    fn compatible(&self, field: &LinkField) -> Vec<&'a ComponentPropertyDefinition> {
        self.context
            .properties()
            .into_iter()
            .map(|property| property.definition)
            .filter(|definition| definition.type_ == field.property)
            .collect()
    }

    /// A name no property has yet, from the layer's own.
    fn suggested_name(&self, field: &LinkField) -> String {
        let name = name_of(self.context.node);
        let name = name.trim();
        let stem = match name {
            "" => field.name.1.to_owned(),
            name if field.id == VISIBLE.id => format!("Show {name}"),
            name => name.to_owned(),
        };
        unused_name(&stem, &self.context.taken())
    }
}

/// The variable a field follows.
fn variable_of(node: &SceneNode, field: &LinkField) -> Option<JsString> {
    node.bound_variables
        .value()?
        .0
        .iter()
        .find(|(path, _)| *path == js(field.path))
        .map(|(_, id)| id.clone())
}

/// `variableText`: what a variable holds for the layer.
fn variable_text(view: &View<'_>, node: &JsString, variable: &JsString) -> Option<String> {
    match view
        .graph
        .resolve_variable_for_node(node, variable, Fallback::Active)?
    {
        VarValue::Str(text) => Some(text.spelled()),
        VarValue::Bool(on) => Some(on.to_string()),
        VarValue::Num(number) if number.is_finite() => Some(number_text(number)),
        _ => None,
    }
}

fn variable_icon(type_: VarType) -> &'static str {
    match type_ {
        VarType::Color => "palette",
        VarType::Float => "hash",
        VarType::String => "type",
        VarType::Boolean => "toggle-left",
    }
}

/// The rows that say what a field follows, in place of its value.
fn bound_rows(view: &View<'_>, field: &LinkField, last: f32) -> Vec<CompRow> {
    let Some(node) = view.single() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    let row_name = tr("panels", field.row_name.0, field.row_name.1);
    let mut push = |mut bound: CompRow| {
        let above = if rows.is_empty() { 0.0 } else { last };
        rows.push(gap(row("label", "", row_name), above));
        bound.detail = row_name.into();
        rows.push(bound);
    };
    if let Some(link) = link(view, field)
        && let Some(definition) = link.bound
    {
        let mut bound = row(
            "bound",
            id_of("detach", &[field.id]),
            definition.name.spelled(),
        );
        bound.icon = property_icon(&definition.type_);
        bound.tone = 1;
        bound.enabled = link.context.editable;
        push(bound);
    }
    if let Some(id) = variable_of(node, field) {
        let variable = view.graph.vars().variables().get(&id);
        let mut bound = row(
            "bound",
            id_of("detach-variable", &[field.id]),
            variable.map_or_else(|| id.spelled(), |variable| variable.name.spelled()),
        );
        bound.icon = icon(variable.map_or("type", |variable| variable_icon(variable.type_)));
        bound.tone = if variable.is_some() { 4 } else { 5 };
        bound.value = variable
            .and_then(|_| variable_text(view, &node_id(node), &id))
            .unwrap_or_default()
            .into();
        push(bound);
    }
    rows
}

/// Shows the panel's link buttons and the rows of the fields that follow something.
pub(super) fn show(comp: &Comp<'_>, view: &View<'_>) {
    let node = view.single();
    let text = node.is_some_and(|node| kind(node) == "TEXT");
    let content = link(view, &TEXT);
    let visible = link(view, &VISIBLE);
    let swap = link(view, &SWAP);
    let available = content.is_some() || visible.is_some();
    let editable = [&content, &visible, &swap]
        .into_iter()
        .flatten()
        .all(|link| link.context.editable);
    comp.set_link_editable(editable);
    comp.set_can_link_content(text);
    comp.set_can_link_visible(visible.is_some());
    comp.set_link_content_label(
        if available {
            tr(
                "panels",
                "applyVariableOrProperty",
                "Apply variable/property",
            )
        } else {
            tr(
                "panels",
                "applyVariableToTextContent",
                "Apply variable to text content",
            )
        }
        .into(),
    );
    comp.set_can_link_swap(swap.as_ref().is_some_and(|link| link.bound.is_none()));
    comp.set_swap_property(
        swap.and_then(|link| link.bound)
            .map(|definition| definition.name.spelled())
            .unwrap_or_default()
            .into(),
    );
    comp.set_can_swap(node.is_some_and(|node| {
        kind(node) == "INSTANCE"
            && core_editor::assert_node_editable(view.graph, &node_id(node)).is_ok()
    }));
    comp.set_visible_followed(node.is_some_and(|node| variable_of(node, &VISIBLE).is_some()));
    let content = if text {
        bound_rows(view, &TEXT, 6.0)
    } else {
        Vec::new()
    };
    super::sync_rows(comp.get_content_rows(), content, |rows| {
        comp.set_content_rows(rows);
    });
    super::sync_rows(
        comp.get_visible_rows(),
        bound_rows(view, &VISIBLE, 6.0),
        |rows| comp.set_visible_rows(rows),
    );
}

/// What the button that links an instance's swap offers.
pub(super) fn swap_menu(view: &View<'_>) -> Option<Vec<CompMenuItem>> {
    let link = link(view, &SWAP)?;
    let mut items = vec![menu_item(
        "swap-create",
        tr("panels", "createComponentProperty", "Create property…"),
        "plus",
    )];
    let compatible = link.compatible(&SWAP);
    if !compatible.is_empty() {
        items.push(CompMenuItem::default());
        items.push(CompMenuItem {
            label: tr("panels", "properties", "Properties").into(),
            heading: true,
            ..CompMenuItem::default()
        });
        items.extend(compatible.into_iter().map(|definition| {
            menu_item(
                id_of("swap-bind", &[&definition.id.spelled()]),
                &definition.name.spelled(),
                "component",
            )
        }));
    }
    Some(items)
}

/// What the property an instance's swap follows offers.
pub(super) fn chip_menu(view: &View<'_>) -> Option<Vec<CompMenuItem>> {
    let link = link(view, &SWAP)?;
    let mut detach = menu_item(
        id_of("detach", &[SWAP.id]),
        tr("panels", "detachComponentProperty", "Detach property"),
        "unlink",
    );
    detach.enabled = link.context.editable;
    Some(vec![
        menu_item(
            "go-to-property",
            tr("panels", "goToComponentProperty", "Go to property"),
            "crosshair",
        ),
        detach,
    ])
}

/// The list a field links from: the component's properties, then the variables it takes.
pub(super) struct Sources {
    pub(super) title: &'static str,
    pub(super) items: Vec<Item>,
    pub(super) current: Option<String>,
    pub(super) footer: Vec<CompMenuItem>,
}

const PROPERTY: &str = "property:";

pub(super) fn sources(view: &View<'_>, id: &str) -> Option<Sources> {
    let field = field(id)?;
    let node = view.single()?;
    let id = node_id(node);
    let link = link(view, &field);
    let editable = link.as_ref().is_some_and(|link| link.context.editable);
    let bound = link.as_ref().and_then(|link| link.bound);
    let mut items = Vec::new();
    if let Some(link) = &link {
        let group = fill_slots(
            tr("panels", "propertiesInComponent", "Properties in {name}"),
            &[("name", &name_of(link.context.owner))],
        );
        items.extend(link.compatible(&field).into_iter().map(|definition| {
            let mut item = Item::new(
                format!("{PROPERTY}{}", definition.id.spelled()),
                definition.name.spelled(),
            );
            item.group = Some(group.clone());
            item.trailing = definition.default_value.spelled();
            item.icon = Some(match field.property {
                ComponentPropertyType::Boolean => ("eye", 0),
                _ => ("type", 0),
            });
            item.enabled = link.context.editable;
            item
        }));
    }
    let collections = view.graph.vars().collections();
    for variable in view.graph.vars().variables().values() {
        if variable.is_deleted() || !field.variables.contains(&variable.type_) {
            continue;
        }
        let mut item = Item::new(variable.id.spelled(), variable.name.spelled());
        item.group = collections
            .get(&variable.collection_id)
            .map(|collection| collection.name.spelled());
        item.trailing = variable_text(view, &id, &variable.id).unwrap_or_default();
        item.icon = Some((variable_icon(variable.type_), 0));
        item.enabled = bound.is_none() || editable;
        items.push(item);
    }
    let variable = variable_of(node, &field);
    let mut footer = Vec::new();
    if variable.is_some() {
        footer.push(menu_item(
            id_of("detach-variable", &[field.id]),
            tr("panels", "detachVariable", "Detach variable"),
            "unlink",
        ));
    }
    if link.is_some() {
        let mut create = menu_item(
            id_of("link-create", &[field.id]),
            tr("panels", "createComponentProperty", "Create property…"),
            "plus",
        );
        create.enabled = editable;
        footer.push(create);
    }
    Some(Sources {
        title: if link.is_some() {
            tr(
                "panels",
                "applyVariableOrProperty",
                "Apply variable/property",
            )
        } else {
            tr("panels", "applyVariable", "Apply variable")
        },
        items,
        current: bound
            .map(|definition| format!("{PROPERTY}{}", definition.id.spelled()))
            .or_else(|| variable.map(|id| id.spelled())),
        footer,
    })
}

impl Shell {
    /// Writes what variable a field follows and the value it shows, as one undo step.
    fn comp_write_variable(
        &self,
        editor: &mut core_editor::Editor,
        graph: &mut scene_graph::scene::Graph,
        node: &JsString,
        field: &LinkField,
        variable: Option<&JsString>,
    ) -> Result<(), String> {
        let Some(held) = graph.node(node) else {
            return Ok(());
        };
        let mut bound = held.bound_variables.value().cloned().unwrap_or_default();
        bound.0.retain(|(path, _)| *path != js(field.path));
        if let Some(variable) = variable {
            bound.0.push((js(field.path), variable.clone()));
        }
        // The value as it is goes in the step too, so undo brings it back.
        let value = if field.id == TEXT.id {
            NodeField::Text(Slot::Value(held.text.value().cloned().unwrap_or_default()))
        } else {
            NodeField::Visible(Slot::Value(held.visible.value().copied().unwrap_or(true)))
        };
        let patch = NodePatch(vec![NodeField::Boundvariables(Slot::Value(bound)), value]);
        editor.update_node_with_undo(graph, node, &patch, js(field.undo))?;
        editor.refresh_variables(graph, &Scope::Subtrees(vec![node.clone()]))
    }

    /// Follows the chosen property or variable, and lets go of the other source.
    pub(super) fn comp_link(&self, id: &str, value: &str) {
        let (Some(field), Some(node)) = (field(id), self.comp_node()) else {
            return;
        };
        let Some((property, variable)) = self.comp_read(|view, _| {
            Some((
                link(view, &field).is_some_and(|link| link.bound.is_some()),
                variable_of(view.single()?, &field).is_some(),
            ))
        }) else {
            return;
        };
        self.comp_edit(|editor, graph| {
            editor.run_batch(graph, &js(field.undo), |editor, graph| {
                if let Some(wanted) = value.strip_prefix(PROPERTY) {
                    if variable {
                        self.comp_write_variable(editor, graph, &node, &field, None)?;
                    }
                    editor.bind_component_property(
                        graph,
                        &node,
                        field.reference,
                        Some(&js(wanted)),
                    )?;
                } else {
                    if property {
                        editor.bind_component_property(graph, &node, field.reference, None)?;
                    }
                    self.comp_write_variable(editor, graph, &node, &field, Some(&js(value)))?;
                }
                Ok(())
            })
        });
    }

    /// Makes a property from the field as it is, and follows it.
    pub(super) fn comp_expose_field(&self, id: &str) {
        let (Some(field), Some(node)) = (field(id), self.comp_node()) else {
            return;
        };
        let Some((name, variable)) = self.comp_read(|view, _| {
            Some((
                link(view, &field)?.suggested_name(&field),
                variable_of(view.single()?, &field).is_some(),
            ))
        }) else {
            return;
        };
        self.comp_edit(|editor, graph| {
            if !variable {
                return editor
                    .expose_component_property(graph, &node, field.reference, &js(&name))
                    .map(|_| ());
            }
            editor.run_batch(graph, &js(field.undo), |editor, graph| {
                self.comp_write_variable(editor, graph, &node, &field, None)?;
                editor.expose_component_property(graph, &node, field.reference, &js(&name))?;
                Ok(())
            })
        });
    }

    /// Lets go of the property a field follows.
    pub(super) fn comp_detach(&self, field: &str) {
        if let Some(node) = self.comp_node() {
            self.comp_bind(&node.spelled(), field, None);
        }
    }

    pub(super) fn comp_detach_variable(&self, id: &str) {
        let (Some(field), Some(node)) = (field(id), self.comp_node()) else {
            return;
        };
        self.comp_edit(|editor, graph| {
            self.comp_write_variable(editor, graph, &node, &field, None)
        });
    }

    /// Selects the component whose property the layer follows.
    pub(super) fn comp_go_to_property(&mut self) {
        let owner = self.comp_read(|view, _| Some(node_id(Context::of(view)?.owner)));
        if let Some(owner) = owner {
            self.comp_select_nodes(&[owner]);
        }
    }
}
