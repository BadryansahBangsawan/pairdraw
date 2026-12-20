//! Paste orchestration of `src/app/editor/clipboard/paste/**`: content routing (`content.ts`),
//! paste points (`point.ts`), code paste (`code.ts`), web paste (`web.ts`) and the import question
//! (`import-prompt.ts`).

use serde_json::{Map, Value};

use crate::detect::{CodeDetection, detect_code, detect_mermaid_diagram, is_svg_markup};
use crate::html::is_layer_clipboard_html;
use crate::memory::ClipboardMemory;
use crate::notice::{CodeReport, NoticeKind, NoticeSink, error, info, warning};
use crate::seams::{
    ClipboardHost, Flow, ImportPrompt, ImportPromptState, Json, PendingPaste, Thrown, Vector,
};

/// What a [`CodeBuilder`] drew: the source graph handle, its report and the first page's top-level
/// layers.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltCode {
    /// Opaque handle of the built `SceneGraph`, passed back to `editor.pasteCode`.
    pub graph: Json,
    /// The `ReadCodeReport` the reader produced.
    pub report: Json,
    /// `layers.graph.getPages().at(0).childIds`: empty when there is no page or it draws nothing.
    pub first_page_children: Vec<String>,
}

/// What a code paste's builder can refuse: a source past the size the reader takes
/// (`CodeTooLargeError`) and any other failure (unreadable source, which falls back to text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeBuildError {
    TooLarge,
    Other,
}

/// How the host builds layers from pasted code (`buildCodeLayers` from
/// `src/app/code/code-styler.ts`, using the document's tokens).
pub trait CodeBuilder {
    fn build(&mut self, code: &str, kind: &str) -> Result<BuiltCode, CodeBuildError>;
}

/// The result of `editor.pasteCode(graph, report, point)`.
#[derive(Clone, Debug, PartialEq)]
pub struct CodePasteResult {
    pub ids: Vec<String>,
    pub report: Json,
}

/// A web capture read from clipboard HTML (`readWebCaptureClipboard`).
#[derive(Clone, Debug, PartialEq)]
pub enum WebCaptureRead {
    None,
    Invalid,
    TooLarge,
    UnsupportedVersion,
    Capture(WebCaptureInfo),
}

/// The parts of a capture `pasteWebClipboardHTML` uses.
#[derive(Clone, Debug, PartialEq)]
pub struct WebCaptureInfo {
    /// `capture.source.title`.
    pub title: String,
    /// `capture.truncated`.
    pub truncated: bool,
    /// `webCaptureDesignDocument(capture)`.
    pub document: Json,
}

/// `@pairdraw/web-capture`'s clipboard reading, sanitizing and styling as the host supplies it.
pub trait WebClipboardSupport {
    /// `readWebCaptureClipboard(html)`; `None` when the HTML holds no capture marker.
    fn read_capture(&mut self, html: &str) -> Result<WebCaptureRead, Thrown>;
    /// `sanitizeWebHTML` then `hasWebContent` then the host's styler: `None` when the HTML draws
    /// nothing, `Some(document)` when it styles to a design document.
    fn style_html(&mut self, html: &str) -> Result<Option<Json>, Thrown>;
}

/// JS truthiness for the JSON values the TS code tests (`if (snapshot.properties)`,
/// `if (!html)`).
pub(crate) fn js_truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

/// `clipboardImportHasDependencies(plan)` (`packages/core/src/editor/clipboard/conflicts.ts:168`).
#[must_use]
pub fn clipboard_import_has_dependencies(plan: &Json) -> bool {
    let non_empty = |key: &str| {
        plan.get(key)
            .and_then(Value::as_array)
            .is_some_and(|items| !items.is_empty())
    };
    non_empty("collections") || non_empty("styles")
}

/// `pastePoint(editor, cursorPos)` (`paste/point.ts:5`): the cursor, else the middle of the canvas
/// through the viewport's pan and zoom.
#[must_use]
pub fn paste_point(host: &dyn ClipboardHost, cursor: Option<Vector>) -> Vector {
    if let Some(cursor) = cursor {
        return cursor;
    }
    let middle = host.viewport_center();
    let (pan_x, pan_y, zoom) = host.viewport_transform();
    Vector {
        x: (middle.x - pan_x) / zoom,
        y: (middle.y - pan_y) / zoom,
    }
}

/// The outcome of `chooseClipboardImport(graph, snapshot)`.
#[derive(Clone, Debug, PartialEq)]
pub enum ImportDecision {
    /// Nothing to ask (a copy from the same document, or no variables or styles).
    NoQuestion,
    /// The question the dialog shows; its answer resolves the pending paste.
    Asked { prompt: ImportPrompt },
}

/// `chooseClipboardImport(graph, snapshot)` (`paste/import-prompt.ts:44`): asks how a snapshot
/// from another document pastes, when it brings variables or styles to ask about.
pub fn choose_clipboard_import(
    host: &dyn ClipboardHost,
    snapshot: &Json,
    prompts: &mut ImportPromptState,
) -> Result<ImportDecision, Thrown> {
    let plan = host.plan_clipboard_import(snapshot)?;
    if !clipboard_import_has_dependencies(&plan) {
        return Ok(ImportDecision::NoQuestion);
    }
    let (prompt, _cancelled) = prompts.request(plan);
    Ok(ImportDecision::Asked { prompt })
}

/// `pasteClipboardHTML(editor, html, cursorPos, options)` (`paste/content.ts:20`).
///
/// Returns [`Flow::NeedsImport`] when a snapshot from another document brings variables or styles
/// to ask about; answer the question with [`ImportPromptState::answer`] and pass the pending paste
/// to [`resume_paste`] with the choice (or `None` when cancelled).
#[expect(
    clippy::too_many_arguments,
    reason = "the seams and inputs of pasteClipboardHTML(editor, html, cursorPos, options)"
)]
pub fn paste_clipboard_html(
    host: &mut dyn ClipboardHost,
    memory: &ClipboardMemory<Json>,
    web: &mut dyn WebClipboardSupport,
    notices: &mut dyn NoticeSink,
    prompts: &mut ImportPromptState,
    html: &str,
    cursor: Option<Vector>,
    options: &Json,
) -> Result<Flow<()>, Thrown> {
    let Some(snapshot) = memory.matching_snapshot(html) else {
        if !is_layer_clipboard_html(html)
            && paste_web_clipboard_html(host, web, notices, html, cursor)
        {
            return Ok(Flow::Done(()));
        }
        host.paste_from_html(html, cursor, options)?;
        return Ok(Flow::Done(()));
    };
    // Copy properties marks a snapshot Paste skips, so it never asks about one.
    if !js_truthy(snapshot.get("properties")) {
        match choose_clipboard_import(host, &snapshot, prompts)? {
            ImportDecision::NoQuestion => {}
            ImportDecision::Asked { prompt } => {
                return Ok(Flow::NeedsImport {
                    prompt,
                    pending: Box::new(PendingPaste {
                        snapshot,
                        cursor,
                        options: options.clone(),
                    }),
                });
            }
        }
    }
    host.paste_snapshot(&snapshot, cursor, options)?;
    Ok(Flow::Done(()))
}

/// Adds the import choice to the paste options (`{ ...options, dependencies }`).
fn with_dependencies(options: &Json, choice: Json) -> Json {
    let mut map = match options {
        Value::Object(map) => map.clone(),
        _ => Map::new(),
    };
    map.insert("dependencies".into(), choice);
    Value::Object(map)
}

/// Finishes a snapshot paste that paused on the import question. A `None` choice cancels it and
/// pastes nothing, as `answerClipboardImport(null)` does.
pub fn resume_paste(
    host: &mut dyn ClipboardHost,
    pending: &PendingPaste,
    choice: Option<Json>,
) -> Result<(), Thrown> {
    let Some(choice) = choice else {
        return Ok(());
    };
    let options = with_dependencies(&pending.options, choice);
    host.paste_snapshot(&pending.snapshot, pending.cursor, &options)
}

/// `pasteSVGText` (`paste/content.ts:44`).
fn paste_svg_text(
    host: &mut dyn ClipboardHost,
    text: &str,
    cursor: Option<Vector>,
) -> Result<bool, Thrown> {
    if !is_svg_markup(text) {
        return Ok(false);
    }
    let at = paste_point(host, cursor);
    host.paste_svg(text, at.x, at.y)
}

/// `pasteMermaidText` (`paste/content.ts:65`): a flowchart pastes as FigJam layers; a flowchart
/// Mermaid cannot read reports why, its first line being Mermaid's summary.
fn paste_mermaid_text(
    host: &mut dyn ClipboardHost,
    notices: &mut dyn NoticeSink,
    text: &str,
    cursor: Option<Vector>,
) -> Result<bool, Thrown> {
    if detect_mermaid_diagram(text).is_none() {
        return Ok(false);
    }
    let at = paste_point(host, cursor);
    match host.paste_mermaid(text, at.x, at.y) {
        Ok(pasted) => Ok(pasted),
        Err(thrown) => {
            let reason = if thrown.is_error {
                thrown.message.split('\n').next().unwrap_or("").to_owned()
            } else {
                String::new()
            };
            error(notices, NoticeKind::MermaidPasteFailed { error: reason });
            Ok(true)
        }
    }
}

/// `isCodeText(text)` (`paste/code.ts:27`): pasted text is JSX or HTML markup.
#[must_use]
pub fn is_code_text(text: &str) -> bool {
    matches!(
        detect_code(text),
        Some(CodeDetection::Jsx | CodeDetection::Html)
    )
}

/// `isCodePasteText(text)` (`paste/code.ts:32`): a paste would route to the code path, including
/// source it only refuses by size.
#[must_use]
pub fn is_code_paste_text(text: &str) -> bool {
    detect_code(text).is_some()
}

/// `pasteCodeText(editor, text, cursorPos, options)` (`paste/code.ts:43`): paste JSX, TSX or HTML
/// source as editable layers. `force` reads any text as markup, the way the menu's Paste as code
/// does.
pub fn paste_code_text(
    host: &mut dyn ClipboardHost,
    builder: &mut dyn CodeBuilder,
    notices: &mut dyn NoticeSink,
    text: &str,
    cursor: Option<Vector>,
    force: bool,
) -> Result<bool, Thrown> {
    let detection = detect_code(text);
    if detection == Some(CodeDetection::TooLarge) {
        error(notices, NoticeKind::CodePasteTooLarge);
        return Ok(true);
    }
    let kind = match detection {
        Some(CodeDetection::Jsx) => "jsx",
        Some(CodeDetection::Html) => "html",
        Some(CodeDetection::TooLarge) => unreachable!("handled above"),
        None if force => "html",
        None => return Ok(false),
    };
    let layers = match builder.build(text, kind) {
        Ok(layers) => layers,
        Err(CodeBuildError::TooLarge) => {
            error(notices, NoticeKind::CodePasteTooLarge);
            return Ok(true);
        }
        Err(CodeBuildError::Other) => return Ok(false),
    };
    if layers.first_page_children.is_empty() {
        return Ok(false);
    }
    let at = paste_point(host, cursor);
    let result = host.paste_code(&layers.graph, &layers.report, at)?;
    if result.ids.is_empty() {
        return Ok(false);
    }
    info(
        notices,
        NoticeKind::CodePaste {
            report: CodeReport::from_json(&result.report),
        },
    );
    Ok(true)
}

/// `isLayerText(text)` (`paste/content.ts:54`): pasted text becomes layers of its own, as SVG
/// markup, a Mermaid diagram, and pasted JSX or HTML source do.
#[must_use]
pub fn is_layer_text(text: &str) -> bool {
    is_svg_markup(text) || detect_mermaid_diagram(text).is_some() || is_code_paste_text(text)
}

/// `pasteLayerText(editor, text, cursorPos, options)` (`paste/content.ts:74`).
pub fn paste_layer_text(
    host: &mut dyn ClipboardHost,
    builder: &mut dyn CodeBuilder,
    notices: &mut dyn NoticeSink,
    text: &str,
    cursor: Option<Vector>,
    force: bool,
) -> Result<bool, Thrown> {
    if paste_svg_text(host, text, cursor)? {
        return Ok(true);
    }
    if paste_mermaid_text(host, notices, text, cursor)? {
        return Ok(true);
    }
    paste_code_text(host, builder, notices, text, cursor, force)
}

/// `pasteTextOrLayer(editor, text, cursorPos, options)` (`paste/content.ts:86`): markup that draws
/// layers of its own, or any other text as a text layer holding it; false when the text is blank.
pub fn paste_text_or_layer(
    host: &mut dyn ClipboardHost,
    builder: &mut dyn CodeBuilder,
    notices: &mut dyn NoticeSink,
    text: &str,
    cursor: Option<Vector>,
    force: bool,
) -> Result<bool, Thrown> {
    if paste_layer_text(host, builder, notices, text, cursor, force)? {
        return Ok(true);
    }
    host.paste_plain_text(text, cursor.map(|v| v.x), cursor.map(|v| v.y))
}

/// `pasteWebClipboardHTML(editor, html, cursorPos, style)` (`paste/web.ts:20`): a capture from
/// the extension or a capturer SDK pastes as it was captured; any other page fragment is
/// sanitized and styled. False when the HTML draws nothing, so other paste handlers may try it.
pub fn paste_web_clipboard_html(
    host: &mut dyn ClipboardHost,
    web: &mut dyn WebClipboardSupport,
    notices: &mut dyn NoticeSink,
    html: &str,
    cursor: Option<Vector>,
) -> bool {
    let fail = |notices: &mut dyn NoticeSink, thrown: Thrown| {
        error(
            notices,
            NoticeKind::WebPasteFailed {
                error: thrown.reason().to_owned(),
            },
        );
        true
    };
    let read = match web.read_capture(html) {
        Ok(read) => read,
        Err(thrown) => return fail(notices, thrown),
    };
    match read {
        WebCaptureRead::Invalid | WebCaptureRead::TooLarge => {
            error(notices, NoticeKind::WebCaptureUnreadable);
            true
        }
        WebCaptureRead::UnsupportedVersion => {
            error(notices, NoticeKind::WebCaptureNewer);
            true
        }
        WebCaptureRead::Capture(capture) => {
            match host.paste_styled_document(&capture.document, cursor, Some(&capture.title)) {
                Ok(created) => {
                    if capture.truncated && !created.is_empty() {
                        warning(notices, NoticeKind::WebCaptureTruncated);
                    }
                    !created.is_empty()
                }
                Err(thrown) => fail(notices, thrown),
            }
        }
        WebCaptureRead::None => match web.style_html(html) {
            Ok(None) => false,
            Ok(Some(styled)) => match host.paste_styled_document(&styled, cursor, None) {
                Ok(created) => !created.is_empty(),
                Err(thrown) => fail(notices, thrown),
            },
            Err(thrown) => fail(notices, thrown),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notice::Notice;
    use crate::seams::ImportAnswered;
    use serde_json::json;

    #[test]
    fn detects_dependencies_and_truthiness() {
        assert!(!clipboard_import_has_dependencies(
            &json!({"collections": [], "styles": []})
        ));
        assert!(clipboard_import_has_dependencies(
            &json!({"collections": [{}], "styles": []})
        ));
        assert!(clipboard_import_has_dependencies(
            &json!({"collections": [], "styles": [{}]})
        ));
        assert!(!js_truthy(None));
        assert!(js_truthy(Some(&json!(true))));
        assert!(js_truthy(Some(&json!({}))));
    }

    #[test]
    fn prompts_cancel_the_earlier_question() {
        let mut prompts = ImportPromptState::new();
        let (first, cancelled) = prompts.request(json!({"collections": [], "styles": []}));
        assert_eq!(cancelled, None);
        assert_eq!(prompts.prompt(), Some(&first));
        let (second, cancelled) = prompts.request(json!({"collections": [], "styles": []}));
        assert_eq!(
            cancelled,
            Some(ImportAnswered {
                id: first.id,
                choice: None
            })
        );
        assert_eq!(second.id, first.id + 1);
        assert_eq!(
            prompts.answer(Some(json!({"mode": "as-is"}))),
            Some(ImportAnswered {
                id: second.id,
                choice: Some(json!({"mode": "as-is"}))
            })
        );
        assert_eq!(prompts.answer(Some(json!({"mode": "import"}))), None);
    }

    #[test]
    fn detects_code_routing() {
        assert!(is_code_text("<div className=\"a\">x</div>"));
        assert!(!is_code_text("prose"));
        let huge = format!("<div class=\"p-4\">{}</div>", "x".repeat(210_000));
        assert!(is_code_paste_text(&huge));
        assert!(is_layer_text(&huge));
        let note = "hi";
        assert!(!is_layer_text(note));
    }

    #[test]
    fn builds_import_prompt_message() {
        let notice = Notice::new(
            crate::notice::NoticeLevel::Info,
            NoticeKind::CodePaste {
                report: CodeReport::from_json(&json!({
                    "layers": 2,
                    "componentsAsFrames": 1,
                    "placeholders": 0,
                    "droppedProps": 1,
                    "variantsStripped": 2,
                    "tokensBound": 3,
                    "imagesAsPlaceholders": 1
                })),
            },
        );
        assert_eq!(
            notice.message_en(),
            "Pasted 2 layers · 1 components as frames · 3 dropped · 3 tokens bound · 1 images as placeholders"
        );
    }
}
