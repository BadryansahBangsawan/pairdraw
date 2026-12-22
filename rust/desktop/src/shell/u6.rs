//! Export dialog, HTML export options, clipboard commands, import prompt, and static Code panel
//! for `Shell` (milestone 4, slice U6).

use std::collections::HashMap;
use std::path::Path;

use app_clipboard::{ClipboardCommand, NoticeLevel, OsClipboard, Vector};
use scene_graph::types::JsString;
use serde_json::{Value, json};
use slint::{
    ComponentHandle as _, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

use super::{Shell, ToastTone};
use crate::clipboard::{
    DesktopClipboard, MemoryOsClipboard, SystemOsClipboard, answer_import_prompt,
    run_clipboard_command,
};
use crate::export::{
    ExportRequestOptions, ExportTarget, HTML_EXPORT_PREF_KEY, HtmlExportSettings,
    SUPPORTED_EXPORT_FORMATS, export_base_name, export_file_name, export_target,
    format_maps_to_srgb, format_supports_quality, format_supports_scale, generate_code_preview,
    normalize_extension, render_export_preview_png, write_export_output,
};
use crate::{ClipboardConflictRowData, MainWindow, Panels};

/// One conflict row displayed in `ClipboardImportDialog`.
#[derive(Clone, Debug)]
pub struct ImportConflict {
    pub id: String,
    pub name: String,
    pub meta: String,
    /// `"collection"`, `"FILL"`, `"TEXT"`, `"EFFECT"`, `"GRID"`.
    pub kind: String,
}

/// Shell-owned state for slice U6.
pub struct U6UiState {
    // Export dialog
    pub export_dialog_open: bool,
    pub export_format: String,
    pub export_scale: String,
    pub export_quality: String,
    pub export_error: String,
    pub export_preview_open: bool,
    pub html_export_popover_open: bool,
    pub html_settings: HtmlExportSettings,

    // Clipboard
    pub clipboard: DesktopClipboard,
    pub os_clipboard: Box<dyn OsClipboard>,

    // Clipboard import prompt (`ClipboardImportDialog.vue`)
    pub import_open: bool,
    pub import_question_id: u64,
    pub import_conflicts: Vec<ImportConflict>,
    pub import_resolutions: HashMap<String, String>,

    // Code panel (`CodePanel.vue`, ADR-008 read-only)
    pub properties_tab: String,
    pub code_source: String,
    pub code_styling: String,
    pub code_copied: bool,
    pub code_text: String,
}

impl U6UiState {
    #[must_use]
    pub fn new(system_clipboard: bool) -> Self {
        let os_clipboard: Box<dyn OsClipboard> = if system_clipboard {
            Box::new(SystemOsClipboard::new())
        } else {
            Box::new(MemoryOsClipboard::new())
        };
        Self {
            export_dialog_open: false,
            export_format: "png".to_owned(),
            export_scale: "2".to_owned(),
            export_quality: "90".to_owned(),
            export_error: String::new(),
            export_preview_open: false,
            html_export_popover_open: false,
            html_settings: HtmlExportSettings::default(),
            clipboard: DesktopClipboard::new(),
            os_clipboard,
            import_open: false,
            import_question_id: 0,
            import_conflicts: Vec::new(),
            import_resolutions: HashMap::new(),
            properties_tab: "design".to_owned(),
            code_source: "design-jsx".to_owned(),
            code_styling: "inline".to_owned(),
            code_copied: false,
            code_text: String::new(),
        }
    }
}

/// Converts PNG bytes into a `slint::Image` for the export preview.
fn decode_png_to_slint(bytes: &[u8]) -> Option<Image> {
    let (_, rgba) = core_export::decode_raster(bytes).ok()?;
    let buffer =
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&rgba.data, rgba.width, rgba.height);
    Some(Image::from_rgba8(buffer))
}

fn format_label(format: &str) -> &'static str {
    SUPPORTED_EXPORT_FORMATS
        .iter()
        .find(|(id, _)| *id == format)
        .map_or("PNG", |(_, label)| label)
}

fn style_kind_label(kind: &str) -> &'static str {
    match kind {
        "FILL" => "Color style",
        "TEXT" => "Text style",
        "EFFECT" => "Effect style",
        "GRID" => "Grid style",
        _ => "Style",
    }
}

fn parse_import_conflicts(plan: &Value) -> Vec<ImportConflict> {
    let mut out = Vec::new();
    if let Some(collections) = plan.get("collections").and_then(Value::as_array) {
        for collection in collections {
            if collection.get("existing").is_none_or(Value::is_null) {
                continue;
            }
            let id = collection
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let name = collection
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let count = collection
                .get("variableCount")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let meta = if count == 1 {
                "1 variable".to_owned()
            } else {
                format!("{count} variables")
            };
            out.push(ImportConflict {
                id,
                name,
                meta,
                kind: "collection".to_owned(),
            });
        }
    }
    if let Some(styles) = plan.get("styles").and_then(Value::as_array) {
        for style in styles {
            if style.get("existing").is_none_or(Value::is_null) {
                continue;
            }
            let id = style
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let name = style
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let kind = style
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("FILL")
                .to_owned();
            let meta = style_kind_label(&kind).to_owned();
            out.push(ImportConflict {
                id,
                name,
                meta,
                kind,
            });
        }
    }
    out
}

impl Shell {
    /// Loads persisted `pairdraw:html-export` settings if present.
    pub(super) fn load_html_export_settings(&mut self) {
        let raw = self.workspace.borrow().storage.get(HTML_EXPORT_PREF_KEY);
        if let Some(raw) = raw
            && let Ok(parsed) = serde_json::from_str::<HtmlExportSettings>(&raw)
        {
            self.u6.html_settings = parsed;
        }
    }

    fn save_html_export_settings(&self) {
        if let Ok(json) = serde_json::to_string(&self.u6.html_settings) {
            self.workspace
                .borrow_mut()
                .storage
                .set(HTML_EXPORT_PREF_KEY, &json);
        }
    }

    /// The current export target (`selection` when layers are selected, otherwise current `page`).
    fn current_export_target(&self) -> Option<(ExportTarget, String, bool)> {
        let app = self.app()?;
        let app = app.borrow();
        let selected = app.editor.state.selected_ids.clone();
        let target = if selected.is_empty() {
            ExportTarget::Page {
                page_id: app.editor.state.current_page_id.clone(),
            }
        } else {
            ExportTarget::Selection { ids: selected }
        };
        let is_selection = matches!(&target, ExportTarget::Selection { .. });
        let base_name = export_base_name(app.document.graph(), &target);
        Some((target, base_name, is_selection))
    }

    // -- Export dialog & panel ---------------------------------------------------------------

    pub fn open_export_dialog(&mut self, default_format: Option<&str>) {
        if self.app().is_none() {
            return;
        }
        if let Some(fmt) = default_format {
            self.u6.export_format = normalize_extension(fmt).to_owned();
        }
        self.u6.export_error.clear();
        self.u6.export_dialog_open = true;
        self.refresh_export_dialog();
    }

    pub fn close_export_dialog(&mut self) {
        self.u6.export_dialog_open = false;
        self.u6.html_export_popover_open = false;
        self.u6.export_error.clear();
        self.refresh_export_dialog();
    }

    pub fn set_export_dialog_format(&mut self, format: &str) {
        self.u6.export_format = normalize_extension(format).to_owned();
        self.u6.export_error.clear();
        self.refresh_export_dialog();
    }

    pub fn set_export_dialog_scale(&mut self, scale: &str) {
        self.u6.export_scale = scale.to_owned();
        self.u6.export_error.clear();
        self.refresh_export_dialog();
    }

    pub fn set_export_dialog_quality(&mut self, quality: &str) {
        self.u6.export_quality = quality.to_owned();
        self.u6.export_error.clear();
        self.refresh_export_dialog();
    }

    pub fn toggle_html_export_popover(&mut self) {
        self.u6.html_export_popover_open = !self.u6.html_export_popover_open;
        self.refresh_html_export_ui();
    }

    pub fn close_html_export_popover(&mut self) {
        self.u6.html_export_popover_open = false;
        self.refresh_html_export_ui();
    }

    pub fn set_html_export_option(&mut self, key: &str, value: &str) {
        match key {
            "html" => {
                self.u6.html_settings.html = if value == "fragment" {
                    "fragment".to_owned()
                } else {
                    "standalone".to_owned()
                };
            }
            "style" => {
                self.u6.html_settings.style = if value == "tailwind" {
                    "tailwind".to_owned()
                } else {
                    "inline".to_owned()
                };
            }
            "assets" => {
                self.u6.html_settings.assets = if value == "external" {
                    "external".to_owned()
                } else {
                    "inline".to_owned()
                };
            }
            "layerNames" => self.u6.html_settings.layer_names = value == "true",
            "layerIds" => self.u6.html_settings.layer_ids = value == "true",
            _ => return,
        }
        self.save_html_export_settings();
        self.refresh_html_export_ui();
    }

    pub fn refresh_html_export_ui(&self) {
        let Some(window) = self.window() else { return };
        let panels = window.global::<Panels>();
        panels.set_html_popover_open(self.u6.html_export_popover_open);
        panels.set_html_scaffold(self.u6.html_settings.html == "standalone");
        panels.set_html_tailwind(self.u6.html_settings.style == "tailwind");
        panels.set_html_external_assets(self.u6.html_settings.assets == "external");
        panels.set_html_layer_names(self.u6.html_settings.layer_names);
        panels.set_html_layer_ids(self.u6.html_settings.layer_ids);
    }

    pub fn refresh_export_dialog(&self) {
        let Some(window) = self.window() else { return };
        window.set_export_open(self.u6.export_dialog_open);
        if !self.u6.export_dialog_open {
            return;
        }
        let Some((_, base_name, is_selection)) = self.current_export_target() else {
            window.set_export_open(false);
            return;
        };
        let scale: f64 = self
            .u6
            .export_scale
            .trim()
            .trim_end_matches('x')
            .parse()
            .ok()
            .filter(|v: &f64| v.is_finite() && *v > 0.0)
            .unwrap_or(1.0);
        let fmt = self.u6.export_format.as_str();
        let file_name = export_file_name(&base_name, fmt, scale);
        let (is_p3, selected_count) = self
            .app()
            .map(|app| {
                let app = app.borrow();
                let p3 = String::from_utf16_lossy(&app.document.graph().document_color_space.0)
                    == "display-p3";
                (p3, app.editor.state.selected_ids.len())
            })
            .unwrap_or((false, 0));
        window.set_export_target_name(base_name.into());
        window.set_export_file_name(file_name.into());
        window.set_export_format(fmt.into());
        window.set_export_format_label(format_label(fmt).into());
        window.set_export_scale(self.u6.export_scale.as_str().into());
        window.set_export_quality(self.u6.export_quality.as_str().into());
        window.set_export_supports_scale(format_supports_scale(fmt));
        window.set_export_supports_quality(format_supports_quality(fmt));
        window.set_export_is_html(fmt == "html");
        window.set_export_srgb_note(is_p3 && format_maps_to_srgb(fmt));
        window.set_export_pdf_pages_note(is_selection && selected_count > 1 && fmt == "pdf");
        window.set_export_error(self.u6.export_error.as_str().into());
        self.refresh_html_export_ui();
    }

    /// Exports the current target (selection or page) using the Export dialog's current options.
    pub fn run_export_dialog(&mut self) -> bool {
        let Some((target, base_name, _)) = self.current_export_target() else {
            return false;
        };
        let scale: f64 = self
            .u6
            .export_scale
            .trim()
            .trim_end_matches('x')
            .parse()
            .ok()
            .filter(|v: &f64| v.is_finite() && *v > 0.0)
            .unwrap_or(1.0)
            .clamp(0.01, 16.0);
        let quality: Option<u32> = self
            .u6
            .export_quality
            .trim()
            .parse::<u32>()
            .ok()
            .map(|q| q.clamp(0, 100));
        let fmt = self.u6.export_format.clone();
        let suggested = export_file_name(&base_name, &fmt, scale);
        let Some(path) = self.file_picker.pick_save(&suggested) else {
            return false;
        };
        let options = ExportRequestOptions {
            scale,
            quality,
            html: self.u6.html_settings.clone(),
            ..Default::default()
        };
        match self.export_to_path(&target, &fmt, &options, Path::new(&path)) {
            Ok(()) => {
                self.close_export_dialog();
                self.toast(&format!("Exported {suggested}"), ToastTone::Default);
                true
            }
            Err(error) => {
                crate::diagnostics_events::document_failed(self, "export", &fmt, &error);
                self.u6.export_error = error.clone();
                self.refresh_export_dialog();
                self.toast(&format!("Export failed: {error}"), ToastTone::Error);
                false
            }
        }
    }

    /// Exports all rows currently configured in the Design panel's Export section.
    pub fn run_panel_export(&mut self) {
        let Some((target, base_name, _)) = self.current_export_target() else {
            return;
        };
        let rows: Vec<(String, f64, Option<u32>)> = {
            let Some(app) = self.app() else { return };
            let app = app.borrow();
            let node_id = match &target {
                ExportTarget::Selection { ids } => ids[0].clone(),
                ExportTarget::Page { page_id } => page_id.clone(),
            };
            app.document
                .graph()
                .node(&node_id)
                .and_then(|node| node.export_settings.value())
                .map(|list| {
                    list.iter()
                        .map(|setting| {
                            (
                                setting.format.as_str().to_owned(),
                                setting.scale,
                                setting
                                    .quality
                                    .value()
                                    .copied()
                                    .map(|q| q.clamp(0.0, 100.0) as u32),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        if rows.is_empty() {
            return;
        }
        let mut exported = 0usize;
        for (format, scale, quality) in rows {
            let suggested = export_file_name(&base_name, &format, scale);
            let Some(path) = self.file_picker.pick_save(&suggested) else {
                continue;
            };
            let options = ExportRequestOptions {
                scale,
                quality,
                html: self.u6.html_settings.clone(),
                ..Default::default()
            };
            match self.export_to_path(&target, &format, &options, Path::new(&path)) {
                Ok(()) => exported += 1,
                Err(error) => {
                    crate::diagnostics_events::document_failed(self, "export", &format, &error);
                    self.toast(&format!("Export failed: {error}"), ToastTone::Error);
                    return;
                }
            }
        }
        if exported > 0 {
            let msg = if exported == 1 {
                "Exported 1 file".to_owned()
            } else {
                format!("Exported {exported} files")
            };
            self.toast(&msg, ToastTone::Default);
        }
    }

    /// Exports `target` directly to `path` (reused by UI export actions and the Rust flow runner).
    pub fn export_to_path(
        &mut self,
        target: &ExportTarget,
        format: &str,
        options: &ExportRequestOptions,
        path: &Path,
    ) -> Result<(), String> {
        let Some(app_rc) = self.app() else {
            return Err("No open document.".to_owned());
        };
        let output_stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::to_owned);
        let output = {
            let mut app = app_rc.borrow_mut();
            let page_id = app.editor.state.current_page_id.clone();
            export_target(
                app.document.graph_mut(),
                &page_id,
                target,
                format,
                options,
                output_stem.as_deref(),
            )?
        };
        write_export_output(path, &output)
    }

    /// Toggles the Export section's preview thumbnail.
    pub fn toggle_export_preview(&mut self) {
        self.u6.export_preview_open = !self.u6.export_preview_open;
        self.refresh_export_preview();
    }

    pub fn refresh_export_preview(&self) {
        let Some(window) = self.window() else { return };
        let panels = window.global::<Panels>();
        panels.set_export_preview_open(self.u6.export_preview_open);
        if !self.u6.export_preview_open {
            panels.set_export_preview_ready(false);
            return;
        }
        let Some((target, _, _)) = self.current_export_target() else {
            panels.set_export_preview_ready(false);
            return;
        };
        let Some(app_rc) = self.app() else {
            panels.set_export_preview_ready(false);
            return;
        };
        let rendered = {
            let mut app = app_rc.borrow_mut();
            let page_id = app.editor.state.current_page_id.clone();
            render_export_preview_png(app.document.graph_mut(), &page_id, &target)
        };
        if let Ok(Some(png)) = rendered
            && let Some(image) = decode_png_to_slint(&png)
        {
            panels.set_export_preview_image(image);
            panels.set_export_preview_ready(true);
        } else {
            panels.set_export_preview_ready(false);
        }
    }

    // -- Clipboard commands ------------------------------------------------------------------

    pub fn run_clipboard(&mut self, command: ClipboardCommand, cursor: Option<Vector>) -> bool {
        let Some(app_rc) = self.app() else {
            return false;
        };
        let outcome = {
            let mut app = app_rc.borrow_mut();
            run_clipboard_command(
                &mut app,
                &mut self.u6.clipboard,
                self.u6.os_clipboard.as_mut(),
                command,
                cursor,
            )
        };
        self.finish_clipboard(outcome)
    }

    /// Edit > Paste to replace.
    pub fn paste_to_replace(&mut self) -> bool {
        let Some(app_rc) = self.app() else {
            return false;
        };
        let outcome = crate::clipboard::run_paste_to_replace(
            &mut app_rc.borrow_mut(),
            &mut self.u6.clipboard,
            self.u6.os_clipboard.as_mut(),
        );
        self.finish_clipboard(Ok(outcome))
    }

    fn finish_clipboard(
        &mut self,
        outcome: Result<crate::clipboard::ClipboardCommandOutcome, String>,
    ) -> bool {
        match outcome {
            Ok((prompt, notices)) => {
                for (level, message) in notices {
                    let tone = match level {
                        NoticeLevel::Error => ToastTone::Error,
                        NoticeLevel::Warning => ToastTone::Warning,
                        NoticeLevel::Info => ToastTone::Default,
                    };
                    self.toast(&message, tone);
                }
                if let Some(prompt) = prompt {
                    self.open_import_prompt(prompt.id, &prompt.plan);
                }
                self.workspace.borrow_mut().sync_tabs();
                self.refresh_workspace();
                self.refresh_panels(true);
                (self.redraw)();
                true
            }
            Err(error) => {
                self.toast(&error, ToastTone::Error);
                false
            }
        }
    }

    pub fn copy_as_png(&mut self) -> bool {
        let Some(app_rc) = self.app() else {
            return false;
        };
        let ids: Vec<JsString> = app_rc.borrow().editor.state.selected_ids.clone();
        if ids.is_empty() {
            self.toast("Nothing selected to copy", ToastTone::Default);
            return false;
        }
        let png = {
            let mut app = app_rc.borrow_mut();
            let page_id = app.editor.state.current_page_id.clone();
            let single = if ids.len() == 1 { Some(&ids[0]) } else { None };
            let options = pairdraw_renderer::export::RenderOptions {
                scale: 2.0,
                format: core_export::RasterFormat::Png,
                quality: None,
                trim_transparent: single.is_none(),
            };
            core_export::render_nodes(app.document.graph_mut(), &page_id, single, &ids, &options)
        };
        match png {
            Ok(Some(bytes)) => match self.u6.os_clipboard.write_image(&bytes) {
                Ok(()) => {
                    self.toast("Copied as PNG", ToastTone::Default);
                    true
                }
                Err(error) => {
                    self.toast(&format!("Copy failed: {}", error.message), ToastTone::Error);
                    false
                }
            },
            Ok(None) => {
                self.toast("Nothing selected to copy", ToastTone::Default);
                false
            }
            Err(error) => {
                self.toast(&format!("Copy failed: {error}"), ToastTone::Error);
                false
            }
        }
    }

    /// Matches `viewportCanvasCenter` (`packages/core/src/editor/viewport.ts:208-211`) with the
    /// same visible-canvas insets as zoom/fit (`commands::visible_insets`, keyed on floating
    /// chrome being shown rather than the sidebar).
    pub(super) fn viewport_canvas_center(&self, app: &crate::App) -> (f64, f64) {
        let (left, right, bottom) = super::commands::visible_insets(self);
        let area_w = (app.viewport.width - left - right).max(1.0);
        let area_h = (app.viewport.height - bottom).max(1.0);
        let screen_x = left + area_w / 2.0;
        let screen_y = area_h / 2.0;
        (
            (screen_x - app.viewport.pan_x) / app.viewport.zoom,
            (screen_y - app.viewport.pan_y) / app.viewport.zoom,
        )
    }

    /// Pastes synthetic clipboard data (used by the Rust flow runner for `paste` steps).
    /// Matches TS `runPaste`: dispatches HTML directly through `paste_clipboard_html` (the browser
    /// `ClipboardEvent` path) when `html` is provided.
    pub fn paste_synthetic(
        &mut self,
        text: Option<&str>,
        html: Option<&str>,
        copied: bool,
    ) -> Result<(), String> {
        if copied {
            if self.u6.clipboard.last_snapshot.is_none() {
                return Err("paste: nothing was copied in the app".to_owned());
            }
            let marker_html = self.u6.clipboard.app.memory.get_html(Some(""));
            if !marker_html.is_empty() {
                let _ = self.u6.os_clipboard.write_html(&marker_html, "");
            }
            return if self.run_clipboard(ClipboardCommand::Paste, None) {
                Ok(())
            } else {
                Err("paste failed".to_owned())
            };
        }
        if let Some(html) = html {
            let _ = self
                .u6
                .os_clipboard
                .write_html(html, text.unwrap_or_default());
            let Some(app_rc) = self.app() else {
                return Err("no active document".to_owned());
            };
            let outcome = {
                let mut app = app_rc.borrow_mut();
                crate::clipboard::run_paste_html(&mut app, &mut self.u6.clipboard, html, None)
            };
            match outcome {
                Ok((handled, (prompt, notices))) => {
                    for (level, message) in notices {
                        let tone = match level {
                            NoticeLevel::Error => ToastTone::Error,
                            NoticeLevel::Warning => ToastTone::Warning,
                            NoticeLevel::Info => ToastTone::Default,
                        };
                        self.toast(&message, tone);
                    }
                    if let Some(prompt) = prompt {
                        self.open_import_prompt(prompt.id, &prompt.plan);
                    }
                    if handled {
                        self.workspace.borrow_mut().sync_tabs();
                        self.refresh_workspace();
                        self.refresh_panels(true);
                        (self.redraw)();
                        return Ok(());
                    }
                }
                Err(error) => return Err(error),
            }
        } else if let Some(text) = text {
            let _ = self.u6.os_clipboard.write_text(text);
        }
        if self.run_clipboard(ClipboardCommand::Paste, None) {
            Ok(())
        } else {
            Err("paste failed".to_owned())
        }
    }

    /// Places a file (SVG markup, PNG/image bytes) into the active document.
    pub fn place_file(&mut self, name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
        let lower_name = name.to_ascii_lowercase();
        if mime == "image/svg+xml" || lower_name.ends_with(".svg") {
            let markup = std::str::from_utf8(bytes)
                .map_err(|error| format!("Invalid SVG UTF-8: {error}"))?;
            let stem = std::path::Path::new(name)
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let Some(app_rc) = self.app() else {
                return Err("no active document".to_owned());
            };
            {
                let mut app = app_rc.borrow_mut();
                let (center_x, center_y) = self.viewport_canvas_center(&app);
                let parent = app.editor.state.current_page_id.clone();
                let options = core_editor::e9::svg::Options {
                    name: stem,
                    ..Default::default()
                };
                let created = core_editor::e9::svg::create_svg_nodes(
                    app.document.graph_mut(),
                    &parent,
                    markup,
                    &options,
                )?;
                let Some(id) = created else {
                    return Err("SVG file did not contain any importable layers.".to_owned());
                };
                if let Some(node) = app.document.graph().node(&id) {
                    let w = node.width.value().copied().unwrap_or(0.0);
                    let h = node.height.value().copied().unwrap_or(0.0);
                    let _ = app.document.graph_mut().update_node(
                        &id,
                        scene_graph::types::NodePatch(vec![
                            scene_graph::types::NodeField::X(scene_graph::types::Slot::Value(
                                (center_x - w / 2.0).round(),
                            )),
                            scene_graph::types::NodeField::Y(scene_graph::types::Slot::Value(
                                (center_y - h / 2.0).round(),
                            )),
                        ]),
                    );
                }
                let crate::App {
                    editor, document, ..
                } = &mut *app;
                let _ = core_editor::layout::compute_all_layouts(
                    &mut editor.layout,
                    document.graph_mut(),
                    Some(&parent),
                );
                editor.set_selected_ids(vec![id]);
                app.dirty = true;
            }
            self.after_panel_edit();
            return Ok(());
        }
        if matches!(
            mime,
            "image/png" | "image/jpeg" | "image/webp" | "image/gif"
        ) || lower_name.ends_with(".png")
            || lower_name.ends_with(".jpg")
            || lower_name.ends_with(".jpeg")
            || lower_name.ends_with(".webp")
            || lower_name.ends_with(".gif")
        {
            let Some(app_rc) = self.app() else {
                return Err("no active document".to_owned());
            };
            {
                let mut app = app_rc.borrow_mut();
                let (cx, cy) = self.viewport_canvas_center(&app);
                let mut canvas = crate::browser::AppBrowserCanvas {
                    app: &mut app,
                    clipboard: &mut self.u6.clipboard,
                };
                app_browser::shot::BrowserCanvas::place_image_files(
                    &mut canvas,
                    &[app_browser::shot::BrowserImageFile {
                        name: name.to_owned(),
                        mime_type: mime.to_owned(),
                        bytes: bytes.to_vec(),
                    }],
                    cx,
                    cy,
                )?;
            }
            self.after_panel_edit();
            return Ok(());
        }
        Err(format!("Unsupported placed file type: {mime} ({name})"))
    }

    /// Opens the Clipboard Import prompt dialog with a conflict plan (`Flow::NeedsImport`).
    pub fn open_import_prompt(&mut self, question_id: u64, plan: &Value) {
        self.u6.import_question_id = question_id;
        self.u6.import_conflicts = parse_import_conflicts(plan);
        self.u6.import_resolutions.clear();
        self.u6.import_open = true;
        self.refresh_import_prompt();
    }

    pub fn set_import_conflict_resolution(&mut self, id: &str, resolution: &str) {
        let value = if resolution == "add-renamed" {
            "add-renamed".to_owned()
        } else {
            "use-existing".to_owned()
        };
        self.u6.import_resolutions.insert(id.to_owned(), value);
        self.refresh_import_prompt();
    }

    /// Answers the Clipboard Import prompt: `0` = Cancel, `1` = Paste as is, `2` = Yes, import.
    pub fn answer_import_dialog(&mut self, action: i32) {
        let choice = match action {
            1 => Some(json!({ "mode": "as-is" })),
            2 => {
                let mut resolutions = serde_json::Map::new();
                for (k, v) in &self.u6.import_resolutions {
                    resolutions.insert(k.clone(), Value::String(v.clone()));
                }
                Some(json!({ "mode": "import", "resolutions": resolutions }))
            }
            _ => None,
        };
        self.u6.import_open = false;
        self.refresh_import_prompt();
        if let Some(app_rc) = self.app() {
            let mut app = app_rc.borrow_mut();
            if let Err(error) = answer_import_prompt(&mut app, &mut self.u6.clipboard, choice) {
                self.toast(&error, ToastTone::Error);
            } else {
                app.dirty = true;
            }
        }
        self.workspace.borrow_mut().sync_tabs();
        self.refresh_workspace();
        self.refresh_panels(true);
        (self.redraw)();
    }

    pub fn refresh_import_prompt(&self) {
        let Some(window) = self.window() else { return };
        window.set_import_open(self.u6.import_open);
        if !self.u6.import_open {
            return;
        }
        let rows: Vec<ClipboardConflictRowData> = self
            .u6
            .import_conflicts
            .iter()
            .map(|c| {
                let resolution = self
                    .u6
                    .import_resolutions
                    .get(&c.id)
                    .map_or("use-existing", String::as_str);
                ClipboardConflictRowData {
                    id: c.id.as_str().into(),
                    name: c.name.as_str().into(),
                    meta: c.meta.as_str().into(),
                    kind: c.kind.as_str().into(),
                    add_renamed: resolution == "add-renamed",
                    choice_label: format!("{}: use existing or add renamed", c.name).into(),
                }
            })
            .collect();
        window.set_import_conflicts(ModelRc::new(VecModel::from(rows)));
    }

    // -- Static Code panel (ADR-008) ---------------------------------------------------------

    pub fn set_properties_tab(&mut self, tab: &str) {
        self.u6.properties_tab = match tab {
            "code" => "code".to_owned(),
            "lint" => "lint".to_owned(),
            _ => "design".to_owned(),
        };
        if let Some(window) = self.window() {
            window
                .global::<Panels>()
                .set_properties_tab(self.u6.properties_tab.as_str().into());
        }
        if self.u6.properties_tab == "code" {
            self.refresh_code_panel();
        } else if self.u6.properties_tab == "lint" {
            self.refresh_u4();
        }
    }

    pub fn set_code_source(&mut self, source: &str) {
        self.u6.code_source = if source == "html-css" {
            "html-css".to_owned()
        } else {
            "design-jsx".to_owned()
        };
        self.u6.code_copied = false;
        self.refresh_code_panel();
    }

    pub fn set_code_styling(&mut self, styling: &str) {
        self.u6.code_styling = if styling == "tailwind" {
            "tailwind".to_owned()
        } else {
            "inline".to_owned()
        };
        self.u6.code_copied = false;
        self.refresh_code_panel();
    }

    pub fn refresh_code_panel(&mut self) {
        let Some(window) = self.window() else { return };
        let panels = window.global::<Panels>();
        panels.set_properties_tab(self.u6.properties_tab.as_str().into());
        panels.set_code_source(self.u6.code_source.as_str().into());
        panels.set_code_source_label(
            if self.u6.code_source == "html-css" {
                "HTML + CSS"
            } else {
                "Design JSX"
            }
            .into(),
        );
        panels.set_code_styling(self.u6.code_styling.as_str().into());
        panels.set_code_copied(self.u6.code_copied);
        let (has_selection, generated, error) = match self.app() {
            None => (false, String::new(), String::new()),
            Some(app) => {
                let app = app.borrow();
                let ids = &app.editor.state.selected_ids;
                if ids.is_empty() {
                    (false, String::new(), String::new())
                } else {
                    match generate_code_preview(
                        app.document.graph(),
                        ids,
                        &self.u6.code_source,
                        &self.u6.code_styling,
                    ) {
                        Ok(code) => (true, code, String::new()),
                        Err(err) => (true, String::new(), err),
                    }
                }
            }
        };
        self.u6.code_text = generated.clone();
        panels.set_code_has_selection(has_selection);
        panels.set_code_text(generated.into());
        panels.set_code_error(error.into());
    }

    pub fn copy_code_panel(&mut self) {
        if self.u6.code_text.is_empty() {
            return;
        }
        match self.u6.os_clipboard.write_text(&self.u6.code_text) {
            Ok(()) => {
                self.u6.code_copied = true;
                self.refresh_code_panel();
                self.toast("Copied code", ToastTone::Default);
            }
            Err(error) => {
                self.toast(&format!("Copy failed: {}", error.message), ToastTone::Error);
            }
        }
    }

    pub fn export_code_html(&mut self) {
        let Some((target, base_name, is_selection)) = self.current_export_target() else {
            return;
        };
        if !is_selection {
            return;
        }
        let suggested = export_file_name(&base_name, "html", 1.0);
        let Some(path) = self.file_picker.pick_save(&suggested) else {
            return;
        };
        let mut html = self.u6.html_settings.clone();
        html.style = self.u6.code_styling.clone();
        let options = ExportRequestOptions {
            scale: 1.0,
            quality: None,
            html,
            ..Default::default()
        };
        match self.export_to_path(&target, "html", &options, Path::new(&path)) {
            Ok(()) => self.toast(&format!("Exported {suggested}"), ToastTone::Default),
            Err(error) => self.toast(&format!("Export failed: {error}"), ToastTone::Error),
        }
    }

    /// Binds all U6 callbacks on `MainWindow` and `Panels`.
    pub(super) fn bind_u6_callbacks(
        window: &MainWindow,
        with: impl Fn(&dyn Fn(&mut Shell)) + Clone + 'static,
    ) {
        let panels = window.global::<Panels>();
        {
            let with = with.clone();
            panels.on_choose_properties_tab(move |tab| with(&|s| s.set_properties_tab(&tab)));
        }
        {
            let with = with.clone();
            panels.on_set_code_styling(move |styling| with(&|s| s.set_code_styling(&styling)));
        }
        {
            let with = with.clone();
            panels.on_copy_code(move || with(&|s| s.copy_code_panel()));
        }
        {
            let with = with.clone();
            panels.on_export_code_html(move || with(&|s| s.export_code_html()));
        }
        {
            let with = with.clone();
            panels.on_toggle_html_popover(move || with(&|s| s.toggle_html_export_popover()));
        }
        {
            let with = with.clone();
            panels.on_close_html_popover(move || with(&|s| s.close_html_export_popover()));
        }
        {
            let with = with.clone();
            panels.on_set_html_option(move |key, value| {
                with(&|s| s.set_html_export_option(&key, &value));
            });
        }
        {
            let with = with.clone();
            panels.on_export_now(move || with(&|s| s.run_panel_export()));
        }
        {
            let with = with.clone();
            panels.on_toggle_export_preview(move || with(&|s| s.toggle_export_preview()));
        }
        {
            let with = with.clone();
            window.on_export_cancel(move || with(&|s| s.close_export_dialog()));
        }
        {
            let with = with.clone();
            window.on_export_confirm(move || {
                with(&|s| {
                    s.run_export_dialog();
                })
            });
        }
        {
            let with = with.clone();
            window.on_export_set_format(move |fmt| with(&|s| s.set_export_dialog_format(&fmt)));
        }
        {
            let with = with.clone();
            window.on_export_set_scale(move |scale| with(&|s| s.set_export_dialog_scale(&scale)));
        }
        {
            let with = with.clone();
            window.on_export_set_quality(move |q| with(&|s| s.set_export_dialog_quality(&q)));
        }
        {
            let with = with.clone();
            window.on_import_answer(move |choice| with(&|s| s.answer_import_dialog(choice)));
        }
        {
            let with = with.clone();
            window.on_import_set_resolution(move |id, res| {
                with(&|s| s.set_import_conflict_resolution(&id, &res));
            });
        }
    }
}

#[allow(dead_code)]
fn _shared_string_check(_: SharedString) {}
