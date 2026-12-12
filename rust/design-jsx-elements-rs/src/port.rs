//! The Rust port of the element lookups in `packages/design-jsx/src/elements.ts`: the layer an
//! element makes, the props it takes, its props schema and own-layer renderer, the tag a layer is
//! written as, and the element bindings. The property-name tables are generated data
//! (`data.rs`); the schemas are built in `schema.rs`.

#![forbid(unsafe_code)]

use js_object::Inherited;
use serde_json::Value;

use crate::js;

#[path = "schema.rs"]
mod schema;

#[path = "data.rs"]
mod data;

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

/// `LAYER_PROPS`: every supported property a paragraph-only property does not take.
fn layer_props() -> Vec<String> {
    data::SUPPORTED_PROPERTY_NAMES
        .iter()
        .filter(|name| {
            !(data::PARAGRAPH_PROPERTY_NAMES.contains(name)
                && !data::TEXT_PARAGRAPH_PROPERTY_NAMES.contains(name))
        })
        .map(|name| (*name).to_owned())
        .collect()
}

/// Pushes `names` a Set does not already hold, in their order.
fn push_unique(props: &mut Vec<String>, names: &[&str]) {
    for name in names {
        if !props.iter().any(|prop| prop == name) {
            props.push((*name).to_owned());
        }
    }
}

/// `PROPS_BY_RUNTIME_TYPE`'s entry for a runtime type, if the element has props of its own.
fn own_props(runtime_type: &str) -> Option<Vec<String>> {
    match runtime_type {
        "svg" => {
            let mut props = layer_props();
            push_unique(&mut props, &["viewBox", "body"]);
            Some(props)
        }
        "text-span" => {
            let mut props = vec!["key".to_owned()];
            push_unique(&mut props, data::SPAN_PROPERTY_NAMES);
            Some(props)
        }
        "text-paragraph" => {
            let mut props = vec!["key".to_owned()];
            push_unique(&mut props, data::PARAGRAPH_PROPERTY_NAMES);
            Some(props)
        }
        _ => schema::schema_entry_keys(runtime_type)
            .map(|keys| keys.into_iter().map(str::to_owned).collect()),
    }
}

/// The props an element of `runtime_type` takes.
fn props(runtime_type: &str) -> Vec<String> {
    own_props(runtime_type).unwrap_or_else(layer_props)
}

/// A `ReadonlySet` as the wire form carries it.
fn set_value(props: Vec<String>) -> Value {
    let mut o = serde_json::Map::new();
    o.insert(
        "$set".to_owned(),
        Value::Array(props.into_iter().map(Value::String).collect()),
    );
    Value::Object(o)
}

/// Port of `elementProps` (`packages/design-jsx/src/elements.ts:276`).
pub fn element_props(runtime_type: String) -> Result<Value, String> {
    Ok(set_value(props(&runtime_type)))
}

/// Port of `elementPropsByName` (`packages/design-jsx/src/elements.ts:292`): null for a name
/// that is no element and for an instance.
pub fn element_props_by_name(name: String) -> Result<Value, String> {
    if let Some(element) = ELEMENTS
        .iter()
        .find(|element| element.name == name.as_str())
    {
        if element.runtime_type == "instance" {
            return Ok(Value::Null);
        }
        return Ok(set_value(props(element.runtime_type)));
    }
    // A Reka UI element's runtime type is its own name.
    if data::REKA_ELEMENT_NAMES.contains(&name.as_str()) {
        return Ok(set_value(props(&name)));
    }
    if INTRINSIC.iter().any(|(tag, _)| *tag == name.as_str()) {
        return Ok(set_value(props(&name)));
    }
    Ok(Value::Null)
}

/// Port of `elementSchema` (`packages/design-jsx/src/elements.ts:299`).
pub fn element_schema(runtime_type: String) -> Result<Value, String> {
    Ok(schema::element_schema(&runtime_type).unwrap_or_else(js::undefined))
}

/// Port of `elementOwnLayer` (`packages/design-jsx/src/elements.ts:304`).
pub fn element_own_layer(runtime_type: String) -> Result<Value, String> {
    let Some(own) = schema::element_own_layer(&runtime_type) else {
        return Ok(js::undefined());
    };
    let mut o = serde_json::Map::new();
    o.insert("layer".to_owned(), own.layer);
    o.insert(
        "render".to_owned(),
        serde_json::json!({ "$function": own.render }),
    );
    if let Some(target) = own.binding_target {
        o.insert(
            "bindingTarget".to_owned(),
            serde_json::json!({ "$function": target }),
        );
    }
    Ok(Value::Object(o))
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

    fn set_names(value: &Value) -> Vec<&str> {
        value["$set"]
            .as_array()
            .map(|items| items.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }

    #[test]
    fn props_of_a_span_start_with_key() {
        let props = element_props("text-span".into()).unwrap_or_default();
        let names = set_names(&props);
        assert_eq!(names.first().copied(), Some("key"));
        assert!(names.contains(&"href"));
    }

    #[test]
    fn svg_adds_its_own_props() {
        let svg = element_props("svg".into()).unwrap_or_default();
        let frame = element_props("frame".into()).unwrap_or_default();
        let props = set_names(&svg);
        assert_eq!(props[props.len() - 2..], ["viewBox", "body"]);
        assert_eq!(
            props,
            set_names(&frame)
                .into_iter()
                .chain(["viewBox", "body"])
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn schema_elements_take_their_entries() {
        let sticky = element_props("sticky".into()).unwrap_or_default();
        let props = set_names(&sticky);
        assert_eq!(props.first().copied(), Some("color"));
        assert_eq!(props.last().copied(), Some("position"));
        assert!(props.contains(&"authorVisible"));
        assert!(props.contains(&"scale"));
    }

    #[test]
    fn props_by_name_answers_null_where_the_editor_cannot_check() {
        assert_eq!(element_props_by_name("Instance".into()), Ok(Value::Null));
        assert_eq!(element_props_by_name("Nope".into()), Ok(Value::Null));
        assert!(
            element_props_by_name("Switch.Root".into())
                .is_ok_and(|props| !set_names(&props).is_empty())
        );
        assert!(
            element_props_by_name("div".into()).is_ok_and(|props| !set_names(&props).is_empty())
        );
    }

    #[test]
    fn schema_is_undefined_for_a_plain_element() {
        assert_eq!(element_schema("frame".into()), Ok(js::undefined()));
        let sticky = element_schema("sticky".into()).unwrap_or_default();
        assert_eq!(sticky["kind"], Value::from("schema"));
        assert_eq!(sticky["type"], Value::from("object"));
        assert_eq!(sticky["entries"]["color"]["type"], Value::from("optional"));
    }

    #[test]
    fn own_layer_names_its_renderer() {
        let connector = element_own_layer("connector".into()).unwrap_or_default();
        assert_eq!(
            connector["render"],
            serde_json::json!({ "$function": "renderConnectorNode" })
        );
        assert_eq!(
            connector["bindingTarget"],
            serde_json::json!({ "$function": "connectorBindingTarget" })
        );
        assert_eq!(element_own_layer("frame".into()), Ok(js::undefined()));
    }
}
