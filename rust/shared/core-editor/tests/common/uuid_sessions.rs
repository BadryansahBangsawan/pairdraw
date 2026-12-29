use std::cell::RefCell;
use std::rc::Rc;

use core_editor::e3::{self, ClipboardSnapshot};
use core_editor::e9;
use core_editor::{Editor, R};
use scene_graph::scene::Graph;
use scene_graph::scene::variables::{Collection, Mode, VarType, VarValue};
use scene_graph::types::{Field, JsString, NodeField, NodePatch, SharedStyleType, Slot};

pub struct SessionIds {
    pub style: String,
    pub guide: String,
    pub pasted_style: String,
}

fn id_gen(prefix: &'static str) -> scene_graph::scene::IdGen {
    let next = Rc::new(RefCell::new(0_u64));
    Rc::new(RefCell::new(move |_: &Graph| {
        *next.borrow_mut() += 1;
        format!("{prefix}{}", next.borrow())
    }))
}

/// An empty document.
#[allow(dead_code, reason = "only one of the two test programs asks for it")]
pub fn graph(prefix: &'static str) -> Graph {
    Graph::new(id_gen(prefix)).expect("graph")
}

fn source_node(node: &scene_graph::types::SceneNode) -> Option<String> {
    node.source
        .value()
        .and_then(|source| source.id.as_ref())
        .map(|id| String::from_utf16_lossy(&id.0))
}

fn source_snapshot() -> R<ClipboardSnapshot> {
    let mut g = Graph::new(id_gen("src"))?;
    let page = g
        .get_pages(false)
        .into_iter()
        .next()
        .ok_or_else(|| "no page".to_owned())?;
    let mut editor = Editor::new(&g)?;
    let style_node =
        editor.create_style_node(&mut g, SharedStyleType::Text, &NodePatch::default())?;
    let style_source = g
        .node(&style_node)
        .and_then(source_node)
        .ok_or_else(|| "style source id".to_owned())?;
    let collection_id = JsString::from("source-collection");
    g.add_collection(Collection {
        id: collection_id.clone(),
        name: JsString::from("Theme"),
        modes: vec![Mode {
            mode_id: JsString::from("mode-1"),
            name: JsString::from("Default"),
            condition: Field::Absent,
            sort_position: Field::Absent,
        }],
        default_mode_id: JsString::from("mode-1"),
        variable_ids: Vec::new(),
        deleted: Field::Absent,
        rest: Vec::new(),
    })?;
    let variable = g.create_variable(
        JsString::from("Gap"),
        VarType::Float,
        collection_id,
        Some(VarValue::Num(13.0)),
    )?;
    let text = g.create_node(
        "TEXT",
        &page,
        &NodePatch(vec![NodeField::Textstyleid(Slot::Value(Some(
            JsString::from(style_source.as_str()),
        )))]),
    )?;
    g.bind_variable(&text, "width", &variable)?;
    let node = g
        .node(&text)
        .cloned()
        .ok_or_else(|| "text node".to_owned())?;
    e3::clipboard::capture_snapshot(&g, &[node])
}

fn node_ids(g: &Graph) -> Vec<String> {
    g.nodes()
        .filter_map(|node| node.id.value().map(|id| String::from_utf16_lossy(&id.0)))
        .collect()
}

fn edit_session(g: &mut Graph, snapshot: &ClipboardSnapshot, label: &str) -> R<SessionIds> {
    let mut editor = Editor::new(g)?;
    let page = g
        .get_pages(false)
        .into_iter()
        .next()
        .ok_or_else(|| "no page".to_owned())?;
    let target = g.create_node("RECTANGLE", &page, &NodePatch::default())?;
    editor.set_selected_ids(vec![target]);
    let style_node = editor.create_style_node(g, SharedStyleType::Text, &NodePatch::default())?;
    let style = g
        .node(&style_node)
        .and_then(source_node)
        .ok_or_else(|| "style source id".to_owned())?;
    let guide = editor
        .add_guide(g, &page, "x", 12.0)?
        .map(|id| String::from_utf16_lossy(&id.0))
        .ok_or_else(|| "guide id".to_owned())?;
    let before = node_ids(g);
    let mut foreign = snapshot.clone();
    foreign.style_definitions[0].name = Field::Value(JsString::from(label));
    let changed = editor.paste_properties_from_snapshot(g, &foreign)?;
    assert!(changed > 0, "paste properties changed a layer");
    let pasted_style = g
        .nodes()
        .find(|node| {
            node.id
                .value()
                .is_some_and(|id| !before.contains(&String::from_utf16_lossy(&id.0)))
        })
        .and_then(source_node)
        .ok_or_else(|| "pasted style source id".to_owned())?;
    Ok(SessionIds {
        style,
        guide,
        pasted_style,
    })
}

pub fn two_sessions() -> R<(SessionIds, SessionIds)> {
    let snapshot = source_snapshot()?;
    assert_eq!(
        snapshot.style_definitions.len(),
        1,
        "style definition captured"
    );
    assert_eq!(snapshot.nodes.len(), 1, "one pasted layer captured");
    assert!(
        !snapshot.variable_dependencies.variables.is_empty(),
        "variable dependency captured"
    );
    let mut first_graph = Graph::new(id_gen("doc"))?;
    let first = edit_session(&mut first_graph, &snapshot, "Pasted One")?;
    let (bytes, _) = e9::write_document_bytes(&mut first_graph, "fig", Some("uuid.fig"))?;
    let (mut reopened, _info) = e9::open_session_with_info(&bytes, fig_session::Populate::All)?;
    let second = edit_session(&mut reopened.graph, &snapshot, "Pasted Two")?;
    Ok((first, second))
}
