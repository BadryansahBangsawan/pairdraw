//! `packages/cli/src/commands/check.ts` and `packages/cli/src/check/{config,plan,run,report}.ts`:
//! CI design check command, configuration parsing, per-file checks, JSON/Markdown report writing.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use serde_json::{Value, json};

use crate::citty::{Ctx, Error};
use crate::doc::Doc;
use crate::fsx::{self, FsError};
use crate::session::{Session, decode_base64};
use crate::token_files::TokenCheck;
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
    /// `widths`, `max_warnings`, `scale` and `maxEdge` of `check_responsive`.
    responsive: serde_json::Map<String, Value>,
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
            responsive: [
                ("widths", json!([375, 768, 1280])),
                ("max_warnings", json!(20)),
                ("scale", json!(1)),
                ("maxEdge", json!(1280)),
            ]
            .map(|(name, value)| (name.to_owned(), value))
            .into_iter()
            .collect(),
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

struct TokensStatus {
    checked: bool,
    skipped: Option<String>,
    check: Option<TokenCheck>,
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

/// `configSchema` (`check/config.ts`).
fn config_schema() -> valibot::Schema {
    use valibot::{array, boolean, integer, max_length, max_value, min_length, min_value};
    use valibot::{non_empty, number, optional, picklist_str, pipe, strict_object, string, trim};
    let switch = || optional(boolean());
    let whole = |least: f64, most: f64| {
        let limits = [integer(), min_value(least), max_value(most)];
        pipe(number(), limits.map(Into::into))
    };
    let widths = [min_length(1.0), max_length(12.0)].map(Into::into);
    let scale = [min_value(0.1), max_value(4.0)].map(Into::into);
    let source = [trim(), non_empty()].map(Into::into);
    let config = strict_object([
        (
            "checks",
            optional(strict_object([
                ("responsive", switch()),
                ("designMemory", switch()),
                ("tokens", switch()),
            ])),
        ),
        (
            "responsive",
            optional(strict_object([
                ("widths", optional(pipe(array(whole(1.0, 4096.0)), widths))),
                ("maxFrames", optional(whole(1.0, 50.0))),
                ("maxWarnings", optional(whole(0.0, 200.0))),
                ("scale", optional(pipe(number(), scale))),
                ("maxEdge", optional(whole(64.0, 4096.0))),
            ])),
        ),
        (
            "tokens",
            optional(strict_object([(
                "source",
                optional(pipe(string(), source)),
            )])),
        ),
        (
            "failOn",
            optional(picklist_str(["error", "warning", "never"])),
        ),
    ]);
    pipe(string(), [valibot::parse_json().into(), config.into()])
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
    let parsed = valibot::safe_parse(&config_schema(), js_value::JsValue::string(&text));
    if !parsed.success {
        let issues = parsed.issues.unwrap_or_default();
        let why = design_jsx::schema::summarize(&issues);
        return Err(format!("{path} is not a valid check configuration: {why}"));
    }
    let config: Value = crate::jsjson::parse(&String::from_utf16_lossy(&js_json::stringify(
        &js_value::to_json(&parsed.output),
    )))?;
    let mut cfg = CheckConfig::default();
    let flag = |name: &str| config["checks"][name].as_bool().unwrap_or(true);
    cfg.responsive_enabled = flag("responsive");
    cfg.design_memory_enabled = flag("designMemory");
    cfg.tokens_enabled = flag("tokens");
    let responsive = &config["responsive"];
    for (name, argument) in [
        ("widths", "widths"),
        ("maxWarnings", "max_warnings"),
        ("scale", "scale"),
        ("maxEdge", "maxEdge"),
    ] {
        if !responsive[name].is_null() {
            let value = responsive[name].clone();
            cfg.responsive.insert(argument.to_owned(), value);
        }
    }
    if let Some(frames) = responsive["maxFrames"].as_f64() {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "1 to 50"
        )]
        let frames = frames as usize;
        cfg.max_frames = frames;
    }
    let source = config["tokens"]["source"].as_str();
    cfg.tokens_source = source.map(ToOwned::to_owned);
    if let Some(level) = config["failOn"].as_str() {
        cfg.fail_on = FailLevel::parse(level)?;
    }
    Ok(cfg)
}

/// The design memory rules with their groups (`DESIGN_MEMORY_RULE_IDS`).
const MEMORY_RULES: [(&str, &str); 5] = [
    ("design-memory-colors", "colors"),
    ("design-memory-fonts", "fonts"),
    ("design-memory-font-sizes", "fontSizes"),
    ("design-memory-spacing", "spacing"),
    ("design-memory-radius", "radius"),
];

/// What the lint finds against the design memory, each with its group.
fn memory_messages(graph: &Graph) -> Result<Vec<(&'static str, Value)>, Error> {
    let options = core_editor::e7::LintOptions::default();
    let found = core_editor::e7::lint(graph, &options)
        .and_then(|found| crate::jsjson::parse(&found))
        .map_err(Error::Plain)?;
    let messages = crate::rpc::items(&found["messages"]).iter();
    Ok(messages
        .filter_map(|message| {
            let rule = message["ruleId"].as_str()?;
            let (_, group) = MEMORY_RULES.iter().find(|(id, _)| *id == rule)?;
            Some((*group, message.clone()))
        })
        .collect())
}

/// `findingKey`: the layer, the group and the value a finding is about.
type FindingKey = (String, &'static str, String);

fn finding_key(group: &'static str, message: &Value) -> FindingKey {
    let id = message["nodeId"].as_str().unwrap_or_default().to_owned();
    let value = &message["data"]["value"];
    let value = value.as_f64().map_or_else(
        || value.as_str().unwrap_or_default().to_owned(),
        crate::jsjson::number,
    );
    (id, group, value)
}

/// `baseFindings`: what the base revision's copy of the file already had, or `None` when there is
/// no copy to read.
fn base_findings(path: &str, base: Option<&str>) -> Result<Option<HashSet<FindingKey>>, Error> {
    let Some(base) = base else {
        return Ok(None);
    };
    let Ok(mut doc) = crate::cmds::open_document(&format!("{base}/{path}")) else {
        return Ok(None);
    };
    if doc.load_all().is_err() {
        return Ok(None);
    }
    if doc.graph().read_design_memory().is_none() {
        return Ok(Some(HashSet::new()));
    }
    let messages = memory_messages(doc.graph())?;
    let keys = messages
        .iter()
        .map(|(group, message)| finding_key(group, message));
    Ok(Some(keys.collect()))
}

/// `nodePath`: the layer's name under its ancestors'.
fn node_path(graph: &Graph, id: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut node = graph.node(&JsString::from(id));
    while let Some(found) = node {
        names.push(crate::doc::name(found));
        let parent = found.parent_id.value().and_then(Option::as_ref);
        node = parent.and_then(|parent| graph.node(parent));
    }
    names.reverse();
    names
}

fn memory_findings(
    graph: &Graph,
    base: Option<&HashSet<FindingKey>>,
) -> Result<MemoryCheck, Error> {
    let missing = graph.read_design_memory().is_none();
    let messages = if missing {
        Vec::new()
    } else {
        memory_messages(graph)?
    };
    let violations: Vec<MemoryViolation> = messages
        .iter()
        .map(|(group, message)| {
            let text = |name: &str| message[name].as_str().unwrap_or_default().to_owned();
            let data = &message["data"];
            MemoryViolation {
                group: (*group).to_owned(),
                severity: text("severity"),
                node_id: text("nodeId"),
                node_name: text("nodeName"),
                node_path: node_path(graph, &text("nodeId")),
                value: data.get("value").cloned().unwrap_or_else(|| json!("")),
                nearest: data["nearest"].clone(),
                nearest_name: data["nearestName"].as_str().map(ToOwned::to_owned),
                is_new: base.is_none_or(|base| !base.contains(&finding_key(group, message))),
            }
        })
        .collect();
    let new_count = violations.iter().filter(|found| found.is_new).count();
    Ok(MemoryCheck {
        missing,
        preexisting_count: violations.len() - new_count,
        new_count,
        violations,
    })
}

/// `slug`: lower-case words with single dashes, never empty.
fn slug(text: &str) -> String {
    let mut slug = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() { "unnamed" } else { slug }.to_owned()
}

/// `stem`, with a count from its second use on.
fn unique(used: &mut HashMap<String, usize>, stem: String) -> String {
    let count = used.entry(stem.clone()).or_default();
    *count += 1;
    if *count == 1 {
        stem
    } else {
        format!("{stem}-{count}")
    }
}

/// `framesToCheck`: the frames and components of each page and directly inside its sections.
fn frames_to_check(doc: &Doc) -> Vec<JsString> {
    let graph = doc.graph();
    let mut frames = Vec::new();
    for page in doc.pages() {
        for id in crate::doc::children(page) {
            let Some(child) = graph.node(id) else {
                continue;
            };
            if child.internal_only.value().copied().unwrap_or(false) {
                continue;
            }
            let inside = if crate::doc::kind(child) == "SECTION" {
                crate::doc::children(child)
            } else {
                std::slice::from_ref(id)
            };
            let frame = |id: &&JsString| graph.node(id).is_some_and(is_renderable_frame);
            frames.extend(inside.iter().filter(frame).cloned());
        }
    }
    frames
}

/// `renderFrame`: lays the frame out at every width and keeps each picture for the report.
fn render_frame(
    session: &mut Session,
    id: &JsString,
    folder: &str,
    used: &mut HashMap<String, usize>,
    config: &CheckConfig,
    renders: &mut HashMap<String, Vec<u8>>,
) -> Result<FrameCheck, Error> {
    let frame_id = crate::doc::text(id);
    let names = session.graph().and_then(|graph| {
        let frame = graph.node(id)?;
        let page = frame.parent_id.value()?.as_ref()?;
        Some((crate::doc::name(frame), crate::doc::name(graph.node(page)?)))
    });
    let (frame_name, page) = names.unwrap_or_else(|| (frame_id.clone(), "Page 1".to_owned()));
    let mut args = config.responsive.clone();
    args.insert("id".to_owned(), frame_id.clone().into());
    let result = session.call("check_responsive", args, false)?;
    let mut frame = FrameCheck {
        frame_id,
        frame_name,
        page,
        renders: Vec::new(),
        error: None,
    };
    let Some(widths) = result["widths"].as_array() else {
        frame.error = Some("check_responsive did not answer the render contract".to_owned());
        return Ok(frame);
    };
    let base = format!("{}__{}", slug(&frame.page), slug(&frame.frame_name));
    for entry in widths {
        let width = entry["width"].as_f64().unwrap_or(0.0);
        let name = unique(used, format!("{base}__{}", crate::jsjson::number(width)));
        let file = format!("{folder}/{name}.png");
        let png = entry["base64"].as_str().and_then(decode_base64);
        renders.insert(file.clone(), png.unwrap_or_default());
        let warnings = crate::rpc::items(&entry["warnings"]).iter();
        let warnings = warnings.map(|warning| {
            let text = |name: &str| warning[name].as_str().unwrap_or_default().to_owned();
            ResponsiveWarning {
                kind: text("kind"),
                severity: match warning["severity"].as_str() {
                    // The overlap levels are warnings here: something to fix.
                    Some(kept @ ("error" | "info")) => kept.to_owned(),
                    _ => "warning".to_owned(),
                },
                node_id: text("node_id"),
                node_name: text("node_name"),
                message: text("message"),
            }
        });
        let dropped = entry["dropped_warnings"].as_u64().unwrap_or(0);
        frame.renders.push(FrameRender {
            width,
            height: entry["height"].as_f64().unwrap_or(0.0),
            warnings: warnings.collect(),
            dropped_warnings: usize::try_from(dropped).unwrap_or(usize::MAX),
            file,
        });
    }
    Ok(frame)
}

/// What a run gathers over its files.
#[derive(Default)]
struct Gathered {
    renders: HashMap<String, Vec<u8>>,
    /// How often each render folder's name was used.
    folders: HashMap<String, usize>,
}

fn check_file(
    path: &str,
    config: &CheckConfig,
    base: Option<&str>,
    gathered: &mut Gathered,
    out: &mut Out,
) -> Result<FileCheck, Error> {
    let base = base_findings(path, base)?;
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
        file.design_memory = Some(memory_findings(doc.graph(), base.as_ref())?);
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
            let source = config.tokens_source.as_deref().unwrap_or_default();
            file.tokens = TokensStatus {
                checked: true,
                skipped: None,
                check: Some(crate::token_files::drift(&doc, path, source)?),
            };
        }
    }

    if config.responsive_enabled {
        let mut frames = frames_to_check(&doc);
        file.skipped_frames = frames.len().saturating_sub(config.max_frames);
        if file.skipped_frames > 0 {
            out.err_line(&format!(
                "⚠ {path}: {} more frames were not rendered (responsive.maxFrames)",
                file.skipped_frames
            ));
        }
        frames.truncate(config.max_frames);
        let name = Path::new(path).file_name().unwrap_or_default();
        let folder = slug(&name.to_string_lossy());
        let folder = format!("renders/{}", unique(&mut gathered.folders, folder));
        let mut used = HashMap::new();
        let mut session = if frames.is_empty() {
            None
        } else {
            Some(Session::of_file(doc)?)
        };
        if let Some(session) = &mut session {
            for frame in &frames {
                let renders = &mut gathered.renders;
                let frame = render_frame(session, frame, &folder, &mut used, config, renders)?;
                file.responsive.push(frame);
            }
        }
    }
    if file.responsive.iter().any(|frame| frame.error.is_some()) {
        file.status = "error";
        file.error = Some("A frame could not be rendered".to_owned());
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
            && !check.drift.is_empty()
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
                    "inSync": c.drift.is_empty(),
                    "drift": c.drift,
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
    if check.drift.is_empty() {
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
        && !check.drift.is_empty()
    {
        body.push("**Token drift**".to_owned());
        body.push(String::new());
        for line in check.drift_lines.iter().take(per_file) {
            body.push(format!("- {line}"));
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

    let base = ctx.some("base");
    let mut gathered = Gathered::default();
    let mut checked_files = Vec::with_capacity(files.len());
    for path in &files {
        let file = check_file(path, &config, base.as_deref(), &mut gathered, out)?;
        checked_files.push(file);
    }
    let exit_code = exit_code_of(&checked_files, config.fail_on);
    let totals = totals_of(&checked_files);
    let check_run = CheckRun {
        report: CheckReport {
            exit_code,
            files: checked_files,
            totals,
        },
        renders: gathered.renders,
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
