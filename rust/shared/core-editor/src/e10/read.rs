//! The read tools of `tools/read/`: selection, nodes, pages, reactions.

use js_value::JsValue;
use scene_graph::scene::coordinate::Bounds;
use scene_graph::scene::geometry::compute_bounds;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use super::json::{node_summary, node_to_result, not_found};
use crate::R;
use crate::e8::value::{V, obj, s, units};

/// How far `get_selection` describes the selection's children unless asked for more.
const SELECTION_DEPTH: f64 = 1.0;

fn id_of(text: Vec<u16>) -> JsString {
    JsString(text)
}

pub fn get_selection(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let depth = args::num(input, "depth").unwrap_or(SELECTION_DEPTH);
    let page = host.current_page()?;
    let selection = host.nodes(&page, "selection")?;
    let mut out = Vec::new();
    for id in selection {
        out.push(node_to_result(host, &id, Some(depth))?);
    }
    Ok(obj(vec![("selection", V::Arr(out))]))
}

pub fn select_nodes(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let ids = args::texts(input, "ids").unwrap_or_default();
    let page = host.current_page()?;
    let mut nodes = Vec::new();
    for id in &ids {
        if let Some(found) = host.node_by_id(&id_of(id.clone()))? {
            nodes.push(V::Node(found));
        }
    }
    host.set(&page, "selection", &V::Arr(nodes))?;
    Ok(obj(vec![(
        "selected",
        V::Arr(ids.into_iter().map(V::Str).collect()),
    )]))
}

pub fn list_pages(host: &mut Host<'_>, _: &JsValue) -> R<V> {
    // Without the pages the app keeps for itself, which cannot be shown either.
    let graph = &host.g;
    let mut pages = graph.get_children(graph.root_id());
    pages.retain(|id| {
        let page = graph.node(id);
        page.and_then(|page| page.internal_only.value()) != Some(&true)
    });
    let current = host.current_page()?;
    let current = host.get(&current, "name")?;
    let mut list = Vec::new();
    for page in pages {
        let name = host.get(&page, "name")?;
        list.push(obj(vec![("id", V::Str(page.0.clone())), ("name", name)]));
    }
    Ok(obj(vec![("current", current), ("pages", V::Arr(list))]))
}

pub fn switch_page(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let wanted = args::text(input, "page").unwrap_or_default();
    let pages = host.g.get_pages(false);
    let mut target = None;
    // One the person sees first; the app keeps pages of its own as well.
    for page in pages.iter().chain(&host.g.get_pages(true)) {
        if matches!(host.get(page, "name")?, V::Str(name) if name == wanted) {
            target = Some(page.clone());
            break;
        }
    }
    if target.is_none() {
        target = host.node_by_id(&id_of(wanted.clone()))?;
    }
    let hidden = target
        .as_ref()
        .is_some_and(|id| host.g.get_pages(true).contains(id));
    let Some(target) = target.filter(|id| pages.contains(id)) else {
        let mut message = units("Page \"");
        message.extend(&wanted);
        message.extend(units(if hidden {
            "\" is kept by the app for itself and cannot be shown"
        } else {
            "\" not found"
        }));
        return Ok(obj(vec![("error", V::Str(message))]));
    };
    host.api_set("currentPage", &V::Node(target.clone()))?;
    let name = host.get(&target, "name")?;
    Ok(obj(vec![("page", name), ("id", V::Str(target.0))]))
}

pub fn get_current_page(host: &mut Host<'_>, _: &JsValue) -> R<V> {
    let page = host.current_page()?;
    let name = host.get(&page, "name")?;
    Ok(obj(vec![("id", V::Str(page.0)), ("name", name)]))
}

fn number(value: &V) -> f64 {
    match value {
        V::Num(n) => *n,
        _ => f64::NAN,
    }
}

pub fn page_bounds(host: &mut Host<'_>, _: &JsValue) -> R<V> {
    let page = host.current_page()?;
    let mut boxes = Vec::new();
    for child in host.nodes(&page, "children")? {
        let rect = host.get(&child, "absoluteBoundingBox")?;
        if matches!(rect, V::Null | V::Undef) {
            return Err("TypeError: Cannot read properties of null (reading 'x')".to_owned());
        }
        boxes.push(Bounds {
            x: number(&rect.get("x")),
            y: number(&rect.get("y")),
            width: number(&rect.get("width")),
            height: number(&rect.get("height")),
        });
    }
    let bounds = compute_bounds(&boxes);
    Ok(obj(vec![
        ("x", V::Num(bounds.x)),
        ("y", V::Num(bounds.y)),
        ("width", V::Num(bounds.width)),
        ("height", V::Num(bounds.height)),
    ]))
}

/// `a ?? b`.
fn or_else(v: V, fallback: V) -> V {
    match v {
        V::Null | V::Undef => fallback,
        other => other,
    }
}

fn list(v: V) -> Vec<V> {
    match v {
        V::Arr(items) => items,
        _ => Vec::new(),
    }
}

/// `toFigmaTransition(transition)` (`figma-api/reactions.ts`).
fn figma_transition(t: &V) -> V {
    let mut fields = vec![("type", t.get("type")), ("duration", t.get("duration"))];
    let easing = t.get("easing");
    if easing.truthy() {
        fields.push(("easing", obj(vec![("type", easing)])));
    }
    obj(fields)
}

/// `toFigmaAction(action)`.
fn figma_action(action: &V) -> V {
    let kind = action.get("type");
    let is = |name: &str| kind.same(&s(name));
    if is("SET_VARIABLE") {
        let mut fields = vec![
            ("type", s("SET_VARIABLE")),
            ("variableValue", action.get("value")),
        ];
        if action.get("variableId").truthy() {
            fields.push(("variableId", action.get("variableId")));
        }
        return obj(fields);
    }
    if is("SET_VARIABLE_MODE") {
        return obj(vec![
            ("type", s("SET_VARIABLE_MODE")),
            (
                "variableCollectionId",
                or_else(action.get("collectionId"), V::Undef),
            ),
            ("variableModeId", or_else(action.get("modeId"), V::Undef)),
        ]);
    }
    if is("CONDITIONAL") {
        let blocks = list(action.get("blocks"))
            .iter()
            .map(|block| {
                let mut fields = Vec::new();
                if block.get("condition").truthy() {
                    fields.push(("condition", block.get("condition")));
                }
                fields.push((
                    "actions",
                    V::Arr(
                        list(block.get("actions"))
                            .iter()
                            .map(figma_action)
                            .collect(),
                    ),
                ));
                obj(fields)
            })
            .collect();
        return obj(vec![
            ("type", s("CONDITIONAL")),
            ("conditionalBlocks", V::Arr(blocks)),
        ]);
    }
    if !is("NODE") {
        return obj(vec![("type", kind.clone())]);
    }
    obj(vec![
        ("type", s("NODE")),
        ("destinationId", or_else(action.get("nodeId"), s(""))),
        ("navigation", action.get("navigation")),
        ("transition", figma_transition(&action.get("transition"))),
        ("overlayRelativePosition", action.get("overlayPosition")),
    ])
}

/// `toFigmaReaction(reaction)`: the trigger and every action in the plugin shape.
pub(super) fn figma_reaction(reaction: &V) -> V {
    let trigger = reaction.get("trigger");
    let kind = trigger.get("type");
    let delay = trigger.get("delay");
    let figma_trigger = if kind.same(&s("AFTER_TIMEOUT")) {
        obj(vec![("type", kind), ("timeout", delay)])
    } else if kind.same(&s("MOUSE_ENTER")) || kind.same(&s("MOUSE_LEAVE")) {
        obj(vec![("type", kind), ("delay", delay)])
    } else {
        obj(vec![("type", kind)])
    };
    obj(vec![
        ("trigger", figma_trigger),
        (
            "actions",
            V::Arr(
                list(reaction.get("actions"))
                    .iter()
                    .map(figma_action)
                    .collect(),
            ),
        ),
    ])
}

pub fn get_reactions(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = args::text(input, "id").unwrap_or_default();
    let Some(node) = host.node_by_id(&id_of(id.clone()))? else {
        return Ok(not_found(&id_of(id)));
    };
    let fields = match host.g.node(&node) {
        Some(layer) => crate::e8::value::node_object(layer),
        None => return Err("Error: Node not found".to_owned()),
    };
    let reactions = list(fields.get("prototypeReactions"))
        .iter()
        .map(figma_reaction)
        .collect();
    Ok(obj(vec![
        ("id", V::Str(id)),
        ("reactions", V::Arr(reactions)),
    ]))
}

/// The layers of the current page the filter keeps, as `page.findAll` visits them.
pub fn find_nodes(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let wanted_type = args::text(input, "type").filter(|t| !t.is_empty());
    let wanted_name = args::text(input, "name").filter(|t| !t.is_empty());
    let page = host.current_page()?;
    let all = match host.call(&page, "findAll", &[])? {
        V::Arr(items) => items,
        _ => Vec::new(),
    };
    let needle = wanted_name.map(|n| String::from_utf16_lossy(&n).to_lowercase());
    let mut nodes = Vec::new();
    for item in all {
        let V::Node(id) = item else { continue };
        let kind = host.get(&id, "type")?;
        if let Some(want) = &wanted_type {
            let rectangle = *want == units("RECTANGLE") && kind.same(&s("ROUNDED_RECTANGLE"));
            if !matches!(&kind, V::Str(k) if k == want) && !rectangle {
                continue;
            }
        }
        if let Some(needle) = &needle {
            let name = String::from_utf16_lossy(&match host.get(&id, "name")? {
                V::Str(u) => u,
                _ => Vec::new(),
            })
            .to_lowercase();
            if !name.contains(needle.as_str()) {
                continue;
            }
        }
        nodes.push(node_summary(host, &id)?);
    }
    Ok(obj(vec![
        ("count", V::Num(nodes.len() as f64)),
        ("nodes", V::Arr(nodes)),
    ]))
}

/// `nodeToTreeEntry(node, level, maxDepth, typeFilter)`.
fn tree_entry(
    host: &mut Host<'_>,
    id: &JsString,
    level: f64,
    max_depth: Option<f64>,
    filter: Option<&[Vec<u16>]>,
) -> R<Option<V>> {
    let mut children = Vec::new();
    if max_depth.is_none_or(|max| level < max) {
        for child in host.nodes(id, "children")? {
            if let Some(entry) = tree_entry(host, &child, level + 1.0, max_depth, filter)? {
                children.push(entry);
            }
        }
    }
    let kind = host.get(id, "type")?;
    let matches = filter.is_none_or(|types| matches!(&kind, V::Str(k) if types.contains(k)));
    if !matches && children.is_empty() {
        return Ok(None);
    }
    let name = host.get(id, "name")?;
    let width = host.get(id, "width")?;
    let height = host.get(id, "height")?;
    let mut fields = vec![
        ("id", V::Str(id.0.clone())),
        ("type", kind.clone()),
        ("name", name),
        ("w", width),
        ("h", height),
    ];
    if kind.same(&s("TEXT")) {
        fields.push(("text", host.get(id, "characters")?));
    }
    if !children.is_empty() {
        fields.push(("children", V::Arr(children)));
    }
    Ok(Some(obj(fields)))
}

pub fn get_page_tree(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let depth = args::num(input, "depth");
    let root_id = args::text(input, "root_id");
    let types = args::texts(input, "node_types").filter(|t| !t.is_empty());
    let filter = types.as_deref();
    let Some(root_id) = root_id else {
        let page = host.current_page()?;
        let mut children = Vec::new();
        for child in host.nodes(&page, "children")? {
            if let Some(entry) = tree_entry(host, &child, 1.0, depth, filter)? {
                children.push(entry);
            }
        }
        let name = host.get(&page, "name")?;
        return Ok(obj(vec![("page", name), ("children", V::Arr(children))]));
    };
    let Some(loaded) = host.node_by_id(&id_of(root_id.clone()))? else {
        return Ok(not_found(&id_of(root_id)));
    };
    let tree = tree_entry(host, &loaded, 1.0, depth, filter)?;
    Ok(obj(vec![
        ("root", V::Str(loaded.0)),
        ("tree", tree.unwrap_or(V::Null)),
    ]))
}

pub fn get_node(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = args::text(input, "id").unwrap_or_default();
    let depth = args::num(input, "depth");
    let Some(loaded) = host.node_by_id(&id_of(id.clone()))? else {
        return Ok(not_found(&id_of(id)));
    };
    let result = node_to_result(host, &loaded, depth)?;
    if args::boolean(input, "include_text_runs") != Some(true) {
        return Ok(result);
    }
    let Some(node) = host.g.node(&id_of(id)).cloned() else {
        return Ok(result);
    };
    if crate::kind(&node) != "TEXT" {
        return Ok(result);
    }
    let fields = crate::e8::value::node_object(&node);
    let V::Obj(mut out) = result else {
        return Ok(result);
    };
    crate::e8::value::assign(
        &mut out,
        &obj(vec![
            ("styleRuns", fields.get("styleRuns")),
            ("textParagraphs", fields.get("textParagraphs")),
        ]),
    );
    Ok(V::Obj(out))
}
