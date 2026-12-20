use std::fmt;

/// A failure with the JS error name (`ImageAIAuthError`, `VectorizeAuthError`, `TypeError`, ...)
/// and the message the TS code would show.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaError {
    name: String,
    message: String,
    status_code: Option<f64>,
}

impl MediaError {
    pub fn new(name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
            status_code: None,
        }
    }

    pub fn plain(message: impl Into<String>) -> Self {
        Self::new("Error", message)
    }

    pub fn type_error(message: impl Into<String>) -> Self {
        Self::new("TypeError", message)
    }

    pub fn syntax_error(message: impl Into<String>) -> Self {
        Self::new("SyntaxError", message)
    }

    pub fn with_status(mut self, status: impl Into<f64>) -> Self {
        self.status_code = Some(status.into());
        self
    }

    /// `ImageAIAuthError`: `${service} rejected the API key`.
    pub fn image_ai_auth(service: &str) -> Self {
        Self::new(
            "ImageAIAuthError",
            format!("{service} rejected the API key"),
        )
    }

    /// `ImageAITimeoutError`.
    pub fn image_ai_timeout() -> Self {
        Self::new(
            "ImageAITimeoutError",
            "The image service did not answer in time",
        )
    }

    /// `ImageAIRequestError`: `${service} failed (${status})` with `: ${detail}` when present.
    pub fn image_ai_request(service: &str, status: f64, detail: &str) -> Self {
        let shown = crate::js::number_to_string(status);
        let message = if detail.is_empty() {
            format!("{service} failed ({shown})")
        } else {
            format!("{service} failed ({shown}): {detail}")
        };
        Self::new("ImageAIRequestError", message).with_status(status)
    }

    /// `VectorizeAuthError`: `${provider} API key was rejected`.
    pub fn vectorize_auth(provider: &str) -> Self {
        Self::new(
            "VectorizeAuthError",
            format!("{provider} API key was rejected"),
        )
    }

    /// `VectorizeTimeoutError`.
    pub fn vectorize_timeout() -> Self {
        Self::new("VectorizeTimeoutError", "Vectorization request timed out")
    }

    /// `CredentialStoreError` for a bad credential reference.
    pub fn invalid_reference() -> Self {
        Self::new("CredentialStoreError", "Credential reference is invalid")
    }

    /// `CredentialStoreError` for a bad credential value.
    pub fn invalid_value() -> Self {
        Self::new("CredentialStoreError", "Credential value is invalid")
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn status_code(&self) -> Option<f64> {
        self.status_code
    }

    pub fn is_auth(&self) -> bool {
        matches!(
            self.name.as_str(),
            "ImageAIAuthError" | "VectorizeAuthError"
        )
    }

    pub fn is_timeout(&self) -> bool {
        matches!(
            self.name.as_str(),
            "ImageAITimeoutError" | "VectorizeTimeoutError"
        )
    }
}

impl fmt::Display for MediaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.name, self.message)
    }
}

impl std::error::Error for MediaError {}
