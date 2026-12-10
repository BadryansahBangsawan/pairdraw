//! `shader` and `shaderSource` (`packages/design-jsx/src/paints.ts:156`, `:197`) with
//! `parseScriptInput` (`packages/design-jsx/src/schema.ts:28`) and `v.summarize`.

use js_value::{JsObject, JsValue as Js, ops};
use valibot::{self as vb, Issue, Schema};

/// A source of random bytes, as `crypto.getRandomValues` fills a byte array.
pub(super) type Random<'a> = &'a mut dyn FnMut(&mut [u8]);

/// `randomHex(20)`: 20 random bytes in lowercase hex.
fn random_hex(random: Random) -> Vec<u16> {
    let mut bytes = [0u8; 20];
    random(&mut bytes);
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
        .encode_utf16()
        .collect()
}

/// `v.summarize(issues)`: each message, with its dot path when it has one.
fn summarize(issues: &[Issue]) -> String {
    let mut lines = Vec::new();
    for issue in issues {
        lines.push(format!("× {}", issue.message));
        let keys: Vec<String> = issue
            .path
            .iter()
            .flatten()
            .map(|item| String::from_utf16_lossy(&ops::to_js_string(&item.key).unwrap_or_default()))
            .collect();
        if !keys.is_empty() {
            lines.push(format!("  → at {}", keys.join(".")));
        }
    }
    lines.join("\n")
}

/// `parseScriptInput(heading, schema, value)`.
fn parse_script_input(heading: &str, schema: &Schema, value: Js) -> Result<Js, String> {
    let result = vb::safe_parse(schema, value);
    if result.success {
        return Ok(result.output);
    }
    let issues = result.issues.unwrap_or_default();
    Err(format!("{heading}:\n{}", summarize(&issues)))
}

/// `shaderSourceSchema`: trimmed, not empty, at most `SHADER_SOURCE_MAX_BYTES` UTF-8 bytes.
fn source_schema() -> Schema {
    let max = sg_shaders::SHADER_SOURCE_MAX_BYTES;
    let fits = vb::check(move |source| match source {
        Js::String(units) => String::from_utf16_lossy(units).len() <= max,
        _ => false,
    })
    .message(&format!("Expected at most {max} bytes of shader code"));
    vb::pipe(
        vb::string(),
        [
            vb::trim().into(),
            vb::non_empty()
                .message("Expected the shader code to write")
                .into(),
            fits.into(),
        ],
    )
}

/// `shaderUniformsSchema`.
fn uniforms_schema() -> Schema {
    vb::record(
        vb::string(),
        vb::union([vb::number(), vb::boolean(), vb::string()]),
    )
}

/// `shaderInputSchema`: a preset, or an array of effects read as its `components`.
fn input_schema() -> Schema {
    let wrap = vb::transform(|components| {
        let mut preset = JsObject::new();
        preset.insert("components", components);
        Js::Object(preset)
    });
    let effects = vb::pipe(
        vb::array(vb::unknown()),
        [wrap.into(), sg_shaders::shader_preset_schema().into()],
    );
    vb::union([sg_shaders::shader_preset_schema(), effects]).message_with(|issue| {
        format!(
            "Expected a preset {{ components: [...] }} or an array of effects but received {}",
            issue.received
        )
    })
}

/// `{ ...paint, opacity, visible, blendMode, shader }`.
fn finish(paint: Js, options: &Js, shader: Js) -> Result<Js, String> {
    let Js::Object(mut out) = paint else {
        return Err("the shader paint is no object".into());
    };
    let opacity = ops::get(options, "opacity")?;
    out.insert(
        "opacity",
        if ops::nullish(&opacity) {
            Js::Number(1.0)
        } else {
            opacity
        },
    );
    let visible = ops::get(options, "visible")?;
    out.insert(
        "visible",
        if ops::nullish(&visible) {
            Js::Bool(true)
        } else {
            visible
        },
    );
    out.insert("blendMode", ops::get(options, "blendMode")?);
    out.insert("shader", shader);
    Ok(Js::Object(out))
}

/// `shader(preset, options)`, with `options` already defaulted to `{}`.
pub(super) fn shader(preset: Js, options: &Js, random: Random) -> Result<Js, String> {
    let parsed = parse_script_input(
        "shader() expects a preset such as { components: [{ type: 'Aurora' }] } or an array of effects",
        &input_schema(),
        preset,
    )?;
    let (paint, shader) = sg_shaders::create_shader_paint(&parsed, &random_hex(random));
    finish(paint, options, shader)
}

/// `shaderSource(source, options)`, with `options` already defaulted to `{}`.
pub(super) fn shader_source(source: Js, options: &Js, random: Random) -> Result<Js, String> {
    let code = parse_script_input(
        "shaderSource() expects the shader code as a string",
        &source_schema(),
        source,
    )?;
    let uniforms = match ops::get(options, "uniforms")? {
        Js::Undefined => Js::Object(JsObject::new()),
        given => parse_script_input(
            "shaderSource() expects its uniforms as { name: value }",
            &uniforms_schema(),
            given,
        )?,
    };
    let Js::String(code) = code else {
        return Err("the shader code is no string".into());
    };
    let (paint, shader) = sg_shaders::create_shader_source_paint(&code, &random_hex(random));
    let Js::Object(mut shader) = shader else {
        return Err("the shader entry is no object".into());
    };
    shader.insert("uniforms", uniforms);
    finish(paint, options, Js::Object(shader))
}
