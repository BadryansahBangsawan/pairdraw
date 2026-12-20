//! Clipboard copy, paste and Figma/HTML/SVG/code/image resolution for the native Pairdraw app
//! (milestone 4, slice U6, logic part).
//!
//! Plain library crate (ADR-026): no Slint, no Skia, no bindings. Every rule follows the TS app's
//! `src/app/editor/clipboard/**` at `003ed1ce49`; the pure parts and the orchestration over seams
//! are proven by `diff` through `rust/app-clipboard-rs`.
//!
//! OS services (the system clipboard, PNG writes) are behind [`OsClipboard`]; editor and store
//! actions behind [`ClipboardHost`]; the web-capture reader/styler behind [`WebClipboardSupport`];
//! the code paste builder behind [`CodeBuilder`]. The rules that read shared ports reuse them:
//! image hashes from `sg-images`, SVG markup through `xmldom`, Mermaid detection from `mermaid`,
//! and code detection ported here (the full `detectCode`, which `core-code-format` only exposes
//! as `detectCodeText`).
//!
//! The web browser clipboard flow (`system/browser.ts`) is dropped with the web build (ADR-003);
//! the desktop flow (`system/tauri.ts`) is ported as [`ClipboardApp::copy`] and
//! [`ClipboardApp::paste`].

#![forbid(unsafe_code)]

pub mod detect;
pub mod figma_images;
pub mod html;
pub mod memory;
pub mod notice;
pub mod paste;
pub mod seams;
pub mod system;

pub use detect::{CodeDetection, detect_code, detect_mermaid_diagram, is_svg_markup};
pub use figma_images::{
    FetchRequest, FetchResponse, FigmaFetcher, IMAGE_FETCH_CONCURRENCY, IMAGE_FETCH_TIMEOUT_MS,
    image_urls_from_batch_response, resolve_figma_clipboard_images,
};
pub use html::{
    figma_clipboard_payload, has_web_capture_clipboard_marker, is_design_clipboard_html,
    is_layer_clipboard_html,
};
pub use memory::{ClipboardMemory, ClipboardPayload};
pub use notice::{
    CodeReport, Notice, NoticeKind, NoticeLevel, NoticeSink, format_count_en,
    report_nothing_to_copy,
};
pub use paste::{
    BuiltCode, CodeBuildError, CodeBuilder, CodePasteResult, ImportDecision, WebCaptureInfo,
    WebCaptureRead, WebClipboardSupport, choose_clipboard_import,
    clipboard_import_has_dependencies, is_code_paste_text, is_code_text, is_layer_text,
    paste_clipboard_html, paste_code_text, paste_layer_text, paste_point, paste_text_or_layer,
    paste_web_clipboard_html, resume_paste,
};
pub use seams::{
    ClipboardHost, ClipboardImport, Flow, ImportAnswered, ImportPrompt, ImportPromptState, Json,
    OsClipboard, PasteOptions, PendingPaste, Thrown, Vector,
};
pub use system::{
    ClipboardApp, ClipboardCommand, NativeClipboard, SystemClipboard, SystemClipboardKind,
    execute_clipboard_command, handle_clipboard_images_missing,
    handle_clipboard_pattern_sources_missing, notify_clipboard_image_resolution,
    notify_missing_pattern_sources, resolve_system_clipboard,
};
