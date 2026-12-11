use super::*;
use indexmap::IndexMap;

fn element(tag_name: &str, attrs: &[(&str, &str)], style: &[(&str, &str)]) -> Element {
    Element {
        tag_name: tag_name.to_owned(),
        attrs: attrs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        children: Vec::new(),
        inline_style: Some(
            style
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect::<IndexMap<_, _>>(),
        ),
        source: None,
        shader: None,
    }
}

#[test]
fn elements_carry_tailwind_classes_and_jsx_names() {
    let document = Document {
        children: vec![Node::Element(Box::new(element(
            "div",
            &[("class", "mine"), ("data-x", "1"), ("fill-rule", "evenodd")],
            &[("width", "16px"), ("background-color", "#ff0000")],
        )))],
        theme_variables: None,
    };
    assert_eq!(
        design_document_to_tailwind_jsx(&document).unwrap_or_default(),
        "<div data-x=\"1\" fillRule=\"evenodd\" className=\"mine w-4 bg-[#ff0000]\" />"
    );
}

#[test]
fn text_layers_become_paragraphs_and_lone_text_stays_inline() {
    let mut paragraph = element("span", &[], &[]);
    paragraph.source = Some(SourceNode {
        type_name: "TEXT".to_owned(),
        name: Some("TEXT".to_owned()),
    });
    paragraph.children = vec![Node::Text("hello".to_owned())];
    let document = Document {
        children: vec![Node::Element(Box::new(paragraph))],
        theme_variables: None,
    };
    assert_eq!(
        design_document_to_tailwind_jsx(&document).unwrap_or_default(),
        "<p>hello</p>"
    );
}

#[test]
fn shaders_print_their_effects() {
    let mut preset = Preset {
        components: Vec::new(),
    };
    preset.components.push(Component {
        type_name: "Aurora".to_owned(),
        props: [("speed".to_owned(), Value::from(1.5))]
            .into_iter()
            .collect(),
        children: Vec::new(),
    });
    let mut shader = element("div", &[], &[("width", "16px")]);
    shader.shader = Some(Shader { preset });
    let document = Document {
        children: vec![Node::Element(Box::new(shader))],
        theme_variables: None,
    };
    assert_eq!(
        design_document_to_tailwind_jsx(&document).unwrap_or_default(),
        "<div className=\"w-4\">\n  <Shader className=\"pointer-events-none absolute inset-0 -z-10 rounded-[inherit]\" disableTelemetry>\n    <Aurora speed={1.5} />\n  </Shader>\n</div>"
    );
}
