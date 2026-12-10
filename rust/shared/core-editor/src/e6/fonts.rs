//! The faces a text draws in, keyed as they load (`text/requirements/collect.ts`).

use scene_graph::scene::Graph;
use scene_graph::scene::shared_styles::range_font_style;
use scene_graph::types::{CharacterStyleOverride, Field, JsString, SceneNode};
use sg_script::encode::enc_units;

use crate::{child_ids, kind};

/// `DEFAULT_FONT_FAMILY` (`constants.ts`).
const DEFAULT_FONT_FAMILY: &str = "Inter";

/// `faceStyleKey({ fontWeight, italic, fontStyle })` (scene-graph `font-style.ts`): the weight's
/// load key, unless the face has a name the weight cannot pick.
fn face_style_key(weight: f64, italic: bool, font_style: Option<&JsString>) -> Vec<u16> {
    let key = sg_font_style::face_load_key(weight, italic);
    match font_style {
        Some(name) if !name.0.is_empty() => {
            let spelled = String::from_utf16_lossy(&name.0);
            if sg_font_style::spells_weight(&spelled, weight, italic) {
                key.encode_utf16().collect()
            } else {
                name.0.clone()
            }
        }
        _ => key.encode_utf16().collect(),
    }
}

/// `textFontFace(node, style)` (collect.ts:16): the face's family and load style.
fn text_font_face(node: &SceneNode, style: &CharacterStyleOverride) -> (Vec<u16>, Vec<u16>) {
    let weight = match style.font_weight {
        Field::Value(weight) => weight,
        _ => match node.font_weight {
            Field::Value(weight) if weight != 0.0 && !weight.is_nan() => weight,
            _ => 400.0,
        },
    };
    let italic = match style.italic {
        Field::Value(italic) => italic,
        _ => node.italic.value().copied().unwrap_or(false),
    };
    let family = match &style.font_family {
        Field::Value(family) => family.0.clone(),
        _ => match &node.font_family {
            Field::Value(family) if !family.0.is_empty() => family.0.clone(),
            _ => DEFAULT_FONT_FAMILY.encode_utf16().collect(),
        },
    };
    let named = range_font_style(node, style);
    let named = named.value().and_then(Option::as_ref);
    (family, face_style_key(weight, italic, named))
}

/// `collectNodeFontFaces(node)` (collect.ts:30): each face once by its key, in the order the text
/// uses them.
fn node_font_faces(node: &SceneNode) -> Vec<(Vec<u16>, Vec<u16>)> {
    if kind(node) != "TEXT" {
        return Vec::new();
    }
    let none = CharacterStyleOverride::default();
    let runs = node.style_runs.value().map_or(&[][..], |r| &r[..]);
    let mut faces: Vec<(Vec<u16>, Vec<u16>)> = Vec::new();
    let mut keys: Vec<Vec<u16>> = Vec::new();
    for style in std::iter::once(&none).chain(runs.iter().map(|run| &run.style)) {
        let face = text_font_face(node, style);
        let key = face_key(&face);
        if !keys.contains(&key) {
            keys.push(key);
            faces.push(face);
        }
    }
    faces
}

/// `${family}\0${style}`, the key faces are told apart by.
fn face_key((family, style): &(Vec<u16>, Vec<u16>)) -> Vec<u16> {
    let mut key = family.clone();
    key.push(0);
    key.extend(style);
    key
}

/// The driver's `collectNodeFontFaces` result: `[{family, style}]`.
pub(super) fn node_font_faces_out(node: &SceneNode) -> String {
    let faces: Vec<String> = node_font_faces(node)
        .iter()
        .map(|(family, style)| {
            format!(
                "{{\"family\":{},\"style\":{}}}",
                enc_units(family),
                enc_units(style)
            )
        })
        .collect();
    format!("[{}]", faces.join(","))
}

/// `collectGraphFontKeys(graph, nodeIds)` (collect.ts:38), as the driver writes it: each face's
/// `family\0style` key split at every NUL, so a family holding one splits further.
pub(super) fn graph_font_keys_out(g: &Graph, ids: &[String]) -> String {
    fn collect(g: &Graph, id: &str, keys: &mut Vec<Vec<u16>>) {
        let Some(node) = g.node(&JsString::from(id)) else {
            return;
        };
        if kind(node) == "TEXT" {
            for face in node_font_faces(node) {
                let key = face_key(&face);
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        for child in child_ids(node) {
            collect(g, &String::from_utf16_lossy(&child.0), keys);
        }
    }
    let mut keys = Vec::new();
    for id in ids {
        collect(g, id, &mut keys);
    }
    let written: Vec<String> = keys
        .iter()
        .map(|key| {
            let parts: Vec<String> = key.split(|&unit| unit == 0).map(enc_units).collect();
            format!("[{}]", parts.join(","))
        })
        .collect();
    format!("[{}]", written.join(","))
}

/// `loadBoundFonts(ctx, nodeIds)` (editor/text/bound-fonts.ts:38) in a headless editor: it reads
/// the families each changed text layer binds (`boundFamilies`, which reads
/// `node.boundVariables.fontFamily`), and the faces it would load arrive asynchronously, after
/// the command that changed the layers has returned, through `loadFontsForNodes`. That load
/// changes nothing a command observes, so only the synchronous reads run here.
pub(crate) fn load_bound_fonts(g: &Graph, ids: &[JsString]) -> crate::R<()> {
    for id in ids {
        if let Some(node) = g.node(id)
            && kind(node) == "TEXT"
            && node.bound_variables.value().is_none()
        {
            return Err(crate::undefined_read("fontFamily"));
        }
    }
    Ok(())
}
