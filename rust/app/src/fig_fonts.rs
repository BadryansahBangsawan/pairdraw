//! `settleFontDigestMap` (`kiwi/fig/node-change/font/digests.ts`): the SHA-1 digests of the font
//! files a document's text uses, which a `.fig` write stores in each text's `fontMetaData`.

use core_font_host::{Faces, text_font_face};
use indexmap::IndexMap;
use scene_graph::scene::Graph;
use scene_graph::types::{CharacterStyleOverride, JsString, NodeType};
use sha1::{Digest, Sha1};

/// Every `family|style` the document's text uses (`documentFontKeys`) and the digest of the
/// file loaded for it, as `fontManager.loadedData` gives it. A family no bundled file draws, such
/// as a web font, has no digest.
pub fn document_font_digests(graph: &Graph, faces: &Faces) -> IndexMap<JsString, Vec<u8>> {
    let mut digests = IndexMap::new();
    for node in graph.nodes() {
        if node.type_.value().copied() != Some(NodeType::Text) {
            continue;
        }
        let mut add = |style: Option<&CharacterStyleOverride>| {
            // `textFontFace`: the family a run resolves to, with `baseFamily`'s default when a
            // layer sets none (a bound font family or the default Inter).
            let (family, face_style) = text_font_face(node, style);
            let weight = style
                .and_then(|style| style.font_weight.value().copied())
                .filter(|weight| *weight != 0.0)
                .or_else(|| node.font_weight.value().copied())
                .filter(|weight| *weight != 0.0)
                .unwrap_or(400.0);
            let italic = style
                .and_then(|style| style.italic.value().copied())
                .unwrap_or_else(|| node.italic.value().copied().unwrap_or(false));
            let key = JsString(format!("{family}|{face_style}").encode_utf16().collect());
            if digests.contains_key(&key) {
                return;
            }
            let loaded_style = faces.drawn_style_key(&family, weight, italic, &face_style);
            if let Some(bytes) = faces.loaded_bytes(&family, &loaded_style) {
                let digest = Sha1::digest(bytes).to_vec();
                // `derived_font_meta` looks a face up by its style spelling (lowercased, spaces
                // removed) when a node sets `fontStyle`; keep the same digest under that key too.
                let spelled: String = face_style
                    .to_lowercase()
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                let spelled_key = JsString(format!("{family}|{spelled}").encode_utf16().collect());
                if spelled_key != key {
                    digests.insert(spelled_key, digest.clone());
                }
                digests.insert(key, digest);
            }
        };
        add(None);
        if let Some(runs) = node.style_runs.value() {
            for run in runs {
                add(Some(&run.style));
            }
        }
    }
    digests
}
