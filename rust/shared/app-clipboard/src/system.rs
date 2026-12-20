//! The desktop system clipboard flows of `src/app/editor/clipboard/**`: `system/tauri.ts`,
//! `system/index.ts`, `read.ts` (desktop branch), `properties.ts`, `replace.ts`, `png.ts` (desktop
//! branch), `text.ts` (desktop branch) and `notifications.ts`.
//!
//! The web browser clipboard flow (`system/browser.ts` and the browser branches of `read.ts`,
//! `png.ts` and `text.ts`) belongs to the web build dropped by ADR-003; the native app uses the
//! desktop flow, which is ported here.

use serde_json::{Value, json};

use crate::html::is_design_clipboard_html;
use crate::memory::{ClipboardMemory, ClipboardPayload};
use crate::notice::{NoticeKind, NoticeSink, error, info, report_nothing_to_copy, warning};
use crate::paste::{
    CodeBuilder, WebClipboardSupport, js_truthy, paste_clipboard_html, paste_layer_text,
    paste_text_or_layer, resume_paste,
};
use crate::seams::{
    ClipboardHost, Flow, ImportPromptState, Json, OsClipboard, PendingPaste, Thrown, Vector,
};

/// The clipboard commands shortcuts issue (`system/index.ts`'s `executeClipboardCommand`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardCommand {
    Copy,
    Cut,
    Paste,
}

/// What `resolveSystemClipboard()` picks (`system/index.ts:10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemClipboardKind {
    Tauri,
    Browser,
}

/// `resolveSystemClipboard()`: the desktop clipboard in the Tauri app, the browser clipboard in
/// the (dropped, ADR-003) web build.
#[must_use]
pub fn resolve_system_clipboard(is_tauri: bool) -> SystemClipboardKind {
    if is_tauri {
        SystemClipboardKind::Tauri
    } else {
        SystemClipboardKind::Browser
    }
}

/// `SystemClipboard` (`system/types.ts:9`): `executeClipboardCommand`'s clipboard.
pub trait SystemClipboard {
    fn copy(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        options: Option<&Json>,
    ) -> Result<bool, Thrown>;
    fn paste(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        cursor: Option<Vector>,
    ) -> Result<Flow<bool>, Thrown>;
}

/// `executeClipboardCommand(store, command, cursorPos, clipboard)` (`system/index.ts:18`): copy,
/// cut (copy, then delete the selection if it did not change) or paste.
pub fn execute_clipboard_command(
    host: &mut dyn ClipboardHost,
    notices: &mut dyn NoticeSink,
    command: ClipboardCommand,
    cursor: Option<Vector>,
    clipboard: &mut dyn SystemClipboard,
) -> Result<Flow<bool>, Thrown> {
    match command {
        ClipboardCommand::Copy => Ok(Flow::Done(clipboard.copy(host, notices, None)?)),
        ClipboardCommand::Cut => {
            let selected = host.selected_ids();
            let copied = clipboard.copy(host, notices, None)?;
            if !copied {
                return Ok(Flow::Done(false));
            }
            let after = host.selected_ids();
            let unchanged = selected.len() == after.len()
                && selected
                    .iter()
                    .all(|id| after.iter().any(|other| other == id));
            if !unchanged {
                return Ok(Flow::Done(false));
            }
            host.delete_selected();
            Ok(Flow::Done(true))
        }
        ClipboardCommand::Paste => clipboard.paste(host, notices, cursor),
    }
}

/// The app's clipboard state: the last copy kept for fallback and the pending import question.
#[derive(Clone, Debug, Default)]
pub struct ClipboardApp {
    pub memory: ClipboardMemory<Json>,
    pub prompts: ImportPromptState,
}

fn payload_parts(payload: &Json) -> ClipboardPayload<Json> {
    let html = payload
        .get("html")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let plain_text = payload
        .get("plainText")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let snapshot = match payload.get("snapshot") {
        Some(value) if js_truthy(Some(value)) => Some(value.clone()),
        _ => None,
    };
    ClipboardPayload {
        html,
        plain_text,
        snapshot,
    }
}

impl ClipboardApp {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `readClipboardHTML()` (`read.ts:21`), desktop branch: the design layers on the system
    /// clipboard, or the last copy made here when it cannot be read.
    pub fn read_clipboard_html(&self, os: &mut dyn OsClipboard) -> Option<String> {
        match os.read_text() {
            Ok(text) => {
                let text = text.unwrap_or_default();
                if is_design_clipboard_html(&text) {
                    return Some(text);
                }
                let memory = self.memory.get_html(Some(&text));
                (!memory.is_empty() && is_design_clipboard_html(&memory)).then_some(memory)
            }
            Err(_) => {
                let memory = self.memory.get_html(None);
                (!memory.is_empty() && is_design_clipboard_html(&memory)).then_some(memory)
            }
        }
    }

    /// `readClipboardText()` (`read.ts:60`), desktop branch: the system clipboard's plain text.
    pub fn read_clipboard_text(&self, os: &mut dyn OsClipboard) -> Option<String> {
        os.read_text().ok().flatten()
    }

    /// `tauriSystemClipboard.copy(store, options)` (`system/tauri.ts:19`): prepares the payload,
    /// writes HTML (or plain text), keeps it in memory, and reports false on any failure.
    pub fn copy(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        options: Option<&Json>,
        os: &mut dyn OsClipboard,
    ) -> bool {
        let _ = notices;
        let Ok(payload) = host.prepare_copy(options) else {
            return false;
        };
        let parts = payload_parts(&payload);
        if parts.html.is_empty() && parts.plain_text.is_empty() {
            return false;
        }
        if !parts.html.is_empty() {
            if os.write_html(&parts.html, &parts.plain_text).is_err() {
                return false;
            }
            self.memory.set_payload(parts);
            true
        } else {
            if os.write_text(&parts.plain_text).is_err() {
                return false;
            }
            self.memory.clear();
            true
        }
    }

    /// `pasteClipboardHTML` with this app's memory and prompt state.
    pub fn paste_clipboard_html(
        &mut self,
        host: &mut dyn ClipboardHost,
        web: &mut dyn WebClipboardSupport,
        notices: &mut dyn NoticeSink,
        html: &str,
        cursor: Option<Vector>,
        options: &Json,
    ) -> Result<Flow<()>, Thrown> {
        paste_clipboard_html(
            host,
            &self.memory,
            web,
            notices,
            &mut self.prompts,
            html,
            cursor,
            options,
        )
    }

    /// `pasteLayerText` with this app's seams.
    pub fn paste_layer_text(
        &mut self,
        host: &mut dyn ClipboardHost,
        builder: &mut dyn CodeBuilder,
        notices: &mut dyn NoticeSink,
        text: &str,
        cursor: Option<Vector>,
        force: bool,
    ) -> Result<bool, Thrown> {
        paste_layer_text(host, builder, notices, text, cursor, force)
    }

    /// `pasteTextOrLayer` with this app's seams.
    pub fn paste_text_or_layer(
        &mut self,
        host: &mut dyn ClipboardHost,
        builder: &mut dyn CodeBuilder,
        notices: &mut dyn NoticeSink,
        text: &str,
        cursor: Option<Vector>,
        force: bool,
    ) -> Result<bool, Thrown> {
        paste_text_or_layer(host, builder, notices, text, cursor, force)
    }

    /// `tauriSystemClipboard.paste(store, cursorPos)` (`system/tauri.ts:44`): a design from the
    /// system clipboard or the remembered copy, or pasted text as layers then text. Failures are
    /// reported false, as the TS catch does.
    pub fn paste(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        cursor: Option<Vector>,
        os: &mut dyn OsClipboard,
        web: &mut dyn WebClipboardSupport,
        builder: &mut dyn CodeBuilder,
    ) -> Flow<bool> {
        match self.paste_inner(host, notices, cursor, os, web, builder) {
            Ok(flow) => flow,
            Err(_) => Flow::Done(false),
        }
    }

    fn paste_inner(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        cursor: Option<Vector>,
        os: &mut dyn OsClipboard,
        web: &mut dyn WebClipboardSupport,
        builder: &mut dyn CodeBuilder,
    ) -> Result<Flow<bool>, Thrown> {
        let Ok(text) = os.read_text() else {
            return Ok(Flow::Done(false));
        };
        if let Some(text) = &text
            && is_design_clipboard_html(text)
        {
            let flow = self.paste_clipboard_html(host, web, notices, text, cursor, &json!({}))?;
            return Ok(flow.map(|_| true));
        }
        if let Some(text) = &text
            && paste_layer_text(host, builder, notices, text, cursor, false)?
        {
            return Ok(Flow::Done(true));
        }
        // Our own copy's plain text holds the layers of a copy this app still remembers.
        let matching = self.memory.get_html(Some(text.as_deref().unwrap_or("")));
        if !matching.is_empty() && is_design_clipboard_html(&matching) {
            let flow =
                self.paste_clipboard_html(host, web, notices, &matching, cursor, &json!({}))?;
            return Ok(flow.map(|_| true));
        }
        // Any other text was copied in another app after this one's copy, so it is text to keep.
        match &text {
            Some(text) => Ok(Flow::Done(paste_text_or_layer(
                host, builder, notices, text, cursor, false,
            )?)),
            None => Ok(Flow::Done(false)),
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "the commands and seams of executeClipboardCommand(store, command, cursor, clipboard)"
    )]
    /// `executeClipboardCommand` over this app's desktop clipboard.
    pub fn execute(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        command: ClipboardCommand,
        cursor: Option<Vector>,
        os: &mut dyn OsClipboard,
        web: &mut dyn WebClipboardSupport,
        builder: &mut dyn CodeBuilder,
    ) -> Result<Flow<bool>, Thrown> {
        let mut clipboard = NativeClipboard {
            app: self,
            os,
            web,
            builder,
        };
        execute_clipboard_command(host, notices, command, cursor, &mut clipboard)
    }

    /// `copySelectionProperties(store)` (`properties.ts:9`).
    pub fn copy_properties(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        os: &mut dyn OsClipboard,
    ) {
        if host.selected_ids().is_empty() {
            return;
        }
        let options = json!({"properties": true});
        if self.copy(host, notices, Some(&options), os) {
            info(notices, NoticeKind::CopiedProperties);
        } else {
            error(notices, NoticeKind::ClipboardAccessBlocked);
        }
    }

    /// `pasteClipboardProperties(store)` (`properties.ts:18`).
    pub fn paste_properties(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        os: &mut dyn OsClipboard,
    ) {
        if host.selected_ids().is_empty() {
            return;
        }
        let Some(html) = self.read_clipboard_html(os) else {
            error(notices, NoticeKind::ClipboardMissingDesignData);
            return;
        };
        if html.is_empty() {
            error(notices, NoticeKind::ClipboardMissingDesignData);
            return;
        }
        let result = match self.memory.matching_snapshot(&html) {
            Some(snapshot) => host.paste_properties_from_snapshot(&snapshot),
            None => host.paste_properties_from_html(&html),
        };
        if result.is_err() {
            error(notices, NoticeKind::ClipboardAccessBlocked);
        }
    }

    /// `pasteClipboardToReplace(store)` (`replace.ts:7`).
    pub fn paste_to_replace(
        &mut self,
        host: &mut dyn ClipboardHost,
        web: &mut dyn WebClipboardSupport,
        notices: &mut dyn NoticeSink,
        os: &mut dyn OsClipboard,
    ) -> Flow<()> {
        let Some(html) = self.read_clipboard_html(os) else {
            error(notices, NoticeKind::ClipboardMissingDesignData);
            return Flow::Done(());
        };
        if html.is_empty() {
            error(notices, NoticeKind::ClipboardMissingDesignData);
            return Flow::Done(());
        }
        let options = json!({"replaceSelection": true});
        match self.paste_clipboard_html(host, web, notices, &html, None, &options) {
            Ok(flow) => flow,
            Err(_) => {
                error(notices, NoticeKind::ClipboardAccessBlocked);
                Flow::Done(())
            }
        }
    }

    /// `pasteClipboardToReplaceInInstance(store)` (`replace.ts:27`): the clipboard's layer
    /// replaces each selected layer inside an instance when there is one, else it pastes to
    /// replace as usual.
    pub fn paste_to_replace_in_instance(
        &mut self,
        host: &mut dyn ClipboardHost,
        web: &mut dyn WebClipboardSupport,
        notices: &mut dyn NoticeSink,
        os: &mut dyn OsClipboard,
    ) -> Flow<()> {
        let selected = host.selected_ids();
        if host.replaceable_instance_layers(&selected).is_empty() {
            return self.paste_to_replace(host, web, notices, os);
        }
        let Some(html) = self.read_clipboard_html(os) else {
            error(notices, NoticeKind::ClipboardMissingDesignData);
            return Flow::Done(());
        };
        if html.is_empty() {
            error(notices, NoticeKind::ClipboardMissingDesignData);
            return Flow::Done(());
        }
        let options = json!({"replaceInInstance": true});
        match self.paste_clipboard_html(host, web, notices, &html, None, &options) {
            Ok(flow) => flow,
            Err(_) => {
                error(notices, NoticeKind::ClipboardAccessBlocked);
                Flow::Done(())
            }
        }
    }

    /// `copyLayersAsPNG(store, ids)` (`png.ts:20`), desktop branch: render the layers at 2x and
    /// write the PNG to the system clipboard.
    pub fn copy_layers_as_png(
        &self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        os: &mut dyn OsClipboard,
        ids: &[String],
    ) -> Result<(), Thrown> {
        if ids.is_empty() {
            return Ok(());
        }
        let data = host.render_export_image(ids, 2.0, "PNG")?;
        let Some(data) = data else {
            report_nothing_to_copy(notices);
            return Ok(());
        };
        if os.write_image(&data).is_err() {
            error(notices, NoticeKind::ClipboardAccessBlocked);
            return Ok(());
        }
        info(
            notices,
            NoticeKind::CopiedAs {
                format: "PNG".to_owned(),
            },
        );
        Ok(())
    }

    /// `copySelectionAsPNG(store)` (`png.ts:71`): Copy as PNG on the selection.
    pub fn copy_selection_as_png(
        &self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        os: &mut dyn OsClipboard,
    ) -> Result<(), Thrown> {
        let ids = host.selected_ids();
        self.copy_layers_as_png(host, notices, os, &ids)
    }

    /// `createTextClipboard()(text, label)` (`text.ts:10`), desktop branch: copy text through the
    /// native clipboard, then confirm.
    pub fn copy_text(
        &self,
        os: &mut dyn OsClipboard,
        notices: &mut dyn NoticeSink,
        text: &str,
        label: &str,
    ) -> Result<(), Thrown> {
        os.write_text(text)?;
        info(
            notices,
            NoticeKind::CopiedAs {
                format: label.to_owned(),
            },
        );
        Ok(())
    }

    /// `copyPendingText(text, label)` (`text.ts:26`), desktop branch: awaits the text, copies it,
    /// then confirms. A rejected text promise rejects without copying or confirming.
    pub fn copy_pending_text(
        &self,
        os: &mut dyn OsClipboard,
        notices: &mut dyn NoticeSink,
        text: Result<String, Thrown>,
        label: &str,
    ) -> Result<(), Thrown> {
        let text = text?;
        os.write_text(&text)?;
        info(
            notices,
            NoticeKind::CopiedAs {
                format: label.to_owned(),
            },
        );
        Ok(())
    }

    /// Clears the pending import question (`answerClipboardImport(choice)`).
    pub fn answer_import(&mut self, choice: Option<Json>) -> Option<crate::seams::ImportAnswered> {
        self.prompts.answer(choice)
    }

    /// Finishes a snapshot paste that paused on the import question, with the answer's choice
    /// (`None` cancels, pasting nothing).
    pub fn resume(
        &mut self,
        host: &mut dyn ClipboardHost,
        pending: &PendingPaste,
        choice: Option<Json>,
    ) -> Result<(), Thrown> {
        resume_paste(host, pending, choice)
    }
}

/// The desktop system clipboard for [`ClipboardApp::execute`]: copy and paste over the app's OS
/// clipboard, web capture support and code builder.
pub struct NativeClipboard<'a> {
    pub app: &'a mut ClipboardApp,
    pub os: &'a mut dyn OsClipboard,
    pub web: &'a mut dyn WebClipboardSupport,
    pub builder: &'a mut dyn CodeBuilder,
}

impl SystemClipboard for NativeClipboard<'_> {
    fn copy(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        options: Option<&Json>,
    ) -> Result<bool, Thrown> {
        Ok(self.app.copy(host, notices, options, self.os))
    }

    fn paste(
        &mut self,
        host: &mut dyn ClipboardHost,
        notices: &mut dyn NoticeSink,
        cursor: Option<Vector>,
    ) -> Result<Flow<bool>, Thrown> {
        Ok(self
            .app
            .paste(host, notices, cursor, self.os, self.web, self.builder))
    }
}

/// `notifyClipboardImageResolution({ total, missing, fetchAttempted })` (`notifications.ts:6`).
pub fn notify_clipboard_image_resolution(
    notices: &mut dyn NoticeSink,
    total: f64,
    missing: f64,
    fetch_attempted: bool,
) {
    if !fetch_attempted {
        warning(notices, NoticeKind::ImagesUnavailableWeb { count: total });
        return;
    }
    error(notices, NoticeKind::ImagesFetchFailed { count: missing });
}

/// `notifyMissingPatternSources({ missing })` (`notifications.ts:25`).
pub fn notify_missing_pattern_sources(notices: &mut dyn NoticeSink, missing: f64) {
    warning(
        notices,
        NoticeKind::PatternSourcesMissing { count: missing },
    );
}

fn number_field(payload: &Json, key: &str) -> f64 {
    payload.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// The `clipboard:images-missing` event handler of `bindClipboardNotifications`.
pub fn handle_clipboard_images_missing(notices: &mut dyn NoticeSink, payload: &Json) {
    notify_clipboard_image_resolution(
        notices,
        number_field(payload, "total"),
        number_field(payload, "missing"),
        js_truthy(payload.get("fetchAttempted")),
    );
}

/// The `clipboard:pattern-sources-missing` event handler of `bindClipboardNotifications`.
pub fn handle_clipboard_pattern_sources_missing(notices: &mut dyn NoticeSink, payload: &Json) {
    notify_missing_pattern_sources(notices, number_field(payload, "missing"));
}
