//! The structure tools of `tools/structure/`: `basic.ts`, `hierarchy.ts` and `tree.ts`.

use js_value::JsValue;
use scene_graph::types::JsString;

use super::args;
use super::host::Host;
use super::json::{node_summary, not_found};
use crate::R;
use crate::e8::value::{V, obj, s, units};

fn id_arg(input: &JsValue, key: &str) -> JsString {
    JsString(args::text(input, key).unwrap_or_default())
}

/// `Node "<id>" not found` as the `{error}` object the tools answer with.
fn missing(prefix: &str, id: &JsString) -> V {
    let mut text = units(prefix);
    text.extend(&id.0);
    text.extend(units("\" not found"));
    obj(vec![("error", V::Str(text))])
}

pub fn delete_node(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(missing("Node \"", &id));
    };
    host.call(&node, "remove", &[])?;
    Ok(obj(vec![("deleted", V::Str(id.0))]))
}

pub fn clone_node(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(missing("Node \"", &id));
    };
    match host.call(&node, "clone", &[])? {
        V::Node(clone) => node_summary(host, &clone),
        _ => Err("TypeError: clone is not a layer".to_owned()),
    }
}

pub fn rename_node(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let name = args::text(input, "name").unwrap_or_default();
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(missing("Node \"", &id));
    };
    host.set(&node, "name", &V::Str(name.clone()))?;
    Ok(obj(vec![("id", V::Str(id.0)), ("name", V::Str(name))]))
}

pub fn node_bounds(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let bounds = host.get(&node, "absoluteBoundingBox")?;
    // The E8 op's encoder sorts object keys; the TS tool returns the literal
    // `{ x, y, width, height }` order, so rebuild it here.
    let bounds = match bounds {
        V::Obj(fields) => {
            let mut out: Vec<(&str, V)> = Vec::new();
            for name in ["x", "y", "width", "height"] {
                if let Some((_, value)) = fields.iter().find(|(k, _)| k == &units(name)) {
                    out.push((name, value.clone()));
                }
            }
            obj(out)
        }
        other => other,
    };
    Ok(obj(vec![("id", V::Str(id.0)), ("bounds", bounds)]))
}

pub fn node_move(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let (x, y) = (
        args::num(input, "x").unwrap_or(f64::NAN),
        args::num(input, "y").unwrap_or(f64::NAN),
    );
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.set(&node, "x", &V::Num(x))?;
    host.set(&node, "y", &V::Num(y))?;
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("x", V::Num(x)),
        ("y", V::Num(y)),
    ]))
}

pub fn node_resize(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let (width, height) = (
        args::num(input, "width").unwrap_or(f64::NAN),
        args::num(input, "height").unwrap_or(f64::NAN),
    );
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    host.call(&node, "resize", &[V::Num(width), V::Num(height)])?;
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("width", V::Num(width)),
        ("height", V::Num(height)),
    ]))
}

pub fn reparent_node(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let parent_id = id_arg(input, "parent_id");
    let node = host.node_by_id(&id)?;
    let parent = host.node_by_id(&parent_id)?;
    let Some(node) = node else {
        return Ok(missing("Node \"", &id));
    };
    let Some(parent) = parent else {
        return Ok(missing("Parent \"", &parent_id));
    };
    host.call(&parent, "appendChild", &[V::Node(node)])?;
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("parent_id", V::Str(parent_id.0)),
    ]))
}

/// `requireNodes(figma, ids)`: every layer, or `None` when one is missing.
fn require_nodes(host: &mut Host<'_>, ids: &[Vec<u16>]) -> R<Option<Vec<JsString>>> {
    let mut nodes = Vec::new();
    for id in ids {
        match host.node_by_id(&JsString(id.clone()))? {
            Some(node) => nodes.push(node),
            None => return Ok(None),
        }
    }
    Ok(Some(nodes))
}

/// `nodes[0].parent ?? figma.currentPage`.
fn parent_or_page(host: &mut Host<'_>, first: &JsString) -> R<V> {
    match host.get(first, "parent")? {
        V::Node(parent) => Ok(V::Node(parent)),
        _ => Ok(V::Node(host.current_page()?)),
    }
}

pub fn group_nodes(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let ids = args::texts(input, "ids").unwrap_or_default();
    let nodes = require_nodes(host, &ids)?;
    let Some(nodes) = nodes.filter(|n| n.len() >= 2) else {
        return Ok(obj(vec![("error", s("Need at least 2 nodes to group"))]));
    };
    let parent = parent_or_page(host, &nodes[0])?;
    let list = V::Arr(nodes.into_iter().map(V::Node).collect());
    match host.api_call("group", &[list, parent])? {
        V::Node(group) => node_summary(host, &group),
        _ => Err("TypeError: group is not a layer".to_owned()),
    }
}

pub fn ungroup_node(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(missing("Node \"", &id));
    };
    host.api_call("ungroup", &[V::Node(node)])?;
    Ok(obj(vec![("ungrouped", V::Str(id.0))]))
}

pub fn flatten_nodes(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let ids = args::texts(input, "ids").unwrap_or_default();
    let Some(nodes) = require_nodes(host, &ids)? else {
        return Ok(obj(vec![(
            "error",
            s("One or more node IDs were not found"),
        )]));
    };
    let parent = parent_or_page(host, &nodes[0])?;
    let list = V::Arr(nodes.into_iter().map(V::Node).collect());
    match host.api_call("flatten", &[list, parent])? {
        V::Node(flat) => node_summary(host, &flat),
        _ => Err("TypeError: flatten is not a layer".to_owned()),
    }
}

pub fn node_to_component(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let ids = args::texts(input, "ids").unwrap_or_default();
    let mut results = Vec::new();
    for id in ids {
        let Some(node) = host.node_by_id(&JsString(id.clone()))? else {
            continue;
        };
        let V::Node(comp) = host.api_call("createComponentFromNode", &[V::Node(node)])? else {
            return Err("TypeError: createComponentFromNode is not a layer".to_owned());
        };
        let name = host.get(&comp, "name")?;
        results.push(obj(vec![
            ("id", V::Str(comp.0)),
            ("name", name),
            ("originalId", V::Str(id)),
        ]));
    }
    Ok(obj(vec![("converted", V::Arr(results))]))
}

pub fn node_ancestors(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let depth = args::num(input, "depth");
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(missing("Node \"", &id));
    };
    let mut ancestors = Vec::new();
    let mut current = host.get(&node, "parent")?;
    let mut level = 0.0;
    while let V::Node(parent) = current {
        // `!args.depth || depth < args.depth`.
        if depth.is_some_and(|d| d != 0.0 && level >= d) {
            break;
        }
        ancestors.push(node_summary(host, &parent)?);
        current = host.get(&parent, "parent")?;
        level += 1.0;
    }
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("ancestors", V::Arr(ancestors)),
    ]))
}

pub fn node_children(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(not_found(&id));
    };
    let mut children = Vec::new();
    for child in host.nodes(&node, "children")? {
        children.push(node_summary(host, &child)?);
    }
    Ok(obj(vec![
        ("id", V::Str(id.0)),
        ("children", V::Arr(children)),
    ]))
}

/// `buildTree(current, depth)` of `node_tree`.
fn build_tree(host: &mut Host<'_>, current: &JsString, level: f64, depth: Option<f64>) -> R<V> {
    let mut fields = vec![
        ("id", V::Str(current.0.clone())),
        ("name", host.get(current, "name")?),
        ("type", host.get(current, "type")?),
    ];
    if depth.is_none_or(|d| level < d) {
        let children = host.nodes(current, "children")?;
        if !children.is_empty() {
            let mut list = Vec::new();
            for child in children {
                list.push(build_tree(host, &child, level + 1.0, depth)?);
            }
            fields.push(("children", V::Arr(list)));
        }
    }
    Ok(obj(fields))
}

pub fn node_tree(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let depth = args::num(input, "depth");
    let Some(node) = host.node_by_id(&id)? else {
        return Ok(missing("Node \"", &id));
    };
    build_tree(host, &node, 0.0, depth)
}

pub fn node_bindings(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let id = id_arg(input, "id");
    let Some(node) = host.g.node(&id) else {
        return Ok(not_found(&id));
    };
    let bound = crate::e8::value::node_object(node).get("boundVariables");
    Ok(obj(vec![("id", V::Str(id.0)), ("bindings", bound)]))
}
