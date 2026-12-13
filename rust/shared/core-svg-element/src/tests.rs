use super::*;

fn first_child(tree: &Tree, root: NodeId) -> NodeId {
    tree.children(root).first().copied().unwrap_or(root)
}

#[test]
fn parses_fragments_after_a_prolog() {
    let Some((tree, root)) =
        parse_svg_fragment("<?xml version=\"1.0\"?>\n<!DOCTYPE svg><path d=\"M0 0\"/>")
    else {
        panic!("the fragment parses");
    };
    let path = first_child(&tree, root);
    assert_eq!(
        tree.element(path).and_then(|e| e.get_attribute("d")),
        Some("M0 0")
    );
    assert!(parse_svg_fragment("<path").is_none());
    assert!(parse_svg_fragment("<a:b/>").is_none());
}

#[test]
fn validates_created_names() {
    let mut tree = Tree::new();
    assert!(tree.create_element_ns("svg:path").is_ok());
    for bad in ["a:b:c", "a:1", "x:", "a:-b"] {
        assert!(
            tree.create_element_ns(bad)
                .is_err_and(|e| e.contains("invalid character"))
        );
    }
    assert!(
        tree.create_element_ns("xml:x")
            .is_err_and(|e| e.contains("\"xml\""))
    );
    assert!(
        tree.create_element_ns("xmlns")
            .is_err_and(|e| e.contains("XMLNS"))
    );
}

#[test]
fn inherits_presentation_and_styles() {
    let Some((tree, root)) = parse_svg_fragment(
        "<g color=\"red\" style=\"fill: blue; stroke:;\" visibility=\" visible \" opacity=\"50%\"/>",
    ) else {
        panic!("the fragment parses");
    };
    let Some(g) = tree.element(first_child(&tree, root)) else {
        panic!("g is an element");
    };
    let p = presentation_for(g, &DEFAULT_PRESENTATION);
    assert_eq!(
        (p.color.as_str(), p.fill.as_str(), p.stroke.as_str()),
        ("red", "blue", "none")
    );
    assert!(presentation_visible(&p));
    let mut key = 0.0;
    let layer = element_layer(&mut key, g, LayerKind::Group, &p, false, None);
    assert_eq!((layer.opacity, key), (0.5, 1.0));
}

#[test]
fn splits_text_where_tspans_move() {
    let Some((tree, root)) = parse_svg_fragment(
        "<text x=\"1\" font-weight=\"bold\">  a  <tspan dy=\"2\" font-style=\"Italic\">b </tspan></text>",
    ) else {
        panic!("the fragment parses");
    };
    let text = first_child(&tree, root);
    let Some(element) = tree.element(text) else {
        panic!("text is an element");
    };
    let scope = presentation_for(element, &DEFAULT_PRESENTATION);
    let pieces = collect_text_pieces(&tree, text, &scope);
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].runs[0].text, vec![u16::from(b'a')]);
    assert_eq!(pieces[0].runs[0].font_weight, 700.0);
    assert_eq!((pieces[1].y, pieces[1].runs[0].italic), (2.0, true));
    assert_eq!(pieces[1].runs[0].text, vec![u16::from(b'b')]);
}
