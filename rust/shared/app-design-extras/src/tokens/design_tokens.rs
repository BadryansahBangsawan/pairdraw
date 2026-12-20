//! `src/app/editor/tokens/design-tokens.ts`: exporting the document's variables and styles as a
//! W3C design-token archive, and reading picked token files (JSON as it is, archives unpacked).

use std::sync::LazyLock;

use regex::Regex;
use scene_graph::scene::Graph;
use serde_json::Value;

use crate::report::Notices;
use crate::text::ui_message;
use crate::zip::{read_zip, write_zip};

/// Files a token import reads: JSON token files, or archives of them.
pub const DESIGN_TOKEN_FILE_ACCEPT: &str = ".json,.tokens,.zip";

static DESIGN_TOKEN_FILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.(tokens|tokens\.json|resolver\.json)\r?\n?$")
        .unwrap_or_else(|_| Regex::new(r"a^").unwrap_or_else(|_| unreachable!()))
});
static TOKEN_FILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.(json|tokens)\r?\n?$")
        .unwrap_or_else(|_| Regex::new(r"a^").unwrap_or_else(|_| unreachable!()))
});
static ZIP_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.zip\r?\n?$")
        .unwrap_or_else(|_| Regex::new(r"a^").unwrap_or_else(|_| unreachable!()))
});

/// Whether a file is a design token file by its name: `.tokens`, `.tokens.json` and
/// `.resolver.json`. Other JSON may be anything.
pub fn is_design_token_file_name(name: &str) -> bool {
    DESIGN_TOKEN_FILE.is_match(name)
}

fn is_token_file(path: &str) -> bool {
    TOKEN_FILE.is_match(path) && !path.split('/').any(|part| part.starts_with('.'))
}

/// `issueName(issue)`: the style or token an export issue names.
fn issue_name(issue: &Value) -> String {
    let kind = issue.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind == "unsupported-effect" || kind == "ambiguous-reference" {
        issue
            .get("style")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    } else {
        issue
            .get("token")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    }
}

/// `JSON.stringify(value, null, 2)`: numbers as JavaScript prints them and keys in order.
fn pretty_json(value: &Value, indent: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => out.push_str(&crate::number_to_string(
            number.as_f64().unwrap_or(f64::NAN),
        )),
        Value::String(_) => out.push_str(&crate::json_stringify(value)),
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push('\n');
                out.push_str(&" ".repeat(indent + 2));
                pretty_json(item, indent + 2, out);
            }
            out.push('\n');
            out.push_str(&" ".repeat(indent));
            out.push(']');
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push('\n');
                out.push_str(&" ".repeat(indent + 2));
                out.push_str(&crate::json_stringify(&Value::String(key.clone())));
                out.push_str(": ");
                pretty_json(item, indent + 2, out);
            }
            out.push('\n');
            out.push_str(&" ".repeat(indent));
            out.push('}');
        }
    }
}

/// Where the exported archive goes (`saveExportedFile` + `downloadBlob` in the TS app).
pub trait TokenArchiveHost {
    fn save_exported_file(
        &mut self,
        data: &[u8],
        name: &str,
        label: &str,
        extension: &str,
        mime: &str,
    ) -> Result<(), String>;
}

fn uniq(values: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .into_iter()
        .filter(|value| seen.insert(value.clone()))
        .collect()
}

fn notice_names(list: &[&Value]) -> String {
    uniq(list.iter().map(|issue| issue_name(issue)).collect()).join(", ")
}

/// Saves the document's variables and styles as W3C design tokens: a zip of one file per
/// collection mode, the styles, and the resolver that combines them.
pub fn export_design_token_archive(
    graph: &Graph,
    locale: &str,
    document_name: &str,
    host: &mut (impl TokenArchiveHost + Notices),
) -> Result<(), String> {
    let export = design_tokens::export::export_design_tokens(graph)?;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::with_capacity(export.files.len());
    for file in &export.files {
        let mut text = String::new();
        pretty_json(&file.content, 0, &mut text);
        text.push('\n');
        entries.push((file.path.clone(), text.into_bytes()));
    }
    let archive = write_zip(&entries);
    let base = if document_name.is_empty() {
        "Design"
    } else {
        document_name
    };
    let name = format!("{base} tokens.zip");
    host.save_exported_file(&archive, &name, "Design tokens", ".zip", "application/zip")?;
    let ambiguous: Vec<&Value> = export
        .issues
        .iter()
        .filter(|issue| issue.get("kind").and_then(Value::as_str) == Some("ambiguous-reference"))
        .collect();
    let left_out: Vec<&Value> = export
        .issues
        .iter()
        .filter(|issue| issue.get("kind").and_then(Value::as_str) != Some("ambiguous-reference"))
        .collect();
    if !left_out.is_empty() {
        let names = notice_names(&left_out);
        if let Some(message) = ui_message(
            "notifications",
            "designTokensLeftOut",
            locale,
            &[("names", names)],
        ) {
            host.warning(&message);
        }
    }
    if !ambiguous.is_empty() {
        let names = notice_names(&ambiguous);
        if let Some(message) = ui_message(
            "notifications",
            "designTokensAmbiguous",
            locale,
            &[("names", names)],
        ) {
            host.warning(&message);
        }
    }
    Ok(())
}

/// A picked file: its name, the folder path the browser gives it, and its bytes.
#[derive(Clone, Debug)]
pub struct TokenFile {
    pub name: String,
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

/// A token source file (`DesignTokenSourceFile`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesignTokenSourceFile {
    pub path: String,
    pub text: String,
}

/// Picked files as token sources: JSON as it is, archives unpacked. A folder's files keep their
/// paths inside it, which is how a resolver's `$ref`s and per-folder collections find them.
pub fn read_design_token_files(files: &[TokenFile]) -> Result<Vec<DesignTokenSourceFile>, String> {
    let mut sources = Vec::new();
    for file in files {
        let path = if file.relative_path.is_empty() {
            file.name.clone()
        } else {
            file.relative_path.clone()
        };
        if ZIP_NAME.is_match(&file.name) {
            for (name, bytes) in read_zip(&file.bytes)? {
                if is_token_file(&name) {
                    sources.push(DesignTokenSourceFile {
                        path: name,
                        text: String::from_utf8_lossy(&bytes).into_owned(),
                    });
                }
            }
        } else if is_token_file(&path) {
            sources.push(DesignTokenSourceFile {
                path,
                text: String::from_utf8_lossy(&file.bytes).into_owned(),
            });
        }
    }
    Ok(sources)
}
