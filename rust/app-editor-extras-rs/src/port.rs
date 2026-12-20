//! The Rust port of `rust/parity/app-editor-extras/driver.ts`: the same JSON script, executed on
//! `rust/shared/app-editor-extras`.

use app_editor_extras::fonts::document::{
    DocumentFontInput, DocumentFonts, NamedFont, document_font_data, is_document_font_file_name,
    merge_archive_fonts, register_document_fonts,
};
use app_editor_extras::frame_presets::{
    FramePreset, find_frame_resize_preset, frame_resize_presets,
};
use app_editor_extras::images::scale_mode::{
    ImageFillMode, image_fill_mode, image_fill_modes, with_image_fill_mode,
};
use app_editor_extras::images::url::{
    FetchedResponse, ImageFetcher, ImageUrlFailure, ImageUrlResult, download_image_url,
    parse_image_url,
};
use app_editor_extras::place::files::{place_image_accept, place_image_file};
use app_editor_extras::{json_stringify, number_to_string};
use serde_json::{Map, Value, json};

/// `number & 0xff`, as a `Uint8Array` element assignment wraps it (300 is 44, not 255).
fn js_byte(value: &Value) -> u8 {
    let number = value.as_f64().unwrap_or(0.0);
    let truncated = number.trunc() as i64;
    (truncated & 0xff) as u8
}

/// A script's bytes field as a `Uint8Array`/`ArrayBuffer` holds them; a non-list passes as a
/// non-empty value so validation fails as TS's `instanceof ArrayBuffer` check does.
fn bytes_field(value: Option<&Value>) -> Vec<u8> {
    match value {
        Some(Value::Array(items)) => items.iter().map(js_byte).collect(),
        _ => Vec::new(),
    }
}

/// The fonts an archive holds, from its font entries and `fonts.json` (the fig reader's
/// `readFigArchiveParts` and `resolveFigFonts`).
fn archive_fonts_of(archive: &[u8]) -> Result<Vec<NamedFont>, String> {
    let parts = fig_kiwi::archive::read_fig_archive_parts(archive)?;
    let manifest = parts.fonts_json.unwrap_or_default();
    let entries: Vec<Value> = match serde_json::from_str::<Value>(&manifest) {
        Ok(Value::Array(items)) => items,
        _ => Vec::new(),
    };
    let mut fonts = Vec::new();
    for entry in entries {
        let Some(object) = entry.as_object() else {
            continue;
        };
        let Some(file) = object.get("file").and_then(Value::as_str) else {
            continue;
        };
        if !is_fig_font_file(file) {
            continue;
        }
        let Some(family) = object
            .get("family")
            .and_then(Value::as_str)
            .filter(|name| (1..=200).contains(&name.chars().count()))
        else {
            continue;
        };
        let Some(style) = object
            .get("style")
            .and_then(Value::as_str)
            .filter(|name| (1..=200).contains(&name.chars().count()))
        else {
            continue;
        };
        let Some((_, data)) = parts.fonts.iter().find(|(name, _)| name == file) else {
            continue;
        };
        let extension = file.rsplit('.').next().unwrap_or("");
        let Some(kind) = fig_font_extension(data) else {
            continue;
        };
        if kind != extension {
            continue;
        }
        fonts.push(NamedFont {
            family: family.to_owned(),
            style: style.to_owned(),
            data: data.clone(),
        });
    }
    Ok(fonts)
}

/// `/^fonts\/\d+\.(ttf|otf|woff|woff2)$/`.
fn is_fig_font_file(file: &str) -> bool {
    let Some(rest) = file.strip_prefix("fonts/") else {
        return false;
    };
    let Some((stem, extension)) = rest.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && stem.chars().all(|c| c.is_ascii_digit())
        && matches!(extension, "ttf" | "otf" | "woff" | "woff2")
}

/// `fontFileExtension(data)`.
fn fig_font_extension(data: &[u8]) -> Option<&'static str> {
    let signature: [u8; 4] = data.get(..4)?.try_into().ok()?;
    match u32::from_be_bytes(signature) {
        0x0001_0000 | 0x7472_7565 => Some("ttf"),
        0x4f54_544f => Some("otf"),
        0x774f_4646 => Some("woff"),
        0x774f_4632 => Some("woff2"),
        _ => None,
    }
}

fn invalid_script() -> String {
    json_stringify(&json!({"error": "invalid script"}))
}

fn text_field(value: Option<&Value>, fallback: &str) -> String {
    value
        .and_then(Value::as_str)
        .map_or_else(|| fallback.to_owned(), str::to_owned)
}

fn num_field(value: Option<&Value>, fallback: f64) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(fallback)
}

fn list_field(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn preset_json(preset: &FramePreset) -> Value {
    json!({
        "id": preset.id,
        "name": preset.name,
        "width": preset.width,
        "height": preset.height,
    })
}

fn fill_from_script(script: &Map<String, Value>) -> Value {
    let fill = script.get("fill").cloned().unwrap_or(Value::Null);
    let mut object = match fill {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    object.remove("keyOrder");
    Value::Object(object)
}

/// A fetcher replaying the script's `responses`: `{url: {ok, status, contentLength, bytes}}`, or
/// `{url: "throw"}` for a request that rejects.
struct ScriptFetcher<'a> {
    responses: &'a Map<String, Value>,
}

impl ImageFetcher for ScriptFetcher<'_> {
    fn fetch(
        &mut self,
        url: &str,
    ) -> Result<FetchedResponse, app_editor_extras::images::url::FetchFailed> {
        use app_editor_extras::images::url::FetchFailed;
        match self.responses.get(url) {
            Some(Value::Object(response)) => Ok(FetchedResponse {
                ok: response.get("ok").and_then(Value::as_bool).unwrap_or(true),
                status: response
                    .get("status")
                    .and_then(Value::as_f64)
                    .unwrap_or(200.0) as i64,
                content_length: response
                    .get("contentLength")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                bytes: response
                    .get("bytes")
                    .and_then(Value::as_array)
                    .map(|items| items.iter().map(js_byte).collect())
                    .unwrap_or_default(),
            }),
            Some(_) => Err(FetchFailed),
            None => Err(FetchFailed),
        }
    }
}

fn image_url_result_json(result: &ImageUrlResult) -> Value {
    match result {
        ImageUrlResult::Ok { bytes } => json!({"ok": true, "bytes": bytes}),
        ImageUrlResult::Fail { reason, status } => {
            let mut object = Map::new();
            object.insert("ok".to_owned(), Value::Bool(false));
            object.insert(
                "reason".to_owned(),
                Value::String(reason.as_str().to_owned()),
            );
            if *reason == ImageUrlFailure::Status {
                object.insert(
                    "status".to_owned(),
                    status.map_or(Value::Null, |status| json!(status)),
                );
            }
            Value::Object(object)
        }
    }
}

fn run_script(script: &Map<String, Value>) -> Result<Value, String> {
    match text_field(script.get("op"), "").as_str() {
        "framePresetCategories" => Ok(serde_json::to_value(
            app_editor_extras::frame_preset_categories()
                .iter()
                .map(|category| {
                    json!({
                        "id": category.id.as_str(),
                        "labelKey": category.label_key.as_str(),
                        "presets": category.presets.iter().map(preset_json).collect::<Vec<_>>(),
                    })
                })
                .collect::<Vec<_>>(),
        )
        .map_err(|error| error.to_string())?),
        "frameResizePresetCategories" => Ok(serde_json::to_value(
            app_editor_extras::frame_resize_preset_categories()
                .iter()
                .map(|category| {
                    json!({
                        "id": category.id.as_str(),
                        "labelKey": category.label_key.as_str(),
                        "presets": category.presets.iter().map(preset_json).collect::<Vec<_>>(),
                    })
                })
                .collect::<Vec<_>>(),
        )
        .map_err(|error| error.to_string())?),
        "frameResizePresets" => Ok(serde_json::to_value(
            frame_resize_presets()
                .iter()
                .map(preset_json)
                .collect::<Vec<_>>(),
        )
        .map_err(|error| error.to_string())?),
        "findFrameResizePreset" => Ok(find_frame_resize_preset(
            num_field(script.get("width"), f64::NAN),
            num_field(script.get("height"), f64::NAN),
            script.get("preferredName").and_then(Value::as_str),
        )
        .as_ref()
        .map_or(Value::Null, preset_json)),
        "imageFillMode" => {
            let fill = fill_from_script(script);
            let picked = script.get("picked").and_then(Value::as_str);
            Ok(image_fill_mode(&fill, picked))
        }
        "withImageFillMode" => {
            let fill = fill_from_script(script);
            let Some(mode) = script.get("mode").and_then(Value::as_str) else {
                return Ok(json!({"error": "invalid mode"}));
            };
            if ImageFillMode::parse(mode).is_none() {
                return Ok(json!({"error": "invalid mode"}));
            }
            let crop_start = script.get("cropStart").filter(|value| !value.is_null());
            Ok(with_image_fill_mode(&fill, mode, || crop_start.cloned()))
        }
        "imageFillModes" => Ok(json!(image_fill_modes())),
        "placeImageAccept" => Ok(Value::String(place_image_accept())),
        "placeImageFile" => {
            let path = text_field(script.get("path"), "");
            let bytes_value = script.get("bytes");
            if bytes_value.is_none() {
                // `new File([undefined], ...)` reads `undefined.map` and throws.
                return Err("Cannot read properties of undefined (reading 'map')".to_owned());
            }
            let bytes: Vec<u8> = list_field(bytes_value).iter().map(js_byte).collect();
            let file = place_image_file(&path, bytes);
            Ok(json!({
                "name": file.name,
                "type": file.type_,
                "size": file.bytes.len(),
            }))
        }
        "parseImageURL" => {
            let text = text_field(script.get("text"), "");
            Ok(parse_image_url(&text).map_or(
                Value::Null,
                |url| json!({"href": url.as_str(), "protocol": format!("{}:", url.scheme())}),
            ))
        }
        "downloadImageURL" => {
            let text = text_field(script.get("text"), "");
            let empty = Map::new();
            let responses = script
                .get("responses")
                .and_then(Value::as_object)
                .unwrap_or(&empty);
            let mut fetcher = ScriptFetcher { responses };
            let mut data_fetcher = ScriptFetcher { responses };
            let result = download_image_url(&text, &mut fetcher, &mut data_fetcher);
            Ok(image_url_result_json(&result))
        }
        "numberToString" => Ok(Value::String(number_to_string(num_field(
            script.get("value"),
            0.0,
        )))),
        "registerDocumentFonts" => {
            // The host is fresh per call, as the driver's graph is.
            let mut host = core_font_host::FontHost::new()?;
            let mut fonts = DocumentFonts::new();
            let inputs: Vec<DocumentFontInput> = list_field(script.get("inputs"))
                .iter()
                .map(|input| DocumentFontInput {
                    data: bytes_field(input.get("data")),
                    family: input
                        .get("family")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    style: input
                        .get("style")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                })
                .collect();
            let out = register_document_fonts(&mut host, &mut fonts, &inputs)?;
            let data: Map<String, Value> = list_field(script.get("data"))
                .iter()
                .map(|pair| {
                    let family = pair.get(0).and_then(Value::as_str).unwrap_or("");
                    let style = pair.get(1).and_then(Value::as_str).unwrap_or("");
                    (
                        format!("{family}|{style}"),
                        document_font_data(&host, family, style)
                            .map_or(Value::Null, |bytes| json!(bytes.len())),
                    )
                })
                .collect();
            Ok(json!({
                "registered": out.registered.iter().map(|entry| json!({
                    "family": entry.family,
                    "style": entry.style,
                    "byteLength": entry.data.len(),
                })).collect::<Vec<_>>(),
                "skipped": out.skipped,
                "fonts": fonts.values().iter().map(|entry| json!({
                    "family": entry.family,
                    "style": entry.style,
                    "byteLength": entry.data.len(),
                })).collect::<Vec<_>>(),
                "data": data,
            }))
        }
        "isDocumentFontFileName" => Ok(Value::Bool(is_document_font_file_name(&text_field(
            script.get("name"),
            "",
        )))),
        "mergeArchiveFonts" => {
            let mut host = core_font_host::FontHost::new()?;
            let mut fonts = DocumentFonts::new();
            let inputs: Vec<DocumentFontInput> = list_field(script.get("inputs"))
                .iter()
                .map(|input| DocumentFontInput {
                    data: bytes_field(input.get("data")),
                    family: input
                        .get("family")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    style: input
                        .get("style")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                })
                .collect();
            // `await registerDocumentFonts(...)`: an invalid font rejects the whole script.
            register_document_fonts(&mut host, &mut fonts, &inputs)?;
            let archive: Vec<u8> = list_field(script.get("archive"))
                .iter()
                .map(js_byte)
                .collect();
            let archive_fonts = archive_fonts_of(&archive).map_err(|_| ());
            Ok(match merge_archive_fonts(&fonts, archive_fonts) {
                Some(merged) => Value::Array(
                    merged
                        .iter()
                        .map(|font| {
                            json!({
                                "family": font.family,
                                "style": font.style,
                                "byteLength": font.data.len(),
                            })
                        })
                        .collect(),
                ),
                None => Value::Null,
            })
        }
        _ => Ok(json!({"error": "unknown op"})),
    }
}

pub async fn run_app_editor_extras_script(script: String) -> Result<String, String> {
    let parsed: Value = match serde_json::from_str(&script) {
        Ok(value) => value,
        Err(_) => return Ok(invalid_script()),
    };
    let Value::Object(map) = parsed else {
        return Ok(invalid_script());
    };
    match run_script(&map) {
        Ok(value) => Ok(json_stringify(&value)),
        Err(error) => Ok(json_stringify(&json!({"error": error}))),
    }
}
