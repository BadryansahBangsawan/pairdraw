//! parse5 8.0.1 tree expectations, including the cases from the former html5ever fork's
//! `parse5_select` tests.

use parse5::parser::{parse_document, parse_fragment};
use parse5::tree_adapters::default::{Arena, Node};

fn render(arena: &Arena, id: usize) -> String {
    match arena.node(id) {
        Node::Element {
            tag_name,
            child_nodes,
            content,
            ..
        } => {
            let mut parts: Vec<String> = if content.is_some() {
                Vec::new()
            } else {
                child_nodes
                    .iter()
                    .map(|&child| render(arena, child))
                    .collect()
            };
            if let Some(content) = content {
                let inner = match arena.node(*content) {
                    Node::DocumentFragment { child_nodes } => child_nodes
                        .iter()
                        .map(|&child| render(arena, child))
                        .collect::<Vec<_>>()
                        .join(" "),
                    _ => String::new(),
                };
                parts.push(format!("content{{{inner}}}"));
            }
            format!("{tag_name}[{}]", parts.join(" "))
        }
        Node::Text { value, .. } => format!("#{value}"),
        Node::Comment { data, .. } => format!("<!{data}>"),
        Node::DocumentType { name, .. } => format!("!{name}"),
        Node::Document { child_nodes, .. } | Node::DocumentFragment { child_nodes } => child_nodes
            .iter()
            .map(|&child| render(arena, child))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn fragment(html: &str) -> String {
    let (arena, root) = parse_fragment(html);
    match arena.node(root) {
        Node::DocumentFragment { child_nodes } => child_nodes
            .iter()
            .map(|&child| render(&arena, child))
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

fn document(html: &str) -> String {
    let arena = parse_document(html);
    render(&arena, 0)
}

#[test]
fn select_contents_follow_parse5() {
    let cases = [
        ("<select><div>x</div></select>", "select[#x]"),
        ("<select><b>x</b></select>", "select[#x]"),
        ("<select><input>x</select>", "select[] input[] #x"),
        (
            "<select><option>a<option>b</select>",
            "select[option[#a] option[#b]]",
        ),
        (
            "<select><optgroup label=g><option>c</select>",
            "select[optgroup[option[#c]]]",
        ),
        ("<select><svg><rect/></svg></select>", "select[]"),
        ("<select><hr></select>", "select[hr[]]"),
        ("<select><table><tr><td>x</table></select>", "select[#x]"),
        (
            "<select><textarea>t</textarea></select>",
            "select[] textarea[#t]",
        ),
        ("<select><script>s</script></select>", "select[script[#s]]"),
        (
            "<select><template><div>t</div></template></select>",
            "select[template[content{div[#t]}]]",
        ),
    ];
    for (html, expected) in cases {
        assert_eq!(fragment(html), expected, "{html}");
    }
}

#[test]
fn select_in_a_table_cell_closes_on_table_content() {
    assert_eq!(
        fragment("<table><tr><td><select><option>a</select></td></tr></table>"),
        "table[tbody[tr[td[select[option[#a]]]]]]"
    );
    assert_eq!(
        fragment("<table><tr><td><select><table><tr><td>y</table></select></td></tr></table>"),
        "table[tbody[tr[td[select[] table[tbody[tr[td[#y]]]]]]]]"
    );
}

#[test]
fn document_select_contents_follow_parse5() {
    assert_eq!(
        document("<select><div>x</div></select>"),
        "html[head[] body[select[#x]]]"
    );
}

#[test]
fn table_sections_in_a_template_fragment_follow_parse5() {
    let cases = [
        ("<thead><tbody>", "thead[] tbody[]"),
        ("<thead><thead>", "thead[] thead[]"),
        ("<tbody><thead>", "tbody[] thead[]"),
        ("<thead><caption>x", "thead[] caption[#x]"),
        (
            "<table><thead><tbody><tr><td>x",
            "table[thead[] tbody[tr[td[#x]]]]",
        ),
    ];
    for (html, expected) in cases {
        assert_eq!(fragment(html), expected, "{html}");
    }
    assert_eq!(
        document("<table><thead><tbody><tr><td>x"),
        "html[head[] body[table[thead[] tbody[tr[td[#x]]]]]]"
    );
}

#[test]
fn adoption_agency_and_formatting_elements_follow_parse5() {
    assert_eq!(fragment("<a>a</a>b"), "a[#a] #b");
    assert_eq!(
        fragment("<p>1<b>2<i>3</b>4</i>5</p>"),
        "p[#1 b[#2 i[#3]] i[#4] #5]"
    );
    assert_eq!(fragment("<b><i>x</b>y</i>"), "b[i[#x]] i[#y]");
}

#[test]
fn tables_and_foster_parenting_follow_parse5() {
    assert_eq!(
        fragment("<table><tr><td>a<td>b</table>"),
        "table[tbody[tr[td[#a] td[#b]]]]"
    );
    assert_eq!(
        fragment("<table><tr><td>x<div>y</div></table>"),
        "table[tbody[tr[td[#x div[#y]]]]]"
    );
    assert_eq!(
        fragment("<p>a<table><tr><td>b</table>c"),
        "p[#a] table[tbody[tr[td[#b]]]] #c"
    );
}

#[test]
fn foreign_content_follows_parse5() {
    assert_eq!(
        fragment("<svg><foreignObject><p>a</p></foreignObject></svg>"),
        "svg[foreignObject[p[#a]]]"
    );
    assert_eq!(fragment("<math><mi>x</mi></math>"), "math[mi[#x]]");
    assert_eq!(fragment("<svg><![CDATA[x<y]]></svg>"), "svg[#x<y]");
}

#[test]
fn documents_and_templates_follow_parse5() {
    assert_eq!(
        document("<!doctype html><p>x"),
        "!html html[head[] body[p[#x]]]"
    );
    assert_eq!(
        fragment("<template><div>t</div></template>"),
        "template[content{div[#t]}]"
    );
    assert_eq!(fragment("<frameset><frame></frameset>"), "");
    assert_eq!(
        document("<frameset><frame></frameset>"),
        "html[head[] frameset[frame[]]]"
    );
}
