//! The Rust port of `graph.ts`: the shared S1 interpreter of `rust/shared/sg-script` with the
//! S4 and S6 operations of `rust/shared/sg-instance-ops`, the variable operations of
//! `rust/shared/sg-variable-ops` and the `.pen` operations of
//! `rust/shared/pen`.
//!
//! `readPen` builds on the script's graph through `pen::read` (including `images`, `fonts`, and
//! `imports` options). `writePen` writes through `pen::write`.

#![forbid(unsafe_code)]

use js_json::Json;
use scene_graph::scene::Graph;
use sg_script::{Op, Script, read};

/// The id session `runPenScript` resets the reader's `generateId()` to (`graph.ts`).
const PEN_ID_SESSION: u64 = 2;

/// `images(op)` of the driver: each URL's base64 text as bytes.
fn images(op: Op<'_>) -> Result<Vec<(String, Vec<u8>)>, String> {
    match read::field(op, "images") {
        None => Ok(Vec::new()),
        Some(Json::Obj(entries)) => entries
            .iter()
            .map(|(url, data)| match data {
                Json::Str(text) => Ok((
                    String::from_utf16_lossy(url),
                    pen::images::decode_base64(text)?,
                )),
                _ => Err(read::invalid("\"images\" values must be base64 text")),
            })
            .collect(),
        Some(_) => Err(read::invalid("\"images\" must be an object")),
    }
}

/// `fonts(op)` of the driver: each bundled font's `{family, style}`.
fn fonts(op: Op<'_>) -> Result<Vec<(String, pen::read::FontFamilyStyle)>, String> {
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
                        (Some(Json::Str(f)), Some(Json::Str(s))) => Ok((
                            String::from_utf16_lossy(name),
                            pen::read::FontFamilyStyle {
                                family: String::from_utf16_lossy(f),
                                style: String::from_utf16_lossy(s),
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

/// `imports(op)` of the driver: each alias's `{path, text}` parsed and prefixed via `importedDocument`.
fn imports(op: Op<'_>) -> Result<Vec<(String, pen::imports::PenImport)>, String> {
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

fn read_pen(g: &mut Graph, op: Op<'_>) -> Result<String, String> {
    let options = pen::read::ReadPenOptions {
        images: images(op)?,
        fonts: fonts(op)?,
        imports: imports(op)?,
    };
    let text = read::text(op, "text")?;
    let doc = pen::parse_pen_document(&text.0).map_err(|m| m.spelled())?;
    let warnings = pen::read::read_pen_with_options(g, &doc, options)?;
    let list: Vec<String> = warnings
        .iter()
        .map(|(kind, value)| {
            format!(
                "[{},{}]",
                pen::encode(&js_value::JsValue::String(pen::read::js::text_units(kind))),
                pen::encode(&js_value::JsValue::String(pen::read::js::text_units(value)))
            )
        })
        .collect();
    Ok(format!("[{}]", list.join(",")))
}

fn write_pen(g: &Graph) -> Result<String, String> {
    let written = pen::write::write_pen_document(g)?;
    let warnings: Vec<js_value::JsValue> = written
        .warnings
        .iter()
        .map(|w| js_value::JsValue::string(w))
        .collect();
    let mut result = js_value::JsObject::new();
    result.insert("text", js_value::JsValue::String(written.text));
    result.insert("warnings", js_value::JsValue::Array(warnings));
    result.insert("details", js_value::JsValue::Array(written.details));
    Ok(pen::encode(&js_value::JsValue::Object(result)))
}

fn pen_ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    match name {
        "parsePen" => Some(
            read::text(op, "text")
                .and_then(|text| pen::parse_pen_document(&text.0).map_err(|m| m.spelled()))
                .map(|document| pen::encode(&document)),
        ),
        "readPen" => Some(read_pen(g, op)),
        "readPenPath" => Some(
            read::text(op, "path")
                .and_then(|path| {
                    pen::read_pen_file(&String::from_utf16_lossy(&path.0)).map_err(|m| m.spelled())
                })
                .map(|document| pen::encode(&document)),
        ),
        "writePen" => Some(write_pen(g)),
        _ => sg_instance_ops::instance_ops(script, g, name, op)
            .or_else(|| sg_variable_ops::variable_ops(script, g, name, op)),
    }
}

/// Port of `runPenScript` (`graph.ts:211`).
pub fn run_pen_script(script: String) -> Result<String, String> {
    pen::read::reset_script_state(PEN_ID_SESSION);
    sg_script::run_graph_script_with(&script, pen_ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_document_and_reports_a_bad_one() {
        let script =
            r#"[{"op":"parsePen","text":"{\"children\":[]}"},{"op":"parsePen","text":"[]"}]"#;
        let out = run_pen_script(script.into()).unwrap_or_default();
        assert!(
            out.starts_with(r#"{"results":[{"ok":{"children":[]}},{"error":"Error: Not a .pen document: × Invalid key: Expected \"children\" but received undefined\n  → at children"}]"#),
            "{out}"
        );
    }

    #[test]
    fn writes_an_empty_graph() {
        let out = run_pen_script(r#"[{"op":"writePen"}]"#.into()).unwrap_or_default();
        assert!(
            out.contains(r#"{"ok":{"text":"{\n  \"children\": [],\n  \"name\": \"Page 1\",\n  \"version\": \"2.21\"\n}\n","warnings":[],"details":[]}}"#),
            "{out}"
        );
    }

    #[test]
    fn reads_layers_variables_and_warnings_onto_the_graph() {
        let doc = r##"{"variables":{"brand":{"type":"color","value":"#FF0000"}},"children":[{"type":"rectangle","id":"r","fill":"$brand"},{"type":"blob","id":"b","fill":"$missing"}]}"##;
        let script = format!(
            r#"[{{"op":"readPen","text":{}}},{{"op":"getNode","id":"r"}}]"#,
            pen::encode(&js_value::JsValue::string(doc))
        );
        let out = run_pen_script(script).unwrap_or_default();
        assert!(
            out.starts_with(
                r#"{"results":[{"ok":[["unknownNodeType","blob"],["unknownVariable","missing"]]}"#
            ),
            "{out}"
        );
        assert!(out.contains(r#""fills/0/color":"2:3""#), "{out}");
        let with_fonts = run_pen_script(
            r#"[{"op":"readPen","text":"{\"children\":[{\"id\":\"t\",\"type\":\"text\",\"content\":\"hi\",\"fontFamily\":\"Geist-SemiBold\"}]}","fonts":{"Geist-SemiBold":{"family":"Geist","style":"SemiBold"}}},{"op":"getNode","id":"t"}]"#
                .into(),
        )
        .unwrap_or_default();
        assert!(
            with_fonts.contains(r#""fontFamily":"Geist""#)
                && with_fonts.contains(r#""fontStyle":"SemiBold""#)
                && with_fonts.contains(r#""fontWeight":600"#),
            "{with_fonts}"
        );
    }
}
