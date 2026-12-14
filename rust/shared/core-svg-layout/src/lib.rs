//! The Skia side of the SVG export: the services `core-svg-export` takes, as a host that draws
//! the document passes them.
//!
//! `io/formats/svg/text/layout.ts` (`renderNodesToLaidOutSVG`) runs the export with the text the
//! font host shapes (`pdf/prepare.ts` `withPDFTextLayout`), a boolean's live result path
//! (`io/formats/boolean-path.ts`) and a vector mask's stroke band (`io/formats/stroke-outline.ts`)
//! from Skia path operations.

#![forbid(unsafe_code)]

use std::collections::HashSet;

use core_font_host::{
    DEFAULT_FONT_FAMILY, EMOJI_METRICS_FAMILY, FontHost, ParagraphOptions,
    SECTION_TITLE_FONT_FAMILY, ShapedLine, text_font_face,
};
use core_skia_paths::{
    ShapeSource, base_shape_path, copy, from_svg, is_even_odd, make_boolean_operation_path,
    stroke_area_path, to_svg,
};
use core_svg_export::{
    BooleanPathResolver, DrawnVariationsResolver, StrokeOutlinePath, StrokeOutlineResolver,
    SvgCharacterEdges, SvgExportOptions, SvgFallbackFace, SvgFontRequest, SvgTextLayout,
    SvgTextLine, geometry_blob_to_svg_path, node_outline_path, render_nodes_to_svg,
    render_region_svg, slice_region,
};
use scene_graph::scene::Graph;
use scene_graph::scene::geometry::ancestor_turn::VisualBounds;
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::{
    FillType, FontVariation, ImageFilters, JsString, MaskType, NodeType, SceneNode,
};
use skia_safe::Path;

/// `renderNodesToLaidOutSVG` (`svg/text/layout.ts`): layers as SVG with their text set as the
/// canvas sets it, each line on the baseline the canvas gives it, and wrapped paragraphs kept
/// wrapped.
///
/// Paired `graph` and `host` draw the text; an image paint with adjustments is refused, since
/// baking it needs the raster pipeline (no recorded case reaches one).
pub fn render_nodes_to_laid_out_svg(
    graph: &Graph,
    page_id: &JsString,
    node_ids: &[JsString],
    options: &SvgExportOptions<'_>,
    host: &FontHost,
) -> Result<Option<String>, String> {
    let prepare_ids: Vec<JsString> = if slice_region(graph, node_ids)?.is_some() {
        graph
            .node(page_id)
            .and_then(|page| page.child_ids.value().cloned())
            .unwrap_or_default()
    } else {
        node_ids.to_vec()
    };
    if has_adjusted_image_paints(graph, &prepare_ids) {
        return Err(
            "Unported: an image paint with adjustments (bakeAdjustedImages, raster pipeline)"
                .to_owned(),
        );
    }
    let stroke_resolver = needs_stroke_outlines(graph, &prepare_ids)
        .then_some(|graph: &Graph, node: &SceneNode| stroke_outline(graph, node));
    let boolean_resolver = needs_boolean_paths(graph)
        .then_some(|graph: &Graph, node: &SceneNode| boolean_path(graph, node));
    let text_layout = |node: &SceneNode| text_layout(host, node);
    let drawn_variations = |req: &SvgFontRequest| -> Vec<FontVariation> {
        core_font_host::drawn_variations(
            host.faces(),
            &req.family,
            req.weight,
            req.italic,
            &req.style,
            req.font_size,
            &req.variations,
            req.optical_size_from_font_size,
        )
        .into_iter()
        .map(|(axis, value)| FontVariation {
            axis: JsString::from(axis.as_str()),
            value,
        })
        .collect()
    };
    let options = SvgExportOptions {
        xml_declaration: options.xml_declaration,
        color_space: options.color_space,
        document_color_space: options.document_color_space.clone(),
        text_layout: Some(&text_layout as SvgTextLayout<'_>),
        font_alias: options.font_alias,
        drawn_variations: Some(&drawn_variations as DrawnVariationsResolver<'_>),
        boolean_path: boolean_resolver
            .as_ref()
            .map(|f| f as BooleanPathResolver<'_>),
        stroke_outline: stroke_resolver
            .as_ref()
            .map(|f| f as StrokeOutlineResolver<'_>),
    };
    render_nodes_to_svg(graph, page_id, node_ids, &options)
}

/// `renderRegionSVG` with the same host-backed text layout, font alias, drawn variations, boolean
/// paths and stroke outlines as [`render_nodes_to_laid_out_svg`].
pub fn render_region_to_laid_out_svg(
    graph: &Graph,
    page_id: &JsString,
    bounds: &VisualBounds,
    options: &SvgExportOptions<'_>,
    host: &FontHost,
) -> Result<Option<String>, String> {
    let page_children: Vec<JsString> = graph
        .node(page_id)
        .and_then(|page| page.child_ids.value().cloned())
        .unwrap_or_default();
    let stroke_resolver = needs_stroke_outlines(graph, &page_children)
        .then_some(|graph: &Graph, node: &SceneNode| stroke_outline(graph, node));
    let boolean_resolver = needs_boolean_paths(graph)
        .then_some(|graph: &Graph, node: &SceneNode| boolean_path(graph, node));
    let text_layout = |node: &SceneNode| text_layout(host, node);
    let drawn_variations = |req: &SvgFontRequest| -> Vec<FontVariation> {
        core_font_host::drawn_variations(
            host.faces(),
            &req.family,
            req.weight,
            req.italic,
            &req.style,
            req.font_size,
            &req.variations,
            req.optical_size_from_font_size,
        )
        .into_iter()
        .map(|(axis, value)| FontVariation {
            axis: JsString::from(axis.as_str()),
            value,
        })
        .collect()
    };
    let options = SvgExportOptions {
        xml_declaration: options.xml_declaration,
        color_space: options.color_space,
        document_color_space: options.document_color_space.clone(),
        text_layout: Some(&text_layout as SvgTextLayout<'_>),
        font_alias: options.font_alias,
        drawn_variations: Some(&drawn_variations as DrawnVariationsResolver<'_>),
        boolean_path: boolean_resolver
            .as_ref()
            .map(|f| f as BooleanPathResolver<'_>),
        stroke_outline: stroke_resolver
            .as_ref()
            .map(|f| f as StrokeOutlineResolver<'_>),
    };
    render_region_svg(graph, page_id, bounds, &options)
}

/// Whether exporting these layers has a visible vector mask whose clip path would drop a band
/// (`needsStrokeOutlines`).
pub fn needs_stroke_outlines(graph: &Graph, node_ids: &[JsString]) -> bool {
    node_ids.iter().any(|id| {
        graph
            .node(id)
            .is_some_and(|node| subtree_needs_stroke_outline(graph, node))
    })
}

/// Whether an export has to compute boolean geometry: a boolean contains no stored result path
/// (`needsBooleanPaths`).
pub fn needs_boolean_paths(graph: &Graph) -> bool {
    graph.nodes().any(|node| {
        node.type_.value() == Some(&NodeType::BooleanOperation)
            && node.fill_geometry.value().is_none_or(Vec::is_empty)
    })
}

/// `booleanPathResolver`: a boolean operation's live result path as SVG path data.
pub fn boolean_path(graph: &Graph, node: &SceneNode) -> Option<String> {
    let path = make_boolean_operation_path(&GraphShapes, graph, node)?;
    Some(to_svg(&path))
}

/// `strokeOutlineResolver`: a node's visible strokes as filled path data in its own box.
pub fn stroke_outline(graph: &Graph, node: &SceneNode) -> Option<StrokeOutlinePath> {
    if !has_drawn_stroke(node) {
        return None;
    }
    // The shape a node's strokes follow: a boolean's result path or its own outline.
    let source = if node.type_.value() == Some(&NodeType::BooleanOperation) {
        make_boolean_operation_path(&GraphShapes, graph, node)
    } else {
        base_shape_path(&GraphShapes, node)
    }?;
    // A line's source is already the area its stroke paints; every other layer strokes it.
    let area = if node.type_.value() == Some(&NodeType::Line) {
        copy(&source)
    } else {
        stroke_area_path(&source, node, true)?
    };
    if area.is_empty() {
        return None;
    }
    Some(StrokeOutlinePath {
        d: to_svg(&area),
        even_odd: is_even_odd(&area),
    })
}

/// `withPDFTextLayout`'s layout function: the lines the canvas gives a text node, with where each
/// character's glyphs stand and the face that draws characters their own file lacks. `None` for
/// text a measured layout cannot keep (a case that changes its length) and for a layout whose
/// lines do not match its shaped lines.
pub fn text_layout(host: &FontHost, node: &SceneNode) -> Option<Vec<SvgTextLine>> {
    // `canShape`: saved glyphs cannot stand for path text, and case changes that alter the
    // length move shaped lines off their characters.
    if node
        .text_path_data
        .value()
        .and_then(Option::as_ref)
        .is_some()
    {
        return None;
    }
    let units = node.text.value().map_or(&[][..], |text| &text.0);
    let shown = core_font_host::shown_text(node);
    if shown.encode_utf16().count() != units.len() {
        return None;
    }
    let mut layout = host
        .layout(
            node,
            &ParagraphOptions {
                half_leading: true,
                ..ParagraphOptions::default()
            },
        )
        .ok()?;
    layout
        .layout(host.faces(), core_font_host::layout_width(node, None))
        .ok()?;
    let height = layout.height();
    let metrics = layout.lines().to_vec();
    let shaped = layout.shaped_lines();
    if shaped.is_empty() || shaped.len() != metrics.len() {
        return None;
    }
    let offset_y = text_vertical_offset(node, height);
    let mut characters: Vec<Option<SvgCharacterEdges>> = vec![None; units.len()];
    for line in &shaped {
        collect_glyphs(&shown, line, units.len(), &mut characters);
    }
    let fallbacks = fallback_faces(host, node, &shown, &characters);
    Some(
        metrics
            .iter()
            .map(|line| SvgTextLine {
                start: line.start_index,
                end: line.end_including_newline.min(units.len()),
                x: line.left,
                y: line.baseline + offset_y,
                width: line.width,
                characters: characters.clone(),
                fallbacks: fallbacks.clone(),
            })
            .collect(),
    )
}

/// The glyphs of one shaped line: each character's edges.
fn collect_glyphs(
    shown: &str,
    line: &ShapedLine,
    text_len: usize,
    characters: &mut [Option<SvgCharacterEdges>],
) {
    for run in &line.runs {
        let origin = run.positions.first().copied().unwrap_or(0.0);
        for index in 0..run.glyphs.len() {
            let (Some(&x), Some(&byte)) =
                (run.positions.get(index * 2), run.utf8_starts.get(index))
            else {
                continue;
            };
            // The last glyph's advance ends where the run's pen ends.
            let advance = run
                .positions
                .get((index + 1) * 2)
                .map_or(origin + run.advance_x - x, |next| next - x);
            let first = utf16_index(shown, byte);
            if first >= text_len {
                continue;
            }
            let edges = SvgCharacterEdges {
                left: x,
                right: x + advance,
            };
            characters[first] = Some(match characters[first] {
                Some(known) => SvgCharacterEdges {
                    left: known.left.min(edges.left),
                    right: known.right.max(edges.right),
                },
                None => edges,
            });
        }
    }
}

/// The UTF-16 index a byte offset of `text` stands at, as `utf16IndicesByUtf8` maps one.
fn utf16_index(text: &str, byte: usize) -> usize {
    text.get(..byte).map_or_else(
        || text.encode_utf16().count(),
        |prefix| prefix.encode_utf16().count(),
    )
}

/// The Unicode scalar at UTF-16 offset `index`, as `String.prototype.codePointAt` reads it.
fn code_point_at(units: &[u16], index: usize) -> Option<char> {
    char::decode_utf16(units.get(index..)?.iter().copied())
        .next()?
        .ok()
}

/// `fallbackFaces` (`pdf/prepare.ts:132`) and `characterFace` (`canvas/text/placed.ts:173`): the
/// face of each drawn character the paragraph draws from another family than its text's own,
/// walking `paragraphSourceFamilies` in order and skipping `EMOJI_METRICS_FAMILY`.
fn fallback_faces(
    host: &FontHost,
    node: &SceneNode,
    shown: &str,
    characters: &[Option<SvgCharacterEdges>],
) -> Vec<Option<SvgFallbackFace>> {
    let faces = host.faces();
    let shown_units: Vec<u16> = shown.encode_utf16().collect();
    let runs = node.style_runs.value().cloned().unwrap_or_default();
    let mut fallbacks: Vec<Option<SvgFallbackFace>> = vec![None; characters.len()];
    for (index, edges) in characters.iter().enumerate() {
        if edges.is_none() {
            continue;
        }
        let Some(ch) = code_point_at(&shown_units, index) else {
            continue;
        };
        let run = runs
            .iter()
            .find(|run| {
                let start = run.start.max(0.0) as usize;
                index >= start && index < start + (run.length.max(0.0) as usize)
            })
            .map(|run| &run.style);
        let (requested, style) = text_font_face(node, run);
        let (weight, italic) = run.map_or_else(
            || {
                (
                    node.font_weight.value().copied().unwrap_or(400.0),
                    node.italic.value().copied().unwrap_or(false),
                )
            },
            |style| {
                (
                    style
                        .font_weight
                        .value()
                        .copied()
                        .unwrap_or(node.font_weight.value().copied().unwrap_or(400.0)),
                    style
                        .italic
                        .value()
                        .copied()
                        .unwrap_or_else(|| node.italic.value().copied().unwrap_or(false)),
                )
            },
        );
        // `fontAt`: the face the paragraph asks every family for is the loaded face of the
        // character's own family, or its requested weight/slant/style when that family is absent.
        let (drawn_weight, drawn_italic, drawn_style) =
            match faces.loaded_face(&requested, weight, italic, &style) {
                Some(loaded) => (
                    loaded.weight,
                    loaded.italic,
                    faces.drawn_style_key(&requested, weight, italic, &style),
                ),
                None => (weight, italic, style.clone()),
            };
        // `paragraphSourceFamilies`: own family, default family, loaded script fallbacks, then
        // emoji metrics.
        let mut candidates: Vec<(&str, bool)> = Vec::new();
        candidates.push((requested.as_str(), false));
        if requested != DEFAULT_FONT_FAMILY {
            candidates.push((DEFAULT_FONT_FAMILY, false));
        }
        for family in &faces.families {
            let name = family.name.as_str();
            if name != requested
                && name != DEFAULT_FONT_FAMILY
                && name != EMOJI_METRICS_FAMILY
                && name != SECTION_TITLE_FONT_FAMILY
            {
                candidates.push((name, true));
            }
        }
        if requested != EMOJI_METRICS_FAMILY {
            candidates.push((EMOJI_METRICS_FAMILY, false));
        }
        for (family_name, script_fallback) in candidates {
            let Some(family) = faces.family(family_name) else {
                continue;
            };
            let cand_style = if script_fallback {
                if family.is_style_loaded("Regular") {
                    "Regular".to_owned()
                } else {
                    continue;
                }
            } else {
                if family
                    .loaded_face(drawn_weight, drawn_italic, &drawn_style)
                    .is_none()
                {
                    continue;
                }
                if family.is_style_loaded(&drawn_style) {
                    drawn_style.clone()
                } else {
                    faces.drawn_style_key(family_name, drawn_weight, drawn_italic, &drawn_style)
                }
            };
            let covers = faces
                .typeface(family_name, &cand_style)
                .is_some_and(|typeface| typeface.unichar_to_glyph(ch as i32) != 0);
            if covers {
                if family_name != requested && family_name != EMOJI_METRICS_FAMILY {
                    fallbacks[index] = Some(SvgFallbackFace {
                        family: family_name.to_owned(),
                        style: cand_style,
                        file: 0,
                    });
                }
                break;
            }
        }
    }
    fallbacks
}

/// Whether a node or anything under it is a visible vector mask with a stroke band to keep.
fn subtree_needs_stroke_outline(graph: &Graph, node: &SceneNode) -> bool {
    if node.visible.value().copied().unwrap_or(true)
        && node.is_mask.value().copied().unwrap_or(false)
        && node.mask_type.value().copied() == Some(MaskType::Vector)
        && node.opacity.value().copied().unwrap_or(1.0) > 0.0
        && subtree_has_drawn_stroke(graph, node)
    {
        return true;
    }
    node.child_ids.value().is_some_and(|ids| {
        ids.iter().any(|id| {
            graph
                .node(id)
                .is_some_and(|child| subtree_needs_stroke_outline(graph, child))
        })
    })
}

/// Whether a node or anything under it has a stroke that paints.
fn subtree_has_drawn_stroke(graph: &Graph, node: &SceneNode) -> bool {
    has_drawn_stroke(node)
        || node.child_ids.value().is_some_and(|ids| {
            ids.iter().any(|id| {
                graph
                    .node(id)
                    .is_some_and(|child| subtree_has_drawn_stroke(graph, child))
            })
        })
}

/// `hasDrawnStroke`: a visible stroke of positive weight and opacity.
fn has_drawn_stroke(node: &SceneNode) -> bool {
    node.strokes.value().is_some_and(|strokes| {
        strokes
            .iter()
            .any(|stroke| stroke.visible && stroke.weight > 0.0 && stroke.opacity > 0.0)
    })
}

/// Whether any paint under these layers is an image with adjustments the vector formats must bake.
fn has_adjusted_image_paints(graph: &Graph, node_ids: &[JsString]) -> bool {
    let mut pending: Vec<JsString> = node_ids.to_vec();
    let mut seen: HashSet<JsString> = HashSet::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(node) = graph.node(&id) else {
            continue;
        };
        if paints_adjusted_image(node) {
            return true;
        }
        if let Some(children) = node.child_ids.value() {
            pending.extend(children.iter().cloned());
        }
    }
    false
}

/// `adjustedPaints(node).length > 0`: an image paint with a hash and non-zero adjustments.
fn paints_adjusted_image(node: &SceneNode) -> bool {
    let image = |type_: Option<&FillType>, hash: bool, filters: Option<&ImageFilters>| {
        type_ == Some(&FillType::Image) && hash && has_adjustments(filters)
    };
    node.fills.value().is_some_and(|fills| {
        fills.iter().any(|fill| {
            image(
                Some(&fill.type_),
                fill.image_hash.value().is_some(),
                fill.filters.value(),
            )
        })
    }) || node.strokes.value().is_some_and(|strokes| {
        strokes.iter().any(|stroke| {
            image(
                Some(&stroke.type_),
                stroke.image_hash.value().is_some(),
                stroke.filters.value(),
            )
        })
    })
}

/// `hasImageAdjustments`: a filter set with any value set away from zero.
fn has_adjustments(filters: Option<&ImageFilters>) -> bool {
    filters.is_some_and(|filters| {
        [
            filters.contrast.value(),
            filters.exposure.value(),
            filters.highlights.value(),
            filters.saturation.value(),
            filters.shadows.value(),
            filters.temperature.value(),
            filters.tint.value(),
        ]
        .iter()
        .any(|value| value.is_some_and(|value| *value != 0.0))
    })
}

/// A layer's shapes as the SVG exporter builds them, for the path operations a boolean or a
/// stroke band runs on.
///
/// The paths come from the same builders the export writes, so operands are the rounded outlines
/// its output carries; the renderer's own paths keep full precision.
struct GraphShapes;

impl ShapeSource for GraphShapes {
    fn node_shape(&self, node: &SceneNode) -> Option<Path> {
        node_outline_path(node).and_then(|d| from_svg(&d))
    }

    fn vector_paths(&self, node: &SceneNode) -> Option<Vec<Path>> {
        node.vector_network
            .value()
            .and_then(Option::as_ref)
            .and_then(|_| self.node_shape(node))
            .map(|path| vec![path])
    }

    fn fill_geometry(&self, node: &SceneNode) -> Option<Vec<Path>> {
        let geometry = node.fill_geometry.value()?;
        let paths: Vec<Path> = geometry
            .iter()
            .filter_map(|region| from_svg(&geometry_blob_to_svg_path(&region.commands_blob, None)))
            .collect();
        (!paths.is_empty()).then_some(paths)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use core_font_host::FontHost;
    use core_svg_export::SvgExportOptions;
    use scene_graph::scene::Graph;
    use scene_graph::types::{JsString, NodeField, NodePatch, Slot, TextAutoResize};

    use super::{render_nodes_to_laid_out_svg, text_layout, utf16_index};

    fn text_graph(family: &str, content: &str) -> (Graph, JsString, JsString) {
        let mut next_id = 0usize;
        let mut graph = Graph::new(Rc::new(RefCell::new(move |_: &Graph| {
            let id = format!("0:{next_id}");
            next_id += 1;
            id
        })))
        .expect("graph creates");
        let page_id = graph.get_pages(false)[0].clone();
        let node_id = graph
            .create_node(
                "TEXT",
                &page_id,
                &NodePatch(vec![
                    NodeField::Text(Slot::Value(JsString::from(content))),
                    NodeField::Fontfamily(Slot::Value(JsString::from(family))),
                    NodeField::Fontsize(Slot::Value(14.0)),
                    NodeField::Fontweight(Slot::Value(400.0)),
                    NodeField::Width(Slot::Value(200.0)),
                    NodeField::Height(Slot::Value(24.0)),
                    NodeField::Textautoresize(Slot::Value(TextAutoResize::None)),
                ]),
            )
            .expect("text node creates");
        (graph, page_id, node_id)
    }

    #[test]
    fn utf16_offsets_count_surrogate_pairs() {
        let text = "aé😀b";
        assert_eq!(utf16_index(text, 0), 0);
        assert_eq!(utf16_index(text, 1), 1);
        assert_eq!(utf16_index(text, 3), 2);
        // The emoji is four UTF-8 bytes and two UTF-16 units.
        assert_eq!(utf16_index(text, 7), 4);
        assert_eq!(utf16_index(text, text.len()), 5);
    }

    #[test]
    fn utf16_offsets_clamp_past_the_text() {
        assert_eq!(utf16_index("ab", 9), 2);
    }

    #[test]
    fn substituted_unloaded_font_emits_fallback_family_on_tspan() {
        let host = FontHost::new().expect("bundled fonts load");
        let (graph, page_id, node_id) = text_graph("JetBrains Mono", "Status");
        let svg = render_nodes_to_laid_out_svg(
            &graph,
            &page_id,
            &[node_id],
            &SvgExportOptions::default(),
            &host,
        )
        .expect("svg export succeeds")
        .expect("svg output present");
        assert!(
            svg.contains(r#"font-family="JetBrains Mono""#),
            "expected text element to keep requested family, got:\n{svg}"
        );
        assert!(
            svg.contains(r#"font-family="Inter">Status</tspan>"#),
            "expected substituted tspan to carry fallback font-family=\"Inter\", got:\n{svg}"
        );
    }

    #[test]
    fn loaded_own_font_does_not_emit_fallback_family_on_tspan() {
        let host = FontHost::new().expect("bundled fonts load");
        let (graph, _page_id, node_id) = text_graph("Inter", "Status");
        let node = graph.node(&node_id).expect("node exists");
        let lines = text_layout(&host, node).expect("text lays out");
        assert!(
            lines
                .iter()
                .all(|line| line.fallbacks.iter().all(Option::is_none)),
            "loaded own family should produce no fallback faces: {lines:?}"
        );
    }

    #[test]
    fn emoji_in_unloaded_font_does_not_emit_emoji_metrics_fallback() {
        let host = FontHost::new().expect("bundled fonts load");
        let (graph, _page_id, node_id) = text_graph("JetBrains Mono", "A😀");
        let node = graph.node(&node_id).expect("node exists");
        let lines = text_layout(&host, node).expect("text lays out");
        let fallbacks = &lines[0].fallbacks;
        assert_eq!(
            fallbacks[0].as_ref().map(|f| f.family.as_str()),
            Some("Inter")
        );
        assert!(
            fallbacks[1].is_none(),
            "emoji drawn by Pairdraw Emoji Metrics must not be emitted as a fallback face: {fallbacks:?}"
        );
    }
}
