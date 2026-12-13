//! `react/index.ts`: a component as a React function on Radix UI, its parts as primitives, its
//! variants' state styles in a CSS module, and the files it generates.

use std::collections::HashMap;

use dom_css_components::icons::{
    IconDrawing, IconNamer, drawing_imports, icon_drawing, icon_import_declarations,
};
use dom_css_components::model_types::{
    ComponentBinding, ComponentElement, ComponentModel, ComponentNode, ComponentReference,
    IconReference, ShaderLayer,
};
use dom_css_components::shaders::{
    SHADER_CANVAS, drawn_effects, shader_css, shader_effect_attributes, shader_effect_name,
    shader_import,
};
use dom_css_components::styling::component_classes;
use dom_css_states::css::state_styles_to_css;
use emit::{estree as es, jsx};
use js_value::JsValue;
use serde_json::{Value, json};

use crate::fields::{input_element, input_props, number_state, part_attributes, prepend};
use crate::props::{parameters, props_type, react_import, single_props, value_arg};
use crate::radix::{default_of, primitive, radix};
use crate::shared::{MarkupUses, class_value, drawing, element_layers, is_native_button, numeric};

/// The Iconify component, named apart from any component the design calls `Icon`.
const ICONIFY: &str = "IconifyIcon";

/// `HEADING_RESET` (`behaviours/reset.ts:20`), in camel case for a style object.
const HEADING_RESET: [(&str, &str); 2] = [("margin", "0"), ("font", "inherit")];

fn heading_style() -> Result<Value, String> {
    let entries: Vec<Value> = HEADING_RESET
        .iter()
        .map(|(property, value)| {
            json!([
                String::from_utf16_lossy(&es_toolkit::camel_case(
                    &property.encode_utf16().collect::<Vec<_>>()
                )),
                es::string((*value).to_owned())
            ])
        })
        .collect();
    Ok(jsx::container(es::object(&Value::Array(entries))?))
}

/// What a group's root fixes: one item chosen at a time, and an accordion that can all close.
fn root_attributes(kind: &str) -> Vec<Value> {
    match kind {
        "toggleGroup" => vec![jsx::attribute(
            "type",
            Some(jsx::string_value("single".to_owned())),
        )],
        "accordion" => vec![
            jsx::attribute("type", Some(jsx::string_value("single".to_owned()))),
            jsx::attribute("collapsible", None),
        ],
        _ => Vec::new(),
    }
}

/// A Radix primitive's part, a native button, or the design's tag.
fn tag_of(node: &ComponentElement, kind: &str) -> String {
    if let (Some((namespace, parts)), Some(part)) = (radix(kind), node.part.as_deref())
        && let Some((_, component)) = parts.iter().find(|(name, _)| *name == part)
    {
        return format!("{}.{}", primitive(namespace), component);
    }
    if is_native_button(node, kind) {
        return "button".to_owned();
    }
    node.tag.clone()
}

/// `disabled || undefined`, so a native root sets `data-disabled` only while disabled.
fn disabled_flag(kind: &str) -> Result<Value, String> {
    crate::parse_expression(if kind == "numberField" {
        "disabled || undefined"
    } else {
        "props.disabled || undefined"
    })
}

/// An icon: its package's own component where it has the icon, Iconify's otherwise.
fn icon_element(node: &IconReference, uses: &mut MarkupUses, depth: f64) -> Result<Value, String> {
    let class_name = jsx::attribute(
        "className",
        Some(class_value(uses.class_of(&node.class_name))),
    );
    let found = icon_drawing(&node.icon, &uses.icon_package, "react");
    let drawn = found.map(|found| uses.namer.name(&found));
    let Some(drawn) = drawn else {
        uses.icons = true;
        return jsx::element(
            ICONIFY,
            Value::Array(vec![
                jsx::attribute("icon", Some(jsx::string_value(node.icon.clone()))),
                class_name,
            ]),
            json!([]),
            depth,
            None,
        );
    };
    uses.icon_imports.extend(drawing_imports(&drawn));
    match &drawn {
        IconDrawing::Component { import } => jsx::element(
            &import.local,
            Value::Array(vec![class_name]),
            json!([]),
            depth,
            None,
        ),
        IconDrawing::FontAwesome { import, component } => jsx::element(
            &component.local,
            Value::Array(vec![
                jsx::attribute("icon", Some(jsx::container(es::identifier(&import.local)))),
                class_name,
            ]),
            json!([]),
            depth,
            None,
        ),
    }
}

/// A reference's prop value: a bare name for true, `{false}`, or a string.
fn reference_value(value: &JsValue) -> Option<Value> {
    match value {
        JsValue::Bool(true) => None,
        JsValue::Bool(false) => Some(jsx::container(jsx::literal(Value::Bool(false)))),
        JsValue::String(text) => Some(jsx::string_value(String::from_utf16_lossy(text))),
        _ => Some(jsx::string_value(String::new())),
    }
}

fn reference(
    node: &ComponentReference,
    uses: &mut MarkupUses,
    depth: f64,
) -> Result<Value, String> {
    uses.use_component(&node.component);
    let class_name = jsx::attribute(
        "className",
        Some(class_value(uses.class_of(&node.class_name))),
    );
    let mut attributes = vec![class_name];
    for prop in &node.props {
        attributes.push(jsx::attribute(&prop.name, reference_value(&prop.value)));
    }
    if let Some(model) = &node.model {
        attributes.push(jsx::attribute(&default_of(model), None));
    }
    let element = jsx::element(
        &node.component,
        Value::Array(attributes),
        json!([]),
        depth,
        None,
    )?;
    Ok(drawing(element, node.layer_id.as_deref(), uses))
}

fn element(node: &ComponentNode, uses: &mut MarkupUses, depth: f64) -> Result<Value, String> {
    match node {
        ComponentNode::Text(value) => Ok(jsx::text(value.clone())),
        ComponentNode::TextProp(name) => Ok(jsx::container(es::identifier(name))),
        ComponentNode::Reference(reference_node) => reference(reference_node, uses, depth),
        ComponentNode::Input {
            class_name,
            layer_id,
        } => {
            let drawn = input_element(class_name, uses, depth)?;
            Ok(drawing(drawn, layer_id.as_deref(), uses))
        }
        ComponentNode::Icon(icon) => {
            let drawn = icon_element(icon, uses, depth)?;
            Ok(drawing(drawn, icon.layer_id.as_deref(), uses))
        }
        ComponentNode::Element(node) => design_element(node, uses, depth),
    }
}

/// The design's own classes, the state styles' module class, and on the root the caller's,
/// which the spread would otherwise lose to the generated one.
fn class_name_of(node: &ComponentElement, root: bool, uses: &MarkupUses) -> Result<Value, String> {
    let mut classes = Vec::new();
    if let Some(class) = node.attrs.get("class") {
        classes.push(es::string(class.clone()));
    }
    classes.push(uses.class_of(&node.class_name));
    if root {
        classes.push(crate::parse_expression("props.className")?);
    }
    if classes.len() == 1 {
        return Ok(classes.remove(0));
    }
    crate::fill(
        &crate::parse_expression("$classes.filter(Boolean).join(' ')")?,
        vec![("$classes", es::array(Value::Array(classes)))],
    )
}

/// What a root fixes before the caller's props: a group's single choice and its start, and a
/// slider's or progress bar's range and the value it starts at.
fn root_fixes(uses: &MarkupUses) -> Result<Vec<Value>, String> {
    let start = uses
        .choice
        .as_ref()
        .and_then(|choice| choice.default.clone());
    let range = uses.component.range.clone();
    let mut attributes = root_attributes(&uses.kind);
    if let Some(start) = start {
        attributes.push(jsx::attribute(
            "defaultValue",
            Some(jsx::string_value(start)),
        ));
    }
    if let Some(range) = &range
        && uses.kind == "slider"
    {
        attributes.push(jsx::attribute(
            "defaultValue",
            Some(jsx::container(es::array(json!([es::number(
                range.default
            )?])))),
        ));
        attributes.push(numeric("min", range.min)?);
        attributes.push(numeric("max", range.max)?);
        attributes.push(numeric("step", range.step)?);
    }
    if let Some(range) = &range
        && uses.kind == "progress"
    {
        // Radix takes a value within its range, as the indicator draws one.
        let clamped = crate::fill(
            &crate::parse_expression("Math.min($max, Math.max($min, value))")?,
            vec![
                ("$min", es::number(range.min)?),
                ("$max", es::number(range.max)?),
            ],
        )?;
        attributes.push(jsx::attribute("value", Some(jsx::container(clamped))));
        attributes.push(numeric("max", range.max)?);
    }
    Ok(attributes)
}

fn binding_attributes(
    node: &ComponentElement,
    kind: &str,
    native: bool,
) -> Result<Vec<Value>, String> {
    let mut attributes = Vec::new();
    for binding in &node.bindings {
        match binding {
            ComponentBinding::Prop { prop, attribute } => {
                attributes.push(jsx::attribute(
                    attribute,
                    Some(jsx::container(es::identifier(&prop.name))),
                ));
            }
            ComponentBinding::ModelProp { name, attribute } => {
                attributes.push(jsx::attribute(
                    attribute,
                    Some(jsx::container(crate::parse_expression(&format!(
                        "props.{name}"
                    ))?)),
                ));
            }
            // Radix sets `data-disabled` on its own roots; a native root needs it for the styles.
            ComponentBinding::Disabled if native => {
                attributes.push(jsx::attribute(
                    "data-disabled",
                    Some(jsx::container(disabled_flag(kind)?)),
                ));
            }
            _ => {}
        }
    }
    Ok(attributes)
}

/// A shader playing behind its layer's content, with telemetry off, as every export has it.
fn shader_canvas(shader: &ShaderLayer, uses: &mut MarkupUses, depth: f64) -> Result<Value, String> {
    let effects = drawn_effects(component_children(&shader.preset));
    let children = effect_children(&effects, uses, depth + 1.0)?;
    jsx::element(
        SHADER_CANVAS,
        Value::Array(vec![
            jsx::attribute(
                "className",
                Some(class_value(uses.class_of(&shader.class_name))),
            ),
            jsx::attribute("disableTelemetry", None),
        ]),
        Value::Array(children),
        depth,
        None,
    )
}

fn component_children(preset: &JsValue) -> Option<&JsValue> {
    match preset {
        JsValue::Object(object) => object.get("components"),
        _ => None,
    }
}

fn effect_children(
    effects: &[JsValue],
    uses: &mut MarkupUses,
    at: f64,
) -> Result<Vec<Value>, String> {
    let mut children = Vec::new();
    for component in effects {
        let kind = match member(component, "type") {
            Some(JsValue::String(text)) => String::from_utf16_lossy(text),
            _ => continue,
        };
        uses.use_shader(&kind);
        let nested = component_children(component)
            .map(|children| drawn_effects(Some(children)))
            .unwrap_or_default();
        let nested = effect_children(&nested, uses, at + 1.0)?;
        children.push(jsx::element(
            &shader_effect_name(&kind),
            Value::Array(shader_effect_attributes(component)?),
            Value::Array(nested),
            at,
            None,
        )?);
    }
    Ok(children)
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(object) => object.get(key),
        _ => None,
    }
}

/// Words alone stay on the element's line, where a line break would add a space.
fn words_only(node: &ComponentElement) -> bool {
    let only = (node.children.len() == 1).then(|| match &node.children[0] {
        ComponentNode::Text(_) => "text",
        ComponentNode::TextProp(_) => "textProp",
        _ => "other",
    });
    node.slot.is_none() && node.shader.is_none() && matches!(only, Some("text" | "textProp"))
}

fn design_element(
    node: &ComponentElement,
    uses: &mut MarkupUses,
    depth: f64,
) -> Result<Value, String> {
    let kind = uses.kind.clone();
    let root = node.part.as_deref() == Some("root");
    let native = root
        && !node.part.as_deref().is_some_and(|part| {
            radix(&kind).is_some_and(|(_, parts)| parts.iter().any(|(name, _)| *name == part))
        });
    let mut attributes = Vec::new();
    if is_native_button(node, &kind) {
        attributes.push(jsx::attribute(
            "type",
            Some(jsx::string_value("button".to_owned())),
        ));
    }
    if root {
        attributes.extend(root_fixes(uses)?);
        // The root passes the caller's props on, such as `checked` or `onClick`, unless its
        // input takes them.
        if input_props(&kind).is_none() {
            attributes.push(jsx::spread(es::identifier("props")));
        }
    }
    if let Some(value) = &node.value {
        attributes.push(jsx::attribute(
            "value",
            Some(jsx::string_value(value.clone())),
        ));
    }
    for (name, value) in &node.attrs {
        if name == "class" {
            continue;
        }
        attributes.push(jsx::attribute(name, Some(jsx::string_value(value.clone()))));
    }
    attributes.extend(part_attributes(node, uses)?);
    attributes.push(jsx::attribute(
        "className",
        Some(class_value(class_name_of(node, root, uses)?)),
    ));
    attributes.extend(binding_attributes(node, &kind, native)?);
    let inline = words_only(node);
    // Radix puts an accordion item's trigger in a header, which carries the heading level.
    let header = kind == "accordionItem" && node.part.as_deref() == Some("trigger");
    let child_depth = depth + if header { 2.0 } else { 1.0 };
    let mut children = Vec::new();
    if let Some(shader) = &node.shader {
        children.push(shader_canvas(shader, uses, child_depth)?);
    }
    let mut content = Vec::new();
    for child in &node.children {
        content.push(element(child, uses, child_depth)?);
    }
    if let Some(slot) = &node.slot {
        children.push(slot_content(slot, content, child_depth)?);
    } else {
        children.extend(content);
    }
    let drawn = drawing(
        jsx::element(
            &tag_of(node, &kind),
            Value::Array(attributes),
            Value::Array(children),
            depth + if header { 1.0 } else { 0.0 },
            Some(inline),
        )?,
        node.layer_id.as_deref(),
        uses,
    );
    let shown = if header {
        jsx::element(
            &format!("{}.Header", primitive("Accordion")),
            Value::Array(vec![jsx::attribute("style", Some(heading_style()?))]),
            Value::Array(vec![drawn]),
            depth,
            None,
        )?
    } else {
        drawn
    };
    Ok(match &node.shown_by {
        Some(prop) => when_shown(prop, shown),
        None => shown,
    })
}

fn logical(operator: &str, left: Value, right: Value) -> Value {
    json!({ "type": "LogicalExpression", "operator": operator, "left": left, "right": right })
}

/// `{content ?? <>…</>}`: what the caller passes for a slot, or the design's content.
fn slot_content(slot: &str, children: Vec<Value>, depth: f64) -> Result<Value, String> {
    Ok(jsx::container(logical(
        "??",
        es::identifier(slot),
        jsx::fragment(Value::Array(children), depth)?,
    )))
}

/// `{showIcon && <…/>}`: a layer a boolean prop shows.
fn when_shown(prop: &str, drawn: Value) -> Value {
    jsx::container(logical("&&", es::identifier(prop), drawn))
}

/// A generated component's files, and what its stories need to know about it.
pub struct GeneratedFile {
    pub path: String,
    pub content: String,
    pub layer_ids: Option<Vec<Option<String>>>,
}

pub struct GeneratedComponent {
    pub files: Vec<GeneratedFile>,
    pub entry_path: String,
    pub entry_named: bool,
    pub value_arg: Option<String>,
    pub value_list: Option<bool>,
}

/// The `MarkupUses` a generated component's markup is built with.
pub fn uses_for(component: &ComponentModel, styling: &str, icons: &str) -> MarkupUses {
    let classes: HashMap<String, String> = component_classes(component, styling);
    let mut reserved: Vec<String> = vec![
        ICONIFY.to_owned(),
        "styles".to_owned(),
        format!("{}Props", component.name),
    ];
    if let Some((namespace, _)) = radix(&component.kind) {
        reserved.push(namespace.to_owned());
        reserved.push(primitive(namespace));
    }
    let reserved: Vec<&str> = reserved.iter().map(String::as_str).collect();
    MarkupUses {
        component: component.clone(),
        kind: component.kind.clone(),
        choice: component.choice.clone(),
        components: Vec::new(),
        icons: false,
        icon_package: icons.to_owned(),
        icon_imports: Vec::new(),
        namer: IconNamer::new(component, &reserved),
        styling: styling.to_owned(),
        classes,
        shaders: Vec::new(),
    }
}

/// How a generator writes a component.
#[derive(Default, Clone)]
pub struct ComponentGeneratorOptions {
    /// A stylesheet beside the component, by default, or Tailwind utilities in its markup.
    pub styling: Option<String>,
    /// The package icons come from.
    pub icons: Option<String>,
}

fn module_template() -> &'static str {
    "import type { ComponentProps } from 'react'\n\nimport styles from '$styles'\n\nexport type $Props = $Type\n\nexport function $Name($params: $Props) {\n  return $body\n}\n"
}

/// A component as a React component on Radix UI.
pub fn react_component(
    component: &ComponentModel,
    options: &ComponentGeneratorOptions,
) -> Result<GeneratedComponent, String> {
    let styling = options.styling.clone().unwrap_or_else(|| "css".to_owned());
    let styles_path = format!("{}.module.css", component.name);
    let mut uses = uses_for(
        component,
        &styling,
        &options
            .icons
            .clone()
            .unwrap_or_else(|| "iconify".to_owned()),
    );
    let body = element(
        &ComponentNode::Element(Box::new(component.tree.clone())),
        &mut uses,
        1.0,
    )?;
    let mut imports: Vec<Value> = Vec::new();
    if uses.icons {
        imports.extend(
            crate::parse_module(&format!(
                "import {{ Icon as {ICONIFY} }} from '@iconify/react'"
            ))?
            .get("body")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        );
    }
    imports.extend(icon_import_declarations(&uses.icon_imports));
    if !uses.shaders.is_empty() {
        imports.push(shader_import("shaders/react", &uses.shaders));
    }
    if let Some((namespace, _)) = radix(&component.kind) {
        let import = crate::fill(
            &crate::parse_module("import { $Namespace as $Primitive } from 'radix-ui'")?,
            vec![
                ("$Namespace", es::identifier(namespace)),
                ("$Primitive", es::identifier(&primitive(namespace))),
            ],
        )?;
        imports.extend(
            import
                .get("body")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
        );
    }
    let mut components: Vec<String> = uses.components.clone();
    components.sort();
    for name in components {
        let import = crate::fill(
            &crate::parse_module("import { $Component } from '$path'")?,
            vec![
                ("$Component", es::identifier(&name)),
                ("$path", es::string(format!("./{name}"))),
            ],
        )?;
        imports.extend(
            import
                .get("body")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
        );
    }
    let module = crate::fill(
        &crate::parse_module(module_template())?,
        vec![
            ("$styles", es::string(format!("./{styles_path}"))),
            (
                "$Props",
                es::identifier(&format!("{}Props", component.name)),
            ),
            ("$Type", props_type(component)?),
            ("$Name", es::identifier(&component.name)),
            ("$params", parameters(component)?),
            ("$body", body.clone()),
        ],
    )?;
    let module_body = module
        .get("body")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if module_body.len() < 2 {
        return Err("unexpected module".to_owned());
    }
    let styles_import = module_body[1].clone();
    let mut rest = module_body[2..].to_vec();
    let state = match (&component.kind[..], &component.range) {
        ("numberField", Some(range)) => number_state(range)?,
        _ => Vec::new(),
    };
    if let Some(last) = rest.last_mut() {
        prepend(last, &state);
    }
    let react = react_import(
        !state.is_empty(),
        // A single choice group's props come from Radix's own type, not `ComponentProps`.
        single_props(&component.kind).is_none(),
        !component.slots.is_empty(),
    )?;
    let mut program_body = react;
    program_body.extend(imports);
    if uses.styling == "css" {
        program_body.push(styles_import);
    }
    program_body.extend(rest);
    let program = json!({ "type": "Program", "sourceType": "module", "body": program_body });
    let stylesheet = if uses.styling == "css" {
        let sheet = state_styles_to_css(&component.styles);
        let mut parts = Vec::new();
        if !sheet.css.is_empty() {
            parts.push(sheet.css);
        }
        let shader_css_text = shader_css(&component.tree);
        if !shader_css_text.is_empty() {
            parts.push(shader_css_text);
        }
        Some(GeneratedFile {
            path: styles_path.clone(),
            content: parts.join("\n"),
            layer_ids: None,
        })
    } else {
        None
    };
    let item = match &component.item {
        Some(item) => Some(react_component(item, options)?),
        None => None,
    };
    let mut files: Vec<GeneratedFile> = item.map_or_else(Vec::new, |item| item.files);
    files.push(GeneratedFile {
        path: format!("{}.tsx", component.name),
        content: format!("{}\n", jsx::print_module(&program)?),
        // The template is filled with copies, so the body, which holds all the JSX, is read.
        layer_ids: Some(element_layers(&body)),
    });
    if let Some(stylesheet) = stylesheet {
        files.push(stylesheet);
    }
    let (value_arg, value_list) = value_arg(&component.kind, component.model.as_deref());
    Ok(GeneratedComponent {
        files,
        entry_path: format!("./{}", component.name),
        entry_named: true,
        value_arg,
        value_list,
    })
}

/// The `.Header` member of the Accordion primitive, used by accordion items.
pub fn accordion_header() -> String {
    format!("{}.Header", primitive("Accordion"))
}
