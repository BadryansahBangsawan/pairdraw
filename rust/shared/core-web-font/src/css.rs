//! The `@font-face` reader and subset splitter (`unifont`'s `extractFontFaceData`,
//! `splitCssIntoSubsets`): the declarations a provider stylesheet carries, read without a full CSS
//! engine, and the subset comment each rule follows.

use crate::provider::{FaceWeight, FontSource};

/// One `@font-face` rule as the providers read it.
pub struct CssFace {
    pub src: Vec<FontSource>,
    pub weight: Option<FaceWeight>,
    pub style: Option<String>,
    pub stretch: Option<String>,
    pub display: Option<String>,
    pub unicode_range: Option<Vec<String>>,
}

/// One subset group of a stylesheet: the comment before its rules, and those rules' text.
pub struct CssSubset {
    pub subset: Option<String>,
    pub css: String,
}

/// The `@font-face` rules of `css`, merged as `mergeFontSources` merges them.
pub fn extract_font_face_data(css: &str) -> Vec<CssFace> {
    let faces: Vec<CssFace> = at_rule_spans(css)
        .into_iter()
        .filter_map(|span| parse_face(&css[span]))
        .filter(|face| !face.src.is_empty())
        .collect();
    merge_font_sources(faces)
}

/// `splitCssIntoSubsets`: with no comment, the whole stylesheet is one group; otherwise each rule
/// takes the last comment that ends above it.
pub fn split_css_into_subsets(css: &str) -> Vec<CssSubset> {
    let comments = comments_with_end_line(css);
    let rules = at_rule_spans(css);
    if comments.is_empty() {
        return vec![CssSubset {
            subset: None,
            css: css.to_owned(),
        }];
    }
    rules
        .into_iter()
        .map(|span| {
            let start_line = line_of(css, span.start);
            let subset = comments
                .iter()
                .rev()
                .find(|comment| comment.end_line < start_line)
                .map(|comment| comment.value.clone());
            CssSubset {
                subset,
                css: css[span.clone()].to_owned(),
            }
        })
        .collect()
}

/// Faces with the same declarations but their `src` lists, merged with the sources united
/// (`mergeFontSources`); the sources keep priority of format (`woff2` first).
fn merge_font_sources(faces: Vec<CssFace>) -> Vec<CssFace> {
    let mut merged: Vec<CssFace> = Vec::new();
    for face in faces {
        let existing = merged
            .iter_mut()
            .find(|candidate| same_declarations(candidate, &face));
        match existing {
            Some(existing) => {
                for source in face.src {
                    let known = existing.src.iter().any(|kept| same_source(kept, &source));
                    if !known {
                        existing.src.push(source);
                    }
                }
            }
            None => merged.push(face),
        }
    }
    for face in &mut merged {
        face.src.sort_by_key(source_priority);
    }
    merged
}

fn same_declarations(left: &CssFace, right: &CssFace) -> bool {
    left.weight == right.weight
        && left.style == right.style
        && left.stretch == right.stretch
        && left.display == right.display
        && left.unicode_range == right.unicode_range
}

fn same_source(left: &FontSource, right: &FontSource) -> bool {
    match (left, right) {
        (FontSource::Local { name: a }, FontSource::Local { name: b }) => a == b,
        (FontSource::Remote(a), FontSource::Remote(b)) => a.url == b.url,
        _ => false,
    }
}

/// `formatPriorityList.indexOf(format || 'woff2')`, and -2 for a `local()` source.
fn source_priority(source: &FontSource) -> i32 {
    const ORDER: [&str; 6] = [
        "woff2",
        "woff",
        "opentype",
        "truetype",
        "embedded-opentype",
        "svg",
    ];
    match source {
        FontSource::Local { .. } => -2,
        FontSource::Remote(remote) => match remote.format.as_deref() {
            None => 0,
            Some(format) => ORDER
                .iter()
                .position(|candidate| *candidate == format)
                .map_or(-1, |index| index as i32),
        },
    }
}

/// One rule's declarations: the block of `text`, which starts at `@font-face`.
fn parse_face(text: &str) -> Option<CssFace> {
    let body_start = text.find('{')?;
    let body_end = text.rfind('}')?;
    let body = &text[body_start + 1..body_end];
    let mut face = CssFace {
        src: Vec::new(),
        weight: None,
        style: None,
        stretch: None,
        display: None,
        unicode_range: None,
    };
    for declaration in split_top_level(body, ';') {
        let (property, value) = match declaration.split_once(':') {
            Some(parts) => parts,
            None => continue,
        };
        let property = property.trim().to_ascii_lowercase();
        let value = value.trim();
        match property.as_str() {
            "src" => face.src = parse_sources(value),
            "font-weight" => face.weight = parse_weight(value),
            "font-style" => face.style = Some(unquote(value)),
            "font-stretch" => face.stretch = Some(unquote(value)),
            "font-display" => face.display = Some(unquote(value)),
            "unicode-range" => {
                face.unicode_range = Some(
                    split_top_level(value, ',')
                        .into_iter()
                        .map(|part| part.trim().to_owned())
                        .filter(|part| !part.is_empty())
                        .collect(),
                )
            }
            _ => {}
        }
    }
    Some(face)
}

/// A `src` list: `url(...)` with its `format(...)`, and `local(...)` names.
fn parse_sources(value: &str) -> Vec<FontSource> {
    let mut sources = Vec::new();
    for item in split_top_level(value, ',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let lower = item.to_ascii_lowercase();
        if let Some(at) = lower.find("url(") {
            let after = &item[at + 4..];
            let Some(close) = matching_paren(after) else {
                continue;
            };
            let url = unquote(after[..close].trim());
            let rest = &after[close + 1..];
            let format = find_call(rest, "format").map(|value| unquote(value.trim()));
            if !url.is_empty() {
                sources.push(FontSource::Remote(crate::provider::RemoteSource {
                    url,
                    format,
                }));
            }
            continue;
        }
        if let Some(name) = find_call(item, "local") {
            let name = unquote(name.trim());
            if !name.is_empty() {
                sources.push(FontSource::Local { name });
            }
        }
    }
    sources
}

/// The text inside the parentheses of `name(` in `text`, ignoring the case of the name.
fn find_call<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find(&format!("{name}("))?;
    let after = &text[at + name.len() + 1..];
    let close = matching_paren(after)?;
    Some(&after[..close])
}

/// The index of the `)` that closes a parenthesis whose body starts at the start of `text`,
/// skipping quoted strings.
fn matching_paren(text: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (index, character) in text.char_indices() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => {}
            None => match character {
                '\'' | '"' => quote = Some(character),
                ')' => return Some(index),
                _ => {}
            },
        }
    }
    None
}

fn parse_weight(value: &str) -> Option<FaceWeight> {
    let value = unquote(value.trim());
    let parts: Vec<&str> = value.split_whitespace().collect();
    match parts.as_slice() {
        [one] => one.parse::<f64>().ok().map(FaceWeight::Number),
        [min, max] => Some(FaceWeight::Range(format!("{min} {max}"))),
        _ => None,
    }
}

fn unquote(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'')
            || (bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"'))
    {
        return value[1..value.len() - 1].to_owned();
    }
    value.to_owned()
}

/// Split at `separator` outside strings and parentheses.
fn split_top_level(text: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0_i32;
    let mut quote: Option<char> = None;
    for (index, character) in text.char_indices() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => {}
            None => match character {
                '\'' | '"' => quote = Some(character),
                '(' => depth += 1,
                ')' => depth -= 1,
                _ if character == separator && depth == 0 => {
                    parts.push(&text[start..index]);
                    start = index + character.len_utf8();
                }
                _ => {}
            },
        }
    }
    parts.push(&text[start..]);
    parts
}

#[derive(Clone)]
struct Comment {
    value: String,
    end_line: usize,
}

fn comments_with_end_line(css: &str) -> Vec<Comment> {
    let mut comments = Vec::new();
    let bytes = css.as_bytes();
    let mut at = 0;
    while let Some(open) = css[at..].find("/*").map(|index| at + index) {
        let Some(close) = css[open + 2..].find("*/").map(|index| open + 2 + index) else {
            break;
        };
        comments.push(Comment {
            value: css[open + 2..close].trim().to_owned(),
            end_line: line_of(css, close),
        });
        at = close + 2;
        if at >= bytes.len() {
            break;
        }
    }
    comments
}

/// The `@font-face` rules' spans, blocks read with strings and nested braces in mind.
fn at_rule_spans(css: &str) -> Vec<std::ops::Range<usize>> {
    let lower = css.to_ascii_lowercase();
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(found) = lower[at..].find("@font-face") {
        let start = at + found;
        let Some(open) = css[start..].find('{').map(|index| start + index) else {
            break;
        };
        let mut depth = 0_i32;
        let mut quote: Option<char> = None;
        let mut end = None;
        for (offset, character) in css[open..].char_indices() {
            match quote {
                Some(open_quote) if character == open_quote => quote = None,
                Some(_) => {}
                None => match character {
                    '\'' | '"' => quote = Some(character),
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(open + offset + 1);
                            break;
                        }
                    }
                    _ => {}
                },
            }
        }
        match end {
            Some(end) => {
                spans.push(start..end);
                at = end;
            }
            None => break,
        }
    }
    spans
}

/// The 1-based line `byte` sits on, as css-tree reports a rule's start.
fn line_of(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())]
        .bytes()
        .filter(|value| *value == b'\n')
        .count()
        + 1
}
