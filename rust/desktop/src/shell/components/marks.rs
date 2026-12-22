//! Which rows of the panel hold values an instance's layer has of its own
//! (`OverriddenMarker.vue`, `overrides/fields.ts`), and their reset.

use scene_graph::instance_fields::INSTANCE_OVERRIDE_FIELDS;
use scene_graph::scene::extra::{AUTO_LAYOUT_FIELDS, SIZE_FIELDS};

use super::{View, js, kind, node_id};
use crate::CompMarks;
use crate::shell::Shell;

const FILLS: &[&str] = &["fills", "fillStyleId"];
const STROKES: &[&str] = &[
    "strokes",
    "strokeWeight",
    "strokeAlign",
    "strokeJoin",
    "strokeMiterLimit",
    "dashPattern",
    "strokeStyleId",
];
const EFFECTS: &[&str] = &["effects", "effectStyleId"];
const TEXT: &[&str] = &[
    "text",
    "fontFamily",
    "fontSize",
    "fontWeight",
    "lineHeight",
    "letterSpacing",
    "italic",
    "textAlignHorizontal",
    "textAlignVertical",
    "textCase",
    "textDecoration",
    "fontVariations",
    "fontFeatures",
    "textAutoResize",
    "textTruncation",
    "maxLines",
    "leadingTrim",
    "listSpacing",
    "hangingList",
    "textDirection",
    "styleRuns",
    "textParagraphs",
    "textStyleId",
];
const CORNERS: &[&str] = &[
    "cornerRadius",
    "topLeftRadius",
    "topRightRadius",
    "bottomRightRadius",
    "bottomLeftRadius",
    "cornerSmoothing",
];
const AUTO_LAYOUT_MORE: &[&str] = &[
    "itemReverseZIndex",
    "layoutAlignSelf",
    "layoutGrow",
    "counterAxisAlignContent",
];

/// The fields a marked row writes that an instance can hold for itself.
fn fields(group: &str) -> Vec<&'static str> {
    let (first, more): (&[&str], &[&str]) = match group {
        "fills" => (FILLS, &[]),
        "strokes" => (STROKES, &[]),
        "effects" => (EFFECTS, &[]),
        "text" => (TEXT, &[]),
        "size" => (&SIZE_FIELDS, &[]),
        "corners" => (CORNERS, &[]),
        "autoLayout" => (&AUTO_LAYOUT_FIELDS, AUTO_LAYOUT_MORE),
        "layoutGrids" => (&["layoutGrids", "gridStyleId"], &[]),
        "clip" => (&["clipsContent"], &[]),
        "appearance" => (&["visible"], &[]),
        "opacity" => (&["opacity", "blendMode"], &[]),
        _ => (&[], &[]),
    };
    first
        .iter()
        .chain(more)
        .copied()
        .filter(|field| INSTANCE_OVERRIDE_FIELDS.contains(field))
        .collect()
}

pub(super) fn marks(view: &View<'_>) -> CompMarks {
    let Some(node) = view.single() else {
        return CompMarks::default();
    };
    let id = node_id(node);
    if !view.editor.can_override_fields(view.graph, &id) {
        return CompMarks::default();
    }
    let held = view.editor.overridden_fields(view.graph, &id);
    let on = |group: &str| {
        fields(group)
            .iter()
            .any(|field| held.iter().any(|held| *held == js(field)))
    };
    CompMarks {
        room: true,
        fills: on("fills"),
        strokes: on("strokes"),
        effects: on("effects"),
        text: on("text"),
        size: on("size"),
        corners: on("corners"),
        has_auto_layout: matches!(
            kind(node),
            "FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE"
        ),
        auto_layout: on("autoLayout"),
        layout_grids: on("layoutGrids"),
        clip: on("clip"),
        appearance: on("appearance"),
        opacity: on("opacity"),
    }
}

impl Shell {
    /// Gives a marked row its component's values back.
    pub(super) fn comp_reset(&self, group: &str) {
        let Some(node) = self.comp_node() else { return };
        let fields: Vec<String> = fields(group).into_iter().map(str::to_owned).collect();
        if !fields.is_empty() {
            self.comp_edit(|editor, graph| {
                editor.reset_layer_overrides(graph, &node, Some(&fields))
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fields;

    #[test]
    fn every_marked_row_has_fields_an_instance_can_hold() {
        for group in [
            "fills",
            "strokes",
            "effects",
            "text",
            "size",
            "corners",
            "autoLayout",
            "layoutGrids",
            "clip",
            "appearance",
            "opacity",
        ] {
            assert!(!fields(group).is_empty(), "{group}");
        }
        assert!(fields("position").is_empty());
    }
}
