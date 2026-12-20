//! Failure reason mapping (`src/app/editor/image-ai/failure.ts`, the subset of
//! `classifyAIChatError` that image service errors can carry: status code and message text).

use crate::error::MediaError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureReason {
    Authentication,
    Forbidden,
    InsufficientCredit,
    ContextLimit,
    ModelNotFound,
    Network,
    RateLimit,
    RequestFailed,
    Timeout,
}

impl FailureReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Authentication => "authentication",
            Self::Forbidden => "forbidden",
            Self::InsufficientCredit => "insufficient-credit",
            Self::ContextLimit => "context-limit",
            Self::ModelNotFound => "model-not-found",
            Self::Network => "network",
            Self::RateLimit => "rate-limit",
            Self::RequestFailed => "request-failed",
            Self::Timeout => "timeout",
        }
    }
}

const CONTEXT_PHRASES: [&str; 7] = [
    "context_length_exceeded",
    "prompt is too long",
    "maximum context length",
    "context window",
    "input token count",
    "too many tokens",
    "request_too_large",
];

const CREDIT_PHRASES: [&str; 11] = [
    "insufficient credit",
    "insufficient balance",
    "insufficient quota",
    "credit balance",
    "payment required",
    "quota exceeded",
    "billing quota",
    "insufficient_quota",
    "exceeded your current quota",
    "top up",
    "top-up",
];

fn has_credit_evidence(text: &str) -> bool {
    CREDIT_PHRASES.iter().any(|phrase| text.contains(phrase))
}

fn has_context_limit_text(text: &str) -> bool {
    CONTEXT_PHRASES.iter().any(|phrase| text.contains(phrase))
}

fn has_rate_limit_window(text: &str) -> bool {
    if [
        "per second",
        "per minute",
        "per hour",
        "per day",
        "resource_exhausted",
        "quota metric",
        "requests per",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
    {
        return true;
    }
    // /rate.?limit/
    let mut rest = text;
    while let Some(index) = rest.find("rate") {
        let after = &rest[index + 4..];
        if after.starts_with("limit") {
            return true;
        }
        let mut chars = after.chars();
        if let Some(ch) = chars.next()
            && ch != '\n'
            && ch != '\r'
            && chars.as_str().starts_with("limit")
        {
            return true;
        }
        rest = &rest[index + 4..];
    }
    false
}

fn rate_limit_is_credit(text: &str) -> bool {
    let account_credit = [
        "insufficient_quota",
        "credit balance",
        "billing",
        "payment required",
        "exceeded your current quota",
    ]
    .iter()
    .any(|phrase| text.contains(phrase));
    account_credit && !has_rate_limit_window(text)
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_word_token(text: &str) -> bool {
    let mut rest = text;
    while let Some(index) = rest.find("token") {
        let before_ok = rest[..index]
            .chars()
            .next_back()
            .is_none_or(|ch| !is_word_char(ch));
        let after = &rest[index + 5..];
        let after_ok = after.chars().next().is_none_or(|ch| !is_word_char(ch));
        if before_ok && after_ok {
            return true;
        }
        rest = &rest[index + 5..];
    }
    false
}

fn message_failure_reason(text: &str) -> FailureReason {
    let auth_words =
        text.contains("expired") || text.contains("invalid") || text.contains("authentication");
    let credential =
        text.contains("key") || contains_word_token(text) || text.contains("credential");
    if auth_words && credential {
        return FailureReason::Authentication;
    }
    if text.contains("rate limit") || text.contains("too many requests") {
        return FailureReason::RateLimit;
    }
    if text.contains("model not found") || text.contains("unknown model") {
        return FailureReason::ModelNotFound;
    }
    if text.contains("failed to fetch")
        || text.contains("network")
        || text.contains("cors")
        || text.contains("connection")
    {
        return FailureReason::Network;
    }
    FailureReason::RequestFailed
}

/// Classification for a status code and error message.
pub fn classify_error(status: Option<f64>, message: &str) -> FailureReason {
    let text = message.to_lowercase();
    if status == Some(413.0) || has_context_limit_text(&text) {
        return FailureReason::ContextLimit;
    }
    if status == Some(429.0) {
        return if rate_limit_is_credit(&text) {
            FailureReason::InsufficientCredit
        } else {
            FailureReason::RateLimit
        };
    }
    match status {
        Some(401.0) => return FailureReason::Authentication,
        Some(402.0) => return FailureReason::InsufficientCredit,
        Some(403.0) => return FailureReason::Forbidden,
        Some(404.0) => return FailureReason::ModelNotFound,
        Some(408.0) => return FailureReason::Network,
        _ => {}
    }
    if status == Some(402.0) || has_credit_evidence(&text) {
        return FailureReason::InsufficientCredit;
    }
    message_failure_reason(&text)
}

/// `imageFailureReason`: typed auth/timeout errors first, then chat's status/message reasons.
pub fn image_failure_reason(error: &MediaError) -> FailureReason {
    if error.name() == "ImageAITimeoutError" {
        return FailureReason::Timeout;
    }
    if error.name() == "ImageAIAuthError" {
        return FailureReason::Authentication;
    }
    classify_error(error.status_code(), error.message())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_statuses_and_text() {
        assert_eq!(
            classify_error(Some(401.0), "x"),
            FailureReason::Authentication
        );
        assert_eq!(classify_error(Some(403.0), "x"), FailureReason::Forbidden);
        assert_eq!(
            classify_error(Some(404.0), "x"),
            FailureReason::ModelNotFound
        );
        assert_eq!(classify_error(Some(408.0), "x"), FailureReason::Network);
        assert_eq!(
            classify_error(Some(429.0), "rate limit"),
            FailureReason::RateLimit
        );
        assert_eq!(
            classify_error(Some(429.0), "insufficient_quota on account"),
            FailureReason::InsufficientCredit
        );
        assert_eq!(
            classify_error(Some(429.0), "insufficient_quota per minute"),
            FailureReason::RateLimit
        );
        assert_eq!(
            classify_error(None, "maximum context length exceeded"),
            FailureReason::ContextLimit
        );
        assert_eq!(
            classify_error(Some(400.0), "network connection reset"),
            FailureReason::Network
        );
        assert_eq!(
            classify_error(None, "max_tokens is too large"),
            FailureReason::RequestFailed
        );
        assert_eq!(
            classify_error(None, "invalid api key"),
            FailureReason::Authentication
        );
    }
}
