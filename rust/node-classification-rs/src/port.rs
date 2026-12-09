//! The Rust port of `packages/fig/src/node-classification.ts`.

#![forbid(unsafe_code)]

const UNSUPPORTED_FRAGMENT_TYPES: [&str; 12] = [
    "STYLE",
    "STYLE_SET",
    "INTERNAL_ONLY_NODE",
    "WIDGET",
    "STAMP",
    "SHAPE_WITH_TEXT",
    "CODE_BLOCK",
    "TABLE_NODE",
    "TABLE_CELL",
    "SECTION_OVERLAY",
    "SLIDE",
    "VARIABLE_COLLECTION",
];

const CONTAINER_AND_RESOURCE_TYPES: [&str; 4] = ["DOCUMENT", "CANVAS", "VARIABLE_SET", "VARIABLE"];

/// `GENERATED_FRAME_TYPES` from `packages/scene-graph/src/generated/index.ts`.
const GENERATED_FRAME_TYPES: [&str; 3] = ["SHAPE_WITH_TEXT", "STICKY", "CONNECTOR"];

fn unsupported(kind: &str) -> bool {
    UNSUPPORTED_FRAGMENT_TYPES.contains(&kind) && !GENERATED_FRAME_TYPES.contains(&kind)
}

/// Port of `isUnsupportedFigFragmentType` (`packages/fig/src/node-classification.ts:29`).
pub fn is_unsupported_fig_fragment_type(r#type: Option<String>) -> Result<bool, String> {
    Ok(unsupported(r#type.as_deref().unwrap_or("")))
}

/// Port of `isFigClipboardVisualType` (`packages/fig/src/node-classification.ts:35`).
pub fn is_fig_clipboard_visual_type(r#type: Option<String>) -> Result<bool, String> {
    Ok(match r#type.as_deref() {
        None | Some("") => false,
        Some(kind) => !CONTAINER_AND_RESOURCE_TYPES.contains(&kind) && !unsupported(kind),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_frames_are_kept() {
        assert_eq!(
            is_unsupported_fig_fragment_type(Some("SHAPE_WITH_TEXT".into())),
            Ok(false)
        );
        assert_eq!(
            is_unsupported_fig_fragment_type(Some("WIDGET".into())),
            Ok(true)
        );
        assert_eq!(is_unsupported_fig_fragment_type(None), Ok(false));
    }

    #[test]
    fn visual_types() {
        assert_eq!(is_fig_clipboard_visual_type(Some("FRAME".into())), Ok(true));
        assert_eq!(
            is_fig_clipboard_visual_type(Some("CANVAS".into())),
            Ok(false)
        );
        assert_eq!(is_fig_clipboard_visual_type(Some(String::new())), Ok(false));
        assert_eq!(
            is_fig_clipboard_visual_type(Some("STAMP".into())),
            Ok(false)
        );
    }
}
