//! The commands that read a document (`packages/cli/src/commands/`): one read command on a file or
//! the running app (`rpc-data.ts`), and what is printed of its answer.

use serde_json::{Map, Value, json};

use crate::citty::{Ctx, Error};
use crate::cmds::{self, Page, fmt_list, plain};
use crate::doc::Doc;
use crate::rpc::{count_text, entity, format_type, items};
use crate::{Out, app, rpc};

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// `prepareDocumentForRPC`: loads the pages the command reads.
fn load_pages(doc: &mut Doc, command: &str, page: Option<&Page>) -> Result<(), String> {
    match command {
        "variables" => return Ok(()),
        "tree" | "analyze_overlaps" => {}
        "find" | "query" if page.is_some() => {}
        _ => return doc.load_all(),
    }
    let id = match page {
        Some(Page::Id(id)) => Some(id.as_str().into()),
        Some(Page::Name(name)) => doc.page_named(name),
        None => doc
            .pages()
            .first()
            .and_then(|page| page.id.value().cloned()),
    };
    id.map_or(Ok(()), |id| doc.load_page(&id))
}

/// The file of `loadRPCData`, with the pages the command reads.
pub fn open(ctx: &Ctx, command: &str, file: &str) -> Result<(Doc, Option<Page>), Error> {
    let page = cmds::requested_page(ctx)?;
    let mut doc = cmds::open_document(file)?;
    if page.is_some() {
        cmds::require_page(&doc, &page)?;
    }
    load_pages(&mut doc, command, page.as_ref())
        .map_err(|error| Error::Decline(format!("page load: {error}")))?;
    if let Some(gap) = &doc.layout_gap {
        return Err(Error::Decline(gap.clone()));
    }
    Ok((doc, page))
}

/// `loadRPCData`: the answer of a read command, from the running app or a document file.
pub fn load(ctx: &Ctx, command: &str, mut args: Map<String, Value>) -> Result<Value, Error> {
    let Some(file) = cmds::file_arg(ctx) else {
        args.extend(app::page_target(ctx)?);
        return app::rpc(command, args);
    };
    let (doc, page) = open(ctx, command, &file)?;
    match page {
        Some(Page::Id(id)) => args.insert("page_id".to_owned(), Value::String(id)),
        Some(Page::Name(name)) => args.insert("page".to_owned(), Value::String(name)),
        None => None,
    };
    let host = core_rpc::Host {
        diagnostics: doc.diagnostics(),
        fonts: None,
    };
    core_rpc::execute(doc.graph(), command, &Value::Object(args), &host)
        .unwrap_or_else(|| Err(format!("Unknown command: {command}")))
        .map_err(plain)
}

/// The string arguments the command was given, by the names the read command takes.
pub fn texts(ctx: &Ctx, names: &[&str]) -> Map<String, Value> {
    names
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), Value::String(ctx.str(name)?))))
        .collect()
}

pub fn pages(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let data = load(ctx, "pages", Map::new())?;
    if ctx.flag("json") {
        out.json(&data);
        return Ok(());
    }
    let pages = items(&data);
    out.line("");
    out.line(&format!("  {} page{}", pages.len(), plural(pages.len())));
    out.line("");
    let list: Vec<_> = pages
        .iter()
        .map(|page| {
            (
                entity("page", text(page, "name"), text(page, "id")),
                vec![("nodes".to_owned(), count_text(&page["nodes"]))],
            )
        })
        .collect();
    out.line(&fmt_list(&list, true));
    out.line("");
    Ok(())
}

pub fn variables(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let data = load(ctx, "variables", texts(ctx, &["collection", "type"]))?;
    if ctx.flag("json") {
        out.json(&data);
        return Ok(());
    }
    if data["totalVariables"] == 0 {
        out.line("No variables found.");
        return Ok(());
    }
    out.line("");
    for collection in items(&data["collections"]) {
        let modes: Vec<&str> = items(&collection["modes"])
            .iter()
            .filter_map(Value::as_str)
            .collect();
        out.line(&entity(text(collection, "name"), &modes.join(", "), ""));
        out.line("");
        let list: Vec<_> = items(&collection["variables"])
            .iter()
            .map(|variable| {
                (
                    text(variable, "name").to_owned(),
                    vec![
                        ("value".to_owned(), text(variable, "value").to_owned()),
                        ("type".to_owned(), text(variable, "type").to_lowercase()),
                    ],
                )
            })
            .collect();
        out.line(&fmt_list(&list, true));
        out.line("");
    }
    let count = |name: &str| data[name].as_f64().unwrap_or(0.0);
    out.line(&rpc::summary([
        ("variables", count("totalVariables")),
        ("collections", count("totalCollections")),
    ]));
    out.line("");
    Ok(())
}

pub fn node(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let data = load(ctx, "node", texts(ctx, &["id"]))?;
    if let Some(error) = data["error"].as_str() {
        return Err(plain(error));
    }
    if ctx.flag("json") {
        out.json(&data);
        return Ok(());
    }
    out.line("");
    out.line(&rpc::format_node(&data));
    out.line("");
    Ok(())
}

/// `fmtTree` of a layer and what is in it, down to `max` levels.
fn tree_lines(node: &Value, max: f64, depth: usize, index: usize, lines: &mut Vec<String>) {
    if depth as f64 > max {
        return;
    }
    let header = entity(
        &format_type(text(node, "type")),
        text(node, "name"),
        text(node, "id"),
    );
    lines.push(format!("{}[{index}] {header}", "  ".repeat(depth)));
    for (index, child) in items(&node["children"]).iter().enumerate() {
        tree_lines(child, max, depth + 1, index, lines);
    }
}

pub fn tree(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let depth = ctx.some("depth").map(|depth| cmds::js_number(&depth));
    let mut args = Map::new();
    if let Some(depth) = depth {
        args.insert("depth".to_owned(), Value::from(depth));
    }
    let data = load(ctx, "tree", args)?;
    if let Some(error) = data["error"].as_str() {
        return Err(plain(error));
    }
    if ctx.flag("json") {
        out.json(&data["children"]);
        return Ok(());
    }
    let mut root = data["page"].clone();
    root["children"] = data["children"].clone();
    let mut lines = Vec::new();
    tree_lines(&root, depth.unwrap_or(f64::INFINITY), 0, 0, &mut lines);
    out.stdout_raw(&format!("\n{}\n\n", lines.join("\n")));
    Ok(())
}

/// `printNodeResults`.
fn node_results(nodes: &[Value], label: impl Fn(&Value) -> String, out: &mut Out) {
    if nodes.is_empty() {
        out.line("No nodes found.");
        return;
    }
    let list: Vec<_> = nodes
        .iter()
        .map(|node| {
            let kind = format_type(text(node, "type"));
            (entity(&kind, &label(node), text(node, "id")), Vec::new())
        })
        .collect();
    out.stdout_raw(&format!(
        "\n  Found {} node{}\n\n{}\n\n",
        nodes.len(),
        plural(nodes.len()),
        fmt_list(&list, false)
    ));
}

/// A `--limit` the command checked.
fn limit(ctx: &Ctx) -> Value {
    json!(cmds::js_number(&ctx.str("limit").unwrap_or_default()))
}

pub fn find(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let mut args = texts(ctx, &["name", "type"]);
    args.insert("limit".to_owned(), limit(ctx));
    let data = load(ctx, "find", args)?;
    if ctx.flag("json") {
        out.json(&data);
    } else {
        node_results(items(&data), |node| text(node, "name").to_owned(), out);
    }
    Ok(())
}

pub fn query(ctx: &Ctx, out: &mut Out) -> Result<(), Error> {
    let mut args = texts(ctx, &["selector"]);
    args.insert("limit".to_owned(), limit(ctx));
    let data = load(ctx, "query", args)?;
    if let Some(error) = data["error"].as_str() {
        return Err(plain(error));
    }
    if ctx.flag("json") {
        out.json(&data);
        return Ok(());
    }
    let label = |node: &Value| {
        format!(
            "{}  {}×{}",
            text(node, "name"),
            count_text(&node["width"]),
            count_text(&node["height"])
        )
    };
    node_results(items(&data), label, out);
    Ok(())
}

/// What `commands/fonts.ts` prints of a font report.
pub fn print_fonts(data: &Value, out: &mut Out) {
    let faces = items(&data["faces"]);
    if faces.is_empty() {
        out.line("No fonts found.");
        return;
    }
    let list: Vec<_> = faces
        .iter()
        .map(|face| {
            let mut details = vec![("status".to_owned(), text(face, "status").to_owned())];
            for (label, name) in [("source", "source"), ("substitute", "substituteFamily")] {
                if !text(face, name).is_empty() {
                    details.push((label.to_owned(), text(face, name).to_owned()));
                }
            }
            let nodes = items(&face["nodeIds"]).len();
            if nodes > 0 {
                details.push(("nodes".to_owned(), nodes.to_string()));
            }
            (
                entity(text(face, "family"), text(face, "style"), ""),
                details,
            )
        })
        .collect();
    out.line("");
    out.line(&format!(
        "  {} font face{}",
        faces.len(),
        plural(faces.len())
    ));
    out.line("");
    out.line(&fmt_list(&list, true));
    out.line("");
    let faithful = data["faithful"] == true;
    out.line(&format!(
        "Faithful: {}",
        if faithful { "yes" } else { "no" }
    ));
    out.line("");
}

/// Design memory groups by the name the report gives them.
const GROUPS: [(&str, &str); 5] = [
    ("colors", "Colors"),
    ("fonts", "Fonts"),
    ("fontSizes", "Font sizes"),
    ("spacing", "Spacing"),
    ("radius", "Corner radius"),
];

/// A string, or a number as JavaScript prints it.
fn value_text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| count_text(value), ToOwned::to_owned)
}

/// `printReport` of `commands/design-memory.ts`.
pub fn print_design_memory(report: &Value, out: &mut Out) {
    out.line("");
    for (key, label) in GROUPS {
        let group = &report["groups"][key];
        let mut values: Vec<String> = items(&group["allowed"])
            .iter()
            .map(|allowed| {
                let value = value_text(&allowed["value"]);
                match text(allowed, "name") {
                    "" => value,
                    name => format!("{value} ({name})"),
                }
            })
            .collect();
        if values.is_empty() {
            values.push("none".to_owned());
        } else if group["more"].as_f64().is_some_and(|more| more > 0.0) {
            values.push(format!("+{} more", count_text(&group["more"])));
        }
        let enforce = text(group, "enforce");
        out.line(&format!("{label} [{enforce}]: {}", values.join(", ")));
    }
    let decisions = items(&report["decisions"]);
    if !decisions.is_empty() {
        out.line("");
        out.line("  Decisions");
        for decision in decisions {
            let author = text(decision, "author");
            out.line(&format!("{author}: {}", text(decision, "text")));
        }
    }
    let examples = items(&report["examples"]);
    if !examples.is_empty() {
        out.line("");
        out.line("  Examples");
        for example in examples {
            let named = if example["name"].is_null() {
                "missing".to_owned()
            } else {
                let mut parts = vec![text(example, "name"), text(example, "page")];
                parts.retain(|part| !part.is_empty());
                parts.join(", ")
            };
            out.line(&format!("{}: {named}", text(example, "id")));
        }
    }
    out.line("");
}
