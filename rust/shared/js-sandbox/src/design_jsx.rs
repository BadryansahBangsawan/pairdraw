//! The Design JSX path's Rust half: the transform adapter, the component's evaluation source,
//! the host `h`/`fragment` and the element-tree resolution. QuickJS runs only sucrase, acorn and
//! the user's transformed code; the element tree it returns is built by [`host_h`].

use js_json::Json;
use rquickjs::function::{Opt, Rest};
use rquickjs::{Array, Ctx, Function, Object, Value};

use crate::harness;
use crate::jsx_baked::{ELEMENT_BINDINGS, HELPER_BINDINGS, REKA_ALIASES};

const RULE: &str =
    "Design JSX is one JSX expression, or statements that end with `return` and the JSX";
const DEPTH: u32 = 100;

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn json_string(value: &Json) -> Option<String> {
    match value {
        Json::Str(units) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// Runs the sucrase/acorn bridge with the driver's transform options.
fn sucrase(ctx: &Ctx<'_>, code: &str, with_lines: bool) -> Result<String, String> {
    let options = Object::new(ctx.clone()).map_err(|error| error.to_string())?;
    let transforms = Array::new(ctx.clone()).map_err(|error| error.to_string())?;
    transforms.set(0, "typescript").map_err(|e| e.to_string())?;
    transforms.set(1, "jsx").map_err(|e| e.to_string())?;
    options
        .set("transforms", transforms)
        .map_err(|e| e.to_string())?;
    options.set("jsxPragma", "__h").map_err(|e| e.to_string())?;
    options
        .set("jsxFragmentPragma", "__fragment")
        .map_err(|e| e.to_string())?;
    options
        .set("production", !with_lines)
        .map_err(|e| e.to_string())?;
    if with_lines {
        options
            .set("filePath", "design.jsx")
            .map_err(|e| e.to_string())?;
    }
    let bridge: Function = ctx
        .globals()
        .get("__jsx_transform")
        .map_err(|e| e.to_string())?;
    let reply: String = bridge.call((code, options)).map_err(|e| e.to_string())?;
    let parsed =
        js_json::parse(&utf16(&reply)).ok_or_else(|| "invalid transform reply".to_owned())?;
    if let Some(error) = parsed.get("error").and_then(json_string) {
        return Err(error);
    }
    parsed
        .get("ok")
        .and_then(json_string)
        .ok_or_else(|| "invalid transform reply".to_owned())
}

/// The JS exception's `message`, which QuickJS's own `Display` does not carry.
pub fn js_error(ctx: &Ctx<'_>, error: rquickjs::Error) -> String {
    js_error_in(ctx, error, "")
}

/// [`js_error`] with the source the engine failed on, which the wording of a syntax error in a
/// list depends on.
pub fn js_error_in(ctx: &Ctx<'_>, error: rquickjs::Error, code: &str) -> String {
    let caught = ctx.catch();
    if let Some(object) = caught.as_object()
        && let Ok(message) = object.get::<_, String>("message")
    {
        // The driver compares V8's wording for the engine's own messages.
        let message = if let Ok(normalize) = ctx.globals().get::<_, Function>("__jsx_v8_message")
            && let Ok(mapped) =
                normalize.call::<_, String>((caught, message.clone(), code.to_owned()))
        {
            mapped
        } else {
            message
        };
        if message == "invalid number literal" {
            return "Invalid or unexpected token".to_owned();
        }
        for prefix in ["TypeError: ", "Error: ", "RangeError: "] {
            if let Some(rest) = message.strip_prefix(prefix) {
                return rest.to_owned();
            }
        }
        return message;
    }
    error.to_string()
}

fn has_return(ctx: &Ctx<'_>, code: &str) -> Result<bool, String> {
    let check: Function = ctx
        .globals()
        .get("__jsx_has_return")
        .map_err(|e| e.to_string())?;
    check.call((code,)).map_err(|error| js_error(ctx, error))
}

fn js_whitespace(char: char) -> bool {
    char.is_whitespace() || char == '\u{feff}'
}

fn line_count(text: &str) -> usize {
    text.bytes().filter(|byte| *byte == b'\n').count()
}

fn transform_program(
    ctx: &Ctx<'_>,
    source: &str,
    with_lines: bool,
) -> Result<(String, usize), String> {
    let trimmed = source.trim_matches(js_whitespace);
    let leading = source.trim_start_matches(js_whitespace);
    let offset = line_count(&source[..source.len() - leading.len()]);
    let mut attempts = vec![format!("return ({trimmed})")];
    if trimmed.starts_with('<') {
        let mut fragment = String::from("return (<>");
        fragment.push_str(trimmed);
        fragment.push_str("</>)");
        attempts.push(fragment);
    }
    for body in attempts {
        if let Ok(code) = sucrase(ctx, &body, with_lines) {
            return Ok((code, offset));
        }
    }
    let code = sucrase(ctx, trimmed, with_lines).map_err(|error| format!("{RULE}: {error}"))?;
    if !has_return(ctx, &code)? {
        return Err(format!("{RULE}; these statements return nothing."));
    }
    Ok((code, offset))
}

pub fn transform_expression(ctx: &Ctx<'_>, source: &str) -> Result<String, String> {
    Ok(transform_program(ctx, source, false)?.0)
}

pub fn transform_design_jsx_program(
    ctx: &Ctx<'_>,
    source: &str,
) -> Result<(String, usize), String> {
    transform_program(ctx, source, true)
}

/// `stripHTMLComments` (`packages/design-jsx/src/render.ts:120`): HTML comments outside JSX tags
/// and strings are removed, frames tracked as that scanner does.
pub fn strip_html_comments(source: &str) -> String {
    #[derive(Clone, Copy, PartialEq)]
    enum Frame {
        Code,
        Text,
        Open,
        Close,
    }
    fn string_end(source: &[u8], start: usize, escapes: bool) -> usize {
        let quote = source[start];
        let mut i = start + 1;
        while i < source.len() && source[i] != quote {
            i += if escapes && source[i] == b'\\' { 2 } else { 1 };
        }
        (i + 1).min(source.len())
    }
    fn starts_tag(source: &[u8], next: usize, frame: Frame, before: &[u8]) -> bool {
        let following = source.get(next).copied().unwrap_or(0);
        let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$';
        if frame == Frame::Text {
            return word(following) || matches!(following, b'/' | b'>');
        }
        if !(word(following) || following == b'>') {
            return false;
        }
        let mut end = before.len().saturating_sub(1);
        while end > 0 && before[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        let previous = &before[..end];
        let last = previous.last().copied().unwrap_or(0);
        let closes_expression = last.is_ascii_alphanumeric()
            || last == b'$'
            || last == b')'
            || last == b']'
            || last == b'.';
        let returns = previous.ends_with(b"return")
            && (previous.len() == 6 || !word(previous[previous.len() - 7]));
        !closes_expression || returns
    }
    fn verbatim_end(source: &[u8], i: usize, frame: Frame) -> Option<usize> {
        let char = source.get(i).copied().unwrap_or(0);
        if frame == Frame::Open || frame == Frame::Close {
            return matches!(char, b'"' | b'\'').then(|| string_end(source, i, false));
        }
        if frame != Frame::Code {
            return None;
        }
        if matches!(char, b'"' | b'\'' | b'`') {
            return Some(string_end(source, i, true));
        }
        if source[i..].starts_with(b"//") {
            return Some(
                source[i..]
                    .iter()
                    .position(|b| *b == b'\n')
                    .map_or(source.len(), |at| i + at),
            );
        }
        if source[i..].starts_with(b"/*") {
            return source[i + 2..]
                .windows(2)
                .position(|pair| pair == b"*/")
                .map(|at| i + 2 + at + 2)
                .or(Some(source.len()));
        }
        None
    }
    let bytes = source.as_bytes();
    let mut stack = vec![Frame::Code];
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    while i < bytes.len() {
        let frame = *stack.last().unwrap_or(&Frame::Code);
        if frame != Frame::Open && frame != Frame::Close && source[i..].starts_with("<!--") {
            i = source[i + 4..]
                .find("-->")
                .map_or(source.len(), |at| i + 4 + at + 3);
            continue;
        }
        if let Some(end) = verbatim_end(bytes, i, frame) {
            out.push_str(&source[i..end]);
            i = end;
            continue;
        }
        let char = source[i..].chars().next().unwrap_or('\0');
        out.push(char);
        i += char.len_utf8();
        let frame = *stack.last().unwrap_or(&Frame::Code);
        let in_tag = frame == Frame::Open || frame == Frame::Close;
        if char == '{' {
            stack.push(Frame::Code);
        } else if char == '}' && frame == Frame::Code && stack.len() > 1 {
            stack.pop();
        } else if char == '<' && !in_tag && starts_tag(bytes, i, frame, out.as_bytes()) {
            stack.push(if bytes.get(i) == Some(&b'/') {
                Frame::Close
            } else {
                Frame::Open
            });
        } else if char == '>' && frame == Frame::Open {
            if i >= 2 && bytes[i - 2] == b'/' {
                stack.pop();
            } else if let Some(last) = stack.last_mut() {
                *last = Frame::Text;
            }
        } else if char == '>' && frame == Frame::Close {
            stack.pop();
            if stack.last() == Some(&Frame::Text) {
                stack.pop();
            }
        }
    }
    out
}

fn string_of<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> rquickjs::Result<String> {
    let function: Function = ctx.globals().get("String")?;
    function.call((value,))
}

fn object_type<'js>(object: &Object<'js>) -> Option<Value<'js>> {
    object.get::<_, Value>("type").ok()
}

/// `resolveToTree(element, depth)`: the Rust walk the render path uses for every element and
/// component result. Function components run through the QuickJS values here; there is no TS
/// resolver in the sandbox.
pub fn resolve_to_tree<'js>(
    ctx: &Ctx<'js>,
    value: Value<'js>,
    depth: u32,
) -> rquickjs::Result<Value<'js>> {
    resolve(ctx, value, depth)
}

/// Resolves one element-like value to a tree node, text, or null. Function components are called
/// as `resolveToTree` does, with the depth guard.
fn resolve<'js>(ctx: &Ctx<'js>, value: Value<'js>, depth: u32) -> rquickjs::Result<Value<'js>> {
    if depth > DEPTH {
        return Err(rquickjs::Exception::throw_message(
            ctx,
            "Component resolution depth exceeded",
        ));
    }
    if value.is_null() || value.is_undefined() {
        return Ok(Value::new_null(ctx.clone()));
    }
    if let Some(text) = value.as_string() {
        return Ok(Value::from(text.clone()));
    }
    if value.is_number() {
        return Ok(rquickjs::String::from_str(ctx.clone(), &string_of(ctx, value)?)?.into_value());
    }
    let Some(object) = value.as_object() else {
        return Ok(Value::new_null(ctx.clone()));
    };
    let Some(type_) = object_type(object) else {
        return Ok(Value::new_null(ctx.clone()));
    };
    if let Some(function) = type_.as_function() {
        let props = object
            .get::<_, Value>("props")
            .unwrap_or_else(|_| Value::new_undefined(ctx.clone()));
        let result: Value = function.call((props,))?;
        return resolve(ctx, result, depth + 1);
    }
    let Some(tag) = type_
        .as_string()
        .map(|text| text.to_string().unwrap_or_default())
    else {
        return Ok(Value::new_null(ctx.clone()));
    };
    // A value that already is a tree node (`type` string and a `children` array) passes through.
    if object
        .get::<_, Value>("children")
        .is_ok_and(|children| children.as_array().is_some())
        && object.get::<_, Value>("props").is_ok()
    {
        return Ok(value);
    }
    let props = object
        .get::<_, Value>("props")
        .unwrap_or_else(|_| Value::new_undefined(ctx.clone()));
    let out_props = Object::new(ctx.clone())?;
    let mut children = Vec::new();
    if let Some(props) = props.as_object() {
        for item in props.props::<String, Value>() {
            let (key, item) = item?;
            if key == "children" {
                collect_children(ctx, item, depth, &mut children)?;
            } else {
                out_props.set(key, item)?;
            }
        }
    }
    let node = Object::new(ctx.clone())?;
    node.set("type", tag)?;
    node.set("props", out_props)?;
    let array = Array::new(ctx.clone())?;
    for (index, child) in children.into_iter().enumerate() {
        array.set(index, child)?;
    }
    node.set("children", array)?;
    Ok(Value::from(node))
}

fn collect_children<'js>(
    ctx: &Ctx<'js>,
    value: Value<'js>,
    depth: u32,
    out: &mut Vec<Value<'js>>,
) -> rquickjs::Result<()> {
    if value.is_null() || value.is_undefined() {
        return Ok(());
    }
    if let Some(array) = value.as_array() {
        for index in 0..array.len() {
            let item: Value = array.get(index)?;
            collect_children(ctx, item, depth, out)?;
        }
        return Ok(());
    }
    if value.is_number() {
        out.push(rquickjs::String::from_str(ctx.clone(), &string_of(ctx, value)?)?.into_value());
        return Ok(());
    }
    if value.as_string().is_some() {
        out.push(value);
        return Ok(());
    }
    let resolved = resolve(ctx, value, depth)?;
    if resolved.is_null() || resolved.is_undefined() {
        return Ok(());
    }
    if let Some(object) = resolved.as_object()
        && object
            .get::<_, Value>("type")
            .ok()
            .and_then(|type_| {
                type_
                    .as_string()
                    .map(|text| text.to_string().unwrap_or_default())
            })
            .is_some_and(|tag| tag.is_empty())
    {
        let children: Value = object.get("children")?;
        if let Some(array) = children.as_array() {
            for index in 0..array.len() {
                out.push(array.get(index)?);
            }
        }
        return Ok(());
    }
    out.push(resolved);
    Ok(())
}

/// The host `h`/`fragment`: `React.createElement` plus the tree resolution in one step.
pub fn host_h<'js>(
    ctx: Ctx<'js>,
    type_: Value<'js>,
    props: Opt<Value<'js>>,
    children: Rest<Value<'js>>,
) -> rquickjs::Result<Value<'js>> {
    let flat: Vec<Value> = children.0;
    if let Some(function) = type_.as_function() {
        let call_props = Object::new(ctx.clone())?;
        if let Some(passed) = props.0.as_ref().and_then(|value| value.as_object()) {
            for item in passed.props::<String, Value>() {
                let (key, value) = item?;
                call_props.set(key, value)?;
            }
        }
        if flat.is_empty() {
            call_props.set("children", Value::new_undefined(ctx.clone()))?;
        } else {
            let array = Array::new(ctx.clone())?;
            for (index, child) in flat.into_iter().enumerate() {
                array.set(index, child)?;
            }
            call_props.set("children", array)?;
        }
        let result: Value = function.call((call_props,))?;
        return resolve_to_tree(&ctx, result, 1);
    }
    let node = Object::new(ctx.clone())?;
    node.set("type", type_)?;
    let out_props = Object::new(ctx.clone())?;
    if let Some(passed) = props.0.as_ref().and_then(|value| value.as_object()) {
        for item in passed.props::<String, Value>() {
            let (key, value) = item?;
            if key != "children" {
                out_props.set(key, value)?;
            }
        }
    }
    node.set("props", out_props)?;
    let array = Array::new(ctx.clone())?;
    let mut index = 0;
    for child in flat {
        let mut resolved = Vec::new();
        collect_children(&ctx, child, 0, &mut resolved)?;
        for child in resolved {
            array.set(index, child)?;
            index += 1;
        }
    }
    node.set("children", array)?;
    Ok(Value::from(node))
}

/// Builds the component, evaluates it with the host `h` and returns the tree plus helper warnings.
pub fn render(ctx: &Ctx<'_>, source: &str, seed: Option<f64>) -> Result<String, String> {
    let clean = strip_html_comments(source);
    let body = transform_expression(ctx, clean.trim())?;
    // `new Function` (not an evaluated function expression) gives the body the sloppy mode the
    // TS `buildComponent` runs it in; QuickJS's eval code is strict.
    let source = format!(
        "const __fragment = \"\";\n{}\nconst svg = \"svg\";\n{}\n{}\nreturn function __render() {{\n{}\n}}",
        ELEMENT_BINDINGS, REKA_ALIASES, HELPER_BINDINGS, body
    );
    let constructor: Function = ctx.eval("Function").map_err(|error| js_error(ctx, error))?;
    let factory: Function = constructor
        .call(("__h", "__helpers", source.as_str()))
        .map_err(|error| js_error_in(ctx, error, &source))?;
    if let Some(seed) = seed {
        let seed_fn: Function = ctx
            .globals()
            .get("__jsx_seed")
            .map_err(|error| js_error(ctx, error))?;
        seed_fn
            .call::<_, ()>((seed,))
            .map_err(|error| js_error(ctx, error))?;
    }
    let warnings = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let helpers: Object = crate::jsx_helpers::register(ctx, std::rc::Rc::clone(&warnings))
        .map_err(|error| js_error(ctx, error))?;
    let h: Function = ctx
        .globals()
        .get("__jsx_h")
        .map_err(|error| js_error(ctx, error))?;
    let component: Function = factory
        .call((h, helpers))
        .map_err(|error| js_error(ctx, error))?;
    let tree: Value = component.call(()).map_err(|error| js_error(ctx, error))?;
    // `resolveToTree` accepts only an element whose type is a string; an unknown component's
    // `type` is undefined, and JSON would drop it from the tree.
    let tree_is_element = tree.as_object().is_some_and(|object| {
        object
            .get::<_, Value>("type")
            .ok()
            .is_some_and(|value| value.as_string().is_some())
    });
    if !tree_is_element {
        return Err("JSX must return a Figma element (Frame, Text, etc)".to_owned());
    }
    let stringify: Function = ctx
        .eval("JSON.stringify")
        .map_err(|error| js_error(ctx, error))?;
    let tree_json: String = stringify
        .call((tree,))
        .map_err(|error| js_error(ctx, error))?;
    let warning_texts = warnings.borrow().clone();
    let mut warnings_json = String::from("[");
    for (index, warning) in warning_texts.iter().enumerate() {
        if index > 0 {
            warnings_json.push(',');
        }
        let mut quote = String::from("\"");
        for char in warning.chars() {
            match char {
                '"' => quote.push_str("\\\""),
                '\\' => quote.push_str("\\\\"),
                '\n' => quote.push_str("\\n"),
                '\r' => quote.push_str("\\r"),
                '\t' => quote.push_str("\\t"),
                char if (char as u32) < 0x20 => {
                    quote.push_str(&format!("\\u{:04x}", char as u32));
                }
                char => quote.push(char),
            }
        }
        quote.push('"');
        warnings_json.push_str(&quote);
    }
    warnings_json.push(']');
    Ok(format!(
        "{{\"ok\":{{\"tree\":{tree_json},\"warnings\":{warnings_json}}}}}"
    ))
}

/// `{"error": message}` with JSON quoting, the shape the sandbox's callers read.
pub fn error_reply(message: &str) -> String {
    let mut out = String::from("{\"error\":\"");
    for char in message.chars() {
        match char {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            char if (char as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", char as u32)),
            char => out.push(char),
        }
    }
    out.push_str("\"}");
    out
}

/// Registers `__jsx_h` once per context.
pub fn register(ctx: &Ctx<'_>) -> Result<(), String> {
    let h = Function::new(ctx.clone(), host_h).map_err(|error| error.to_string())?;
    ctx.globals()
        .set("__jsx_h", h)
        .map_err(|error| error.to_string())
}

#[allow(dead_code)]
fn _harness_marker() {
    let _ = harness::JSX.len();
}
