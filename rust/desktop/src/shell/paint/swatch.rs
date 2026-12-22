//! The small pictures of a paint that a flat colour cannot show (`fillSwatchBackground`): a
//! gradient or mesh as a strip of its stops, and an image's thumbnail.

use std::cell::RefCell;

use scene_graph::scene::Graph;
use scene_graph::types::{Color, Fill, JsString};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use super::color;
use super::fill::{Category, points, stops};

/// The most thumbnails kept.
const KEPT: usize = 64;
/// A thumbnail's side in pixels: the swatch is 20px, on screens up to twice that.
const THUMBNAIL: i32 = 40;

thread_local! {
    static THUMBNAILS: RefCell<Vec<(JsString, Option<Image>)>> = const { RefCell::new(Vec::new()) };
}

/// A left-to-right gradient of `stops`, one pixel high, blended with premultiplied alpha as CSS
/// blends it. A stop left of the one before it starts where that one ends.
pub(super) fn strip(stops: &[(slint::Color, f64)], width: u32) -> Image {
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width.max(1), 1);
    let mut placed: Vec<([f64; 4], f64)> = Vec::with_capacity(stops.len());
    let mut last = 0.0_f64;
    for (color, at) in stops {
        last = last.max(*at);
        let a = f64::from(color.alpha());
        let part = |c: u8| f64::from(c) * a / 255.0;
        placed.push((
            [
                part(color.red()),
                part(color.green()),
                part(color.blue()),
                a,
            ],
            last,
        ));
    }
    let count = f64::from(width.max(1));
    for (x, pixel) in buffer.make_mut_slice().iter_mut().enumerate() {
        let at = (x as f64 + 0.5) / count;
        let after = placed.iter().position(|(_, p)| *p > at);
        let mixed = match (after, placed.last()) {
            (_, None) => [0.0; 4],
            (Some(0), _) => placed[0].0,
            (Some(next), _) => {
                let ((from, start), (to, end)) = (&placed[next - 1], &placed[next]);
                let t = (at - start) / (end - start);
                std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t)
            }
            (None, Some((color, _))) => *color,
        };
        let [r, g, b, a] = mixed.map(|v| v.round().clamp(0.0, 255.0) as u8);
        *pixel = Rgba8Pixel { r, g, b, a };
    }
    Image::from_rgba8_premultiplied(buffer)
}

/// The picture of a paint that is not one colour; an image covers the swatch.
pub(in crate::shell) fn swatch(graph: &Graph, fill: &Fill) -> Image {
    let profile = graph.document_color_space.spelled();
    let css = |c: &Color| {
        color::shown(
            &Color {
                a: c.a * fill.opacity,
                ..c.clone()
            },
            &profile,
        )
    };
    match Category::of(fill.type_) {
        Category::Gradient => strip(
            &stops(fill)
                .iter()
                .map(|stop| (css(&stop.color), stop.position))
                .collect::<Vec<_>>(),
            THUMBNAIL as u32,
        ),
        Category::Mesh => {
            let points = points(fill);
            strip(
                &points
                    .iter()
                    .enumerate()
                    .map(|(i, point)| (css(&point.color), i as f64 / points.len() as f64))
                    .collect::<Vec<_>>(),
                THUMBNAIL as u32,
            )
        }
        Category::Image => fill
            .image_hash
            .value()
            .and_then(|hash| thumbnail(graph, hash))
            .unwrap_or_default(),
        Category::Solid => Image::default(),
    }
}

fn thumbnail(graph: &Graph, hash: &JsString) -> Option<Image> {
    let known = THUMBNAILS.with(|kept| {
        kept.borrow()
            .iter()
            .find(|(key, _)| key == hash)
            .map(|(_, image)| image.clone())
    });
    if let Some(image) = known {
        return image;
    }
    let bytes = graph.images.get(hash)?;
    let image = cover(bytes);
    THUMBNAILS.with(|kept| {
        let mut kept = kept.borrow_mut();
        if kept.len() == KEPT {
            kept.remove(0);
        }
        kept.push((hash.clone(), image.clone()));
    });
    image
}

/// The middle of the image that covers a square (`center / cover`).
fn cover(bytes: &[u8]) -> Option<Image> {
    let image = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(bytes))?;
    let (w, h) = (image.width() as f32, image.height() as f32);
    let mut surface = skia_safe::surfaces::raster_n32_premul((THUMBNAIL, THUMBNAIL))?;
    let side = w.min(h);
    let from = skia_safe::Rect::from_xywh((w - side) / 2.0, (h - side) / 2.0, side, side);
    surface.canvas().draw_image_rect_with_sampling_options(
        &image,
        Some((&from, skia_safe::canvas::SrcRectConstraint::Strict)),
        skia_safe::Rect::from_wh(THUMBNAIL as f32, THUMBNAIL as f32),
        skia_safe::SamplingOptions::new(
            skia_safe::FilterMode::Linear,
            skia_safe::MipmapMode::Linear,
        ),
        &skia_safe::Paint::default(),
    );
    let info = skia_safe::ImageInfo::new(
        (THUMBNAIL, THUMBNAIL),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Premul,
        None,
    );
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(THUMBNAIL as u32, THUMBNAIL as u32);
    surface
        .read_pixels(
            &info,
            buffer.make_mut_bytes(),
            THUMBNAIL as usize * 4,
            (0, 0),
        )
        .then(|| Image::from_rgba8_premultiplied(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_blends_between_its_stops_and_holds_past_them() {
        let red = slint::Color::from_rgb_u8(255, 0, 0);
        let blue = slint::Color::from_rgb_u8(0, 0, 255);
        let image = strip(&[(red, 0.25), (blue, 0.75)], 4);
        let pixels = image.to_rgba8_premultiplied().expect("pixels");
        let shown: Vec<(u8, u8)> = pixels.as_slice().iter().map(|p| (p.r, p.b)).collect();
        assert_eq!(shown, [(255, 0), (191, 64), (64, 191), (0, 255)]);
    }
}
