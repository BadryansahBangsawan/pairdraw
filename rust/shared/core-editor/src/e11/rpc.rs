//! The RPC commands (`packages/core/src/rpc/`): `executeRPCCommand(graph, name, args)`, which the
//! app's automation bridge and the CLI call with the document's graph. Results are plain values
//! (`V`), written by the driver with their keys sorted.
//!
//! `query` runs slice E10's XPath evaluator over the pages asked for. `tokens --format dtcg`
//! writes the design-token files of `design_tokens::export` (the same port the CLI uses),
//! formula and text/effect style tokens included. `info` counts the reader diagnostics the driver
//! registered for the graph (`registerReaderSession`), so a graph built by ops reports none.

use core_font_readiness::FontStatusSource;
use js_json::{Json, number_to_string};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::VarValue;
use scene_graph::types::{JsString, SceneNode};
use serde_json::{Map, Value};

use crate::e8::value::{V, node_object, units};
use crate::{R, child_ids, kind};

/// The arguments the commands read, as the driver checked them.
#[derive(Default)]
pub struct Args {
    pub text: Vec<(&'static str, JsString)>,
    pub nums: Vec<(&'static str, f64)>,
    pub flags: Vec<(&'static str, bool)>,
    /// The ids and page names given as another type, which equal no layer's, with their
    /// truthiness; `text` holds `String(value)` for the message.
    pub untyped: Vec<(&'static str, bool)>,
}

impl Args {
    pub(crate) fn text(&self, key: &str) -> Option<&JsString> {
        self.text.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }
    fn num(&self, key: &str) -> Option<f64> {
        self.nums.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }
    fn flag(&self, key: &str) -> Option<bool> {
        self.flags.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }
    fn untyped(&self, key: &str) -> Option<bool> {
        self.untyped
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    }
    /// A text argument as JS truthiness reads it: absent and `""` are both falsy.
    fn truthy_text(&self, key: &str) -> Option<&JsString> {
        self.text(key)
            .filter(|t| self.untyped(key).unwrap_or(!t.0.is_empty()))
    }
    /// `value === args[key]` for a string value.
    fn equals(&self, key: &str, value: &JsString) -> bool {
        self.untyped(key).is_none() && self.text(key) == Some(value)
    }
}

/// `executeRPCCommand(graph, name, args)`.
pub fn execute(g: &Graph, name: &str, args: &Args) -> R<V> {
    match name {
        "info" => info(g),
        "font-status" => font_status(g),
        "pages" => Ok(pages(g)),
        "tree" => Ok(tree(g, args)),
        "find" => Ok(find(g, args)),
        "query" => query_command(g, args),
        "node" => Ok(node(g, args)),
        "variables" => variables(g, args),
        "tokens" => tokens(g, args),
        "analyze_colors" => analyze_colors(g, args),
        "analyze_typography" => Ok(analyze_typography(g)),
        "analyze_spacing" => Ok(analyze_spacing(g)),
        "analyze_clusters" => Ok(analyze_clusters(g, args)),
        "analyze_overlaps" => analyze_overlaps(g, args),
        _ => Err(format!("Error: Unknown command: {name}")),
    }
}

// --- shared readers -----------------------------------------------------------------------------

fn s(text: &str) -> V {
    V::Str(units(text))
}

fn js(text: &JsString) -> V {
    V::Str(text.0.clone())
}

fn num(n: f64) -> V {
    V::Num(n)
}

fn count(n: usize) -> V {
    #[expect(clippy::cast_precision_loss, reason = "a node count")]
    V::Num(n as f64)
}

fn object(fields: Vec<(&str, V)>) -> V {
    V::Obj(fields.into_iter().map(|(k, v)| (units(k), v)).collect())
}

/// `Math.round`, keeping `-0` for the negative values that round to zero.
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && (x < 0.0 || x.is_sign_negative()) {
        -0.0
    } else {
        r
    }
}

/// `array.slice(0, end)`'s length for an array of `len`.
fn slice_end(len: usize, end: f64) -> usize {
    #[expect(clippy::cast_precision_loss, reason = "a list length")]
    let len_f = len as f64;
    let rel = if end.is_nan() { 0.0 } else { end.trunc() };
    let at = if rel < 0.0 {
        (len_f + rel).max(0.0)
    } else {
        rel.min(len_f)
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=len"
    )]
    let at = at as usize;
    at
}

/// The node's fields as the TS node object holds them.
fn fields(node: &SceneNode) -> V {
    node_object(node)
}

fn str_of(v: &V) -> Vec<u16> {
    match v {
        V::Str(u) => u.clone(),
        _ => Vec::new(),
    }
}

fn num_of(v: &V) -> f64 {
    match v {
        V::Num(n) => *n,
        _ => f64::NAN,
    }
}

fn type_is(node: &SceneNode, t: &str) -> bool {
    kind(node) == t
}

/// `walkNodes(graph, rootId, fn)`: depth first; `false` from `f` stops the walk.
fn walk(g: &Graph, id: &JsString, f: &mut dyn FnMut(&SceneNode) -> bool) -> bool {
    let Some(node) = g.node(id) else {
        return true;
    };
    if !f(node) {
        return false;
    }
    for child in child_ids(node) {
        if !walk(g, child, f) {
            return false;
        }
    }
    true
}

fn pages_of(g: &Graph) -> Vec<&SceneNode> {
    g.get_pages(false)
        .iter()
        .filter_map(|id| g.node(id))
        .collect()
}

fn page_name(page: &SceneNode) -> JsString {
    page.name.value().cloned().unwrap_or_default()
}

fn page_id(page: &SceneNode) -> JsString {
    page.id.value().cloned().unwrap_or_default()
}

/// `pickedPages(graph, args, fallback)`.
fn picked<'a>(g: &'a Graph, args: &Args, fallback: Vec<&'a SceneNode>) -> Vec<&'a SceneNode> {
    let pages = pages_of(g);
    if args.truthy_text("page_id").is_some() {
        return pages
            .into_iter()
            .filter(|p| args.equals("page_id", &page_id(p)))
            .collect();
    }
    if args.truthy_text("page").is_some() {
        return pages
            .into_iter()
            .filter(|p| args.equals("page", &page_name(p)))
            .take(1)
            .collect();
    }
    fallback
}

/// `missingPageError(graph, args)`, keeping every UTF-16 unit of the names.
fn missing_page_value(g: &Graph, args: &Args) -> V {
    let pages = pages_of(g);
    let (label, available): (Vec<u16>, Vec<Vec<u16>>) = match args.truthy_text("page_id") {
        Some(id) => (id.0.clone(), pages.iter().map(|p| page_id(p).0).collect()),
        None => (
            args.text("page").map(|t| t.0.clone()).unwrap_or_default(),
            pages.iter().map(|p| page_name(p).0).collect(),
        ),
    };
    let joined: Vec<u16> = available.join(&units(", ")[..]);
    V::Str(
        [
            units("Page \""),
            label,
            units("\" not found. Available: "),
            joined,
        ]
        .concat(),
    )
}

fn frame(n: &V) -> Vec<(&'static str, V)> {
    vec![
        ("x", num(js_round(num_of(&n.get("x"))))),
        ("y", num(js_round(num_of(&n.get("y"))))),
        ("width", num(js_round(num_of(&n.get("width"))))),
        ("height", num(js_round(num_of(&n.get("height"))))),
    ]
}

// --- info, font-status, pages ----------------------------------------------------------------

fn bump(map: &mut Vec<(Vec<u16>, V)>, key: Vec<u16>, by: f64) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some((_, V::Num(n))) => *n += by,
        Some(slot) => slot.1 = V::Num(by),
        None => map.push((key, V::Num(by))),
    }
}

fn put(map: &mut Vec<(Vec<u16>, V)>, key: Vec<u16>, value: V) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => map.push((key, value)),
    }
}

fn info(g: &Graph) -> R<V> {
    let diagnostics = normalized_diagnostics(g)?;
    let pages = pages_of(g);
    let mut total = 0usize;
    let mut types: Vec<(Vec<u16>, V)> = Vec::new();
    let mut fonts: Vec<Vec<u16>> = Vec::new();
    let mut page_counts: Vec<(Vec<u16>, V)> = Vec::new();
    for page in &pages {
        let before = total;
        for child in child_ids(page) {
            walk(g, child, &mut |node| {
                total += 1;
                bump(&mut types, units(kind(node)), 1.0);
                let family = node
                    .font_family
                    .value()
                    .map(|f| f.0.clone())
                    .unwrap_or_default();
                if !family.is_empty() && !fonts.contains(&family) {
                    fonts.push(family);
                }
                true
            });
        }
        // Assigning a number to `pageCounts.__proto__` keeps nothing.
        let name = page_name(page).0;
        if name != units("__proto__") {
            put(&mut page_counts, name, count(total - before));
        }
    }
    fonts.sort();
    Ok(object(vec![
        ("pages", count(pages.len())),
        ("totalNodes", count(total)),
        ("types", V::Obj(types)),
        ("fonts", V::Arr(fonts.into_iter().map(V::Str).collect())),
        ("pageCounts", V::Obj(page_counts)),
        ("diagnostics", reader_diagnostic_counts(&diagnostics)),
        (
            "diagnosticComponents",
            reader_diagnostic_components(g, &diagnostics)?,
        ),
    ]))
}

// --- reader diagnostics (`kiwi/fig/session/document-state.ts`) -----------------------------------

/// A `TypeError` JS throws reading a property of `undefined` or `null` (`value` is one of them).
fn read_type_error(value: &str, field: &str) -> String {
    format!("TypeError: Cannot read properties of {value} (reading '{field}')")
}

/// `entry.diagnostic` as `readerDiagnostics`/`readerDiagnosticComponents` read it: TS first reads
/// `.reason`, so a missing or `null` `diagnostic` throws before anything else.
fn diagnostic_of(entry: &Json) -> R<&Json> {
    match entry.get("diagnostic") {
        None => Err(read_type_error("undefined", "reason")),
        Some(Json::Null) => Err(read_type_error("null", "reason")),
        Some(value) => Ok(value),
    }
}

/// `readerDiagnostics(graph)`: a missing-target property report whose path names layers the file
/// holds is stale saved state, not a part the reader lost. A property entry without a usable
/// `diagnostic` throws the same `TypeError` TS reads from it.
fn normalized_diagnostics(g: &Graph) -> R<Vec<Json>> {
    super::registered_reader_diagnostics()
        .iter()
        .map(|entry| normalized_diagnostic(g, entry))
        .collect()
}

fn normalized_diagnostic(g: &Graph, entry: &Json) -> R<Json> {
    if json_text(entry.get("kind")).as_deref() != Some("property") {
        return Ok(entry.clone());
    }
    let diagnostic = diagnostic_of(entry)?;
    if json_text(diagnostic.get("reason")).as_deref() != Some("missing-target") {
        return Ok(entry.clone());
    }
    let path = match diagnostic.get("path") {
        None => return Err(read_type_error("undefined", "length")),
        Some(Json::Null) => return Err(read_type_error("null", "length")),
        Some(Json::Arr(path)) => path,
        Some(Json::Str(units)) => {
            if units.is_empty() {
                return Ok(entry.clone());
            }
            return Err("TypeError: diagnostic.path.every is not a function".to_owned());
        }
        // `diagnostic.path.length === 0` short-circuits before `.every`; a plain object can
        // carry a numeric `length: 0`.
        Some(Json::Obj(fields))
            if fields.iter().any(|(key, value)| {
                is_key(key, "length") && matches!(value, Json::Num(n) if *n == 0.0)
            }) =>
        {
            return Ok(entry.clone());
        }
        Some(_) => return Err("TypeError: diagnostic.path.every is not a function".to_owned()),
    };
    if path.is_empty() || !path.iter().all(|guid| guid_node(g, guid).is_some()) {
        return Ok(entry.clone());
    }
    let mut copy = entry.clone();
    let Json::Obj(entries) = &mut copy else {
        return Ok(copy);
    };
    let Some((_, Json::Obj(fields))) = entries
        .iter_mut()
        .find(|(key, _)| is_key(key, "diagnostic"))
    else {
        return Ok(copy);
    };
    let Some((_, reason)) = fields.iter_mut().find(|(key, _)| is_key(key, "reason")) else {
        return Ok(copy);
    };
    *reason = Json::Str("stale-target".encode_utf16().collect());
    Ok(copy)
}

/// `diagnosticReason`'s `absent` (`document-state.ts:197-202`): `targetAbsent === true`, or a
/// path with a layer the graph lacks. A present non-array path has no `.some`, which TS throws.
fn diagnostic_absent(g: &Graph, diagnostic: &Json) -> R<bool> {
    if matches!(diagnostic.get("targetAbsent"), Some(Json::Bool(true))) {
        return Ok(true);
    }
    match diagnostic.get("path") {
        None | Some(Json::Null) => Ok(false),
        Some(Json::Arr(path)) => Ok(path.iter().any(|guid| guid_node(g, guid).is_none())),
        Some(_) => Err("TypeError: diagnostic.path?.some is not a function".to_owned()),
    }
}

/// `a.localeCompare(b)` on two strings, as ICU's default collator orders them.
fn locale_order(left: &str, right: &str) -> std::cmp::Ordering {
    let left: Vec<u16> = left.encode_utf16().collect();
    let right: Vec<u16> = right.encode_utf16().collect();
    match scene_graph::scene::components::locale_compare(&left, &right) {
        order if order < 0.0 => std::cmp::Ordering::Less,
        order if order > 0.0 => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    }
}

/// `readerDiagnosticCounts(graph)`: the diagnostics counted by kind, sorted by kind.
fn reader_diagnostic_counts(diagnostics: &[Json]) -> V {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for entry in diagnostics {
        if let Some(kind) = json_text(entry.get("kind")) {
            match counts.iter_mut().find(|(name, _)| *name == kind) {
                Some((_, n)) => *n += 1,
                None => counts.push((kind, 1)),
            }
        }
    }
    counts.sort_by(|a, b| locale_order(&a.0, &b.0));
    V::Arr(
        counts
            .into_iter()
            .map(|(kind, n)| object(vec![("kind", s(&kind)), ("count", count(n))]))
            .collect(),
    )
}

/// One `ReaderDiagnosticComponent` being grouped.
struct DiagnosticGroup {
    id: Option<String>,
    name: String,
    count: usize,
    reasons: Vec<String>,
}

/// `readerDiagnosticComponents(graph)`: the diagnostics grouped under the component whose records
/// were skipped, stale-target ones left out, largest first. Every entry's `.reason` is read, so a
/// non-property entry without a `diagnostic` throws as in TS.
fn reader_diagnostic_components(g: &Graph, diagnostics: &[Json]) -> R<V> {
    let mut groups: Vec<(String, DiagnosticGroup)> = Vec::new();
    for entry in diagnostics {
        let diagnostic = diagnostic_of(entry)?;
        let reason_field = json_text(diagnostic.get("reason"));
        if reason_field.as_deref() == Some("stale-target") {
            continue;
        }
        let component_id = json_text(diagnostic.get("mainComponentId"))
            .or_else(|| json_text(diagnostic.get("componentId")));
        let component = component_id
            .as_deref()
            .and_then(|id| g.node(&JsString::from(id)));
        let parent = component
            .and_then(|node| node.parent_id.value().and_then(|p| p.clone()))
            .and_then(|id| g.node(&id));
        let node = match (component, parent) {
            (Some(component), Some(parent))
                if kind(component) == "COMPONENT" && kind(parent) == "COMPONENT_SET" =>
            {
                Some(parent)
            }
            (component, _) => component,
        };
        let id = node
            .and_then(|node| node.id.value().cloned())
            .map(|id| String::from_utf16_lossy(&id.0))
            .or_else(|| component_id.clone());
        let name = node
            .and_then(|node| node.name.value().cloned())
            .map(|name| String::from_utf16_lossy(&name.0))
            .or_else(|| component_id.clone())
            .unwrap_or_else(|| "Unknown component".to_owned());
        let key = id.clone().unwrap_or_else(|| name.clone());
        let absent = diagnostic_absent(g, diagnostic)?;
        let library_key = |node: Option<&SceneNode>| {
            node.and_then(|node| node.source_library_key.value().and_then(|k| k.clone()))
                .is_some_and(|key| !key.0.is_empty())
        };
        let reason = if absent && (library_key(node) || library_key(component)) {
            "library-not-loaded".to_owned()
        } else if reason_field.as_deref() == Some("ambiguous-target") {
            "ambiguous-target".to_owned()
        } else {
            "missing-target".to_owned()
        };
        match groups.iter_mut().find(|(group_key, _)| *group_key == key) {
            Some((_, group)) => {
                group.count += 1;
                if !group.reasons.contains(&reason) {
                    group.reasons.push(reason);
                }
            }
            None => groups.push((
                key,
                DiagnosticGroup {
                    id,
                    name,
                    count: 1,
                    reasons: vec![reason],
                },
            )),
        }
    }
    let mut groups: Vec<DiagnosticGroup> = groups.into_iter().map(|(_, group)| group).collect();
    groups.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| locale_order(&left.name, &right.name))
    });
    Ok(V::Arr(
        groups
            .into_iter()
            .map(|group| {
                let id = group.id.map_or(V::Null, |id| s(&id));
                let reasons = group.reasons.into_iter().map(|reason| s(&reason)).collect();
                object(vec![
                    ("id", id),
                    ("name", s(&group.name)),
                    ("count", count(group.count)),
                    ("reasons", V::Arr(reasons)),
                ])
            })
            .collect(),
    ))
}

fn is_key(key: &[u16], name: &str) -> bool {
    key == name.encode_utf16().collect::<Vec<u16>>().as_slice()
}

fn json_text(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    }
}

/// The node a GUID path entry names (`${sessionID}:${localID}`).
fn guid_node<'a>(g: &'a Graph, guid: &Json) -> Option<&'a SceneNode> {
    let text = |value: Option<&Json>| match value {
        Some(Json::Num(n)) => Some(number_text(*n)),
        Some(Json::Str(units)) => Some(String::from_utf16_lossy(units)),
        _ => None,
    };
    let id = format!(
        "{}:{}",
        text(guid.get("sessionID"))?,
        text(guid.get("localID"))?
    );
    g.node(&JsString::from(id.as_str()))
}

/// `String(number)`: a number as the driver's ids spell it.
fn number_text(n: f64) -> String {
    js_json::number_to_string(n)
}

/// A `js-out` value as a driver value.
fn from_out(value: js_out::V) -> V {
    match value {
        js_out::V::Null => V::Null,
        js_out::V::Bool(b) => V::Bool(b),
        js_out::V::Num(n) => V::Num(n),
        js_out::V::Str(u) => V::Str(u),
        js_out::V::Arr(items) => V::Arr(items.into_iter().map(from_out).collect()),
        js_out::V::Obj(fields) => V::Obj(
            fields
                .into_iter()
                .map(|(k, v)| (units(k), from_out(v)))
                .collect(),
        ),
    }
}

/// The pages `font-status` reads, or the root of a document without pages.
fn font_roots(g: &Graph) -> Vec<JsString> {
    let mut ids: Vec<JsString> = g.get_pages(false);
    if ids.is_empty() {
        ids.push(g.root_id().clone());
    }
    ids
}

fn font_status(g: &Graph) -> R<V> {
    core_font_readiness::font_readiness(g, &font_roots(g)).map(from_out)
}

/// `font-status` as an app with a live font manager answers it, once it loaded the faces.
pub fn font_status_with(g: &Graph, fonts: &dyn FontStatusSource) -> R<V> {
    core_font_readiness::font_readiness_with(g, &font_roots(g), fonts).map(from_out)
}

fn count_descendants(g: &Graph, id: &JsString) -> usize {
    let mut n = 0;
    walk(g, id, &mut |_| {
        n += 1;
        true
    });
    n
}

fn pages(g: &Graph) -> V {
    V::Arr(
        pages_of(g)
            .into_iter()
            .map(|page| {
                let nodes: usize = child_ids(page)
                    .iter()
                    .map(|id| count_descendants(g, id))
                    .sum();
                object(vec![
                    ("id", js(&page_id(page))),
                    ("name", js(&page_name(page))),
                    ("nodes", count(nodes)),
                ])
            })
            .collect(),
    )
}

// --- tree, find, node --------------------------------------------------------------------------

fn tree_node(g: &Graph, id: &JsString, depth: f64, max: f64) -> Option<V> {
    let node = g.node(id)?;
    let n = fields(node);
    let mut out = vec![
        ("id", n.get("id")),
        ("name", n.get("name")),
        ("type", n.get("type")),
    ];
    out.extend(frame(&n));
    let children = child_ids(node);
    if !children.is_empty() && depth < max {
        out.push((
            "children",
            V::Arr(
                children
                    .iter()
                    .filter_map(|c| tree_node(g, c, depth + 1.0, max))
                    .collect(),
            ),
        ));
    }
    Some(object(out))
}

fn tree(g: &Graph, args: &Args) -> V {
    let max = args.num("depth").unwrap_or(f64::INFINITY);
    let first: Vec<&SceneNode> = pages_of(g).into_iter().take(1).collect();
    let Some(page) = picked(g, args, first).into_iter().next() else {
        return object(vec![("error", missing_page_value(g, args))]);
    };
    object(vec![
        (
            "page",
            object(vec![
                ("id", js(&page_id(page))),
                ("name", js(&page_name(page))),
                ("type", s(kind(page))),
            ]),
        ),
        (
            "children",
            V::Arr(
                child_ids(page)
                    .iter()
                    .filter_map(|c| tree_node(g, c, 0.0, max))
                    .collect(),
            ),
        ),
    ])
}

/// `String.prototype.toLowerCase` / `toUpperCase` on UTF-16 text.
fn lower(text: &[u16]) -> Vec<u16> {
    String::from_utf16_lossy(text)
        .to_lowercase()
        .encode_utf16()
        .collect()
}

fn upper(text: &[u16]) -> Vec<u16> {
    String::from_utf16_lossy(text)
        .to_uppercase()
        .encode_utf16()
        .collect()
}

fn contains(haystack: &[u16], needle: &[u16]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

fn find(g: &Graph, args: &Args) -> V {
    let max = args.num("limit").unwrap_or(100.0);
    let name_pattern = args.text("name").map(|t| lower(&t.0));
    let type_filter = args.text("type").map(|t| upper(&t.0));
    let mut results: Vec<V> = Vec::new();
    let all = pages_of(g);
    for page in picked(g, args, all) {
        for child in child_ids(page) {
            let cont = walk(g, child, &mut |node| {
                #[expect(clippy::cast_precision_loss, reason = "a result count")]
                if results.len() as f64 >= max {
                    return false;
                }
                let name = node.name.value().map(|n| n.0.clone()).unwrap_or_default();
                let matches_name = name_pattern
                    .as_ref()
                    .is_none_or(|p| p.is_empty() || contains(&lower(&name), p));
                let t = kind(node);
                let matches_type = type_filter.as_ref().is_none_or(|f| {
                    f.is_empty()
                        || units(t) == *f
                        || (*f == units("RECTANGLE") && t == "ROUNDED_RECTANGLE")
                });
                if matches_name && matches_type {
                    let n = fields(node);
                    results.push(object(vec![
                        ("id", n.get("id")),
                        ("name", n.get("name")),
                        ("type", n.get("type")),
                        ("width", num(js_round(num_of(&n.get("width"))))),
                        ("height", num(js_round(num_of(&n.get("height"))))),
                    ]));
                }
                true
            });
            if !cont {
                break;
            }
        }
    }
    V::Arr(results)
}

/// `shapeDetailFields(node)`.
fn shape_details(out: &mut Vec<(&'static str, V)>, n: &V) {
    let corners = [
        n.get("topLeftRadius"),
        n.get("topRightRadius"),
        n.get("bottomRightRadius"),
        n.get("bottomLeftRadius"),
    ];
    let independent = n.get("independentCorners").truthy();
    let differ = independent && corners.iter().any(|c| !strict_eq(c, &corners[0]));
    let uniform = if independent {
        corners[0].clone()
    } else {
        n.get("cornerRadius")
    };
    if differ {
        out.push(("topLeftRadius", corners[0].clone()));
        out.push(("topRightRadius", corners[1].clone()));
        out.push(("bottomRightRadius", corners[2].clone()));
        out.push(("bottomLeftRadius", corners[3].clone()));
    } else if matches!(uniform, V::Num(x) if x > 0.0) {
        out.push(("cornerRadius", uniform));
    }
    if n.get("isMask").truthy() {
        out.push(("isMask", V::Bool(true)));
        out.push(("maskType", n.get("maskType")));
    }
    if n.get("booleanOperation").truthy() {
        out.push(("booleanOperation", n.get("booleanOperation")));
    }
}

/// `a !== b` negated, for the plain values a node field holds.
fn strict_eq(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Num(x), V::Num(y)) => x == y,
        _ => a.same(b),
    }
}

const ELLIPSIS: u16 = 0x2026;

fn node(g: &Graph, args: &Args) -> V {
    let id = args.text("id");
    let known = id.filter(|_| args.untyped("id").is_none());
    let Some(node) = known.and_then(|id| g.node(id)) else {
        let label = id.map_or_else(|| units("undefined"), |t| t.0.clone());
        return object(vec![(
            "error",
            V::Str([units("Node \""), label, units("\" not found")].concat()),
        )]);
    };
    let n = fields(node);
    let parent = crate::truthy_parent(node).and_then(|p| g.node(p)).map(|p| {
        let pv = fields(p);
        object(vec![
            ("id", pv.get("id")),
            ("name", pv.get("name")),
            ("type", pv.get("type")),
        ])
    });
    let mut bound: Vec<(Vec<u16>, V)> = Vec::new();
    if let V::Obj(entries) = n.get("boundVariables") {
        for (field, var_id) in entries {
            let name = match &var_id {
                V::Str(u) => g
                    .vars()
                    .variables()
                    .get(&JsString(u.clone()))
                    .map(|v| V::Str(v.name.0.clone())),
                _ => None,
            };
            put(&mut bound, field, name.unwrap_or(var_id));
        }
    }
    let text = str_of(&n.get("text"));
    let text = if text.is_empty() {
        V::Null
    } else if text.len() > 200 {
        let mut cut = text[..200].to_vec();
        cut.push(ELLIPSIS);
        V::Str(cut)
    } else {
        V::Str(text)
    };
    let mut out = vec![
        ("id", n.get("id")),
        ("name", n.get("name")),
        ("type", n.get("type")),
    ];
    out.extend(frame(&n));
    for key in [
        "visible", "locked", "opacity", "rotation", "fills", "strokes", "effects",
    ] {
        out.push((key, n.get(key)));
    }
    shape_details(&mut out, &n);
    for key in [
        "blendMode",
        "layoutMode",
        "layoutDirection",
        "fontFamily",
        "fontSize",
        "fontWeight",
        "textDirection",
    ] {
        out.push((key, n.get(key)));
    }
    out.push(("text", text));
    out.push(("parent", parent.unwrap_or(V::Null)));
    out.push(("children", count(child_ids(node).len())));
    out.push(("boundVariables", V::Obj(bound)));
    object(out)
}

// --- variables, tokens -------------------------------------------------------------------------

fn color_json(c: &scene_graph::types::Color) -> Value {
    let mut m = Map::new();
    for (k, v) in [("r", c.r), ("g", c.g), ("b", c.b), ("a", c.a)] {
        m.insert(
            k.into(),
            serde_json::Number::from_f64(v).map_or(Value::Null, Value::Number),
        );
    }
    Value::Object(m)
}

fn hex(c: &scene_graph::types::Color) -> R<Vec<u16>> {
    Ok(units(
        &sg_color::color_to_hex(color_json(c))?.to_lowercase(),
    ))
}

/// `formatVariableValue(variable, graph)`.
fn variable_value(g: &Graph, v: &scene_graph::scene::variables::Variable) -> R<Vec<u16>> {
    let mode = g.get_active_mode_id(&v.collection_id);
    let raw = v
        .values_by_mode
        .0
        .iter()
        .find(|(k, _)| *k == mode)
        .map(|(_, raw)| raw);
    Ok(match raw {
        None => units("undefined"),
        Some(VarValue::Alias(id)) => {
            let name = g
                .vars()
                .variables()
                .get(id)
                .map_or(&id.0, |alias| &alias.name.0);
            [units("→ "), name.clone()].concat()
        }
        Some(VarValue::Color(c)) => hex(c)?,
        Some(
            raw @ (VarValue::Formula { .. }
            | VarValue::Compose { .. }
            | VarValue::Unsupported { .. }),
        ) => {
            let result = match g.resolve_variable(&v.id, Some(&mode), None) {
                None | Some(VarValue::Undefined) => units("—"),
                Some(VarValue::Color(c)) => hex(&c)?,
                Some(VarValue::Num(n)) => units(&number_to_string(n)),
                Some(VarValue::Str(t)) => t.0,
                Some(VarValue::Bool(b)) => units(&b.to_string()),
                // A raw expression object: `colorToHex` reads no channels and gives black.
                Some(_) => units("#000000"),
            };
            if matches!(raw, VarValue::Formula { .. }) {
                [
                    g.format_variable_formula(raw, None, None)?,
                    units(" = "),
                    result,
                ]
                .concat()
            } else {
                result
            }
        }
        Some(VarValue::Num(n)) => units(&number_to_string(*n)),
        Some(VarValue::Str(t)) => t.0.clone(),
        Some(VarValue::Bool(b)) => units(&b.to_string()),
        Some(VarValue::Undefined) => units("undefined"),
    })
}

fn variables(g: &Graph, args: &Args) -> R<V> {
    let type_filter = args.text("type").map(|t| upper(&t.0));
    let coll_filter = args.text("collection").map(|t| lower(&t.0));
    let mut collections = Vec::new();
    let mut total = 0usize;
    for coll_id in g.live_collections() {
        let Some(coll) = g.vars().collections().get(&coll_id) else {
            continue;
        };
        if let Some(filter) = coll_filter.as_ref().filter(|f| !f.is_empty())
            && !contains(&lower(&coll.name.0), filter)
        {
            continue;
        }
        let mut vars = Vec::new();
        for var_id in g.get_variables_for_collection(&coll_id) {
            let Some(var) = g.vars().variables().get(&var_id) else {
                continue;
            };
            if let Some(filter) = type_filter.as_ref().filter(|f| !f.is_empty())
                && units(var.type_.as_str()) != *filter
            {
                continue;
            }
            vars.push(object(vec![
                ("id", js(&var.id)),
                ("name", js(&var.name)),
                ("type", s(var.type_.as_str())),
                ("value", V::Str(variable_value(g, var)?)),
            ]));
        }
        if vars.is_empty() {
            continue;
        }
        total += vars.len();
        collections.push(object(vec![
            ("id", js(&coll.id)),
            ("name", js(&coll.name)),
            (
                "modes",
                V::Arr(coll.modes.iter().map(|m| js(&m.name)).collect()),
            ),
            ("variables", V::Arr(vars)),
        ]));
    }
    let n = collections.len();
    Ok(object(vec![
        ("collections", V::Arr(collections)),
        ("totalVariables", count(total)),
        ("totalCollections", count(n)),
    ]))
}

fn lossy(t: Option<&JsString>) -> Option<String> {
    t.map(|t| String::from_utf16_lossy(&t.0))
}

fn tokens(g: &Graph, args: &Args) -> R<V> {
    let format = lossy(args.text("format"));
    let collection = lossy(args.text("collection"));
    let type_ = lossy(args.text("type"));
    if format.as_deref() == Some("dtcg") {
        return design_token_files(g);
    }
    core_token_stylesheet::tokens_command(
        g,
        format.as_deref(),
        collection.as_deref(),
        type_.as_deref(),
    )
    .map(from_out)
}

/// `designTokenFiles` (`rpc/variables-command.ts:116`): `exportDesignTokens` as the `tokens`
/// result, its issues as the lines `designTokenIssueMessage` writes.
fn design_token_files(g: &Graph) -> R<V> {
    let export = design_tokens::export::export_design_tokens(g)?;
    let mut issues = Vec::with_capacity(export.issues.len());
    for issue in &export.issues {
        match design_tokens::port::design_token_issue_message(issue.clone())? {
            Value::String(text) => issues.push(V::Str(text.encode_utf16().collect())),
            _ => return Err("design token issue message is not a string".to_owned()),
        }
    }
    let files: Vec<V> = export
        .files
        .iter()
        .map(|file| {
            V::Obj(vec![
                (units("path"), V::Str(units(&file.path))),
                (units("content"), json_to_v(&file.content)),
            ])
        })
        .collect();
    Ok(V::Obj(vec![
        (units("css"), V::Str(Vec::new())),
        (units("tokenCount"), V::Num(g.live_variables().len() as f64)),
        (units("issues"), V::Arr(issues)),
        (units("files"), V::Arr(files)),
    ]))
}

/// A JSON value as a plain value: strings stay UTF-16 code units, keys keep their order.
fn json_to_v(value: &Value) -> V {
    match value {
        Value::Null => V::Null,
        Value::Bool(b) => V::Bool(*b),
        Value::Number(n) => V::Num(n.as_f64().unwrap_or(0.0)),
        Value::String(text) => V::Str(units(text)),
        Value::Array(items) => V::Arr(items.iter().map(json_to_v).collect()),
        Value::Object(map) => V::Obj(
            map.iter()
                .map(|(key, value)| (units(key), json_to_v(value)))
                .collect(),
        ),
    }
}

// --- analyze -----------------------------------------------------------------------------------

struct ColorInfo {
    hex: Vec<u16>,
    color: V,
    count: f64,
    variable_name: Option<Vec<u16>>,
}

fn v_json(v: &V) -> Value {
    match v {
        V::Num(n) => serde_json::Number::from_f64(*n).map_or(Value::Null, Value::Number),
        V::Str(u) => Value::String(String::from_utf16_lossy(u)),
        V::Bool(b) => Value::Bool(*b),
        V::Arr(items) => Value::Array(items.iter().map(v_json).collect()),
        V::Obj(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| (String::from_utf16_lossy(k), v_json(v)))
                .collect(),
        ),
        _ => Value::Null,
    }
}

fn color_hex(c: &V) -> R<Vec<u16>> {
    Ok(units(&sg_color::color_to_hex(v_json(c))?.to_lowercase()))
}

fn add_color(map: &mut Vec<ColorInfo>, c: &V) -> R<()> {
    let hex = color_hex(c)?;
    match map.iter_mut().find(|e| e.hex == hex) {
        Some(e) => e.count += 1.0,
        None => map.push(ColorInfo {
            hex,
            color: c.clone(),
            count: 1.0,
            variable_name: None,
        }),
    }
    Ok(())
}

fn list(v: &V) -> Vec<V> {
    match v {
        V::Arr(items) => items.clone(),
        _ => Vec::new(),
    }
}

fn is_str(v: &V, text: &str) -> bool {
    matches!(v, V::Str(u) if *u == units(text))
}

fn collect_colors(g: &Graph) -> R<(Vec<ColorInfo>, usize)> {
    let mut map: Vec<ColorInfo> = Vec::new();
    let mut total = 0;
    for node in g.nodes() {
        if type_is(node, "CANVAS") {
            continue;
        }
        total += 1;
        let n = fields(node);
        for fill in list(&n.get("fills")) {
            if !fill.get("visible").truthy() || !is_str(&fill.get("type"), "SOLID") {
                continue;
            }
            add_color(&mut map, &fill.get("color"))?;
        }
        for stroke in list(&n.get("strokes")) {
            if !stroke.get("visible").truthy() {
                continue;
            }
            add_color(&mut map, &stroke.get("color"))?;
        }
        for effect in list(&n.get("effects")) {
            if !effect.get("visible").truthy() || is_str(&effect.get("type"), "SHADER") {
                continue;
            }
            add_color(&mut map, &effect.get("color"))?;
        }
        if let V::Obj(bound) = n.get("boundVariables") {
            for (field, var_id) in bound {
                let f = String::from_utf16_lossy(&field);
                if !f.contains("fill") && !f.contains("stroke") && !f.contains("color") {
                    continue;
                }
                let V::Str(id) = var_id else { continue };
                let id = JsString(id);
                let Some(variable) = g.vars().variables().get(&id) else {
                    continue;
                };
                if let Some(VarValue::Color(c)) = g.resolve_variable(&id, None, None) {
                    let hex = hex(&c)?;
                    if let Some(e) = map.iter_mut().find(|e| e.hex == hex) {
                        e.variable_name = Some(variable.name.0.clone());
                    }
                }
            }
        }
    }
    Ok((map, total))
}

fn color_value(c: &ColorInfo) -> V {
    object(vec![
        ("hex", V::Str(c.hex.clone())),
        ("color", c.color.clone()),
        ("count", num(c.count)),
        (
            "variableName",
            c.variable_name.clone().map_or(V::Null, V::Str),
        ),
    ])
}

/// `orderBy(items, [key], ['desc'])`: stable, largest first.
fn by_desc<T>(items: &mut [T], key: impl Fn(&T) -> f64) {
    items.sort_by(|a, b| {
        key(b)
            .partial_cmp(&key(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

fn analyze_colors(g: &Graph, args: &Args) -> R<V> {
    let (colors, total) = collect_colors(g)?;
    let mut clusters: Vec<(Vec<usize>, f64)> = Vec::new();
    if args.flag("similar").unwrap_or(false) {
        let threshold = args.num("threshold").unwrap_or(15.0);
        let mut sorted: Vec<usize> = (0..colors.len())
            .filter(|i| colors[*i].variable_name.is_none())
            .collect();
        by_desc(&mut sorted, |i| colors[*i].count);
        let mut used: Vec<Vec<u16>> = Vec::new();
        for &i in &sorted {
            if used.contains(&colors[i].hex) {
                continue;
            }
            let mut members = vec![i];
            let mut total_count = colors[i].count;
            used.push(colors[i].hex.clone());
            for &j in &sorted {
                if used.contains(&colors[j].hex) {
                    continue;
                }
                let d =
                    sg_color::color_distance(v_json(&colors[i].color), v_json(&colors[j].color))?;
                if d <= threshold {
                    members.push(j);
                    total_count += colors[j].count;
                    used.push(colors[j].hex.clone());
                }
            }
            if members.len() > 1 {
                clusters.push((members, total_count));
            }
        }
        #[expect(clippy::cast_precision_loss, reason = "a cluster size")]
        by_desc(&mut clusters, |c| c.0.len() as f64);
    }
    let clusters: Vec<V> = clusters
        .into_iter()
        .map(|(members, total_count)| {
            object(vec![
                (
                    "colors",
                    V::Arr(members.iter().map(|i| color_value(&colors[*i])).collect()),
                ),
                ("suggestedHex", V::Str(colors[members[0]].hex.clone())),
                ("totalCount", num(total_count)),
            ])
        })
        .collect();
    let mut order: Vec<usize> = (0..colors.len()).collect();
    by_desc(&mut order, |i| colors[*i].count);
    Ok(object(vec![
        (
            "colors",
            V::Arr(order.iter().map(|i| color_value(&colors[*i])).collect()),
        ),
        ("totalNodes", count(total)),
        ("clusters", V::Arr(clusters)),
    ]))
}

fn text_length(v: &V) -> Vec<u16> {
    let value = number_to_string(num_of(&v.get("value")));
    if is_str(&v.get("unit"), "PIXELS") {
        units(&format!("{value}px"))
    } else {
        units(&format!("{value}%"))
    }
}

fn js_text(v: &V) -> Vec<u16> {
    match v {
        V::Str(u) => u.clone(),
        V::Num(n) => units(&number_to_string(*n)),
        V::Null => units("null"),
        V::Undef => units("undefined"),
        V::Bool(b) => units(&b.to_string()),
        _ => units("[object Object]"),
    }
}

fn analyze_typography(g: &Graph) -> V {
    let mut styles: Vec<(Vec<u16>, V, f64)> = Vec::new();
    let mut total = 0usize;
    for node in g.nodes() {
        if !type_is(node, "TEXT") {
            continue;
        }
        total += 1;
        let n = fields(node);
        let line_height = n.get("lineHeight");
        let lh = if matches!(line_height, V::Null) {
            units("auto")
        } else {
            text_length(&line_height)
        };
        let key: Vec<u16> = [
            js_text(&n.get("fontFamily")),
            units("|"),
            js_text(&n.get("fontSize")),
            units("|"),
            js_text(&n.get("fontWeight")),
            units("|"),
            lh.clone(),
        ]
        .concat();
        match styles.iter_mut().find(|(k, _, _)| *k == key) {
            Some(entry) => entry.2 += 1.0,
            None => {
                let style = (
                    n.get("fontFamily"),
                    n.get("fontSize"),
                    n.get("fontWeight"),
                    V::Str(lh),
                );
                styles.push((
                    key,
                    object(vec![
                        ("family", style.0),
                        ("size", style.1),
                        ("weight", style.2),
                        ("lineHeight", style.3),
                    ]),
                    1.0,
                ));
            }
        }
    }
    by_desc(&mut styles, |s| s.2);
    let styles: Vec<V> = styles
        .into_iter()
        .map(|(_, style, c)| {
            let V::Obj(mut fields) = style else {
                return style;
            };
            fields.push((units("count"), num(c)));
            V::Obj(fields)
        })
        .collect();
    object(vec![
        ("styles", V::Arr(styles)),
        ("totalTextNodes", count(total)),
    ])
}

/// A `Map<number, number>` count: keys compared as SameValueZero.
fn tally(map: &mut Vec<(f64, f64)>, value: f64) {
    match map
        .iter_mut()
        .find(|(k, _)| *k == value || (k.is_nan() && value.is_nan()))
    {
        Some(entry) => entry.1 += 1.0,
        None => map.push((value, 1.0)),
    }
}

fn analyze_spacing(g: &Graph) -> V {
    let mut gaps: Vec<(f64, f64)> = Vec::new();
    let mut paddings: Vec<(f64, f64)> = Vec::new();
    let mut total = 0usize;
    for node in g.nodes() {
        if type_is(node, "CANVAS") {
            continue;
        }
        let n = fields(node);
        if is_str(&n.get("layoutMode"), "NONE") {
            continue;
        }
        total += 1;
        for key in ["itemSpacing", "counterAxisSpacing"] {
            let v = num_of(&n.get(key));
            if v > 0.0 {
                tally(&mut gaps, v);
            }
        }
        for key in ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"] {
            let v = num_of(&n.get(key));
            if v > 0.0 {
                tally(&mut paddings, v);
            }
        }
    }
    let values = |mut map: Vec<(f64, f64)>| {
        by_desc(&mut map, |e| e.1);
        V::Arr(
            map.into_iter()
                .map(|(value, c)| object(vec![("value", num(value)), ("count", num(c))]))
                .collect(),
        )
    };
    object(vec![
        ("gaps", values(gaps)),
        ("paddings", values(paddings)),
        ("totalNodes", count(total)),
    ])
}

fn signature(g: &Graph, node: &SceneNode, n: &V) -> Vec<u16> {
    let mut child_types: Vec<(String, usize)> = Vec::new();
    for id in child_ids(node) {
        let Some(child) = g.node(id) else { continue };
        let t = kind(child).to_owned();
        match child_types.iter_mut().find(|(k, _)| *k == t) {
            Some(e) => e.1 += 1,
            None => child_types.push((t, 1)),
        }
    }
    child_types.sort_by(|a, b| {
        a.0.encode_utf16()
            .collect::<Vec<u16>>()
            .cmp(&b.0.encode_utf16().collect::<Vec<u16>>())
    });
    let child_part: Vec<String> = child_types
        .iter()
        .map(|(t, c)| format!("{t}:{c}"))
        .collect();
    let w = js_round(num_of(&n.get("width")) / 10.0) * 10.0;
    let h = js_round(num_of(&n.get("height")) / 10.0) * 10.0;
    units(&format!(
        "{}:{}x{}|{}",
        kind(node),
        number_to_string(w),
        number_to_string(h),
        child_part.join(",")
    ))
}

fn analyze_clusters(g: &Graph, args: &Args) -> V {
    let min_size = args.num("minSize").unwrap_or(30.0);
    let min_count = args.num("minCount").unwrap_or(2.0);
    let limit = args.num("limit").unwrap_or(20.0);
    let mut sigs: Vec<(Vec<u16>, Vec<V>)> = Vec::new();
    let mut total = 0usize;
    for node in g.nodes() {
        if type_is(node, "CANVAS") {
            continue;
        }
        total += 1;
        let n = fields(node);
        let (w, h) = (num_of(&n.get("width")), num_of(&n.get("height")));
        if w < min_size || h < min_size {
            continue;
        }
        if child_ids(node).is_empty() {
            continue;
        }
        let sig = signature(g, node, &n);
        let entry = object(vec![
            ("id", n.get("id")),
            ("name", n.get("name")),
            ("type", n.get("type")),
            ("width", num(js_round(w))),
            ("height", num(js_round(h))),
            ("childCount", count(child_ids(node).len())),
        ]);
        match sigs.iter_mut().find(|(k, _)| *k == sig) {
            Some(e) => e.1.push(entry),
            None => sigs.push((sig, vec![entry])),
        }
    }
    #[expect(clippy::cast_precision_loss, reason = "a cluster size")]
    let mut kept: Vec<(Vec<u16>, Vec<V>)> = sigs
        .into_iter()
        .filter(|(_, nodes)| nodes.len() as f64 >= min_count)
        .collect();
    #[expect(clippy::cast_precision_loss, reason = "a cluster size")]
    by_desc(&mut kept, |c| c.1.len() as f64);
    let end = slice_end(kept.len(), limit);
    kept.truncate(end);
    object(vec![
        (
            "clusters",
            V::Arr(
                kept.into_iter()
                    .map(|(sig, nodes)| {
                        object(vec![("signature", V::Str(sig)), ("nodes", V::Arr(nodes))])
                    })
                    .collect(),
            ),
        ),
        ("totalNodes", count(total)),
    ])
}

fn analyze_overlaps(g: &Graph, args: &Args) -> R<V> {
    let t = |k: &str| args.text(k).cloned();
    let overlap = core_overlaps_graph::OverlapArgs {
        scope: t("scope"),
        category: t("category"),
        severity: t("severity"),
        min_area: args.num("min_area"),
        min_ratio: args.num("min_ratio"),
        include_hidden: args.flag("include_hidden"),
        include_locked: args.flag("include_locked"),
        include_absolute: args.flag("include_absolute"),
        limit: args.num("limit"),
        page: t("page"),
        page_id: t("page_id"),
        type_: t("type"),
    };
    core_overlaps_graph::compute_overlaps(g, &overlap).map(from_out)
}

/// `queryCommand` (`rpc/read-commands.ts:281`): `queryByXPath` over the pages asked for, as
/// `{id,name,type,x,y,width,height}` with whole-pixel geometry, or `{error: "XPath error: …"}`.
fn query_command(g: &Graph, args: &Args) -> R<V> {
    let selector = args
        .text("selector")
        .map(|text| String::from_utf16_lossy(&text.0))
        .unwrap_or_default();
    let limit = args.num("limit").unwrap_or(1000.0);
    // `pageId` takes precedence over `page`; a name keeps every page that has it.
    let mut pages = pages_of(g);
    if args.truthy_text("page_id").is_some() {
        pages.retain(|page| args.equals("page_id", &page_id(page)));
    } else if args.truthy_text("page").is_some() {
        pages.retain(|page| args.equals("page", &page_name(page)));
    }
    let pages: Vec<JsString> = pages.into_iter().map(page_id).collect();
    let ids = match crate::e10::query_ids(g, &selector, &pages, limit) {
        Ok(ids) => ids,
        Err(message) => {
            let mut text = units("XPath error: ");
            text.extend(message.encode_utf16());
            return Ok(object(vec![("error", V::Str(text))]));
        }
    };
    let mut results = Vec::new();
    for id in ids {
        let Some(node) = g.node(&id) else { continue };
        results.push(object(vec![
            ("id", V::Str(id.0.clone())),
            (
                "name",
                V::Str(node.name.value().cloned().unwrap_or_default().0),
            ),
            ("type", s(crate::kind(node))),
            (
                "x",
                V::Num(js_round(node.x.value().copied().unwrap_or_default())),
            ),
            (
                "y",
                V::Num(js_round(node.y.value().copied().unwrap_or_default())),
            ),
            (
                "width",
                V::Num(js_round(node.width.value().copied().unwrap_or_default())),
            ),
            (
                "height",
                V::Num(js_round(node.height.value().copied().unwrap_or_default())),
            ),
        ]));
    }
    Ok(V::Arr(results))
}
