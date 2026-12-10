//! `penFileSchema` (`packages/pen/src/schema.ts`): the `.pen` document as pen.dev writes it,
//! checked with the shared Valibot port. Enumerated values stay strings, numbers must be finite,
//! and the document-level extensions other Pencil clients ignore read as nothing when unreadable.

use std::cell::OnceCell;

use js_value::{JsObject, JsValue};
use scene_graph::scene::{design_memory, statuses, token_sources};
use valibot::{self as v, Item, Schema};

fn finite_number() -> Schema {
    v::pipe(v::number(), [Item::from(v::finite())])
}

fn num() -> Schema {
    v::union([finite_number(), v::string()])
}

fn boolean_or_var() -> Schema {
    v::union([v::boolean(), v::string()])
}

fn opt(schema: Schema) -> Schema {
    v::optional(schema)
}

fn sides() -> Schema {
    v::loose_object([
        ("top", opt(num())),
        ("right", opt(num())),
        ("bottom", opt(num())),
        ("left", opt(num())),
    ])
}

fn paint_with(kind: &'static str, mut extra: Vec<(&'static str, Schema)>) -> Schema {
    let mut entries = vec![
        ("type", v::literal(JsValue::string(kind))),
        ("enabled", opt(boolean_or_var())),
        ("blendMode", opt(v::string())),
    ];
    entries.append(&mut extra);
    v::loose_object(entries)
}

/// `meshPaintSchema` (schema.ts:91).
pub fn mesh_paint() -> Schema {
    paint_with(
        "mesh_gradient",
        vec![
            ("opacity", opt(num())),
            ("columns", opt(num())),
            ("rows", opt(num())),
            ("colors", opt(v::array(v::unknown()))),
            ("points", opt(v::array(v::unknown()))),
        ],
    )
}

fn paint() -> Schema {
    let color = paint_with("color", vec![("color", v::string())]);
    let gradient = paint_with(
        "gradient",
        vec![
            ("gradientType", opt(v::string())),
            ("opacity", opt(num())),
            (
                "center",
                opt(v::loose_object([
                    ("x", opt(finite_number())),
                    ("y", opt(finite_number())),
                ])),
            ),
            (
                "size",
                opt(v::loose_object([
                    ("width", opt(num())),
                    ("height", opt(num())),
                ])),
            ),
            ("rotation", opt(num())),
            (
                "colors",
                opt(v::array(v::loose_object([
                    ("color", v::string()),
                    ("position", num()),
                ]))),
            ),
        ],
    );
    let image = paint_with(
        "image",
        vec![
            ("opacity", opt(num())),
            ("url", opt(v::string())),
            ("mode", opt(v::string())),
            ("transform", opt(v::tuple((0..6).map(|_| finite_number())))),
        ],
    );
    let mesh = mesh_paint();
    let shader = paint_with(
        "shader",
        vec![("opacity", opt(num())), ("url", opt(v::string()))],
    );
    let other = v::loose_object([
        ("type", v::string()),
        ("enabled", opt(boolean_or_var())),
        ("blendMode", opt(v::string())),
    ]);
    v::union([v::string(), color, gradient, image, mesh, shader, other])
}

fn paints() -> Schema {
    v::union([paint(), v::array(paint())])
}

fn legacy_stroke() -> Schema {
    v::loose_object([
        ("thickness", v::union([num(), sides()])),
        ("fill", opt(v::string())),
        ("align", opt(v::string())),
        ("join", opt(v::string())),
        ("cap", opt(v::string())),
    ])
}

fn effect() -> Schema {
    v::loose_object([
        ("type", v::string()),
        ("enabled", opt(boolean_or_var())),
        ("radius", opt(num())),
        ("shadowType", opt(v::string())),
        ("offset", opt(v::loose_object([("x", num()), ("y", num())]))),
        ("blur", opt(num())),
        ("spread", opt(num())),
        ("color", opt(v::string())),
        ("blendMode", opt(v::string())),
        ("url", opt(v::string())),
    ])
}

/// A schema whose output is `parse(value)` of any input, as a `v.pipe(v.unknown(),
/// v.transform(...))` of the schema module.
fn read_as(parse: fn(&JsValue) -> JsValue) -> Schema {
    v::pipe(
        v::unknown(),
        [Item::from(v::transform(move |value| parse(&value)))],
    )
}

/// `penNodeStatusSchema`: a non-empty string, or undefined.
fn node_status(value: &JsValue) -> JsValue {
    match value {
        JsValue::String(text) if !text.is_empty() => value.clone(),
        _ => JsValue::Undefined,
    }
}

/// `nodeFields` (schema.ts:150), in its order.
fn node_fields() -> Vec<(&'static str, Schema)> {
    let s = v::string;
    vec![
        ("name", opt(s())),
        ("context", opt(s())),
        ("status", opt(read_as(node_status))),
        ("metadata", opt(v::unknown())),
        ("x", opt(finite_number())),
        ("y", opt(finite_number())),
        ("width", opt(num())),
        ("height", opt(num())),
        ("reusable", opt(v::boolean())),
        ("theme", opt(v::record(s(), s()))),
        ("enabled", opt(boolean_or_var())),
        ("opacity", opt(num())),
        ("flipX", opt(boolean_or_var())),
        ("flipY", opt(boolean_or_var())),
        ("layoutPosition", opt(s())),
        ("rotation", opt(num())),
        ("fill", opt(paints())),
        ("stroke", opt(v::union([paints(), legacy_stroke()]))),
        ("strokeWidth", opt(v::union([num(), sides()]))),
        ("strokeLinecap", opt(s())),
        ("strokeLinejoin", opt(s())),
        ("strokeAlignment", opt(s())),
        ("effect", opt(v::union([effect(), v::array(effect())]))),
        ("cornerRadius", opt(v::union([num(), v::array(num())]))),
        ("layout", opt(s())),
        ("gap", opt(num())),
        ("layoutIncludeStroke", opt(v::boolean())),
        (
            "padding",
            opt(v::union([
                num(),
                v::tuple([num(), num(), num(), num()]),
                v::tuple([num(), num()]),
            ])),
        ),
        ("justifyContent", opt(s())),
        ("alignItems", opt(s())),
        ("clip", opt(boolean_or_var())),
        ("placeholder", opt(v::boolean())),
        (
            "slot",
            opt(v::union([v::literal(JsValue::Bool(false)), v::array(s())])),
        ),
        ("innerRadius", opt(num())),
        ("startAngle", opt(num())),
        ("sweepAngle", opt(num())),
        ("polygonCount", opt(num())),
        ("geometry", opt(s())),
        ("fillRule", opt(s())),
        ("viewBox", opt(v::tuple((0..4).map(|_| finite_number())))),
        ("content", opt(s())),
        ("textGrowth", opt(s())),
        ("fontFamily", opt(s())),
        ("fontSize", opt(num())),
        ("fontWeight", opt(num())),
        ("fontStyle", opt(s())),
        ("letterSpacing", opt(num())),
        ("lineHeight", opt(num())),
        ("textAlign", opt(s())),
        ("textAlignVertical", opt(s())),
        ("underline", opt(boolean_or_var())),
        ("strikethrough", opt(boolean_or_var())),
        ("href", opt(v::nullable(s()))),
        ("library", opt(s())),
        ("icon", opt(s())),
        ("weight", opt(num())),
        ("iconFontName", opt(s())),
        ("iconFontFamily", opt(s())),
        ("ref", opt(s())),
        ("model", opt(s())),
        ("scriptUri", opt(s())),
        ("inputs", opt(v::record(s(), v::unknown()))),
        ("url", opt(s())),
        ("deviceId", opt(s())),
        ("zoom", opt(num())),
        ("scrollX", opt(num())),
        ("scrollY", opt(num())),
    ]
}

thread_local! {
    static NODE: OnceCell<Schema> = const { OnceCell::new() };
    static OVERRIDE: OnceCell<Schema> = const { OnceCell::new() };
}

/// `nodeSchema`, built once per thread: the lazy entries refer back to it.
fn node() -> Schema {
    NODE.with(|cell| {
        cell.get_or_init(|| {
            let mut entries = node_fields();
            entries.push(("type", v::string()));
            entries.push(("id", v::string()));
            entries.push(("children", opt(v::array(v::lazy(|_| node())))));
            entries.push((
                "descendants",
                opt(v::record(v::string(), v::lazy(|_| overrides()))),
            ));
            v::loose_object(entries)
        })
        .clone()
    })
}

/// `overrideSchema`: a node's fields with `type` and `id` optional.
fn overrides() -> Schema {
    OVERRIDE.with(|cell| {
        cell.get_or_init(|| {
            let mut entries = node_fields();
            entries.push(("type", opt(v::string())));
            entries.push(("id", opt(v::string())));
            entries.push(("children", opt(v::array(v::lazy(|_| node())))));
            entries.push((
                "descendants",
                opt(v::record(v::string(), v::lazy(|_| overrides()))),
            ));
            v::loose_object(entries)
        })
        .clone()
    })
}

fn variable() -> Schema {
    let scalar = || v::union([v::string(), finite_number(), v::boolean()]);
    v::loose_object([
        ("type", v::string()),
        (
            "value",
            v::union([
                scalar(),
                v::array(v::loose_object([
                    ("value", scalar()),
                    ("theme", opt(v::record(v::string(), v::string()))),
                ])),
            ]),
        ),
        (
            "codeSyntax",
            opt(v::record(
                v::picklist_str(["WEB", "ANDROID", "iOS"]),
                v::string(),
            )),
        ),
    ])
}

/// `penTokenSourcesSchema`: the readable links of a list, and none of any other value.
fn token_sources_of(value: &JsValue) -> JsValue {
    let list = match value {
        JsValue::Array(_) => value.clone(),
        _ => JsValue::Array(Vec::new()),
    };
    token_sources::token_sources_schema(&list).unwrap_or(JsValue::Array(Vec::new()))
}

fn design_memory_of(value: &JsValue) -> JsValue {
    design_memory::design_memory_schema(value).unwrap_or(JsValue::Undefined)
}

fn statuses_of(value: &JsValue) -> JsValue {
    statuses::status_workflow_schema(value).unwrap_or(JsValue::Undefined)
}

fn text_of<'a>(object: &'a JsObject, key: &str) -> Option<&'a JsValue> {
    object
        .get(key)
        .filter(|value| matches!(value, JsValue::String(_)))
}

/// `penEnabledLibrariesSchema`: `enabledLibrariesSchema`'s bindings (each `{libraryId,
/// revisionId, enabled}` that reads, `enabled` true only when it is `true`), or none when the
/// value is no list or no binding reads.
fn enabled_libraries_of(value: &JsValue) -> JsValue {
    let JsValue::Array(items) = value else {
        return JsValue::Undefined;
    };
    let bindings: Vec<JsValue> = items
        .iter()
        .filter_map(|item| {
            let JsValue::Object(object) = item else {
                return None;
            };
            let library = text_of(object, "libraryId")?;
            let revision = text_of(object, "revisionId")?;
            let mut out = JsObject::new();
            out.insert("libraryId", library.clone());
            out.insert("revisionId", revision.clone());
            out.insert(
                "enabled",
                JsValue::Bool(object.get("enabled") == Some(&JsValue::Bool(true))),
            );
            Some(JsValue::Object(out))
        })
        .collect();
    if bindings.is_empty() {
        JsValue::Undefined
    } else {
        JsValue::Array(bindings)
    }
}

/// `penSourceLibraryPublicationSchema`: `sourceLibraryPublicationSchema`'s object (unknown keys
/// dropped), or none.
pub(crate) fn source_library_publication_of(value: &JsValue) -> JsValue {
    let JsValue::Object(object) = value else {
        return JsValue::Undefined;
    };
    let mut out = JsObject::new();
    for key in ["libraryId", "revisionId", "name"] {
        match text_of(object, key) {
            Some(text) => {
                out.insert(key, text.clone());
            }
            None => return JsValue::Undefined,
        }
    }
    match object.get("catalogSource") {
        None => {}
        Some(JsValue::Undefined) => {
            out.insert("catalogSource", JsValue::Undefined);
        }
        Some(text @ JsValue::String(_)) => {
            out.insert("catalogSource", text.clone());
        }
        Some(_) => return JsValue::Undefined,
    }
    JsValue::Object(out)
}

/// `penDocumentSchema` (schema.ts:388).
pub fn document() -> Schema {
    let s = v::string;
    v::loose_object([
        ("version", opt(s())),
        ("name", opt(s())),
        (
            "fonts",
            opt(v::array(v::loose_object([("name", s()), ("url", s())]))),
        ),
        ("themes", opt(v::record(s(), v::array(s())))),
        ("modeConditions", opt(v::record(s(), v::record(s(), s())))),
        ("imports", opt(v::record(s(), s()))),
        ("variables", opt(v::record(s(), variable()))),
        ("tokenSources", opt(read_as(token_sources_of))),
        ("designMemory", opt(read_as(design_memory_of))),
        ("statuses", opt(read_as(statuses_of))),
        ("enabledLibraries", opt(read_as(enabled_libraries_of))),
        (
            "sourceLibraryPublication",
            opt(read_as(source_library_publication_of)),
        ),
        ("children", v::array(node())),
    ])
}
