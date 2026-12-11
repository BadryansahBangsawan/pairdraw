//! `elements.ts`: `elementTag`, the element a layer type is written as. The table is
//! `DESIGN_JSX_ELEMENTS`' names and the layer types each writes; the Reka UI elements write none.

const WRITES: &[(&str, &[&str])] = &[
    ("Frame", &["FRAME", "COMPONENT_SET", "INSTANCE"]),
    ("Text", &["TEXT"]),
    ("Span", &[]),
    ("Paragraph", &[]),
    ("Rectangle", &["RECTANGLE", "ROUNDED_RECTANGLE"]),
    ("Ellipse", &["ELLIPSE"]),
    ("Line", &["LINE"]),
    ("Star", &["STAR"]),
    ("Polygon", &["POLYGON"]),
    ("Vector", &["VECTOR", "BOOLEAN_OPERATION"]),
    ("Group", &["GROUP"]),
    ("Section", &["SECTION"]),
    ("Component", &["COMPONENT"]),
    ("ComponentSet", &[]),
    ("Instance", &[]),
    ("View", &[]),
    ("Rect", &[]),
    ("Icon", &[]),
    ("Sticky", &["STICKY"]),
    ("Shape", &["SHAPE_WITH_TEXT"]),
    ("Connector", &["CONNECTOR"]),
];

/// `elementTag(type)`: the last element that writes `type` wins, as a `Map` built in order keeps it.
#[must_use]
pub fn element_tag(node_type: &str) -> Option<&'static str> {
    WRITES
        .iter()
        .rev()
        .find(|(_, writes)| writes.contains(&node_type))
        .map(|(name, _)| *name)
}
