//! PDF export (`packages/core/src/io/formats/pdf` at `003ed1ce49`) with jsPDF 4.2.1 and
//! svg2pdf.js 2.8.1 running in the ADR-019 sandbox (ADR-045).
//!
//! The split follows the decision: `plan.ts` (which PDF pages an export makes), `prepare.ts`'s
//! page SVG (the Rust SVG export), `document.ts`'s sizing, the first-page orientation and the
//! `addPage` calls, `fonts.ts`'s embedding decisions and the DOM `dom.ts` builds are all Rust. The
//! two third-party libraries draw the pages; the sandbox gets its clock and `Math.random` from
//! [`PdfExportOptions`], by default the values the TS recorder pins, so a recording replays byte
//! for byte. The pixels of an image are the host's work (`pixels.rs`).
//!
//! ```no_run
//! use core_pdf_export::{PdfMode, PdfPlanInput, plan_pdf_pages};
//! # fn main() {}
//! ```

#![forbid(unsafe_code)]

mod dom;
mod export;
mod fonts;
mod harness;
mod pixels;
mod plan;
mod prepare;

pub use export::{
    PDF_CLOCK_MILLIS, PDF_PINNED_RANDOM, PdfExportOptions, PdfExportResult, PdfPageOutput,
    PreparedPage, RefusedFace, export_graph_pdf, export_pdf_document, prepare_pages,
    prepare_pages_with_alias, render_pages_to_pdf, sandbox_source,
};
pub use fonts::{
    EmbeddedFace, PDF_FACE_UNSUPPORTED, PdfFontEmbedding, PdfFontFace, PdfFontFallback,
    PdfFontReport, PendingInstance, VariableFace, face_key, face_label, has_true_type_outlines,
    is_variable_font, plan_font_embedding,
};
pub use plan::{MAX_PDF_PAGES, PdfMode, PdfPageSpec, PdfPlanError, PdfPlanInput, plan_pdf_pages};
pub use prepare::{
    fallback_file, is_arabic_char, pdf_font_faces, pdf_written_characters, prepare_pdf_fonts,
};

/// The orientation jsPDF is told for a page: wider than tall is landscape (`export.ts:75`).
pub fn orientation_of(width: f64, height: f64) -> &'static str {
    if width > height {
        "landscape"
    } else {
        "portrait"
    }
}
