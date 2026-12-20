//! Vectorize clients: Recraft, fal.ai, QuiverAI (`src/app/editor/vectorize/*`).

pub mod credentials;
pub mod preferences;
pub mod preprocess;
pub mod providers;
pub mod request;

pub use providers::{
    MAX_API_RESPONSE_BYTES, MAX_IMAGE_BYTES, MAX_SVG_BYTES, REQUEST_TIMEOUT_MS,
    VECTORIZE_PROVIDER_DEFINITIONS, VECTORIZE_PROVIDER_IDS, VectorizeProviderDefinition,
    VectorizeProviderId, extract_vectorized_svg_url, fetch_svg_from_url, get_vectorize_provider,
    validate_vectorized_asset_url, vectorize,
};
pub use request::{VectorSvgResult, VectorizePreparer, request_vector_svg};
