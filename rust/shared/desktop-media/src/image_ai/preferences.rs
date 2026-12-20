//! Image AI stored preferences (`src/app/editor/image-ai/preferences.ts`), without Vue storage.

use crate::image_ai::types::{
    BACKGROUND_SERVICE_IDS, DEFAULT_IMAGE_AI_MODEL, IMAGE_AI_PROVIDER_IDS,
};
use crate::js::trim_js;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageAiPreferences {
    pub stored_provider: String,
    pub stored_base_url: String,
    pub stored_model: String,
    pub stored_background_service: String,
}

impl Default for ImageAiPreferences {
    fn default() -> Self {
        Self {
            stored_provider: "openai".to_owned(),
            stored_base_url: String::new(),
            stored_model: String::new(),
            stored_background_service: "image-ai".to_owned(),
        }
    }
}

impl ImageAiPreferences {
    /// `imageAIProviderID.value`: invalid stored values fall back to `openai`.
    pub fn provider_id(&self) -> &'static str {
        IMAGE_AI_PROVIDER_IDS
            .iter()
            .find(|id| **id == self.stored_provider)
            .copied()
            .unwrap_or("openai")
    }

    pub fn set_provider_id(&mut self, id: &str) {
        self.stored_provider = id.to_owned();
    }

    pub fn base_url(&self) -> &str {
        &self.stored_base_url
    }

    /// Trims the stored base URL, as the computed setter does.
    pub fn set_base_url(&mut self, url: &str) {
        self.stored_base_url = trim_js(url).to_owned();
    }

    pub fn model(&self) -> &str {
        &self.stored_model
    }

    /// Trims the stored model, as the computed setter does.
    pub fn set_model(&mut self, model: &str) {
        self.stored_model = trim_js(model).to_owned();
    }

    /// `backgroundServiceID.value`: invalid stored values fall back to `image-ai`.
    pub fn background_service_id(&self) -> &'static str {
        BACKGROUND_SERVICE_IDS
            .iter()
            .find(|id| **id == self.stored_background_service)
            .copied()
            .unwrap_or("image-ai")
    }

    pub fn set_background_service_id(&mut self, id: &str) {
        self.stored_background_service = id.to_owned();
    }
}

/// `resolvedImageAIModel`: trimmed model, or the default when empty.
pub fn resolved_image_ai_model(model: &str) -> String {
    let trimmed = trim_js(model);
    if trimmed.is_empty() {
        DEFAULT_IMAGE_AI_MODEL.to_owned()
    } else {
        trimmed.to_owned()
    }
}
