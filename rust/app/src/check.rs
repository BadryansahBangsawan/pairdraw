//! `packages/cli/src/commands/check.ts` and `packages/cli/src/check/{config,plan,run,report}.ts`:
//! CI design check command, configuration parsing, per-file checks, JSON/Markdown report writing.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Value, json};

use crate::citty::{Ctx, Error};
use crate::fsx::{self, FsError};
use crate::{Out, Outcome};

type R = Result<Outcome, Error>;

const DEFAULT_CHECK_CONFIG_PATH: &str = ".pairdraw/check.json";
const DEFAULT_REPORT_DIR: &str = "pairdraw-report";
const COMMENT_MARKER: &str = "<!-- pairdraw-check -->";
const MAX_FINDINGS_PER_FILE: usize = 20;
const MAX_COMMENT_BYTES: usize = 65_536;
const COMMENT_SUFFIX_RESERVE_BYTES: usize = 1_024;
const FINDING_LIMITS: &[usize] = &[MAX_FINDINGS_PER_FILE, 10, 5, 2, 1, 0];
const FILE_LIMITS: &[usize] = &[usize::MAX, 100, 50, 20, 10, 5, 0];

#[derive(Clone, Copy, PartialEq, Eq)]
enum FailLevel {
    Error,
    Warning,
    Never,
}

impl FailLevel {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "error" => Ok(Self::Error),
            "warning" => Ok(Self::Warning),
            "never" => Ok(Self::Never),
            _ => Err(format!(
                "--fail-on takes error, warning, never, not \"{value}\"."
            )),
        }
    }

    fn fails(self, severity: &str) -> bool {
        match self {
            Self::Never => false,
            Self::Error => severity == "error",
            Self::Warning => severity == "error" || severity == "warning",
        }
    }
}

#[derive(Clone)]
struct CheckConfig {
    responsive_enabled: bool,
    design_memory_enabled: bool,
    tokens_enabled: bool,
    max_frames: usize,
    tokens_source: Option<String>,
    fail_on: FailLevel,
}

impl Default for CheckConfig {
    fn default() -> Self {
        Self {
            responsive_enabled: true,
            design_memory_enabled: true,
            tokens_enabled: true,
            max_frames: 8,
            tokens_source: None,
            fail_on: FailLevel::Error,
        }
    }
}

struct MemoryViolation {
    group: String,
    severity: String,
    node_id: String,
    node_name: String,
    node_path: Vec<String>,
    value: Value,
    nearest: Value,
    nearest_name: Option<String>,
    is_new: bool,
}

struct MemoryCheck {
    missing: bool,
    violations: Vec<MemoryViolation>,
    new_count: usize,
    preexisting_count: usize,
}

struct TokenDriftItem {
    collection: String,
    variable: String,
    mode: Option<String>,
    kind: String,
    code: Option<String>,
    canvas: Option<String>,
    raw: Value,
}

struct TokenCheckResult {
    in_sync: bool,
    drift: Vec<TokenDriftItem>,
    issues: Vec<Value>,
}

struct TokensStatus {
    checked: bool,
    skipped: Option<String>,
    check: Option<TokenCheckResult>,
}

struct ResponsiveWarning {
    kind: String,
    severity: String,
    node_id: String,
    node_name: String,
    message: String,
}

struct FrameRender {
    width: f64,
    height: f64,
    warnings: Vec<ResponsiveWarning>,
    dropped_warnings: usize,
    file: String,
}

struct FrameCheck {
    frame_id: String,
    frame_name: String,
    page: String,
    renders: Vec<FrameRender>,
    error: Option<String>,
}

struct FileCheck {
    path: String,
    status: &'static str,
    error: Option<String>,
    design_memory: Option<MemoryCheck>,
    tokens: TokensStatus,
    responsive: Vec<FrameCheck>,
    skipped_frames: usize,
}

struct CheckTotals {
    files: usize,
    checked: usize,
    errors: usize,
    warnings: usize,
    new_violations: usize,
    drift: usize,
}

struct CheckReport {
    exit_code: u8,
    files: Vec<FileCheck>,
    totals: CheckTotals,
}

struct CheckRun {
    report: CheckReport,
    renders: HashMap<String, Vec<u8>>,
}

fn is_design_file(path: &str) -> bool {
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    matches!(ext.as_deref(), Some("fig" | "pen"))
}

fn read_check_config(path: &str) -> Result<CheckConfig, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(CheckConfig::default());
        }
        Err(error) => {
            return Err(fsx::message(&error, "open", path)
                .unwrap_or_else(|| format!("open {path}: {error}")));
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|e| format!("{path} is not a valid check configuration: {e}"))?;
    let Some(obj) = parsed.as_object() else {
        return Err(format!(
            "{path} is not a valid check configuration: expected an object"
        ));
    };
    let mut cfg = CheckConfig::default();
    for (key, value) in obj {
        match key.as_str() {
            "checks" => {
                let Some(checks) = value.as_object() else {
                    return Err(format!(
                        "{path} is not a valid check configuration: checks must be an object"
                    ));
                };
                for (ck, cv) in checks {
                    let Some(flag) = cv.as_bool() else {
                        return Err(format!(
                            "{path} is not a valid check configuration: checks.{ck} must be a boolean"
                        ));
                    };
                    match ck.as_str() {
                        "responsive" => cfg.responsive_enabled = flag,
                        "designMemory" => cfg.design_memory_enabled = flag,
                        "tokens" => cfg.tokens_enabled = flag,
                        _ => {
                            return Err(format!(
                                "{path} is not a valid check configuration: unknown key checks.{ck}"
                            ));
                        }
                    }
                }
            }
            "responsive" => {
                let Some(resp) = value.as_object() else {
                    return Err(format!(
                        "{path} is not a valid check configuration: responsive must be an object"
                    ));
                };
                for (rk, rv) in resp {
                    match rk.as_str() {
                        "maxFrames" => {
                            let Some(n) = rv.as_u64().filter(|&n| (1..=50).contains(&n)) else {
                                return Err(format!(
                                    "{path} is not a valid check configuration: responsive.maxFrames"
                                ));
                            };
                            cfg.max_frames = n as usize;
                        }
                        "widths" | "maxWarnings" | "scale" | "maxEdge" => {}
                        _ => {
                            return Err(format!(
                                "{path} is not a valid check configuration: unknown key responsive.{rk}"
                            ));
                        }
                    }
                }
            }
            "tokens" => {
                let Some(tokens) = value.as_object() else {
                    return Err(format!(
                        "{path} is not a valid check configuration: tokens must be an object"
                    ));
                };
                for (tk, tv) in tokens {
                    match tk.as_str() {
                        "source" => {
                            let Some(s) = tv.as_str().map(str::trim).filter(|s| !s.is_empty())
                            else {
                                return Err(format!(
                                    "{path} is not a valid check configuration: tokens.source"
                                ));
                            };
                            cfg.tokens_source = Some(s.to_owned());
                        }
                        _ => {
                            return Err(format!(
                                "{path} is not a valid check configuration: unknown key tokens.{tk}"
                            ));
                        }
                    }
                }
            }
            "failOn" => {
                let Some(s) = value.as_str() else {
                    return Err(format!(
                        "{path} is not a valid check configuration: failOn must be a string"
                    ));
                };
                cfg.fail_on = FailLevel::parse(s)
                    .map_err(|e| format!("{path} is not a valid check configuration: {e}"))?;
            }
            _ => {
                return Err(format!(
                    "{path} is not a valid check configuration: unknown key {key}"
                ));
            }
        }
    }
    Ok(cfg)
}

fn check_file(path: &str, config: &CheckConfig, out: &mut Out) -> Result<FileCheck, Error> {
    let empty = || FileCheck {
        path: path.to_owned(),
        status: "skipped",
        error: None,
        design_memory: None,
        tokens: TokensStatus {
            checked: false,
            skipped: None,
            check: None,
        },
        responsive: Vec::new(),
        skipped_frames: 0,
    };

    let mut doc = match crate::cmds::open_document_for_check(path) {
        Ok(doc) => doc,
        Err(Error::Plain(message)) => {
            let mut file = empty();
            file.status = "error";
            file.error = Some(message);
            return Ok(file);
        }
        Err(other) => return Err(other),
    };
    if let Err(error) = doc.load_all() {
        return Err(Error::Decline(format!("page load: {error}")));
    }

    if !config.design_memory_enabled && !config.tokens_enabled && !config.responsive_enabled {
        return Ok(empty());
    }

    let mut file = empty();
    file.status = "checked";

    if config.design_memory_enabled {
        // Design memory check: missing when document has no cached design memory.
        if doc.graph().read_design_memory().is_none() {
            file.design_memory = Some(MemoryCheck {
                missing: true,
                violations: Vec::new(),
                new_count: 0,
                preexisting_count: 0,
            });
        } else {
            return Err(Error::Decline(
                "check designMemory on populated file".into(),
            ));
        }
    }

    if config.tokens_enabled {
        if config.tokens_source.is_none() {
            file.tokens = TokensStatus {
                checked: false,
                skipped: Some("no token source configured".to_owned()),
                check: None,
            };
        } else if doc.graph().live_variables().is_empty() {
            file.tokens = TokensStatus {
                checked: false,
                skipped: Some("no variables".to_owned()),
                check: None,
            };
        } else {
            return Err(Error::Decline("check tokens drift".into()));
        }
    }

    if config.responsive_enabled {
        let mut frame_count = 0usize;
        for page in doc.pages() {
            let Some(children) = page.child_ids.value() else {
                continue;
            };
            for child_id in children {
                let Some(child) = doc.graph().node(child_id) else {
                    continue;
                };
                if child.internal_only.value().copied().unwrap_or(false) {
                    continue;
                }
                let kind = crate::doc::kind(child);
                if kind == "SECTION" {
                    if let Some(inner_ids) = child.child_ids.value() {
                        for inner_id in inner_ids {
                            if let Some(inner) = doc.graph().node(inner_id)
                                && is_renderable_frame(inner)
                            {
                                frame_count += 1;
                            }
                        }
                    }
                } else if is_renderable_frame(child) {
                    frame_count += 1;
                }
            }
        }
        if frame_count > 0 {
            let skipped = frame_count.saturating_sub(config.max_frames);
            if skipped > 0 {
                out.err_line(&format!(
                    "⚠ {path}: {skipped} more frames were not rendered (responsive.maxFrames)"
                ));
            }
            return Err(Error::Decline("check responsive render".into()));
        }
    }

    Ok(file)
}

fn is_renderable_frame(node: &scene_graph::types::SceneNode) -> bool {
    let kind = crate::doc::kind(node);
    matches!(kind.as_str(), "FRAME" | "COMPONENT")
        && node.visible.value().copied().unwrap_or(true)
        && !node.internal_only.value().copied().unwrap_or(false)
}

fn exit_code_of(files: &[FileCheck], level: FailLevel) -> u8 {
    if files.iter().any(|file| file.status == "error") {
        return 2;
    }
    let found = files.iter().any(|file| {
        if let Some(memory) = &file.design_memory
            && memory
                .violations
                .iter()
                .any(|v| v.is_new && level.fails(&v.severity))
        {
            return true;
        }
        if level != FailLevel::Never
            && let Some(check) = &file.tokens.check
            && !check.in_sync
        {
            return true;
        }
        file.responsive.iter().any(|frame| {
            frame
                .renders
                .iter()
                .any(|r| r.warnings.iter().any(|w| level.fails(&w.severity)))
        })
    });
    if found { 1 } else { 0 }
}

fn totals_of(files: &[FileCheck]) -> CheckTotals {
    let mut errors = 0usize;
    let mut warnings = 0usize;
    let mut new_violations = 0usize;
    let mut drift = 0usize;
    let mut checked = 0usize;
    for file in files {
        if file.status == "checked" {
            checked += 1;
        }
        if let Some(memory) = &file.design_memory {
            new_violations += memory.new_count;
            for v in &memory.violations {
                if !v.is_new {
                    continue;
                }
                if v.severity == "error" {
                    errors += 1;
                }
                if v.severity == "warning" {
                    warnings += 1;
                }
            }
        }
        if let Some(check) = &file.tokens.check {
            drift += check.drift.len();
        }
        for frame in &file.responsive {
            for render in &frame.renders {
                for w in &render.warnings {
                    if w.severity == "error" {
                        errors += 1;
                    }
                    if w.severity == "warning" {
                        warnings += 1;
                    }
                }
            }
        }
    }
    CheckTotals {
        files: files.len(),
        checked,
        errors,
        warnings,
        new_violations,
        drift,
    }
}

fn report_json(run: &CheckRun) -> Value {
    let files: Vec<Value> = run
        .report
        .files
        .iter()
        .map(|file| {
            let design_memory = match &file.design_memory {
                None => Value::Null,
                Some(m) => json!({
                    "missing": m.missing,
                    "violations": m.violations.iter().map(|v| json!({
                        "group": v.group,
                        "severity": v.severity,
                        "nodeId": v.node_id,
                        "nodeName": v.node_name,
                        "nodePath": v.node_path,
                        "value": v.value,
                        "nearest": v.nearest,
                        "nearestName": v.nearest_name,
                        "new": v.is_new,
                    })).collect::<Vec<_>>(),
                    "newCount": m.new_count,
                    "preexistingCount": m.preexisting_count,
                }),
            };
            let tokens_check = match &file.tokens.check {
                None => Value::Null,
                Some(c) => json!({
                    "inSync": c.in_sync,
                    "drift": c.drift.iter().map(|d| d.raw.clone()).collect::<Vec<_>>(),
                    "issues": c.issues,
                }),
            };
            let responsive: Vec<Value> = file
                .responsive
                .iter()
                .map(|frame| {
                    let renders: Vec<Value> = frame
                        .renders
                        .iter()
                        .map(|r| {
                            json!({
                                "width": r.width,
                                "height": r.height,
                                "warnings": r.warnings.iter().map(|w| json!({
                                    "kind": w.kind,
                                    "severity": w.severity,
                                    "nodeId": w.node_id,
                                    "nodeName": w.node_name,
                                    "message": w.message,
                                })).collect::<Vec<_>>(),
                                "droppedWarnings": r.dropped_warnings,
                                "file": r.file,
                            })
                        })
                        .collect();
                    let mut map = serde_json::Map::new();
                    map.insert("frameId".into(), json!(frame.frame_id));
                    map.insert("frameName".into(), json!(frame.frame_name));
                    map.insert("page".into(), json!(frame.page));
                    map.insert("renders".into(), Value::Array(renders));
                    if let Some(err) = &frame.error {
                        map.insert("error".into(), json!(err));
                    }
                    Value::Object(map)
                })
                .collect();
            json!({
                "path": file.path,
                "status": file.status,
                "error": file.error,
                "designMemory": design_memory,
                "tokens": {
                    "checked": file.tokens.checked,
                    "skipped": file.tokens.skipped,
                    "check": tokens_check,
                },
                "responsive": responsive,
                "skippedFrames": file.skipped_frames,
            })
        })
        .collect();
    json!({
        "version": 1,
        "exitCode": run.report.exit_code,
        "files": files,
        "totals": {
            "files": run.report.totals.files,
            "checked": run.report.totals.checked,
            "errors": run.report.totals.errors,
            "warnings": run.report.totals.warnings,
            "newViolations": run.report.totals.new_violations,
            "drift": run.report.totals.drift,
        }
    })
}

fn count(value: usize, noun: &str) -> String {
    if value == 1 {
        format!("{value} {noun}")
    } else {
        format!("{value} {noun}s")
    }
}

fn verdict(exit_code: u8) -> &'static str {
    match exit_code {
        2 => "could not finish",
        0 => "no blocking findings",
        _ => "findings",
    }
}

fn memory_cell(file: &FileCheck) -> String {
    let Some(memory) = &file.design_memory else {
        return "off".to_owned();
    };
    if memory.missing {
        return "no memory in this file".to_owned();
    }
    if memory.violations.is_empty() {
        return "clean".to_owned();
    }
    format!(
        "{}, {} older",
        count(memory.new_count, "new finding"),
        memory.preexisting_count
    )
}

fn tokens_cell(file: &FileCheck) -> String {
    if let Some(skipped) = &file.tokens.skipped {
        return skipped.clone();
    }
    let Some(check) = &file.tokens.check else {
        return "off".to_owned();
    };
    if check.in_sync {
        "in sync".to_owned()
    } else {
        count(check.drift.len(), "drifted token")
    }
}

fn responsive_cell(file: &FileCheck) -> String {
    let warnings: usize = file
        .responsive
        .iter()
        .map(|f| f.renders.iter().map(|r| r.warnings.len()).sum::<usize>())
        .sum();
    if file.responsive.iter().any(|f| f.error.is_some()) {
        return "could not render".to_owned();
    }
    if file.responsive.is_empty() {
        return "no frames".to_owned();
    }
    let skipped = if file.skipped_frames > 0 {
        format!(", {} not rendered", file.skipped_frames)
    } else {
        String::new()
    };
    format!(
        "{}, {}{}",
        count(file.responsive.len(), "frame"),
        count(warnings, "warning"),
        skipped
    )
}

fn escape_cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn join_url(base: &str, path: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn drift_line(d: &TokenDriftItem) -> String {
    let where_str = match &d.mode {
        Some(mode) if !mode.is_empty() => format!("{} / {} ({mode})", d.collection, d.variable),
        _ => format!("{} / {}", d.collection, d.variable),
    };
    let mut values = Vec::new();
    if let Some(code) = &d.code {
        values.push(format!("code {code}"));
    }
    if let Some(canvas) = &d.canvas {
        values.push(format!("canvas {canvas}"));
    }
    if values.is_empty() {
        format!("{where_str}: {}", d.kind)
    } else {
        format!("{where_str}: {}, {}", d.kind, values.join(", "))
    }
}

fn hidden_findings(files: &[FileCheck], per_file: usize) -> usize {
    let mut hidden = 0usize;
    for file in files {
        if let Some(memory) = &file.design_memory {
            hidden += memory.violations.len().saturating_sub(per_file);
        }
        if let Some(check) = &file.tokens.check {
            hidden += check.drift.len().saturating_sub(per_file);
        }
        for frame in &file.responsive {
            for render in &frame.renders {
                hidden += render.warnings.len().saturating_sub(per_file);
            }
        }
    }
    hidden
}

fn file_section(file: &FileCheck, image_base: Option<&str>, per_file: usize) -> Vec<String> {
    let mut body = Vec::new();
    if let Some(err) = &file.error {
        body.push(format!("**Error:** {err}"));
        body.push(String::new());
    }
    if let Some(memory) = &file.design_memory
        && !memory.missing
        && !memory.violations.is_empty()
    {
        body.push("**Design memory**".to_owned());
        body.push(String::new());
        for v in memory.violations.iter().take(per_file) {
            let where_str = v.node_path.join(" / ");
            let nearest = if v.nearest.is_null() {
                String::new()
            } else if let Some(name) = &v.nearest_name {
                format!(" — nearest allowed {name}")
            } else {
                format!(" — nearest allowed {}", v.nearest)
            };
            let older = if v.is_new { "" } else { " (older)" };
            let val_text = match &v.value {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            body.push(format!(
                "- {} · {} · {} · `{}`{}{}",
                v.severity, v.group, where_str, val_text, nearest, older
            ));
        }
        let rest = memory.violations.len().saturating_sub(per_file);
        if rest > 0 {
            body.push(format!(
                "- … {} in `report.json`",
                count(rest, "more finding")
            ));
        }
        body.push(String::new());
    }
    if let Some(check) = &file.tokens.check
        && !check.in_sync
    {
        body.push("**Token drift**".to_owned());
        body.push(String::new());
        for d in check.drift.iter().take(per_file) {
            body.push(format!("- {}", drift_line(d)));
        }
        let rest = check.drift.len().saturating_sub(per_file);
        if rest > 0 {
            body.push(format!(
                "- … {} in `report.json`",
                count(rest, "more token")
            ));
        }
        body.push(String::new());
    }
    for frame in &file.responsive {
        if let Some(err) = &frame.error {
            body.push(format!("**{} / {}** — {err}", frame.page, frame.frame_name));
            body.push(String::new());
            continue;
        }
        let warnings: usize = frame.renders.iter().map(|r| r.warnings.len()).sum();
        let widths: Vec<String> = frame
            .renders
            .iter()
            .map(|r| crate::jsjson::number(r.width))
            .collect();
        body.push(format!(
            "**{} / {}** — {} px, {}",
            frame.page,
            frame.frame_name,
            widths.join(" / "),
            count(warnings, "warning")
        ));
        body.push(String::new());
        if let Some(base) = image_base {
            for r in &frame.renders {
                body.push(format!(
                    "![{}px]({})",
                    crate::jsjson::number(r.width),
                    join_url(base, &r.file)
                ));
            }
            body.push(String::new());
        }
        for r in &frame.renders {
            for w in r.warnings.iter().take(per_file) {
                body.push(format!(
                    "- {}px · {} · {}",
                    crate::jsjson::number(r.width),
                    w.severity,
                    w.message
                ));
            }
        }
        let hidden: usize = frame
            .renders
            .iter()
            .map(|r| r.warnings.len().saturating_sub(per_file))
            .sum();
        if hidden > 0 {
            body.push(format!(
                "- … {} in `report.json`",
                count(hidden, "more warning")
            ));
        }
        if warnings > 0 || hidden > 0 {
            body.push(String::new());
        }
    }
    if body.is_empty() {
        return Vec::new();
    }
    let mut section = vec![
        String::new(),
        format!("<details><summary>{}</summary>", file.path),
        String::new(),
    ];
    section.extend(body);
    section.push("</details>".to_owned());
    section
}

fn render_comment(
    run: &CheckRun,
    image_base: Option<&str>,
    findings_per_file: usize,
    file_limit: usize,
) -> String {
    let totals = &run.report.totals;
    let files = &run.report.files;
    let shown_len = files.len().min(file_limit);
    let shown = &files[..shown_len];
    let dropped = files.len() - shown_len;
    let hidden = hidden_findings(shown, findings_per_file);

    let mut lines = vec![COMMENT_MARKER.to_owned(), String::new()];
    lines.push(format!(
        "## Pairdraw design check — {}, {}, {}",
        verdict(run.report.exit_code),
        count(totals.errors, "error"),
        count(totals.warnings, "warning")
    ));
    lines.push(String::new());
    lines.push(format!(
        "{} checked: {} read, {} skipped.",
        count(totals.files, "file"),
        totals.checked,
        totals.files - totals.checked
    ));
    if !files.is_empty() {
        lines.push(String::new());
        lines.push("| File | Design memory | Tokens | Responsive |".to_owned());
        lines.push("| --- | --- | --- | --- |".to_owned());
        for file in shown {
            lines.push(format!(
                "| {} | {} | {} | {} |",
                escape_cell(&file.path),
                memory_cell(file),
                tokens_cell(file),
                responsive_cell(file)
            ));
        }
        if dropped > 0 {
            lines.push(String::new());
            let rest = if dropped == 1 {
                "1 more file is".to_owned()
            } else {
                format!("{dropped} more files are")
            };
            lines.push(format!("… {rest} in `report.json`."));
        }
    }
    for file in shown {
        lines.extend(file_section(file, image_base, findings_per_file));
    }
    if dropped > 0 || hidden > 0 {
        lines.push(String::new());
        lines.push(
            "Truncated to fit GitHub’s 65,536-byte comment limit; `report.json` holds every finding."
                .to_owned(),
        );
    }
    if run.report.exit_code == 2 {
        lines.push(String::new());
        lines.push("The check could not finish, so this run is not a pass.".to_owned());
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

fn report_markdown(run: &CheckRun, image_base: Option<&str>) -> String {
    let budget = MAX_COMMENT_BYTES - COMMENT_SUFFIX_RESERVE_BYTES;
    let mut markdown = render_comment(run, image_base, MAX_FINDINGS_PER_FILE, usize::MAX);
    if markdown.len() <= budget {
        return markdown;
    }
    for &per_file in FINDING_LIMITS {
        for &file_limit in FILE_LIMITS {
            markdown = render_comment(run, image_base, per_file, file_limit);
            if markdown.len() <= budget {
                return markdown;
            }
        }
    }
    markdown
}

fn write_report(out_dir: &str, run: &CheckRun, image_base: Option<&str>) -> Result<(), Error> {
    let out_path = Path::new(out_dir);
    for (rel, bytes) in &run.renders {
        let target = out_path.join(rel);
        if let Some(parent) = target.parent() {
            fsx::mkdir_recursive(parent).map_err(fs_err)?;
        }
        fsx::write(&target, bytes).map_err(fs_err)?;
    }
    fsx::mkdir_recursive(out_path).map_err(fs_err)?;
    let mut json_text = crate::jsjson::pretty(&report_json(run));
    json_text.push('\n');
    fsx::write(&out_path.join("report.json"), json_text.as_bytes()).map_err(fs_err)?;
    let md = report_markdown(run, image_base);
    fsx::write(&out_path.join("report.md"), md.as_bytes()).map_err(fs_err)?;
    Ok(())
}

fn fs_err(error: FsError) -> Error {
    match error {
        FsError::Known(message) => Error::Plain(message),
        FsError::Unknown(reason) => Error::Decline(reason),
    }
}

pub fn run(ctx: &Ctx, out: &mut Out) -> R {
    let mut files: Vec<String> = ctx.rest.clone();
    if files.is_empty()
        && let Some(file) = ctx.some("file")
    {
        files.push(file);
    }
    for path in &files {
        if !is_design_file(path) {
            return Ok(Outcome::Fail(
                format!("{path} is not a design file: check reads .fig and .pen documents."),
                2,
            ));
        }
    }
    let config_path = ctx
        .some("config")
        .unwrap_or_else(|| DEFAULT_CHECK_CONFIG_PATH.to_owned());
    let mut config = match read_check_config(&config_path) {
        Ok(cfg) => cfg,
        Err(message) => return Ok(Outcome::Fail(message, 2)),
    };
    if let Some(level_str) = ctx.some("fail-on") {
        match FailLevel::parse(&level_str) {
            Ok(level) => config.fail_on = level,
            Err(message) => return Ok(Outcome::Fail(message, 2)),
        }
    }
    let out_dir = ctx
        .some("out")
        .unwrap_or_else(|| DEFAULT_REPORT_DIR.to_owned());
    let image_base = ctx.some("image-base");

    let mut checked_files = Vec::with_capacity(files.len());
    for path in &files {
        checked_files.push(check_file(path, &config, out)?);
    }
    let exit_code = exit_code_of(&checked_files, config.fail_on);
    let totals = totals_of(&checked_files);
    let check_run = CheckRun {
        report: CheckReport {
            exit_code,
            files: checked_files,
            totals,
        },
        renders: HashMap::new(),
    };
    if let Err(error) = write_report(&out_dir, &check_run, image_base.as_deref()) {
        return match error {
            Error::Plain(message) => Ok(Outcome::Fail(message, 2)),
            other => Err(other),
        };
    }

    let totals = &check_run.report.totals;
    let summary = format!(
        "{} of {} files checked: {} errors, {} warnings, {} new design-memory findings, {} drifted tokens",
        totals.checked,
        totals.files,
        totals.errors,
        totals.warnings,
        totals.new_violations,
        totals.drift
    );
    let badge = if exit_code == 0 {
        format!("✓ {summary}")
    } else {
        format!("✗ {summary}")
    };
    if ctx.flag("json") {
        out.json(&report_json(&check_run));
        out.err_line(&badge);
    } else {
        out.line(&badge);
    }
    out.err_line(&format!("Report written to {out_dir}"));
    Ok(Outcome::Exit(exit_code))
}
