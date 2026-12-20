//! `@pairdraw/web-capture`'s app side (`packages/web-capture/src`) at 003ed1ce49: the capture
//! format, its limits and JSON schema, reading and normalizing a capture, its clipboard payload,
//! sanitizing foreign HTML, and the styled design document a paste imports. The in-page capturer
//! (`capturer/**`) runs inside a web page and is not ported.

pub mod clipboard;
pub mod design_document;
pub mod dom;
pub mod format;
pub mod html;
pub mod limits;
pub mod number;
pub mod parse;
pub mod record;
pub mod sanitize;
pub mod schema;
pub mod styles;
pub mod urls;
