//! `design-memory` and `diff create|jsx|show|apply|visual` (`packages/cli/src/commands/`): each
//! runs one tool on a file or the running app and prints what it answered.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::citty::{Ctx, Error};
use crate::cmds::{self, R, fmt_list, plain};
use crate::rpc::{count_text, entity, items, summary};
use crate::session::{Session, decode_base64, tool_error};
use crate::{Out, Outcome, fsx, jsjson, reads};

/// `runToolData`: the document after the tool ran, and the tool's answer. A person runs these
/// commands, so the design memory only warns.
fn run(ctx: &Ctx, tool: &str, args: Map<String, Value>) -> Result<(Session, Value), Error> {
    let mut session = Session::open(ctx)?;
    let result = session.call(tool, args, false)?;
    Ok((session, result))
}

pub fn design_memory(ctx: &Ctx, out: &mut Out) -> R {
    let (_, mut result) = run(ctx, "get_design_memory", Map::new())?;
    // `v.parse(resultSchema, result)` keeps the fields the command shows.
    if let Some(memory) = result
        .get_mut("design_memory")
        .and_then(Value::as_object_mut)
    {
        let groups = memory.get_mut("groups").and_then(Value::as_object_mut);
        for group in groups.into_iter().flat_map(Map::values_mut) {
            if let Some(group) = group.as_object_mut() {
                group.shift_remove("fromSystem");
            }
        }
        let decisions = memory.get_mut("decisions").and_then(Value::as_array_mut);
        for decision in decisions.into_iter().flatten() {
            if let Some(decision) = decision.as_object_mut() {
                decision.shift_remove("id");
            }
        }
    }
    let memory = &result["design_memory"];
    if ctx.flag("json") {
        out.json(memory);
    } else if memory.is_null() {
        out.line("  This document has no design memory.");
    } else {
        reads::print_design_memory(memory, out);
    }
    Ok(Outcome::Exit(0))
}

/// `diff create`, `diff jsx` and `diff show`: a unified diff, or why there is none.
pub fn nodes(ctx: &Ctx, out: &mut Out) -> R {
    let (tool, args) = match ctx.path[..] {
        ["diff", "show"] => ("diff_show", reads::texts(ctx, &["id", "attributes"])),
        ["diff", "jsx"] => ("diff_jsx", reads::texts(ctx, &["from", "to"])),
        _ => {
            let mut args = reads::texts(ctx, &["from", "to"]);
            if let Some(depth) = ctx.some("depth") {
                args.insert("depth".to_owned(), cmds::js_number(&depth).into());
            }
            ("diff_create", args)
        }
    };
    let wrong_depth = args.get("depth").is_some_and(Value::is_null);
    let (_, result) = run(ctx, tool, args).map_err(|error| match error {
        // The TypeScript tool reads the number itself, not its JSON.
        Error::Plain(message) if wrong_depth => {
            Error::Plain(message.replace("received null", "received NaN"))
        }
        other => other,
    })?;
    if let Some(error) = tool_error(&result) {
        return Err(plain(error));
    }
    if ctx.flag("json") {
        out.json(&result);
        return Ok(Outcome::Exit(0));
    }
    match result["diff"].as_str().filter(|diff| !diff.is_empty()) {
        Some(diff) => out.stdout_raw(&format!("{diff}\n")),
        None => {
            let message = result["message"].as_str();
            out.line(&format!("✓ {}", message.unwrap_or("No differences found")));
        }
    }
    Ok(Outcome::Exit(0))
}

/// `printApplyResult`.
fn print_applied(result: &Value, dry_run: bool, out: &mut Out) {
    if let Some(error) = tool_error(result) {
        out.fail(error);
    }
    let rows: Vec<_> = items(&result["results"])
        .iter()
        .map(|row| {
            let text = |name: &str| row[name].as_str().unwrap_or_default();
            let changes: Vec<&str> = items(&row["changes"])
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let details = if !text("error").is_empty() {
                vec![(String::new(), format!("✗ {}", text("error")))]
            } else if row["changes"].is_array() {
                vec![("changes".to_owned(), changes.join(", "))]
            } else {
                Vec::new()
            };
            (entity(text("status"), text("path"), text("id")), details)
        })
        .collect();
    if !rows.is_empty() {
        out.line(&fmt_list(&rows, false));
    }
    if tool_error(result).is_some() {
        return;
    }
    let count = |name: &str| result[name].as_f64().unwrap_or(0.0);
    out.line(&format!(
        "{} {} {}, {} failed",
        if count("failed") > 0.0 { "✗" } else { "✓" },
        jsjson::number(count("applied")),
        if dry_run { "would apply" } else { "applied" },
        jsjson::number(count("failed"))
    ));
}

/// `readTextSource`: a text file, or standard input for `-`.
fn text_source(source: &str) -> Result<String, Error> {
    let bytes = if source == "-" {
        fsx::read_stdin().map_err(cmds::file_error)?
    } else {
        cmds::read_text(source)?
    };
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn apply(ctx: &Ctx, out: &mut Out) -> R {
    let dry_run = ctx.flag("dry-run");
    let mut args = Map::new();
    let patch = text_source(&ctx.str("patch").unwrap_or_default())?;
    args.insert("patch".to_owned(), patch.into());
    args.insert("dryRun".to_owned(), dry_run.into());
    args.insert("force".to_owned(), ctx.flag("force").into());
    let (mut session, result) = run(ctx, "diff_apply", args)?;
    if ctx.flag("json") {
        out.json(&result);
    } else {
        print_applied(&result, dry_run, out);
    }
    let failed = tool_error(&result).is_some_and(|error| !error.is_empty())
        || result["failed"].as_f64().is_some_and(|failed| failed > 0.0);
    if !session.is_app() && !dry_run && !failed {
        let write = ctx.flag("write").then(|| cmds::file_arg(ctx)).flatten();
        let quiet = ctx.flag("json");
        if let Some(path) = ctx.some("output").or(write) {
            session.save(Some(&cmds::resolve_path(Path::new(&path))), out)?;
            if !quiet {
                out.err_line(&format!("Written to {path}"));
            }
        } else if !quiet {
            out.err_line("⚠ Not saved; pass --write or --output to save the document");
        }
    }
    Ok(Outcome::Exit(u8::from(failed)))
}

pub fn visual(ctx: &Ctx, out: &mut Out) -> R {
    let mut args = reads::texts(ctx, &["from", "to"]);
    for (flag, name) in [
        ("scale", "scale"),
        ("max-edge", "maxEdge"),
        ("threshold", "threshold"),
    ] {
        if let Some(number) = ctx.str(flag) {
            args.insert(name.to_owned(), json!(cmds::js_number(&number)));
        }
    }
    let (_, mut result) = run(ctx, "diff_visual", args)?;
    if let Some(error) = tool_error(&result) {
        return Err(plain(error));
    }
    let image = result["base64"].as_str().filter(|image| !image.is_empty());
    let image = image
        .and_then(decode_base64)
        .ok_or_else(|| plain("Visual diff produced no image"))?;
    let output = ctx.str("output").unwrap_or_default();
    fsx::write_file_atomic(Path::new(&output), &image).map_err(cmds::file_error)?;
    if ctx.flag("json") {
        if let Some(report) = result.as_object_mut() {
            report.shift_remove("base64");
            report.insert("output".to_owned(), output.into());
        }
        out.json(&result);
        return Ok(Outcome::Exit(0));
    }
    let count = |name: &str| result[name].as_f64().unwrap_or(0.0);
    out.line(&format!("✓ Wrote {output}"));
    out.line(&summary([
        ("changed pixels", count("changedPixels")),
        ("total pixels", count("totalPixels")),
    ]));
    let changed = jsjson::to_fixed(count("changedRatio") * 100.0, 2);
    out.line(&format!("changed: {changed}%"));
    let bounds = &result["changedBounds"];
    if bounds.is_object() {
        let side = |name: &str| count_text(&bounds[name]);
        out.line(&format!(
            "region: {}×{} at {}, {}",
            side("width"),
            side("height"),
            side("x"),
            side("y")
        ));
    }
    if result["sizeChanged"] == true {
        out.line("  Rendered sizes differ; the smaller side is padded.");
    }
    Ok(Outcome::Exit(0))
}
