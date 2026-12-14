//! `canvas/labels/status.ts`: a section's status pill beside its title and the status dot a frame
//! or component shows after its name. ADR-007 defers the statuses UI, not the drawing: a document
//! that holds status data still renders it.

use scene_graph::matrix::map_point;
use scene_graph::types::{Color, JsString};
use skia_safe::{Canvas, Color4f, RRect, Rect};

use crate::SkiaState;
use crate::labels::layout::{
    LabelTextMetrics, PillLayout, SECTION_TITLE_FONT_SIZE, SECTION_TITLE_PADDING_X, pill_layout,
};
use crate::labels::paragraph::{build_label_paragraph, draw_label_paragraph};

/// Space between a section's title and its status pill, in screen pixels.
pub const PILL_GAP: f64 = 4.0;
/// A frame's or component's status dot: its radius and its gap after the name.
pub const DOT_RADIUS: f64 = 3.5;
const DOT_GAP: f64 = 5.0;
/// `SECTION_TITLE_RADIUS` (`core/src/constants.ts:114`).
pub const SECTION_TITLE_RADIUS: f64 = 5.0;

/// Room a section's title leaves for its status, a compact pill with the dot alone.
pub const SECTION_STATUS_ROOM: f64 = PILL_GAP + SECTION_TITLE_PADDING_X * 2.0 + DOT_RADIUS * 2.0;
/// Room a frame's or component's name leaves for its status dot.
pub const TITLE_STATUS_ROOM: f64 = DOT_GAP + DOT_RADIUS * 2.0;

/// Narrowest a state's name gets before the pill keeps only its dot.
const MIN_NAME_WIDTH: f64 = 16.0;

/// A status label drawn in the last frame, in canvas-element CSS pixels, for hit testing.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedStatusLabel {
    pub node_id: JsString,
    pub rect: Rect,
}

/// A state of the document's workflow, as `shownStatusState` returns it.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusState {
    pub name: String,
    pub color: Color,
}

impl StatusState {
    /// `shownStatusState`: `{ id, name, color }`.
    pub fn from_js_value(value: &js_value::JsValue) -> Option<Self> {
        let json: serde_json::Value =
            serde_json::from_str(&js_value::to_marker_json(value)).ok()?;
        let name = json.get("name")?.as_str()?.to_owned();
        let color = json.get("color")?;
        let channel = |name: &str| color.get(name).and_then(serde_json::Value::as_f64);
        Some(StatusState {
            name,
            color: Color {
                r: channel("r")?,
                g: channel("g")?,
                b: channel("b")?,
                a: channel("a")?,
            },
        })
    }
}

/// `SectionStatusPill`: a section's pill laid out as the title is, and whether it has room for
/// the name.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionStatusPill {
    pub pill: PillLayout,
    pub compact: bool,
}

/// `placeStatusLabel(r, nodeId, matrix, local)` (`status.ts:29`).
pub fn place_status_label(
    state: &mut SkiaState,
    node_id: &JsString,
    matrix: &[f64; 9],
    local: Rect,
) {
    let x = f64::from(local.left);
    let y = f64::from(local.top);
    let right = x + f64::from(local.width());
    let bottom = y + f64::from(local.height());
    let corners = [(x, y), (right, y), (x, bottom), (right, bottom)];
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (corner_x, corner_y) in corners {
        let (mapped_x, mapped_y) = map_point(matrix, corner_x, corner_y);
        min_x = min_x.min(mapped_x);
        min_y = min_y.min(mapped_y);
        max_x = max_x.max(mapped_x);
        max_y = max_y.max(mapped_y);
    }
    state.status_labels.push(PlacedStatusLabel {
        node_id: node_id.clone(),
        rect: Rect::new(min_x as f32, min_y as f32, max_x as f32, max_y as f32),
    });
}

/// `sectionStatusPill(title, screenWidth, metrics)` (`status.ts:86`): the dot and the state's
/// name, padded like the title, or the dot alone when no name fits.
pub fn section_status_pill(
    title: Rect,
    screen_width: f64,
    metrics: Option<LabelTextMetrics>,
) -> Option<SectionStatusPill> {
    let x = f64::from(title.left) + f64::from(title.width()) + PILL_GAP;
    let y = f64::from(title.top);
    let width = screen_width - x;
    if let Some(full) = pill_layout(x, y, width, metrics, DOT_RADIUS * 2.0 + DOT_GAP, 0.0)
        && full.max_text_width >= MIN_NAME_WIDTH
    {
        return Some(SectionStatusPill {
            pill: full,
            compact: false,
        });
    }
    let no_text = LabelTextMetrics {
        width: 0.0,
        height: SECTION_TITLE_FONT_SIZE,
    };
    let compact = pill_layout(x, y, width, Some(no_text), DOT_RADIUS * 2.0, 0.0)?;
    if f64::from(compact.bounds.width()) < SECTION_TITLE_PADDING_X * 2.0 + DOT_RADIUS * 2.0 {
        return None;
    }
    Some(SectionStatusPill {
        pill: compact,
        compact: true,
    })
}

/// `statusDotCenter(textX, textY, textWidth, fontSize, screenWidth)` (`status.ts:112`).
pub fn status_dot_center(
    text_x: f64,
    text_y: f64,
    text_width: f64,
    font_size: f64,
    screen_width: f64,
) -> Option<(f64, f64)> {
    let x = text_x + text_width + DOT_GAP + DOT_RADIUS;
    if x + DOT_RADIUS > screen_width {
        return None;
    }
    Some((x, text_y + font_size / 2.0 + 1.0))
}

/// `statusDotHitRect(center)` (`status.ts:123`): the area a click on a dot takes.
pub fn status_dot_hit_rect(center: (f64, f64)) -> Rect {
    let reach = DOT_RADIUS + 3.0;
    Rect::new(
        (center.0 - reach) as f32,
        (center.1 - reach) as f32,
        (center.0 + reach) as f32,
        (center.1 + reach) as f32,
    )
}

/// The title's own look, which the pill beside it shares.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionTitleColors {
    pub background: Color,
    pub foreground: Color4f,
    pub border: Color4f,
}

/// `drawSectionStatus(r, canvas, provider, label, title, colors, screenWidth, place)`
/// (`status.ts:131`): the pill in the title's space, with a dot in the state's color.
#[expect(
    clippy::too_many_arguments,
    reason = "the TS drawSectionStatus takes the same inputs"
)]
pub fn draw_section_status(
    state: &mut SkiaState,
    canvas: &Canvas,
    host: &core_font_host::FontHost,
    label: &StatusState,
    title: Rect,
    colors: &SectionTitleColors,
    screen_width: f64,
    node_id: &JsString,
    matrix: &[f64; 9],
) {
    let Some(widest) = section_status_pill(title, screen_width, None) else {
        return;
    };
    if widest.compact {
        draw_pill(state, canvas, label, &widest, colors, None, node_id, matrix);
        return;
    }
    let units: Vec<u16> = label.name.encode_utf16().collect();
    let Ok(text) = build_label_paragraph(
        host.faces(),
        &units,
        SECTION_TITLE_FONT_SIZE,
        widest.pill.max_text_width,
        colors.foreground,
        600.0,
    ) else {
        return;
    };
    let metrics = LabelTextMetrics {
        width: text.width,
        height: text.height,
    };
    if let Some(pill) = section_status_pill(title, screen_width, Some(metrics)) {
        draw_pill(
            state,
            canvas,
            label,
            &pill,
            colors,
            Some(&text.paragraph),
            node_id,
            matrix,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "the TS draw callback takes the same inputs"
)]
fn draw_pill(
    state: &mut SkiaState,
    canvas: &Canvas,
    label: &StatusState,
    pill: &SectionStatusPill,
    colors: &SectionTitleColors,
    paragraph: Option<&skia_safe::textlayout::Paragraph>,
    node_id: &JsString,
    matrix: &[f64; 9],
) {
    let bounds = pill.pill.bounds;
    place_status_label(state, node_id, matrix, bounds);
    let x = f64::from(bounds.left);
    let y = f64::from(bounds.top);
    let width = f64::from(bounds.width());
    let height = f64::from(bounds.height());
    let shape = RRect::new_rect_xy(
        Rect::new(x as f32, y as f32, (x + width) as f32, (y + height) as f32),
        SECTION_TITLE_RADIUS as f32,
        SECTION_TITLE_RADIUS as f32,
    );
    let background = colors.background.clone();
    state.paints.aux_fill.set_color4f(
        Color4f::new(
            background.r as f32,
            background.g as f32,
            background.b as f32,
            background.a as f32,
        ),
        None,
    );
    canvas.draw_rrect(shape, &state.paints.aux_fill);
    state.paints.aux_stroke.set_color4f(colors.border, None);
    state.paints.aux_stroke.set_stroke_width(1.0);
    state.paints.aux_stroke.set_path_effect(None);
    canvas.draw_rrect(shape, &state.paints.aux_stroke);
    state.paints.aux_fill.set_color4f(
        Color4f::new(
            label.color.r as f32,
            label.color.g as f32,
            label.color.b as f32,
            1.0,
        ),
        None,
    );
    canvas.draw_circle(
        (
            (x + SECTION_TITLE_PADDING_X + DOT_RADIUS) as f32,
            (y + height / 2.0) as f32,
        ),
        DOT_RADIUS as f32,
        &state.paints.aux_fill,
    );
    if let Some(paragraph) = paragraph {
        draw_label_paragraph(paragraph, canvas, pill.pill.text.0, pill.pill.text.1);
    }
}

/// `drawStatusDot(r, canvas, label, center)` (`status.ts:188`).
pub fn draw_status_dot(
    state: &mut SkiaState,
    canvas: &Canvas,
    label: &StatusState,
    center: (f64, f64),
) {
    state.paints.aux_fill.set_color4f(
        Color4f::new(
            label.color.r as f32,
            label.color.g as f32,
            label.color.b as f32,
            1.0,
        ),
        None,
    );
    canvas.draw_circle(
        (center.0 as f32, center.1 as f32),
        DOT_RADIUS as f32,
        &state.paints.aux_fill,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(x: f64, y: f64, width: f64) -> Rect {
        Rect::new(x as f32, y as f32, (x + width) as f32, (y + 24.0) as f32)
    }

    #[test]
    fn a_wide_screen_keeps_the_name() {
        let pill = section_status_pill(title(0.0, 0.0, 100.0), 600.0, None).expect("a pill fits");
        assert!(!pill.compact);
        // x = 0 + 100 + 4; the text starts after the padding and the 12px dot room.
        assert_eq!(pill.pill.text.0, 104.0 + SECTION_TITLE_PADDING_X + 12.0);
        assert_eq!(pill.pill.max_text_width, 600.0 - 104.0 - (12.0 + 12.0));
    }

    #[test]
    fn a_narrow_screen_keeps_the_dot_alone() {
        // 40px of room: the name would have 16px at most, so the pill is compact.
        let pill = section_status_pill(title(0.0, 0.0, 0.0), 40.0, None).expect("a dot fits");
        assert!(pill.compact);
        assert_eq!(f64::from(pill.pill.bounds.width()), 12.0 + 7.0);
    }

    #[test]
    fn no_room_means_no_pill() {
        assert!(section_status_pill(title(0.0, 0.0, 0.0), 15.0, None).is_none());
    }

    #[test]
    fn a_dot_past_the_screen_edge_is_dropped() {
        assert_eq!(
            status_dot_center(0.0, 0.0, 10.0, 11.0, 100.0),
            Some((18.5, 6.5))
        );
        assert!(status_dot_center(90.0, 0.0, 0.0, 11.0, 100.0).is_none());
    }

    #[test]
    fn a_dot_hit_rect_reaches_six_and_a_half_pixels() {
        let rect = status_dot_hit_rect((20.0, 30.0));
        assert_eq!(rect, Rect::new(13.5, 23.5, 26.5, 36.5));
    }
}
