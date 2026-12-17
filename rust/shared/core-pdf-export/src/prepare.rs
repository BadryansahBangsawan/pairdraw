//! `packages/core/src/io/formats/pdf/prepare.ts`: font preparation for PDF export
//! (`preparePDFFonts`, `pdfWrittenCharacters`, `pdfFontFaces`, `fallbackFile`).

use std::collections::HashSet;

use core_font_host::{
    DEFAULT_FONT_FAMILY, FaceReadiness, FaceUse, FontHost, FontReadiness, ReadinessStatus,
    shown_text, text_font_face,
};
use js_sandbox::{Limits, Sandbox};
use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::types::{JsString, NodeType, SceneNode};
use serde_json::{Value, json};
use sg_font_style::{face_load_key, parse, standard_style_name};

use crate::export::sandbox_source;
use crate::fonts::PdfFontFace;
use crate::plan::PdfPageSpec;

/// Matches `/\p{Script=Arabic}/u` (`packages/core/src/text/fallbacks.ts:34`).
pub fn is_arabic_char(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x0600..=0x0604
            | 0x0606..=0x060B
            | 0x060D..=0x061A
            | 0x061C..=0x061E
            | 0x0620..=0x063F
            | 0x0641..=0x064A
            | 0x0656..=0x066F
            | 0x0671..=0x06DC
            | 0x06DE..=0x06FF
            | 0x0750..=0x077F
            | 0x0870..=0x089F
            | 0x08A0..=0x08FF
            | 0xFB50..=0xFD3D
            | 0xFD40..=0xFDCF
            | 0xFDF0..=0xFDFF
            | 0xFE70..=0xFEFC
            | 0x10EC0..=0x10EFF
            | 0x1EE00..=0x1EEFF
    )
}

/// Collects every node under `node_ids` in depth-first pre-order, matching
/// `collectGraphFontRequirements` (`packages/core/src/text/requirements/collect.ts:69`).
fn collect_subtree_nodes<'a>(graph: &'a Graph, node_ids: &[JsString]) -> Vec<&'a SceneNode> {
    fn visit<'a>(graph: &'a Graph, id: &JsString, out: &mut Vec<&'a SceneNode>) {
        let Some(node) = graph.node(id) else {
            return;
        };
        out.push(node);
        if let Some(children) = node.child_ids.value() {
            for child_id in children {
                visit(graph, child_id, out);
            }
        }
    }
    let mut out = Vec::new();
    for id in node_ids {
        visit(graph, id, &mut out);
    }
    out
}

/// `collectNodeFontFaces` (`collect.ts:30`) with the display name `readFontReadiness` uses.
fn collect_node_faces(node: &SceneNode) -> Vec<FaceUse> {
    if node.type_.value() != Some(&NodeType::Text) {
        return Vec::new();
    }
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    let mut faces = Vec::new();
    let mut push_face =
        |family: String, style: String, weight: f64, italic: bool, explicit: Option<&str>| {
            let name = explicit.map_or_else(|| standard_style_name(weight, italic), str::to_owned);
            if seen.insert((family.clone(), style.clone(), name.clone())) {
                faces.push(FaceUse {
                    family,
                    style,
                    name,
                });
            }
        };

    let base_weight = node.font_weight.value().copied().unwrap_or(400.0);
    let base_weight = if base_weight == 0.0 {
        400.0
    } else {
        base_weight
    };
    let base_italic = node.italic.value().copied().unwrap_or(false);
    let base_explicit = node
        .font_style
        .value()
        .and_then(Option::as_ref)
        .map(|s| String::from_utf16_lossy(&s.0));
    let (base_family, base_style) = text_font_face(node, None);
    push_face(
        base_family,
        base_style,
        base_weight,
        base_italic,
        base_explicit.as_deref(),
    );

    if let Some(runs) = node.style_runs.value() {
        for run in runs {
            let weight = run
                .style
                .font_weight
                .value()
                .copied()
                .unwrap_or(base_weight);
            let italic = run.style.italic.value().copied().unwrap_or(base_italic);
            let explicit = run
                .style
                .font_style
                .value()
                .and_then(Option::as_ref)
                .map(|s| String::from_utf16_lossy(&s.0))
                .or_else(|| {
                    if run.style.font_family.value().is_none()
                        && run.style.font_weight.value().is_none()
                        && run.style.italic.value().is_none()
                    {
                        base_explicit.clone()
                    } else {
                        None
                    }
                });
            let (family, style) = text_font_face(node, Some(&run.style));
            push_face(family, style, weight, italic, explicit.as_deref());
        }
    }
    faces
}

/// `pdfWrittenCharacters` (`prepare.ts:40`): characters jsPDF writes for Arabic text via
/// `processArabic` in the sandbox, so embedded fonts cover presentation forms too.
pub fn pdf_written_characters(graph: &Graph, node_ids: &[JsString]) -> Result<String, String> {
    let nodes = collect_subtree_nodes(graph, node_ids);
    let texts: Vec<String> = nodes
        .into_iter()
        .filter(|node| node.type_.value() == Some(&NodeType::Text))
        .map(shown_text)
        .filter(|text| text.chars().any(is_arabic_char))
        .collect();
    if texts.is_empty() {
        return Ok(String::new());
    }
    let source = sandbox_source();
    let input = json!({ "op": "process_arabic", "texts": texts });
    let sandbox = Sandbox::new(Limits::default()).map_err(|error| error.to_string())?;
    let callback = Box::new(|_name: &str, _args: &str| Ok("null".to_owned()));
    let reply = sandbox
        .run_host_entry_async(&source, &input.to_string(), callback, None)
        .map_err(|error| error.to_string())?;
    let reply: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;
    if let Some(error) = reply.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    let mut seen: HashSet<char> = HashSet::new();
    let mut out = String::new();
    if let Some(processed) = reply.get("texts").and_then(Value::as_array) {
        for item in processed {
            if let Some(s) = item.as_str() {
                for ch in s.chars() {
                    if seen.insert(ch) {
                        out.push(ch);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// `preparePDFFonts` (`prepare.ts:28`): loads every bundled face the pages' text uses (plus
/// default substitutes and the characters `pdf_written_characters` adds) onto `host`, and reports
/// readiness in `readFontReadiness` order.
///
/// The script fallback pack (`ensureFallbackPack`) runs on the host as `resolveFontReadiness`
/// does: with web providers enabled and a fetch, the loadable script fallback families are fetched
/// and registered before readiness is read.
pub fn prepare_pdf_fonts(
    host: &mut FontHost,
    graph: &Graph,
    specs: &[PdfPageSpec],
) -> Result<FontReadiness, String> {
    let node_ids: Vec<JsString> = specs
        .iter()
        .flat_map(|spec| spec.node_ids.iter().cloned())
        .collect();
    let written = pdf_written_characters(graph, &node_ids)?;
    prepare_pdf_fonts_with_written(host, graph, &node_ids, &written)
}

/// `collectGraphFontRequirements`' characters followed by `resolveFontReadiness`'s `extraCharacters`
/// (`text/prepare.ts:79-80`): every text node's shown characters in pre-order, then `extra`, each
/// once. `extra` stays even when the pages have no text nodes.
fn collect_characters(nodes: &[&SceneNode], extra: &str) -> String {
    let mut seen: HashSet<char> = HashSet::new();
    let mut characters = String::new();
    for node in nodes {
        if node.type_.value() != Some(&NodeType::Text) {
            continue;
        }
        for character in shown_text(node).chars() {
            if seen.insert(character) {
                characters.push(character);
            }
        }
    }
    for character in extra.chars() {
        if seen.insert(character) {
            characters.push(character);
        }
    }
    characters
}

fn locale_order(left: &str, right: &str) -> std::cmp::Ordering {
    let left_units: Vec<u16> = left.encode_utf16().collect();
    let right_units: Vec<u16> = right.encode_utf16().collect();
    let order = locale_compare(&left_units, &right_units);
    if order < 0.0 {
        std::cmp::Ordering::Less
    } else if order > 0.0 {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Equal
    }
}

fn prepare_pdf_fonts_with_written(
    host: &mut FontHost,
    graph: &Graph,
    node_ids: &[JsString],
    written: &str,
) -> Result<FontReadiness, String> {
    // TS `preparePDFFonts` runs after the format's awaited dynamic imports, so the `.pen`
    // read's pending per-node subsets settle before `resolveFontReadiness` loads the union faces
    // (or over the policy pass's union).
    host.settle_pen_font_demands();
    let nodes = collect_subtree_nodes(graph, node_ids);
    let characters = collect_characters(&nodes, written);
    let mut all_faces: Vec<FaceUse> = Vec::new();
    let mut seen_keys: HashSet<(String, String, String)> = HashSet::new();

    for node in &nodes {
        if node.type_.value() != Some(&NodeType::Text) {
            continue;
        }
        for face in collect_node_faces(node) {
            if seen_keys.insert((face.family.clone(), face.style.clone(), face.name.clone())) {
                all_faces.push(face);
            }
        }
    }

    // 1. Load each requested face (`resolveFontReadiness` calls `loadFont` unconditionally so a
    //    web face fetches the characters its loaded coverage lacks).
    for face in &all_faces {
        let _ = host.load_font(&face.family, &face.style, &characters)?;
    }

    // 2. For families not loaded at all, load the matching weight/slant of DEFAULT_FONT_FAMILY.
    let mut default_styles: Vec<String> = Vec::new();
    for face in &all_faces {
        if face.family == DEFAULT_FONT_FAMILY || host.is_family_loaded(&face.family) {
            continue;
        }
        let (weight, italic) = parse(&face.style);
        let key = face_load_key(weight, italic);
        if !default_styles.contains(&key) {
            default_styles.push(key);
        }
    }
    for style in &default_styles {
        let _ = host.load_font(DEFAULT_FONT_FAMILY, style, &characters)?;
    }

    // 3. `ensureFallbackPack(missingGraphFontScripts(requirements), requirements.characters)`.
    host.ensure_fallback_pack(graph, node_ids, &characters);

    // 4. If any requested face is still unavailable, ensure DEFAULT_FONT_FAMILY Regular is loaded.
    let any_unavailable = all_faces
        .iter()
        .any(|face| !host.is_style_loaded(&face.family, &face.style));
    if any_unavailable {
        let _ = host.load_font(DEFAULT_FONT_FAMILY, "Regular", &characters)?;
    }
    // 5. Build FontReadiness matching `readFontReadiness` (`readiness.ts`).
    let mut readiness: Vec<FaceReadiness> = all_faces
        .iter()
        .map(|face| {
            // `manager.ts:975-978` records `unsupported-format` only for the host loader's
            // `UnsupportedFontFormatError`; headless registers bundled files and reaches no such
            // loader, so the reason is absent on every face (`readiness.ts:85` sets null too).
            let reason = None;
            if let Some(source) = host.loaded_font_source(&face.family, &face.style) {
                return FaceReadiness {
                    family: face.family.clone(),
                    style: face.style.clone(),
                    name: face.name.clone(),
                    status: ReadinessStatus::Available,
                    source: Some(source.as_str()),
                    substitute_family: None,
                    reason,
                };
            }
            if host.is_family_loaded(&face.family) {
                return FaceReadiness {
                    family: face.family.clone(),
                    style: face.style.clone(),
                    name: face.name.clone(),
                    status: ReadinessStatus::Substituted,
                    source: None,
                    substitute_family: Some(face.family.clone()),
                    reason,
                };
            }
            let has_default = host.is_style_loaded(DEFAULT_FONT_FAMILY, "Regular");
            FaceReadiness {
                family: face.family.clone(),
                style: face.style.clone(),
                name: face.name.clone(),
                status: if has_default {
                    ReadinessStatus::Substituted
                } else {
                    ReadinessStatus::Unresolved
                },
                source: None,
                substitute_family: has_default.then(|| DEFAULT_FONT_FAMILY.to_owned()),
                reason,
            }
        })
        .collect();
    readiness.sort_by(|left, right| {
        locale_order(&left.family, &right.family)
            .then_with(|| locale_order(&left.name, &right.name))
    });
    let faithful = readiness
        .iter()
        .all(|face| face.status == ReadinessStatus::Available);
    Ok(FontReadiness {
        faithful,
        faces: readiness,
    })
}

/// `pdfFontFaces` (`prepare.ts:83`): maps a `FontReadiness` report to the `PdfFontFace` list
/// with the loaded bytes from `host`.
pub fn pdf_font_faces(host: &FontHost, status: &FontReadiness) -> Vec<PdfFontFace> {
    status
        .faces
        .iter()
        .map(|face| {
            let data = if face.status == ReadinessStatus::Available {
                host.loaded_data(&face.family, &face.style)
            } else {
                None
            };
            let missing = if data.is_some() {
                None
            } else {
                Some(
                    if face.reason == Some("unsupported-format") {
                        "unsupported font format"
                    } else {
                        "font file not available"
                    }
                    .to_owned(),
                )
            };
            PdfFontFace {
                family: face.family.clone(),
                style: face.style.clone(),
                file: 0,
                data,
                missing,
            }
        })
        .collect()
}

/// `fallbackFile` (`document.ts:51`): returns the loaded bytes for a fallback face (`file == 0`)
/// or shard (`file > 0`, `shardData(family, style)[file - 1]`).
pub fn fallback_file(host: &FontHost, family: &str, style: &str, file: u32) -> Option<Vec<u8>> {
    if file == 0 {
        host.loaded_data(family, style)
    } else {
        let index = usize::try_from(file - 1).ok()?;
        host.shard_data(family, style)
            .get(index)
            .map(|data| data.bytes().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use core_font_host::{FaceReadiness, FontHost, FontReadiness, ReadinessStatus};
    use scene_graph::scene::Graph;
    use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

    use super::{
        fallback_file, is_arabic_char, pdf_font_faces, pdf_written_characters, prepare_pdf_fonts,
    };
    use crate::plan::PdfPageSpec;

    fn text_graph(family: &str, weight: f64, content: &str) -> (Graph, JsString, JsString) {
        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let page_id = graph.get_pages(false)[0].clone();
        let node_id = graph
            .create_node(
                "TEXT",
                &page_id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from(content))),
                    NodeField::Fontfamily(Slot::Value(JsString::from(family))),
                    NodeField::Fontsize(Slot::Value(18.0)),
                    NodeField::Fontweight(Slot::Value(weight)),
                ]),
            )
            .expect("text node creates");
        (graph, page_id, node_id)
    }

    #[test]
    fn arabic_detection_and_written_characters() {
        assert!(is_arabic_char('م'));
        assert!(!is_arabic_char('A'));

        let (latin_graph, _page, latin_id) = text_graph("Inter", 400.0, "Hello");
        assert_eq!(
            pdf_written_characters(&latin_graph, &[latin_id]).expect("latin"),
            ""
        );

        let (ar_graph, _page, ar_id) = text_graph("Inter", 400.0, "مرحبا");
        let written = pdf_written_characters(&ar_graph, &[ar_id]).expect("arabic");
        // jsPDF writes مرحبا as its Arabic presentation forms (U+FE70..U+FEFC).
        assert_eq!(written.chars().count(), 5, "{written:?}");
        for character in written.chars() {
            assert!(
                ('\u{FE70}'..='\u{FEFC}').contains(&character),
                "not a presentation form: {character:?} in {written:?}"
            );
        }
    }

    #[test]
    fn prepare_pdf_fonts_sorts_by_locale_compare_and_keys_by_name() {
        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let page_id = graph.get_pages(false)[0].clone();
        let add = |graph: &mut Graph, family: &str, style: Option<&str>| {
            let mut fields = vec![
                NodeField::Text(Slot::Value(JsString::from("Text"))),
                NodeField::Fontfamily(Slot::Value(JsString::from(family))),
                NodeField::Fontsize(Slot::Value(18.0)),
                NodeField::Fontweight(Slot::Value(400.0)),
            ];
            if let Some(style) = style {
                fields.push(NodeField::Fontstyle(Slot::Value(Some(JsString::from(
                    style,
                )))));
            }
            graph
                .create_node("TEXT", &page_id, &NodePatch(fields))
                .expect("text node creates")
        };
        // `arial` sorts before `Inter` by localeCompare but after it by code point.
        let lowercase = add(&mut graph, "arial", None);
        let upper = add(&mut graph, "Inter", None);
        // "Regular" and "regular" load as the same style key but are two face names.
        let regular = add(&mut graph, "Inter", Some("Regular"));
        let lowercase_regular = add(&mut graph, "Inter", Some("regular"));
        let spec = PdfPageSpec {
            page_id,
            node_ids: vec![lowercase, upper, regular, lowercase_regular],
            label: None,
            clip: None,
        };
        let mut host = FontHost::new_empty().expect("empty host");
        let readiness = prepare_pdf_fonts(&mut host, &graph, &[spec]).expect("prepare");
        let order: Vec<(&str, &str, &str)> = readiness
            .faces
            .iter()
            .map(|face| {
                (
                    face.family.as_str(),
                    face.style.as_str(),
                    face.name.as_str(),
                )
            })
            .collect();
        assert_eq!(
            order,
            vec![
                ("arial", "Regular", "Regular"),
                ("Inter", "Regular", "regular"),
                ("Inter", "Regular", "Regular"),
            ]
        );
    }

    #[test]
    fn prepare_pdf_fonts_fetches_the_script_fallback_pack_from_the_host() {
        let (graph, page_id, node_id) = text_graph("Inter", 400.0, "مرحبا");
        let spec = PdfPageSpec {
            page_id,
            node_ids: vec![node_id],
            label: None,
            clip: None,
        };
        let mut host = FontHost::new_empty().expect("empty host");
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses");
        host.set_web_font_fetch(Some(Box::new(
            core_font_host::RecordedFontFetch::new(&root).expect("the recorded fetch loads"),
        )));
        let readiness = prepare_pdf_fonts(&mut host, &graph, &[spec]).expect("prepare");
        assert!(
            host.faces().family("Noto Naskh Arabic").is_some(),
            "ensureFallbackPack loads the Arabic script fallback from the host's web providers"
        );
        assert!(readiness.faithful);
    }

    #[test]
    fn prepare_pdf_fonts_handles_an_unparseable_registered_font() {
        let (graph, page_id, node_id) = text_graph("Broken Font", 400.0, "Text");
        let spec = PdfPageSpec {
            page_id,
            node_ids: vec![node_id],
            label: None,
            clip: None,
        };
        let mut host = FontHost::new_empty().expect("empty host");
        host.register_font_file("Broken Font", "Regular", b"not a font file")
            .expect("registration keeps the bytes");
        let readiness = prepare_pdf_fonts(&mut host, &graph, &[spec]).expect("prepare");
        assert!(host.is_style_loaded("Broken Font", "Regular"));
        let faces = pdf_font_faces(&host, &readiness);
        assert!(
            faces
                .iter()
                .any(|face| face.family == "Broken Font" && face.data.is_some()),
            "a registered face's bytes still reach the PDF embedder: {faces:?}"
        );
    }

    #[test]
    fn pdf_font_faces_reports_unsupported_format_reason() {
        let host = FontHost::new_empty().expect("empty host");
        let status = FontReadiness {
            faithful: false,
            faces: vec![FaceReadiness {
                family: "Unsupported".to_owned(),
                style: "Regular".to_owned(),
                name: "Regular".to_owned(),
                status: ReadinessStatus::Unresolved,
                source: None,
                substitute_family: None,
                reason: Some("unsupported-format"),
            }],
        };
        let faces = pdf_font_faces(&host, &status);
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].missing.as_deref(), Some("unsupported font format"));
    }

    #[test]
    fn collect_characters_reads_all_nodes_then_extra() {
        use super::{collect_characters, collect_subtree_nodes};

        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let page_id = graph.get_pages(false)[0].clone();
        for content in ["A", "B"] {
            graph
                .create_node(
                    "TEXT",
                    &page_id,
                    &NodePatch(vec![
                        NodeField::Text(Slot::Value(JsString::from(content))),
                        NodeField::Fontfamily(Slot::Value(JsString::from("Inter"))),
                        NodeField::Fontsize(Slot::Value(18.0)),
                    ]),
                )
                .expect("text node creates");
        }
        let nodes = collect_subtree_nodes(&graph, std::slice::from_ref(&page_id));
        assert_eq!(collect_characters(&nodes, "X"), "ABX");
        // `extra` is kept when the pages have no text nodes.
        assert_eq!(collect_characters(&[], "X"), "X");
    }

    #[test]
    fn prepare_pdf_fonts_sets_no_unavailable_reason_headless() {
        let (graph, page_id, node_id) = text_graph("Missing Family", 400.0, "Text");
        let spec = PdfPageSpec {
            page_id,
            node_ids: vec![node_id],
            label: None,
            clip: None,
        };
        let mut host = FontHost::new_empty().expect("empty host");
        let readiness = prepare_pdf_fonts(&mut host, &graph, &[spec]).expect("prepare");
        for face in &readiness.faces {
            assert_eq!(face.reason, None, "headless host sets no reason: {face:?}");
        }
    }

    #[test]
    fn pdf_font_faces_embeds_loaded_available_face_ignoring_a_reason() {
        let mut host = FontHost::new_empty().expect("empty host");
        host.load_bundled("Inter", "Regular")
            .expect("bundled loads");
        let status = FontReadiness {
            faithful: true,
            faces: vec![FaceReadiness {
                family: "Inter".to_owned(),
                style: "Regular".to_owned(),
                name: "Regular".to_owned(),
                status: ReadinessStatus::Available,
                source: Some("bundled"),
                substitute_family: None,
                reason: Some("unsupported-format"),
            }],
        };
        let faces = pdf_font_faces(&host, &status);
        assert_eq!(faces.len(), 1);
        // TS `pdfFontFaces` returns the loaded bytes first, so the reason only names a missing file.
        assert!(faces[0].data.is_some());
        assert_eq!(faces[0].missing, None);
    }

    #[test]
    fn prepare_pdf_fonts_loads_faces_and_builds_font_faces() {
        let (graph, page_id, node_id) = text_graph("Inter", 600.0, "Semibold");
        let spec = PdfPageSpec {
            page_id,
            node_ids: vec![node_id],
            label: None,
            clip: None,
        };
        let mut host = FontHost::new_empty().expect("empty host");
        let readiness = prepare_pdf_fonts(&mut host, &graph, &[spec]).expect("prepare");
        assert!(readiness.faithful);
        let faces = pdf_font_faces(&host, &readiness);
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].family, "Inter");
        assert_eq!(faces[0].style, "SemiBold");
        assert!(faces[0].data.is_some());
        assert!(fallback_file(&host, "Inter", "SemiBold", 0).is_some());
        assert!(fallback_file(&host, "Inter", "SemiBold", 1).is_none());
    }
}
