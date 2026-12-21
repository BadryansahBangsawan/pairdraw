//! Publishing a library whose graph is already a published snapshot (a republish) must mint
//! fresh snapshot ids, never one of the source graph's ids. TS's process-wide `generateId()` makes
//! the new `SceneGraph`'s ids disjoint from the source's; `extractLibrarySnapshot` refuses a
//! source id that reappears as its own target (`snapshot.ts:102`).

use std::cell::Cell;
use std::rc::Rc;

use core_library::create::create_revision_with_now;
use core_library::selective::create_selective_library_revision_with_now;
use core_library::stored::{own, serialize_typed_revision};
use core_library::util::{object, prop};
use js_value::JsValue;
use scene_graph::scene::fields::PatchExt;
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

const NOW: &str = "2026-01-01T00:00:00.000Z";

fn string(text: &str) -> JsValue {
    JsValue::String(text.encode_utf16().collect())
}

fn document_ids(prefix: &'static str) -> IdGen {
    let next = Rc::new(Cell::new(0u64));
    Rc::new(std::cell::RefCell::new(move |_: &Graph| {
        next.set(next.get() + 1);
        format!("{prefix}:{}", next.get())
    }))
}

fn source_graph(width: f64) -> Result<Graph, String> {
    let mut graph = Graph::new(document_ids("0"))?;
    let page = graph
        .get_pages(false)
        .into_iter()
        .next()
        .ok_or_else(|| "no page".to_owned())?;
    let mut patch = NodePatch::default();
    patch.put(NodeField::Name(Slot::Value(JsString::from("Button"))));
    patch.put(NodeField::Componentkey(Slot::Value(Some(JsString::from(
        "Button",
    )))));
    patch.put(NodeField::Width(Slot::Value(width)));
    patch.put(NodeField::Height(Slot::Value(20.0)));
    graph.create_node("COMPONENT", &page, &patch)?;
    let mut card = NodePatch::default();
    card.put(NodeField::Name(Slot::Value(JsString::from("Card"))));
    card.put(NodeField::Componentkey(Slot::Value(Some(JsString::from(
        "Card",
    )))));
    card.put(NodeField::Width(Slot::Value(40.0)));
    card.put(NodeField::Height(Slot::Value(20.0)));
    graph.create_node("COMPONENT", &page, &card)?;
    Ok(graph)
}

fn portable(graph: &Graph) -> Result<JsValue, String> {
    let serialized = serialize_typed_revision(&JsValue::Null, graph)?;
    Ok(own(&serialized, "graph").unwrap_or(JsValue::Undefined))
}

fn publish_input(
    graph: &Graph,
    previous_revision_id: Option<&str>,
    asset_node_ids: Option<Vec<JsValue>>,
) -> Result<JsValue, String> {
    let mut entries = vec![
        ("libraryId", string("acme-ui")),
        ("name", string("Acme UI")),
        ("graph", portable(graph)?),
        (
            "previousRevisionId",
            previous_revision_id.map_or(JsValue::Null, string),
        ),
        ("publishedAt", string(NOW)),
        ("description", string("")),
    ];
    if let Some(ids) = asset_node_ids {
        entries.push(("assetNodeIds", JsValue::Array(ids)));
    }
    Ok(object(entries))
}

#[test]
fn republishing_a_published_snapshot_succeeds() {
    let source = source_graph(96.0).expect("source graph");
    let first_input = publish_input(&source, None, None).expect("first input");
    let (first_manifest, first_snapshot) =
        create_revision_with_now(&first_input, NOW).expect("first publish");
    let revision_id = match prop(&first_manifest, "revisionId") {
        JsValue::String(units) => String::from_utf16_lossy(&units),
        other => panic!("revisionId: {other:?}"),
    };

    let second_input =
        publish_input(&first_snapshot, Some(&revision_id), None).expect("second input");
    let (second_manifest, second_snapshot) =
        create_revision_with_now(&second_input, NOW).expect("republish a published snapshot");

    let source_ids: Vec<JsString> = first_snapshot
        .nodes()
        .filter_map(|node| node.id.value().cloned())
        .collect();
    for node in second_snapshot.nodes() {
        let id = node.id.value().cloned().unwrap_or_default();
        assert!(
            !source_ids.contains(&id),
            "snapshot id reused from its source: {id:?}"
        );
    }
    match prop(&second_manifest, "assets") {
        JsValue::Array(assets) => {
            assert_eq!(assets.len(), 2);
            for asset in assets {
                let source_node_id = prop(&asset, "sourceNodeId");
                let JsValue::String(units) = source_node_id else {
                    panic!("sourceNodeId missing");
                };
                assert!(second_snapshot.node(&JsString(units)).is_some());
            }
        }
        other => panic!("assets: {other:?}"),
    }
}

#[test]
fn selective_republish_after_edit_succeeds() {
    let first_source = source_graph(96.0).expect("source graph");
    let first_input = publish_input(&first_source, None, None).expect("first input");
    let (first_manifest, first_snapshot) =
        create_revision_with_now(&first_input, NOW).expect("first publish");

    let edited_source = source_graph(144.0).expect("edited source graph");
    let (selective_manifest, selective_graph) = create_selective_library_revision_with_now(
        &first_manifest,
        &first_snapshot,
        &edited_source,
        &["Button".to_owned()],
        &string("Acme UI"),
        &JsValue::Undefined,
        &JsValue::Undefined,
        NOW,
    )
    .expect("selective revision");
    let asset_ids: Vec<JsValue> = match prop(&selective_manifest, "assets") {
        JsValue::Array(assets) => assets
            .iter()
            .filter_map(|asset| match prop(asset, "sourceNodeId") {
                JsValue::String(units) => Some(JsValue::String(units)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    assert_eq!(asset_ids.len(), 2);
    let revision_id = match prop(&first_manifest, "revisionId") {
        JsValue::String(units) => String::from_utf16_lossy(&units),
        other => panic!("revisionId: {other:?}"),
    };
    let input = publish_input(&selective_graph, Some(&revision_id), Some(asset_ids))
        .expect("republish input");
    let (manifest, snapshot) =
        create_revision_with_now(&input, NOW).expect("publish the selective revision");
    let asset_names = |manifest: &JsValue| -> Vec<String> {
        match prop(manifest, "assets") {
            JsValue::Array(items) => items
                .iter()
                .map(|asset| match prop(asset, "name") {
                    JsValue::String(units) => String::from_utf16_lossy(&units),
                    _ => String::new(),
                })
                .collect(),
            _ => Vec::new(),
        }
    };
    // The publish keeps the selective revision's asset order (assetNodeIds order), not graph order.
    assert_eq!(asset_names(&manifest), asset_names(&selective_manifest));
    assert_eq!(asset_names(&manifest), vec!["Button", "Card"]);
    let selective_ids: Vec<JsString> = selective_graph
        .nodes()
        .filter_map(|node| node.id.value().cloned())
        .collect();
    for node in snapshot.nodes() {
        let id = node.id.value().cloned().unwrap_or_default();
        assert!(
            !selective_ids.contains(&id),
            "snapshot id reused from its source: {id:?}"
        );
    }
    let node_count = snapshot.nodes().count();
    assert!(node_count > 2, "snapshot has nodes: {node_count}");
}
