//! `resolveFontReadiness(graph, rootIds)` (`packages/core/src/text/prepare.ts`, reporting through
//! `readFontReadiness` in `text/font/readiness.ts`) as the headless CLI runs it for
//! `pairdraw fonts <file>`: no online font provider, no web font fetch, no host or installed
//! fonts, so a face draws from the bundled fonts (`text/font/bundled.ts`) or not at all.
//!
//! In that setting the loading is bookkeeping: a bundled face loads and is `available`; any
//! other face loads from nowhere, the default face (Inter Regular, bundled) loads in its place,
//! and the face reads `substituted` by Inter. The faces' names come from the bundled catalog,
//! which names every face as Google Fonts does, so a name is the text's own or the standard
//! name of its weight and slant.
//!
//! A CSS generic family (`loadGenericFont`) draws a bundled face of its class; a bundled family
//! in a style the bundle lacks is substituted by the family itself, as TS reports it.

#![forbid(unsafe_code)]

use std::collections::HashMap;

pub use js_out::V;
use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::scene::shared_styles::range_font_style;
use scene_graph::types::{CharacterStyleOverride, Field, JsString, SceneNode};
use sg_font_style::{load_key, spelling, standard_name};

type R<T> = Result<T, String>;

const DEFAULT_FONT_FAMILY: &str = "Inter";

/// Inter's weights, each drawn from Inter's variable files (`INTER_WEIGHTS`).
const INTER_WEIGHTS: [&str; 9] = [
    "Thin",
    "ExtraLight",
    "Light",
    "Regular",
    "Medium",
    "SemiBold",
    "Bold",
    "ExtraBold",
    "Black",
];

/// The bundled families other than Inter, each with its one face.
const OTHER_BUNDLED: [&str; 2] = ["Noto Naskh Arabic", "Pairdraw Emoji Metrics"];

/// `GENERIC_FONT_FAMILIES` (`scene-graph/src/css/text.ts`).
const GENERIC_FONT_FAMILIES: [&str; 15] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "-apple-system",
    "blinkmacsystemfont",
    "math",
    "emoji",
    "fangsong",
];

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `GENERIC_FONT_FAMILIES_BY_CLASS` (`scene-graph/src/css/text.ts`): headless has no installed
/// fonts, so only a class whose candidates are bundled can draw.
const GENERIC_SANS: [&str; 1] = ["Inter"];
const GENERIC_SERIF: [&str; 6] = [
    "Georgia",
    "Times New Roman",
    "Times",
    "DejaVu Serif",
    "Liberation Serif",
    "Noto Serif",
];
const GENERIC_MONOSPACE: [&str; 8] = [
    "Menlo",
    "SF Mono",
    "Consolas",
    "Courier New",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Ubuntu Mono",
];

/// `GENERIC_FONT_FAMILY_CLASS`: the concrete family class a keyword names.
fn generic_class(family: &str) -> Option<&'static [&'static str]> {
    Some(match family.trim().to_lowercase().as_str() {
        "sans-serif" | "ui-sans-serif" | "system-ui" | "-apple-system" | "blinkmacsystemfont" => {
            &GENERIC_SANS
        }
        "serif" | "ui-serif" => &GENERIC_SERIF,
        "monospace" | "ui-monospace" => &GENERIC_MONOSPACE,
        _ => return None,
    })
}

/// Whether a face loads as bundled under this family: a generic keyword is never a face served
/// by name, and draws a bundled candidate of the class it names instead (`loadGenericFont`); a
/// named family needs its own bundled face.
fn loads_bundled(family: &str, style: &str) -> bool {
    if is_generic(family) {
        return generic_class(family).is_some_and(|candidates| {
            candidates
                .iter()
                .any(|candidate| is_bundled(candidate, style))
        });
    }
    is_bundled(family, style)
}

/// `BUNDLED_FONTS[family|style]` is set.
fn is_bundled(family: &str, style: &str) -> bool {
    if family == DEFAULT_FONT_FAMILY {
        let upright = style.strip_suffix(" Italic").unwrap_or(style);
        return INTER_WEIGHTS.contains(&upright);
    }
    OTHER_BUNDLED.contains(&family) && style == "Regular"
}

fn is_bundled_family(family: &str) -> bool {
    family == DEFAULT_FONT_FAMILY || OTHER_BUNDLED.contains(&family)
}

/// `isGenericFontFamily(family)`.
fn is_generic(family: &str) -> bool {
    let trimmed = family.trim_matches(sg_font_style::is_js_space);
    GENERIC_FONT_FAMILIES.contains(&trimmed.to_lowercase().as_str())
}

/// A face a text draws in, keyed as it loads, with the name the text gives it.
struct Face {
    family: String,
    style: String,
    name: Vec<u16>,
}

/// `faceStyleKey({ fontWeight, italic, fontStyle })`.
fn face_style_key(weight: f64, italic: bool, font_style: Option<&JsString>) -> String {
    let key = load_key(weight, italic);
    let Some(style) = font_style.filter(|s| !s.0.is_empty()) else {
        return key;
    };
    let style = text(&style.0);
    let spelled = spelling(&style);
    let weight_names = [key.clone(), standard_name(weight, italic)];
    if weight_names.iter().any(|name| spelling(name) == spelled) {
        key
    } else {
        style
    }
}

/// `textFontFace(node, style)` and `textFaceName(node, style)`.
fn node_face(node: &SceneNode, style: &CharacterStyleOverride) -> Face {
    let truthy = |n: f64| n != 0.0 && !n.is_nan();
    let weight = match style.font_weight.value() {
        Some(weight) => *weight,
        None => node
            .font_weight
            .value()
            .copied()
            .filter(|w| truthy(*w))
            .unwrap_or(400.0),
    };
    let italic = match style.italic.value() {
        Some(italic) => *italic,
        None => node.italic.value().copied().unwrap_or(false),
    };
    let family = match style.font_family.value() {
        Some(family) => text(&family.0),
        None => node
            .font_family
            .value()
            .filter(|family| !family.0.is_empty())
            .map_or_else(|| DEFAULT_FONT_FAMILY.to_string(), |family| text(&family.0)),
    };
    let range_style = range_font_style(node, style);
    let range_style = match &range_style {
        Field::Value(Some(style)) => Some(style),
        _ => None,
    };
    // The bundled catalog names a face as `standardStyleName` does; any other family has no
    // faces known here, so it takes the standard name too.
    let name = range_style.map_or_else(|| units(&standard_name(weight, italic)), |s| s.0.clone());
    Face {
        style: face_style_key(weight, italic, range_style),
        family,
        name,
    }
}

/// `collectNamedNodeFontFaces(node)`: each face once per family, style and name.
fn named_faces(node: &SceneNode) -> Vec<Face> {
    if node.type_.value().map(|t| t.as_str()) != Some("TEXT") {
        return Vec::new();
    }
    let default_style = CharacterStyleOverride::default();
    let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
    let mut faces: Vec<Face> = Vec::new();
    for style in std::iter::once(&default_style).chain(runs.iter().map(|run| &run.style)) {
        let face = node_face(node, style);
        let seen = faces
            .iter()
            .any(|f| f.family == face.family && f.style == face.style && f.name == face.name);
        if !seen {
            faces.push(face);
        }
    }
    faces
}

/// `rootTextNodes(graph, rootIds)`: each root and its subtree, text layers only.
fn root_text_nodes<'g>(g: &'g Graph, root_ids: &[JsString]) -> Vec<&'g SceneNode> {
    let mut nodes = Vec::new();
    for root_id in root_ids {
        let Some(root) = g.node(root_id) else {
            continue;
        };
        nodes.push(root);
        for (id, _) in g.flatten_tree(Some(root_id), 0.0) {
            if let Some(node) = g.node(&id) {
                nodes.push(node);
            }
        }
    }
    nodes.retain(|node| node.type_.value().map(|t| t.as_str()) == Some("TEXT"));
    nodes
}

struct Use {
    family: String,
    style: String,
    name: Vec<u16>,
    node_ids: Vec<Vec<u16>>,
    node_names: Vec<Vec<u16>>,
}

fn push_unique(list: &mut Vec<Vec<u16>>, item: Vec<u16>) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn s(text: &str) -> V {
    V::Str(units(text))
}

fn strings(items: &[Vec<u16>]) -> V {
    V::Arr(items.iter().cloned().map(V::Str).collect())
}

fn collect_uses(g: &Graph, root_ids: &[JsString]) -> Vec<Use> {
    let mut uses: Vec<Use> = Vec::new();
    let mut index: HashMap<(String, String, Vec<u16>), usize> = HashMap::new();
    for node in root_text_nodes(g, root_ids) {
        for face in named_faces(node) {
            let key = (face.family.clone(), face.style.clone(), face.name.clone());
            let at = *index.entry(key).or_insert_with(|| {
                uses.push(Use {
                    family: face.family,
                    style: face.style,
                    name: face.name,
                    node_ids: Vec::new(),
                    node_names: Vec::new(),
                });
                uses.len() - 1
            });
            let id = node.id.value().map(|id| id.0.clone()).unwrap_or_default();
            let name = node.name.value().map(|n| n.0.clone()).unwrap_or_default();
            push_unique(&mut uses[at].node_ids, id);
            push_unique(&mut uses[at].node_names, name);
        }
    }
    uses.sort_by(|a, b| {
        let by_family = locale_compare(&units(&a.family), &units(&b.family));
        let order = if by_family == 0.0 {
            locale_compare(&a.name, &b.name)
        } else {
            by_family
        };
        order.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
    });
    uses
}

/// The loaded state `readFontReadiness` asks of a font manager.
pub trait FontStatusSource {
    fn loaded_source(&self, family: &str, style: &str) -> Option<String>;
    fn is_family_loaded(&self, family: &str) -> bool;
    fn unavailable_reason(&self, family: &str, style: &str) -> Option<String> {
        let _ = (family, style);
        None
    }
}

/// `readFontReadiness` with a live font manager's loaded state (`readiness.ts`).
pub fn font_readiness_with(
    g: &Graph,
    root_ids: &[JsString],
    source: &dyn FontStatusSource,
) -> R<V> {
    let uses = collect_uses(g, root_ids);
    let mut faces = Vec::new();
    let mut issues = Vec::new();
    for face in &uses {
        let mut reason = V::Null;
        let (status, loaded_source, substitute) =
            if let Some(found) = source.loaded_source(&face.family, &face.style) {
                ("available", s(&found), V::Null)
            } else {
                let reason_text = source.unavailable_reason(&face.family, &face.style);
                if let Some(reason_text) = &reason_text {
                    reason = s(reason_text);
                }
                if source.is_family_loaded(&face.family) {
                    ("substituted", V::Null, s(&face.family))
                } else if source
                    .loaded_source(DEFAULT_FONT_FAMILY, "Regular")
                    .is_some()
                {
                    ("substituted", V::Null, s(DEFAULT_FONT_FAMILY))
                } else {
                    ("unresolved", V::Null, V::Null)
                }
            };
        let value = V::Obj(vec![
            ("family", s(&face.family)),
            ("style", s(&face.style)),
            ("name", V::Str(face.name.clone())),
            ("status", s(status)),
            ("source", loaded_source),
            ("substituteFamily", substitute),
            ("reason", reason),
            ("nodeIds", strings(&face.node_ids)),
            ("nodeNames", strings(&face.node_names)),
        ]);
        if status != "available" {
            issues.push(value.clone());
        }
        faces.push(value);
    }
    Ok(V::Obj(vec![
        ("faithful", V::Bool(issues.is_empty())),
        ("faces", V::Arr(faces)),
        ("issues", V::Arr(issues)),
    ]))
}

/// `resolveFontReadiness(graph, rootIds)` in the headless CLI's font setting.
pub fn font_readiness(g: &Graph, root_ids: &[JsString]) -> R<V> {
    let uses = collect_uses(g, root_ids);
    let available_of = |face: &Use| loads_bundled(&face.family, &face.style);
    let loaded_families: Vec<bool> = uses.iter().map(available_of).collect();
    let has_available = |family: &str| {
        uses.iter()
            .zip(&loaded_families)
            .any(|(face, available)| *available && face.family == family)
    };
    // A generic class the bundle can draw for any style substitutes inside itself (`isLoaded`
    // holds once its Regular does); one it cannot (serif, monospace in the headless bundle)
    // falls back to Inter.
    let class_draws = |family: &str| {
        generic_class(family).is_some_and(|candidates| {
            candidates.iter().any(|candidate| {
                is_bundled(candidate, "Regular")
                    || uses.iter().zip(&loaded_families).any(|(face, available)| {
                        *available && face.family.eq_ignore_ascii_case(candidate)
                    })
            })
        })
    };
    let mut faces = Vec::new();
    let mut issues = Vec::new();
    for (at, face) in uses.iter().enumerate() {
        let available = loaded_families[at];
        let substitute = if is_bundled_family(&face.family)
            || has_available(&face.family)
            || class_draws(&face.family)
        {
            face.family.as_str()
        } else {
            DEFAULT_FONT_FAMILY
        };
        let value = V::Obj(vec![
            ("family", s(&face.family)),
            ("style", s(&face.style)),
            ("name", V::Str(face.name.clone())),
            (
                "status",
                s(if available {
                    "available"
                } else {
                    "substituted"
                }),
            ),
            ("source", if available { s("bundled") } else { V::Null }),
            (
                "substituteFamily",
                if available { V::Null } else { s(substitute) },
            ),
            ("reason", V::Null),
            ("nodeIds", strings(&face.node_ids)),
            ("nodeNames", strings(&face.node_names)),
        ]);
        if !available {
            issues.push(value.clone());
        }
        faces.push(value);
    }
    Ok(V::Obj(vec![
        ("faithful", V::Bool(issues.is_empty())),
        ("faces", V::Arr(faces)),
        ("issues", V::Arr(issues)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_bundle() {
        assert!(is_bundled("Inter", "SemiBold Italic"));
        assert!(is_bundled("Noto Naskh Arabic", "Regular"));
        assert!(!is_bundled("Noto Naskh Arabic", "Bold"));
        assert!(!is_bundled("Inter", "Book"));
        assert!(is_generic(" Sans-Serif "));
    }

    #[test]
    fn keys_a_named_face() {
        let named = |s: &str| JsString(units(s));
        assert_eq!(
            face_style_key(600.0, false, Some(&named("Semi Bold"))),
            "SemiBold"
        );
        assert_eq!(
            face_style_key(400.0, true, Some(&named("italic"))),
            "Regular Italic"
        );
        assert_eq!(face_style_key(450.0, false, Some(&named("Book"))), "Book");
        assert_eq!(face_style_key(f64::NAN, false, None), "Regular");
    }
}
