//! The read commands of `packages/core/src/rpc/read-commands.ts` on the Rust graph (`info`,
//! `pages`, `tree`, `find`), and the CLI's printing of their results.

use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::Out;
use crate::doc::{self, Doc, children, kind, name, num};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode};

/// `walkNodes`: depth first, stopping when `f` returns false.
fn walk(graph: &Graph, id: &JsString, f: &mut dyn FnMut(&SceneNode) -> bool) -> bool {
    let Some(node) = graph.node(id) else {
        return true;
    };
    if !f(node) {
        return false;
    }
    for child in children(node) {
        if !walk(graph, child, f) {
            return false;
        }
    }
    true
}

fn count_nodes(graph: &Graph, page: &SceneNode) -> usize {
    let mut count = 0;
    for child in children(page) {
        walk(graph, child, &mut |_| {
            count += 1;
            true
        });
    }
    count
}

/// `Math.round`.
pub fn js_round(x: f64) -> f64 {
    let r = (x + 0.5).floor();
    if r == 0.0 { 0.0 } else { r }
}

/// `formatType`.
pub fn format_type(kind: &str) -> String {
    match kind {
        "FRAME" => "frame".into(),
        "RECTANGLE" => "rect".into(),
        "ROUNDED_RECTANGLE" => "rounded-rect".into(),
        "ELLIPSE" => "ellipse".into(),
        "TEXT" => "text".into(),
        "COMPONENT" => "component".into(),
        "COMPONENT_SET" => "component-set".into(),
        "INSTANCE" => "instance".into(),
        "GROUP" => "group".into(),
        "VECTOR" => "vector".into(),
        "LINE" => "line".into(),
        "POLYGON" => "polygon".into(),
        "STAR" => "star".into(),
        "BOOLEAN_OPERATION" => "boolean".into(),
        "SECTION" => "section".into(),
        "CANVAS" => "page".into(),
        other => other.to_lowercase(),
    }
}

/// agentfmt's `entity`.
pub fn entity(kind: &str, name: &str, id: &str) -> String {
    let id = if id.is_empty() {
        String::new()
    } else {
        format!(" ({id})")
    };
    format!("[{kind}] \"{name}\"{id}")
}

pub fn pages(doc: &Doc, json_out: bool, out: &mut Out) -> Result<(), String> {
    if let Some(gap) = &doc.generated_ids_gap {
        return Err(gap.clone());
    }
    let graph = doc.graph();
    let items: Vec<(String, String, usize)> = doc
        .pages()
        .iter()
        .map(|p| (doc::id(p), name(p), count_nodes(graph, p)))
        .collect();
    if json_out {
        let list: Vec<Value> = items
            .iter()
            .map(|(id, name, nodes)| json!({ "id": id, "name": name, "nodes": nodes }))
            .collect();
        out.json(&Value::Array(list));
        return Ok(());
    }
    let n = items.len();
    out.line("");
    out.line(&format!("  {n} page{}", if n == 1 { "" } else { "s" }));
    out.line("");
    let list: Vec<(String, Vec<(String, String)>)> = items
        .iter()
        .map(|(id, name, nodes)| {
            (
                entity("page", name, id),
                vec![("nodes".into(), nodes.to_string())],
            )
        })
        .collect();
    out.line(&crate::cmds::fmt_list(&list, true));
    out.line("");
    Ok(())
}

pub fn info(doc: &Doc, json_out: bool, out: &mut Out) -> Result<(), String> {
    if doc.has_diagnostics() {
        return Err("reader diagnostics".into());
    }
    let graph = doc.graph();
    let pages = doc.pages();
    let mut total = 0usize;
    let mut types: IndexMap<String, usize> = IndexMap::new();
    let mut fonts: Vec<String> = Vec::new();
    let mut page_counts: IndexMap<String, usize> = IndexMap::new();
    for page in &pages {
        let before = total;
        for child in children(page) {
            walk(graph, child, &mut |node| {
                total += 1;
                *types.entry(kind(node)).or_insert(0) += 1;
                if let Some(family) = node.font_family.value().map(doc::text)
                    && !family.is_empty()
                    && !fonts.contains(&family)
                {
                    fonts.push(family);
                }
                true
            });
        }
        page_counts.insert(name(page), total - before);
    }
    // `[...fonts].sort()`: UTF-16 code unit order.
    fonts.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    if json_out {
        out.json(&json!({
            "pages": pages.len(),
            "totalNodes": total,
            "types": types,
            "fonts": fonts,
            "pageCounts": page_counts,
            "diagnostics": [],
            "diagnosticComponents": [],
        }));
        return Ok(());
    }
    out.line("");
    out.line(&format!("  {} pages, {total} nodes", pages.len()));
    out.line("");
    let histogram: Vec<String> = page_counts
        .iter()
        .map(|(label, value)| {
            let bar = "█".repeat(value.div_ceil(10).min(30));
            format!("{label}  {bar} {value}nodes")
        })
        .collect();
    out.line(&histogram.join("\n"));
    out.line("");
    let summary: Vec<String> = types
        .iter()
        .filter(|(_, v)| **v > 0)
        .map(|(k, v)| format!("{v} {k}"))
        .collect();
    out.line(&summary.join(", "));
    if !fonts.is_empty() {
        out.line("");
        out.line(&format!("Fonts: {}", fonts.join(", ")));
    }
    out.line("");
    Ok(())
}

/// The page `--page`/`--page-id` names (`pickedPages`), or the fallback.
pub enum PageArg {
    None,
    Name(String),
    Id(String),
}

fn picked<'a>(doc: &'a Doc, page: &PageArg, all: bool) -> Vec<&'a SceneNode> {
    let pages = doc.pages();
    match page {
        PageArg::Id(id) => pages.into_iter().filter(|p| doc::id(p) == *id).collect(),
        PageArg::Name(n) => pages
            .into_iter()
            .filter(|p| name(p) == *n)
            .take(1)
            .collect(),
        PageArg::None if all => pages,
        PageArg::None => pages.into_iter().take(1).collect(),
    }
}

fn tree_node(graph: &Graph, id: &JsString, depth: f64, max: f64) -> Option<Value> {
    let node = graph.node(id)?;
    let mut result = json!({
        "id": doc::id(node),
        "name": name(node),
        "type": kind(node),
        "x": js_round(num(&node.x)),
        "y": js_round(num(&node.y)),
        "width": js_round(num(&node.width)),
        "height": js_round(num(&node.height)),
    });
    let kids = children(node);
    if !kids.is_empty() && depth < max {
        let list: Vec<Value> = kids
            .iter()
            .filter_map(|c| tree_node(graph, c, depth + 1.0, max))
            .collect();
        result["children"] = Value::Array(list);
    }
    Some(result)
}

fn agentfmt_tree(node: &Value, max: f64, depth: f64, index: usize, lines: &mut Vec<String>) {
    // `toAgentfmtTree` keeps children while depth < max; `fmtTree` prints a level only while
    // its depth is at most max, and its children only while depth < max.
    if depth > max {
        return;
    }
    lines.push(format!(
        "{}[{index}] {}",
        "  ".repeat(depth as usize),
        entity(
            &format_type(node["type"].as_str().unwrap_or("")),
            node["name"].as_str().unwrap_or(""),
            node["id"].as_str().unwrap_or("")
        )
    ));
    if depth < max
        && let Some(kids) = node["children"].as_array()
    {
        for (i, child) in kids.iter().enumerate() {
            agentfmt_tree(child, max, depth + 1.0, i, lines);
        }
    }
}

pub fn tree(
    doc: &Doc,
    page: &PageArg,
    depth: Option<f64>,
    json_out: bool,
    out: &mut Out,
) -> Result<(), String> {
    if json_out && let Some(gap) = &doc.layout_gap {
        return Err(gap.clone());
    }
    if !json_out && let Some(gap) = &doc.generated_ids_gap {
        return Err(gap.clone());
    }
    let max = depth.unwrap_or(f64::INFINITY);
    let Some(p) = picked(doc, page, false).into_iter().next() else {
        return Err("missing page".into());
    };
    let graph = doc.graph();
    let kids: Vec<Value> = children(p)
        .iter()
        .filter_map(|c| tree_node(graph, c, 0.0, max))
        .collect();
    if json_out {
        out.json(&Value::Array(kids));
        return Ok(());
    }
    let mut lines = vec![format!(
        "[0] {}",
        entity(&format_type(&kind(p)), &name(p), &doc::id(p))
    )];
    if max > 0.0 {
        for (i, child) in kids.iter().enumerate() {
            agentfmt_tree(child, max, 1.0, i, &mut lines);
        }
    }
    out.stdout_raw(&format!("\n{}\n\n", lines.join("\n")));
    Ok(())
}

pub struct FindArgs {
    pub name: Option<String>,
    pub kind: Option<String>,
    pub limit: usize,
}

pub fn find(
    doc: &Doc,
    page: &PageArg,
    args: &FindArgs,
    json_out: bool,
    out: &mut Out,
) -> Result<(), String> {
    if json_out && let Some(gap) = &doc.layout_gap {
        return Err(gap.clone());
    }
    let graph = doc.graph();
    let pattern = args.name.as_ref().map(|n| n.to_lowercase());
    let filter = args.kind.as_ref().map(|t| t.to_uppercase());
    let mut results: Vec<(String, String, String, f64, f64)> = Vec::new();
    for p in picked(doc, page, true) {
        let mut stopped = false;
        for child in children(p) {
            let cont = walk(graph, child, &mut |node| {
                if results.len() >= args.limit {
                    return false;
                }
                let n = name(node);
                let k = kind(node);
                let name_ok = pattern
                    .as_ref()
                    .is_none_or(|pat| n.to_lowercase().contains(pat));
                let kind_ok = filter
                    .as_ref()
                    .is_none_or(|f| k == *f || (f == "RECTANGLE" && k == "ROUNDED_RECTANGLE"));
                if name_ok && kind_ok {
                    results.push((
                        doc::id(node),
                        n,
                        k,
                        js_round(num(&node.width)),
                        js_round(num(&node.height)),
                    ));
                }
                true
            });
            if !cont {
                stopped = true;
                break;
            }
        }
        let _ = stopped;
    }
    if json_out {
        let list: Vec<Value> = results
            .iter()
            .map(|(id, n, k, w, h)| json!({ "id": id, "name": n, "type": k, "width": w, "height": h }))
            .collect();
        out.json(&Value::Array(list));
        return Ok(());
    }
    if results.is_empty() {
        out.line("No nodes found.");
        return Ok(());
    }
    let count = results.len();
    let items: Vec<(String, Vec<(String, String)>)> = results
        .iter()
        .map(|(id, n, k, _, _)| (entity(&format_type(k), n, id), Vec::new()))
        .collect();
    out.stdout_raw(&format!(
        "\n  Found {count} node{}\n\n{}\n\n",
        if count > 1 { "s" } else { "" },
        crate::cmds::fmt_list(&items, false)
    ));
    Ok(())
}

/// `formatVariableValue`: what a variable holds in its collection's active mode.
fn variable_value(
    graph: &Graph,
    variable: &scene_graph::scene::variables::Variable,
) -> Result<String, String> {
    use scene_graph::scene::variables::VarValue;
    let mode = graph.get_active_mode_id(&variable.collection_id);
    let Some(raw) = variable.values_by_mode.get(&doc::text(&mode)) else {
        return Ok("undefined".into());
    };
    Ok(match raw {
        VarValue::Alias(id) => match graph.vars().variables().get(id) {
            Some(alias) => format!("→ {}", doc::text(&alias.name)),
            None => format!("→ {}", doc::text(id)),
        },
        VarValue::Color(c) => {
            sg_color::color_to_hex(json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a }))?
                .to_lowercase()
        }
        VarValue::Num(n) => crate::jsjson::number(*n),
        VarValue::Str(s) => doc::text(s),
        VarValue::Bool(b) => b.to_string(),
        VarValue::Undefined => "undefined".into(),
        _ => return Err("variable formula value".into()),
    })
}

pub struct VariablesArgs {
    pub collection: Option<String>,
    pub kind: Option<String>,
}

pub fn variables(
    doc: &Doc,
    args: &VariablesArgs,
    json_out: bool,
    out: &mut Out,
) -> Result<(), String> {
    let graph = doc.graph();
    let kind_filter = args.kind.as_ref().map(|t| t.to_uppercase());
    let coll_filter = args.collection.as_ref().map(|c| c.to_lowercase());
    let mut collections: Vec<Value> = Vec::new();
    for coll_id in graph.live_collections() {
        let Some(coll) = graph.vars().collections().get(&coll_id) else {
            continue;
        };
        let coll_name = doc::text(&coll.name);
        if let Some(filter) = &coll_filter
            && !filter.is_empty()
            && !coll_name.to_lowercase().contains(filter.as_str())
        {
            continue;
        }
        let mut vars: Vec<Value> = Vec::new();
        for var_id in graph.get_variables_for_collection(&coll_id) {
            let Some(var) = graph.vars().variables().get(&var_id) else {
                continue;
            };
            if let Some(filter) = &kind_filter
                && !filter.is_empty()
                && var.type_.as_str() != filter
            {
                continue;
            }
            vars.push(json!({
                "id": doc::text(&var.id),
                "name": doc::text(&var.name),
                "type": var.type_.as_str(),
                "value": variable_value(graph, var)?,
            }));
        }
        if vars.is_empty() {
            continue;
        }
        let modes: Vec<String> = coll.modes.iter().map(|m| doc::text(&m.name)).collect();
        collections.push(json!({
            "id": doc::text(&coll.id),
            "name": coll_name,
            "modes": modes,
            "variables": vars,
        }));
    }
    let total: usize = collections
        .iter()
        .map(|c| c["variables"].as_array().map_or(0, Vec::len))
        .sum();
    let count = collections.len();
    if count > 0
        && let Some(gap) = &doc.generated_ids_gap
    {
        return Err(gap.clone());
    }
    if json_out {
        out.json(&json!({
            "collections": collections,
            "totalVariables": total,
            "totalCollections": count,
        }));
        return Ok(());
    }
    if total == 0 {
        out.line("No variables found.");
        return Ok(());
    }
    out.line("");
    for coll in &collections {
        let modes: Vec<&str> = coll["modes"]
            .as_array()
            .map(|m| m.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        out.line(&entity(
            coll["name"].as_str().unwrap_or(""),
            &modes.join(", "),
            "",
        ));
        out.line("");
        let items: Vec<(String, Vec<(String, String)>)> = coll["variables"]
            .as_array()
            .map(|vars| {
                vars.iter()
                    .map(|v| {
                        (
                            v["name"].as_str().unwrap_or("").to_string(),
                            vec![
                                (
                                    "value".into(),
                                    v["value"].as_str().unwrap_or("").to_string(),
                                ),
                                (
                                    "type".into(),
                                    v["type"].as_str().unwrap_or("").to_lowercase(),
                                ),
                            ],
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.line(&crate::cmds::fmt_list(&items, true));
        out.line("");
    }
    let mut summary = Vec::new();
    if total > 0 {
        summary.push(format!("{total} variables"));
    }
    if count > 0 {
        summary.push(format!("{count} collections"));
    }
    out.line(&summary.join(", "));
    out.line("");
    Ok(())
}

/// How many variables `exportTokenStylesheet` writes: live ones in a live collection whose name
/// holds `collection`, of type `kind`.
pub fn token_count(doc: &Doc, collection: Option<String>, kind: Option<String>) -> usize {
    let graph = doc.graph();
    let query = collection
        .filter(|c| !c.is_empty())
        .map(|c| c.to_lowercase());
    let collections: Vec<JsString> = graph
        .live_collections()
        .into_iter()
        .filter(|id| {
            let Some(c) = graph.vars().collections().get(id) else {
                return false;
            };
            query
                .as_ref()
                .is_none_or(|q| doc::text(&c.name).to_lowercase().contains(q.as_str()))
        })
        .collect();
    graph
        .vars()
        .variables()
        .values()
        .filter(|v| !v.is_deleted())
        .filter(|v| collections.contains(&v.collection_id))
        .filter(|v| kind.as_ref().is_none_or(|k| v.type_.as_str() == k))
        .count()
}
