//! `dist/common/html.js`: namespaces, attributes, document modes, tag ids and special-element
//! tables. The tables live in [`super::html_data`].

pub use super::html_data::{NUMBERED_HEADERS, TAG_NAMES, get_tag_id};
use super::html_data::{SPECIAL_HTML, SPECIAL_MATHML, SPECIAL_SVG, TagId};

/// `NS` (`html.js:2-10`).
pub mod ns {
    pub const HTML: &str = "http://www.w3.org/1999/xhtml";
    pub const MATHML: &str = "http://www.w3.org/1998/Math/MathML";
    pub const SVG: &str = "http://www.w3.org/2000/svg";
    pub const XLINK: &str = "http://www.w3.org/1999/xlink";
    pub const XML: &str = "http://www.w3.org/XML/1998/namespace";
    pub const XMLNS: &str = "http://www.w3.org/2000/xmlns/";
}

/// `ATTRS` (`html.js:11-20`); only the names the tree builder compares.
pub mod attrs {
    pub const TYPE: &str = "type";
    pub const ACTION: &str = "action";
    pub const ENCODING: &str = "encoding";
    pub const PROMPT: &str = "prompt";
    pub const NAME: &str = "name";
    pub const COLOR: &str = "color";
    pub const FACE: &str = "face";
    pub const SIZE: &str = "size";
}

/// `DOCUMENT_MODE` (`html.js:27-31`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentMode {
    NoQuirks,
    Quirks,
    LimitedQuirks,
}

/// `SPECIAL_ELEMENTS[ns]?.has(id)` (`html.js:421-510`).
pub fn is_special_element(namespace: &str, tag_id: TagId) -> bool {
    let set = match namespace {
        ns::HTML => SPECIAL_HTML,
        ns::MATHML => SPECIAL_MATHML,
        ns::SVG => SPECIAL_SVG,
        _ => return false,
    };
    set.contains(&tag_id)
}

/// `NUMBERED_HEADERS.has(id)` (`html.js:511`).
pub fn is_numbered_header(tag_id: TagId) -> bool {
    NUMBERED_HEADERS.contains(&tag_id)
}

const UNESCAPED_TEXT: &[&str] = &[
    "style",
    "script",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
];

/// `hasUnescapedText(tagName, scriptingEnabled)` (`html.js:512-523`).
pub fn has_unescaped_text(tag_name: &str, scripting_enabled: bool) -> bool {
    UNESCAPED_TEXT.contains(&tag_name) || (scripting_enabled && tag_name == "noscript")
}
