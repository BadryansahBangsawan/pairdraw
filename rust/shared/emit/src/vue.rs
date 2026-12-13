//! `packages/emit/src/vue.ts`: the Vue template printer, its HTML escaping (the `entities`
//! package's `escapeText`/`escapeAttribute`) and single-file components over the TS printer.

use serde_json::{Value, json};

use crate::estree::{print_expression, print_module};

/// `escapeText` of `entities@8.0.0`: `&`, `<`, `>` and U+00A0.
pub fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            _ => out.push(c),
        }
    }
    out
}

/// `escapeAttribute`: `"`, `&` and U+00A0.
pub fn escape_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\u{a0}' => out.push_str("&nbsp;"),
            _ => out.push(c),
        }
    }
    out
}

/// `templateText`: text escaped for HTML, with `{` written as an entity so Vue cannot read an
/// interpolation in it.
fn template_text(value: &str) -> String {
    escape_text(value).replace('{', "&#123;")
}

fn get<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    node.as_object().and_then(|object| object.get(key))
}

fn is_undefined(node: &Value) -> bool {
    matches!(node, Value::Object(object) if object.len() == 1 && object.get("$undefined") == Some(&Value::Bool(true)))
}

/// `node.type`, with the TypeError a property read on `null`/`undefined` raises.
fn kind(node: &Value) -> Result<String, String> {
    if node.is_null() || is_undefined(node) {
        let which = if node.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot read properties of {which} (reading 'type')"
        ));
    }
    Ok(get(node, "type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string())
}

fn undefined_value() -> Value {
    crate::js::undefined()
}

fn truthy(node: &Value) -> bool {
    match node {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(_) => true,
    }
}

fn print_attribute(item: &Value) -> Result<String, String> {
    let attribute_type = kind(item)?;
    if attribute_type.is_empty() {
        return Err("TypeError: Cannot read properties of undefined (reading 'includes')".into());
    }
    if attribute_type == "static" {
        let name = get(item, "name").and_then(Value::as_str).unwrap_or("");
        let value = get(item, "value").and_then(Value::as_str).unwrap_or("");
        return Ok(format!("{name}=\"{}\"", escape_attribute(value)));
    }
    let expression_value = get(item, "expression")
        .cloned()
        .unwrap_or_else(undefined_value);
    let expression = &expression_value;
    let value = escape_attribute(&print_expression(expression)?);
    match attribute_type.as_str() {
        "bound" => {
            let name = get(item, "name").and_then(Value::as_str).unwrap_or("");
            Ok(format!(":{name}=\"{value}\""))
        }
        "if" => Ok(format!("v-if=\"{value}\"")),
        "spread" => Ok(format!("v-bind=\"{value}\"")),
        _ => match get(item, "argument").and_then(Value::as_str) {
            Some(argument) => Ok(format!("v-model:{argument}=\"{value}\"")),
            None => Ok(format!("v-model=\"{value}\"")),
        },
    }
}

fn print_inline(node: &Value) -> Result<String, String> {
    match kind(node)?.as_str() {
        "text" => Ok(template_text(
            get(node, "value").and_then(Value::as_str).unwrap_or(""),
        )),
        "interpolation" => {
            let expression_value = get(node, "expression")
                .cloned()
                .unwrap_or_else(undefined_value);
            let printed = print_expression(&expression_value)?;
            if printed.contains("}}") {
                return Err(format!(
                    "An interpolated expression cannot contain \"}}\": {printed}"
                ));
            }
            Ok(format!("{{{{ {printed} }}}}"))
        }
        _ => {
            let tag = get(node, "tag").and_then(Value::as_str).unwrap_or("");
            let mut attributes = vec![tag.to_string()];
            match get(node, "attributes") {
                Some(Value::Array(items)) => {
                    for item in items {
                        attributes.push(print_attribute(item)?);
                    }
                }
                _ => {
                    return Err(
                        "TypeError: Cannot read properties of undefined (reading 'map')".into(),
                    );
                }
            }
            let open = attributes.join(" ");
            let children = match get(node, "children") {
                Some(Value::Array(children)) => children,
                _ => {
                    return Err(
                        "TypeError: Cannot read properties of undefined (reading 'map')".into(),
                    );
                }
            };
            if !children.is_empty() {
                let mut inner = String::new();
                for child in children {
                    inner.push_str(&print_inline(child)?);
                }
                Ok(format!("<{open}>{inner}</{tag}>"))
            } else {
                Ok(format!("<{open} />"))
            }
        }
    }
}

fn print_node(node: &Value, depth: usize) -> Result<String, String> {
    let indent = "  ".repeat(depth);
    if kind(node)? != "element" {
        return Ok(format!("{indent}{}", print_inline(node)?));
    }
    let children = match get(node, "children") {
        Some(Value::Array(children)) => children,
        _ => return Err("TypeError: Cannot read properties of undefined (reading 'some')".into()),
    };
    let has_text = children
        .iter()
        .any(|child| kind(child).map(|kind| kind != "element").unwrap_or(true));
    if has_text {
        return Ok(format!("{indent}{}", print_inline(node)?));
    }
    let tag = get(node, "tag").and_then(Value::as_str).unwrap_or("");
    let mut attributes = vec![tag.to_string()];
    match get(node, "attributes") {
        Some(Value::Array(items)) => {
            for item in items {
                attributes.push(print_attribute(item)?);
            }
        }
        _ => return Err("TypeError: Cannot read properties of undefined (reading 'map')".into()),
    }
    let open = attributes.join(" ");
    match Some(children) {
        Some(children) if !children.is_empty() => {
            let mut lines = vec![format!("{indent}<{open}>")];
            for child in children {
                lines.push(print_node(child, depth + 1)?);
            }
            lines.push(format!("{indent}</{tag}>"));
            Ok(lines.join("\n"))
        }
        _ => Ok(format!("{indent}<{open} />")),
    }
}

/// `attribute`: `name="value"`.
pub fn attribute(name: &str, value: &str) -> Value {
    json!({ "type": "static", "name": name, "value": value })
}

/// `bound`: `:name="expression"`.
pub fn bound(name: &str, expression: Value) -> Value {
    json!({ "type": "bound", "name": name, "expression": expression })
}

/// `model`: `v-model` or `v-model:argument` on the expression.
pub fn model(expression: Value, argument: Option<&str>) -> Value {
    let mut object = serde_json::Map::new();
    object.insert("type".into(), json!("model"));
    object.insert("expression".into(), expression);
    if let Some(argument) = argument {
        object.insert("argument".into(), json!(argument));
    }
    Value::Object(object)
}

/// `renderIf`: `v-if="expression"`.
pub fn render_if(expression: Value) -> Value {
    json!({ "type": "if", "expression": expression })
}

/// `spread`: `v-bind="expression"`.
pub fn spread(expression: Value) -> Value {
    json!({ "type": "spread", "expression": expression })
}

/// A text node.
pub fn text(value: String) -> Value {
    json!({ "type": "text", "value": value })
}

/// `interpolation`: `{{ expression }}`.
pub fn interpolation(expression: Value) -> Value {
    json!({ "type": "interpolation", "expression": expression })
}

/// An element with its attributes and children.
pub fn element(tag: &str, attributes: Vec<Value>, children: Vec<Value>) -> Value {
    json!({
        "type": "element",
        "tag": tag,
        "attributes": attributes,
        "children": children
    })
}

/// `printTemplate` (`vue.ts:118`): a template's markup, one element per line.
pub fn print_template(root: &Value) -> Result<String, String> {
    print_node(root, 0)
}

fn has_script(script: &Value) -> Result<bool, String> {
    Ok(!print_module(script)?.trim().is_empty())
}

/// `templateElements`: the element and its element descendants, depth first.
fn template_elements<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    if kind(node).map(|kind| kind == "element").unwrap_or(false) {
        out.push(node);
        if let Some(Value::Array(children)) = get(node, "children") {
            for child in children {
                template_elements(child, out);
            }
        }
    }
}

/// `componentElements` (`vue.ts:149`): a null slot for each block the component writes.
pub fn component_elements(node: &Value) -> Result<Vec<Value>, String> {
    component_elements_inner(node)
}

fn destructure(node: &Value, property: &str) -> Result<Value, String> {
    if node.is_null() {
        return Err(format!(
            "TypeError: Cannot destructure property '{property}' of 'object null' as it is null."
        ));
    }
    if is_undefined(node) {
        return Err(format!(
            "TypeError: Cannot destructure property '{property}' of 'undefined' as it is undefined."
        ));
    }
    Ok(get(node, property).cloned().unwrap_or_else(undefined_value))
}

fn component_elements_inner(node: &Value) -> Result<Vec<Value>, String> {
    let script_value = destructure(node, "script")?;
    let template_value = destructure(node, "template")?;
    let script = &script_value;
    let template = &template_value;
    let style = get(node, "style");
    let mut out: Vec<Value> = Vec::new();
    if has_script(script)? {
        out.push(Value::Null);
    }
    out.push(Value::Null);
    let mut elements = Vec::new();
    template_elements(template, &mut elements);
    out.extend(elements.into_iter().cloned());
    if style.is_some_and(truthy) {
        out.push(Value::Null);
    }
    Ok(out)
}

fn raw_block(tag: &str, content: &str) -> String {
    let trimmed = content.trim();
    // Replace a closing tag in the content so it cannot end the block early: `<\/`.
    let mut body = String::new();
    let mut rest = trimmed;
    while let Some(position) = rest.to_ascii_lowercase().find("</") {
        let after = &rest[position + 2..];
        let is_block = after.len() >= 6
            && (after[..6].eq_ignore_ascii_case("script")
                || after[..5].eq_ignore_ascii_case("style"));
        body.push_str(&rest[..position]);
        if is_block {
            body.push_str("<\\/");
        } else {
            body.push_str("</");
        }
        rest = after;
    }
    body.push_str(rest);
    let tag_name = tag.split(' ').next().unwrap_or(tag);
    format!("<{tag}>\n{body}\n</{tag_name}>")
}

/// `printComponent` (`vue.ts:163`): script setup, template and scoped style.
pub fn print_component(node: &Value) -> Result<String, String> {
    let script_value = destructure(node, "script")?;
    let template_value = destructure(node, "template")?;
    let script = &script_value;
    let template = &template_value;
    let style = get(node, "style").and_then(Value::as_str);
    let code = print_module(script)?;
    let mut blocks: Vec<String> = Vec::new();
    if !code.trim().is_empty() {
        blocks.push(raw_block("script setup lang=\"ts\"", &code));
    }
    blocks.push(format!(
        "<template>\n{}\n</template>",
        print_node(template, 1)?
    ));
    if let Some(style) = style.filter(|style| !style.is_empty()) {
        blocks.push(raw_block("style scoped", style));
    }
    Ok(format!("{}\n", blocks.join("\n\n")))
}

/// The component shape the printers take, for tests and callers that build one.
pub fn component(script: Value, template: Value, style: Option<String>) -> Value {
    let mut object = serde_json::Map::new();
    object.insert("script".into(), script);
    object.insert("template".into(), template);
    if let Some(style) = style {
        object.insert("style".into(), json!(style));
    }
    Value::Object(object)
}
