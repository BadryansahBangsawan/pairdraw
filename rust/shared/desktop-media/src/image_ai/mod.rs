//! Image AI clients: OpenAI Images API, remove.bg, text-to-SVG services, failure classification,
//! connection orchestration, image preparation, preferences, credentials, and the pure parts of
//! apply/agent/action.

pub mod agent;
pub mod apply;
pub mod credentials;
pub mod failure;
pub mod http;
pub mod openai;
pub mod preferences;
pub mod prepare;
pub mod remove_bg;
pub mod request;
pub mod svg;
pub mod types;

pub use types::{
    BACKGROUND_SERVICE_IDS, DEFAULT_IMAGE_AI_MODEL, IMAGE_AI_PROVIDER_DEFINITIONS,
    IMAGE_AI_PROVIDER_IDS, OPENAI_BASE_URL,
};
