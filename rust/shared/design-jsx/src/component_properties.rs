//! `component-properties.ts`: the graph writers that give an `<Instance>` its property values.

use js_value::{JsValue, ops};
use scene_graph::scene::Graph;
use scene_graph::scene::components::InstanceExposureIssue;
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyType, JsString, decode_node_patch,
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
        if SUPPORTED_PROPERTIES.contains(&show(&key).as_str()) {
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
