//! `format.ts`: the capture types as the schema derives them, and why a read fails.
//!
//! A capture is kept as JSON (`serde_json::Value`, object keys in insertion order), the form
//! the schema validates and the clipboard carries.

use serde_json::Value;

/// A page or element captured with the styles the browser computed for it (`WebCapture`).
pub type WebCapture = Value;

pub type WebCaptureFont = Value;

pub type WebCaptureViewport = Value;

/// Why a capture could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebCaptureReadError {
    Invalid,
    TooLarge,
    UnsupportedVersion,
}

impl WebCaptureReadError {
    /// The TS string of the error (`'invalid'`, `'too-large'`, `'unsupported-version'`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Invalid => "invalid",
            Self::TooLarge => "too-large",
            Self::UnsupportedVersion => "unsupported-version",
        }
    }
}

/// `{ ok: true, capture }` or `{ ok: false, error }`.
#[derive(Clone, Debug, PartialEq)]
pub enum WebCaptureReadResult {
    Ok(WebCapture),
    Err(WebCaptureReadError),
}
