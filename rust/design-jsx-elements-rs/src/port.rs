//! The Rust port of the element lookups in `packages/design-jsx/src/elements.ts` that read only
//! this file's element list: the layer an element makes, the tag a layer is written as, and the
//! element bindings. The prop sets stay in TS with the tables they are built from.

#![forbid(unsafe_code)]

use js_object::Inherited;
use serde_json::Value;

use crate::js;

/// One element of `DESIGN_JSX_ELEMENTS` before the Reka UI elements: its name, runtime type,
/// the layer it makes, and the layers export writes as it.
struct Element {
    name: &'static str,
    runtime_type: &'static str,
    node_type: Option<&'static str>,
    writes: &'static [&'static str],
}

const fn element(
    name: &'static str,
    runtime_type: &'static str,
    node_type: Option<&'static str>,
    writes: &'static [&'static str],
) -> Element {
    Element {
        name,
        runtime_type,
        node_type,
        writes,
    }
}

const ELEMENTS: &[Element] = &[
    element(
        "Frame",
        "frame",
        Some("FRAME"),
        &["FRAME", "COMPONENT_SET", "INSTANCE"],
    ),
    element("Text", "text", Some("TEXT"), &["TEXT"]),
    element("Span", "text-span", None, &[]),
    element("Paragraph", "text-paragraph", None, &[]),
    element(
        "Rectangle",
        "rectangle",
        Some("RECTANGLE"),
        &["RECTANGLE", "ROUNDED_RECTANGLE"],
    ),
    element("Ellipse", "ellipse", Some("ELLIPSE"), &["ELLIPSE"]),
    element("Line", "line", Some("LINE"), &["LINE"]),
    element("Star", "star", Some("STAR"), &["STAR"]),
    element("Polygon", "polygon", Some("POLYGON"), &["POLYGON"]),
    element(
        "Vector",
        "vector",
        Some("VECTOR"),
        &["VECTOR", "BOOLEAN_OPERATION"],
    ),
    element("Group", "group", Some("GROUP"), &["GROUP"]),
    element("Section", "section", Some("SECTION"), &["SECTION"]),
    element("Component", "component", Some("COMPONENT"), &["COMPONENT"]),
    element("ComponentSet", "component-set", Some("COMPONENT_SET"), &[]),
    element("Instance", "instance", None, &[]),
    element("View", "frame", Some("FRAME"), &[]),
    element("Rect", "rectangle", Some("RECTANGLE"), &[]),
    element("Icon", "icon", None, &[]),
    element("Sticky", "sticky", None, &["STICKY"]),
    element("Shape", "shape", None, &["SHAPE_WITH_TEXT"]),
    element("Connector", "connector", None, &["CONNECTOR"]),
];

/// `INTRINSIC_ELEMENTS`: lowercase tags and the layer each makes; `svg` makes none.
const INTRINSIC: &[(&str, Option<&str>)] = &[
    ("componentset", Some("COMPONENT_SET")),
    ("div", Some("FRAME")),
    ("main", Some("FRAME")),
    ("header", Some("FRAME")),
    ("footer", Some("FRAME")),
    ("nav", Some("FRAME")),
    ("article", Some("FRAME")),
    ("aside", Some("FRAME")),
    ("span", Some("TEXT")),
    ("p", Some("TEXT")),
    ("h1", Some("TEXT")),
    ("h2", Some("TEXT")),
    ("h3", Some("TEXT")),
    ("h4", Some("TEXT")),
    ("h5", Some("TEXT")),
    ("h6", Some("TEXT")),
    ("svg", None),
];

/// `INTRINSIC_ELEMENTS[name] ?? undefined`, inherited properties included.
fn intrinsic(name: &str) -> Value {
    if let Some((_, node_type)) = INTRINSIC.iter().find(|(tag, _)| *tag == name) {
        return node_type.map_or_else(js::undefined, Value::from);
    }
    match js_object::inherited(name) {
        Some(Inherited::Function { name }) => serde_json::json!({ "$function": name }),
        Some(Inherited::ObjectPrototype) => serde_json::json!({}),
        None => js::undefined(),
    }
}

/// Port of `elementNodeType` (`packages/design-jsx/src/elements.ts:271`).
pub fn element_node_type(runtime_type: String) -> Result<Value, String> {
    // The first element of a runtime type wins; Reka UI elements make no layer of their own.
    let own = ELEMENTS
        .iter()
        .find(|e| e.runtime_type == runtime_type)
        .and_then(|e| e.node_type);
    Ok(own.map_or_else(|| intrinsic(&runtime_type), Value::from))
}

/// Port of `elementTag` (`packages/design-jsx/src/elements.ts:313`).
pub fn element_tag(r#type: String) -> Result<Option<String>, String> {
    // The last element that writes a type wins, as a `Map` built in order keeps it.
    Ok(ELEMENTS
        .iter()
        .rev()
        .find(|e| e.writes.contains(&r#type.as_str()))
        .map(|e| e.name.to_string()))
}

/// Port of `elementBindings` (`packages/design-jsx/src/elements.ts:321`).
pub fn element_bindings() -> Result<String, String> {
    Ok(ELEMENTS
        .iter()
        .map(|e| format!("const {} = '{}'", e.name, e.runtime_type))
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_types() {
        assert_eq!(element_node_type("frame".into()), Ok(Value::from("FRAME")));
        assert_eq!(element_node_type("h3".into()), Ok(Value::from("TEXT")));
        assert_eq!(element_node_type("svg".into()), Ok(js::undefined()));
        assert_eq!(element_node_type("instance".into()), Ok(js::undefined()));
    }

    #[test]
    fn tags() {
        assert_eq!(element_tag("INSTANCE".into()), Ok(Some("Frame".into())));
        assert_eq!(
            element_tag("COMPONENT_SET".into()),
            Ok(Some("Frame".into()))
        );
        assert_eq!(element_tag("CANVAS".into()), Ok(None));
    }

    #[test]
    fn bindings_start_with_frame() {
        assert!(element_bindings().is_ok_and(|b| b.starts_with("const Frame = 'frame'\n")));
    }
}
