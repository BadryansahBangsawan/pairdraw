//! `figjam-text.ts`: a note body's or shape label's text size and typeface as props.

use js_value::JsValue;
use scene_graph::scene::figjam::{fig_jam_text_size, fig_jam_typeface};
use scene_graph::types::SceneNode;

use crate::values::{prop, s};

/// `figJamTextProps(text)`: `textSize` and `typeface`, each left out at FigJam's default.
#[must_use]
pub fn fig_jam_text_props(text: &SceneNode) -> Vec<JsValue> {
    let mut props = Vec::new();
    let size = fig_jam_text_size(text);
    if size != "small" {
        props.push(prop("textSize", s(size)));
    }
    if let Some(typeface) = fig_jam_typeface(text).filter(|t| *t != "simple") {
        props.push(prop("typeface", s(typeface)));
    }
    props
}
