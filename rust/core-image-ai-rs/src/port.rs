//! The Rust port of `packages/core/src/tools/image-ai/`.
//!
//! Only the plain-value helpers of `apply.ts`; the tools, the service registry and everything
//! that reads a `SceneGraph` stay in TypeScript.

#![forbid(unsafe_code)]

use js_value::ops;

const LAYER_NAME_MAX_LENGTH: usize = 40;

fn is_space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(ops::is_js_space)
}

/// Port of `layerNameFromPrompt` (`packages/core/src/tools/image-ai/apply.ts:41`).
pub fn layer_name_from_prompt(
    prompt: String,
    fallback: String,
) -> Result<serde_json::Value, String> {
    let units = crate::utf16::units(&prompt);
    let start = units
        .iter()
        .position(|&u| !is_space(u))
        .unwrap_or(units.len());
    let end = units
        .iter()
        .rposition(|&u| !is_space(u))
        .map_or(start, |i| i + 1);
    let mut words: Vec<u16> = Vec::with_capacity(end - start);
    for &u in &units[start..end] {
        if is_space(u) {
            if words.last() != Some(&u16::from(b' ')) {
                words.push(u16::from(b' '));
            }
        } else {
            words.push(u);
        }
    }
    if words.is_empty() {
        return Ok(serde_json::Value::String(fallback));
    }
    if words.len() <= LAYER_NAME_MAX_LENGTH {
        return Ok(crate::js::utf16_string(&words));
    }
    let mut head = crate::utf16::slice_units(&words, 0, LAYER_NAME_MAX_LENGTH - 1).to_vec();
    while head.last().is_some_and(|&u| is_space(u)) {
        head.pop();
    }
    head.push(0x2026);
    Ok(crate::js::utf16_string(&head))
}

/// Port of `imageFill` (`packages/core/src/tools/image-ai/apply.ts:49`).
pub fn image_fill(image_hash: String) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({
        "type": "IMAGE",
        "imageHash": image_hash,
        "imageScaleMode": "FILL",
        "color": { "r": 0, "g": 0, "b": 0, "a": 0 },
        "opacity": 1,
        "visible": true
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_layers_from_prompts() {
        let name = |p: &str| layer_name_from_prompt(p.into(), "Image".into());
        assert_eq!(name("  a \n b  "), Ok(json!("a b")));
        assert_eq!(name("   "), Ok(json!("Image")));
        let long = format!("{} tail", "word ".repeat(10));
        assert_eq!(
            name(&long),
            Ok(json!("word word word word word word word word…"))
        );
    }

    #[test]
    fn fills_with_the_image() {
        assert_eq!(
            image_fill("h".into()).map(|f| f["imageHash"].clone()),
            Ok(json!("h"))
        );
    }
}
