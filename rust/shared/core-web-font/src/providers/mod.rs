//! The five providers behind the four settings, and the helpers they share.

mod bunny;
mod fontshare;
mod fontsource;
mod google;
mod google_icons;

#[cfg(test)]
use crate::css::extract_font_face_data;
use crate::css::{CssFace, CssSubset, split_css_into_subsets};
use crate::fetch::WebFontFetch;
use crate::provider::{
    FaceWeight, FontFace, FontSource, ProviderId, RemoteSource, WebFontProvider,
};

/// The provider inside a setting; `google` owns two (families and icons).
pub fn create_provider(
    id: ProviderId,
    index: usize,
    fetch: &mut dyn WebFontFetch,
) -> Result<Box<dyn WebFontProvider>, String> {
    match (id, index) {
        (ProviderId::Google, 0) => Ok(Box::new(google::GoogleProvider::new(fetch)?)),
        (ProviderId::Google, _) => Ok(Box::new(google_icons::GoogleIconsProvider::new(fetch)?)),
        (ProviderId::Fontsource, _) => Ok(Box::new(fontsource::FontsourceProvider::new(fetch)?)),
        (ProviderId::Bunny, _) => Ok(Box::new(bunny::BunnyProvider::new(fetch)?)),
        (ProviderId::Fontshare, _) => Ok(Box::new(fontshare::FontshareProvider::new(fetch)?)),
    }
}

/// `formatMap`: the `@font-face` format of each option name.
pub(crate) fn css_format_name(format: &str) -> &str {
    match format {
        "otf" => "opentype",
        "ttf" => "truetype",
        "eot" => "embedded-opentype",
        other => other,
    }
}

/// A format a source's `format()` may name that a requested format covers.
fn base_variation_format(format: &str) -> Option<&'static str> {
    Some(match format {
        "woff2-variations" => "woff2",
        "woff-variations" => "woff",
        "opentype-variations" => "opentype",
        "truetype-variations" => "truetype",
        _ => return None,
    })
}

/// `cleanFontFaces`: faces with the same declarations but their sources merged, and every source
/// outside the requested formats dropped.
pub(crate) fn clean_font_faces(faces: Vec<FontFace>, formats: &[String]) -> Vec<FontFace> {
    let allowed: Vec<&str> = formats.iter().map(|name| css_format_name(name)).collect();
    let mut result: Vec<FontFace> = Vec::new();
    for face in faces {
        let mut face = face;
        let key = face_key(&face);
        let src: Vec<FontSource> = std::mem::take(&mut face.src)
            .into_iter()
            .filter(|source| match source {
                FontSource::Local { .. } => true,
                FontSource::Remote(remote) => match remote.format.as_deref() {
                    None => true,
                    Some(format) => {
                        allowed.contains(&css_format_name(format))
                            || base_variation_format(format)
                                .is_some_and(|base| allowed.contains(&base))
                    }
                },
            })
            .collect();
        if src.is_empty() {
            continue;
        }
        match result.iter_mut().find(|existing| face_key(existing) == key) {
            Some(existing) => {
                for source in src {
                    if !existing.src.iter().any(|kept| same_source(kept, &source)) {
                        existing.src.push(source);
                    }
                }
            }
            None => {
                face.src = src;
                result.push(face);
            }
        }
    }
    result
}

fn face_key(face: &FontFace) -> String {
    format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}",
        face.weight, face.style, face.stretch, face.display, face.unicode_range
    )
}

fn same_source(left: &FontSource, right: &FontSource) -> bool {
    match (left, right) {
        (FontSource::Local { name: a }, FontSource::Local { name: b }) => a == b,
        (FontSource::Remote(a), FontSource::Remote(b)) => a.url == b.url,
        _ => false,
    }
}

/// `resolveRemoteFontSources`: sources resolved against the stylesheet, remote protocols kept.
pub(crate) fn resolve_sources(faces: Vec<CssFace>, base_url: &str) -> Vec<FontFace> {
    let base = url::Url::parse(base_url).ok();
    let mut result = Vec::new();
    for face in faces {
        let mut src = Vec::new();
        for source in face.src {
            match source {
                FontSource::Local { name } => src.push(FontSource::Local { name }),
                FontSource::Remote(remote) => {
                    let resolved = match &base {
                        Some(base) => base.join(&remote.url).ok(),
                        None => url::Url::parse(&remote.url).ok(),
                    };
                    let Some(url) = resolved else {
                        continue;
                    };
                    if matches!(url.scheme(), "http" | "https" | "data") {
                        src.push(FontSource::Remote(RemoteSource {
                            url: url.to_string(),
                            format: remote.format,
                        }));
                    }
                }
            }
        }
        if src.is_empty() {
            continue;
        }
        result.push(FontFace {
            src,
            weight: face.weight,
            style: face.style,
            stretch: face.stretch,
            display: face.display,
            unicode_range: face.unicode_range,
            meta: None,
        });
    }
    result
}

/// `resolveSources` for a stylesheet's text, as the provider tests read it.
#[cfg(test)]
pub(crate) fn resolve_sources_for_test(base_url: &str, css: &str) -> Vec<FontFace> {
    resolve_sources(extract_font_face_data(css), base_url)
}

/// The faces of a stylesheet the requested subsets keep, as `fetchFaces` filters them.
pub(crate) fn css_faces_for_subsets(css: &str, subsets: &[String]) -> Vec<CssSubset> {
    split_css_into_subsets(css)
        .into_iter()
        .filter(|group| match &group.subset {
            None => true,
            Some(subset) => subsets
                .iter()
                .any(|wanted| wanted == subset || wanted == crate::resolver::EVERY_SUBSET),
        })
        .collect()
}

/// One entry `prepareWeights` keeps.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreparedWeight {
    pub weight: String,
    pub variable: bool,
}

/// `prepareWeights` (`unifont/src/utils.ts`): the weights a provider offers among those asked.
pub(crate) fn prepare_weights(
    input: &[String],
    has_variable: bool,
    weights: &[String],
) -> Vec<PreparedWeight> {
    let mut collected: Vec<String> = Vec::new();
    for weight in input {
        if weight.contains(' ') {
            if has_variable {
                collected.push(weight.clone());
                continue;
            }
            let mut bounds = weight.split(' ');
            let min = bounds.next().unwrap_or_default();
            let max = bounds.next().unwrap_or_default();
            let mut available: Vec<f64> = weights
                .iter()
                .filter_map(|value| value.parse::<f64>().ok())
                .filter(|value| value.is_finite())
                .collect();
            available.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let (min, max) = (
                min.parse::<f64>().unwrap_or(f64::NAN),
                max.parse::<f64>().unwrap_or(f64::NAN),
            );
            let in_range: Vec<f64> = available
                .iter()
                .copied()
                .filter(|value| *value >= min && *value <= max)
                .collect();
            if !in_range.is_empty() {
                collected.push(crate::js_number(in_range[0]));
                collected.push(crate::js_number(closest_to(&in_range, 400.0)));
                collected.push(crate::js_number(in_range[in_range.len() - 1]));
            } else if !available.is_empty() {
                let target = 400.0_f64.max(min).min(max);
                collected.push(crate::js_number(closest_to(&available, target)));
            }
            continue;
        }
        if weights.iter().any(|value| value == weight) {
            collected.push(weight.clone());
        }
    }
    let mut seen: Vec<String> = Vec::new();
    let mut result = Vec::new();
    for weight in collected {
        if seen.contains(&weight) {
            continue;
        }
        seen.push(weight.clone());
        let variable = weight.contains(' ');
        result.push(PreparedWeight { weight, variable });
    }
    result
}

/// The value nearest to `target`, the lower one when two are equally near.
fn closest_to(sorted: &[f64], target: f64) -> f64 {
    let mut closest = sorted[0];
    for value in sorted {
        if (value - target).abs() < (closest - target).abs() {
            closest = *value;
        }
    }
    closest
}

/// `filterKnownStyles`.
pub(crate) fn filter_known_styles(styles: &[String]) -> Vec<String> {
    styles
        .iter()
        .filter(|style| matches!(style.as_str(), "normal" | "italic" | "oblique"))
        .cloned()
        .collect()
}

/// `faceWeights`: the standard weights a face covers.
pub(crate) fn face_weights(weight: Option<&FaceWeight>) -> Vec<f64> {
    const STANDARD: [f64; 9] = [
        100.0, 200.0, 300.0, 400.0, 500.0, 600.0, 700.0, 800.0, 900.0,
    ];
    let bounds: Vec<f64> = match weight {
        Some(FaceWeight::Range(range)) => range
            .split_whitespace()
            .filter_map(|value| value.parse::<f64>().ok())
            .collect(),
        Some(FaceWeight::Number(value)) => vec![*value],
        None => vec![400.0],
    };
    let min = bounds.first().copied().unwrap_or(400.0);
    let max = bounds.get(1).copied().unwrap_or(min);
    STANDARD
        .iter()
        .copied()
        .filter(|value| *value >= min && *value <= max)
        .collect()
}
