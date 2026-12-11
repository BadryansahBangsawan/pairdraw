//! Renaming layers by a pattern (`editor/structure/rename.ts`): a JavaScript `RegExp` compiled by
//! `regress` and matched on UTF-16 code units, as V8 matches without the `u` flag, and the
//! replacement `String.prototype.replace` builds, including its `$` substitutions.

use js_value::JsValue;
use js_value::ops::to_js_string;
use regress::{Match, Regex};
use scene_graph::types::{JsString, SceneNode};

use crate::kind;
use crate::text::{default_node_name, js_trim};

/// `previewRenamedNodes(nodes, options)`: one name per node, in order, or `invalid`.
pub struct Preview {
    pub names: Vec<JsString>,
    pub invalid: bool,
}

/// `previewRenamedNodes(nodes, options)` (structure/rename.ts:65).
pub fn preview_renamed_nodes(
    nodes: &[SceneNode],
    pattern: &JsString,
    replacement: &JsString,
    start_number: f64,
) -> Preview {
    // `options.match ? new RegExp(options.match) : /^.*$/`.
    let source = pattern_source(pattern);
    let compiled = if pattern.0.is_empty() {
        Regex::new("^.*$")
    } else {
        Regex::new(&source)
    };
    let Ok(regex) = compiled else {
        return Preview {
            names: Vec::new(),
            invalid: true,
        };
    };
    let named = has_named_captures(&source);
    let count = nodes.len() as f64;
    let mut names = Vec::with_capacity(nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        let template = numbered_replacement(replacement, index as f64, count, start_number);
        let text = node.name.value().map_or(&[][..], |name| &name.0[..]);
        let renamed = replace_first(&regex, text, &template, named);
        let trimmed = js_trim(&renamed);
        names.push(if trimmed.is_empty() {
            default_node_name(kind(node))
        } else {
            JsString(trimmed.to_vec())
        });
    }
    Preview {
        names,
        invalid: false,
    }
}

/// The pattern as a Rust `String`: a lone surrogate, which a `String` cannot hold, becomes the
/// escape `\uXXXX` for the same code unit.
fn pattern_source(pattern: &JsString) -> String {
    let mut out = String::with_capacity(pattern.0.len());
    for item in char::decode_utf16(pattern.0.iter().copied()) {
        match item {
            Ok(c) => out.push(c),
            Err(lone) => out.push_str(&format!("\\u{:04x}", lone.unpaired_surrogate())),
        }
    }
    out
}

/// Whether the pattern has a named group, which decides whether `$<name>` is a substitution: a
/// scan that skips escapes and character classes, and tells `(?<name>` from `(?<=` / `(?<!`.
fn has_named_captures(pattern: &str) -> bool {
    let chars: Vec<char> = pattern.chars().collect();
    let mut escaped = false;
    let mut in_class = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if in_class {
            if c == ']' {
                in_class = false;
            }
        } else if c == '[' {
            in_class = true;
        } else if c == '(' && chars.get(i + 1) == Some(&'?') && chars.get(i + 2) == Some(&'<') {
            match chars.get(i + 3) {
                Some('=') | Some('!') | None => {}
                Some(_) => return true,
            }
        }
        i += 1;
    }
    false
}

/// `String.prototype.replace(pattern, replacement)` for a pattern without `g`: the first match,
/// or the text unchanged.
fn replace_first(regex: &Regex, text: &[u16], template: &[u16], named: bool) -> Vec<u16> {
    let Some(found) = regex.find_from_ucs2(text, 0).next() else {
        return text.to_vec();
    };
    let (start, end) = (found.start(), found.end());
    let mut out = Vec::with_capacity(text.len() + template.len());
    out.extend_from_slice(&text[..start]);
    out.extend_from_slice(&substitution(&found, text, template, named));
    out.extend_from_slice(&text[end..]);
    out
}

/// `GetSubstitution(matched, str, position, captures, namedCaptures, replacementTemplate)`
/// (ECMA-262 22.1.3.19.1) for a string replacement.
fn substitution(found: &Match, text: &[u16], template: &[u16], named: bool) -> Vec<u16> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < template.len() {
        if template[i] != u16::from(b'$') || i + 1 >= template.len() {
            out.push(template[i]);
            i += 1;
            continue;
        }
        match u8::try_from(template[i + 1]).unwrap_or(b'?') {
            b'$' => {
                out.push(u16::from(b'$'));
                i += 2;
            }
            b'&' => {
                out.extend_from_slice(&text[found.start()..found.end()]);
                i += 2;
            }
            b'`' => {
                out.extend_from_slice(&text[..found.start()]);
                i += 2;
            }
            b'\'' => {
                out.extend_from_slice(&text[found.end()..]);
                i += 2;
            }
            b'0'..=b'9' => {
                let first = usize::from(template[i + 1] - u16::from(b'0'));
                let mut group = first;
                let mut digits = 1;
                if let Some(two) = template
                    .get(i + 2)
                    .and_then(|u| u8::try_from(*u).ok())
                    .filter(u8::is_ascii_digit)
                    .map(|u| first * 10 + usize::from(u - b'0'))
                    .filter(|two| (1..=found.captures.len()).contains(two))
                {
                    group = two;
                    digits = 2;
                }
                if (1..=found.captures.len()).contains(&group) {
                    if let Some(range) = found.group(group) {
                        out.extend_from_slice(&text[range]);
                    }
                    i += 1 + digits;
                } else {
                    out.push(u16::from(b'$'));
                    i += 1;
                }
            }
            b'<' if named => {
                let close = template[i + 2..]
                    .iter()
                    .position(|u| *u == u16::from(b'>'))
                    .map(|at| i + 2 + at);
                match close {
                    Some(end) => {
                        let name = String::from_utf16_lossy(&template[i + 2..end]);
                        if let Some(range) = found.named_group(&name) {
                            out.extend_from_slice(&text[range]);
                        }
                        i = end + 1;
                    }
                    None => {
                        out.push(u16::from(b'$'));
                        i += 1;
                    }
                }
            }
            _ => {
                out.push(u16::from(b'$'));
                i += 1;
            }
        }
    }
    out
}

/// `numberedReplacement(replacement, index, count, startNumber)` (structure/rename.ts:48): each
/// `$n...` / `$N...` run becomes the number `index` counts to, padded to the run's length.
fn numbered_replacement(
    replacement: &JsString,
    index: f64,
    count: f64,
    start_number: f64,
) -> Vec<u16> {
    let first = if start_number.is_finite() {
        start_number.trunc()
    } else {
        1.0
    };
    let units = &replacement.0;
    let lower = u16::from(b'n');
    let upper = u16::from(b'N');
    let mut out = Vec::with_capacity(units.len());
    let mut i = 0;
    while i < units.len() {
        if units[i] == u16::from(b'$')
            && i + 1 < units.len()
            && (units[i + 1] == lower || units[i + 1] == upper)
        {
            let mut end = i + 1;
            while end < units.len() && (units[end] == lower || units[end] == upper) {
                end += 1;
            }
            let width = end - (i + 1);
            let ascending = units[i + 1] == lower;
            let number = if ascending {
                first + index
            } else {
                first + count - index - 1.0
            };
            let mut text = to_js_string(&JsValue::Number(number)).unwrap_or_default();
            while text.len() < width {
                text.insert(0, u16::from(b'0'));
            }
            out.extend_from_slice(&text);
            i = end;
        } else {
            out.push(units[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::types::Field;

    fn node(name: &str) -> SceneNode {
        SceneNode {
            name: Field::Value(JsString::from(name)),
            ..Default::default()
        }
    }

    fn names(patterns: (&str, &str), start: f64, nodes: &[&str]) -> Vec<JsString> {
        let nodes: Vec<SceneNode> = nodes.iter().map(|name| node(name)).collect();
        let preview = preview_renamed_nodes(
            &nodes,
            &JsString::from(patterns.0),
            &JsString::from(patterns.1),
            start,
        );
        assert!(!preview.invalid);
        preview.names
    }

    #[test]
    fn replaces_the_first_match_with_dollar_rules() {
        assert_eq!(
            names((r"(\w+)-(\w+)", "$2 $1"), 1.0, &["left-right"]),
            vec![JsString::from("right left")]
        );
        assert_eq!(
            names(("left", "[$&$'$`]"), 1.0, &["left-right"]),
            vec![JsString::from("[left-right]-right")]
        );
        assert_eq!(names(("x", "$$"), 1.0, &["x"]), vec![JsString::from("$")]);
        // No `g` flag: only the first occurrence changes.
        assert_eq!(
            names(("a", "b"), 1.0, &["aaa"]),
            vec![JsString::from("baa")]
        );
    }

    #[test]
    fn numbers_runs_both_ways() {
        assert_eq!(
            names((".*", "Item $nn"), 7.0, &["a", "b", "c"]),
            vec![
                JsString::from("Item 07"),
                JsString::from("Item 08"),
                JsString::from("Item 09")
            ]
        );
        assert_eq!(
            names((".*", "$N"), 1.0, &["a", "b"]),
            vec![JsString::from("2"), JsString::from("1")]
        );
        // `$1` is left to `String.replace`, which substitutes the capture group.
        assert_eq!(
            names(("(a)", "$1$10"), 1.0, &["a"]),
            vec![JsString::from("aa0")]
        );
    }

    #[test]
    fn empty_and_invalid_patterns() {
        let invalid = preview_renamed_nodes(
            &[node("x")],
            &JsString::from("("),
            &JsString::from("y"),
            1.0,
        );
        assert!(invalid.invalid);
        assert_eq!(names(("", "n"), 1.0, &["kept"]), vec![JsString::from("n")]);
        // An empty result falls back to the layer's default name.
        let mut typed = node("x");
        typed.type_ = Field::Value(scene_graph::types::NodeType::Rectangle);
        let preview =
            preview_renamed_nodes(&[typed], &JsString::from(".*"), &JsString::from(""), 1.0);
        assert_eq!(preview.names, vec![default_node_name("RECTANGLE")]);
    }
}
