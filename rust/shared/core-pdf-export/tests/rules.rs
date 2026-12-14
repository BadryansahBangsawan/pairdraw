//! The glue's rules: the page plan's errors, the page orientation, and the font embedding
//! decisions (`plan.ts`, `export.ts`, `fonts.ts`).

use core_pdf_export::{
    MAX_PDF_PAGES, PdfFontFace, PdfMode, PdfPlanError, PdfPlanInput, face_key, face_label,
    has_true_type_outlines, is_variable_font, orientation_of, plan_font_embedding, plan_pdf_pages,
};
use scene_graph::scene::{Graph, IdGen};
use scene_graph::types::JsString;

fn graph() -> Graph {
    let next = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let generator: IdGen = std::rc::Rc::new(std::cell::RefCell::new(move |_: &Graph| {
        let value = next.get() + 1;
        next.set(value);
        format!("1:{value}")
    }));
    Graph::new(generator).expect("graph")
}

fn sfnt(version: u32, tables: &[&[u8; 4]]) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&version.to_be_bytes());
    data.extend_from_slice(&(tables.len() as u16).to_be_bytes());
    data.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    let mut offset = 12 + 16 * tables.len();
    for tag in tables {
        data.extend_from_slice(*tag);
        data.extend_from_slice(&[0, 0, 0, 0]);
        data.extend_from_slice(&(offset as u32).to_be_bytes());
        data.extend_from_slice(&4u32.to_be_bytes());
        offset += 4;
    }
    data.extend(std::iter::repeat_n(0u8, 4 * tables.len()));
    data
}

#[test]
fn orientation_is_landscape_only_when_wider() {
    assert_eq!(orientation_of(200.0, 100.0), "landscape");
    assert_eq!(orientation_of(100.0, 200.0), "portrait");
    assert_eq!(orientation_of(100.0, 100.0), "portrait");
    assert_eq!(orientation_of(0.5, 0.25), "landscape");
}

#[test]
fn empty_graph_exports_nothing() {
    let graph = graph();
    let input = PdfPlanInput {
        mode: PdfMode::Single,
        ids: None,
        page_ids: None,
        current_page_id: JsString::from("missing"),
    };
    let error = plan_pdf_pages(&graph, &input).expect_err("no visible nodes");
    assert_eq!(error, PdfPlanError("No visible nodes to export".to_owned()));
    assert_eq!(MAX_PDF_PAGES, 200);
}

#[test]
fn unknown_frame_fails_with_its_id() {
    let graph = graph();
    let page = graph.get_pages(false)[0].clone();
    let input = PdfPlanInput {
        mode: PdfMode::Frames,
        ids: Some(vec![JsString::from("9:9")]),
        page_ids: None,
        current_page_id: page,
    };
    let error = plan_pdf_pages(&graph, &input).expect_err("missing node");
    assert_eq!(error.0, "Node \"9:9\" not found");
}

#[test]
fn truetype_outlines_follow_the_sfnt_version() {
    assert!(has_true_type_outlines(&sfnt(0x0001_0000, &[])));
    assert!(has_true_type_outlines(&sfnt(0x7472_7565, &[])));
    assert!(
        !has_true_type_outlines(&sfnt(0x4f54_544f, &[])),
        "CFF is not embeddable"
    );
    assert!(
        !has_true_type_outlines(&sfnt(0x774f_4646, &[])),
        "WOFF is not embeddable"
    );
    assert!(!has_true_type_outlines(&[0, 1, 0, 0]));
}

#[test]
fn variable_fonts_have_an_fvar_table() {
    assert!(is_variable_font(&sfnt(0x0001_0000, &[b"fvar"])));
    assert!(is_variable_font(&sfnt(0x0001_0000, &[b"glyf", b"fvar"])));
    assert!(!is_variable_font(&sfnt(0x0001_0000, &[b"glyf", b"head"])));
    assert!(!is_variable_font(&sfnt(0x0001_0000, &[b"fvar"])[..12]));
}

fn face(family: &str, style: &str, file: u32, data: Option<Vec<u8>>) -> PdfFontFace {
    PdfFontFace {
        family: family.to_owned(),
        style: style.to_owned(),
        file,
        data,
        missing: None,
    }
}

#[test]
fn faces_get_alias_names_in_plan_order() {
    let static_ttf = sfnt(0x0001_0000, &[b"glyf"]);
    let embedding = plan_font_embedding(&[
        face("Inter", "Regular", 0, Some(static_ttf.clone())),
        face("Inter", "Bold", 0, Some(static_ttf.clone())),
    ]);
    assert_eq!(embedding.faces.len(), 2);
    assert_eq!(embedding.faces[0].alias, "EmbeddedFont0");
    assert_eq!(embedding.faces[1].alias, "EmbeddedFont1");
    assert_eq!(embedding.faces[0].key, face_key("Inter", "Regular", 0));
    assert_eq!(
        embedding.alias_of("Inter", "Bold", 0).as_deref(),
        Some("EmbeddedFont1")
    );
    assert_eq!(embedding.alias_of("Inter", "Bold", 1), None);
}

#[test]
fn a_missing_or_unembeddable_file_falls_back() {
    let mut missing = face("Inter", "Regular", 0, None);
    missing.missing = Some("font file not available".to_owned());
    let embedding = plan_font_embedding(&[
        missing,
        face("Inter", "Bold", 0, None),
        face("Mono", "Regular", 0, Some(sfnt(0x4f54_544f, &[]))),
    ]);
    assert!(embedding.faces.is_empty());
    assert_eq!(embedding.report.fallback.len(), 3);
    assert_eq!(
        embedding.report.fallback[0].reason,
        "font file not available"
    );
    assert_eq!(
        embedding.report.fallback[1].reason,
        "font file not available"
    );
    assert_eq!(embedding.report.fallback[2].face, "Mono Regular");
    assert_eq!(
        embedding.report.fallback[2].reason,
        core_pdf_export::PDF_FACE_UNSUPPORTED
    );
}

#[test]
fn a_variable_face_waits_for_its_instance_cut() {
    let variable = sfnt(0x0001_0000, &[b"glyf", b"fvar"]);
    let embedding = plan_font_embedding(&[face("Inter", "Regular", 0, Some(variable))]);
    assert!(embedding.faces.is_empty());
    assert!(
        embedding
            .variable
            .contains_key(&face_key("Inter", "Regular", 0))
    );
    assert!(embedding.report.fallback.is_empty());
}

#[test]
fn a_refused_face_is_reported_as_a_fallback() {
    let static_ttf = sfnt(0x0001_0000, &[b"glyf"]);
    let mut embedding = plan_font_embedding(&[face("Inter", "Regular", 0, Some(static_ttf))]);
    embedding.drop_refused("EmbeddedFont0", "Unable to look up font label");
    assert!(embedding.faces.is_empty());
    assert_eq!(embedding.report.fallback.len(), 1);
    assert_eq!(embedding.report.fallback[0].face, "Inter Regular");
    assert_eq!(
        embedding.report.fallback[0].reason,
        "Unable to look up font label"
    );
}

#[test]
fn shards_are_named_by_their_place() {
    assert_eq!(face_label("Inter", "Regular", 0), "Inter Regular");
    assert_eq!(face_label("Inter", "Regular", 1), "Inter Regular (file 2)");
    assert_eq!(face_key("Inter", "Regular", 2), "Inter\u{0}Regular\u{0}2");
}
