//! Text sizes as a headless editor has them: `textAutoResizeChanges` (`layout/text-auto-resize.ts`)
//! on the glyph-width estimate of `layout/text-measurement.ts` (no text measurer is installed and
//! HarfBuzz has no parsed font, so `measureTextWithFont` gives null), and the part of
//! `pathTextEditChanges` (`editor/text/path-edit.ts`) that needs no glyph outlines.

use scene_graph::scene::fields::{self, PatchExt};
use scene_graph::types::{Field, NodeField, NodePatch, SceneNode, Slot};

use super::style::js_max;
use crate::{R, kind, text, unported};

/// `TEXT_METRIC_FIELDS` (scene-graph fields/text.ts:4).
const TEXT_METRIC_FIELDS: [&str; 15] = [
    "text",
    "fontSize",
    "fontFamily",
    "fontWeight",
    "italic",
    "letterSpacing",
    "styleRuns",
    "fontVariations",
    "opticalSizeFromFontSize",
    "fontFeatures",
    "textParagraphs",
    "listSpacing",
    "paragraphSpacing",
    "paragraphIndent",
    "hangingList",
];

/// `TEXT_CONTENT_FIELDS` and `WRAP_WIDTH_KEYS` (text-auto-resize.ts:6, :9) with the keys both
/// sets add to the metric fields.
const AUTO_WIDTH_EXTRA: [&str; 7] = [
    "textCase",
    "textDirection",
    "minWidth",
    "maxWidth",
    "textAutoResize",
    "textTruncation",
    "maxLines",
];

/// `TEXT_AUTO_RESIZE_KEYS` beyond `TEXT_AUTO_WIDTH_KEYS` (text-auto-resize.ts:11).
const AUTO_RESIZE_EXTRA: [&str; 2] = ["lineHeight", "width"];

/// `PATH_TEXT_LAYOUT_FIELDS` (path-edit.ts:21).
const PATH_TEXT_LAYOUT_FIELDS: [&str; 8] = [
    "text",
    "fontFamily",
    "fontWeight",
    "italic",
    "fontStyle",
    "fontSize",
    "letterSpacing",
    "textAlignHorizontal",
];

const GLYPH_WIDTH_FACTOR: f64 = 0.6;

fn auto_width_key(key: &str) -> bool {
    TEXT_METRIC_FIELDS.contains(&key) || AUTO_WIDTH_EXTRA.contains(&key)
}

/// `hasTextAutoResizeChange(changes)`.
fn has_auto_resize_change(changes: &NodePatch) -> bool {
    changes
        .keys()
        .iter()
        .any(|k| auto_width_key(k) || AUTO_RESIZE_EXTRA.contains(k))
}

/// `Math.round(x)`.
fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `node.text.length` of `node.text || ''`.
fn text_len(node: &SceneNode) -> f64 {
    node.text.value().map_or(0.0, |t| t.0.len() as f64)
}

/// A width or height read from the node: `undefined` as `None`.
fn number(field: &Field<f64>) -> Option<f64> {
    field.value().copied()
}

/// `estimateTextSize(node, maxWidth)` (text-measurement.ts:15), the estimate path.
pub(crate) fn estimate(
    node: &SceneNode,
    max_width: Option<f64>,
    fonts: Option<&crate::e10::Fonts>,
) -> (f64, f64) {
    // `measureTextWithFont` inside `estimateTextSize` (`text-measurement.ts:27`): the loaded
    // fonts measure when they can, before the glyph-width estimate.
    if let Some(measured) = crate::e10::estimate_measured(node, max_width, fonts) {
        return measured;
    }
    let size = number(&node.font_size).unwrap_or(f64::NAN);
    // `node.fontSize || 14`.
    let font_size = if size == 0.0 || size.is_nan() {
        14.0
    } else {
        size
    };
    // `lineStepPixels(lineHeight, fontSize) ?? 0` (scene-graph text/lengths.ts:20).
    let own = match node.line_height.value() {
        Some(Some(length)) if length.unit.as_str() == "PIXELS" => length.value,
        Some(Some(length)) => js_round(length.value / 100.0 * font_size),
        _ => 0.0,
    };
    let explicit = (own > 0.0).then_some(own);
    let char_width = font_size * GLYPH_WIDTH_FACTOR;
    let single = (text_len(node) * char_width).ceil();
    let line_h = explicit.unwrap_or_else(|| (font_size * 1.4).ceil());
    if let Some(max) = max_width
        && max != 0.0
        && max > 0.0
        && single > max
    {
        let lines = (single / max).ceil();
        return (max, (lines * line_h).ceil());
    }
    (single, line_h)
}

/// `measureTextForLayout` (layout/text-measurement.ts:66): measured when a measurer is
/// installed and can, estimated otherwise, and the node's own size while its fonts are not
/// prepared.
pub(crate) fn measure_text_for_layout(
    node: &SceneNode,
    max_width: Option<f64>,
    fonts: Option<&crate::e10::Fonts>,
) -> (f64, f64) {
    let Some(measurer) = core_text::measure::current() else {
        return estimate(node, max_width, fonts);
    };
    if let Some(size) = measurer.measure(node, max_width) {
        return (size.width, size.height);
    }
    // Empty text measures nothing but its line, which needs no fonts beyond the default.
    let empty = node.text.value().is_none_or(|t| t.0.is_empty());
    if kind(node) != "TEXT" || empty {
        return estimate(node, max_width, fonts);
    }
    (
        node.width.value().copied().unwrap_or(0.0),
        node.height.value().copied().unwrap_or(0.0),
    )
}

/// `autoWidthWrapWidth(node)` (text-measurement.ts:43).
pub(crate) fn auto_width_wrap_width(node: &SceneNode) -> Option<f64> {
    let max = match &node.max_width {
        Field::Value(Some(max)) => *max,
        _ => return None,
    };
    let min = match &node.min_width {
        Field::Value(Some(min)) => *min,
        _ => 0.0,
    };
    Some(js_max(max, min))
}

/// `measureAutoWidthText(node, wrapWidth)` (text-measurement.ts:87).
pub(crate) fn measure_auto_width_text(
    node: &SceneNode,
    wrap: Option<f64>,
    fonts: Option<&crate::e10::Fonts>,
) -> (f64, f64) {
    let measured = measure_text_for_layout(node, wrap, fonts);
    let Some(wrap) = wrap else {
        return measured;
    };
    // Its one-line width, without the max width the paragraph would otherwise wrap it at.
    let mut natural_node = node.clone();
    natural_node.max_width = Field::Value(None);
    let natural = measure_text_for_layout(&natural_node, None, fonts);
    if natural.0 > wrap {
        (wrap, measured.1)
    } else {
        measured
    }
}

fn mode(node: &SceneNode) -> &'static str {
    node.text_auto_resize.value().map_or("", |m| m.as_str())
}

/// `textAutoResizeChanges(node, changes)` (text-auto-resize.ts:44).
pub(crate) fn text_auto_resize_changes(
    node: &SceneNode,
    changes: &NodePatch,
    fonts: Option<&crate::e10::Fonts>,
) -> NodePatch {
    if kind(node) != "TEXT" || !has_auto_resize_change(changes) {
        return NodePatch::default();
    }
    if matches!(node.text_path_data, Field::Value(Some(_))) {
        return NodePatch::default();
    }
    let mut next = node.clone();
    fields::assign(&mut next, changes);
    let height_mode = mode(&next);
    let width = number(&next.width);
    if height_mode != "HEIGHT" && height_mode != "WIDTH_AND_HEIGHT" {
        let height = measure_text_for_layout(&next, width, fonts).1;
        // `height || null`.
        let value = (height != 0.0 && !height.is_nan()).then_some(height);
        return NodePatch(vec![NodeField::Derivedtextheight(Slot::Value(value))]);
    }
    let measured = if height_mode == "HEIGHT" {
        measure_text_for_layout(&next, width, fonts)
    } else {
        measure_auto_width_text(&next, auto_width_wrap_width(&next), fonts)
    };
    let mut resized = NodePatch(vec![
        NodeField::Derivedlayout(Slot::Value(None)),
        NodeField::Derivedtextglyphs(Slot::Value(None)),
        NodeField::Derivedtextheight(Slot::Value(None)),
    ]);
    let width_change = changes.keys().iter().any(|k| auto_width_key(k));
    if height_mode == "WIDTH_AND_HEIGHT" && width_change && measured.0 > 0.0 {
        resized.0.push(NodeField::Width(Slot::Value(measured.0)));
    }
    if measured.1 > 0.0 {
        resized.0.push(NodeField::Height(Slot::Value(measured.1)));
    }
    resized
}

/// `pathTextEditChanges(node, changes)` (path-edit.ts:88). Laying path text out again needs the
/// font's glyph outlines (`shapeText` in the renderer): milestone 3, the font host; a headless
/// editor has none, so the Rust port refuses as `Unported` rather than reach.
pub(crate) fn path_text_edit_changes(node: &SceneNode, changes: &NodePatch) -> R<NodePatch> {
    if kind(node) != "TEXT" {
        return Ok(NodePatch::default());
    }
    let layout_change = PATH_TEXT_LAYOUT_FIELDS.iter().any(|key| {
        changes
            .field(key)
            .is_some_and(|f| !fields::holds_undefined(f))
    });
    if !layout_change {
        return Ok(NodePatch::default());
    }
    let new_text = match changes.field("text") {
        Some(NodeField::Text(Slot::Value(t))) => Some(t),
        _ => node.text.value(),
    };
    let blank = new_text.is_none_or(|t| text::js_trim(&t.0).is_empty());
    let has_box = matches!(node.text_path_box, Field::Value(Some(_)));
    if blank {
        return Ok(if has_box {
            NodePatch(vec![
                NodeField::Derivedtextglyphs(Slot::Value(None)),
                NodeField::Strokegeometry(Slot::Value(Vec::new())),
            ])
        } else {
            NodePatch::default()
        });
    }
    let glyphs = matches!(&node.derived_text_glyphs, Field::Value(Some(g)) if !g.is_empty());
    if !has_box || !glyphs {
        return Ok(NodePatch::default());
    }
    Err(unported(
        "laying path text out along its path (glyph outlines, milestone 3)",
    ))
}

/// `{...a, ...b}` of two partial nodes.
pub(crate) fn spread(a: &NodePatch, b: &NodePatch) -> NodePatch {
    a.spread(b)
}

/// `sizeAutoResizingText(graph, rootId, wrappingOnly)` (`layout/text-auto-resize.ts:84`).
pub fn size_auto_resizing_text(
    g: &mut scene_graph::scene::Graph,
    root_id: &scene_graph::types::JsString,
    wrapping_only: bool,
) -> R<bool> {
    size_auto_resizing_text_with(g, root_id, wrapping_only, None)
}

/// `size_auto_resizing_text` with the loaded faces of the editor measuring it.
pub fn size_auto_resizing_text_with(
    g: &mut scene_graph::scene::Graph,
    root_id: &scene_graph::types::JsString,
    wrapping_only: bool,
    fonts: Option<&crate::e10::Fonts>,
) -> R<bool> {
    let mut changed = false;
    let mut stack = vec![root_id.clone()];
    while let Some(id) = stack.pop() {
        let Some(node) = g.node(&id).cloned() else {
            continue;
        };
        if let Some(children) = node.child_ids.value() {
            stack.extend(children.iter().cloned());
        }
        if kind(&node) != "TEXT" {
            continue;
        }
        let current_mode = node.text_auto_resize.value().copied();
        if wrapping_only && current_mode != Some(scene_graph::types::TextAutoResize::Height) {
            continue;
        }
        let is_unsized = current_mode == Some(scene_graph::types::TextAutoResize::Height)
            && number(&node.width).unwrap_or(0.0) <= 0.0;
        let mode_val = if is_unsized {
            scene_graph::types::TextAutoResize::WidthAndHeight
        } else {
            current_mode.unwrap_or(scene_graph::types::TextAutoResize::WidthAndHeight)
        };
        let changes = text_auto_resize_changes(
            &node,
            &NodePatch(vec![NodeField::Textautoresize(Slot::Value(mode_val))]),
            fonts,
        );
        let new_w = match changes.field("width") {
            Some(NodeField::Width(Slot::Value(w))) => Some(*w),
            _ => None,
        };
        let new_h = match changes.field("height") {
            Some(NodeField::Height(Slot::Value(h))) => Some(*h),
            _ => None,
        };
        let resized = new_w.is_some_and(|w| Some(w) != number(&node.width))
            || new_h.is_some_and(|h| Some(h) != number(&node.height));
        let measured = match changes.field("derivedTextHeight") {
            Some(NodeField::Derivedtextheight(Slot::Value(new))) => {
                match (new, &node.derived_text_height) {
                    (None, Field::Value(None)) => false,
                    (None, _) => true,
                    (Some(new), Field::Value(Some(current))) => new != current,
                    (Some(_), _) => true,
                }
            }
            _ => false,
        };
        if resized || measured {
            g.update_node(&id, changes)?;
        }
        changed |= resized;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use scene_graph::types::{JsString, TextAutoResize};

    fn text_node(content: &str, mode: TextAutoResize) -> SceneNode {
        let mut node = fields::empty_node();
        fields::set(
            &mut node,
            NodeField::Type(Slot::Value(scene_graph::types::NodeType::Text)),
        );
        node.text = Field::Value(JsString::from(content));
        node.font_size = Field::Value(10.0);
        node.width = Field::Value(100.0);
        node.text_auto_resize = Field::Value(mode);
        node
    }

    #[test]
    fn estimates_auto_width_text() {
        let node = text_node("abcd", TextAutoResize::WidthAndHeight);
        let changes = NodePatch(vec![NodeField::Text(Slot::Value(JsString::from("abcdef")))]);
        let out = text_auto_resize_changes(&node, &changes, None);
        assert_eq!(
            out.field("width"),
            Some(&NodeField::Width(Slot::Value(36.0)))
        );
        assert_eq!(
            out.field("height"),
            Some(&NodeField::Height(Slot::Value(14.0)))
        );
    }

    #[test]
    fn an_installed_measurer_falls_back_to_the_loaded_font_estimate() {
        let mut node = fields::empty_node();
        fields::set(
            &mut node,
            NodeField::Type(Slot::Value(scene_graph::types::NodeType::Text)),
        );
        node.text = Field::Value(JsString::from(""));
        node.font_size = Field::Value(14.0);
        node.font_family = Field::Value(JsString::from("Inter"));
        let manager = std::rc::Rc::new(std::cell::RefCell::new(
            crate::e10::font_state::FontManager::default(),
        ));
        assert!(manager.borrow_mut().load_bundled("Inter", "Regular"));
        let none: std::rc::Rc<dyn core_text::measure::TextMeasurer> =
            std::rc::Rc::new(|_: &SceneNode, _: Option<f64>| None);
        let (width, height) = core_text::measure::with(none, || {
            measure_text_for_layout(&node, None, Some(&manager))
        });
        assert_eq!((width, height), (0.0, 17.0));
    }

    #[test]
    fn fixed_text_learns_its_height() {
        let node = text_node("", TextAutoResize::None);
        let changes = NodePatch(vec![NodeField::Fontsize(Slot::Value(0.0))]);
        let out = text_auto_resize_changes(&node, &changes, None);
        assert_eq!(
            out.0,
            vec![NodeField::Derivedtextheight(Slot::Value(Some(20.0)))]
        );
    }
}
