use super::*;
use indexmap::IndexMap;

fn element(tag_name: &str, children: Vec<Node>) -> Node {
    Node::Element(Box::new(Element {
        tag_name: tag_name.to_owned(),
        attrs: IndexMap::new(),
        children,
        inline_style: None,
        shader_frame: None,
    }))
}

fn styled(tag_name: &str, style: &[(&str, &str)]) -> Element {
    Element {
        tag_name: tag_name.to_owned(),
        attrs: IndexMap::new(),
        children: Vec::new(),
        inline_style: Some(
            style
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        ),
        shader_frame: None,
    }
}

#[test]
fn inline_styles_are_attributes() {
    let document = Document {
        children: vec![Node::Element(Box::new(styled(
            "div",
            &[("width", "16px"), ("height", "37px")],
        )))],
        theme_variables: None,
    };
    assert_eq!(
        serialize_html(&document, &Options::default()),
        r#"<div style="width: 16px; height: 37px"></div>"#
    );
}

#[test]
fn tailwind_style_writes_classes() {
    let document = Document {
        children: vec![Node::Element(Box::new(styled(
            "div",
            &[("width", "16px"), ("background-color", "#ff0000")],
        )))],
        theme_variables: None,
    };
    let options = Options {
        style: Some(HtmlStyle::Tailwind),
        ..Options::default()
    };
    assert_eq!(
        serialize_html(&document, &options),
        r#"<div class="w-4 bg-[#ff0000]"></div>"#
    );
}

#[test]
fn text_voids_and_attributes_are_escaped() {
    let mut img = styled("img", &[]);
    img.attrs.insert("src".to_owned(), "a&b\u{a0}c".to_owned());
    img.attrs.insert("bad name".to_owned(), "x".to_owned());
    let document = Document {
        children: vec![
            Node::Element(Box::new(img)),
            element("p", vec![Node::Text("<&>\u{a0}".to_owned())]),
        ],
        theme_variables: None,
    };
    assert_eq!(
        serialize_html(&document, &Options::default()),
        "<img src=\"a&amp;b&nbsp;c\"><p>&lt;&amp;&gt;&nbsp;</p>"
    );
}

#[test]
fn indent_puts_element_only_children_on_lines() {
    let document = Document {
        children: vec![element(
            "div",
            vec![element("span", vec![]), element("span", vec![])],
        )],
        theme_variables: None,
    };
    let options = Options {
        indent: true,
        ..Options::default()
    };
    assert_eq!(
        serialize_html(&document, &options),
        "<div>\n  <span></span>\n  <span></span>\n</div>"
    );
}

#[test]
fn font_sizes_that_are_not_tailwind_steps_become_arbitrary() {
    assert_eq!(
        valid_font_size_class("text-10", "font-size: 40px"),
        "text-[40px]"
    );
    assert_eq!(
        valid_font_size_class("p-2 text-3", "font-size: 12px"),
        "p-2 text-[12px]"
    );
    assert_eq!(valid_font_size_class("text-4", "font-size: 17px"), "text-4");
    assert_eq!(
        valid_font_size_class(" text-16", "font-size: 64px"),
        " text-[64px]"
    );
}
