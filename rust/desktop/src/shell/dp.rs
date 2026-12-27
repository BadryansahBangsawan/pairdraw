//! Design panel parity extensions (lane DP, finishes slice U3): frame presets, constraints,
//! full auto layout (flow, wrap, direction, 3x3 alignment, gap modes, individual padding, grid
//! tracks and placement, min/max size limits, strokes in layout, absolute position), alignment
//! actions, boolean operations, multi-select spacing, polygon/star/arc controls, mask type,
//! selection colors, shared style pickers, stroke alignment/sides/settings, expanded effects,
//! extended typography, text content, applied variable mode rows, and document compression.

use crate::shell::language::{fill as fill_slots, native, tr};
use std::collections::BTreeMap;

use scene_graph::scene::Graph;
use scene_graph::scene::shared_styles::{shared_style_ref_key, shared_style_type_for_kind};
use scene_graph::types::{
    ArcData, BlendMode, Color, ConstraintType, Effect, Field, FillType, GridChildAlign,
    GridPosition, GridTrack, GridTrackSizing, JsString, LayoutAlign, LayoutCounterAlign,
    LayoutDirection, LayoutWrap, MaskType, NodeField, NodePatch, NoiseType, SceneNode,
    SceneNodeCounterAxisAlignContent as WrapAlignContent,
    SceneNodeLayoutPositioning as LayoutPositioning, SceneNodeStrokeAlign as StrokeAlign,
    SceneNodeTextTruncation as TextTruncation, ShadowEffectType, Slot, Stroke, StrokeCap,
    StrokeJoin, TextAlignVertical, TextCase, TextDecoration, TextDirection, Vector,
    decode_node_patch,
};
use slint::{ModelRc, SharedString, VecModel};

use super::panels::{PanelState, blend_label, hex, num, number_text, shared, slint_color, typed};
use crate::{
    App, EffectRowData, GridTrackRowData, Panels, SelectionColorRowData, VarModeAppliedRowData,
};

/// All unique-by-size frame presets from `src/app/editor/frame-presets.ts` (categories flattened
/// in order, preserving exact names and dimensions).
pub(super) struct FramePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub width: f64,
    pub height: f64,
}

pub(super) const FRAME_PRESETS: &[FramePreset] = &[
    // Phone
    FramePreset {
        id: "iphone-17",
        name: "iPhone 17",
        width: 402.0,
        height: 874.0,
    },
    FramePreset {
        id: "iphone-16",
        name: "iPhone 16",
        width: 393.0,
        height: 852.0,
    },
    FramePreset {
        id: "iphone-16-17-pro-max",
        name: "iPhone 16 & 17 Pro Max",
        width: 440.0,
        height: 956.0,
    },
    FramePreset {
        id: "iphone-16-plus",
        name: "iPhone 16 Plus",
        width: 430.0,
        height: 932.0,
    },
    FramePreset {
        id: "iphone-air",
        name: "iPhone Air",
        width: 420.0,
        height: 912.0,
    },
    FramePreset {
        id: "iphone-13-14",
        name: "iPhone 13 & 14",
        width: 390.0,
        height: 844.0,
    },
    FramePreset {
        id: "iphone-14-plus",
        name: "iPhone 14 Plus",
        width: 428.0,
        height: 926.0,
    },
    FramePreset {
        id: "android-compact",
        name: "Android Compact",
        width: 412.0,
        height: 917.0,
    },
    FramePreset {
        id: "android-medium",
        name: "Android Medium",
        width: 700.0,
        height: 840.0,
    },
    // Tablet
    FramePreset {
        id: "ipad-mini-8-3",
        name: "iPad mini 8.3",
        width: 744.0,
        height: 1133.0,
    },
    FramePreset {
        id: "surface-pro-8",
        name: "Surface Pro 8",
        width: 1440.0,
        height: 960.0,
    },
    FramePreset {
        id: "ipad-pro-11",
        name: "iPad Pro 11\"",
        width: 834.0,
        height: 1194.0,
    },
    FramePreset {
        id: "ipad-pro-12-9",
        name: "iPad Pro 12.9\"",
        width: 1024.0,
        height: 1366.0,
    },
    FramePreset {
        id: "android-expanded",
        name: "Android Expanded",
        width: 1280.0,
        height: 800.0,
    },
    // Desktop
    FramePreset {
        id: "macbook-air",
        name: "MacBook Air",
        width: 1280.0,
        height: 832.0,
    },
    FramePreset {
        id: "macbook-pro-14",
        name: "MacBook Pro 14\"",
        width: 1512.0,
        height: 982.0,
    },
    FramePreset {
        id: "macbook-pro-16",
        name: "MacBook Pro 16\"",
        width: 1728.0,
        height: 1117.0,
    },
    FramePreset {
        id: "desktop",
        name: "Desktop",
        width: 1440.0,
        height: 1024.0,
    },
    FramePreset {
        id: "tv",
        name: "TV",
        width: 1280.0,
        height: 720.0,
    },
    // Presentation
    FramePreset {
        id: "slide-16-9",
        name: "Slide 16:9",
        width: 1920.0,
        height: 1080.0,
    },
    FramePreset {
        id: "slide-4-3",
        name: "Slide 4:3",
        width: 1024.0,
        height: 768.0,
    },
    // Watch
    FramePreset {
        id: "apple-watch-series-10-42",
        name: "Apple Watch Series 10 42mm",
        width: 187.0,
        height: 223.0,
    },
    FramePreset {
        id: "apple-watch-series-10-46",
        name: "Apple Watch Series 10 46mm",
        width: 208.0,
        height: 248.0,
    },
    FramePreset {
        id: "apple-watch-41",
        name: "Apple Watch 41mm",
        width: 176.0,
        height: 215.0,
    },
    FramePreset {
        id: "apple-watch-45",
        name: "Apple Watch 45mm",
        width: 198.0,
        height: 242.0,
    },
    FramePreset {
        id: "apple-watch-44",
        name: "Apple Watch 44mm",
        width: 184.0,
        height: 224.0,
    },
    FramePreset {
        id: "apple-watch-40",
        name: "Apple Watch 40mm",
        width: 162.0,
        height: 197.0,
    },
    // Paper
    FramePreset {
        id: "a4",
        name: "A4",
        width: 595.0,
        height: 842.0,
    },
    FramePreset {
        id: "a5",
        name: "A5",
        width: 420.0,
        height: 595.0,
    },
    FramePreset {
        id: "a6",
        name: "A6",
        width: 297.0,
        height: 420.0,
    },
    FramePreset {
        id: "letter",
        name: "Letter",
        width: 612.0,
        height: 792.0,
    },
    FramePreset {
        id: "tabloid",
        name: "Tabloid",
        width: 792.0,
        height: 1224.0,
    },
    // Social media
    FramePreset {
        id: "twitter-post",
        name: "Twitter post",
        width: 1200.0,
        height: 675.0,
    },
    FramePreset {
        id: "twitter-header",
        name: "Twitter header",
        width: 1500.0,
        height: 500.0,
    },
    FramePreset {
        id: "facebook-post",
        name: "Facebook post",
        width: 1200.0,
        height: 630.0,
    },
    FramePreset {
        id: "facebook-cover",
        name: "Facebook cover",
        width: 820.0,
        height: 312.0,
    },
    FramePreset {
        id: "instagram-post",
        name: "Instagram post",
        width: 1080.0,
        height: 1350.0,
    },
    FramePreset {
        id: "instagram-story",
        name: "Instagram story",
        width: 1080.0,
        height: 1920.0,
    },
    FramePreset {
        id: "dribbble-shot",
        name: "Dribbble shot",
        width: 400.0,
        height: 300.0,
    },
    FramePreset {
        id: "dribbble-shot-hd",
        name: "Dribbble shot HD",
        width: 800.0,
        height: 600.0,
    },
    FramePreset {
        id: "linkedin-cover",
        name: "LinkedIn cover",
        width: 1584.0,
        height: 396.0,
    },
    // Figma Community
    FramePreset {
        id: "plugin-icon",
        name: "Plugin icon",
        width: 128.0,
        height: 128.0,
    },
    FramePreset {
        id: "profile-banner",
        name: "Profile banner",
        width: 1680.0,
        height: 240.0,
    },
    // Archive
    FramePreset {
        id: "iphone-13-mini",
        name: "iPhone 13 mini",
        width: 375.0,
        height: 812.0,
    },
    FramePreset {
        id: "iphone-se",
        name: "iPhone SE",
        width: 320.0,
        height: 568.0,
    },
    FramePreset {
        id: "macbook-pro",
        name: "MacBook Pro",
        width: 1440.0,
        height: 900.0,
    },
    FramePreset {
        id: "surface-book",
        name: "Surface Book",
        width: 1500.0,
        height: 1000.0,
    },
    FramePreset {
        id: "android-small",
        name: "Android Small",
        width: 360.0,
        height: 640.0,
    },
    FramePreset {
        id: "android-large",
        name: "Android Large",
        width: 360.0,
        height: 800.0,
    },
    FramePreset {
        id: "google-pixel-2",
        name: "Google Pixel 2",
        width: 411.0,
        height: 731.0,
    },
    FramePreset {
        id: "google-pixel-2-xl",
        name: "Google Pixel 2 XL",
        width: 411.0,
        height: 823.0,
    },
    FramePreset {
        id: "ipad-mini-5",
        name: "iPad mini 5",
        width: 768.0,
        height: 1024.0,
    },
    FramePreset {
        id: "surface-pro-4",
        name: "Surface Pro 4",
        width: 1368.0,
        height: 912.0,
    },
    FramePreset {
        id: "macbook",
        name: "MacBook",
        width: 1152.0,
        height: 700.0,
    },
    FramePreset {
        id: "apple-watch-42",
        name: "Apple Watch 42mm",
        width: 156.0,
        height: 195.0,
    },
    FramePreset {
        id: "apple-watch-38",
        name: "Apple Watch 38mm",
        width: 136.0,
        height: 170.0,
    },
    FramePreset {
        id: "macintosh-128k",
        name: "Macintosh 128k",
        width: 512.0,
        height: 342.0,
    },
];

pub(super) fn find_frame_preset(
    width: f64,
    height: f64,
    name: &str,
) -> Option<&'static FramePreset> {
    let mut first: Option<&'static FramePreset> = None;
    for preset in FRAME_PRESETS {
        if preset.width == width && preset.height == height {
            if preset.name == name {
                return Some(preset);
            }
            if first.is_none() {
                first = Some(preset);
            }
        }
    }
    first
}

pub(super) fn is_layout_container(node: &SceneNode) -> bool {
    matches!(
        node.type_.value().map(|t| t.as_str()),
        Some("FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE")
    )
}

fn kind_of(node: &SceneNode) -> &'static str {
    node.type_.value().map_or("", |t| t.as_str())
}

fn node_id(node: &SceneNode) -> JsString {
    node.id.value().cloned().unwrap_or_default()
}

fn layout_mode(node: &SceneNode) -> &'static str {
    node.layout_mode.value().map_or("NONE", |m| m.as_str())
}

fn is_icon_frame(node: &SceneNode) -> bool {
    node.plugin_data.value().is_some_and(|entries| {
        entries.iter().any(|e| {
            String::from_utf16_lossy(&e.plugin_id.0) == "pairdraw"
                && String::from_utf16_lossy(&e.key.0) == "icon"
                && !e.value.0.is_empty()
        })
    })
}

fn has_auto_layout_parent(graph: &Graph, node: &SceneNode) -> bool {
    let Some(Some(parent_id)) = node.parent_id.value() else {
        return false;
    };
    if parent_id.0.is_empty() {
        return false;
    }
    graph
        .node(parent_id)
        .is_some_and(|p| layout_mode(p) != "NONE")
}

fn has_grid_parent(graph: &Graph, node: &SceneNode) -> bool {
    let Some(Some(parent_id)) = node.parent_id.value() else {
        return false;
    };
    if parent_id.0.is_empty() {
        return false;
    }
    graph
        .node(parent_id)
        .is_some_and(|p| layout_mode(p) == "GRID")
}

/// `isConstraintEligible` (`packages/vue/src/controls/constraints/model.ts`).
pub(super) fn is_constraint_eligible(graph: &Graph, node: &SceneNode) -> bool {
    if kind_of(node) == "GROUP" {
        return false;
    }
    let Some(Some(parent_id)) = node.parent_id.value() else {
        return false;
    };
    if parent_id.0.is_empty() {
        return false;
    }
    let Some(parent) = graph.node(parent_id) else {
        return false;
    };
    if !is_layout_container(parent) {
        return false;
    }
    layout_mode(parent) == "NONE"
        || node.layout_positioning.value() == Some(&LayoutPositioning::Absolute)
}

fn constraint_label(axis_h: bool, c: ConstraintType) -> &'static str {
    match (axis_h, c) {
        (true, ConstraintType::Min) => tr("panels", "constraintLeft", "Left"),
        (false, ConstraintType::Min) => tr("panels", "constraintTop", "Top"),
        (_, ConstraintType::Center) => tr("panels", "constraintCenter", "Center"),
        (true, ConstraintType::Max) => tr("panels", "constraintRight", "Right"),
        (false, ConstraintType::Max) => tr("panels", "constraintBottom", "Bottom"),
        (true, ConstraintType::Stretch) => tr("panels", "constraintLeftAndRight", "Left and right"),
        (false, ConstraintType::Stretch) => {
            tr("panels", "constraintTopAndBottom", "Top and bottom")
        }
        (_, ConstraintType::Scale) => tr("panels", "constraintScale", "Scale"),
    }
}

fn constraint_code(c: ConstraintType) -> i32 {
    match c {
        ConstraintType::Min => 0,
        ConstraintType::Center => 1,
        ConstraintType::Max => 2,
        ConstraintType::Stretch => 3,
        ConstraintType::Scale => 4,
    }
}

/// `toggleConstraintPin` (`constraints/model.ts`).
fn toggle_constraint_pin(
    current: Option<ConstraintType>,
    leading_edge: bool,
    additive: bool,
) -> ConstraintType {
    if !additive {
        return if leading_edge {
            ConstraintType::Min
        } else {
            ConstraintType::Max
        };
    }
    let cur_l = matches!(current, Some(ConstraintType::Min | ConstraintType::Stretch));
    let cur_t = matches!(current, Some(ConstraintType::Max | ConstraintType::Stretch));
    let leading = if leading_edge { !cur_l } else { cur_l };
    let trailing = if !leading_edge { !cur_t } else { cur_t };
    match (leading, trailing) {
        (true, true) => ConstraintType::Stretch,
        (true, false) => ConstraintType::Min,
        (false, true) => ConstraintType::Max,
        (false, false) => ConstraintType::Center,
    }
}

fn align_grid_index(mode: &str, primary: LayoutAlign, counter: LayoutCounterAlign) -> i32 {
    let eff_primary = match primary {
        LayoutAlign::SpaceBetween | LayoutAlign::SpaceAround => LayoutAlign::Min,
        other => other,
    };
    let eff_counter = match counter {
        LayoutCounterAlign::Stretch | LayoutCounterAlign::Baseline => LayoutCounterAlign::Min,
        other => other,
    };
    let (row, col) = if mode == "VERTICAL" {
        let r = match eff_primary {
            LayoutAlign::Center => 1,
            LayoutAlign::Max => 2,
            _ => 0,
        };
        let c = match eff_counter {
            LayoutCounterAlign::Center => 1,
            LayoutCounterAlign::Max => 2,
            _ => 0,
        };
        (r, c)
    } else {
        let c = match eff_primary {
            LayoutAlign::Center => 1,
            LayoutAlign::Max => 2,
            _ => 0,
        };
        let r = match eff_counter {
            LayoutCounterAlign::Center => 1,
            LayoutCounterAlign::Max => 2,
            _ => 0,
        };
        (r, c)
    };
    row * 3 + col
}

fn align_grid_cell(mode: &str, cell: usize) -> (LayoutAlign, LayoutCounterAlign) {
    let r = cell / 3;
    let c = cell % 3;
    let from_idx = |i: usize| match i {
        1 => (LayoutAlign::Center, LayoutCounterAlign::Center),
        2 => (LayoutAlign::Max, LayoutCounterAlign::Max),
        _ => (LayoutAlign::Min, LayoutCounterAlign::Min),
    };
    if mode == "VERTICAL" {
        (from_idx(r).0, from_idx(c).1)
    } else {
        (from_idx(c).0, from_idx(r).1)
    }
}

fn mask_type_label(m: MaskType) -> &'static str {
    match m {
        MaskType::Alpha => tr("panels", "maskTypeAlpha", "Alpha"),
        MaskType::Vector => tr("panels", "maskTypeVector", "Vector"),
        MaskType::Luminance => tr("panels", "maskTypeLuminance", "Luminance"),
    }
}

fn stroke_align_label(a: StrokeAlign) -> &'static str {
    match a {
        StrokeAlign::Inside => tr("panels", "strokeAlignInside", "Inside"),
        StrokeAlign::Center => tr("panels", "strokeAlignCenter", "Center"),
        StrokeAlign::Outside => tr("panels", "strokeAlignOutside", "Outside"),
    }
}

fn stroke_cap_label(c: StrokeCap) -> &'static str {
    match c {
        StrokeCap::Round => tr("panels", "strokeCapRound", "Round cap"),
        StrokeCap::Square => tr("panels", "strokeCapSquare", "Square cap"),
        StrokeCap::ArrowLines => tr("panels", "strokeCapArrowLines", "Line arrow"),
        StrokeCap::ArrowEquilateral => tr("panels", "strokeCapArrowEquilateral", "Triangle arrow"),
        _ => tr("panels", "strokeCapButt", "Butt cap"),
    }
}

fn stroke_join_label(j: StrokeJoin) -> &'static str {
    match j {
        StrokeJoin::Bevel => tr("panels", "strokeJoinBevel", "Bevel join"),
        StrokeJoin::Round => tr("panels", "strokeJoinRound", "Round join"),
        StrokeJoin::Miter => tr("panels", "strokeJoinMiter", "Miter join"),
    }
}

fn text_direction_label(d: TextDirection) -> &'static str {
    match d {
        TextDirection::Auto => tr("panels", "variableModeAutoMixed", "Auto"),
        TextDirection::Ltr => "LTR",
        TextDirection::Rtl => "RTL",
    }
}

fn text_case_label(c: TextCase) -> &'static str {
    match c {
        TextCase::Original => tr("panels", "textCaseOriginal", "Original"),
        TextCase::Upper => tr("panels", "textCaseUpper", "Uppercase"),
        TextCase::Lower => tr("panels", "textCaseLower", "Lowercase"),
        TextCase::Title => tr("panels", "textCaseTitle", "Title case"),
    }
}

fn text_trunc_label(t: TextTruncation) -> &'static str {
    match t {
        TextTruncation::Disabled => tr("panels", "truncationDisabled", "Disabled"),
        TextTruncation::Ending => tr("panels", "truncationEnding", "Ending ellipsis"),
    }
}

fn grid_child_align_label(a: GridChildAlign) -> &'static str {
    match a {
        GridChildAlign::Auto => tr("panels", "variableModeAutoMixed", "Auto"),
        GridChildAlign::Min => tr("panels", "alignStart", "Start"),
        GridChildAlign::Center => tr("panels", "alignCenter", "Center"),
        GridChildAlign::Max => tr("panels", "alignEnd", "End"),
    }
}

fn layout_dir_label(d: LayoutDirection) -> &'static str {
    match d {
        LayoutDirection::Auto => tr("panels", "variableModeAutoMixed", "Auto"),
        LayoutDirection::Ltr => "LTR",
        LayoutDirection::Rtl => "RTL",
    }
}

fn compression_label(c: &str) -> &'static str {
    match c {
        "smaller" => tr("panels", "compressionSmaller", "Smaller"),
        "smallest" => tr("panels", "compressionSmallest", "Smallest"),
        _ => tr("panels", "compressionFast", "Fast"),
    }
}

fn style_id_of(node: &SceneNode, kind: &str) -> Option<String> {
    let opt = match kind {
        "fill" => node.fill_style_id.value(),
        "stroke" => node.stroke_style_id.value(),
        "text" => node.text_style_id.value(),
        "effect" => node.effect_style_id.value(),
        "grid" => node.grid_style_id.value(),
        _ => None,
    }?;
    opt.as_ref().map(|s| s.spelled()).filter(|s| !s.is_empty())
}

/// The options of a shared style picker and the chosen one (`useSharedStylePicker`).
pub(super) fn style_options(app: &App, kind: &str) -> (Vec<(String, String)>, String) {
    let graph = app.document.graph();
    let bound: Vec<Option<String>> = app
        .editor
        .state
        .selected_ids
        .iter()
        .filter_map(|id| graph.node(id))
        .map(|node| style_id_of(node, kind))
        .collect();
    let mixed = bound.windows(2).any(|pair| pair[0] != pair[1]);
    let mut options = vec![(
        "__none__".to_owned(),
        tr("panels", "behaviourStateUnset", "None").to_owned(),
    )];
    if mixed {
        options.insert(
            0,
            (
                "__mixed__".to_owned(),
                tr("panels", "mixed", "Mixed").to_owned(),
            ),
        );
    }
    for (id, name, _) in shared_styles_sorted(graph, kind) {
        options.push((id, name));
    }
    let chosen = if mixed {
        "__mixed__".to_owned()
    } else {
        bound
            .into_iter()
            .next()
            .flatten()
            .unwrap_or_else(|| "__none__".to_owned())
    };
    if !options.iter().any(|(id, _)| *id == chosen) {
        options.push((
            chosen.clone(),
            fill_slots(
                tr("panels", "missingStyle", "Missing style ({id})"),
                &[("id", &chosen)],
            ),
        ));
    }
    (options, chosen)
}

fn style_display_name(graph: &Graph, nodes: &[&SceneNode], kind: &str) -> (bool, bool, String) {
    let styles = shared_styles_sorted(graph, kind);
    let ids: Vec<Option<String>> = nodes.iter().map(|n| style_id_of(n, kind)).collect();
    let first_id = ids.first().and_then(|o| o.clone());
    let has_style = first_id.is_some() && ids.iter().all(|o| *o == first_id);
    let visible = !styles.is_empty() || has_style;
    let label = if let Some(id) = first_id {
        if has_style {
            styles
                .iter()
                .find(|(sid, _, _)| *sid == id)
                .map(|(_, name, _)| name.clone())
                .unwrap_or_else(|| {
                    fill_slots(
                        tr("panels", "missingStyle", "Missing style ({id})"),
                        &[("id", &id)],
                    )
                })
        } else {
            tr("panels", "mixed", "Mixed").to_owned()
        }
    } else {
        tr("panels", "behaviourStateUnset", "None").to_owned()
    };
    (visible, has_style, label)
}

pub(super) fn is_bound(node: &SceneNode, path: &str) -> bool {
    node.bound_variables
        .value()
        .is_some_and(|r| r.0.iter().any(|(k, _)| k.spelled() == path))
}

/// `selectionColors` (`packages/core/src/editor/selection/colors.ts`).
#[derive(Clone)]
pub(super) struct SelColor {
    pub color: Color,
    pub opacity: f64,
    pub key: i64,
}

impl SelColor {
    pub(super) fn new(color: Color, opacity: f64) -> Self {
        SelColor {
            key: sel_color_key(&color, opacity),
            color,
            opacity,
        }
    }
}

fn sel_color_key(color: &Color, opacity: f64) -> i64 {
    let ch = |v: f64| (v * 255.0).round() as i64;
    ((ch(color.r) << 16) | (ch(color.g) << 8) | ch(color.b)) * 101
        + (opacity * 100.0).round() as i64
}

fn each_sel_node(graph: &Graph, ids: &[JsString], visit: &mut impl FnMut(&SceneNode)) {
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<JsString> = ids.iter().rev().cloned().collect();
    while let Some(id) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(node) = graph.node(&id) else {
            continue;
        };
        visit(node);
        if let Some(children) = node.child_ids.value() {
            for cid in children.iter().rev() {
                stack.push(cid.clone());
            }
        }
    }
}

pub(super) fn compute_selection_colors(graph: &Graph, ids: &[JsString]) -> (bool, Vec<SelColor>) {
    let nodes: Vec<&SceneNode> = ids.iter().filter_map(|id| graph.node(id)).collect();
    let has_children = nodes
        .iter()
        .any(|n| n.child_ids.value().is_some_and(|c| !c.is_empty()));
    let shown_candidate = if has_children {
        true
    } else if nodes.len() < 2 {
        false
    } else {
        let sig = |paints: &[scene_graph::types::Fill]| -> String {
            paints
                .iter()
                .map(|p| {
                    if p.type_.as_str() == "SOLID" {
                        sel_color_key(&p.color, p.opacity * p.color.a).to_string()
                    } else {
                        p.type_.as_str().to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("|")
        };
        let fill_sigs: std::collections::HashSet<String> = nodes
            .iter()
            .map(|n| sig(n.fills.value().map_or(&[], Vec::as_slice)))
            .collect();
        let stroke_sigs: std::collections::HashSet<String> = nodes
            .iter()
            .filter(|n| n.strokes.value().is_some_and(|s| !s.is_empty()))
            .map(|n| {
                n.strokes
                    .value()
                    .map_or(&[] as &[scene_graph::types::Stroke], Vec::as_slice)
                    .iter()
                    .map(|p| {
                        if p.type_.as_str() == "SOLID" {
                            sel_color_key(&p.color, p.opacity * p.color.a).to_string()
                        } else {
                            p.type_.as_str().to_owned()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect();
        fill_sigs.len() > 1 || stroke_sigs.len() > 1
    };
    if !shown_candidate {
        return (false, Vec::new());
    }
    let mut map: BTreeMap<i64, (Color, f64, usize)> = BTreeMap::new();
    each_sel_node(graph, ids, &mut |node| {
        if let Some(fills) = node.fills.value() {
            for (i, p) in fills.iter().enumerate() {
                if p.type_.as_str() == "SOLID"
                    && p.visible
                    && !is_bound(node, &format!("fills/{i}/color"))
                {
                    let opacity = p.opacity * p.color.a;
                    let key = sel_color_key(&p.color, opacity);
                    let entry = map.entry(key).or_insert_with(|| {
                        (
                            Color {
                                r: p.color.r,
                                g: p.color.g,
                                b: p.color.b,
                                a: 1.0,
                            },
                            opacity,
                            0,
                        )
                    });
                    entry.2 += 1;
                }
            }
        }
        if let Some(strokes) = node.strokes.value() {
            for (i, p) in strokes.iter().enumerate() {
                if p.type_.as_str() == "SOLID"
                    && p.visible
                    && !is_bound(node, &format!("strokes/{i}/color"))
                {
                    let opacity = p.opacity * p.color.a;
                    let key = sel_color_key(&p.color, opacity);
                    let entry = map.entry(key).or_insert_with(|| {
                        (
                            Color {
                                r: p.color.r,
                                g: p.color.g,
                                b: p.color.b,
                                a: 1.0,
                            },
                            opacity,
                            0,
                        )
                    });
                    entry.2 += 1;
                }
            }
        }
    });
    let mut list: Vec<(i64, Color, f64, usize)> = map
        .into_iter()
        .map(|(k, (c, o, cnt))| (k, c, o, cnt))
        .collect();
    list.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.0.cmp(&b.0)));
    let colors: Vec<SelColor> = list
        .into_iter()
        .map(|(key, color, opacity, _)| SelColor {
            color,
            opacity,
            key,
        })
        .collect();
    (!colors.is_empty(), colors)
}

fn applied_var_mode_rows(graph: &Graph, node: &SceneNode) -> Vec<VarModeAppliedRowData> {
    let Some(modes) = node.variable_modes.value() else {
        return Vec::new();
    };
    let collections = graph.vars().collections();
    modes
        .0
        .iter()
        .filter_map(|(cid, mid)| {
            let col = collections.get(cid)?;
            if col.is_deleted() {
                return None;
            }
            let mode_name = col
                .modes
                .iter()
                .find(|m| m.mode_id == *mid)
                .map(|m| m.name.spelled())
                .unwrap_or_else(|| tr("panels", "variableModeAutoMixed", "Auto").to_owned());
            Some(VarModeAppliedRowData {
                col_id: cid.spelled().into(),
                col_name: col.name.spelled().into(),
                mode_name: mode_name.into(),
            })
        })
        .collect()
}

fn track_row(axis: &str, index: usize, track: &GridTrack) -> GridTrackRowData {
    let (sizing_code, suffix) = match track.sizing {
        GridTrackSizing::Fr => (0, "fr"),
        GridTrackSizing::Fixed => (1, "px"),
        GridTrackSizing::Auto => (2, ""),
    };
    let sizing_label = match track.sizing {
        GridTrackSizing::Fr => tr("panels", "sizingFillFr", "Fill (fr)"),
        GridTrackSizing::Fixed => tr("panels", "sizingFixedPx", "Fixed (px)"),
        GridTrackSizing::Auto => tr("panels", "variableModeAutoMixed", "Auto"),
    };
    GridTrackRowData {
        axis: axis.into(),
        index: index as i32,
        prefix: format!("{}{}", if axis == "col" { "C" } else { "R" }, index + 1).into(),
        value: number_text(track.value).into(),
        suffix: suffix.into(),
        sizing: sizing_code,
        sizing_label: sizing_label.into(),
    }
}

/// Fills all lane-DP properties on `Panels`.
pub(super) fn fill_dp(panels: &Panels<'_>, app: &App, state: &mut PanelState) {
    let graph = app.document.graph();
    let ids = &app.editor.state.selected_ids;
    let nodes: Vec<&SceneNode> = ids.iter().filter_map(|id| graph.node(id)).collect();

    // Empty state: document compression + page variable mode rows.
    if nodes.is_empty() {
        let entries = graph
            .node(graph.root_id())
            .and_then(|r| r.plugin_data.value())
            .map(Vec::as_slice);
        let comp = match scene_graph::scene::plugin_data::read_plugin_data(
            entries,
            &scene_graph::scene::plugin_data::fields::FIG_COMPRESSION,
        ) {
            Some(js_value::JsValue::String(s)) => String::from_utf16_lossy(&s),
            _ => "fast".to_owned(),
        };
        panels.set_doc_compression(compression_label(&comp).into());
        let page_modes = graph
            .node(&app.editor.state.current_page_id)
            .map(|p| applied_var_mode_rows(graph, p))
            .unwrap_or_default();
        super::panels::sync_rows(panels.get_applied_var_modes(), page_modes, |m| {
            panels.set_applied_var_modes(m)
        });
        panels.set_show_frame_preset(false);
        panels.set_show_constraints(false);
        panels.set_show_mask(false);
        panels.set_show_selection_colors(false);
        state.selection_colors.clear();
        return;
    }

    let single = (nodes.len() == 1).then(|| nodes[0]);
    let first = nodes[0];

    // Frame preset select (`FramePresetSelect.vue`).
    let show_preset = single.is_some_and(|n| kind_of(n) == "FRAME" && !is_icon_frame(n));
    panels.set_show_frame_preset(show_preset);
    if show_preset {
        let preset_name = find_frame_preset(
            num(&first.width),
            num(&first.height),
            &first
                .name
                .value()
                .map(JsString::spelled)
                .unwrap_or_default(),
        )
        .map_or(tr("panels", "framePresetCustom", "Custom"), |p| p.name);
        panels.set_frame_preset(preset_name.into());
    }

    // Header: boolean operations button on multi-selection.
    panels.set_show_bool_ops(nodes.len() >= 2);
    // Position header: `Ignore auto layout` button when single child of auto-layout frame.
    let in_al = single.is_some_and(|n| has_auto_layout_parent(graph, n));
    panels.set_in_auto_layout(in_al);
    panels.set_ignores_auto_layout(
        in_al && first.layout_positioning.value() == Some(&LayoutPositioning::Absolute),
    );
    // More alignment actions (`...` button).
    panels.set_can_tidy(app.editor.can_arrange_nodes(graph, ids));

    // Constraints (`ConstraintsSection.vue`).
    let show_constraints = nodes.iter().all(|n| is_constraint_eligible(graph, n));
    panels.set_show_constraints(show_constraints);
    if show_constraints {
        let hs: Vec<ConstraintType> = nodes
            .iter()
            .map(|n| {
                n.horizontal_constraint
                    .value()
                    .copied()
                    .unwrap_or(ConstraintType::Min)
            })
            .collect();
        let vs: Vec<ConstraintType> = nodes
            .iter()
            .map(|n| {
                n.vertical_constraint
                    .value()
                    .copied()
                    .unwrap_or(ConstraintType::Min)
            })
            .collect();
        let h_same = hs.iter().all(|c| *c == hs[0]);
        let v_same = vs.iter().all(|c| *c == vs[0]);
        panels.set_constraint_h(if h_same { constraint_code(hs[0]) } else { -1 });
        panels.set_constraint_v(if v_same { constraint_code(vs[0]) } else { -1 });
        panels.set_constraint_h_label(
            if h_same {
                constraint_label(true, hs[0])
            } else {
                tr("panels", "mixed", "Mixed")
            }
            .into(),
        );
        panels.set_constraint_v_label(
            if v_same {
                constraint_label(false, vs[0])
            } else {
                tr("panels", "mixed", "Mixed")
            }
            .into(),
        );
    }

    // Layout: Flow / Wrap / Direction / 3x3 Align / Gap / Padding / Grid / Clip / Strokes-in-layout.
    let is_container = single.is_some_and(is_layout_container);
    let mode = layout_mode(first);
    let is_flex = is_container && matches!(mode, "HORIZONTAL" | "VERTICAL");
    let is_grid = is_container && mode == "GRID";
    panels.set_show_flow(is_container);
    panels.set_show_clip(is_container);
    panels.set_is_flex_layout(is_flex);
    panels.set_is_grid_layout(is_grid);
    panels.set_layout_flow(match mode {
        "VERTICAL" => 1,
        "HORIZONTAL" => 2,
        "GRID" => 3,
        _ => 0,
    });
    panels.set_clip(first.clips_content.value() == Some(&true));
    if is_container {
        panels.set_strokes_in_layout(first.strokes_included_in_layout.value() == Some(&true));
    }
    if is_flex {
        let wrapped = first.layout_wrap.value() == Some(&LayoutWrap::Wrap);
        panels.set_layout_wrap(wrapped);
        let dir = first
            .layout_direction
            .value()
            .copied()
            .unwrap_or(LayoutDirection::Auto);
        panels.set_layout_dir_label(layout_dir_label(dir).into());
        let primary = first
            .primary_axis_align
            .value()
            .copied()
            .unwrap_or(LayoutAlign::Min);
        let counter = first
            .counter_axis_align
            .value()
            .copied()
            .unwrap_or(LayoutCounterAlign::Min);
        panels.set_layout_align_cell(align_grid_index(mode, primary, counter));
        let gap_mode = match primary {
            LayoutAlign::SpaceBetween if !wrapped => 1,
            LayoutAlign::SpaceAround => 2,
            _ => 0,
        };
        panels.set_gap_mode(gap_mode);
        panels.set_cross_gap(
            number_text(core_editor::panel::panel_number(num(
                &first.counter_axis_spacing
            )))
            .into(),
        );
        panels.set_first_on_top(first.item_reverse_z_index.value() == Some(&true));
        let walign = first
            .counter_axis_align_content
            .value()
            .copied()
            .unwrap_or(WrapAlignContent::Auto);
        panels.set_wrap_align_label(
            if walign == WrapAlignContent::SpaceBetween {
                tr("panels", "wrapAlignSpaceBetween", "Space between")
            } else {
                tr("panels", "wrapAlignAuto", "Auto")
            }
            .into(),
        );
    } else {
        panels.set_layout_wrap(false);
    }
    if is_flex || is_grid {
        let symmetric = num(&first.padding_left) == num(&first.padding_right)
            && num(&first.padding_top) == num(&first.padding_bottom);
        let show_ind = state.individual_padding || !symmetric;
        panels.set_individual_padding(show_ind);
        panels.set_pad_t(
            number_text(core_editor::panel::panel_number(num(&first.padding_top))).into(),
        );
        panels.set_pad_r(
            number_text(core_editor::panel::panel_number(num(&first.padding_right))).into(),
        );
        panels.set_pad_b(
            number_text(core_editor::panel::panel_number(num(&first.padding_bottom))).into(),
        );
        panels.set_pad_l(
            number_text(core_editor::panel::panel_number(num(&first.padding_left))).into(),
        );
    }
    if is_grid {
        let cols: Vec<GridTrackRowData> = first
            .grid_template_columns
            .value()
            .map(|list| {
                list.iter()
                    .enumerate()
                    .map(|(i, t)| track_row("col", i, t))
                    .collect()
            })
            .unwrap_or_default();
        let rows: Vec<GridTrackRowData> = first
            .grid_template_rows
            .value()
            .map(|list| {
                list.iter()
                    .enumerate()
                    .map(|(i, t)| track_row("row", i, t))
                    .collect()
            })
            .unwrap_or_default();
        panels.set_grid_cols(ModelRc::new(VecModel::from(cols)));
        super::panels::sync_rows(panels.get_grid_rows(), rows, |m| panels.set_grid_rows(m));
        panels.set_grid_col_gap(
            number_text(core_editor::panel::panel_number(
                num(&first.grid_column_gap),
            ))
            .into(),
        );
        panels.set_grid_row_gap(
            number_text(core_editor::panel::panel_number(num(&first.grid_row_gap))).into(),
        );
    }
    let is_grid_child = single.is_some_and(|n| has_grid_parent(graph, n));
    panels.set_is_grid_child(is_grid_child);
    if is_grid_child {
        let gp = first.grid_position.value().and_then(|o| o.as_ref());
        panels.set_grid_col_start(number_text(gp.map_or(0.0, |p| p.column)).into());
        panels.set_grid_row_start(number_text(gp.map_or(0.0, |p| p.row)).into());
        panels.set_grid_col_span(number_text(gp.map_or(1.0, |p| p.column_span)).into());
        panels.set_grid_row_span(number_text(gp.map_or(1.0, |p| p.row_span)).into());
        panels.set_grid_child_align_h(
            grid_child_align_label(
                first
                    .grid_child_horizontal_align
                    .value()
                    .copied()
                    .unwrap_or(GridChildAlign::Auto),
            )
            .into(),
        );
        panels.set_grid_child_align_v(
            grid_child_align_label(
                first
                    .grid_child_vertical_align
                    .value()
                    .copied()
                    .unwrap_or(GridChildAlign::Auto),
            )
            .into(),
        );
    }

    // Size limits (Min W, Max W, Min H, Max H).
    if let Some(node) = single {
        let min_w = node.min_width.value().and_then(|o| *o);
        let max_w = node.max_width.value().and_then(|o| *o);
        let min_h = node.min_height.value().and_then(|o| *o);
        let max_h = node.max_height.value().and_then(|o| *o);
        panels.set_has_min_w(min_w.is_some());
        panels.set_has_max_w(max_w.is_some());
        panels.set_has_min_h(min_h.is_some());
        panels.set_has_max_h(max_h.is_some());
        panels.set_min_w(min_w.map_or(SharedString::new(), |v| number_text(v).into()));
        panels.set_max_w(max_w.map_or(SharedString::new(), |v| number_text(v).into()));
        panels.set_min_h(min_h.map_or(SharedString::new(), |v| number_text(v).into()));
        panels.set_max_h(max_h.map_or(SharedString::new(), |v| number_text(v).into()));
        panels.set_has_missing_limit(
            min_w.is_none() || max_w.is_none() || min_h.is_none() || max_h.is_none(),
        );
    } else {
        panels.set_has_min_w(false);
        panels.set_has_max_w(false);
        panels.set_has_min_h(false);
        panels.set_has_max_h(false);
        panels.set_has_missing_limit(false);
    }

    // Multi-selection layout (`SelectionLayoutSection.vue`).
    if nodes.len() > 1 {
        let all_containers = nodes.iter().all(|n| is_layout_container(n));
        panels.set_sel_show_flow(all_containers);
        panels.set_sel_show_clip(all_containers);
        if all_containers {
            let modes: Vec<&str> = nodes.iter().map(|n| layout_mode(n)).collect();
            let same_mode = modes.iter().all(|m| *m == modes[0]);
            panels.set_layout_flow(if same_mode {
                match modes[0] {
                    "VERTICAL" => 1,
                    "HORIZONTAL" => 2,
                    "GRID" => 3,
                    _ => 0,
                }
            } else {
                -1
            });
            let clips: Vec<bool> = nodes
                .iter()
                .map(|n| n.clips_content.value() == Some(&true))
                .collect();
            let all_true = clips.iter().all(|c| *c);
            let all_false = clips.iter().all(|c| !*c);
            panels.set_sel_clip_state(if all_true {
                1
            } else if all_false {
                0
            } else {
                2
            });
        }
        let spacing_json = app.editor.selection_spacing_text(graph, ids);
        if let Ok(serde_json::Value::Object(map)) =
            serde_json::from_str::<serde_json::Value>(&spacing_json)
        {
            let axis = map.get("axis").and_then(|v| v.as_str()).unwrap_or("");
            let gaps: Vec<f64> = map
                .get("gaps")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                .unwrap_or_default();
            if !axis.is_empty() && !gaps.is_empty() {
                panels.set_sel_show_spacing(true);
                panels.set_sel_spacing_h(axis == "horizontal");
                let text = if gaps.iter().all(|g| (*g - gaps[0]).abs() < 0.01) {
                    number_text(core_editor::panel::panel_number(gaps[0]))
                } else {
                    "Mixed".to_owned()
                };
                panels.set_sel_spacing(text.into());
            } else {
                panels.set_sel_show_spacing(false);
            }
        } else {
            panels.set_sel_show_spacing(false);
        }
    } else {
        panels.set_sel_show_flow(false);
        panels.set_sel_show_clip(false);
        panels.set_sel_show_spacing(false);
    }

    // Polygon / Star (`pointCount`, `starInnerRadius`) and Ellipse (`ArcControls`).
    let all_poly_or_star = nodes
        .iter()
        .all(|n| matches!(kind_of(n), "POLYGON" | "STAR"));
    let all_star = nodes.iter().all(|n| kind_of(n) == "STAR");
    panels.set_show_point_count(all_poly_or_star);
    panels.set_show_star_ratio(all_star);
    if all_poly_or_star {
        panels
            .set_point_count(shared(nodes.iter().map(|n| number_text(num(&n.point_count)))).into());
    }
    if all_star {
        panels.set_star_ratio(
            shared(
                nodes
                    .iter()
                    .map(|n| number_text((num(&n.star_inner_radius) * 1000.0).round() / 10.0)),
            )
            .into(),
        );
    }
    let all_ellipse = nodes.iter().all(|n| kind_of(n) == "ELLIPSE");
    panels.set_show_arc(all_ellipse);
    if all_ellipse {
        let arc_vals = |f: fn(&ArcData) -> f64| -> SharedString {
            shared(nodes.iter().map(|n| {
                let def = ArcData {
                    starting_angle: 0.0,
                    ending_angle: std::f64::consts::TAU,
                    inner_radius: 0.0,
                };
                let a = n.arc_data.value().and_then(|o| o.as_ref()).unwrap_or(&def);
                number_text((f(a) * 10.0).round() / 10.0)
            }))
            .into()
        };
        panels.set_arc_start(arc_vals(|a| a.starting_angle.to_degrees()));
        panels.set_arc_sweep(arc_vals(|a| {
            (a.ending_angle - a.starting_angle) / std::f64::consts::TAU * 100.0
        }));
        panels.set_arc_ratio(arc_vals(|a| a.inner_radius * 100.0));
    }

    // Applied variable mode rows.
    let applied = single
        .map(|n| applied_var_mode_rows(graph, n))
        .unwrap_or_default();
    super::panels::sync_rows(panels.get_applied_var_modes(), applied, |m| {
        panels.set_applied_var_modes(m)
    });

    // Mask section (`MaskSection.vue`).
    let show_mask = nodes.iter().all(|n| n.is_mask.value() == Some(&true));
    panels.set_show_mask(show_mask);
    if show_mask {
        let masks: Vec<MaskType> = nodes
            .iter()
            .map(|n| n.mask_type.value().copied().unwrap_or(MaskType::Alpha))
            .collect();
        let same = masks.iter().all(|m| *m == masks[0]);
        panels.set_mask_type_label(
            if same {
                mask_type_label(masks[0])
            } else {
                tr("panels", "mixed", "Mixed")
            }
            .into(),
        );
    }

    // Stroke extras (`StrokeSection.vue`).
    let first_stroke = first.strokes.value().and_then(|s| s.first());
    if let Some(st) = first_stroke {
        let aligns: Vec<StrokeAlign> = nodes
            .iter()
            .filter_map(|n| n.strokes.value().and_then(|s| s.first()).map(|s| s.align))
            .collect();
        let same_align = !aligns.is_empty() && aligns.iter().all(|a| *a == aligns[0]);
        panels.set_stroke_align_label(
            if same_align {
                stroke_align_label(aligns[0])
            } else {
                tr("panels", "mixed", "Mixed")
            }
            .into(),
        );
        let sides_offered = nodes
            .iter()
            .all(|n| matches!(kind_of(n), "RECTANGLE" | "FRAME" | "COMPONENT" | "INSTANCE"));
        panels.set_stroke_sides_offered(sides_offered);
        let indep = sides_offered
            && (state.stroke_sides_open || first.independent_stroke_weights.value() == Some(&true));
        panels.set_stroke_sides_open(indep);
        panels.set_stroke_top(number_text(num(&first.border_top_weight)).into());
        panels.set_stroke_right(number_text(num(&first.border_right_weight)).into());
        panels.set_stroke_bottom(number_text(num(&first.border_bottom_weight)).into());
        panels.set_stroke_left(number_text(num(&first.border_left_weight)).into());
        let dash = st.dash_pattern.value().map_or(&[][..], Vec::as_slice);
        panels.set_stroke_dashed(!dash.is_empty());
        panels.set_stroke_dash(number_text(dash.first().copied().unwrap_or(0.0)).into());
        panels.set_stroke_gap(
            number_text(
                dash.get(1)
                    .copied()
                    .unwrap_or(dash.first().copied().unwrap_or(0.0)),
            )
            .into(),
        );
        let cap = first.stroke_cap.value().copied().unwrap_or(StrokeCap::None);
        let join = first
            .stroke_join
            .value()
            .copied()
            .unwrap_or(StrokeJoin::Miter);
        panels.set_stroke_cap_label(stroke_cap_label(cap).into());
        panels.set_stroke_join_label(stroke_join_label(join).into());
        panels.set_stroke_miter_limit(
            number_text(first.stroke_miter_limit.value().copied().unwrap_or(4.0)).into(),
        );
    }

    // Extended Typography (`TypographySection.vue`).
    let texts: Vec<&SceneNode> = (nodes.iter())
        .filter_map(|n| super::panels::typography_text(graph, n))
        .collect();
    if !texts.is_empty() {
        let t = texts[0];
        let dir = t
            .text_direction
            .value()
            .copied()
            .unwrap_or(TextDirection::Auto);
        panels.set_text_dir_label(text_direction_label(dir).into());
        let valign = t
            .text_align_vertical
            .value()
            .copied()
            .unwrap_or(TextAlignVertical::Top);
        panels.set_text_valign(match valign {
            TextAlignVertical::Center => 1,
            TextAlignVertical::Bottom => 2,
            TextAlignVertical::Top => 0,
        });
        panels.set_text_bold(num(&t.font_weight) >= 600.0);
        panels.set_text_italic(t.italic.value() == Some(&true));
        let dec = t
            .text_decoration
            .value()
            .copied()
            .unwrap_or(TextDecoration::None);
        panels.set_text_underline(dec == TextDecoration::Underline);
        panels.set_text_strikethrough(dec == TextDecoration::Strikethrough);
        let tcase = t.text_case.value().copied().unwrap_or(TextCase::Original);
        panels.set_text_case_label(text_case_label(tcase).into());
        let trunc = t
            .text_truncation
            .value()
            .copied()
            .unwrap_or(TextTruncation::Disabled);
        panels.set_text_trunc_label(text_trunc_label(trunc).into());
        panels.set_text_trunc_ending(trunc == TextTruncation::Ending);
        panels.set_text_max_lines(
            number_text(t.max_lines.value().and_then(|o| *o).unwrap_or(1.0)).into(),
        );
        panels.set_text_hanging_list(t.hanging_list.value() == Some(&true));
        panels.set_text_list_spacing(number_text(num(&t.list_spacing)).into());
        panels.set_text_paragraph_spacing(number_text(num(&t.paragraph_spacing)).into());
        panels.set_text_paragraph_indent(number_text(num(&t.paragraph_indent)).into());
    }

    // Shared styles visibility/labels for fill, stroke, effect, text, grid.
    let (fv, fh, fl) = style_display_name(graph, &nodes, "fill");
    panels.set_fill_style_visible(fv);
    panels.set_fill_style_has(fh);
    panels.set_fill_style_label(fl.into());
    panels.set_fill_style_can_create(app.editor.can_create_style(graph, "fill"));

    let (sv, sh, sl) = style_display_name(graph, &nodes, "stroke");
    panels.set_stroke_style_visible(sv);
    panels.set_stroke_style_has(sh);
    panels.set_stroke_style_label(sl.into());
    panels.set_stroke_style_can_create(app.editor.can_create_style(graph, "stroke"));

    let (ev, eh, el) = style_display_name(graph, &nodes, "effect");
    panels.set_effect_style_visible(ev);
    panels.set_effect_style_has(eh);
    panels.set_effect_style_label(el.into());
    panels.set_effect_style_can_create(app.editor.can_create_style(graph, "effect"));

    let (tv, th, tl) = style_display_name(graph, &nodes, "text");
    panels.set_text_style_visible(tv);
    panels.set_text_style_label(tl.into());
    panels.set_text_style_can_edit(th);
    panels.set_text_style_can_create(app.editor.can_create_style(graph, "text"));

    let (gv, gh, gl) = style_display_name(graph, &nodes, "grid");
    panels.set_grid_style_visible(gv);
    panels.set_grid_style_label(gl.into());
    panels.set_grid_style_can_edit(gh);
    panels.set_grid_style_can_create(app.editor.can_create_style(graph, "grid"));
    panels.set_grid_style_single(nodes.len() == 1);

    // Selection colors (`SelectionColorsSection.vue`).
    // While a row's picker is open the list keeps its order, so the row under it stays put.
    let (sc_show, sc_list) = if state.selection_frozen {
        (true, state.selection_colors.clone())
    } else {
        compute_selection_colors(graph, ids)
    };
    panels.set_show_selection_colors(sc_show);
    if sc_show {
        let rows: Vec<SelectionColorRowData> = sc_list
            .iter()
            .enumerate()
            .map(|(i, c)| SelectionColorRowData {
                index: i as i32,
                swatch: slint_color(&c.color, 1.0),
                hex: hex(&c.color).into(),
                opacity: number_text((c.opacity * 100.0).round()).into(),
            })
            .collect();
        state.selection_colors = sc_list;
        super::panels::sync_rows(panels.get_selection_colors(), rows, |m| {
            panels.set_selection_colors(m)
        });
    } else {
        state.selection_colors.clear();
    }
    // Numeric variable binding active indicators.
    if let Some(node) = single {
        panels.set_bound_opacity(is_bound(node, "opacity"));
        panels.set_bound_width(is_bound(node, "width"));
        panels.set_bound_height(is_bound(node, "height"));
        panels.set_bound_radius(is_bound(node, "cornerRadius"));
        panels.set_bound_radius_tl(is_bound(node, "topLeftRadius"));
        panels.set_bound_radius_tr(is_bound(node, "topRightRadius"));
        panels.set_bound_radius_bl(is_bound(node, "bottomLeftRadius"));
        panels.set_bound_radius_br(is_bound(node, "bottomRightRadius"));
        panels.set_bound_gap(is_bound(node, "itemSpacing"));
        panels.set_bound_cross_gap(is_bound(node, "counterAxisSpacing"));
        panels.set_bound_pad_h(is_bound(node, "paddingLeft"));
        panels.set_bound_pad_v(is_bound(node, "paddingTop"));
        panels.set_bound_pad_t(is_bound(node, "paddingTop"));
        panels.set_bound_pad_r(is_bound(node, "paddingRight"));
        panels.set_bound_pad_b(is_bound(node, "paddingBottom"));
        panels.set_bound_pad_l(is_bound(node, "paddingLeft"));
        panels.set_bound_font_size(is_bound(node, "fontSize"));
        panels.set_bound_min_w(is_bound(node, "minWidth"));
        panels.set_bound_max_w(is_bound(node, "maxWidth"));
        panels.set_bound_min_h(is_bound(node, "minHeight"));
        panels.set_bound_max_h(is_bound(node, "maxHeight"));
    } else {
        panels.set_bound_opacity(false);
        panels.set_bound_width(false);
        panels.set_bound_height(false);
        panels.set_bound_radius(false);
        panels.set_bound_radius_tl(false);
        panels.set_bound_radius_tr(false);
        panels.set_bound_radius_bl(false);
        panels.set_bound_radius_br(false);
        panels.set_bound_gap(false);
        panels.set_bound_cross_gap(false);
        panels.set_bound_pad_h(false);
        panels.set_bound_pad_v(false);
        panels.set_bound_pad_t(false);
        panels.set_bound_pad_r(false);
        panels.set_bound_pad_b(false);
        panels.set_bound_pad_l(false);
        panels.set_bound_font_size(false);
        panels.set_bound_min_w(false);
        panels.set_bound_max_w(false);
        panels.set_bound_min_h(false);
        panels.set_bound_max_h(false);
    }

    // Active style creation input visibility.
    panels.set_creating_style_kind(state.creating_style.as_deref().unwrap_or("").into());
    panels.set_stroke_settings_open(state.stroke_settings_open);
}

pub(super) fn shared_styles_sorted(graph: &Graph, kind: &str) -> Vec<(String, String, JsString)> {
    let mut styles = graph.get_shared_styles(kind, &mut |a, b| {
        let sa = a.value().map(JsString::spelled).unwrap_or_default();
        let sb = b.value().map(JsString::spelled).unwrap_or_default();
        sa.to_lowercase().cmp(&sb.to_lowercase())
    });
    styles.retain(|s| !s.id.0.is_empty());
    styles
        .into_iter()
        .map(|s| {
            let name = s.name.value().map(JsString::spelled).unwrap_or_default();
            (s.id.spelled(), name, s.node_id)
        })
        .collect()
}

/// An effect's settings as its row shows them (`EffectsSection.vue`, `NoiseSettings.vue`,
/// `TextureSettings.vue`); the caller adds its place, label and state.
pub(super) fn effect_row(effect: &Effect) -> EffectRowData {
    let blend = |mode: &Field<BlendMode>| {
        SharedString::from(blend_label(mode.value().map_or("NORMAL", |b| b.as_str())))
    };
    let percent = |value: f64| SharedString::from(number_text((value * 100.0).round()));
    let text = |value: f64| SharedString::from(number_text(value));
    match effect {
        Effect::ShadowEffect(s) => EffectRowData {
            is_shadow: matches!(
                s.type_,
                ShadowEffectType::DropShadow | ShadowEffectType::InnerShadow
            ),
            blend_label: blend(&s.blend_mode),
            offset_x: text(s.offset.x),
            offset_y: text(s.offset.y),
            radius: text(s.radius),
            spread: text(s.spread),
            swatch: slint_color(&s.color, 1.0),
            hex: hex(&s.color).into(),
            opacity: percent(s.color.a),
            ..EffectRowData::default()
        },
        Effect::NoiseEffect(n) => {
            let second = n
                .noise
                .secondary_color
                .value()
                .filter(|_| n.noise.noise_type == NoiseType::Duotone);
            EffectRowData {
                is_noise: true,
                blend_label: blend(&n.blend_mode),
                noise_type: match n.noise.noise_type {
                    NoiseType::Monotone => 0,
                    NoiseType::Duotone => 1,
                    NoiseType::Multitone => 2,
                },
                size: text(n.noise.noise_size.x),
                size_y: text(n.noise.noise_size.y),
                density: percent(n.noise.density),
                noise_opacity: percent(n.noise.opacity.value().copied().unwrap_or(1.0)),
                swatch: slint_color(&n.color, 1.0),
                hex: hex(&n.color).into(),
                opacity: percent(n.color.a),
                has_second: second.is_some(),
                second_swatch: second.map(|c| slint_color(c, 1.0)).unwrap_or_default(),
                second_hex: second.map(hex).unwrap_or_default().into(),
                second_opacity: second.map(|c| percent(c.a)).unwrap_or_default(),
                ..EffectRowData::default()
            }
        }
        Effect::TextureEffect(t) => EffectRowData {
            is_texture: true,
            blend_label: blend(&t.blend_mode),
            size: text(t.texture.noise_size.x),
            size_y: text(t.texture.noise_size.y),
            radius: text(t.radius),
            clips: t.texture.clip_to_shape,
            ..EffectRowData::default()
        },
        Effect::ShaderEffect(sh) => EffectRowData {
            is_shader: true,
            blend_label: blend(&sh.blend_mode),
            ..EffectRowData::default()
        },
    }
}

/// Resizes a frame to a preset (`resizeFrameToPreset` in `frame-presets.ts`).
pub(super) fn resize_frame_to_preset(app: &mut App, preset_id: &str) -> Result<(), String> {
    let Some(preset) = FRAME_PRESETS.iter().find(|p| p.id == preset_id) else {
        return Ok(());
    };
    let Some(nid) = app.editor.state.selected_ids.first().cloned() else {
        return Ok(());
    };
    let Some(node) = app.document.graph().node(&nid).cloned() else {
        return Ok(());
    };
    if kind_of(&node) != "FRAME" {
        return Ok(());
    }
    let old_size = (num(&node.width), num(&node.height));
    let new_size = (preset.width, preset.height);
    if old_size == new_size {
        return Ok(());
    }
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    let mut patch = g.layout_sizing_updates(&node, "HORIZONTAL", "FIXED");
    patch
        .0
        .extend(g.layout_sizing_updates(&node, "VERTICAL", "FIXED").0);
    patch.0.push(NodeField::Width(Slot::Value(new_size.0)));
    patch.0.push(NodeField::Height(Slot::Value(new_size.1)));
    let originals = g.collect_resize_descendants(&nid).ok().flatten();
    let placed = originals
        .as_ref()
        .and_then(|o| {
            g.compute_constrained_resize_changes(&nid, old_size, new_size, o)
                .ok()
        })
        .unwrap_or_default();
    editor.begin_node_preview(g, JsString::from("Resize frame to preset"))?;
    let mut updates = Vec::with_capacity(placed.len() + 1);
    updates.push((nid, patch));
    updates.extend(placed);
    editor.preview_update_many(g, updates)?;
    editor.commit_preview(g)
}

type MenuSpec = (&'static str, Vec<(String, String)>, Option<String>);

/// Opens menus owned by lane DP. Returns `None` if `menu` belongs to `panels.rs` or `u4.rs`.
pub(super) fn open_dp_menu(
    menu: &str,
    rest: &str,
    index: usize,
    app: &App,
    nodes: &[SceneNode],
) -> Option<MenuSpec> {
    let graph = app.document.graph();
    match menu {
        "frame-preset" => {
            let first = nodes.first()?;
            let current = find_frame_preset(
                num(&first.width),
                num(&first.height),
                &first
                    .name
                    .value()
                    .map(JsString::spelled)
                    .unwrap_or_default(),
            )
            .map(|p| p.id.to_owned());
            let options = FRAME_PRESETS
                .iter()
                .map(|p| {
                    (
                        p.id.to_owned(),
                        format!(
                            "{} ({}×{})",
                            p.name,
                            number_text(p.width),
                            number_text(p.height)
                        ),
                    )
                })
                .collect();
            Some((
                tr("panels", "framePreset", "Frame preset"),
                options,
                current,
            ))
        }
        "bool-ops" => {
            let options = vec![
                (
                    "UNION".to_owned(),
                    tr("commands", "unionSelection", "Union selection").to_owned(),
                ),
                (
                    "SUBTRACT".to_owned(),
                    tr("commands", "subtractSelection", "Subtract selection").to_owned(),
                ),
                (
                    "INTERSECT".to_owned(),
                    tr("commands", "intersectSelection", "Intersect selection").to_owned(),
                ),
                (
                    "EXCLUDE".to_owned(),
                    tr("commands", "excludeSelection", "Exclude selection").to_owned(),
                ),
                (
                    "FLATTEN".to_owned(),
                    tr("commands", "flattenSelection", "Flatten").to_owned(),
                ),
            ];
            Some((
                tr("commands", "booleanOperations", "Boolean operations"),
                options,
                None,
            ))
        }
        "constraint-h" | "constraint-v" => {
            let is_h = menu == "constraint-h";
            let vals: Vec<ConstraintType> = nodes
                .iter()
                .map(|n| {
                    if is_h {
                        n.horizontal_constraint
                            .value()
                            .copied()
                            .unwrap_or(ConstraintType::Min)
                    } else {
                        n.vertical_constraint
                            .value()
                            .copied()
                            .unwrap_or(ConstraintType::Min)
                    }
                })
                .collect();
            let mixed = vals.windows(2).any(|w| w[0] != w[1]);
            let mut options = Vec::new();
            if mixed {
                options.push((String::new(), tr("panels", "mixed", "Mixed").to_owned()));
            }
            for c in [
                ConstraintType::Min,
                ConstraintType::Center,
                ConstraintType::Max,
                ConstraintType::Stretch,
                ConstraintType::Scale,
            ] {
                options.push((c.as_str().to_owned(), constraint_label(is_h, c).to_owned()));
            }
            let current = if mixed {
                Some(String::new())
            } else {
                vals.first().map(|c| c.as_str().to_owned())
            };
            Some((
                if is_h {
                    tr("panels", "horizontalConstraint", "Horizontal constraint")
                } else {
                    tr("panels", "verticalConstraint", "Vertical constraint")
                },
                options,
                current,
            ))
        }
        "layout-dir" => {
            let cur = nodes
                .first()
                .and_then(|n| n.layout_direction.value())
                .map_or("AUTO", |d| d.as_str())
                .to_owned();
            let options = vec![
                (
                    "AUTO".to_owned(),
                    tr("panels", "variableModeAutoMixed", "Auto").to_owned(),
                ),
                ("LTR".to_owned(), "LTR".to_owned()),
                ("RTL".to_owned(), "RTL".to_owned()),
            ];
            Some((tr("panels", "direction", "Direction"), options, Some(cur)))
        }
        "gap-mode" => {
            let first = nodes.first()?;
            let wrapped = first.layout_wrap.value() == Some(&LayoutWrap::Wrap);
            let cur = match first.primary_axis_align.value().copied() {
                Some(LayoutAlign::SpaceBetween) if !wrapped => "AUTO",
                Some(LayoutAlign::SpaceAround) => "AROUND",
                _ => "FIXED",
            }
            .to_owned();
            let mut options = vec![(
                "FIXED".to_owned(),
                number_text(core_editor::panel::panel_number(num(&first.item_spacing))),
            )];
            if !wrapped {
                options.push((
                    "AUTO".to_owned(),
                    tr("panels", "variableModeAutoMixed", "Auto").to_owned(),
                ));
            }
            options.push((
                "AROUND".to_owned(),
                tr("panels", "spaceAround", "Space around").to_owned(),
            ));
            Some((tr("panels", "gap", "Gap"), options, Some(cur)))
        }
        "wrap-align" => {
            let cur = nodes
                .first()
                .and_then(|n| n.counter_axis_align_content.value())
                .map_or("AUTO", |a| a.as_str())
                .to_owned();
            let options = vec![
                (
                    "AUTO".to_owned(),
                    tr("panels", "wrapAlignAuto", "Auto").to_owned(),
                ),
                (
                    "SPACE_BETWEEN".to_owned(),
                    tr("panels", "wrapAlignSpaceBetween", "Space between").to_owned(),
                ),
            ];
            Some((
                tr("panels", "wrapAlignment", "Wrap alignment"),
                options,
                Some(cur),
            ))
        }
        "grid-track-sizing" => {
            let (axis, idx_s) = rest.split_once(':')?;
            let idx: usize = idx_s.parse().ok()?;
            let first = nodes.first()?;
            let list = if axis == "col" {
                first.grid_template_columns.value()?
            } else {
                first.grid_template_rows.value()?
            };
            let cur = list.get(idx)?.sizing.as_str().to_owned();
            let options = vec![
                (
                    "FR".to_owned(),
                    tr("panels", "sizingFillFr", "Fill (fr)").to_owned(),
                ),
                (
                    "FIXED".to_owned(),
                    tr("panels", "sizingFixedPx", "Fixed (px)").to_owned(),
                ),
                (
                    "AUTO".to_owned(),
                    tr("panels", "variableModeAutoMixed", "Auto").to_owned(),
                ),
            ];
            Some((native("trackSizing"), options, Some(cur)))
        }
        "grid-child-align-h" | "grid-child-align-v" => {
            let is_h = menu == "grid-child-align-h";
            let cur = nodes
                .first()
                .and_then(|n| {
                    if is_h {
                        n.grid_child_horizontal_align.value()
                    } else {
                        n.grid_child_vertical_align.value()
                    }
                })
                .map_or("AUTO", |a| a.as_str())
                .to_owned();
            let options = vec![
                (
                    "AUTO".to_owned(),
                    tr("panels", "variableModeAutoMixed", "Auto").to_owned(),
                ),
                (
                    "MIN".to_owned(),
                    tr("panels", "alignStart", "Start").to_owned(),
                ),
                (
                    "CENTER".to_owned(),
                    tr("panels", "alignCenter", "Center").to_owned(),
                ),
                ("MAX".to_owned(), tr("panels", "alignEnd", "End").to_owned()),
            ];
            Some((
                if is_h {
                    tr("panels", "gridHorizontalAlign", "Horizontal alignment")
                } else {
                    tr("panels", "gridVerticalAlign", "Vertical alignment")
                },
                options,
                Some(cur),
            ))
        }
        "size-limit-add" => {
            let first = nodes.first()?;
            let mut options = Vec::new();
            if first.min_width.value().and_then(|o| *o).is_none() {
                options.push((
                    "minWidth".to_owned(),
                    tr("panels", "minWidthShort", "Min W").to_owned(),
                ));
            }
            if first.max_width.value().and_then(|o| *o).is_none() {
                options.push((
                    "maxWidth".to_owned(),
                    tr("panels", "maxWidthShort", "Max W").to_owned(),
                ));
            }
            if first.min_height.value().and_then(|o| *o).is_none() {
                options.push((
                    "minHeight".to_owned(),
                    tr("panels", "minHeightShort", "Min H").to_owned(),
                ));
            }
            if first.max_height.value().and_then(|o| *o).is_none() {
                options.push((
                    "maxHeight".to_owned(),
                    tr("panels", "maxHeightShort", "Max H").to_owned(),
                ));
            }
            Some((
                tr("panels", "addSizeLimit", "Add size limit"),
                options,
                None,
            ))
        }
        "size-limit-menu" => {
            let (set_label, rem_label) = match rest {
                "minWidth" => (
                    tr("panels", "setToCurrentWidth", "Set to current width"),
                    tr("panels", "removeMinWidth", "Remove min width"),
                ),
                "maxWidth" => (
                    tr("panels", "setToCurrentWidth", "Set to current width"),
                    tr("panels", "removeMaxWidth", "Remove max width"),
                ),
                "minHeight" => (
                    tr("panels", "setToCurrentHeight", "Set to current height"),
                    tr("panels", "removeMinHeight", "Remove min height"),
                ),
                _ => (
                    tr("panels", "setToCurrentHeight", "Set to current height"),
                    tr("panels", "removeMaxHeight", "Remove max height"),
                ),
            };
            let options = vec![
                (format!("CURRENT:{rest}"), set_label.to_owned()),
                (format!("REMOVE:{rest}"), rem_label.to_owned()),
            ];
            Some((native("sizeLimit"), options, None))
        }
        "mask-type" => {
            let cur = nodes
                .first()
                .and_then(|n| n.mask_type.value())
                .map_or("ALPHA", |m| m.as_str())
                .to_owned();
            let options = vec![
                (
                    "ALPHA".to_owned(),
                    tr("panels", "maskTypeAlpha", "Alpha").to_owned(),
                ),
                (
                    "VECTOR".to_owned(),
                    tr("panels", "maskTypeVector", "Vector").to_owned(),
                ),
                (
                    "LUMINANCE".to_owned(),
                    tr("panels", "maskTypeLuminance", "Luminance").to_owned(),
                ),
            ];
            Some((tr("panels", "maskType", "Mask type"), options, Some(cur)))
        }
        "stroke-align" => {
            let cur = nodes
                .first()
                .and_then(|n| n.strokes.value().and_then(|l| l.first()))
                .map_or("CENTER", |s| s.align.as_str())
                .to_owned();
            let options = vec![
                (
                    "INSIDE".to_owned(),
                    tr("panels", "strokeAlignInside", "Inside").to_owned(),
                ),
                (
                    "CENTER".to_owned(),
                    tr("panels", "strokeAlignCenter", "Center").to_owned(),
                ),
                (
                    "OUTSIDE".to_owned(),
                    tr("panels", "strokeAlignOutside", "Outside").to_owned(),
                ),
            ];
            Some((
                tr("panels", "strokeType", "Stroke type"),
                options,
                Some(cur),
            ))
        }
        "stroke-cap" => {
            let cur = nodes
                .first()
                .and_then(|n| n.stroke_cap.value())
                .map_or("NONE", |c| c.as_str())
                .to_owned();
            let options = vec![
                (
                    "NONE".to_owned(),
                    tr("panels", "strokeCapButt", "Butt cap").to_owned(),
                ),
                (
                    "ROUND".to_owned(),
                    tr("panels", "strokeCapRound", "Round cap").to_owned(),
                ),
                (
                    "SQUARE".to_owned(),
                    tr("panels", "strokeCapSquare", "Square cap").to_owned(),
                ),
                (
                    "ARROW_LINES".to_owned(),
                    tr("panels", "strokeCapArrowLines", "Line arrow").to_owned(),
                ),
                (
                    "ARROW_EQUILATERAL".to_owned(),
                    tr("panels", "strokeCapArrowEquilateral", "Triangle arrow").to_owned(),
                ),
            ];
            Some((tr("panels", "strokeCap", "Stroke cap"), options, Some(cur)))
        }
        "stroke-join" => {
            let cur = nodes
                .first()
                .and_then(|n| n.stroke_join.value())
                .map_or("MITER", |j| j.as_str())
                .to_owned();
            let options = vec![
                (
                    "MITER".to_owned(),
                    tr("panels", "strokeJoinMiter", "Miter join").to_owned(),
                ),
                (
                    "BEVEL".to_owned(),
                    tr("panels", "strokeJoinBevel", "Bevel join").to_owned(),
                ),
                (
                    "ROUND".to_owned(),
                    tr("panels", "strokeJoinRound", "Round join").to_owned(),
                ),
            ];
            Some((
                tr("panels", "strokeJoin", "Stroke join"),
                options,
                Some(cur),
            ))
        }
        "effect-blend" => {
            let cur = nodes
                .first()
                .and_then(|n| n.effects.value().and_then(|l| l.get(index)))
                .map(|e| match e {
                    Effect::ShadowEffect(s) => {
                        s.blend_mode.value().map_or("NORMAL", |b| b.as_str())
                    }
                    Effect::NoiseEffect(n) => n.blend_mode.value().map_or("NORMAL", |b| b.as_str()),
                    Effect::TextureEffect(t) => {
                        t.blend_mode.value().map_or("NORMAL", |b| b.as_str())
                    }
                    Effect::ShaderEffect(sh) => {
                        sh.blend_mode.value().map_or("NORMAL", |b| b.as_str())
                    }
                })
                .unwrap_or("NORMAL")
                .to_owned();
            let options = super::panels::blend_modes()
                .iter()
                .filter(|(v, _)| *v != "PASS_THROUGH")
                .map(|(v, l)| ((*v).to_owned(), (*l).to_owned()))
                .collect();
            Some((tr("panels", "blendMode", "Blend mode"), options, Some(cur)))
        }
        "text-direction" => {
            let cur = (super::panels::selected_texts(app).first())
                .and_then(|n| n.text_direction.value())
                .map_or("AUTO", |d| d.as_str())
                .to_owned();
            let options = vec![
                (
                    "AUTO".to_owned(),
                    tr("panels", "variableModeAutoMixed", "Auto").to_owned(),
                ),
                ("LTR".to_owned(), "LTR".to_owned()),
                ("RTL".to_owned(), "RTL".to_owned()),
            ];
            Some((tr("panels", "direction", "Direction"), options, Some(cur)))
        }
        "text-case" => {
            let cur = (super::panels::selected_texts(app).first())
                .and_then(|n| n.text_case.value())
                .map_or("ORIGINAL", |c| c.as_str())
                .to_owned();
            let options = vec![
                (
                    "ORIGINAL".to_owned(),
                    tr("panels", "textCaseOriginal", "Original").to_owned(),
                ),
                (
                    "UPPER".to_owned(),
                    tr("panels", "textCaseUpper", "Uppercase").to_owned(),
                ),
                (
                    "LOWER".to_owned(),
                    tr("panels", "textCaseLower", "Lowercase").to_owned(),
                ),
                (
                    "TITLE".to_owned(),
                    tr("panels", "textCaseTitle", "Title case").to_owned(),
                ),
            ];
            Some((tr("panels", "textCase", "Text case"), options, Some(cur)))
        }
        "text-truncation" => {
            let cur = (super::panels::selected_texts(app).first())
                .and_then(|n| n.text_truncation.value())
                .map_or("DISABLED", |t| t.as_str())
                .to_owned();
            let options = vec![
                (
                    "DISABLED".to_owned(),
                    tr("panels", "truncationDisabled", "Disabled").to_owned(),
                ),
                (
                    "ENDING".to_owned(),
                    tr("panels", "truncationEnding", "Ending ellipsis").to_owned(),
                ),
            ];
            Some((tr("panels", "truncation", "Truncation"), options, Some(cur)))
        }
        "doc-compression" => {
            let entries = graph
                .node(graph.root_id())
                .and_then(|r| r.plugin_data.value())
                .map(Vec::as_slice);
            let cur = match scene_graph::scene::plugin_data::read_plugin_data(
                entries,
                &scene_graph::scene::plugin_data::fields::FIG_COMPRESSION,
            ) {
                Some(js_value::JsValue::String(s)) => String::from_utf16_lossy(&s),
                _ => "fast".to_owned(),
            };
            let options = vec![
                (
                    "fast".to_owned(),
                    tr("panels", "compressionFast", "Fast").to_owned(),
                ),
                (
                    "smaller".to_owned(),
                    tr("panels", "compressionSmaller", "Smaller").to_owned(),
                ),
                (
                    "smallest".to_owned(),
                    tr("panels", "compressionSmallest", "Smallest").to_owned(),
                ),
            ];
            Some((
                tr("panels", "compression", "Compression"),
                options,
                Some(cur),
            ))
        }
        "style" => {
            let (options, chosen) = style_options(app, rest);
            Some((tr("explore", "axisStyle", "Style"), options, Some(chosen)))
        }
        _ => None,
    }
}

/// Applies a picked DP menu option. Returns `true` if handled.
pub(super) fn pick_dp_menu(
    app: &mut App,
    menu: &str,
    rest: &str,
    value: &str,
) -> Result<bool, String> {
    let ids = app.editor.state.selected_ids.clone();
    let text_ids = super::panels::selected_text_ids(app);
    match menu {
        "frame-preset" => {
            resize_frame_to_preset(app, value)?;
            Ok(true)
        }
        "bool-ops" => {
            let selected = app.editor.selected_nodes(app.document.graph());
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            if value == "FLATTEN" {
                let _ = editor.flatten_selected(g, selected)?;
            } else {
                let _ = editor.boolean_operation_selected(g, selected, value)?;
            }
            Ok(true)
        }
        "constraint-h" | "constraint-v" => {
            let Some(c) = ConstraintType::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let is_h = menu == "constraint-h";
            let label = JsString::from(if is_h {
                "Change horizontal constraint"
            } else {
                "Change vertical constraint"
            });
            let patch = NodePatch(vec![if is_h {
                NodeField::Horizontalconstraint(Slot::Value(c))
            } else {
                NodeField::Verticalconstraint(Slot::Value(c))
            }]);
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    editor.update_node_with_undo(g, id, &patch, label.clone())?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "layout-dir" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let Some(d) = LayoutDirection::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(vec![NodeField::Layoutdirection(Slot::Value(d))]),
                JsString::from("Change layout direction"),
            )?;
            Ok(true)
        }
        "gap-mode" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let Some(node) = app.document.graph().node(&id).cloned() else {
                return Ok(true);
            };
            let counter = node
                .counter_axis_align
                .value()
                .copied()
                .unwrap_or(LayoutCounterAlign::Min);
            let (primary, label) = match value {
                "AUTO" => (LayoutAlign::SpaceBetween, "Set gap to auto"),
                "AROUND" => (LayoutAlign::SpaceAround, "Change alignment"),
                _ => (LayoutAlign::Min, "Set gap to fixed"),
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(vec![
                    NodeField::Primaryaxisalign(Slot::Value(primary)),
                    NodeField::Counteraxisalign(Slot::Value(counter)),
                ]),
                JsString::from(label),
            )?;
            Ok(true)
        }
        "wrap-align" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let Some(a) = WrapAlignContent::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(vec![NodeField::Counteraxisaligncontent(Slot::Value(a))]),
                JsString::from("Set wrap alignment"),
            )?;
            Ok(true)
        }
        "grid-track-sizing" => {
            let Some((axis, idx_s)) = rest.split_once(':') else {
                return Ok(true);
            };
            let Ok(idx) = idx_s.parse::<usize>() else {
                return Ok(true);
            };
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let Some(node) = app.document.graph().node(&id).cloned() else {
                return Ok(true);
            };
            let Some(sizing) =
                GridTrackSizing::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let def_val = match sizing {
                GridTrackSizing::Fr => 1.0,
                GridTrackSizing::Fixed => 100.0,
                GridTrackSizing::Auto => 0.0,
            };
            let mut list = if axis == "col" {
                node.grid_template_columns
                    .value()
                    .cloned()
                    .unwrap_or_default()
            } else {
                node.grid_template_rows.value().cloned().unwrap_or_default()
            };
            if let Some(t) = list.get_mut(idx) {
                t.sizing = sizing;
                t.value = def_val;
            }
            let field = if axis == "col" {
                NodeField::Gridtemplatecolumns(Slot::Value(list))
            } else {
                NodeField::Gridtemplaterows(Slot::Value(list))
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(vec![field]),
                JsString::from("Change grid track"),
            )?;
            Ok(true)
        }
        "grid-child-align-h" | "grid-child-align-v" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let Some(a) = GridChildAlign::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let field = if menu == "grid-child-align-h" {
                NodeField::Gridchildhorizontalalign(Slot::Value(a))
            } else {
                NodeField::Gridchildverticalalign(Slot::Value(a))
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(vec![field]),
                JsString::from("Align grid child"),
            )?;
            Ok(true)
        }
        "size-limit-add" => {
            apply_size_limit(app, value, true)?;
            Ok(true)
        }
        "size-limit-menu" => {
            if let Some(prop) = value.strip_prefix("CURRENT:") {
                apply_size_limit(app, prop, true)?;
            } else if let Some(prop) = value.strip_prefix("REMOVE:") {
                apply_size_limit(app, prop, false)?;
            }
            Ok(true)
        }
        "mask-type" => {
            let Some(m) = MaskType::from_units(&value.encode_utf16().collect::<Vec<u16>>()) else {
                return Ok(true);
            };
            let label = JsString::from("Change mask type");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Masktype(Slot::Value(m))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "stroke-align" => {
            let Some(a) = StrokeAlign::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let label = JsString::from("Change stroke align");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    let Some(mut strokes) = g.node(id).and_then(|n| n.strokes.value().cloned())
                    else {
                        continue;
                    };
                    for s in &mut strokes {
                        s.align = a;
                    }
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![
                            NodeField::Strokealign(Slot::Value(a)),
                            NodeField::Strokes(Slot::Value(strokes)),
                        ]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "stroke-cap" => {
            let Some(c) = StrokeCap::from_units(&value.encode_utf16().collect::<Vec<u16>>()) else {
                return Ok(true);
            };
            let label = JsString::from("Change stroke cap");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Strokecap(Slot::Value(c))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "stroke-join" => {
            let Some(j) = StrokeJoin::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let label = JsString::from("Change stroke join");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Strokejoin(Slot::Value(j))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "effect-blend" => {
            let Ok(idx) = rest.parse::<usize>() else {
                return Ok(true);
            };
            let Some(b) = BlendMode::from_units(&value.encode_utf16().collect::<Vec<u16>>()) else {
                return Ok(true);
            };
            let label = JsString::from("Change effects");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    let Some(mut list) = g.node(id).and_then(|n| n.effects.value().cloned()) else {
                        continue;
                    };
                    let Some(eff) = list.get_mut(idx) else {
                        continue;
                    };
                    match eff {
                        Effect::ShadowEffect(s) => s.blend_mode = Field::Value(b),
                        Effect::NoiseEffect(n) => n.blend_mode = Field::Value(b),
                        Effect::TextureEffect(t) => t.blend_mode = Field::Value(b),
                        Effect::ShaderEffect(sh) => sh.blend_mode = Field::Value(b),
                    }
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Effects(Slot::Value(list))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-direction" => {
            let Some(d) = TextDirection::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change text direction");
            editor.run_batch(g, &label, |editor, g| {
                for id in &text_ids {
                    if g.node(id).is_some() {
                        editor.update_node_with_undo(
                            g,
                            id,
                            &NodePatch(vec![NodeField::Textdirection(Slot::Value(d))]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-case" => {
            let Some(c) = TextCase::from_units(&value.encode_utf16().collect::<Vec<u16>>()) else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change text case");
            editor.run_batch(g, &label, |editor, g| {
                for id in &text_ids {
                    if g.node(id).is_some() {
                        editor.update_node_with_undo(
                            g,
                            id,
                            &NodePatch(vec![NodeField::Textcase(Slot::Value(c))]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-truncation" => {
            let Some(t) = TextTruncation::from_units(&value.encode_utf16().collect::<Vec<u16>>())
            else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change truncation");
            editor.run_batch(g, &label, |editor, g| {
                for id in &text_ids {
                    if g.node(id).is_some() {
                        let mut fields = vec![NodeField::Texttruncation(Slot::Value(t))];
                        if t == TextTruncation::Ending
                            && g.node(id)
                                .and_then(|n| n.max_lines.value().and_then(|o| *o))
                                .is_none()
                        {
                            fields.push(NodeField::Maxlines(Slot::Value(Some(1.0))));
                        }
                        editor.update_node_with_undo(g, id, &NodePatch(fields), label.clone())?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "doc-compression" => {
            let static_val = match value {
                "smaller" => "smaller",
                "smallest" => "smallest",
                _ => "fast",
            };
            let App {
                document, editor, ..
            } = app;
            editor.set_fig_compression(document.graph_mut(), static_val)?;
            Ok(true)
        }
        "style" => {
            apply_or_detach_style(app, rest, value)?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn apply_size_limit(app: &mut App, prop: &str, set_current: bool) -> Result<(), String> {
    let ids = app.editor.state.selected_ids.clone();
    let label = JsString::from(
        if set_current {
            format!("Add {prop}")
        } else {
            format!("Remove {prop}")
        }
        .as_str(),
    );
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    editor.run_batch(g, &label, |editor, g| {
        for id in &ids {
            let Some(node) = g.node(id) else { continue };
            let val = if set_current {
                let raw = match prop {
                    "minWidth" | "maxWidth" => num(&node.width),
                    _ => num(&node.height),
                };
                Some(raw.round())
            } else {
                None
            };
            let field = match prop {
                "minWidth" => NodeField::Minwidth(Slot::Value(val)),
                "maxWidth" => NodeField::Maxwidth(Slot::Value(val)),
                "minHeight" => NodeField::Minheight(Slot::Value(val)),
                "maxHeight" => NodeField::Maxheight(Slot::Value(val)),
                _ => continue,
            };
            editor.update_node_with_undo(g, id, &NodePatch(vec![field]), label.clone())?;
        }
        Ok(())
    })
}

/// `strokePaintsFromStyle(target, style)`: a stroke style holds fills, whose solid colours go on
/// the layer's own strokes.
fn strokes_from_style(target: &SceneNode, style: &SceneNode) -> Option<NodeField> {
    let current = target.strokes.value().map_or(&[][..], Vec::as_slice);
    let made: Vec<Stroke> = style
        .fills
        .value()?
        .iter()
        .filter(|fill| fill.type_ == FillType::Solid)
        .enumerate()
        .filter_map(|(index, fill)| {
            let mut stroke = current
                .get(index)
                .or_else(|| current.first())
                .cloned()
                .or_else(plain_stroke)?;
            stroke.color = fill.color.clone();
            stroke.opacity = fill.opacity;
            stroke.visible = fill.visible;
            Some(stroke)
        })
        .collect();
    (!made.is_empty()).then_some(NodeField::Strokes(Slot::Value(made)))
}

/// The stroke a style starts from on a layer without one.
fn plain_stroke() -> Option<Stroke> {
    let patch = decode_node_patch(
        r#"{"strokes":[{"type":"SOLID","color":{"r":0,"g":0,"b":0,"a":1},"weight":1,"opacity":1,"visible":true,"align":"CENTER"}]}"#,
    )
    .ok()?;
    match patch.0.into_iter().next() {
        Some(NodeField::Strokes(Slot::Value(strokes))) => strokes.into_iter().next(),
        _ => None,
    }
}

pub(super) fn apply_or_detach_style(
    app: &mut App,
    kind: &str,
    style_id: &str,
) -> Result<(), String> {
    if style_id == "__mixed__" {
        return Ok(());
    }
    let Some(ref_key) = shared_style_ref_key(kind) else {
        return Ok(());
    };
    let ids = app.editor.state.selected_ids.clone();
    let detaching = style_id == "__none__";
    let style_node = if detaching {
        None
    } else {
        let styles = shared_styles_sorted(app.document.graph(), kind);
        let (_, _, node_id) = styles
            .into_iter()
            .find(|(sid, _, _)| sid == style_id)
            .ok_or_else(|| "Style not found".to_owned())?;
        let n = app.document.graph().node(&node_id).cloned();
        let expected_type = shared_style_type_for_kind(kind);
        if n.as_ref()
            .and_then(|s| s.shared_style_type.value().and_then(|t| t.as_ref()))
            .map(|t| t.as_str())
            != expected_type
        {
            return Ok(());
        }
        n
    };
    let label = JsString::from(
        if detaching {
            format!("Detach {kind} style")
        } else {
            format!("Apply {kind} style")
        }
        .as_str(),
    );
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    editor.run_batch(g, &label, |editor, g| {
        for id in &ids {
            let mut fields = Vec::new();
            let ref_slot = if detaching {
                Slot::Value(None)
            } else {
                Slot::Value(Some(JsString::from(style_id)))
            };
            match ref_key {
                "fillStyleId" => fields.push(NodeField::Fillstyleid(ref_slot)),
                "strokeStyleId" => fields.push(NodeField::Strokestyleid(ref_slot)),
                "textStyleId" => fields.push(NodeField::Textstyleid(ref_slot)),
                "effectStyleId" => fields.push(NodeField::Effectstyleid(ref_slot)),
                "gridStyleId" => fields.push(NodeField::Gridstyleid(ref_slot)),
                _ => continue,
            }
            if let Some(sn) = &style_node {
                match kind {
                    "fill" => {
                        if let Some(f) = sn.fills.value().cloned() {
                            fields.push(NodeField::Fills(Slot::Value(f)));
                        }
                    }
                    "stroke" => {
                        fields.extend(g.node(id).and_then(|node| strokes_from_style(node, sn)));
                    }
                    "effect" => {
                        if let Some(e) = sn.effects.value().cloned() {
                            fields.push(NodeField::Effects(Slot::Value(e)));
                        }
                    }
                    "grid" => {
                        if let Some(lg) = sn.layout_grids.value().cloned() {
                            fields.push(NodeField::Layoutgrids(Slot::Value(lg)));
                        }
                    }
                    "text" => {
                        for name in [
                            "fontFamily",
                            "fontWeight",
                            "italic",
                            "fontSize",
                            "lineHeight",
                            "letterSpacing",
                            "textDecoration",
                            "textCase",
                        ] {
                            fields.extend(scene_graph::scene::fields::get(sn, name));
                        }
                    }
                    _ => {}
                }
            }
            editor.update_node_with_undo(g, id, &NodePatch(fields), label.clone())?;
        }
        Ok(())
    })
}

/// Runs a lane-DP button/checkbox action. Returns `true` if handled.
pub(super) fn run_dp_action(
    app: &mut App,
    state: &mut PanelState,
    action: &str,
) -> Result<bool, String> {
    let ids = app.editor.state.selected_ids.clone();
    let text_ids = super::panels::selected_text_ids(app);
    let (head, rest) = action.split_once(':').unwrap_or((action, ""));
    match head {
        "ignore-al" | "abs-pos" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let cur = app
                .document
                .graph()
                .node(&id)
                .and_then(|n| n.layout_positioning.value().copied())
                .unwrap_or(LayoutPositioning::Auto);
            let next = if cur == LayoutPositioning::Absolute {
                "AUTO"
            } else {
                "ABSOLUTE"
            };
            let App {
                document, editor, ..
            } = app;
            editor.set_layout_positioning(document.graph_mut(), &[id], next)?;
            Ok(true)
        }
        "constraint-pin" => {
            let (axis, edge_and_mod) = rest.split_once(':').unwrap_or((rest, ""));
            let leading = edge_and_mod.starts_with("min");
            let additive = edge_and_mod.ends_with(":add");
            let is_h = axis == "h";
            let label = JsString::from(if is_h {
                "Change horizontal constraint"
            } else {
                "Change vertical constraint"
            });
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let first_val = ids.first().and_then(|id| g.node(id)).and_then(|n| {
                if is_h {
                    n.horizontal_constraint.value().copied()
                } else {
                    n.vertical_constraint.value().copied()
                }
            });
            let next = toggle_constraint_pin(first_val, leading, additive);
            let patch = NodePatch(vec![if is_h {
                NodeField::Horizontalconstraint(Slot::Value(next))
            } else {
                NodeField::Verticalconstraint(Slot::Value(next))
            }]);
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    editor.update_node_with_undo(g, id, &patch, label.clone())?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "al-wrap" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let Some(node) = app.document.graph().node(&id).cloned() else {
                return Ok(true);
            };
            let enabling = node.layout_wrap.value() != Some(&LayoutWrap::Wrap);
            let mut fields = vec![NodeField::Layoutwrap(Slot::Value(if enabling {
                LayoutWrap::Wrap
            } else {
                LayoutWrap::NoWrap
            }))];
            if enabling && node.primary_axis_align.value() == Some(&LayoutAlign::SpaceBetween) {
                fields.push(NodeField::Primaryaxisalign(Slot::Value(LayoutAlign::Min)));
            }
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(fields),
                JsString::from("Toggle layout wrap"),
            )?;
            Ok(true)
        }
        "al-align" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let Ok(cell) = rest.parse::<usize>() else {
                return Ok(true);
            };
            let Some(node) = app.document.graph().node(&id).cloned() else {
                return Ok(true);
            };
            let mode = layout_mode(&node);
            let (p, c) = align_grid_cell(mode, cell);
            let keep = match node.primary_axis_align.value().copied() {
                Some(LayoutAlign::SpaceBetween) => Some(LayoutAlign::SpaceBetween),
                Some(LayoutAlign::SpaceAround) => Some(LayoutAlign::SpaceAround),
                _ => None,
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(vec![
                    NodeField::Primaryaxisalign(Slot::Value(keep.unwrap_or(p))),
                    NodeField::Counteraxisalign(Slot::Value(c)),
                ]),
                JsString::from("Change alignment"),
            )?;
            Ok(true)
        }
        "first-on-top" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let cur = app
                .document
                .graph()
                .node(&id)
                .is_some_and(|n| n.item_reverse_z_index.value() == Some(&true));
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(vec![NodeField::Itemreversezindex(Slot::Value(!cur))]),
                JsString::from("Reverse z-index"),
            )?;
            Ok(true)
        }
        "individual-padding" => {
            state.individual_padding = !state.individual_padding;
            Ok(true)
        }
        "strokes-in-layout" => {
            let cur = ids
                .first()
                .and_then(|id| app.document.graph().node(id))
                .is_some_and(|n| n.strokes_included_in_layout.value() == Some(&true));
            let label = JsString::from("Toggle strokes in layout");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Strokesincludedinlayout(Slot::Value(!cur))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "grid-track-add" => {
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let Some(node) = app.document.graph().node(&id).cloned() else {
                return Ok(true);
            };
            let mut list = if rest == "col" {
                node.grid_template_columns
                    .value()
                    .cloned()
                    .unwrap_or_default()
            } else {
                node.grid_template_rows.value().cloned().unwrap_or_default()
            };
            list.push(GridTrack {
                sizing: GridTrackSizing::Fr,
                value: 1.0,
            });
            let field = if rest == "col" {
                NodeField::Gridtemplatecolumns(Slot::Value(list))
            } else {
                NodeField::Gridtemplaterows(Slot::Value(list))
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &id,
                &NodePatch(vec![field]),
                JsString::from("Add grid track"),
            )?;
            Ok(true)
        }
        "grid-track-remove" => {
            let Some((axis, idx_s)) = rest.split_once(':') else {
                return Ok(true);
            };
            let Ok(idx) = idx_s.parse::<usize>() else {
                return Ok(true);
            };
            let Some(id) = ids.first().cloned() else {
                return Ok(true);
            };
            let prop = if axis == "col" {
                core_editor::layout::TrackProp::Columns
            } else {
                core_editor::layout::TrackProp::Rows
            };
            let App {
                document, editor, ..
            } = app;
            editor.remove_grid_track(document.graph_mut(), &id, prop, idx as f64)?;
            Ok(true)
        }
        "stroke-sides-toggle" => {
            let next = !state.stroke_sides_open;
            state.stroke_sides_open = next;
            let label = JsString::from("Toggle independent stroke weights");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    let Some(node) = g.node(id) else { continue };
                    let w = super::panels::drawn_stroke_weight(node);
                    let mut fields = vec![NodeField::Independentstrokeweights(Slot::Value(next))];
                    if next && node.independent_stroke_weights.value() != Some(&true) {
                        fields.push(NodeField::Bordertopweight(Slot::Value(w)));
                        fields.push(NodeField::Borderrightweight(Slot::Value(w)));
                        fields.push(NodeField::Borderbottomweight(Slot::Value(w)));
                        fields.push(NodeField::Borderleftweight(Slot::Value(w)));
                    }
                    editor.update_node_with_undo(g, id, &NodePatch(fields), label.clone())?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "stroke-settings-toggle" => {
            state.stroke_settings_open = !state.stroke_settings_open;
            Ok(true)
        }
        "effect-expand" => {
            if let Ok(idx) = rest.parse::<usize>() {
                state.effect_expanded = if state.effect_expanded == Some(idx) {
                    None
                } else {
                    Some(idx)
                };
            }
            Ok(true)
        }
        "style-create-start" => {
            state.creating_style = Some(rest.to_owned());
            Ok(true)
        }
        "style-create-cancel" => {
            state.creating_style = None;
            Ok(true)
        }
        "text-valign" => {
            let v = match rest {
                "1" => TextAlignVertical::Center,
                "2" => TextAlignVertical::Bottom,
                _ => TextAlignVertical::Top,
            };
            let label = JsString::from("Change vertical alignment");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &text_ids {
                    if g.node(id).is_some() {
                        editor.update_node_with_undo(
                            g,
                            id,
                            &NodePatch(vec![NodeField::Textalignvertical(Slot::Value(v))]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-bold" => {
            let cur = ids
                .first()
                .and_then(|id| app.document.graph().node(id))
                .is_some_and(|n| num(&n.font_weight) >= 600.0);
            let next_w = if cur { 400.0 } else { 700.0 };
            let next_style = if cur { "Regular" } else { "Bold" };
            let label = JsString::from("Toggle bold");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &text_ids {
                    if g.node(id).is_some() {
                        editor.update_node_with_undo(
                            g,
                            id,
                            &NodePatch(vec![
                                NodeField::Fontweight(Slot::Value(next_w)),
                                NodeField::Fontstyle(Slot::Value(Some(JsString::from(next_style)))),
                            ]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-italic" => {
            let cur = ids
                .first()
                .and_then(|id| app.document.graph().node(id))
                .is_some_and(|n| n.italic.value() == Some(&true));
            let label = JsString::from("Toggle italic");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &text_ids {
                    if g.node(id).is_some() {
                        editor.update_node_with_undo(
                            g,
                            id,
                            &NodePatch(vec![NodeField::Italic(Slot::Value(!cur))]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-underline" | "text-strikethrough" => {
            let want = if head == "text-underline" {
                TextDecoration::Underline
            } else {
                TextDecoration::Strikethrough
            };
            let cur = ids
                .first()
                .and_then(|id| app.document.graph().node(id))
                .and_then(|n| n.text_decoration.value().copied())
                .unwrap_or(TextDecoration::None);
            let next = if cur == want {
                TextDecoration::None
            } else {
                want
            };
            let label = JsString::from("Toggle text decoration");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &text_ids {
                    if g.node(id).is_some() {
                        editor.update_node_with_undo(
                            g,
                            id,
                            &NodePatch(vec![NodeField::Textdecoration(Slot::Value(next))]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-hanging-list" => {
            let cur = ids
                .first()
                .and_then(|id| app.document.graph().node(id))
                .is_some_and(|n| n.hanging_list.value() == Some(&true));
            let label = JsString::from("Toggle hanging lists");
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            editor.run_batch(g, &label, |editor, g| {
                for id in &text_ids {
                    if g.node(id).is_some() {
                        editor.update_node_with_undo(
                            g,
                            id,
                            &NodePatch(vec![NodeField::Hanginglist(Slot::Value(!cur))]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "var-mode-remove" => {
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let targets = if ids.is_empty() {
                vec![editor.state.current_page_id.clone()]
            } else {
                ids.clone()
            };
            let label = JsString::from("Remove variable mode");
            editor.run_batch(g, &label, |editor, g| {
                for id in &targets {
                    let Some(mut modes) =
                        g.node(id).and_then(|n| n.variable_modes.value().cloned())
                    else {
                        continue;
                    };
                    modes.0.retain(|(k, _)| k.spelled() != rest);
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Variablemodes(Slot::Value(modes))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            let _ = editor.refresh_variables(g, &core_editor::e7::Scope::Subtrees(targets));
            Ok(true)
        }
        // `emit('commit', noiseTypeChange(type))` and `textureChange({ clipToShape })`.
        "noise-type" | "texture-clip" => {
            let (index, value) = rest.split_once(':').unwrap_or((rest, ""));
            let Ok(index) = index.parse::<usize>() else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            editor.begin_node_preview(document.graph_mut(), JsString::from("Change effect"))?;
            super::paint::write_effect(app, index, &mut |effect| match effect {
                Effect::NoiseEffect(noise) => {
                    noise.noise.noise_type = match value {
                        "1" => NoiseType::Duotone,
                        "2" => NoiseType::Multitone,
                        _ => NoiseType::Monotone,
                    };
                }
                Effect::TextureEffect(texture) => texture.texture.clip_to_shape = value == "true",
                _ => {}
            })?;
            let App {
                document, editor, ..
            } = app;
            editor.commit_preview(document.graph_mut())?;
            Ok(true)
        }
        "stroke-dash-toggle" => {
            edit_dash(app, |dash| match *dash {
                Some(_) => Vec::new(),
                None => vec![6.0, 6.0],
            })?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Commits a lane-DP field edit. Returns `true` if handled.
pub(super) fn commit_dp_field(
    app: &mut App,
    state: &mut PanelState,
    id: &str,
    text: &str,
) -> Result<bool, String> {
    let ids = app.editor.state.selected_ids.clone();
    let text_ids = super::panels::selected_text_ids(app);
    let Some(first_id) = ids.first().cloned() else {
        return Ok(false);
    };
    if id == "style-create-name" {
        if let Some(kind) = state.creating_style.take() {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                let App {
                    document, editor, ..
                } = app;
                let _ = editor.create_style_from_selection(
                    document.graph_mut(),
                    &kind,
                    &JsString::from(trimmed),
                )?;
            }
        }
        return Ok(true);
    }
    if let Some(idx_s) = id.strip_prefix("sel-color-hex:") {
        if let (Ok(idx), Some(color)) = (idx_s.parse::<usize>(), super::panels::parse_hex(text))
            && let Some(from) = state.selection_colors.get(idx).cloned()
        {
            replace_selection_color(app, &ids, &from, &color, from.opacity)?;
        }
        return Ok(true);
    }
    if let Some(idx_s) = id.strip_prefix("sel-color-opacity:") {
        if let (Ok(idx), Some(val)) = (idx_s.parse::<usize>(), typed(text, ""))
            && let Some(from) = state.selection_colors.get(idx).cloned()
        {
            let opacity = core_editor::panel::clamp_number_value(val, 0.0, 100.0) / 100.0;
            replace_selection_color(app, &ids, &from, &from.color, opacity)?;
        }
        return Ok(true);
    }
    if let Some(rest) = id.strip_prefix("grid-track:") {
        let Some((axis, idx_s)) = rest.split_once(':') else {
            return Ok(true);
        };
        let Ok(idx) = idx_s.parse::<usize>() else {
            return Ok(true);
        };
        let Some(val) = typed(text, "") else {
            return Ok(true);
        };
        let Some(node) = app.document.graph().node(&first_id).cloned() else {
            return Ok(true);
        };
        let mut list = if axis == "col" {
            node.grid_template_columns
                .value()
                .cloned()
                .unwrap_or_default()
        } else {
            node.grid_template_rows.value().cloned().unwrap_or_default()
        };
        if let Some(t) = list.get_mut(idx) {
            let min = if t.sizing == GridTrackSizing::Fr {
                1.0
            } else {
                0.0
            };
            t.value = val.max(min);
        }
        let field = if axis == "col" {
            NodeField::Gridtemplatecolumns(Slot::Value(list))
        } else {
            NodeField::Gridtemplaterows(Slot::Value(list))
        };
        let App {
            document, editor, ..
        } = app;
        editor.update_node_with_undo(
            document.graph_mut(),
            &first_id,
            &NodePatch(vec![field]),
            JsString::from("Change grid track"),
        )?;
        return Ok(true);
    }
    if let Some((prefix, idx_s)) = id.split_once(':')
        && prefix.starts_with("eff-")
        && let Ok(idx) = idx_s.parse::<usize>()
    {
        commit_effect_detail(app, &ids, prefix, idx, text)?;
        return Ok(true);
    }
    match id {
        "cross-gap" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &first_id,
                &NodePatch(vec![NodeField::Counteraxisspacing(Slot::Value(v.max(0.0)))]),
                JsString::from("Change cross gap"),
            )?;
            Ok(true)
        }
        "pad-t" | "pad-r" | "pad-b" | "pad-l" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = v.max(0.0);
            let field = match id {
                "pad-t" => NodeField::Paddingtop(Slot::Value(v)),
                "pad-r" => NodeField::Paddingright(Slot::Value(v)),
                "pad-b" => NodeField::Paddingbottom(Slot::Value(v)),
                _ => NodeField::Paddingleft(Slot::Value(v)),
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &first_id,
                &NodePatch(vec![field]),
                JsString::from("Change padding"),
            )?;
            Ok(true)
        }
        "grid-col-gap" | "grid-row-gap" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let field = if id == "grid-col-gap" {
                NodeField::Gridcolumngap(Slot::Value(v.max(0.0)))
            } else {
                NodeField::Gridrowgap(Slot::Value(v.max(0.0)))
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &first_id,
                &NodePatch(vec![field]),
                JsString::from("Change grid gap"),
            )?;
            Ok(true)
        }
        "grid-col-start" | "grid-row-start" | "grid-col-span" | "grid-row-span" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let cur = app
                .document
                .graph()
                .node(&first_id)
                .and_then(|n| n.grid_position.value().and_then(|o| o.clone()))
                .unwrap_or(GridPosition {
                    column: 0.0,
                    row: 0.0,
                    column_span: 1.0,
                    row_span: 1.0,
                });
            let next = match id {
                "grid-col-start" => GridPosition {
                    column: v.max(0.0).round(),
                    ..cur
                },
                "grid-row-start" => GridPosition {
                    row: v.max(0.0).round(),
                    ..cur
                },
                "grid-col-span" => GridPosition {
                    column_span: v.max(1.0).round(),
                    ..cur
                },
                _ => GridPosition {
                    row_span: v.max(1.0).round(),
                    ..cur
                },
            };
            let App {
                document, editor, ..
            } = app;
            editor.set_grid_placement(
                document.graph_mut(),
                &[first_id],
                core_editor::layout::PlacementPatch {
                    column: Some(next.column),
                    row: Some(next.row),
                    column_span: Some(next.column_span),
                    row_span: Some(next.row_span),
                },
            )?;
            Ok(true)
        }
        "min-w" | "max-w" | "min-h" | "max-h" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = Some(v.max(0.0));
            let field = match id {
                "min-w" => NodeField::Minwidth(Slot::Value(v)),
                "max-w" => NodeField::Maxwidth(Slot::Value(v)),
                "min-h" => NodeField::Minheight(Slot::Value(v)),
                _ => NodeField::Maxheight(Slot::Value(v)),
            };
            let App {
                document, editor, ..
            } = app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &first_id,
                &NodePatch(vec![field]),
                JsString::from("Change size limit"),
            )?;
            Ok(true)
        }
        "sel-spacing" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            editor.set_selection_spacing(document.graph_mut(), &ids, v)?;
            Ok(true)
        }
        "point-count" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = core_editor::panel::clamp_number_value(v, 3.0, 60.0).round();
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change point count");
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Pointcount(Slot::Value(v))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "star-ratio" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = core_editor::panel::clamp_number_value(v, 0.0, 100.0) / 100.0;
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change star ratio");
            editor.run_batch(g, &label, |editor, g| {
                for id in &ids {
                    editor.update_node_with_undo(
                        g,
                        id,
                        &NodePatch(vec![NodeField::Starinnerradius(Slot::Value(v))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "arc-start" | "arc-sweep" | "arc-ratio" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change arc");
            editor.run_batch(g, &label, |editor, g| {
                for nid in &ids {
                    let Some(node) = g.node(nid) else { continue };
                    let mut arc =
                        node.arc_data
                            .value()
                            .and_then(|o| o.clone())
                            .unwrap_or(ArcData {
                                starting_angle: 0.0,
                                ending_angle: std::f64::consts::TAU,
                                inner_radius: 0.0,
                            });
                    match id {
                        "arc-start" => {
                            let sweep = arc.ending_angle - arc.starting_angle;
                            arc.starting_angle =
                                core_editor::panel::clamp_number_value(v, -360.0, 360.0)
                                    .to_radians();
                            arc.ending_angle = arc.starting_angle + sweep;
                        }
                        "arc-sweep" => {
                            let sweep = core_editor::panel::clamp_number_value(v, -100.0, 100.0)
                                / 100.0
                                * std::f64::consts::TAU;
                            arc.ending_angle = arc.starting_angle + sweep;
                        }
                        _ => {
                            arc.inner_radius =
                                core_editor::panel::clamp_number_value(v, 0.0, 100.0) / 100.0;
                        }
                    }
                    editor.update_node_with_undo(
                        g,
                        nid,
                        &NodePatch(vec![
                            NodeField::Arcdata(Slot::Value(Some(arc))),
                            NodeField::Fillgeometry(Slot::Value(Vec::new())),
                            NodeField::Strokegeometry(Slot::Value(Vec::new())),
                        ]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "stroke-top" | "stroke-right" | "stroke-bottom" | "stroke-left" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = v.max(0.0);
            let field = match id {
                "stroke-top" => NodeField::Bordertopweight(Slot::Value(v)),
                "stroke-right" => NodeField::Borderrightweight(Slot::Value(v)),
                "stroke-bottom" => NodeField::Borderbottomweight(Slot::Value(v)),
                _ => NodeField::Borderleftweight(Slot::Value(v)),
            };
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change stroke side weight");
            editor.run_batch(g, &label, |editor, g| {
                for nid in &ids {
                    editor.update_node_with_undo(
                        g,
                        nid,
                        &NodePatch(vec![field.clone()]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "stroke-dash" | "stroke-gap" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = v.max(1.0);
            edit_dash(app, |dash| {
                let (length, gap) = dash.unwrap_or((6.0, 6.0));
                if id == "stroke-dash" {
                    vec![v, gap]
                } else {
                    vec![length, v]
                }
            })?;
            Ok(true)
        }
        "stroke-miter" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = v.max(1.0);
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change miter limit");
            editor.run_batch(g, &label, |editor, g| {
                for nid in &ids {
                    editor.update_node_with_undo(
                        g,
                        nid,
                        &NodePatch(vec![NodeField::Strokemiterlimit(Slot::Value(v))]),
                        label.clone(),
                    )?;
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-max-lines" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = v.max(1.0).round();
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change maximum lines");
            editor.run_batch(g, &label, |editor, g| {
                for nid in &text_ids {
                    if g.node(nid).is_some() {
                        editor.update_node_with_undo(
                            g,
                            nid,
                            &NodePatch(vec![NodeField::Maxlines(Slot::Value(Some(v)))]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        "text-list-spacing" | "text-paragraph-spacing" | "text-paragraph-indent" => {
            let Some(v) = typed(text, "") else {
                return Ok(true);
            };
            let v = v.max(0.0);
            let field = match id {
                "text-list-spacing" => NodeField::Listspacing(Slot::Value(v)),
                "text-paragraph-spacing" => NodeField::Paragraphspacing(Slot::Value(v)),
                _ => NodeField::Paragraphindent(Slot::Value(v)),
            };
            let App {
                document, editor, ..
            } = app;
            let g = document.graph_mut();
            let label = JsString::from("Change paragraph spacing");
            editor.run_batch(g, &label, |editor, g| {
                for nid in &text_ids {
                    if g.node(nid).is_some() {
                        editor.update_node_with_undo(
                            g,
                            nid,
                            &NodePatch(vec![field.clone()]),
                            label.clone(),
                        )?;
                    }
                }
                Ok(())
            })?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Changes the first stroke's dash pattern on every selected layer; `next` reads its dash and gap,
/// or `None` for a solid line (`dashState`).
fn edit_dash(app: &mut App, next: impl Fn(&Option<(f64, f64)>) -> Vec<f64>) -> Result<(), String> {
    let ids = app.editor.state.selected_ids.clone();
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    let label = JsString::from("Change strokes");
    editor.run_batch(g, &label, |editor, g| {
        for id in &ids {
            let Some(mut strokes) = g.node(id).and_then(|n| n.strokes.value().cloned()) else {
                continue;
            };
            let Some(stroke) = strokes.first_mut() else {
                continue;
            };
            let dash = stroke.dash_pattern.value().and_then(|pattern| {
                let dash = *pattern.first()?;
                Some((dash, pattern.get(1).copied().unwrap_or(dash)))
            });
            stroke.dash_pattern = Field::Value(next(&dash));
            editor.update_node_with_undo(
                g,
                id,
                &NodePatch(vec![NodeField::Strokes(Slot::Value(strokes))]),
                label.clone(),
            )?;
        }
        Ok(())
    })
}

fn commit_effect_detail(
    app: &mut App,
    ids: &[JsString],
    prefix: &str,
    idx: usize,
    text: &str,
) -> Result<(), String> {
    let label = JsString::from("Change effect");
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    editor.run_batch(g, &label, |editor, g| {
        for nid in ids {
            let Some(mut list) = g.node(nid).and_then(|n| n.effects.value().cloned()) else {
                continue;
            };
            let Some(eff) = list.get_mut(idx) else {
                continue;
            };
            match (prefix, eff) {
                ("eff-x", Effect::ShadowEffect(s)) => {
                    if let Some(v) = typed(text, "") {
                        s.offset.x = v;
                    }
                }
                ("eff-y", Effect::ShadowEffect(s)) => {
                    if let Some(v) = typed(text, "") {
                        s.offset.y = v;
                    }
                }
                ("eff-radius", Effect::ShadowEffect(s)) => {
                    if let Some(v) = typed(text, "") {
                        s.radius = v.max(0.0);
                    }
                }
                ("eff-spread", Effect::ShadowEffect(s)) => {
                    if let Some(v) = typed(text, "") {
                        s.spread = v;
                    }
                }
                ("eff-hex", Effect::ShadowEffect(s)) => {
                    if let Some(c) = super::panels::parse_hex(text) {
                        s.color.r = c.r;
                        s.color.g = c.g;
                        s.color.b = c.b;
                    }
                }
                ("eff-opacity", Effect::ShadowEffect(s)) => {
                    if let Some(v) = typed(text, "") {
                        s.color.a = core_editor::panel::clamp_number_value(v, 0.0, 100.0) / 100.0;
                    }
                }
                (_, Effect::NoiseEffect(n)) => {
                    let color = super::panels::parse_hex(text);
                    let value = typed(text, "");
                    let unit = value.map(|v| v.clamp(0.0, 100.0) / 100.0);
                    match prefix {
                        "eff-size" => {
                            let Some(v) = value else { continue };
                            let side = v.clamp(0.0, 100.0);
                            n.noise.noise_size = Vector { x: side, y: side };
                        }
                        "eff-density" => {
                            let Some(v) = unit else { continue };
                            n.noise.density = v;
                        }
                        "eff-noise-opacity" => {
                            let Some(v) = unit else { continue };
                            n.noise.opacity = Field::Value(v);
                            n.noise.key_order.saw("opacity");
                        }
                        "eff-hex" => {
                            let Some(c) = color else { continue };
                            n.color = Color { a: n.color.a, ..c };
                        }
                        "eff-opacity" => {
                            let Some(v) = unit else { continue };
                            n.color.a = v;
                        }
                        "eff-hex2" | "eff-opacity2" => {
                            let own = n
                                .noise
                                .secondary_color
                                .value()
                                .cloned()
                                .unwrap_or_else(|| n.color.clone());
                            let next = match (prefix, color, unit) {
                                ("eff-hex2", Some(c), _) => Color { a: own.a, ..c },
                                ("eff-opacity2", _, Some(v)) => Color { a: v, ..own },
                                _ => continue,
                            };
                            n.noise.secondary_color = Field::Value(next);
                            n.noise.key_order.saw("secondaryColor");
                        }
                        _ => continue,
                    }
                }
                (_, Effect::TextureEffect(t)) => {
                    let Some(v) = typed(text, "").map(|v| v.clamp(0.0, 100.0)) else {
                        continue;
                    };
                    match prefix {
                        "eff-size" => t.texture.noise_size = Vector { x: v, y: v },
                        "eff-radius" => t.radius = v,
                        _ => continue,
                    }
                }
                _ => continue,
            }
            editor.update_node_with_undo(
                g,
                nid,
                &NodePatch(vec![NodeField::Effects(Slot::Value(list))]),
                label.clone(),
            )?;
        }
        Ok(())
    })
}

/// `replaceSelectionColor(graph, ids, from, to)`: the change of each layer whose paints use a colour.
pub(super) fn selection_color_updates(
    graph: &Graph,
    ids: &[JsString],
    from: &SelColor,
    to_color: &Color,
    to_opacity: f64,
) -> Vec<(JsString, NodePatch)> {
    let mut updates: Vec<(JsString, NodePatch)> = Vec::new();
    each_sel_node(graph, ids, &mut |node| {
        let mut fields = Vec::new();
        if let Some(fills) = node.fills.value() {
            let mut next = fills.clone();
            let mut changed = false;
            for (i, p) in next.iter_mut().enumerate() {
                if p.type_.as_str() == "SOLID"
                    && p.visible
                    && !is_bound(node, &format!("fills/{i}/color"))
                    && sel_color_key(&p.color, p.opacity * p.color.a) == from.key
                {
                    p.color = Color {
                        r: to_color.r,
                        g: to_color.g,
                        b: to_color.b,
                        a: 1.0,
                    };
                    p.opacity = to_opacity;
                    changed = true;
                }
            }
            if changed {
                fields.push(NodeField::Fills(Slot::Value(next)));
            }
        }
        if let Some(strokes) = node.strokes.value() {
            let mut next = strokes.clone();
            let mut changed = false;
            for (i, p) in next.iter_mut().enumerate() {
                if p.type_.as_str() == "SOLID"
                    && p.visible
                    && !is_bound(node, &format!("strokes/{i}/color"))
                    && sel_color_key(&p.color, p.opacity * p.color.a) == from.key
                {
                    p.color = Color {
                        r: to_color.r,
                        g: to_color.g,
                        b: to_color.b,
                        a: 1.0,
                    };
                    p.opacity = to_opacity;
                    changed = true;
                }
            }
            if changed {
                fields.push(NodeField::Strokes(Slot::Value(next)));
            }
        }
        if !fields.is_empty() {
            updates.push((node_id(node), NodePatch(fields)));
        }
    });
    updates
}

pub(super) fn replace_selection_color(
    app: &mut App,
    ids: &[JsString],
    from: &SelColor,
    to_color: &Color,
    to_opacity: f64,
) -> Result<(), String> {
    let updates = selection_color_updates(app.document.graph(), ids, from, to_color, to_opacity);
    if updates.is_empty() {
        return Ok(());
    }
    let label = JsString::from("Change selection color");
    let App {
        document, editor, ..
    } = app;
    let g = document.graph_mut();
    editor.run_batch(g, &label, |editor, g| {
        for (nid, patch) in &updates {
            editor.update_node_with_undo(g, nid, patch, label.clone())?;
        }
        Ok(())
    })
}
