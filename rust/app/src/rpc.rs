//! The read commands of `packages/core/src/rpc/read-commands.ts` on the Rust graph (`info`,
//! `pages`, `tree`, `find`), and the CLI's printing of their results.

use indexmap::IndexMap;
use serde_json::{Value, json};

use std::cell::RefCell;

use crate::Out;
use crate::doc::{self, Doc, children, kind, name, num};
use scene_graph::scene::mutation_impact::SceneMutationImpact;
use scene_graph::scene::{Delivery, Flags, Graph};
use scene_graph::types::{JsString, SceneNode};

thread_local! {
    /// The pending layout edits a CLI tool session has not laid out yet: TS's per-graph
    /// `pendingByGraph` recorder, kept across `shell` lines.
    static TOOL_PENDING_LAYOUT: RefCell<SceneMutationImpact> = RefCell::new(SceneMutationImpact::new());
}

/// `startPendingLayout` for a fresh CLI tool session.
pub fn reset_tool_pending_layout() {
    TOOL_PENDING_LAYOUT.with(|pending| *pending.borrow_mut() = SceneMutationImpact::new());
}

/// `flushPendingLayout(graph)`: lays out the edits recorded since the last read, feeding the
/// archive tracker and returning the journal deliveries the layout pass wrote.
fn flush_tool_pending_layout_events(doc: &mut Doc) -> Vec<(Delivery, Flags)> {
    let pending = TOOL_PENDING_LAYOUT.with(|cell| std::mem::take(&mut *cell.borrow_mut()));
    if !pending.changed_node_ids.is_empty() {
        let mut changed: Vec<JsString> = Vec::new();
        for id in pending
            .changed_node_ids
            .iter()
            .chain(&pending.previous_parent_ids)
            .chain(&pending.current_parent_ids)
        {
            if !changed.contains(id) {
                changed.push(id.clone());
            }
        }
        let created: Vec<JsString> = pending.created_node_ids.iter().cloned().collect();
        let _ = core_editor::e9::layout_for_impact(doc.graph_mut(), &changed, &created);
    }
    doc.drain_graph_events()
}

/// `flushPendingLayout(graph)` before a CLI save or preview.
pub fn flush_tool_pending_layout(doc: &mut Doc) {
    let _ = doc.drain_graph_events();
    let _ = flush_tool_pending_layout_events(doc);
}

fn record_unfiltered(events: &[(Delivery, Flags)], impact: &mut SceneMutationImpact) {
    for (delivery, _) in events {
        if let Delivery::Node(event) = delivery {
            impact.record(event);
        }
    }
}

fn record_pending(events: &[(Delivery, Flags)], impact: &mut SceneMutationImpact) {
    for (delivery, flags) in events {
        if flags.layout || flags.derived_layout || flags.imported_state {
            continue;
        }
        if let Delivery::Node(event) = delivery {
            impact.record(event);
        }
    }
}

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

/// `colorToHex` for a `NodeResult` fill color.
fn color_hex(color: &Value) -> Option<String> {
    color.get("r")?;
    sg_color::color_to_hex(color.clone()).ok()
}

/// agentfmt's `node`: the entity line and its details, as `commands/node.ts` lists them.
fn format_node(data: &Value) -> String {
    let text = |key: &str| data.get(key).and_then(Value::as_str).unwrap_or("");
    let number = |key: &str| data.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let js = crate::jsjson::number;
    let mut lines = vec![entity(&format_type(text("type")), text("name"), text("id"))];
    lines.push(format!(
        "  box: {}×{} at ({}, {})",
        js(number("width")),
        js(number("height")),
        js(number("x")),
        js(number("y"))
    ));
    if let Some(parent) = data.get("parent").filter(|parent| parent.is_object()) {
        lines.push(format!(
            "  parent: {} ({})",
            parent["name"].as_str().unwrap_or(""),
            parent["id"].as_str().unwrap_or("")
        ));
    }
    if let Some(value) = data.get("text").and_then(Value::as_str)
        && !value.is_empty()
    {
        lines.push(format!("  text: {value}"));
    }
    if let Some(fills) = data.get("fills").and_then(Value::as_array)
        && let Some(fill) = fills.iter().find(|fill| {
            fill["type"].as_str() == Some("SOLID") && fill["visible"].as_bool() == Some(true)
        })
        && let Some(hex) = color_hex(&fill["color"])
    {
        let opacity = fill["opacity"].as_f64().unwrap_or(1.0);
        lines.push(format!(
            "  fill: {}",
            if opacity < 1.0 {
                format!("{hex} {}%", js(js_round(opacity * 100.0)))
            } else {
                hex
            }
        ));
    }
    if number("cornerRadius") != 0.0 {
        lines.push(format!("  radius: {}px", js(number("cornerRadius"))));
    }
    if number("rotation") != 0.0 {
        lines.push(format!("  rotate: {}°", js(js_round(number("rotation")))));
    }
    if number("opacity") < 1.0 {
        lines.push(format!("  opacity: {}", js(number("opacity"))));
    }
    if data["visible"].as_bool() == Some(false) {
        lines.push("  visible: false".into());
    }
    if data["locked"].as_bool() == Some(true) {
        lines.push("  locked: true".into());
    }
    if let Some(family) = data.get("fontFamily").and_then(Value::as_str)
        && !family.is_empty()
    {
        lines.push(format!("  font: {}px {family}", js(number("fontSize"))));
    }
    if let Some(layout) = data.get("layoutMode").and_then(Value::as_str)
        && layout != "NONE"
    {
        lines.push(format!("  layout: {}", layout.to_lowercase()));
    }
    if number("children") > 0.0 {
        lines.push(format!("  children: {}", js(number("children"))));
    }
    if let Some(bound) = data.get("boundVariables").and_then(Value::as_object) {
        for (field, name) in bound {
            lines.push(format!("  var:{field}: {}", name.as_str().unwrap_or("")));
        }
    }
    lines.join("\n")
}

/// A `V` result as JSON in the property order the command built it; the driver's `encode` sorts
/// keys for its comparisons, which would reorder the printed result.
fn value_json(value: &core_editor::e8::value::V) -> Value {
    use core_editor::e8::value::{OtherKind, V};
    match value {
        V::Undef | V::Null | V::Mixed | V::Func => Value::Null,
        // `JSON.stringify`: a Date via toJSON, a Set or Map as `{}`; a bigint cannot reach a
        // JSON tool reply, so it writes null rather than throwing here.
        V::Other(OtherKind::Date(text)) => {
            if text == "Invalid" {
                Value::Null
            } else {
                Value::String(text.clone())
            }
        }
        V::Other(OtherKind::Set(_) | OtherKind::Map(_)) => Value::Object(serde_json::Map::new()),
        V::Other(OtherKind::BigInt(_) | OtherKind::Other) => Value::Null,
        V::Bool(flag) => Value::Bool(*flag),
        V::Num(number) => serde_json::Number::from_f64(*number).map_or(Value::Null, Value::Number),
        V::Str(units) => Value::String(String::from_utf16_lossy(units)),
        V::Node(id) => Value::String(String::from_utf16_lossy(&id.0)),
        V::Bytes(bytes) => Value::Array(bytes.iter().map(|byte| Value::from(*byte)).collect()),
        V::Arr(items) => Value::Array(items.iter().map(value_json).collect()),
        V::Obj(fields) => {
            let mut object = serde_json::Map::new();
            for (key, item) in fields {
                if matches!(item, V::Undef) {
                    continue;
                }
                object.insert(String::from_utf16_lossy(key), value_json(item));
            }
            Value::Object(object)
        }
    }
}

/// Reorders an object's keys as `order` lists them, then the rest as they came, so a result whose
/// nested values the engine built sorted reads as the TS command builds it.
fn reorder(value: &mut Value, order: &[&str]) {
    let Value::Object(map) = value else {
        return;
    };
    let mut ordered = serde_json::Map::new();
    for key in order {
        if let Some(item) = map.remove(*key) {
            ordered.insert((*key).to_owned(), item);
        }
    }
    for (key, item) in std::mem::take(map) {
        ordered.insert(key, item);
    }
    *map = ordered;
}

/// `serializePaint`'s key order in a node result.
fn reorder_paints(value: &mut Value) {
    for key in ["fills", "strokes"] {
        if let Some(items) = value.get_mut(key).and_then(Value::as_array_mut) {
            for item in items {
                reorder(item, &["type", "color", "opacity", "visible", "blendMode"]);
                if let Some(color) = item.get_mut("color") {
                    reorder(color, &["r", "g", "b", "a"]);
                }
            }
        }
    }
}

/// `get_page_tree`'s tree entries, in the order `get_page_tree` builds them (`read.ts:326`).
fn reorder_page_tree(value: &mut Value) {
    fn entry(value: &mut Value) {
        if !value.is_object() {
            return;
        }
        reorder(value, &["id", "type", "name", "w", "h", "text", "children"]);
        if let Some(children) = value.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                entry(child);
            }
        }
    }
    if value.get("id").is_some() {
        entry(value);
        return;
    }
    if value.get("root").is_some() || value.get("tree").is_some() {
        reorder(value, &["root", "tree"]);
        if let Some(tree) = value.get_mut("tree") {
            entry(tree);
        }
        return;
    }
    reorder(value, &["page", "children"]);
    if let Some(children) = value.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            entry(child);
        }
    }
}

/// Restores the tool result's key order where the driver's encoder sorted it: `get_node`'s node
/// results and `get_page_tree`'s tree, as the TS tools build them.
pub fn reorder_tool_result(tool: &str, value: &mut Value) {
    if tool == "get_page_tree" {
        reorder_page_tree(value);
        return;
    }
    if tool == "get_font_status" {
        reorder(value, &["faithful", "faces", "issues"]);
        if let Some(faces) = value.get_mut("faces").and_then(Value::as_array_mut) {
            for face in faces {
                reorder(
                    face,
                    &[
                        "family",
                        "style",
                        "name",
                        "status",
                        "source",
                        "substituteFamily",
                        "reason",
                        "nodeIds",
                        "nodeNames",
                    ],
                );
            }
        }
        if let Some(issues) = value.get_mut("issues").and_then(Value::as_array_mut) {
            for issue in issues {
                reorder(
                    issue,
                    &[
                        "family",
                        "style",
                        "name",
                        "status",
                        "source",
                        "substituteFamily",
                        "reason",
                        "nodeIds",
                        "nodeNames",
                    ],
                );
            }
        }
        return;
    }
    if tool != "get_node" {
        return;
    }
    fn node_like(value: &mut Value) {
        if !value.is_object() {
            return;
        }
        reorder(
            value,
            &[
                "id",
                "type",
                "name",
                "x",
                "y",
                "width",
                "height",
                "fills",
                "strokes",
                "effects",
                "characters",
                "fontFamily",
                "fontSize",
                "fontWeight",
                "italic",
                "textAlignHorizontal",
                "textAlignVertical",
                "textAutoResize",
                "textDirection",
                "children",
                "boundVariables",
            ],
        );
        for key in ["fills", "strokes", "effects"] {
            if let Some(items) = value.get_mut(key).and_then(Value::as_array_mut) {
                for item in items {
                    reorder(
                        item,
                        &[
                            "type",
                            "visible",
                            "opacity",
                            "blendMode",
                            "color",
                            "boundVariables",
                        ],
                    );
                    if let Some(color) = item.get_mut("color") {
                        reorder(color, &["r", "g", "b", "a"]);
                    }
                }
            }
        }
        if let Some(bound) = value
            .get_mut("boundVariables")
            .and_then(Value::as_object_mut)
        {
            for entry in bound.values_mut() {
                reorder(entry, &["variableId", "variableName", "resolvedValue"]);
            }
        }
        if let Some(children) = value.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                if child.get("id").is_some() {
                    node_like(child);
                }
            }
        }
    }
    node_like(value);
}

/// `executeRPCCommand('node')` and the CLI's printing (`commands/node.ts`).
pub fn node(doc: &Doc, id: &str, json_out: bool, out: &mut Out) -> Result<(), String> {
    let mut args = core_editor::e11::rpc::Args::default();
    args.text
        .push(("id", JsString(id.encode_utf16().collect())));
    let value = core_editor::e11::rpc::execute(doc.graph(), "node", &args)?;
    let mut data = value_json(&value);
    reorder_paints(&mut data);
    if let Some(error) = data.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    if json_out {
        out.json(&data);
        return Ok(());
    }
    out.line("");
    out.line(&format_node(&data));
    out.line("");
    Ok(())
}

/// Runs tool operations on the document's graph, as `query` runs its `toolRun` script: the graph
/// moves into an editor for the run, and the `swapDocGraph` operation at both ends moves it back.
pub fn run_tool_ops(doc: &mut Doc, calls: &[Value]) -> Result<Vec<Value>, String> {
    if calls.len() != 1 {
        let mut ops = Vec::with_capacity(calls.len() + 4);
        ops.push(json!({ "op": "swapDocGraph" }));
        ops.push(json!({ "op": "editorCreate" }));
        ops.push(json!({ "op": "toolsCreate" }));
        ops.push(json!({ "op": "syncHostFonts" }));
        ops.extend(calls.iter().cloned());
        ops.push(json!({ "op": "swapDocGraph" }));
        return run_tool_script(doc, &ops);
    }
    let call = &calls[0];
    let is_tool = call.get("op").and_then(Value::as_str) == Some("toolRun");
    if !is_tool {
        let ops = vec![
            json!({ "op": "swapDocGraph" }),
            json!({ "op": "editorCreate" }),
            json!({ "op": "toolsCreate" }),
            json!({ "op": "syncHostFonts" }),
            call.clone(),
            json!({ "op": "swapDocGraph" }),
        ];
        return run_tool_script(doc, &ops);
    }
    // `runHeadlessTool`'s `editDocument` around a CLI tool call: flush the edits left pending
    // by earlier calls (the tool's first read), run the tool, size the text nodes the unfiltered
    // impact touched, and keep this edit's writes as the pending layout for the next call.
    let _ = doc.drain_graph_events();
    let flushed = flush_tool_pending_layout_events(doc);
    let ops = vec![
        json!({ "op": "swapDocGraph" }),
        json!({ "op": "editorCreate" }),
        json!({ "op": "toolsCreate" }),
        json!({ "op": "syncHostFonts" }),
        call.clone(),
        json!({ "op": "swapDocGraph" }),
    ];
    let results = run_tool_script(doc, &ops)?;
    let tool_events = doc.drain_graph_events();
    let mut impact = SceneMutationImpact::new();
    record_unfiltered(&flushed, &mut impact);
    record_unfiltered(&tool_events, &mut impact);
    let text_ids: Vec<JsString> = impact
        .changed_node_ids
        .iter()
        .filter(|id| {
            doc.graph()
                .node(id)
                .is_some_and(|node| kind(node) == "TEXT")
        })
        .cloned()
        .collect();
    size_cli_text_nodes(doc.graph_mut(), &text_ids)?;
    let size_events = doc.drain_graph_events();
    TOOL_PENDING_LAYOUT.with(|cell| {
        let mut pending = cell.borrow_mut();
        *pending = SceneMutationImpact::new();
        record_pending(&tool_events, &mut pending);
        record_pending(&size_events, &mut pending);
    });
    Ok(results)
}

fn run_tool_script(doc: &mut Doc, ops: &[Value]) -> Result<Vec<Value>, String> {
    let script_text = serde_json::to_string(&ops).map_err(|error| error.to_string())?;
    let placeholder = core_editor::e9::fresh_pen_graph()?;
    let held = std::mem::replace(doc.graph_mut(), placeholder);
    QUERY_GRAPH.with(|cell| *cell.borrow_mut() = Some(held));
    let run_result = sg_script::run_graph_script_with(&script_text, query_extra_ops);
    QUERY_GRAPH.with(|cell| {
        if let Some(restored) = cell.borrow_mut().take() {
            *doc.graph_mut() = restored;
        }
    });
    let output = run_result?;
    let parsed: Value = serde_json::from_str(&output).map_err(|error| error.to_string())?;
    let mut results: Vec<Value> = parsed["results"].as_array().cloned().unwrap_or_default();
    // The internal `syncHostFonts` op sits before the calls; keep the caller's result indices.
    if results.len() > 3 {
        results.remove(3);
    }
    Ok(results)
}

/// Applies lint fixes on the document's graph through an editor, as `editorApplyLintFixes` does;
/// returns how many were applied.
pub fn run_lint_fixes(doc: &mut Doc, requests: &Value) -> Result<f64, String> {
    let ops = vec![
        json!({ "op": "swapDocGraph" }),
        json!({ "op": "editorCreate" }),
        json!({ "op": "editorApplyLintFixes", "requests": requests }),
        json!({ "op": "swapDocGraph" }),
    ];
    let script_text = serde_json::to_string(&ops).map_err(|error| error.to_string())?;
    let placeholder = core_editor::e9::fresh_pen_graph()?;
    let held = std::mem::replace(doc.graph_mut(), placeholder);
    QUERY_GRAPH.with(|cell| *cell.borrow_mut() = Some(held));
    let run_result = sg_script::run_graph_script_with(&script_text, lint_fix_extra_ops);
    QUERY_GRAPH.with(|cell| {
        if let Some(restored) = cell.borrow_mut().take() {
            *doc.graph_mut() = restored;
        }
    });
    let output = run_result?;
    let parsed: Value = serde_json::from_str(&output).map_err(|error| error.to_string())?;
    let results = parsed["results"].as_array().cloned().unwrap_or_default();
    let result = results.get(2).cloned().unwrap_or(Value::Null);
    if let Some(error) = result.get("error").and_then(Value::as_str) {
        return Err(error.strip_prefix("Error: ").unwrap_or(error).to_owned());
    }
    Ok(result["ok"].as_f64().unwrap_or(0.0))
}

fn lint_fix_extra_ops(
    script: &mut sg_script::Script,
    g: &mut Graph,
    name: &str,
    op: sg_script::Op<'_>,
) -> Option<Result<String, String>> {
    if name == "swapDocGraph" {
        QUERY_GRAPH.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(held) = slot.take() {
                *slot = Some(std::mem::replace(g, held));
            }
        });
        return Some(Ok("null".to_owned()));
    }
    core_editor::driver::editor_ops(script, g, name, op, Some(core_editor::e7::ops))
}

pub enum QueryFailure {
    Decline(String),
    Error(String),
}

std::thread_local! {
    static QUERY_GRAPH: std::cell::RefCell<Option<Graph>> = const { std::cell::RefCell::new(None) };
}

fn query_extra_ops(
    script: &mut sg_script::Script,
    g: &mut Graph,
    name: &str,
    op: sg_script::Op<'_>,
) -> Option<Result<String, String>> {
    if name == "swapDocGraph" {
        QUERY_GRAPH.with(|cell| {
            let mut slot = cell.borrow_mut();
            if let Some(held) = slot.take() {
                *slot = Some(std::mem::replace(g, held));
            }
        });
        return Some(Ok("null".to_owned()));
    }
    if name == "syncHostFonts" {
        return Some(sync_tool_fonts(script));
    }
    core_editor::driver::editor_ops(script, g, name, op, Some(core_editor::e10::ops))
}

/// `resolveFontReadiness` + `sizeAutoResizingText` for the text nodes an edit touched.
fn size_cli_text_nodes(g: &mut Graph, text_ids: &[JsString]) -> Result<(), String> {
    if text_ids.is_empty() {
        return Ok(());
    }
    if let Ok(host) = core_font_host::process_host() {
        host.borrow_mut()
            .resolve_graph_fonts(g, text_ids, "", false)?;
    }
    for id in text_ids {
        let _ = core_editor::e6::size_auto_resizing_text(g, id, false);
    }
    Ok(())
}

/// Gives the E10 font state the session's process font host: its loaded faces and their sources,
/// and a loader for faces a tool asks for (`fontManager` in TS is the host itself).
pub(crate) fn sync_tool_fonts(script: &mut sg_script::Script) -> Result<String, String> {
    let Some(host) = core_font_host::shared() else {
        return Ok("null".to_owned());
    };
    let families = host.borrow().list_families();
    let entries: Vec<(String, String, Option<String>, Vec<u8>)> = host
        .borrow()
        .loaded_entries()
        .into_iter()
        .map(|(family, style, source, data)| {
            (
                family,
                style,
                source.map(|source| source.as_str().to_owned()),
                data.bytes().to_vec(),
            )
        })
        .collect();
    core_editor::driver::with_editor(script, |e| {
        let host_for_loader = host.clone();
        e.e10
            .font_manager
            .borrow_mut()
            .set_host_loader(std::rc::Rc::new(move |family: &str, style: &str| {
                let mut host = host_for_loader.borrow_mut();
                if !host.load_font(family, style, "").unwrap_or(false) {
                    return None;
                }
                let source = host
                    .loaded_font_source(family, style)
                    .map(|source| source.as_str().to_owned());
                let bytes = host.loaded_data(family, style)?;
                Some((bytes, source))
            }));
        let mut manager = e.e10.font_manager.borrow_mut();
        for (family, style, source, bytes) in entries {
            manager.mark_host_face(&family, &style, bytes, source);
            let pair = (family, style);
            if !e.e10.loaded_fonts.contains(&pair) {
                e.e10.loaded_fonts.push(pair);
            }
        }
        manager.set_host_families(families);
        Ok(())
    })?;
    Ok("null".to_owned())
}

pub fn query(
    doc: &mut Doc,
    page: &PageArg,
    selector: &str,
    limit: usize,
    json_out: bool,
    out: &mut Out,
) -> Result<(), QueryFailure> {
    if let Some(gap) = &doc.layout_gap {
        return Err(QueryFailure::Decline(gap.clone()));
    }
    let pages: Vec<String> = picked(doc, page, true).into_iter().map(name).collect();
    let mut collected: Vec<(String, String, String, f64, f64, f64, f64)> = Vec::new();
    if !pages.is_empty() {
        let mut ops = Vec::with_capacity(pages.len() + 4);
        ops.push(json!({ "op": "swapDocGraph" }));
        ops.push(json!({ "op": "editorCreate" }));
        ops.push(json!({ "op": "toolsCreate" }));
        for p_name in &pages {
            ops.push(json!({
                "op": "toolRun",
                "name": "query_nodes",
                "args": { "selector": selector, "page": p_name, "limit": limit }
            }));
        }
        ops.push(json!({ "op": "swapDocGraph" }));
        let script_text =
            serde_json::to_string(&ops).map_err(|e| QueryFailure::Decline(e.to_string()))?;

        let placeholder = core_editor::e9::fresh_pen_graph().map_err(QueryFailure::Decline)?;
        let held = std::mem::replace(doc.graph_mut(), placeholder);
        QUERY_GRAPH.with(|cell| {
            *cell.borrow_mut() = Some(held);
        });
        let run_result = sg_script::run_graph_script_with(&script_text, query_extra_ops);
        QUERY_GRAPH.with(|cell| {
            if let Some(restored) = cell.borrow_mut().take() {
                *doc.graph_mut() = restored;
            }
        });
        let output = run_result.map_err(QueryFailure::Decline)?;
        let parsed: Value =
            serde_json::from_str(&output).map_err(|e| QueryFailure::Decline(e.to_string()))?;
        let results = parsed["results"].as_array().map_or(&[][..], Vec::as_slice);
        let graph = doc.graph();
        let end = results.len().saturating_sub(1);
        for res in results.get(3..end).unwrap_or(&[]) {
            if let Some(err) = res["error"].as_str() {
                return Err(QueryFailure::Decline(err.to_owned()));
            }
            let ok = &res["ok"];
            if let Some(err) = ok["error"].as_str() {
                return Err(QueryFailure::Error(err.to_owned()));
            }
            let Some(nodes) = ok["nodes"].as_array() else {
                continue;
            };
            for item in nodes {
                if collected.len() >= limit {
                    break;
                }
                let Some(id_str) = item["id"].as_str() else {
                    continue;
                };
                let id_js = JsString(id_str.encode_utf16().collect());
                let Some(node) = graph.node(&id_js) else {
                    continue;
                };
                collected.push((
                    id_str.to_owned(),
                    name(node),
                    kind(node),
                    js_round(num(&node.x)),
                    js_round(num(&node.y)),
                    js_round(num(&node.width)),
                    js_round(num(&node.height)),
                ));
            }
            if collected.len() >= limit {
                break;
            }
        }
    }

    if json_out {
        let list: Vec<Value> = collected
            .iter()
            .map(|(id, n, k, x, y, w, h)| {
                json!({ "id": id, "name": n, "type": k, "x": x, "y": y, "width": w, "height": h })
            })
            .collect();
        out.json(&Value::Array(list));
        return Ok(());
    }
    if collected.is_empty() {
        out.line("No nodes found.");
        return Ok(());
    }
    let count = collected.len();
    let items: Vec<(String, Vec<(String, String)>)> = collected
        .iter()
        .map(|(id, n, k, _, _, w, h)| {
            (
                entity(&format_type(k), &format!("{n}  {w}×{h}"), id),
                Vec::new(),
            )
        })
        .collect();
    out.stdout_raw(&format!(
        "\n  Found {count} node{}\n\n{}\n\n",
        if count > 1 { "s" } else { "" },
        crate::cmds::fmt_list(&items, false)
    ));
    Ok(())
}
