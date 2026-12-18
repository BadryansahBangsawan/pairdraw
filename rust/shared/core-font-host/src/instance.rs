//! `packages/core/src/text/font/instance.ts`: `fontInstanceVariations` and `staticFontInstance`
//! via the vendored HarfBuzz 15.0.0 subsetter (matching harfbuzzjs 1.6.4's `harfbuzz-subset.wasm`).

use std::collections::HashMap;

use crate::variation::axes_of;

/// `axisTag` (`instance.ts:10`): a four-letter axis tag as HarfBuzz's 32-bit number.
fn axis_tag(tag: &str) -> u32 {
    let mut padded = [b' '; 4];
    for (index, unit) in tag.encode_utf16().take(4).enumerate() {
        padded[index] = (unit & 0xff) as u8;
    }
    u32::from_be_bytes(padded)
}

/// `fontInstanceVariations` (`instance.ts:21`): the axis values `variations` draws `data` at —
/// only the axes the font has, each clamped to `[min, max]`, in the font's order, so equal
/// instances compare equal. Empty for a static font.
pub fn font_instance_variations(data: &[u8], variations: &[(String, f64)]) -> Vec<(String, f64)> {
    let Some(axes) = axes_of(data) else {
        return Vec::new();
    };
    let mut set: HashMap<&str, f64> = HashMap::with_capacity(variations.len());
    for (axis, value) in variations {
        set.insert(axis.as_str(), *value);
    }
    axes.into_iter()
        .filter_map(|axis| {
            let value = set.get(axis.tag.as_str()).copied()?;
            // JS `Math.min(axis.max, Math.max(axis.min, value))` keeps NaN as NaN.
            let clamped = if value.is_nan() {
                f64::NAN
            } else {
                value.max(axis.min).min(axis.max)
            };
            Some((axis.tag, clamped))
        })
        .collect()
}

/// `staticFontInstance` (`instance.ts:38`): a static font file drawing `data`'s instance at
/// `variations`, every other axis at its default, as HarfBuzz 15.0.0's instancer cuts it. `None`
/// when HarfBuzz cannot cut the file.
pub fn static_font_instance(data: &[u8], variations: &[(String, f64)]) -> Option<Vec<u8>> {
    if data.is_empty() {
        return None;
    }
    let tags: Vec<u32> = variations.iter().map(|(axis, _)| axis_tag(axis)).collect();
    let values: Vec<f32> = variations.iter().map(|(_, value)| *value as f32).collect();
    font_host_sys::static_font_instance(data, &tags, &values)
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::{font_instance_variations, static_font_instance};
    use crate::fonts::bundled_data;

    #[test]
    fn font_instance_variations_filters_clamps_and_orders_by_font_axes() {
        let inter = bundled_data("Inter", "Regular").expect("InterVariable bundled");
        let vars = font_instance_variations(
            inter,
            &[
                ("unknown".to_owned(), 42.0),
                ("wght".to_owned(), 1200.0),
                ("opsz".to_owned(), 5.0),
            ],
        );
        // InterVariable axes order: opsz (14..32), wght (100..900).
        assert_eq!(vars.len(), 2);
        assert_eq!(vars[0].0, "opsz");
        assert_eq!(vars[0].1, 14.0);
        assert_eq!(vars[1].0, "wght");
        assert_eq!(vars[1].1, 900.0);

        let static_font = bundled_data("Pairdraw Section Title", "SemiBold").expect("static font");
        assert!(font_instance_variations(static_font, &[("wght".to_owned(), 600.0)]).is_empty());

        // JS `Math.min(max, Math.max(min, NaN))` is NaN, not the axis minimum.
        let nan = font_instance_variations(inter, &[("wght".to_owned(), f64::NAN)]);
        assert_eq!(nan.len(), 1);
        assert_eq!(nan[0].0, "wght");
        assert!(nan[0].1.is_nan());
    }

    #[test]
    fn static_font_instance_serializes_concurrent_calls() {
        let inter = bundled_data("Inter", "Regular").expect("InterVariable bundled");
        let weights = [400.0, 600.0, 700.0];
        let expected: Vec<Vec<u8>> = weights
            .iter()
            .map(|weight| {
                static_font_instance(inter, &[("wght".to_owned(), *weight)])
                    .expect("HarfBuzz cuts Inter sequentially")
            })
            .collect();
        let handles: Vec<_> = (0..9)
            .map(|index| {
                let expected = expected.clone();
                std::thread::spawn(move || {
                    let at = index % weights.len();
                    let weight = weights[at];
                    let cut = static_font_instance(inter, &[("wght".to_owned(), weight)])?;
                    assert_eq!(cut, expected[at]);
                    let again = static_font_instance(inter, &[("wght".to_owned(), weight)])?;
                    assert_eq!(again, cut);
                    Some(cut.len())
                })
            })
            .collect();
        for handle in handles {
            let len = handle
                .join()
                .expect("thread finishes")
                .expect("HarfBuzz cuts Inter");
            assert!(len > 0);
        }
    }

    #[test]
    fn static_font_instance_cuts_inter_matching_harfbuzzjs_164() {
        // Exact bytes recorded from harfbuzzjs 1.6.4 `staticFontInstance` on InterVariable.ttf.
        let inter = bundled_data("Inter", "Regular").expect("InterVariable bundled");
        let cut = static_font_instance(
            inter,
            &[("wght".to_owned(), 600.0), ("opsz".to_owned(), 18.0)],
        )
        .expect("HarfBuzz 15.0.0 cuts InterVariable");
        assert_eq!(cut.len(), 345_700);
        assert_eq!(
            format!("{:x}", Sha256::digest(&cut)),
            "0afc7d609d309476f8ceda45b9dab6fff85678a0f2fadd8c2ef95ea5a6d1cc2b"
        );
        assert!(crate::variation::axes_of(&cut).is_none());
    }

    #[test]
    fn static_font_instance_rejects_empty_or_invalid_data() {
        assert!(static_font_instance(&[], &[]).is_none());
        assert!(static_font_instance(b"not a font", &[]).is_none());
    }
}
