//! `nodeToResult(node, maxDepth)`: a layer as the tools describe it (`figma-api/serialization.ts`,
//! `shape-details.ts`), and the helpers every tool shares (`tools/schema.ts`).

use scene_graph::scene::Graph;
use scene_graph::types::JsString;

use super::host::Host;
use crate::R;
use crate::e8::value::{self, V, obj, units};
use crate::e8::visual::figma_paints;

/// The field `name` of a layer as the graph holds it.
fn field(fields: &V, name: &str) -> V {
    fields.get(name)
}

fn push(out: &mut Vec<(Vec<u16>, V)>, key: &str, value: V) {
    out.push((units(key), value));
}

fn is_num(v: &V, n: f64) -> bool {
    matches!(v, V::Num(x) if *x == n)
}

fn non_empty_list(v: &V) -> bool {
    matches!(v, V::Arr(items) if !items.is_empty())
}

/// `shapeDetailFields(node)`.
fn shape_details(out: &mut Vec<(Vec<u16>, V)>, n: &V) {
    let corner = |k: &str| field(n, k);
    let corners = [
        corner("topLeftRadius"),
        corner("topRightRadius"),
        corner("bottomRightRadius"),
        corner("bottomLeftRadius"),
    ];
    let independent = field(n, "independentCorners").truthy();
    let differ = independent
        && corners.iter().any(|radius| match (radius, &corners[0]) {
            (V::Num(a), V::Num(b)) => a != b,
            (a, b) => !a.same(b),
        });
    let uniform = if independent {
        corners[0].clone()
    } else {
        field(n, "cornerRadius")
    };
    if differ {
        push(out, "topLeftRadius", corner("topLeftRadius"));
        push(out, "topRightRadius", corner("topRightRadius"));
        push(out, "bottomRightRadius", corner("bottomRightRadius"));
        push(out, "bottomLeftRadius", corner("bottomLeftRadius"));
    } else if matches!(uniform, V::Num(x) if x > 0.0) {
        push(out, "cornerRadius", uniform);
    }
    if field(n, "isMask").truthy() {
        push(out, "isMask", V::Bool(true));
        push(out, "maskType", field(n, "maskType"));
    }
    if field(n, "booleanOperation").truthy() {
        push(out, "booleanOperation", field(n, "booleanOperation"));
    }
}

/// `resolveBindings(graph, node)`: `None` while the layer binds nothing.
fn bindings(g: &Graph, n: &V) -> Option<V> {
    let V::Obj(bound) = field(n, "boundVariables") else {
        return None;
    };
    if bound.is_empty() {
        return None;
    }
    let mut result = Vec::new();
    for (key, id) in bound {
        let V::Str(units_id) = &id else {
            continue;
        };
        let variable_id = JsString(units_id.clone());
        let variable = g.vars().variables().get(&variable_id);
        let mut fields = vec![("variableId", id.clone())];
        fields.push((
            "variableName",
            variable.map_or_else(|| id.clone(), |v| V::Str(v.name.0.clone())),
        ));
        let resolved = variable.and_then(|_| g.resolve_variable(&variable_id, None, None));
        fields.push((
            "resolvedValue",
            resolved.map_or(V::Undef, |value| {
                let mut out = Vec::new();
                scene_graph::scene::variables::model::enc_value(&value, &mut out);
                js_json::parse(&out).map_or(V::Undef, |json| {
                    super::variables::literal_v(value::decode(&json, false))
                })
            }),
        ));
        result.push((key, obj(fields)));
    }
    Some(V::Obj(result))
}

/// A `{ value, unit }` measure (`LineHeight`, `LetterSpacing`) in its TS literal order; the
/// value object encoder writes `unit` first.
fn value_unit(value: V) -> V {
    let V::Obj(fields) = value else {
        return value;
    };
    let mut out: Vec<(Vec<u16>, V)> = Vec::with_capacity(fields.len());
    for key in ["value", "unit"] {
        if let Some(at) = fields
            .iter()
            .position(|(k, _)| String::from_utf16_lossy(k) == key)
        {
            out.push(fields[at].clone());
        }
    }
    if out.len() == fields.len() {
        V::Obj(out)
    } else {
        V::Obj(fields)
    }
}

/// `nodeProxyToJSON(graph, api, nodeId, maxDepth, currentDepth)`.
pub fn node_to_json(
    host: &mut Host<'_>,
    id: &JsString,
    max_depth: Option<f64>,
    current_depth: f64,
) -> R<V> {
    // `nodeToResult` reads proxy properties (`node.children`, `child.x`), not the graph's fresh
    // methods, so it does not lay pending edits out: `get_selection` sees raw geometry while
    // `get_node`/`find_nodes`/`get_page_tree` flush through the API (`host.call`/`node_by_id`).
    let Some(node) = host.g.node(id).cloned() else {
        return Ok(obj(vec![
            ("id", V::Str(id.0.clone())),
            ("removed", V::Bool(true)),
        ]));
    };
    let n = value::node_object(&node);
    let mut out: Vec<(Vec<u16>, V)> = Vec::new();
    for key in ["id", "type", "name", "x", "y", "width", "height"] {
        push(&mut out, key, field(&n, key));
    }
    if non_empty_list(&field(&n, "fills")) {
        push(&mut out, "fills", figma_paints(&node, "fills")?);
    }
    if non_empty_list(&field(&n, "strokes")) {
        push(&mut out, "strokes", figma_paints(&node, "strokes")?);
    }
    if non_empty_list(&field(&n, "effects")) {
        push(&mut out, "effects", field(&n, "effects"));
    }
    if !is_num(&field(&n, "opacity"), 1.0) {
        push(&mut out, "opacity", field(&n, "opacity"));
    }
    if !is_num(&field(&n, "rotation"), 0.0) {
        let rotation = host.get(id, "rotation")?;
        push(&mut out, "rotation", rotation);
    }
    value::assign(&mut out, &{
        let mut details = Vec::new();
        shape_details(&mut details, &n);
        V::Obj(details)
    });
    if !field(&n, "visible").truthy() {
        push(&mut out, "visible", V::Bool(false));
    }
    if field(&n, "text").truthy() {
        push(&mut out, "characters", field(&n, "text"));
    }
    if matches!(field(&n, "type"), V::Str(ref t) if *t == units("TEXT")) {
        for key in [
            "fontFamily",
            "fontSize",
            "fontWeight",
            "italic",
            "textAlignHorizontal",
            "textAlignVertical",
            "textAutoResize",
            "textDirection",
        ] {
            push(&mut out, key, field(&n, key));
        }
        let line_height = field(&n, "lineHeight");
        if !matches!(line_height, V::Null | V::Undef) {
            push(&mut out, "lineHeight", value_unit(line_height));
        }
        let spacing = field(&n, "letterSpacing");
        if !is_num(&spacing.get("value"), 0.0) {
            push(&mut out, "letterSpacing", value_unit(spacing));
        }
        let case = field(&n, "textCase");
        if !matches!(&case, V::Str(t) if *t == units("ORIGINAL")) {
            push(&mut out, "textCase", case);
        }
        let decoration = field(&n, "textDecoration");
        if !matches!(&decoration, V::Str(t) if *t == units("NONE")) {
            push(&mut out, "textDecoration", decoration);
        }
        let max_lines = field(&n, "maxLines");
        if !matches!(max_lines, V::Null | V::Undef) {
            push(&mut out, "maxLines", max_lines);
        }
    }
    let layout_mode = field(&n, "layoutMode");
    if !matches!(&layout_mode, V::Str(t) if *t == units("NONE")) {
        push(&mut out, "layoutMode", layout_mode);
        push(&mut out, "layoutDirection", field(&n, "layoutDirection"));
        push(&mut out, "itemSpacing", field(&n, "itemSpacing"));
        for key in [
            "paddingTop",
            "paddingRight",
            "paddingBottom",
            "paddingLeft",
            "primaryAxisAlignItems",
            "counterAxisAlignItems",
            "primaryAxisSizingMode",
            "counterAxisSizingMode",
        ] {
            let read = host.get(id, key)?;
            push(&mut out, key, read);
        }
    }
    if let Some(bound) = bindings(host.g, &n) {
        push(&mut out, "boundVariables", bound);
    }
    let generated = matches!(
        &field(&n, "type"),
        V::Str(t) if [units("SHAPE_WITH_TEXT"), units("STICKY"), units("CONNECTOR")].contains(t)
    );
    let children = if generated {
        Vec::new()
    } else {
        host.g.get_children(id)
    };
    if !children.is_empty() {
        if max_depth.is_some_and(|max| current_depth >= max) {
            push(&mut out, "childCount", V::Num(children.len() as f64));
        } else {
            let mut list = Vec::new();
            for child in children {
                list.push(node_to_json(host, &child, max_depth, current_depth + 1.0)?);
            }
            push(&mut out, "children", V::Arr(list));
        }
    }
    Ok(V::Obj(out))
}

/// `nodeToResult(node, maxDepth)`.
pub fn node_to_result(host: &mut Host<'_>, id: &JsString, max_depth: Option<f64>) -> R<V> {
    node_to_json(host, id, max_depth, 0.0)
}

/// `nodeSummary(node)`.
pub fn node_summary(host: &mut Host<'_>, id: &JsString) -> R<V> {
    let name = host.get(id, "name")?;
    let type_ = host.get(id, "type")?;
    Ok(obj(vec![
        ("id", V::Str(id.0.clone())),
        ("name", name),
        ("type", type_),
    ]))
}

/// `nodeNotFound(id)`.
pub fn not_found(id: &JsString) -> V {
    let mut text = units("Node \"");
    text.extend(&id.0);
    text.extend(units("\" not found"));
    obj(vec![("error", V::Str(text))])
}
