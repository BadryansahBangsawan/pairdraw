//! `component-properties.ts`: the graph writers that give an `<Instance>` its property values.

use js_value::{JsObject, JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::components::InstanceExposureIssue;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReference, ComponentPropertyReferenceField,
    ComponentPropertyType, Field, JsString, NodeField, NodePatch, Record, SceneNode, Slot,
    decode_node_patch,
};
use valibot::{self as vb, Schema};

use crate::components::components_named;
use crate::schema::parse_script_input;

const SUPPORTED_PROPERTIES: [&str; 153] = [
    "name",
    "key",
    "ref",
    "flex",
    "flow",
    "dir",
    "gap",
    "wrap",
    "rowGap",
    "columnGap",
    "justify",
    "justifyContent",
    "items",
    "align",
    "alignItems",
    "grow",
    "w",
    "h",
    "width",
    "height",
    "minW",
    "maxW",
    "minH",
    "maxH",
    "x",
    "y",
    "top",
    "left",
    "position",
    "constraints",
    "p",
    "padding",
    "px",
    "py",
    "pt",
    "pr",
    "pb",
    "pl",
    "bg",
    "fill",
    "fills",
    "background",
    "backgroundColor",
    "stroke",
    "border",
    "borderColor",
    "strokeWidth",
    "borderWidth",
    "strokeAlign",
    "strokeDash",
    "strokeCap",
    "strokeJoin",
    "dashPattern",
    "strokes",
    "strokeWeights",
    "rounded",
    "borderRadius",
    "roundedTL",
    "roundedTR",
    "roundedBL",
    "roundedBR",
    "cornerRadius",
    "cornerSmoothing",
    "opacity",
    "blendMode",
    "rotate",
    "rotation",
    "flipX",
    "flipY",
    "overflow",
    "mask",
    "visible",
    "locked",
    "shadow",
    "blur",
    "effects",
    "size",
    "fontSize",
    "font",
    "fontFamily",
    "weight",
    "fontWeight",
    "italic",
    "color",
    "text",
    "characters",
    "content",
    "value",
    "title",
    "textAlign",
    "textAlignHorizontal",
    "textHorizontalAlignment",
    "textAlignVertical",
    "textVerticalAlignment",
    "textAutoResize",
    "lineHeight",
    "letterSpacing",
    "textDecoration",
    "textDecorationStyle",
    "textDecorationColor",
    "textDecorationThickness",
    "textUnderlineOffset",
    "textDecorationSkipInk",
    "fontFeatures",
    "fontVariations",
    "lang",
    "fontOpticalSizing",
    "textCase",
    "paragraphSpacing",
    "paragraphIndent",
    "hangingList",
    "list",
    "level",
    "spacing",
    "listSpacing",
    "indent",
    "maxLines",
    "truncate",
    "grid",
    "columns",
    "rows",
    "colStart",
    "rowStart",
    "col",
    "row",
    "colSpan",
    "rowSpan",
    "points",
    "pointCount",
    "innerRadius",
    "startAngle",
    "endAngle",
    "d",
    "fillRule",
    "paths",
    "label",
    "style",
    "bind",
    "component",
    "componentId",
    "properties",
    "of",
    "exposed",
    "mode",
    "modelValue",
    "open",
    "disabled",
    "filled",
    "states",
    "min",
    "max",
    "step",
    "defaultValue",
];

/// The marker key a `property()` handle crosses the tree seam as: `{"$property": {name,
/// defaultValue}}`.
pub const PROPERTY_MARKER: &str = "$property";

/// The `property()` handle inside `value`: only the `$property` marker (the tree codec's
/// `Symbol.for('pairdraw.component-property')`), never a plain `{name, defaultValue}` object.
fn property_handle(value: &JsValue) -> Option<&JsObject> {
    let JsValue::Object(object) = value else {
        return None;
    };
    match object.get(PROPERTY_MARKER) {
        Some(JsValue::Object(handle)) => Some(handle),
        _ => None,
    }
}

/// `isComponentProperty(value)`: whether the value is a `property()` handle.
#[must_use]
pub fn is_component_property(value: &JsValue) -> bool {
    property_handle(value).is_some()
}

/// `property().name`: the name the handle was made with.
#[must_use]
pub fn component_property_name(value: &JsValue) -> Option<String> {
    let handle = property_handle(value)?;
    match handle.get("name") {
        Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// `property().defaultValue`: the value the handle was made with, or `undefined`.
#[must_use]
pub fn component_property_default(value: &JsValue) -> Option<JsValue> {
    property_handle(value)?.get("defaultValue").cloned()
}

/// `DESIGN_JSX_SUPPORTED_PROPERTIES.has(key)`: whether a key is a design JSX prop, not a
/// component property an instance may name.
#[must_use]
pub fn is_supported_property(key: &str) -> bool {
    SUPPORTED_PROPERTIES.contains(&key)
}

/// `ComponentLookup`: the id of the component a name or id names.
pub type Lookup<'a> = &'a dyn Fn(&Graph, &JsString) -> Option<JsString>;

/// The `componentId` lookup the parity driver passes: `<Instance of>`'s, by id or by name.
#[must_use]
pub fn lookup_by_name(graph: &Graph, name: &JsString) -> Option<JsString> {
    components_named(graph, name)
        .first()
        .and_then(|node| node.id.value().cloned())
}

fn show(value: &JsString) -> String {
    String::from_utf16_lossy(&value.0)
}

fn is_plain_object(value: &JsValue) -> bool {
    matches!(value, JsValue::Object(_))
}

/// `String(value)` of a string, boolean or number.
fn string_of(value: &JsValue) -> Result<JsString, String> {
    Ok(JsString(ops::to_js_string(value)?))
}

fn named_definition(
    definitions: &[ComponentPropertyDefinition],
    name: &JsString,
) -> Result<Option<ComponentPropertyDefinition>, String> {
    let matches: Vec<&ComponentPropertyDefinition> = definitions
        .iter()
        .filter(|item| item.name == *name)
        .collect();
    if matches.len() > 1 {
        let ids: Vec<String> = matches.iter().map(|item| show(&item.id)).collect();
        return Err(format!(
            "Error: Component property name {} is ambiguous; use one of the IDs: {}",
            show(name),
            ids.join(", ")
        ));
    }
    Ok(matches.first().map(|item| (*item).clone()))
}

fn assign_value(
    graph: &mut Graph,
    instance: &JsString,
    definition: &ComponentPropertyDefinition,
    key: &JsString,
    value: &JsString,
    lookup: Lookup<'_>,
) -> Result<(), String> {
    if definition.type_ == ComponentPropertyType::Variant {
        return Err("Error: Select a component-set variant when creating the instance".to_owned());
    }
    if definition.type_ == ComponentPropertyType::Boolean
        && show(value) != "true"
        && show(value) != "false"
    {
        return Err(format!(
            "Error: Expected true or false for component property: {}",
            show(key)
        ));
    }
    let assigned = if definition.type_ == ComponentPropertyType::InstanceSwap {
        lookup(graph, value).unwrap_or_else(|| value.clone())
    } else {
        value.clone()
    };
    if graph
        .apply_component_property_value(instance, definition, &assigned)?
        .is_none()
    {
        return Err(format!(
            "Error: Cannot assign component property: {}",
            show(key)
        ));
    }
    Ok(())
}

fn assigned_value_schema() -> Schema {
    vb::union([vb::string(), vb::boolean(), vb::number()])
}

fn exposed_values_schema() -> Schema {
    vb::record(vb::string(), assigned_value_schema())
}

fn exposed_instance_named(
    graph: &Graph,
    instance: &JsString,
    name: &JsString,
) -> Result<Option<JsString>, String> {
    let matches: Vec<JsString> = graph
        .exposed_instances(instance)?
        .into_iter()
        .filter(|id| {
            graph
                .node(id)
                .is_some_and(|node| node.name.value() == Some(name))
        })
        .collect();
    if matches.len() > 1 {
        return Err(format!(
            "Error: Exposed instance name {} is shared by {} layers",
            show(name),
            matches.len()
        ));
    }
    Ok(matches.into_iter().next())
}

fn select_nested_variant(
    graph: &mut Graph,
    nested: &JsString,
    name: &JsString,
    values: &[(JsString, JsString)],
) -> Result<(), String> {
    if values.is_empty() {
        return Ok(());
    }
    let Some(component) = graph.instance_main_component(nested) else {
        return Ok(());
    };
    let Some(component_node) = graph.node(&component) else {
        return Ok(());
    };
    let set = match component_node.parent_id.value() {
        Some(Some(id)) if !id.0.is_empty() => graph.node(id),
        _ => None,
    };
    let Some(set) = set else {
        return Ok(());
    };
    if set.type_.value().map(|t| t.as_str()) != Some("COMPONENT_SET") {
        return Ok(());
    }
    let mut wanted: Vec<(JsString, JsString)> = component_node
        .component_property_values
        .value()
        .map(|record| record.0.clone())
        .unwrap_or_default();
    for (key, value) in values {
        match wanted.iter_mut().find(|(known, _)| known == key) {
            Some(entry) => entry.1 = value.clone(),
            None => wanted.push((key.clone(), value.clone())),
        }
    }
    let set_id = set.id.value().cloned().unwrap_or_default();
    let variant = graph.get_children(&set_id).into_iter().find(|id| {
        graph.node(id).is_some_and(|node| {
            node.type_.value().map(|t| t.as_str()) == Some("COMPONENT")
                && wanted.iter().all(|(key, value)| {
                    node.component_property_values
                        .value()
                        .and_then(|record| record.0.iter().find(|(k, _)| k == key))
                        .is_some_and(|(_, found)| found == value)
                })
        })
    });
    let Some(variant) = variant else {
        let listed: Vec<String> = values
            .iter()
            .map(|(key, value)| format!("{}={}", show(key), show(value)))
            .collect();
        return Err(format!(
            "Error: {} has no variant {}",
            show(name),
            listed.join(", ")
        ));
    };
    if variant != component {
        graph.swap_instance_component(nested, &variant, false, true)?;
    }
    Ok(())
}

fn entries(value: &JsValue) -> Vec<(JsString, JsValue)> {
    match value {
        JsValue::Object(object) => object
            .iter()
            .map(|(key, item)| (JsString(key.to_vec()), item.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

fn assign_exposed_instance(
    graph: &mut Graph,
    instance: &JsString,
    name: &JsString,
    input: &JsValue,
    lookup: Lookup<'_>,
) -> Result<(), String> {
    let Some(nested) = exposed_instance_named(graph, instance, name)? else {
        return Err(format!(
            "Error: Unknown component property or exposed instance: {}",
            show(name)
        ));
    };
    let heading = format!("Invalid values for {}", show(name));
    let values = parse_script_input(&heading, &exposed_values_schema(), input.clone())
        .map_err(|message| format!("Error: {message}"))?;
    let values = entries(&values);
    let nested_node = graph.node(&nested).cloned();
    let variant_names: Vec<JsString> = nested_node
        .as_ref()
        .map(|node| graph.component_property_definitions(node))
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.type_ == ComponentPropertyType::Variant)
        .map(|d| d.name)
        .collect();
    let mut variants = Vec::new();
    for (key, value) in &values {
        if variant_names.contains(key) {
            variants.push((key.clone(), string_of(value)?));
        }
    }
    select_nested_variant(graph, &nested, name, &variants)?;
    let definitions = graph
        .node(&nested)
        .map(|node| graph.component_property_definitions(node))
        .unwrap_or_default();
    for (key, value) in &values {
        if variant_names.contains(key) {
            continue;
        }
        let Some(definition) = named_definition(&definitions, key)? else {
            return Err(format!(
                "Error: Unknown component property on {}: {}",
                show(name),
                show(key)
            ));
        };
        assign_value(graph, &nested, &definition, key, &string_of(value)?, lookup)?;
    }
    Ok(())
}

/// `assignNamedProperties(graph, instance, props, componentId)`.
///
/// # Errors
/// The errors it throws.
pub fn assign_named_properties(
    graph: &mut Graph,
    instance: &JsString,
    props: &JsValue,
    lookup: Lookup<'_>,
) -> Result<(), String> {
    let definitions: Vec<ComponentPropertyDefinition> = graph
        .node(instance)
        .map(|node| graph.component_property_definitions(node))
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.type_ != ComponentPropertyType::Variant)
        .collect();
    for (key, value) in entries(props) {
        if is_supported_property(&show(&key)) {
            continue;
        }
        if is_plain_object(&value) && exposed_instance_named(graph, instance, &key)?.is_some() {
            assign_exposed_instance(graph, instance, &key, &value, lookup)?;
            continue;
        }
        let Some(definition) = named_definition(&definitions, &key)? else {
            continue;
        };
        if !matches!(
            value,
            JsValue::String(_) | JsValue::Bool(_) | JsValue::Number(_)
        ) {
            return Err(format!(
                "Error: Expected a string or boolean for component property: {}",
                show(&key)
            ));
        }
        assign_value(
            graph,
            instance,
            &definition,
            &key,
            &string_of(&value)?,
            lookup,
        )?;
    }
    Ok(())
}

/// `assignComponentProperties(graph, instance, input, componentId)`.
///
/// # Errors
/// The errors it throws.
pub fn assign_component_properties(
    graph: &mut Graph,
    instance: &JsString,
    input: &JsValue,
    lookup: Lookup<'_>,
) -> Result<(), String> {
    if matches!(input, JsValue::Undefined) {
        return Ok(());
    }
    let schema = vb::record(
        vb::string(),
        vb::union([assigned_value_schema(), exposed_values_schema()]),
    );
    let assignments =
        parse_script_input("Invalid properties on <Instance>", &schema, input.clone())
            .map_err(|message| format!("Error: {message}"))?;
    let definitions = graph
        .node(instance)
        .map(|node| graph.component_property_definitions(node))
        .unwrap_or_default();
    for (key, value) in entries(&assignments) {
        if is_plain_object(&value) {
            assign_exposed_instance(graph, instance, &key, &value, lookup)?;
            continue;
        }
        let definition = match definitions.iter().find(|item| item.id == key) {
            Some(found) => Some(found.clone()),
            None => named_definition(&definitions, &key)?,
        };
        let Some(definition) = definition else {
            return Err(format!("Error: Unknown component property: {}", show(&key)));
        };
        assign_value(
            graph,
            instance,
            &definition,
            &key,
            &string_of(&value)?,
            lookup,
        )?;
    }
    Ok(())
}

/// `exposeInstance(graph, instance)`.
///
/// # Errors
/// The error for an instance Figma will not expose.
pub fn expose_instance(graph: &mut Graph, instance: &JsString) -> Result<(), String> {
    let Some(node) = graph.node(instance) else {
        return Ok(());
    };
    match graph.instance_exposure_issue(node) {
        Some(InstanceExposureIssue::NotInComponent) => {
            return Err("Error: exposed needs an <Instance> in a component".to_owned());
        }
        Some(InstanceExposureIssue::NotPrimary) => {
            return Err(
                "Error: exposed needs an <Instance> in a component, not inside another instance"
                    .to_owned(),
            );
        }
        Some(InstanceExposureIssue::NothingToExpose) => {
            let name = node.name.value().cloned().unwrap_or_default();
            return Err(format!(
                "Error: {} has no properties or exposed instances to expose",
                show(&name)
            ));
        }
        None => {}
    }
    graph.update_node(instance, decode_node_patch("{\"isExposedInstance\":true}")?)
}

/// The seeded byte source a recording's `crypto.getRandomValues` gives component property ids.
///
/// `createComponentPropertyId()` draws `randomHex(8)`, eight bytes from `crypto.getRandomValues`;
/// a recording pins those bytes with the driver's splitmix32 source, and the Rust renderer draws
/// the same stream from the same seed (ADR-024). Without a seed there is no random source, and a
/// property that needs an id fails instead of making one up.
pub struct PropertyIds {
    seed: Option<u32>,
    state: u32,
    /// The E10 driver's counted `crypto.getRandomValues`: each id consumes the next count as
    /// eight big-endian bytes (`e10-body.ts:329`). A program that draws its ids draws these too.
    counter: Option<std::rc::Rc<std::cell::Cell<u64>>>,
}

impl PropertyIds {
    #[must_use]
    pub fn new(seed: Option<u32>) -> Self {
        Self {
            seed,
            state: seed.unwrap_or(0),
            counter: None,
        }
    }

    #[must_use]
    pub fn with_counter(counter: std::rc::Rc<std::cell::Cell<u64>>) -> Self {
        Self {
            seed: None,
            state: 0,
            counter: Some(counter),
        }
    }

    /// `crypto.getRandomValues` as the render driver seeds it: splitmix32, byte for byte.
    fn next_byte(&mut self) -> u8 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) & 0xff) as u8
    }

    /// `createComponentPropertyId()`: `prop:` plus the hex of eight random bytes.
    ///
    /// # Errors
    /// The message for a render without a random source.
    pub fn next_component_property_id(&mut self) -> Result<JsString, String> {
        let mut hex = String::with_capacity(24);
        hex.push_str("prop:");
        if let Some(counter) = &self.counter {
            let count = counter.get() + 1;
            counter.set(count);
            // Counted anew in each session, two of them would give the same id twice in one document.
            let drawn = scene_graph::scene::uuid::random_uuid_bytes()
                .and_then(|drawn| drawn.last_chunk::<8>().copied())
                .map(|drawn| u64::from_be_bytes(drawn));
            for byte in drawn.unwrap_or(count).to_be_bytes() {
                hex.push_str(&format!("{byte:02x}"));
            }
        } else if self.seed.is_some() {
            for _ in 0..8 {
                hex.push_str(&format!("{:02x}", self.next_byte()));
            }
        } else {
            return Err("component property ids need a random source".to_owned());
        }
        Ok(JsString(hex.encode_utf16().collect()))
    }
}

/// The prop each property type binds, and the node type and field it binds there.
fn bound_prop(
    key: &str,
) -> Option<(
    ComponentPropertyType,
    ComponentPropertyReferenceField,
    Option<&'static str>,
)> {
    Some(match key {
        "text" => (
            ComponentPropertyType::Text,
            ComponentPropertyReferenceField::Text,
            Some("TEXT"),
        ),
        "visible" => (
            ComponentPropertyType::Boolean,
            ComponentPropertyReferenceField::Visible,
            None,
        ),
        "of" => (
            ComponentPropertyType::InstanceSwap,
            ComponentPropertyReferenceField::InstanceSwap,
            Some("INSTANCE"),
        ),
        _ => return None,
    })
}

/// The property definitions a node holds, as TS reads `node.componentPropertyDefinitions`.
fn definitions(node: &SceneNode) -> Vec<ComponentPropertyDefinition> {
    node.component_property_definitions
        .value()
        .cloned()
        .unwrap_or_default()
}

fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn parent_of<'g>(graph: &'g Graph, node: &SceneNode) -> Option<&'g SceneNode> {
    match node.parent_id.value() {
        Some(Some(id)) if !id.0.is_empty() => graph.node(id),
        _ => None,
    }
}

/// `propertyOwner(graph, parentId)`: the component or set that holds properties for layers under
/// `parentId`.
fn property_owner(graph: &Graph, parent_id: &JsString) -> Result<JsString, String> {
    let mut current = graph.node(parent_id);
    while let Some(node) = current {
        match kind(node) {
            "INSTANCE" => {
                return Err("Error: property() cannot be used inside an instance".to_owned());
            }
            "COMPONENT_SET" => {
                return Ok(node.id.value().cloned().unwrap_or_default());
            }
            "COMPONENT" => {
                return Ok(match parent_of(graph, node) {
                    Some(set) if kind(set) == "COMPONENT_SET" => {
                        set.id.value().cloned().unwrap_or_default()
                    }
                    _ => node.id.value().cloned().unwrap_or_default(),
                });
            }
            _ => {}
        }
        current = parent_of(graph, node);
    }
    Err("Error: property() must be inside a <Component> or <ComponentSet>".to_owned())
}

/// The ID of the property with this name on `owner`, added if it has none (`ensureDefinition`).
fn ensure_definition(
    graph: &mut Graph,
    owner: &JsString,
    name: &str,
    type_: ComponentPropertyType,
    default_value: &str,
    ids: &mut PropertyIds,
) -> Result<JsString, String> {
    let Some(owner_node) = graph.node(owner) else {
        return Err("Error: property() must be inside a <Component> or <ComponentSet>".to_owned());
    };
    let mut definitions = definitions(owner_node);
    if let Some(existing) = definitions.iter().find(|item| show(&item.name) == name) {
        if existing.type_ != type_ {
            return Err(format!(
                "Error: Component property {name} is {}, not {}",
                existing.type_.as_str(),
                type_.as_str()
            ));
        }
        if show(&existing.default_value) != default_value {
            return Err(format!(
                "Error: Component property {name} has two defaults: {} and {default_value}",
                show(&existing.default_value)
            ));
        }
        return Ok(existing.id.clone());
    }
    let id = ids.next_component_property_id()?;
    definitions.push(ComponentPropertyDefinition {
        default_value: JsString(default_value.encode_utf16().collect()),
        description: Field::Absent,
        id: id.clone(),
        name: JsString(name.encode_utf16().collect()),
        preferred_values: Field::Absent,
        slot_settings: Field::Absent,
        type_,
        variant_options: Field::Absent,
    });
    graph.update_node(
        owner,
        NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
            definitions,
        ))]),
    )?;
    Ok(id)
}

/// What `bindProperties` returns: the props with each property in place of its default, and the
/// references each bound field records.
pub struct BoundProperties {
    pub props: JsValue,
    pub references: Vec<ComponentPropertyReference>,
}

/// `bindProperties(graph, source, type, parentId, componentId)`.
///
/// # Errors
/// The errors it throws.
pub fn bind_properties(
    graph: &mut Graph,
    source: &JsValue,
    node_type: &str,
    parent_id: &JsString,
    lookup: Lookup<'_>,
    ids: &mut PropertyIds,
) -> Result<BoundProperties, String> {
    let mut props = match source {
        JsValue::Object(object) => object.clone(),
        _ => JsObject::new(),
    };
    if props
        .get("properties")
        .is_some_and(|value| !matches!(value, JsValue::Undefined))
        && node_type != "INSTANCE"
    {
        return Err(
            "Error: Only instances accept properties; bind a field to property() instead"
                .to_owned(),
        );
    }
    let mut references = Vec::new();
    let entries: Vec<(Vec<u16>, JsValue)> = props
        .iter()
        .map(|(key, value)| (key.to_vec(), value.clone()))
        .collect();
    for (key, value) in entries {
        if !is_component_property(&value) {
            continue;
        }
        let key = String::from_utf16_lossy(&key);
        let Some((type_, field, node)) = bound_prop(&key) else {
            return Err(format!(
                "Error: property() binds text, visible, or of, not {key}"
            ));
        };
        if let Some(node) = node
            && node != node_type
        {
            return Err(format!(
                "Error: property() in {key} needs {}",
                if node == "TEXT" {
                    "<Text>"
                } else {
                    "<Instance>"
                }
            ));
        }
        let name = component_property_name(&value).unwrap_or_default();
        let default = component_property_default(&value);
        let expected = if type_ == ComponentPropertyType::Boolean {
            "boolean"
        } else {
            "string"
        };
        let matches_expected = matches!(
            (&default, type_ == ComponentPropertyType::Boolean),
            (Some(JsValue::Bool(_)), true) | (Some(JsValue::String(_)), false)
        );
        if !matches_expected {
            return Err(format!(
                "Error: Component property {name} in {key} takes a {expected} default"
            ));
        }
        let default = default.unwrap_or(JsValue::Undefined);
        let mut default_text = show(&JsString(ops::to_js_string(&default)?));
        if type_ == ComponentPropertyType::InstanceSwap {
            let Some(id) = lookup(graph, &JsString(default_text.encode_utf16().collect())) else {
                return Err(format!(
                    "Error: <Instance> component not found: {default_text}"
                ));
            };
            default_text = show(&id);
        }
        let owner = property_owner(graph, parent_id)?;
        let property_id = ensure_definition(graph, &owner, &name, type_, &default_text, ids)?;
        references.push(ComponentPropertyReference { field, property_id });
        props.insert(key.as_str(), default);
    }
    Ok(BoundProperties {
        props: JsValue::Object(props),
        references,
    })
}

/// `parseVariantValues(name)`: the `State=On, Size=Large` pairs of a variant's name.
fn parse_variant_values(name: &str) -> Vec<(String, String)> {
    let mut values: Vec<(String, String)> = Vec::new();
    for entry in name.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let (key, rest) = match entry.split_once('=') {
            Some((key, rest)) => (key, rest),
            None => (entry, ""),
        };
        let property = key.trim();
        let value = rest.trim();
        if property.is_empty() || value.is_empty() {
            continue;
        }
        match values.iter_mut().find(|(known, _)| known == property) {
            Some((_, existing)) => *existing = value.to_owned(),
            None => values.push((property.to_owned(), value.to_owned())),
        }
    }
    values
}

/// `inferComponentSetProperties(graph, componentSetId)`: variant properties from the variants'
/// names, such as `State=On`.
///
/// # Errors
/// A graph write fails.
pub fn infer_component_set_properties(
    graph: &mut Graph,
    component_set_id: &JsString,
    ids: &mut PropertyIds,
) -> Result<(), String> {
    let Some(component_set) = graph.node(component_set_id) else {
        return Ok(());
    };
    if kind(component_set) != "COMPONENT_SET" {
        return Ok(());
    }
    let existing = definitions(component_set);
    let variants: Vec<JsString> = graph
        .get_children(component_set_id)
        .into_iter()
        .filter(|id| graph.node(id).is_some_and(|node| kind(node) == "COMPONENT"))
        .collect();
    let mut options: Vec<(String, Vec<String>)> = Vec::new();
    let mut values_by_id: Vec<(JsString, Vec<(String, String)>)> = Vec::new();
    for variant in &variants {
        let Some(node) = graph.node(variant) else {
            continue;
        };
        let name = show(&node.name.value().cloned().unwrap_or_default());
        let values = parse_variant_values(&name);
        for (property, value) in &values {
            match options.iter_mut().find(|(known, _)| known == property) {
                Some((_, list)) => {
                    if !list.contains(value) {
                        list.push(value.clone());
                    }
                }
                None => options.push((property.clone(), vec![value.clone()])),
            }
        }
        values_by_id.push((variant.clone(), values));
    }
    let mut added: Vec<ComponentPropertyDefinition> = Vec::new();
    for (name, values) in &options {
        if existing.iter().any(|definition| {
            definition.type_ == ComponentPropertyType::Variant && show(&definition.name) == *name
        }) {
            continue;
        }
        added.push(ComponentPropertyDefinition {
            default_value: JsString(
                values
                    .first()
                    .cloned()
                    .unwrap_or_default()
                    .encode_utf16()
                    .collect(),
            ),
            description: Field::Absent,
            id: ids.next_component_property_id()?,
            name: JsString(name.encode_utf16().collect()),
            preferred_values: Field::Absent,
            slot_settings: Field::Absent,
            type_: ComponentPropertyType::Variant,
            variant_options: Field::Value(
                values
                    .iter()
                    .map(|value| JsString(value.encode_utf16().collect()))
                    .collect(),
            ),
        });
    }
    for (variant, values) in values_by_id {
        graph.update_node(
            &variant,
            NodePatch(vec![NodeField::Componentpropertyvalues(Slot::Value(
                Record(
                    values
                        .iter()
                        .map(|(key, value)| {
                            (
                                JsString(key.encode_utf16().collect()),
                                JsString(value.encode_utf16().collect()),
                            )
                        })
                        .collect(),
                ),
            ))]),
        )?;
    }
    let mut definitions = existing;
    definitions.extend(added);
    graph.update_node(
        component_set_id,
        NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
            definitions,
        ))]),
    )?;
    Ok(())
}
