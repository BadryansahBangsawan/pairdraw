//! `canvas/labels/layout.ts`: where a label's box and text go, and how wide its text may get.

use scene_graph::types::SceneNode;
use skia_safe::Rect;

pub const FRAME_TITLE_PARENT_TYPES: [&str; 2] = ["CANVAS", "SECTION"];

/// `LABEL_FONT_SIZE` (`core/src/constants.ts:65`).
pub const LABEL_FONT_SIZE: f64 = 11.0;
/// `LABEL_OFFSET_Y` (:73).
pub const LABEL_OFFSET_Y: f64 = 8.0;
/// `SECTION_TITLE_HEIGHT` (:112).
pub const SECTION_TITLE_HEIGHT: f64 = 24.0;
/// `SECTION_TITLE_PADDING_X` (:113).
pub const SECTION_TITLE_PADDING_X: f64 = 6.0;
/// `SECTION_TITLE_FONT_SIZE` (:115).
pub const SECTION_TITLE_FONT_SIZE: f64 = 11.0;
/// `SECTION_TITLE_GAP` (:124).
pub const SECTION_TITLE_GAP: f64 = 6.0;
/// `COMPONENT_LABEL_FONT_SIZE` (:128).
pub const COMPONENT_LABEL_FONT_SIZE: f64 = 11.0;
/// `COMPONENT_LABEL_GAP` (:129).
pub const COMPONENT_LABEL_GAP: f64 = 6.0;
/// `COMPONENT_LABEL_ICON_SIZE` (:130).
pub const COMPONENT_LABEL_ICON_SIZE: f64 = 10.0;
/// `COMPONENT_LABEL_ICON_GAP` (:131).
pub const COMPONENT_LABEL_ICON_GAP: f64 = 4.0;

/// How far, in screen pixels, a label can reach outside the node it names.
pub const LABEL_REACH: f64 =
    if LABEL_OFFSET_Y + LABEL_FONT_SIZE > SECTION_TITLE_HEIGHT + SECTION_TITLE_GAP {
        LABEL_OFFSET_Y + LABEL_FONT_SIZE
    } else {
        SECTION_TITLE_HEIGHT + SECTION_TITLE_GAP
    };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    Section,
    Component,
    Frame,
}

/// `LabelTextMetrics`: the laid-out text's width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelTextMetrics {
    pub width: f64,
    pub height: f64,
}

/// `LabelLayout` (`layout.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct LabelLayout {
    pub kind: LabelKind,
    pub bounds: Rect,
    pub text: (f64, f64),
    pub icon: Option<Rect>,
    pub font_size: f64,
    pub font_weight: f64,
    pub max_text_width: f64,
}

/// `PillLayout` (`layout.ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct PillLayout {
    pub bounds: Rect,
    pub text: (f64, f64),
    pub max_text_width: f64,
}

/// `hasFrameTitle(node, parentType)` (`layout.ts:26`).
pub fn has_frame_title(node: &SceneNode, parent_type: Option<&str>) -> bool {
    node.type_.value().map(|kind| kind.as_str()) == Some("FRAME")
        && parent_type.is_none_or(|kind| FRAME_TITLE_PARENT_TYPES.contains(&kind))
        && scene_graph::scene::icons::read_icon(node).is_none()
}

/// `pillLayout(x, y, width, metrics, before, after)` (`layout.ts:54`).
pub fn pill_layout(
    x: f64,
    y: f64,
    width: f64,
    metrics: Option<LabelTextMetrics>,
    before: f64,
    after: f64,
) -> Option<PillLayout> {
    if width <= 0.0 {
        return None;
    }
    let chrome = SECTION_TITLE_PADDING_X * 2.0 + before + after;
    let text_width = metrics.map_or(width, |metrics| metrics.width);
    Some(PillLayout {
        bounds: Rect::new(
            x as f32,
            y as f32,
            (x + (text_width + chrome).min(width)) as f32,
            (y + SECTION_TITLE_HEIGHT) as f32,
        ),
        text: (
            x + SECTION_TITLE_PADDING_X + before,
            y + (SECTION_TITLE_HEIGHT - metrics.map_or(SECTION_TITLE_FONT_SIZE, |m| m.height))
                / 2.0,
        ),
        max_text_width: 1.0f64.max(width - chrome),
    })
}

/// `sectionLabelLayout(screenWidth, inside, metrics)` (`layout.ts:76`).
fn section_label_layout(
    screen_width: f64,
    inside: bool,
    metrics: Option<LabelTextMetrics>,
) -> Option<LabelLayout> {
    let x = if inside { SECTION_TITLE_GAP } else { 0.0 };
    let y = if inside {
        SECTION_TITLE_GAP
    } else {
        -SECTION_TITLE_HEIGHT - SECTION_TITLE_GAP
    };
    let pill = pill_layout(x, y, screen_width - x, metrics, 0.0, 0.0)?;
    Some(LabelLayout {
        kind: LabelKind::Section,
        bounds: pill.bounds,
        text: pill.text,
        icon: None,
        font_size: SECTION_TITLE_FONT_SIZE,
        font_weight: 600.0,
        max_text_width: pill.max_text_width,
    })
}

/// `labelLayout(kind, screenWidth, inside, metrics)` (`layout.ts:93`).
pub fn label_layout(
    kind: LabelKind,
    screen_width: f64,
    inside: bool,
    metrics: Option<LabelTextMetrics>,
) -> Option<LabelLayout> {
    if screen_width <= 0.0 {
        return None;
    }
    if kind == LabelKind::Section {
        return section_label_layout(screen_width, inside, metrics);
    }
    let text_width = metrics.map_or(screen_width, |metrics| metrics.width);
    let component = kind == LabelKind::Component;
    let font_size = if component {
        COMPONENT_LABEL_FONT_SIZE
    } else {
        LABEL_FONT_SIZE
    };
    let text_x = if component {
        COMPONENT_LABEL_ICON_SIZE + COMPONENT_LABEL_ICON_GAP
    } else {
        0.0
    };
    let max_text_width = screen_width - text_x;
    if max_text_width <= 0.0 {
        return None;
    }
    let outside_y = if component {
        -COMPONENT_LABEL_GAP - font_size
    } else {
        -LABEL_OFFSET_Y - font_size
    };
    let text_y = if component && inside {
        COMPONENT_LABEL_GAP
    } else {
        outside_y
    };
    let icon = component.then(|| {
        Rect::new(
            0.0,
            (text_y + font_size * 0.25) as f32,
            COMPONENT_LABEL_ICON_SIZE as f32,
            (text_y + font_size * 0.25 + COMPONENT_LABEL_ICON_SIZE) as f32,
        )
    });
    let height = metrics.map_or(font_size, |metrics| metrics.height);
    let height = icon.map_or(height, |icon| height.max(icon.bottom as f64 - text_y));
    Some(LabelLayout {
        kind,
        bounds: Rect::new(
            0.0,
            text_y as f32,
            (text_x + text_width).min(screen_width) as f32,
            (text_y + height) as f32,
        ),
        text: (text_x, text_y),
        icon,
        font_size,
        font_weight: 400.0,
        max_text_width,
    })
}

/// `labelViewport(viewport, zoom)` (`layout.ts:150`): the viewport widened by `LABEL_REACH`.
pub fn label_viewport(viewport: crate::Viewport, zoom: f64) -> crate::Viewport {
    let reach = LABEL_REACH / zoom;
    crate::Viewport {
        x: viewport.x - reach,
        y: viewport.y - reach,
        w: viewport.w + reach * 2.0,
        h: viewport.h + reach * 2.0,
    }
}
