//! `components/authoring/{index,context,values}.ts`: creating, linking, editing and removing a main
//! component's text, boolean and swap properties. A text layer takes the text change plus the
//! headless text engine's auto-resize changes; path text with glyphs stays `Unported`.

use std::rc::Rc;

use scene_graph::scene::Graph;
use scene_graph::scene::components::InstanceExposureIssue;
use scene_graph::scene::fields::{self, PatchExt};
use scene_graph::scene::undo::Program;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReference,
    ComponentPropertyReferenceField as Kind, ComponentPropertyType, Field, JsString, NodeField,
    NodePatch, Record, SceneNode, Slot,
};
use sg_script::encode::{enc_ids, enc_js};

use super::Act;
use super::variants::VariantEdit;
use crate::text::js_trim;
use crate::{Act as RootAct, Editor, R, assert_node_editable, kind, node_id, truthy_parent};

/// `componentAuthoringContext(graph, nodeId)` (context.ts:17).
pub struct AuthoringContext {
    node: SceneNode,
    component: JsString,
    owner: JsString,
    owners: Vec<JsString>,
    fields: Vec<Kind>,
}

fn field_type(field: Kind) -> ComponentPropertyType {
    match field {
        Kind::Text => ComponentPropertyType::Text,
        Kind::Visible => ComponentPropertyType::Boolean,
        _ => ComponentPropertyType::InstanceSwap,
    }
}

fn authored(type_: ComponentPropertyType) -> bool {
    matches!(
        type_,
        ComponentPropertyType::Text
            | ComponentPropertyType::Boolean
            | ComponentPropertyType::InstanceSwap
    )
}

fn definitions_of(node: &SceneNode) -> Vec<ComponentPropertyDefinition> {
    node.component_property_definitions
        .value()
        .cloned()
        .unwrap_or_default()
}

fn references_of(node: &SceneNode) -> Vec<ComponentPropertyReference> {
    node.component_property_references
        .value()
        .cloned()
        .unwrap_or_default()
}

fn is_owner_kind(node: &SceneNode) -> bool {
    matches!(kind(node), "COMPONENT" | "COMPONENT_SET")
}

fn is_bool_text(value: &JsString) -> bool {
    value.spelled() == "true" || value.spelled() == "false"
}

/// `componentFieldValue(node, field)` (context.ts:57).
fn field_value(node: &SceneNode, field: Kind) -> JsString {
    match field {
        Kind::Text => node.text.value().cloned().unwrap_or_default(),
        Kind::Visible => JsString::from(if node.visible.value().copied().unwrap_or(false) {
            "true"
        } else {
            "false"
        }),
        _ => node
            .component_id
            .value()
            .cloned()
            .flatten()
            .unwrap_or_default(),
    }
}

/// `componentAuthoringContext(graph, nodeId)`.
fn authoring_context(g: &Graph, id: &JsString) -> R<Option<AuthoringContext>> {
    let Some(node) = g.node(id).cloned() else {
        return Ok(None);
    };
    let component = if is_owner_kind(&node) {
        Some(node_id(&node))
    } else {
        match truthy_parent(&node) {
            Some(parent) => g.closest(parent, &mut |_, n| {
                Ok(matches!(kind(n), "COMPONENT" | "INSTANCE"))
            })?,
            None => None,
        }
    };
    let Some(component_id) = component else {
        return Ok(None);
    };
    let Some(component) = g.node(&component_id) else {
        return Ok(None);
    };
    if kind(component) == "INSTANCE" {
        return Ok(None);
    }
    let parent = truthy_parent(component).and_then(|p| g.node(p));
    let owner = match parent {
        Some(p) if kind(p) == "COMPONENT_SET" => node_id(p),
        _ => component_id.clone(),
    };
    let owners = if owner == component_id {
        vec![owner.clone()]
    } else {
        vec![owner.clone(), component_id.clone()]
    };
    let mut fields = Vec::new();
    if node_id(&node) != component_id {
        fields.push(Kind::Visible);
        if kind(&node) == "TEXT" {
            fields.push(Kind::Text);
        }
        if kind(&node) == "INSTANCE" {
            fields.push(Kind::InstanceSwap);
        }
    }
    Ok(Some(AuthoringContext {
        node,
        component: component_id,
        owner,
        owners,
        fields,
    }))
}

/// `componentBindingNodes(graph, ownerId)` (context.ts:48): the layers below, not inside instances.
fn binding_nodes(g: &Graph, owner: &JsString) -> Vec<SceneNode> {
    fn visit(g: &Graph, id: &JsString, out: &mut Vec<SceneNode>) {
        for child in g.get_children(id) {
            let Some(node) = g.node(&child) else { continue };
            out.push(node.clone());
            if kind(node) != "INSTANCE" {
                visit(g, &child, out);
            }
        }
    }
    let mut out = Vec::new();
    visit(g, owner, &mut out);
    out
}

/// `componentPropertyNameExists(graph, owner, name, exceptId)` (context.ts:62).
fn name_exists(g: &Graph, owner: &SceneNode, name: &JsString, except: Option<&JsString>) -> bool {
    let mut scopes = vec![owner.clone()];
    if let Some(parent) = truthy_parent(owner).and_then(|p| g.node(p))
        && kind(parent) == "COMPONENT_SET"
    {
        scopes.push(parent.clone());
    }
    if kind(owner) == "COMPONENT_SET" {
        for child in g.get_children(&node_id(owner)) {
            if let Some(c) = g.node(&child).filter(|c| kind(c) == "COMPONENT") {
                scopes.push(c.clone());
            }
        }
    }
    scopes.iter().any(|scope| {
        definitions_of(scope)
            .iter()
            .any(|d| Some(&d.id) != except && d.name == *name)
    })
}

/// `componentPropertySources(graph, ownerId, propertyId)` (context.ts:79).
fn property_sources(g: &Graph, owner: &JsString, property: &JsString) -> Vec<(SceneNode, Kind)> {
    let mut out = Vec::new();
    for node in binding_nodes(g, owner) {
        for reference in references_of(&node) {
            if reference.property_id == *property && reference.field != Kind::SlotContent {
                out.push((node.clone(), reference.field));
            }
        }
    }
    out
}

/// `moveWithin(ids, movable, sourceId, index)` (index.ts:46).
fn move_within(
    ids: &[JsString],
    movable: &[JsString],
    source: &JsString,
    index: f64,
) -> Option<Vec<JsString>> {
    let mut subset: Vec<JsString> = ids
        .iter()
        .filter(|i| movable.contains(i))
        .cloned()
        .collect();
    let from = subset.iter().position(|i| i == source)?;
    if index < 0.0 || index >= subset.len() as f64 || index.fract() != 0.0 {
        return None;
    }
    subset.remove(from);
    subset.insert(index as usize, source.clone());
    let mut next = 0;
    Some(
        ids.iter()
            .map(|i| {
                if movable.contains(i) {
                    next += 1;
                    subset[next - 1].clone()
                } else {
                    i.clone()
                }
            })
            .collect(),
    )
}

impl Editor {
    /// `patch(id, changes, label)` (index.ts:61): `before` holds the fields as they are now.
    fn patch_fields(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        label: &str,
        forward: Vec<NodeField>,
        before: Vec<NodeField>,
    ) -> R<()> {
        if g.node(id).is_none() {
            return Ok(());
        }
        let layout = forward
            .iter()
            .any(|f| matches!(f, NodeField::Text(_) | NodeField::Visible(_)))
            .then(|| id.clone());
        let step = |fields: Vec<NodeField>| {
            VariantEdit::writes(vec![(id.clone(), fields)], layout.clone())
        };
        let forward_edit = Rc::new(step(forward));
        self.apply_variant_edit(g, &forward_edit)?;
        self.push(
            g,
            &JsString::from(label),
            Program::Run(RootAct::E4(Act::VariantEdit(forward_edit))),
            Program::Run(RootAct::E4(Act::VariantEdit(Rc::new(step(before))))),
        );
        Ok(())
    }

    /// `sourceValues.accepts(node, field, value)` (values.ts:14).
    fn accepts_value(&self, g: &Graph, node: &SceneNode, field: Kind, value: &JsString) -> R<bool> {
        match field {
            Kind::Text => Ok(kind(node) == "TEXT"),
            Kind::Visible => Ok(is_bool_text(value)),
            _ => {
                let target = g.resolve_component_property_value(value)?;
                Ok(kind(node) == "INSTANCE"
                    && target.is_some_and(|t| {
                        truthy_parent(node).is_some_and(|p| g.can_create_instance(&t, p))
                    }))
            }
        }
    }

    /// `sourceValues.apply(node, field, value)` (values.ts:34).
    fn apply_source_value(
        &mut self,
        g: &mut Graph,
        node: &SceneNode,
        field: Kind,
        value: &JsString,
    ) -> R<()> {
        let id = node_id(node);
        match field {
            Kind::InstanceSwap => {
                let target = g.resolve_component_property_value(value)?;
                let previous = node
                    .component_id
                    .value()
                    .cloned()
                    .flatten()
                    .filter(|c| !c.0.is_empty());
                let (Some(target), Some(previous)) = (target, previous) else {
                    return Ok(());
                };
                if previous == target {
                    return Ok(());
                }
                self.record_edit(g, "Change property source", false, false, |e, g| {
                    g.swap_instance_component(&id, &target, false, true)?;
                    e.run_layout_for_node(g, &id)
                })?;
                self.request_render();
                Ok(())
            }
            Kind::Text => {
                // `componentPropertyTextChanges(node, value)` (values.ts:31).
                let text = NodePatch(vec![NodeField::Text(Slot::Value(value.clone()))]);
                let changes = text
                    .spread(&crate::e6::text_auto_resize_changes(
                        node,
                        &text,
                        Some(&self.e10.font_manager),
                    ))
                    .spread(&crate::e6::path_text_edit_changes(node, &text)?);
                let Some(current) = g.node(&id) else {
                    return Ok(());
                };
                let before = changes
                    .keys()
                    .into_iter()
                    .filter_map(|key| {
                        fields::get(current, key).or_else(|| fields::undefined_field(key))
                    })
                    .collect();
                self.patch_fields(g, &id, "Change property source", changes.0, before)
            }
            _ => {
                let visible = value.spelled() == "true";
                let before = g
                    .node(&id)
                    .and_then(|n| n.visible.value().copied())
                    .unwrap_or(false);
                self.patch_fields(
                    g,
                    &id,
                    "Change property source",
                    vec![NodeField::Visible(Slot::Value(visible))],
                    vec![NodeField::Visible(Slot::Value(before))],
                )
            }
        }
    }

    /// `bindingContext(nodeId, field)` (index.ts:78).
    fn binding_context(
        &self,
        g: &Graph,
        id: &JsString,
        field: Kind,
    ) -> R<Option<AuthoringContext>> {
        let Some(context) = authoring_context(g, id)? else {
            return Ok(None);
        };
        if !context.fields.contains(&field) {
            return Ok(None);
        }
        assert_node_editable(g, id)?;
        assert_node_editable(g, &context.owner)?;
        Ok(Some(context))
    }

    /// `getComponentPropertyAuthoring(nodeId)`, encoded as the driver spells it.
    pub fn get_component_property_authoring(&self, g: &Graph, id: &JsString) -> R<String> {
        let Some(context) = authoring_context(g, id)? else {
            return Ok("null".to_owned());
        };
        let fields: Vec<String> = context
            .fields
            .iter()
            .map(|f| format!("\"{}\"", f.as_str()))
            .collect();
        Ok(format!(
            "{{\"nodeId\":{},\"componentId\":{},\"ownerId\":{},\"ownerIds\":{},\"fields\":[{}],\"editable\":{}}}",
            enc_js(&node_id(&context.node)),
            enc_js(&context.component),
            enc_js(&context.owner),
            enc_ids(&context.owners),
            fields.join(","),
            assert_node_editable(g, id).is_ok()
        ))
    }

    /// `getComponentPropertyBindings(ownerId, propertyId)`, encoded as the driver spells it.
    pub fn get_component_property_bindings(
        &self,
        g: &Graph,
        owner: &JsString,
        property: &JsString,
    ) -> String {
        let mut items = Vec::new();
        for node in binding_nodes(g, owner) {
            for reference in references_of(&node) {
                if reference.property_id == *property {
                    items.push(format!(
                        "{{\"nodeId\":{},\"name\":{},\"field\":\"{}\"}}",
                        enc_js(&node_id(&node)),
                        enc_js(&node.name.value().cloned().unwrap_or_default()),
                        reference.field.as_str()
                    ));
                }
            }
        }
        format!("[{}]", items.join(","))
    }

    /// `getExposableInstances(componentId)`.
    pub fn get_exposable_instances(&self, g: &Graph, component: &JsString) -> Vec<JsString> {
        g.exposable_instances(component)
    }

    /// `bindComponentProperty(nodeId, field, propertyId)` (index.ts:86).
    pub fn bind_component_property(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        field: Kind,
        property: Option<&JsString>,
    ) -> R<bool> {
        let Some(context) = self.binding_context(g, id, field)? else {
            return Ok(false);
        };
        let node = context.node.clone();
        let definition = context
            .owners
            .iter()
            .filter_map(|o| g.node(o))
            .flat_map(definitions_of)
            .find(|d| Some(&d.id) == property);
        if property.is_some() && definition.as_ref().map(|d| d.type_) != Some(field_type(field)) {
            return Ok(false);
        }
        if let Some(definition) = &definition
            && !self.accepts_value(g, &node, field, &definition.default_value)?
        {
            return Ok(false);
        }
        let current = references_of(&node);
        let mut references: Vec<ComponentPropertyReference> = current
            .iter()
            .filter(|r| r.field != field)
            .cloned()
            .collect();
        if let Some(property) = property {
            references.push(ComponentPropertyReference {
                field,
                property_id: property.clone(),
            });
        }
        if references == current {
            return Ok(true);
        }
        let label = if property.is_some() {
            "Link component property"
        } else {
            "Detach component property"
        };
        let forward = vec![NodeField::Componentpropertyreferences(Slot::Value(
            references,
        ))];
        let before = vec![NodeField::Componentpropertyreferences(Slot::Value(current))];
        self.run_batch(g, &JsString::from(label), |e, g| {
            e.patch_fields(g, id, "Link component property", forward, before)?;
            // A linked layer shows the property's default, as every instance without a value does.
            if let Some(definition) = &definition {
                e.apply_source_value(g, &node, field, &definition.default_value)?;
            }
            Ok(())
        })?;
        Ok(true)
    }

    /// `createComponentProperty(ownerId, name, type, defaultValue)` (index.ts:111).
    pub fn create_component_property(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        name: &JsString,
        type_: ComponentPropertyType,
        default_value: &JsString,
    ) -> R<Option<JsString>> {
        let Some(owner) = g.node(owner_id).filter(|n| is_owner_kind(n)).cloned() else {
            return Ok(None);
        };
        assert_node_editable(g, owner_id)?;
        let name = JsString(js_trim(&name.0).to_vec());
        if name.0.is_empty() || name_exists(g, &owner, &name, None) {
            return Ok(None);
        }
        if !authored(type_) {
            return Ok(None);
        }
        if type_ == ComponentPropertyType::Boolean && !is_bool_text(default_value) {
            return Ok(None);
        }
        if type_ == ComponentPropertyType::InstanceSwap
            && g.resolve_component_property_value(default_value)?.is_none()
        {
            return Ok(None);
        }
        let id = self.mint_property_id();
        let before = definitions_of(&owner);
        let mut after = before.clone();
        after.push(ComponentPropertyDefinition {
            default_value: default_value.clone(),
            description: Field::Absent,
            id: id.clone(),
            name,
            preferred_values: Field::Absent,
            slot_settings: Field::Absent,
            type_,
            variant_options: Field::Absent,
        });
        self.patch_fields(
            g,
            owner_id,
            "Create component property",
            vec![NodeField::Componentpropertydefinitions(Slot::Value(after))],
            vec![NodeField::Componentpropertydefinitions(Slot::Value(before))],
        )?;
        Ok(Some(id))
    }

    /// `exposeComponentProperty(nodeId, field, name)` (index.ts:141).
    pub fn expose_component_property(
        &mut self,
        g: &mut Graph,
        id: &JsString,
        field: Kind,
        name: &JsString,
    ) -> R<Option<JsString>> {
        let Some(context) = self.binding_context(g, id, field)? else {
            return Ok(None);
        };
        let mut created = None;
        self.run_batch(g, &JsString::from("Create component property"), |e, g| {
            let value = field_value(&context.node, field);
            created =
                e.create_component_property(g, &context.owner, name, field_type(field), &value)?;
            if let Some(property) = &created {
                e.bind_component_property(g, id, field, Some(property))?;
            }
            Ok(())
        })?;
        Ok(created)
    }

    /// `editableProperty(ownerId, propertyId)` (index.ts:160).
    fn editable_property(
        &self,
        g: &Graph,
        owner_id: &JsString,
        property: &JsString,
    ) -> R<Option<(SceneNode, ComponentPropertyDefinition)>> {
        let Some(owner) = g.node(owner_id).filter(|n| is_owner_kind(n)).cloned() else {
            return Ok(None);
        };
        assert_node_editable(g, owner_id)?;
        let definition = definitions_of(&owner)
            .into_iter()
            .find(|d| d.id == *property);
        Ok(definition.filter(|d| authored(d.type_)).map(|d| (owner, d)))
    }

    /// `renameComponentProperty(ownerId, propertyId, name)` (index.ts:168).
    pub fn rename_component_property(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        property: &JsString,
        name: &JsString,
    ) -> R<bool> {
        let editable = self.editable_property(g, owner_id, property)?;
        let name = JsString(js_trim(&name.0).to_vec());
        let Some((owner, definition)) = editable else {
            return Ok(false);
        };
        if name.0.is_empty() || name_exists(g, &owner, &name, Some(property)) {
            return Ok(false);
        }
        if definition.name == name {
            return Ok(true);
        }
        let before = definitions_of(&owner);
        let after = before
            .iter()
            .map(|item| {
                if item.id == *property {
                    ComponentPropertyDefinition {
                        name: name.clone(),
                        ..item.clone()
                    }
                } else {
                    item.clone()
                }
            })
            .collect();
        self.patch_fields(
            g,
            owner_id,
            "Rename component property",
            vec![NodeField::Componentpropertydefinitions(Slot::Value(after))],
            vec![NodeField::Componentpropertydefinitions(Slot::Value(before))],
        )?;
        Ok(true)
    }

    /// `setComponentPropertyDefault(ownerId, propertyId, value)` (index.ts:191).
    pub fn set_component_property_default(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        property: &JsString,
        value: &JsString,
    ) -> R<bool> {
        let Some((owner, definition)) = self.editable_property(g, owner_id, property)? else {
            return Ok(false);
        };
        if definition.type_ == ComponentPropertyType::Boolean && !is_bool_text(value) {
            return Ok(false);
        }
        if definition.type_ == ComponentPropertyType::InstanceSwap
            && g.resolve_component_property_value(value)?.is_none()
        {
            return Ok(false);
        }
        let targets = property_sources(g, owner_id, property);
        for (node, field) in &targets {
            if !self.accepts_value(g, node, *field, value)? {
                return Ok(false);
            }
        }
        for (node, _) in &targets {
            assert_node_editable(g, &node_id(node))?;
        }
        if definition.default_value == *value {
            return Ok(true);
        }
        let before = definitions_of(&owner);
        let after = before
            .iter()
            .map(|item| {
                if item.id == *property {
                    ComponentPropertyDefinition {
                        default_value: value.clone(),
                        ..item.clone()
                    }
                } else {
                    item.clone()
                }
            })
            .collect();
        self.run_batch(
            g,
            &JsString::from("Change component property default"),
            |e, g| {
                e.patch_fields(
                    g,
                    owner_id,
                    "Change component property default",
                    vec![NodeField::Componentpropertydefinitions(Slot::Value(after))],
                    vec![NodeField::Componentpropertydefinitions(Slot::Value(before))],
                )?;
                for (node, field) in &targets {
                    e.apply_source_value(g, node, *field, value)?;
                }
                Ok(())
            },
        )?;
        Ok(true)
    }

    /// `deleteComponentProperty(ownerId, propertyId)` (index.ts:223).
    pub fn delete_component_property(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        property: &JsString,
    ) -> R<bool> {
        if self.editable_property(g, owner_id, property)?.is_none() {
            return Ok(false);
        }
        let affected: Vec<JsString> = g
            .nodes()
            .filter(|n| {
                node_id(n) == *owner_id
                    || references_of(n).iter().any(|r| r.property_id == *property)
                    || n.component_property_assignments
                        .value()
                        .is_some_and(|a| a.0.iter().any(|(k, _)| k == property))
            })
            .map(node_id)
            .collect();
        let metadata = |g: &Graph| -> Vec<(JsString, Vec<NodeField>)> {
            affected
                .iter()
                .filter_map(|id| g.node(id))
                .map(|n| {
                    (
                        node_id(n),
                        vec![
                            NodeField::Componentpropertydefinitions(Slot::Value(definitions_of(n))),
                            NodeField::Componentpropertyreferences(Slot::Value(references_of(n))),
                            NodeField::Componentpropertyassignments(Slot::Value(
                                n.component_property_assignments
                                    .value()
                                    .cloned()
                                    .unwrap_or_else(Record::default),
                            )),
                        ],
                    )
                })
                .collect()
        };
        let before = metadata(g);
        g.remove_component_property(owner_id, property)?;
        let after = metadata(g);
        self.push(
            g,
            &JsString::from("Delete component property"),
            Program::Run(RootAct::E4(Act::VariantEdit(Rc::new(VariantEdit::writes(
                after, None,
            ))))),
            Program::Run(RootAct::E4(Act::VariantEdit(Rc::new(VariantEdit::writes(
                before, None,
            ))))),
        );
        self.request_render();
        Ok(true)
    }

    /// `moveComponentProperty(ownerId, propertyId, index)` (index.ts:250).
    pub fn move_component_property(
        &mut self,
        g: &mut Graph,
        owner_id: &JsString,
        property: &JsString,
        index: f64,
    ) -> R<bool> {
        let Some(owner) = g.node(owner_id).filter(|n| is_owner_kind(n)).cloned() else {
            return Ok(false);
        };
        assert_node_editable(g, owner_id)?;
        let definitions = definitions_of(&owner);
        let ids: Vec<JsString> = definitions.iter().map(|d| d.id.clone()).collect();
        let movable: Vec<JsString> = definitions
            .iter()
            .filter(|d| d.type_ != ComponentPropertyType::Slot)
            .map(|d| d.id.clone())
            .collect();
        if !movable.contains(property) {
            return Ok(false);
        }
        let Some(order) = move_within(&ids, &movable, property, index) else {
            return Ok(false);
        };
        if order == ids {
            return Ok(true);
        }
        if kind(&owner) == "COMPONENT_SET" {
            return self.reorder_property_definitions(g, owner_id, &order);
        }
        let after: Vec<ComponentPropertyDefinition> = order
            .iter()
            .filter_map(|id| definitions.iter().find(|d| d.id == *id).cloned())
            .collect();
        self.patch_fields(
            g,
            owner_id,
            "Reorder component properties",
            vec![NodeField::Componentpropertydefinitions(Slot::Value(after))],
            vec![NodeField::Componentpropertydefinitions(Slot::Value(
                definitions,
            ))],
        )?;
        Ok(true)
    }

    /// `setInstanceExposed(nodeId, exposed)` (index.ts:276).
    pub fn set_instance_exposed(&mut self, g: &mut Graph, id: &JsString, exposed: bool) -> R<bool> {
        let Some(node) = g.node(id).filter(|n| kind(n) == "INSTANCE").cloned() else {
            return Ok(false);
        };
        let issue = g.instance_exposure_issue(&node);
        if matches!(
            issue,
            Some(InstanceExposureIssue::NotInComponent | InstanceExposureIssue::NotPrimary)
        ) {
            return Ok(false);
        }
        if exposed && issue.is_some() {
            return Ok(false);
        }
        assert_node_editable(g, id)?;
        let current = node.is_exposed_instance.value().copied();
        if current == Some(exposed) {
            return Ok(true);
        }
        let label = if exposed {
            "Expose nested instance"
        } else {
            "Hide nested instance"
        };
        self.patch_fields(
            g,
            id,
            label,
            vec![NodeField::Isexposedinstance(Slot::Value(exposed))],
            vec![NodeField::Isexposedinstance(crate::slot(
                &node.is_exposed_instance,
            ))],
        )?;
        Ok(true)
    }
}
