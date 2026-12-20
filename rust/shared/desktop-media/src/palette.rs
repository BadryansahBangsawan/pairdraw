//! Command palette descriptors for image AI (`src/app/editor/image-ai/palette.ts`), without Vue
//! icons/dialog wiring. The app renders the items and calls its dialog/actions on select.

use crate::image_ai::apply::can_hold_image_fill;

pub const IMAGE_AI_PALETTE_KEYWORDS: [&str; 4] = ["ai", "image", "generate", "background"];
pub const IMAGE_AI_PALETTE_GROUP: &str = "image-ai";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteCondition {
    Always,
    CanGenerateImageFill,
    CanEditImageBackground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteItemDef {
    pub id: &'static str,
    /// Message key in `useMediaMessages` (`generateImage`, `generateSVG`, ...).
    pub label_key: &'static str,
    pub keywords: &'static [&'static str],
    pub icon: &'static str,
    /// `openImageAIPrompt(store, ?)` kind; `None` for the direct remove-background action.
    pub prompt_kind: Option<&'static str>,
    pub condition: PaletteCondition,
}

const GENERATE_IMAGE_KEYWORDS: [&str; 4] = IMAGE_AI_PALETTE_KEYWORDS;
const GENERATE_SVG_KEYWORDS: [&str; 6] = ["ai", "image", "generate", "background", "svg", "vector"];
const GENERATE_FILL_KEYWORDS: [&str; 5] = ["ai", "image", "generate", "background", "fill"];

pub const IMAGE_AI_PALETTE_ITEMS: [PaletteItemDef; 5] = [
    PaletteItemDef {
        id: "image-ai:generate-image",
        label_key: "generateImage",
        keywords: &GENERATE_IMAGE_KEYWORDS,
        icon: "image-plus",
        prompt_kind: Some("generate-image"),
        condition: PaletteCondition::Always,
    },
    PaletteItemDef {
        id: "image-ai:generate-svg",
        label_key: "generateSVG",
        keywords: &GENERATE_SVG_KEYWORDS,
        icon: "pen-tool",
        prompt_kind: Some("generate-svg"),
        condition: PaletteCondition::Always,
    },
    PaletteItemDef {
        id: "image-ai:generate-fill",
        label_key: "generateImageFill",
        keywords: &GENERATE_FILL_KEYWORDS,
        icon: "paintbrush",
        prompt_kind: Some("generate-fill"),
        condition: PaletteCondition::CanGenerateImageFill,
    },
    PaletteItemDef {
        id: "image-ai:remove-background",
        label_key: "removeBackground",
        keywords: &GENERATE_IMAGE_KEYWORDS,
        icon: "eraser",
        prompt_kind: None,
        condition: PaletteCondition::CanEditImageBackground,
    },
    PaletteItemDef {
        id: "image-ai:replace-background",
        label_key: "replaceBackground",
        keywords: &GENERATE_IMAGE_KEYWORDS,
        icon: "wand-sparkles",
        prompt_kind: Some("replace-background"),
        condition: PaletteCondition::CanEditImageBackground,
    },
];

/// Inputs the palette conditions read from the active document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteContext {
    /// The active tab is a document tab.
    pub document_tab: bool,
    /// `resolveEditorProfile(store.state).edits` allows edits.
    pub edits: bool,
    /// One layer is selected.
    pub single_selected: bool,
    /// The selected layer's type, when a single layer is selected.
    pub selected_node_type: Option<&'static str>,
    /// Whether the selected layer has a vectorizable image fill.
    pub selected_has_vectorizable_image: bool,
}

impl PaletteContext {
    fn can_generate_image_fill(&self) -> bool {
        self.single_selected && self.selected_node_type.is_some_and(can_hold_image_fill)
    }

    fn can_edit_image_background(&self) -> bool {
        self.single_selected && self.selected_has_vectorizable_image
    }

    fn allows(&self, condition: PaletteCondition) -> bool {
        match condition {
            PaletteCondition::Always => true,
            PaletteCondition::CanGenerateImageFill => self.can_generate_image_fill(),
            PaletteCondition::CanEditImageBackground => self.can_edit_image_background(),
        }
    }
}

/// The palette items shown for `context`, or empty when the active tab is not an editable document.
pub fn palette_items(context: &PaletteContext) -> Vec<PaletteItemDef> {
    if !context.document_tab || !context.edits {
        return Vec::new();
    }
    IMAGE_AI_PALETTE_ITEMS
        .iter()
        .filter(|item| context.allows(item.condition))
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(context: &PaletteContext) -> Vec<&'static str> {
        palette_items(context)
            .into_iter()
            .map(|item| item.id)
            .collect()
    }

    fn document(selected_node_type: Option<&'static str>, image: bool) -> PaletteContext {
        PaletteContext {
            document_tab: true,
            edits: true,
            single_selected: selected_node_type.is_some(),
            selected_node_type,
            selected_has_vectorizable_image: image,
        }
    }

    #[test]
    fn offers_items_by_selection() {
        assert_eq!(ids(&document(None, false)).len(), 2);
        assert_eq!(
            ids(&document(Some("TEXT"), false)),
            vec!["image-ai:generate-image", "image-ai:generate-svg"]
        );
        assert_eq!(
            ids(&document(Some("RECTANGLE"), false)),
            vec![
                "image-ai:generate-image",
                "image-ai:generate-svg",
                "image-ai:generate-fill",
            ]
        );
        assert_eq!(
            ids(&document(Some("IMAGE"), true)),
            vec![
                "image-ai:generate-image",
                "image-ai:generate-svg",
                "image-ai:remove-background",
                "image-ai:replace-background",
            ]
        );
        let mut hidden = document(None, false);
        hidden.document_tab = false;
        assert!(palette_items(&hidden).is_empty());
        let mut read_only = document(None, false);
        read_only.edits = false;
        assert!(palette_items(&read_only).is_empty());
    }
}
