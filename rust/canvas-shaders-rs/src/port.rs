//! The Rust port of `packages/core/src/canvas/shaders/`.

#![forbid(unsafe_code)]

/// Port of `translateShader` (`packages/core/src/canvas/shaders/translate.ts:115`).
pub fn translate_shader(
    source: String,
    sampler_kinds: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    canvas_pure::shaders::translate_shader_value(&source, sampler_kinds.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_translate() {
        let out = translate_shader("void main() { gl_FragColor = vec4(1.0); }".to_owned(), None);
        assert!(out.is_ok());
    }
}
