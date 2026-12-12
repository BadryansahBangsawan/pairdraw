//! `packages/design-jsx/src/schema.ts` as Valibot describes it: the props schema an element reads
//! its props by, in the wire form `elementSchema` and `elementOwnLayer` return. The three element
//! schemas and their layer schemas are static, so they are built here from the same constructors
//! `schema.ts` calls; `describe` writes the nodes those constructors make, in their key order.

#![forbid(unsafe_code)]

use serde_json::{Map, Value, json};

use crate::js;

/// A Valibot schema node, as `schema.ts` builds it.
pub enum Schema {
    Object(Vec<(&'static str, Schema)>),
    Optional(Box<Schema>),
    String {
        pipe: Vec<Action>,
    },
    Number {
        pipe: Vec<Action>,
    },
    Boolean,
    Unknown,
    Picklist(Vec<&'static str>),
    Custom {
        check: &'static str,
        message: Option<&'static str>,
    },
    Array {
        item: Box<Schema>,
        message: Option<&'static str>,
    },
    Union {
        options: Vec<Schema>,
        message: Option<&'static str>,
    },
}

/// A pipe action of `v.pipe`: a validation or a transformation.
pub enum Action {
    GtValue(i64),
    MinValue(i64),
    RawTransform,
}

fn object(entries: Vec<(&'static str, Schema)>) -> Schema {
    Schema::Object(entries)
}

fn optional(wrapped: Schema) -> Schema {
    Schema::Optional(Box::new(wrapped))
}

fn string() -> Schema {
    Schema::String { pipe: Vec::new() }
}

fn number() -> Schema {
    Schema::Number { pipe: Vec::new() }
}

fn boolean() -> Schema {
    Schema::Boolean
}

fn unknown() -> Schema {
    Schema::Unknown
}

fn pipe(base: Schema, actions: Vec<Action>) -> Schema {
    match base {
        Schema::String { .. } => Schema::String { pipe: actions },
        Schema::Number { .. } => Schema::Number { pipe: actions },
        other => other,
    }
}

fn custom(check: &'static str) -> Schema {
    Schema::Custom {
        check,
        message: None,
    }
}

fn custom_with(check: &'static str, message: &'static str) -> Schema {
    Schema::Custom {
        check,
        message: Some(message),
    }
}

fn array(item: Schema) -> Schema {
    Schema::Array {
        item: Box::new(item),
        message: None,
    }
}

fn union(options: Vec<Schema>, message: &'static str) -> Schema {
    Schema::Union {
        options,
        message: Some(message),
    }
}

fn function(name: &str) -> Value {
    json!({ "$function": name })
}

/// Valibot names a node's `type` after its constructor in snake case (`gtValue` → `gt_value`).
fn snake_case(name: &str) -> String {
    let mut spelled = String::new();
    for character in name.chars() {
        if character.is_ascii_uppercase() {
            spelled.push('_');
            spelled.push(character.to_ascii_lowercase());
        } else {
            spelled.push(character);
        }
    }
    spelled
}

fn standard() -> Value {
    json!({
        "version": 1,
        "vendor": "valibot",
        "validate": function("validate")
    })
}

fn message_value(message: Option<&str>) -> Value {
    message.map_or_else(js::undefined, |text| Value::String(text.to_owned()))
}

impl Schema {
    /// The `expects` text Valibot computes for the node.
    fn expects(&self) -> String {
        match self {
            Schema::Object(_) => "Object".to_owned(),
            Schema::Optional(wrapped) => format!("({} | undefined)", wrapped.expects()),
            Schema::String { .. } => "string".to_owned(),
            Schema::Number { .. } => "number".to_owned(),
            Schema::Boolean => "boolean".to_owned(),
            Schema::Unknown => "unknown".to_owned(),
            Schema::Picklist(options) => options
                .iter()
                .map(|option| Value::String((*option).to_owned()).to_string())
                .collect::<Vec<_>>()
                .join(" | "),
            Schema::Custom { .. } => "unknown".to_owned(),
            Schema::Array { .. } => "Array".to_owned(),
            Schema::Union { options, .. } => format!(
                "({})",
                options
                    .iter()
                    .map(Schema::expects)
                    .collect::<Vec<_>>()
                    .join(" | ")
            ),
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            Schema::Object(_) => "object",
            Schema::Optional(_) => "optional",
            Schema::String { .. } => "string",
            Schema::Number { .. } => "number",
            Schema::Boolean => "boolean",
            Schema::Unknown => "unknown",
            Schema::Picklist(_) => "picklist",
            Schema::Custom { .. } => "custom",
            Schema::Array { .. } => "array",
            Schema::Union { .. } => "union",
        }
    }

    /// The constructor a node's `reference` holds: Valibot's own function name.
    fn constructor(&self) -> &'static str {
        match self {
            Schema::Object(_) => "object",
            Schema::Optional(_) => "optional",
            Schema::String { .. } => "string",
            Schema::Number { .. } => "number",
            Schema::Boolean => "boolean",
            Schema::Unknown => "unknown",
            Schema::Picklist(_) => "picklist",
            Schema::Custom { .. } => "custom",
            Schema::Array { .. } => "array",
            Schema::Union { .. } => "union",
        }
    }

    /// The keys of an object schema's entries, in their order.
    pub fn entry_keys(&self) -> Option<Vec<&'static str>> {
        match self {
            Schema::Object(entries) => Some(entries.iter().map(|(key, _)| *key).collect()),
            _ => None,
        }
    }

    /// The schema node as the wire form carries it.
    pub fn describe(&self) -> Value {
        let mut o = Map::new();
        o.insert("kind".to_owned(), json!("schema"));
        o.insert("type".to_owned(), json!(self.type_name()));
        o.insert("reference".to_owned(), function(self.constructor()));
        o.insert("expects".to_owned(), json!(self.expects()));
        o.insert("async".to_owned(), json!(false));
        let mut pipe: Option<&[Action]> = None;
        match self {
            Schema::Object(entries) => {
                let mut described = Map::new();
                for (key, entry) in entries {
                    described.insert((*key).to_owned(), entry.describe());
                }
                o.insert("entries".to_owned(), Value::Object(described));
                o.insert("message".to_owned(), js::undefined());
            }
            Schema::Optional(wrapped) => {
                o.insert("wrapped".to_owned(), wrapped.describe());
                o.insert("default".to_owned(), js::undefined());
            }
            Schema::String { pipe: actions } | Schema::Number { pipe: actions } => {
                o.insert("message".to_owned(), js::undefined());
                pipe = Some(actions);
            }
            Schema::Boolean => {
                o.insert("message".to_owned(), js::undefined());
            }
            Schema::Unknown => {}
            Schema::Picklist(options) => {
                o.insert("options".to_owned(), json!(options));
                o.insert("message".to_owned(), js::undefined());
            }
            Schema::Custom { check, message } => {
                o.insert("check".to_owned(), function(check));
                o.insert("message".to_owned(), message_value(*message));
            }
            Schema::Array { item, message } => {
                o.insert("item".to_owned(), item.describe());
                o.insert("message".to_owned(), message_value(*message));
            }
            Schema::Union { options, message } => {
                o.insert(
                    "options".to_owned(),
                    Value::Array(options.iter().map(Schema::describe).collect()),
                );
                o.insert("message".to_owned(), message_value(*message));
            }
        }
        o.insert("~run".to_owned(), function("~run"));
        o.insert("~standard".to_owned(), standard());
        if let Some(actions) = pipe
            && !actions.is_empty()
        {
            // Valibot's `pipe` holds the schema itself first, then each action.
            let base = match self {
                Schema::String { .. } => Some(string()),
                Schema::Number { .. } => Some(number()),
                _ => None,
            };
            let mut items: Vec<Value> = base.as_ref().map(Schema::describe).into_iter().collect();
            items.extend(actions.iter().map(Action::describe));
            o.insert("pipe".to_owned(), Value::Array(items));
        }
        Value::Object(o)
    }
}

fn validation(constructor: &str, comparison: &str, requirement: i64) -> Value {
    let mut o = Map::new();
    // recorded-literal: Valibot's action kind; the original gets it from the library.
    o.insert("kind".to_owned(), json!("validation"));
    o.insert("type".to_owned(), json!(snake_case(constructor)));
    o.insert("reference".to_owned(), function(constructor));
    o.insert("async".to_owned(), json!(false));
    o.insert(
        "expects".to_owned(),
        json!(format!("{comparison}{requirement}")),
    );
    o.insert("requirement".to_owned(), json!(requirement));
    o.insert("message".to_owned(), js::undefined());
    o.insert("~run".to_owned(), function("~run"));
    Value::Object(o)
}

impl Action {
    fn describe(&self) -> Value {
        match self {
            Action::GtValue(requirement) => validation("gtValue", ">", *requirement),
            Action::MinValue(requirement) => validation("minValue", ">=", *requirement),
            Action::RawTransform => {
                let mut o = Map::new();
                // recorded-literal: Valibot's action kind; the original gets it from the library.
                o.insert("kind".to_owned(), json!("transformation"));
                o.insert("type".to_owned(), json!(snake_case("rawTransform")));
                o.insert("reference".to_owned(), function("rawTransform"));
                o.insert("async".to_owned(), json!(false));
                o.insert("~run".to_owned(), function("~run"));
                Value::Object(o)
            }
        }
    }
}

/// `enumProp(values)`: a string read by an enum's own parser.
fn enum_prop() -> Schema {
    pipe(string(), vec![Action::RawTransform])
}

/// `colorPropSchema`: a colour string or an already-parsed colour.
fn color_prop() -> Schema {
    union(
        vec![
            pipe(string(), vec![Action::RawTransform]),
            custom("isColor"),
        ],
        "expected a colour",
    )
}

/// `sizeSchema`: a number above zero.
fn size_schema() -> Schema {
    pipe(number(), vec![Action::GtValue(0)])
}

fn dash_schema() -> Schema {
    array(number())
}

fn fill_schema() -> Schema {
    custom_with("isFillValue", "expected a colour or a paint")
}

fn stroke_value_schema() -> Schema {
    custom_with("isStrokeValue", "expected a stroke")
}

/// `connectorEndSchema`: a layer name, a `ref()`, or a point.
fn connector_end_schema() -> Schema {
    union(
        vec![
            string(),
            custom("isLayerRef"),
            object(vec![("x", number()), ("y", number())]),
        ],
        "expected a layer name, a ref(), or { x, y }",
    )
}

/// `ownLayerPropsSchema`.
pub fn own_layer_props() -> Schema {
    object(vec![
        ("name", optional(string())),
        ("key", optional(unknown())),
        ("visible", optional(boolean())),
        ("opacity", optional(number())),
    ])
}

fn placed_entries() -> Vec<(&'static str, Schema)> {
    vec![
        ("name", optional(string())),
        ("key", optional(unknown())),
        ("visible", optional(boolean())),
        ("opacity", optional(number())),
        ("x", optional(number())),
        ("y", optional(number())),
        ("position", optional(Schema::Picklist(vec!["absolute"]))),
    ]
}

/// `placedOwnLayerPropsSchema`.
pub fn placed_own_layer_props() -> Schema {
    object(placed_entries())
}

/// `shapeLayerPropsSchema`.
pub fn shape_layer_props() -> Schema {
    let mut entries = placed_entries();
    entries.extend([
        ("w", optional(size_schema())),
        ("h", optional(size_schema())),
        ("rotate", optional(number())),
        (
            "rounded",
            optional(pipe(number(), vec![Action::MinValue(0)])),
        ),
        ("bg", optional(fill_schema())),
        ("fills", optional(array(fill_schema()))),
        ("stroke", optional(color_prop())),
        ("strokeWidth", optional(size_schema())),
        ("strokeAlign", optional(enum_prop())),
        ("strokeDash", optional(dash_schema())),
        ("strokes", optional(array(stroke_value_schema()))),
        ("strokeCap", optional(enum_prop())),
        ("strokeJoin", optional(enum_prop())),
        ("dashPattern", optional(dash_schema())),
    ]);
    object(entries)
}

/// `stickyPropsSchema`.
pub fn sticky_props() -> Schema {
    let mut entries = vec![
        ("color", optional(enum_prop())),
        ("author", optional(string())),
        ("authorVisible", optional(boolean())),
        ("wide", optional(boolean())),
        ("textSize", optional(enum_prop())),
        ("typeface", optional(enum_prop())),
        ("scale", optional(size_schema())),
    ];
    entries.extend(placed_entries());
    object(entries)
}

/// `shapePropsSchema`.
pub fn shape_props() -> Schema {
    let mut entries = vec![
        ("kind", optional(enum_prop())),
        ("truncate", optional(boolean())),
        ("textSize", optional(enum_prop())),
        ("typeface", optional(enum_prop())),
    ];
    if let Schema::Object(rest) = shape_layer_props() {
        entries.extend(rest);
    }
    object(entries)
}

/// `connectorPropsSchema`.
pub fn connector_props() -> Schema {
    let entries = vec![
        ("from", optional(connector_end_schema())),
        ("to", optional(connector_end_schema())),
        ("fromSide", optional(enum_prop())),
        ("toSide", optional(enum_prop())),
        ("line", optional(enum_prop())),
        ("startCap", optional(enum_prop())),
        ("endCap", optional(enum_prop())),
        ("name", optional(string())),
        ("key", optional(unknown())),
        ("visible", optional(boolean())),
        ("opacity", optional(number())),
        ("stroke", optional(color_prop())),
        ("strokeWidth", optional(size_schema())),
        ("dashPattern", optional(dash_schema())),
    ];
    object(entries)
}

/// The props schema an element reads its props by, if it has one.
pub fn element_schema(runtime_type: &str) -> Option<Value> {
    let schema = match runtime_type {
        "sticky" => sticky_props(),
        "shape" => shape_props(),
        "connector" => connector_props(),
        _ => return None,
    };
    Some(schema.describe())
}

/// How an element draws its own layer: the layer schema, and the renderer's and binding target's
/// names, as the wire form carries a function.
pub struct OwnLayer {
    pub layer: Value,
    pub render: &'static str,
    pub binding_target: Option<&'static str>,
}

/// `elementOwnLayer`: the layer schema and renderer of an element that draws its own layer.
pub fn element_own_layer(runtime_type: &str) -> Option<OwnLayer> {
    match runtime_type {
        "sticky" => Some(OwnLayer {
            layer: placed_own_layer_props().describe(),
            render: "renderStickyNode",
            binding_target: None,
        }),
        "shape" => Some(OwnLayer {
            layer: shape_layer_props().describe(),
            render: "renderShapeNode",
            binding_target: None,
        }),
        "connector" => Some(OwnLayer {
            layer: own_layer_props().describe(),
            render: "renderConnectorNode",
            binding_target: Some("connectorBindingTarget"),
        }),
        _ => None,
    }
}

/// The entry keys of an element's props schema, if it has one.
pub fn schema_entry_keys(runtime_type: &str) -> Option<Vec<&'static str>> {
    match runtime_type {
        "sticky" => sticky_props().entry_keys(),
        "shape" => shape_props().entry_keys(),
        "connector" => connector_props().entry_keys(),
        _ => None,
    }
}
