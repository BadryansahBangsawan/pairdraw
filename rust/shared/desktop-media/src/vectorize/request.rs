//! `requestVectorSVG` and the selected provider (`src/app/editor/vectorize/request.ts`).

use crate::error::MediaError;
use crate::http::HttpClient;
use crate::vectorize::preferences::VectorizePreferences;
use crate::vectorize::providers::{VectorizeProviderId, vectorize};

/// `selectedVectorizeProvider`: the provider chosen in Settings.
pub fn selected_vectorize_provider(preferences: &VectorizePreferences) -> VectorizeProviderId {
    preferences.provider_id()
}

/// The result of asking for an image's SVG, matching `VectorSVGResult`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VectorSvgResult {
    Svg { svg: String },
    MissingKey,
}

/// Prepares an image for vectorization; the app implements it with [`crate::vectorize::preprocess`]
/// and the renderer's CanvasKit, tests with a scripted fake.
pub trait VectorizePreparer {
    fn preprocess_for_vectorize(&mut self, bytes: &[u8]) -> Option<Vec<u8>>;
}

/// Asks the provider for the SVG of an image. `api_key` is the resolved key (the caller reads it
/// with [`crate::vectorize::credentials::resolve_vectorize_credential`]); `on_request` runs once
/// the key is found, before preparation, as in the TS flow.
pub fn request_vector_svg(
    http: &mut dyn HttpClient,
    provider: VectorizeProviderId,
    api_key: Option<String>,
    image_bytes: &[u8],
    preparer: &mut dyn VectorizePreparer,
    on_request: &mut dyn FnMut(),
) -> Result<VectorSvgResult, MediaError> {
    let Some(api_key) = api_key.filter(|key| !key.is_empty()) else {
        return Ok(VectorSvgResult::MissingKey);
    };
    on_request();
    let Some(png_bytes) = preparer.preprocess_for_vectorize(image_bytes) else {
        return Err(MediaError::plain(
            "Could not prepare this image for vectorization",
        ));
    };
    let svg = vectorize(http, provider, &png_bytes, &api_key)?;
    Ok(VectorSvgResult::Svg { svg })
}
