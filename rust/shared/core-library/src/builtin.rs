//! The built-in Pairdraw Basics library, as `packages/core/src/library/builtin/basics.ts`
//! authors it: five components drawn from primitives, each with a text label. The design is
//! authored content, so it is built through the scene graph directly, never through a script.

use std::cell::RefCell;

use js_value::JsValue;
use std::rc::Rc;

use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, decode_node_patch};

pub const BUILTIN_LIBRARY_ID: &str = "pairdraw-basics";
pub const BUILTIN_LIBRARY_NAME: &str = "Pairdraw Basics";
pub const BUILTIN_LIBRARY_DESCRIPTION: &str =
    "An original basic set: button, input, badge, card, and avatar.";
/// Fixed publication time, so a launch does not reshuffle newest-first library lists.
pub const BUILTIN_LIBRARY_PUBLISHED_AT: &str = "2026-11-04T00:00:00.000Z";

const INK: &str =
    r#"[{"type":"SOLID","color":{"r":0.09,"g":0.11,"b":0.16,"a":1},"opacity":1,"visible":true}]"#;
const PAPER: &str =
    r#"[{"type":"SOLID","color":{"r":1,"g":1,"b":1,"a":1},"opacity":1,"visible":true}]"#;
const ACCENT: &str =
    r#"[{"type":"SOLID","color":{"r":0.16,"g":0.35,"b":1,"a":1},"opacity":1,"visible":true}]"#;
const ACCENT_TEXT: &str =
    r#"[{"type":"SOLID","color":{"r":1,"g":1,"b":1,"a":1},"opacity":1,"visible":true}]"#;
const MUTED_TEXT: &str =
    r#"[{"type":"SOLID","color":{"r":0.42,"g":0.45,"b":0.52,"a":1},"opacity":1,"visible":true}]"#;
const OUTLINE: &str = r#"[{"type":"SOLID","color":{"r":0.82,"g":0.84,"b":0.89,"a":1},"opacity":1,"visible":true,"weight":1,"align":"INSIDE"}]"#;

fn patch(parts: &[(&str, &str)]) -> Result<scene_graph::types::NodePatch, String> {
    let body = parts
        .iter()
        .map(|(key, value)| format!("\"{key}\":{value}"))
        .collect::<Vec<_>>()
        .join(",");
    decode_node_patch(&format!("{{{body}}}"))
}

fn add(
    graph: &mut Graph,
    page: &JsString,
    kind: &str,
    parts: &[(&str, &str)],
) -> Result<JsString, String> {
    let patch = patch(parts)?;
    graph.create_node(kind, page, &patch)
}

fn label(
    graph: &mut Graph,
    parent: &JsString,
    name: &str,
    text: &str,
    size: f64,
    fills: &str,
) -> Result<JsString, String> {
    add(
        graph,
        parent,
        "TEXT",
        &[
            ("name", &format!("\"{name}\"")),
            ("text", &format!("\"{text}\"")),
            ("fontSize", &size.to_string()),
            ("fills", fills),
        ],
    )
}

/// `publishBasicsLibrary(catalog, publishedAt)` (`basics.ts:139`).
pub fn publish_basics_library(
    catalog: &mut crate::registry::MemoryLibraryCatalog,
    published_at: Option<&str>,
) -> Result<(JsValue, Graph), String> {
    let (graph, roots) = build_basics_graph()?;
    let serialized = crate::stored::serialize_typed_revision(&JsValue::Null, &graph)?;
    let graph_value = crate::stored::own(&serialized, "graph").unwrap_or(JsValue::Undefined);
    let asset_node_ids = JsValue::Array(
        roots
            .iter()
            .map(|root| JsValue::String(root.0.clone()))
            .collect(),
    );
    let input = crate::util::object(vec![
        (
            "libraryId",
            JsValue::String(BUILTIN_LIBRARY_ID.encode_utf16().collect()),
        ),
        (
            "name",
            JsValue::String(BUILTIN_LIBRARY_NAME.encode_utf16().collect()),
        ),
        (
            "description",
            JsValue::String(BUILTIN_LIBRARY_DESCRIPTION.encode_utf16().collect()),
        ),
        ("graph", graph_value),
        ("assetNodeIds", asset_node_ids),
        (
            "publishedAt",
            JsValue::String(
                published_at
                    .unwrap_or(BUILTIN_LIBRARY_PUBLISHED_AT)
                    .encode_utf16()
                    .collect(),
            ),
        ),
    ]);
    catalog
        .publish_revision(&input)
        .map_err(|error| error.to_wire())
}

/// Builds the basics set on the graph's first page and returns the asset roots in publish order.
pub fn build_basics_graph() -> Result<(Graph, Vec<JsString>), String> {
    let mut next = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        next += 1;
        format!("pairdraw-basics:{next}")
    }));
    let mut graph = Graph::new(ids)?;
    let page = graph
        .get_pages(false)
        .into_iter()
        .next()
        .ok_or("SceneGraph has no page")?;
    let mut roots = Vec::new();

    let key = |name: &str| format!("\"{BUILTIN_LIBRARY_ID}/{name}\"");
    let button = add(
        &mut graph,
        &page,
        "COMPONENT",
        &[
            ("name", "\"Button\""),
            ("componentKey", &key("button")),
            ("layoutMode", "\"HORIZONTAL\""),
            ("primaryAxisAlign", "\"CENTER\""),
            ("counterAxisAlign", "\"CENTER\""),
            ("paddingLeft", "16"),
            ("paddingRight", "16"),
            ("paddingTop", "10"),
            ("paddingBottom", "10"),
            ("cornerRadius", "8"),
            ("fills", ACCENT),
        ],
    )?;
    label(&mut graph, &button, "Label", "Button", 14.0, ACCENT_TEXT)?;
    roots.push(button);

    let input = add(
        &mut graph,
        &page,
        "COMPONENT",
        &[
            ("name", "\"Input\""),
            ("componentKey", &key("input")),
            ("layoutMode", "\"HORIZONTAL\""),
            ("primaryAxisAlign", "\"MIN\""),
            ("counterAxisAlign", "\"CENTER\""),
            ("paddingLeft", "12"),
            ("paddingRight", "12"),
            ("paddingTop", "10"),
            ("paddingBottom", "10"),
            ("cornerRadius", "8"),
            ("fills", PAPER),
            ("strokes", OUTLINE),
        ],
    )?;
    label(
        &mut graph,
        &input,
        "Placeholder",
        "Type here",
        14.0,
        MUTED_TEXT,
    )?;
    roots.push(input);

    let badge = add(
        &mut graph,
        &page,
        "COMPONENT",
        &[
            ("name", "\"Badge\""),
            ("componentKey", &key("badge")),
            ("layoutMode", "\"HORIZONTAL\""),
            ("primaryAxisAlign", "\"CENTER\""),
            ("counterAxisAlign", "\"CENTER\""),
            ("paddingLeft", "10"),
            ("paddingRight", "10"),
            ("paddingTop", "4"),
            ("paddingBottom", "4"),
            ("cornerRadius", "999"),
            ("fills", INK),
        ],
    )?;
    label(&mut graph, &badge, "Label", "New", 12.0, ACCENT_TEXT)?;
    roots.push(badge);

    let card = add(
        &mut graph,
        &page,
        "COMPONENT",
        &[
            ("name", "\"Card\""),
            ("componentKey", &key("card")),
            ("layoutMode", "\"VERTICAL\""),
            ("primaryAxisAlign", "\"MIN\""),
            ("counterAxisAlign", "\"MIN\""),
            ("paddingLeft", "16"),
            ("paddingRight", "16"),
            ("paddingTop", "16"),
            ("paddingBottom", "16"),
            ("itemSpacing", "8"),
            ("cornerRadius", "12"),
            ("fills", PAPER),
            ("strokes", OUTLINE),
        ],
    )?;
    label(&mut graph, &card, "Title", "Card title", 16.0, INK)?;
    label(
        &mut graph,
        &card,
        "Body",
        "A short supporting line.",
        14.0,
        MUTED_TEXT,
    )?;
    roots.push(card);

    let avatar = add(
        &mut graph,
        &page,
        "COMPONENT",
        &[
            ("name", "\"Avatar\""),
            ("componentKey", &key("avatar")),
            ("layoutMode", "\"HORIZONTAL\""),
            ("primaryAxisAlign", "\"CENTER\""),
            ("counterAxisAlign", "\"CENTER\""),
            ("cornerRadius", "999"),
            ("fills", ACCENT),
        ],
    )?;
    label(&mut graph, &avatar, "Initials", "PD", 14.0, ACCENT_TEXT)?;
    roots.push(avatar);

    Ok((graph, roots))
}
