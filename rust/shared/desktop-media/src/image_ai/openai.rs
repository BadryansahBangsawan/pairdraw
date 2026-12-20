//! OpenAI Images API client (`src/app/editor/image-ai/openai.ts`).

use serde_json::{Map, Value, json};
use url::Url;

use crate::error::MediaError;
use crate::http::{HttpClient, MultipartPart, RequestBody};
use crate::image_ai::http::{
    ImageAiFetchOptions, ImageAiRequestInit, ImageAiResponse, image_ai_failure, image_ai_fetch,
    is_raster_image, png_file, response_text,
};
use crate::image_ai::types::{
    ImageAIConnection, ImageAIOrientation, ImageEditRequest, ImageGenerationRequest,
};
use crate::js::{base64_decode, base64_is_valid, trim_js};

const GPT_IMAGE_SIZES_SQUARE: &str = "1024x1024";
const GPT_IMAGE_SIZES_LANDSCAPE: &str = "1536x1024";
const GPT_IMAGE_SIZES_PORTRAIT: &str = "1024x1536";

fn gpt_image_size(orientation: ImageAIOrientation) -> &'static str {
    match orientation {
        ImageAIOrientation::Square => GPT_IMAGE_SIZES_SQUARE,
        ImageAIOrientation::Landscape => GPT_IMAGE_SIZES_LANDSCAPE,
        ImageAIOrientation::Portrait => GPT_IMAGE_SIZES_PORTRAIT,
    }
}

fn is_gpt_image_model(model: &str) -> bool {
    model.to_lowercase().starts_with("gpt-image")
}

/// `validateImageAIBaseURL`: HTTPS, or HTTP only to this computer, with no credentials/query/hash.
pub fn validate_image_ai_base_url(raw: &str) -> Result<Url, MediaError> {
    let url = Url::parse(trim_js(raw)).map_err(|_| MediaError::type_error("Invalid URL"))?;
    let local = matches!(
        url.host_str(),
        Some("localhost") | Some("127.0.0.1") | Some("[::1]")
    );
    if url.scheme() != "https" && !(url.scheme() == "http" && local) {
        return Err(MediaError::plain(
            "The image service address must use HTTPS",
        ));
    }
    let has_credentials =
        !url.username().is_empty() || url.password().is_some_and(|password| !password.is_empty());
    let has_query = url.query().is_some_and(|query| !query.is_empty());
    let has_hash = url.fragment().is_some_and(|hash| !hash.is_empty());
    if has_credentials || has_query || has_hash {
        return Err(MediaError::plain(
            "The image service address must not carry credentials or a query",
        ));
    }
    Ok(url)
}

/// `imageAIEndpoint`: the validated root without trailing slashes, plus `/path`.
pub fn image_ai_endpoint(base_url: &str, path: &str) -> Result<String, MediaError> {
    let root = validate_image_ai_base_url(base_url)?;
    let href = root.as_str().trim_end_matches('/');
    Ok(format!("{href}/{path}"))
}

fn validate_result_url(raw: &str, base_url: &str) -> Result<Url, MediaError> {
    let url = Url::parse(raw).map_err(|_| MediaError::type_error("Invalid URL"))?;
    let base = validate_image_ai_base_url(base_url)?;
    let same_origin = url.origin().ascii_serialization() == base.origin().ascii_serialization();
    if url.scheme() != "https" && !same_origin {
        return Err(MediaError::plain(
            "The image service linked its result over an insecure address",
        ));
    }
    Ok(url)
}

fn download_result(
    http: &mut dyn HttpClient,
    raw: &str,
    connection: &ImageAIConnection,
) -> Result<Vec<u8>, MediaError> {
    let url = validate_result_url(raw, &connection.base_url)?;
    let response = image_ai_fetch(
        http,
        url.as_str(),
        ImageAiRequestInit::new("GET"),
        ImageAiFetchOptions::default(),
    )?;
    if !response.ok {
        return Err(MediaError::plain(format!(
            "Could not download the image ({})",
            response.status
        )));
    }
    Ok(response.bytes)
}

struct ImageResponseFields {
    b64_json: Option<String>,
    url: Option<String>,
}

fn parse_image_response(text: &str) -> Option<ImageResponseFields> {
    let value: Value = serde_json::from_str(text).ok()?;
    let object = value.as_object()?;
    let data = object.get("data")?.as_array()?;
    let first = data.first()?.as_object()?;
    let optional_string = |key: &str| -> Result<Option<String>, ()> {
        match first.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(()),
        }
    };
    let b64_json = optional_string("b64_json").ok()?;
    let url = optional_string("url").ok()?;
    Some(ImageResponseFields { b64_json, url })
}

fn read_image_response(
    http: &mut dyn HttpClient,
    response: &ImageAiResponse,
    connection: &ImageAIConnection,
) -> Result<Vec<u8>, MediaError> {
    let name = connection.provider_name.as_str();
    if !response.ok {
        return Err(image_ai_failure(
            name,
            response,
            &connection.api_key,
            &[401.0, 403.0],
        ));
    }
    let text = response_text(response);
    let Some(fields) = parse_image_response(&text) else {
        return Err(MediaError::plain(format!("{name} returned no image")));
    };
    let mut bytes: Option<Vec<u8>> = None;
    if let Some(b64) = fields
        .b64_json
        .filter(|value| !value.is_empty() && base64_is_valid(value))
    {
        // `js-base64`'s `toUint8Array` on Node: a canonical stream one character past a group of
        // four has no padding to complete it, and `Uint8Array.fromBase64` throws `SyntaxError`.
        let Some(decoded) = base64_decode(&b64) else {
            return Err(MediaError::syntax_error(
                "The base64 input terminates with a single character, excluding padding (=).",
            ));
        };
        bytes = Some(decoded);
    } else if let Some(url) = fields.url.filter(|value| !value.is_empty()) {
        bytes = Some(download_result(http, &url, connection)?);
    }
    match bytes {
        Some(bytes) if is_raster_image(&bytes) => Ok(bytes),
        _ => Err(MediaError::plain(format!("{name} returned no image"))),
    }
}

/// Generates one image with `images/generations`.
pub fn generate_image(
    http: &mut dyn HttpClient,
    connection: &ImageAIConnection,
    request: &ImageGenerationRequest,
) -> Result<Vec<u8>, MediaError> {
    let gpt_image = is_gpt_image_model(&connection.model);
    let mut body = Map::new();
    body.insert("model".to_owned(), json!(connection.model));
    body.insert("prompt".to_owned(), json!(request.prompt));
    body.insert("n".to_owned(), json!(1));
    body.insert(
        "size".to_owned(),
        json!(if gpt_image {
            gpt_image_size(request.orientation)
        } else {
            "1024x1024"
        }),
    );
    if gpt_image {
        body.insert("output_format".to_owned(), json!("png"));
        if request.transparent {
            body.insert("background".to_owned(), json!("transparent"));
        }
    } else {
        body.insert("response_format".to_owned(), json!("b64_json"));
    }
    let endpoint = image_ai_endpoint(&connection.base_url, "images/generations")?;
    let response = image_ai_fetch(
        http,
        &endpoint,
        ImageAiRequestInit::new("POST")
            .header("Authorization", format!("Bearer {}", connection.api_key))
            .header("Content-Type", "application/json")
            .body(RequestBody::Text(Value::Object(body).to_string())),
        ImageAiFetchOptions::default(),
    )?;
    read_image_response(http, &response, connection)
}

/// Edits an image by a prompt with `images/edits`.
pub fn edit_image(
    http: &mut dyn HttpClient,
    connection: &ImageAIConnection,
    request: &ImageEditRequest,
) -> Result<Vec<u8>, MediaError> {
    let gpt_image = is_gpt_image_model(&connection.model);
    let mut parts = vec![
        MultipartPart {
            name: "model".to_owned(),
            value: crate::http::MultipartValue::Text(connection.model.clone()),
        },
        MultipartPart {
            name: "prompt".to_owned(),
            value: crate::http::MultipartValue::Text(request.prompt.clone()),
        },
        MultipartPart {
            name: "n".to_owned(),
            value: crate::http::MultipartValue::Text("1".to_owned()),
        },
        MultipartPart {
            name: "image".to_owned(),
            value: png_file(&request.image),
        },
    ];
    if gpt_image {
        parts.push(MultipartPart {
            name: "size".to_owned(),
            value: crate::http::MultipartValue::Text("auto".to_owned()),
        });
        parts.push(MultipartPart {
            name: "output_format".to_owned(),
            value: crate::http::MultipartValue::Text("png".to_owned()),
        });
        if request.transparent {
            parts.push(MultipartPart {
                name: "background".to_owned(),
                value: crate::http::MultipartValue::Text("transparent".to_owned()),
            });
        }
    } else {
        parts.push(MultipartPart {
            name: "response_format".to_owned(),
            value: crate::http::MultipartValue::Text("b64_json".to_owned()),
        });
    }
    let endpoint = image_ai_endpoint(&connection.base_url, "images/edits")?;
    let response = image_ai_fetch(
        http,
        &endpoint,
        ImageAiRequestInit::new("POST")
            .header("Authorization", format!("Bearer {}", connection.api_key))
            .body(RequestBody::Multipart(parts)),
        ImageAiFetchOptions::default(),
    )?;
    read_image_response(http, &response, connection)
}

pub const REMOVE_BACKGROUND_PROMPT: &str = "Remove the background completely. Keep the main subject exactly as it is, with the same pose, colours, proportions and framing, on a fully transparent background.";

/// The edit prompt that keeps the subject and puts it in the scene described.
pub fn replace_background_prompt(description: &str) -> String {
    format!(
        "Keep the main subject exactly as it is, with the same pose, colours, proportions and framing, and replace everything behind it with this background: {}",
        trim_js(description)
    )
}
