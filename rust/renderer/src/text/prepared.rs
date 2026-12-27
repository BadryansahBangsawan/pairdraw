//! `canvas/text/preparation/cache.ts`: texts as they were laid out for earlier draws. Laying out the same texts again
//! was most of what drawing a page of many layers took.

use std::collections::HashMap;
use std::rc::Rc;

use core_font_host::{FontHost, TextLayout};
use scene_graph::types::{
    Field, FontFeature, FontVariation, JsString, LeadingTrim, NodeType, SceneNode,
    SceneNodeTextAlignHorizontal, SceneNodeTextTruncation, StyleRun, TextAutoResize, TextCase,
    TextDirection, TextLength, TextParagraphStyle,
};
use skia_safe::Color4f;

/// When so many texts, or characters in them, are held, the ones not drawn since the last time that happened go.
const MOST_TEXTS: usize = 4096;
const MOST_UNITS: usize = 262_144;

macro_rules! inputs {
    ($($field:ident: $type:ty,)*) => {
        /// `PARAGRAPH_INPUT_KEYS` (`paragraph/inputs.ts`): what a layer's paragraphs are made from. The decorations
        /// are not among them, as they are found at every draw.
        struct Inputs {
            $($field: Field<$type>,)*
        }

        impl Inputs {
            fn of(node: &SceneNode) -> Self {
                Self { $($field: node.$field.clone(),)* }
            }

            fn same(&self, node: &SceneNode) -> bool {
                $(self.$field == node.$field)&&*
            }
        }
    };
}

inputs! {
    type_: NodeType,
    text: JsString,
    font_family: JsString,
    font_size: f64,
    font_weight: f64,
    italic: bool,
    font_style: Option<JsString>,
    style_runs: Vec<StyleRun>,
    font_variations: Vec<FontVariation>,
    optical_size_from_font_size: bool,
    font_features: Vec<FontFeature>,
    text_language: Option<JsString>,
    text_direction: TextDirection,
    text_case: TextCase,
    letter_spacing: TextLength,
    line_height: Option<TextLength>,
    text_align_horizontal: SceneNodeTextAlignHorizontal,
    leading_trim: LeadingTrim,
    text_truncation: SceneNodeTextTruncation,
    max_lines: Option<f64>,
    text_paragraphs: Vec<TextParagraphStyle>,
    list_spacing: f64,
    paragraph_spacing: f64,
    paragraph_indent: f64,
    hanging_list: bool,
    text_auto_resize: TextAutoResize,
    width: f64,
    height: f64,
    min_width: Option<f64>,
    max_width: Option<f64>,
}

/// The layer, and the colour its characters have where no run sets another.
type Key = (JsString, [u32; 4]);

pub struct PreparedText {
    inputs: Inputs,
    pub layout: TextLayout,
    units: usize,
}

#[derive(Default)]
pub struct PreparedTexts {
    /// What the texts were laid out with. A host never changes: other faces come as another one.
    host: Option<Rc<FontHost>>,
    recent: HashMap<Key, PreparedText>,
    older: HashMap<Key, PreparedText>,
    units: usize,
}

impl PreparedTexts {
    pub fn key(node: &SceneNode, color: Color4f) -> Option<Key> {
        let id = node.id.value()?.clone();
        Some((id, color.as_array().map(f32::to_bits)))
    }

    /// The text of `key`, when `node` still says the same; it has to be given back with [`Self::put`].
    pub fn take(
        &mut self,
        key: &Key,
        node: &SceneNode,
        host: &Rc<FontHost>,
    ) -> Option<PreparedText> {
        if !self.host.as_ref().is_some_and(|own| Rc::ptr_eq(own, host)) {
            *self = Self {
                host: Some(host.clone()),
                ..Self::default()
            };
        }
        let found = match self.recent.remove(key) {
            Some(text) => {
                self.units -= text.units;
                text
            }
            None => self.older.remove(key)?,
        };
        found.inputs.same(node).then_some(found)
    }

    pub fn made(node: &SceneNode, layout: TextLayout) -> PreparedText {
        PreparedText {
            inputs: Inputs::of(node),
            layout,
            units: node.text.value().map_or(0, |text| text.0.len()),
        }
    }

    pub fn put(&mut self, key: Key, text: PreparedText) {
        if text.units > MOST_UNITS {
            return;
        }
        if self.recent.len() >= MOST_TEXTS || self.units + text.units > MOST_UNITS {
            self.older = std::mem::take(&mut self.recent);
            self.units = 0;
        }
        self.units += text.units;
        self.recent.insert(key, text);
    }

    /// How many texts are held.
    pub fn len(&self) -> usize {
        self.recent.len() + self.older.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SkiaState;
    use crate::text::render_text;
    use scene_graph::scene::fields::assign;
    use scene_graph::types::{Fill, decode_node_patch};

    fn node(text: &str) -> SceneNode {
        let mut node = SceneNode::default();
        change(&mut node, text);
        node
    }

    fn change(node: &mut SceneNode, patch: &str) {
        let patch = decode_node_patch(patch).unwrap_or_else(|e| panic!("{e}"));
        assign(node, &patch);
    }

    fn host() -> Rc<FontHost> {
        Rc::new(FontHost::new().unwrap_or_else(|e| panic!("{e}")))
    }

    fn drawn(state: &mut SkiaState, node: &SceneNode) -> Vec<u8> {
        let mut surface = skia_safe::surfaces::raster_n32_premul((260, 160)).expect("a surface");
        let fill: Option<&Fill> = node.fills.value().and_then(|fills| fills.first());
        render_text(state, surface.canvas(), node, fill);
        let picture = surface.image_snapshot();
        let pixels = picture.peek_pixels().expect("pixels");
        pixels.bytes().expect("bytes").to_vec()
    }

    #[test]
    fn a_kept_text_draws_as_a_new_one_after_every_change() {
        let host = host();
        let state = || SkiaState {
            font_host: Some(host.clone()),
            ..SkiaState::default()
        };
        let mut layer = node(
            r##"{"id":"1:2","type":"TEXT","text":"Some words to wrap here","fontFamily":"Inter","fontSize":20,"fontWeight":400,"width":200,"height":60,"textAutoResize":"NONE"}"##,
        );
        let mut kept = state();
        let first = drawn(&mut kept, &layer);
        assert!(first.iter().any(|byte| *byte != 0), "the text draws");
        assert_eq!(kept.prepared_texts.len(), 1, "the text is kept");
        assert!(drawn(&mut kept, &layer) == first);
        assert_eq!(kept.prepared_texts.len(), 1);
        for patch in [
            r#"{"text":"Other words"}"#,
            r#"{"fontSize":14}"#,
            r#"{"width":50}"#,
            r#"{"letterSpacing":{"value":3,"unit":"PIXELS"}}"#,
            r#"{"lineHeight":{"value":31,"unit":"PIXELS"}}"#,
            r#"{"textAlignHorizontal":"RIGHT"}"#,
            r#"{"textCase":"UPPER"}"#,
            r#"{"maxLines":1,"textTruncation":"ENDING"}"#,
            r#"{"styleRuns":[{"start":0,"length":5,"style":{"fontSize":24}}]}"#,
            r#"{"textDecoration":"UNDERLINE"}"#,
        ] {
            let before = drawn(&mut kept, &layer);
            change(&mut layer, patch);
            let new = drawn(&mut state(), &layer);
            assert!(
                drawn(&mut kept, &layer) == new,
                "{patch} draws as in a new text"
            );
            assert!(before != new, "{patch} shows");
            assert_eq!(kept.prepared_texts.len(), 1, "{patch}: the old one is gone");
        }
    }

    #[test]
    fn the_texts_of_long_ago_make_room() {
        let mut texts = PreparedTexts::default();
        let host = host();
        let layer =
            node(r#"{"id":"1:2","type":"TEXT","text":"a","fontFamily":"Inter","fontSize":20}"#);
        let layout = || {
            host.layout(&layer, &Default::default())
                .unwrap_or_else(|e| panic!("{e}"))
        };
        let key = |at: usize| (JsString::from(format!("1:{at}").as_str()), [0; 4]);
        for at in 0..MOST_TEXTS * 2 + 10 {
            texts.put(key(at), PreparedTexts::made(&layer, layout()));
        }
        assert_eq!(texts.len(), MOST_TEXTS + 10);
        assert!(texts.take(&key(0), &layer, &host).is_none());
    }
}
