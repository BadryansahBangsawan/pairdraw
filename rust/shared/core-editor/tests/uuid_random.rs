mod common;

use std::sync::atomic::{AtomicU64, Ordering};

use core_editor::Editor;
use core_editor::e3::PasteOptions;
use core_editor::e3::clipboard::capture_snapshot;
use core_editor::e9;
use design_jsx::component_properties::PropertyIds;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::types::{
    ComponentPropertyReferenceField, ComponentPropertyType, JsString, NodeField, NodePatch, Slot,
};

static NEXT: AtomicU64 = AtomicU64::new(0);

fn random_bytes() -> [u8; 16] {
    let n = NEXT.fetch_add(1, Ordering::SeqCst) + 1;
    let mut bytes = [0_u8; 16];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte =
            ((n.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> ((index % 8) * 8)) as u8) ^ (index as u8);
    }
    bytes
}

fn assert_v4(id: &str) {
    assert_eq!(id.len(), 36, "{id}");
    assert_eq!(&id[14..15], "4", "{id}");
    assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"), "{id}");
}

#[test]
fn two_sessions_with_random_uuids_keep_new_ids() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    let (first, second) = common::uuid_sessions::two_sessions().expect("sessions");
    assert_v4(&first.style);
    assert_v4(first.guide.strip_prefix("guide:").expect("guide prefix"));
    assert_v4(&first.pasted_style);
    assert_ne!(first.style, second.style);
    assert_ne!(first.guide, second.guide);
    assert_ne!(first.pasted_style, second.pasted_style);
    let all = [
        &first.style,
        &first.guide,
        &first.pasted_style,
        &second.style,
        &second.guide,
        &second.pasted_style,
    ];
    for (index, left) in all.iter().enumerate() {
        for right in &all[index + 1..] {
            assert_ne!(left, right);
        }
    }
}

#[test]
fn a_link_to_token_files_is_never_named_twice() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    // Each session of an agent counts from the start.
    let id = || {
        let link = core_editor::e9::tokens_sync::new_link(&[], None, 0);
        let JsValue::Object(link) = link else {
            panic!("a link is an object")
        };
        match link.get("id") {
            Some(JsValue::String(id)) => String::from_utf16_lossy(id),
            other => panic!("an id, not {other:?}"),
        }
    };
    let (first, second) = (id(), id());
    assert_eq!(first.len(), 24, "{first}");
    assert_ne!(first, second);
}

#[test]
fn a_property_of_a_rendered_component_is_never_named_twice() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    let id = || {
        let counter = std::rc::Rc::new(std::cell::Cell::new(0));
        let id = PropertyIds::with_counter(counter).next_component_property_id();
        String::from_utf16_lossy(&id.expect("an id").0)
    };
    let (first, second) = (id(), id());
    assert_eq!(first.len(), "prop:".len() + 16, "{first}");
    assert_ne!(first, second);
}

/// A document whose layer ids start with `ids`. The `child` of its component `name` has a property
/// of that name, which an instance sets to `value`. Gives the component, the instance and the
/// property.
fn document(
    ids: &'static str,
    name: &str,
    child: &str,
    field: ComponentPropertyReferenceField,
    value: &str,
) -> (Graph, Editor, [JsString; 3]) {
    let mut g = common::uuid_sessions::graph(ids);
    let mut editor = Editor::new(&g).expect("editor");
    let page = editor.state.current_page_id.clone();
    let named = |name: &str| NodePatch(vec![NodeField::Name(Slot::Value(name.into()))]);
    let component = g
        .create_node("COMPONENT", &page, &named(name))
        .expect("component");
    let layer = g
        .create_node(child, &component, &named(child))
        .expect("child");
    let property = editor
        .expose_component_property(&mut g, &layer, field, &name.into())
        .expect("exposed")
        .expect("a property");
    let instance = g
        .create_instance(&component, &page, &named(&format!("{name} used")))
        .expect("instance")
        .expect("an instance");
    editor
        .set_instance_component_property(&mut g, &instance, &property, &value.into())
        .expect("set");
    (g, editor, [component, instance, property])
}

/// What the instance called `name` has under each property.
fn values(g: &Graph, editor: &Editor, name: &str) -> Vec<(String, ComponentPropertyType, String)> {
    let instance = g
        .nodes()
        .find(|node| node.name.value().is_some_and(|its| *its == *name))
        .expect("the instance");
    let id = instance.id.value().expect("an id");
    g.component_property_definitions(instance)
        .into_iter()
        .map(|property| {
            let value = editor
                .instance_component_property_value(g, id, &property.id)
                .expect("read")
                .expect("a value");
            (property.name.spelled(), property.type_, value.spelled())
        })
        .collect()
}

#[test]
fn a_component_copied_to_another_document_keeps_its_property_apart() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    use ComponentPropertyReferenceField::{Text, Visible};
    let (from, _, [component, instance, copied]) = document("7:", "Label", "TEXT", Text, "Bonjour");
    let (mut to, mut editor, [_, _, own]) = document("8:", "Dot", "RECTANGLE", Visible, "false");
    assert_ne!(copied, own);

    let layers = [component, instance].map(|id| from.node(&id).cloned().expect("a layer"));
    let snapshot = capture_snapshot(&from, &layers).expect("copied");
    editor
        .paste_snapshot(&mut to, &snapshot, None, PasteOptions::default(), None)
        .expect("pasted");
    let dot = ("Dot".into(), ComponentPropertyType::Boolean, "false".into());
    let label = (
        "Label".into(),
        ComponentPropertyType::Text,
        "Bonjour".into(),
    );
    let there = |g: &Graph, editor: &Editor| {
        assert_eq!(values(g, editor, "Dot used"), std::slice::from_ref(&dot));
        assert_eq!(
            values(g, editor, "Label used"),
            std::slice::from_ref(&label)
        );
    };
    there(&to, &editor);

    let shape = |_: &_| None;
    let write = e9::write_document_bytes_with_preview;
    let saved = write(&mut to, "fig", None, None, Some(&shape), None, None);
    let (bytes, _) = saved.expect("saved");
    let (opened, _) =
        e9::open_session_with_info(&bytes, fig_session::Populate::All).expect("opened");
    there(&opened.graph, &Editor::new(&opened.graph).expect("editor"));
}

#[test]
fn a_property_does_not_take_the_id_of_a_slot_in_a_pen_document() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    let first = pen::read::ids::create_component_property_id();
    let (_, _, [_, _, property]) = document(
        "7:",
        "Label",
        "TEXT",
        ComponentPropertyReferenceField::Text,
        "Bonjour",
    );
    assert_ne!(property, *first.as_str());
    assert!(pen::read::ids::session() >= 2, "drawn, not 0");
}

#[test]
fn a_rendered_property_needs_no_counter_where_ids_are_random() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    let mut ids = PropertyIds::new(None);
    let first = ids.next_component_property_id().expect("an id");
    assert_ne!(first, ids.next_component_property_id().expect("an id"));
}

#[test]
fn reactions_of_two_documents_have_ids_of_their_own() {
    scene_graph::scene::uuid::use_random_uuids(random_bytes);
    // Each run is a document with an editor of its own.
    let add = || {
        let script = r#"[
            {"op":"editorCreate"},{"op":"toolsCreate"},
            {"op":"createNode","type":"FRAME","parent":"0:2","overrides":{"name":"Home"}},
            {"op":"toolRun","name":"set_reactions","args":{"id":"0:3","reactions":[
                {"trigger":{"type":"ON_CLICK"},"actions":[{"type":"BACK"}]}]}},
            {"op":"getNode","id":"0:3"}]"#;
        let ops = |script: &mut _, g: &mut _, name: &str, op: sg_script::Op<'_>| {
            core_editor::driver::editor_ops(script, g, name, op, Some(core_editor::e10::ops))
        };
        let out = sg_script::run_graph_script_with(script, ops).expect("a document");
        let (_, reactions) = out.split_once("prototypeReactions").expect("a reaction");
        let (_, id) = reactions.split_once(r#""id":""#).expect("its id");
        id.split_once('"').expect("whole").0.to_owned()
    };
    assert_ne!(add(), add());
}
