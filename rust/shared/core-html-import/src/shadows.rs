//! `parseCSSShadows` (`packages/scene-graph/src/css/shadows.ts`) and `blurRadiusForSigma`
//! (`packages/scene-graph/src/geometry.ts:228`).

use scene_graph::types::{Effect, Field, ShadowEffect, ShadowEffectType, Vector};

use crate::style::{BLACK, parse_color};

/// `BLUR_SIGMA_PER_RADIUS` (geometry.ts:216).
const BLUR_SIGMA_PER_RADIUS: f64 = 0.43;

/// `blurRadiusForSigma(sigma)`.
pub fn blur_radius_for_sigma(sigma: f64) -> f64 {
    sigma.max(0.0) / BLUR_SIGMA_PER_RADIUS
}

/// Splits a CSS value list at its top-level commas, keeping functions whole.
pub(crate) fn split_layers(value: &str) -> Vec<String> {
    let mut layers = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, character) in value.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                layers.push(value[start..index].trim().to_owned());
                start = index + 1;
            }
            _ => {}
        }
    }
    let last = value[start..].trim();
    if !last.is_empty() {
        layers.push(last.to_owned());
    }
    layers
}

/// One shadow layer, or nothing when it holds anything but `inset`, two to four lengths and one
/// color.
fn shadow_of(layer: &str) -> Result<Vec<Effect>, String> {
    let Ok(words) = sg_css::split_css_value(layer.to_owned()) else {
        return Ok(Vec::new());
    };
    let mut inset = false;
    let mut color = None;
    let mut lengths: Vec<f64> = Vec::new();
    for word in words {
        if word.to_lowercase() == "inset" {
            inset = true;
            continue;
        }
        if let Some(length) = sg_css::parse_css_number(Some(word.clone()))? {
            lengths.push(length);
            continue;
        }
        // `tryParseColor` answers null for anything it cannot read, and a layer with a second
        // color or an unreadable value is dropped.
        let parsed = parse_color(Some(word)).unwrap_or_default();
        if parsed.is_none() || color.is_some() {
            return Ok(Vec::new());
        }
        color = parsed;
    }
    if lengths.len() < 2 || lengths.len() > 4 || color.as_ref().is_some_and(|c| c.a == 0.0) {
        return Ok(Vec::new());
    }
    let x = lengths.first().copied().unwrap_or(0.0);
    let y = lengths.get(1).copied().unwrap_or(0.0);
    let radius = lengths.get(2).copied().unwrap_or(0.0);
    let spread = lengths.get(3).copied().unwrap_or(0.0);
    Ok(vec![Effect::ShadowEffect(ShadowEffect {
        blend_mode: Field::Absent,
        color: color.unwrap_or(BLACK),
        offset: Vector { x, y },
        radius,
        show_shadow_behind_node: Field::Absent,
        spread,
        type_: if inset {
            ShadowEffectType::InnerShadow
        } else {
            ShadowEffectType::DropShadow
        },
        visible: true,
        key_order: scene_graph::types::KeyOrder::default(),
    })])
}

/// `parseCSSShadows(value)`.
pub fn parse_css_shadows(value: Option<String>) -> Result<Vec<Effect>, String> {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return Ok(Vec::new());
    };
    let mut effects = Vec::new();
    for layer in split_layers(&value) {
        effects.extend(shadow_of(&layer)?);
    }
    Ok(effects)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadows_read_lengths_and_inset() {
        let effects =
            parse_css_shadows(Some("0 4px 8px rgb(0 0 0 / 0.2), inset 0 1px #fff".into()))
                .expect("shadows");
        assert_eq!(effects.len(), 2);
        let Effect::ShadowEffect(first) = &effects[0] else {
            panic!("shadow");
        };
        assert_eq!(first.offset.x, 0.0);
        assert_eq!(first.offset.y, 4.0);
        assert_eq!(first.radius, 8.0);
        assert_eq!(first.type_, ShadowEffectType::DropShadow);
        let Effect::ShadowEffect(second) = &effects[1] else {
            panic!("shadow");
        };
        assert_eq!(second.type_, ShadowEffectType::InnerShadow);
        assert_eq!(second.radius, 0.0);
    }

    #[test]
    fn sigma_to_radius_is_the_inverse() {
        assert_eq!(blur_radius_for_sigma(0.43), 1.0);
        assert_eq!(blur_radius_for_sigma(-1.0), 0.0);
    }
}
