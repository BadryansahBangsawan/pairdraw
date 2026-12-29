//! Draws an export at the precision CanvasKit draws it.
//!
//! What a plain blit cannot do, such as an edge of a gradient, a blend mode or a shader, Skia puts
//! together from stages. A native build has two sets of them: 32-bit floats, and 16-bit integers
//! that are faster and divide by 255 with an error of up to 1. CanvasKit is built without the
//! integer set, so its pictures always come from the floats. `gForceHighPrecisionRasterPipeline`
//! is Skia's own switch for the same choice.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

#[expect(unsafe_code, reason = "a global of Skia with no binding in skia-safe")]
unsafe extern "C" {
    /// `bool gForceHighPrecisionRasterPipeline` (`SkRasterPipeline.cpp`), read when a blit starts.
    /// Microsoft's C++ names carry the type, also those of a global.
    #[cfg_attr(
        target_env = "msvc",
        link_name = "?gForceHighPrecisionRasterPipeline@@3_NA"
    )]
    static gForceHighPrecisionRasterPipeline: AtomicBool;
}

/// The drawings under way that want the switch on.
static DRAWINGS: Mutex<usize> = Mutex::new(0);

fn switch(on: bool) {
    // SAFETY: Skia defines the symbol as a `bool`, which `AtomicBool` has the layout of, and it
    // lives as long as the program. Only this module writes it.
    #[expect(unsafe_code, reason = "a global of Skia with no binding in skia-safe")]
    let flag = unsafe { &gForceHighPrecisionRasterPipeline };
    flag.store(on, Ordering::Relaxed);
}

struct Drawing;

impl Drawing {
    fn start() -> Self {
        let mut drawings = DRAWINGS.lock().unwrap_or_else(PoisonError::into_inner);
        *drawings = drawings.saturating_add(1);
        switch(true);
        Self
    }
}

impl Drop for Drawing {
    fn drop(&mut self) {
        let mut drawings = DRAWINGS.lock().unwrap_or_else(PoisonError::into_inner);
        *drawings = drawings.saturating_sub(1);
        if *drawings == 0 {
            switch(false);
        }
    }
}

/// Runs `draw` with CanvasKit's precision. The switch is one for the whole process: what another
/// thread draws on the CPU meanwhile is drawn with it too, a little slower and no less exact.
///
/// Only the drawing belongs in here. Halving the drawing does not: at exactly half size the
/// integer stages give `(sum of 4 + 2) / 4` as CanvasKit does, and the vector float stages round
/// a half to the even neighbour.
pub fn with_canvaskit_precision<R>(draw: impl FnOnce() -> R) -> R {
    let _drawing = Drawing::start();
    draw()
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::gradient::{Colors, Gradient, Interpolation};
    use skia_safe::{
        AlphaType, Color4f, ColorSpace, ColorType, IPoint, ImageInfo, Paint, Rect, TileMode, image,
        shaders, surfaces,
    };

    /// The same drawing by CanvasKit 0.41.1: an oval with a half transparent linear gradient.
    const CANVASKIT: &[u8] = include_bytes!("../tests/fixtures/gradient-edge.canvaskit.rgba");

    #[test]
    fn the_edge_of_a_gradient_is_canvaskits() {
        let info = |color_type| {
            ImageInfo::new(
                (64, 64),
                color_type,
                AlphaType::Premul,
                Some(ColorSpace::new_srgb()),
            )
        };
        let mut surface =
            surfaces::raster(&info(ColorType::N32), None, None).expect("a surface of 64 by 64");
        let stops = [
            Color4f::new(0.988, 0.973, 0.961, 1.0),
            Color4f::new(0.2, 0.1, 0.6, 0.5),
        ];
        let gradient = Gradient::new(
            Colors::new(&stops, Some(&[0.0, 1.0]), TileMode::Clamp, None),
            Interpolation::default(),
        );
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_shader(shaders::linear_gradient(
            ((8.0, 8.0), (40.0, 56.0)),
            &gradient,
            None,
        ));
        with_canvaskit_precision(|| {
            surface
                .canvas()
                .clear(Color4f::new(0.98, 0.945, 0.898, 1.0))
                .draw_oval(Rect::from_ltrb(3.3, 5.1, 60.7, 49.6), &paint);
        });
        let mut drawn = vec![0; 64 * 64 * 4];
        assert!(surface.image_snapshot().read_pixels(
            &info(ColorType::RGBA8888),
            &mut drawn,
            64 * 4,
            IPoint::new(0, 0),
            image::CachingHint::Disallow,
        ));
        let differ = drawn.iter().zip(CANVASKIT).filter(|(a, b)| a != b).count();
        assert_eq!((drawn.len(), differ), (CANVASKIT.len(), 0));
    }

    #[test]
    fn the_switch_is_on_exactly_while_something_is_drawn() {
        // Other tests may draw meanwhile, so it is read together with the number of drawings.
        let seen = || {
            let drawings = DRAWINGS.lock().unwrap_or_else(PoisonError::into_inner);
            // SAFETY: as in `switch`.
            #[expect(unsafe_code, reason = "a global of Skia with no binding in skia-safe")]
            let on = unsafe { gForceHighPrecisionRasterPipeline.load(Ordering::Relaxed) };
            assert_eq!(on, *drawings > 0);
            *drawings
        };
        seen();
        with_canvaskit_precision(|| {
            assert!(seen() >= 1);
            let stopped = std::panic::catch_unwind(|| {
                with_canvaskit_precision(|| {
                    assert!(seen() >= 2);
                    std::panic::resume_unwind(Box::new(()));
                })
            });
            assert!(stopped.is_err());
            assert!(seen() >= 1);
        });
        seen();
    }
}
