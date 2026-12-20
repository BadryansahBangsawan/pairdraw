//! The Rust port of `rust/parity/desktop-media/driver.ts`: the same JSON script, executed on
//! `rust/shared/desktop-media`.

use std::cell::Cell;
use std::sync::{LazyLock, Mutex, MutexGuard};

use desktop_media::credentials::{
    CredentialBackend, CredentialError, CredentialRef, CredentialStatus, MemoryCredentialBackend,
    credential_key, credential_ref, credential_ref_from_key, validate_credential_value,
};
use desktop_media::error::MediaError;
use desktop_media::http::{
    HttpRequest, MultipartValue, RecordedHttp, RequestBody, ScriptedOutcome, ScriptedResponse,
};
use desktop_media::image_ai::agent::{agent_result, vectorize_agent_result};
use desktop_media::image_ai::apply::{
    FillColor, FillState, apply_generated_image_fill, apply_generated_image_to_fill,
    generated_file_name, orientation_for, replace_image_fill,
};
use desktop_media::image_ai::credentials::{
    image_ai_credential_refs, image_ai_credential_status, resolve_image_ai_credential,
    set_image_ai_credential,
};
use desktop_media::image_ai::failure::image_failure_reason;
use desktop_media::image_ai::http::{
    ImageAiResponse, image_ai_failure, is_raster_image, redact_secret,
};
use desktop_media::image_ai::openai::{
    edit_image, generate_image, replace_background_prompt, validate_image_ai_base_url,
};
use desktop_media::image_ai::preferences::{ImageAiPreferences, resolved_image_ai_model};
use desktop_media::image_ai::prepare::ImagePrepareEngine;
use desktop_media::image_ai::remove_bg::remove_background_with_remove_bg;
use desktop_media::image_ai::request::{
    ImageAiOutcome, background_service_name, image_service_name, request_background_removal,
    request_background_replacement, request_image_generation, request_svg_generation,
    svg_service_name,
};
use desktop_media::image_ai::svg::generate_svg_with_service;
use desktop_media::image_ai::types::{
    ImageAIConnection, ImageAIOrientation, ImageEditRequest, ImageGenerationRequest,
    image_ai_provider_definition,
};
use desktop_media::js::{base64_decode, base64_encode};
use desktop_media::js::{expand_surrogate_markers, json_parse_error, json_parse_error_marked};
use desktop_media::stock_photo::{
    StockPhotoClient, StockPhotoOrientation, StockPhotoResult, StockPhotoSearchOptions,
    StockPhotoService, check_stock_photo_key,
};
use desktop_media::vectorize::credentials::{
    resolve_vectorize_credential, set_vectorize_credential, vectorize_credential_ref,
    vectorize_credential_status,
};
use desktop_media::vectorize::preferences::VectorizePreferences;
use desktop_media::vectorize::providers::{
    VectorizeProviderId, extract_vectorized_svg_url, get_vectorize_provider,
    validate_vectorized_asset_url, vectorize,
};
use desktop_media::vectorize::request::{
    VectorSvgResult, VectorizePreparer, request_vector_svg, selected_vectorize_provider,
};
use serde_json::{Map, Value, json};

// ---------------------------------------------------------------------------------------------
// Validation (mirrors `rust/parity/desktop-media/validate.ts`)
// ---------------------------------------------------------------------------------------------

type Obj = Map<String, Value>;

fn bad(message: &str) -> String {
    format!("TypeError: invalid script: {message}")
}

fn as_rec(value: &Value) -> Option<&Obj> {
    value.as_object()
}

fn req_str(obj: &Obj, key: &str) -> Result<(), String> {
    if !matches!(obj.get(key), Some(Value::String(_))) {
        return Err(bad(&format!("{key} must be a string")));
    }
    Ok(())
}

fn opt_str(obj: &Obj, key: &str) -> Result<(), String> {
    if let Some(value) = obj.get(key)
        && !value.is_string()
    {
        return Err(bad(&format!("{key} must be a string")));
    }
    Ok(())
}

fn req_bool(obj: &Obj, key: &str) -> Result<(), String> {
    if !matches!(obj.get(key), Some(Value::Bool(_))) {
        return Err(bad(&format!("{key} must be a boolean")));
    }
    Ok(())
}

fn req_num(obj: &Obj, key: &str) -> Result<(), String> {
    if !matches!(obj.get(key), Some(Value::Number(_))) {
        return Err(bad(&format!("{key} must be a number")));
    }
    Ok(())
}

fn opt_num(obj: &Obj, key: &str) -> Result<(), String> {
    if let Some(value) = obj.get(key)
        && !value.is_number()
    {
        return Err(bad(&format!("{key} must be a number")));
    }
    Ok(())
}

fn req_nullable_str(obj: &Obj, key: &str) -> Result<(), String> {
    match obj.get(key) {
        Some(Value::Null) | Some(Value::String(_)) => Ok(()),
        _ => Err(bad(&format!("{key} must be a string or null"))),
    }
}

fn req_enum(obj: &Obj, key: &str, values: &[&str]) -> Result<(), String> {
    req_str(obj, key)?;
    let value = obj.get(key).and_then(Value::as_str).unwrap_or_default();
    if !values.contains(&value) {
        return Err(bad(&format!("{key} must be one of {}", values.join(", "))));
    }
    Ok(())
}

fn opt_enum(obj: &Obj, key: &str, values: &[&str]) -> Result<(), String> {
    if obj.contains_key(key) {
        req_enum(obj, key, values)?;
    }
    Ok(())
}

fn req_str_arr(obj: &Obj, key: &str) -> Result<(), String> {
    let Some(value) = obj.get(key) else {
        return Err(bad(&format!("{key} must be an array of strings")));
    };
    let Some(items) = value.as_array() else {
        return Err(bad(&format!("{key} must be an array of strings")));
    };
    if !items.iter().all(Value::is_string) {
        return Err(bad(&format!("{key} must be an array of strings")));
    }
    Ok(())
}

fn is_b64(value: &str) -> bool {
    let bytes = value.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return false;
    }
    let is_alpha = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/');
    let Some(first_pad) = bytes.iter().position(|byte| *byte == b'=') else {
        return bytes.iter().all(|byte| is_alpha(*byte));
    };
    let pad = bytes.len() - first_pad;
    pad <= 2
        && bytes[first_pad..].iter().all(|byte| *byte == b'=')
        && bytes[..first_pad].iter().all(|byte| is_alpha(*byte))
}

fn req_b64(obj: &Obj, key: &str) -> Result<(), String> {
    req_str(obj, key)?;
    let value = obj.get(key).and_then(Value::as_str).unwrap_or_default();
    if !is_b64(value) {
        return Err(bad(&format!("{key} must be base64")));
    }
    Ok(())
}

fn req_rec<'a>(obj: &'a Obj, key: &str) -> Result<&'a Obj, String> {
    obj.get(key)
        .and_then(as_rec)
        .ok_or_else(|| bad(&format!("{key} must be an object")))
}

fn req_arr<'a>(obj: &'a Obj, key: &str) -> Result<&'a Vec<Value>, String> {
    obj.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| bad(&format!("{key} must be an array")))
}

fn validate_responses(obj: &Obj) -> Result<(), String> {
    let responses = req_arr(obj, "responses")?;
    for (index, value) in responses.iter().enumerate() {
        let Some(record) = as_rec(value) else {
            return Err(bad(&format!("responses[{index}] must be an object")));
        };
        opt_enum(record, "kind", &["response", "network", "timeout"])?;
        opt_num(record, "status")?;
        opt_str(record, "url")?;
        opt_str(record, "statusText")?;
        if let Some(headers) = record.get("headers") {
            let Some(headers) = headers.as_object() else {
                return Err(bad(&format!(
                    "responses[{index}].headers must be an object"
                )));
            };
            if !headers.values().all(Value::is_string) {
                return Err(bad(&format!(
                    "responses[{index}].headers values must be strings"
                )));
            }
        }
        if record.contains_key("bodyB64") {
            req_str(record, "bodyB64")?;
            let value = record
                .get("bodyB64")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !is_b64(value) {
                return Err(bad(&format!("responses[{index}].bodyB64 must be base64")));
            }
        }
    }
    Ok(())
}

fn validate_fill_value(fill: &Obj, key: &str) -> Result<(), String> {
    req_str(fill, "type")?;
    req_bool(fill, "visible")?;
    opt_str(fill, "imageHash")?;
    opt_str(fill, "imageScaleMode")?;
    if let Some(opacity) = fill.get("opacity")
        && !opacity.is_number()
    {
        return Err(bad(&format!("{key}.opacity must be a number")));
    }
    if let Some(color) = fill.get("color") {
        let Some(color) = color.as_object() else {
            return Err(bad(&format!("{key}.color must be an object")));
        };
        for channel in ["r", "g", "b", "a"] {
            if !matches!(color.get(channel), Some(Value::Number(_))) {
                return Err(bad(&format!("{key}.color.{channel} must be a number")));
            }
        }
    }
    Ok(())
}

fn validate_preferences(obj: &Obj) -> Result<(), String> {
    let preferences = req_rec(obj, "preferences")?;
    opt_str(preferences, "provider")?;
    opt_str(preferences, "baseUrl")?;
    opt_str(preferences, "model")?;
    opt_str(preferences, "backgroundService")?;
    opt_str(preferences, "vectorizeProvider")?;
    Ok(())
}

fn validate_optional_credentials(obj: &Obj) -> Result<(), String> {
    let Some(credentials) = obj.get("credentials") else {
        return Ok(());
    };
    let Some(credentials) = credentials.as_object() else {
        return Err(bad("credentials must be an object"));
    };
    for value in credentials.values() {
        if !value.is_null() && !value.is_string() {
            return Err(bad("credentials values must be strings or null"));
        }
    }
    Ok(())
}

fn validate_credentials(obj: &Obj) -> Result<(), String> {
    let credentials = req_rec(obj, "credentials")?;
    for value in credentials.values() {
        if !value.is_null() && !value.is_string() {
            return Err(bad("credentials values must be strings or null"));
        }
    }
    Ok(())
}

fn validate_prepare(obj: &Obj) -> Result<(), String> {
    let prepare = req_rec(obj, "prepare")?;
    req_enum(prepare, "decode", &["ok", "null"])?;
    req_num(prepare, "width")?;
    req_num(prepare, "height")?;
    req_bool(prepare, "surfaceNull")?;
    req_enum(prepare, "encoded", &["bytes", "null", "empty"])?;
    req_b64(prepare, "encodedB64")?;
    Ok(())
}

fn validate_request_fields(obj: &Obj) -> Result<(), String> {
    let request = req_rec(obj, "request")?;
    req_str(request, "prompt")?;
    req_enum(request, "orientation", &["square", "landscape", "portrait"])?;
    req_bool(request, "transparent")?;
    req_str(request, "description")?;
    req_b64(request, "bytesB64")?;
    Ok(())
}

fn validate_options(obj: &Obj) -> Result<(), String> {
    let options = req_rec(obj, "options")?;
    req_num(options, "perPage")?;
    opt_num(options, "page")?;
    opt_enum(options, "orientation", &["landscape", "portrait", "square"])?;
    req_num(options, "targetDim")?;
    Ok(())
}

fn validate_photo(obj: &Obj) -> Result<(), String> {
    let photo = req_rec(obj, "photo")?;
    req_str(photo, "sourceId")?;
    req_str(photo, "url")?;
    req_str(photo, "thumbnailURL")?;
    req_num(photo, "width")?;
    req_num(photo, "height")?;
    req_str(photo, "photographer")?;
    req_str(photo, "photographerURL")?;
    req_str(photo, "pageURL")?;
    Ok(())
}

fn validate_script(parsed: &Obj) -> Result<(), String> {
    let op = match parsed.get("op").and_then(Value::as_str) {
        Some(op) => op,
        None => return Err(bad("op must be a string")),
    };
    match op {
        "imageAiGenerate" => {
            req_str(parsed, "provider")?;
            req_str(parsed, "baseUrl")?;
            req_str(parsed, "model")?;
            req_str(parsed, "apiKey")?;
            req_str(parsed, "prompt")?;
            req_enum(parsed, "orientation", &["square", "landscape", "portrait"])?;
            req_bool(parsed, "transparent")?;
            validate_responses(parsed)?;
        }
        "imageAiEdit" => {
            req_str(parsed, "provider")?;
            req_str(parsed, "baseUrl")?;
            req_str(parsed, "model")?;
            req_str(parsed, "apiKey")?;
            req_b64(parsed, "imageB64")?;
            req_str(parsed, "prompt")?;
            req_bool(parsed, "transparent")?;
            validate_responses(parsed)?;
        }
        "imageAiRemoveBg" => {
            req_str(parsed, "apiKey")?;
            req_b64(parsed, "imageB64")?;
            validate_responses(parsed)?;
        }
        "imageAiSvg" => {
            req_enum(parsed, "providerID", &["recraft", "fal", "quiver"])?;
            req_str(parsed, "service")?;
            req_str(parsed, "prompt")?;
            req_str(parsed, "apiKey")?;
            validate_responses(parsed)?;
        }
        "imageAiHelpers" => {
            req_str(parsed, "redactText")?;
            req_str(parsed, "secret")?;
            req_b64(parsed, "rasterB64")?;
            req_str(parsed, "validateBase")?;
            req_str(parsed, "providerId")?;
            req_str(parsed, "description")?;
            let failure = req_rec(parsed, "failure")?;
            req_str(failure, "service")?;
            req_num(failure, "status")?;
            req_str(failure, "text")?;
            req_str(failure, "secret")?;
            let statuses = req_arr(failure, "authStatuses")?;
            if !statuses.iter().all(Value::is_number) {
                return Err(bad("failure.authStatuses must be numbers"));
            }
        }
        "imageAiFailureReason" => {
            req_enum(
                parsed,
                "kind",
                &["auth", "timeout", "request", "plain", "type", "syntax"],
            )?;
            let kind = parsed
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if kind == "auth" {
                req_str(parsed, "service")?;
            } else if kind != "timeout" {
                req_str(parsed, "message")?;
                if kind == "request" {
                    req_num(parsed, "statusCode")?;
                } else {
                    opt_num(parsed, "statusCode")?;
                }
            }
        }
        "vectorizeProvider" => {
            req_enum(parsed, "providerID", &["recraft", "fal", "quiver"])?;
            req_b64(parsed, "pngB64")?;
            req_str(parsed, "apiKey")?;
            validate_responses(parsed)?;
        }
        "vectorizeHelpers" => {
            req_str(parsed, "extractJson")?;
            req_enum(parsed, "validateProvider", &["recraft", "fal", "quiver"])?;
            req_str(parsed, "validateURL")?;
        }
        "vectorizeRequest" => {
            req_str(parsed, "providerID")?;
            req_nullable_str(parsed, "key")?;
            req_b64(parsed, "pngB64")?;
            req_enum(parsed, "preprocess", &["bytes", "null"])?;
            req_b64(parsed, "preprocessPngB64")?;
            req_bool(parsed, "storeCk")?;
            validate_responses(parsed)?;
        }
        "imageAiRequest" => {
            req_enum(
                parsed,
                "action",
                &[
                    "generate",
                    "remove-background",
                    "replace-background",
                    "svg",
                    "names",
                ],
            )?;
            validate_preferences(parsed)?;
            validate_credentials(parsed)?;
            validate_prepare(parsed)?;
            validate_request_fields(parsed)?;
            validate_responses(parsed)?;
        }
        "stockSearch" => {
            req_enum(parsed, "service", &["pexels", "unsplash"])?;
            req_str(parsed, "key")?;
            req_enum(parsed, "mode", &["search", "browse"])?;
            req_str(parsed, "query")?;
            validate_options(parsed)?;
            validate_responses(parsed)?;
        }
        "stockCheckKey" => {
            req_enum(parsed, "service", &["pexels", "unsplash"])?;
            req_str(parsed, "key")?;
            validate_responses(parsed)?;
        }
        "stockReportUse" => {
            req_enum(parsed, "service", &["pexels", "unsplash"])?;
            req_str(parsed, "key")?;
            req_str(parsed, "query")?;
            req_bool(parsed, "reportMissing")?;
            validate_responses(parsed)?;
        }
        "photoDownload" => {
            req_enum(parsed, "service", &["pexels", "unsplash"])?;
            req_str(parsed, "key")?;
            req_nullable_str(parsed, "seedQuery")?;
            validate_photo(parsed)?;
            validate_responses(parsed)?;
        }
        "orientationFor" => {
            req_num(parsed, "width")?;
            req_num(parsed, "height")?;
        }
        "credentials" => {
            req_enum(
                parsed,
                "action",
                &[
                    "image-status",
                    "image-set",
                    "image-resolve",
                    "vectorize-status",
                    "vectorize-set",
                    "vectorize-resolve",
                    "refs",
                    "key",
                    "from-key",
                    "ref",
                    "validate",
                ],
            )?;
            let action = string_field(parsed, "action");
            if action.starts_with("image-") {
                req_str(parsed, "id")?;
                if action == "image-set" {
                    req_str(parsed, "value")?;
                }
            } else if action.starts_with("vectorize-") {
                req_enum(parsed, "provider", &["recraft", "fal", "quiver"])?;
                if action == "vectorize-set" {
                    req_str(parsed, "value")?;
                }
            } else if action == "key" || action == "ref" {
                req_str(parsed, "integrationId")?;
                req_str(parsed, "field")?;
                opt_str(parsed, "profileId")?;
            } else if action == "from-key" {
                req_str(parsed, "key")?;
            } else if action == "validate" {
                req_str(parsed, "value")?;
            }
            validate_optional_credentials(parsed)?;
        }
        "preferences" => validate_preferences(parsed)?,
        "mediaAgent" => {
            req_enum(parsed, "kind", &["image", "vectorize"])?;
            req_enum(
                parsed,
                "action",
                &[
                    "generateImage",
                    "removeBackground",
                    "replaceBackground",
                    "generateSVG",
                    "vectorize",
                ],
            )?;
            validate_preferences(parsed)?;
            validate_credentials(parsed)?;
            validate_prepare(parsed)?;
            validate_request_fields(parsed)?;
            validate_responses(parsed)?;
        }
        "imageAiApply" => {
            req_enum(
                parsed,
                "action",
                &["generated", "replace", "toFill", "placeImage", "placeSvg"],
            )?;
            req_str(parsed, "nodeType")?;
            let fills = req_arr(parsed, "fills")?;
            for (index, fill) in fills.iter().enumerate() {
                let Some(fill) = fill.as_object() else {
                    return Err(bad(&format!("fills[{index}] must be an object")));
                };
                validate_fill_value(fill, &format!("fills[{index}]"))?;
            }
            req_str(parsed, "nodeId")?;
            req_nullable_str(parsed, "previousHash")?;
            req_num(parsed, "fillIndex")?;
            req_b64(parsed, "bytesB64")?;
            req_str(parsed, "label")?;
            req_str_arr(parsed, "selectedIds")?;
            req_str_arr(parsed, "nextSelection")?;
            req_str(parsed, "name")?;
            req_str(parsed, "svg")?;
            req_bool(parsed, "pasteResult")?;
        }
        _ => return Err(format!("unknown op: {op}")),
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Shared JSON helpers
// ---------------------------------------------------------------------------------------------

fn string_field<'a>(obj: &'a Obj, key: &str) -> &'a str {
    obj.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn number_field(obj: &Obj, key: &str) -> f64 {
    obj.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn optional_string_field(obj: &Obj, key: &str) -> Option<String> {
    obj.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn optional_number_field(obj: &Obj, key: &str) -> Option<f64> {
    obj.get(key).and_then(Value::as_f64)
}

fn decode_b64_field(obj: &Obj, key: &str) -> Vec<u8> {
    let text = string_field(obj, key);
    base64_decode(text).unwrap_or_default()
}

/// A JSON number node whose printed form is `JSON.stringify(value)` (`Number.prototype.toString`).
fn js_number(value: f64) -> Value {
    if !value.is_finite() {
        return Value::Null;
    }
    let text = desktop_media::js::number_to_string(value);
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn error_json(error: &MediaError) -> Value {
    let mut out = Map::new();
    let name = error.name();
    out.insert("name".to_owned(), Value::from(name));
    let message = if name == "ValiError" {
        "Invalid response shape"
    } else {
        error.message()
    };
    out.insert("message".to_owned(), Value::from(message));
    if let Some(status) = error.status_code() {
        out.insert("statusCode".to_owned(), js_number(status));
    }
    Value::Object(out)
}

fn make_outcome(result: &Result<Value, MediaError>) -> Value {
    match result {
        Ok(value) => json!({ "status": "ok", "value": value }),
        Err(error) => json!({ "status": "error", "error": error_json(error) }),
    }
}

fn request_json(request: &HttpRequest) -> Value {
    let mut headers: Vec<(String, String)> = Vec::new();
    for (name, value) in &request.headers {
        let name = name.to_ascii_lowercase();
        let value = value
            .trim_matches(|character| matches!(character, '\t' | '\n' | '\r' | ' '))
            .to_owned();
        if let Some(existing) = headers.iter_mut().find(|(key, _)| *key == name) {
            existing.1.push_str(", ");
            existing.1.push_str(&value);
        } else {
            headers.push((name, value));
        }
    }
    headers.sort_by(|a, b| a.0.cmp(&b.0));
    let headers: Vec<Value> = headers
        .into_iter()
        .map(|(name, value)| json!([name, value]))
        .collect();
    let body = match &request.body {
        RequestBody::None => Value::Null,
        RequestBody::Text(text) => json!({ "text": text }),
        RequestBody::Multipart(parts) => {
            let parts: Vec<Value> = parts
                .iter()
                .map(|part| match &part.value {
                    MultipartValue::Text(text) => {
                        json!({ "name": part.name, "text": text })
                    }
                    MultipartValue::File {
                        filename,
                        content_type,
                        bytes,
                    } => json!({
                        "name": part.name,
                        "filename": filename,
                        "type": content_type,
                        "bytesB64": base64_encode(bytes),
                    }),
                })
                .collect();
            json!({ "multipart": parts })
        }
    };
    let mut out = Map::new();
    out.insert("method".to_owned(), Value::from(request.method.clone()));
    out.insert("url".to_owned(), Value::from(request.url.clone()));
    out.insert("headers".to_owned(), Value::Array(headers));
    out.insert("body".to_owned(), body);
    Value::Object(out)
}

fn run_with_http<F>(script: &Obj, run: F) -> Value
where
    F: FnOnce(&mut RecordedHttp) -> Result<Value, MediaError>,
{
    let responses = script
        .get("responses")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut outcomes: Vec<ScriptedOutcome> = responses
        .iter()
        .filter_map(Value::as_object)
        .map(|response| {
            let kind = response
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("response");
            match kind {
                "network" => ScriptedOutcome::Network("fetch failed".to_owned()),
                "timeout" => ScriptedOutcome::Timeout,
                _ => {
                    let status = response
                        .get("status")
                        .and_then(Value::as_f64)
                        .unwrap_or(200.0);
                    let status_text = string_field(response, "statusText").to_owned();
                    let url = string_field(response, "url").to_owned();
                    let headers: Vec<(String, String)> = response
                        .get("headers")
                        .and_then(Value::as_object)
                        .map(|headers| {
                            headers
                                .iter()
                                .filter_map(|(name, value)| {
                                    value.as_str().map(|value| (name.clone(), value.to_owned()))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let no_body = status == 204.0 || status == 205.0 || status == 304.0;
                    let body = if no_body {
                        Vec::new()
                    } else {
                        decode_b64_field(response, "bodyB64")
                    };
                    let mut scripted = ScriptedResponse::new(200, headers, body);
                    scripted.status = status;
                    scripted.status_text = status_text;
                    scripted.url = url;
                    ScriptedOutcome::Response(scripted)
                }
            }
        })
        .collect();
    // The TS harness throws `fetch failed` when a request finds no scripted response left.
    for _ in 0..8 {
        outcomes.push(ScriptedOutcome::Network("fetch failed".to_owned()));
    }
    let mut http = RecordedHttp::new(outcomes);
    let result = run(&mut http);
    let outcome = make_outcome(&result);
    let requests: Vec<Value> = http.requests().iter().map(request_json).collect();
    let mut out = Map::new();
    out.insert("outcome".to_owned(), outcome);
    out.insert("requests".to_owned(), Value::Array(requests));
    Value::Object(out)
}

fn run_plain<F>(run: F) -> Value
where
    F: FnOnce() -> Result<Value, MediaError>,
{
    let result = run();
    let outcome = make_outcome(&result);
    let mut out = Map::new();
    out.insert("outcome".to_owned(), outcome);
    out.insert("requests".to_owned(), Value::Array(Vec::new()));
    Value::Object(out)
}

fn finish(result: Value) -> String {
    expand_surrogate_markers(&result.to_string())
}

// ---------------------------------------------------------------------------------------------
// Credentials / preferences helpers
// ---------------------------------------------------------------------------------------------

/// The TS stock-photo module keeps one provider/download state for the app session; the driver
/// replays scripts against one [`StockPhotoClient`] session just as the app does.
static STOCK_SESSION: LazyLock<Mutex<StockPhotoClient>> =
    LazyLock::new(|| Mutex::new(StockPhotoClient::new()));

fn lock_stock_session() -> Result<MutexGuard<'static, StockPhotoClient>, MediaError> {
    STOCK_SESSION
        .lock()
        .map_err(|_| MediaError::plain("stock photo session lock poisoned"))
}

fn make_backend(credentials: Option<&Obj>) -> MemoryCredentialBackend {
    let backend = MemoryCredentialBackend::new();
    if let Some(credentials) = credentials {
        for (key, value) in credentials {
            if let Some(value) = value.as_str() {
                let _ = backend.write(key, value);
            }
        }
    }
    backend
}

fn install_vectorize_key(provider_id: &str, key: Option<&str>) -> MemoryCredentialBackend {
    let backend = MemoryCredentialBackend::new();
    if let Some(key) = key {
        let account = format!("v1:vectorize-{provider_id}:default:api-key");
        let _ = backend.write(&account, key);
    }
    backend
}

fn resolve_key(backend: &dyn CredentialBackend, key: &str) -> Option<String> {
    backend
        .read(key)
        .ok()
        .flatten()
        .filter(|value| !value.is_empty())
}

fn credential_error(error: CredentialError) -> MediaError {
    MediaError::new("CredentialStoreError", error.message)
}

fn credential_status_name(status: CredentialStatus) -> &'static str {
    match status {
        CredentialStatus::Configured => "configured",
        CredentialStatus::Missing => "missing",
        CredentialStatus::Locked => "locked",
        CredentialStatus::Unavailable => "unavailable",
    }
}

fn credential_ref_json(reference: &CredentialRef) -> Value {
    let mut out = Map::new();
    out.insert(
        "integrationId".to_owned(),
        Value::from(reference.integration_id.clone()),
    );
    out.insert(
        "profileId".to_owned(),
        Value::from(reference.profile_id.clone()),
    );
    out.insert("field".to_owned(), Value::from(reference.field.clone()));
    Value::Object(out)
}

fn vectorize_provider_field(script: &Obj) -> Result<VectorizeProviderId, MediaError> {
    VectorizeProviderId::parse(string_field(script, "provider"))
        .ok_or_else(MediaError::invalid_reference)
}

fn run_credentials(script: &Obj) -> Result<Value, MediaError> {
    let backend = make_backend(script.get("credentials").and_then(Value::as_object));
    match string_field(script, "action") {
        "image-status" => {
            let status = image_ai_credential_status(&backend, string_field(script, "id"))
                .map_err(credential_error)?;
            Ok(Value::from(credential_status_name(status)))
        }
        "image-set" => {
            set_image_ai_credential(
                &backend,
                string_field(script, "id"),
                string_field(script, "value"),
            )
            .map_err(credential_error)?;
            Ok(Value::Null)
        }
        "image-resolve" => {
            let value = resolve_image_ai_credential(&backend, string_field(script, "id"))
                .map_err(credential_error)?;
            Ok(value.map(Value::from).unwrap_or(Value::Null))
        }
        "vectorize-status" => {
            let provider = vectorize_provider_field(script)?;
            let status =
                vectorize_credential_status(&backend, provider).map_err(credential_error)?;
            Ok(Value::from(credential_status_name(status)))
        }
        "vectorize-set" => {
            let provider = vectorize_provider_field(script)?;
            set_vectorize_credential(&backend, provider, string_field(script, "value"))
                .map_err(credential_error)?;
            Ok(Value::Null)
        }
        "vectorize-resolve" => {
            let provider = vectorize_provider_field(script)?;
            let value =
                resolve_vectorize_credential(&backend, provider).map_err(credential_error)?;
            Ok(value.map(Value::from).unwrap_or(Value::Null))
        }
        "refs" => {
            let image = image_ai_credential_refs().map_err(|_| MediaError::invalid_reference())?;
            let image_values: Vec<Value> = image.iter().map(credential_ref_json).collect();
            let mut vectorize_values = Vec::new();
            for provider in [
                VectorizeProviderId::Recraft,
                VectorizeProviderId::Fal,
                VectorizeProviderId::Quiver,
            ] {
                let reference = vectorize_credential_ref(provider)
                    .map_err(|_| MediaError::invalid_reference())?;
                vectorize_values.push(credential_ref_json(&reference));
            }
            let mut out = Map::new();
            out.insert("image".to_owned(), Value::Array(image_values));
            out.insert("vectorize".to_owned(), Value::Array(vectorize_values));
            Ok(Value::Object(out))
        }
        "key" => {
            let profile = script
                .get("profileId")
                .and_then(Value::as_str)
                .unwrap_or("default");
            let reference = CredentialRef {
                integration_id: string_field(script, "integrationId").to_owned(),
                profile_id: profile.to_owned(),
                field: string_field(script, "field").to_owned(),
            };
            Ok(Value::from(credential_key(&reference)?))
        }
        "from-key" => Ok(credential_ref_from_key(string_field(script, "key"))
            .map(|reference| credential_ref_json(&reference))
            .unwrap_or(Value::Null)),
        "ref" => {
            let profile = script
                .get("profileId")
                .and_then(Value::as_str)
                .unwrap_or("default");
            let reference = credential_ref(
                string_field(script, "integrationId"),
                string_field(script, "field"),
                profile,
            )?;
            Ok(credential_ref_json(&reference))
        }
        "validate" => {
            validate_credential_value(string_field(script, "value"))?;
            Ok(Value::Null)
        }
        action => Err(MediaError::plain(format!("unknown action: {action}"))),
    }
}

fn apply_script_preferences(script: &Obj) -> (ImageAiPreferences, VectorizePreferences) {
    let preferences = script.get("preferences").and_then(Value::as_object);
    let mut prefs = ImageAiPreferences::default();
    let mut vectorize = VectorizePreferences::default();
    if let Some(preferences) = preferences {
        if let Some(value) = preferences.get("provider").and_then(Value::as_str) {
            prefs.set_provider_id(value);
        }
        if let Some(value) = preferences.get("baseUrl").and_then(Value::as_str) {
            prefs.set_base_url(value);
        }
        if let Some(value) = preferences.get("model").and_then(Value::as_str) {
            prefs.set_model(value);
        }
        if let Some(value) = preferences.get("backgroundService").and_then(Value::as_str) {
            prefs.set_background_service_id(value);
        }
        if let Some(value) = preferences.get("vectorizeProvider").and_then(Value::as_str) {
            vectorize.set_provider_id(value);
        }
    }
    (prefs, vectorize)
}

fn bytes_result(bytes: &[u8]) -> Value {
    let mut out = Map::new();
    out.insert("bytesB64".to_owned(), Value::from(base64_encode(bytes)));
    Value::Object(out)
}

fn svg_result(svg: &str) -> Value {
    let mut out = Map::new();
    out.insert("svg".to_owned(), Value::from(svg));
    Value::Object(out)
}

fn run_media_agent(script: &Obj, http: &mut RecordedHttp) -> Result<Value, MediaError> {
    let (preferences, vectorize_preferences) = apply_script_preferences(script);
    let backend = make_backend(script.get("credentials").and_then(Value::as_object));
    let prepare = script
        .get("prepare")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut engine = prepare_engine(&prepare);
    let request_fields = script
        .get("request")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let bytes = decode_b64_field(&request_fields, "bytesB64");
    if string_field(script, "kind") == "vectorize" {
        let provider = selected_vectorize_provider(&vectorize_preferences);
        let api_key = resolve_vectorize_credential(&backend, provider).map_err(credential_error)?;
        let mut preparer = ScriptedPreparer {
            bytes: Some(bytes.clone()),
        };
        let mut on_request = || {};
        let result = request_vector_svg(
            http,
            provider,
            api_key,
            &bytes,
            &mut preparer,
            &mut on_request,
        );
        let svg = vectorize_agent_result(provider.definition().name, result)?;
        return Ok(svg_result(&svg));
    }
    let mut on_request = || {};
    match string_field(script, "action") {
        "generateImage" => {
            let request = ImageGenerationRequest {
                prompt: string_field(&request_fields, "prompt").to_owned(),
                orientation: orientation_from(string_field(&request_fields, "orientation")),
                transparent: request_fields
                    .get("transparent")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            };
            let outcome =
                request_image_generation(http, &preferences, &backend, &request, &mut on_request);
            let value = agent_result(outcome)?;
            Ok(bytes_result(&value))
        }
        "removeBackground" => {
            let outcome = request_background_removal(
                http,
                &preferences,
                &backend,
                &mut engine,
                &bytes,
                &mut on_request,
            );
            let value = agent_result(outcome)?;
            Ok(bytes_result(&value))
        }
        "replaceBackground" => {
            let outcome = request_background_replacement(
                http,
                &preferences,
                &backend,
                &mut engine,
                &bytes,
                string_field(&request_fields, "description"),
                &mut on_request,
            );
            let value = agent_result(outcome)?;
            Ok(bytes_result(&value))
        }
        _ => {
            let outcome = request_svg_generation(
                http,
                &vectorize_preferences,
                &backend,
                string_field(&request_fields, "prompt"),
                &mut on_request,
            );
            let svg = agent_result(outcome)?;
            Ok(svg_result(&svg))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Scripted engines
// ---------------------------------------------------------------------------------------------

enum EncodedKind {
    Bytes(Vec<u8>),
    Null,
    Empty,
}

struct ScriptedPrepareEngine {
    decoded: Option<(i64, i64)>,
    surface_null: bool,
    encoded: EncodedKind,
}

impl ImagePrepareEngine for ScriptedPrepareEngine {
    fn decode_size(&mut self, _bytes: &[u8]) -> Option<(i64, i64)> {
        self.decoded
    }

    fn resize_png(&mut self, _bytes: &[u8], _width: i64, _height: i64) -> Option<Vec<u8>> {
        if self.surface_null {
            return None;
        }
        match &self.encoded {
            EncodedKind::Bytes(bytes) => Some(bytes.clone()),
            EncodedKind::Empty => Some(Vec::new()),
            EncodedKind::Null => None,
        }
    }
}

struct ScriptedPreparer {
    bytes: Option<Vec<u8>>,
}

impl VectorizePreparer for ScriptedPreparer {
    fn preprocess_for_vectorize(&mut self, _bytes: &[u8]) -> Option<Vec<u8>> {
        self.bytes.clone()
    }
}

fn prepare_engine(prepare: &Obj) -> ScriptedPrepareEngine {
    let decoded = if string_field(prepare, "decode") == "null" {
        None
    } else {
        Some((
            number_field(prepare, "width") as i64,
            number_field(prepare, "height") as i64,
        ))
    };
    let encoded = match string_field(prepare, "encoded") {
        "bytes" => EncodedKind::Bytes(decode_b64_field(prepare, "encodedB64")),
        "empty" => EncodedKind::Empty,
        _ => EncodedKind::Null,
    };
    ScriptedPrepareEngine {
        decoded,
        surface_null: prepare
            .get("surfaceNull")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        encoded,
    }
}

// ---------------------------------------------------------------------------------------------
// Ops
// ---------------------------------------------------------------------------------------------

fn connection_from(script: &Obj) -> ImageAIConnection {
    let provider = image_ai_provider_definition(string_field(script, "provider"));
    ImageAIConnection {
        provider,
        provider_name: provider.name.to_owned(),
        base_url: string_field(script, "baseUrl").to_owned(),
        model: string_field(script, "model").to_owned(),
        api_key: string_field(script, "apiKey").to_owned(),
    }
}

fn orientation_from(value: &str) -> ImageAIOrientation {
    ImageAIOrientation::parse(value).unwrap_or(ImageAIOrientation::Square)
}

fn service_from(value: &str) -> StockPhotoService {
    StockPhotoService::parse(value).unwrap_or(StockPhotoService::Pexels)
}

fn provider_from(value: &str) -> VectorizeProviderId {
    VectorizeProviderId::parse(value).unwrap_or(VectorizeProviderId::Recraft)
}

fn stock_result_json(result: &StockPhotoResult) -> Value {
    let mut out = Map::new();
    out.insert("url".to_owned(), Value::from(result.url.clone()));
    out.insert(
        "thumbnailURL".to_owned(),
        Value::from(result.thumbnail_url.clone()),
    );
    out.insert("width".to_owned(), js_number(result.width));
    out.insert("height".to_owned(), js_number(result.height));
    out.insert(
        "photographer".to_owned(),
        Value::from(result.photographer.clone()),
    );
    out.insert(
        "photographerURL".to_owned(),
        Value::from(result.photographer_url.clone()),
    );
    out.insert("pageURL".to_owned(), Value::from(result.page_url.clone()));
    out.insert("sourceId".to_owned(), Value::from(result.source_id.clone()));
    Value::Object(out)
}

fn photo_from_json(photo: &Obj) -> StockPhotoResult {
    StockPhotoResult {
        url: string_field(photo, "url").to_owned(),
        thumbnail_url: string_field(photo, "thumbnailURL").to_owned(),
        width: number_field(photo, "width"),
        height: number_field(photo, "height"),
        photographer: string_field(photo, "photographer").to_owned(),
        photographer_url: string_field(photo, "photographerURL").to_owned(),
        page_url: string_field(photo, "pageURL").to_owned(),
        source_id: string_field(photo, "sourceId").to_owned(),
    }
}

fn fill_from_json(fill: &Obj) -> FillState {
    let color = fill
        .get("color")
        .and_then(Value::as_object)
        .map(|color| FillColor {
            r: number_field(color, "r"),
            g: number_field(color, "g"),
            b: number_field(color, "b"),
            a: number_field(color, "a"),
        });
    FillState {
        kind: string_field(fill, "type").to_owned(),
        visible: fill
            .get("visible")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        image_hash: optional_string_field(fill, "imageHash"),
        image_scale_mode: optional_string_field(fill, "imageScaleMode"),
        color,
        opacity: optional_number_field(fill, "opacity"),
    }
}

fn fill_json(fill: &FillState) -> Value {
    let mut out = Map::new();
    out.insert("type".to_owned(), Value::from(fill.kind.clone()));
    out.insert("visible".to_owned(), Value::Bool(fill.visible));
    if let Some(image_hash) = &fill.image_hash {
        out.insert("imageHash".to_owned(), Value::from(image_hash.clone()));
    }
    if let Some(image_scale_mode) = &fill.image_scale_mode {
        out.insert(
            "imageScaleMode".to_owned(),
            Value::from(image_scale_mode.clone()),
        );
    }
    if let Some(color) = &fill.color {
        let mut color_out = Map::new();
        color_out.insert("r".to_owned(), js_number(color.r));
        color_out.insert("g".to_owned(), js_number(color.g));
        color_out.insert("b".to_owned(), js_number(color.b));
        color_out.insert("a".to_owned(), js_number(color.a));
        out.insert("color".to_owned(), Value::Object(color_out));
    }
    if let Some(opacity) = fill.opacity {
        out.insert("opacity".to_owned(), js_number(opacity));
    }
    Value::Object(out)
}

fn dedup_ids(values: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in values {
        if let Some(id) = value.as_str()
            && !out.iter().any(|existing| existing == id)
        {
            out.push(id.to_owned());
        }
    }
    out
}

fn same_selection(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|id| b.iter().any(|other| other == id))
}

fn apply_store_calls(
    applied: bool,
    bytes_len: usize,
    label: &str,
    node_id: &str,
    calls: &mut Vec<Value>,
) {
    if !applied {
        return;
    }
    calls.push(Value::from(format!("storeImage:{bytes_len}")));
    calls.push(Value::from(format!("recordEdit:{label}:true")));
    calls.push(Value::from(format!("updateNode:{node_id}")));
    calls.push(Value::from("requestRender"));
}

fn run_apply(script: &Obj) -> Result<Value, MediaError> {
    let action = string_field(script, "action");
    let bytes = decode_b64_field(script, "bytesB64");
    let label = string_field(script, "label");
    let node_id = string_field(script, "nodeId");
    let node_type = string_field(script, "nodeType");
    let fills_value = script
        .get("fills")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut fills: Vec<FillState> = fills_value
        .iter()
        .filter_map(Value::as_object)
        .map(fill_from_json)
        .collect();
    let initial_selection = script
        .get("selectedIds")
        .and_then(Value::as_array)
        .map(|items| dedup_ids(items))
        .unwrap_or_default();
    let next_selection = script
        .get("nextSelection")
        .and_then(Value::as_array)
        .map(|items| dedup_ids(items))
        .unwrap_or_default();
    let mut selected = initial_selection.clone();
    let mut calls: Vec<Value> = Vec::new();
    let result = match action {
        "generated" => {
            let (applied, next) = apply_generated_image_fill(node_type, &fills, "stored-1");
            apply_store_calls(applied, bytes.len(), label, node_id, &mut calls);
            fills = next;
            applied
        }
        "replace" => {
            let applied = match script.get("previousHash") {
                Some(Value::String(previous_hash)) => {
                    let (applied, next) = replace_image_fill(&fills, previous_hash, "stored-1");
                    if applied {
                        fills = next;
                    }
                    applied
                }
                _ => false,
            };
            apply_store_calls(applied, bytes.len(), label, node_id, &mut calls);
            applied
        }
        "toFill" => {
            let fill_index = number_field(script, "fillIndex") as isize;
            let previous = optional_string_field(script, "previousHash");
            let (applied, next) =
                apply_generated_image_to_fill(&fills, fill_index, previous.as_deref(), "stored-1");
            apply_store_calls(applied, bytes.len(), label, node_id, &mut calls);
            fills = next;
            applied
        }
        "placeImage" => {
            let before = selected.clone();
            let name = string_field(script, "name");
            let file_name = generated_file_name(name);
            calls.push(Value::from(format!(
                "placeFiles:{file_name}:image/png:{}:50:100",
                bytes.len()
            )));
            selected = next_selection.clone();
            !same_selection(&before, &selected)
        }
        _ => {
            let svg = string_field(script, "svg");
            calls.push(Value::from(format!("pasteSVG:{svg}:50:100")));
            script
                .get("pasteResult")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        }
    };
    let fills: Vec<Value> = fills.iter().map(fill_json).collect();
    let mut out = Map::new();
    out.insert("result".to_owned(), Value::Bool(result));
    out.insert("fills".to_owned(), Value::Array(fills));
    out.insert("calls".to_owned(), Value::Array(calls));
    out.insert(
        "selectedIds".to_owned(),
        Value::Array(selected.into_iter().map(Value::from).collect()),
    );
    Ok(Value::Object(out))
}

fn run_script(script: &Obj) -> Value {
    let op = string_field(script, "op");
    match op {
        "imageAiGenerate" => run_with_http(script, |http| {
            let connection = connection_from(script);
            let request = ImageGenerationRequest {
                prompt: string_field(script, "prompt").to_owned(),
                orientation: orientation_from(string_field(script, "orientation")),
                transparent: script
                    .get("transparent")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            };
            let bytes = generate_image(http, &connection, &request)?;
            let mut out = Map::new();
            out.insert("bytesB64".to_owned(), Value::from(base64_encode(&bytes)));
            Ok(Value::Object(out))
        }),
        "imageAiEdit" => run_with_http(script, |http| {
            let connection = connection_from(script);
            let request = ImageEditRequest {
                image: decode_b64_field(script, "imageB64"),
                prompt: string_field(script, "prompt").to_owned(),
                transparent: script
                    .get("transparent")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            };
            let bytes = edit_image(http, &connection, &request)?;
            let mut out = Map::new();
            out.insert("bytesB64".to_owned(), Value::from(base64_encode(&bytes)));
            Ok(Value::Object(out))
        }),
        "imageAiRemoveBg" => run_with_http(script, |http| {
            let image = decode_b64_field(script, "imageB64");
            let api_key = string_field(script, "apiKey");
            let bytes = remove_background_with_remove_bg(http, &image, api_key)?;
            let mut out = Map::new();
            out.insert("bytesB64".to_owned(), Value::from(base64_encode(&bytes)));
            Ok(Value::Object(out))
        }),
        "imageAiSvg" => run_with_http(script, |http| {
            let provider = provider_from(string_field(script, "providerID"));
            let svg = generate_svg_with_service(
                http,
                provider,
                string_field(script, "service"),
                string_field(script, "prompt"),
                string_field(script, "apiKey"),
            )?;
            Ok(Value::from(svg))
        }),
        "imageAiHelpers" => run_plain(|| {
            let failure = script
                .get("failure")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let response = ImageAiResponse {
                ok: false,
                status: number_field(&failure, "status"),
                url: String::new(),
                content_type: "text/plain".to_owned(),
                bytes: string_field(&failure, "text").as_bytes().to_vec(),
            };
            let statuses: Vec<f64> = failure
                .get("authStatuses")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            let error = image_ai_failure(
                string_field(&failure, "service"),
                &response,
                string_field(&failure, "secret"),
                &statuses,
            );
            let base = validate_image_ai_base_url(string_field(script, "validateBase"))?;
            let mut out = Map::new();
            out.insert(
                "redacted".to_owned(),
                Value::from(redact_secret(
                    string_field(script, "redactText"),
                    string_field(script, "secret"),
                )),
            );
            out.insert(
                "isRaster".to_owned(),
                Value::Bool(is_raster_image(&decode_b64_field(script, "rasterB64"))),
            );
            out.insert("baseURL".to_owned(), Value::from(base.as_str()));
            out.insert(
                "providerName".to_owned(),
                Value::from(image_ai_provider_definition(string_field(script, "providerId")).name),
            );
            out.insert(
                "replacePrompt".to_owned(),
                Value::from(replace_background_prompt(string_field(
                    script,
                    "description",
                ))),
            );
            out.insert("failure".to_owned(), error_json(&error));
            Ok(Value::Object(out))
        }),
        "imageAiFailureReason" => run_plain(|| {
            let kind = string_field(script, "kind");
            let error = match kind {
                "auth" => MediaError::image_ai_auth(string_field(script, "service")),
                "timeout" => MediaError::image_ai_timeout(),
                "request" => {
                    MediaError::new("ImageAIRequestError", string_field(script, "message"))
                        .with_status(number_field(script, "statusCode"))
                }
                "type" => {
                    let mut error = MediaError::new("TypeError", string_field(script, "message"));
                    if let Some(status) = optional_number_field(script, "statusCode") {
                        error = error.with_status(status);
                    }
                    error
                }
                "syntax" => {
                    let mut error = MediaError::new("SyntaxError", string_field(script, "message"));
                    if let Some(status) = optional_number_field(script, "statusCode") {
                        error = error.with_status(status);
                    }
                    error
                }
                _ => {
                    let mut error = MediaError::plain(string_field(script, "message"));
                    if let Some(status) = optional_number_field(script, "statusCode") {
                        error = error.with_status(status);
                    }
                    error
                }
            };
            let mut out = Map::new();
            out.insert(
                "reason".to_owned(),
                Value::from(image_failure_reason(&error).as_str()),
            );
            Ok(Value::Object(out))
        }),
        "vectorizeProvider" => run_with_http(script, |http| {
            let provider = provider_from(string_field(script, "providerID"));
            let png = decode_b64_field(script, "pngB64");
            let svg = vectorize(http, provider, &png, string_field(script, "apiKey"))?;
            Ok(Value::from(svg))
        }),
        "vectorizeHelpers" => run_plain(|| {
            let extract_text = string_field(script, "extractJson");
            let payload: Value = serde_json::from_str(extract_text).map_err(|_| {
                MediaError::syntax_error(
                    json_parse_error_marked(extract_text)
                        .unwrap_or_else(|| "Unexpected token in JSON".to_owned()),
                )
            })?;
            let provider = provider_from(string_field(script, "validateProvider"));
            let extracted = match extract_vectorized_svg_url(&payload) {
                Some(url) => Value::from(url),
                None => Value::Null,
            };
            let url = validate_vectorized_asset_url(provider, string_field(script, "validateURL"))?;
            let definition = get_vectorize_provider(string_field(script, "validateProvider"))
                .map(|definition| definition.name)
                .unwrap_or_default();
            let mut out = Map::new();
            out.insert("extracted".to_owned(), extracted);
            out.insert("validatedURL".to_owned(), Value::from(url.as_str()));
            out.insert("providerName".to_owned(), Value::from(definition));
            Ok(Value::Object(out))
        }),
        "vectorizeRequest" => run_with_http(script, |http| {
            let provider_id = string_field(script, "providerID");
            let Some(provider) = VectorizeProviderId::parse(provider_id) else {
                // `getVectorizeProvider` returns undefined; `requestVectorSVG` reads `provider.id`.
                return Err(MediaError::type_error(
                    "Cannot read properties of undefined (reading 'id')",
                ));
            };
            let key = match script.get("key") {
                Some(Value::String(key)) => Some(key.clone()),
                _ => None,
            };
            let backend = install_vectorize_key(provider_id, key.as_deref());
            let account = format!("v1:vectorize-{provider_id}:default:api-key");
            let api_key = resolve_key(&backend, &account);
            let png = decode_b64_field(script, "pngB64");
            let preprocessed = if string_field(script, "preprocess") == "null" {
                None
            } else {
                Some(decode_b64_field(script, "preprocessPngB64"))
            };
            let mut preparer = ScriptedPreparer {
                bytes: preprocessed,
            };
            let started = Cell::new(false);
            let mut on_request = || started.set(true);
            let result = request_vector_svg(
                http,
                provider,
                api_key,
                &png,
                &mut preparer,
                &mut on_request,
            )?;
            let started = started.get();
            let mut out = Map::new();
            match result {
                VectorSvgResult::MissingKey => {
                    out.insert("status".to_owned(), Value::from("missing-key"));
                    out.insert("requestStarted".to_owned(), Value::Bool(started));
                }
                VectorSvgResult::Svg { svg } => {
                    out.insert("status".to_owned(), Value::from("svg"));
                    out.insert("svg".to_owned(), Value::from(svg));
                    out.insert("requestStarted".to_owned(), Value::Bool(started));
                }
            }
            Ok(Value::Object(out))
        }),
        "imageAiRequest" => run_with_http(script, |http| {
            let (prefs, vectorize_prefs) = apply_script_preferences(script);
            let credentials = script
                .get("credentials")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let backend = make_backend(Some(&credentials));
            let prepare = script
                .get("prepare")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut engine = prepare_engine(&prepare);
            let request = script
                .get("request")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let action = string_field(script, "action");
            if action == "names" {
                let mut out = Map::new();
                out.insert(
                    "imageService".to_owned(),
                    Value::from(image_service_name(&prefs)),
                );
                out.insert(
                    "backgroundService".to_owned(),
                    Value::from(background_service_name(&prefs)),
                );
                out.insert(
                    "svgService".to_owned(),
                    Value::from(svg_service_name(&vectorize_prefs)),
                );
                out.insert(
                    "resolvedModel".to_owned(),
                    Value::from(resolved_image_ai_model(prefs.model())),
                );
                return Ok(Value::Object(out));
            }
            let started = Cell::new(false);
            let mut on_request = || started.set(true);
            let bytes = decode_b64_field(&request, "bytesB64");
            let mut out = Map::new();
            match action {
                "svg" => {
                    let outcome = request_svg_generation(
                        http,
                        &vectorize_prefs,
                        &backend,
                        string_field(&request, "prompt"),
                        &mut on_request,
                    )?;
                    match outcome {
                        ImageAiOutcome::Ok { value, service } => {
                            out.insert("status".to_owned(), Value::from("ok"));
                            out.insert("service".to_owned(), Value::from(service));
                            out.insert("value".to_owned(), Value::from(value));
                            out.insert("requestStarted".to_owned(), Value::Bool(started.get()));
                        }
                        ImageAiOutcome::MissingKey { service } => {
                            out.insert("status".to_owned(), Value::from("missing-key"));
                            out.insert("service".to_owned(), Value::from(service));
                            out.insert("requestStarted".to_owned(), Value::Bool(started.get()));
                        }
                        ImageAiOutcome::MissingBaseUrl { service } => {
                            out.insert("status".to_owned(), Value::from("missing-base-url"));
                            out.insert("service".to_owned(), Value::from(service));
                            out.insert("requestStarted".to_owned(), Value::Bool(started.get()));
                        }
                    }
                }
                _ => {
                    let outcome: ImageAiOutcome<Vec<u8>> = match action {
                        "generate" => request_image_generation(
                            http,
                            &prefs,
                            &backend,
                            &ImageGenerationRequest {
                                prompt: string_field(&request, "prompt").to_owned(),
                                orientation: orientation_from(string_field(
                                    &request,
                                    "orientation",
                                )),
                                transparent: request
                                    .get("transparent")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false),
                            },
                            &mut on_request,
                        )?,
                        "remove-background" => request_background_removal(
                            http,
                            &prefs,
                            &backend,
                            &mut engine,
                            &bytes,
                            &mut on_request,
                        )?,
                        _ => request_background_replacement(
                            http,
                            &prefs,
                            &backend,
                            &mut engine,
                            &bytes,
                            string_field(&request, "description"),
                            &mut on_request,
                        )?,
                    };
                    match outcome {
                        ImageAiOutcome::Ok { value, service } => {
                            out.insert("status".to_owned(), Value::from("ok"));
                            out.insert("service".to_owned(), Value::from(service));
                            out.insert("valueB64".to_owned(), Value::from(base64_encode(&value)));
                            out.insert("requestStarted".to_owned(), Value::Bool(started.get()));
                        }
                        ImageAiOutcome::MissingKey { service } => {
                            out.insert("status".to_owned(), Value::from("missing-key"));
                            out.insert("service".to_owned(), Value::from(service));
                            out.insert("requestStarted".to_owned(), Value::Bool(started.get()));
                        }
                        ImageAiOutcome::MissingBaseUrl { service } => {
                            out.insert("status".to_owned(), Value::from("missing-base-url"));
                            out.insert("service".to_owned(), Value::from(service));
                            out.insert("requestStarted".to_owned(), Value::Bool(started.get()));
                        }
                    }
                }
            }
            Ok(Value::Object(out))
        }),
        "stockSearch" => run_with_http(script, |http| {
            let service = service_from(string_field(script, "service"));
            let key = string_field(script, "key");
            let mut session = lock_stock_session()?;
            let client = &mut *session;
            client.set_pexels_api_key(None);
            client.set_unsplash_access_key(None);
            match service {
                StockPhotoService::Pexels => client.set_pexels_api_key(Some(key)),
                StockPhotoService::Unsplash => client.set_unsplash_access_key(Some(key)),
            }
            let options = script
                .get("options")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let orientation = options
                .get("orientation")
                .and_then(Value::as_str)
                .map(|value| match value {
                    "landscape" => StockPhotoOrientation::Landscape,
                    "portrait" => StockPhotoOrientation::Portrait,
                    _ => StockPhotoOrientation::Square,
                });
            let search_options = StockPhotoSearchOptions {
                per_page: number_field(&options, "perPage"),
                page: optional_number_field(&options, "page"),
                orientation,
                target_dim: number_field(&options, "targetDim"),
            };
            let mode = string_field(script, "mode");
            let query = string_field(script, "query");
            let found = if mode == "browse" {
                client.browse(http, service, &search_options)?
            } else {
                client.search(http, service, query, &search_options)?
            };
            Ok(Value::Array(found.iter().map(stock_result_json).collect()))
        }),
        "stockCheckKey" => run_with_http(script, |http| {
            let service = service_from(string_field(script, "service"));
            let result = check_stock_photo_key(http, service, string_field(script, "key"));
            Ok(Value::from(result.as_str()))
        }),
        "stockReportUse" => run_with_http(script, |http| {
            let service = service_from(string_field(script, "service"));
            let key = string_field(script, "key");
            let mut session = lock_stock_session()?;
            let client = &mut *session;
            client.set_pexels_api_key(None);
            client.set_unsplash_access_key(None);
            match service {
                StockPhotoService::Pexels => client.set_pexels_api_key(Some(key)),
                StockPhotoService::Unsplash => client.set_unsplash_access_key(Some(key)),
            }
            let options = StockPhotoSearchOptions {
                per_page: 24.0,
                page: None,
                orientation: None,
                target_dim: 1080.0,
            };
            let photos = client.search(http, service, string_field(script, "query"), &options)?;
            let report_missing = script
                .get("reportMissing")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let target = match photos.first() {
                Some(photo) if !report_missing => photo.clone(),
                _ => StockPhotoResult {
                    url: String::new(),
                    thumbnail_url: String::new(),
                    width: 0.0,
                    height: 0.0,
                    photographer: String::new(),
                    photographer_url: String::new(),
                    page_url: String::new(),
                    source_id: "__missing__".to_owned(),
                },
            };
            client.report_use(http, service, &target)?;
            Ok(Value::Null)
        }),
        "photoDownload" => run_with_http(script, |http| {
            let service = service_from(string_field(script, "service"));
            let key = string_field(script, "key");
            let mut session = lock_stock_session()?;
            let client = &mut *session;
            client.set_pexels_api_key(None);
            client.set_unsplash_access_key(None);
            match service {
                StockPhotoService::Pexels => client.set_pexels_api_key(Some(key)),
                StockPhotoService::Unsplash => client.set_unsplash_access_key(Some(key)),
            }
            if let Some(seed_query) = script.get("seedQuery").and_then(Value::as_str) {
                let options = StockPhotoSearchOptions {
                    per_page: 24.0,
                    page: None,
                    orientation: None,
                    target_dim: 1080.0,
                };
                let _ = client.search(http, service, seed_query, &options)?;
            }
            let photo_obj = script
                .get("photo")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let photo = photo_from_json(&photo_obj);
            let (bytes, media_type) = client.download_photo(http, service, &photo)?;
            let mut out = Map::new();
            out.insert("bytesB64".to_owned(), Value::from(base64_encode(&bytes)));
            out.insert("type".to_owned(), Value::from(media_type));
            Ok(Value::Object(out))
        }),
        "imageAiApply" => run_plain(|| run_apply(script)),
        "orientationFor" => run_plain(|| {
            let orientation = orientation_for(
                number_field(script, "width"),
                number_field(script, "height"),
            );
            Ok(Value::from(orientation.as_str()))
        }),
        "credentials" => run_plain(|| run_credentials(script)),
        "preferences" => run_plain(|| {
            let (prefs, vectorize_prefs) = apply_script_preferences(script);
            let selected = selected_vectorize_provider(&vectorize_prefs);
            let definition = selected.definition();
            let mut selected_out = Map::new();
            selected_out.insert("id".to_owned(), Value::from(definition.id.as_str()));
            selected_out.insert("name".to_owned(), Value::from(definition.name));
            let mut out = Map::new();
            out.insert("provider".to_owned(), Value::from(prefs.provider_id()));
            out.insert("baseUrl".to_owned(), Value::from(prefs.base_url()));
            out.insert("model".to_owned(), Value::from(prefs.model()));
            out.insert(
                "backgroundService".to_owned(),
                Value::from(prefs.background_service_id()),
            );
            out.insert(
                "resolvedModel".to_owned(),
                Value::from(resolved_image_ai_model(prefs.model())),
            );
            out.insert(
                "imageService".to_owned(),
                Value::from(image_service_name(&prefs)),
            );
            out.insert(
                "backgroundServiceName".to_owned(),
                Value::from(background_service_name(&prefs)),
            );
            out.insert(
                "svgService".to_owned(),
                Value::from(svg_service_name(&vectorize_prefs)),
            );
            out.insert(
                "vectorizeProvider".to_owned(),
                Value::from(vectorize_prefs.provider_id().as_str()),
            );
            out.insert("selectedVectorize".to_owned(), Value::Object(selected_out));
            Ok(Value::Object(out))
        }),
        "mediaAgent" => run_with_http(script, |http| run_media_agent(script, http)),
        _ => {
            json!({ "outcome": { "status": "error", "error": { "name": "Error", "message": format!("unknown op: {op}") } }, "requests": [] })
        }
    }
}

pub async fn run_desktop_media_script(script: String) -> Result<String, String> {
    let parsed: Value = serde_json::from_str(&script).map_err(|_| {
        format!(
            "SyntaxError: {}",
            json_parse_error(&script).unwrap_or_else(|| "Unexpected token in JSON".to_owned())
        )
    })?;
    let Some(object) = parsed.as_object() else {
        return Err("invalid script".to_owned());
    };
    validate_script(object)?;
    Ok(finish(run_script(object)))
}
