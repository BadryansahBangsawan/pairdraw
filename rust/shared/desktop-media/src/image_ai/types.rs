//! Constants and provider definitions from `src/app/editor/image-ai/types.ts` and `openai.ts`.

pub const IMAGE_AI_PROVIDER_IDS: [&str; 2] = ["openai", "openai-compatible"];
pub const BACKGROUND_SERVICE_IDS: [&str; 2] = ["image-ai", "remove-bg"];
pub const OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
/// The model asked when none is set.
pub const DEFAULT_IMAGE_AI_MODEL: &str = "gpt-image-1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageAIOrientation {
    Square,
    Landscape,
    Portrait,
}

impl ImageAIOrientation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Square => "square",
            Self::Landscape => "landscape",
            Self::Portrait => "portrait",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "square" => Some(Self::Square),
            "landscape" => Some(Self::Landscape),
            "portrait" => Some(Self::Portrait),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageAIProviderDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub key_url: Option<&'static str>,
    pub key_placeholder: &'static str,
}

pub const IMAGE_AI_PROVIDER_DEFINITIONS: [ImageAIProviderDefinition; 2] = [
    ImageAIProviderDefinition {
        id: "openai",
        name: "OpenAI",
        key_url: Some("https://platform.openai.com/api-keys"),
        key_placeholder: "sk-…",
    },
    ImageAIProviderDefinition {
        id: "openai-compatible",
        name: "OpenAI-compatible",
        key_url: None,
        key_placeholder: "API key",
    },
];

/// `imageAIProviderDefinition`: the matching definition, or the first one for an unknown id.
pub fn image_ai_provider_definition(id: &str) -> ImageAIProviderDefinition {
    IMAGE_AI_PROVIDER_DEFINITIONS
        .iter()
        .find(|definition| definition.id == id)
        .copied()
        .unwrap_or(IMAGE_AI_PROVIDER_DEFINITIONS[0])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageAIConnection {
    pub provider: ImageAIProviderDefinition,
    /// The provider's display name: for an OpenAI-compatible server its host name.
    pub provider_name: String,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageGenerationRequest {
    pub prompt: String,
    pub orientation: ImageAIOrientation,
    pub transparent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageEditRequest {
    pub image: Vec<u8>,
    pub prompt: String,
    pub transparent: bool,
}
