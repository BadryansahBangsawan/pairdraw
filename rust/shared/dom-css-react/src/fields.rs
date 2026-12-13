//! `react/fields.ts`: the props and markup of native controls — a number field's steppers and
//! input, a text field's input, and the state a number field keeps.

use dom_css_components::fields::{RangeModel, progress_width};
use dom_css_components::model_types::{ComponentElement, ComponentModel};
use emit::{estree as es, jsx};
use serde_json::{Value, json};

use crate::shared::{MarkupUses, class_value, numeric};

/// Kinds whose native input takes the caller's props, rather than their root.
pub fn input_props(kind: &str) -> Option<&'static str> {
    match kind {
        "textField" => Some("input"),
        "textarea" => Some("textarea"),
        _ => None,
    }
}

/// A number field's stepper parts: the part, its label, and the sign it changes the value by.
pub const STEPS: [(&str, &str, &str); 2] = [
    ("increment", "Increase", "+"),
    ("decrement", "Decrease", "-"),
];

/// What a part of a native or measured control needs: a stepper's step, an indicator's width.
pub fn part_attributes(node: &ComponentElement, uses: &MarkupUses) -> Result<Vec<Value>, String> {
    let Some(range) = &uses.component.range else {
        return Ok(Vec::new());
    };
    let Some(part) = &node.part else {
        return Ok(Vec::new());
    };
    if uses.kind == "progress" && part == "indicator" {
        let style = progress_width(range, es::identifier("value"))?;
        return Ok(match style {
            Some(style) => vec![jsx::attribute("style", Some(jsx::container(style)))],
            None => Vec::new(),
        });
    }
    let stepper = if uses.kind == "numberField" {
        STEPS.iter().find(|(name, _, _)| name == part)
    } else {
        None
    };
    let Some((_, label, sign)) = stepper else {
        return Ok(Vec::new());
    };
    let step = js_json_number(range.step);
    Ok(vec![
        jsx::attribute("aria-label", Some(jsx::string_value((*label).to_owned()))),
        jsx::attribute("disabled", Some(jsx::container(es::identifier("disabled")))),
        jsx::attribute(
            "onClick",
            Some(jsx::container(crate::parse_expression(&format!(
                "() => commit(value {sign} {step})"
            ))?)),
        ),
    ])
}

/// `String(range.step)`, as JavaScript spells it.
fn js_json_number(value: f64) -> String {
    emit::js::number_to_string(value)
}

/// A field's input: a number input that commits within its range, or the input or textarea.
pub fn input_element(class_name: &str, uses: &MarkupUses, depth: f64) -> Result<Value, String> {
    let class_attribute = jsx::attribute("className", Some(class_value(uses.class_of(class_name))));
    let Some(range) = &uses.component.range else {
        let start = uses
            .component
            .text
            .as_ref()
            .map(|text| text.default.clone());
        let placeholder = uses
            .component
            .text
            .as_ref()
            .and_then(|text| text.placeholder.clone());
        let mut attributes = Vec::new();
        if let Some(placeholder) = placeholder {
            attributes.push(jsx::attribute(
                "placeholder",
                Some(jsx::string_value(placeholder)),
            ));
        }
        if let Some(start) = start {
            attributes.push(jsx::attribute(
                "defaultValue",
                Some(jsx::string_value(start)),
            ));
        }
        // The input takes the caller's props, such as `name` or `onChange`.
        attributes.push(jsx::spread(es::identifier("props")));
        attributes.push(class_attribute);
        return jsx::element(
            input_props(&uses.kind).unwrap_or("input"),
            Value::Array(attributes),
            json!([]),
            depth,
            None,
        );
    };
    let attributes = vec![
        jsx::attribute("type", Some(jsx::string_value("number".to_owned()))),
        jsx::attribute(
            "value",
            Some(jsx::container(crate::parse_expression(
                "Number.isNaN(value) ? '' : value",
            )?)),
        ),
        jsx::attribute(
            "onChange",
            Some(jsx::container(crate::parse_expression(
                "(event) => setValue(event.target.valueAsNumber)",
            )?)),
        ),
        jsx::attribute(
            "onBlur",
            Some(jsx::container(crate::parse_expression(
                "() => commit(value)",
            )?)),
        ),
        numeric("min", range.min)?,
        numeric("max", range.max)?,
        numeric("step", range.step)?,
        jsx::attribute("disabled", Some(jsx::container(es::identifier("disabled")))),
        class_attribute,
    ];
    jsx::element("input", Value::Array(attributes), json!([]), depth, None)
}

/// A destructured prop, with the default it takes when the caller leaves it out.
#[derive(Clone, Debug)]
pub struct Parameter {
    pub name: String,
    pub default: Option<Value>,
}

/// Props a kind reads itself: a progress bar's value, a number field's start and changes.
pub fn kind_parameters(component: &ComponentModel) -> Result<Vec<Parameter>, String> {
    let Some(range) = &component.range else {
        return Ok(Vec::new());
    };
    match component.kind.as_str() {
        "progress" => Ok(vec![Parameter {
            name: "value".to_owned(),
            default: Some(es::number(range.default)?),
        }]),
        "numberField" => Ok(vec![
            Parameter {
                name: "defaultValue".to_owned(),
                default: Some(es::number(range.default)?),
            },
            Parameter {
                name: "onValueChange".to_owned(),
                default: None,
            },
            Parameter {
                name: "disabled".to_owned(),
                default: None,
            },
        ]),
        _ => Ok(Vec::new()),
    }
}

/// A number field's value: typed freely, and settled within its range when it loses focus or a
/// stepper moves it, which is when the caller hears of it.
pub fn number_state(range: &RangeModel) -> Result<Vec<Value>, String> {
    let module = crate::parse_module(
        "const [value, setValue] = useState(defaultValue)\nconst commit = (next: number) => {\n  const settled = Number.isNaN(next) ? $min : Math.min($max, Math.max($min, next))\n  setValue(settled)\n  onValueChange?.(settled)\n}",
    )?;
    let filled = crate::fill(
        &module,
        vec![
            ("$min", es::number(range.min)?),
            ("$max", es::number(range.max)?),
        ],
    )?;
    Ok(filled
        .get("body")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

/// The component function's statements before it returns, such as a number field's state.
pub fn prepend(declaration: &mut Value, statements: &[Value]) {
    if statements.is_empty() {
        return;
    }
    let function = es::child(Some(declaration), "declaration");
    let mut body = es::child(Some(&function), "body");
    let existing = es::children(Some(&body), "body");
    let mut next: Vec<Value> = statements.to_vec();
    next.extend(existing);
    let Some(object) = body.as_object_mut() else {
        return;
    };
    object.insert("body".to_owned(), Value::Array(next));
    if let Some(object) = declaration.as_object_mut() {
        let mut function = function;
        if let Some(function_object) = function.as_object_mut() {
            function_object.insert("body".to_owned(), body);
        }
        object.insert("declaration".to_owned(), function);
    }
}
