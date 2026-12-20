//! `src/app/editor/images/url.ts`: the image fill picker's URL reader, behind a fetch seam.

use sg_images::image_header;
use url::Url;

/// The most bytes an image fetch reads (`MAX_IMAGE_FETCH_BYTES`, `figma-api/images.ts`).
pub const MAX_IMAGE_FETCH_BYTES: usize = 64 * 1024 * 1024;

/// Why an image URL gave no image, which the image fill picker words for the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageUrlFailure {
    InvalidUrl,
    Unreachable,
    Status,
    TooLarge,
    Unsupported,
}

impl ImageUrlFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            ImageUrlFailure::InvalidUrl => "invalid-url",
            ImageUrlFailure::Unreachable => "unreachable",
            ImageUrlFailure::Status => "status",
            ImageUrlFailure::TooLarge => "too-large",
            ImageUrlFailure::Unsupported => "unsupported",
        }
    }
}

/// `ImageURLResult`.
#[derive(Clone, Debug, PartialEq)]
pub enum ImageUrlResult {
    Ok {
        bytes: Vec<u8>,
    },
    Fail {
        reason: ImageUrlFailure,
        status: Option<i64>,
    },
}

/// What a fetch returned, as much of a response as reading an image needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FetchedResponse {
    pub ok: bool,
    pub status: i64,
    /// `headers.get('content-length')`, already parsed as `Number(... ?? 0)`.
    pub content_length: f64,
    pub bytes: Vec<u8>,
}

/// A request that threw (`fetch` rejecting).
#[derive(Clone, Debug, PartialEq)]
pub struct FetchFailed;

impl std::fmt::Display for FetchFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("fetch failed")
    }
}

/// The fetch seam: `FetchFunction` in TS.
pub trait ImageFetcher {
    fn fetch(&mut self, url: &str) -> Result<FetchedResponse, FetchFailed>;
}

/// The address typed, when it is an absolute HTTP(S) URL or a data URL.
pub fn parse_image_url(text: &str) -> Option<Url> {
    let trimmed = text.trim_matches(|c: char| c.is_whitespace());
    let url = Url::parse(trimmed).ok()?;
    matches!(url.scheme(), "http" | "https" | "data").then_some(url)
}

/// The bytes of a response body, refused once it passes [`MAX_IMAGE_FETCH_BYTES`] (`readBoundedImage`).
pub fn read_bounded_image(response: &FetchedResponse) -> Result<Vec<u8>, ImageUrlFailure> {
    if response.content_length > MAX_IMAGE_FETCH_BYTES as f64 {
        return Err(ImageUrlFailure::TooLarge);
    }
    if response.bytes.len() > MAX_IMAGE_FETCH_BYTES {
        return Err(ImageUrlFailure::TooLarge);
    }
    Ok(response.bytes.clone())
}

/// The PNG, JPEG, GIF or WebP at `text`, for an image fill. Data URLs are read here, since the
/// desktop proxy takes only HTTP(S); anything else names why it gave no image, never throwing.
pub fn download_image_url(
    text: &str,
    fetcher: &mut dyn ImageFetcher,
    data_fetcher: &mut dyn ImageFetcher,
) -> ImageUrlResult {
    let Some(url) = parse_image_url(text) else {
        return ImageUrlResult::Fail {
            reason: ImageUrlFailure::InvalidUrl,
            status: None,
        };
    };
    let load: &mut dyn ImageFetcher = if url.scheme() == "data" {
        data_fetcher
    } else {
        fetcher
    };
    let Ok(response) = load.fetch(url.as_str()) else {
        return ImageUrlResult::Fail {
            reason: ImageUrlFailure::Unreachable,
            status: None,
        };
    };
    if !response.ok {
        return ImageUrlResult::Fail {
            reason: ImageUrlFailure::Status,
            status: Some(response.status),
        };
    }
    let bytes = match read_bounded_image(&response) {
        Ok(bytes) => bytes,
        Err(reason) => {
            return ImageUrlResult::Fail {
                reason,
                status: None,
            };
        }
    };
    match image_header(&bytes) {
        Some((_, width, height)) if width != 0.0 && height != 0.0 => ImageUrlResult::Ok { bytes },
        _ => ImageUrlResult::Fail {
            reason: ImageUrlFailure::Unsupported,
            status: None,
        },
    }
}
