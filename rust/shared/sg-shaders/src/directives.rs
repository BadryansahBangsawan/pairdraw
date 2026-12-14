//! `packages/scene-graph/src/shaders/directives.ts`: the inputs of a user shader, read from its
//! GLSL declarations and the `@directive` comments above them. The panel builds its controls from
//! this list and the renderer packs its uniform array in the same order.

use crate::SHADER_SOURCE_MAX_BYTES;

/// `SHADER_MAX_UNIFORMS`: the most uniforms one shader may declare.
pub const SHADER_MAX_UNIFORMS: usize = 16;
/// `SHADER_MAX_UNIFORM_FLOATS`: the most float components every uniform together may take.
pub const SHADER_MAX_UNIFORM_FLOATS: usize = 64;

/// `ShaderUniformKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderUniformKind {
    Number,
    Boolean,
    Color,
    Vector,
    Sampler,
}

/// `ShaderAutomaticInput`: a value the renderer supplies instead of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderAutomaticInput {
    Resolution,
    Time,
    Mouse,
    Sdf,
    Object,
}

/// `ShaderUniformValue`.
#[derive(Clone, Debug, PartialEq)]
pub enum ShaderUniformValue {
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<f64>),
}

/// `ShaderUniform`: one declared uniform with its directives.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderUniform {
    pub name: String,
    /// The declared GLSL type, such as `float` or `vec4`.
    pub type_: String,
    pub kind: ShaderUniformKind,
    /// How many floats the uniform takes in the runtime uniform array.
    pub components: usize,
    pub label: Option<String>,
    pub default: Option<ShaderUniformValue>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub automatic: Option<ShaderAutomaticInput>,
}

/// `ShaderUniforms`: what a source declares, and the first problem that makes it unusable.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderUniforms {
    pub uniforms: Vec<ShaderUniform>,
    pub error: Option<String>,
}

fn components_of(type_: &str) -> Option<usize> {
    Some(match type_ {
        "float" | "int" | "bool" => 1,
        "vec2" | "ivec2" | "bvec2" => 2,
        "vec3" | "ivec3" | "bvec3" => 3,
        "vec4" | "ivec4" | "bvec4" => 4,
        "mat2" => 4,
        "mat3" => 9,
        "mat4" => 16,
        "sampler2D" => 0,
        _ => return None,
    })
}

fn is_boolean_type(type_: &str) -> bool {
    matches!(type_, "bool" | "bvec2" | "bvec3" | "bvec4")
}

fn is_sampler_type(type_: &str) -> bool {
    type_ == "sampler2D"
}

fn kind_of(type_: &str) -> ShaderUniformKind {
    if is_sampler_type(type_) {
        return ShaderUniformKind::Sampler;
    }
    if is_boolean_type(type_) {
        return ShaderUniformKind::Boolean;
    }
    if type_.starts_with("vec") || type_.starts_with("ivec") || type_.starts_with("bvec") {
        return ShaderUniformKind::Vector;
    }
    ShaderUniformKind::Number
}

/// JS `\s`.
fn is_ws(ch: char) -> bool {
    ch.is_whitespace() || ch == '\u{feff}'
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(is_ws)
}

fn js_trim_start(text: &str) -> &str {
    text.trim_start_matches(is_ws)
}

fn is_word_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_word(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

/// `uniformText(comment)`.
fn uniform_text(comment: &str) -> Vec<String> {
    let mut text = comment;
    if let Some(rest) = text.strip_prefix("/*") {
        text = rest.strip_prefix('*').unwrap_or(rest);
    }
    if let Some(rest) = text.strip_suffix("*/") {
        text = rest;
    }
    text.split('\n')
        .map(|line| {
            let mut rest = line;
            let stripped = rest.trim_start_matches(is_ws);
            rest = stripped;
            if let Some(after) = rest.strip_prefix('*') {
                rest = after;
            }
            js_trim(rest).to_owned()
        })
        .filter(|line| !line.is_empty())
        .collect()
}

/// `unquote(value)`.
fn unquote(value: &str) -> &str {
    let trimmed = js_trim(value);
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0] == bytes[bytes.len() - 1] && matches!(bytes[0], b'"' | b'\'') {
        return &trimmed[1..trimmed.len() - 1];
    }
    trimmed
}

/// JS `Number(text)`, as `vectorValue` reads its parts.
fn js_number(text: &str) -> f64 {
    let value = js_trim(text);
    if value.is_empty() {
        return 0.0;
    }
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        return match i64::from_str_radix(hex, 16) {
            Ok(number) => number as f64,
            Err(_) => f64::NAN,
        };
    }
    let lower = value.to_ascii_lowercase();
    if lower == "infinity" || lower == "+infinity" {
        return f64::INFINITY;
    }
    if lower == "-infinity" {
        return f64::NEG_INFINITY;
    }
    value.parse::<f64>().unwrap_or(f64::NAN)
}

/// The regex `/^-?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/`.
fn is_number_literal(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut at = 0;
    if bytes.first() == Some(&b'-') {
        at = 1;
    }
    let digits_start = at;
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        at += 1;
    }
    let mut integer_digits = at - digits_start;
    if at < bytes.len() && bytes[at] == b'.' {
        at += 1;
        let fraction_start = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        let fraction_digits = at - fraction_start;
        if integer_digits == 0 && fraction_digits == 0 {
            return false;
        }
        integer_digits += fraction_digits;
    } else if integer_digits == 0 {
        return false;
    }
    let _ = integer_digits;
    if at < bytes.len() && (bytes[at] == b'e' || bytes[at] == b'E') {
        at += 1;
        if at < bytes.len() && (bytes[at] == b'+' || bytes[at] == b'-') {
            at += 1;
        }
        let exponent_start = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at == exponent_start {
            return false;
        }
    }
    at == bytes.len()
}

/// `numberValue(raw)`.
fn number_value(raw: &str) -> Option<f64> {
    let value = unquote(raw);
    if !is_number_literal(value) {
        return None;
    }
    let parsed = value.parse::<f64>().ok()?;
    parsed.is_finite().then_some(parsed)
}

/// `vectorValue(raw, components)`.
fn vector_value(raw: &str, components: usize) -> Option<Vec<f64>> {
    let values: Vec<f64> = unquote(raw)
        .split(|ch: char| ch == ',' || is_ws(ch))
        .filter(|value| !value.is_empty())
        .map(js_number)
        .collect();
    (values.len() == components && values.iter().all(|value| value.is_finite())).then_some(values)
}

/// The regex `/^#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/`.
fn is_hex_color(value: &str) -> bool {
    let Some(rest) = value.strip_prefix('#') else {
        return false;
    };
    matches!(rest.len(), 3 | 4 | 6 | 8) && rest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// `defaultFor(uniform, raw)`.
fn default_for(
    type_: &str,
    kind: ShaderUniformKind,
    components: usize,
    raw: &str,
) -> Result<ShaderUniformValue, String> {
    if kind == ShaderUniformKind::Sampler {
        return Err("A sampler uniform cannot have a default".to_owned());
    }
    if kind == ShaderUniformKind::Color {
        let value = unquote(raw).to_ascii_lowercase();
        return if is_hex_color(&value) {
            Ok(ShaderUniformValue::String(value))
        } else {
            Err("A color default must be a hex color".to_owned())
        };
    }
    if type_ == "bool" {
        let value = unquote(raw).to_ascii_lowercase();
        return match value.as_str() {
            "true" | "1" => Ok(ShaderUniformValue::Boolean(true)),
            "false" | "0" => Ok(ShaderUniformValue::Boolean(false)),
            _ => Err("A boolean default must be true or false".to_owned()),
        };
    }
    if components > 1 {
        return vector_value(raw, components)
            .map(ShaderUniformValue::Array)
            .ok_or_else(|| format!("A {type_} default needs {components} numbers"));
    }
    let value = number_value(raw);
    value
        .map(ShaderUniformValue::Number)
        .ok_or_else(|| format!("A {type_} default must be a number"))
}

/// `AUTOMATIC_TYPES`: the type each automatic input has to be declared as.
fn automatic_type(name: &str) -> Option<&'static str> {
    Some(match name {
        "resolution" => "vec2",
        "time" => "float",
        "mouse" => "vec2",
        "sdf" => "sampler2D",
        "object" => "sampler2D",
        _ => return None,
    })
}

fn automatic_of(name: &str) -> Option<ShaderAutomaticInput> {
    Some(match name {
        "resolution" => ShaderAutomaticInput::Resolution,
        "time" => ShaderAutomaticInput::Time,
        "mouse" => ShaderAutomaticInput::Mouse,
        "sdf" => ShaderAutomaticInput::Sdf,
        "object" => ShaderAutomaticInput::Object,
        _ => return None,
    })
}

/// `automaticFor(name, uniform)`.
fn automatic_for(name: &str, type_: &str) -> Result<ShaderAutomaticInput, String> {
    let Some(automatic) = automatic_of(name) else {
        return Err(format!("@{name} is not a shader input"));
    };
    let expected = automatic_type(name).unwrap_or("");
    if type_ == expected {
        Ok(automatic)
    } else {
        Err(format!(
            "@{name} requires a {expected} uniform, not {type_}"
        ))
    }
}

/// One directive: its name and the text after it.
fn directive_of(chunk: &str) -> Option<(&str, &str)> {
    let rest = chunk.strip_prefix('@')?;
    let mut chars = rest.char_indices();
    let (_, first) = chars.next()?;
    if !is_word_start(first) {
        return None;
    }
    let mut end = first.len_utf8();
    for (index, ch) in chars {
        if is_word(ch) {
            end = index + ch.len_utf8();
        } else {
            break;
        }
    }
    Some((&rest[..end], &rest[end..]))
}

/// `applyDirective(uniform, name, rest)`.
fn apply_directive(
    uniform: &mut ShaderUniform,
    name: &str,
    rest: &str,
) -> Result<Option<ShaderAutomaticInput>, String> {
    let text = js_trim(rest);
    if automatic_of(name).is_some() {
        return automatic_for(name, &uniform.type_).map(Some);
    }
    match name {
        "color" => {
            uniform.kind = ShaderUniformKind::Color;
            Ok(None)
        }
        "label" => {
            uniform.label = Some(unquote(text).to_owned());
            Ok(None)
        }
        "default" => {
            let value = default_for(&uniform.type_, uniform.kind, uniform.components, text)?;
            uniform.default = Some(value);
            Ok(None)
        }
        "min" | "max" => {
            let value = number_value(text).ok_or_else(|| format!("@{name} needs a number"))?;
            if name == "min" {
                uniform.min = Some(value);
            } else {
                uniform.max = Some(value);
            }
            Ok(None)
        }
        "range" => {
            let limits: Vec<String> = text
                .split(',')
                .flat_map(|part| part.split(is_ws))
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect();
            if limits.len() != 2 {
                return Err("@range needs a minimum and a maximum".to_owned());
            }
            let low = number_value(&limits[0])
                .ok_or_else(|| "@range needs a minimum and a maximum".to_owned())?;
            let high = number_value(&limits[1])
                .ok_or_else(|| "@range needs a minimum and a maximum".to_owned())?;
            uniform.min = Some(low.min(high));
            uniform.max = Some(low.max(high));
            Ok(None)
        }
        _ => Ok(None),
    }
}

/// `applyDirectives(uniform, comment)`; the error is what stopped a directive, if anything.
fn apply_directives(uniform: &mut ShaderUniform, comment: &str) -> Option<String> {
    for line in uniform_text(comment) {
        // `String.prototype.split(/(?=@[A-Za-z_])/)`: a chunk starts before each directive.
        let bytes = line.as_bytes();
        let mut starts: Vec<usize> = Vec::new();
        for index in 0..bytes.len() {
            if bytes[index] != b'@' {
                continue;
            }
            let next = line[index + 1..].chars().next();
            if next.is_some_and(is_word_start) {
                starts.push(index);
            }
        }
        starts.push(line.len());
        let mut from = 0;
        for start in starts {
            if start > from || from == 0 {
                let chunk = &line[from..start.max(from)];
                if let Some((name, rest)) = directive_of(chunk) {
                    match apply_directive(uniform, name, rest) {
                        Ok(Some(automatic)) => uniform.automatic = Some(automatic),
                        Ok(None) => {}
                        Err(message) => return Some(message),
                    }
                }
            }
            from = start;
        }
    }
    None
}

/// The regex a sampler's comment has to match: `@(sdf|object)\b`.
fn declares_sampler_texture(comment: &str) -> bool {
    for name in ["@sdf", "@object"] {
        if let Some(at) = comment.find(name) {
            let after = comment[at + name.len()..].chars().next();
            let boundary = after.is_none_or(|ch| !is_word(ch));
            if boundary {
                return true;
            }
        }
    }
    false
}

/// The declaration line, when it matches the TS regex.
struct Declaration {
    type_: String,
    name: String,
    array: bool,
}

fn skip_ws(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && matches!(bytes[at], b' ' | b'\t' | 0x0b | 0x0c | b'\r') {
        at += 1;
    }
    at
}

fn word_at(line: &str, at: usize) -> Option<&str> {
    let bytes = line.as_bytes();
    if at >= bytes.len() || !is_word_start(bytes[at] as char) {
        return None;
    }
    let mut end = at + 1;
    while end < bytes.len() && is_word(bytes[end] as char) {
        end += 1;
    }
    Some(&line[at..end])
}

fn parse_declaration(line: &str) -> Option<Declaration> {
    let bytes = line.as_bytes();
    let mut at = skip_ws(bytes, 0);
    let uniform = word_at(line, at)?;
    if uniform != "uniform" {
        return None;
    }
    at = skip_ws(bytes, at + uniform.len());
    if at >= bytes.len() {
        return None;
    }
    if let Some(word) = word_at(line, at)
        && matches!(word, "highp" | "mediump" | "lowp")
    {
        at = skip_ws(bytes, at + word.len());
        if at >= bytes.len() {
            return None;
        }
    }
    let type_ = word_at(line, at)?;
    at += type_.len();
    let spaced = skip_ws(bytes, at);
    if spaced == at || spaced >= bytes.len() {
        return None;
    }
    at = spaced;
    let name = word_at(line, at)?;
    at += name.len();
    at = skip_ws(bytes, at);
    let mut array = false;
    if at < bytes.len() && bytes[at] == b'[' {
        let close = line[at..].find(']')?;
        at += close + 1;
        at = skip_ws(bytes, at);
        array = true;
    }
    if at >= bytes.len() || bytes[at] != b';' {
        return None;
    }
    Some(Declaration {
        type_: type_.to_owned(),
        name: name.to_owned(),
        array,
    })
}

/// `readUniform(match, commentAbove, names, fail)`.
fn read_uniform(
    declaration: Declaration,
    comment_above: &str,
    names: &mut Vec<String>,
    fail: &mut impl FnMut(String),
) -> Option<ShaderUniform> {
    let Declaration { type_, name, array } = declaration;
    if array {
        fail(format!("Array uniform {name} is not supported"));
        return None;
    }
    let Some(components) = components_of(&type_) else {
        fail(format!("Unsupported uniform type {type_}"));
        return None;
    };
    if is_sampler_type(&type_) && !declares_sampler_texture(comment_above) {
        fail(format!(
            "Sampler uniform {name} needs @sdf or @object; other textures are not supported"
        ));
        return None;
    }
    if names.contains(&name) {
        fail(format!("Uniform {name} is declared more than once"));
        return None;
    }

    let mut uniform = ShaderUniform {
        name: name.clone(),
        type_: type_.clone(),
        kind: kind_of(&type_),
        components,
        label: None,
        default: None,
        min: None,
        max: None,
        automatic: None,
    };
    if let Some(message) = apply_directives(&mut uniform, comment_above) {
        fail(message);
        return None;
    }
    if uniform.automatic.is_some()
        && uniform.kind == ShaderUniformKind::Sampler
        && !matches!(
            uniform.automatic,
            Some(ShaderAutomaticInput::Sdf | ShaderAutomaticInput::Object)
        )
    {
        fail(format!(
            "Sampler uniform {name} can only be an SDF or an object"
        ));
        return None;
    }
    if let (Some(min), Some(max)) = (uniform.min, uniform.max)
        && min > max
    {
        uniform.min = Some(max);
        uniform.max = Some(min);
    }
    names.push(name);
    Some(uniform)
}

/// `parseShaderUniforms(source)` (`shaders/directives.ts:273`).
pub fn parse_shader_uniforms(source: &str) -> ShaderUniforms {
    let bytes = source.len();
    if bytes > SHADER_SOURCE_MAX_BYTES {
        return ShaderUniforms {
            uniforms: Vec::new(),
            error: Some(format!(
                "Shader source is {bytes} bytes; the limit is {SHADER_SOURCE_MAX_BYTES}"
            )),
        };
    }

    let mut uniforms: Vec<ShaderUniform> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut failure: Option<String> = None;
    let mut fail = |message: String| {
        if failure.is_none() {
            failure = Some(message);
        }
    };

    let lines: Vec<&str> = source.split('\n').collect();
    let mut comment: Option<String> = None;
    let mut comment_end: i64 = -1;
    let mut in_comment = false;
    let mut comment_start = String::new();
    for (index, line) in lines.iter().enumerate() {
        if in_comment {
            if let Some(end) = line.find("*/") {
                comment_start.push_str(&line[..end]);
                comment = Some(comment_start.clone());
                comment_end = index as i64;
                in_comment = false;
                comment_start.clear();
                continue;
            }
            comment_start.push_str(line);
            comment_start.push('\n');
            continue;
        }
        if let Some(start) = line.find("/*") {
            match line[start + 2..].find("*/") {
                Some(relative) => {
                    let end = start + 2 + relative + 2;
                    comment = Some(line[start..end].to_owned());
                    comment_end = index as i64;
                }
                None => {
                    in_comment = true;
                    comment_start = line[start..].to_owned();
                    comment_start.push('\n');
                }
            }
            continue;
        }
        if js_trim(line).is_empty() {
            continue;
        }

        let Some(declaration) = parse_declaration(line) else {
            comment = None;
            comment_end = -1;
            if !js_trim_start(line).starts_with("uniform") {
                continue;
            }
            fail(format!(
                "Cannot read uniform declaration: {}",
                js_trim(line)
            ));
            continue;
        };

        let comment_above = if comment.is_some() && comment_end == index as i64 - 1 {
            comment.clone().unwrap_or_default()
        } else {
            String::new()
        };
        comment = None;
        comment_end = -1;

        if let Some(uniform) = read_uniform(declaration, &comment_above, &mut names, &mut fail) {
            uniforms.push(uniform);
        }
    }

    if let Some(message) = failure {
        return ShaderUniforms {
            uniforms,
            error: Some(message),
        };
    }
    if uniforms.len() > SHADER_MAX_UNIFORMS {
        return ShaderUniforms {
            error: Some(format!(
                "Shader declares {} uniforms; the limit is {SHADER_MAX_UNIFORMS}",
                uniforms.len()
            )),
            uniforms,
        };
    }
    let floats: usize = uniforms.iter().map(|uniform| uniform.components).sum();
    if floats > SHADER_MAX_UNIFORM_FLOATS {
        return ShaderUniforms {
            error: Some(format!(
                "Shader uniforms take {floats} floats; the limit is {SHADER_MAX_UNIFORM_FLOATS}"
            )),
            uniforms,
        };
    }
    if uniforms
        .iter()
        .filter(|uniform| uniform.automatic == Some(ShaderAutomaticInput::Sdf))
        .count()
        > 1
    {
        return ShaderUniforms {
            error: Some("A shader can have only one @sdf uniform".to_owned()),
            uniforms,
        };
    }
    let object_at = uniforms
        .iter()
        .filter(|uniform| uniform.kind == ShaderUniformKind::Sampler)
        .enumerate()
        .find_map(|(at, uniform)| {
            (uniform.automatic == Some(ShaderAutomaticInput::Object)).then_some(at)
        });
    if object_at.is_some_and(|at| at > 0) {
        return ShaderUniforms {
            error: Some(
                "An @object uniform must be the first sampler a shader declares".to_owned(),
            ),
            uniforms,
        };
    }
    ShaderUniforms {
        uniforms,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_shader_declares_nothing() {
        let parsed = parse_shader_uniforms("void main() { gl_FragColor = vec4(1.0); }");
        assert_eq!(parsed.error, None);
        assert!(parsed.uniforms.is_empty());
    }

    #[test]
    fn a_sampler_needs_a_texture_directive() {
        let parsed = parse_shader_uniforms("uniform sampler2D u_obj;");
        assert_eq!(
            parsed.error.as_deref(),
            Some("Sampler uniform u_obj needs @sdf or @object; other textures are not supported")
        );
        let parsed = parse_shader_uniforms("/* @object */\nuniform sampler2D u_obj;");
        assert_eq!(parsed.error, None);
        assert_eq!(
            parsed.uniforms[0].automatic,
            Some(ShaderAutomaticInput::Object)
        );
    }

    #[test]
    fn a_line_comment_is_not_a_directive_block() {
        // TS tracks only `/* */` blocks, so the trailing `// @object` does not count.
        let parsed = parse_shader_uniforms("uniform sampler2D u_obj; // @object");
        assert!(parsed.error.is_some());
    }

    #[test]
    fn directives_read_kinds_and_defaults() {
        let source = "/*\n * @color\n * @default #ff8800\n */\nuniform vec4 tint;\n/* @range 4 2 */\nuniform float amount;\nuniform bool flag;";
        let parsed = parse_shader_uniforms(source);
        assert_eq!(parsed.error, None);
        assert_eq!(parsed.uniforms[0].kind, ShaderUniformKind::Color);
        assert_eq!(
            parsed.uniforms[0].default,
            Some(ShaderUniformValue::String("#ff8800".to_owned()))
        );
        assert_eq!(parsed.uniforms[1].min, Some(2.0));
        assert_eq!(parsed.uniforms[1].max, Some(4.0));
        assert_eq!(parsed.uniforms[2].kind, ShaderUniformKind::Boolean);
    }

    #[test]
    fn two_sdf_samplers_are_refused() {
        let source = "/* @sdf */\nuniform sampler2D a;\n/* @sdf */\nuniform sampler2D b;";
        let parsed = parse_shader_uniforms(source);
        assert_eq!(
            parsed.error.as_deref(),
            Some("A shader can have only one @sdf uniform")
        );
    }

    #[test]
    fn an_object_sampler_comes_first() {
        let source = "/* @sdf */\nuniform sampler2D a;\n/* @object */\nuniform sampler2D b;";
        let parsed = parse_shader_uniforms(source);
        assert_eq!(
            parsed.error.as_deref(),
            Some("An @object uniform must be the first sampler a shader declares")
        );
    }
}
