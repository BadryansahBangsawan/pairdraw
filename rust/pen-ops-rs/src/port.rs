//! The Rust port of `ops.ts`: all remaining `packages/pen/src` exports as named `fn` ops on
//! `rust/shared/sg-script` chained with `sg-instance-ops` and `sg-variable-ops`.

#![forbid(unsafe_code)]

use js_json::Json;
use js_value::JsValue;
use pen::read::js::{entries, get, js_string, key, n, number_at, obj, s, text_at};
use pen::read::{Build, FontFamilyStyle, Placement, load, store};
use scene_graph::scene::Graph;
use scene_graph::types::decode_node_patch;
use sg_script::{Op, Script, read};

const PEN_ID_SESSION: u64 = 2;

fn json_to_js(value: &Json) -> Result<JsValue, String> {
    Ok(match value {
        Json::Null => JsValue::Null,
        Json::Bool(b) => JsValue::Bool(*b),
        Json::Num(x) => JsValue::Number(*x),
        Json::Str(u) => JsValue::String(u.clone()),
        Json::Arr(items) => JsValue::Array(
            items
                .iter()
                .map(json_to_js)
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Json::Obj(entries) => {
            let mut map = js_value::JsObject::new();
            for (k, v) in entries {
                map.insert(k.as_slice(), json_to_js(v)?);
            }
            JsValue::Object(map)
        }
    })
}

fn optional_record(op: Op<'_>, name: &str) -> Result<JsValue, String> {
    match read::field(op, name) {
        None => Ok(obj(vec![])),
        Some(v @ Json::Obj(_)) => json_to_js(v),
        Some(_) => Err(read::invalid(format!("\"{name}\" must be an object"))),
    }
}

/// A `PenNode` and the layer tree it holds, checked against the reader's types: a null `type`,
/// `name` or `id` makes a node the scene graph's string fields do not carry.
fn check_pen_tree(pen: &JsValue, label: &str) -> Result<(), String> {
    for key in ["type", "name", "id"] {
        if let Some(value) = get(pen, key)
            && !matches!(value, JsValue::String(_))
        {
            return Err(read::invalid(format!("\"{label}.{key}\" must be a string")));
        }
    }
    for key in ["width", "height"] {
        if let Some(value) = get(pen, key)
            && !matches!(value, JsValue::String(_) | JsValue::Number(_))
        {
            return Err(read::invalid(format!(
                "\"{label}.{key}\" must be a string or number"
            )));
        }
    }
    if matches!(get(pen, "stroke"), Some(JsValue::Null)) {
        return Err(read::invalid(format!(
            "\"{label}.stroke\" must be an object"
        )));
    }
    let Some(children) = get(pen, "children") else {
        return Ok(());
    };
    let JsValue::Array(items) = children else {
        return Err(read::invalid(format!(
            "\"{label}.children\" must be an array"
        )));
    };
    for (index, child) in items.iter().enumerate() {
        if !matches!(child, JsValue::Object(_)) {
            return Err(read::invalid(format!(
                "\"{label}.children[{index}]\" must be an object"
            )));
        }
        check_pen_tree(child, &format!("{label}.children[{index}]"))?;
    }
    Ok(())
}

/// A document's layer list, each layer one a scene node can hold.
fn check_document_tree(doc: &JsValue, label: &str) -> Result<(), String> {
    let Some(children) = get(doc, "children") else {
        return Err(read::invalid(format!(
            "\"{label}.children\" must be an array"
        )));
    };
    let JsValue::Array(items) = children else {
        return Err(read::invalid(format!(
            "\"{label}.children\" must be an array"
        )));
    };
    for (index, child) in items.iter().enumerate() {
        if !matches!(child, JsValue::Object(_)) {
            return Err(read::invalid(format!(
                "\"{label}.children[{index}]\" must be an object"
            )));
        }
        check_pen_tree(child, &format!("{label}.children[{index}]"))?;
    }
    Ok(())
}

/// A `.pen` document the importer reads: every merging path iterates its layers, so a misspelled
/// `children` (an unknown key) would crash the original with a bare TypeError instead.
fn document_record(op: Op<'_>) -> Result<JsValue, String> {
    let doc = optional_record(op, "doc")?;
    check_document_tree(&doc, "doc")?;
    Ok(doc)
}

/// A `PenNode` from the script, its layer tree checked.
fn pen_record(op: Op<'_>) -> Result<JsValue, String> {
    let pen = optional_record(op, "pen")?;
    check_pen_tree(&pen, "pen")?;
    Ok(pen)
}

fn field_js(op: Op<'_>, name: &str) -> Result<Option<JsValue>, String> {
    match read::field(op, name) {
        None => Ok(None),
        Some(v) => Ok(Some(json_to_js(v)?)),
    }
}

fn require_node(g: &Graph, id: &str) -> Result<JsValue, String> {
    if g.node(&key(id)).is_none() {
        return Err(read::invalid(format!("unknown node \"{id}\"")));
    }
    load(g, id)
}

fn parse_files(op: Op<'_>) -> Result<Vec<(String, Vec<u8>)>, String> {
    match read::field(op, "files") {
        None => Ok(Vec::new()),
        Some(Json::Obj(entries)) => entries
            .iter()
            .map(|(url, data)| match data {
                Json::Str(text) => Ok((
                    String::from_utf16_lossy(url),
                    pen::images::decode_base64(text)?,
                )),
                _ => Err(read::invalid("\"files\" values must be base64 text")),
            })
            .collect(),
        Some(_) => Err(read::invalid("\"files\" must be an object")),
    }
}

fn parse_fonts(op: Op<'_>) -> Result<Vec<(String, FontFamilyStyle)>, String> {
    match read::field(op, "fonts") {
        None => Ok(Vec::new()),
        Some(Json::Obj(entries)) => entries
            .iter()
            .map(|(name, font)| match font {
                Json::Obj(fields) => {
                    let family = fields
                        .iter()
                        .find_map(|(k, v)| (String::from_utf16_lossy(k) == "family").then_some(v));
                    let style = fields
                        .iter()
                        .find_map(|(k, v)| (String::from_utf16_lossy(k) == "style").then_some(v));
                    match (family, style) {
                        (Some(Json::Str(f)), Some(Json::Str(st))) => Ok((
                            String::from_utf16_lossy(name),
                            FontFamilyStyle {
                                family: String::from_utf16_lossy(f),
                                style: String::from_utf16_lossy(st),
                            },
                        )),
                        _ => Err(read::invalid(
                            "\"fonts\" values must be {family, style} text",
                        )),
                    }
                }
                _ => Err(read::invalid(
                    "\"fonts\" values must be {family, style} text",
                )),
            })
            .collect(),
        Some(_) => Err(read::invalid("\"fonts\" must be an object")),
    }
}

fn parse_shaders(op: Op<'_>) -> Result<Vec<(String, String)>, String> {
    match read::field(op, "shaders") {
        None => Ok(Vec::new()),
        Some(Json::Obj(entries)) => entries
            .iter()
            .map(|(url, src)| match src {
                Json::Str(text) => Ok((
                    String::from_utf16_lossy(url),
                    String::from_utf16_lossy(text),
                )),
                _ => Err(read::invalid("\"shaders\" values must be strings")),
            })
            .collect(),
        Some(_) => Err(read::invalid("\"shaders\" must be an object")),
    }
}

fn parse_imports(op: Op<'_>) -> Result<Vec<(String, pen::imports::PenImport)>, String> {
    let imports = match read::field(op, "imports") {
        None => Ok(Vec::new()),
        Some(Json::Obj(entries)) => entries
            .iter()
            .map(|(alias, entry)| match entry {
                Json::Obj(fields) => {
                    let path = fields
                        .iter()
                        .find_map(|(k, v)| (String::from_utf16_lossy(k) == "path").then_some(v));
                    let doc = fields
                        .iter()
                        .find_map(|(k, v)| (String::from_utf16_lossy(k) == "doc").then_some(v));
                    match (path, doc) {
                        (Some(Json::Str(p)), Some(d @ Json::Obj(_))) => Ok((
                            String::from_utf16_lossy(alias),
                            pen::imports::PenImport {
                                path: String::from_utf16_lossy(p),
                                doc: json_to_js(d)?,
                            },
                        )),
                        _ => Err(read::invalid("\"imports\" values must be {path, doc}")),
                    }
                }
                _ => Err(read::invalid("\"imports\" values must be {path, doc}")),
            })
            .collect::<Result<Vec<_>, _>>(),
        Some(_) => Err(read::invalid("\"imports\" must be an object")),
    }?;
    for (alias, import) in &imports {
        check_document_tree(&import.doc, &format!("imports.{alias}.doc"))?;
    }
    Ok(imports)
}

fn parse_read_pen_images(op: Op<'_>) -> Result<Vec<(String, Vec<u8>)>, String> {
    match read::field(op, "images") {
        None => Ok(Vec::new()),
        Some(Json::Obj(entries)) => entries
            .iter()
            .map(|(url, data)| match data {
                Json::Str(text) => Ok((
                    String::from_utf16_lossy(url),
                    pen::images::decode_base64(text)?,
                )),
                _ => Err(read::invalid("\"files\" values must be base64 text")),
            })
            .collect(),
        Some(_) => Err(read::invalid("\"files\" must be an object")),
    }
}

fn parse_read_pen_imports(op: Op<'_>) -> Result<Vec<(String, pen::imports::PenImport)>, String> {
    match read::field(op, "imports") {
        None => Ok(Vec::new()),
        Some(Json::Obj(entries)) => entries
            .iter()
            .map(|(alias, entry)| match entry {
                Json::Obj(fields) => {
                    let path = fields
                        .iter()
                        .find_map(|(k, v)| (String::from_utf16_lossy(k) == "path").then_some(v));
                    let text = fields
                        .iter()
                        .find_map(|(k, v)| (String::from_utf16_lossy(k) == "text").then_some(v));
                    match (path, text) {
                        (Some(Json::Str(p)), Some(Json::Str(t))) => {
                            let alias_str = String::from_utf16_lossy(alias);
                            let path_str = String::from_utf16_lossy(p);
                            let doc = pen::parse_pen_document(t).map_err(|m| m.spelled())?;
                            let imported =
                                pen::imports::imported_document(&alias_str, &path_str, &doc, &[]);
                            Ok((alias_str, imported))
                        }
                        _ => Err(read::invalid(
                            "\"imports\" values must be {path, text} text",
                        )),
                    }
                }
                _ => Err(read::invalid(
                    "\"imports\" values must be {path, text} text",
                )),
            })
            .collect(),
        Some(_) => Err(read::invalid("\"imports\" must be an object")),
    }
}

fn rect_icon_draw(
    g: &mut Graph,
    parent_id: &str,
    icon_name: &str,
    size: f64,
    color: &JsValue,
    weight: Option<f64>,
) -> Result<bool, String> {
    if icon_name.contains("missing") {
        return Ok(false);
    }
    let suffix = match weight {
        Some(w) => format!(":{}", js_json::number_to_string(w)),
        None => String::new(),
    };
    let patch_obj = obj(vec![
        ("name", s(&format!("{icon_name}{suffix}"))),
        ("x", n(0.0)),
        ("y", n(0.0)),
        ("width", n(size)),
        ("height", n(size)),
        (
            "fills",
            JsValue::Array(vec![obj(vec![
                ("type", s("SOLID")),
                ("color", color.clone()),
                ("opacity", n(1.0)),
                ("visible", JsValue::Bool(true)),
            ])]),
        ),
        (
            "pluginData",
            JsValue::Array(vec![obj(vec![
                ("pluginId", s("pairdraw")),
                ("key", s("iconTint")),
                ("value", s("[\"fill\"]")),
            ])]),
        ),
    ]);
    let patch = decode_node_patch(&js_value::to_marker_json(&patch_obj))?;
    g.create_node("VECTOR", &key(parent_id), &patch)?;
    Ok(true)
}

fn named_icon_source(op: Op<'_>) -> Result<Option<Option<pen::read::icons::IconDrawFn>>, String> {
    match read::field(op, "icons") {
        None => Ok(None),
        Some(Json::Str(u)) => {
            let name = String::from_utf16_lossy(u);
            match name.as_str() {
                "none" => Ok(Some(None)),
                "rect" => Ok(Some(Some(rect_icon_draw))),
                _ => Err(read::invalid(format!("unknown icon source \"{name}\""))),
            }
        }
        Some(other) => {
            let val = json_to_js(other)?;
            Err(read::invalid(format!(
                "unknown icon source \"{}\"",
                js_string(&val)
            )))
        }
    }
}

fn ensure_build<'a>(state: &'a mut Option<Build>, g: &mut Graph) -> Result<&'a mut Build, String> {
    if state.is_none() {
        let empty_doc = obj(vec![("children", JsValue::Array(Vec::new()))]);
        *state = Some(Build {
            ctx: pen::read::vars::VarContext::build(g, &empty_doc)?,
            effective: Default::default(),
            placements: Vec::new(),
            group_ids: Vec::new(),
            components: Vec::new(),
            instances: Vec::new(),
            icon_components: Vec::new(),
            icon_page_id: None,
            replaced: Vec::new(),
            images: pen::images::ImageStore::new(Vec::new()),
            fonts: Vec::new(),
            icons: None,
            new_layers: Vec::new(),
        });
    }
    state
        .as_mut()
        .ok_or_else(|| "TypeError: build state missing".to_owned())
}

fn text_str(op: Op<'_>, name: &str) -> Result<String, String> {
    Ok(pen::read::js::units_text(&read::text(op, name)?.0))
}

fn run_pen_op(
    build_state: &mut Option<Build>,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    Some(match name {
        "readPen" => (|| {
            let options = pen::read::ReadPenOptions {
                images: parse_read_pen_images(op)?,
                fonts: parse_fonts(op)?,
                imports: parse_read_pen_imports(op)?,
            };
            let text = read::text(op, "text")?;
            let doc = pen::parse_pen_document(&text.0).map_err(|m| m.spelled())?;
            let warnings = pen::read::read_pen_with_options(g, &doc, options)?;
            let list: Vec<String> = warnings
                .iter()
                .map(|(kind, value)| {
                    format!(
                        "[{},{}]",
                        pen::encode(&JsValue::String(pen::read::js::text_units(kind))),
                        pen::encode(&JsValue::String(pen::read::js::text_units(value)))
                    )
                })
                .collect();
            Ok(format!("[{}]", list.join(",")))
        })(),
        "readPenImports" => Ok(pen::encode(
            &pen::write::read_pen_imports(g).unwrap_or(JsValue::Undefined),
        )),
        "readSourceLibraryPublication" => Ok(pen::encode(
            &pen::write::read_source_library_publication(g).unwrap_or(JsValue::Null),
        )),
        "writeLibraryLinks" => (|| {
            let doc = optional_record(op, "doc")?;
            pen::read::write_library_links(g, &doc)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "writtenNodeIds" => {
            let list: Vec<JsValue> = pen::write::written_node_ids(g)
                .into_iter()
                .map(|id| s(&id))
                .collect();
            Ok(pen::encode(&JsValue::Array(list)))
        }
        "penDocumentFromGraph" => (|| {
            let (doc, warnings, details) = pen::write::pen_document_from_graph(g)?;
            let w: Vec<JsValue> = warnings.into_iter().map(|t| s(&t)).collect();
            Ok(pen::encode(&obj(vec![
                ("doc", doc),
                ("warnings", JsValue::Array(w)),
                ("details", JsValue::Array(details)),
            ])))
        })(),
        "stringifyPenDocument" => (|| {
            let doc = optional_record(op, "doc")?;
            let units = pen::write::stringify_pen_document(&doc);
            Ok(pen::encode(&JsValue::String(units)))
        })(),
        "penAssets" => (|| {
            let doc = document_record(op)?;
            Ok(pen::encode(&pen::assets::pen_assets(&doc)))
        })(),
        "withImports" => (|| {
            let imp = parse_imports(op)?;
            // With nothing imported the original returns the document unchanged, layers unread.
            let doc = if imp.is_empty() {
                optional_record(op, "doc")?
            } else {
                document_record(op)?
            };
            Ok(pen::encode(&pen::imports::with_imports(&doc, &imp)))
        })(),
        "importedDocument" => (|| {
            let alias = text_str(op, "alias")?;
            let path = text_str(op, "path")?;
            let doc = document_record(op)?;
            let imp = parse_imports(op)?;
            let res = pen::imports::imported_document(&alias, &path, &doc, &imp);
            Ok(pen::encode(&obj(vec![
                ("path", s(&res.path)),
                ("doc", res.doc),
            ])))
        })(),
        "withUsedImports" => (|| {
            let imp = parse_imports(op)?;
            let doc = if imp.is_empty() {
                optional_record(op, "doc")?
            } else {
                document_record(op)?
            };
            Ok(pen::encode(&pen::library::with_used_imports(&doc, &imp)?))
        })(),
        "createLibraryRoots" => (|| {
            let b = ensure_build(build_state, g)?;
            let doc = document_record(op)?;
            let imp = parse_imports(op)?;
            let cb_name = match read::field(op, "createCallback") {
                Some(Json::Str(u)) => String::from_utf16_lossy(u),
                _ => "createSceneNode".to_owned(),
            };
            let roots = match cb_name.as_str() {
                "createSceneNode" => pen::library::create_library_roots(
                    g,
                    &doc,
                    &imp,
                    b,
                    pen::read::create_scene_node,
                )?,
                "stub" => pen::library::create_library_roots(
                    g,
                    &doc,
                    &imp,
                    b,
                    |g, pen_node, parent_id, _b| {
                        let id = text_at(pen_node, "id").unwrap_or_default();
                        let name = text_at(pen_node, "name").unwrap_or_else(|| id.clone());
                        let patch = decode_node_patch(&js_value::to_marker_json(&obj(vec![
                            ("id", s(&id)),
                            ("name", s(&name)),
                        ])))?;
                        let created = g.create_node("COMPONENT", &key(parent_id), &patch)?;
                        Ok(pen::read::js::units_text(&created.0))
                    },
                )?,
                _ => {
                    return Err(read::invalid(format!(
                        "unknown createCallback \"{cb_name}\""
                    )));
                }
            };
            let encoded: Vec<JsValue> = roots
                .into_iter()
                .map(|r| {
                    obj(vec![
                        ("id", s(&r.id)),
                        ("alias", s(&r.alias)),
                        ("path", s(&r.path)),
                    ])
                })
                .collect();
            Ok(pen::encode(&JsValue::Array(encoded)))
        })(),
        "markLibraryRoots" => (|| {
            let Some(Json::Arr(items)) = read::field(op, "roots") else {
                return Err(read::invalid("\"roots\" must be an array"));
            };
            let mut roots = Vec::with_capacity(items.len());
            for item in items {
                let v = json_to_js(item)?;
                // Destructuring a primitive root reads no id: nothing to mark.
                let JsValue::Object(_) = &v else { continue };
                let (Some(id), Some(alias), Some(path)) =
                    (get(&v, "id"), get(&v, "alias"), get(&v, "path"))
                else {
                    return Err(read::invalid(
                        "roots need string id, alias and path".to_owned(),
                    ));
                };
                if !matches!(id, JsValue::String(_))
                    || !matches!(alias, JsValue::String(_))
                    || !matches!(path, JsValue::String(_))
                {
                    return Err(read::invalid(
                        "roots need string id, alias and path".to_owned(),
                    ));
                }
                roots.push(pen::library::LibraryRoot {
                    id: js_string(id),
                    alias: js_string(alias),
                    path: js_string(path),
                });
            }
            pen::library::mark_library_roots(g, &roots)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "importedComponentIds" => (|| {
            let imp = optional_record(op, "imports")?;
            let ids: Vec<JsValue> = pen::library::imported_component_ids(g, Some(&imp))
                .into_iter()
                .map(|id| s(&id))
                .collect();
            Ok(pen::encode(&JsValue::Array(ids)))
        })(),
        "buildVarContext" => (|| {
            let b = ensure_build(build_state, g)?;
            let doc = optional_record(op, "doc")?;
            let ctx = pen::read::vars::VarContext::build(g, &doc)?;
            let by_name: Vec<JsValue> = ctx.by_name_keys().into_iter().map(|k| s(&k)).collect();
            let warnings: Vec<JsValue> = ctx.warnings.iter().map(|(_, w)| s(w)).collect();
            b.ctx = ctx;
            Ok(pen::encode(&obj(vec![
                ("byName", JsValue::Array(by_name)),
                ("warnings", JsValue::Array(warnings)),
            ])))
        })(),
        "bindIfVar" => (|| {
            let b = ensure_build(build_state, g)?;
            let id = text_str(op, "nodeId")?;
            // The original resolves the layer before it reads `field`.
            let mut node = require_node(g, &id)?;
            let field = text_str(op, "field")?;
            let val = field_js(op, "value")?;
            pen::read::props::bind_if_var(&mut node, &field, val.as_ref(), &b.ctx);
            store(g, &node)?;
            let bound = get(&node, "boundVariables")
                .cloned()
                .unwrap_or_else(|| obj(vec![]));
            Ok(pen::encode(&bound))
        })(),
        "resolveNumber" => (|| {
            let b = ensure_build(build_state, g)?;
            let val = field_js(op, "value")?;
            let fb = match read::field(op, "fallback") {
                Some(Json::Num(x)) => *x,
                _ => 0.0,
            };
            Ok(pen::encode(&n(pen::read::vars::resolve_number(
                val.as_ref(),
                &mut b.ctx,
                fb,
            ))))
        })(),
        "resolveOptionalNumber" => (|| {
            let b = ensure_build(build_state, g)?;
            let val = field_js(op, "value")?;
            let out = match pen::read::vars::resolve_optional_number(val.as_ref(), &mut b.ctx) {
                Some(x) => n(x),
                None => JsValue::Undefined,
            };
            Ok(pen::encode(&out))
        })(),
        "resolveBoolean" => (|| {
            let b = ensure_build(build_state, g)?;
            let val = field_js(op, "value")?;
            let fb = match read::field(op, "fallback") {
                Some(Json::Bool(flag)) => *flag,
                _ => true,
            };
            Ok(pen::encode(&JsValue::Bool(
                pen::read::vars::try_resolve_boolean(val.as_ref(), &mut b.ctx, fb)?,
            )))
        })(),
        "resolveString" => (|| {
            let b = ensure_build(build_state, g)?;
            let val = field_js(op, "value")?;
            let out = match pen::read::vars::resolve_string(val.as_ref(), &mut b.ctx) {
                Some(t) => s(&t),
                None => JsValue::Undefined,
            };
            Ok(pen::encode(&out))
        })(),
        "possibleValues" => (|| {
            let doc = optional_record(op, "doc")?;
            let val = match read::field(op, "value") {
                Some(Json::Str(u)) => Some(JsValue::String(u.clone())),
                _ => None,
            };
            let list: Vec<JsValue> = pen::read::vars::possible_values(val.as_ref(), &doc)
                .into_iter()
                .map(|t| s(&t))
                .collect();
            Ok(pen::encode(&JsValue::Array(list)))
        })(),
        "resolveColor" => (|| {
            let b = ensure_build(build_state, g)?;
            let val = text_str(op, "value")?;
            Ok(pen::encode(&pen::read::vars::resolve_color(
                &val, &mut b.ctx,
            )))
        })(),
        "applyCornerRadius" => (|| {
            let b = ensure_build(build_state, g)?;
            let id = text_str(op, "nodeId")?;
            let radius = field_js(op, "radius")?;
            let mut node = require_node(g, &id)?;
            pen::read::props::apply_corner_radius(&mut node, radius.as_ref(), &mut b.ctx);
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "applyPadding" => (|| {
            let b = ensure_build(build_state, g)?;
            let id = text_str(op, "nodeId")?;
            let padding = field_js(op, "padding")?;
            let mut node = require_node(g, &id)?;
            pen::read::props::apply_padding(&mut node, padding.as_ref(), &mut b.ctx);
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "parseSize" => (|| {
            let b = ensure_build(build_state, g)?;
            let val = field_js(op, "value")?;
            let fallback = match read::field(op, "fallback") {
                Some(Json::Num(x)) => *x,
                _ => 0.0,
            };
            let with_ctx = !matches!(read::field(op, "withCtx"), Some(Json::Bool(false)));
            let parsed = if with_ctx {
                pen::read::props::parse_size(val.as_ref(), fallback, &mut b.ctx)
            } else {
                let empty_doc = obj(vec![("children", JsValue::Array(Vec::new()))]);
                let mut empty_ctx = pen::read::vars::VarContext::build(g, &empty_doc)?;
                // Without ctx, `$var` is parsed as Number(value), which is NaN -> fallback.
                let adjusted = match &val {
                    Some(v) if pen::read::vars::is_var_ref(v) => Some(s("NaN")),
                    other => other.clone(),
                };
                pen::read::props::parse_size(adjusted.as_ref(), fallback, &mut empty_ctx)
            };
            let mut out = vec![("value", n(parsed.value)), ("sizing", s(parsed.sizing))];
            if let Some(fb) = parsed.fit_content_fallback {
                out.push(("fitContentFallback", n(fb)));
            }
            Ok(pen::encode(&obj(out)))
        })(),
        "ellipseArc" => (|| {
            let b = ensure_build(build_state, g)?;
            let pen_node = pen_record(op)?;
            Ok(pen::encode(&pen::read::props::ellipse_arc(
                &pen_node, &mut b.ctx,
            )))
        })(),
        "convertEffects" => (|| {
            let b = ensure_build(build_state, g)?;
            let effect = field_js(op, "effect")?;
            let shaders = parse_shaders(op)?;
            let out = pen::read::props::convert_effects_with_shaders(
                effect.as_ref(),
                &mut b.ctx,
                &shaders,
            )?;
            Ok(pen::encode(&JsValue::Array(out)))
        })(),
        "createImageStore" => (|| {
            let files = parse_files(op)?;
            let Some(Json::Arr(urls)) = read::field(op, "urls") else {
                return Err(read::invalid("\"urls\" must be an array"));
            };
            let mut store = pen::images::ImageStore::new(files);
            let mut out = Vec::with_capacity(urls.len());
            for u in urls {
                let url = js_string(&json_to_js(u)?);
                match store.get(&mut g.images, &url) {
                    Some(img) => {
                        let size_val = match img.size {
                            Some((w, h)) => obj(vec![("width", n(w)), ("height", n(h))]),
                            None => JsValue::Null,
                        };
                        out.push(obj(vec![("hash", img.hash.clone()), ("size", size_val)]));
                    }
                    None => out.push(JsValue::Undefined),
                }
            }
            Ok(pen::encode(&JsValue::Array(out)))
        })(),
        "imagePaint" => (|| {
            let paint = optional_record(op, "paint")?;
            let image_obj = optional_record(op, "image")?;
            let box_obj = optional_record(op, "box")?;
            let opacity = match read::field(op, "opacity") {
                Some(Json::Num(x)) => *x,
                _ => 1.0,
            };
            let size = get(&image_obj, "size")
                .filter(|v| matches!(v, JsValue::Object(_)))
                .map(|sz| {
                    (
                        number_at(sz, "width").unwrap_or(0.0),
                        number_at(sz, "height").unwrap_or(0.0),
                    )
                });
            let img = pen::images::PenImage {
                hash: get(&image_obj, "hash")
                    .cloned()
                    .unwrap_or(JsValue::Undefined),
                size,
            };
            let w = number_at(&box_obj, "width").unwrap_or(0.0);
            let h = number_at(&box_obj, "height").unwrap_or(0.0);
            Ok(pen::encode(&pen::read::props::image_paint_direct(
                &paint, &img, w, h, opacity,
            )))
        })(),
        "convertPaints" => (|| {
            let b = ensure_build(build_state, g)?;
            let field = if text_str(op, "field")? == "strokes" {
                "strokes"
            } else {
                "fills"
            };
            let paints = field_js(op, "paints")?;
            let mut local_store = if read::field(op, "files").is_some() {
                Some(pen::images::ImageStore::new(parse_files(op)?))
            } else {
                None
            };
            let img_store = match &mut local_store {
                Some(st) => st,
                None => &mut b.images,
            };
            let node_id = match read::field(op, "nodeId") {
                Some(Json::Str(u)) => Some(String::from_utf16_lossy(u)),
                _ => None,
            };
            let result = if let Some(id) = node_id {
                let mut node = require_node(g, &id)?;
                let mut images = pen::read::props::Images {
                    store: img_store,
                    graph: &mut g.images,
                };
                let res = pen::read::props::convert_paints(
                    paints.as_ref(),
                    field,
                    &mut b.ctx,
                    Some(&mut node),
                    &mut images,
                )?;
                store(g, &node)?;
                res
            } else {
                let mut images = pen::read::props::Images {
                    store: img_store,
                    graph: &mut g.images,
                };
                pen::read::props::convert_paints(
                    paints.as_ref(),
                    field,
                    &mut b.ctx,
                    None,
                    &mut images,
                )?
            };
            Ok(pen::encode(&JsValue::Array(result)))
        })(),
        "applyStroke" => (|| {
            let b = ensure_build(build_state, g)?;
            let id = text_str(op, "nodeId")?;
            let fields = optional_record(op, "fields")?;
            let mut local_store = if read::field(op, "files").is_some() {
                Some(pen::images::ImageStore::new(parse_files(op)?))
            } else {
                None
            };
            let img_store = match &mut local_store {
                Some(st) => st,
                None => &mut b.images,
            };
            let mut node = require_node(g, &id)?;
            let mut images = pen::read::props::Images {
                store: img_store,
                graph: &mut g.images,
            };
            pen::read::props::apply_stroke_fields(&mut node, &fields, &mut b.ctx, &mut images)?;
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "applyPlaceholderLook" => (|| {
            let id = text_str(op, "nodeId")?;
            let mut node = require_node(g, &id)?;
            let pen_node = pen_record(op)?;
            pen::read::props::apply_placeholder_look(&mut node, &pen_node);
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "placeLayers" => (|| {
            let raw_p = optional_record(op, "placements")?;
            let mut placements = Vec::new();
            for (id, val) in entries(&raw_p) {
                let number = |key: &str| {
                    js_value::ops::to_number(get(val, key).unwrap_or(&JsValue::Undefined))
                        .unwrap_or(f64::NAN)
                };
                placements.push((
                    id,
                    Placement {
                        x: number("x"),
                        y: number("y"),
                        rotation: number("rotation"),
                        rotation_is_zero: matches!(
                            get(val, "rotation"),
                            Some(JsValue::Number(n)) if *n == 0.0
                        ),
                        flip_x: get(val, "flipX").is_some_and(js_value::ops::truthy),
                        flip_y: get(val, "flipY").is_some_and(js_value::ops::truthy),
                    },
                ));
            }
            let group_ids: Vec<String> = match read::field(op, "groupIds") {
                Some(Json::Arr(items)) => items
                    .iter()
                    .map(|item| Ok(js_string(&json_to_js(item)?)))
                    .collect::<Result<Vec<_>, String>>()?,
                _ => Vec::new(),
            };
            pen::read::place_layers_from(g, &placements, &group_ids)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "writeIconOrigin" => (|| {
            let id = text_str(op, "nodeId")?;
            let origin = optional_record(op, "origin")?;
            let mut node = require_node(g, &id)?;
            pen::read::props::write_icon_origin(&mut node, &origin);
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "readIconOrigin" => (|| {
            let node = match read::field(op, "nodeId") {
                Some(Json::Str(u)) => {
                    let id = String::from_utf16_lossy(u);
                    if g.node(&key(&id)).is_some() {
                        Some(load(g, &id)?)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            Ok(pen::encode(&pen::read::props::read_icon_origin(
                node.as_ref(),
            )))
        })(),
        "applyPenPluginData" => (|| {
            let id = text_str(op, "nodeId")?;
            let mut node = require_node(g, &id)?;
            let pen_node = pen_record(op)?;
            pen::read::props::apply_pen_plugin_data(&mut node, &pen_node);
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "applyTextProps" => (|| {
            let b = ensure_build(build_state, g)?;
            let id = text_str(op, "nodeId")?;
            // The original resolves the layer before it reads `fonts`, so a missing node is the
            // error it reports first.
            let mut node = require_node(g, &id)?;
            let fonts = if read::field(op, "fonts").is_some() {
                parse_fonts(op)?
            } else {
                b.fonts.clone()
            };
            let pen_node = pen_record(op)?;
            pen::read::props::apply_text_props(&mut node, &pen_node, &mut b.ctx, &fonts);
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "createAnnotation" => (|| {
            let b = ensure_build(build_state, g)?;
            let pen_node = pen_record(op)?;
            let parent_id = text_str(op, "parentId")?;
            let id = text_at(&pen_node, "id").unwrap_or_default();
            let created =
                pen::read::annotations::create_annotation(g, &pen_node, &id, &parent_id, b)?;
            Ok(pen::encode(&s(&created)))
        })(),
        "applyAnnotation" => (|| {
            let b = ensure_build(build_state, g)?;
            let id = text_str(op, "nodeId")?;
            let mut node = require_node(g, &id)?;
            let pen_node = pen_record(op)?;
            let parent_layout = match text_at(&node, "parentId") {
                Some(pid) if !pid.is_empty() && g.node(&key(&pid)).is_some() => {
                    pen::read::layout_mode_of(g, &pid)?
                }
                _ => "NONE".to_owned(),
            };
            pen::read::annotations::apply_annotation(g, &mut node, &pen_node, &parent_layout, b)?;
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "insideComponent" => (|| {
            let parent_id = text_str(op, "parentId")?;
            Ok(pen::encode(&JsValue::Bool(
                pen::read::icons::inside_component(g, &parent_id)?,
            )))
        })(),
        "drawIcon" => (|| {
            let b = ensure_build(build_state, g)?;
            if let Some(src) = named_icon_source(op)? {
                b.icons = src;
            }
            let id = text_str(op, "nodeId")?;
            let _ = require_node(g, &id)?;
            let pen_node = pen_record(op)?;
            pen::read::icons::draw_icon(g, &id, &pen_node, b)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "useIconComponent" => (|| {
            let b = ensure_build(build_state, g)?;
            if let Some(src) = named_icon_source(op)? {
                b.icons = src;
            }
            let id = text_str(op, "nodeId")?;
            let _ = require_node(g, &id)?;
            let pen_node = pen_record(op)?;
            pen::read::icons::use_icon_component(g, &id, &pen_node, b)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "removeUnusedIconComponents" => (|| {
            let b = ensure_build(build_state, g)?;
            pen::read::icons::remove_unused_icon_components(g, b)?;
            let list: Vec<JsValue> = b
                .icon_components
                .iter()
                .map(|(k, v)| JsValue::Array(vec![s(k), s(v)]))
                .collect();
            Ok(pen::encode(&JsValue::Array(list)))
        })(),
        "createPenSlot" => (|| {
            let b = ensure_build(build_state, g)?;
            if let Some(Json::Obj(_)) = read::field(op, "components") {
                let comps = optional_record(op, "components")?;
                for (k, v) in entries(&comps) {
                    if !matches!(v, JsValue::Object(_)) {
                        return Err(read::invalid(format!(
                            "\"components.{k}\" must be an object"
                        )));
                    }
                    check_pen_tree(v, &format!("components.{k}"))?;
                    pen::read::set_entry(&mut b.components, &k, v.clone());
                }
            }
            let id = text_str(op, "nodeId")?;
            let _ = require_node(g, &id)?;
            let pen_node = pen_record(op)?;
            pen::read::create_pen_slot(g, &id, &pen_node, b)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "claimSlot" => (|| {
            let instance_id = text_str(op, "instanceId")?;
            let target_id = text_str(op, "targetId")?;
            let _ = require_node(g, &instance_id)?;
            let _ = require_node(g, &target_id)?;
            Ok(pen::encode(&JsValue::Bool(pen::read::claim_slot(
                g,
                &instance_id,
                &target_id,
            )?)))
        })(),
        "fieldsSetBy" => (|| {
            let pen_obj = pen_record(op)?;
            let fields: Vec<JsValue> = pen::read::props::fields_set_by(&pen_obj)
                .into_iter()
                .map(|f| s(&f))
                .collect();
            Ok(pen::encode(&JsValue::Array(fields)))
        })(),
        "redrawIconAtLaidOutSize" => (|| {
            let b = ensure_build(build_state, g)?;
            if let Some(src) = named_icon_source(op)? {
                b.icons = src;
            }
            let id = text_str(op, "nodeId")?;
            let _ = require_node(g, &id)?;
            let pen_node = pen_record(op)?;
            pen::read::redraw_icon_at_laid_out_size(g, &id, &pen_node, b)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "applyPenProperties" => (|| {
            let b = ensure_build(build_state, g)?;
            if let Some(src) = named_icon_source(op)? {
                b.icons = src;
            }
            if read::field(op, "fonts").is_some() {
                b.fonts = parse_fonts(op)?;
            }
            let id = text_str(op, "nodeId")?;
            let mut node = require_node(g, &id)?;
            let pen_node = pen_record(op)?;
            let parent_layout = match text_at(&node, "parentId") {
                Some(pid) if !pid.is_empty() && g.node(&key(&pid)).is_some() => {
                    pen::read::layout_mode_of(g, &pid)?
                }
                _ => "NONE".to_owned(),
            };
            if text_at(&node, "type").as_deref() == Some("STICKY") {
                pen::read::annotations::apply_annotation(
                    g,
                    &mut node,
                    &pen_node,
                    &parent_layout,
                    b,
                )?;
            } else {
                pen::read::props::apply_pen_properties(g, &mut node, &pen_node, &parent_layout, b)?;
            }
            store(g, &node)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        "createSceneNode" => (|| {
            let b = ensure_build(build_state, g)?;
            if let Some(Json::Obj(_)) = read::field(op, "components") {
                let comps = optional_record(op, "components")?;
                for (k, v) in entries(&comps) {
                    if !matches!(v, JsValue::Object(_)) {
                        return Err(read::invalid(format!(
                            "\"components.{k}\" must be an object"
                        )));
                    }
                    check_pen_tree(v, &format!("components.{k}"))?;
                    pen::read::set_entry(&mut b.components, &k, v.clone());
                }
            }
            if let Some(src) = named_icon_source(op)? {
                b.icons = src;
            }
            if read::field(op, "fonts").is_some() {
                b.fonts = parse_fonts(op)?;
            }
            let pen_node = pen_record(op)?;
            // A node the graph cannot name is not scene state the original can hold either: its
            // id is `undefined` there, and the recorded port's keys are strings.
            if !matches!(get(&pen_node, "id"), Some(JsValue::String(_))) {
                return Err(read::invalid("\"pen.id\" must be a string".to_owned()));
            }
            let parent_id = text_str(op, "parentId")?;
            let id = pen::read::create_scene_node(g, &pen_node, &parent_id, b)?;
            Ok(pen::encode(&s(&id)))
        })(),
        "inAncestorThemes" => (|| {
            let b = ensure_build(build_state, g)?;
            let id = text_str(op, "nodeId")?;
            let _ = require_node(g, &id)?;
            let cb = text_str(op, "callback")?;
            let ref_val = text_str(op, "ref")?;
            let result =
                pen::read::instances::in_ancestor_themes(g, b, &id, |inner_b| match cb.as_str() {
                    "resolveColor" => {
                        Ok(pen::read::vars::resolve_color(&ref_val, &mut inner_b.ctx))
                    }
                    "resolveString" => Ok(
                        match pen::read::vars::resolve_string(Some(&s(&ref_val)), &mut inner_b.ctx)
                        {
                            Some(t) => s(&t),
                            None => JsValue::Undefined,
                        },
                    ),
                    "resolveNumber" => Ok(n(pen::read::vars::resolve_number(
                        Some(&s(&ref_val)),
                        &mut inner_b.ctx,
                        0.0,
                    ))),
                    _ => Err(read::invalid(format!("unknown callback \"{cb}\""))),
                })?;
            Ok(pen::encode(&result))
        })(),
        "populateInstances" => (|| {
            let b = ensure_build(build_state, g)?;
            pen::read::instances::populate_instances(g, b)?;
            Ok(pen::encode(&JsValue::Null))
        })(),
        _ => return None,
    })
}

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    let handled = script
        .with_slice_state(|_script, state: &mut Option<Build>| run_pen_op(state, g, name, op));
    handled
        .or_else(|| sg_instance_ops::instance_ops(script, g, name, op))
        .or_else(|| sg_variable_ops::variable_ops(script, g, name, op))
}

/// Port of `runPenOpsScript` (`ops.ts`).
pub fn run_pen_ops_script(script: String) -> Result<String, String> {
    pen::read::reset_script_state(PEN_ID_SESSION);
    sg_script::run_graph_script_with(&script, ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_library_and_written_node_ops() {
        let script = r#"[{"op":"readPenImports"},{"op":"writtenNodeIds"}]"#;
        let out = run_pen_ops_script(script.into()).unwrap_or_default();
        assert!(
            out.contains(r#"{"ok":{"$undefined":true}},{"ok":[]}"#),
            "{out}"
        );
    }

    #[test]
    fn runs_fields_set_by_and_possible_values() {
        let script = r##"[{"op":"fieldsSetBy","pen":{"fill":"#fff","unknown":1}}]"##;
        let out = run_pen_ops_script(script.into()).unwrap_or_default();
        assert!(out.contains(r#"{"ok":["fills"]}"#), "{out}");
    }
}
