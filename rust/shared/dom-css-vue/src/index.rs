//! `vue.ts`: a component as a Vue single-file component on Reka UI, its variants' state styles
//! in a scoped stylesheet, its parts as Reka components, and its props from the behaviour and
//! its other variant properties.

use std::collections::{BTreeSet, HashMap, HashSet};

use dom_css_components::fields::progress_width;
use dom_css_components::icons::{
    IconDrawing, IconImport, IconNamer, drawing_imports, icon_drawing, icon_import_declarations,
};
use dom_css_components::model_types::{
    ComponentBinding, ComponentElement, ComponentModel, ComponentNode, ComponentReference,
    IconReference, ShaderLayer, draws_input,
};
use dom_css_components::shaders::{
    SHADER_CANVAS, drawn_effects, shader_css, shader_effect_name, shader_import,
};
use dom_css_components::styling::component_classes;
use dom_css_graph::components::claim_name;
use dom_css_states::css::state_styles_to_css;
use emit::{estree as es, vue};
use js_value::{JsValue, to_json};
use serde_json::{Value, json};

/// A kind's Reka components, by part.
type RekaParts = &'static [(&'static str, &'static str)];

/// The Reka UI components a kind renders, by part, and the prop its model binds.
fn reka(kind: &str) -> Option<(RekaParts, Option<&'static str>)> {
    Some(match kind {
        "switch" => (
            &[("root", "SwitchRoot"), ("thumb", "SwitchThumb")],
            Some("modelValue"),
        ),
        "checkbox" => (
            &[("root", "CheckboxRoot"), ("indicator", "CheckboxIndicator")],
            Some("modelValue"),
        ),
        "toggle" => (&[("root", "Toggle")], Some("modelValue")),
        "collapsible" => (
            &[
                ("root", "CollapsibleRoot"),
                ("trigger", "CollapsibleTrigger"),
                ("content", "CollapsibleContent"),
            ],
            Some("open"),
        ),
        "tabs" => (
            &[
                ("root", "TabsRoot"),
                ("list", "TabsList"),
                ("trigger", "TabsTrigger"),
                ("content", "TabsContent"),
            ],
            Some("modelValue"),
        ),
        "radioGroup" => (&[("root", "RadioGroupRoot")], Some("modelValue")),
        "toggleGroup" => (&[("root", "ToggleGroupRoot")], Some("modelValue")),
        "accordion" => (&[("root", "AccordionRoot")], Some("modelValue")),
        "radioGroupItem" => (
            &[
                ("root", "RadioGroupItem"),
                ("indicator", "RadioGroupIndicator"),
            ],
            None,
        ),
        "toggleGroupItem" => (&[("root", "ToggleGroupItem")], None),
        "accordionItem" => (
            &[
                ("root", "AccordionItem"),
                ("trigger", "AccordionTrigger"),
                ("content", "AccordionContent"),
            ],
            None,
        ),
        "slider" => (
            &[
                ("root", "SliderRoot"),
                ("track", "SliderTrack"),
                ("range", "SliderRange"),
                ("thumb", "SliderThumb"),
            ],
            Some("modelValue"),
        ),
        "progress" => (
            &[("root", "ProgressRoot"), ("indicator", "ProgressIndicator")],
            Some("modelValue"),
        ),
        "numberField" => (
            &[
                ("root", "NumberFieldRoot"),
                ("increment", "NumberFieldIncrement"),
                ("decrement", "NumberFieldDecrement"),
            ],
            Some("modelValue"),
        ),
        // Reka has no text field; the root is the design's own element around a native input.
        // A component without a behaviour is the design's own elements.
        "button" | "textField" | "textarea" | "plain" => (&[], None),
        _ => return None,
    })
}

/// Kinds whose two-way value is their input's, which binds it rather than the root.
fn input_model(kind: &str) -> bool {
    matches!(kind, "textField" | "textarea")
}

/// Whether the caller's attributes go to the field's input: it is a field, and draws one.
fn attrs_to_input(component: &ComponentModel) -> bool {
    input_model(&component.kind) && draws_input(&component.tree)
}

/// The caller's attributes but `class`, which the root takes, for a field's input.
fn input_attrs() -> Result<Value, String> {
    crate::parse_expression("{ ...$attrs, class: undefined }")
}

/// The caller's `class`, which a field's root takes since its attributes go to the input.
fn root_class() -> Result<Value, String> {
    crate::parse_expression("$attrs.class")
}

/// `disabled || undefined`, so a native button sets `data-disabled` only while disabled.
fn disabled_flag() -> Result<Value, String> {
    crate::parse_expression("disabled || undefined")
}

/// `HEADING_RESET`, joined as a style: the heading an accordion item's trigger sits in.
const HEADING_STYLE: &str = "margin: 0; font: inherit";

/// What a group's root fixes: one item chosen at a time, and an accordion that can all close.
fn root_attributes(kind: &str) -> Result<Vec<Value>, String> {
    Ok(match kind {
        "toggleGroup" => vec![vue::attribute("type", "single")],
        "accordion" => vec![
            vue::attribute("type", "single"),
            vue::bound("collapsible", crate::parse_expression("true")?),
        ],
        _ => Vec::new(),
    })
}

/// What a template uses, which its script imports and declares.
pub struct TemplateUses<'a> {
    pub component: &'a ComponentModel,
    pub kind: String,
    /// The list a slider's root binds, standing in for its single value.
    pub slider_values: Option<String>,
    /// Reka components, sorted as its import lists them.
    pub reka: BTreeSet<String>,
    /// Other generated components.
    pub components: BTreeSet<String>,
    /// Whether an icon is drawn by Iconify.
    pub icons: bool,
    /// The package icons come from, and what the icons drawn from it import.
    pub icon_package: String,
    pub icon_imports: Vec<IconImport>,
    /// Names an icon's imports apart from the component's other names.
    pub namer: IconNamer,
    /// How the component is styled, and the class each readable class stands for.
    pub styling: String,
    pub classes: HashMap<String, String>,
    /// Effects of the `shaders` library its layers fill with, in name order.
    pub shaders: BTreeSet<String>,
    /// A ref per nested control drawn on, which its `v-model` binds.
    pub models: Vec<String>,
    pub taken: HashSet<String>,
}

impl TemplateUses<'_> {
    /// The class a layer's readable class name stands for, as the component is styled.
    fn class_of(&self, class_name: &str) -> String {
        if self.styling == "css" {
            return class_name.to_owned();
        }
        self.classes
            .get(class_name)
            .cloned()
            .unwrap_or_else(|| class_name.to_owned())
    }
}

/// `bindingAttributes`: a binding as the template attribute that carries it.
fn binding_attributes(
    binding: &ComponentBinding,
    uses: &TemplateUses,
    native: bool,
) -> Result<Vec<Value>, String> {
    let kind = uses.kind.as_str();
    Ok(match binding {
        ComponentBinding::Model { name } => {
            if input_model(kind) {
                return Ok(Vec::new());
            }
            // Reka's slider takes a list of values, which the model's single one stands in.
            let bound = uses.slider_values.clone().unwrap_or_else(|| name.clone());
            let Some((_, model)) = reka(kind) else {
                return Err("Cannot read properties of undefined (reading 'model')".into());
            };
            let argument = match model {
                Some("open") => Some("open"),
                _ => None,
            };
            vec![vue::model(es::identifier(&bound), argument)]
        }
        ComponentBinding::Prop { prop, attribute } => {
            vec![vue::bound(attribute, es::identifier(&prop.name))]
        }
        ComponentBinding::ModelProp { name, attribute } => {
            vec![vue::bound(attribute, es::identifier(name))]
        }
        ComponentBinding::Value => vec![vue::bound("value", es::identifier("value"))],
        // Reka sets `data-disabled` on its own roots; a native root needs it for the state styles.
        ComponentBinding::Disabled => {
            let mut attributes = Vec::new();
            if !native || kind == "button" {
                attributes.push(vue::bound("disabled", es::identifier("disabled")));
            }
            if native {
                attributes.push(vue::bound("data-disabled", disabled_flag()?));
            }
            attributes
        }
    })
}

/// The number range a slider, progress bar, or number field's root is given.
fn range_attributes(component: &ComponentModel) -> Result<Vec<Value>, String> {
    let Some(range) = &component.range else {
        return Ok(Vec::new());
    };
    // A progress bar only takes its maximum; its minimum is where the indicator is empty.
    if component.kind == "progress" {
        return Ok(vec![vue::bound("max", range_number(range.max)?)]);
    }
    Ok(vec![
        vue::bound("min", range_number(range.min)?),
        vue::bound("max", range_number(range.max)?),
        vue::bound("step", range_number(range.step)?),
    ])
}

/// `es.number` of a range field: a field the model omitted is `undefined`.
fn range_number(value: f64) -> Result<Value, String> {
    if value.is_nan() {
        return Err("Not a finite number: undefined".into());
    }
    es::number(value)
}

/// The width a progress bar's indicator draws its value at.
fn progress_style(component: &ComponentModel) -> Result<Vec<Value>, String> {
    let (Some(range), Some(model)) = (&component.range, &component.model) else {
        return Ok(Vec::new());
    };
    Ok(match progress_width(range, es::identifier(model))? {
        Some(style) => vec![vue::bound("style", style)],
        None => Vec::new(),
    })
}

/// `element`, recorded as drawing `layer_id`, so code can link back to that layer.
fn drawing(mut element: Value, layer_id: Option<&str>, _uses: &TemplateUses) -> Value {
    if let (Some(layer_id), Value::Object(object)) = (layer_id, &mut element) {
        object.insert("$layer".into(), Value::String(layer_id.to_owned()));
    }
    element
}

/// A field's input: Reka's for a number field, else a native input or textarea.
fn input_node(class_name: &str, uses: &mut TemplateUses) -> Result<Value, String> {
    if uses.kind == "numberField" {
        uses.reka.insert("NumberFieldInput".to_owned());
        return Ok(vue::element(
            "NumberFieldInput",
            vec![vue::attribute("class", &uses.class_of(class_name))],
            Vec::new(),
        ));
    }
    let component = uses.component;
    let mut attributes = vec![vue::attribute("class", &uses.class_of(class_name))];
    if let Some(model) = &component.model {
        attributes.push(vue::model(es::identifier(model), None));
    }
    let placeholder = component
        .text
        .as_ref()
        .and_then(|text| text.placeholder.clone());
    if let Some(placeholder) = placeholder {
        attributes.push(vue::attribute("placeholder", &placeholder));
    }
    // The caller's attributes, such as `name` or a placeholder of its own, after the design's.
    attributes.push(vue::spread(input_attrs()?));
    if component.disabled {
        attributes.push(vue::bound("disabled", es::identifier("disabled")));
    }
    let tag = if component.kind == "textarea" {
        "textarea"
    } else {
        "input"
    };
    Ok(vue::element(tag, attributes, Vec::new()))
}

/// An icon: its package's own component where it has the icon, Iconify's otherwise.
fn icon_element(node: &IconReference, uses: &mut TemplateUses) -> Result<Value, String> {
    let class_name = vue::attribute("class", &uses.class_of(&node.class_name));
    let drawn = icon_drawing(&node.icon, &uses.icon_package, "vue").map(|d| uses.namer.name(&d));
    let Some(drawn) = drawn else {
        uses.icons = true;
        return Ok(vue::element(
            ICONIFY,
            vec![vue::attribute("icon", &node.icon), class_name],
            Vec::new(),
        ));
    };
    uses.icon_imports.extend(drawing_imports(&drawn));
    Ok(match &drawn {
        IconDrawing::Component { import } => {
            vue::element(&import.local, vec![class_name], Vec::new())
        }
        IconDrawing::FontAwesome { import, component } => vue::element(
            &component.local,
            vec![
                vue::bound("icon", es::identifier(&import.local)),
                class_name,
            ],
            Vec::new(),
        ),
    })
}

/// The Iconify component, named apart from any component the design calls `Icon`.
const ICONIFY: &str = "IconifyIcon";

/// `upperFirst` of a name, as es-toolkit's string helper uppercases it.
fn upper_first(text: &str) -> String {
    String::from_utf16_lossy(&es_toolkit::upper_first(
        &text.encode_utf16().collect::<Vec<_>>(),
    ))
}

fn camel_case(text: &str) -> String {
    String::from_utf16_lossy(&es_toolkit::camel_case(
        &text.encode_utf16().collect::<Vec<_>>(),
    ))
}

fn reference(node: &ComponentReference, uses: &mut TemplateUses) -> Result<Value, String> {
    uses.components.insert(node.component.clone());
    let model = node.model.as_ref().map(|binding| {
        claim_name(
            &format!("{}{}", camel_case(&node.component), upper_first(binding)),
            &mut uses.taken,
        )
    });
    if let Some(model) = &model {
        uses.models.push(model.clone());
    }
    let mut attributes = vec![vue::attribute("class", &uses.class_of(&node.class_name))];
    for prop in &node.props {
        attributes.push(match &prop.value {
            JsValue::Bool(flag) => vue::bound(
                &prop.name,
                crate::parse_expression(if *flag { "true" } else { "false" })?,
            ),
            JsValue::String(text) => vue::attribute(&prop.name, &String::from_utf16_lossy(text)),
            _ => vue::attribute(&prop.name, ""),
        });
    }
    // The control stays operable, starting from the value the design draws.
    if let (Some(model), Some(binding)) = (&model, &node.model) {
        attributes.push(vue::model(es::identifier(model), Some(binding)));
    }
    Ok(vue::element(&node.component, attributes, Vec::new()))
}

/// A design element's attributes: what shows it, its part's own, the design's, and bindings.
fn element_attributes(
    node: &ComponentElement,
    uses: &TemplateUses,
    native: bool,
    button: bool,
) -> Result<Vec<Value>, String> {
    let root = node.part.as_deref() == Some("root");
    let mut attributes = Vec::new();
    if let Some(shown_by) = &node.shown_by {
        attributes.push(vue::render_if(es::identifier(shown_by)));
    }
    if button {
        attributes.push(vue::attribute("type", "button"));
    }
    if root {
        attributes.extend(root_attributes(&uses.kind)?);
        attributes.extend(range_attributes(uses.component)?);
    }
    if uses.kind == "progress" && node.part.as_deref() == Some("indicator") {
        attributes.extend(progress_style(uses.component)?);
    }
    for (name, value) in &node.attrs {
        if name == "class" {
            continue;
        }
        attributes.push(vue::attribute(name, value));
    }
    let mut classes = Vec::new();
    if let Some(class) = node.attrs.get("class").filter(|class| !class.is_empty()) {
        classes.push(class.clone());
    }
    let own = uses.class_of(&node.class_name);
    if !own.is_empty() {
        classes.push(own);
    }
    attributes.push(vue::attribute("class", &classes.join(" ")));
    if root && attrs_to_input(uses.component) {
        attributes.push(vue::bound("class", root_class()?));
    }
    if let Some(value) = &node.value {
        attributes.push(vue::attribute("value", value));
    }
    for binding in &node.bindings {
        attributes.extend(binding_attributes(binding, uses, native)?);
    }
    Ok(attributes)
}

fn js_string(value: &JsValue) -> Option<String> {
    match value {
        JsValue::String(text) => Some(String::from_utf16_lossy(text)),
        _ => None,
    }
}

/// A JavaScript value as the JSON value `es.json` writes it.
fn json_value(value: &JsValue) -> Value {
    let json = to_json(value);
    let text = String::from_utf16_lossy(&js_json::stringify(&json));
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn member<'a>(value: &'a JsValue, key: &str) -> Option<&'a JsValue> {
    match value {
        JsValue::Object(entries) => entries
            .iter()
            .find(|(name, _)| String::from_utf16_lossy(name) == key)
            .map(|(_, value)| value),
        _ => None,
    }
}

fn kebab_case(text: &str) -> String {
    String::from_utf16_lossy(&es_toolkit::kebab_case(
        &text.encode_utf16().collect::<Vec<_>>(),
    ))
}

/// An effect of a shader, and the effects behind it.
fn shader_effect(component: &JsValue, uses: &mut TemplateUses) -> Result<Value, String> {
    let kind = member(component, "type")
        .and_then(js_string)
        .unwrap_or_default();
    uses.shaders.insert(kind.clone());
    let mut attributes = Vec::new();
    if let Some(JsValue::Object(props)) = member(component, "props") {
        for (key, value) in props.iter() {
            let name = kebab_case(&String::from_utf16_lossy(key));
            attributes.push(match value {
                JsValue::String(text) => vue::attribute(&name, &String::from_utf16_lossy(text)),
                other => vue::bound(&name, es::json(&json_value(other))?),
            });
        }
    }
    let children = drawn_effects(member(component, "children"))
        .iter()
        .map(|child| shader_effect(child, uses))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(vue::element(
        &shader_effect_name(&kind),
        attributes,
        children,
    ))
}

/// A shader playing behind its layer's content, with telemetry off, as every export has it.
fn shader_canvas(shader: &ShaderLayer, uses: &mut TemplateUses) -> Result<Value, String> {
    let components = drawn_effects(member(&shader.preset, "components"));
    let effects = components
        .iter()
        .map(|component| shader_effect(component, uses))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(vue::element(
        SHADER_CANVAS,
        vec![
            vue::attribute("class", &uses.class_of(&shader.class_name)),
            vue::bound("disable-telemetry", es::json(&Value::Bool(true))?),
        ],
        effects,
    ))
}

fn design_element(node: &ComponentElement, uses: &mut TemplateUses) -> Result<Value, String> {
    let reka_part = match node.part.as_deref() {
        Some(part) => {
            let Some((parts, _)) = reka(&uses.kind) else {
                return Err("Cannot read properties of undefined (reading 'parts')".into());
            };
            parts.iter().find(|(name, _)| *name == part)
        }
        None => None,
    };
    let reka_component = reka_part.map(|(_, component)| (*component).to_owned());
    if let Some(component) = &reka_component {
        uses.reka.insert(component.clone());
    }
    let native = node.part.as_deref() == Some("root") && reka_component.is_none();
    let button = native && uses.kind == "button";
    let attributes = element_attributes(node, uses, native, button)?;
    let mut content = Vec::new();
    for child in &node.children {
        content.push(template_node(child, uses)?);
    }
    let children = match &node.shader {
        Some(shader) => {
            let mut children = vec![shader_canvas(shader, uses)?];
            children.extend(content.clone());
            children
        }
        None => content.clone(),
    };
    // A slot frame shows what the caller passes, or the design's content.
    let children = match &node.slot {
        Some(slot) => {
            let mut slot_children = Vec::new();
            if let Some(shader) = &node.shader {
                slot_children.push(shader_canvas(shader, uses)?);
            }
            slot_children.push(vue::element(
                "slot",
                vec![vue::attribute("name", slot)],
                content,
            ));
            slot_children
        }
        None => children,
    };
    let tag = reka_component.unwrap_or_else(|| {
        if button {
            "button".to_owned()
        } else {
            node.tag.clone()
        }
    });
    let element = drawing(
        vue::element(&tag, attributes, children),
        node.layer_id.as_deref(),
        uses,
    );
    // Reka puts an accordion item's trigger in a header, which carries the heading level.
    if uses.kind != "accordionItem" || node.part.as_deref() != Some("trigger") {
        return Ok(element);
    }
    uses.reka.insert("AccordionHeader".to_owned());
    Ok(vue::element(
        "AccordionHeader",
        vec![vue::attribute("style", HEADING_STYLE)],
        vec![element],
    ))
}

fn template_node(node: &ComponentNode, uses: &mut TemplateUses) -> Result<Value, String> {
    Ok(match node {
        ComponentNode::Text(value) => vue::text(value.clone()),
        ComponentNode::TextProp(name) => vue::interpolation(es::identifier(name)),
        ComponentNode::Element(element) => design_element(element, uses)?,
        ComponentNode::Reference(node) => {
            let drawn = reference(node, uses)?;
            drawing(drawn, node.layer_id.as_deref(), uses)
        }
        ComponentNode::Input {
            class_name,
            layer_id,
        } => {
            let drawn = input_node(class_name, uses)?;
            drawing(drawn, layer_id.as_deref(), uses)
        }
        ComponentNode::Icon(icon) => {
            let drawn = icon_element(icon, uses)?;
            drawing(drawn, icon.layer_id.as_deref(), uses)
        }
    })
}

/// Whether any prop has a default to give: `disabled`, a variant, a text, or a boolean.
fn has_defaults(component: &ComponentModel) -> bool {
    component.disabled
        || !component.props.is_empty()
        || !component.texts.is_empty()
        || !component.booleans.is_empty()
}

fn props_type(component: &ComponentModel) -> Result<Value, String> {
    let mut members: Vec<Value> = component
        .props
        .iter()
        .map(|prop| json!([prop.name, es::union_type(&prop.options), Value::Bool(true)]))
        .collect();
    if component.disabled {
        members.insert(
            0,
            json!(["disabled", crate::parse_type("boolean")?, Value::Bool(true)]),
        );
    }
    // A group's item always stands for a value, which has no default.
    if component.value_prop {
        members.insert(
            0,
            json!(["value", crate::parse_type("string")?, Value::Bool(false)]),
        );
    }
    for text in &component.texts {
        members.push(json!([
            text.name,
            crate::parse_type("string")?,
            Value::Bool(true)
        ]));
    }
    for prop in &component.booleans {
        members.push(json!([
            prop.name,
            crate::parse_type("boolean")?,
            Value::Bool(true)
        ]));
    }
    es::object_type(&Value::Array(members))
}

fn props_defaults(component: &ComponentModel) -> Result<Value, String> {
    let mut entries: Vec<Value> = Vec::new();
    if component.disabled {
        entries.push(json!(["disabled", crate::parse_expression("false")?]));
    }
    for prop in &component.props {
        entries.push(json!([prop.name, es::string(prop.default.clone())]));
    }
    for text in &component.texts {
        entries.push(json!([text.name, es::string(text.default.clone())]));
    }
    for prop in &component.booleans {
        entries.push(json!([
            prop.name,
            crate::parse_expression(if prop.default { "true" } else { "false" })?
        ]));
    }
    es::object(&Value::Array(entries))
}

fn props_declaration(component: &ComponentModel) -> Result<Vec<Value>, String> {
    if has_defaults(component) {
        return crate::body(
            &crate::parse_module("withDefaults(defineProps<$Props>(), $defaults)")?,
            vec![
                ("$Props", props_type(component)?),
                ("$defaults", props_defaults(component)?),
            ],
        );
    }
    crate::body(
        &crate::parse_module("defineProps<$Props>()")?,
        vec![("$Props", props_type(component)?)],
    )
}

/// A named import, with a local name where the component's differs.
fn named_import(names: &[String], source: &str, local: Option<(&str, &str)>) -> Value {
    let specifiers: Vec<Value> = names
        .iter()
        .map(|name| {
            let local_name = match local {
                Some((from, to)) if name == from => to,
                _ => name.as_str(),
            };
            json!({
                "type": "ImportSpecifier",
                "imported": es::identifier(name),
                "local": es::identifier(local_name)
            })
        })
        .collect();
    json!({
        "type": "ImportDeclaration",
        "importKind": "value",
        "specifiers": specifiers,
        "source": es::string(source.to_owned())
    })
}

/// What the script imports: Vue's helpers, Iconify, Reka, and other generated components.
fn script_imports(uses: &TemplateUses) -> Result<Vec<Value>, String> {
    let mut helpers = Vec::new();
    if uses.slider_values.is_some() {
        helpers.push("computed".to_owned());
    }
    if !uses.models.is_empty() {
        helpers.push("ref".to_owned());
    }
    let mut imports = Vec::new();
    if !helpers.is_empty() {
        imports.push(named_import(&helpers, "vue", None));
    }
    if uses.icons {
        imports.push(named_import(
            &["Icon".to_owned()],
            "@iconify/vue",
            Some(("Icon", ICONIFY)),
        ));
    }
    imports.extend(icon_import_declarations(&uses.icon_imports));
    if !uses.reka.is_empty() {
        imports.push(named_import(
            &uses.reka.iter().cloned().collect::<Vec<_>>(),
            "reka-ui",
            None,
        ));
    }
    if !uses.shaders.is_empty() {
        imports.push(shader_import(
            "shaders/vue",
            &uses.shaders.iter().cloned().collect::<Vec<_>>(),
        ));
    }
    let component_import = crate::parse_module("import $Component from '$path'")?;
    for name in &uses.components {
        imports.extend(crate::body(
            &component_import,
            vec![
                ("$Component", es::identifier(name)),
                ("$path", es::string(format!("./{name}.vue"))),
            ],
        )?);
    }
    Ok(imports)
}

/// The model's declaration: a choice, a number or text, or a boolean, and a slider's list.
fn model_declaration(
    component: &ComponentModel,
    uses: &TemplateUses,
) -> Result<Vec<Value>, String> {
    let Some(name) = &component.model else {
        return Ok(Vec::new());
    };
    let base = vec![
        ("$model", es::identifier(name)),
        ("$name", es::string(name.clone())),
    ];
    if let Some(choice) = &component.choice {
        let template = if choice.default.is_none() {
            "const $model = defineModel<$Type>($name)"
        } else {
            "const $model = defineModel<$Type>($name, { default: $default })"
        };
        let mut holes = base;
        holes.push(("$Type", es::union_type(&choice.options)));
        if let Some(default) = &choice.default {
            holes.push(("$default", es::string(default.clone())));
        }
        return crate::body(&crate::parse_module(template)?, holes);
    }
    if component.range.is_none() && component.text.is_none() {
        return crate::body(
            &crate::parse_module("const $model = defineModel<boolean>($name, { default: false })")?,
            base,
        );
    }
    let mut holes = base;
    holes.push((
        "$Type",
        crate::parse_type(if component.range.is_some() {
            "number"
        } else {
            "string"
        })?,
    ));
    holes.push((
        "$default",
        match (&component.range, &component.text) {
            (Some(range), _) => es::number(range.default)?,
            (None, Some(text)) => es::string(text.default.clone()),
            (None, None) => es::string(String::new()),
        },
    ));
    let mut statements = crate::body(
        &crate::parse_module("const $model = defineModel<$Type>($name, { default: $default })")?,
        holes,
    )?;
    if let Some(values) = &uses.slider_values {
        let template = crate::parse_module(
            "const $values = computed({\n  get: () => [$model.value],\n  set: (next: number[] | undefined) => {\n    $model.value = next?.[0] ?? $model.value\n  }\n})",
        )?;
        statements.extend(crate::body(
            &template,
            vec![
                ("$values", es::identifier(values)),
                ("$model", es::identifier(name)),
            ],
        )?);
    }
    Ok(statements)
}

fn script(component: &ComponentModel, uses: &TemplateUses) -> Result<Value, String> {
    let props = if component.value_prop || has_defaults(component) {
        props_declaration(component)?
    } else {
        Vec::new()
    };
    let mut refs = Vec::new();
    let template = crate::parse_module("const $name = ref(true)")?;
    for item in &uses.models {
        refs.extend(crate::body(
            &template,
            vec![("$name", es::identifier(item))],
        )?);
    }
    let options = if attrs_to_input(component) {
        crate::body(
            &crate::parse_module("defineOptions({ inheritAttrs: false })")?,
            Vec::new(),
        )?
    } else {
        Vec::new()
    };
    let mut body = script_imports(uses)?;
    body.extend(options);
    body.extend(props);
    body.extend(model_declaration(component, uses)?);
    body.extend(refs);
    Ok(json!({ "type": "Program", "sourceType": "module", "body": body }))
}

/// A component as a Vue single-file component on Reka UI.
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
}

/// How a generator writes a component.
#[derive(Default, Clone)]
pub struct ComponentGeneratorOptions {
    /// A stylesheet beside the component, by default, or Tailwind utilities in its markup.
    pub styling: Option<String>,
    /// The package icons come from.
    pub icons: Option<String>,
}

/// The layer each element of a printed component draws, in the order the elements open.
fn element_layers(elements: &[Value]) -> Vec<Option<String>> {
    elements
        .iter()
        .map(|element| {
            element
                .get("$layer")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect()
}

/// `vueComponent`: the single-file component, its item's files before it, and its entry.
pub fn vue_component(
    component: &ComponentModel,
    options: &ComponentGeneratorOptions,
) -> Result<GeneratedComponent, String> {
    let styling = options.styling.clone().unwrap_or_else(|| "css".to_owned());
    let mut taken: HashSet<String> = HashSet::new();
    for prop in &component.props {
        taken.insert(prop.name.clone());
    }
    for text in &component.texts {
        taken.insert(text.name.clone());
    }
    for prop in &component.booleans {
        taken.insert(prop.name.clone());
    }
    for slot in &component.slots {
        taken.insert(slot.name.clone());
    }
    if let Some(model) = &component.model {
        taken.insert(model.clone());
    }
    taken.insert("disabled".to_owned());
    let slider_values = if component.kind == "slider" && component.model.is_some() {
        Some(claim_name("values", &mut taken))
    } else {
        None
    };
    let icon_package = options
        .icons
        .clone()
        .unwrap_or_else(|| "iconify".to_owned());
    let mut reserved: Vec<String> = vec![ICONIFY.to_owned()];
    reserved.extend(taken.iter().cloned());
    let reserved: Vec<&str> = reserved.iter().map(String::as_str).collect();
    let classes = component_classes(component, &styling);
    let mut uses = TemplateUses {
        component,
        kind: component.kind.clone(),
        slider_values,
        reka: BTreeSet::new(),
        components: BTreeSet::new(),
        icons: false,
        icon_package,
        icon_imports: Vec::new(),
        namer: IconNamer::new(component, &reserved),
        styling: styling.clone(),
        classes,
        shaders: BTreeSet::new(),
        models: Vec::new(),
        taken,
    };
    let template = template_node(
        &ComponentNode::Element(Box::new(component.tree.clone())),
        &mut uses,
    )?;
    // Tailwind styles the markup itself; a stylesheet is written beside it otherwise.
    let style = if styling == "css" {
        let sheet = state_styles_to_css(&component.styles);
        let shader = shader_css(&component.tree);
        let mut parts = Vec::new();
        if !sheet.css.is_empty() {
            parts.push(sheet.css);
        }
        if !shader.is_empty() {
            parts.push(shader);
        }
        Some(parts.join("\n"))
    } else {
        None
    };
    let path = format!("{}.vue", component.name);
    // A group's items are their own component, which the group's template uses.
    let item = match &component.item {
        Some(item) => Some(vue_component(item, options)?),
        None => None,
    };
    let sfc = vue::component(script(component, &uses)?, template, style);
    let content = vue::print_component(&sfc)?;
    let layer_ids = element_layers(&vue::component_elements(&sfc)?);
    let mut files = match item {
        Some(item) => item.files,
        None => Vec::new(),
    };
    files.push(GeneratedFile {
        path: path.clone(),
        content,
        layer_ids: Some(layer_ids),
    });
    Ok(GeneratedComponent {
        files,
        entry_path: format!("./{path}"),
        entry_named: false,
        // `v-model` binds the value, and its prop takes a story's initial value.
        value_arg: component.model.clone(),
    })
}
