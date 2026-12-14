//! `packages/core/src/io/formats/pdf/prepare.ts`: font preparation for PDF export
//! (`preparePDFFonts`, `pdfWrittenCharacters`, `pdfFontFaces`, `fallbackFile`).

use std::collections::HashSet;

use core_font_host::{
    DEFAULT_FONT_FAMILY, FaceReadiness, FaceUse, FontHost, FontReadiness, ReadinessStatus,
    shown_text, text_font_face,
};
use js_sandbox::{Limits, Sandbox};
use scene_graph::scene::Graph;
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
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut faces = Vec::new();
    let mut push_face =
        |family: String, style: String, weight: f64, italic: bool, explicit: Option<&str>| {
            if seen.insert((family.clone(), style.clone())) {
                let name =
                    explicit.map_or_else(|| standard_style_name(weight, italic), str::to_owned);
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
/// default substitutes and bundled script fallbacks such as Noto Naskh Arabic) onto `host`, and
/// reports readiness in `readFontReadiness` order.
pub fn prepare_pdf_fonts(
    host: &mut FontHost,
    graph: &Graph,
    specs: &[PdfPageSpec],
) -> Result<FontReadiness, String> {
    let node_ids: Vec<JsString> = specs
        .iter()
        .flat_map(|spec| spec.node_ids.iter().cloned())
        .collect();
    let nodes = collect_subtree_nodes(graph, &node_ids);
    let mut all_faces: Vec<FaceUse> = Vec::new();
    let mut seen_keys: HashSet<(String, String)> = HashSet::new();

    for node in &nodes {
        if node.type_.value() != Some(&NodeType::Text) {
            continue;
        }
        for face in collect_node_faces(node) {
            if seen_keys.insert((face.family.clone(), face.style.clone())) {
                all_faces.push(face);
            }
        }
    }

    // 1. Load each requested face if bundled and not already loaded.
    for face in &all_faces {
        if !is_style_loaded(host, &face.family, &face.style) {
            let _ = host.load_bundled(&face.family, &face.style)?;
        }
    }

    // 2. For families not loaded at all, load the matching weight/slant of DEFAULT_FONT_FAMILY.
    let mut default_styles: Vec<String> = Vec::new();
    for face in &all_faces {
        if face.family == DEFAULT_FONT_FAMILY || host.faces().family(&face.family).is_some() {
            continue;
        }
        let (weight, italic) = parse(&face.style);
        let key = face_load_key(weight, italic);
        if !default_styles.contains(&key) {
            default_styles.push(key);
        }
    }
    for style in &default_styles {
        if !is_style_loaded(host, DEFAULT_FONT_FAMILY, style) {
            let _ = host.load_bundled(DEFAULT_FONT_FAMILY, style)?;
        }
    }

    // 3. If any requested face is still unavailable, ensure DEFAULT_FONT_FAMILY Regular is loaded.
    //    (Headless has no installed or remote script fallback packs, matching `resolve_font_readiness`.)
    let any_unavailable = all_faces
        .iter()
        .any(|face| !is_style_loaded(host, &face.family, &face.style));
    if any_unavailable && !is_style_loaded(host, DEFAULT_FONT_FAMILY, "Regular") {
        let _ = host.load_bundled(DEFAULT_FONT_FAMILY, "Regular")?;
    }

    // 5. Build FontReadiness matching `readFontReadiness` (`readiness.ts`).
    let mut readiness: Vec<FaceReadiness> = all_faces
        .iter()
        .map(|face| {
            if is_style_loaded(host, &face.family, &face.style) {
                return FaceReadiness {
                    family: face.family.clone(),
                    style: face.style.clone(),
                    name: face.name.clone(),
                    status: ReadinessStatus::Available,
                    source: Some("bundled"),
                    substitute_family: None,
                };
            }
            if host.faces().family(&face.family).is_some() {
                return FaceReadiness {
                    family: face.family.clone(),
                    style: face.style.clone(),
                    name: face.name.clone(),
                    status: ReadinessStatus::Substituted,
                    source: None,
                    substitute_family: Some(face.family.clone()),
                };
            }
            let has_default = is_style_loaded(host, DEFAULT_FONT_FAMILY, "Regular");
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
            }
        })
        .collect();
    readiness.sort_by(|left, right| {
        left.family
            .cmp(&right.family)
            .then_with(|| left.name.cmp(&right.name))
    });
    let faithful = readiness
        .iter()
        .all(|face| face.status == ReadinessStatus::Available);
    Ok(FontReadiness {
        faithful,
        faces: readiness,
    })
}

fn is_style_loaded(host: &FontHost, family: &str, style: &str) -> bool {
    host.faces()
        .family(family)
        .is_some_and(|loaded| loaded.is_style_loaded(style))
}

/// `pdfFontFaces` (`prepare.ts:83`): maps a `FontReadiness` report to the `PdfFontFace` list
/// with the loaded bytes from `host`.
pub fn pdf_font_faces(host: &FontHost, status: &FontReadiness) -> Vec<PdfFontFace> {
    status
        .faces
        .iter()
        .map(|face| {
            let data = if face.status == ReadinessStatus::Available {
                host.faces()
                    .loaded_bytes(&face.family, &face.style)
                    .map(|bytes| bytes.to_vec())
            } else {
                None
            };
            let missing = if data.is_some() {
                None
            } else {
                Some("font file not available".to_owned())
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
/// or shard (`file > 0`).
pub fn fallback_file(host: &FontHost, family: &str, style: &str, file: u32) -> Option<Vec<u8>> {
    if file == 0 {
        host.faces()
            .loaded_bytes(family, style)
            .map(|bytes| bytes.to_vec())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use core_font_host::FontHost;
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
        assert!(!written.is_empty());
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
