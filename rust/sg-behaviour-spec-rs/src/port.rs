//! The Rust port of `behaviours-spec.ts`: the behaviour spec of
//! `packages/scene-graph/src/behaviours/{kinds,model,spec,schema}.ts` on a fresh
//! `scene_graph::scene::Graph`.
//!
//! The script is `{op, kind?, spec?, owner?, behaviour?, options?, explicit?, propertyId?,
//! values?, settings?}`; validation mirrors the TS Valibot schema, so a malformed script is
//! `{"error":"invalid script"}` on both sides. Results are canonical JSON (object keys sorted),
//! returned as a string under `ok`, and errors are the thrown `.message`.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use js_json::Json;
use js_value::JsValue;
use scene_graph::scene::behaviours::{
    behaviour_contract, empty_behaviour, guess_interaction_states, guess_on_off, is_number_range,
};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::{
    ComponentPropertyDefinition, ComponentPropertyReference, ComponentPropertyReferenceField,
    ComponentPropertyType, Field, JsString, NodeField, NodePatch, Slot, decode_node_patch,
};

struct Property {
    id: String,
    name: String,
    type_: String,
    default_value: String,
    variant_options: Option<Vec<String>>,
}

struct Child {
    type_: String,
    name: Option<String>,
    text: Option<String>,
    slot_property_id: Option<String>,
    children: Vec<Child>,
}

struct Variant {
    name: String,
    properties: Vec<Property>,
    children: Vec<Child>,
}

struct Owner {
    type_: String,
    properties: Vec<Property>,
    variants: Vec<Variant>,
}

struct Script {
    op: String,
    kind: Option<String>,
    spec: Option<Json>,
    owner: Option<Owner>,
    behaviour: Option<Json>,
    options: Vec<String>,
    explicit: (Option<String>, Option<String>),
    property_id: String,
    values: Vec<String>,
    settings: (f64, f64, f64),
}

fn entries_of(value: &Json) -> Option<&Vec<(Vec<u16>, Json)>> {
    match value {
        Json::Obj(entries) => Some(entries),
        _ => None,
    }
}

fn field<'j>(entries: &'j [(Vec<u16>, Json)], key: &str) -> Option<&'j Json> {
    entries
        .iter()
        .find(|(name, _)| String::from_utf16(name).is_ok_and(|name| name == key))
        .map(|(_, value)| value)
}

fn string_of(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(units)) => String::from_utf16(units).ok(),
        _ => None,
    }
}

fn optional_string(entries: &[(Vec<u16>, Json)], key: &str) -> Result<Option<String>, String> {
    match field(entries, key) {
        None => Ok(None),
        Some(value) => string_of(Some(value))
            .map(Some)
            .ok_or_else(|| "invalid script".to_owned()),
    }
}

fn optional_number(entries: &[(Vec<u16>, Json)], key: &str) -> Result<Option<f64>, String> {
    match field(entries, key) {
        None => Ok(None),
        Some(Json::Num(number)) => Ok(Some(*number)),
        Some(_) => Err("invalid script".to_owned()),
    }
}

fn string_list(entries: &[(Vec<u16>, Json)], key: &str) -> Result<Vec<String>, String> {
    match field(entries, key) {
        None => Ok(Vec::new()),
        Some(Json::Arr(items)) => items
            .iter()
            .map(|item| string_of(Some(item)).ok_or_else(|| "invalid script".to_owned()))
            .collect(),
        Some(_) => Err("invalid script".to_owned()),
    }
}

fn property_of(value: &Json) -> Result<Property, String> {
    let entries = entries_of(value).ok_or("invalid script")?;
    let id = string_of(field(entries, "id")).ok_or("invalid script")?;
    let name = string_of(field(entries, "name")).ok_or("invalid script")?;
    let type_ = string_of(field(entries, "type")).ok_or("invalid script")?;
    if !["BOOLEAN", "INSTANCE_SWAP", "SLOT", "TEXT", "VARIANT"].contains(&type_.as_str()) {
        return Err("invalid script".to_owned());
    }
    let default_value = optional_string(entries, "defaultValue")?.unwrap_or_default();
    let variant_options = match field(entries, "variantOptions") {
        None => None,
        Some(_) => Some(string_list(entries, "variantOptions")?),
    };
    Ok(Property {
        id,
        name,
        type_,
        default_value,
        variant_options,
    })
}

fn child_of(value: &Json) -> Result<Child, String> {
    let entries = entries_of(value).ok_or("invalid script")?;
    let type_ = string_of(field(entries, "type")).ok_or("invalid script")?;
    if type_ != "FRAME" && type_ != "TEXT" {
        return Err("invalid script".to_owned());
    }
    let children = match field(entries, "children") {
        None => Vec::new(),
        Some(Json::Arr(items)) => {
            let mut children = Vec::with_capacity(items.len());
            for item in items {
                children.push(child_of(item)?);
            }
            children
        }
        Some(_) => return Err("invalid script".to_owned()),
    };
    Ok(Child {
        type_,
        name: optional_string(entries, "name")?,
        text: optional_string(entries, "text")?,
        slot_property_id: optional_string(entries, "slotPropertyId")?,
        children,
    })
}

fn variant_of(value: &Json) -> Result<Variant, String> {
    let entries = entries_of(value).ok_or("invalid script")?;
    let name = string_of(field(entries, "name")).ok_or("invalid script")?;
    let mut properties = Vec::new();
    if let Some(Json::Arr(items)) = field(entries, "properties") {
        for item in items {
            properties.push(property_of(item)?);
        }
    } else if field(entries, "properties").is_some() {
        return Err("invalid script".to_owned());
    }
    let mut children = Vec::new();
    if let Some(Json::Arr(items)) = field(entries, "children") {
        for item in items {
            children.push(child_of(item)?);
        }
    } else if field(entries, "children").is_some() {
        return Err("invalid script".to_owned());
    }
    Ok(Variant {
        name,
        properties,
        children,
    })
}

fn owner_of(value: &Json) -> Result<Owner, String> {
    let entries = entries_of(value).ok_or("invalid script")?;
    let type_ = string_of(field(entries, "type")).ok_or("invalid script")?;
    if type_ != "COMPONENT" && type_ != "COMPONENT_SET" {
        return Err("invalid script".to_owned());
    }
    let mut properties = Vec::new();
    if let Some(Json::Arr(items)) = field(entries, "properties") {
        for item in items {
            properties.push(property_of(item)?);
        }
    } else if field(entries, "properties").is_some() {
        return Err("invalid script".to_owned());
    }
    let mut variants = Vec::new();
    if let Some(Json::Arr(items)) = field(entries, "variants") {
        for item in items {
            variants.push(variant_of(item)?);
        }
    } else if field(entries, "variants").is_some() {
        return Err("invalid script".to_owned());
    }
    Ok(Owner {
        type_,
        properties,
        variants,
    })
}

fn script_of(script: &str) -> Result<Script, String> {
    let units: Vec<u16> = script.encode_utf16().collect();
    let parsed = js_json::parse(&units);
    let Some(Json::Obj(entries)) = &parsed else {
        return Err("invalid script".to_owned());
    };
    let op = string_of(field(entries, "op")).ok_or("invalid script")?;
    if ![
        "fromSpec",
        "empty",
        "contract",
        "guessOnOff",
        "guessStates",
        "isNumberRange",
        "validate",
        "toSpec",
    ]
    .contains(&op.as_str())
    {
        return Err("invalid script".to_owned());
    }
    let kind = optional_string(entries, "kind")?;
    let spec = field(entries, "spec").cloned();
    let behaviour = field(entries, "behaviour").cloned();
    let owner = match field(entries, "owner") {
        None => None,
        Some(value) => Some(owner_of(value)?),
    };
    let options = string_list(entries, "options")?;
    let explicit = match field(entries, "explicit") {
        None => (None, None),
        Some(Json::Obj(explicit)) => (
            optional_string(explicit, "on")?,
            optional_string(explicit, "off")?,
        ),
        Some(_) => return Err("invalid script".to_owned()),
    };
    let property_id = optional_string(entries, "propertyId")?.unwrap_or_default();
    let values = string_list(entries, "values")?;
    let settings = match field(entries, "settings") {
        None => (0.0, 100.0, 1.0),
        Some(Json::Obj(settings)) => (
            optional_number(settings, "min")?.unwrap_or(0.0),
            optional_number(settings, "max")?.unwrap_or(100.0),
            optional_number(settings, "step")?.unwrap_or(1.0),
        ),
        Some(_) => return Err("invalid script".to_owned()),
    };
    Ok(Script {
        op,
        kind,
        spec,
        owner,
        behaviour,
        options,
        explicit,
        property_id,
        values,
        settings,
    })
}

fn fresh_graph() -> Result<Graph, String> {
    let mut counter = 0u64;
    let ids: IdGen = Rc::new(RefCell::new(move |_: &Graph| {
        counter += 1;
        format!("0:{counter}")
    }));
    Graph::new(ids)
}

fn patch_of(value: &JsValue) -> Result<NodePatch, String> {
    let text = String::from_utf16_lossy(&js_json::stringify(&js_value::to_json(value)));
    decode_node_patch(&text)
}

fn property_definition(property: &Property) -> Result<ComponentPropertyDefinition, String> {
    let type_ =
        ComponentPropertyType::from_units(&property.type_.encode_utf16().collect::<Vec<u16>>())
            .ok_or_else(|| "invalid script".to_owned())?;
    Ok(ComponentPropertyDefinition {
        default_value: JsString(property.default_value.encode_utf16().collect()),
        description: Field::Absent,
        id: JsString(property.id.encode_utf16().collect()),
        name: JsString(property.name.encode_utf16().collect()),
        preferred_values: Field::Absent,
        slot_settings: Field::Absent,
        type_,
        variant_options: property
            .variant_options
            .as_ref()
            .map_or(Field::Absent, |options| {
                Field::Value(
                    options
                        .iter()
                        .map(|option| JsString(option.encode_utf16().collect()))
                        .collect(),
                )
            }),
    })
}

fn set_definitions(
    graph: &mut Graph,
    id: &JsString,
    properties: &[Property],
) -> Result<(), String> {
    if properties.is_empty() {
        return Ok(());
    }
    let definitions: Vec<ComponentPropertyDefinition> = properties
        .iter()
        .map(property_definition)
        .collect::<Result<Vec<_>, String>>()?;
    graph.update_node(
        id,
        NodePatch(vec![NodeField::Componentpropertydefinitions(Slot::Value(
            definitions,
        ))]),
    )
}

fn create_child(graph: &mut Graph, parent: &JsString, child: &Child) -> Result<(), String> {
    let mut object = js_value::JsObject::new();
    object.insert(
        "name",
        JsValue::String(
            child
                .name
                .clone()
                .unwrap_or_else(|| child.type_.clone())
                .encode_utf16()
                .collect(),
        ),
    );
    let node = graph.create_node(&child.type_, parent, &patch_of(&JsValue::Object(object))?)?;
    if child.type_ == "TEXT" {
        graph.update_node(
            &node,
            NodePatch(vec![NodeField::Text(Slot::Value(JsString(
                child
                    .text
                    .clone()
                    .unwrap_or_default()
                    .encode_utf16()
                    .collect(),
            )))]),
        )?;
    }
    if let Some(property_id) = &child.slot_property_id {
        let reference = ComponentPropertyReference {
            field: ComponentPropertyReferenceField::SlotContent,
            property_id: JsString(property_id.encode_utf16().collect()),
        };
        graph.update_node(
            &node,
            NodePatch(vec![NodeField::Componentpropertyreferences(Slot::Value(
                vec![reference],
            ))]),
        )?;
    }
    for nested in &child.children {
        create_child(graph, &node, nested)?;
    }
    Ok(())
}

fn create_owner(graph: &mut Graph, owner: &Owner) -> Result<JsString, String> {
    let page = graph
        .get_pages(true)
        .first()
        .cloned()
        .ok_or_else(|| "no page in the graph".to_owned())?;
    let mut object = js_value::JsObject::new();
    object.insert("name", JsValue::String("Behavior".encode_utf16().collect()));
    let node = graph.create_node(&owner.type_, &page, &patch_of(&JsValue::Object(object))?)?;
    set_definitions(graph, &node, &owner.properties)?;
    for variant in &owner.variants {
        let mut fields = js_value::JsObject::new();
        fields.insert(
            "name",
            JsValue::String(variant.name.encode_utf16().collect()),
        );
        let created =
            graph.create_node("COMPONENT", &node, &patch_of(&JsValue::Object(fields))?)?;
        set_definitions(graph, &created, &variant.properties)?;
        for child in &variant.children {
            create_child(graph, &created, child)?;
        }
    }
    Ok(node)
}

/// JSON with object keys sorted by UTF-16 code units, as the TS driver's `canonicalJSON`:
/// `JSON.stringify` leaves out object entries whose value is `undefined` and writes an
/// `undefined` array element as `null`. The output is built from the JavaScript value itself, so
/// a real object that looks like a wire marker (such as `{"$undefined":true}`) stays a plain
/// object.
fn canonical(value: &JsValue) -> Json {
    match value {
        JsValue::Undefined | JsValue::Null => Json::Null,
        JsValue::Bool(flag) => Json::Bool(*flag),
        JsValue::Number(n) if n.is_finite() => Json::Num(if *n == 0.0 { 0.0 } else { *n }),
        JsValue::Number(_) => Json::Null,
        JsValue::String(units) => Json::Str(units.clone()),
        JsValue::Array(items) => Json::Arr(
            items
                .iter()
                .map(|item| match item {
                    JsValue::Undefined => Json::Null,
                    other => canonical(other),
                })
                .collect(),
        ),
        JsValue::Object(object) => {
            let mut sorted: Vec<(Vec<u16>, Json)> = object
                .iter()
                .filter(|(_, item)| !matches!(item, JsValue::Undefined))
                .map(|(key, item)| (key.to_vec(), canonical(item)))
                .collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            Json::Obj(sorted)
        }
        // `JSON.stringify` writes a Map or Set as `{}`; the wire-only values (bytes, dates,
        // bigint) cannot arise from a script's plain JSON or from a behaviour value.
        JsValue::Map(_) | JsValue::Set(_) => Json::Obj(Vec::new()),
        JsValue::Bytes(_) | JsValue::Buffer(_) | JsValue::BigInt(_) | JsValue::Date(_) => {
            Json::Null
        }
    }
}

fn canonical_text(value: &JsValue) -> String {
    String::from_utf16_lossy(&js_json::stringify(&canonical(value)))
}

fn ok_text(value: &JsValue) -> Json {
    if matches!(value, JsValue::Undefined) {
        return Json::Obj(Vec::new());
    }
    Json::Obj(vec![(
        "ok".encode_utf16().collect(),
        Json::Str(canonical_text(value).encode_utf16().collect()),
    )])
}

fn error_json(message: &str) -> Json {
    Json::Obj(vec![(
        "error".encode_utf16().collect(),
        Json::Str(message.encode_utf16().collect()),
    )])
}

fn encode(value: &Json) -> String {
    String::from_utf16_lossy(&js_json::stringify(value))
}

fn contract_value(kind: &str) -> JsValue {
    let Some(contract) = behaviour_contract(kind) else {
        return JsValue::Undefined;
    };
    use js_value::JsObject;
    let mut values = Vec::new();
    for value in contract.values {
        let mut object = JsObject::new();
        object.insert("id", JsValue::String(value.id.encode_utf16().collect()));
        object.insert("required", JsValue::Bool(value.required));
        object.insert(
            "type",
            JsValue::String(value.type_.encode_utf16().collect()),
        );
        values.push(JsValue::Object(object));
    }
    let mut parts = Vec::new();
    for part in contract.parts {
        let mut object = JsObject::new();
        object.insert("id", JsValue::String(part.id.encode_utf16().collect()));
        object.insert("required", JsValue::Bool(part.required));
        if part.items {
            object.insert("items", JsValue::Bool(true));
        }
        if !part.children.is_empty() {
            object.insert(
                "children",
                JsValue::String(part.children.encode_utf16().collect()),
            );
        }
        parts.push(JsValue::Object(object));
    }
    let mut out = JsObject::new();
    out.insert("parts", JsValue::Array(parts));
    out.insert("values", JsValue::Array(values));
    JsValue::Object(out)
}

fn from_json(value: &Option<Json>) -> Option<JsValue> {
    value.as_ref().map(plain_json)
}

/// A script value as the driver's `JSON.parse` reads it: every JSON object is a plain object,
/// never a wire marker (`{"$undefined":true}` is a real object in a script).
fn plain_json(json: &Json) -> JsValue {
    match json {
        Json::Null => JsValue::Null,
        Json::Bool(flag) => JsValue::Bool(*flag),
        Json::Num(n) => JsValue::Number(*n),
        Json::Str(units) => JsValue::String(units.clone()),
        Json::Arr(items) => JsValue::Array(items.iter().map(plain_json).collect()),
        Json::Obj(entries) => {
            let mut object = js_value::JsObject::new();
            for (key, item) in entries {
                object.insert(key.as_slice(), plain_json(item));
            }
            JsValue::Object(object)
        }
    }
}

/// Port of `runBehaviourScript` (`behaviours-spec.ts`).
pub fn run_behaviour_script(script: String) -> Result<String, String> {
    let parsed = match script_of(&script) {
        Ok(parsed) => parsed,
        Err(error) => return Ok(encode(&error_json(&error))),
    };
    let mut graph = match fresh_graph() {
        Ok(graph) => graph,
        Err(error) => return Ok(encode(&error_json(&error))),
    };
    let reply = match parsed.op.as_str() {
        "contract" => match parsed.kind.as_deref().and_then(behaviour_contract) {
            Some(_) => ok_text(&contract_value(parsed.kind.as_deref().unwrap_or_default())),
            None => Json::Obj(Vec::new()),
        },
        "empty" => match parsed.kind.as_deref() {
            Some(kind) if behaviour_contract(kind).is_some() => ok_text(&empty_behaviour(kind)),
            _ => error_json("Cannot read properties of undefined (reading 'values')"),
        },
        "guessOnOff" => {
            let options: Vec<String> = parsed.options.clone();
            let (on, off) = guess_on_off(
                &options,
                parsed.explicit.0.as_deref(),
                parsed.explicit.1.as_deref(),
            );
            let mut object = js_value::JsObject::new();
            if let Some(on) = on {
                object.insert("on", JsValue::String(on.encode_utf16().collect()));
            }
            if let Some(off) = off {
                object.insert("off", JsValue::String(off.encode_utf16().collect()));
            }
            ok_text(&JsValue::Object(object))
        }
        "guessStates" => {
            let value = guess_interaction_states(&parsed.property_id, &parsed.values);
            ok_text(&value)
        }
        "isNumberRange" => {
            let (min, max, step) = parsed.settings;
            Json::Obj(vec![(
                "ok".encode_utf16().collect(),
                Json::Bool(is_number_range(min, max, step)),
            )])
        }
        "validate" => {
            let Some(owner) = &parsed.owner else {
                return Ok(encode(&error_json("invalid script")));
            };
            let owner_id = match create_owner(&mut graph, owner) {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let Some(owner_node) = graph.node(&owner_id).cloned() else {
                return Ok(encode(&error_json("invalid script")));
            };
            let Some(behaviour) = from_json(&parsed.behaviour) else {
                return Ok(encode(&error_json(
                    "Cannot read properties of undefined (reading 'kind')",
                )));
            };
            match graph.validate_choice_values(&owner_node, &behaviour) {
                Ok(()) => Json::Obj(vec![("ok".encode_utf16().collect(), Json::Null)]),
                Err(error) => error_json(&error),
            }
        }
        "fromSpec" => {
            let Some(owner) = &parsed.owner else {
                return Ok(encode(&error_json("invalid script")));
            };
            let owner_id = match create_owner(&mut graph, owner) {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let Some(owner_node) = graph.node(&owner_id).cloned() else {
                return Ok(encode(&error_json("invalid script")));
            };
            let Some(spec) = from_json(&parsed.spec) else {
                return Ok(encode(&error_json(
                    "Cannot read properties of undefined (reading 'kind')",
                )));
            };
            match graph.behaviour_from_spec(&owner_node, &spec) {
                Ok(behaviour) => ok_text(&behaviour),
                Err(error) => error_json(&error),
            }
        }
        "toSpec" => {
            let Some(owner) = &parsed.owner else {
                return Ok(encode(&error_json("invalid script")));
            };
            let owner_id = match create_owner(&mut graph, owner) {
                Ok(id) => id,
                Err(error) => return Ok(encode(&error_json(&error))),
            };
            let Some(owner_node) = graph.node(&owner_id).cloned() else {
                return Ok(encode(&error_json("invalid script")));
            };
            let Some(behaviour) = from_json(&parsed.behaviour) else {
                return Ok(encode(&error_json(
                    "Cannot read properties of undefined (reading 'booleans')",
                )));
            };
            match graph.behaviour_to_spec(&owner_node, &behaviour) {
                Ok(spec) => ok_text(&spec),
                Err(error) => error_json(&error),
            }
        }
        _ => error_json("invalid script"),
    };
    Ok(encode(&reply))
}
