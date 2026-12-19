//! Save format helpers, save-failure classification and the Save As retarget guard, ported from
//! `src/app/document/io/save/format.ts`, `src/app/document/save-failure.ts` and
//! `src/app/document/io/source/actions.ts` (`saveToNewTarget`, R6).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_write::WriteDocumentErrorCode;

/// The document formats a Save can write. PNG and SVG are exports, not saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveFormat {
    Fig,
    Pen,
}

impl SaveFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            SaveFormat::Fig => "fig",
            SaveFormat::Pen => "pen",
        }
    }
}

/// The format a target name asks for by its extension, when the name has one saves accept.
pub fn save_format_for_extension(path: &str) -> Option<SaveFormat> {
    let lower = path.to_lowercase();
    if lower.ends_with(".pen") {
        return Some(SaveFormat::Pen);
    }
    if lower.ends_with(".fig") || lower.ends_with(".jam") {
        return Some(SaveFormat::Fig);
    }
    None
}

/// The format a target name asks for by its extension; other names keep the fallback.
pub fn save_format_for_path(path: &str, fallback: SaveFormat) -> SaveFormat {
    save_format_for_extension(path).unwrap_or(fallback)
}

/// The format a file can be saved back into in place, or `None` when saving would convert it to
/// a different format (for example `.drawio`, `.mmd`, or `.html`).
pub fn direct_save_format_for_source(
    file_name_or_path: &str,
    source_format: &str,
) -> Option<SaveFormat> {
    let lower = file_name_or_path.to_lowercase();
    if source_format == "fig" && (lower.ends_with(".fig") || lower.ends_with(".jam")) {
        return Some(SaveFormat::Fig);
    }
    if source_format == "pen" && lower.ends_with(".pen") {
        return Some(SaveFormat::Pen);
    }
    None
}

/// The codes `SaveFailure` can hold (the structured write error codes are the same list).
pub const SAVE_FAILURE_CODES: [&str; 7] = [
    "locked",
    "read_only",
    "disk_full",
    "volume_missing",
    "permission_denied",
    "invalid_input",
    "unknown",
];

/// The structured error a save throws across the boundary: `{ code, message }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredWriteError {
    pub code: WriteDocumentErrorCode,
    pub message: String,
}

impl From<&str> for WriteDocumentErrorCode {
    fn from(value: &str) -> Self {
        match value {
            "read_only" => WriteDocumentErrorCode::ReadOnly,
            "locked" => WriteDocumentErrorCode::Locked,
            "disk_full" => WriteDocumentErrorCode::DiskFull,
            "volume_missing" => WriteDocumentErrorCode::VolumeMissing,
            "permission_denied" => WriteDocumentErrorCode::PermissionDenied,
            "invalid_input" => WriteDocumentErrorCode::InvalidInput,
            _ => WriteDocumentErrorCode::Unknown,
        }
    }
}

impl WriteDocumentErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            WriteDocumentErrorCode::ReadOnly => "read_only",
            WriteDocumentErrorCode::Locked => "locked",
            WriteDocumentErrorCode::DiskFull => "disk_full",
            WriteDocumentErrorCode::VolumeMissing => "volume_missing",
            WriteDocumentErrorCode::PermissionDenied => "permission_denied",
            WriteDocumentErrorCode::InvalidInput => "invalid_input",
            WriteDocumentErrorCode::Unknown => "unknown",
        }
    }
}

/// Parses a structured IPC write error `{ code, message }` (a `$num` or missing field fails)[^1].
///
/// [^1]: `parseDocumentWriteError` accepts an object with exactly the picklist `code` and string
/// `message`; valibot's `v.object` ignores unknown keys and requires both.
pub fn parse_document_write_error(value: &serde_json::Value) -> Option<StructuredWriteError> {
    let object = value.as_object()?;
    let code = object.get("code")?.as_str()?;
    if !SAVE_FAILURE_CODES.contains(&code) {
        return None;
    }
    let message = object.get("message")?.as_str()?;
    Some(StructuredWriteError {
        code: WriteDocumentErrorCode::from(code),
        message: message.to_owned(),
    })
}

/// A save that did not land. The editor keeps this until a later save does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveFailure {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<WriteDocumentErrorCode>,
    pub error: String,
}

/// The failure recorded for a structured IPC error: an `unknown` code is dropped, as TS keeps
/// only the message for it.
pub fn save_failure_from_structured(error: StructuredWriteError) -> SaveFailure {
    if error.code == WriteDocumentErrorCode::Unknown {
        SaveFailure {
            code: None,
            error: error.message,
        }
    } else {
        SaveFailure {
            code: Some(error.code),
            error: error.message,
        }
    }
}

/// The failure recorded for a browser DOMException (`QuotaExceededError`, `NotAllowedError`,
/// `NotFoundError`), or any other error's message with no code.
pub fn save_failure_from_dom_exception(name: &str, message: String) -> SaveFailure {
    match name {
        "QuotaExceededError" => SaveFailure {
            code: Some(WriteDocumentErrorCode::DiskFull),
            error: message,
        },
        "NotAllowedError" => SaveFailure {
            code: Some(WriteDocumentErrorCode::PermissionDenied),
            error: message,
        },
        "NotFoundError" => SaveFailure {
            code: Some(WriteDocumentErrorCode::VolumeMissing),
            error: message,
        },
        _ => SaveFailure {
            code: None,
            error: message,
        },
    }
}

/// The failure recorded for any other error: its message, no code.
pub fn save_failure_from_message(message: String) -> SaveFailure {
    SaveFailure {
        code: None,
        error: message,
    }
}

/// The state a document keeps a save failure in (`state.saveFailure`).
pub fn report_save_failure(state: &mut Option<SaveFailure>, failure: SaveFailure) -> SaveFailure {
    *state = Some(failure.clone());
    failure
}

/// Drops the failure notice after a save that replaced the document.
pub fn clear_save_failure(state: &mut Option<SaveFailure>) {
    if state.is_some() {
        *state = None;
    }
}

/// The desktop save target a document holds; `saveToNewTarget` restores all of it when the write
/// to the new target fails.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DocumentTarget {
    pub file_path: Option<PathBuf>,
    pub storage_binding: Option<String>,
    pub download_name: Option<String>,
    pub document_name: String,
    pub handle_name: Option<String>,
}

/// Why a save-as retarget did not land: the retarget guard refused a second one in flight, or the
/// write itself failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetargetError {
    Busy,
    Failed(String),
}

/// R6 / R9: Save As switches the document to the new target before writing and restores the
/// previous target when the write returns `false` or fails; a second retarget while one is in
/// flight is refused (`Ok(false)`) so a failure never restores another save's target.
pub fn save_to_new_target(
    target: &mut DocumentTarget,
    retargeting: &mut bool,
    plan: impl FnOnce(&mut DocumentTarget),
    save: impl FnOnce(&DocumentTarget) -> Result<bool, String>,
) -> Result<bool, RetargetError> {
    if *retargeting {
        return Ok(false);
    }
    *retargeting = true;
    let previous = target.clone();
    plan(target);
    let result = save(target);
    *retargeting = false;
    match result {
        Ok(true) => Ok(true),
        Ok(false) => {
            *target = previous;
            Ok(false)
        }
        Err(error) => {
            *target = previous;
            Err(RetargetError::Failed(error))
        }
    }
}

/// The target a Save As to `path` plans: no storage binding, path set, browser handle cleared.
/// The caller sets the document name and format as `setPlannedFilePath` / `saveFigFileAs` do.
pub fn plan_path_target(target: &mut DocumentTarget, path: &Path) {
    target.storage_binding = None;
    target.handle_name = None;
    target.file_path = Some(path.to_path_buf());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_format_from_the_extension() {
        assert_eq!(
            save_format_for_path("A.PEN", SaveFormat::Fig),
            SaveFormat::Pen
        );
        assert_eq!(
            save_format_for_path("a.fig", SaveFormat::Pen),
            SaveFormat::Fig
        );
        assert_eq!(
            save_format_for_path("a.jam", SaveFormat::Pen),
            SaveFormat::Fig
        );
        assert_eq!(
            save_format_for_path("a.txt", SaveFormat::Pen),
            SaveFormat::Pen
        );
        assert_eq!(
            direct_save_format_for_source("a.fig", "fig"),
            Some(SaveFormat::Fig)
        );
        assert_eq!(direct_save_format_for_source("a.pen", "fig"), None);
        assert_eq!(
            direct_save_format_for_source("a.pen", "pen"),
            Some(SaveFormat::Pen)
        );
        assert_eq!(direct_save_format_for_source("a.drawio", "drawio"), None);
    }

    #[test]
    fn classifies_save_failures_like_the_ts_app() {
        let unknown = parse_document_write_error(&serde_json::json!({
            "code": "unknown",
            "message": "EIO"
        }))
        .unwrap();
        assert_eq!(
            save_failure_from_structured(unknown),
            SaveFailure {
                code: None,
                error: "EIO".into()
            }
        );
        let locked = parse_document_write_error(&serde_json::json!({
            "code": "locked",
            "message": "read-only"
        }))
        .unwrap();
        assert_eq!(
            save_failure_from_structured(locked).code,
            Some(WriteDocumentErrorCode::Locked)
        );
        assert!(
            parse_document_write_error(&serde_json::json!({"code": "nope", "message": "x"}))
                .is_none()
        );
        assert!(parse_document_write_error(&serde_json::json!({"code": "locked"})).is_none());
        assert_eq!(
            save_failure_from_dom_exception("QuotaExceededError", "quota".into()).code,
            Some(WriteDocumentErrorCode::DiskFull)
        );
    }

    #[test]
    fn save_as_restores_the_previous_target_when_the_write_fails() {
        let mut target = DocumentTarget {
            file_path: Some(PathBuf::from("/old/a.fig")),
            storage_binding: None,
            download_name: Some("a.fig".into()),
            document_name: "a".into(),
            handle_name: None,
        };
        let previous = target.clone();
        let mut retargeting = false;

        let saved = save_to_new_target(
            &mut target,
            &mut retargeting,
            |target| plan_path_target(target, Path::new("/new/b.fig")),
            |target| {
                assert_eq!(target.file_path, Some(PathBuf::from("/new/b.fig")));
                Ok(false)
            },
        )
        .unwrap();

        assert!(!saved);
        assert_eq!(target, previous);
        assert!(!retargeting);

        let failed = save_to_new_target(
            &mut target,
            &mut retargeting,
            |target| plan_path_target(target, Path::new("/new/c.fig")),
            |_| Err("disk full".into()),
        );
        assert_eq!(failed, Err(RetargetError::Failed("disk full".into())));
        assert_eq!(target, previous);
        assert!(!retargeting);

        let mut busy = true;
        assert!(!save_to_new_target(&mut target, &mut busy, |_| {}, |_| Ok(true)).unwrap());
    }

    #[test]
    fn reporting_and_clearing_a_failure() {
        let mut state = None;
        let failure = save_failure_from_message("boom".into());
        assert_eq!(report_save_failure(&mut state, failure.clone()), failure);
        assert!(state.is_some());
        clear_save_failure(&mut state);
        assert!(state.is_none());
    }
}
