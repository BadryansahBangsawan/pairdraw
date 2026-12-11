//! `DesignDocument` and its nodes (`packages/dom-css/src/types.ts`) as the HTML importer builds
//! them: text, and elements with attributes, the inline style and the computed style. Maps keep
//! insertion order, as the JS objects they stand for do for non-numeric keys.

use indexmap::IndexMap;

/// `DesignStyleDeclaration`.
pub type StyleMap = IndexMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesignNode {
    Text(String),
    Element(Box<DesignElement>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignElement {
    /// Lowercase.
    pub tag_name: String,
    pub attrs: StyleMap,
    pub children: Vec<DesignNode>,
    pub inline_style: Option<StyleMap>,
    pub computed_style: Option<StyleMap>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DesignDocument {
    pub children: Vec<DesignNode>,
}

/// `record[key] = value` on a plain JS object: `__proto__` sets the prototype, not a property.
pub fn set_property(map: &mut StyleMap, key: &str, value: &str) {
    if key != "__proto__" {
        map.insert(key.to_owned(), value.to_owned());
    }
}
