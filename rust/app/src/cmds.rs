//! The commands: each runs the original's checks in the original's order and prints what it
//! prints. A step that needs an engine piece not wired yet returns `Decline`, before anything is
//! printed, and the front door runs the original instead.

use std::path::Path;

use crate::analyze;
use crate::citty::{Ctx, Error};
use crate::doc::{self, Doc};
use crate::fsx::{self, FsError};
use crate::rpc;
use crate::spec;
use crate::{Out, Outcome};
use scene_graph::types::JsString;
use serde_json::Value;

type R = Result<Outcome, Error>;

fn plain(message: impl Into<String>) -> Error {
    Error::Plain(message.into())
}

fn decline(reason: impl Into<String>) -> R {
    Ok(Outcome::Decline(reason.into()))
}

/// `Number(value)` for the strings a flag holds.
pub fn js_number(value: &str) -> f64 {
    let trimmed = value.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if trimmed.is_empty() {
        return 0.0;
    }
    let radix = |digits: &str, base: u32| {
        if digits.is_empty() {
            f64::NAN
        } else {
            u64::from_str_radix(digits, base).map_or(f64::NAN, |n| n as f64)
        }
    };
    let lower = trimmed.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix("0x") {
        return radix(hex, 16);
    }
    if let Some(oct) = lower.strip_prefix("0o") {
        return radix(oct, 8);
    }
    if let Some(bin) = lower.strip_prefix("0b") {
        return radix(bin, 2);
    }
    match trimmed {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let valid = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
    if !valid || lower.contains("inf") || lower.contains("nan") {
        return f64::NAN;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

/// `String(number)` for the numbers these messages print.
fn js_number_string(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e21 {
        format!("{n:.0}")
    } else {
        format!("{n}")
    }
}

/// `integerOptionError`.
fn integer_option_error(flag: &str, value: &str, min: f64) -> Option<String> {
    let number = js_number(value);
    if number.is_finite() && number.fract() == 0.0 && number >= min {
        return None;
    }
    let kind = if min == 0.0 {
        "a non-negative integer"
    } else {
        "a positive integer"
    };
    Some(format!("--{flag} must be {kind}, got \"{value}\""))
}

/// `numberInRange`.
fn number_in_range(flag: &str, value: f64, min: f64, max: f64) -> Result<f64, Error> {
    if !value.is_finite() || value < min || value > max {
        return Err(plain(format!(
            "--{flag} must be between {} and {}",
            js_number_string(min),
            js_number_string(max)
        )));
    }
    Ok(value)
}

enum Page {
    Name(String),
    Id(String),
}

/// `requestedPage`: `--page` and `--page-id` together is an error.
fn requested_page(ctx: &Ctx) -> Result<Option<Page>, Error> {
    let page = ctx.some("page");
    let id = ctx.some("page-id");
    if page.is_some() && id.is_some() {
        return Err(plain("--page and --page-id cannot be used together."));
    }
    Ok(id.map(Page::Id).or(page.map(Page::Name)))
}

/// `resolveDiscovery` with the app not running: the discovery folder `PAIRDRAW_MCP_DISCOVERY_PATH`
/// names is made first, and a missing file is the "is the app running" error. A discovery file
/// that exists means a running app, which only the original talks to yet.
fn app_rpc() -> R {
    let Some(path) = std::env::var("PAIRDRAW_MCP_DISCOVERY_PATH")
        .ok()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
    else {
        return decline("app RPC: platform discovery folder");
    };
    if let Some(dir) = Path::new(&path).parent() {
        match fsx::mkdir_recursive(dir) {
            Ok(()) => {}
            Err(FsError::Known(message)) => return Err(plain(message)),
            Err(FsError::Unknown(reason)) => return decline(reason),
        }
    }
    if Path::new(&path).exists() {
        return decline("app RPC: discovery file present");
    }
    Err(plain(
        "Could not read MCP discovery file.\nIs the app running? Start it with: bun run tauri dev",
    ))
}

/// `isAppMode`: no file, or an empty one.
fn file_arg(ctx: &Ctx) -> Option<String> {
    ctx.some("file")
}

fn reads(name: &str) -> bool {
    let lower = name.to_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, ext)| ext);
    matches!(
        ext,
        "fig" | "jam" | "pen" | "drawio" | "dio" | "mmd" | "mermaid" | "html" | "htm"
    ) || lower.ends_with(".drawio.png")
        || lower.ends_with(".drawio.svg")
}

/// `loadDocument` up to the reader: a missing file and a format no reader takes are errors; a
/// document the engine would read is declined until the reader is wired.
fn load_document(file: &str) -> R {
    match fsx::read(file) {
        Ok(_) => {}
        Err(FsError::Known(message)) => return Err(plain(message)),
        Err(FsError::Unknown(reason)) => return decline(reason),
    }
    let Some(name) = fsx::realpath(file) else {
        return decline("realpath");
    };
    if !reads(&name) {
        return Err(plain(format!("Unsupported document format: {name}")));
    }
    decline(NOT_WIRED)
}

/// The decline of [`load_document`], named after the command by [`run`].
const NOT_WIRED: &str = "engine: command not wired after its checks";

/// `loadDocument` on the Rust engine: `.fig` files open; other formats are declined.
fn open_document(file: &str) -> Result<Doc, Error> {
    let bytes = match fsx::read(file) {
        Ok(bytes) => bytes,
        Err(FsError::Known(message)) => return Err(plain(message)),
        Err(FsError::Unknown(reason)) => return Err(Error::Decline(reason)),
    };
    let Some(name) = fsx::realpath(file) else {
        return Err(Error::Decline("realpath".into()));
    };
    if !reads(&name) {
        return Err(plain(format!("Unsupported document format: {name}")));
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    match ext.as_deref() {
        Some("fig" | "jam") => {
            Doc::open_fig(&bytes).map_err(|e| Error::Decline(format!("fig read: {e}")))
        }
        Some("pen") => {
            let text = String::from_utf8_lossy(&bytes);
            match Doc::open_pen(&name, &text, file) {
                Ok(Ok(doc)) => {
                    READ_WARNINGS.with(|w| w.borrow_mut().extend(doc.read_warnings.clone()));
                    Ok(doc)
                }
                Ok(Err(why)) => Err(Error::Decline(why)),
                Err(e) => Err(Error::Decline(format!("pen read: {e}"))),
            }
        }
        _ => Err(Error::Decline(format!("engine: read {file}"))),
    }
}

/// An outcome that is not a decline, as an error to return early with.
fn into_error(outcome: R) -> Error {
    match outcome {
        Ok(Outcome::Decline(reason)) => Error::Decline(reason),
        Ok(_) => Error::Decline("unexpected outcome".into()),
        Err(error) => error,
    }
}

/// `requirePage`: the page `--page`/`--page-id` names, or the first page.
fn require_page(doc: &Doc, page: &Option<Page>) -> Result<Option<JsString>, Error> {
    let pages = doc.pages();
    let found = match page {
        None => pages.first(),
        Some(Page::Id(id)) => pages.iter().find(|p| doc::id(p) == *id),
        Some(Page::Name(n)) => pages.iter().find(|p| doc::name(p) == *n),
    };
    if let Some(found) = found {
        return Ok(found
            .id
            .value()
            .cloned()
            .or_else(|| Some(JsString::from(doc::id(found).as_str()))));
    }
    let label = match page {
        Some(Page::Id(id)) => id.clone(),
        Some(Page::Name(n)) => n.clone(),
        None => return Err(plain("Document has no pages.")),
    };
    let available: Vec<String> = pages
        .iter()
        .map(|p| match page {
            Some(Page::Id(_)) => format!("\"{}\"", doc::id(p)),
            _ => format!("\"{}\"", doc::name(p)),
        })
        .collect();
    let available = if available.is_empty() {
        "none".to_string()
    } else {
        available.join(", ")
    };
    Err(plain(format!(
        "Page \"{label}\" not found. Available pages: {available}."
    )))
}

/// `loadRPCData` up to `executeRPCCommand`: the document opened, the page checked, and the pages
/// loaded that `prepareDocumentForRPC` loads for `command`.
fn rpc_document(ctx: &Ctx, command: &str) -> Result<(Doc, rpc::PageArg), Error> {
    let page = requested_page(ctx)?;
    let Some(file) = file_arg(ctx) else {
        return Err(into_error(app_rpc()));
    };
    let mut doc = open_document(&file)?;
    let page_id = if page.is_some() {
        require_page(&doc, &page)?
    } else {
        None
    };
    let fail = |e: String| Error::Decline(format!("page load: {e}"));
    match command {
        "pages" | "variables" => {}
        "tree" | "analyze_overlaps" => {
            let target = match &page_id {
                Some(id) => Some(id.clone()),
                None => doc.pages().first().and_then(|p| p.id.value().cloned()),
            };
            if let Some(id) = target {
                doc.load_page(&id).map_err(fail)?;
            }
        }
        "find" | "query" if page_id.is_some() => {
            if let Some(id) = &page_id {
                doc.load_page(id).map_err(fail)?;
            }
        }
        _ => doc.load_all().map_err(fail)?,
    }
    if command == "pages" {
        doc.load_all().map_err(fail)?;
    }
    let arg = match page {
        None => rpc::PageArg::None,
        Some(Page::Id(id)) => rpc::PageArg::Id(id),
        Some(Page::Name(n)) => rpc::PageArg::Name(n),
    };
    Ok((doc, arg))
}

/// `loadRPCData`: the app, or a document file.
fn load_rpc_data(ctx: &Ctx) -> R {
    let page = requested_page(ctx)?;
    match file_arg(ctx) {
        None => {
            let _ = page;
            app_rpc()
        }
        Some(file) => load_document(&file),
    }
}

const OVERLAP_SCOPES: [&str; 5] = [
    "all",
    "same-parent",
    "cross-parent",
    "top-level",
    "inside-parent",
];
const OVERLAP_CATEGORIES: [&str; 3] = ["sibling-overlap", "parent-overflow", "overlay"];
const OVERLAP_SEVERITIES: [&str; 4] = ["critical", "major", "minor", "info"];

/// `collectValidationError(args)` of `commands/analyze/overlaps.ts`.
fn overlap_option_error(ctx: &Ctx, scope: &str, severity: &str, limit: &str) -> Option<String> {
    if !OVERLAP_SCOPES.contains(&scope.to_lowercase().as_str()) {
        return Some(format!(
            "Invalid scope \"{scope}\". Must be one of: {}",
            OVERLAP_SCOPES.join(", ")
        ));
    }
    if !OVERLAP_SEVERITIES.contains(&severity.to_lowercase().as_str()) {
        return Some(format!(
            "Invalid severity \"{severity}\". Must be one of: {}",
            OVERLAP_SEVERITIES.join(", ")
        ));
    }
    let value = js_number(limit);
    if !value.is_finite() || value.fract() != 0.0 || value <= 0.0 {
        return Some("--limit must be a positive integer".into());
    }
    if let Some(category) = ctx.some("category") {
        let values: Vec<String> = category
            .split(',')
            .map(|c| c.trim().to_lowercase())
            .filter(|c| !c.is_empty())
            .collect();
        let invalid: Vec<&String> = values
            .iter()
            .filter(|c| !OVERLAP_CATEGORIES.contains(&c.as_str()))
            .collect();
        let valid = values.len() - invalid.len();
        if !values.is_empty() && valid == 0 {
            return Some(format!(
                "Invalid categories: {}. Must be one or more of: {}",
                values.join(", "),
                OVERLAP_CATEGORIES.join(", ")
            ));
        }
        if !invalid.is_empty() {
            let list: Vec<&str> = invalid.iter().map(|c| c.as_str()).collect();
            return Some(format!(
                "Invalid categor{}: {}. Must be one or more of: {}",
                if invalid.len() == 1 { "y" } else { "ies" },
                list.join(", "),
                OVERLAP_CATEGORIES.join(", ")
            ));
        }
    }
    if let Some(min_area) = ctx.str("min-area") {
        let value = js_number(&min_area);
        if !value.is_finite() || value < 0.0 {
            return Some("--min-area must be a non-negative number".into());
        }
    }
    if let Some(min_ratio) = ctx.some("min-ratio") {
        let value = js_number(&min_ratio);
        if value.is_nan() || !(0.0..=1.0).contains(&value) {
            return Some("--min-ratio must be a number between 0.0 and 1.0".into());
        }
    }
    None
}

/// `pairdraw fonts <file>`: `resolveFontReadiness` over every page, offline (`commands/fonts.ts`).
fn fonts(ctx: &Ctx, out: &mut Out, file: &str) -> R {
    let mut doc = open_document(file)?;
    doc.load_all()
        .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    let graph = doc.graph();
    let mut roots: Vec<JsString> = doc
        .pages()
        .iter()
        .filter_map(|page| page.id.value().cloned())
        .collect();
    if roots.is_empty() {
        roots.push(graph.root_id().clone());
    }
    let data = core_font_readiness::font_readiness(graph, &roots)
        .map_err(|e| Error::Decline(format!("fonts: {e}")))?
        .json();
    let data: Value = serde_json::from_str(&data).map_err(|e| Error::Decline(e.to_string()))?;
    if ctx.flag("json") {
        out.json(&data);
        return Ok(Outcome::Exit(0));
    }
    let faces = data["faces"].as_array().cloned().unwrap_or_default();
    if faces.is_empty() {
        out.line("No fonts found.");
        return Ok(Outcome::Exit(0));
    }
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let items: Vec<(String, Vec<(String, String)>)> = faces
        .iter()
        .map(|face| {
            let mut details = vec![("status".to_string(), text(&face["status"]))];
            if !text(&face["source"]).is_empty() {
                details.push(("source".into(), text(&face["source"])));
            }
            if !text(&face["substituteFamily"]).is_empty() {
                details.push(("substitute".into(), text(&face["substituteFamily"])));
            }
            let nodes = face["nodeIds"].as_array().map_or(0, Vec::len);
            if nodes > 0 {
                details.push(("nodes".into(), nodes.to_string()));
            }
            let header = rpc::entity(&text(&face["family"]), &text(&face["style"]), "");
            (header, details)
        })
        .collect();
    let plural = if faces.len() == 1 { "" } else { "s" };
    out.line("");
    out.line(&format!("  {} font face{plural}", faces.len()));
    out.line("");
    out.line(&fmt_list(&items, true));
    out.line("");
    let faithful = data["faithful"].as_bool().unwrap_or(false);
    out.line(&format!(
        "Faithful: {}",
        if faithful { "yes" } else { "no" }
    ));
    out.line("");
    Ok(Outcome::Exit(0))
}

/// `pairdraw analyze overlaps <file>`: `buildRPCArgs`, then `analyze_overlaps` on the document.
fn analyze_overlaps(ctx: &Ctx, out: &mut Out) -> R {
    let scope = ctx.str("scope").unwrap_or_else(|| "all".into());
    let severity = ctx.str("severity").unwrap_or_else(|| "info".into());
    let limit = ctx.str("limit").unwrap_or_else(|| "100".into());
    let category = ctx.some("category").unwrap_or_default();
    if [&scope, &severity, &category]
        .iter()
        .any(|text| !text.is_ascii())
    {
        return decline("overlaps options outside ASCII (JS case mapping)");
    }
    if let Some(error) = overlap_option_error(ctx, &scope, &severity, &limit) {
        out.fail(&error);
        return Ok(Outcome::Exit(1));
    }
    if !ctx.flag("json") {
        return decline("analyze text output");
    }
    let (doc, page) = rpc_document(ctx, "analyze_overlaps")?;
    if let Some(gap) = &doc.layout_gap {
        return decline(gap.clone());
    }
    let js = |text: &str| JsString(text.encode_utf16().collect());
    let pick = |list: &[&str], raw: &str, fallback: &str| {
        let normalized = raw.trim().to_lowercase();
        js(list
            .iter()
            .find(|item| **item == normalized)
            .copied()
            .unwrap_or(fallback))
    };
    let mut args = core_overlaps_graph::OverlapArgs {
        scope: Some(pick(&OVERLAP_SCOPES, &scope, "all")),
        severity: Some(pick(&OVERLAP_SEVERITIES, &severity, "info")),
        limit: Some(js_number(&limit)),
        category: ctx.some("category").map(|c| js(&c)),
        min_area: ctx.some("min-area").map(|a| js_number(&a)),
        min_ratio: ctx.some("min-ratio").map(|r| js_number(&r)),
        include_hidden: ctx.flag("include-hidden").then_some(true),
        include_locked: ctx.flag("include-locked").then_some(true),
        include_absolute: ctx.flag("include-absolute").then_some(true),
        type_: ctx.some("type").map(|t| js(&t)),
        ..Default::default()
    };
    match page {
        rpc::PageArg::None => {}
        rpc::PageArg::Id(id) => args.page_id = Some(js(&id)),
        rpc::PageArg::Name(name) => args.page = Some(js(&name)),
    }
    let text = core_overlaps_graph::compute_overlaps(doc.graph(), &args)
        .map_err(|e| Error::Decline(format!("overlaps: {e}")))?
        .json();
    let value: Value = serde_json::from_str(&text).map_err(|e| Error::Decline(e.to_string()))?;
    out.json(&value);
    Ok(Outcome::Exit(0))
}

/// An `analyze` command with `--json`; its text output is declined.
fn analyze_json(ctx: &Ctx, out: &mut Out, run: impl FnOnce(&Doc) -> Result<Value, String>) -> R {
    let (doc, _) = rpc_document(ctx, "analyze")?;
    if !ctx.flag("json") {
        return decline("analyze text output");
    }
    out.json(&run(&doc).map_err(Error::Decline)?);
    Ok(Outcome::Exit(0))
}

thread_local! {
    /// What `printReadWarnings` printed for the documents the command read.
    static READ_WARNINGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Runs the command; the read warnings go to stderr ahead of what the command itself printed
/// there, as `loadDocument` prints them before the command goes on.
pub fn run(ctx: Ctx, out: &mut Out) -> R {
    let command = ctx.path.join(" ");
    let result = match dispatch(ctx, out) {
        Ok(Outcome::Decline(reason)) if reason == NOT_WIRED => Ok(Outcome::Decline(format!(
            "{command}: engine piece not wired"
        ))),
        other => other,
    };
    let warnings = READ_WARNINGS.with(|w| std::mem::take(&mut *w.borrow_mut()));
    if !warnings.is_empty() {
        let mut stderr = warnings.join("\n");
        stderr.push('\n');
        stderr.push_str(&out.stderr);
        out.stderr = stderr;
    }
    result
}

fn dispatch(ctx: Ctx, out: &mut Out) -> R {
    let path: Vec<&str> = ctx.path.clone();
    match path.as_slice() {
        ["formats"] => formats(&ctx, out),
        ["info"] => {
            let (doc, _) = rpc_document(&ctx, "info")?;
            rpc::info(&doc, ctx.flag("json"), out).map_err(Error::Decline)?;
            Ok(Outcome::Exit(0))
        }
        ["pages"] => {
            let (doc, _) = rpc_document(&ctx, "pages")?;
            rpc::pages(&doc, ctx.flag("json"), out).map_err(Error::Decline)?;
            Ok(Outcome::Exit(0))
        }
        ["variables"] => {
            let (doc, _) = rpc_document(&ctx, "variables")?;
            let args = rpc::VariablesArgs {
                collection: ctx.str("collection"),
                kind: ctx.str("type"),
            };
            rpc::variables(&doc, &args, ctx.flag("json"), out).map_err(Error::Decline)?;
            Ok(Outcome::Exit(0))
        }
        ["node"] => {
            let (doc, _) = rpc_document(&ctx, "node")?;
            let id = ctx.str("id").unwrap_or_default();
            if doc.graph().node(&JsString::from(id.as_str())).is_none() {
                return Err(plain(format!("Node \"{id}\" not found")));
            }
            decline("node details")
        }
        ["design-memory"] => {
            let (doc, _) = rpc_document(&ctx, "design-memory")?;
            if doc.graph().read_design_memory().is_some() {
                return decline("design memory report");
            }
            if ctx.flag("json") {
                out.json(&Value::Null);
            } else {
                out.line("  This document has no design memory.");
            }
            Ok(Outcome::Exit(0))
        }
        ["fonts"] => match file_arg(&ctx) {
            None => load_rpc_data(&ctx),
            Some(file) => fonts(&ctx, out, &file),
        },
        ["tree"] => {
            if let Some(depth) = ctx.some("depth")
                && let Some(error) = integer_option_error("depth", &depth, 0.0)
            {
                return Err(plain(error));
            }
            let (doc, page) = rpc_document(&ctx, "tree")?;
            let depth = ctx.some("depth").map(|d| js_number(&d));
            rpc::tree(&doc, &page, depth, ctx.flag("json"), out).map_err(Error::Decline)?;
            Ok(Outcome::Exit(0))
        }
        ["find"] => {
            let limit = ctx.str("limit").unwrap_or_else(|| "undefined".into());
            if let Some(error) = integer_option_error("limit", &limit, 1.0) {
                return Err(plain(error));
            }
            let (doc, page) = rpc_document(&ctx, "find")?;
            let args = rpc::FindArgs {
                name: ctx.str("name"),
                kind: ctx.str("type"),
                limit: js_number(&limit) as usize,
            };
            rpc::find(&doc, &page, &args, ctx.flag("json"), out).map_err(Error::Decline)?;
            Ok(Outcome::Exit(0))
        }
        ["query"] => {
            let limit = ctx.str("limit").unwrap_or_else(|| "undefined".into());
            if let Some(error) = integer_option_error("limit", &limit, 1.0) {
                return Err(plain(error));
            }
            let selector = ctx.str("selector").unwrap_or_default();
            let (mut doc, page) = rpc_document(&ctx, "query")?;
            let limit = js_number(&limit) as usize;
            match rpc::query(&mut doc, &page, &selector, limit, ctx.flag("json"), out) {
                Ok(()) => Ok(Outcome::Exit(0)),
                Err(rpc::QueryFailure::Error(msg)) => Err(plain(msg)),
                Err(rpc::QueryFailure::Decline(why)) => decline(why),
            }
        }
        ["analyze", "colors"] => {
            let threshold = ctx.str("threshold").unwrap_or_default();
            let threshold = number_in_range("threshold", js_number(&threshold), 0.0, 50.0)?;
            analyze_json(&ctx, out, |doc| {
                analyze::colors(doc, ctx.flag("similar"), threshold)
            })
        }
        ["analyze", "typography"] => analyze_json(&ctx, out, |doc| Ok(analyze::typography(doc))),
        ["analyze", "spacing"] => analyze_json(&ctx, out, |doc| Ok(analyze::spacing(doc))),
        ["analyze", "clusters"] => {
            let args = analyze::ClusterArgs {
                limit: js_number(&ctx.str("limit").unwrap_or_default()),
                min_size: js_number(&ctx.str("min-size").unwrap_or_default()),
                min_count: js_number(&ctx.str("min-count").unwrap_or_default()),
            };
            analyze_json(&ctx, out, |doc| analyze::clusters(doc, &args))
        }
        ["analyze", "overlaps"] => analyze_overlaps(&ctx, out),
        ["lint"] => lint(&ctx, out),
        ["convert"] => convert(&ctx),
        ["export"] => export(&ctx, out),
        ["documents", _] | ["undo"] | ["redo"] | ["selection"] | ["settings", _] => {
            app_command(&ctx)
        }
        ["tool", "list"] => tool_list(&ctx, out),
        ["tool", "describe"] => tool_describe(&ctx, out),
        ["tool", "call"] => tool_call(&ctx),
        ["tokens"] => tokens(&ctx, out),
        ["import"] => import(&ctx),
        ["check"] => check(&ctx),
        ["diff", "files"] => diff_files(&ctx),
        ["diff", "apply"] => {
            let patch = ctx.str("patch").unwrap_or_default();
            if patch != "-" {
                read_text(&patch)?;
            } else {
                return decline("diff apply from stdin");
            }
            run_tool_data(&ctx)
        }
        ["diff", _] => run_tool_data(&ctx),
        ["libraries", "list"] => libraries_list(&ctx, out),
        ["libraries", "publish"] => libraries_publish(&ctx),
        ["shell"] => shell(&ctx),
        _ => decline(format!("command {}", path.join(" "))),
    }
}

/// The app-only commands: every one talks to the running app first.
fn app_command(ctx: &Ctx) -> R {
    if ctx.path.as_slice() == ["documents", "close"] && ctx.flag("save") && ctx.flag("discard") {
        return Err(plain("Pass either --save or --discard, not both"));
    }
    app_rpc()
}

/// `readFile(path, 'utf8')` for an input the command reads before the document.
fn read_text(path: &str) -> Result<Vec<u8>, Error> {
    match fsx::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(FsError::Known(message)) => Err(plain(message)),
        Err(FsError::Unknown(reason)) => Err(Error::Decline(reason)),
    }
}

/// `requireFile`.
fn require_file(file: Option<String>) -> Result<String, Error> {
    file.ok_or_else(|| plain("File path is required for headless mode"))
}

/// `runToolData`: the app, or the document opened for the tool (`openHeadlessFigma`).
fn run_tool_data(ctx: &Ctx) -> R {
    let page = requested_page(ctx)?;
    match file_arg(ctx) {
        None => {
            let _ = page;
            app_rpc()
        }
        Some(file) => load_document(&file),
    }
}

/// `previewScale`.
fn preview_scale(ctx: &Ctx) -> Result<(), Error> {
    let value = ctx.str("preview-scale").unwrap_or_else(|| "1".into());
    let scale = js_number(&value);
    if !scale.is_finite() || !(0.1..=4.0).contains(&scale) {
        return Err(plain("--preview-scale must be a number from 0.1 to 4"));
    }
    Ok(())
}

fn find_tool(name: &str) -> Result<&'static serde_json::Value, Error> {
    spec::tools()
        .iter()
        .find(|tool| tool["name"].as_str() == Some(name))
        .ok_or_else(|| {
            plain(format!(
                "Unknown tool \"{name}\". Run `pairdraw tool list` to see tools."
            ))
        })
}

fn tool_list(ctx: &Ctx, out: &mut Out) -> R {
    let tools = spec::tools();
    if ctx.flag("json") {
        let rows: Vec<serde_json::Value> = tools
            .iter()
            .map(|t| {
                serde_json::json!({
                    "name": t["name"],
                    "effect": t["effect"],
                    "description": t["description"],
                })
            })
            .collect();
        out.json(&serde_json::Value::Array(rows));
        return Ok(Outcome::Exit(0));
    }
    out.line("");
    out.line(&format!("  {} tools", tools.len()));
    out.line("");
    let items: Vec<(String, Vec<(String, String)>)> = tools
        .iter()
        .map(|t| {
            let description = t["description"].as_str().unwrap_or("");
            (
                format!(
                    "{} [{}]",
                    t["name"].as_str().unwrap_or(""),
                    t["effect"].as_str().unwrap_or("")
                ),
                vec![("about".into(), first_sentence(description))],
            )
        })
        .collect();
    out.line(&fmt_list(&items, true));
    out.line("");
    Ok(Outcome::Exit(0))
}

/// `description.split(/(?<=\.)\s/)[0]`: up to the first whitespace after a period.
fn first_sentence(description: &str) -> String {
    let mut previous = None;
    for (index, c) in description.char_indices() {
        if c.is_whitespace() && previous == Some('.') {
            return description[..index].to_string();
        }
        previous = Some(c);
    }
    description.to_string()
}

fn tool_describe(ctx: &Ctx, out: &mut Out) -> R {
    let def = find_tool(&ctx.str("name").unwrap_or_default())?;
    if ctx.flag("json") {
        out.json(&serde_json::json!({
            "name": def["name"],
            "effect": def["effect"],
            "description": def["description"],
            "schema": def["schema"],
        }));
        return Ok(Outcome::Exit(0));
    }
    out.line("");
    out.line(&fmt_list(
        &[(
            format!("[tool] \"{}\"", def["name"].as_str().unwrap_or("")),
            vec![
                ("effect".into(), def["effect"].as_str().unwrap_or("").into()),
                (
                    "about".into(),
                    def["description"].as_str().unwrap_or("").into(),
                ),
            ],
        )],
        false,
    ));
    out.line("");
    out.line("  Arguments (JSON Schema)");
    out.json(&def["schema"]);
    out.line("");
    Ok(Outcome::Exit(0))
}

const FILE_OUTPUT_FORMATS: &[(&str, &str)] = &[
    ("export_svg", "svg"),
    ("get_jsx", "jsx or tailwind-jsx"),
    ("export_image", "png, jpg, or webp"),
    ("export_pdf", "pdf"),
    ("export_video", "mp4, gif, or webm"),
];

fn tool_call(ctx: &Ctx) -> R {
    let file = file_arg(ctx);
    if file.is_none() && (ctx.flag("write") || ctx.flag("output")) {
        return Err(plain(
            "--write and --output need a document file; in the running app, use `pairdraw documents save`",
        ));
    }
    preview_scale(ctx)?;
    let name = ctx.str("name").unwrap_or_default();
    find_tool(&name)?;
    let source = match ctx.some("args-file") {
        Some(path) if path == "-" => return decline("tool arguments from stdin"),
        Some(path) => Some(String::from_utf8_lossy(&read_text(&path)?).into_owned()),
        None => ctx.str("args"),
    };
    let args = match source.filter(|s| !s.trim().is_empty()) {
        None => serde_json::Map::new(),
        Some(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => return Err(plain("Tool arguments must be a JSON object")),
        },
    };
    if let Some((_, formats)) = FILE_OUTPUT_FORMATS.iter().find(|(tool, _)| *tool == name)
        && args.contains_key("path")
    {
        return Err(plain(format!(
            "{name} cannot write to \"path\" here; omit path to print the result, or write the file with `pairdraw export --format` {formats}"
        )));
    }
    run_tool_data(ctx)
}

const CONFLICT_CHOICES: &[&str] = &["skip", "code", "canvas"];

fn tokens(ctx: &Ctx, out: &mut Out) -> R {
    let modes = ["import", "project", "check", "sync"];
    if modes.iter().filter(|m| ctx.flag(m)).count() > 1 {
        return Err(plain(
            "Pass one of --import, --project, --check, or --sync, not both.",
        ));
    }
    if ctx.flag("sync") {
        let conflicts = ctx.str("conflicts").unwrap_or_else(|| "skip".into());
        if !CONFLICT_CHOICES.contains(&conflicts.as_str()) {
            return Err(plain("--conflicts takes skip, code, or canvas."));
        }
        return load_document(&require_file(file_arg(ctx))?);
    }
    if ctx.flag("check") {
        return load_document(&require_file(file_arg(ctx))?);
    }
    if ctx.flag("out") && (ctx.flag("import") || ctx.flag("project")) {
        return Err(plain(
            "--out writes dtcg token files; an import writes the document with --write or --output.",
        ));
    }
    if let Some(css) = ctx.some("import") {
        read_text(&css)?;
        return load_document(&require_file(file_arg(ctx))?);
    }
    if ctx.flag("project") {
        return load_document(&require_file(file_arg(ctx))?);
    }
    let (doc, _) = rpc_document(ctx, "tokens")?;
    let format = ctx.str("format").unwrap_or_default();
    if format == "dtcg" {
        return decline("dtcg token files");
    }
    if !format.is_empty() && format != "css" && format != "tailwind" {
        return Err(plain(format!(
            "Unknown token format: {format}. Use css, tailwind, or dtcg."
        )));
    }
    let kind = match ctx.str("type").filter(|t| !t.is_empty()) {
        None => None,
        Some(t) => {
            let upper = t.to_uppercase();
            if !["COLOR", "FLOAT", "STRING", "BOOLEAN"].contains(&upper.as_str()) {
                return Err(plain(format!(
                    "Unknown variable type: {t}. Use COLOR, FLOAT, STRING, BOOLEAN."
                )));
            }
            Some(upper)
        }
    };
    let collection = ctx.str("collection");
    let data = core_token_stylesheet::tokens_command(
        doc.graph(),
        Some(format.as_str()),
        collection.as_deref(),
        kind.as_deref(),
    )
    .map_err(|e| Error::Decline(format!("tokens: {e}")))?
    .json();
    let data: Value = serde_json::from_str(&data).map_err(|e| Error::Decline(e.to_string()))?;
    if ctx.flag("json") {
        out.json(&data);
        return Ok(Outcome::Exit(0));
    }
    if data["tokenCount"].as_f64() == Some(0.0) {
        out.err_line("No variables found.");
        return Ok(Outcome::Exit(0));
    }
    // The stylesheet goes to stdout; what was left out goes to stderr.
    out.stdout_raw(data["css"].as_str().unwrap_or_default());
    let issues: Vec<(String, Vec<(String, String)>)> = data["issues"]
        .as_array()
        .map(|issues| {
            issues
                .iter()
                .map(|issue| (issue.as_str().unwrap_or_default().to_string(), Vec::new()))
                .collect()
        })
        .unwrap_or_default();
    if !issues.is_empty() {
        out.err_line(&fmt_list(&issues, true));
    }
    Ok(Outcome::Exit(0))
}

fn import(ctx: &Ctx) -> R {
    let format_arg = ctx.str("format").unwrap_or_default();
    if !["fig", "json"].contains(&format_arg.to_lowercase().as_str()) {
        return Err(plain(format!(
            "Invalid format \"{format_arg}\". Use fig or json."
        )));
    }
    let path = require_file(file_arg(ctx))?;
    read_text(&path)?;
    decline("HTML/code import")
}

fn check(ctx: &Ctx) -> R {
    let mut files: Vec<String> = ctx.rest.clone();
    if files.is_empty()
        && let Some(file) = file_arg(ctx)
    {
        files.push(file);
    }
    for path in &files {
        let ext = Path::new(path)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase());
        if !matches!(ext.as_deref(), Some("fig" | "pen")) {
            return Ok(Outcome::Fail(
                format!("{path} is not a design file: check reads .fig and .pen documents."),
                2,
            ));
        }
    }
    decline("check run")
}

fn diff_files(ctx: &Ctx) -> R {
    if let Some(depth) = ctx.some("depth") {
        let n = js_number(&depth);
        if !(n.is_finite() && n.fract() == 0.0 && n >= 0.0) {
            return Ok(Outcome::Fail(
                format!("--depth must be a non-negative integer, got \"{depth}\""),
                2,
            ));
        }
    }
    let before = ctx.str("before").unwrap_or_default();
    match load_document(&before)? {
        Outcome::Decline(_) => {}
        done => return Ok(done),
    }
    load_document(&ctx.str("after").unwrap_or_default())
}

fn libraries_list(ctx: &Ctx, out: &mut Out) -> R {
    let root = ctx.str("root").unwrap_or_default();
    let index = Path::new(&root).join("libraries.json");
    if index.exists() {
        return decline("library catalog with libraries");
    }
    if ctx.flag("json") {
        out.line("[]");
        return Ok(Outcome::Exit(0));
    }
    out.line("");
    out.line("  0 component libraries");
    out.line("");
    out.line("");
    out.line("");
    Ok(Outcome::Exit(0))
}

fn libraries_publish(ctx: &Ctx) -> R {
    let file = js_resolve(&ctx.str("file").unwrap_or_default());
    if ctx.flag("write") && !file.to_lowercase().ends_with(".fig") {
        return Err(plain("--write saves asset keys only to a .fig source"));
    }
    load_document(&file)
}

/// `path.resolve(p)` against the working directory, normalized lexically.
fn js_resolve(path: &str) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    let joined = cwd.join(path);
    let mut parts: Vec<String> = Vec::new();
    for component in joined.components() {
        match component {
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            _ => {}
        }
    }
    format!("/{}", parts.join("/"))
}

fn shell(ctx: &Ctx) -> R {
    preview_scale(ctx)?;
    let file = file_arg(ctx);
    if file.is_none() && ctx.flag("output") {
        return Err(plain(
            "--output needs a document file; in the running app, use save(\"path.fig\")",
        ));
    }
    let page = requested_page(ctx)?;
    let _ = page;
    match file {
        None => decline("shell on the running app"),
        Some(file) => load_document(&file),
    }
}

fn lint(ctx: &Ctx, out: &mut Out) -> R {
    if ctx.flag("list-rules") {
        return decline("lint --list-rules");
    }
    if ctx.flag("fix") && !ctx.flag("output") {
        return Err(plain(
            "--fix needs --output: the fixed document is written as a new .fig file.",
        ));
    }
    let file = ctx.str("file").unwrap_or_default();
    let mut doc = open_document(&file)?;
    doc.load_all()
        .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    if ctx.flag("fix") {
        return decline("lint --fix (writes .fig)");
    }
    if ctx.flag("rule") {
        return decline("lint --rule");
    }
    if let Some(gap) = &doc.layout_gap {
        return decline(gap.clone());
    }
    let options = core_editor::e7::LintOptions {
        preset: ctx.str("preset"),
        ..core_editor::e7::LintOptions::default()
    };
    let encoded = match core_editor::e7::lint(doc.graph(), &options) {
        Ok(encoded) => encoded,
        Err(error) => return decline(format!("lint: {error}")),
    };
    let result: Value =
        serde_json::from_str(&encoded).map_err(|e| Error::Decline(format!("lint: {e}")))?;
    let result = &result;
    let errors = result["errorCount"].as_f64().unwrap_or(0.0);
    let empty = result["messages"].as_array().is_none_or(Vec::is_empty);
    if ctx.flag("json") {
        out.json(result);
    } else if empty {
        out.line("✓ No lint issues found.");
    } else {
        // `formatMessage` with colours off: `ok`/`fail` add their mark, `bold`/`dim` nothing.
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let items: Vec<(String, Vec<(String, String)>)> = result["messages"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .map(|m| {
                let severity = match m["severity"].as_str() {
                    Some("error") => "✗ error",
                    Some("warning") => "✗ warn",
                    _ => "✓ info",
                };
                let path: Vec<String> = m["nodePath"]
                    .as_array()
                    .map_or(&[][..], Vec::as_slice)
                    .iter()
                    .map(text)
                    .collect();
                (
                    format!("{severity} {} {}", text(&m["ruleId"]), path.join(" / ")),
                    vec![
                        ("message".to_owned(), text(&m["message"])),
                        (
                            "node".to_owned(),
                            format!("{} ({})", text(&m["nodeName"]), text(&m["nodeId"])),
                        ),
                        ("suggest".to_owned(), text(&m["suggest"])),
                    ],
                )
            })
            .collect();
        let count = |key: &str| crate::jsjson::number(result[key].as_f64().unwrap_or(0.0));
        out.stdout_raw(&format!(
            "\nLint issues: {} errors, {} warnings, {} info\n\n{}\n\n",
            count("errorCount"),
            count("warningCount"),
            count("infoCount"),
            fmt_list(&items, false)
        ));
    }
    Ok(Outcome::Exit(if errors > 0.0 { 1 } else { 0 }))
}

const FONT_POLICIES: &[&str] = &["allow", "strict", "warn"];

fn convert(ctx: &Ctx) -> R {
    let format_arg = ctx.str("format").unwrap_or_default();
    let format = format_arg.to_lowercase();
    let writable = spec::format_ids("writable");
    if !writable.contains(&format.as_str()) {
        return Err(plain(format!(
            "Invalid format \"{format_arg}\". Use {}.",
            writable.join(", ")
        )));
    }
    let policy = ctx.str("font-policy").unwrap_or_default();
    if !FONT_POLICIES.contains(&policy.as_str()) {
        return Err(plain(format!(
            "Invalid font policy \"{policy}\". Use warn, strict, or allow."
        )));
    }
    let Some(file) = file_arg(ctx) else {
        return Err(plain("File path is required for headless mode"));
    };
    load_document(&file)
}

/// `VIDEO_EXPORT_FORMATS` in its set order, which the invalid-format message lists.
const VIDEO_FORMATS: &[&str] = &["MP4", "GIF", "WEBM"];

fn export(ctx: &Ctx, out: &mut Out) -> R {
    let format_arg = ctx.str("format").unwrap_or_default();
    let format = format_arg.to_uppercase();
    if format != "STORYBOOK" && ctx.rest.len() > 1 {
        return Err(plain(format!(
            "Unexpected argument: {}",
            ctx.rest[1..].join(" ")
        )));
    }
    if VIDEO_FORMATS.contains(&format.as_str()) {
        return decline("video export");
    }
    let mut ids: Vec<String> = spec::formats()
        .iter()
        .filter(|f| f["support"]["exportNode"].as_bool() == Some(true))
        .filter_map(|f| f["id"].as_str().map(String::from))
        .collect();
    ids.push("storybook".into());
    let (last, head) = ids
        .split_last()
        .map_or(("", &[][..]), |(l, h)| (l.as_str(), h));
    let list = format!("{}, or {last}", head.join(", "));
    if !ids.iter().any(|id| id.to_uppercase() == format) {
        return Err(plain(format!(
            "Invalid format \"{format_arg}\". Use {list}, or mp4, gif, webm."
        )));
    }
    let style = ctx.str("style").unwrap_or_default();
    if format == "JSX" && !["pairdraw", "tailwind"].contains(&style.as_str()) {
        return Err(plain(format!(
            "Invalid JSX style \"{style}\". Use pairdraw or tailwind."
        )));
    }
    let html = ctx.str("html").unwrap_or_default();
    if format == "HTML" && !["fragment", "standalone"].contains(&html.as_str()) {
        return Err(plain(format!(
            "Invalid HTML mode \"{html}\". Use fragment or standalone."
        )));
    }
    let css = ctx.str("css").unwrap_or_default();
    if format == "HTML" && !["inline", "tailwind"].contains(&css.as_str()) {
        return Err(plain(format!(
            "Invalid HTML CSS output \"{css}\". Use inline or tailwind."
        )));
    }
    let assets = ctx.str("assets").unwrap_or_default();
    if format == "HTML" && !["inline", "external"].contains(&assets.as_str()) {
        return Err(plain(format!(
            "Invalid HTML asset output \"{assets}\". Use inline or external."
        )));
    }
    if let Some(fonts) = ctx.some("fonts")
        && !["assets", "none"].contains(&fonts.as_str())
    {
        return Err(plain(format!(
            "Invalid font output \"{fonts}\". Use assets or none."
        )));
    }
    let policy = ctx.str("font-policy").unwrap_or_default();
    if !FONT_POLICIES.contains(&policy.as_str()) {
        return Err(plain(format!(
            "Invalid font policy \"{policy}\". Use warn, strict, or allow."
        )));
    }
    let Some(file) = file_arg(ctx) else {
        // exportViaApp: --thumbnail/--node and --page/--node are refused before the app.
        reject_node_with_page(ctx)?;
        return app_rpc();
    };
    if format == "STORYBOOK" {
        return decline("storybook export");
    }
    // exportFromFile: the document is read, then the target checked.
    let mut doc = open_document(&file)?;
    reject_node_with_page(ctx)?;
    let page = requested_page(ctx)?;
    let page_id = require_page(&doc, &page)?;
    if format == "JSX" && style == "pairdraw" {
        return export_jsx(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if format == "SVG" {
        return export_svg(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if format == "HTML" {
        return export_html(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if format == "TAILWIND-JSX" || (format == "JSX" && style == "tailwind") {
        return export_tailwind_jsx(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    decline(format!("export {}", format.to_lowercase()))
}

fn resolve_path(path: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut out = std::path::PathBuf::new();
    for comp in abs.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

fn output_beside_input(output: &std::path::Path, input: &str) -> std::path::PathBuf {
    let resolved_out = resolve_path(output);
    let resolved_in = resolve_path(std::path::Path::new(input));
    if resolved_out != resolved_in {
        return resolved_out;
    }
    let ext = resolved_out
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let stem = resolved_out
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let name = if ext.is_empty() {
        format!("{stem}-export")
    } else {
        format!("{stem}-export.{ext}")
    };
    resolved_out
        .parent()
        .unwrap_or(std::path::Path::new(""))
        .join(name)
}

fn resolve_export_output(
    input: &str,
    output_arg: Option<String>,
    extension: &str,
    scale: Option<f64>,
) -> std::path::PathBuf {
    let path = match output_arg {
        Some(out_path) => std::path::PathBuf::from(out_path),
        None => {
            let input_path = std::path::Path::new(input);
            let stem = input_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("export");
            let file_name = match scale {
                Some(s) => format!("{stem}@{s}x.{extension}"),
                None => format!("{stem}.{extension}"),
            };
            input_path
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .join(file_name)
        }
    };
    output_beside_input(&path, input)
}

fn export_target_label(
    doc: &Doc,
    page: Option<&Page>,
    page_id: Option<&scene_graph::types::JsString>,
    node: Option<&str>,
) -> String {
    if let Some(id) = node {
        return format!("node {id}");
    }
    if page.is_some()
        && let Some(pid) = page_id
        && let Some(p) = doc.graph().node(pid)
    {
        return format!("page \"{}\"", doc::name(p));
    }
    "first page".to_owned()
}

fn write_export_file(path: &std::path::Path, bytes: &[u8], out: &mut Out) -> Result<(), Error> {
    write_export_bytes(path, bytes)?;
    out.line(&format!(
        "✓ Exported {} ({:.1} KB)",
        path.display(),
        bytes.len() as f64 / 1024.0
    ));
    Ok(())
}

fn write_export_bytes(path: &std::path::Path, bytes: &[u8]) -> Result<(), Error> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fsx::mkdir_recursive(parent).map_err(|e| match e {
            fsx::FsError::Known(m) => plain(m),
            fsx::FsError::Unknown(m) => Error::Decline(m),
        })?;
    }
    fsx::write(path, bytes).map_err(|e| match e {
        fsx::FsError::Known(m) => plain(m),
        fsx::FsError::Unknown(m) => Error::Decline(m),
    })
}

fn export_jsx(
    ctx: &Ctx,
    file: &str,
    doc: &mut Doc,
    page: Option<&Page>,
    page_id: Option<&scene_graph::types::JsString>,
    out: &mut Out,
) -> R {
    if let Some(gap) = &doc.layout_gap {
        return decline(gap.clone());
    }
    if let Some(pid) = page_id {
        doc.load_page(pid)
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    }
    let node_arg = ctx.some("node");
    if let Some(ref node_id) = node_arg {
        let js_id = scene_graph::types::JsString(node_id.encode_utf16().collect());
        if doc.graph().node(&js_id).is_none() {
            doc.load_all()
                .map_err(|e| Error::Decline(format!("page load: {e}")))?;
        }
    }
    if doc.graph().nodes().any(|n| {
        n.type_.value() == Some(&scene_graph::types::NodeType::BooleanOperation)
            && n.fill_geometry.value().is_none_or(Vec::is_empty)
    }) {
        return decline("export jsx: boolean operation without fillGeometry");
    }
    let data = if let Some(ref node_id) = node_arg {
        let js_id = scene_graph::types::JsString(node_id.encode_utf16().collect());
        design_jsx::export::node::scene_node_to_jsx(doc.graph(), &js_id).map_err(Error::Decline)?
    } else {
        let target_pid = page_id
            .cloned()
            .or_else(|| doc.pages().first().and_then(|p| p.id.value().cloned()));
        let child_ids = target_pid
            .and_then(|pid| doc.graph().node(&pid))
            .map(|p| doc::children(p).to_vec())
            .unwrap_or_default();
        design_jsx::export::node::selection_to_jsx(doc.graph(), &child_ids)
            .map_err(Error::Decline)?
    };
    if data.is_empty() {
        return Err(plain("Nothing to export"));
    }
    let output = resolve_export_output(file, ctx.some("output"), "jsx", None);
    write_export_file(&output, data.as_bytes(), out)?;
    let label = export_target_label(doc, page, page_id, node_arg.as_deref());
    out.line(&format!("✓ Target: {label}"));
    Ok(Outcome::Exit(0))
}

fn export_svg(
    ctx: &Ctx,
    file: &str,
    doc: &mut Doc,
    page: Option<&Page>,
    page_id: Option<&scene_graph::types::JsString>,
    out: &mut Out,
) -> R {
    if let Some(gap) = &doc.layout_gap {
        return decline(gap.clone());
    }
    if let Some(pid) = page_id {
        doc.load_page(pid)
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    }
    let node_arg = ctx.some("node");
    let mut node_id = None;
    if let Some(id) = &node_arg {
        let js_id = scene_graph::types::JsString(id.encode_utf16().collect());
        if doc.graph().node(&js_id).is_none() {
            doc.load_all()
                .map_err(|e| Error::Decline(format!("page load: {e}")))?;
        }
        if doc.graph().node(&js_id).is_none() {
            return Err(plain("Nothing to export."));
        }
        node_id = Some(js_id);
    }
    // `resolveExportNodes`: a node exports from its own page, anything else from the requested
    // page (the first page by default), with slices left out of a page's layers.
    let target_pid = match &node_id {
        Some(id) => match doc.graph().page_of(id) {
            Some(pid) => pid,
            None => return Err(plain("Nothing to export.")),
        },
        None => page_id
            .cloned()
            .or_else(|| doc.pages().first().and_then(|p| p.id.value().cloned()))
            .ok_or_else(|| plain("Nothing to export."))?,
    };
    let node_ids: Vec<scene_graph::types::JsString> = match node_id {
        Some(id) => vec![id],
        None => doc
            .graph()
            .node(&target_pid)
            .map(|p| {
                doc::children(p)
                    .iter()
                    .filter(|id| {
                        doc.graph().node(id).and_then(|n| n.type_.value().copied())
                            != Some(scene_graph::types::NodeType::Slice)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default(),
    };
    // The TS export shapes text with CanvasKit and lays its lines out; the headless path here
    // places only stored text, so a text layer would be written at other positions.
    fn has_text(graph: &scene_graph::scene::Graph, id: &scene_graph::types::JsString) -> bool {
        let Some(node) = graph.node(id) else {
            return false;
        };
        if node.type_.value() == Some(&scene_graph::types::NodeType::Text)
            && node.visible.value().copied().unwrap_or(true)
            && node.text.value().is_some_and(|text| !text.0.is_empty())
        {
            return true;
        }
        node.child_ids
            .value()
            .is_some_and(|ids| ids.iter().any(|child| has_text(graph, child)))
    }
    if node_ids.iter().any(|id| has_text(doc.graph(), id)) {
        return decline("export svg: text layout needs CanvasKit (render parity)");
    }
    // An export writes the profile the document is stored in (svgFormat's colorSpace).
    let color_space =
        if String::from_utf16_lossy(&doc.graph().document_color_space.0) == "display-p3" {
            core_svg_export::RenderColorSpace::DisplayP3
        } else {
            core_svg_export::RenderColorSpace::Srgb
        };
    let options = core_svg_export::SvgExportOptions {
        color_space,
        ..Default::default()
    };
    let Some(data) =
        core_svg_export::render_nodes_to_svg(doc.graph(), &target_pid, &node_ids, &options)
            .map_err(plain)?
    else {
        return Err(plain("Nothing to export."));
    };
    let output = resolve_export_output(file, ctx.some("output"), "svg", None);
    write_export_file(&output, data.as_bytes(), out)?;
    let label = export_target_label(doc, page, Some(&target_pid), node_arg.as_deref());
    out.line(&format!("✓ Target: {label}"));
    Ok(Outcome::Exit(0))
}

/// The page and node ids a projection export writes, as `export_svg` resolves them.
fn projection_target(
    ctx: &Ctx,
    doc: &mut Doc,
    page_id: Option<&scene_graph::types::JsString>,
) -> Result<
    (
        scene_graph::types::JsString,
        Vec<scene_graph::types::JsString>,
        Option<String>,
    ),
    Error,
> {
    if let Some(pid) = page_id {
        doc.load_page(pid)
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    }
    let node_arg = ctx.some("node");
    let mut node_id = None;
    if let Some(id) = &node_arg {
        let js_id = scene_graph::types::JsString(id.encode_utf16().collect());
        if doc.graph().node(&js_id).is_none() {
            doc.load_all()
                .map_err(|e| Error::Decline(format!("page load: {e}")))?;
        }
        if doc.graph().node(&js_id).is_none() {
            return Err(plain("Nothing to export."));
        }
        node_id = Some(js_id);
    }
    let target_pid = match &node_id {
        Some(id) => match doc.graph().page_of(id) {
            Some(pid) => pid,
            None => return Err(plain("Nothing to export.")),
        },
        None => page_id
            .cloned()
            .or_else(|| doc.pages().first().and_then(|p| p.id.value().cloned()))
            .ok_or_else(|| plain("Nothing to export."))?,
    };
    let node_ids: Vec<scene_graph::types::JsString> = match node_id {
        Some(id) => vec![id],
        None => doc
            .graph()
            .node(&target_pid)
            .map(|p| {
                doc::children(p)
                    .iter()
                    .filter(|id| {
                        doc.graph().node(id).and_then(|n| n.type_.value().copied())
                            != Some(scene_graph::types::NodeType::Slice)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default(),
    };
    Ok((target_pid, node_ids, node_arg))
}

/// Whether a node in the exported subtree sets a variable mode, which the projection's token
/// collector would write as a mode attribute.
fn uses_variable_modes(
    graph: &scene_graph::scene::Graph,
    id: &scene_graph::types::JsString,
) -> bool {
    let Some(node) = graph.node(id) else {
        return false;
    };
    if node
        .variable_modes
        .value()
        .is_some_and(|modes| !modes.0.is_empty())
    {
        return true;
    }
    node.child_ids
        .value()
        .is_some_and(|ids| ids.iter().any(|child| uses_variable_modes(graph, child)))
}

/// Whether a node in the exported subtree is a boolean operation whose path the renderer must
/// resolve: one with no stored fill geometry. A boolean with fill geometry draws from it.
fn uses_authored_booleans(
    graph: &scene_graph::scene::Graph,
    id: &scene_graph::types::JsString,
) -> bool {
    let Some(node) = graph.node(id) else {
        return false;
    };
    if node.type_.value() == Some(&scene_graph::types::NodeType::BooleanOperation)
        && node.fill_geometry.value().is_none_or(Vec::is_empty)
    {
        return true;
    }
    node.child_ids
        .value()
        .is_some_and(|ids| ids.iter().any(|child| uses_authored_booleans(graph, child)))
}

/// The typed projection both HTML exports share.
fn project_for_export(
    ctx: &Ctx,
    doc: &mut Doc,
    page_id: Option<&scene_graph::types::JsString>,
    options: dom_css_project::ProjectOptions<'_>,
) -> Result<
    (
        String,
        Option<String>,
        scene_graph::types::JsString,
        dom_css_project::Document,
    ),
    Error,
> {
    if let Some(gap) = &doc.layout_gap {
        return Err(Error::Decline(gap.clone()));
    }
    let (target_pid, node_ids, node_arg) = projection_target(ctx, doc, page_id)?;
    if node_ids
        .iter()
        .any(|id| uses_variable_modes(doc.graph(), id))
    {
        return Err(Error::Decline(
            "export html: variable modes (tokens are not ported)".to_owned(),
        ));
    }
    if node_ids
        .iter()
        .any(|id| uses_authored_booleans(doc.graph(), id))
    {
        return Err(Error::Decline(
            "export html: authored boolean operations (their resolved path is the renderer's)"
                .to_owned(),
        ));
    }
    let _ = ctx;
    let document =
        dom_css_project::scene_nodes_to_design_document(doc.graph(), &node_ids, &options)
            .map_err(Error::Decline)?;
    Ok((String::new(), node_arg, target_pid, document))
}

fn export_html(
    ctx: &Ctx,
    file: &str,
    doc: &mut Doc,
    page: Option<&Page>,
    page_id: Option<&scene_graph::types::JsString>,
    out: &mut Out,
) -> R {
    let standalone = ctx.str("html").as_deref() == Some("standalone");
    let tailwind = ctx.str("css").as_deref() == Some("tailwind");
    if standalone && tailwind {
        return decline("export html: standalone Tailwind stylesheet");
    }
    if ctx.str("fonts").as_deref() == Some("assets") {
        return decline("export html: font assets");
    }
    let (_, node_arg, target_pid, document) = project_for_export(
        ctx,
        doc,
        page_id,
        dom_css_project::ProjectOptions {
            include_source_ids: ctx.flag("layer-ids"),
            include_layer_names: ctx.flag("layer-names"),
            vector_element: Some(&dom_css_project::vector::vector_element),
        },
    )?;
    if document.children.is_empty() {
        return Err(plain("Nothing to export."));
    }
    let output = resolve_export_output(file, ctx.some("output"), "html", None);
    let asset_base_path = format!(
        "{}.assets",
        output
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("export")
    );
    let bundle = dom_css_bundle::export_html_bundle(
        &document,
        &dom_css_bundle::Options {
            html: if standalone {
                dom_css_bundle::HtmlMode::Standalone
            } else {
                dom_css_bundle::HtmlMode::Fragment
            },
            style: if tailwind {
                dom_css_bundle::CssStyle::Tailwind
            } else {
                dom_css_bundle::CssStyle::Inline
            },
            assets: if ctx.str("assets").as_deref() == Some("external") {
                dom_css_bundle::AssetMode::External
            } else {
                dom_css_bundle::AssetMode::Inline
            },
            asset_base_path,
        },
    )
    .map_err(Error::Decline)?;
    let entry = bundle
        .files
        .iter()
        .find(|file| file.path == bundle.entrypoint)
        .ok_or_else(|| plain("Nothing to export."))?;
    if entry.content.is_empty() {
        return Err(plain("Nothing to export."));
    }
    write_export_file(&output, &entry.content, out)?;
    let directory = output.parent().map(std::path::Path::to_path_buf);
    let mut assets = 0;
    for asset in bundle
        .files
        .iter()
        .filter(|file| file.path != bundle.entrypoint)
    {
        let path = match &directory {
            Some(directory) => directory.join(&asset.path),
            None => std::path::PathBuf::from(&asset.path),
        };
        write_export_bytes(&path, &asset.content)?;
        assets += 1;
    }
    if assets > 0 {
        out.line(&format!("✓ Assets: {assets} files"));
    }
    let label = export_target_label(doc, page, Some(&target_pid), node_arg.as_deref());
    out.line(&format!("✓ Target: {label}"));
    Ok(Outcome::Exit(0))
}

fn export_tailwind_jsx(
    ctx: &Ctx,
    file: &str,
    doc: &mut Doc,
    page: Option<&Page>,
    page_id: Option<&scene_graph::types::JsString>,
    out: &mut Out,
) -> R {
    // `sceneNodesToTailwindJSX`: ids off, names only from `sourceSceneNode`.
    let (_, node_arg, target_pid, document) = project_for_export(
        ctx,
        doc,
        page_id,
        dom_css_project::ProjectOptions {
            include_source_ids: false,
            include_layer_names: false,
            vector_element: Some(&dom_css_project::vector::vector_element),
        },
    )?;
    if document.children.is_empty() {
        return Err(plain("Nothing to export."));
    }
    let jsx = dom_css_tailwind_jsx::design_document_to_tailwind_jsx(
        &dom_css_project::to_tailwind_jsx_document(&document),
    )
    .map_err(Error::Decline)?;
    if jsx.is_empty() {
        return Err(plain("Nothing to export."));
    }
    let output = resolve_export_output(file, ctx.some("output"), "jsx", None);
    write_export_file(&output, jsx.as_bytes(), out)?;
    let label = export_target_label(doc, page, Some(&target_pid), node_arg.as_deref());
    out.line(&format!("✓ Target: {label}"));
    Ok(Outcome::Exit(0))
}

/// `rejectNodeWithPage`.
fn reject_node_with_page(ctx: &Ctx) -> Result<(), Error> {
    if ctx.flag("thumbnail") && ctx.some("node").is_some() {
        return Err(plain("--thumbnail and --node cannot be used together."));
    }
    let page = requested_page(ctx)?;
    if ctx.some("node").is_some() && page.is_some() {
        let flag = if ctx.some("page").is_some() {
            "--page"
        } else {
            "--page-id"
        };
        return Err(plain(format!("{flag} and --node cannot be used together.")));
    }
    Ok(())
}

fn formats(ctx: &Ctx, out: &mut Out) -> R {
    let formats = spec::formats();
    let labels = |f: &serde_json::Value| -> Vec<&'static str> {
        let s = &f["support"];
        [
            ("readDocument", "read"),
            ("writeDocument", "write"),
            ("exportDocument", "export-document"),
            ("exportPage", "export-page"),
            ("exportSelection", "export-selection"),
            ("exportNode", "export-node"),
        ]
        .iter()
        .filter(|(key, _)| s[*key].as_bool() == Some(true))
        .map(|(_, label)| *label)
        .collect()
    };
    if ctx.flag("json") {
        let list: Vec<serde_json::Value> = formats
            .iter()
            .map(|f| {
                serde_json::json!({
                    "id": f["id"],
                    "label": f["label"],
                    "role": f["role"],
                    "category": f["category"],
                    "extensions": f["extensions"],
                    "mimeTypes": f["mimeTypes"],
                    "support": labels(f),
                })
            })
            .collect();
        out.json(&serde_json::Value::Array(list));
        return Ok(Outcome::Exit(0));
    }
    let strs = |v: &serde_json::Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| s.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let n = formats.len();
    out.line("");
    out.line(&format!("  {n} format{}", if n == 1 { "" } else { "s" }));
    out.line("");
    let items: Vec<(String, Vec<(String, String)>)> = formats
        .iter()
        .map(|f| {
            let ext: Vec<String> = strs(&f["extensions"])
                .iter()
                .map(|e| format!(".{e}"))
                .collect();
            (
                format!(
                    "{} ({})",
                    f["label"].as_str().unwrap_or(""),
                    f["id"].as_str().unwrap_or("")
                ),
                vec![
                    ("role".into(), f["role"].as_str().unwrap_or("").into()),
                    (
                        "category".into(),
                        f["category"].as_str().unwrap_or("").into(),
                    ),
                    ("ext".into(), ext.join(", ")),
                    ("support".into(), labels(f).join(", ")),
                    ("mime".into(), strs(&f["mimeTypes"]).join(", ")),
                ],
            )
        })
        .collect();
    out.line(&fmt_list(&items, true));
    out.line("");
    let or_none = |ids: Vec<&str>| {
        if ids.is_empty() {
            "none".to_string()
        } else {
            ids.join(", ")
        }
    };
    out.line(&format!(
        "Readable: {}",
        or_none(spec::format_ids("readable"))
    ));
    out.line(&format!(
        "Writable: {}",
        or_none(spec::format_ids("writable"))
    ));
    out.line("");
    Ok(Outcome::Exit(0))
}

/// agentfmt's `list`, numbered, with details as `key: value` lines (empty values left out).
pub fn fmt_list(items: &[(String, Vec<(String, String)>)], compact: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    let max_index = items.len().saturating_sub(1);
    let index_width = format!("[{max_index}]").len();
    let indent = " ".repeat(index_width + 1);
    for (i, (header, details)) in items.iter().enumerate() {
        let prefix = format!("{:<index_width$}", format!("[{i}]"));
        lines.push(format!("{prefix} {header}"));
        for (key, value) in details {
            if !value.is_empty() {
                lines.push(format!("{indent}{key}: {value}"));
            }
        }
        if !compact && !details.is_empty() && i + 1 < items.len() {
            lines.push(String::new());
        }
    }
    lines.join("\n")
}
