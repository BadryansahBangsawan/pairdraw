//! The selection as Pairdraw's own look draws it (`docs/specs/pairdraw-redesign.fig`), instead of the ported
//! one: an outline along the layer's own corners, the logo's square node at each corner, its round anchor at the
//! corner a person holds, and the size in a pill. Only a `SelectionTheme` with a `look` draws it. Every size is in
//! screen pixels.

use scene_graph::matrix::Mat3;
use scene_graph::types::SceneNode;
use skia_safe::{Canvas, Color4f, Paint, PaintStyle, RRect, Rect, Vector};

use crate::SkiaState;
use crate::overlays::text::measure_label_text;

/// The outline lies outside the layer, with a thinner line of the panel's colour around it so that it shows on
/// a dark layer too.
const OUTLINE: f64 = 2.0;
const HALO: f64 = 1.5;
/// The node: its side, its corner and its edge, which lies inside.
const NODE_SIDE: f64 = 12.0;
const NODE_CORNER: f64 = 2.0;
const NODE_EDGE: f64 = 3.0;
/// The anchor and the white around it.
const ANCHOR_RADIUS: f64 = 9.0;
const ANCHOR_EDGE: f64 = 2.0;
const PILL_HEIGHT: f64 = 26.0;
const PILL_PADDING: f64 = 12.0;
const PILL_GAP: f64 = 14.0;
const PILL_FONT_SIZE: f32 = 12.0;

fn fill(color: Color4f) -> Paint {
    let mut paint = Paint::new(color, None);
    paint.set_anti_alias(true);
    paint
}

fn stroke(color: Color4f, width: f64) -> Paint {
    let mut paint = fill(color);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width as f32);
    paint
}

/// The outline around a layer's box `width` by `height`, in its own coordinates; `radii` are its corners from the
/// top left one clockwise.
pub fn draw_outline(state: &SkiaState, canvas: &Canvas, width: f64, height: f64, radii: [f64; 4]) {
    let pixel = 1.0 / state.zoom;
    for (color, line, away) in [
        (state.selection_foreground(), HALO, OUTLINE + HALO / 2.0),
        (state.sel_color(1.0), OUTLINE, OUTLINE / 2.0),
    ] {
        let away = away * pixel;
        let rect = Rect::new(
            -away as f32,
            -away as f32,
            (width + away) as f32,
            (height + away) as f32,
        );
        let corners = radii.map(|radius| {
            let radius = if radius > 0.0 { radius + away } else { 0.0 };
            Vector::new(radius as f32, radius as f32)
        });
        canvas.draw_rrect(
            RRect::new_rect_radii(rect, &corners),
            &stroke(color, line * pixel),
        );
    }
}

/// The corners of a layer that are round, held to half its shorter side; an ellipse and a polygon have a square box.
pub fn outline_radii(node: &SceneNode) -> [f64; 4] {
    let round = matches!(
        node.type_.value().map(|kind| kind.as_str()),
        Some("RECTANGLE" | "FRAME" | "COMPONENT" | "COMPONENT_SET" | "INSTANCE" | "SECTION")
    );
    if !round {
        return [0.0; 4];
    }
    let most = scene_graph::scene::values::num(&node.width)
        .min(scene_graph::scene::values::num(&node.height))
        / 2.0;
    crate::overlays::shape_handles::corner_radii(node)
        .map(|(_, radius)| radius.clamp(0.0, most.max(0.0)))
}

/// A node at each point, the anchor instead at the one nearest to `held`. The points and `held` are in screen pixels;
/// `matrix` turns the nodes with the layer.
pub fn draw_nodes(
    state: &SkiaState,
    canvas: &Canvas,
    points: &[(f64, f64); 4],
    matrix: &Mat3,
    held: Option<(f64, f64)>,
) {
    let held = held.and_then(|at| nearest(points, at));
    let turn = matrix[3].atan2(matrix[0]).to_degrees();
    for (index, &(x, y)) in points.iter().enumerate() {
        if held != Some(index) {
            draw_node(state, canvas, x, y, turn);
        }
    }
    if let Some((x, y)) = held.and_then(|index| points.get(index).copied()) {
        let center = (x as f32, y as f32);
        let paper = Color4f::new(1.0, 1.0, 1.0, 1.0);
        canvas.draw_circle(center, (ANCHOR_RADIUS + ANCHOR_EDGE) as f32, &fill(paper));
        canvas.draw_circle(center, ANCHOR_RADIUS as f32, &fill(state.accent_color(1.0)));
    }
}

fn draw_node(state: &SkiaState, canvas: &Canvas, x: f64, y: f64, turn: f64) {
    let square = |side: f64, corner: f64| {
        let half = (side / 2.0) as f32;
        RRect::new_rect_xy(
            Rect::new(-half, -half, half, half),
            corner as f32,
            corner as f32,
        )
    };
    canvas.save();
    canvas.translate((x as f32, y as f32));
    canvas.rotate(turn as f32, None);
    canvas.draw_rrect(square(NODE_SIDE, NODE_CORNER), &fill(state.sel_color(1.0)));
    canvas.draw_rrect(
        square(NODE_SIDE - 2.0 * NODE_EDGE, 0.0),
        &fill(state.selection_foreground()),
    );
    canvas.restore();
}

/// Which of `points` is nearest to `at`.
fn nearest(points: &[(f64, f64); 4], at: (f64, f64)) -> Option<usize> {
    let away = |point: &(f64, f64)| (point.0 - at.0).hypot(point.1 - at.1);
    points
        .iter()
        .enumerate()
        .min_by(|a, b| away(a.1).total_cmp(&away(b.1)))
        .map(|(index, _)| index)
}

/// The size under the selection, centred at `x`, `y` being the selection's lower edge.
pub fn draw_pill(state: &SkiaState, canvas: &Canvas, text: &str, x: f64, y: f64) {
    let Some(mut font) = crate::overlays::text::value_font(state) else {
        return;
    };
    font.set_size(PILL_FONT_SIZE);
    let wide = measure_label_text(&font, text);
    let left = x - wide / 2.0 - PILL_PADDING;
    let top = y + PILL_GAP;
    let plate = Rect::from_xywh(
        left as f32,
        top as f32,
        (wide + 2.0 * PILL_PADDING) as f32,
        PILL_HEIGHT as f32,
    );
    let round = (PILL_HEIGHT / 2.0) as f32;
    canvas.draw_rrect(
        RRect::new_rect_xy(plate, round, round),
        &fill(state.sel_color(1.0)),
    );
    let (_, metrics) = font.metrics();
    let baseline = top + PILL_HEIGHT / 2.0 + f64::from(metrics.cap_height) / 2.0;
    crate::overlays::text::draw_text(
        canvas,
        text,
        left + PILL_PADDING,
        baseline,
        &fill(state.selection_foreground()),
        &font,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SelectionLook, SelectionTheme};
    use scene_graph::types::Color;

    const INK: [u8; 3] = [20, 21, 18];
    const PANEL: [u8; 3] = [255, 255, 255];
    const ACCENT: [u8; 3] = [255, 91, 46];

    fn color([r, g, b]: [u8; 3]) -> Color {
        Color {
            r: f64::from(r) / 255.0,
            g: f64::from(g) / 255.0,
            b: f64::from(b) / 255.0,
            a: 1.0,
        }
    }

    fn state(zoom: f64) -> SkiaState {
        let mut state = SkiaState::new();
        state.zoom = zoom;
        state.selection_theme = SelectionTheme {
            color: color(INK),
            foreground: color(PANEL),
            look: Some(SelectionLook {
                accent: color(ACCENT),
                on_dark: (color(PANEL), color(INK)),
            }),
        };
        state
    }

    /// The colour at a point of a 100 px picture on grey.
    fn pixel(draw: impl FnOnce(&Canvas), x: i32, y: i32) -> [u8; 3] {
        let mut surface = skia_safe::surfaces::raster_n32_premul((100, 100)).expect("surface");
        surface.canvas().clear(skia_safe::Color::GRAY);
        draw(surface.canvas());
        let color = surface.peek_pixels().expect("pixels").get_color((x, y));
        [color.r(), color.g(), color.b()]
    }

    #[test]
    fn a_corner_shows_a_node_and_the_held_one_an_anchor() {
        let state = state(1.0);
        let points = [(20.0, 20.0), (80.0, 20.0), (80.0, 80.0), (20.0, 80.0)];
        let level = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let at = |held, x, y| {
            pixel(
                |canvas| draw_nodes(&state, canvas, &points, &level, held),
                x,
                y,
            )
        };
        assert_eq!(at(None, 80, 80), PANEL, "the middle of a node");
        assert_eq!(at(None, 75, 80), INK, "its edge");
        let held = Some((90.0, 95.0));
        assert_eq!(
            at(held, 80, 80),
            ACCENT,
            "the corner nearest to the pointer"
        );
        assert_eq!(at(held, 70, 80), PANEL, "the white around the anchor");
        assert_eq!(at(held, 20, 20), PANEL, "the others stay nodes");
    }

    #[test]
    fn the_page_decides_the_ink() {
        let theme = state(1.0).selection_theme;
        assert_eq!(theme.clone().on_page(&color([245, 245, 245])), theme);
        let dark = theme.on_page(&color([18, 19, 16]));
        assert_eq!((dark.color, dark.foreground), (color(PANEL), color(INK)));
        // The ported look never changes.
        let ported = SelectionTheme::default();
        assert_eq!(ported.clone().on_page(&color([0, 0, 0])), ported);
    }

    #[test]
    fn the_outline_lies_outside_the_layer_at_any_zoom() {
        for zoom in [1.0, 2.0] {
            let state = state(zoom);
            let side = 40.0 / zoom;
            let at = |x| {
                pixel(
                    |canvas| {
                        canvas.translate((20.0, 20.0));
                        canvas.scale((zoom as f32, zoom as f32));
                        draw_outline(&state, canvas, side, side, [0.0; 4]);
                    },
                    x,
                    40,
                )
            };
            assert_eq!(at(20), [136, 136, 136], "the layer itself is free");
            assert_eq!(at(19), INK);
            assert_eq!(at(18), INK);
            assert_eq!(at(17), PANEL, "the halo");
            assert_eq!(at(15), [136, 136, 136]);
        }
    }
}
