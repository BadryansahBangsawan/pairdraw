//! The tools behind `pairdraw diff` (`packages/core/src/tools/analyze/diff/`): `diff_create`,
//! `diff_show`, `diff_apply` and `diff_visual`.

use std::sync::LazyLock;
use std::time::Duration;

use base64::Engine as _;
use core_diff_documents::{DiffMatch, DiffOperation, ProjectOptions, format_operations};
use core_editor::e8::value::{V, node_object, obj, s, to_patch};
use core_editor::e10::Host;
use design_jsx::export::node::scene_node_attributes;
use design_jsx::renderer::{RenderOptions, TreeNode};
use js_value::JsValue;
use regex::Regex;
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodePatch, SceneNode};

/// Levels of children `diff_create` compares unless `depth` says otherwise.
const DEFAULT_DIFF_DEPTH: f64 = 10.0;

type R<T> = Result<T, String>;

pub(crate) fn arg(input: &JsValue, name: &str) -> Option<JsValue> {
    match input {
        JsValue::Object(fields) => fields.get(name).cloned(),
        _ => None,
    }
}

pub(crate) fn text(input: &JsValue, name: &str) -> String {
    match arg(input, name) {
        Some(JsValue::String(units)) => String::from_utf16_lossy(&units),
        _ => String::new(),
    }
}

pub(crate) fn number(input: &JsValue, name: &str, fallback: f64) -> f64 {
    match arg(input, name) {
        Some(JsValue::Number(number)) => number,
        _ => fallback,
    }
}

fn flag(input: &JsValue, name: &str) -> bool {
    matches!(arg(input, name), Some(JsValue::Bool(true)))
}

pub(crate) fn error(message: &str) -> V {
    obj(vec![("error", s(message))])
}

/// What `error.message` holds of an engine error.
pub(crate) fn message(error: &str) -> String {
    core_editor::error::message_text(error).to_owned()
}

fn not_found(id: &str) -> String {
    format!("Node \"{id}\" not found")
}

pub(crate) fn kind(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |kind| kind.as_str())
}

/// `treeOperations`: what turns the `from` tree into the `to` tree, children matched by name path.
fn tree_operations(graph: &Graph, from: &str, to: &str, depth: f64) -> R<Vec<DiffOperation>> {
    let options = ProjectOptions {
        match_: DiffMatch::Path,
        depth,
    };
    let project =
        |id: &str| core_diff_documents::project_tree(graph, &JsString::from(id), &options);
    let (Some(before), Some(mut after)) = (project(from)?, project(to)?) else {
        return Ok(Vec::new());
    };
    // Compare the trees, not their roots' names: a copy is usually renamed.
    after.name.clone_from(&before.name);
    let named = |(name, source): &&(String, String)| name == "name" && !source.is_empty();
    if let Some(name) = before.attributes.iter().find(named) {
        match after.attributes.iter_mut().find(|(name, _)| name == "name") {
            Some(own) => own.clone_from(name),
            None => after.attributes.push(name.clone()),
        }
    }
    core_diff_documents::operations::operations(&before, &after, &mut |id| {
        core_diff_documents::projection::jsx_for(graph, id)
    })
}

pub fn create(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let (from, to) = (text(input, "from"), text(input, "to"));
    host.fresh()?;
    for id in [&from, &to] {
        if host.g.node(&JsString::from(id.as_str())).is_none() {
            return Ok(error(&not_found(id)));
        }
    }
    let depth = number(input, "depth", DEFAULT_DIFF_DEPTH);
    let operations = tree_operations(host.g, &from, &to, depth)?;
    Ok(if operations.is_empty() {
        obj(vec![
            ("diff", V::Null),
            ("message", s("No differences found")),
        ])
    } else {
        obj(vec![("diff", s(&format_operations(&operations)))])
    })
}

/// Attribute sources by name; setting one again keeps its place, as a `Map` does.
type Sources = Vec<(String, String)>;

fn set(sources: &mut Sources, name: &str, source: &str) {
    match sources.iter_mut().find(|(known, _)| known == name) {
        Some(entry) => source.clone_into(&mut entry.1),
        None => sources.push((name.to_owned(), source.to_owned())),
    }
}

fn source_of<'a>(sources: &'a Sources, name: &str) -> Option<&'a str> {
    sources
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, source)| source.as_str())
}

fn current_sources(graph: &Graph, id: &JsString) -> R<Option<Sources>> {
    Ok(scene_node_attributes(graph, id)?.map(|attributes| {
        let mut sources = Sources::new();
        for attribute in attributes {
            set(&mut sources, &attribute.name, &attribute.source);
        }
        sources
    }))
}

fn parse_attributes(source: &str) -> R<Sources> {
    let units: Vec<u16> = source.encode_utf16().collect();
    Ok(design_jsx::attributes::parse_jsx_attributes(&units)?
        .into_iter()
        .map(|attribute| {
            (
                String::from_utf16_lossy(&attribute.name),
                String::from_utf16_lossy(&attribute.source),
            )
        })
        .collect())
}

pub fn show(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = text(input, "id");
    let key = JsString::from(id.as_str());
    host.fresh()?;
    let Some(node) = host.g.node(&key).cloned() else {
        return Ok(error(&not_found(&id)));
    };
    let Some(current) = current_sources(host.g, &key)? else {
        return Ok(error(&no_attributes(&node)));
    };
    let mut changed = match parse_attributes(&text(input, "attributes")) {
        Ok(proposed) => proposed,
        Err(why) => return Ok(error(&message(&why))),
    };
    changed.retain(|(name, source)| source_of(&current, name) != Some(source));
    if changed.is_empty() {
        return Ok(obj(vec![("diff", V::Null), ("message", s("No changes"))]));
    }
    let name = node
        .name
        .value()
        .map_or_else(String::new, JsString::spelled);
    let operation = DiffOperation::Update {
        path: format!("/{name}"),
        id,
        removed: changed
            .iter()
            .filter_map(|(name, _)| source_of(&current, name).map(ToOwned::to_owned))
            .collect(),
        added: changed.iter().map(|(_, source)| source.clone()).collect(),
    };
    // Check the change the way diff_apply would, so invalid values surface here.
    if let Some(why) = plan(host.g, &operation, false).error {
        return Ok(error(&why));
    }
    Ok(obj(vec![("diff", s(&format_operations(&[operation])))]))
}

fn no_attributes(node: &SceneNode) -> String {
    format!("{} nodes have no JSX attributes", kind(node))
}

/// `HEADERS`: they anchor on their endings, so a name containing ` #` or `removed` still parses.
static HEADERS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"^@@ (.*) added to #(\S+) at ([0-9]+)$",
        r"^@@ (.*) #(\S+) removed$",
        r"^@@ (.*) #(\S+) moved to ([0-9]+)$",
        r"^@@ (.*) #(\S+)$",
    ]
    .iter()
    .filter_map(|pattern| Regex::new(pattern).ok())
    .collect()
});

fn parse_header(line: &str) -> Option<DiffOperation> {
    let (kind, found) = HEADERS
        .iter()
        .enumerate()
        .find_map(|(kind, header)| Some((kind, header.captures(line)?)))?;
    let part = |at: usize| found.get(at).map_or("", |part| part.as_str()).to_owned();
    let index = || part(3).parse().unwrap_or(usize::MAX);
    Some(match kind {
        0 => DiffOperation::Add {
            path: part(1),
            parent_id: part(2),
            index: index(),
            jsx: String::new(),
        },
        1 => DiffOperation::Remove {
            path: part(1),
            id: part(2),
        },
        2 => DiffOperation::Move {
            path: part(1),
            id: part(2),
            index: index(),
        },
        _ => DiffOperation::Update {
            path: part(1),
            id: part(2),
            removed: Vec::new(),
            added: Vec::new(),
        },
    })
}

fn add_body_line(operation: &mut DiffOperation, line: &str) -> bool {
    match operation {
        DiffOperation::Update { removed, added, .. } => {
            if let Some(source) = line.strip_prefix('-') {
                removed.push(source.to_owned());
            } else if let Some(source) = line.strip_prefix('+') {
                added.push(source.to_owned());
            } else {
                return false;
            }
        }
        DiffOperation::Add { jsx, .. } => {
            let Some(source) = line.strip_prefix('+') else {
                return false;
            };
            if !jsx.is_empty() {
                jsx.push('\n');
            }
            jsx.push_str(source);
        }
        DiffOperation::Remove { .. } | DiffOperation::Move { .. } => return false,
    }
    true
}

/// `parseOperations`: a patch's operations, or the first line that cannot be read.
fn parse_operations(patch: &str) -> R<Vec<DiffOperation>> {
    let mut operations = Vec::new();
    for (index, raw) in patch.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.trim_matches(crate::cmds::js_space).is_empty() {
            continue;
        }
        if line.starts_with("@@ ") {
            let Some(operation) = parse_header(line) else {
                return Err(format!(
                    "Line {}: unrecognized hunk header: {line}",
                    index + 1
                ));
            };
            operations.push(operation);
        } else if !operations
            .last_mut()
            .is_some_and(|current| add_body_line(current, line))
        {
            return Err(format!("Line {}: unexpected line: {line}", index + 1));
        }
    }
    Ok(operations)
}

/// The fields and variable bindings one update sets.
struct NodeUpdate {
    id: JsString,
    fields: Vec<(Vec<u16>, V)>,
    bind: Vec<(String, String)>,
    unbind: Vec<String>,
}

/// Where a moved node (`ids`) or an added one (`tree`, rendered into `ids`) ends up.
struct Placement {
    parent: JsString,
    index: usize,
    ids: Vec<JsString>,
    tree: Option<TreeNode>,
}

/// A checked operation (`ApplyResult`), with what committing it needs.
#[derive(Default)]
struct Plan {
    path: String,
    id: Option<String>,
    status: &'static str,
    changes: Option<Vec<String>>,
    error: Option<String>,
    update: Option<NodeUpdate>,
    place: Option<Placement>,
}

impl Plan {
    fn fail(&mut self, why: &str) {
        self.status = "failed";
        self.error = Some(message(why));
    }

    fn result(&self) -> V {
        let mut fields = vec![
            ("path", s(&self.path)),
            ("id", self.id.as_deref().map_or(V::Null, s)),
            ("status", s(self.status)),
        ];
        if let Some(changes) = &self.changes {
            fields.push((
                "changes",
                V::Arr(changes.iter().map(|name| s(name)).collect()),
            ));
        }
        if let Some(why) = &self.error {
            fields.push(("error", s(why)));
        }
        obj(fields)
    }
}

fn editable_node(graph: &Graph, id: &str) -> R<SceneNode> {
    let key = JsString::from(id);
    let node = graph.node(&key).ok_or_else(|| not_found(id))?;
    core_editor::assert_node_editable(graph, &key)?;
    Ok(node.clone())
}

/// Attributes as written; one the renderer would ignore fails, rather than applying as nothing.
fn parse_sources(sources: &[String]) -> R<Sources> {
    let mut attributes = Sources::new();
    for source in sources {
        attributes.extend(parse_attributes(source)?);
    }
    let supported = design_jsx::component_properties::is_supported_property;
    match attributes.iter().find(|(name, _)| !supported(name)) {
        Some((name, _)) => Err(format!("Unsupported attribute \"{name}\"")),
        None => Ok(attributes),
    }
}

/// `staleValues`: old values that differ from the node's, and new attributes it already has.
fn stale_values(current: &Sources, removed: &Sources, added: &Sources) -> Vec<String> {
    let found = |name: &str| source_of(current, name).unwrap_or("(none)").to_owned();
    let changed = removed
        .iter()
        .filter(|(name, source)| source_of(current, name) != Some(source))
        .map(|(name, source)| format!("{name}: expected {source}, found {}", found(name)));
    let present = added
        .iter()
        .filter(|(name, _)| {
            source_of(removed, name).is_none() && source_of(current, name).is_some()
        })
        .map(|(name, _)| format!("{name}: expected none, found {}", found(name)));
    changed.chain(present).collect()
}

/// `buildComponent` and `resolveToTree`: the element `jsx` renders to, if any.
fn jsx_tree(jsx: &str) -> R<Option<TreeNode>> {
    Ok(jsx_reply(jsx)?.0)
}

/// The element `jsx` renders to, and what its helpers warn of.
fn jsx_reply(jsx: &str) -> R<(Option<TreeNode>, Vec<String>)> {
    let sandbox = js_sandbox::Sandbox::new(js_sandbox::Limits::default())
        .map_err(|why| format!("render sandbox: {why}"))?;
    let reply = core_editor::e10::render_design_jsx_reply(&sandbox, jsx, Duration::from_secs(30))?;
    let units: Vec<u16> = reply.encode_utf16().collect();
    let reply = js_json::parse(&units).ok_or("render reply parse")?;
    let reply = reply.get("ok");
    let warnings = match reply.and_then(|reply| reply.get("warnings")) {
        Some(js_json::Json::Arr(items)) => items
            .iter()
            .filter_map(|item| match item {
                js_json::Json::Str(units) => Some(String::from_utf16_lossy(units)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let tree = reply
        .and_then(|reply| reply.get("tree"))
        .and_then(design_jsx::renderer::tree_from_json);
    Ok((tree, warnings))
}

/// `node_replace_with` (`tools/structure/replace.ts`).
pub fn replace_with(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = text(input, "id");
    let Some(found) = host.node_by_id(&JsString::from(id.as_str()))? else {
        return Ok(error(&not_found(&id)));
    };
    let place = |value: V| match value {
        V::Num(at) => Some(at),
        _ => None,
    };
    let x = place(host.get(&found, "x")?);
    let y = place(host.get(&found, "y")?);
    let parent = match host.get(&found, "parent")? {
        V::Node(parent) => parent,
        _ => host.current_page()?,
    };
    host.call(&found, "remove", &[])?;
    host.fresh()?;
    let (tree, helpers) = jsx_reply(&text(input, "jsx"))?;
    let tree = tree.ok_or("Error: JSX must return a Figma element (Frame, Text, etc)")?;
    let options = RenderOptions {
        parent_id: Some(parent),
        x,
        y,
        defer_layout: true,
        ..RenderOptions::default()
    };
    let artwork = core_editor::e10::RenderArtworkHost;
    let results = design_jsx::renderer::render_roots(&artwork, host.g, &tree, &options)?;
    let ids: Vec<JsString> = results
        .iter()
        .map(|result| JsString::from(result.id.as_str()))
        .collect();
    core_editor::e9::layout_authored_nodes(host.g, &ids)?;
    let Some((first, others)) = results.split_first() else {
        return Err("Error: JSX must return a Figma element (Frame, Text, etc)".to_owned());
    };
    let mut warnings = design_jsx::warnings::unsupported_prop_warnings(host.g, &tree)?;
    for warning in helpers.iter().chain(&first.warnings) {
        if !warnings.contains(warning) {
            warnings.push(warning.clone());
        }
    }
    let summary = |id: &str, name: &str, kind: &str| {
        vec![("id", s(id)), ("name", s(name)), ("type", s(kind))]
    };
    let mut answer = summary(&first.id, &first.name, &first.node_type);
    if !warnings.is_empty() {
        let warnings = warnings.iter().map(|warning| s(warning)).collect();
        answer.push(("warnings", V::Arr(warnings)));
    }
    let others = others
        .iter()
        .map(|other| obj(summary(&other.id, &other.name, &other.node_type)));
    answer.push(("children", V::Arr(others.collect())));
    Ok(obj(answer))
}

/// `jsxNodeFields`: the layer a `kind` node under `parent` gets from the attributes, defaults for
/// the ones they leave out, and its variable bindings.
fn jsx_node_fields(
    graph: &mut Graph,
    kind: &str,
    attributes: &Sources,
    parent: &JsString,
) -> R<(V, Vec<(String, String)>)> {
    let sources: Vec<&str> = attributes
        .iter()
        .map(|(_, source)| source.as_str())
        .collect();
    let jsx = format!("<Frame {} />", sources.join(" "));
    let tree = jsx_tree(&jsx)?.ok_or_else(|| format!("Invalid JSX attributes: {jsx}"))?;
    let (overrides, bindings) =
        design_jsx::renderer::single_element_overrides(graph, kind, &tree, parent)?;
    let patch = design_jsx::renderer::overrides_patch(&overrides)?;
    let node = scene_graph::scene::defaults::create_default_node(JsString::from(""), kind, &patch)?;
    Ok((node_object(&node), bindings))
}

fn plan_update(
    graph: &mut Graph,
    node: &SceneNode,
    id: &str,
    (removed, added): (&[String], &[String]),
    force: bool,
    plan: &mut Plan,
) -> R<()> {
    let key = JsString::from(id);
    let current = current_sources(graph, &key)?.ok_or_else(|| no_attributes(node))?;
    let removed = parse_sources(removed)?;
    let added = parse_sources(added)?;
    let stale = if force {
        Vec::new()
    } else {
        stale_values(&current, &removed, &added)
    };
    if !stale.is_empty() {
        return Err(format!(
            "Current state does not match: {}",
            stale.join("; ")
        ));
    }
    let mut target = current.clone();
    target.retain(|(name, _)| source_of(&removed, name).is_none());
    for (name, source) in &added {
        set(&mut target, name, source);
    }
    let parent = node.parent_id.value().cloned().flatten();
    let parent = parent.unwrap_or_else(|| JsString::from(""));
    let kind = kind(node);
    let (from, from_bindings) = jsx_node_fields(graph, kind, &current, &parent)?;
    let (to, to_bindings) = jsx_node_fields(graph, kind, &target, &parent)?;
    let fields = match &to {
        V::Obj(fields) => fields
            .iter()
            .filter(|(name, value)| !from.get(&String::from_utf16_lossy(name)).same(value))
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let bound = |bindings: &[(String, String)], field: &str| {
        let bound = bindings.iter().find(|(name, _)| name == field);
        bound.map(|(_, variable)| variable.clone())
    };
    let update = NodeUpdate {
        id: key,
        fields,
        bind: to_bindings
            .iter()
            .filter(|(field, variable)| bound(&from_bindings, field).as_ref() != Some(variable))
            .cloned()
            .collect(),
        unbind: from_bindings
            .iter()
            .filter(|(field, _)| bound(&to_bindings, field).is_none())
            .map(|(field, _)| field.clone())
            .collect(),
    };
    let mut changes: Vec<String> = Vec::new();
    for (name, _) in removed.iter().chain(&added) {
        if !changes.contains(name) {
            changes.push(name.clone());
        }
    }
    plan.changes = Some(changes);
    let empty = update.fields.is_empty() && update.bind.is_empty() && update.unbind.is_empty();
    plan.status = if empty { "unchanged" } else { "applied" };
    plan.update = Some(update);
    Ok(())
}

fn check(graph: &mut Graph, operation: &DiffOperation, force: bool, plan: &mut Plan) -> R<()> {
    match operation {
        DiffOperation::Update {
            id, removed, added, ..
        } => {
            let node = editable_node(graph, id)?;
            plan_update(graph, &node, id, (removed, added), force, plan)
        }
        DiffOperation::Remove { id, .. } => {
            editable_node(graph, id)?;
            plan.status = "removed";
            Ok(())
        }
        DiffOperation::Move { id, index, .. } => {
            let node = editable_node(graph, id)?;
            let parent = node.parent_id.value().cloned().flatten();
            let parent = parent.filter(|parent| !parent.0.is_empty());
            plan.place = Some(Placement {
                parent: parent.ok_or_else(|| format!("Node \"{id}\" has no parent"))?,
                index: *index,
                ids: vec![JsString::from(id.as_str())],
                tree: None,
            });
            plan.status = "moved";
            Ok(())
        }
        DiffOperation::Add {
            parent_id,
            index,
            jsx,
            ..
        } => {
            editable_node(graph, parent_id)?;
            if jsx.trim_matches(crate::cmds::js_space).is_empty() {
                return Err("Added node has no JSX".to_owned());
            }
            // Evaluated now, so invalid JSX fails before anything changes.
            let tree = jsx_tree(jsx)?.ok_or("Added JSX renders nothing")?;
            plan.place = Some(Placement {
                parent: JsString::from(parent_id.as_str()),
                index: *index,
                ids: Vec::new(),
                tree: Some(tree),
            });
            plan.status = "added";
            plan.id = None;
            Ok(())
        }
    }
}

/// `planOperation`: checks an operation against the document without changing it.
fn plan(graph: &mut Graph, operation: &DiffOperation, force: bool) -> Plan {
    let (path, id) = match operation {
        DiffOperation::Update { path, id, .. }
        | DiffOperation::Remove { path, id }
        | DiffOperation::Move { path, id, .. } => (path, id),
        DiffOperation::Add {
            path, parent_id, ..
        } => (path, parent_id),
    };
    let mut plan = Plan {
        path: path.clone(),
        id: Some(id.clone()),
        ..Plan::default()
    };
    if let Err(why) = check(graph, operation, force, &mut plan) {
        plan.fail(&why);
    }
    plan
}

/// `renderAdditions`: added nodes render before anything else changes. One that fails takes those
/// rendered so far with it, so a patch never half-applies.
fn render_additions(host: &mut Host<'_>, plans: &mut [Plan]) -> R<bool> {
    let mut rendered: Vec<JsString> = Vec::new();
    let mut failure = None;
    for (at, plan) in plans.iter_mut().enumerate() {
        let Some(place) = &mut plan.place else {
            continue;
        };
        let Some(tree) = &place.tree else { continue };
        let options = RenderOptions {
            parent_id: Some(place.parent.clone()),
            defer_layout: true,
            ..RenderOptions::default()
        };
        let artwork = core_editor::e10::RenderArtworkHost;
        match design_jsx::renderer::render_roots(&artwork, host.g, tree, &options) {
            Ok(results) => {
                place.ids = results
                    .iter()
                    .map(|result| JsString::from(result.id.as_str()))
                    .collect();
                plan.id = results.first().map(|result| result.id.clone());
                rendered.extend(place.ids.iter().cloned());
            }
            Err(why) => {
                failure = Some((at, why));
                break;
            }
        }
    }
    let Some((at, why)) = failure else {
        core_editor::e9::layout_authored_nodes(host.g, &rendered)?;
        return Ok(true);
    };
    for id in rendered.iter().rev() {
        host.g.delete_node(id)?;
    }
    for plan in plans.iter_mut() {
        if plan
            .place
            .as_ref()
            .is_some_and(|place| place.tree.is_some())
        {
            plan.id = None;
        }
    }
    plans[at].fail(&why);
    Ok(false)
}

fn commit_update(graph: &mut Graph, update: &NodeUpdate) -> R<()> {
    let patch = if update.fields.is_empty() {
        NodePatch(Vec::new())
    } else {
        to_patch(&V::Obj(update.fields.clone()))?
    };
    graph.update_node(&update.id, patch)?;
    let fields: Vec<JsString> = update
        .fields
        .iter()
        .map(|(name, _)| JsString(name.clone()))
        .collect();
    graph.record_instance_override(&update.id, &fields)?;
    for field in &update.unbind {
        graph.unbind_variable(&update.id, field)?;
    }
    for (field, variable) in &update.bind {
        graph.bind_variable(&update.id, field, &JsString::from(variable.as_str()))?;
    }
    Ok(())
}

/// `commitPlacements`: moves and additions under one parent. The placed children are taken out,
/// then each is put at its final index, in index order.
fn commit_placements(graph: &mut Graph, parent: &JsString, plans: &[Plan]) -> R<()> {
    let mut placed: Vec<&Placement> = plans
        .iter()
        .filter_map(|plan| plan.place.as_ref())
        .filter(|place| place.parent == *parent)
        .collect();
    placed.sort_by_key(|place| place.index);
    let children = |graph: &Graph| {
        let node = graph.node(parent);
        let ids = node.and_then(|node| node.child_ids.value().cloned());
        ids.unwrap_or_default()
    };
    let mut order: Vec<JsString> = children(graph)
        .into_iter()
        .filter(|id| !placed.iter().any(|place| place.ids.contains(id)))
        .collect();
    for place in placed {
        let at = place.index.min(order.len());
        order.splice(at..at, place.ids.iter().cloned());
    }
    for (index, id) in order.iter().enumerate() {
        if children(graph).get(index) != Some(id) {
            graph.insert_child_at(id, parent, index as f64)?;
        }
    }
    Ok(())
}

/// `applyOperations`: every operation is checked first, and nothing changes unless all pass.
fn apply_operations(
    host: &mut Host<'_>,
    operations: &[DiffOperation],
    dry_run: bool,
    force: bool,
) -> R<Vec<Plan>> {
    let mut plans: Vec<Plan> = operations
        .iter()
        .map(|operation| plan(host.g, operation, force))
        .collect();
    if dry_run || plans.iter().any(|plan| plan.status == "failed") {
        return Ok(plans);
    }
    if !render_additions(host, &mut plans)? {
        return Ok(plans);
    }
    for plan in plans.iter().filter(|plan| plan.status == "applied") {
        if let Some(update) = &plan.update {
            commit_update(host.g, update)?;
        }
    }
    for plan in plans.iter().filter(|plan| plan.status == "removed") {
        // A removed ancestor already took its descendants with it.
        let id = JsString::from(plan.id.as_deref().unwrap_or_default());
        if host.g.node(&id).is_some() {
            host.call(&id, "remove", &[])?;
        }
    }
    let mut parents: Vec<JsString> = Vec::new();
    for place in plans.iter().filter_map(|plan| plan.place.as_ref()) {
        if !parents.contains(&place.parent) {
            parents.push(place.parent.clone());
        }
    }
    for parent in &parents {
        commit_placements(host.g, parent, &plans)?;
    }
    Ok(plans)
}

pub fn apply(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let operations = match parse_operations(&text(input, "patch")) {
        Ok(operations) => operations,
        Err(why) => return Ok(error(&why)),
    };
    if operations.is_empty() {
        return Ok(error("No hunks found"));
    }
    host.fresh()?;
    let dry_run = flag(input, "dryRun");
    let plans = apply_operations(host, &operations, dry_run, flag(input, "force"))?;
    let count = |statuses: &[&str]| {
        let found = plans.iter().filter(|plan| statuses.contains(&plan.status));
        V::Num(found.count() as f64)
    };
    let failed = plans.iter().any(|plan| plan.status == "failed");
    if failed && !dry_run {
        let wrong = plans.iter().filter(|plan| plan.error.is_some());
        return Ok(obj(vec![
            ("error", s("Patch does not apply")),
            ("results", V::Arr(wrong.map(Plan::result).collect())),
        ]));
    }
    Ok(obj(vec![
        ("dryRun", V::Bool(dry_run)),
        ("applied", count(&["applied", "removed", "moved", "added"])),
        ("failed", count(&["failed"])),
        ("results", V::Arr(plans.iter().map(Plan::result).collect())),
    ]))
}

pub fn visual(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let diff = core_export::visual_diff(
        host.g,
        &JsString::from(text(input, "from").as_str()),
        &JsString::from(text(input, "to").as_str()),
        number(input, "scale", 1.0),
        number(input, "maxEdge", 1280.0),
        number(input, "threshold", 0.1),
    );
    let diff = match diff {
        Ok(diff) => diff,
        // What the tool answers with, rather than fails with, names the layer or what it lacks.
        Err(why) if why.starts_with("Node \"") || why.contains(" visible content ") => {
            return Ok(error(&why));
        }
        Err(why) if why == "Visual diff image could not be encoded" => return Ok(error(&why)),
        Err(why) => return Err(why),
    };
    let base64 = base64::engine::general_purpose::STANDARD.encode(&diff.png);
    let bounds = diff.changed_bounds.map_or(V::Null, |bounds| {
        obj(vec![
            ("x", V::Num(bounds.x)),
            ("y", V::Num(bounds.y)),
            ("width", V::Num(bounds.width)),
            ("height", V::Num(bounds.height)),
        ])
    });
    Ok(obj(vec![
        ("mimeType", s("image/png")),
        ("base64", s(&base64)),
        ("byteLength", V::Num(diff.png.len() as f64)),
        ("width", V::Num(f64::from(diff.width))),
        ("height", V::Num(f64::from(diff.height))),
        ("scale", V::Num(diff.scale)),
        ("changedPixels", V::Num(f64::from(diff.changed_pixels))),
        ("totalPixels", V::Num(f64::from(diff.total_pixels))),
        ("changedRatio", V::Num(diff.changed_ratio)),
        ("changedBounds", bounds),
        ("sizeChanged", V::Bool(diff.size_changed)),
    ]))
}
