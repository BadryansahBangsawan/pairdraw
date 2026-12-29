//! The commands: each runs the original's checks in the original's order and prints what it
//! prints. A step that needs an engine piece not wired yet returns `Decline`, before anything is
//! printed, and the front door runs the original instead.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use crate::citty::{Ctx, Error};
use crate::doc::{self, Doc};
use crate::fsx::{self, FsError};
use crate::rpc;
use crate::session::{Session, decode_base64};
use crate::shell_terminal;
use crate::spec;
use crate::token_files;
use crate::{Out, Outcome, analyze_text, app, app_commands, diff, jsjson, reads};
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{Field, JsString, NodeType, SceneNode};
use serde_json::{Value, json};

pub(crate) type R = Result<Outcome, Error>;

pub(crate) fn plain(message: impl Into<String>) -> Error {
    Error::Plain(message.into())
}

fn decline(reason: impl Into<String>) -> R {
    Ok(Outcome::Decline(reason.into()))
}

/// What JavaScript's `trim` takes off.
pub(crate) fn js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// `Number(value)` for the strings a flag holds.
pub fn js_number(value: &str) -> f64 {
    let trimmed = value.trim_matches(js_space);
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

pub(crate) enum Page {
    Name(String),
    Id(String),
}

/// `requestedPage`: `--page` and `--page-id` together is an error.
pub(crate) fn requested_page(ctx: &Ctx) -> Result<Option<Page>, Error> {
    let page = ctx.some("page");
    let id = ctx.some("page-id");
    if page.is_some() && id.is_some() {
        return Err(plain("--page and --page-id cannot be used together."));
    }
    Ok(id.map(Page::Id).or(page.map(Page::Name)))
}

/// `isAppMode`: no file, or an empty one.
pub(crate) fn file_arg(ctx: &Ctx) -> Option<String> {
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

/// `loadDocument` on the Rust engine, exposed for `check`.
pub(crate) fn open_document_for_check(file: &str) -> Result<Doc, Error> {
    open_document(file)
}

/// A reader's failure: what TS throws at the same document, a JavaScript error, is the message the
/// command fails with; a piece this engine lacks (`Unported: ...`) is declined.
fn read_failed(reader: &str, error: &str) -> Error {
    let message = core_editor::error::message_text(error);
    if message == error {
        Error::Decline(format!("{reader}: {error}"))
    } else {
        plain(message)
    }
}

/// `loadDocument` on the Rust engine: `.fig` files open; other formats are declined.
pub(crate) fn open_document(file: &str) -> Result<Doc, Error> {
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
        Some("fig" | "jam") => Doc::open_fig(&bytes).map_err(|e| read_failed("fig read", &e)),
        Some("pen") => {
            let text = String::from_utf8_lossy(&bytes);
            match Doc::open_pen(&name, &text, file) {
                Ok(Ok(doc)) => {
                    READ_WARNINGS.with(|w| w.borrow_mut().extend(doc.read_warnings.clone()));
                    Ok(doc)
                }
                Ok(Err(why)) => Err(read_failed("pen read", &why)),
                Err(e) => Err(read_failed("pen read", &e)),
            }
        }
        _ if name.to_lowercase().ends_with(".drawio.png")
            || name.to_lowercase().ends_with(".drawio.svg")
            || ext.as_deref() == Some("drawio")
            || ext.as_deref() == Some("dio") =>
        {
            // `loadDocument` measures a format that lays out as it is read
            // (`measureTextHeadlessly`): the headless process loads its default faces and the
            // measurer the read lays out with.
            core_font_host::install_shared().map_err(Error::Decline)?;
            doc::seed_pen_session();
            let graph = core_editor::e9::read_drawio_document(&bytes)
                .map_err(|e| read_failed("drawio read", &e))?;
            let mut doc = Doc::from_graph(graph);
            doc.layout(None).map_err(Error::Decline)?;
            Ok(doc)
        }
        Some("mmd" | "mermaid") => {
            let text = String::from_utf8_lossy(&bytes);
            Doc::open_mermaid(&text).map_err(|e| read_failed("mermaid read", &e))
        }
        Some("html" | "htm") => {
            let text = String::from_utf8_lossy(&bytes);
            doc::seed_pen_session();
            let (graph, _) = core_editor::e9::read_html_document(&text, None, None)
                .map_err(|e| read_failed("html read", &e))?;
            Ok(Doc::from_graph(graph))
        }
        _ => Err(Error::Decline(format!("engine: read {file}"))),
    }
}

/// `requirePage`: the page `--page`/`--page-id` names, or the first page.
pub(crate) fn require_page(doc: &Doc, page: &Option<Page>) -> Result<Option<JsString>, Error> {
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
            .map(|c| c.trim_matches(js_space).to_lowercase())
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
    let host = core_font_host::install_shared().map_err(Error::Decline)?;
    let previous = host.borrow().enabled_online_font_providers();
    host.borrow_mut().set_online_font_providers(&[]);
    host.borrow_mut().set_web_font_fetch(None);
    let resolved = host
        .borrow_mut()
        .resolve_graph_fonts(graph, &roots, "", false);
    let restore: Vec<_> = previous
        .into_iter()
        .map(|provider| (provider, true))
        .collect();
    host.borrow_mut().set_online_font_providers(&restore);
    resolved.map_err(|e| Error::Decline(format!("fonts: {e}")))?;
    let source = CmdStatusSource(host.clone());
    let data = core_font_readiness::font_readiness_with(graph, &roots, &source)
        .map_err(|e| Error::Decline(format!("fonts: {e}")))?
        .json();
    let data: Value = crate::jsjson::parse(&data).map_err(|e| Error::Decline(e.to_string()))?;
    if ctx.flag("json") {
        out.json(&data);
    } else {
        reads::print_fonts(&data, out);
    }
    Ok(Outcome::Exit(0))
}

/// `pairdraw analyze overlaps <file>`: `buildRPCArgs`, then `analyze_overlaps` on the document.
fn analyze_overlaps(ctx: &Ctx, out: &mut Out) -> R {
    let scope = ctx.str("scope").unwrap_or_else(|| "all".into());
    let severity = ctx.str("severity").unwrap_or_else(|| "info".into());
    let limit = ctx.str("limit").unwrap_or_else(|| "100".into());
    if let Some(error) = overlap_option_error(ctx, &scope, &severity, &limit) {
        out.fail(&error);
        return Ok(Outcome::Exit(1));
    }
    let pick = |list: &[&'static str], raw: &str, fallback: &'static str| {
        let normalized = raw.trim_matches(js_space).to_lowercase();
        list.iter()
            .find(|item| **item == normalized)
            .copied()
            .unwrap_or(fallback)
    };
    let scope = pick(&OVERLAP_SCOPES, &scope, "all");
    let severity = pick(&OVERLAP_SEVERITIES, &severity, "info");
    let numbers = [("min-area", "min_area"), ("min-ratio", "min_ratio")];
    let numbers = numbers.map(|(flag, name)| (name, ctx.some(flag).map(|text| js_number(&text))));
    let switches = [
        ("include-hidden", "include_hidden"),
        ("include-locked", "include_locked"),
        ("include-absolute", "include_absolute"),
    ];
    let value = if let Some(file) = file_arg(ctx) {
        let (doc, page) = reads::open(ctx, "analyze_overlaps", &file)?;
        let js = |text: &str| JsString::from(text);
        let on = |flag: &str| ctx.flag(flag).then_some(true);
        let mut args = core_overlaps_graph::OverlapArgs {
            scope: Some(js(scope)),
            severity: Some(js(severity)),
            limit: Some(js_number(&limit)),
            category: ctx.some("category").map(|category| js(&category)),
            min_area: numbers[0].1,
            min_ratio: numbers[1].1,
            include_hidden: on("include-hidden"),
            include_locked: on("include-locked"),
            include_absolute: on("include-absolute"),
            type_: ctx.some("type").map(|kind| js(&kind)),
            ..Default::default()
        };
        match page {
            None => {}
            Some(Page::Id(id)) => args.page_id = Some(js(&id)),
            Some(Page::Name(name)) => args.page = Some(js(&name)),
        }
        // The CLI recording runs under Bun (JavaScriptCore): its libm math differs from V8's in
        // the last bit on a mitred stroke, and the gold case holds those bits.
        let text = core_overlaps_graph::compute_overlaps_for_cli(doc.graph(), &args)
            .map_err(|e| Error::Decline(format!("overlaps: {e}")))?
            .json();
        jsjson::parse(&text).map_err(Error::Decline)?
    } else {
        let mut args = serde_json::Map::new();
        args.insert("scope".into(), scope.into());
        args.insert("severity".into(), severity.into());
        args.insert("limit".into(), js_number(&limit).into());
        args.extend(reads::texts(ctx, &["category"]));
        for (name, number) in numbers {
            if let Some(number) = number {
                args.insert(name.into(), number.into());
            }
        }
        for (flag, name) in switches {
            if ctx.flag(flag) {
                args.insert(name.into(), true.into());
            }
        }
        args.extend(reads::texts(ctx, &["type"]));
        reads::load(ctx, "analyze_overlaps", args)?
    };
    if ctx.flag("json") {
        out.json(&value);
    } else {
        analyze_text::overlaps(&value, out);
    }
    Ok(Outcome::Exit(0))
}

/// An `analyze` command: `print` shows the answer without `--json`.
fn analyze(
    ctx: &Ctx,
    out: &mut Out,
    command: &str,
    args: Value,
    print: impl FnOnce(&Value, &mut Out),
) -> R {
    let args = args.as_object().cloned().unwrap_or_default();
    let data = reads::load(ctx, command, args)?;
    if ctx.flag("json") {
        out.json(&data);
    } else {
        print(&data, out);
    }
    Ok(Outcome::Exit(0))
}

/// The argument a file's read command takes for a number JSON cannot hold: one that counts or
/// compares the same. The app gets `null`, as `JSON.stringify` writes it.
fn finite(ctx: &Ctx, flag: &str, not_a_number: f64) -> Value {
    let number = js_number(&ctx.str(flag).unwrap_or_default());
    if number.is_finite() || file_arg(ctx).is_none() {
        Value::from(number)
    } else if number.is_nan() {
        Value::from(not_a_number)
    } else {
        Value::from(number.signum() * f64::MAX)
    }
}

/// `settled(command)`: the command answered.
fn done(result: Result<(), Error>) -> R {
    result.map(|()| Outcome::Exit(0))
}

thread_local! {
    /// What `printReadWarnings` printed for the documents the command read.
    static READ_WARNINGS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Runs the command; the read warnings go to stderr ahead of what the command itself printed
/// there, as `loadDocument` prints them before the command goes on.
pub fn run(ctx: Ctx, out: &mut Out) -> R {
    let result = dispatch(ctx, out);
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
            let data = reads::load(&ctx, "info", serde_json::Map::new())?;
            if ctx.flag("json") {
                out.json(&data);
            } else {
                rpc::print_info(&data, out);
            }
            Ok(Outcome::Exit(0))
        }
        ["pages"] => done(reads::pages(&ctx, out)),
        ["variables"] => done(reads::variables(&ctx, out)),
        ["node"] => done(reads::node(&ctx, out)),
        ["design-memory"] => diff::design_memory(&ctx, out),
        ["fonts"] => match file_arg(&ctx) {
            None => {
                let data = reads::load(&ctx, "font-status", serde_json::Map::new())?;
                if ctx.flag("json") {
                    out.json(&data);
                } else {
                    reads::print_fonts(&data, out);
                }
                Ok(Outcome::Exit(0))
            }
            Some(file) => fonts(&ctx, out, &file),
        },
        ["tree"] => {
            if let Some(depth) = ctx.some("depth")
                && let Some(error) = integer_option_error("depth", &depth, 0.0)
            {
                return Err(plain(error));
            }
            done(reads::tree(&ctx, out))
        }
        ["find" | "query"] => {
            let limit = ctx.str("limit").unwrap_or_else(|| "undefined".into());
            if let Some(error) = integer_option_error("limit", &limit, 1.0) {
                return Err(plain(error));
            }
            if path == ["find"] {
                done(reads::find(&ctx, out))
            } else {
                done(reads::query(&ctx, out))
            }
        }
        ["analyze", "colors"] => {
            let threshold = ctx.str("threshold").unwrap_or_default();
            let threshold = number_in_range("threshold", js_number(&threshold), 0.0, 50.0)?;
            let limit = js_number(&ctx.str("limit").unwrap_or_default());
            let similar = ctx.flag("similar");
            let mut args = json!({ "threshold": threshold });
            if similar {
                args["similar"] = true.into();
            }
            analyze(&ctx, out, "analyze_colors", args, |data, out| {
                analyze_text::colors(data, limit, similar, out);
            })
        }
        ["analyze", "typography"] => {
            let limit = js_number(&ctx.str("limit").unwrap_or_default());
            let group_by = ctx.str("group-by");
            analyze(&ctx, out, "analyze_typography", json!({}), |data, out| {
                analyze_text::typography(data, group_by.as_deref(), limit, out);
            })
        }
        ["analyze", "spacing"] => {
            let grid = js_number(&ctx.str("grid").unwrap_or_default());
            analyze(&ctx, out, "analyze_spacing", json!({}), |data, out| {
                analyze_text::spacing(data, grid, out);
            })
        }
        ["analyze", "clusters"] => {
            // Nothing is as wide as no number, and no group has as many layers.
            let args = json!({
                "limit": finite(&ctx, "limit", 0.0),
                "minSize": finite(&ctx, "min-size", f64::MAX),
                "minCount": finite(&ctx, "min-count", f64::MAX),
            });
            analyze(&ctx, out, "analyze_clusters", args, analyze_text::clusters)
        }
        ["analyze", "overlaps"] => analyze_overlaps(&ctx, out),
        ["lint"] => lint(&ctx, out),
        ["convert"] => convert(&ctx, out),
        ["export"] => export(&ctx, out),
        ["documents", _] | ["undo"] | ["redo"] | ["selection"] | ["settings", _] => {
            done(app_commands::run(&ctx, out))
        }
        ["tool", "list"] => tool_list(&ctx, out),
        ["tool", "describe"] => tool_describe(&ctx, out),
        ["tool", "call"] => tool_call(&ctx, out),
        ["tokens"] => tokens(&ctx, out),
        ["import"] => import(&ctx, out),
        ["check"] => crate::check::run(&ctx, out),
        ["diff", "files"] => diff_files(&ctx, out),
        ["diff", "apply"] => diff::apply(&ctx, out),
        ["diff", "visual"] => diff::visual(&ctx, out),
        ["diff", _] => diff::nodes(&ctx, out),
        ["libraries", "list"] => libraries_list(&ctx, out),
        ["libraries", "publish"] => libraries_publish(&ctx, out),
        ["libraries", "seed"] => libraries_seed(&ctx, out),
        ["shell"] => shell(&ctx, out),
        _ => decline(format!("command {}", path.join(" "))),
    }
}

/// `error` of a file operation: what Node says of it, or a reason to run the original.
pub(crate) fn file_error(error: FsError) -> Error {
    match error {
        FsError::Known(message) => plain(message),
        FsError::Unknown(reason) => Error::Decline(reason),
    }
}

/// `readFile(path, 'utf8')` for an input the command reads before the document.
pub(crate) fn read_text(path: &str) -> Result<Vec<u8>, Error> {
    match fsx::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(FsError::Known(message)) => Err(plain(message)),
        Err(FsError::Unknown(reason)) => Err(Error::Decline(reason)),
    }
}

/// `requireFile`.
pub(crate) fn require_file(file: Option<String>) -> Result<String, Error> {
    file.ok_or_else(|| plain("File path is required for headless mode"))
}

/// `previewScale`.
fn preview_scale(ctx: &Ctx) -> Result<f64, Error> {
    let value = ctx.str("preview-scale").unwrap_or_else(|| "1".into());
    let scale = js_number(&value);
    if !scale.is_finite() || !(0.1..=4.0).contains(&scale) {
        return Err(plain("--preview-scale must be a number from 0.1 to 4"));
    }
    Ok(scale)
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

fn tool_call(ctx: &Ctx, out: &mut Out) -> R {
    let file = file_arg(ctx);
    if file.is_none() && (ctx.flag("write") || ctx.flag("output")) {
        return Err(plain(
            "--write and --output need a document file; in the running app, use `pairdraw documents save`",
        ));
    }
    let scale = preview_scale(ctx)?;
    let name = ctx.str("name").unwrap_or_default();
    let definition = find_tool(&name)?;
    let source = match ctx.some("args-file") {
        Some(path) if path == "-" => Some(
            String::from_utf8_lossy(&fsx::read_stdin().map_err(|error| match error {
                FsError::Known(message) => plain(message),
                FsError::Unknown(reason) => Error::Decline(reason),
            })?)
            .into_owned(),
        ),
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
    let mut session = Session::open(ctx)?;
    let value = session.call(&name, args, ctx.flag("enforce-design-memory"))?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        // `toolErrorMessage`: the result is printed, then the call fails.
        if ctx.flag("json") {
            out.json(&value);
        } else {
            out.line(&format_tool_result(&value));
        }
        return Err(plain(error));
    }
    if ctx.flag("json") {
        out.json(&value);
    } else {
        out.line(&format_tool_result(&value));
    }
    let effect = definition["effect"].as_str().unwrap_or("");
    if matches!(effect, "write" | "create" | "modify" | "delete") {
        let write = ctx.flag("write").then(|| file.clone()).flatten();
        match ctx.some("output").or(write).filter(|_| !session.is_app()) {
            Some(path) => {
                session.save(Some(&resolve_path(Path::new(&path))), out)?;
                if !ctx.flag("json") {
                    // The notice names the path the caller gave, not the resolved one.
                    out.err_line(&format!("Written to {path}"));
                }
            }
            None if !ctx.flag("json") && !session.is_app() => {
                out.err_line("⚠ Changes were not saved; pass --write or --output");
            }
            None => {}
        }
        if let Some(target) = ctx.some("preview-output") {
            let shown = session
                .preview(scale)
                .and_then(|bytes| write_preview(&target, &bytes));
            if !ctx.flag("json") {
                out.err_line(&match shown {
                    Ok(output) => format!("Preview: {}", output.display()),
                    Err(message) => format!("⚠ No preview: {message}"),
                });
            }
        }
    }
    Ok(Outcome::Exit(0))
}

/// `formatToolResult`: a JSON result, or the size of the image or file it returns.
fn format_tool_result(result: &Value) -> String {
    if let (Some(base64), Some(mime)) = (
        result.get("base64").and_then(Value::as_str),
        result.get("mimeType").and_then(Value::as_str),
    ) {
        let bytes = (base64.len() as f64 * 3.0 / 4.0).floor();
        return format!(
            "{mime}: {} bytes; use pairdraw export to write files",
            crate::jsjson::number(bytes)
        );
    }
    crate::jsjson::pretty(result)
}

/// `tokens --format dtcg`: W3C design-token files, one per collection mode, and the resolver
/// document, written under `--out`.
fn write_token_files(ctx: &Ctx, files: &[Value], out: &mut Out) -> Result<(), Error> {
    let Some(directory) = ctx.some("out") else {
        return Err(plain(
            "The dtcg format writes several files: pass --out <folder>.",
        ));
    };
    for file in files {
        let path = Path::new(&directory).join(file["path"].as_str().unwrap_or_default());
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fsx::mkdir_recursive(parent).map_err(file_error)?;
        }
        let text = format!("{}\n", jsjson::pretty(&file["content"]));
        fsx::write_file_atomic(&path, text.as_bytes()).map_err(file_error)?;
    }
    out.err_line(&format!("Wrote {} files to {directory}", files.len()));
    Ok(())
}

fn tokens(ctx: &Ctx, out: &mut Out) -> R {
    let modes = ["import", "project", "check", "sync"];
    if modes.iter().filter(|m| ctx.flag(m)).count() > 1 {
        return Err(plain(
            "Pass one of --import, --project, --check, or --sync, not both.",
        ));
    }
    if ctx.flag("sync") {
        return token_files::sync(ctx, out);
    }
    if ctx.flag("check") {
        return token_files::check(ctx, out);
    }
    if ctx.flag("out") && (ctx.flag("import") || ctx.flag("project")) {
        return Err(plain(
            "--out writes dtcg token files; an import writes the document with --write or --output.",
        ));
    }
    if let Some(stylesheet) = ctx.some("import") {
        return token_files::import_stylesheet(ctx, out, &stylesheet);
    }
    if let Some(folder) = ctx.some("project") {
        return token_files::import_project(ctx, out, &folder);
    }
    let args = reads::texts(ctx, &["format", "collection", "type"]);
    let data = reads::load(ctx, "tokens", args)?;
    if ctx.flag("json") {
        out.json(&data);
        return Ok(Outcome::Exit(0));
    }
    if let Some(files) = data["files"].as_array() {
        write_token_files(ctx, files, out)?;
    } else if data["tokenCount"].as_f64() == Some(0.0) {
        out.err_line("No variables found.");
        return Ok(Outcome::Exit(0));
    } else {
        // The stylesheet goes to stdout; what was left out goes to stderr.
        out.stdout_raw(data["css"].as_str().unwrap_or_default());
    }
    let issues: Vec<_> = rpc::items(&data["issues"])
        .iter()
        .map(|issue| (issue.as_str().unwrap_or_default().to_owned(), Vec::new()))
        .collect();
    if !issues.is_empty() {
        out.err_line(&fmt_list(&issues, true));
    }
    Ok(Outcome::Exit(0))
}

/// `JSON.stringify(styled, null, 2)` as the import writes it.
fn design_node_json(node: &dom_css_import::DesignNode) -> Value {
    let mut object = serde_json::Map::new();
    match node {
        dom_css_import::DesignNode::Text(text) => {
            object.insert("type".into(), Value::String("text".into()));
            object.insert("text".into(), Value::String(text.clone()));
        }
        dom_css_import::DesignNode::Element(element) => {
            object.insert("type".into(), Value::String("element".into()));
            object.insert("tagName".into(), Value::String(element.tag_name.clone()));
            object.insert("attrs".into(), style_map_json(&element.attrs));
            object.insert(
                "children".into(),
                Value::Array(element.children.iter().map(design_node_json).collect()),
            );
            if let Some(inline) = &element.inline_style {
                object.insert("inlineStyle".into(), style_map_json(inline));
            }
            if let Some(computed) = &element.computed_style {
                object.insert("computedStyle".into(), style_map_json(computed));
            }
        }
    }
    Value::Object(object)
}

fn style_map_json(map: &dom_css_import::StyleMap) -> Value {
    let mut object = serde_json::Map::new();
    for (key, value) in map {
        object.insert(key.clone(), Value::String(value.clone()));
    }
    Value::Object(object)
}

fn design_document_json(document: &dom_css_import::DesignDocument) -> Value {
    let mut object = serde_json::Map::new();
    object.insert("type".into(), Value::String("document".into()));
    object.insert(
        "children".into(),
        Value::Array(document.children.iter().map(design_node_json).collect()),
    );
    Value::Object(object)
}

/// Runs the vendored Tailwind compiler (ADR-019) for the classes; `compile` gets them as JSON. What
/// it throws, such as an unknown `@apply`, is the command's error.
fn compile_tailwind<S: AsRef<str>>(
    classes: &[S],
    compile: impl FnOnce(
        &js_sandbox::Sandbox,
        &str,
        Option<std::time::Duration>,
    ) -> Result<String, js_sandbox::SandboxError>,
) -> Result<String, Error> {
    let classes: Value = classes.iter().map(|class| class.as_ref()).collect();
    let limit = std::time::Duration::from_secs(30);
    js_sandbox::Sandbox::new(js_sandbox::Limits::default())
        .and_then(|sandbox| compile(&sandbox, &classes.to_string(), Some(limit)))
        .map_err(|error| {
            let text = error.to_string();
            let text = text.strip_prefix("engine: ").unwrap_or(&text);
            plain(text.strip_prefix("Error: ").unwrap_or(text))
        })
}

/// Of the layers that only the preview of an imported file is drawn from.
const PREVIEW_SESSION: u64 = 2_000_000_001;

fn import_code(
    ctx: &Ctx,
    out: &mut Out,
    path: &str,
    text: &str,
    format: &str,
    page_name: &str,
    css: Option<&str>,
) -> R {
    dom_css_code_import::code_kind(text).map_err(|error| read_failed("code import", &error))?;
    let tree = dom_css_jsx_source::jsx_source_to_tree(text)
        .map_err(|error| format!("CodeSourceError: {error}"))
        .map_err(|error| read_failed("code import", &error))?;
    let (candidates, variants_stripped) = dom_css_jsx_source::tailwind_candidates(&tree.children);
    let (stylesheet, _imports_dropped) = dom_css_code_import::code_stylesheet(&[css.unwrap_or("")]);
    let compiler_css = dom_css_code_import::tailwind_compiler_css(&stylesheet);
    let compiled = compile_tailwind(&candidates, |sandbox, classes, limit| {
        sandbox.compile_tailwind(&compiler_css, classes, limit)
    })?;
    let document =
        dom_css_code_import::design_document_from_tree(&tree.children).map_err(Error::Decline)?;
    let styled = dom_css_import::compute_headless_styles(&document, &compiled);
    let build_graph = |session: u64| {
        let counter = std::rc::Rc::new(std::cell::RefCell::new(0u64));
        let ids: scene_graph::scene::IdGen = std::rc::Rc::new(std::cell::RefCell::new(
            move |_: &scene_graph::scene::Graph| {
                let mut next = counter.borrow_mut();
                *next += 1;
                format!("{session}:{next}")
            },
        ));
        core_html_import::design_document_to_scene_graph(
            &styled,
            &core_html_import::Options {
                page_name: Some(page_name.to_owned()),
                available_families: None,
            },
            ids,
        )
        .map_err(|error| Error::Decline(format!("code layers: {error}")))
    };
    let mut graph = build_graph(doc::id_session())?;
    let pages = graph.get_pages(false);
    // Only a `.fig` holds a preview.
    let previews = ctx
        .some("output")
        .is_none_or(|output| document_format(&output) == Some("fig"));
    let thumbnail = pages.first().filter(|_| previews).and_then(|page| {
        let meta = pairdraw_renderer::export::thumbnail_frame(&mut graph, page, 512, 512)
            .ok()
            .flatten()?;
        let mut laid_out = build_graph(PREVIEW_SESSION).ok()?;
        let laid_pages = laid_out.get_pages(false);
        let laid_page = laid_pages.first()?.clone();
        // `prepareForExport` (`raster/headless.ts:94`, `renderer/fonts.ts:185`): the preview is
        // laid out with the renderer measuring the text, so `renderThumbnail` sizes the PNG from
        // that measured layout while the records written above keep the unmeasured one.
        let mut state = pairdraw_renderer::SkiaState::new();
        let page_nodes = laid_out
            .node(&laid_page)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default();
        state.resolve_fonts(&laid_out, &page_nodes).ok()?;
        let measurer = state.font_host.clone()?.install();
        let mut layout_state = core_editor::layout::State::default();
        let laid = core_editor::layout::compute_all_layouts(
            &mut layout_state,
            &mut laid_out,
            Some(&laid_page),
        );
        drop(measurer);
        laid.ok()?;
        let shot = fig_thumbnail_for_page(&mut laid_out, Some(&laid_page), out)?;
        Some(core_editor::e9::HeadlessThumbnail {
            png: shot.png,
            size: [f64::from(meta.width), f64::from(meta.height)],
            region: [
                meta.bounds.min_x,
                meta.bounds.min_y,
                meta.bounds.max_x - meta.bounds.min_x,
                meta.bounds.max_y - meta.bounds.min_y,
            ],
        })
    });
    let page_names: Vec<Vec<u16>> = pages.iter().map(|page| page.0.clone()).collect();
    let root = graph.root_id().0.clone();
    let layers = graph
        .nodes()
        .filter(|node| {
            let Some(id) = node.id.value() else {
                return false;
            };
            id.0 != root && !page_names.contains(&id.0)
        })
        .count();
    let root_elements: usize = pages
        .iter()
        .filter_map(|page| graph.node(page))
        .map(|page| page.child_ids.value().map_or(0, Vec::len))
        .sum();
    let output = match ctx.some("output") {
        Some(output) => resolve_path(Path::new(&output)),
        None => {
            let base = Path::new(path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("import");
            resolve_path(Path::new(&format!("{base}.{format}")))
        }
    };
    if let Some(directory) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fsx::mkdir_recursive(directory).map_err(|error| match error {
            FsError::Known(message) => plain(message),
            FsError::Unknown(reason) => Error::Decline(reason),
        })?;
    }
    let report = dom_css_code_import::CodeReport {
        placeholders: tree.report.placeholders,
        components_as_frames: tree.report.components_as_frames,
        dropped_props: tree.report.dropped_props,
        approximations: tree.report.approximations,
        images_as_placeholders: tree.report.images_as_placeholders,
        layers,
        variants_stripped,
        tokens_bound: 0,
        tokens_ambiguous: 0,
    };
    if format == "json" {
        let mut json = crate::jsjson::pretty(&report.to_json());
        json.push('\n');
        fsx::write_file_atomic(&output, json.as_bytes()).map_err(|error| match error {
            FsError::Known(message) => plain(message),
            FsError::Unknown(reason) => Error::Decline(reason),
        })?;
    } else {
        let document = named_format(&output)?;
        write_graph_file(&mut graph, &output, document, None, thumbnail, out)?;
    }
    let summary = serde_json::json!({
        "input": path,
        "output": output.to_string_lossy(),
        "format": format,
        "pages": pages.len(),
        "rootElements": root_elements,
        "report": report.to_json(),
    });
    if ctx.flag("json") {
        out.json(&summary);
        return Ok(Outcome::Exit(0));
    }
    out.line(&format!("✓ Converted {path} → {}", output.display()));
    let details = vec![
        ("input".to_string(), path.to_owned()),
        ("output".to_string(), output.to_string_lossy().into_owned()),
        ("format".to_string(), format.to_owned()),
        ("pages".to_string(), pages.len().to_string()),
        ("rootElements".to_string(), root_elements.to_string()),
    ];
    out.line(&fmt_list(
        &[("HTML/CSS import".to_string(), details)],
        false,
    ));
    Ok(Outcome::Exit(0))
}

fn import(ctx: &Ctx, out: &mut Out) -> R {
    let format_arg = ctx.str("format").unwrap_or_default();
    let format = format_arg.to_lowercase();
    if !["fig", "json"].contains(&format.as_str()) {
        return Err(plain(format!(
            "Invalid format \"{format_arg}\". Use fig or json."
        )));
    }
    let path = require_file(file_arg(ctx))?;
    let bytes = read_text(&path)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let extension = Path::new(&path)
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut css_parts = Vec::new();
    if let Some(css) = ctx.some("css") {
        css_parts.push(String::from_utf8_lossy(&read_text(&css)?).into_owned());
    }
    if let Some(css) = ctx.some("cssText") {
        css_parts.push(css);
    }
    let css_text = (!css_parts.is_empty()).then(|| css_parts.join("\n"));
    let page_name = ctx.str("pageName").unwrap_or_else(|| "DOM/CSS".into());
    if matches!(extension.as_str(), "jsx" | "tsx") {
        return import_code(
            ctx,
            out,
            &path,
            &text,
            &format,
            &page_name,
            css_text.as_deref(),
        );
    }
    let mut candidates = Vec::new();
    if let Some(classes) = ctx.some("tailwind") {
        candidates.push(classes);
    }
    if let Some(file) = ctx.some("tailwindFile") {
        candidates.push(String::from_utf8_lossy(&read_text(&file)?).into_owned());
    }
    let candidates: Vec<&str> = candidates
        .iter()
        .flat_map(|classes| classes.split(js_space))
        .filter(|class| !class.is_empty())
        .collect();
    let css_text = if candidates.is_empty() {
        css_text
    } else {
        // The classes compile into the stylesheet, which carries the document's CSS too.
        let css = css_text.unwrap_or_default();
        let css = dom_css_code_import::tailwind_compiler_css(&css);
        Some(compile_tailwind(&candidates, |sandbox, classes, limit| {
            sandbox.compile_tailwind(&css, classes, limit)
        })?)
    };
    let make_ids = |session: u64| -> scene_graph::scene::IdGen {
        let counter = Rc::new(std::cell::RefCell::new(0u64));
        Rc::new(std::cell::RefCell::new(
            move |_: &scene_graph::scene::Graph| {
                let mut next = counter.borrow_mut();
                *next += 1;
                format!("{session}:{next}")
            },
        ))
    };
    let (mut graph, styled) = core_editor::e9::read_html_document_with_ids(
        &text,
        css_text.as_deref(),
        Some(page_name.clone()),
        make_ids(doc::id_session()),
    )
    .map_err(|error| read_failed("html import", &error))?;
    let output = match ctx.some("output") {
        Some(output) => resolve_path(Path::new(&output)),
        None => {
            let base = Path::new(&path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("import");
            resolve_path(Path::new(&format!("{base}.{format}")))
        }
    };
    if let Some(directory) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fsx::mkdir_recursive(directory).map_err(|error| match error {
            FsError::Known(message) => plain(message),
            FsError::Unknown(reason) => Error::Decline(reason),
        })?;
    }
    let page_ids = graph.get_pages(false);
    let pages = page_ids.len();
    let root_elements = styled.children.len();
    if format == "json" {
        let mut json = crate::jsjson::pretty(&design_document_json(&styled));
        json.push('\n');
        fsx::write_file_atomic(&output, json.as_bytes()).map_err(|error| match error {
            FsError::Known(message) => plain(message),
            FsError::Unknown(reason) => Error::Decline(reason),
        })?;
    } else {
        let document = named_format(&output)?;
        // `renderFigThumbnail` (`fig/export/setup.ts:97`): `meta.json` gets `thumbnailFrame` before
        // `headlessRenderThumbnail`, while `prepareForExport` runs `computeAllLayouts` with the
        // font measurer before drawing the PNG.
        let thumbnail = page_ids
            .first()
            .filter(|_| document == "fig")
            .and_then(|page| {
                let meta = pairdraw_renderer::export::thumbnail_frame(&mut graph, page, 512, 512)
                    .ok()
                    .flatten()?;
                let mut laid_out = core_html_import::design_document_to_scene_graph(
                    &styled,
                    &core_html_import::Options {
                        page_name: Some(page_name.clone()),
                        available_families: None,
                    },
                    make_ids(PREVIEW_SESSION),
                )
                .ok()?;
                let laid_pages = laid_out.get_pages(false);
                core_editor::e9::layout_authored_nodes(&mut laid_out, &laid_pages).ok()?;
                let laid_page = laid_pages.first()?.clone();
                // `prepareForExport` (`raster/headless.ts:94`, `renderer/fonts.ts:185`): the preview
                // is laid out with the renderer measuring the text, so `renderThumbnail` sizes the
                // PNG from that measured layout while the records above keep the unmeasured one.
                let mut state = pairdraw_renderer::SkiaState::new();
                let page_nodes = laid_out
                    .node(&laid_page)
                    .and_then(|page| page.child_ids.value().cloned())
                    .unwrap_or_default();
                state.resolve_fonts(&laid_out, &page_nodes).ok()?;
                let measurer = state.font_host.clone()?.install();
                let mut layout_state = core_editor::layout::State::default();
                let laid = core_editor::layout::compute_all_layouts(
                    &mut layout_state,
                    &mut laid_out,
                    Some(&laid_page),
                );
                drop(measurer);
                laid.ok()?;
                let shot = fig_thumbnail_for_page(&mut laid_out, Some(&laid_page), out)?;
                Some(core_editor::e9::HeadlessThumbnail {
                    png: shot.png,
                    size: [f64::from(meta.width), f64::from(meta.height)],
                    region: [
                        meta.bounds.min_x,
                        meta.bounds.min_y,
                        meta.bounds.max_x - meta.bounds.min_x,
                        meta.bounds.max_y - meta.bounds.min_y,
                    ],
                })
            });
        write_graph_file(&mut graph, &output, document, None, thumbnail, out)?;
    }
    let summary = serde_json::json!({
        "input": path,
        "output": output.to_string_lossy(),
        "format": format,
        "pages": pages,
        "rootElements": root_elements,
    });
    if ctx.flag("json") {
        out.json(&summary);
        return Ok(Outcome::Exit(0));
    }
    out.line(&format!("✓ Converted {path} → {}", output.display()));
    let details = vec![
        ("input".to_string(), path.clone()),
        ("output".to_string(), output.to_string_lossy().into_owned()),
        ("format".to_string(), format.clone()),
        ("pages".to_string(), pages.to_string()),
        ("rootElements".to_string(), root_elements.to_string()),
    ];
    out.line(&fmt_list(
        &[("HTML/CSS import".to_string(), details)],
        false,
    ));
    Ok(Outcome::Exit(0))
}

/// `packages/core/src/tools/create/render.ts` + `packages/core/src/design-jsx/placement.ts`:
/// render a Design JSX string into the document's graph and lay out the rendered roots.
pub(crate) fn run_render_tool(
    doc: &mut Doc,
    args: &serde_json::Map<String, Value>,
) -> Result<Value, Error> {
    for key in args.keys() {
        if !matches!(
            key.as_str(),
            "jsx" | "replace_id" | "parent_id" | "insert_index" | "x" | "y"
        ) {
            return Err(plain(format!("Unknown argument \"{key}\" for render")));
        }
    }
    let jsx = args
        .get("jsx")
        .and_then(Value::as_str)
        .ok_or_else(|| plain("Invalid arguments for render: jsx must be a string"))?;
    let opt_str = |key: &str| -> Result<Option<String>, Error> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(plain(format!(
                "Invalid arguments for render: {key} must be a string"
            ))),
        }
    };
    let opt_num = |key: &str| -> Result<Option<f64>, Error> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Number(n)) => n.as_f64().map(Some).ok_or_else(|| {
                plain(format!(
                    "Invalid arguments for render: {key} must be a number"
                ))
            }),
            Some(Value::String(s)) => {
                let n = js_number(s);
                if n.is_finite() {
                    Ok(Some(n))
                } else {
                    Err(plain(format!(
                        "Invalid arguments for render: {key} must be a number"
                    )))
                }
            }
            Some(_) => Err(plain(format!(
                "Invalid arguments for render: {key} must be a number"
            ))),
        }
    };
    let replace_id_arg = opt_str("replace_id")?;
    let parent_id_arg = opt_str("parent_id")?;
    let insert_index_arg = opt_num("insert_index")?;
    let x_arg = opt_num("x")?;
    let y_arg = opt_num("y")?;

    rpc::begin_cli_tool(doc);
    if let Err(error) = rpc::fresh_read_cli_tool(doc) {
        rpc::fail_cli_tool(doc);
        return Err(Error::Decline(error));
    }
    let result: Result<Value, Error> = (|| -> Result<Value, Error> {
        let graph = doc.graph();
        let default_page = graph
            .get_pages(false)
            .into_iter()
            .next()
            .ok_or_else(|| plain("Render parent does not belong to a page"))?;

        let replacement = replace_id_arg
            .as_deref()
            .and_then(|id| graph.node(&JsString::from(id)));
        if replace_id_arg.is_some()
            && replacement
                .and_then(|n| n.parent_id.value().and_then(|p| p.as_ref()))
                .is_none()
        {
            return Err(plain("Render replacement target does not exist"));
        }
        let replace_id = replacement.and_then(|n| n.id.value().cloned());
        let parent_id = replacement
            .and_then(|n| n.parent_id.value().and_then(|p| p.clone()))
            .or_else(|| parent_id_arg.as_deref().map(JsString::from))
            .unwrap_or(default_page);
        let Some(parent) = graph.node(&parent_id) else {
            return Err(plain("Render parent does not belong to a page"));
        };
        let page_id = if doc::kind(parent) == "CANVAS" {
            Some(parent_id.clone())
        } else {
            let mut cursor = parent.parent_id.value().and_then(|p| p.clone());
            let mut found = None;
            while let Some(id) = cursor {
                let Some(node) = graph.node(&id) else {
                    break;
                };
                if doc::kind(node) == "CANVAS" {
                    found = Some(id);
                    break;
                }
                cursor = node.parent_id.value().and_then(|p| p.clone());
            }
            found
        };
        if page_id.is_none() {
            return Err(plain("Render parent does not belong to a page"));
        }
        let insert_index: Option<usize> = if let Some(ref rep_id) = replace_id {
            let pos = parent
                .child_ids
                .value()
                .and_then(|ids| ids.iter().position(|id| id == rep_id));
            match pos {
                Some(idx) => Some(idx),
                None => {
                    return Err(plain(
                        "Render insertion index must be a non-negative integer",
                    ));
                }
            }
        } else if let Some(idx) = insert_index_arg {
            if !idx.is_finite() || idx.fract() != 0.0 || idx < 0.0 {
                return Err(plain(
                    "Render insertion index must be a non-negative integer",
                ));
            }
            Some(idx as usize)
        } else {
            None
        };
        let x = x_arg.or_else(|| replacement.and_then(|n| n.x.value().copied()));
        let y = y_arg.or_else(|| replacement.and_then(|n| n.y.value().copied()));

        doc.graph_mut()
            .assert_child_placement(&parent_id, "render")
            .map_err(|e| plain(core_editor::error::message_text(&e).to_owned()))?;

        let sandbox = js_sandbox::Sandbox::new(js_sandbox::Limits::default())
            .map_err(|e| Error::Decline(format!("render sandbox: {e}")))?;
        let reply_text = core_editor::e10::render_design_jsx_reply(
            &sandbox,
            jsx,
            std::time::Duration::from_secs(30),
        )
        .map_err(|e| plain(core_editor::error::message_text(&e).to_owned()))?;
        let reply_units: Vec<u16> = reply_text.encode_utf16().collect();
        let reply = js_json::parse(&reply_units)
            .ok_or_else(|| Error::Decline("render reply parse".into()))?;
        let js_json::Json::Obj(entries) = &reply else {
            return Err(Error::Decline("render reply was not an object".into()));
        };
        fn find_key<'a>(
            entries: &'a [(Vec<u16>, js_json::Json)],
            key: &str,
        ) -> Option<&'a js_json::Json> {
            entries
                .iter()
                .find(|(k, _)| String::from_utf16(k).is_ok_and(|s| s == key))
                .map(|(_, v)| v)
        }
        let Some(js_json::Json::Obj(ok_entries)) = find_key(entries, "ok") else {
            return Err(Error::Decline("render reply missing ok payload".into()));
        };
        let Some(tree_json) = find_key(ok_entries, "tree") else {
            return Err(plain("JSX must return a Figma element (Frame, Text, etc)"));
        };
        let Some(tree) = design_jsx::renderer::tree_from_json(tree_json) else {
            return Err(plain("JSX must return a Figma element (Frame, Text, etc)"));
        };
        let mut helper_warnings = Vec::new();
        if let Some(js_json::Json::Arr(items)) = find_key(ok_entries, "warnings") {
            for item in items {
                if let js_json::Json::Str(units) = item {
                    helper_warnings.push(String::from_utf16_lossy(units));
                }
            }
        }

        let results = design_jsx::renderer::render_roots_fresh(
            &core_editor::e10::RenderArtworkHost,
            doc.graph_mut(),
            &tree,
            &design_jsx::renderer::RenderOptions {
                parent_id: Some(parent_id.clone()),
                x,
                y,
                defer_layout: true,
                ..Default::default()
            },
            &mut |graph| core_editor::edit_scope::fresh_read_graph(graph),
        )
        .map_err(|e| plain(core_editor::error::message_text(&e).to_owned()))?;
        if results.is_empty() {
            return Err(plain("JSX must return a Figma element (Frame, Text, etc)"));
        }
        rpc::fresh_read_cli_tool(doc).map_err(Error::Decline)?;
        // `renderJSX` collects prop warnings on the graph as it renders, before
        // `finishRenderPlacement` inserts the roots and deletes the replaced layer.
        let prop_warnings = design_jsx::warnings::unsupported_prop_warnings(doc.graph(), &tree)
            .map_err(|e| plain(core_editor::error::message_text(&e).to_owned()))?;

        if let Some(idx) = insert_index {
            for (offset, res) in results.iter().enumerate() {
                doc.graph_mut()
                    .insert_child_at(
                        &JsString::from(res.id.as_str()),
                        &parent_id,
                        (idx + offset) as f64,
                    )
                    .map_err(|e| plain(core_editor::error::message_text(&e).to_owned()))?;
            }
        }
        if let Some(ref rep_id) = replace_id {
            doc.graph_mut()
                .delete_node(rep_id)
                .map_err(|e| plain(core_editor::error::message_text(&e).to_owned()))?;
        }
        rpc::fresh_read_cli_tool(doc).map_err(Error::Decline)?;
        let root_ids: Vec<JsString> = results
            .iter()
            .map(|r| JsString::from(r.id.as_str()))
            .collect();
        // `finishRenderPlacement` lays the roots out; `editDocument`'s post-step sizes the text
        // afterwards and the next fresh read lays out what that moved. Its estimate fallback
        // measures with the session's loaded faces, as TS's process font manager does.
        core_editor::e9::layout_authored_nodes(doc.graph_mut(), &root_ids)
            .map_err(|e| Error::Decline(format!("render layout: {e}")))?;

        let first = &results[0];
        let mut warnings = Vec::new();
        for w in prop_warnings
            .into_iter()
            .chain(helper_warnings)
            .chain(first.warnings.iter().cloned())
        {
            if !warnings.contains(&w) {
                warnings.push(w);
            }
        }
        let mut response = serde_json::Map::new();
        response.insert("id".into(), Value::String(first.id.clone()));
        response.insert("name".into(), Value::String(first.name.clone()));
        response.insert("type".into(), Value::String(first.node_type.clone()));
        response.insert(
            "children".into(),
            Value::Array(first.child_ids.iter().cloned().map(Value::String).collect()),
        );
        if !warnings.is_empty() {
            response.insert(
                "warnings".into(),
                Value::Array(warnings.into_iter().map(Value::String).collect()),
            );
        }
        if results.len() > 1 {
            response.insert(
                "siblings".into(),
                Value::Array(
                    results[1..]
                        .iter()
                        .map(|r| {
                            serde_json::json!({
                                "id": r.id,
                                "name": r.name,
                                "type": r.node_type,
                            })
                        })
                        .collect(),
                ),
            );
        }
        Ok(Value::Object(response))
    })();
    match result {
        Ok(value) => {
            rpc::finish_cli_tool(doc).map_err(Error::Decline)?;
            Ok(value)
        }
        Err(error) => {
            rpc::fail_cli_tool(doc);
            Err(error)
        }
    }
}

fn diff_files(ctx: &Ctx, out: &mut Out) -> R {
    let depth = match ctx.some("depth") {
        Some(depth) => {
            let n = js_number(&depth);
            if !(n.is_finite() && n.fract() == 0.0 && n >= 0.0) {
                return Ok(Outcome::Fail(
                    format!("--depth must be a non-negative integer, got \"{depth}\""),
                    2,
                ));
            }
            n
        }
        None => f64::INFINITY,
    };
    let mut before = open_document(&ctx.str("before").unwrap_or_default())?;
    before.load_all().map_err(Error::Decline)?;
    let mut after = open_document(&ctx.str("after").unwrap_or_default())?;
    after.load_all().map_err(Error::Decline)?;
    let page = ctx.some("page");
    let options = core_diff_documents::DiffOptions { page, depth };
    let result = core_diff_documents::diff_documents(before.graph(), after.graph(), &options)
        .map_err(|error| Error::Decline(format!("diff: {error}")))?;
    if let Some(page) = &options.page
        && result.pages.is_empty()
    {
        return Ok(Outcome::Fail(
            format!("Neither document has a page named \"{page}\""),
            2,
        ));
    }
    if ctx.flag("json") {
        out.json(&result.to_json());
    } else if !result.changed {
        out.line("✓ Documents match");
    } else {
        for page in &result.pages {
            if let Some(diff) = &page.diff {
                out.line(diff);
            } else if page.status != "unchanged" {
                out.err_line(&format!("Page \"{}\" {}", page.name, page.status));
            }
        }
    }
    Ok(Outcome::Exit(if result.changed { 1 } else { 0 }))
}

/// `FileSystemLibraryCatalog.listLibraries`: the catalog's summaries, `[]` when it has no
/// `libraries.json`. A file is checked against `librarySummarySchema`; unknown keys are dropped
/// and the schema's own key order is kept.
fn read_library_summaries(root: &Path) -> Result<Vec<Value>, Error> {
    let index = root.join("libraries.json");
    if !index.exists() {
        return Ok(Vec::new());
    }
    let bytes = fsx::read(&index.to_string_lossy()).map_err(fs_error)?;
    let parsed: Value = serde_json::from_slice(&bytes).map_err(|error| {
        plain(format!(
            "Invalid library catalog file libraries.json: {error}"
        ))
    })?;
    let Value::Array(items) = parsed else {
        return Err(plain(
            "Invalid library catalog file libraries.json: Expected array",
        ));
    };
    items
        .iter()
        .map(|item| {
            library_summary(item).map_err(|reason| {
                plain(format!(
                    "Invalid library catalog file libraries.json: {reason}"
                ))
            })
        })
        .collect()
}

fn fs_error(error: FsError) -> Error {
    match error {
        FsError::Known(message) => plain(message),
        FsError::Unknown(reason) => Error::Decline(reason),
    }
}

/// `librarySummarySchema` over one catalog entry: the five fields, in schema order.
fn library_summary(value: &Value) -> Result<Value, String> {
    let Value::Object(entries) = value else {
        return Err("Expected object".to_owned());
    };
    let text = |key: &str| match entries.get(key) {
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) => Err(format!("{key}: Invalid type: Expected string")),
        None => Err(format!(
            "{key}: Invalid type: Expected string but received undefined"
        )),
    };
    let asset_count = match entries.get("assetCount") {
        Some(Value::Number(number))
            if number
                .as_f64()
                .is_some_and(|n| n >= 0.0 && n.fract() == 0.0) =>
        {
            number.clone()
        }
        Some(_) => {
            return Err("assetCount: Invalid type: Expected number".to_owned());
        }
        None => {
            return Err(
                "assetCount: Invalid type: Expected number but received undefined".to_owned(),
            );
        }
    };
    let mut summary = serde_json::Map::new();
    summary.insert("libraryId".into(), Value::String(text("libraryId")?));
    summary.insert("name".into(), Value::String(text("name")?));
    summary.insert(
        "latestRevisionId".into(),
        Value::String(text("latestRevisionId")?),
    );
    summary.insert("publishedAt".into(), Value::String(text("publishedAt")?));
    summary.insert("assetCount".into(), Value::Number(asset_count));
    Ok(Value::Object(summary))
}

fn libraries_list(ctx: &Ctx, out: &mut Out) -> R {
    let root = ctx.str("root").unwrap_or_default();
    let libraries = read_library_summaries(Path::new(&root))?;
    if ctx.flag("json") {
        out.json(&Value::Array(libraries));
        return Ok(Outcome::Exit(0));
    }
    let items: Vec<(String, Vec<(String, String)>)> = libraries
        .iter()
        .map(|library| {
            let field = |key: &str| library[key].as_str().unwrap_or_default().to_owned();
            (
                format!("{} ({})", field("name"), field("libraryId")),
                vec![
                    ("revision".to_owned(), field("latestRevisionId")),
                    ("assets".to_owned(), library["assetCount"].to_string()),
                    ("published".to_owned(), field("publishedAt")),
                ],
            )
        })
        .collect();
    out.line("");
    out.line(&format!("  {} component libraries", libraries.len()));
    out.line("");
    out.line(&fmt_list(&items, true));
    out.line("");
    Ok(Outcome::Exit(0))
}

/// `writeFileAtomic` after `mkdir -p`, for one catalog file.
fn write_catalog_json(root: &Path, relative: &str, value: &Value) -> Result<(), Error> {
    let path = catalog_path(root, relative)?;
    if let Some(parent) = path.parent() {
        fsx::mkdir_recursive(parent).map_err(fs_error)?;
    }
    fsx::replace_file_atomic(&path, jsjson::pretty(value).as_bytes()).map_err(fs_error)
}

/// `FileSystemLibraryCatalog.#path`: no `..` segment and nothing outside the root.
fn catalog_path(root: &Path, relative: &str) -> Result<std::path::PathBuf, Error> {
    if relative.split(['/', '\\']).any(|segment| segment == "..") {
        return Err(plain("Invalid catalog path"));
    }
    Ok(root.join(relative))
}

/// The asset key a component already publishes under (`existingAssetKey`).
fn existing_asset_key(node: &SceneNode) -> Option<String> {
    let value = |field: &Field<Option<JsString>>| {
        field
            .value()
            .and_then(|value| value.as_ref())
            .map(|text| String::from_utf16_lossy(&text.0))
    };
    value(&node.component_key)
        .or_else(|| value(&node.source_library_key))
        .or_else(|| value(&node.publish_id))
}

/// `normalizeAssetKey`: a valid key from a component's name.
fn normalize_asset_key(name: &str) -> String {
    let lowered = name.trim().to_lowercase();
    let mut key = String::new();
    let mut dashed = false;
    for ch in lowered.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | ':' | '/' | '-') {
            key.push(ch);
            dashed = false;
        } else if !dashed {
            key.push('-');
            dashed = true;
        }
    }
    let stripped = key.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
    let bounded: String = stripped.trim_end_matches('-').chars().take(240).collect();
    if bounded.is_empty() {
        "component".to_owned()
    } else {
        bounded
    }
}

/// `ensureLibraryAssetKeys`: each publishable component without a key takes one from its name,
/// distinct from every key the document already uses.
fn ensure_library_asset_keys(graph: &mut Graph) -> Result<Vec<(JsString, String, bool)>, Error> {
    let mut roots: Vec<JsString> = Vec::new();
    for node in graph.nodes() {
        let kind = node.type_.value();
        if !matches!(
            kind,
            Some(NodeType::Component) | Some(NodeType::ComponentSet)
        ) {
            continue;
        }
        if node
            .library_source
            .value()
            .and_then(|source| source.as_ref())
            .is_some_and(|source| source.read_only)
        {
            continue;
        }
        let parent_is_set = node
            .parent_id
            .value()
            .and_then(|parent| parent.as_ref())
            .filter(|parent| !parent.0.is_empty())
            .and_then(|parent| graph.node(parent))
            .is_some_and(|parent| parent.type_.value() == Some(&NodeType::ComponentSet));
        if parent_is_set {
            continue;
        }
        if let Some(id) = node.id.value() {
            roots.push(id.clone());
        }
    }
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    for node in graph.nodes() {
        if matches!(
            node.type_.value(),
            Some(NodeType::Component) | Some(NodeType::ComponentSet)
        ) && let Some(key) = existing_asset_key(node)
            && core_library::identity::is_valid_asset_key(&key)
        {
            used.insert(key);
        }
    }
    let mut assigned = Vec::new();
    for id in roots {
        if let Some(key) = graph
            .node(&id)
            .and_then(existing_asset_key)
            .filter(|key| core_library::identity::is_valid_asset_key(key))
        {
            assigned.push((id, key, true));
            continue;
        }
        let name = graph
            .node(&id)
            .and_then(|node| node.name.value())
            .map(|name| String::from_utf16_lossy(&name.0))
            .unwrap_or_default();
        let base = normalize_asset_key(&name);
        let mut key = base.clone();
        let mut suffix = 2;
        while used.contains(&key) {
            key = format!("{base}-{suffix}");
            suffix += 1;
        }
        used.insert(key.clone());
        graph
            .update_node(
                &id,
                scene_graph::types::NodePatch(vec![scene_graph::types::NodeField::Componentkey(
                    scene_graph::types::Slot::Value(Some(JsString::from(key.as_str()))),
                )]),
            )
            .map_err(plain)?;
        assigned.push((id, key, false));
    }
    Ok(assigned)
}

/// `new Date().toISOString()`.
pub(crate) fn iso_now() -> String {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = elapsed.as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let day = seconds.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day_of_month = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day_of_month:02}T{:02}:{:02}:{:02}.{:03}Z",
        day / 3_600,
        (day % 3_600) / 60,
        day % 60,
        elapsed.subsec_millis()
    )
}

fn libraries_publish(ctx: &Ctx, out: &mut Out) -> R {
    let file = js_resolve(&ctx.str("file").unwrap_or_default());
    if ctx.flag("write") && !file.to_lowercase().ends_with(".fig") {
        return Err(plain("--write saves asset keys only to a .fig source"));
    }
    let root = ctx.str("root").unwrap_or_default();
    let library_id = ctx.str("id").unwrap_or_default();
    let name = ctx.str("name").unwrap_or_default();
    let description = ctx.str("description").unwrap_or_default();
    let previous = ctx.str("previous").unwrap_or_default();
    let mut doc = open_document(&file)?;
    doc.load_all()
        .map_err(|error| Error::Decline(format!("libraries publish page load: {error}")))?;
    if ctx.flag("write") {
        // Preflight the write before any catalog file exists: a decline after the revision was
        // stored would fall back to the original and publish a second time. The write runs with
        // TS's `withFigExportRuntime` runtime: the process font host when one is installed, else
        // the empty font manager a CLI process starts with (shaping returns no glyphs, no digests).
        let (shaper, digests) = core_export::fig_write_runtime(core_font_host::shared());
        let digests = digests(doc.graph());
        if let Err(error) = core_editor::e9::write_document_bytes_with_preview(
            doc.graph_mut(),
            "fig",
            None,
            None,
            Some(&*shaper),
            None,
            Some(digests),
        ) {
            fsx::ensure_write_target(Path::new(&file)).map_err(fs_error)?;
            return Err(Error::Decline(format!("fig write: {error}")));
        }
    }
    // A component without an asset key takes the one its name gives; `--write` keeps it in the
    // source, so renaming the component later does not change its identity across revisions.
    let assigned = ensure_library_asset_keys(doc.graph_mut())?;
    let fresh = assigned.iter().filter(|(_, _, existing)| !existing).count();
    let current = read_library_summaries(Path::new(&root))?
        .into_iter()
        .find(|summary| summary["libraryId"].as_str() == Some(library_id.as_str()))
        .and_then(|summary| summary["latestRevisionId"].as_str().map(str::to_owned));
    let expected = (!previous.is_empty()).then(|| previous.clone());
    if expected != current {
        return Err(plain(
            "Library revision conflict: latest revision has changed",
        ));
    }
    let catalog = Path::new(&root);
    let manifest_in = JsValue::Undefined;
    let serialized =
        core_library::stored::serialize_typed_revision(&manifest_in, doc.graph()).map_err(plain)?;
    let graph_value = core_library::stored::own(&serialized, "graph").unwrap_or(JsValue::Undefined);
    let mut input = js_value::JsObject::new();
    input.insert(
        "libraryId",
        JsValue::String(library_id.encode_utf16().collect()),
    );
    input.insert("name", JsValue::String(name.encode_utf16().collect()));
    input.insert("graph", graph_value);
    input.insert(
        "description",
        JsValue::String(description.encode_utf16().collect()),
    );
    input.insert(
        "publishedAt",
        JsValue::String(iso_now().encode_utf16().collect()),
    );
    input.insert(
        "previousRevisionId",
        if previous.is_empty() {
            JsValue::Null
        } else {
            JsValue::String(previous.encode_utf16().collect())
        },
    );
    let (manifest, snapshot) =
        core_library::create::create_revision(&JsValue::Object(input)).map_err(plain)?;
    let revision =
        core_library::stored::serialize_typed_revision(&manifest, &snapshot).map_err(plain)?;
    store_revision(catalog, &library_id, &manifest, &revision)?;
    let revision_id = manifest_text(&manifest, "revisionId");
    let manifest_name = manifest_text(&manifest, "name");
    // Only once published: a failed publication leaves the source as it was.
    if ctx.flag("write") && fresh > 0 {
        write_document_file(&mut doc, Path::new(&file), "fig", None, out)?;
    }
    if ctx.flag("json") {
        out.json(&json_stringify(&manifest));
        return Ok(Outcome::Exit(0));
    }
    if fresh > 0 {
        let one = fresh == 1;
        out.line(&if ctx.flag("write") {
            format!(
                "✓ Saved {fresh} new asset key{} to {file}",
                if one { "" } else { "s" }
            )
        } else {
            format!(
                "{fresh} {} took asset keys from {} names; pass --write to keep {} in {file}",
                if one { "component" } else { "components" },
                if one { "its name" } else { "their" },
                if one { "it" } else { "them" }
            )
        });
    }
    out.line(&format!("✓ Published {manifest_name} @ {revision_id}"));
    Ok(Outcome::Exit(0))
}

/// Writes a created revision and its catalog entries; returns the library summary.
fn store_revision(
    catalog: &Path,
    library_id: &str,
    manifest: &JsValue,
    revision: &JsValue,
) -> Result<Value, Error> {
    let decoded = core_library::revision::deserialize_revision(revision).map_err(plain)?;
    core_library::validate::validate_revision(revision, &decoded).map_err(plain)?;
    let ordered = core_library::stored::nodes_in_construction_order(revision);
    let stored = core_library::stored::encode_stored_value(&ordered).map_err(plain)?;
    let revision_id = manifest_text(manifest, "revisionId");
    let published_at = manifest_text(manifest, "publishedAt");
    let assets = match core_library::stored::own(manifest, "assets") {
        Some(JsValue::Array(items)) => items.len(),
        _ => 0,
    };
    write_catalog_json(
        catalog,
        &format!("{library_id}/revisions/{revision_id}.json"),
        &json_stringify(&stored),
    )?;
    let mut summary = serde_json::Map::new();
    summary.insert("libraryId".into(), Value::String(library_id.to_owned()));
    summary.insert(
        "name".into(),
        Value::String(manifest_text(manifest, "name")),
    );
    summary.insert("latestRevisionId".into(), Value::String(revision_id));
    summary.insert("publishedAt".into(), Value::String(published_at));
    summary.insert("assetCount".into(), Value::from(assets));
    let summary = Value::Object(summary);
    write_catalog_json(
        catalog,
        &format!("{library_id}/manifest.json"),
        &serde_json::json!({"schemaVersion": 1, "summary": summary.clone()}),
    )?;
    let mut summaries: Vec<Value> = read_library_summaries(catalog)?
        .into_iter()
        .filter(|item| item["libraryId"].as_str() != Some(library_id))
        .collect();
    summaries.push(summary.clone());
    summaries.sort_by(|left, right| {
        let text = |value: &Value| value["name"].as_str().unwrap_or_default().to_lowercase();
        text(left).cmp(&text(right))
    });
    write_catalog_json(catalog, "libraries.json", &Value::Array(summaries))?;
    Ok(summary)
}

fn libraries_seed(ctx: &Ctx, out: &mut Out) -> R {
    let root = ctx.str("root").unwrap_or_default();
    let catalog = Path::new(&root);
    let existing = read_library_summaries(catalog)?;
    if let Some(current) = existing
        .iter()
        .find(|item| item["libraryId"].as_str() == Some(core_library::builtin::BUILTIN_LIBRARY_ID))
    {
        if ctx.flag("json") {
            out.json(&with_seeded(current, false));
        } else {
            out.line(&format!("✓ Pairdraw Basics already in {root}"));
        }
        return Ok(Outcome::Exit(0));
    }
    let (graph, roots) = core_library::builtin::build_basics_graph().map_err(plain)?;
    let serialized = core_library::stored::serialize_typed_revision(&JsValue::Undefined, &graph)
        .map_err(plain)?;
    let graph_value = core_library::stored::own(&serialized, "graph").unwrap_or(JsValue::Undefined);
    let mut input = js_value::JsObject::new();
    let builtin = core_library::builtin::BUILTIN_LIBRARY_ID;
    input.insert(
        "libraryId",
        JsValue::String(builtin.encode_utf16().collect()),
    );
    input.insert(
        "name",
        JsValue::String(
            core_library::builtin::BUILTIN_LIBRARY_NAME
                .encode_utf16()
                .collect(),
        ),
    );
    input.insert("graph", graph_value);
    input.insert(
        "description",
        JsValue::String(
            core_library::builtin::BUILTIN_LIBRARY_DESCRIPTION
                .encode_utf16()
                .collect(),
        ),
    );
    input.insert(
        "publishedAt",
        JsValue::String(
            core_library::builtin::BUILTIN_LIBRARY_PUBLISHED_AT
                .encode_utf16()
                .collect(),
        ),
    );
    input.insert("previousRevisionId", JsValue::Null);
    input.insert(
        "assetNodeIds",
        JsValue::Array(
            roots
                .iter()
                .map(|id| JsValue::String(id.0.clone()))
                .collect(),
        ),
    );
    // TS's `new SceneGraph()` for the snapshot shares the process-wide id counter the source
    // graph already drew from, so its ids continue after the source's nodes.
    let start = graph.nodes().count() as u64 + 1;
    let (manifest, snapshot) =
        core_library::create::create_revision_after(&JsValue::Object(input), start)
            .map_err(plain)?;
    let revision =
        core_library::stored::serialize_typed_revision(&manifest, &snapshot).map_err(plain)?;
    store_revision(catalog, builtin, &manifest, &revision)?;
    if ctx.flag("json") {
        out.json(&with_seeded(&json_stringify(&manifest), true));
    } else {
        out.line(&format!(
            "✓ Seeded Pairdraw Basics @ {}",
            manifest_text(&manifest, "revisionId")
        ));
    }
    Ok(Outcome::Exit(0))
}

/// `{ seeded, ...value }`, the seed command's JSON answer.
fn with_seeded(value: &Value, seeded: bool) -> Value {
    let mut merged = serde_json::Map::new();
    merged.insert("seeded".into(), Value::Bool(seeded));
    if let Value::Object(entries) = value {
        for (key, entry) in entries {
            merged.insert(key.clone(), entry.clone());
        }
    }
    Value::Object(merged)
}

/// A plain JS value as serde JSON; every value the catalog writes is plain.
fn js_to_serde(value: &JsValue) -> Value {
    crate::jsjson::parse(&js_value::to_marker_json(value)).unwrap_or(Value::Null)
}

/// `JSON.stringify(value)`'s shape for the plain values a catalog writes: an `undefined` object
/// value is dropped and an `undefined` array item becomes `null`.
fn json_stringify(value: &JsValue) -> Value {
    drop_undefined(&js_to_serde(value)).unwrap_or(Value::Null)
}

fn drop_undefined(value: &Value) -> Option<Value> {
    match value {
        Value::Object(map)
            if map.len() == 1 && map.get("$undefined") == Some(&Value::Bool(true)) =>
        {
            None
        }
        Value::Array(items) => Some(Value::Array(
            items
                .iter()
                .map(|item| drop_undefined(item).unwrap_or(Value::Null))
                .collect(),
        )),
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, item) in map {
                if let Some(kept) = drop_undefined(item) {
                    out.insert(key.clone(), kept);
                }
            }
            Some(Value::Object(out))
        }
        other => Some(other.clone()),
    }
}

/// One text field of the create manifest, as a string.
fn manifest_text(manifest: &JsValue, key: &str) -> String {
    match core_library::stored::own(manifest, key) {
        Some(JsValue::String(text)) => String::from_utf16_lossy(&text),
        _ => String::new(),
    }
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

/// One line typed into `pairdraw shell` (`shell/parse.ts`).
enum ShellCommand {
    Empty,
    Tools,
    Help(Option<String>),
    Save(Option<String>),
    Preview(Option<String>),
    Exit,
    Call {
        name: String,
        args: serde_json::Map<String, Value>,
    },
}

/// The argument written inside `name(…)`, or after the name and a space.
fn shell_argument(rest: &str) -> &str {
    let trimmed = rest.trim();
    if trimmed.starts_with('(') && trimmed.ends_with(')') {
        trimmed[1..trimmed.len() - 1].trim()
    } else {
        trimmed
    }
}

/// A single string argument: a JSON string such as `"out.fig"`, or a bare word.
fn shell_string(source: &str) -> Result<Option<String>, String> {
    if source.is_empty() {
        return Ok(None);
    }
    if let Ok(Value::String(text)) = serde_json::from_str::<Value>(source) {
        return Ok(Some(text));
    }
    if source.starts_with(['"', '\'', '(']) || source.chars().any(char::is_whitespace) {
        return Err(format!(
            "Expected one path or name in double quotes, got {source}"
        ));
    }
    Ok(Some(source.to_owned()))
}

fn parse_shell_line(line: &str) -> Result<ShellCommand, String> {
    let text = line.trim().trim_end_matches(';').trim();
    if text.is_empty() || text.starts_with('#') || text.starts_with("//") {
        return Ok(ShellCommand::Empty);
    }
    let stripped = text.strip_prefix('.').unwrap_or(text);
    let name_len = stripped
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(stripped.len());
    let name = &stripped[..name_len];
    if name.is_empty()
        || !name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    {
        return Err(format!("Cannot read \"{text}\". Type help for the syntax."));
    }
    let source = shell_argument(&stripped[name_len..]);
    Ok(match name {
        "help" => ShellCommand::Help(shell_string(source)?),
        "tools" => ShellCommand::Tools,
        "save" => ShellCommand::Save(shell_string(source)?),
        "preview" => ShellCommand::Preview(shell_string(source)?),
        "exit" | "quit" => ShellCommand::Exit,
        _ => {
            let args = match source.trim() {
                "" => serde_json::Map::new(),
                text => match serde_json::from_str::<Value>(text) {
                    Ok(Value::Object(map)) => map,
                    _ => return Err("Tool arguments must be a JSON object".into()),
                },
            };
            ShellCommand::Call {
                name: name.to_owned(),
                args,
            }
        }
    })
}

/// `completeName` (`commands/shell.ts`): the built-ins with `(` and the tools' names, in the
/// original's order.
fn shell_completions() -> Vec<String> {
    let mut names: Vec<String> = ["help", "tools", "save", "preview", "exit", "quit"]
        .iter()
        .map(|name| format!("{name}("))
        .collect();
    names.extend(
        spec::tools()
            .iter()
            .filter_map(|tool| tool["name"].as_str().map(str::to_owned)),
    );
    names
}

/// `Shell.leave`: with unsaved changes an interactive shell warns once and refuses; the same ask
/// again, with no command between, discards them.
fn shell_leave(unsaved: bool, interactive: bool, leave_requested: &Cell<bool>, how: &str) -> bool {
    if !unsaved || !interactive || leave_requested.get() {
        return true;
    }
    leave_requested.set(true);
    let again = if how == "exit()" {
        "run exit()".to_owned()
    } else {
        format!("press {how}")
    };
    eprintln!("⚠ Unsaved changes. Run save() first, or {again} again to discard them.");
    false
}

/// `pairdraw shell <file>`: one document opened once, tools run line by line from stdin
/// (`shell/run.ts`). A terminal gets the original's banner and prompt (`createInterface` with
/// `terminal: true`), Tab completion over the command and tool names, Ctrl+C on a half-typed
/// line clearing it and on an empty line leaving, and Ctrl+D ending the input.
/// Renders the page preview `export_image` gives for `{format: "PNG", scale}`.
pub(crate) fn preview_render(doc: &mut Doc, scale: f64) -> Result<Vec<u8>, String> {
    // `headlessPreview`: `freshRead` flushes pending layout, then `export_image` runs in
    // `editDocument` (font readiness, text sizing and component sync on its impact).
    crate::rpc::flush_tool_pending_layout(doc);
    rpc::begin_cli_tool(doc);
    let rendered = (|| -> Result<Vec<u8>, String> {
        let page = doc
            .pages()
            .first()
            .and_then(|page| page.id.value().cloned())
            .ok_or_else(|| "No visible nodes to export".to_owned())?;
        let node_ids: Vec<JsString> = doc
            .graph()
            .node(&page)
            .map(|node| {
                doc::children(node)
                    .iter()
                    .filter(|id| {
                        doc.graph()
                            .node(id)
                            .and_then(|node| node.type_.value().copied())
                            != Some(NodeType::Slice)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let format = core_export::raster_format("PNG")
            .ok_or_else(|| "Unsupported image format: PNG".to_owned())?;
        let image = core_export::export_image(
            doc.graph_mut(),
            &page,
            &node_ids,
            format,
            scale,
            1280.0,
            None,
        )?;
        Ok(image.bytes)
    })();
    match rendered {
        Ok(bytes) => {
            rpc::finish_cli_tool(doc)?;
            Ok(bytes)
        }
        Err(error) => {
            rpc::fail_cli_tool(doc);
            Err(error)
        }
    }
}

/// `writePreview`: writes the PNG at the resolved path and returns it.
fn write_preview(path: &str, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    let output = resolve_path(Path::new(path));
    fsx::replace_file_atomic(&output, bytes).map_err(|error| match error {
        FsError::Known(message) => message,
        FsError::Unknown(reason) => reason,
    })?;
    Ok(output)
}

fn shell(ctx: &Ctx, out: &mut Out) -> R {
    let scale = preview_scale(ctx)?;
    let preview_output = ctx.some("preview-output");
    let file = file_arg(ctx);
    if file.is_none() && ctx.flag("output") {
        return Err(plain(
            "--output needs a document file; in the running app, use save(\"path.fig\")",
        ));
    }
    let mut session = Session::open(ctx)?;
    let interactive = fsx::stdin_is_terminal();
    let unsaved = Rc::new(Cell::new(false));
    let leave_requested = Rc::new(Cell::new(false));
    let lines: Box<dyn Iterator<Item = String>> = if interactive {
        let label = file.as_deref().map_or("app", |file| {
            let name = Path::new(file).file_name();
            name.and_then(|name| name.to_str()).unwrap_or(file)
        });
        let label = label.to_owned();
        out.stream = true;
        // `dim()` from picocolors: no escape codes once NO_COLOR is set.
        let banner = format!("Opened {label}. Type help() for commands, exit() to leave.");
        if std::env::var_os("NO_COLOR").is_some() {
            out.line(&banner);
        } else {
            out.line(&format!("\x1b[2m{banner}\x1b[0m"));
        }
        let names = Rc::new(shell_completions());
        let prompt = format!("{label}> ");
        let unsaved = Rc::clone(&unsaved);
        let leave_requested = Rc::clone(&leave_requested);
        Box::new(std::iter::from_fn(move || {
            loop {
                match shell_terminal::read_line(&prompt, &names) {
                    shell_terminal::TerminalInput::Line(line) => return Some(line),
                    // Ctrl+C on an empty line: rustyline ended the line; ask to leave.
                    shell_terminal::TerminalInput::Interrupted => {
                        if shell_leave(unsaved.get(), interactive, &leave_requested, "Ctrl+C") {
                            return None;
                        }
                    }
                    // Ctrl+D on an empty line ends the input; its newline is written.
                    shell_terminal::TerminalInput::Eof => {
                        if shell_leave(unsaved.get(), interactive, &leave_requested, "Ctrl+D") {
                            return None;
                        }
                    }
                    shell_terminal::TerminalInput::Error(message) => {
                        eprintln!("{message}");
                        return None;
                    }
                }
            }
        }))
    } else {
        let input = String::from_utf8_lossy(&fsx::read_stdin().map_err(|error| match error {
            FsError::Known(message) => plain(message),
            FsError::Unknown(reason) => Error::Decline(reason),
        })?)
        .into_owned();
        Box::new(
            input
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
                .into_iter(),
        )
    };
    let mut failures = 0usize;
    for line in lines {
        // TS awaits each shell line from its async input stream; that await lets the `.pen`
        // read's pending per-node font demands settle before the command runs.
        core_font_host::settle_pen_demands_now();
        let command = match parse_shell_line(&line) {
            Ok(command) => command,
            Err(message) => {
                failures += 1;
                out.err_line(&format!("✗ {message}"));
                continue;
            }
        };
        if let ShellCommand::Exit = command {
            if shell_leave(unsaved.get(), interactive, &leave_requested, "exit()") {
                break;
            }
            continue;
        }
        // A command between two asks resets the leave request.
        if !matches!(command, ShellCommand::Empty) {
            leave_requested.set(false);
        }
        match command {
            ShellCommand::Empty => {}
            ShellCommand::Exit => {}
            ShellCommand::Tools => {
                tool_list(ctx, out)?;
            }
            ShellCommand::Help(topic) => match topic {
                Some(name) => {
                    let Some(def) = spec::tools()
                        .iter()
                        .find(|tool| tool["name"].as_str() == Some(&name))
                    else {
                        failures += 1;
                        out.err_line(&format!(
                            "Unknown tool \"{name}\". Run `pairdraw tool list` to see tools."
                        ));
                        continue;
                    };
                    out.line("");
                    out.line(&fmt_list(
                        &[(
                            format!("[tool] \"{}\"", def["name"].as_str().unwrap_or("")),
                            vec![(
                                "about".into(),
                                def["description"].as_str().unwrap_or("").into(),
                            )],
                        )],
                        true,
                    ));
                    out.line("");
                }
                None => {
                    out.line(&fmt_list(
                        &[
                            (
                                "<tool> {\"arg\": \"value\"}".into(),
                                vec![("".into(), "run a tool".into())],
                            ),
                            ("tools()".into(), vec![("".into(), "list the tools".into())]),
                            (
                                "save(\"path.fig\")".into(),
                                vec![("".into(), "save the document".into())],
                            ),
                            (
                                "preview()".into(),
                                vec![(
                                    "".into(),
                                    "write a PNG of the current page; preview(\"path.png\")".into(),
                                )],
                            ),
                            ("exit()".into(), vec![("".into(), "leave the shell".into())]),
                        ],
                        true,
                    ));
                }
            },
            ShellCommand::Save(path) => {
                let target = path.or_else(|| ctx.some("output")).or_else(|| file.clone());
                let fig = target.as_ref().is_none_or(|target| {
                    let extension = Path::new(target).extension();
                    extension.is_some_and(|extension| extension.eq_ignore_ascii_case("fig"))
                });
                if !fig {
                    let target = target.unwrap_or_default();
                    let stem = Path::new(&target).file_stem();
                    failures += 1;
                    out.err_line(&format!(
                        "✗ save() writes a .fig file; pass a path such as save(\"{}.fig\")",
                        stem.and_then(|stem| stem.to_str()).unwrap_or("design")
                    ));
                    continue;
                }
                let resolved = target.as_ref().map(|path| resolve_path(Path::new(path)));
                match session.save(resolved.as_deref(), out) {
                    Ok(()) => {
                        unsaved.set(false);
                        out.err_line(&match target {
                            Some(target) => format!("✓ Saved {target}"),
                            None => "✓ Saved document".to_owned(),
                        });
                    }
                    Err(error) => {
                        failures += 1;
                        out.err_line(&format!("✗ {}", error.message()));
                    }
                }
            }
            ShellCommand::Preview(path) => {
                let target = path.or_else(|| preview_output.clone());
                let Some(target) = target else {
                    failures += 1;
                    out.err_line(
                        "✗ Pass a path, as in preview(\"page.png\"), or start with --preview-output",
                    );
                    continue;
                };
                match session
                    .preview(scale)
                    .and_then(|bytes| write_preview(&target, &bytes))
                {
                    Ok(output) => out.err_line(&format!("Preview: {}", output.display())),
                    Err(message) => {
                        failures += 1;
                        out.err_line(&format!("✗ {message}"));
                    }
                }
            }
            ShellCommand::Call { name, args } => {
                let Some(def) = spec::tools()
                    .iter()
                    .find(|tool| tool["name"].as_str() == Some(&name))
                else {
                    failures += 1;
                    out.err_line(&format!(
                        "Unknown tool \"{name}\". Type tools() to list them."
                    ));
                    continue;
                };
                if let Some((_, formats)) =
                    FILE_OUTPUT_FORMATS.iter().find(|(tool, _)| *tool == name)
                    && args.contains_key("path")
                {
                    failures += 1;
                    out.err_line(&format!(
                        "✗ {name} cannot write to \"path\" here; omit path to print the result, or write the file with `pairdraw export --format` {formats}"
                    ));
                    continue;
                }
                let value = match session.call(&name, args, false) {
                    Ok(value) => value,
                    Err(error) => {
                        failures += 1;
                        out.err_line(&format!("✗ {}", error.message()));
                        continue;
                    }
                };
                out.line(&format_tool_result(&value));
                if value.get("error").is_some_and(Value::is_string) {
                    failures += 1;
                    continue;
                }
                let effect = def["effect"].as_str().unwrap_or("");
                if matches!(effect, "write" | "create" | "modify" | "delete") {
                    unsaved.set(!session.is_app());
                    if let Some(target) = &preview_output {
                        match session
                            .preview(scale)
                            .and_then(|bytes| write_preview(target, &bytes))
                        {
                            Ok(output) => out.err_line(&format!("Preview: {}", output.display())),
                            Err(message) => {
                                out.err_line(&format!("⚠ No preview: {message}"));
                            }
                        }
                    }
                }
            }
        }
    }
    if unsaved.get() {
        out.err_line("⚠ Changes were not saved");
    }
    Ok(Outcome::Exit(if failures > 0 { 1 } else { 0 }))
}

/// `lint --list-rules`.
fn list_lint_rules(out: &mut Out) {
    let rules: Vec<_> = core_editor::e7::LINT_RULES
        .iter()
        .map(|(id, category, description)| {
            let details = [("category", category), ("description", description)];
            let details = details.map(|(name, text)| (name.to_owned(), (*text).to_owned()));
            ((*id).to_owned(), details.to_vec())
        })
        .collect();
    out.line("");
    out.line("Available rules");
    out.line("");
    out.line(&fmt_list(&rules, false));
    out.line("");
    out.line("Presets: recommended, strict, accessibility");
    out.line("");
}

fn lint(ctx: &Ctx, out: &mut Out) -> R {
    if ctx.flag("list-rules") {
        list_lint_rules(out);
        return Ok(Outcome::Exit(0));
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
    if let Some(gap) = &doc.layout_gap {
        return decline(gap.clone());
    }
    let rules = ctx.all("rule");
    let options = core_editor::e7::LintOptions {
        preset: ctx.str("preset"),
        rules: (!rules.is_empty()).then_some(rules),
        ..core_editor::e7::LintOptions::default()
    };
    let encoded = match core_editor::e7::lint(doc.graph(), &options) {
        Ok(encoded) => encoded,
        Err(error) => return Err(plain(core_editor::error::message_text(&error))),
    };
    let mut result: Value =
        crate::jsjson::parse(&encoded).map_err(|e| Error::Decline(format!("lint: {e}")))?;
    if ctx.flag("fix") {
        // `safeFixes`: every message's fix, applied as one step, then the document is laid out
        // again and written before the issues are reported again.
        let requests: Vec<Value> = result["messages"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|message| {
                let fix = message.get("fix").filter(|fix| fix.is_object())?;
                Some(serde_json::json!({
                    "nodeId": message["nodeId"],
                    "fix": fix,
                }))
            })
            .collect();
        let applied =
            rpc::run_lint_fixes(&mut doc, &Value::Array(requests)).map_err(Error::Decline)?;
        doc.relayout()
            .map_err(|e| Error::Decline(format!("layout after fixes: {e}")))?;
        let output = resolve_path(Path::new(&ctx.str("output").unwrap_or_default()));
        write_document_file(&mut doc, &output, "fig", None, out)?;
        if !ctx.flag("json") {
            out.line(&format!(
                "✓ Applied {} fixes → {}",
                crate::jsjson::number(applied),
                output.display()
            ));
        }
        let encoded = match core_editor::e7::lint(doc.graph(), &options) {
            Ok(encoded) => encoded,
            Err(error) => return decline(format!("lint: {error}")),
        };
        result =
            crate::jsjson::parse(&encoded).map_err(|e| Error::Decline(format!("lint: {e}")))?;
    }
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

/// The CLI's live font readiness query (`readFontReadiness` over the process host).
struct CmdStatusSource(Rc<std::cell::RefCell<core_font_host::FontHost>>);

impl core_font_readiness::FontStatusSource for CmdStatusSource {
    fn loaded_source(&self, family: &str, style: &str) -> Option<String> {
        self.0
            .borrow()
            .loaded_font_source(family, style)
            .map(|source| source.as_str().to_owned())
    }

    fn is_family_loaded(&self, family: &str) -> bool {
        self.0.borrow().is_family_loaded(family)
    }
}

/// `reportFontStatus` (`export/font-policy.ts`): the faces a document could not load, reported
/// as `policy` asks — a warning, a failure before anything is written, or nothing.
fn report_font_status(
    readiness: &core_font_host::FontReadiness,
    policy: &str,
    out: &mut Out,
) -> Result<(), Error> {
    if policy == "allow" {
        return Ok(());
    }
    let names: Vec<String> = readiness
        .faces
        .iter()
        .filter(|face| face.status != core_font_host::ReadinessStatus::Available)
        .map(|face| format!("{} {}", face.family, face.name))
        .collect();
    if names.is_empty() {
        return Ok(());
    }
    let message = format!("Font substitution: {}", names.join(", "));
    if policy == "strict" {
        return Err(plain(message));
    }
    out.fail(&message);
    Ok(())
}

/// `openHeadlessFigma`'s `measureDocumentText`: the process font host with `loadFonts`'s faces
/// and the document's faces resolved (providers on, as TS headless does).
pub(crate) fn prepare_tool_session(
    graph: &Graph,
) -> Result<Rc<std::cell::RefCell<core_font_host::FontHost>>, Error> {
    crate::rpc::reset_tool_pending_layout();
    let host = core_font_host::install_shared().map_err(Error::Decline)?;
    let roots = graph.get_pages(true);
    host.borrow_mut()
        .resolve_graph_fonts(graph, &roots, "", false)
        .map_err(Error::Decline)?;
    Ok(host)
}

fn convert(ctx: &Ctx, out: &mut Out) -> R {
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
    let file = require_file(file_arg(ctx))?;
    let mut doc = open_document(&file)?;
    doc.load_all()
        .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    let format = ctx
        .str("format")
        .filter(|format| !format.is_empty())
        .unwrap_or_else(|| "fig".into())
        .to_lowercase();
    // A format that lays out as it is read (`.pen`, draw.io, Mermaid) was laid out as it was
    // read, with its text measured. The output keeps those sizes, so the faces it cannot load are
    // reported and it is laid out again, as the app and raster export draw it.
    if lays_out_on_read(&file) {
        let roots = doc.graph().get_pages(true);
        let host = core_font_host::install_shared().map_err(Error::Decline)?;
        let readiness = host
            .borrow_mut()
            .resolve_graph_fonts(doc.graph(), &roots, "", false)
            .map_err(|error| Error::Decline(format!("font readiness: {error}")))?;
        report_font_status(&readiness, &policy, out)?;
        core_editor::e9::layout_authored_nodes(doc.graph_mut(), &roots)
            .map_err(|error| Error::Decline(format!("layout: {error}")))?;
    }
    let output = match ctx.some("output") {
        Some(output) => resolve_path(Path::new(&output)),
        None => default_document_output(&file, &format),
    };
    let output = output_beside_input(&output, &file);
    write_document_file(&mut doc, &output, &format, None, out)?;
    out.line(&format!("✓ Converted {file} → {}", output.display()));
    Ok(Outcome::Exit(0))
}

/// `VIDEO_EXPORT_FORMATS` in its set order, which the invalid-format message lists.
const VIDEO_FORMATS: &[&str] = &["MP4", "GIF", "WEBM"];

/// `exportViaApp`: the running app renders, and the file is written here.
fn export_via_app(ctx: &Ctx, format: &str, out: &mut Out) -> R {
    reject_node_with_page(ctx)?;
    let mut args = app::page_target(ctx)?;
    let ids = ctx.some("node").map(|id| json!([id]));
    let nothing = || plain("Nothing to export.");
    let filled = |text: &Value| {
        let text = text.as_str().filter(|text| !text.is_empty());
        text.map(ToOwned::to_owned)
    };
    let bytes = match format {
        "SVG" | "PDF" => {
            let (tool, field) = if format == "SVG" {
                ("export_svg", "svg")
            } else {
                ("export_pdf", "base64")
            };
            args.insert("name".to_owned(), tool.into());
            args.insert(
                "args".to_owned(),
                ids.map_or(json!({}), |ids| json!({ "ids": ids })),
            );
            let result = app::rpc("tool", args)?;
            let content = filled(&result[field]).ok_or_else(nothing)?;
            if format == "SVG" {
                content.into_bytes()
            } else {
                decode_base64(&content).ok_or_else(nothing)?
            }
        }
        "JSX" | "HTML" | "FIG" | "PPTX" | "STORYBOOK" => {
            return Err(plain(format!(
                "{format} export is only available in file mode right now."
            )));
        }
        _ => {
            // Without a node or a page the app exports the selection.
            let page = args.contains_key("page_id");
            match ids {
                Some(ids) => args.insert("nodeIds".to_owned(), ids),
                None if page => args.insert("scope".to_owned(), "page".into()),
                None => None,
            };
            let scale = js_number(&ctx.str("scale").unwrap_or_default());
            args.insert("scale".to_owned(), scale.into());
            args.insert("format".to_owned(), format.to_lowercase().into());
            let result = app::rpc("export", args)?;
            filled(&result["base64"])
                .and_then(|content| decode_base64(&content))
                .ok_or_else(nothing)?
        }
    };
    let output = ctx.str("output");
    let output = output.unwrap_or_else(|| format!("export.{}", format.to_lowercase()));
    write_export_file(&resolve_path(Path::new(&output)), &bytes, out)?;
    Ok(Outcome::Exit(0))
}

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
        return export_via_app(ctx, &format, out);
    };
    if format == "STORYBOOK" {
        return decline("storybook export");
    }
    // exportFromFile: the document is read, then the target checked.
    let mut doc = open_document(&file)?;
    reject_node_with_page(ctx)?;
    let page = requested_page(ctx)?;
    let page_id = require_page(&doc, &page)?;
    // `exportFromFile` refuses `--thumbnail` for every format but the rasters.
    if ctx.flag("thumbnail") && !matches!(format.as_str(), "PNG" | "JPG" | "WEBP") {
        return Err(plain(format!(
            "--thumbnail writes PNG, JPG, or WEBP, not {}.",
            format.to_lowercase()
        )));
    }
    if format == "JSX" && style == "pairdraw" {
        return export_jsx(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if format == "SVG" {
        return export_svg(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if format == "HTML" {
        return export_html(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if format == "FIG" {
        return export_fig(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if format == "TAILWIND-JSX" || (format == "JSX" && style == "tailwind") {
        return export_tailwind_jsx(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if matches!(format.as_str(), "PNG" | "JPG" | "WEBP") {
        return export_raster(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    if format == "PDF" {
        return export_pdf(ctx, &file, &mut doc, page.as_ref(), page_id.as_ref(), out);
    }
    decline(format!("export {}", format.to_lowercase()))
}

pub(crate) fn resolve_path(path: &std::path::Path) -> std::path::PathBuf {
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

/// `writeDocumentFile` on the Rust engine: the writer's warnings on stderr, then the bytes in a
/// temporary file beside the target that replaces it (a failed write names the temporary).
pub(crate) fn write_document_file(
    doc: &mut Doc,
    file: &Path,
    format: &str,
    document_name: Option<&str>,
    out: &mut Out,
) -> Result<usize, Error> {
    if format == "fig" {
        // `renderFigThumbnail` (`fig/export/setup.ts:97`): the frame the preview reports is read
        // before it draws, and `figFileExtras` runs after the records are encoded, so the
        // preview's own layout pass never reaches them.
        let pages = doc.graph().get_pages(false);
        let page = core_export::fig_thumbnail_page(doc.graph(), &pages);
        if let Some(page) = &page {
            doc.load_page(page)
                .map_err(|e| Error::Decline(format!("page load: {e}")))?;
        }
        let meta = match &page {
            Some(page) => fig_thumbnail_meta(doc.graph_mut(), page),
            None => None,
        };
        let mut warnings: Vec<String> = Vec::new();
        let mut preview = |graph: &mut scene_graph::scene::Graph| {
            fig_thumbnail_preview(graph, page.as_ref(), &mut warnings)
        };
        let written = match doc.fig_patch_target() {
            Some((session, tracker)) => {
                write_fig_patched_file(session, tracker, file, document_name, meta, &mut preview)
            }
            None => write_graph_file_preview(
                doc.graph_mut(),
                file,
                format,
                document_name,
                meta,
                Some(&mut preview),
                out,
            ),
        };
        drop(preview);
        for warning in warnings {
            out.err_line(&warning);
        }
        return written;
    }
    write_graph_file(doc.graph_mut(), file, format, document_name, None, out)
}

/// The frame a `.fig` preview reports, read before the preview draws.
fn fig_thumbnail_meta(
    graph: &mut scene_graph::scene::Graph,
    page: &scene_graph::types::JsString,
) -> Option<core_editor::e9::HeadlessThumbnail> {
    core_export::fig_thumbnail_frame(graph, page).map(|frame| core_editor::e9::HeadlessThumbnail {
        png: frame.png,
        size: frame.size,
        region: frame.region,
    })
}

/// `renderFigThumbnail` (`fig/export/setup.ts:97`) when the caller has no records to keep: the
/// preview's PNG with the frame it reports.
fn fig_thumbnail_for_page(
    graph: &mut scene_graph::scene::Graph,
    page: Option<&scene_graph::types::JsString>,
    out: &mut Out,
) -> Option<core_editor::e9::HeadlessThumbnail> {
    let (thumbnail, warning) = core_export::fig_thumbnail(graph, page?);
    if let Some(warning) = warning {
        out.err_line(&format!(
            "[.fig] Could not draw the file preview: {warning}"
        ));
    }
    thumbnail.map(|thumbnail| core_editor::e9::HeadlessThumbnail {
        png: thumbnail.png,
        size: thumbnail.size,
        region: thumbnail.region,
    })
}

/// `renderFigThumbnailPNG` (`fig/export/setup.ts:83`): the page preview's PNG after its own
/// layout pass, or `None` for the 1×1 placeholder; a renderer that fails to draw it warns
/// instead of failing the write.
fn fig_thumbnail_preview(
    graph: &mut scene_graph::scene::Graph,
    page: Option<&scene_graph::types::JsString>,
    warnings: &mut Vec<String>,
) -> Option<Vec<u8>> {
    let (thumbnail, warning) = core_export::fig_thumbnail(graph, page?);
    if let Some(warning) = warning {
        warnings.push(format!("[.fig] Could not draw the file preview: {warning}"));
    }
    thumbnail.map(|thumbnail| thumbnail.png)
}

/// [`write_document_file`] for a graph built beside the document, such as an export's subgraph.
fn write_graph_file(
    graph: &mut scene_graph::scene::Graph,
    file: &Path,
    format: &str,
    document_name: Option<&str>,
    thumbnail: Option<core_editor::e9::HeadlessThumbnail>,
    out: &mut Out,
) -> Result<usize, Error> {
    write_graph_file_preview(graph, file, format, document_name, thumbnail, None, out)
}

/// [`write_graph_file`] with a `.fig` preview that draws after the records are encoded.
fn write_graph_file_preview(
    graph: &mut scene_graph::scene::Graph,
    file: &Path,
    format: &str,
    document_name: Option<&str>,
    thumbnail: Option<core_editor::e9::HeadlessThumbnail>,
    preview: Option<&mut core_editor::e9::PreviewFn<'_>>,
    out: &mut Out,
) -> Result<usize, Error> {
    // TS `writeDocumentFile`'s fig write settles a `.pen` read's pending per-node demands before
    // `settleFontDigestMap` reads the faces (convert measured the union first, so its requests
    // are in flight); a fig export with no resolved faces leaves them for the preview.
    core_font_host::settle_pen_demands_if_armed();
    // `withFigExportRuntime`: a write of text with no saved glyphs shapes it with the process's
    // font host, exactly as the canvas draws it. A process that never installed the host (an
    // import, whose text the TS write also leaves unshaped) writes no glyphs.
    let (shaper, digests) = core_export::fig_write_runtime(core_font_host::shared());
    let (bytes, warnings) = match core_editor::e9::write_document_bytes_with_preview(
        graph,
        format,
        document_name,
        thumbnail,
        Some(&*shaper),
        preview,
        Some(digests(graph)),
    ) {
        Ok(written) => written,
        Err(error) => {
            // The original writes after encoding, so an unwritable target reports its file
            // error even where this writer has not caught up yet.
            fsx::ensure_write_target(file).map_err(|target| match target {
                FsError::Known(message) => plain(message),
                FsError::Unknown(reason) => Error::Decline(reason),
            })?;
            return Err(Error::Decline(format!("{format} write: {error}")));
        }
    };
    for warning in warnings {
        out.err_line(&format!("⚠ {warning}"));
    }
    fsx::write_file_atomic(file, &bytes).map_err(|error| match error {
        FsError::Known(message) => plain(message),
        FsError::Unknown(reason) => Error::Decline(reason),
    })?;
    Ok(bytes.len())
}

/// `exportFigFile`'s archive-reuse path (`writePatchedFigFile`) for the CLI: a `.fig` opened from
/// an archive saves as that archive with only its changed records rewritten, shaped and with
/// font digests exactly as the fresh writer takes them.
fn write_fig_patched_file(
    session: &mut fig_session::Session,
    tracker: &mut core_editor::e9::ArchiveTracker,
    file: &Path,
    document_name: Option<&str>,
    thumbnail: Option<core_editor::e9::HeadlessThumbnail>,
    preview: &mut core_editor::e9::PreviewFn<'_>,
) -> Result<usize, Error> {
    // `withFigExportRuntime`: a host installed by the command (a `.pen` read, `measureDocumentText`)
    // shapes and digests with its faces; without one the process font manager is empty, as a CLI
    // process starts, so shaping yields no glyphs and the digest map is empty.
    let (shaper, digests) = core_export::fig_write_runtime(core_font_host::shared());
    let options = core_editor::e9::FigWriteOptions {
        document_name: document_name
            .map(|name| scene_graph::types::JsString(name.encode_utf16().collect())),
        thumbnail_page_id: None,
        headless_thumbnail: thumbnail,
        font_digest_map: None,
    };
    let written = core_editor::e9::export_fig_file_with_archive_with_provider(
        session,
        tracker,
        &options,
        Some(&*shaper),
        Some(digests.as_ref()),
        Some(preview),
    );
    let (bytes, _) = match written {
        Ok(written) => written,
        Err(error) => {
            fsx::ensure_write_target(file).map_err(|target| match target {
                FsError::Known(message) => plain(message),
                FsError::Unknown(reason) => Error::Decline(reason),
            })?;
            return Err(Error::Decline(format!("fig write: {error}")));
        }
    };
    fsx::write_file_atomic(file, &bytes).map_err(|error| match error {
        FsError::Known(message) => plain(message),
        FsError::Unknown(reason) => Error::Decline(reason),
    })?;
    Ok(bytes.len())
}

/// Whether the input's reader lays its layers out as it reads them (`laysOutOnRead`).
fn lays_out_on_read(file: &str) -> bool {
    let lower = file.to_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, ext)| ext);
    matches!(ext, "pen" | "drawio" | "dio" | "mmd" | "mermaid")
        || lower.ends_with(".drawio.png")
        || lower.ends_with(".drawio.svg")
}

/// The writer of `writeDocumentFile` without a format: the one the file name names.
pub(crate) fn named_format(file: &Path) -> Result<&'static str, Error> {
    document_format(&file.to_string_lossy()).ok_or_else(|| {
        plain(format!(
            "Cannot write {}: its name asks for no document format (fig, pen, drawio)",
            file.display()
        ))
    })
}

/// The document format a file name names (`writeDocumentFile` without a format), or `None`.
fn document_format(file: &str) -> Option<&'static str> {
    let ext = Path::new(file)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "fig" | "jam" => Some("fig"),
        "pen" => Some("pen"),
        "drawio" | "dio" => Some("drawio"),
        _ => None,
    }
}

/// `defaultOutput(file, format)`: the input's name with the format's extension, resolved.
fn default_document_output(file: &str, format: &str) -> std::path::PathBuf {
    let path = Path::new(file);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("export");
    let directory = path.parent().unwrap_or(Path::new(""));
    resolve_path(&directory.join(format!("{stem}.{format}")))
}

fn export_target_label(
    doc: &Doc,
    page: Option<&Page>,
    page_id: Option<&scene_graph::types::JsString>,
    node: Option<&str>,
    whole_document: bool,
) -> String {
    if whole_document {
        return "whole document".to_owned();
    }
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
        "✓ Exported {} ({} KB)",
        path.display(),
        jsjson::to_fixed(bytes.len() as f64 / 1024.0, 1)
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
    let label = export_target_label(doc, page, page_id, node_arg.as_deref(), false);
    out.line(&format!("✓ Target: {label}"));
    Ok(Outcome::Exit(0))
}

/// `findPageId(graph, nodeId)` (`io/subgraph.ts`): the CANVAS parent of a node, or the node itself
/// when it is a CANVAS with no parent; a CANVAS whose parent is the document node is not a page
/// target, where `Graph::page_of`'s `closest` would answer itself.
fn export_page_id(
    graph: &scene_graph::scene::Graph,
    id: &scene_graph::types::JsString,
) -> Option<scene_graph::types::JsString> {
    let mut current = graph.node(id);
    while let Some(node) = current {
        let Some(parent_id) = node.parent_id.value().and_then(|p| p.as_ref()) else {
            return (node.type_.value() == Some(&scene_graph::types::NodeType::Canvas))
                .then(|| node.id.value().cloned())
                .flatten();
        };
        let parent = graph.node(parent_id)?;
        if parent.type_.value() == Some(&scene_graph::types::NodeType::Canvas) {
            return parent.id.value().cloned();
        }
        current = Some(parent);
    }
    None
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
        Some(id) => match export_page_id(doc.graph(), id) {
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
    // The text is shaped and laid out as the canvas draws it, with the resolved faces; a boolean
    // without stored geometry and a mask's stroke band come from the same Skia path operations.
    let host = core_font_host::install_shared().map_err(Error::Decline)?;
    core_export::resolve_svg_fonts(
        &mut host.borrow_mut(),
        doc.graph_mut(),
        &target_pid,
        &node_ids,
    )
    .map_err(Error::Decline)?;
    let data = {
        let shared = host.borrow();
        core_svg_layout::render_nodes_to_laid_out_svg(
            doc.graph(),
            &target_pid,
            &node_ids,
            &options,
            &shared,
        )
        .map_err(plain)?
    };
    let Some(data) = data else {
        return Err(plain("Nothing to export."));
    };
    let output = resolve_export_output(file, ctx.some("output"), "svg", None);
    write_export_file(&output, data.as_bytes(), out)?;
    let label = export_target_label(doc, page, Some(&target_pid), node_arg.as_deref(), false);
    out.line(&format!("✓ Target: {label}"));
    Ok(Outcome::Exit(0))
}

/// `export --format png|jpg|webp`: `renderNodesToImage` of the page, the node or a slice's own
/// region, and `--thumbnail` for the page preview (`headlessRenderThumbnail`).
fn export_raster(
    ctx: &Ctx,
    file: &str,
    doc: &mut Doc,
    page: Option<&Page>,
    page_id: Option<&scene_graph::types::JsString>,
    out: &mut Out,
) -> R {
    let format_id = ctx.str("format").unwrap_or_default().to_lowercase();
    let Some(format) = core_export::raster_format(&format_id) else {
        return decline(format!("export {format_id}"));
    };
    let node_arg = ctx.some("node");
    let mut node_id = None;
    if let Some(id) = &node_arg {
        let js_id = scene_graph::types::JsString(id.encode_utf16().collect());
        doc.populate_node_page(&js_id)
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
        if doc.graph().node(&js_id).is_none() {
            return Err(plain("Nothing to export."));
        }
        node_id = Some(js_id);
    }
    // `populateDocumentPage`: the requested page's layers load before the export.
    if node_id.is_none()
        && let Some(pid) = page_id
    {
        doc.load_page(pid)
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    }
    // `resolveExportNodes`: a node exports from its own page, anything else from the requested
    // page (the first page by default).
    let target_pid = match &node_id {
        Some(id) => export_page_id(doc.graph(), id).ok_or_else(|| plain("Nothing to export."))?,
        None => page_id
            .cloned()
            .or_else(|| doc.pages().first().and_then(|p| p.id.value().cloned()))
            .ok_or_else(|| plain("Nothing to export."))?,
    };
    // `applyExportFontPolicy`: raster exports report missing faces (and strict fails) before
    // anything is drawn; `allow` skips the resolve so the format's own font pass comes first.
    let policy = ctx.str("font-policy").unwrap_or_default();
    if policy != "allow" {
        let roots: Vec<scene_graph::types::JsString> = match &node_id {
            Some(id) => vec![id.clone()],
            None => vec![target_pid.clone()],
        };
        let host = core_font_host::process_host().map_err(Error::Decline)?;
        let readiness = host
            .borrow_mut()
            .resolve_graph_fonts(doc.graph(), &roots, "", false)
            .map_err(|error| Error::Decline(format!("font readiness: {error}")))?;
        report_font_status(&readiness, &policy, out)?;
    }

    if ctx.flag("thumbnail") {
        let width = number_in_range(
            "width",
            js_number(&ctx.str("width").unwrap_or_default()),
            1.0,
            8192.0,
        )?;
        let height = number_in_range(
            "height",
            js_number(&ctx.str("height").unwrap_or_default()),
            1.0,
            8192.0,
        )?;
        let quality = match ctx.some("quality") {
            Some(quality) => number_in_range("quality", js_number(&quality), 0.0, 100.0)?,
            None => 100.0,
        };
        let mut state = pairdraw_renderer::SkiaState::new();
        let page_children = doc
            .graph()
            .node(&target_pid)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default();
        state
            .resolve_fonts(doc.graph(), &page_children)
            .map_err(plain)?;
        if let Some(host) = state.font_host.clone() {
            let measurer = host.install();
            let mut layout_state = core_editor::layout::State::default();
            let _ = core_editor::layout::compute_all_layouts(
                &mut layout_state,
                doc.graph_mut(),
                Some(&target_pid),
            );
            drop(measurer);
        }
        let image = pairdraw_renderer::export::render_thumbnail(
            &mut state,
            doc.graph_mut(),
            &target_pid,
            width as u32,
            height as u32,
            format,
            quality as u32,
        )
        .map_err(plain)?;
        let Some(image) = image else {
            return Err(plain("The page has nothing to draw as a thumbnail."));
        };
        let output = resolve_export_output(file, ctx.some("output"), &format_id, None);
        write_export_file(&output, &image, out)?;
        let label = export_target_label(doc, page, Some(&target_pid), node_arg.as_deref(), false);
        out.line(&format!("✓ Target: {label}"));
        return Ok(Outcome::Exit(0));
    }

    let scale = number_in_range(
        "scale",
        js_number(&ctx.str("scale").unwrap_or_default()),
        0.01,
        16.0,
    )?;
    let quality = match ctx.some("quality") {
        Some(quality) => Some(number_in_range("quality", js_number(&quality), 0.0, 100.0)? as u32),
        None => None,
    };
    // `drawingPageChildren`: a slice names a region, not page content.
    let node_ids: Vec<scene_graph::types::JsString> = match &node_id {
        Some(id) => vec![id.clone()],
        None => doc
            .graph()
            .node(&target_pid)
            .map(|page| {
                doc::children(page)
                    .iter()
                    .filter(|id| {
                        doc.graph()
                            .node(id)
                            .and_then(|node| node.type_.value().copied())
                            != Some(scene_graph::types::NodeType::Slice)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default(),
    };
    let options = pairdraw_renderer::export::RenderOptions {
        scale,
        format,
        quality,
        // A page export trims its transparent margins; a layer is drawn as it is.
        trim_transparent: node_id.is_none(),
    };
    let data = core_export::render_nodes(
        doc.graph_mut(),
        &target_pid,
        node_id.as_ref(),
        &node_ids,
        &options,
    )
    .map_err(plain)?;
    let Some(data) = data else {
        return Err(plain("Nothing to export."));
    };
    let output = resolve_export_output(file, ctx.some("output"), &format_id, Some(scale));
    write_export_file(&output, &data, out)?;
    let label = export_target_label(doc, page, Some(&target_pid), node_arg.as_deref(), false);
    out.line(&format!("✓ Target: {label}"));
    Ok(Outcome::Exit(0))
}

/// `export --format pdf`: `exportPDFDocument(graph, specs, { embedFonts: true })` for the page or
/// the node, as the TS CLI's `pdf` IO format runs it.
fn export_pdf(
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
    let node_arg = ctx.some("node");
    let mut node_id = None;
    if let Some(id) = &node_arg {
        let js_id = scene_graph::types::JsString(id.encode_utf16().collect());
        doc.populate_node_page(&js_id)
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
        if doc.graph().node(&js_id).is_none() {
            return Err(plain("Nothing to export"));
        }
        node_id = Some(js_id);
    } else if let Some(pid) = page_id {
        doc.load_page(pid)
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    }
    let policy = ctx.str("font-policy").unwrap_or_default();
    if policy != "allow" {
        let roots: Vec<scene_graph::types::JsString> = match &node_id {
            Some(id) => vec![id.clone()],
            None => page_id.cloned().into_iter().collect(),
        };
        let host = core_font_host::process_host().map_err(Error::Decline)?;
        let readiness = host
            .borrow_mut()
            .resolve_graph_fonts(doc.graph(), &roots, "", false)
            .map_err(|error| Error::Decline(format!("font readiness: {error}")))?;
        report_font_status(&readiness, &policy, out)?;
    }
    let (target_pid, node_ids) = match &node_id {
        Some(id) => {
            let pid = export_page_id(doc.graph(), id).ok_or_else(|| plain("Nothing to export"))?;
            (pid, vec![id.clone()])
        }
        None => {
            let pid = page_id.cloned().ok_or_else(|| plain("Nothing to export"))?;
            let page_node = doc
                .graph()
                .node(&pid)
                .ok_or_else(|| plain("Nothing to export"))?;
            let ids = doc::children(page_node)
                .iter()
                .filter(|id| {
                    doc.graph()
                        .node(id)
                        .and_then(|node| node.type_.value().copied())
                        != Some(NodeType::Slice)
                })
                .cloned()
                .collect::<Vec<_>>();
            (pid, ids)
        }
    };
    if node_ids.is_empty() {
        return Err(plain("Nothing to export"));
    }
    let specs = core_pdf_export::plan_pdf_pages(
        doc.graph(),
        &core_pdf_export::PdfPlanInput {
            mode: core_pdf_export::PdfMode::Single,
            ids: Some(node_ids),
            page_ids: None,
            current_page_id: target_pid,
        },
    )
    .map_err(|error| plain(error.0))?;
    let color_space =
        if String::from_utf16_lossy(&doc.graph().document_color_space.0) == "display-p3" {
            core_svg_export::RenderColorSpace::DisplayP3
        } else {
            core_svg_export::RenderColorSpace::Srgb
        };
    // TS's PDF export runs on the process `fontManager` state the policy pass above and the
    // document read have loaded; `paragraphSourceFamilies` keeps unrelated loaded families out.
    let host = core_font_host::process_host().map_err(Error::Decline)?;
    let result = {
        let mut host = host.borrow_mut();
        core_pdf_export::export_pdf_document(
            doc.graph(),
            &specs,
            &mut host,
            color_space,
            true,
            None,
            &core_pdf_export::PdfExportOptions::live(js_value::date_text::local_offset_minutes)
                .unwrap_or_default(),
        )
    }
    .map_err(plain)?;
    let Some(result) = result else {
        return Err(plain("Nothing to export"));
    };
    if result.data.is_empty() {
        return Err(plain("Nothing to export"));
    }
    let output = resolve_export_output(file, ctx.some("output"), "pdf", None);
    write_export_file(&output, &result.data, out)?;
    let label = export_target_label(doc, page, page_id, node_arg.as_deref(), false);
    out.line(&format!("✓ Target: {label}"));
    Ok(Outcome::Exit(0))
}

/// `export --format fig`: the whole document unless a page or a node names a part of it. A part
/// is written as the subgraph `extractExportGraph` extracts (`formats.ts:211`).
fn export_fig(
    ctx: &Ctx,
    file: &str,
    doc: &mut Doc,
    page: Option<&Page>,
    page_id: Option<&scene_graph::types::JsString>,
    out: &mut Out,
) -> R {
    let node_arg = ctx.some("node");
    let whole_document = page.is_none() && node_arg.is_none();
    if whole_document || node_arg.is_some() {
        doc.load_all()
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    } else if let Some(pid) = page_id {
        doc.load_page(pid)
            .map_err(|e| Error::Decline(format!("page load: {e}")))?;
    }
    let output = resolve_export_output(file, ctx.some("output"), "fig", None);
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fsx::mkdir_recursive(parent).map_err(|error| match error {
            FsError::Known(message) => plain(message),
            FsError::Unknown(reason) => Error::Decline(reason),
        })?;
    }
    let name = output
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Untitled");
    let size = if whole_document {
        write_document_file(doc, &output, "fig", Some(name), out)?
    } else {
        let (scope, ids) = if let Some(id) = &node_arg {
            let id = scene_graph::types::JsString(id.encode_utf16().collect());
            if doc.graph().node(&id).is_none() {
                return Err(plain("Nothing to export."));
            }
            ("node", vec![id])
        } else {
            ("page", vec![page_id.cloned().unwrap_or_default()])
        };
        let (mut extracted, extracted_page) =
            core_editor::extract_export_scope(doc.graph(), scope, &ids)
                .map_err(|error| Error::Decline(format!("export subgraph: {error}")))?;
        let meta = match &extracted_page {
            Some(page) => fig_thumbnail_meta(&mut extracted, page),
            None => None,
        };
        let mut warnings: Vec<String> = Vec::new();
        let size = {
            let mut preview = |graph: &mut scene_graph::scene::Graph| {
                fig_thumbnail_preview(graph, extracted_page.as_ref(), &mut warnings)
            };
            write_graph_file_preview(
                &mut extracted,
                &output,
                "fig",
                Some(name),
                meta,
                Some(&mut preview),
                out,
            )?
        };
        for warning in warnings {
            out.err_line(&warning);
        }
        size
    };
    out.line(&format!(
        "✓ Exported {} ({} KB)",
        output.display(),
        jsjson::to_fixed(size as f64 / 1024.0, 1)
    ));
    out.line(&format!(
        "✓ Target: {}",
        export_target_label(doc, page, page_id, node_arg.as_deref(), whole_document)
    ));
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
        Some(id) => match export_page_id(doc.graph(), id) {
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
    let (_, node_arg, target_pid, document) = project_for_export(
        ctx,
        doc,
        page_id,
        dom_css_project::ProjectOptions {
            include_source_ids: ctx.flag("layer-ids"),
            include_layer_names: ctx.flag("layer-names"),
            vector_element: Some(&dom_css_project::vector::vector_element),
            tokens: true,
            shown: None,
        },
    )?;
    if document.children.is_empty() {
        return Err(plain("Nothing to export."));
    }
    // A standalone page carries the stylesheet for the tokens the projection references.
    let token_css = if standalone && !document.stylesheet_variables.is_empty() {
        core_token_stylesheet::token_stylesheet_for(
            doc.graph(),
            if tailwind { "tailwind" } else { "css" },
            &document.stylesheet_variables,
        )
        .map_err(|error| Error::Decline(format!("export html: {error}")))?
    } else {
        String::new()
    };
    let output = resolve_export_output(file, ctx.some("output"), "html", None);
    let asset_base_path = format!(
        "{}.assets",
        output
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("export")
    );
    let options = dom_css_bundle::Options {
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
        token_css,
    };
    let mut bundle = if standalone && tailwind {
        let (body, classes) = dom_css_bundle::standalone_tailwind_body(&document);
        let base = dom_css_bundle::standalone_tailwind_base(&document);
        let compiled = if classes.is_empty() {
            String::new()
        } else {
            compile_tailwind(&classes, |sandbox, classes, limit| {
                sandbox.compile_tailwind_standalone(&options.token_css, classes, limit)
            })?
        };
        dom_css_bundle::assemble_standalone_tailwind(&body, &base, &compiled, &options)
    } else {
        dom_css_bundle::export_html_bundle(&document, &options).map_err(Error::Decline)?
    };
    let external = ctx.str("assets").as_deref() == Some("external");
    if standalone && external && ctx.str("fonts").as_deref() == Some("assets") {
        let folder = format!("{}/fonts", options.asset_base_path);
        let fonts = crate::font_assets::export(doc.graph(), &document, &folder, out);
        let fonts = fonts.map_err(plain)?;
        dom_css_bundle::add_font_assets(&mut bundle, fonts, &options.asset_base_path);
    }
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
    let label = export_target_label(doc, page, Some(&target_pid), node_arg.as_deref(), false);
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
            tokens: true,
            shown: None,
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
    let label = export_target_label(doc, page, Some(&target_pid), node_arg.as_deref(), false);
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
