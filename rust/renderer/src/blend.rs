//! `canvas/blend.ts`: Figma's blend modes as Skia paints them.

use skia_safe::{BlendMode, Paint};

/// `figmaBlendModeToSkia` (`blend.ts:25`): the Skia mode for a Figma one, source-over for none.
pub fn figma_blend_mode_to_skia(mode: Option<&str>) -> BlendMode {
    match mode {
        Some("DARKEN") => BlendMode::Darken,
        Some("MULTIPLY") => BlendMode::Multiply,
        Some("COLOR_BURN") => BlendMode::ColorBurn,
        Some("LIGHTEN") => BlendMode::Lighten,
        Some("SCREEN") => BlendMode::Screen,
        Some("COLOR_DODGE") => BlendMode::ColorDodge,
        Some("OVERLAY") => BlendMode::Overlay,
        Some("SOFT_LIGHT") => BlendMode::SoftLight,
        Some("HARD_LIGHT") => BlendMode::HardLight,
        Some("DIFFERENCE") => BlendMode::Difference,
        Some("EXCLUSION") => BlendMode::Exclusion,
        Some("HUE") => BlendMode::Hue,
        Some("SATURATION") => BlendMode::Saturation,
        Some("COLOR") => BlendMode::Color,
        Some("LUMINOSITY") => BlendMode::Luminosity,
        _ => BlendMode::SrcOver,
    }
}

/// `setPaintBlendMode(r, paint, mode)` (`blend.ts:65`).
///
/// Skia has no mode for Figma's plus darker and plus lighter: they are runtime blenders that R5
/// compiles once per renderer (`linearBurnBlender`, `linearDodgeBlender`) and builds here until
/// then, so the mode is never silently drawn as source-over.
pub fn set_paint_blend_mode(paint: &mut Paint, mode: Option<&str>) {
    if let Some(mode @ ("LINEAR_BURN" | "LINEAR_DODGE")) = mode {
        if let Some(blender) = linear_blender(mode) {
            paint.set_blender(Some(blender));
        }
        return;
    }
    paint.set_blend_mode(figma_blend_mode_to_skia(mode));
}

/// `linearBlendSource` (`blend.ts:18`): plus darker and plus lighter in premultiplied sRGB with
/// source-over coverage.
fn linear_blend_source(mode: &str) -> String {
    let colors = match mode {
        "LINEAR_BURN" => "max(src.rgb + dst.rgb - src.a * dst.a, half3(0))",
        _ => "min(src.rgb + dst.rgb, half3(alpha))",
    };
    format!(
        "half4 main(half4 src, half4 dst) {{
  half alpha = src.a + dst.a * (1 - src.a);
  return half4({colors}, alpha);
}}"
    )
}

/// `compileLinearBlender` (`blend.ts:79`): the runtime blender, or none when Skia refuses the
/// effect, where TypeScript throws the compile message.
fn linear_blender(mode: &str) -> Option<skia_safe::Blender> {
    let effect =
        skia_safe::RuntimeEffect::make_for_blender(linear_blend_source(mode), None).ok()?;
    effect.make_blender(skia_safe::Data::new_empty(), None)
}

/// `needsIsolatedBlendLayer(mode)` (`blend.ts:90`): a mode that mixes with what lies below only
/// through a layer of its own.
pub fn needs_isolated_blend_layer(mode: Option<&str>) -> bool {
    matches!(mode, Some(mode) if mode != "NORMAL" && mode != "PASS_THROUGH")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_named_modes_isolate() {
        assert!(!needs_isolated_blend_layer(None));
        assert!(!needs_isolated_blend_layer(Some("NORMAL")));
        assert!(!needs_isolated_blend_layer(Some("PASS_THROUGH")));
        assert!(needs_isolated_blend_layer(Some("MULTIPLY")));
        assert!(needs_isolated_blend_layer(Some("LINEAR_BURN")));
    }

    #[test]
    fn unknown_modes_draw_source_over() {
        assert_eq!(figma_blend_mode_to_skia(None), BlendMode::SrcOver);
        assert_eq!(figma_blend_mode_to_skia(Some("NOPE")), BlendMode::SrcOver);
        assert_eq!(
            figma_blend_mode_to_skia(Some("SOFT_LIGHT")),
            BlendMode::SoftLight
        );
    }
}
