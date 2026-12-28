//! Tools the CLI runs on the graph of a file (`packages/core/src/tools/`): free space, statuses,
//! behaviours, comments, the page's analyses and the list of components.

use core_editor::e8::value::{V, decode, obj, s};
use core_editor::e10::Host;
use indexmap::IndexMap;
use js_value::{JsObject, JsValue};
use scene_graph::scene::Graph;
use scene_graph::scene::behaviours::{
    behaviour_kinds, empty_behaviour, read_behaviour, with_behaviour,
};
use scene_graph::scene::comments::NewCommentThread;
use scene_graph::scene::components::locale_compare;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::extra::{add_design_decision, figma_dev_status_of, pin_design_example};
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::scene::slots::is_preferred_component;
use scene_graph::types::{ComponentPropertyType, JsString, NodeField, NodePatch, SceneNode, Slot};

use crate::diff_patch::{arg, error, kind, message, number, text};

type R<T> = Result<T, String>;

/// `tool-failure`: a thrown error as the tool's answer.
fn answered(result: R<V>) -> R<V> {
    Ok(result.unwrap_or_else(|why| error(&message(&why))))
}

/// The value as the tool answers it.
fn plain(value: &JsValue) -> V {
    decode(&js_value::to_json(value), false)
}

fn field<'a>(value: &'a JsValue, name: &str) -> &'a JsValue {
    match value {
        JsValue::Object(fields) => fields.get(name).unwrap_or(&JsValue::Undefined),
        _ => &JsValue::Undefined,
    }
}

fn some_text(input: &JsValue, name: &str) -> Option<JsString> {
    match arg(input, name) {
        Some(JsValue::String(units)) => Some(JsString(units)),
        _ => None,
    }
}

fn js(text: &JsString) -> V {
    V::Str(text.0.clone())
}

fn name_of(node: &SceneNode) -> JsString {
    node.name.value().cloned().unwrap_or_default()
}

fn id_of(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn children(node: &SceneNode) -> &[JsString] {
    node.child_ids.value().map_or(&[], Vec::as_slice)
}

/// `nodeOf`: the layer, or the error a script gets.
fn node_of<'g>(graph: &'g Graph, id: &JsString) -> R<&'g SceneNode> {
    graph
        .node(id)
        .ok_or_else(|| format!("Error: No node {}", id.spelled()))
}

/// The layers below `root`, as `findAll` visits them.
fn below(graph: &Graph, root: &JsString) -> Vec<JsString> {
    let mut found = Vec::new();
    let mut open: Vec<&JsString> = graph
        .node(root)
        .map_or(Vec::new(), |node| children(node).iter().rev().collect());
    while let Some(id) = open.pop() {
        let Some(node) = graph.node(id) else { continue };
        found.push(id.clone());
        open.extend(children(node).iter().rev());
    }
    found
}

/// `findEmptySpace`'s ways to go, in the order that wins a tie.
const DIRECTIONS: [&str; 4] = ["right", "below", "left", "above"];

struct SpaceRequest<'a> {
    obstacles: &'a [Bounds],
    size: (f64, f64),
    gap: f64,
}

fn overlaps(rect: &Bounds, obstacle: &Bounds, gap: f64) -> bool {
    rect.x < obstacle.x + obstacle.width + gap
        && rect.x + rect.width + gap > obstacle.x
        && rect.y < obstacle.y + obstacle.height + gap
        && rect.y + rect.height + gap > obstacle.y
}

/// `spaceToward`: the first free position going one way, and how far from the anchor it is.
fn space_toward(request: &SpaceRequest<'_>, anchor: &Bounds, direction: &str) -> (Bounds, f64) {
    let ((width, height), gap) = (request.size, request.gap);
    let past = |b: &Bounds| match direction {
        "right" => b.x + b.width + gap,
        "left" => b.x - gap - width,
        "below" => b.y + b.height + gap,
        _ => b.y - gap - height,
    };
    let forward = matches!(direction, "right" | "below");
    let start = past(anchor);
    let mut offsets = vec![start];
    offsets.extend(request.obstacles.iter().map(past).filter(|edge| {
        if forward {
            *edge > start
        } else {
            *edge < start
        }
    }));
    offsets.sort_by(|a, b| {
        let order = a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal);
        if forward { order } else { order.reverse() }
    });
    let place = |offset: f64| {
        let (x, y) = if matches!(direction, "right" | "left") {
            (offset, anchor.y)
        } else {
            (anchor.x, offset)
        };
        Bounds {
            x,
            y,
            width,
            height,
        }
    };
    let free = |rect: &Bounds| !request.obstacles.iter().any(|o| overlaps(rect, o, gap));
    let last = place(offsets.last().copied().unwrap_or(start));
    let rect = offsets.into_iter().map(place).find(free).unwrap_or(last);
    let away = match direction {
        "right" => rect.x - (anchor.x + anchor.width + gap),
        "left" => anchor.x - gap - (rect.x + rect.width),
        "below" => rect.y - (anchor.y + anchor.height + gap),
        _ => anchor.y - gap - (rect.y + rect.height),
    };
    (rect, away)
}

/// `find_empty_space` (`tools/read/space.ts`).
pub fn find_empty_space(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let current = host.current_page()?;
    let graph = &*host.g;
    let near = some_text(input, "near_id").filter(|id| !id.0.is_empty());
    let near_parent = near
        .as_ref()
        .and_then(|id| graph.node(id)?.parent_id.value()?.clone())
        .filter(|id| !id.0.is_empty());
    if let (Some(near), None) = (&near, &near_parent) {
        return Ok(error(&format!("Node \"{}\" not found", near.spelled())));
    }
    let parent_id = some_text(input, "parent_id")
        .or_else(|| near_parent.clone())
        .unwrap_or(current);
    let on_page = |node: &&SceneNode| kind(node) == "CANVAS" || graph.page_of(&parent_id).is_some();
    let Some(parent) = graph.node(&parent_id).filter(on_page) else {
        let why = format!("Parent \"{}\" not found", parent_id.spelled());
        return Ok(error(&why));
    };
    let placed = parent
        .layout_mode
        .value()
        .is_some_and(|mode| mode.as_str() != "NONE");
    if placed && kind(parent) != "CANVAS" {
        return Ok(error(&format!(
            "{} places its children with auto layout; append to it instead",
            name_of(parent).spelled()
        )));
    }
    if let Some(near) = &near
        && near_parent.as_ref() != Some(&parent_id)
    {
        return Ok(error(&format!(
            "Node \"{}\" is not a child of \"{}\"",
            near.spelled(),
            parent_id.spelled()
        )));
    }
    let bounds = |node: &SceneNode| graph.axis_aligned_bounds_in_parent(&[node], &parent_id);
    let obstacles: Vec<Bounds> = children(parent)
        .iter()
        .filter_map(|id| graph.node(id))
        .map(bounds)
        .collect();
    let anchor = match near.as_ref().and_then(|id| graph.node(id)) {
        Some(near) => Some(bounds(near)),
        None => (!obstacles.is_empty()).then(|| compute_bounds(&obstacles)),
    };
    let size = (number(input, "width", 0.0), number(input, "height", 0.0));
    let request = SpaceRequest {
        obstacles: &obstacles,
        size,
        gap: number(input, "gap", 100.0),
    };
    let wanted = text(input, "direction");
    let mut best: Option<(Bounds, f64, &str)> = None;
    if let Some(anchor) = &anchor {
        for direction in DIRECTIONS {
            if wanted != "any" && wanted != direction {
                continue;
            }
            let (rect, away) = space_toward(&request, anchor, direction);
            if best.as_ref().is_none_or(|(_, nearest, _)| away < *nearest) {
                best = Some((rect, away, direction));
            }
        }
    }
    let (x, y, direction) = best.map_or((0.0, 0.0, None), |(r, _, d)| (r.x, r.y, Some(d)));
    // Whole pixels, rounded away from what the space was found beside.
    let round = |value: f64, away: &str| {
        V::Num(if direction == Some(away) {
            value.floor()
        } else {
            value.ceil()
        })
    };
    let mut answer = vec![
        ("parent_id", js(&parent_id)),
        ("x", round(x, "left")),
        ("y", round(y, "above")),
        ("width", V::Num(size.0)),
        ("height", V::Num(size.1)),
    ];
    if let Some(direction) = direction {
        answer.push(("direction", s(direction)));
    }
    Ok(obj(answer))
}

fn states(graph: &Graph) -> Vec<JsValue> {
    match field(&graph.read_status_workflow(), "states") {
        JsValue::Array(states) => states.clone(),
        _ => Vec::new(),
    }
}

/// `getStatus`: the name of the status the layer shows.
fn status_of(graph: &Graph, node: &SceneNode) -> Option<JsString> {
    match field(&graph.shown_status_state(node)?, "name") {
        JsValue::String(name) => Some(JsString(name.clone())),
        _ => None,
    }
}

/// `get_statuses` (`tools/statuses.ts`).
pub fn get_statuses(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let graph = &*host.g;
    let mut statuses = Vec::new();
    for state in states(graph) {
        let id = text(&state, "id");
        let color = js_value::to_json(field(&state, "color"));
        statuses.push(obj(vec![
            ("name", plain(field(&state, "name"))),
            ("color", s(&sg_color::color_to_hex(color_value(&color)?)?)),
            ("figma", figma_dev_status_of(&id).map_or(V::Null, s)),
        ]));
    }
    let wanted = some_text(input, "status");
    let mut layers = Vec::new();
    for node in graph.nodes() {
        // `STATUS_NODE_TYPES`, which a layer that shows a status is of.
        let Some(name) = status_of(graph, node).filter(|name| !name.0.is_empty()) else {
            continue;
        };
        if wanted.as_ref().is_some_and(|wanted| *wanted != name) {
            continue;
        }
        let id = id_of(node);
        let page = graph.page_of(&id).and_then(|page| graph.node(&page));
        layers.push(obj(vec![
            ("id", js(&id)),
            ("name", js(&name_of(node))),
            ("type", s(kind(node))),
            ("page", page.map_or(V::Undef, |page| js(&name_of(page)))),
            ("status", js(&name)),
        ]));
    }
    Ok(obj(vec![
        ("statuses", V::Arr(statuses)),
        ("layers", V::Arr(layers)),
    ]))
}

fn color_value(color: &js_json::Json) -> R<serde_json::Value> {
    serde_json::from_str(&String::from_utf16_lossy(&js_json::stringify(color)))
        .map_err(|error| error.to_string())
}

/// `set_status` (`tools/statuses.ts`).
pub fn set_status(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let id = some_text(input, "node").unwrap_or_default();
    let name = some_text(input, "status");
    answered(write_status(host.g, &id, name.as_ref()).and_then(|()| {
        let status = status_of(host.g, node_of(host.g, &id)?);
        Ok(obj(vec![
            ("node", js(&id)),
            ("status", status.map_or(V::Null, |name| js(&name))),
        ]))
    }))
}

fn write_status(graph: &mut Graph, id: &JsString, name: Option<&JsString>) -> R<()> {
    let node = node_of(graph, id)?;
    let status = match name {
        None => None,
        Some(name) => {
            let states = states(graph);
            let named = |state: &JsValue| some_text(state, "name").unwrap_or_default();
            let Some(state) = states.iter().find(|state| named(state) == *name) else {
                let names: Vec<String> = states.iter().map(|s| named(s).spelled()).collect();
                return Err(format!(
                    "Error: No status named {}; the document has {}",
                    name.spelled(),
                    names.join(", ")
                ));
            };
            let why = match graph.status_placement(node) {
                "ok" => None,
                "type" => {
                    Some("only sections, frames, components, component sets and instances can")
                }
                "parent" => Some("it is not directly on a page or in a section"),
                _ => Some("a section around it has one"),
            };
            if let Some(why) = why {
                let name = name_of(node).spelled();
                return Err(format!("Error: {name} cannot have a status: {why}"));
            }
            some_text(state, "id")
        }
    };
    graph.update_node(id, NodePatch(vec![NodeField::Status(Slot::Value(status))]))
}

/// `ownerOf`: the component or set that keeps the behaviour of `id`.
fn behaviour_owner(graph: &Graph, id: &JsString) -> R<SceneNode> {
    let node = node_of(graph, id)?;
    graph.behaviour_owner(node).cloned().ok_or_else(|| {
        let name = name_of(node).spelled();
        format!("Error: {name} is not a main component or component set")
    })
}

/// `BehaviourHandle.toJSON`, or nothing for a component without one.
fn described_behaviour(graph: &Graph, owner: &SceneNode) -> R<Option<V>> {
    let Some(stored) = read_behaviour(owner) else {
        return Ok(None);
    };
    let mut answer = vec![("id".encode_utf16().collect(), js(&id_of(owner)))];
    if let V::Obj(spec) = plain(&graph.behaviour_to_spec(owner, &stored)?) {
        answer.extend(spec);
    }
    let missing = graph.missing_bindings(owner, &stored);
    let missing = V::Arr(missing.into_iter().map(s).collect());
    answer.push(("missing".encode_utf16().collect(), missing));
    Ok(Some(V::Obj(answer)))
}

/// `get_behaviour` (`tools/create/behaviours.ts`).
pub fn get_behaviour(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let Some(id) = some_text(input, "id").filter(|id| !id.0.is_empty()) else {
        return Ok(obj(vec![("kinds", plain(&behaviour_kinds()))]));
    };
    let read = |graph: &Graph| described_behaviour(graph, &behaviour_owner(graph, &id)?);
    answered(read(host.g).map(|found| found.unwrap_or_else(|| obj(vec![("behaviour", V::Null)]))))
}

/// `set_behaviour` (`tools/create/behaviours.ts`).
pub fn set_behaviour(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let id = some_text(input, "id").unwrap_or_default();
    let spec = arg(input, "behaviour").filter(|spec| matches!(spec, JsValue::Object(_)));
    answered(write_behaviour(host.g, &id, spec.as_ref()))
}

fn write_behaviour(graph: &mut Graph, id: &JsString, spec: Option<&JsValue>) -> R<V> {
    let owner = behaviour_owner(graph, id)?;
    let behaviour = match spec {
        Some(spec) => Some(graph.behaviour_from_spec(&owner, spec)?),
        None if read_behaviour(&owner).is_none() => return Ok(obj(vec![("ok", V::Bool(true))])),
        None => None,
    };
    let data = with_behaviour(&owner, behaviour.as_ref())?;
    let owner_id = id_of(&owner);
    graph.update_node(
        &owner_id,
        NodePatch(vec![NodeField::Plugindata(Slot::Value(data))]),
    )?;
    if behaviour.is_none() {
        return Ok(obj(vec![("ok", V::Bool(true))]));
    }
    let described = described_behaviour(graph, node_of(graph, &owner_id)?)?;
    Ok(described.unwrap_or_else(|| plain(&empty_behaviour(""))))
}

/// A thread or reply that was not deleted.
fn live(entry: &JsValue) -> bool {
    !matches!(field(entry, "deleted"), JsValue::Bool(true))
}

fn live_replies(thread: &JsValue) -> Vec<&JsValue> {
    match field(thread, "replies") {
        JsValue::Array(replies) => replies.iter().filter(|entry| live(entry)).collect(),
        _ => Vec::new(),
    }
}

fn find_thread(graph: &Graph, id: &JsString) -> Option<JsValue> {
    let named = |thread: &JsValue| some_text(thread, "id").as_ref() == Some(id);
    let mut threads = graph.comment_threads().into_iter();
    threads.find(|thread| named(thread) && live(thread))
}

/// `CommentHandle.toJSON`.
fn described_comment(graph: &mut Graph, thread: &JsValue) -> V {
    let own = |name: &str| plain(field(thread, name));
    let named = |graph: &Graph, id: &JsString| graph.node(id).map(|node| js(&name_of(node)));
    let page_id = some_text(thread, "pageId").unwrap_or_default();
    let page_name = named(graph, &page_id)
        .or_else(|| some_text(thread, "pageName").map(|name| js(&name)))
        .unwrap_or_else(|| s(""));
    let node_id = some_text(thread, "nodeId").filter(|id| !id.0.is_empty());
    let node = node_id.as_ref().and_then(|id| {
        let name = named(graph, id)?;
        Some(obj(vec![("id", js(id)), ("name", name)]))
    });
    let offset = |name: &str| match field(thread, name) {
        JsValue::Number(offset) => Some(*offset),
        _ => None,
    };
    let at = (number(thread, "x", 0.0), number(thread, "y", 0.0));
    let offsets = (offset("offsetX"), offset("offsetY"));
    let (x, y) = graph.comment_position(node_id.as_ref(), at, offsets);
    let replies = live_replies(thread).into_iter().map(|reply| {
        let names = ["id", "author", "text", "createdAt"];
        obj(names.map(|name| (name, plain(field(reply, name)))).to_vec())
    });
    let region = match own("region") {
        V::Undef => V::Null,
        region => region,
    };
    obj(vec![
        ("id", own("id")),
        ("text", own("text")),
        ("author", own("author")),
        ("createdAt", own("createdAt")),
        ("resolved", own("resolved")),
        ("page", obj(vec![("id", js(&page_id)), ("name", page_name)])),
        ("node", node.unwrap_or(V::Null)),
        ("position", obj(vec![("x", V::Num(x)), ("y", V::Num(y))])),
        ("region", region),
        ("replies", V::Arr(replies.collect())),
    ])
}

/// `get_comments` (`tools/comments.ts`).
pub fn get_comments(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let page = some_text(input, "page");
    if let Some(Err(why)) = page.as_ref().map(|page| node_of(host.g, page)) {
        return Ok(error(&message(&why)));
    }
    let resolved_too = matches!(arg(input, "includeResolved"), Some(JsValue::Bool(true)));
    let author = some_text(input, "author");
    let mut threads = host.g.comment_threads();
    threads.retain(|thread| {
        let written = |entry: &JsValue| some_text(entry, "author") == author;
        live(thread)
            && (resolved_too || !matches!(field(thread, "resolved"), JsValue::Bool(true)))
            && (page.is_none() || some_text(thread, "pageId") == page)
            && (author.is_none()
                || written(thread)
                || live_replies(thread).into_iter().any(written))
    });
    let started = |thread: &JsValue| some_text(thread, "createdAt").unwrap_or_default();
    threads.sort_by(|a, b| locale_compare(&started(a).0, &started(b).0).total_cmp(&0.0));
    let comments = threads
        .iter()
        .map(|thread| described_comment(host.g, thread))
        .collect();
    Ok(obj(vec![("comments", V::Arr(comments))]))
}

/// `newCommentId`.
fn comment_id(prefix: &str) -> R<JsString> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(JsString::from(format!("{prefix}_{hex}").as_str()))
}

fn author_of(input: &JsValue) -> JsString {
    let name = trimmed(input, "author");
    if name.0.is_empty() {
        return JsString::from("Agent");
    }
    name
}

fn trimmed(input: &JsValue, name: &str) -> JsString {
    let text = some_text(input, name).unwrap_or_default();
    JsString(core_editor::js_trim(&text.0).to_vec())
}

/// `add_comment` (`tools/comments.ts`).
pub fn add_comment(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let current = host.current_page()?;
    answered(new_comment(host.g, current, input))
}

fn new_comment(graph: &mut Graph, current: JsString, input: &JsValue) -> R<V> {
    let body = trimmed(input, "text");
    if body.0.is_empty() {
        return Err("Error: A comment needs text".to_owned());
    }
    let (dx, dy) = (number(input, "x", 0.0), number(input, "y", 0.0));
    let node = some_text(input, "node");
    let (page_id, at) = if let Some(id) = &node {
        let name = name_of(node_of(graph, id)?).spelled();
        let page = graph.page_of(id);
        let page = page.ok_or_else(|| format!("Error: {name} is not on a page"))?;
        let (x, y) = graph.get_absolute_position(id);
        (page, (x + dx, y + dy))
    } else {
        let page = match some_text(input, "page") {
            Some(page) => id_of(node_of(graph, &page)?),
            None => current,
        };
        if graph.node(&page).map(kind) != Some("CANVAS") {
            return Err(format!("Error: {} is not a page", page.spelled()));
        }
        (page, (dx, dy))
    };
    let options = NewCommentThread {
        page_id,
        at,
        node,
        region: None,
        author: author_of(input),
        author_color: None,
        text: body,
        now: JsString::from(crate::cmds::iso_now().as_str()),
    };
    let thread = graph.create_comment_thread(comment_id("c")?, options)?;
    let mut threads = graph.comment_threads();
    threads.push(thread.clone());
    graph.write_comments(&threads)?;
    Ok(described_comment(graph, &thread))
}

/// `CommentHandle.edit`: the thread changed and marked as edited.
fn edit_comment(
    graph: &mut Graph,
    id: &JsString,
    change: impl FnOnce(&mut JsObject, &JsValue) -> R<()>,
) -> R<V> {
    let Some(JsValue::Object(mut thread)) = find_thread(graph, id) else {
        return Ok(error(&format!("No comment {}", id.spelled())));
    };
    let now = JsValue::string(&crate::cmds::iso_now());
    change(&mut thread, &now)?;
    thread.insert("updatedAt", now);
    let thread = JsValue::Object(thread);
    let mut threads = graph.comment_threads();
    for entry in &mut threads {
        if some_text(entry, "id").as_ref() == Some(id) {
            *entry = thread.clone();
        }
    }
    graph.write_comments(&threads)?;
    Ok(described_comment(graph, &thread))
}

/// `reply_to_comment` (`tools/comments.ts`).
pub fn reply_to_comment(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let id = some_text(input, "id").unwrap_or_default();
    let body = trimmed(input, "text");
    answered(edit_comment(host.g, &id, |thread, now| {
        if body.0.is_empty() {
            return Err("Error: A reply needs text".to_owned());
        }
        let mut reply = JsObject::new();
        reply.insert("id", JsValue::String(comment_id("r")?.0));
        reply.insert("author", JsValue::String(author_of(input).0));
        reply.insert("text", JsValue::String(body.0.clone()));
        reply.insert("createdAt", now.clone());
        let mut replies = match thread.get("replies") {
            Some(JsValue::Array(replies)) => replies.clone(),
            _ => Vec::new(),
        };
        replies.push(JsValue::Object(reply));
        thread.insert("resolved", JsValue::Bool(false));
        thread.insert("resolvedAt", JsValue::Null);
        thread.insert("replies", JsValue::Array(replies));
        Ok(())
    }))
}

/// `resolve_comment` (`tools/comments.ts`).
pub fn resolve_comment(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let id = some_text(input, "id").unwrap_or_default();
    let resolved = !matches!(arg(input, "resolved"), Some(JsValue::Bool(false)));
    answered(edit_comment(host.g, &id, |thread, now| {
        let at = if resolved { now.clone() } else { JsValue::Null };
        thread.insert("resolved", JsValue::Bool(resolved));
        thread.insert("resolvedAt", at);
        Ok(())
    }))
}

/// `check_design_values` (`tools/design-memory.ts`).
pub fn check_design_values(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let mut proposal = JsObject::new();
    for (name, group) in [
        ("colors", "colors"),
        ("fonts", "fonts"),
        ("font_sizes", "fontSizes"),
        ("spacing", "spacing"),
        ("radius", "radius"),
    ] {
        if let Some(values) = arg(input, name) {
            proposal.insert(group, values);
        }
    }
    let verdicts = core_editor::e7::design_memory_check(host.g, &JsValue::Object(proposal));
    // The refusal has no error class, which `message` would look for.
    Ok(match verdicts {
        Ok(verdicts) => obj(vec![("verdicts", plain(&verdicts))]),
        Err(why) => error(&message(&why)),
    })
}

/// `record_design_decision` (`tools/design-memory.ts`).
pub fn record_design_decision(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    answered(write_decision(host.g, input))
}

fn write_decision(graph: &mut Graph, input: &JsValue) -> R<V> {
    let count = |memory: &JsValue, list: &str| match field(memory, list) {
        JsValue::Array(items) => items.len(),
        _ => 0,
    };
    let Some(before) = graph.read_design_memory() else {
        return Err("Error: This document has no design memory; the person creates one in the Design panel with nothing selected.".to_owned());
    };
    let decision = text(input, "text");
    let id = comment_id("")?.spelled().replace('_', "");
    let mut memory = add_design_decision(&before, &decision, "agent", &id);
    if count(&memory, "decisions") == count(&before, "decisions") {
        return Err(if trimmed(input, "text").0.is_empty() {
            "Error: A decision needs text."
        } else {
            "Error: The design memory holds as many decisions as it can; ask the person to remove some."
        }
        .to_owned());
    }
    if let Some(example) = some_text(input, "example_node_id") {
        let node = JsValue::String(id_of(node_of(graph, &example)?).0);
        memory = pin_design_example(&memory, &example.spelled());
        let pinned = match field(&memory, "examples") {
            JsValue::Array(examples) => examples.iter().any(|e| *field(e, "nodeId") == node),
            _ => false,
        };
        if !pinned {
            return Err("Error: The design memory holds as many examples as it can; ask the person to unpin some.".to_owned());
        }
    }
    graph.write_design_memory(Some(&memory))?;
    Ok(obj(vec![
        ("decisions", V::Num(count(&memory, "decisions") as f64)),
        ("examples", V::Num(count(&memory, "examples") as f64)),
    ]))
}

/// Values and how often each is there, the most frequent first.
fn counted(values: Vec<f64>, grid: f64) -> (V, V) {
    let mut counts: IndexMap<u64, f64> = IndexMap::new();
    for value in values {
        *counts.entry(value.to_bits()).or_default() += 1.0;
    }
    let mut counts: Vec<(f64, f64)> = counts
        .into_iter()
        .map(|(bits, count)| (f64::from_bits(bits), count))
        .collect();
    counts.sort_by(|a, b| b.1.total_cmp(&a.1));
    let on_grid = |value: f64| value % grid == 0.0;
    let off = counts.iter().filter(|(value, _)| !on_grid(*value));
    let off = V::Arr(off.map(|(value, _)| V::Num(*value)).collect());
    let all = counts.iter().map(|&(value, count)| {
        obj(vec![
            ("value", V::Num(value)),
            ("count", V::Num(count)),
            ("onGrid", V::Bool(on_grid(value))),
        ])
    });
    (V::Arr(all.collect()), off)
}

/// `analyze_spacing` (`tools/analyze/spacing.ts`).
pub fn analyze_spacing(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let page = host.current_page()?;
    let graph = &*host.g;
    let grid = number(input, "grid", 8.0);
    if grid <= 0.0 {
        return Err(format!(
            "Invalid arguments for analyze_spacing:\n× Invalid value: Expected >0 but received {}\n  → at grid",
            crate::jsjson::number(grid)
        ));
    }
    let ids = below(graph, &page);
    let (mut gaps, mut paddings) = (Vec::new(), Vec::new());
    for node in ids.iter().filter_map(|id| graph.node(id)) {
        let gap = node.item_spacing.value().copied().unwrap_or_default();
        let placed = node
            .layout_mode
            .value()
            .is_none_or(|mode| mode.as_str() != "NONE");
        if placed && gap > 0.0 {
            gaps.push(gap);
        }
        let sides = [
            &node.padding_top,
            &node.padding_right,
            &node.padding_bottom,
            &node.padding_left,
        ];
        let sides = sides.into_iter().filter_map(|side| side.value().copied());
        paddings.extend(sides.filter(|padding| *padding > 0.0));
    }
    let (gaps, off_gaps) = counted(gaps, grid);
    let (paddings, off_paddings) = counted(paddings, grid);
    Ok(obj(vec![
        ("totalNodes", V::Num(ids.len() as f64)),
        ("gridSize", V::Num(grid)),
        ("gaps", gaps),
        ("paddings", paddings),
        ("offGridGaps", off_gaps),
        ("offGridPaddings", off_paddings),
    ]))
}

/// `Math.round`.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// `calcClusterConfidence` over width, height and number of children.
fn confidence(sizes: &[(f64, f64, f64)]) -> f64 {
    let Some((base, rest)) = sizes.split_first().filter(|(_, rest)| !rest.is_empty()) else {
        return 100.0;
    };
    let mut score = 0.0;
    for size in rest {
        let apart = (size.0 - base.0).abs() + (size.1 - base.1).abs();
        let children = (size.2 - base.2).abs();
        score += match () {
            () if apart <= 4.0 && children == 0.0 => 1.0,
            () if apart <= 10.0 && children <= 1.0 => 0.8,
            () if apart <= 20.0 && children <= 2.0 => 0.6,
            () => 0.4,
        };
    }
    round(score / rest.len() as f64 * 100.0)
}

/// `analyze_clusters` (`tools/analyze/clusters.ts`).
pub fn analyze_clusters(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let page = host.current_page()?;
    let graph = &*host.g;
    let least = number(input, "min_size", 30.0);
    let ids = below(graph, &page);
    let size = |node: &SceneNode| {
        let side = |side: Option<&f64>| side.copied().unwrap_or_default();
        (
            side(node.width.value()),
            side(node.height.value()),
            children(node).len() as f64,
        )
    };
    let mut groups: IndexMap<String, Vec<&SceneNode>> = IndexMap::new();
    for node in ids.iter().filter_map(|id| graph.node(id)) {
        let (width, height, _) = size(node);
        if width < least || height < least || matches!(kind(node), "CANVAS" | "INSTANCE") {
            continue;
        }
        let mut kinds: std::collections::BTreeMap<&str, usize> = Default::default();
        for child in children(node).iter().filter_map(|id| graph.node(id)) {
            *kinds.entry(kind(child)).or_default() += 1;
        }
        let kinds: Vec<String> = kinds.iter().map(|(k, n)| format!("{k}:{n}")).collect();
        let tens = |side: f64| round(side / 10.0) * 10.0;
        let signature = format!(
            "{}:{}x{}|{}",
            kind(node),
            tens(width),
            tens(height),
            kinds.join(",")
        );
        groups.entry(signature).or_default().push(node);
    }
    let mut groups: Vec<(String, Vec<&SceneNode>)> = groups.into_iter().collect();
    groups.retain(|(_, nodes)| nodes.len() as f64 >= number(input, "min_count", 2.0));
    groups.sort_by_key(|(_, nodes)| std::cmp::Reverse(nodes.len()));
    let clusters = groups.iter().map(|(signature, nodes)| {
        let sizes: Vec<(f64, f64, f64)> = nodes.iter().map(|node| size(node)).collect();
        let mean = |side: fn(&(f64, f64, f64)) -> f64| {
            round(sizes.iter().map(side).sum::<f64>() / sizes.len() as f64)
        };
        let range = |side: fn(&(f64, f64, f64)) -> f64| {
            let most = sizes.iter().map(side).fold(f64::NEG_INFINITY, f64::max);
            round(most - sizes.iter().map(side).fold(f64::INFINITY, f64::min))
        };
        let examples = nodes
            .iter()
            .take(3)
            .map(|node| obj(vec![("id", js(&id_of(node))), ("name", js(&name_of(node)))]));
        obj(vec![
            ("signature", s(signature)),
            ("count", V::Num(nodes.len() as f64)),
            ("avgWidth", V::Num(mean(|size| size.0))),
            ("avgHeight", V::Num(mean(|size| size.1))),
            ("widthRange", V::Num(range(|size| size.0))),
            ("heightRange", V::Num(range(|size| size.1))),
            ("confidence", V::Num(confidence(&sizes))),
            ("examples", V::Arr(examples.collect())),
        ])
    });
    Ok(obj(vec![
        ("totalNodes", V::Num(ids.len() as f64)),
        (
            "clusters",
            V::Arr(sliced(clusters.collect(), number(input, "limit", 20.0))),
        ),
    ]))
}

/// `items.slice(0, limit)`.
fn sliced(mut items: Vec<V>, limit: f64) -> Vec<V> {
    let end = if limit < 0.0 {
        (items.len() as f64 + limit.trunc()).max(0.0)
    } else {
        limit.trunc()
    };
    items.truncate(end as usize);
    items
}

/// `analyze_overlaps` (`tools/analyze/overlaps`).
pub fn analyze_overlaps(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let current = host.current_page()?;
    let given = |name: &str| Some(trimmed(input, name)).filter(|text| !text.0.is_empty());
    let page = given("page");
    let count = |name: &str| match arg(input, name) {
        Some(JsValue::Number(number)) => Some(number),
        _ => None,
    };
    let on = |name: &str| match arg(input, name) {
        Some(JsValue::Bool(on)) => Some(on),
        _ => None,
    };
    let args = core_overlaps_graph::OverlapArgs {
        scope: some_text(input, "scope"),
        category: some_text(input, "category"),
        severity: some_text(input, "severity"),
        min_area: count("min_area"),
        min_ratio: count("min_ratio"),
        include_hidden: on("include_hidden"),
        include_locked: on("include_locked"),
        include_absolute: on("include_absolute"),
        limit: count("limit"),
        page_id: given("page_id").or_else(|| page.is_none().then_some(current)),
        page,
        type_: some_text(input, "type"),
    };
    let found = core_overlaps_graph::compute_overlaps_for_cli(host.g, &args)?.json();
    let units: Vec<u16> = found.encode_utf16().collect();
    let parsed = js_json::parse(&units).ok_or("overlaps: invalid answer")?;
    Ok(decode(&parsed, false))
}

/// `slotResult`: a slot's settings, with its preferred values named by the components they are.
fn slots_of(graph: &Graph, node: &SceneNode, components: &[&SceneNode]) -> Vec<V> {
    let definitions = node.component_property_definitions.value();
    let definitions = definitions.map_or(&[][..], Vec::as_slice);
    let slots = definitions
        .iter()
        .filter(|d| d.type_ == ComponentPropertyType::Slot);
    let _ = graph;
    slots
        .map(|definition| {
            let preferred = definition.preferred_values.value();
            let preferred = preferred
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|value| {
                    let only = std::slice::from_ref(value);
                    let known = components
                        .iter()
                        .find(|c| is_preferred_component(Some(c), only));
                    match known {
                        Some(component) => obj(vec![
                            ("id", js(&id_of(component))),
                            ("name", js(&name_of(component))),
                        ]),
                        None => obj(vec![("key", js(value))]),
                    }
                });
            let settings = definition.slot_settings.value();
            let only = settings.is_some_and(|s| s.allow_preferred_values_only);
            let mut slot = vec![
                ("name", js(&definition.name)),
                ("preferred", V::Arr(preferred.collect())),
                ("preferredOnly", V::Bool(only)),
            ];
            let description = definition.description.value().filter(|d| !d.0.is_empty());
            slot.extend(description.map(|description| ("description", js(description))));
            let least = settings.and_then(|s| s.min_children.value());
            slot.extend(least.map(|least| ("minChildren", V::Num(*least))));
            let most = settings.and_then(|s| s.max_children.value());
            slot.extend(most.map(|most| ("maxChildren", V::Num(*most))));
            obj(slot)
        })
        .collect()
}

/// `get_components` (`tools/read/components.ts`). A file has no library catalog, so no component
/// of a library is listed.
pub fn get_components(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let graph = &*host.g;
    let limit = number(input, "limit", 50.0);
    let lower = |text: &JsString| text.spelled().to_lowercase();
    let wanted = some_text(input, "name").map(|name| lower(&name));
    let is_component = |node: &SceneNode| matches!(kind(node), "COMPONENT" | "COMPONENT_SET");
    let all: Vec<&SceneNode> = graph.nodes().filter(|node| is_component(node)).collect();
    let mut found: Vec<(JsString, V)> = Vec::new();
    let pages = if text(input, "source") == "libraries" {
        Vec::new()
    } else {
        graph.get_pages(false)
    };
    for page in &pages {
        let page_name = graph.node(page).map(name_of).unwrap_or_default();
        for node in below(graph, page).iter().filter_map(|id| graph.node(id)) {
            let name = name_of(node);
            let named = wanted
                .as_ref()
                .is_none_or(|w| lower(&name).contains(w.as_str()));
            if found.len() as f64 >= limit || !is_component(node) || !named {
                continue;
            }
            let mut entry = vec![
                ("id", js(&id_of(node))),
                ("name", js(&name)),
                ("type", s(kind(node))),
                ("page", js(&page_name)),
                ("source", s("document")),
            ];
            let slots = slots_of(graph, node, &all);
            if !slots.is_empty() {
                entry.push(("slots", V::Arr(slots)));
            }
            found.push((name, obj(entry)));
        }
    }
    found.sort_by(|a, b| locale_compare(&a.0.0, &b.0.0).total_cmp(&0.0));
    Ok(obj(vec![
        ("count", V::Num(found.len() as f64)),
        (
            "components",
            V::Arr(found.into_iter().map(|(_, entry)| entry).collect()),
        ),
    ]))
}

/// `reset_override_fields` (`tools/modify/overrides.ts`).
pub fn reset_override_fields(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let id = some_text(input, "id").unwrap_or_default();
    let fields = arg(input, "fields").unwrap_or(JsValue::Undefined);
    let named: Vec<String> = match &fields {
        JsValue::Array(names) => names
            .iter()
            .map(|name| match name {
                JsValue::String(name) => String::from_utf16_lossy(name),
                _ => String::new(),
            })
            .collect(),
        _ => Vec::new(),
    };
    if let Some(why) = core_editor::e4::reset_override_fields(host.g, &id, Some(&named))? {
        return Ok(error(&why));
    }
    Ok(obj(vec![("id", js(&id)), ("fields", plain(&fields))]))
}

/// `arrange` (`tools/structure/arrange.ts`).
pub fn arrange(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let page = host.current_page()?;
    let ids: Vec<JsString> = match arg(input, "ids") {
        Some(JsValue::Array(ids)) => ids
            .iter()
            .filter_map(|id| match id {
                JsValue::String(id) => Some(JsString(id.clone())),
                _ => None,
            })
            .collect(),
        _ => host.nodes(&page, "children")?,
    };
    if ids.is_empty() {
        return Ok(error("No layers to arrange"));
    }
    let mode = text(input, "mode");
    let count = |name: &str| match arg(input, name) {
        Some(JsValue::Number(number)) => Some(number),
        _ => None,
    };
    let options = core_editor::e5::ArrangeOptions {
        layout: core_editor::e5::Layout::parse(&mode).unwrap_or(core_editor::e5::Layout::Spread),
        direction: core_editor::e5::Direction::parse(&text(input, "direction")),
        spacing: count("gap"),
        columns: count("cols"),
        invalid_direction: false,
    };
    let Host { script, g } = host;
    let moved = core_editor::driver::with_editor(script, |e| e.arrange_layers(g, &ids, &options));
    answered(moved.map(|moved| {
        obj(vec![
            ("mode", s(&mode)),
            ("layers", V::Num(moved.layers as f64)),
            ("groups", V::Num(moved.groups as f64)),
            ("connectors", V::Num(moved.connectors as f64)),
        ])
    }))
}
