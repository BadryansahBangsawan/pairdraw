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
            let family = style
                .and_then(|style| style.font_family.value())
                .or_else(|| node.font_family.value())
                .map_or_else(String::new, ToString::to_string);
            let (_, face_style) = text_font_face(node, style);
            let key = JsString(format!("{family}|{face_style}").encode_utf16().collect());
            if digests.contains_key(&key) {
                return;
            }
            if let Some(bytes) = faces.loaded_bytes(&family, &face_style) {
                let digest = Sha1::digest(bytes);
                digests.insert(key, digest.to_vec());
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
