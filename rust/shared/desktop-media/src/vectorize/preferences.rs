//! Vectorize preferences (`src/app/editor/vectorize/preferences.ts`).

use crate::vectorize::providers::VectorizeProviderId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorizePreferences {
    pub stored_provider: String,
}

impl Default for VectorizePreferences {
    fn default() -> Self {
        Self {
            stored_provider: "recraft".to_owned(),
        }
    }
}

impl VectorizePreferences {
    /// `vectorizeProviderID.value`: invalid stored values fall back to Recraft.
    pub fn provider_id(&self) -> VectorizeProviderId {
        VectorizeProviderId::parse(&self.stored_provider).unwrap_or(VectorizeProviderId::Recraft)
    }

    /// Stores the chosen id as the computed setter does; an invalid id reads back as Recraft.
    pub fn set_provider_id(&mut self, provider_id: &str) {
        self.stored_provider = provider_id.to_owned();
    }
}
