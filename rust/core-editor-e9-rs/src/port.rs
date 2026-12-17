//! The Rust port of `e9.ts` (slice E9a of the Core engine): the E1 parity driver of
//! `rust/shared/core-editor` (`driver.rs`) with the document IO operations of `core_editor::e9`
//! chained after E1's.

#![forbid(unsafe_code)]

use core_editor::driver::editor_ops;
use scene_graph::scene::Graph;
use sg_script::{Op, Script};

/// The id session the reader's `generateId()` calls mint in (`e9.ts`).
const PEN_ID_SESSION: u64 = 2;

fn ops(
    script: &mut Script,
    g: &mut Graph,
    name: &str,
    op: Op<'_>,
) -> Option<Result<String, String>> {
    editor_ops(script, g, name, op, Some(core_editor::e9::ops))
}

/// Port of `runEditorE9Script` (`e9.ts`).
pub fn run_editor_e9_script(script: String) -> Result<String, String> {
    pen::read::reset_script_state(PEN_ID_SESSION);
    core_editor::e9::reset_files();
    core_editor::e9::reset_deferred_reads();
    // `exportFigFile` reaches `withFigExportRuntime` (`canvas/text/shape.ts:217`): the driver
    // loads no fonts into the process font manager, so `shapeText` produces no glyphs
    // (`shapeText` returns null with an empty provider) and `settleFontDigestMap` has no digests.
    core_editor::e9::set_fig_export_runtime(Some(std::rc::Rc::new(
        core_editor::e9::FigExportRuntime {
            shape_text: Box::new(|_node: &scene_graph::types::SceneNode| None),
            font_digest_map: Box::new(|_graph: &Graph| core_editor::e9::FontDigestMap::new()),
        },
    )));
    let result = sg_script::run_graph_script_settling(&script, ops, |script, _, out| {
        core_editor::e9::settle_deferred_reads(script, out)
    });
    core_editor::e9::set_fig_export_runtime(None);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_reader_by_extension() {
        let script = r#"[{"op":"editorCreate"},{"op":"ioFind","kind":"reader","name":"a.FIG"}]"#;
        let out = run_editor_e9_script(script.into()).unwrap_or_default();
        assert!(out.contains(r#"{"ok":"fig"}"#), "{out}");
    }

    #[test]
    fn fig_patch_save_uses_the_empty_font_runtime() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use scene_graph::types::{JsString, NodeField, NodePatch, Slot};

        let mut next = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next}");
            next += 1;
            id
        })))
        .expect("graph creates");
        let page = graph.get_pages(false)[0].clone();
        graph
            .create_node(
                "TEXT",
                &page,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from("Unshaped"))),
                    NodeField::Fontfamily(Slot::Value(JsString::from("Inter"))),
                    NodeField::Fontsize(Slot::Value(18.0)),
                ]),
            )
            .expect("text node creates");
        let (bytes, _) = core_editor::e9::write_document_bytes_with_preview(
            &mut graph,
            "fig",
            None,
            Some(core_editor::e9::HeadlessThumbnail {
                png: core_editor::e9::png_with_size(1, 1),
                size: [1.0, 1.0],
                region: [0.0, 0.0, 0.0, 0.0],
            }),
            None,
            None,
            Some(core_editor::e9::FontDigestMap::new()),
        )
        .expect("archive writes");
        let data = pen::images::encode_base64(&bytes);
        let script = format!(
            r#"[{{"op":"editorCreate"}},{{"op":"figOpenPatchable","name":"a","data":"{data}"}},{{"op":"figPatchEdit","name":"a","ops":[{{"op":"addPage","name":"New"}}]}},{{"op":"figPatchSave","name":"a","reopen":false}}]"#
        );
        let out = run_editor_e9_script(script).expect("script runs");
        assert!(
            !out.contains("\"error\""),
            "figPatchSave shapes with the process runtime, not Unported: {out:.300}"
        );
    }
}
