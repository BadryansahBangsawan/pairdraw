//! Port of `packages/core/src/canvas/shaders/translate.ts`.

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::js_helpers::{is_js_whitespace, is_js_word_byte, is_nullish, js_trim, js_trim_start};

/// How many shader coordinates one SDF texel spans.
const SDF_SIZE: usize = 128;

/// `FRAME_HEIGHT_UNIFORM` (`shaders/translate.ts:20`).
pub const FRAME_HEIGHT_UNIFORM: &str = "u_ompFrameHeight";

/// `OBJECT_SIZE_UNIFORM` (`shaders/translate.ts:26`).
pub const OBJECT_SIZE_UNIFORM: &str = "u_ompFrameSize";

/// One translated shader, or the reason it cannot be translated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderTranslation {
    pub sksl: String,
    pub error: Option<String>,
}

fn is_word_boundary_before(bytes: &[u8], idx: usize) -> bool {
    idx == 0 || !is_js_word_byte(bytes[idx - 1])
}

fn is_word_boundary_after(bytes: &[u8], end: usize) -> bool {
    end >= bytes.len() || !is_js_word_byte(bytes[end])
}

fn replace_word_exact(text: &str, needle: &str, replacement: &str) -> String {
    let bytes = text.as_bytes();
    let nlen = needle.len();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + nlen <= bytes.len()
            && &bytes[i..i + nlen] == needle.as_bytes()
            && is_word_boundary_before(bytes, i)
            && is_word_boundary_after(bytes, i + nlen)
        {
            out.push_str(replacement);
            i += nlen;
        } else {
            let ch = text[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn rewrite_types(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if is_word_boundary_before(bytes, i) {
            if i + 4 <= bytes.len()
                && &bytes[i..i + 3] == b"vec"
                && matches!(bytes[i + 3], b'2' | b'3' | b'4')
                && is_word_boundary_after(bytes, i + 4)
            {
                out.push_str("float");
                out.push(bytes[i + 3] as char);
                i += 4;
                continue;
            }
            if i + 5 <= bytes.len()
                && &bytes[i..i + 4] == b"ivec"
                && matches!(bytes[i + 4], b'2' | b'3' | b'4')
                && is_word_boundary_after(bytes, i + 5)
            {
                out.push_str("int");
                out.push(bytes[i + 4] as char);
                i += 5;
                continue;
            }
            if i + 5 <= bytes.len()
                && &bytes[i..i + 4] == b"bvec"
                && matches!(bytes[i + 4], b'2' | b'3' | b'4')
                && is_word_boundary_after(bytes, i + 5)
            {
                out.push_str("bool");
                out.push(bytes[i + 4] as char);
                i += 5;
                continue;
            }
            if i + 4 <= bytes.len()
                && &bytes[i..i + 3] == b"mat"
                && matches!(bytes[i + 3], b'2' | b'3' | b'4')
                && is_word_boundary_after(bytes, i + 4)
            {
                let d = bytes[i + 3] as char;
                out.push_str("float");
                out.push(d);
                out.push('x');
                out.push(d);
                i += 4;
                continue;
            }
            if i + 9 <= bytes.len()
                && &bytes[i..i + 9] == b"sampler2D"
                && is_word_boundary_after(bytes, i + 9)
            {
                out.push_str("shader");
                i += 9;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn strip_directives(text: &str) -> String {
    text.split('\n')
        .filter(|line| {
            let trimmed = js_trim_start(line);
            !trimmed.starts_with('#') && !trimmed.starts_with("precision ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Find the byte range of the first match of `/void\s+main\s*\(\s*\)/`.
fn find_void_main(text: &str) -> Option<(usize, usize)> {
    let mut search_from = 0;
    while let Some(rel) = text[search_from..].find("void") {
        let start = search_from + rel;
        let mut idx = start + 4;
        // \s+
        let ws1_start = idx;
        for ch in text[idx..].chars() {
            if is_js_whitespace(ch) {
                idx += ch.len_utf8();
            } else {
                break;
            }
        }
        if idx > ws1_start && text[idx..].starts_with("main") {
            idx += 4;
            // \s*
            for ch in text[idx..].chars() {
                if is_js_whitespace(ch) {
                    idx += ch.len_utf8();
                } else {
                    break;
                }
            }
            if text[idx..].starts_with('(') {
                idx += 1;
                // \s*
                for ch in text[idx..].chars() {
                    if is_js_whitespace(ch) {
                        idx += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if text[idx..].starts_with(')') {
                    return Some((start, idx + 1));
                }
            }
        }
        search_from = start + 4;
    }
    None
}

fn closing_paren(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
        if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(open + offset + 1);
            }
        }
    }
    None
}

fn split_arguments(body: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (idx, ch) in body.char_indices() {
        if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth = depth.saturating_sub(1);
        } else if ch == ',' && depth == 0 {
            return Some((&body[..idx], &body[idx + 1..]));
        }
    }
    None
}

fn rewrite_samples(text: &str, sizes: &HashMap<String, &str>) -> String {
    let mut output = String::with_capacity(text.len());
    let mut at = 0;
    loop {
        let Some(rel_start) = text[at..].find("texture2D") else {
            output.push_str(&text[at..]);
            return output;
        };
        let start = at + rel_start;
        let Some(rel_open) = text[start..].find('(') else {
            output.push_str(&text[at..]);
            return output;
        };
        let open = start + rel_open;
        let Some(close) = closing_paren(text, open) else {
            output.push_str(&text[at..]);
            return output;
        };
        output.push_str(&text[at..start]);
        if let Some((arg0, arg1)) = split_arguments(&text[open + 1..close - 1]) {
            let sampler = js_trim(arg0);
            let coordinates = js_trim(arg1);
            if let Some(&scale) = sizes.get(sampler) {
                output.push_str(&format!(
                    "float4({sampler}.eval(({coordinates}) * {scale}))"
                ));
            } else {
                output.push_str(&format!(
                    "float4({sampler}.eval(({coordinates}) * {SDF_SIZE}.0))"
                ));
            }
        } else {
            output.push_str(&text[start..close]);
        }
        at = close;
    }
}

/// `translateShader` (`shaders/translate.ts:115`).
pub fn translate_shader(
    source: &str,
    sampler_kinds: &HashMap<String, String>,
) -> ShaderTranslation {
    let mut text = strip_directives(source);
    if find_void_main(&text).is_none() {
        return ShaderTranslation {
            sksl: String::new(),
            error: Some("A shader must define `void main()`".to_owned()),
        };
    }

    let mut sizes: HashMap<String, &str> = HashMap::new();
    let mut object = false;
    for (name, kind) in sampler_kinds {
        if kind != "object" {
            continue;
        }
        sizes.insert(name.clone(), OBJECT_SIZE_UNIFORM);
        object = true;
    }

    text = rewrite_types(&text);
    text = rewrite_samples(&text, &sizes);
    text = replace_word_exact(&text, "gl_FragCoord", "u_fragCoord");
    text = replace_word_exact(&text, "gl_FragColor", "u_fragColor");
    if let Some((start, end)) = find_void_main(&text) {
        let mut replaced = String::with_capacity(text.len() + 32);
        replaced.push_str(&text[..start]);
        replaced.push_str("void userMain(float2 u_fragCoord)");
        replaced.push_str(&text[end..]);
        text = replaced;
    }

    let frame_size = if object {
        format!("uniform float2 {OBJECT_SIZE_UNIFORM};\n")
    } else {
        String::new()
    };
    let sksl = format!(
        "uniform float {FRAME_HEIGHT_UNIFORM};\n{frame_size}float4 u_fragColor = float4(0.0);\n{text}\nhalf4 main(float2 u_fragCoord) {{\n  userMain(float2(u_fragCoord.x, {FRAME_HEIGHT_UNIFORM} - u_fragCoord.y));\n  return half4(u_fragColor);\n}}"
    );
    ShaderTranslation { sksl, error: None }
}

/// Bridge wrapper for `translateShader` taking optional JSON `samplerKinds`.
pub fn translate_shader_value(
    source: &str,
    sampler_kinds: Option<&Value>,
) -> Result<Value, String> {
    let mut map = HashMap::new();
    if let Some(val) = sampler_kinds
        && !is_nullish(val)
    {
        if let Some(obj) = val.as_object() {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    map.insert(k.clone(), s.to_owned());
                }
            }
        }
    } else if matches!(sampler_kinds, Some(Value::Null)) {
        // In JS, default parameter only triggers on `undefined`, not `null`.
        // `Object.entries(null)` throws TypeError if `void main()` is present!
        let stripped = strip_directives(source);
        if find_void_main(&stripped).is_some() {
            return Err("TypeError: Cannot convert undefined or null to object".to_owned());
        }
    }
    let res = translate_shader(source, &map);
    let mut obj = Map::new();
    obj.insert("sksl".to_owned(), Value::String(res.sksl));
    obj.insert(
        "error".to_owned(),
        res.error.map_or(Value::Null, Value::String),
    );
    Ok(Value::Object(obj))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_basic_shader() {
        let res = translate_shader(
            "precision mediump float;\nuniform sampler2D u_sdf;\nvoid main() {\n  gl_FragColor = texture2D(u_sdf, gl_FragCoord.xy);\n}",
            &HashMap::new(),
        );
        assert!(res.error.is_none());
        assert!(res.sksl.contains("uniform shader u_sdf;"));
        assert!(
            res.sksl
                .contains("float4(u_sdf.eval((u_fragCoord.xy) * 128.0))")
        );
        assert!(res.sksl.contains("void userMain(float2 u_fragCoord)"));
    }

    #[test]
    fn rejects_missing_main() {
        let res = translate_shader("vec4 f() { return vec4(1.0); }", &HashMap::new());
        assert_eq!(
            res.error.as_deref(),
            Some("A shader must define `void main()`")
        );
        assert!(res.sksl.is_empty());
    }
}
