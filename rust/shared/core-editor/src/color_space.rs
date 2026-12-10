//! Converting every layer's colours to another document colour space (`editor/color-space.ts`,
//! `setDocumentColorSpace(colorSpace, 'convert')`), with the copies `scene-graph/src/copy.ts`
//! makes of the paints, effects and style runs it rewrites.

use scene_graph::scene::Graph;
use scene_graph::scene::rules::normalize_effects;
use scene_graph::types::{
    Color, Effect, Field, FillType, JsString, NodeField, NodePatch, SceneNode, Slot, StyleRun,
};
use serde_json::{Value, json};

use crate::{R, undefined_read};

/// `remapColor(color, source, target)` (color-space.ts:9): through OkHCL.
fn remap_color(color: &Color, source: &str, target: &str) -> R<Color> {
    let value = json!({"r": color.r, "g": color.g, "b": color.b, "a": color.a});
    let okhcl = sg_color::rgba_to_ok_hcl(value, Some(source.to_owned()))?;
    let rgba = sg_color::okhcl_to_rgba(okhcl, Some(target.to_owned()))?;
    let channel = |key: &str| rgba.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN);
    Ok(Color {
        r: channel("r"),
        g: channel("g"),
        b: channel("b"),
        a: channel("a"),
    })
}

/// The members `remapPaint` (color-space.ts:19) rewrites, on a fill or a stroke.
macro_rules! remap_paint {
    ($paint:expr, $source:expr, $target:expr) => {{
        let mut next = $paint.clone();
        let resolved = remap_color(&$paint.color, $source, $target)?;
        if next.type_ == FillType::Solid {
            next.opacity = resolved.a;
        }
        next.color = resolved;
        if let Field::Value(stops) = &mut next.gradient_stops {
            for stop in stops.iter_mut() {
                stop.color = remap_color(&stop.color, $source, $target)?;
            }
        }
        if let Field::Value(points) = &mut next.mesh_points {
            for point in points.iter_mut() {
                point.color = remap_color(&point.color, $source, $target)?;
            }
        }
        next
    }};
}

/// `copyEffects(effects)` (copy.ts:144): normalized, and a noise effect's absent secondary colour
/// spelled as `undefined`.
fn copy_effects(effects: &[Effect]) -> Vec<Effect> {
    let mut copy = effects.to_vec();
    normalize_effects(&mut copy);
    for effect in &mut copy {
        if let Effect::NoiseEffect(noise) = effect
            && !matches!(noise.noise.secondary_color, Field::Value(_))
        {
            noise.noise.secondary_color = Field::Undefined;
        }
    }
    copy
}

/// `copyStyleRun(run)` (copy.ts:90): the optional lists a run lacks are spelled as `undefined`.
fn copy_style_run(run: &StyleRun) -> StyleRun {
    fn own<T>(field: &mut Field<T>) {
        if !matches!(field, Field::Value(_)) {
            *field = Field::Undefined;
        }
    }
    let mut run = run.clone();
    own(&mut run.style.fills);
    own(&mut run.style.text_decoration_fills);
    own(&mut run.style.font_variations);
    own(&mut run.style.font_features);
    run
}

fn listed<T>(field: &Field<Vec<T>>) -> R<&Vec<T>> {
    field.value().ok_or_else(|| undefined_read("map"))
}

/// `remapNodeColors(node, source, target, 'convert')` (color-space.ts:46).
fn remap_node_colors(node: &SceneNode, source: &str, target: &str) -> R<NodePatch> {
    let fills = listed(&node.fills)?
        .iter()
        .map(|fill| Ok(remap_paint!(fill, source, target)))
        .collect::<R<Vec<_>>>()?;
    let strokes = listed(&node.strokes)?
        .iter()
        .map(|stroke| Ok(remap_paint!(stroke, source, target)))
        .collect::<R<Vec<_>>>()?;
    let mut effects = copy_effects(listed(&node.effects)?);
    for effect in &mut effects {
        let color = match effect {
            Effect::ShaderEffect(_) => continue,
            Effect::ShadowEffect(e) => &mut e.color,
            Effect::NoiseEffect(e) => &mut e.color,
            Effect::TextureEffect(e) => &mut e.color,
        };
        *color = remap_color(color, source, target)?;
    }
    let mut runs: Vec<StyleRun> = listed(&node.style_runs)?
        .iter()
        .map(copy_style_run)
        .collect();
    for run in &mut runs {
        if let Field::Value(fills) = &run.style.fills {
            let next = fills
                .iter()
                .map(|fill| Ok(remap_paint!(fill, source, target)))
                .collect::<R<Vec<_>>>()?;
            run.style.fills = Field::Value(next);
        }
    }
    Ok(NodePatch(vec![
        NodeField::Fills(Slot::Value(fills)),
        NodeField::Strokes(Slot::Value(strokes)),
        NodeField::Effects(Slot::Value(effects)),
        NodeField::Styleruns(Slot::Value(runs)),
    ]))
}

/// The `convert` branch of `setDocumentColorSpace` (color-space.ts:83): every layer's colours,
/// in map order, from the graph's space to `target`.
pub(crate) fn convert_all(g: &mut Graph, target: &str) -> R<()> {
    let source = String::from_utf16_lossy(&g.document_color_space.0);
    let ids: Vec<JsString> = g.nodes().map(crate::node_id).collect();
    for id in ids {
        let Some(node) = g.node(&id) else { continue };
        let changes = remap_node_colors(node, &source, target)?;
        g.update_node(&id, changes)?;
    }
    Ok(())
}
