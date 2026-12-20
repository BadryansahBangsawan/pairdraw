//! The notices clipboard actions raise, matching the toasts of `src/app/editor/clipboard/**`
//! (`notice.ts`, `notifications.ts`, `png.ts`, `properties.ts`, `replace.ts`, `text.ts`,
//! `paste/code.ts`, `paste/content.ts`, `paste/web.ts`).
//!
//! The message text is the TS default English catalog, rendered by [`Notice::message_en`]. The UI
//! slice can render [`Notice::kind`] through `ui-theme`'s catalog instead; the keys match the TS
//! message names.

use serde_json::Value;

/// Toast variants the clipboard raises (`toast.info`, `toast.warning`, `toast.error`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Warning,
    Error,
}

/// The `ReadCodeReport` fields `announcePaste` reads, in the TS order.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeReport {
    pub placeholders: f64,
    pub components_as_frames: f64,
    pub dropped_props: f64,
    pub approximations: f64,
    pub images_as_placeholders: f64,
    pub layers: f64,
    pub variants_stripped: f64,
    pub tokens_bound: f64,
    pub tokens_ambiguous: f64,
}

fn number(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

impl CodeReport {
    /// The report a pasted code build returns (`ReadCodeReport`).
    #[must_use]
    pub fn from_json(value: &Value) -> Self {
        Self {
            placeholders: number(value.get("placeholders")),
            components_as_frames: number(value.get("componentsAsFrames")),
            dropped_props: number(value.get("droppedProps")),
            approximations: number(value.get("approximations")),
            images_as_placeholders: number(value.get("imagesAsPlaceholders")),
            layers: number(value.get("layers")),
            variants_stripped: number(value.get("variantsStripped")),
            tokens_bound: number(value.get("tokensBound")),
            tokens_ambiguous: number(value.get("tokensAmbiguous")),
        }
    }
}

/// One notice kind, with the parameters its message takes.
#[derive(Clone, Debug, PartialEq)]
pub enum NoticeKind {
    /// `codeMessages.copyFailed({ error: codeMessages.copyNothing })`.
    CopyFailedNothing,
    /// `notificationMessages.copiedAs({ format })`.
    CopiedAs { format: String },
    /// `notificationMessages.copiedProperties`.
    CopiedProperties,
    /// `notificationMessages.clipboardAccessBlocked`.
    ClipboardAccessBlocked,
    /// `notificationMessages.clipboardMissingDesignData`.
    ClipboardMissingDesignData,
    /// `notificationMessages.pngClipboardUnavailable`.
    PngClipboardUnavailable,
    /// `filesMessages.clipboardImage[s]UnavailableWeb({ count: total })`.
    ImagesUnavailableWeb { count: f64 },
    /// `filesMessages.clipboardImage[s]FetchFailed({ count: missing })`.
    ImagesFetchFailed { count: f64 },
    /// `filesMessages.clipboardPatternSource[s]Missing({ count: missing })`.
    PatternSourcesMissing { count: f64 },
    /// `filesMessages.codePasteTooLarge`.
    CodePasteTooLarge,
    /// `announcePaste(report)`: the parts of the paste joined with ` · `.
    CodePaste { report: CodeReport },
    /// `filesMessages.mermaidPasteFailed({ error })`.
    MermaidPasteFailed { error: String },
    /// `filesMessages.webCaptureUnreadable`.
    WebCaptureUnreadable,
    /// `filesMessages.webCaptureNewer`.
    WebCaptureNewer,
    /// `filesMessages.webCaptureTruncated`.
    WebCaptureTruncated,
    /// `filesMessages.webPasteFailed({ error })`.
    WebPasteFailed { error: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub level: NoticeLevel,
    pub kind: NoticeKind,
}

impl Notice {
    #[must_use]
    pub fn new(level: NoticeLevel, kind: NoticeKind) -> Self {
        Self { level, kind }
    }

    /// The TS i18n key (`code.copyFailed`, `files.clipboardImageUnavailableWeb`,
    /// `notifications.copiedAs`, ...) the UI renders, or `None` for the composite code-paste
    /// summary.
    #[must_use]
    pub fn key(&self) -> Option<&'static str> {
        Some(match &self.kind {
            NoticeKind::CopyFailedNothing => "code.copyFailed",
            NoticeKind::CopiedAs { .. } => "notifications.copiedAs",
            NoticeKind::CopiedProperties => "notifications.copiedProperties",
            NoticeKind::ClipboardAccessBlocked => "notifications.clipboardAccessBlocked",
            NoticeKind::ClipboardMissingDesignData => "notifications.clipboardMissingDesignData",
            NoticeKind::PngClipboardUnavailable => "notifications.pngClipboardUnavailable",
            NoticeKind::ImagesUnavailableWeb { count } => {
                if *count == 1.0 {
                    "files.clipboardImageUnavailableWeb"
                } else {
                    "files.clipboardImagesUnavailableWeb"
                }
            }
            NoticeKind::ImagesFetchFailed { count } => {
                if *count == 1.0 {
                    "files.clipboardImageFetchFailed"
                } else {
                    "files.clipboardImagesFetchFailed"
                }
            }
            NoticeKind::PatternSourcesMissing { count } => {
                if *count == 1.0 {
                    "files.clipboardPatternSourceMissing"
                } else {
                    "files.clipboardPatternSourcesMissing"
                }
            }
            NoticeKind::CodePasteTooLarge => "files.codePasteTooLarge",
            NoticeKind::CodePaste { .. } => return None,
            NoticeKind::MermaidPasteFailed { .. } => "files.mermaidPasteFailed",
            NoticeKind::WebCaptureUnreadable => "files.webCaptureUnreadable",
            NoticeKind::WebCaptureNewer => "files.webCaptureNewer",
            NoticeKind::WebCaptureTruncated => "files.webCaptureTruncated",
            NoticeKind::WebPasteFailed { .. } => "files.webPasteFailed",
        })
    }

    /// The TS default English message (`en` locale).
    #[must_use]
    pub fn message_en(&self) -> String {
        match &self.kind {
            NoticeKind::CopyFailedNothing => "Could not copy: Nothing to copy".to_owned(),
            NoticeKind::CopiedAs { format } => format!("Copied as {format}."),
            NoticeKind::CopiedProperties => "Copied properties.".to_owned(),
            NoticeKind::ClipboardAccessBlocked => {
                "Clipboard access is blocked in this browser context.".to_owned()
            }
            NoticeKind::ClipboardMissingDesignData => {
                "Clipboard does not contain design data.".to_owned()
            }
            NoticeKind::PngClipboardUnavailable => {
                "PNG clipboard export is not available in this browser.".to_owned()
            }
            NoticeKind::ImagesUnavailableWeb { count } => {
                if *count == 1.0 {
                    "Pasted design includes 1 image that cannot be loaded in the web app. Use the desktop app to include it.".to_owned()
                } else {
                    format!(
                        "Pasted design includes {} images that cannot be loaded in the web app. Use the desktop app to include them.",
                        format_count_en(*count)
                    )
                }
            }
            NoticeKind::ImagesFetchFailed { count } => {
                if *count == 1.0 {
                    "Failed to fetch 1 image from Figma. Check that the source file is accessible and try again.".to_owned()
                } else {
                    format!(
                        "Failed to fetch {} images from Figma. Check that the source file is accessible and try again.",
                        format_count_en(*count)
                    )
                }
            }
            NoticeKind::PatternSourcesMissing { count } => {
                if *count == 1.0 {
                    "Pasted design includes a pattern fill whose source layer is not in this file, so it draws its colour instead; copy the design together with the layer its pattern uses to keep it.".to_owned()
                } else {
                    format!(
                        "Pasted design includes {} pattern fills whose source layers are not in this file, so they draw their colour instead; copy the design together with the layers their patterns use to keep them.",
                        format_count_en(*count)
                    )
                }
            }
            NoticeKind::CodePasteTooLarge => {
                "This paste is too large to read as layers. Paste a smaller part of it.".to_owned()
            }
            NoticeKind::CodePaste { report } => {
                let mut parts = vec![format!(
                    "Pasted {} layers",
                    format_count_en(report.layers)
                )];
                if report.components_as_frames > 0.0 {
                    parts.push(format!(
                        "{} components as frames",
                        format_count_en(report.components_as_frames)
                    ));
                }
                if report.placeholders > 0.0 {
                    parts.push(format!(
                        "{} placeholders",
                        format_count_en(report.placeholders)
                    ));
                }
                let dropped = report.dropped_props + report.variants_stripped;
                if dropped > 0.0 {
                    parts.push(format!("{} dropped", format_count_en(dropped)));
                }
                if report.tokens_bound > 0.0 {
                    parts.push(format!(
                        "{} tokens bound",
                        format_count_en(report.tokens_bound)
                    ));
                }
                if report.images_as_placeholders > 0.0 {
                    parts.push(format!(
                        "{} images as placeholders",
                        format_count_en(report.images_as_placeholders)
                    ));
                }
                parts.join(" · ")
            }
            NoticeKind::MermaidPasteFailed { error } => {
                format!("Could not read the Mermaid diagram. {error}")
            }
            NoticeKind::WebCaptureUnreadable => {
                "The copied web capture could not be read. Capture the page again.".to_owned()
            }
            NoticeKind::WebCaptureNewer => {
                "The copied web capture is from a newer capture extension. Update Pairdraw to paste it."
                    .to_owned()
            }
            NoticeKind::WebCaptureTruncated => {
                "The page was too large to capture whole, so part of it was left out.".to_owned()
            }
            NoticeKind::WebPasteFailed { error } => {
                format!("Could not paste the web content. {error}")
            }
        }
    }
}

/// `${number}` as JavaScript prints it: fixed notation between `1e-6` and `1e21`, exponential
/// outside, with a signed exponent and no leading exponent zeros.
#[must_use]
pub fn format_count_en(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value == f64::INFINITY {
        return "Infinity".to_owned();
    }
    if value == f64::NEG_INFINITY {
        return "-Infinity".to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let abs = value.abs();
    if !(1e-6..1e21).contains(&abs) {
        let exponential = format!("{value:e}");
        if let Some((mantissa, exponent)) = exponential.split_once('e') {
            let sign = if exponent.starts_with('-') { "" } else { "+" };
            return format!("{mantissa}e{sign}{exponent}");
        }
        return exponential;
    }
    format!("{value}")
}

/// Where the clipboard actions send the toasts they raise; the UI adapter shows them.
pub trait NoticeSink {
    fn notice(&mut self, notice: Notice);
}

impl NoticeSink for Vec<Notice> {
    fn notice(&mut self, notice: Notice) {
        self.push(notice);
    }
}

pub(crate) fn info(sink: &mut dyn NoticeSink, kind: NoticeKind) {
    sink.notice(Notice::new(NoticeLevel::Info, kind));
}

pub(crate) fn warning(sink: &mut dyn NoticeSink, kind: NoticeKind) {
    sink.notice(Notice::new(NoticeLevel::Warning, kind));
}

pub(crate) fn error(sink: &mut dyn NoticeSink, kind: NoticeKind) {
    sink.notice(Notice::new(NoticeLevel::Error, kind));
}

/// `reportNothingToCopy()` (`notice.ts:12`).
pub fn report_nothing_to_copy(sink: &mut dyn NoticeSink) {
    error(sink, NoticeKind::CopyFailedNothing);
}
