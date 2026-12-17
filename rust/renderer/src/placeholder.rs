//! `canvas/text/placeholder.ts`: the text a canvas draws for an empty sticky note or an empty
//! connector label while it is typed into. An export draws nothing there.

use scene_graph::scene::Graph;
use scene_graph::types::{Color, Field, Fill, FillType, JsString, KeyOrder, SceneNode};

/// `BLACK` (`scene-graph/src/constants.ts`).
const BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

/// The generated frame kinds (`generated/index.ts`): a sticky note, a connector, a shape with
/// text. Their sublayers belong to the frame, not to the document's tree.
fn is_generated_frame(node: &SceneNode) -> bool {
    matches!(
        node.type_.value().map(|kind| kind.as_str()),
        Some("SHAPE_WITH_TEXT" | "STICKY" | "CONNECTOR")
    )
}

/// `generatedFrameOwner(graph, node)` (`generated/index.ts:42`): the closest generated frame
/// around the layer.
fn generated_frame_owner<'a>(graph: &'a Graph, node: &SceneNode) -> Option<&'a SceneNode> {
    let mut parent = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .and_then(|id| graph.node(id));
    while let Some(current) = parent {
        if is_generated_frame(current) {
            return Some(current);
        }
        parent = current
            .parent_id
            .value()
            .and_then(Option::as_ref)
            .and_then(|id| graph.node(id));
    }
    None
}

/// `withPlaceholder(node, placeholder)`: the layer drawn as `placeholder`, black at 30%, as
/// FigJam draws its placeholders.
pub fn with_placeholder(node: &SceneNode, placeholder: &str) -> SceneNode {
    let mut copy = node.clone();
    copy.text = Field::Value(JsString::from(placeholder));
    copy.style_runs = Field::Value(Vec::new());
    copy.text_paragraphs = Field::Value(Vec::new());
    copy.derived_text_glyphs = Field::Value(None);
    copy.fills = Field::Value(vec![Fill {
        blend_mode: Field::Absent,
        color: BLACK,
        custom_effect_id: Field::Absent,
        density: Field::Absent,
        filters: Field::Absent,
        gradient_stops: Field::Absent,
        gradient_transform: Field::Absent,
        horizontal_alignment: Field::Absent,
        image_hash: Field::Absent,
        image_rotation: Field::Absent,
        image_scale_mode: Field::Absent,
        image_transform: Field::Absent,
        mesh_columns: Field::Absent,
        mesh_points: Field::Absent,
        mesh_rows: Field::Absent,
        noise_size: Field::Absent,
        noise_type: Field::Absent,
        opacity: 0.3,
        pattern_spacing: Field::Absent,
        pattern_tile_type: Field::Absent,
        scale: Field::Absent,
        source_node_id: Field::Absent,
        spacing: Field::Absent,
        type_: FillType::Solid,
        vertical_alignment: Field::Absent,
        visible: true,
        key_order: KeyOrder::default(),
    }]);
    copy
}

/// `connectorLabelPlaceholderNode(graph, node, placeholder, editingTextId)`: an empty connector
/// label while it is typed into, `placeholder` in the label's style, black at 30%. A label not
/// being edited stays empty and undrawn.
pub fn connector_label_placeholder_node(
    graph: &Graph,
    node: &SceneNode,
    placeholder: Option<&str>,
    editing_text_id: Option<&JsString>,
) -> Option<SceneNode> {
    let placeholder = placeholder.filter(|text| !text.is_empty())?;
    let editing_text_id = editing_text_id?;
    if node.id.value() != Some(editing_text_id) {
        return None;
    }
    if !node.text.value().is_some_and(|text| text.0.is_empty()) {
        return None;
    }
    graph
        .labelled_connector(node)
        .is_some()
        .then(|| with_placeholder(node, placeholder))
}

/// `stickyPlaceholderNode(graph, node, placeholder)`: the body of an empty sticky note as an
/// editing canvas draws it, `placeholder` in the body's style, black at 30%.
pub fn sticky_placeholder_node(
    graph: &Graph,
    node: &SceneNode,
    placeholder: Option<&str>,
) -> Option<SceneNode> {
    let placeholder = placeholder.filter(|text| !text.is_empty())?;
    if node.type_.value().map(|kind| kind.as_str()) != Some("TEXT") {
        return None;
    }
    if !node.text.value().is_some_and(|text| text.0.is_empty()) {
        return None;
    }
    let sticky = generated_frame_owner(graph, node)?;
    if sticky.type_.value().map(|kind| kind.as_str()) != Some("STICKY") {
        return None;
    }
    let sticky_id = sticky.id.value()?;
    let (body, _author) = graph.sticky_sublayers(sticky_id)?;
    (node.id.value() == Some(&body)).then(|| with_placeholder(node, placeholder))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{connector_label_placeholder_node, sticky_placeholder_node, with_placeholder};
    use js_value::{JsObject, JsValue};
    use scene_graph::scene::sticky::StickyContent;
    use scene_graph::scene::{Graph, IdGen};
    use scene_graph::types::{Field, JsString, decode_node_patch};

    fn text_node() -> (Graph, scene_graph::types::JsString) {
        let mut n = 0;
        let generator: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
            n += 1;
            format!("0:{n}")
        }));
        let mut graph = Graph::new(generator).unwrap_or_else(|error| panic!("{error}"));
        graph.drain();
        let page = graph.get_pages(false).remove(0);
        let fields =
            decode_node_patch(r#"{"name":"Note","x":0,"y":0,"width":100,"height":40,"text":""}"#)
                .unwrap_or_else(|error| panic!("{error}"));
        let id = graph
            .create_node("TEXT", &page, &fields)
            .unwrap_or_else(|error| panic!("{error}"));
        (graph, id)
    }

    #[test]
    fn a_placeholder_replaces_the_text_and_its_runs() {
        let (graph, id) = text_node();
        let node = graph.node(&id).expect("the text node");
        let placeholder = with_placeholder(node, "Type something…");
        assert_eq!(
            placeholder.text.value().map(|text| text.0.as_slice()),
            Some(
                "Type something…"
                    .encode_utf16()
                    .collect::<Vec<u16>>()
                    .as_slice()
            )
        );
        assert!(placeholder.style_runs.value().is_some_and(Vec::is_empty));
        assert!(
            placeholder
                .text_paragraphs
                .value()
                .is_some_and(Vec::is_empty)
        );
        assert_eq!(placeholder.derived_text_glyphs, Field::Value(None));
        let fills = placeholder.fills.value().expect("one fill");
        assert_eq!(fills.len(), 1);
        assert_eq!(fills[0].opacity, 0.3);
        assert!(fills[0].visible);
    }

    #[test]
    fn a_sticky_placeholder_draws_only_its_empty_body_text() {
        let (mut graph, _) = text_node();
        let page = graph.get_pages(false).remove(0);
        let sticky = graph
            .create_sticky(
                &page,
                StickyContent::default(),
                &JsValue::Object(JsObject::new()),
            )
            .unwrap_or_else(|error| panic!("{error}"));
        let (body, author) = graph
            .sticky_sublayers(&sticky)
            .expect("the sticky sublayers");
        let body_node = graph.node(&body).cloned().expect("the body");
        let placeholder = sticky_placeholder_node(&graph, &body_node, Some("Type something…"))
            .expect("the body placeholder");
        assert_eq!(
            placeholder.text.value().map(|text| text.0.as_slice()),
            Some(
                "Type something…"
                    .encode_utf16()
                    .collect::<Vec<u16>>()
                    .as_slice()
            )
        );
        // The author line, a non-empty body, another layer kind, and no placeholder draw nothing.
        let author_node = graph.node(&author).cloned().expect("the author");
        assert!(sticky_placeholder_node(&graph, &author_node, Some("Type something…")).is_none());
        let mut written = body_node.clone();
        written.text = Field::Value(JsString::from("Hello"));
        assert!(sticky_placeholder_node(&graph, &written, Some("Type something…")).is_none());
        let frame = graph
            .create_node(
                "FRAME",
                &page,
                &decode_node_patch(r#"{"text":""}"#).expect("a patch"),
            )
            .expect("a frame");
        let frame_node = graph.node(&frame).cloned().expect("the frame");
        assert!(sticky_placeholder_node(&graph, &frame_node, Some("Type something…")).is_none());
        assert!(sticky_placeholder_node(&graph, &body_node, None).is_none());
        assert!(sticky_placeholder_node(&graph, &body_node, Some("")).is_none());
    }

    #[test]
    fn a_connector_label_placeholder_draws_only_the_editing_empty_label() {
        let (mut graph, _) = text_node();
        let page = graph.get_pages(false).remove(0);
        let connector = graph
            .create_node(
                "CONNECTOR",
                &page,
                &decode_node_patch(r#"{"name":"Connector"}"#).expect("a patch"),
            )
            .expect("a connector");
        let _line = graph
            .create_node(
                "VECTOR",
                &connector,
                &decode_node_patch(r#"{"name":"Line"}"#).expect("a patch"),
            )
            .expect("a line");
        let _background = graph
            .create_node(
                "RECTANGLE",
                &connector,
                &decode_node_patch(r#"{"name":"Label background"}"#).expect("a patch"),
            )
            .expect("a background");
        let label = graph
            .create_node(
                "TEXT",
                &connector,
                &decode_node_patch(r#"{"text":""}"#).expect("a patch"),
            )
            .expect("a label");
        let node = graph.node(&label).cloned().expect("the label");
        let placeholder =
            connector_label_placeholder_node(&graph, &node, Some("Add a label"), Some(&label))
                .expect("the label placeholder");
        assert_eq!(
            placeholder.text.value().map(|text| text.0.as_slice()),
            Some(
                "Add a label"
                    .encode_utf16()
                    .collect::<Vec<u16>>()
                    .as_slice()
            )
        );
        let other = JsString::from("0:999");
        assert!(
            connector_label_placeholder_node(&graph, &node, Some("Add a label"), Some(&other))
                .is_none()
        );
        assert!(
            connector_label_placeholder_node(&graph, &node, Some("Add a label"), None).is_none()
        );
        // A synthetic node with no id is not the edited label, even with no editing id.
        let mut absent = node.clone();
        absent.id = Field::Absent;
        assert!(
            connector_label_placeholder_node(&graph, &absent, Some("Add a label"), None).is_none()
        );
        assert!(
            connector_label_placeholder_node(&graph, &absent, Some("Add a label"), Some(&label))
                .is_none()
        );
        assert!(
            connector_label_placeholder_node(&graph, &node, Some("Add a label"), Some(&label))
                .is_some()
        );
        // A label whose connector has no complete sublayer set, or that has text, draws nothing.
        let loose = graph
            .create_node(
                "TEXT",
                &page,
                &decode_node_patch(r#"{"text":""}"#).expect("a patch"),
            )
            .expect("a loose text");
        let loose_node = graph.node(&loose).cloned().expect("the loose text");
        assert!(
            connector_label_placeholder_node(
                &graph,
                &loose_node,
                Some("Add a label"),
                Some(&loose)
            )
            .is_none()
        );
        let mut written = node.clone();
        written.text = Field::Value(JsString::from("Hello"));
        assert!(
            connector_label_placeholder_node(&graph, &written, Some("Add a label"), Some(&label))
                .is_none()
        );
    }
}
