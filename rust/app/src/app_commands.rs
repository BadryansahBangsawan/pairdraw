//! The commands only the running app answers (`packages/cli/src/commands/`): `documents`, `undo`,
//! `redo`, `selection` and `settings`.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::citty::{Ctx, Error};
use crate::cmds::{fmt_list, plain, resolve_path};
use crate::rpc::{count_text, entity, format_type, items};
use crate::{Out, app, jsjson};

pub fn run(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    match ctx.path[..] {
        ["documents", "list"] => list(ctx, out),
        ["documents", "open"] => {
            let file = ctx.str("file").unwrap_or_default();
            let args = absolute_path(Some(&file));
            app::run_command(ctx, out, "open_file", args, |_| format!("✓ Opened {file}"))
        }
        ["documents", "new"] => {
            let args = absolute_path(ctx.str("path").as_deref());
            let message = |_: &Value| "✓ Created document".to_owned();
            app::run_command(ctx, out, "new_document", args, message)
        }
        ["documents", "save"] => {
            let mut args = app::target(ctx);
            args.extend(absolute_path(ctx.str("path").as_deref()));
            let message = |_: &Value| "✓ Saved document".to_owned();
            app::run_command(ctx, out, "save_file", args, message)
        }
        ["documents", "close"] => close(ctx, out),
        ["documents", _] => {
            let mut args = Map::new();
            for (flag, name) in [("id", "document_id"), ("page-id", "page_id")] {
                if let Some(id) = ctx.some(flag) {
                    args.insert(name.to_owned(), id.into());
                }
            }
            let message = |_: &Value| "✓ Activated document".to_owned();
            app::run_command(ctx, out, "activate_document", args, message)
        }
        ["undo"] => history(ctx, out, "undo", "Undid"),
        ["redo"] => history(ctx, out, "redo", "Redid"),
        ["selection"] => selection(ctx, out),
        ["settings", "set"] => set(ctx, out),
        _ => get(ctx, out),
    }
}

/// The app resolves paths against its own working directory, so it is sent absolute ones.
fn absolute_path(path: Option<&str>) -> Map<String, Value> {
    let mut args = Map::new();
    if let Some(path) = path.filter(|path| !path.is_empty()) {
        let path = resolve_path(Path::new(path)).to_string_lossy().into_owned();
        args.insert("path".to_owned(), path.into());
    }
    args
}

fn close(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    if ctx.flag("save") && ctx.flag("discard") {
        return Err(plain("Pass either --save or --discard, not both"));
    }
    let mut args = app::target(ctx);
    args.extend(absolute_path(ctx.str("path").as_deref()));
    for choice in ["save", "discard"] {
        if ctx.flag(choice) {
            args.insert("unsaved".to_owned(), choice.into());
        }
    }
    app::run_command(ctx, out, "close_file", args, |result| {
        if result["closed"] == true {
            "✓ Closed document".to_owned()
        } else {
            "Document stayed open".to_owned()
        }
    })
}

fn history(ctx: &Ctx, out: &mut Out, command: &str, did: &str) -> Result<(), Error> {
    app::run_command(ctx, out, command, app::target(ctx), |result| {
        if result["applied"] != true {
            return format!("Nothing to {command}");
        }
        match result["label"].as_str().filter(|label| !label.is_empty()) {
            Some(label) => format!("✓ {did}: {label}"),
            None => format!("✓ {did}"),
        }
    })
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

fn list(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let data = app::rpc("list_documents", Map::new())?;
    if ctx.flag("json") {
        out.json(&data["documents"]);
        return Ok(());
    }
    let documents = items(&data["documents"]);
    let rows: Vec<_> = documents
        .iter()
        .map(|document| {
            let text = |name: &str| document[name].as_str().unwrap_or_default();
            let active = document["active"] == true;
            let mut details = Vec::new();
            if !text("path").is_empty() {
                details.push(("path".to_owned(), text("path").to_owned()));
            }
            let current = format!(
                "{} ({})",
                text("current_page_name"),
                text("current_page_id")
            );
            details.push(("current".to_owned(), current));
            let pages: Vec<String> = items(&document["pages"])
                .iter()
                .map(|page| {
                    let text = |name: &str| page[name].as_str().unwrap_or_default();
                    format!("{} ({})", text("name"), text("id"))
                })
                .collect();
            details.push(("pages".to_owned(), pages.join(", ")));
            let header = entity("document", text("name"), text("id"));
            let mark = if active { " [active]" } else { "" };
            (format!("{header}{mark}"), details)
        })
        .collect();
    let count = documents.len();
    out.line("");
    out.line(&format!("  {count} open document{}", plural(count)));
    out.line("");
    out.line(&fmt_list(&rows, true));
    out.line("");
    out.line("target flags: --document-id <id> --page-id <id>");
    out.line("");
    Ok(())
}

fn selection(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let nodes = app::rpc("selection", app::target(ctx))?;
    if ctx.flag("json") {
        out.json(&nodes);
        return Ok(());
    }
    let nodes = items(&nodes);
    if nodes.is_empty() {
        out.line("\n  No nodes selected.\n");
        return Ok(());
    }
    let rows: Vec<_> = nodes
        .iter()
        .map(|node| {
            let text = |name: &str| node[name].as_str().unwrap_or_default();
            let side = |name: &str| count_text(&node[name]);
            let size = format!("{}×{}", side("width"), side("height"));
            let mut details = vec![("size".to_owned(), size)];
            if !text("xpath").is_empty() {
                details.push(("xpath".to_owned(), text("xpath").to_owned()));
            }
            let kind = format_type(text("type"));
            (entity(&kind, text("name"), text("id")), details)
        })
        .collect();
    out.line("");
    out.line(&format!(
        "  {} selected node{}",
        nodes.len(),
        plural(nodes.len())
    ));
    out.line("");
    out.line(&fmt_list(&rows, false));
    out.line("");
    Ok(())
}

/// `readPath`: the setting a dotted key names.
fn read_path<'a>(settings: &'a Value, key: &str) -> Result<&'a Value, Error> {
    key.split('.').try_fold(settings, |value, part| {
        let found = match value {
            Value::Array(items) => part.parse::<usize>().ok().and_then(|at| items.get(at)),
            _ => value.get(part),
        };
        found.ok_or_else(|| plain(format!("Unknown setting \"{key}\"")))
    })
}

/// `String(value)`.
fn js_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(_) => count_text(value),
        Value::Array(items) => {
            let texts: Vec<String> = items
                .iter()
                .map(|item| {
                    if item.is_null() {
                        String::new()
                    } else {
                        js_text(item)
                    }
                })
                .collect();
            texts.join(",")
        }
        Value::Object(_) => "[object Object]".to_owned(),
        Value::Null => "null".to_owned(),
        Value::Bool(on) => on.to_string(),
    }
}

/// `printSettings`: one line for each setting, by its dotted key.
fn print_settings(value: &Value, key: &str, out: &mut Out) {
    let inner = |part: &str| {
        if key.is_empty() {
            part.to_owned()
        } else {
            format!("{key}.{part}")
        }
    };
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            for (name, value) in fields {
                print_settings(value, &inner(name), out);
            }
        }
        Value::Array(items) if !items.is_empty() => {
            for (at, value) in items.iter().enumerate() {
                print_settings(value, &inner(&at.to_string()), out);
            }
        }
        // The whole value is empty: there is no line to print.
        _ if key.is_empty() => {}
        Value::Null => out.line(""),
        value => out.line(&format!("{key}: {}", js_text(value))),
    }
}

fn get(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let answer = app::rpc("get_settings", Map::new())?;
    let settings = &answer["settings"];
    let value = match ctx.some("key") {
        Some(key) => read_path(settings, &key)?,
        None => settings,
    };
    if ctx.flag("json") {
        out.json(value);
    } else if value.is_object() || value.is_array() {
        print_settings(value, "", out);
    } else {
        out.line(&js_text(value));
    }
    Ok(())
}

fn set(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let key = ctx.str("key").unwrap_or_default();
    let raw = ctx.str("value").unwrap_or_default();
    // A value is JSON when it parses (`false`, `50`, `"auto"`), a plain string otherwise.
    let value = jsjson::parse(&raw).unwrap_or(Value::String(raw));
    let patch = key
        .split('.')
        .rev()
        .fold(value, |inner, part| json!({ part: inner }));
    let mut args = Map::new();
    args.insert("settings".to_owned(), patch);
    let answer = app::rpc("update_settings", args)?;
    let settings = &answer["settings"];
    if ctx.flag("json") {
        out.json(settings);
        return Ok(());
    }
    let value = jsjson::compact(read_path(settings, &key)?);
    out.line(&format!("✓ {key} = {value}"));
    Ok(())
}
