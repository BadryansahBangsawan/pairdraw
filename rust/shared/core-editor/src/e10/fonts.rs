//! Font read tools (`packages/core/src/tools/read/fonts.ts`): `get_font_status`, `list_fonts`,
//! and `list_available_fonts`.

use std::collections::HashMap;

use indexmap::IndexMap;
use js_value::JsValue;
use scene_graph::scene::Graph;
use scene_graph::scene::components::locale_compare;
use scene_graph::scene::shared_styles::range_font_style;
use scene_graph::types::{CharacterStyleOverride, Field, JsString, SceneNode, SharedStyleType};
use sg_font_style::{load_key, spelling, standard_name};

use super::args;
use super::font_state::FontManager;
use super::host::Host;
use crate::R;
use crate::driver::with_editor;
use crate::e8::value::{V, obj, s, units};

const DEFAULT_FONT_FAMILY: &str = "Inter";

/// One face a text node draws in: its family, the load style key, and its display name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedFace {
    pub family: String,
    pub style: String,
    pub name: Vec<u16>,
}

fn text_str(u: &[u16]) -> String {
    String::from_utf16_lossy(u)
}

/// `faceStyleKey({ fontWeight, italic, fontStyle })`.
fn face_style_key(weight: f64, italic: bool, font_style: Option<&JsString>) -> String {
    let key = load_key(weight, italic);
    let Some(style) = font_style.filter(|s| !s.0.is_empty()) else {
        return key;
    };
    let style = text_str(&style.0);
    let spelled = spelling(&style);
    let weight_names = [key.clone(), standard_name(weight, italic)];
    if weight_names.iter().any(|name| spelling(name) == spelled) {
        key
    } else {
        style
    }
}

/// `textFontFace(node, style)` and `textFaceName(node, style)`.
fn node_face(node: &SceneNode, style: &CharacterStyleOverride) -> NamedFace {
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
        Some(family) => text_str(&family.0),
        None => node
            .font_family
            .value()
            .filter(|family| !family.0.is_empty())
            .map_or_else(|| DEFAULT_FONT_FAMILY.to_owned(), |f| text_str(&f.0)),
    };
    let range_style = range_font_style(node, style);
    let range_style = match &range_style {
        Field::Value(Some(style)) => Some(style),
        _ => None,
    };
    let name = range_style.map_or_else(|| units(&standard_name(weight, italic)), |s| s.0.clone());
    NamedFace {
        style: face_style_key(weight, italic, range_style),
        family,
        name,
    }
}

/// `collectNamedNodeFontFaces(node)`: each face once per `(family, style, name)`.
pub fn collect_named_node_font_faces(node: &SceneNode) -> Vec<NamedFace> {
    if crate::kind(node) != "TEXT" {
        return Vec::new();
    }
    let default_style = CharacterStyleOverride::default();
    let runs = node.style_runs.value().map_or(&[][..], Vec::as_slice);
    let mut faces: Vec<NamedFace> = Vec::new();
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
    nodes.retain(|node| crate::kind(node) == "TEXT");
    nodes
}

struct FaceUse {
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

fn strings(items: &[Vec<u16>]) -> V {
    V::Arr(items.iter().cloned().map(V::Str).collect())
}

fn cmp_locale(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    locale_compare(a, b)
        .partial_cmp(&0.0)
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// `get_font_status`: `new PairdrawAPI(figma).getFontStatus()` -> `readFontReadiness(graph, currentPageId)`.
pub fn get_font_status(host: &mut Host<'_>, _input: &JsValue) -> R<V> {
    host.fresh()?;
    let page_id = with_editor(host.script, |e| Ok(e.state.current_page_id.clone()))?;
    let fonts = with_editor(host.script, |e| Ok(e.e10.font_manager.clone()))?;
    let fonts = fonts.borrow();

    let mut uses: Vec<FaceUse> = Vec::new();
    let mut index: HashMap<(String, String, Vec<u16>), usize> = HashMap::new();
    for node in root_text_nodes(host.g, std::slice::from_ref(&page_id)) {
        for face in collect_named_node_font_faces(node) {
            let key = (face.family.clone(), face.style.clone(), face.name.clone());
            let at = *index.entry(key).or_insert_with(|| {
                uses.push(FaceUse {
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
        cmp_locale(&units(&a.family), &units(&b.family)).then_with(|| cmp_locale(&a.name, &b.name))
    });

    let mut faces = Vec::new();
    let mut issues = Vec::new();
    for face in &uses {
        let (status, source, substitute) =
            if let Some(source) = fonts.loaded_source(&face.family, &face.style) {
                ("available", s(source), V::Null)
            } else if fonts.is_family_loaded(&face.family) {
                ("substituted", V::Null, s(&face.family))
            } else if fonts.is_style_loaded(DEFAULT_FONT_FAMILY, "Regular") {
                ("substituted", V::Null, s(DEFAULT_FONT_FAMILY))
            } else {
                ("unresolved", V::Null, V::Null)
            };
        let entry = obj(vec![
            ("family", s(&face.family)),
            ("style", s(&face.style)),
            ("name", V::Str(face.name.clone())),
            ("status", s(status)),
            ("source", source),
            ("substituteFamily", substitute),
            ("reason", V::Null),
            ("nodeIds", strings(&face.node_ids)),
            ("nodeNames", strings(&face.node_names)),
        ]);
        if status != "available" {
            issues.push(entry.clone());
        }
        faces.push(entry);
    }
    Ok(obj(vec![
        ("faithful", V::Bool(issues.is_empty())),
        ("faces", V::Arr(faces)),
        ("issues", V::Arr(issues)),
    ]))
}

/// DFS pre-order walk of `currentPage.findAll`, collecting `(fontFamily, fontWeight)` of TEXT nodes.
fn collect_page_fonts(g: &Graph, parent_id: &JsString, out: &mut IndexMap<Vec<u16>, Vec<f64>>) {
    let Some(parent) = g.node(parent_id) else {
        return;
    };
    let children = parent.child_ids.value().map_or(&[][..], Vec::as_slice);
    for child_id in children {
        let Some(node) = g.node(child_id) else {
            continue;
        };
        if crate::kind(node) == "TEXT" {
            let family = node
                .font_family
                .value()
                .map(|f| f.0.clone())
                .unwrap_or_default();
            let weight = node.font_weight.value().copied().unwrap_or(400.0);
            let weights = out.entry(family).or_default();
            if !weights.contains(&weight) {
                weights.push(weight);
            }
        }
        collect_page_fonts(g, child_id, out);
    }
}

struct DocFaceUse {
    family: String,
    style: Vec<u16>,
    load_style: String,
    layer_ids: Vec<Vec<u16>>,
}

/// `listDocumentFonts(graph)` (`text/replace-fonts.ts`).
fn list_document_fonts(g: &Graph, fonts: &FontManager, filter: Option<&str>) -> V {
    let mut uses: IndexMap<(String, String), DocFaceUse> = IndexMap::new();
    let mut add = |node: &SceneNode, style: &CharacterStyleOverride| {
        let face = node_face(node, style);
        let style_lower = text_str(&face.name).to_lowercase();
        let key = (face.family.clone(), style_lower);
        let entry = uses.entry(key).or_insert_with(|| DocFaceUse {
            family: face.family,
            style: face.name,
            load_style: face.style,
            layer_ids: Vec::new(),
        });
        let is_shared_text = matches!(
            node.shared_style_type.value(),
            Some(Some(SharedStyleType::Text))
        );
        if crate::kind(node) == "TEXT" && !is_shared_text {
            let id = node.id.value().map(|id| id.0.clone()).unwrap_or_default();
            push_unique(&mut entry.layer_ids, id);
        }
    };
    let default_style = CharacterStyleOverride::default();
    for node in g.nodes() {
        if matches!(
            node.shared_style_type.value(),
            Some(Some(SharedStyleType::Text))
        ) {
            add(node, &default_style);
        }
        if crate::kind(node) != "TEXT" {
            continue;
        }
        add(node, &default_style);
        if let Some(runs) = node.style_runs.value() {
            for run in runs {
                add(node, &run.style);
            }
        }
    }
    let mut rows: Vec<(bool, String, Vec<u16>, usize)> = uses
        .into_values()
        .map(|u| {
            let missing = !fonts.is_style_loaded(&u.family, &u.load_style);
            (missing, u.family, u.style, u.layer_ids.len())
        })
        .collect();
    rows.sort_by(|a, b| {
        (b.0 as u8)
            .cmp(&(a.0 as u8))
            .then_with(|| cmp_locale(&units(&a.1), &units(&b.1)))
            .then_with(|| cmp_locale(&a.2, &b.2))
    });
    if let Some(q) = filter.filter(|q| !q.is_empty()) {
        let q_lower = q.to_lowercase();
        rows.retain(|row| row.1.to_lowercase().contains(&q_lower));
    }
    let count = rows.len() as f64;
    let fonts = rows
        .into_iter()
        .map(|(missing, family, style, layer_count)| {
            obj(vec![
                ("family", s(&family)),
                ("style", V::Str(style)),
                ("missing", V::Bool(missing)),
                ("layerCount", V::Num(layer_count as f64)),
            ])
        })
        .collect();
    obj(vec![("count", V::Num(count)), ("fonts", V::Arr(fonts))])
}

/// `list_fonts` (`tools/read/fonts.ts`).
pub fn list_fonts(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    host.fresh()?;
    let family_filter = args::text(input, "family").map(|u| text_str(&u));
    let scope = args::text(input, "scope").map(|u| text_str(&u));
    if scope.as_deref() == Some("document") {
        let fonts = with_editor(host.script, |e| Ok(e.e10.font_manager.clone()))?;
        let fonts = fonts.borrow();
        return Ok(list_document_fonts(
            host.g,
            &fonts,
            family_filter.as_deref(),
        ));
    }
    let page_id = with_editor(host.script, |e| Ok(e.state.current_page_id.clone()))?;
    let mut by_family: IndexMap<Vec<u16>, Vec<f64>> = IndexMap::new();
    collect_page_fonts(host.g, &page_id, &mut by_family);
    let mut result: Vec<(Vec<u16>, Vec<f64>)> = by_family
        .into_iter()
        .map(|(family, mut weights)| {
            weights.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            (family, weights)
        })
        .collect();
    if let Some(q) = family_filter.as_deref().filter(|q| !q.is_empty()) {
        let q_lower = q.to_lowercase();
        result.retain(|(family, _)| text_str(family).to_lowercase().contains(&q_lower));
    }
    let count = result.len() as f64;
    let fonts = result
        .into_iter()
        .map(|(family, weights)| {
            obj(vec![
                ("family", V::Str(family)),
                ("weights", V::Arr(weights.into_iter().map(V::Num).collect())),
            ])
        })
        .collect();
    Ok(obj(vec![
        ("count", V::Num(count)),
        ("fonts", V::Arr(fonts)),
    ]))
}

/// `list_available_fonts` (`tools/read/fonts.ts` + `figma-api/fonts/list.ts`): queries the
/// session's installed font host (`FontManager.listFamilies`), deduplicates, applies the optional
/// case-insensitive substring `family` filter, and sorts with `localeCompare`.
pub fn list_available_fonts(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let family_filter = args::text(input, "family").map(|u| text_str(&u));
    // `fontManager.listFamilyOptions()`: the installed host answers with its own catalog (the
    // bundled default plus whatever online/local sources that host enabled); with no measurer
    // but a session font host, the families recorded when the session synced it; with no host,
    // the E10 driver sees the providers' families as recorded: `font_catalog.txt` is generated
    // from the recorded Google, Material Symbols and Fontsource metadata responses by
    // `rust/parity/core-engine/e10/generate-catalog.ts` (ADR-043).
    let mut families: Vec<String> =
        match core_text::measure::current().and_then(|measurer| measurer.list_families()) {
            Some(host) => host,
            None => {
                let fonts = with_editor(host.script, |e| Ok(e.e10.font_manager.clone()))?;
                let hosted = fonts.borrow().hosted_families();
                match hosted {
                    Some(families) => families,
                    None => include_str!("font_catalog.txt")
                        .lines()
                        .filter(|line| !line.is_empty())
                        .map(str::to_owned)
                        .collect(),
                }
            }
        };
    let mut seen = std::collections::HashSet::with_capacity(families.len());
    families.retain(|family| seen.insert(family.clone()));
    if let Some(q) = family_filter.as_deref().filter(|q| !q.is_empty()) {
        let q_lower = q.to_lowercase();
        families.retain(|family| family.to_lowercase().contains(&q_lower));
    }
    families.sort_by(|a, b| cmp_locale(&units(a), &units(b)));
    let count = families.len() as f64;
    let fonts = families.into_iter().map(|f| s(&f)).collect();
    Ok(obj(vec![
        ("count", V::Num(count)),
        ("fonts", V::Arr(fonts)),
    ]))
}
