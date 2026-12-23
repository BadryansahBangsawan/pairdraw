//! Tries the key of an image service with a request that costs nothing, before it is saved.
//!
//! The requests, each answered 401 or 403 for a made-up key when this was written (2026-12-23):
//! OpenAI and its look-alikes list their models, remove.bg and Recraft show the account, fal.ai
//! and QuiverAI list their models.

use desktop_media::http::{HttpClient, HttpRequest};
use desktop_media::image_ai::OPENAI_BASE_URL;
use desktop_media::stock_photo::{StockPhotoKeyCheck, StockPhotoService, check_stock_photo_key};
use desktop_media::vectorize::providers::VectorizeProviderId;

const TIMEOUT_MS: u64 = 15_000;
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Whose key it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyOwner {
    Photos(StockPhotoService),
    OpenAi,
    /// A service that speaks OpenAI's API, at this address.
    Compatible(String),
    RemoveBg,
    Vector(VectorizeProviderId),
}

fn request(owner: &KeyOwner, key: &str) -> Option<HttpRequest> {
    let bearer = format!("Bearer {key}");
    let (url, name, value) = match owner {
        KeyOwner::Photos(_) => return None,
        KeyOwner::OpenAi => (format!("{OPENAI_BASE_URL}/models"), "Authorization", bearer),
        KeyOwner::Compatible(address) => (
            format!("{}/models", address.trim_end_matches('/')),
            "Authorization",
            bearer,
        ),
        KeyOwner::RemoveBg => (
            "https://api.remove.bg/v1.0/account".to_owned(),
            "X-Api-Key",
            key.to_owned(),
        ),
        KeyOwner::Vector(VectorizeProviderId::Recraft) => (
            "https://external.api.recraft.ai/v1/users/me".to_owned(),
            "Authorization",
            bearer,
        ),
        KeyOwner::Vector(VectorizeProviderId::Fal) => (
            "https://api.fal.ai/v1/models?limit=1".to_owned(),
            "Authorization",
            format!("Key {key}"),
        ),
        KeyOwner::Vector(VectorizeProviderId::Quiver) => (
            "https://api.quiver.ai/v1/models".to_owned(),
            "Authorization",
            bearer,
        ),
    };
    let mut request = HttpRequest::new("GET", url)
        .header(name, value)
        .limits(TIMEOUT_MS, MAX_BYTES, 4096);
    // The key goes to the address asked for and nowhere else.
    request.redirect_error = true;
    Some(request)
}

/// Whether the service takes `key`.
pub fn check_key(http: &mut dyn HttpClient, owner: &KeyOwner, key: &str) -> StockPhotoKeyCheck {
    if let KeyOwner::Photos(service) = owner {
        return check_stock_photo_key(http, *service, key);
    }
    let Some(request) = request(owner, key) else {
        return StockPhotoKeyCheck::Failed;
    };
    let Ok(response) = http.fetch(&request) else {
        return StockPhotoKeyCheck::Network;
    };
    match response.status {
        200..=299 => StockPhotoKeyCheck::Ok,
        401 | 403 => StockPhotoKeyCheck::Rejected,
        429 => StockPhotoKeyCheck::RateLimited,
        // Not every look-alike lists its models; it did not refuse the key.
        400..=499 if matches!(owner, KeyOwner::Compatible(_)) => StockPhotoKeyCheck::Ok,
        _ => StockPhotoKeyCheck::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_goes_in_the_header_its_service_reads() {
        let sent = |owner: KeyOwner| {
            let request = request(&owner, "k").expect("a request");
            assert!(request.redirect_error);
            (request.url.clone(), request.headers.clone())
        };
        let header = |name: &str, value: &str| vec![(name.to_owned(), value.to_owned())];
        assert_eq!(
            sent(KeyOwner::OpenAi),
            (
                "https://api.openai.com/v1/models".to_owned(),
                header("Authorization", "Bearer k")
            )
        );
        assert_eq!(
            sent(KeyOwner::Compatible("https://ai.test/v1/".to_owned())).0,
            "https://ai.test/v1/models"
        );
        assert_eq!(sent(KeyOwner::RemoveBg).1, header("X-Api-Key", "k"));
        assert_eq!(
            sent(KeyOwner::Vector(VectorizeProviderId::Fal)).1,
            header("Authorization", "Key k")
        );
    }
}
