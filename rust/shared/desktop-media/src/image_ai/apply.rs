//! Pure decisions from `src/app/editor/image-ai/apply.ts`: which fill a generated image goes into,
//! how fills change, and how generated files are named and placed. The app applies the resulting
//! plan to the SceneGraph/EditorStore (store image, record one own undo step, update node, render).

const IMAGE_FILL_TARGET_TYPES: [&str; 10] = [
    "FRAME",
    "RECTANGLE",
    "ROUNDED_RECTANGLE",
    "ELLIPSE",
    "STAR",
    "POLYGON",
    "VECTOR",
    "BOOLEAN_OPERATION",
    "COMPONENT",
    "INSTANCE",
];

use crate::image_ai::types::ImageAIOrientation;

/// `canHoldImageFill`: closed shapes and containers a generated image can fill.
pub fn can_hold_image_fill(node_type: &str) -> bool {
    IMAGE_FILL_TARGET_TYPES.contains(&node_type)
}

/// `orientationFor`: the generated shape that best fits a box.
pub fn orientation_for(width: f64, height: f64) -> ImageAIOrientation {
    if width <= 0.0 || height <= 0.0 {
        return ImageAIOrientation::Square;
    }
    let ratio = width / height;
    if ratio >= 1.25 {
        ImageAIOrientation::Landscape
    } else if ratio <= 0.8 {
        ImageAIOrientation::Portrait
    } else {
        ImageAIOrientation::Square
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FillColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl FillColor {
    pub fn transparent() -> Self {
        Self {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        }
    }
}

/// The fields of a SceneGraph fill these decisions read or change.
#[derive(Clone, Debug, PartialEq)]
pub struct FillState {
    /// `fill.type` (`IMAGE`, `SOLID`, ...).
    pub kind: String,
    pub visible: bool,
    pub image_hash: Option<String>,
    pub image_scale_mode: Option<String>,
    pub color: Option<FillColor>,
    pub opacity: Option<f64>,
}

fn is_image_fill_with_hash(fill: &FillState) -> bool {
    fill.kind == "IMAGE"
        && fill.visible
        && fill
            .image_hash
            .as_deref()
            .is_some_and(|hash| !hash.is_empty())
}

fn is_empty_image_fill(fill: &FillState) -> bool {
    fill.kind == "IMAGE" && fill.visible && fill.image_hash.as_deref().is_none_or(str::is_empty)
}

fn vectorizable_image_fill(node_type: &str, fills: &[FillState]) -> Option<usize> {
    if node_type == "CANVAS" {
        return None;
    }
    fills.iter().rposition(is_image_fill_with_hash)
}

fn with_image(fill: &FillState, image_hash: &str) -> FillState {
    let mut next = fill.clone();
    next.kind = "IMAGE".to_owned();
    next.image_hash = Some(image_hash.to_owned());
    if next.image_scale_mode.is_none() {
        next.image_scale_mode = Some("FILL".to_owned());
    }
    next
}

fn new_image_fill(image_hash: &str) -> FillState {
    FillState {
        kind: "IMAGE".to_owned(),
        visible: true,
        image_hash: Some(image_hash.to_owned()),
        image_scale_mode: Some("FILL".to_owned()),
        color: Some(FillColor::transparent()),
        opacity: Some(1.0),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FillPlan {
    NotApplied,
    /// `replaceImageFill`: every IMAGE fill showing `previous_hash` now shows the new image.
    ReplaceByHash {
        previous_hash: String,
    },
    /// `applyGeneratedImageToFill`: the fill at `index` now shows the new image.
    ApplyAtIndex {
        index: usize,
    },
    /// `applyGeneratedImageFill`: a new topmost image fill covers the existing paints.
    AppendImage,
}

/// The one selected layer id, or `None` with none or several. `selected_ids` is a set (deduped).
pub fn single_selected_node_id(selected_ids: &[String]) -> Option<&str> {
    match selected_ids {
        [id] if !id.is_empty() => Some(id.as_str()),
        _ => None,
    }
}

/// `replaceImageFill`'s plan: swap every image fill showing `previous_hash`.
pub fn plan_replace_image_fill(fills: &[FillState], previous_hash: &str) -> FillPlan {
    let present = fills
        .iter()
        .any(|fill| fill.kind == "IMAGE" && fill.image_hash.as_deref() == Some(previous_hash));
    if present {
        FillPlan::ReplaceByHash {
            previous_hash: previous_hash.to_owned(),
        }
    } else {
        FillPlan::NotApplied
    }
}

/// `applyGeneratedImageToFill`'s plan: the fill at `fill_index` shows exactly `previous_hash`
/// (`None` for the undefined image hash of an empty image fill).
pub fn plan_generated_image_to_fill(
    fills: &[FillState],
    fill_index: isize,
    previous_hash: Option<&str>,
) -> FillPlan {
    if fill_index < 0 {
        return FillPlan::NotApplied;
    }
    let index = fill_index as usize;
    let Some(target) = fills.get(index) else {
        return FillPlan::NotApplied;
    };
    if target.kind != "IMAGE" || target.image_hash.as_deref() != previous_hash {
        return FillPlan::NotApplied;
    }
    FillPlan::ApplyAtIndex { index }
}

/// `applyGeneratedImageFill`'s plan: replace the shown image, fill a waiting empty image fill, or
/// append a new topmost image fill; `NotApplied` when the layer cannot hold an image fill.
pub fn plan_generated_image_fill(node_type: &str, fills: &[FillState]) -> FillPlan {
    if !can_hold_image_fill(node_type) {
        return FillPlan::NotApplied;
    }
    if let Some(index) = vectorizable_image_fill(node_type, fills) {
        let previous_hash = fills
            .get(index)
            .and_then(|fill| fill.image_hash.clone())
            .unwrap_or_default();
        return FillPlan::ReplaceByHash { previous_hash };
    }
    if let Some(index) = fills.iter().rposition(is_empty_image_fill) {
        // The empty image fill was created without an imageHash property; a fill carrying an
        // empty-string hash does not match `previousHash === undefined` in applyGeneratedImageToFill.
        let has_undefined_hash = fills
            .get(index)
            .is_some_and(|fill| fill.image_hash.is_none());
        if has_undefined_hash {
            return FillPlan::ApplyAtIndex { index };
        }
        return FillPlan::NotApplied;
    }
    FillPlan::AppendImage
}

/// Applies a plan to plain fill state and returns `(applied, resulting fills)`.
pub fn apply_fill_plan(
    fills: &[FillState],
    plan: &FillPlan,
    new_hash: &str,
) -> (bool, Vec<FillState>) {
    match plan {
        FillPlan::NotApplied => (false, fills.to_vec()),
        FillPlan::ReplaceByHash { previous_hash } => {
            let next = fills
                .iter()
                .map(|fill| {
                    if fill.kind == "IMAGE"
                        && fill.image_hash.as_deref() == Some(previous_hash.as_str())
                    {
                        let mut changed = fill.clone();
                        changed.image_hash = Some(new_hash.to_owned());
                        changed
                    } else {
                        fill.clone()
                    }
                })
                .collect();
            (true, next)
        }
        FillPlan::ApplyAtIndex { index } => {
            let mut next = fills.to_vec();
            if let Some(target) = next.get_mut(*index) {
                *target = with_image(target, new_hash);
                (true, next)
            } else {
                (false, fills.to_vec())
            }
        }
        FillPlan::AppendImage => {
            let mut next = fills.to_vec();
            next.push(new_image_fill(new_hash));
            (true, next)
        }
    }
}

/// `replaceImageFill`: swap the hash of every image fill showing `previous_hash`.
pub fn replace_image_fill(
    fills: &[FillState],
    previous_hash: &str,
    new_hash: &str,
) -> (bool, Vec<FillState>) {
    let plan = plan_replace_image_fill(fills, previous_hash);
    apply_fill_plan(fills, &plan, new_hash)
}

/// `applyGeneratedImageToFill`.
pub fn apply_generated_image_to_fill(
    fills: &[FillState],
    fill_index: isize,
    previous_hash: Option<&str>,
    new_hash: &str,
) -> (bool, Vec<FillState>) {
    let plan = plan_generated_image_to_fill(fills, fill_index, previous_hash);
    apply_fill_plan(fills, &plan, new_hash)
}

/// `applyGeneratedImageFill`.
pub fn apply_generated_image_fill(
    node_type: &str,
    fills: &[FillState],
    new_hash: &str,
) -> (bool, Vec<FillState>) {
    let plan = plan_generated_image_fill(node_type, fills);
    apply_fill_plan(fills, &plan, new_hash)
}

/// `placeGeneratedImage`'s file name: the layer name with path separators replaced, plus `.png`.
pub fn generated_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| if ch == '\\' || ch == '/' { '-' } else { ch })
        .collect();
    format!("{cleaned}.png")
}

/// `sameSelection`: set equality of ids.
pub fn same_selection(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|id| b.contains(id))
}
