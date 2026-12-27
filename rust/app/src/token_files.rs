//! `tokens --import`, `--project`, `--check` and `--sync` (`commands/tokens.ts`,
//! `check/tokens.ts`): the document's variables and the stylesheets or token files they come from.

use std::path::{Component, Path, PathBuf};

use core_editor::Editor;
use core_editor::e9;
use js_value::{JsObject, JsValue};
use serde_json::Value;

use crate::citty::{Ctx, Error};
use crate::cmds::{
    R, file_arg, fmt_list, named_format, open_document, plain, read_text, require_file,
    resolve_path, write_document_file,
};
use crate::doc::Doc;
use crate::fsx;
use crate::{Out, Outcome};

const MAX_FILE_BYTES: u64 = 1_048_576;
const MAX_FILES: usize = 200;
const MAX_TOTAL_BYTES: u64 = 8 * MAX_FILE_BYTES;
const SKIPPED_DIRECTORIES: &[&str] = &[
    "node_modules",
    "dist",
    "build",
    ".git",
    ".next",
    "coverage",
    "vendor",
    "out",
    ".turbo",
];

/// The files variables are read from, with what was left out of them.
#[derive(Default)]
struct Source {
    files: Vec<JsValue>,
    issues: Vec<JsValue>,
    components_path: Option<String>,
}

/// `Walk` (`node/design-system.ts`): one read of a project folder within its limits.
struct Walk {
    root: PathBuf,
    source: Source,
    bytes: u64,
    stopped: bool,
}

fn object(pairs: &[(&str, JsValue)]) -> JsValue {
    let mut object = JsObject::new();
    for (key, value) in pairs {
        object.insert(*key, value.clone());
    }
    JsValue::Object(object)
}

fn portable(path: &Path) -> String {
    let parts = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}

fn is_config_file(name: &str) -> bool {
    name.strip_prefix("tailwind.config.")
        .is_some_and(|ending| ["js", "ts", "mjs", "cjs", "cts", "mts"].contains(&ending))
}

impl Walk {
    fn path_of(&self, full: &Path) -> String {
        portable(full.strip_prefix(&self.root).unwrap_or(full))
    }

    fn note(&mut self, kind: &str, path: &str) {
        self.source.issues.push(object(&[
            ("kind", JsValue::string(kind)),
            ("path", JsValue::string(path)),
        ]));
    }

    fn file(&mut self, full: &Path, size: u64) {
        let path = self.path_of(full);
        if size > MAX_FILE_BYTES {
            return self.note("file-too-large", &path);
        }
        if is_config_file(path.rsplit('/').next().unwrap_or_default()) {
            return self.note("unsupported-config", &path);
        }
        if path != "components.json" && !path.ends_with(".css") {
            return;
        }
        if self.source.files.len() >= MAX_FILES {
            self.stopped = true;
            return self.note("too-many-files", &path);
        }
        if self.bytes + size > MAX_TOTAL_BYTES {
            self.stopped = true;
            return self.note("total-too-large", &path);
        }
        match std::fs::read(full) {
            Ok(bytes) => {
                self.source.files.push(object(&[
                    ("path", JsValue::string(&path)),
                    ("text", JsValue::string(&String::from_utf8_lossy(&bytes))),
                ]));
                self.bytes += size;
            }
            Err(_) => self.note("unreadable", &path),
        }
    }

    /// A link counts as the file it points at, within the project; one to a folder is not followed.
    fn link(&mut self, full: &Path) {
        let Ok(target) = std::fs::canonicalize(full) else {
            let path = self.path_of(full);
            return self.note("unreadable", &path);
        };
        let Some(found) = std::fs::metadata(&target).ok().filter(|m| m.is_file()) else {
            return;
        };
        if target.starts_with(&self.root) {
            self.file(full, found.len());
        } else {
            let path = self.path_of(full);
            self.note("escaped-path", &path);
        }
    }

    fn folder(&mut self, folder: &Path) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            let path = self.path_of(folder);
            return self.note("unreadable", if path.is_empty() { "." } else { &path });
        };
        // Node lists a folder by name, the system in any order.
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            if self.stopped {
                return;
            }
            let full = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                self.link(&full);
            } else if kind.is_dir() {
                if SKIPPED_DIRECTORIES.contains(&&*entry.file_name().to_string_lossy()) {
                    continue;
                }
                let path = self.path_of(&full);
                if self.source.components_path.is_none()
                    && (path == "components/ui" || path.ends_with("/components/ui"))
                {
                    self.source.components_path = Some(path);
                }
                self.folder(&full);
            } else if kind.is_file() {
                match std::fs::symlink_metadata(&full) {
                    Ok(found) => self.file(&full, found.len()),
                    Err(_) => {
                        let path = self.path_of(&full);
                        self.note("unreadable", &path);
                    }
                }
            }
        }
    }
}

/// `readDesignSystemFolder`: a project folder's stylesheets, without running its JavaScript or
/// following a link outside it.
fn read_folder(root: &str) -> Result<Source, Error> {
    let canonical = std::fs::canonicalize(root)
        .map_err(|_| plain(format!("Cannot read project folder: {root}")))?;
    if !canonical.is_dir() {
        return Err(plain(format!("Project folder is not a directory: {root}")));
    }
    let mut walk = Walk {
        root: canonical.clone(),
        source: Source::default(),
        bytes: 0,
        stopped: false,
    };
    walk.folder(&canonical);
    Ok(walk.source)
}

/// `readTokenSource`: one file as it is, or a project folder's stylesheets.
fn read_source(path: &str) -> Result<Source, Error> {
    let found = std::fs::metadata(path).map_err(|error| {
        fsx::message(&error, "stat", path).map_or_else(|| Error::Decline(error.to_string()), plain)
    })?;
    if found.is_dir() {
        return read_folder(path);
    }
    let bytes = read_text(path)?;
    let name = Path::new(path).file_name().unwrap_or_default();
    Ok(Source {
        files: vec![object(&[
            ("path", JsValue::string(&name.to_string_lossy())),
            ("text", JsValue::string(&String::from_utf8_lossy(&bytes))),
        ])],
        ..Source::default()
    })
}

/// `pathFromDocument`: where the code is from the document's folder; none on another drive.
fn path_from_document(document: &str, source: &str) -> Option<String> {
    let document = resolve_path(Path::new(document));
    let source = resolve_path(Path::new(source));
    let from: Vec<Component<'_>> = document.parent()?.components().collect();
    let to: Vec<Component<'_>> = source.components().collect();
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    if shared == 0 {
        return None;
    }
    let up = std::iter::repeat_n("..".into(), from.len() - shared);
    let down = to[shared..]
        .iter()
        .map(|part| part.as_os_str().to_string_lossy());
    Some(up.chain(down).collect::<Vec<_>>().join("/"))
}

fn list(value: &JsValue, key: &str) -> Vec<JsValue> {
    match value {
        JsValue::Object(object) => match object.get(key) {
            Some(JsValue::Array(items)) => items.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn text(value: &JsValue, key: &str) -> Option<String> {
    match value {
        JsValue::Object(object) => match object.get(key) {
            Some(JsValue::String(units)) => Some(String::from_utf16_lossy(units)),
            _ => None,
        },
        _ => None,
    }
}

/// `JSON.stringify`: a member without a value is left out.
fn json(value: &JsValue) -> Value {
    match value {
        JsValue::Object(object) => {
            let members = object
                .iter()
                .filter(|(_, value)| !matches!(value, JsValue::Undefined))
                .map(|(key, value)| (String::from_utf16_lossy(key), json(value)));
            Value::Object(members.collect())
        }
        JsValue::Array(items) => Value::Array(items.iter().map(json).collect()),
        JsValue::String(units) => Value::String(String::from_utf16_lossy(units)),
        JsValue::Number(number) => whole_or_real(*number),
        JsValue::Bool(value) => Value::Bool(*value),
        _ => Value::Null,
    }
}

fn whole_or_real(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

fn json_list(items: &[JsValue]) -> Value {
    Value::Array(items.iter().map(json).collect())
}

/// `driftLine`: one differing token.
fn drift_line(entry: &JsValue) -> String {
    let mode = text(entry, "mode")
        .filter(|mode| !mode.is_empty())
        .map(|mode| format!(" ({mode})"));
    let values: Vec<String> = ["code", "canvas"]
        .iter()
        .filter_map(|key| text(entry, key).map(|value| format!("{key} {value}")))
        .collect();
    let values = if values.is_empty() {
        String::new()
    } else {
        format!(", {}", values.join(", "))
    };
    format!(
        "{} / {}{}: {}{values}",
        text(entry, "collection").unwrap_or_default(),
        text(entry, "variable").unwrap_or_default(),
        mode.unwrap_or_default(),
        text(entry, "kind").unwrap_or_default(),
    )
}

/// `designSystemIssueLine`.
fn issue_line(issue: &JsValue) -> String {
    let of = |key: &str| text(issue, key).unwrap_or_default();
    let (path, file) = (of("path"), of("file"));
    match of("kind").as_str() {
        "invalid-manifest" => format!("{path}: components.json could not be read"),
        "unsupported-config" => format!("{path}: project config is not executed"),
        "escaped-path" => format!("{path}: path leaves the project folder"),
        "file-too-large" => format!("{path}: file is larger than the read limit"),
        "too-many-files" => format!("{path}: reading stopped after the file-count limit"),
        "total-too-large" => format!("{path}: reading stopped after the total size limit"),
        "unreadable" => format!("{path}: file could not be read"),
        "components-not-imported" => format!("{path}: components from source are not imported"),
        "unsupported-value" => format!("{path}: {} was left out ({})", of("name"), of("reason")),
        "invalid-file" => format!("{file}: stylesheet could not be read"),
        "missing-file" => format!("{file}: file named from {} is missing", of("from")),
        "unsupported-css" => format!("{file}: unsupported rule {}", of("rule")),
        "foreign-css-override" => {
            format!("{file}: {} belongs to {}", of("property"), of("collection"))
        }
        other => other.to_owned(),
    }
}

fn lines(items: &[JsValue], line: fn(&JsValue) -> String) -> String {
    let items: Vec<_> = items.iter().map(|item| (line(item), Vec::new())).collect();
    fmt_list(&items, true)
}

fn whole_document(file: &str) -> Result<Doc, Error> {
    let mut doc = open_document(file)?;
    doc.load_all()
        .map_err(|error| Error::Decline(format!("page load: {error}")))?;
    Ok(doc)
}

fn failed(error: String) -> Error {
    plain(core_editor::error::message_text(&error).to_owned())
}

/// `--write` writes the document itself, `--output` another file; without either nothing changes.
fn save(ctx: &Ctx, out: &mut Out, doc: &mut Doc, document: &str) -> R {
    let target = if ctx.flag("write") {
        Some(document.to_owned())
    } else {
        ctx.some("output")
    };
    if let Some(target) = target {
        let target = Path::new(&target);
        write_document_file(doc, target, named_format(target)?, None, out)?;
    }
    Ok(Outcome::Exit(0))
}

/// What an import made, then the issues, then the document.
fn report_import(
    ctx: &Ctx,
    out: &mut Out,
    (doc, document): (&mut Doc, &str),
    result: &JsValue,
) -> R {
    let issues = list(result, "issues");
    let collections = list(result, "collectionIds");
    let variables = list(result, "variableIds");
    if ctx.flag("json") {
        out.json(&serde_json::json!({
            "collections": json_list(&collections),
            "variables": json_list(&variables),
            "issues": json_list(&issues),
        }));
    } else {
        out.line(&format!(
            "✓ Imported {} variables into {} collections",
            variables.len(),
            collections.len()
        ));
    }
    if !issues.is_empty() {
        out.err_line(&lines(&issues, issue_line));
    }
    save(ctx, out, doc, document)
}

/// `importStylesheet`: a stylesheet's custom properties become the document's variables.
pub fn import_stylesheet(ctx: &Ctx, out: &mut Out, stylesheet: &str) -> R {
    let css = read_text(stylesheet)?;
    let css = String::from_utf8_lossy(&css);
    let document = require_file(file_arg(ctx))?;
    let mut doc = whole_document(&document)?;
    let graph = doc.graph_mut();
    let result = Editor::new(graph)
        .and_then(|mut editor| e9::import_stylesheet(&mut editor, graph, &css, stylesheet))
        .map_err(failed)?;
    report_import(ctx, out, (&mut doc, &document), &result)
}

/// `importProject`: a project folder's stylesheets become the document's variables.
pub fn import_project(ctx: &Ctx, out: &mut Out, folder: &str) -> R {
    let document = require_file(file_arg(ctx))?;
    let mut doc = whole_document(&document)?;
    let source = read_folder(folder)?;
    let mut project = vec![
        ("files", JsValue::Array(source.files)),
        ("issues", JsValue::Array(source.issues)),
    ];
    if let Some(path) = &source.components_path {
        project.push(("componentsPath", JsValue::string(path)));
    }
    let graph = doc.graph_mut();
    let result = Editor::new(graph)
        .and_then(|mut editor| {
            e9::import_design_system_files(&mut editor, graph, &object(&project))
        })
        .map_err(failed)?;
    report_import(ctx, out, (&mut doc, &document), &result)
}

/// `TokenCheck`: how the document's variables compare with the code they come from.
pub struct TokenCheck {
    pub drift: Vec<Value>,
    pub drift_lines: Vec<String>,
    pub issues: Vec<Value>,
    issue_lines: Vec<String>,
}

/// `tokenDrift`: the comparison, which leaves the document as it is.
pub fn drift(doc: &Doc, document: &str, source_path: &str) -> Result<TokenCheck, Error> {
    let source = read_source(source_path)?;
    let graph = doc.graph();
    let found = e9::read_token_source_files(graph, &source.files).map_err(failed)?;
    let mut issues = source.issues;
    issues.extend(list(&found, "issues"));
    let from_document = path_from_document(document, source_path);
    let link = e9::token_source_for_files(graph, &source.files, from_document.as_deref());
    let drift = e9::plan_drift(graph, &list(&found, "bundles"), link.as_ref()).map_err(failed)?;
    Ok(TokenCheck {
        drift: drift.iter().map(json).collect(),
        drift_lines: drift.iter().map(drift_line).collect(),
        issues: issues.iter().map(json).collect(),
        issue_lines: issues.iter().map(issue_line).collect(),
    })
}

fn numbered(lines: &[String]) -> String {
    let items: Vec<_> = lines
        .iter()
        .map(|line| (line.clone(), Vec::new()))
        .collect();
    fmt_list(&items, true)
}

/// `checkTokens`: each token that differs; the exit code is 1 when anything does.
pub fn check(ctx: &Ctx, out: &mut Out) -> R {
    let document = require_file(file_arg(ctx))?;
    let source_path = ctx.some("check").unwrap_or_default();
    let doc = whole_document(&document)?;
    let found = drift(&doc, &document, &source_path)?;
    let in_sync = found.drift.is_empty();
    if ctx.flag("json") {
        out.json(&serde_json::json!({
            "in_sync": in_sync,
            "drift": found.drift,
            "issues": found.issues,
        }));
    } else {
        if in_sync {
            out.line(&format!("✓ Variables match {source_path}"));
        } else {
            out.line(&numbered(&found.drift_lines));
        }
        if !found.issue_lines.is_empty() {
            out.err_line(&numbered(&found.issue_lines));
        }
    }
    Ok(Outcome::Exit(u8::from(!in_sync)))
}

/// `syncTokens`: what changed only in code comes into the document, with the link recorded.
pub fn sync(ctx: &Ctx, out: &mut Out) -> R {
    let conflicts = ctx.str("conflicts").unwrap_or_else(|| "skip".into());
    if !["skip", "code", "canvas"].contains(&conflicts.as_str()) {
        return Err(plain("--conflicts takes skip, code, or canvas."));
    }
    let source_path = ctx.some("sync").unwrap_or_default();
    let document = require_file(file_arg(ctx))?;
    let mut doc = whole_document(&document)?;
    let source = read_source(&source_path)?;
    let graph = doc.graph_mut();
    let result = Editor::new(graph)
        .and_then(|mut editor| {
            e9::tokens_sync::sync_token_files(
                &mut editor,
                graph,
                &source.files,
                Some(conflicts.as_str()).filter(|choice| *choice != "skip"),
                path_from_document(&document, &source_path).as_deref(),
                &mut 0,
            )
        })
        .map_err(failed)?;
    let applied = match &result {
        JsValue::Object(object) => object.get("applied").map_or(Value::Null, json),
        _ => Value::Null,
    };
    let left = list(&result, "left");
    let mut issues = source.issues;
    issues.extend(list(&result, "issues"));
    if ctx.flag("json") {
        out.json(&serde_json::json!({
            "applied": applied,
            "left": json_list(&left),
            "issues": json_list(&issues),
        }));
    } else {
        out.line(&if ctx.flag("write") || ctx.some("output").is_some() {
            format!("✓ Brought in {applied} tokens from {source_path}")
        } else {
            format!(
                "✓ {applied} tokens would come in from {source_path}; pass --write to save them"
            )
        });
        if !left.is_empty() {
            out.line(&lines(&left, drift_line));
        }
        if !issues.is_empty() {
            out.err_line(&lines(&issues, issue_line));
        }
    }
    save(ctx, out, &mut doc, &document)
}
