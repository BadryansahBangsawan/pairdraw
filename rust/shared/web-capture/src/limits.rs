//! `limits.ts`: the capture format identifier, version, and the sizes readers enforce.

/// The capture format identifier that clipboard payloads and files carry.
pub const WEB_CAPTURE_FORMAT: &str = "pairdraw/web-capture";

/// The capture format version this package writes and reads.
pub const WEB_CAPTURE_VERSION: f64 = 1.0;

/// Elements one capture holds at most; a capturer stops descending once it reaches this.
pub const MAX_CAPTURE_ELEMENTS: usize = 20_000;

/// How deep a capture nests; deeper elements are left out, as browsers rarely draw them.
pub const MAX_CAPTURE_DEPTH: usize = 256;

/// Bytes one inlined image may take; a larger image stays a link the importer records.
pub const MAX_CAPTURE_IMAGE_BYTES: usize = 8 * 1024 * 1024;

/// Bytes all inlined images of a capture take together.
pub const MAX_CAPTURE_IMAGES_BYTES: usize = 48 * 1024 * 1024;

/// Characters of serialized capture JSON a reader accepts, images included.
pub const MAX_CAPTURE_JSON_LENGTH: usize = 96 * 1024 * 1024;

/// Characters of plain web HTML a paste styles; a larger fragment is refused.
pub const MAX_WEB_HTML_LENGTH: usize = 8 * 1024 * 1024;
