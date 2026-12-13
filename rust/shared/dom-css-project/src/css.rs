//! `packages/dom-css/src/export/css.ts`: paint, gradients, strokes and effects as CSS values.

use js_json::number_to_string;
use scene_graph::types::{
    Color, Effect, Fill, FillType, GradientStop, ShadowEffect, ShadowEffectType, Stroke, Vector,
};

/// `BLUR_SIGMA_PER_RADIUS` (`packages/scene-graph/src/geometry.ts`), the same constant as
/// `core-html-import`'s shadows.
const BLUR_SIGMA_PER_RADIUS: f64 = 0.43;

/// `blurSigma`: the Gaussian sigma a Figma blur radius draws.
pub fn blur_sigma(radius: f64) -> f64 {
    radius.max(0.0) * BLUR_SIGMA_PER_RADIUS
}

/// `cssColor`: the color in the document's profile, always sRGB here.
pub fn css_color(color: &Color) -> Result<String, String> {
    let value = serde_json::json!({ "r": color.r, "g": color.g, "b": color.b, "a": color.a });
    sg_color::color_to_document_css(value, Some("srgb".into()))
}

pub fn fill_to_css(fill: Option<&Fill>) -> Result<Option<String>, String> {
    let Some(fill) = fill.filter(|fill| fill.type_ == FillType::Solid && fill.visible) else {
        return Ok(None);
    };
    let color = Color {
        r: fill.color.r,
        g: fill.color.g,
        b: fill.color.b,
        a: fill.opacity,
    };
    css_color(&color).map(Some)
}

/// A number CSS reads the same back: six decimals, no trailing zeros or negative zero.
pub fn css_number(value: f64) -> String {
    let fixed = dom_css_graph::num::fixed(value, 6);
    let rounded = if fixed == 0.0 { 0.0 } else { fixed };
    number_to_string(rounded)
}

fn stop_to_css(stop: &GradientStop, opacity: f64) -> Result<String, String> {
    let color = Color {
        r: stop.color.r,
        g: stop.color.g,
        b: stop.color.b,
        a: stop.color.a * opacity,
    };
    Ok(format!(
        "{} {}%",
        css_color(&color)?,
        css_number(stop.position * 100.0)
    ))
}

fn stops_to_css(fill: &Fill) -> Result<Option<String>, String> {
    let stops = fill
        .gradient_stops
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if stops.is_empty() {
        return Ok(None);
    }
    stops
        .iter()
        .map(|stop| stop_to_css(stop, fill.opacity))
        .collect::<Result<Vec<_>, _>>()
        .map(|painted| Some(painted.join(", ")))
}

fn position_to_css(point: Vector) -> String {
    format!(
        "{}% {}%",
        css_number(point.x * 100.0),
        css_number(point.y * 100.0)
    )
}

/// A diamond gradient as the Pairdraw spelling `get_css` reads and `set_fill` parses.
pub fn diamond_fill_to_css(fill: &Fill) -> Result<Option<String>, String> {
    if fill.type_ != FillType::GradientDiamond || !fill.visible {
        return Ok(None);
    }
    let Some(painted) = stops_to_css(fill)? else {
        return Ok(None);
    };
    Ok(Some(format!("diamond-gradient({painted})")))
}

/// A gradient paint as the CSS gradient that draws it in a `width` × `height` box.
pub fn gradient_fill_to_css(
    fill: &Fill,
    width: f64,
    height: f64,
) -> Result<Option<String>, String> {
    let Some(transform) = fill.gradient_transform.value() else {
        return Ok(None);
    };
    let stops = fill
        .gradient_stops
        .value()
        .map(Vec::as_slice)
        .unwrap_or_default();
    if !fill.visible || stops.is_empty() || width <= 0.0 || height <= 0.0 {
        return Ok(None);
    }
    let painted = stops_to_css(fill)?.unwrap_or_default();
    let t = [
        transform.m00,
        transform.m01,
        transform.m02,
        transform.m10,
        transform.m11,
        transform.m12,
    ];
    let point = |x: f64, y: f64| sg_gradient::gradient_point(t, (x, y));
    if fill.type_ == FillType::GradientLinear {
        let start = point(0.0, 0.5);
        let end = point(1.0, 0.5);
        let dx = (end.0 - start.0) * width;
        let dy = (end.1 - start.1) * height;
        if dx == 0.0 && dy == 0.0 {
            return Ok(None);
        }
        // CSS angles point up at 0deg and turn clockwise; screen y grows downward.
        let degrees = dx.atan2(-dy) * 180.0 / std::f64::consts::PI;
        return Ok(Some(format!(
            "linear-gradient({}deg, {painted})",
            css_number(degrees)
        )));
    }
    if fill.type_ != FillType::GradientRadial && fill.type_ != FillType::GradientAngular {
        return Ok(None);
    }
    let center = point(0.5, 0.5);
    let edge_x = point(1.0, 0.5);
    let edge_y = point(0.5, 1.0);
    let rx = ((edge_x.0 - center.0) * width).hypot((edge_x.1 - center.1) * height);
    let ry = ((edge_y.0 - center.0) * width).hypot((edge_y.1 - center.1) * height);
    if rx <= 0.0 || ry <= 0.0 {
        return Ok(None);
    }
    let at = format!(
        "at {}",
        position_to_css(Vector {
            x: center.0,
            y: center.1
        })
    );
    if fill.type_ == FillType::GradientRadial {
        let shape = if (rx - ry).abs() < 1e-6 {
            format!("circle {}px", css_number(rx))
        } else {
            format!("ellipse {}px {}px", css_number(rx), css_number(ry))
        };
        return Ok(Some(format!("radial-gradient({shape} {at}, {painted})")));
    }
    let degrees = ((edge_x.1 - center.1) * height).atan2((edge_x.0 - center.0) * width) * 180.0
        / std::f64::consts::PI
        + 90.0;
    Ok(Some(format!(
        "conic-gradient(from {}deg {at}, {painted})",
        css_number(degrees)
    )))
}

/// The paint stack as `background-image`, top layer first as CSS paints it.
pub fn gradient_fills_to_css(
    fills: &[Fill],
    width: f64,
    height: f64,
) -> Result<Option<String>, String> {
    let mut layers = Vec::new();
    for fill in fills.iter().rev() {
        if let Some(css) = gradient_fill_to_css(fill, width, height)? {
            layers.push(css);
        }
    }
    Ok((!layers.is_empty()).then(|| layers.join(", ")))
}

pub fn stroke_color_to_css(stroke: Option<&Stroke>) -> Result<Option<String>, String> {
    let Some(stroke) = stroke.filter(|stroke| stroke.visible) else {
        return Ok(None);
    };
    let color = Color {
        r: stroke.color.r,
        g: stroke.color.g,
        b: stroke.color.b,
        a: stroke.opacity,
    };
    css_color(&color).map(Some)
}

/// `px` of the projection and text modules: the number as JS writes it.
pub fn plain_px(value: f64) -> String {
    format!("{}px", number_to_string(value))
}

/// `px` of `css.ts`: three decimals, without trailing zeros or negative zero.
pub fn px(value: f64) -> String {
    format!(
        "{}px",
        number_to_string(dom_css_graph::num::fixed(value, 3))
    )
}

fn shadow_to_css(effect: &ShadowEffect, spread: bool) -> Result<String, String> {
    let inset = if effect.type_ == ShadowEffectType::InnerShadow {
        "inset "
    } else {
        ""
    };
    let mut parts = vec![
        format!("{inset}{}", px(effect.offset.x)),
        px(effect.offset.y),
        px(2.0 * blur_sigma(effect.radius)),
    ];
    if spread {
        parts.push(px(effect.spread));
    }
    parts.push(css_color(&effect.color)?);
    Ok(parts.join(" "))
}

fn shadow_effect(effect: &Effect) -> Option<&ShadowEffect> {
    match effect {
        Effect::ShadowEffect(shadow) => Some(shadow),
        _ => None,
    }
}

/// Every visible shadow, in order, plus layer and background blur.
pub fn effects_to_css(effects: &[Effect]) -> Result<Vec<(String, String)>, String> {
    let mut style = Vec::new();
    let visible: Vec<&ShadowEffect> = effects
        .iter()
        .filter_map(shadow_effect)
        .filter(|effect| effect.visible)
        .collect();
    let shadows: Vec<&ShadowEffect> = visible
        .iter()
        .copied()
        .filter(|effect| {
            effect.type_ == ShadowEffectType::DropShadow
                || effect.type_ == ShadowEffectType::InnerShadow
        })
        .collect();
    if !shadows.is_empty() {
        style.push((
            "box-shadow".to_owned(),
            shadows
                .iter()
                .map(|effect| shadow_to_css(effect, true))
                .collect::<Result<Vec<_>, _>>()?
                .join(", "),
        ));
    }
    let layer = visible.iter().find(|effect| {
        effect.type_ == ShadowEffectType::LayerBlur
            || effect.type_ == ShadowEffectType::ForegroundBlur
    });
    if let Some(layer) = layer {
        style.push((
            "filter".to_owned(),
            format!("blur({})", px(blur_sigma(layer.radius))),
        ));
    }
    let backdrop: Vec<&&ShadowEffect> = visible
        .iter()
        .filter(|effect| effect.type_ == ShadowEffectType::BackgroundBlur)
        .collect();
    if !backdrop.is_empty() {
        style.push((
            "backdrop-filter".to_owned(),
            backdrop
                .iter()
                .map(|effect| format!("blur({})", px(blur_sigma(effect.radius))))
                .collect::<Vec<_>>()
                .join(" "),
        ));
    }
    Ok(style)
}

/// Text's effects: visible drop shadows as `text-shadow`, plus blurs.
pub fn text_effects_to_css(effects: &[Effect]) -> Result<Vec<(String, String)>, String> {
    let mut style = Vec::new();
    let visible: Vec<&ShadowEffect> = effects
        .iter()
        .filter_map(shadow_effect)
        .filter(|effect| effect.visible)
        .collect();
    let shadows: Vec<&ShadowEffect> = visible
        .iter()
        .copied()
        .filter(|effect| effect.type_ == ShadowEffectType::DropShadow)
        .collect();
    if !shadows.is_empty() {
        style.push((
            "text-shadow".to_owned(),
            shadows
                .iter()
                .map(|effect| shadow_to_css(effect, false))
                .collect::<Result<Vec<_>, _>>()?
                .join(", "),
        ));
    }
    effects_to_css_blurs(&mut style, &visible)?;
    Ok(style)
}

fn effects_to_css_blurs(
    style: &mut Vec<(String, String)>,
    visible: &[&ShadowEffect],
) -> Result<(), String> {
    let mut all = effects_to_css(&[])?;
    let layer = visible.iter().find(|effect| {
        effect.type_ == ShadowEffectType::LayerBlur
            || effect.type_ == ShadowEffectType::ForegroundBlur
    });
    if let Some(layer) = layer {
        all.push((
            "filter".to_owned(),
            format!("blur({})", px(blur_sigma(layer.radius))),
        ));
    }
    let backdrop: Vec<&&ShadowEffect> = visible
        .iter()
        .filter(|effect| effect.type_ == ShadowEffectType::BackgroundBlur)
        .collect();
    if !backdrop.is_empty() {
        all.push((
            "backdrop-filter".to_owned(),
            backdrop
                .iter()
                .map(|effect| format!("blur({})", px(blur_sigma(effect.radius))))
                .collect::<Vec<_>>()
                .join(" "),
        ));
    }
    style.extend(all);
    Ok(())
}

/// A line height as CSS writes it: a percent as the unitless multiple of the font size.
pub fn line_height_to_css(length: &scene_graph::types::TextLength) -> String {
    match length.unit {
        scene_graph::types::TextLengthUnit::Pixels => {
            format!("{}px", number_to_string(length.value))
        }
        scene_graph::types::TextLengthUnit::Percent => number_to_string(length.value / 100.0),
    }
}

/// A letter spacing as CSS writes it: a percent of the font size in `em`.
pub fn letter_spacing_to_css(length: &scene_graph::types::TextLength) -> String {
    match length.unit {
        scene_graph::types::TextLengthUnit::Pixels => {
            format!("{}px", number_to_string(length.value))
        }
        scene_graph::types::TextLengthUnit::Percent => {
            format!("{}em", number_to_string(length.value / 100.0))
        }
    }
}
