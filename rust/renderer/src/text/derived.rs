//! `canvas/text/derived.ts`: Figma's saved glyph outlines (missing-font and path-text fidelity).

use canvas_pure::text::snap_derived_glyph_baseline;
use core_font_host::Faces;
use scene_graph::types::{DerivedTextGlyph, Fill, SceneNode, Stroke};
use skia_safe::paint::{Cap, Join, Style};
use skia_safe::{Canvas, Matrix, Paint, Path, PathBuilder, Point};

use crate::SkiaState;
use crate::strokes::{StrokeOptions, make_stroked};
use crate::text::decorations::{
    DecoratedGlyph, Ink, draw_text_decorations, has_decoration, text_decoration_rects,
};

/// `geometryCommandCoordCount`: the coordinates a saved glyph command writes.
fn command_coord_count(command: u8) -> Option<usize> {
    match command {
        0 => Some(0),
        1 | 2 => Some(2),
        3 => Some(4),
        4 => Some(6),
        _ => None,
    }
}

/// A saved glyph's outline, decoded in ems with y up.
pub fn derived_glyph_path(glyph: &DerivedTextGlyph) -> Path {
    let blob = &glyph.commands_blob;
    let mut builder = PathBuilder::new();
    let mut points = [0.0_f64; 6];
    let mut offset = 0usize;
    while offset < blob.len() {
        let command = blob[offset];
        offset += 1;
        let Some(count) = command_coord_count(command) else {
            break;
        };
        // Each coordinate is four bytes.
        if offset + count * 4 > blob.len() {
            break;
        }
        for point in points.iter_mut().take(count) {
            let bytes = [
                blob[offset],
                blob[offset + 1],
                blob[offset + 2],
                blob[offset + 3],
            ];
            *point = f64::from(f32::from_le_bytes(bytes));
            offset += 4;
        }
        match command {
            0 => {
                builder.close();
            }
            1 => {
                builder.move_to(Point::new(points[0] as f32, points[1] as f32));
            }
            2 => {
                builder.line_to(Point::new(points[0] as f32, points[1] as f32));
            }
            3 => {
                builder.quad_to(
                    Point::new(points[0] as f32, points[1] as f32),
                    Point::new(points[2] as f32, points[3] as f32),
                );
            }
            4 => {
                builder.cubic_to(
                    Point::new(points[0] as f32, points[1] as f32),
                    Point::new(points[2] as f32, points[3] as f32),
                    Point::new(points[4] as f32, points[5] as f32),
                );
            }
            _ => break,
        }
    }
    builder.detach()
}

/// `hasRotatedDerivedGlyphs(node)`: whether any saved glyph carries a rotation.
pub fn has_rotated_derived_glyphs(node: &SceneNode) -> bool {
    node.derived_text_glyphs
        .value()
        .and_then(|glyphs| glyphs.as_ref())
        .is_some_and(|glyphs| {
            glyphs
                .iter()
                .any(|glyph| glyph.rotation.value().copied().unwrap_or(0.0) != 0.0)
        })
}

/// `isReflowedPathText(node)`: a resized path text whose glyphs were re-laid along the path.
pub fn is_reflowed_path_text(node: &SceneNode) -> bool {
    let glyphs = node
        .derived_text_glyphs
        .value()
        .and_then(|glyphs| glyphs.as_ref());
    let has_glyphs = glyphs.is_some_and(|glyphs| !glyphs.is_empty());
    has_glyphs
        && node.text_path_box.value().is_some_and(Option::is_some)
        && node
            .stroke_geometry
            .value()
            .is_none_or(|geometry| geometry.is_empty())
        && node.text_path_data.value().is_some_and(Option::is_some)
}

/// `isPathTextWithStrokeGeometry(node)` (`scene.ts:1089`): a path text whose stroke was baked
/// into its own stroke geometry draws that stroke under its fills.
pub fn is_path_text_with_stroke_geometry(node: &SceneNode) -> bool {
    let glyphs = node
        .derived_text_glyphs
        .value()
        .and_then(|glyphs| glyphs.as_ref());
    node.type_
        .value()
        .is_some_and(|kind| kind.as_str() == "TEXT")
        && node.text_path_data.value().is_some_and(Option::is_some)
        && glyphs.is_some_and(|glyphs| !glyphs.is_empty())
        && node
            .stroke_geometry
            .value()
            .is_some_and(|geometry| !geometry.is_empty())
}

fn glyphs_of(node: &SceneNode) -> &[DerivedTextGlyph] {
    node.derived_text_glyphs
        .value()
        .and_then(|glyphs| glyphs.as_deref())
        .unwrap_or(&[])
}

/// `savedTextEligibility(node)`: whether the saved glyphs stand for the text whatever styles it
/// has. Glyphs without a character are list markers in a list, and unknown text otherwise.
fn saved_text_eligibility(node: &SceneNode) -> bool {
    let glyphs = glyphs_of(node);
    let characters_known = glyphs
        .iter()
        .all(|glyph| glyph.first_character.value().is_some());
    let runs = node
        .style_runs
        .value()
        .map_or(&[][..], |runs| runs.as_slice());
    let visible_fills = node
        .fills
        .value()
        .map_or(&[][..], |fills| fills.as_slice())
        .iter()
        .filter(|fill| fill.visible)
        .count();
    runs.is_empty()
        || (visible_fills == 1
            && characters_known
            && runs.iter().all(|run| {
                run.style.fills.value().is_none_or(|fills| {
                    fills.iter().all(|fill| {
                        fill.type_.as_str() == "SOLID"
                            && fill
                                .blend_mode
                                .value()
                                .is_none_or(|mode| mode.as_str() == "NORMAL")
                    })
                })
            }))
}

/// Solid and gradient fills paint saved glyph outlines as they paint shapes; images do not.
fn paints_saved_glyphs(fill: &Fill) -> bool {
    let kind = fill.type_.as_str();
    kind == "SOLID"
        || matches!(
            kind,
            "GRADIENT_LINEAR"
                | "GRADIENT_RADIAL"
                | "GRADIENT_ANGULAR"
                | "GRADIENT_DIAMOND"
                | "GRADIENT_MESH"
        )
}

/// `canDrawSavedText(node, fill)`.
pub fn can_draw_saved_text(node: &SceneNode, fill: Option<&Fill>) -> bool {
    if fill.is_some_and(|fill| !paints_saved_glyphs(fill)) {
        return false;
    }
    saved_text_eligibility(node)
}

/// `drawsSavedText(node)`: every visible fill draws the saved glyphs, or it has none.
pub fn draws_saved_text(node: &SceneNode) -> bool {
    !glyphs_of(node).is_empty()
        && node.fills.value().is_none_or(|fills| {
            fills
                .iter()
                .all(|fill| !fill.visible || paints_saved_glyphs(fill))
        })
        && saved_text_eligibility(node)
}

/// Moves to a saved glyph's pen position: its baseline, resize scale, and rotation.
pub fn apply_glyph_transform(canvas: &Canvas, glyph: &DerivedTextGlyph, glyph_y: f64) {
    canvas.translate(Point::new(glyph.x as f32, glyph_y as f32));
    let scale_x = glyph.scale_x.value().copied().unwrap_or(1.0);
    let scale_y = glyph.scale_y.value().copied().unwrap_or(1.0);
    if scale_x != 1.0 || scale_y != 1.0 {
        canvas.scale((scale_x as f32, scale_y as f32));
    }
    let rotation = glyph.rotation.value().copied().unwrap_or(0.0);
    if rotation != 0.0 {
        let degrees = (-rotation * 180.0 / std::f64::consts::PI) as f32;
        canvas.rotate(degrees, None);
    }
}

fn apply_glyph_em_transform(canvas: &Canvas, glyph: &DerivedTextGlyph, glyph_y: f64) {
    apply_glyph_transform(canvas, glyph, glyph_y);
    canvas.scale((glyph.font_size as f32, -glyph.font_size as f32));
}

/// The outline moved by the transform `apply_glyph_em_transform` applies to the canvas.
fn layer_space_glyph_path(path: &Path, glyph: &DerivedTextGlyph, glyph_y: f64) -> Path {
    let mut matrix = Matrix::translate((glyph.x as f32, glyph_y as f32));
    matrix.post_concat(&Matrix::scale((
        glyph.scale_x.value().copied().unwrap_or(1.0) as f32,
        glyph.scale_y.value().copied().unwrap_or(1.0) as f32,
    )));
    let rotation = glyph.rotation.value().copied().unwrap_or(0.0);
    matrix.post_concat(&Matrix::rotate_deg(
        (-rotation * 180.0 / std::f64::consts::PI) as f32,
    ));
    matrix.post_concat(&Matrix::scale((
        glyph.font_size as f32,
        -glyph.font_size as f32,
    )));
    path.make_transform(&matrix)
}

/// A saved glyph's silhouette: its outline stroked by the weight and unioned with itself.
fn glyph_silhouette(state: &SkiaState, glyph: &DerivedTextGlyph, stroke: &Stroke) -> Path {
    let path = derived_glyph_path(glyph);
    let relative_weight = if glyph.font_size == 0.0 {
        0.0
    } else {
        stroke.weight / glyph.font_size
    };
    let stroked = make_stroked(
        &path,
        &StrokeOptions {
            width: (relative_weight * 2.0) as f32,
            cap: Cap::Round,
            join: Join::Round,
            miter_limit: 4.0,
        },
    );
    let _ = &state.paints;
    let Some(stroked) = stroked else {
        return path;
    };
    match skia_safe::op(&stroked, &path, skia_safe::PathOp::Union) {
        Some(merged) => merged,
        None => path,
    }
}

/// `drawReflowedPathTextSilhouettes`: per-glyph stroke silhouettes under a reflowed path text.
pub fn draw_reflowed_path_text_silhouettes(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    stroke: &Stroke,
    color: &scene_graph::types::Color,
) {
    let glyphs = glyphs_of(node);
    if glyphs.is_empty() || stroke.weight <= 0.0 {
        return;
    }
    let snap = !has_rotated_derived_glyphs(node);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(Style::Fill);
    paint.set_color4f(
        skia_safe::Color4f::new(
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ),
        None,
    );
    paint.set_alpha_f(stroke.opacity as f32);
    for glyph in glyphs {
        if glyph.font_size <= 0.0 {
            continue;
        }
        if glyph
            .emoji_code_points
            .value()
            .is_some_and(|points| !points.is_empty())
        {
            continue;
        }
        let silhouette = glyph_silhouette(state, glyph, stroke);
        let glyph_y = if snap {
            snap_derived_glyph_baseline(glyph.y)
        } else {
            glyph.y
        };
        canvas.save();
        apply_glyph_em_transform(canvas, glyph, glyph_y);
        canvas.draw_path(&silhouette, &paint);
        canvas.restore();
    }
}

/// One glyph's outline in its style run's solid fills, or in the layer's fill paint.
fn draw_glyph_outline(canvas: &Canvas, path: &Path, paint: &Paint, run_fills: Option<&[Fill]>) {
    let Some(run_fills) = run_fills else {
        canvas.draw_path(path, paint);
        return;
    };
    let mut fill_paint = paint.clone();
    for fill in run_fills {
        if !fill.visible || fill.type_.as_str() != "SOLID" {
            continue;
        }
        let color = &fill.color;
        fill_paint.set_color4f(
            skia_safe::Color4f::new(
                color.r as f32,
                color.g as f32,
                color.b as f32,
                (color.a * fill.opacity) as f32,
            ),
            None,
        );
        canvas.draw_path(path, &fill_paint);
    }
}

/// Saved glyphs, whose ink comes from their saved outlines.
fn saved_decorated_glyphs(node: &SceneNode) -> Vec<DecoratedGlyph> {
    glyphs_of(node)
        .iter()
        .enumerate()
        .map(|(index, glyph)| DecoratedGlyph {
            x: glyph.x,
            y: glyph.y,
            first_character: glyph.first_character.value().map(|value| *value as usize),
            advance: glyph.advance.value().copied(),
            scale_x: glyph.scale_x.value().copied(),
            ink: Ink::Saved(index),
        })
        .collect()
}

/// `drawDerivedText(r, canvas, node, fill)`: Figma-baked glyph outlines.
pub fn draw_derived_text(
    state: &mut SkiaState,
    canvas: &Canvas,
    node: &SceneNode,
    fill: Option<&Fill>,
    faces: &Faces,
) -> bool {
    let glyphs = glyphs_of(node);
    if glyphs.is_empty() {
        return false;
    }
    let snap = !has_rotated_derived_glyphs(node);
    let eligible = saved_text_eligibility(node);
    let paints_layer_space = fill.is_some_and(|fill| fill.type_.as_str() != "SOLID");
    let runs = node.style_runs.value().cloned().unwrap_or_default();
    for glyph in glyphs {
        if glyph
            .emoji_code_points
            .value()
            .is_some_and(|points| !points.is_empty())
        {
            continue;
        }
        let glyph_y = if snap {
            snap_derived_glyph_baseline(glyph.y)
        } else {
            glyph.y
        };
        let em_path = derived_glyph_path(glyph);
        let path = if paints_layer_space {
            layer_space_glyph_path(&em_path, glyph, glyph_y)
        } else {
            em_path.clone()
        };
        canvas.save();
        if !paints_layer_space {
            apply_glyph_em_transform(canvas, glyph, glyph_y);
        }
        let character = glyph.first_character.value().map(|value| *value as usize);
        let run_fills = if eligible {
            character.and_then(|character| {
                runs.iter()
                    .find(|run| {
                        character as f64 >= run.start && (character as f64) < run.start + run.length
                    })
                    .and_then(|run| run.style.fills.value())
                    .map(|fills| fills.as_slice())
            })
        } else {
            None
        };
        let paint = state.paints.fill.clone();
        draw_glyph_outline(canvas, &path, &paint, run_fills);
        canvas.restore();
    }
    if snap && has_decoration(node) {
        let glyphs = saved_decorated_glyphs(node);
        let rects = text_decoration_rects(node, &glyphs, faces);
        draw_text_decorations(
            canvas,
            &rects,
            &state.paints.fill,
            state.document_color_space,
        );
    }
    true
}

/// Laid-out glyphs, whose ink comes from their font when it drew them.
pub fn laid_out_decorated_glyphs(
    glyphs: &[crate::text::placed::LaidOutGlyph],
) -> Vec<DecoratedGlyph> {
    glyphs
        .iter()
        .map(|glyph| DecoratedGlyph {
            x: glyph.x,
            y: glyph.y,
            first_character: glyph.first_character,
            advance: Some(glyph.advance),
            scale_x: None,
            ink: match &glyph.source {
                Some(source) => Ink::LaidOut {
                    id: glyph.id,
                    font_size: glyph.font_size,
                    source: source.clone(),
                },
                None => Ink::None,
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Ink, laid_out_decorated_glyphs};
    use crate::text::placed::LaidOutGlyph;

    #[test]
    fn a_glyph_without_a_confirmed_source_has_no_ink() {
        let glyph = LaidOutGlyph {
            id: 42,
            x: 0.0,
            y: 0.0,
            font_size: 12.0,
            first_character: Some(0),
            advance: 5.0,
            line_left: 0.0,
            source: None,
        };
        let decorated = laid_out_decorated_glyphs(&[glyph]);
        assert!(matches!(decorated[0].ink, Ink::None));
    }
}
