//! `read_drawio_document`, the draw.io read of the programs, on whole files. The expected values are
//! the TS CLI's on the same files.

use core_editor::e9::read_drawio_document;
use scene_graph::scene::Graph;

/// Two compressed pages; the data of "Rusak" is cut short.
const DAMAGED_PAGE: &str = r##"<mxfile host="x"><diagram id="p" name="Rusak">rZTRboMgFIaf5tw29JA1vW1d7dXSi2UPgHKqdCgGsbNvvyBYbdouW7I7+Pn/A+cDBZ5U/d6KpnwzkjQgkz3wV0BcAiLwHfDEGuPCqOoT0t6kZDAxb8L0yepQAlkjLNXuNwERAmehOwpKH5TWXXRUrOlqST6wBL49Kq0To40dFrkUtD7mwLelq3S0xJpkHfVPzzV1W/V7</diagram><diagram id="q" name="Baik">rZTRboMgFIaf5tw29JA1vW1d7dXSi2UPgHKqdCgGsbNvvyBYbdouW7I7+Pn/A+cDBZ5U/d6KpnwzkjQgkz3wV0BcAiLwHfDEGuPCqOoT0t6kZDAxb8L0yepQAlkjLNXuNwERAmehOwqK7KLWuouOmjVdLclHlsC3R6V1YrSxwyKXgtbHHPi2dJWOlliVrKP+6cmmfqt+T6YiZy+AbAywxUvIXIIQO2FfSroyekatJFWUsewqaqIN8+JaeuIAmEYUw/SjJXvITpS7GZoulNEiI98WIB6yE/gdV9oB32aAq8IP+lEBTK9iDKv6M2RL55oW+MYfAVNa5GbWfbyUGXHSWjUt/Q9KZOyG5JLwDuWaNf09y/XfWQKmM5yPXx2FqiQL+rklZK3pbB5d8WE6YQuKrnhJc3KyoPc4NdaVpjC10LtJHYjes7KkhVPn2wM96nuIbqwVPjUaGqNq195hudZ/Qmr60IN9+i3w3Tc=</diagram></mxfile>"##;
/// draw.io SVG exports: the diagram in `content` as XML, and as Base64 of percent-encoded XML.
const SVG_XML: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" content="&lt;mxfile host=&quot;x&quot;>&lt;diagram id=&quot;p&quot; name=&quot;P&quot;>&lt;mxGraphModel dx=&quot;1&quot;>&lt;root>&lt;mxCell id=&quot;0&quot;/>&lt;mxCell id=&quot;1&quot; parent=&quot;0&quot;/>&lt;mxCell id=&quot;a&quot; value=&quot;dari png é&quot; style=&quot;rounded=1;fillColor=#dae8fc;html=1;&quot; vertex=&quot;1&quot; parent=&quot;1&quot;>&lt;mxGeometry x=&quot;10.5&quot; y=&quot;20&quot; width=&quot;120&quot; height=&quot;60&quot; as=&quot;geometry&quot;/>&lt;/mxCell>&lt;UserObject id=&quot;u&quot; label=&quot;Obj &amp;lt;b&amp;gt;x&amp;lt;/b&amp;gt;&quot; link=&quot;https://e.co&quot;>&lt;mxCell style=&quot;ellipse;&quot; vertex=&quot;1&quot; parent=&quot;1&quot;>&lt;mxGeometry x=&quot;200&quot; y=&quot;1e2&quot; width=&quot;80px&quot; height=&quot;80&quot; as=&quot;geometry&quot;/>&lt;/mxCell>&lt;/UserObject>&lt;mxCell id=&quot;e&quot; edge=&quot;1&quot; parent=&quot;1&quot; source=&quot;a&quot; target=&quot;u&quot; style=&quot;edgeStyle=orthogonalEdgeStyle;&quot;>&lt;mxGeometry relative=&quot;1&quot; as=&quot;geometry&quot;>&lt;Array as=&quot;points&quot;/>&lt;/mxGeometry>&lt;/mxCell>&lt;/root>&lt;/mxGraphModel>&lt;/diagram>&lt;/mxfile>"><g/></svg>"##;
const SVG_BASE64: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" content="JTNDbXhmaWxlJTIwaG9zdCUzRCUyMnglMjIlM0UlM0NkaWFncmFtJTIwaWQlM0QlMjJwJTIyJTIwbmFtZSUzRCUyMlAlMjIlM0UlM0NteEdyYXBoTW9kZWwlMjBkeCUzRCUyMjElMjIlM0UlM0Nyb290JTNFJTNDbXhDZWxsJTIwaWQlM0QlMjIwJTIyJTJGJTNFJTNDbXhDZWxsJTIwaWQlM0QlMjIxJTIyJTIwcGFyZW50JTNEJTIyMCUyMiUyRiUzRSUzQ214Q2VsbCUyMGlkJTNEJTIyYSUyMiUyMHZhbHVlJTNEJTIyZGFyaSUyMHBuZyUyMCVDMyVBOSUyMiUyMHN0eWxlJTNEJTIycm91bmRlZCUzRDElM0JmaWxsQ29sb3IlM0QlMjNkYWU4ZmMlM0JodG1sJTNEMSUzQiUyMiUyMHZlcnRleCUzRCUyMjElMjIlMjBwYXJlbnQlM0QlMjIxJTIyJTNFJTNDbXhHZW9tZXRyeSUyMHglM0QlMjIxMC41JTIyJTIweSUzRCUyMjIwJTIyJTIwd2lkdGglM0QlMjIxMjAlMjIlMjBoZWlnaHQlM0QlMjI2MCUyMiUyMGFzJTNEJTIyZ2VvbWV0cnklMjIlMkYlM0UlM0MlMkZteENlbGwlM0UlM0NVc2VyT2JqZWN0JTIwaWQlM0QlMjJ1JTIyJTIwbGFiZWwlM0QlMjJPYmolMjAlMjZsdCUzQmIlMjZndCUzQnglMjZsdCUzQiUyRmIlMjZndCUzQiUyMiUyMGxpbmslM0QlMjJodHRwcyUzQSUyRiUyRmUuY28lMjIlM0UlM0NteENlbGwlMjBzdHlsZSUzRCUyMmVsbGlwc2UlM0IlMjIlMjB2ZXJ0ZXglM0QlMjIxJTIyJTIwcGFyZW50JTNEJTIyMSUyMiUzRSUzQ214R2VvbWV0cnklMjB4JTNEJTIyMjAwJTIyJTIweSUzRCUyMjFlMiUyMiUyMHdpZHRoJTNEJTIyODBweCUyMiUyMGhlaWdodCUzRCUyMjgwJTIyJTIwYXMlM0QlMjJnZW9tZXRyeSUyMiUyRiUzRSUzQyUyRm14Q2VsbCUzRSUzQyUyRlVzZXJPYmplY3QlM0UlM0NteENlbGwlMjBpZCUzRCUyMmUlMjIlMjBlZGdlJTNEJTIyMSUyMiUyMHBhcmVudCUzRCUyMjElMjIlMjBzb3VyY2UlM0QlMjJhJTIyJTIwdGFyZ2V0JTNEJTIydSUyMiUyMHN0eWxlJTNEJTIyZWRnZVN0eWxlJTNEb3J0aG9nb25hbEVkZ2VTdHlsZSUzQiUyMiUzRSUzQ214R2VvbWV0cnklMjByZWxhdGl2ZSUzRCUyMjElMjIlMjBhcyUzRCUyMmdlb21ldHJ5JTIyJTNFJTNDQXJyYXklMjBhcyUzRCUyMnBvaW50cyUyMiUyRiUzRSUzQyUyRm14R2VvbWV0cnklM0UlM0MlMkZteENlbGwlM0UlM0MlMkZyb290JTNFJTNDJTJGbXhHcmFwaE1vZGVsJTNFJTNDJTJGZGlhZ3JhbSUzRSUzQyUyRm14ZmlsZSUzRQ=="/>"##;

fn page_names(graph: &Graph) -> Vec<String> {
    graph
        .get_pages(false)
        .iter()
        .filter_map(|id| graph.node(id)?.name.value().map(ToString::to_string))
        .collect()
}

#[test]
fn a_page_that_cannot_be_read_fails_the_read() {
    let error = read_drawio_document(DAMAGED_PAGE.as_bytes()).map(|graph| page_names(&graph));
    assert_eq!(
        error,
        Err("Error: Could not read the draw.io pages Rusak".to_owned())
    );
}

/// 200,000 tags inside each other, which the reading of the page's text once followed by recursion.
#[test]
fn a_page_of_deeply_nested_tags_fails_the_read() {
    let depth = 200_000;
    let source = format!(
        "<mxfile><diagram name=\"d\">{}{}</diagram></mxfile>",
        "<a>".repeat(depth),
        "</a>".repeat(depth)
    );
    let error = read_drawio_document(source.as_bytes()).map(|graph| page_names(&graph));
    assert_eq!(
        error,
        Err("Error: Could not read the draw.io pages d".to_owned())
    );
}

#[test]
fn an_svg_export_opens_as_its_diagram() {
    for source in [SVG_XML, SVG_BASE64] {
        let pages = read_drawio_document(source.as_bytes()).map(|graph| page_names(&graph));
        assert_eq!(pages, Ok(vec!["P".to_owned()]));
    }
}

/// TS shows `&#xD800; &#0; x` as the surrogate, one space and an x.
#[test]
fn a_label_with_a_lone_surrogate_keeps_its_text() {
    let source = r##"<mxfile><diagram name="P"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" value="&#xD800; &#0; x" style="rounded=1;html=1;" vertex="1" parent="1"><mxGeometry width="120" height="60" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>"##;
    let graph = read_drawio_document(source.as_bytes()).expect("read");
    let texts: Vec<&[u16]> = graph
        .nodes()
        .filter_map(|node| node.text.value())
        .map(|text| text.0.as_slice())
        .filter(|text| !text.is_empty())
        .collect();
    assert_eq!(texts, [&[0xD800, 0x20, 0x78][..]]);
}
