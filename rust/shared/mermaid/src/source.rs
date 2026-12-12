//! `source.ts`: Mermaid's own preprocessing before its grammar reads a diagram.

use regex::Regex;

/// Mermaid source as a diagram's grammar reads it, and the title its front matter gives.
pub struct PreparedSource {
    pub code: String,
    pub title: Option<String>,
}

fn cleanup_text(text: &str) -> String {
    let line_endings = text.replace("\r\n", "\n").replace('\r', "\n");
    let (Ok(tag), Ok(quoted)) = (
        Regex::new(r"<(\w+)([^>]*)>"),
        Regex::new(r#"=\"([^\"]*)\""#),
    ) else {
        return line_endings;
    };
    tag.replace_all(&line_endings, |captures: &regex::Captures<'_>| {
        format!(
            "<{}{}>",
            &captures[1],
            quoted.replace_all(&captures[2], "='$1'")
        )
    })
    .into_owned()
}

/// `matchFrontMatter`: a leading `---` line, the body, and a closing `---` at the same indent.
fn front_matter(code: &str) -> Option<(usize, String, String)> {
    let first_end = code.find('\n')?;
    let first = &code[..first_end];
    let indent_len = first.len() - first.trim_start_matches([' ', '\t']).len();
    let indent = &first[..indent_len];
    if first.trim() != "---" {
        return None;
    }
    let mut offset = first_end + 1;
    while offset <= code.len() {
        let end = code[offset..]
            .find('\n')
            .map_or(code.len(), |end| offset + end);
        let line = &code[offset..end];
        if line.trim() == "---" && line.starts_with(indent) {
            let body_start = first_end + 1;
            let body = code[body_start..offset.saturating_sub(1)].to_owned();
            let consumed = (end + 1).min(code.len());
            return Some((consumed, indent.to_owned(), body));
        }
        if end == code.len() {
            break;
        }
        offset = end + 1;
    }
    None
}

/// The title a simple YAML front matter gives; only `title:` is read, as the schema does.
fn front_matter_title(body: &str) -> Option<String> {
    let mut lines = body.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(rest) = line.trim_start().strip_prefix("title:") else {
            continue;
        };
        let value = rest.trim();
        let value = if value.is_empty() {
            loop {
                match lines.next() {
                    Some(next) if next.trim().is_empty() => continue,
                    Some(next) => break next.trim().to_owned(),
                    None => break String::new(),
                }
            }
        } else {
            value.to_owned()
        };
        return Some(
            value
                .trim_matches(|character| character == '"' || character == '\'')
                .to_owned(),
        );
    }
    None
}

/// `removeDirectives`: `%%{ … }%%` blocks, which Mermaid's regex strips whole.
fn remove_directives(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("%%{") {
        out.push_str(&rest[..start]);
        match rest[start..].find("}%%") {
            Some(end) => rest = &rest[start + end + 3..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// `cleanupComments`: a line starting with `%%` and not `%%{` is removed.
fn cleanup_comments(text: &str) -> String {
    let mut out = String::new();
    for segment in text.split_inclusive('\n') {
        let line = segment.strip_suffix('\n').unwrap_or(segment);
        let trimmed = line.trim_start();
        if trimmed.starts_with("%%") && !trimmed.starts_with("%%{") {
            continue;
        }
        out.push_str(segment);
    }
    out.trim_start_matches(|character: char| character.is_whitespace() || character == '\u{feff}')
        .to_owned()
}

fn encode_entities(text: &str) -> String {
    let no_trailing = |pattern: &str, input: &str| {
        let Ok(regex) = Regex::new(pattern) else {
            return input.to_owned();
        };
        regex
            .replace_all(input, |captures: &regex::Captures<'_>| {
                captures[0].trim_end_matches(';').to_owned()
            })
            .into_owned()
    };
    let txt = no_trailing(r"style.*:\S*#.*;", text);
    let txt = no_trailing(r"classDef.*:\S*#.*;", &txt);
    let Ok(entity) = Regex::new(r"#\w+;") else {
        return txt;
    };
    entity
        .replace_all(&txt, |captures: &regex::Captures<'_>| {
            let inner = captures[0].trim_start_matches('#').trim_end_matches(';');
            let digits = inner.strip_prefix('+').unwrap_or(inner);
            if !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit()) {
                format!("ﬂ°°{inner}¶ß")
            } else {
                format!("ﬂ°{inner}¶ß")
            }
        })
        .into_owned()
}

/// Prepares Mermaid source as Mermaid does before its grammar reads it.
#[must_use]
pub fn prepare_source(text: &str) -> PreparedSource {
    let mut code = cleanup_text(text);
    let mut title = None;
    if let Some((length, indent, body)) = front_matter(&code) {
        let body = if indent.is_empty() {
            body
        } else {
            body.split('\n')
                .map(|line| line.strip_prefix(indent.as_str()).unwrap_or(line))
                .collect::<Vec<_>>()
                .join("\n")
        };
        title = front_matter_title(&body);
        code = code[length..].to_owned();
    }
    PreparedSource {
        code: format!(
            "{}\n",
            encode_entities(&cleanup_comments(&remove_directives(&code)))
        ),
        title,
    }
}
