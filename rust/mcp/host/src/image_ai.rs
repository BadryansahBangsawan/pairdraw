//! The consolidated `image_ai` tool's app seam and success/apply paths, over `desktop-media`.
//!
//! TS's core tools (`packages/core/src/tools/image-ai/{generate,background}.ts`,
//! `stock-photo.ts`, `stock-photo/apply.ts`) ask the app's registered services; the app's
//! services (`src/app/editor/image-ai/agent.ts`, `vectorize/agent.ts`,
//! `settings/credentials/media.ts`) call the `desktop-media` clients with the user's saved keys
//! and preferences. In Rust the host owns the tool/apply logic and an [`ImageAiRuntime`] (one
//! HTTP seam, credential backend, preferences, CanvasKit prepare/vectorize engines and stock
//! photo keys) supplies the app side. The desktop app implements [`ImageAiApp`] returning its
//! configured runtime (live `UreqHttp` + keychain backend + renderer CanvasKit); the recording
//! harness returns a runtime over `desktop_media::http::RecordedHttp`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use core_editor::later;
use desktop_media::credentials::CredentialBackend;
use desktop_media::http::{HttpClient, HttpError, HttpRequest, UreqHttp};
use desktop_media::image_ai::agent::{agent_result, vectorize_agent_result};
use desktop_media::image_ai::apply::{can_hold_image_fill, orientation_for};
use desktop_media::image_ai::preferences::ImageAiPreferences;
use desktop_media::image_ai::prepare::ImagePrepareEngine;
use desktop_media::image_ai::request::{
    request_background_removal, request_background_replacement, request_image_generation,
    request_svg_generation,
};
use desktop_media::image_ai::types::{ImageAIOrientation, ImageGenerationRequest};
use desktop_media::stock_photo::{
    StockPhotoClient, StockPhotoOrientation, StockPhotoResult, StockPhotoSearchOptions,
    StockPhotoService,
};
use desktop_media::vectorize::credentials::resolve_vectorize_credential;
use desktop_media::vectorize::preferences::VectorizePreferences;
use desktop_media::vectorize::request::{
    VectorizePreparer, request_vector_svg, selected_vectorize_provider,
};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, NodePatch, decode_node_patch, encode_node};
use serde_json::{Map, Value, json};
use sg_script::Script;

pub const IMAGE_AI_UNAVAILABLE: &str = "Image AI runs in the app, with the image service and key set up in Settings → Image services; it is not available here.";
pub const VECTORIZE_UNAVAILABLE: &str = "Vectorizing runs in the app, with the vectorize service and key set up in its Settings; it is not available here.";
pub const STOCK_PHOTO_NO_KEY: &str = "No stock photo service has a key. Ask the user to add a Pexels or Unsplash key: Insert photo in the toolbar asks for one.";

/// A service was asked and did not answer in time. It is not asked again: it may count every request.
const UNANSWERED: &str = "The image service did not answer in time. The request was sent and may count, so it is not sent again; ask the user before trying once more.";

/// What a call orders from a service, for [`later`]. A call orders once, so there is one name for all.
pub const IMAGE_ORDER: &str = "an order from an image service";

const LAYER_NAME_MAX_LENGTH: usize = 40;
const STOCK_PHOTO_TARGET_TYPES: [&str; 11] = [
    "FRAME",
    "SLOT",
    "RECTANGLE",
    "ROUNDED_RECTANGLE",
    "ELLIPSE",
    "STAR",
    "POLYGON",
    "VECTOR",
    "BOOLEAN_OPERATION",
    "COMPONENT",
    "INSTANCE",
];

/// Creates one [`HttpClient`] per independent request flow, so stock-photo searches and
/// downloads can each hold a client on their own thread (`HttpClient::fetch` takes `&mut self`).
/// Desktop implementations return `UreqHttp::new()` (stateless, one agent per request); replay
/// implementations share scripted state behind a mutex.
pub trait HttpClientSource: Send + Sync {
    fn client(&self) -> Box<dyn HttpClient + Send>;
}

/// Live HTTP clients over `desktop-media`'s ureq transport.
pub struct LiveHttpClients;

impl HttpClientSource for LiveHttpClients {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        Box::new(UreqHttp::new())
    }
}

/// The app-side pieces one `image_ai` tool session runs on.
pub struct ImageAiRuntime {
    pub http: Box<dyn HttpClientSource>,
    pub credentials: Box<dyn CredentialBackend + Send>,
    pub image_ai_preferences: ImageAiPreferences,
    pub vectorize_preferences: VectorizePreferences,
    pub prepare_engine: Box<dyn ImagePrepareEngine + Send>,
    pub vectorize_preparer: Box<dyn VectorizePreparer + Send>,
    pub stock_photo: StockPhotoClient,
}

/// The app side of the `image_ai` tool's services. Implementations must be a `Send` command
/// proxy when the renderer/CanvasKit engine stays on the GUI thread.
pub trait ImageAiApp: Send {
    fn runtime(&self) -> SharedImageAiRuntime;
}

/// Shared with the thread that asks a service.
pub type SharedImageAiRuntime = Arc<Mutex<ImageAiRuntime>>;

/// The answer to an order, with the image it was ordered for.
#[derive(Clone)]
struct Delivery<T> {
    image: Option<String>,
    answer: Result<T, String>,
}

/// Orders something from a service. A call that can wait is taken back and runs again when the answer is here; it finds
/// the answer under the name of its order, whatever the document looks like by then, and orders nothing a second time.
/// `Err` as well when the image it was ordered for is another one now, with `changed`.
fn order<T: Clone + Send + 'static>(
    runtime: SharedImageAiRuntime,
    image: Option<String>,
    changed: impl FnOnce() -> String,
    ask: impl FnOnce(&mut ImageAiRuntime) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let ordered_for = image.clone();
    let delivery = later::need(IMAGE_ORDER.to_owned(), move || Delivery {
        image: ordered_for,
        answer: match runtime.lock() {
            Ok(mut runtime) => ask(&mut runtime),
            Err(_) => Err("Image AI backend lock poisoned".to_owned()),
        },
    });
    let delivery = delivery.ok_or_else(|| UNANSWERED.to_owned())?;
    let made = delivery.answer?;
    if delivery.image != image {
        return Err(changed());
    }
    Ok(made)
}

fn js(text: &str) -> JsString {
    JsString(text.encode_utf16().collect())
}

fn text_of(text: &JsString) -> String {
    String::from_utf16_lossy(&text.0)
}

fn node_name(node: &scene_graph::types::SceneNode) -> String {
    node.name.value().map(text_of).unwrap_or_default()
}

fn node_type(node: &scene_graph::types::SceneNode) -> String {
    node.type_
        .value()
        .map(|kind| kind.as_str().to_owned())
        .unwrap_or_default()
}

fn node_width(node: &scene_graph::types::SceneNode) -> f64 {
    node.width.value().copied().unwrap_or(0.0)
}

fn node_height(node: &scene_graph::types::SceneNode) -> f64 {
    node.height.value().copied().unwrap_or(0.0)
}

/// `figma.currentPage.id` from the session's current page.
fn current_page_id(script: &mut Script, g: &Graph) -> Option<String> {
    core_editor::driver::with_editor(script, |editor| Ok(editor.state.current_page_id.clone()))
        .ok()
        .filter(|id| !id.0.is_empty() && g.node(id).is_some())
        .map(|id| text_of(&id))
}

/// `storeImage`: the content hash plus the bytes in `graph.images`.
fn store_image(g: &mut Graph, bytes: &[u8]) -> String {
    let hash = sg_images::compute_image_hash(bytes);
    g.images.insert(js(&hash), bytes.to_vec());
    hash
}

/// The node's stored fills as JSON values (their exact stored fields).
fn node_fills_json(node: &scene_graph::types::SceneNode) -> Vec<Value> {
    serde_json::from_str::<Value>(&encode_node(node))
        .ok()
        .and_then(|node| node.get("fills").and_then(Value::as_array).cloned())
        .unwrap_or_default()
}

fn update_node_fills(g: &mut Graph, node_id: &str, fills: Vec<Value>) -> Result<(), String> {
    let patch: NodePatch = decode_node_patch(&json!({ "fills": fills }).to_string())?;
    g.update_node(&js(node_id), patch)
        .map_err(|error| format!("{error:?}"))
}

/// `imageFill` (`tools/image-ai/apply.ts`).
fn image_fill(image_hash: &str) -> Value {
    json!({
        "type": "IMAGE",
        "imageHash": image_hash,
        "imageScaleMode": "FILL",
        "color": { "r": 0, "g": 0, "b": 0, "a": 0 },
        "opacity": 1,
        "visible": true
    })
}

/// `vectorizableImageFill`: the topmost visible image fill with an image, or none; pages have
/// none.
fn vectorizable_image_fill(node: &scene_graph::types::SceneNode) -> Option<String> {
    if node.type_.value().map(|kind| kind.as_str()) == Some("CANVAS") {
        return None;
    }
    node.fills.value().and_then(|fills| {
        fills.iter().rev().find_map(|fill| {
            if fill.type_ != scene_graph::types::FillType::Image || !fill.visible {
                return None;
            }
            let hash = fill.image_hash.value()?;
            (!hash.0.is_empty()).then(|| text_of(hash))
        })
    })
}

/// `layerNameFromPrompt`.
fn layer_name_from_prompt(prompt: &str, fallback: &str) -> String {
    let words: String = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        return fallback.to_owned();
    }
    let units: Vec<u16> = words.encode_utf16().collect();
    if units.len() <= LAYER_NAME_MAX_LENGTH {
        return words;
    }
    let mut cut = String::from_utf16_lossy(&units[..LAYER_NAME_MAX_LENGTH - 1]);
    while cut.ends_with(char::is_whitespace) {
        cut.pop();
    }
    format!("{cut}…")
}

fn rects_overlap(rect: (f64, f64, f64, f64), obstacle: (f64, f64, f64, f64), gap: f64) -> bool {
    let (x, y, width, height) = rect;
    let (ox, oy, ow, oh) = obstacle;
    x < ox + ow + gap && x + width + gap > ox && y < oy + oh + gap && y + height + gap > oy
}

/// `placeBesideSiblings`: right of the sibling content, excluding `node_id`, gap 100, ceil.
fn place_beside_siblings(g: &mut Graph, node_id: &JsString) {
    let Some(node) = g.node(node_id).cloned() else {
        return;
    };
    let Some(parent_id) = node.parent_id.value().cloned().flatten() else {
        return;
    };
    let Some(parent) = g.node(&parent_id).cloned() else {
        return;
    };
    if parent.type_.value().map(|kind| kind.as_str()) != Some("CANVAS")
        && parent
            .layout_mode
            .value()
            .is_some_and(|mode| mode.as_str() != "NONE")
    {
        return;
    }
    let obstacles: Vec<scene_graph::scene::coordinate::Bounds> = parent
        .child_ids
        .value()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|id| *id != node_id)
        .filter_map(|id| g.node(id))
        .map(|sibling| g.axis_aligned_bounds_in_parent(&[sibling], &parent_id))
        .collect();
    if obstacles.is_empty() {
        return;
    }
    let anchor = scene_graph::scene::geometry::compute_bounds(&obstacles);
    let gap = 100.0;
    let width = node_width(&node);
    let height = node_height(&node);
    let start = anchor.x + anchor.width + gap;
    let mut candidates: Vec<f64> = vec![start];
    for obstacle in &obstacles {
        let edge = obstacle.x + obstacle.width + gap;
        if edge > start {
            candidates.push(edge);
        }
    }
    candidates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut placed = (start, anchor.y);
    for candidate in candidates {
        let rect = (candidate, anchor.y, width, height);
        if !obstacles.iter().any(|obstacle| {
            rects_overlap(
                rect,
                (obstacle.x, obstacle.y, obstacle.width, obstacle.height),
                gap,
            )
        }) {
            placed = (candidate, anchor.y);
            break;
        }
    }
    if let Ok(patch) =
        decode_node_patch(&json!({ "x": placed.0.ceil(), "y": placed.1.ceil() }).to_string())
        && let Err(_error) = g.update_node(node_id, patch)
    {}
}

/// `swapLayerImage`: replaces every image fill showing `previous_hash` on `node_id`.
fn swap_layer_image(g: &mut Graph, node_id: &str, previous_hash: &str, bytes: &[u8]) -> bool {
    let Some(node) = g.node(&js(node_id)).cloned() else {
        return false;
    };
    let mut fills = node_fills_json(&node);
    let mut matched = false;
    for fill in &mut fills {
        if fill.get("type").and_then(Value::as_str) == Some("IMAGE")
            && fill.get("imageHash").and_then(Value::as_str) == Some(previous_hash)
        {
            matched = true;
        }
    }
    if !matched {
        return false;
    }
    let hash = store_image(g, bytes);
    for fill in &mut fills {
        if fill.get("type").and_then(Value::as_str) == Some("IMAGE")
            && fill.get("imageHash").and_then(Value::as_str) == Some(previous_hash)
            && let Some(object) = fill.as_object_mut()
        {
            object.insert("imageHash".to_owned(), Value::String(hash.clone()));
        }
    }
    update_node_fills(g, node_id, fills).is_ok()
}

fn arg_f64(args: &Value, key: &str) -> Option<f64> {
    match args.get(key) {
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        _ => None,
    }
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn media_error_message(error: &desktop_media::MediaError) -> String {
    error.message().to_owned()
}

/// One image AI action after its schema is validated. `runtime` is `None` in headless runs with
/// no registered service, where the TS core tools return their setup errors.
pub fn run_action(
    script: &mut Script,
    g: &mut Graph,
    old_tool: &str,
    args: &Value,
    runtime: Option<SharedImageAiRuntime>,
) -> Result<Value, String> {
    match old_tool {
        "generate_image" => generate_image(script, g, args, runtime),
        "generate_svg" => generate_svg(script, g, args, runtime),
        "remove_background" => remove_background(g, args, runtime),
        "replace_background" => replace_background(g, args, runtime),
        "vectorize_image" => vectorize_image(g, args, runtime),
        "stock_photo" => stock_photo(g, args, runtime),
        other => Err(format!("Unported: {other}")),
    }
}

fn generate_image(
    script: &mut Script,
    g: &mut Graph,
    args: &Value,
    runtime: Option<SharedImageAiRuntime>,
) -> Result<Value, String> {
    let prompt = arg_str(args, "prompt").unwrap_or_default().to_owned();
    let target_id = arg_str(args, "id").map(str::to_owned);
    let target = match &target_id {
        Some(id) => match g.node(&js(id)).cloned() {
            Some(node) => Some((id.clone(), node)),
            None => return Err(format!("Node \"{id}\" not found")),
        },
        None => None,
    };
    if let Some((_, node)) = &target
        && !can_hold_image_fill(&node_type(node))
    {
        return Err(format!(
            "\"{}\" ({}) cannot show an image fill",
            node_name(node),
            node_type(node)
        ));
    }
    let parent_id = arg_str(args, "parent_id")
        .map(str::to_owned)
        .or_else(|| current_page_id(script, g));
    if target.is_none() {
        let parent = parent_id.clone().unwrap_or_default();
        if g.node(&js(&parent)).is_none() {
            return Err(format!("Parent \"{parent}\" not found"));
        }
        g.assert_child_placement(&js(&parent), "generate_image")
            .map_err(|error| crate::host::tool_error_text(&error))?;
    }
    let Some(runtime) = runtime else {
        return Err(IMAGE_AI_UNAVAILABLE.to_owned());
    };
    let orientation = match arg_str(args, "orientation") {
        Some(value) => ImageAIOrientation::parse(value).unwrap_or(ImageAIOrientation::Square),
        None => match &target {
            Some((_, node)) => orientation_for(node_width(node), node_height(node)),
            None => ImageAIOrientation::Square,
        },
    };
    let transparent = args
        .get("transparent")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let request = ImageGenerationRequest {
        prompt: prompt.clone(),
        orientation,
        transparent,
    };
    let previous_hash = target
        .as_ref()
        .and_then(|(_, node)| vectorizable_image_fill(node));
    let changed = || {
        let name = target.as_ref().map(|(_, node)| node_name(node));
        format!(
            "The image of \"{}\" changed before the new one arrived",
            name.unwrap_or_default()
        )
    };
    let bytes = order(runtime, previous_hash.clone(), changed, move |runtime| {
        let mut http = runtime.http.client();
        let outcome = request_image_generation(
            &mut *http,
            &runtime.image_ai_preferences,
            &*runtime.credentials,
            &request,
            &mut || {},
        );
        agent_result(outcome).map_err(|error| media_error_message(&error))
    })?;
    let Some((_format, image_width, image_height)) = sg_images::image_header(&bytes) else {
        return Err("The image service returned no image this document can show".to_owned());
    };
    if image_width <= 0.0 || image_height <= 0.0 {
        return Err("The image service returned no image this document can show".to_owned());
    }
    let size_value = json!({ "width": image_width, "height": image_height });

    if let Some((id, target_node)) = target {
        let Some(current) = g.node(&js(&id)).cloned() else {
            return Err(format!(
                "\"{}\" was deleted before the image arrived",
                node_name(&target_node)
            ));
        };
        let current_name = node_name(&current);
        if let Some(previous_hash) = previous_hash {
            if !swap_layer_image(g, &id, &previous_hash, &bytes) {
                return Err(format!(
                    "The image of \"{current_name}\" changed before the new one arrived"
                ));
            }
        } else {
            let hash = store_image(g, &bytes);
            let mut fills = node_fills_json(&current);
            fills.push(image_fill(&hash));
            update_node_fills(g, &id, fills)?;
        }
        let mut out = Map::new();
        out.insert("id".into(), Value::String(id));
        out.insert("name".into(), Value::String(current_name));
        out.insert("type".into(), Value::String(node_type(&current)));
        out.insert("image".into(), size_value);
        return Ok(Value::Object(out));
    }

    let parent = parent_id.unwrap_or_default();
    if g.node(&js(&parent)).is_none() {
        return Err(format!("Parent \"{parent}\" was deleted meanwhile"));
    }
    let width = arg_f64(args, "width").unwrap_or(image_width);
    let height = (width * image_height) / image_width;
    let hash = store_image(g, &bytes);
    let name = arg_str(args, "name")
        .map(str::to_owned)
        .unwrap_or_else(|| layer_name_from_prompt(&prompt, "Generated image"));
    let x = arg_f64(args, "x").unwrap_or(0.0);
    let y = arg_f64(args, "y").unwrap_or(0.0);
    let patch: NodePatch = decode_node_patch(
        &json!({
            "name": name,
            "x": x,
            "y": y,
            "width": width,
            "height": height,
            "fills": [image_fill(&hash)]
        })
        .to_string(),
    )?;
    let created = g
        .create_node("RECTANGLE", &js(&parent), &patch)
        .map_err(|error| format!("{error:?}"))?;
    if args.get("x").is_none() && args.get("y").is_none() {
        place_beside_siblings(g, &created);
    }
    let mut out = Map::new();
    out.insert("id".into(), Value::String(text_of(&created)));
    out.insert("name".into(), Value::String(name));
    out.insert("type".into(), Value::String("RECTANGLE".to_owned()));
    out.insert("image".into(), size_value);
    Ok(Value::Object(out))
}

fn generate_svg(
    script: &mut Script,
    g: &mut Graph,
    args: &Value,
    runtime: Option<SharedImageAiRuntime>,
) -> Result<Value, String> {
    let prompt = arg_str(args, "prompt").unwrap_or_default().to_owned();
    let parent_id = arg_str(args, "parent_id")
        .map(str::to_owned)
        .or_else(|| current_page_id(script, g))
        .unwrap_or_default();
    if g.node(&js(&parent_id)).is_none() {
        return Err(format!("Parent \"{parent_id}\" not found"));
    }
    g.assert_child_placement(&js(&parent_id), "generate_svg")
        .map_err(|error| crate::host::tool_error_text(&error))?;
    let Some(runtime) = runtime else {
        return Err(IMAGE_AI_UNAVAILABLE.to_owned());
    };
    let description = prompt.clone();
    let svg = order(runtime, None, String::new, move |runtime| {
        let mut http = runtime.http.client();
        let outcome = request_svg_generation(
            &mut *http,
            &runtime.vectorize_preferences,
            &*runtime.credentials,
            &description,
            &mut || {},
        );
        agent_result(outcome).map_err(|error| media_error_message(&error))
    })?;
    if g.node(&js(&parent_id)).is_none() {
        return Err(format!("Parent \"{parent_id}\" was deleted meanwhile"));
    }
    let name = arg_str(args, "name")
        .map(str::to_owned)
        .unwrap_or_else(|| layer_name_from_prompt(&prompt, "Generated SVG"));
    let mut import_args = Map::new();
    import_args.insert("source".into(), Value::String(svg));
    import_args.insert("name".into(), Value::String(name));
    import_args.insert("parent_id".into(), Value::String(parent_id));
    for key in ["x", "y"] {
        if let Some(number) = arg_f64(args, key) {
            import_args.insert(key.into(), json!(number));
        }
    }
    let reply = crate::host::run_svg_import_in_scope(script, g, &import_args);
    if !reply.ok {
        return Err(reply
            .error
            .unwrap_or_else(|| "Unknown tool error".to_owned()));
    }
    let result = reply.result.unwrap_or(Value::Null);
    if args.get("x").is_none()
        && args.get("y").is_none()
        && let Some(id) = result.get("id").and_then(Value::as_str)
    {
        place_beside_siblings(g, &js(id));
    }
    Ok(result)
}

type LayerEdit = fn(&mut ImageAiRuntime, &[u8], &str) -> Result<Vec<u8>, String>;

fn edit_layer_image(
    g: &mut Graph,
    args: &Value,
    runtime: Option<SharedImageAiRuntime>,
    edit: LayerEdit,
) -> Result<Value, String> {
    let Some(runtime) = runtime else {
        return Err(IMAGE_AI_UNAVAILABLE.to_owned());
    };
    let id = arg_str(args, "id").unwrap_or_default().to_owned();
    let Some(node) = g.node(&js(&id)).cloned() else {
        return Err(format!("Node \"{id}\" not found"));
    };
    let name = node_name(&node);
    let Some(fill_hash) = vectorizable_image_fill(&node) else {
        return Err(format!("\"{name}\" shows no image"));
    };
    let Some(bytes) = g.images.get(&js(&fill_hash)).cloned() else {
        return Err(format!("The image data of \"{name}\" is missing"));
    };
    let prompt = arg_str(args, "prompt").unwrap_or_default().to_owned();
    let changed = || format!("The image of \"{name}\" changed before the edit finished");
    let result = order(runtime, Some(fill_hash.clone()), changed, move |runtime| {
        edit(runtime, &bytes, &prompt)
    })?;
    if !swap_layer_image(g, &id, &fill_hash, &result) {
        return Err(changed());
    }
    let mut out = Map::new();
    out.insert("id".into(), Value::String(id));
    out.insert("name".into(), Value::String(name));
    out.insert("type".into(), Value::String(node_type(&node)));
    Ok(Value::Object(out))
}

fn remove_background(
    g: &mut Graph,
    args: &Value,
    runtime: Option<SharedImageAiRuntime>,
) -> Result<Value, String> {
    edit_layer_image(g, args, runtime, |runtime, bytes, _prompt| {
        let mut http = runtime.http.client();
        let outcome = request_background_removal(
            &mut *http,
            &runtime.image_ai_preferences,
            &*runtime.credentials,
            &mut *runtime.prepare_engine,
            bytes,
            &mut || {},
        );
        agent_result(outcome).map_err(|error| media_error_message(&error))
    })
}

fn replace_background(
    g: &mut Graph,
    args: &Value,
    runtime: Option<SharedImageAiRuntime>,
) -> Result<Value, String> {
    edit_layer_image(g, args, runtime, |runtime, bytes, prompt| {
        let mut http = runtime.http.client();
        let outcome = request_background_replacement(
            &mut *http,
            &runtime.image_ai_preferences,
            &*runtime.credentials,
            &mut *runtime.prepare_engine,
            bytes,
            prompt,
            &mut || {},
        );
        agent_result(outcome).map_err(|error| media_error_message(&error))
    })
}

fn vectorize_image(
    g: &mut Graph,
    args: &Value,
    runtime: Option<SharedImageAiRuntime>,
) -> Result<Value, String> {
    let id = arg_str(args, "id").unwrap_or_default().to_owned();
    let Some(node) = g.node(&js(&id)).cloned() else {
        return Err(format!("Node \"{id}\" not found"));
    };
    let Some(image_hash) = vectorizable_image_fill(&node) else {
        return Err(format!(
            "\"{}\" has no visible image fill to vectorize",
            node_name(&node)
        ));
    };
    let Some(runtime) = runtime else {
        return Err(VECTORIZE_UNAVAILABLE.to_owned());
    };
    let Some(bytes) = g.images.get(&js(&image_hash)).cloned() else {
        return Err(format!(
            "The image data of \"{}\" is missing",
            node_name(&node)
        ));
    };
    // The service may outlast the image: another edit can change it meanwhile.
    let changed = || {
        format!(
            "The image of \"{}\" changed before vectorizing finished",
            node_name(&node)
        )
    };
    let svg = order(runtime, Some(image_hash), changed, move |runtime| {
        let provider = selected_vectorize_provider(&runtime.vectorize_preferences);
        // A store that cannot be read has no key for the caller, as with the other image tools.
        let api_key = resolve_vectorize_credential(&*runtime.credentials, provider)
            .ok()
            .flatten();
        let mut http = runtime.http.client();
        let result = request_vector_svg(
            &mut *http,
            provider,
            api_key,
            &bytes,
            &mut *runtime.vectorize_preparer,
            &mut || {},
        );
        vectorize_agent_result(provider.definition().name, result)
            .map_err(|error| media_error_message(&error))
    })?;
    let profile = text_of(&g.document_color_space);
    let vectorized_result = core_editor::e9::svg_to_vector_paths(
        &svg,
        node_width(&node),
        node_height(&node),
        None,
        false,
        Some(&profile),
    )
    .map_err(|error| crate::host::tool_error_text(&error))?;
    let Some(vectorized_result) = vectorized_result.filter(|result| !result.paths.is_empty())
    else {
        return Err("The vectorize service returned no paths".to_owned());
    };
    let bounds = vectorized_result.content_bounds;
    let vectorized = core_editor::e5::vectorize::Vectorized {
        paths: vectorized_result.paths,
        content: core_editor::e5::vectorize::Rect {
            x: bounds.0,
            y: bounds.1,
            width: bounds.2,
            height: bounds.3,
        },
    };
    let frame_id = core_editor::e5::vectorize::create_vector_frame_beside(g, &js(&id), &vectorized)
        .map_err(|error| crate::host::tool_error_text(&error))?;
    let Some(frame_id) = frame_id else {
        return Err(format!(
            "Could not add the vectors beside \"{}\"",
            node_name(&node)
        ));
    };
    let Some(frame) = g.node(&frame_id).cloned() else {
        return Err(format!(
            "Could not add the vectors beside \"{}\"",
            node_name(&node)
        ));
    };
    Ok(json!({
        "id": text_of(&frame_id),
        "name": node_name(&frame),
        "type": node_type(&frame),
        "source_id": id,
        "paths": frame.child_ids.value().map_or(0, |children| children.len()),
    }))
}

fn parse_photo_requests(value: &str) -> Result<Vec<Value>, String> {
    let parsed: Value =
        serde_json::from_str(value).map_err(|_| "Invalid JSON in requests".to_owned())?;
    let requests = match parsed {
        Value::Array(items) => items,
        other => vec![other],
    };
    if requests.is_empty() {
        return Err("Empty requests array".to_owned());
    }
    Ok(requests)
}

fn stock_fill(image_hash: &str) -> Value {
    json!({
        "type": "IMAGE",
        "visible": true,
        "opacity": 1,
        "color": { "r": 0, "g": 0, "b": 0, "a": 1 },
        "imageScaleMode": "FILL",
        "imageHash": image_hash
    })
}

type Photo = Result<(StockPhotoResult, Vec<u8>), String>;

struct StockFlow {
    slot: usize,
    id: String,
    query: String,
    index: f64,
    orientation: Option<StockPhotoOrientation>,
    target_dim: f64,
}

fn validate_stock_target(g: &Graph, id: &str) -> Result<(), String> {
    let Some(node) = g.node(&js(id)) else {
        return Err("Not found".to_owned());
    };
    let node_name = node_name(node);
    let node_type = node_type(node);
    if !STOCK_PHOTO_TARGET_TYPES.contains(&node_type.as_str()) {
        return Err(format!(
            "\"{node_name}\" ({node_type}) is not a suitable stock photo target"
        ));
    }
    if node_type == "VECTOR"
        && node
            .vector_network
            .value()
            .and_then(|network| network.as_ref())
            .is_none_or(|network| network.regions.is_empty())
    {
        return Err(format!(
            "\"{node_name}\" has no closed vector regions — use closed area geometry"
        ));
    }
    if node_type != "BOOLEAN_OPERATION"
        && node
            .child_ids
            .value()
            .is_some_and(|children| !children.is_empty())
    {
        return Err(format!(
            "\"{node_name}\" has children — use a leaf image placeholder"
        ));
    }
    Ok(())
}

fn stock_photo(
    g: &mut Graph,
    args: &Value,
    runtime: Option<SharedImageAiRuntime>,
) -> Result<Value, String> {
    let Some(runtime) = runtime else {
        return Err(STOCK_PHOTO_NO_KEY.to_owned());
    };
    let provider_name = runtime
        .lock()
        .ok()
        .and_then(|runtime| runtime.stock_photo.active_provider().map(str::to_owned));
    let Some(provider_name) = provider_name else {
        return Err(STOCK_PHOTO_NO_KEY.to_owned());
    };
    let Some(service) = StockPhotoService::parse(&provider_name) else {
        return Err(STOCK_PHOTO_NO_KEY.to_owned());
    };
    let requests_text = arg_str(args, "requests").unwrap_or_default();
    let requests = parse_photo_requests(requests_text)?;
    let mut slots: Vec<Option<Value>> = vec![None; requests.len()];
    let mut flows = Vec::new();
    for (idx, request) in requests.iter().enumerate() {
        let id = request
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        match validate_stock_target(g, &id) {
            Ok(()) => {
                let query = request
                    .get("query")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let index = request.get("index").and_then(Value::as_f64).unwrap_or(0.0);
                let orientation = match request.get("orientation").and_then(Value::as_str) {
                    Some("portrait") => Some(StockPhotoOrientation::Portrait),
                    Some("square") => Some(StockPhotoOrientation::Square),
                    _ => Some(StockPhotoOrientation::Landscape),
                };
                let target_dim = g
                    .node(&js(&id))
                    .map(|node| node_width(node).max(node_height(node)))
                    .unwrap_or(0.0);
                flows.push(StockFlow {
                    slot: idx,
                    id,
                    query,
                    index,
                    orientation,
                    target_dim,
                });
            }
            Err(message) => slots[idx] = Some(json!({ "id": id, "error": message })),
        }
    }
    let wanted: Vec<(usize, String)> = flows
        .iter()
        .map(|flow| (flow.slot, flow.id.clone()))
        .collect();
    let mut photos = order(runtime, None, String::new, move |runtime| {
        Ok(stock_photos(service, flows, runtime))
    })?;
    for (slot, id) in wanted {
        let outcome = photos
            .remove(&slot)
            .unwrap_or_else(|| Err("The stock photo request failed".to_owned()));
        slots[slot] = Some(match outcome {
            Err(message) => json!({ "id": id, "error": message }),
            Ok((photo, bytes)) => {
                let hash = store_image(g, &bytes);
                match update_node_fills(g, &id, vec![stock_fill(&hash)]) {
                    Ok(()) => json!({
                        "id": id,
                        "photo": {
                            "sourceId": photo.source_id,
                            "photographer": photo.photographer,
                            "width": photo.width,
                            "height": photo.height,
                            "provider": provider_name
                        }
                    }),
                    Err(message) => json!({ "id": id, "error": message }),
                }
            }
        });
    }
    let results: Vec<Value> = slots
        .into_iter()
        .map(|slot| slot.unwrap_or(Value::Null))
        .collect();
    let applied = results
        .iter()
        .filter(|result| result.get("photo").is_some())
        .count();
    let failed = results.len() - applied;
    let mut out = Map::new();
    out.insert("applied".into(), json!(applied));
    out.insert("failed".into(), json!(failed));
    out.insert("provider".into(), Value::String(provider_name));
    out.insert("results".into(), Value::Array(results));
    Ok(Value::Object(out))
}

/// The photo of every flow, by its slot.
///
/// TS runs `Promise.all(reqs.map(applyPhoto))`, so each request's search and download overlap with the others: one
/// scoped thread per request over its own `HttpClient` client and a snapshot of the stock client.
fn stock_photos(
    service: StockPhotoService,
    flows: Vec<StockFlow>,
    runtime: &ImageAiRuntime,
) -> HashMap<usize, Photo> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = flows
            .into_iter()
            .map(|flow| {
                let (client, stock) = (runtime.http.client(), runtime.stock_photo.clone());
                let slot = flow.slot;
                let photo = scope.spawn(move || run_stock_flow(service, &flow, client, stock));
                (slot, photo)
            })
            .collect();
        handles
            .into_iter()
            .map(|(slot, handle)| {
                let photo = handle
                    .join()
                    .unwrap_or_else(|_| Err("The stock photo request failed".to_owned()));
                (slot, photo)
            })
            .collect()
    })
}

/// One request's independent stock-photo flow: search, pick the photo, download it, and report
/// an Unsplash use (errors ignored). Runs on its own thread; the caller applies the bytes to the
/// graph in request order.
fn run_stock_flow(
    service: StockPhotoService,
    flow: &StockFlow,
    mut client: Box<dyn HttpClient + Send>,
    mut stock: StockPhotoClient,
) -> Photo {
    let options = StockPhotoSearchOptions {
        per_page: (flow.index + 3.0).min(15.0),
        page: None,
        orientation: flow.orientation,
        target_dim: flow.target_dim,
    };
    let photos = stock
        .search(&mut *client, service, &flow.query, &options)
        .map_err(|error| media_error_message(&error))?;
    if photos.is_empty() {
        return Err(format!("No photos for \"{}\"", flow.query));
    }
    let selected = flow.index.max(0.0).min((photos.len() - 1) as f64) as usize;
    let photo = photos
        .get(selected)
        .cloned()
        .ok_or_else(|| format!("No photos for \"{}\"", flow.query))?;
    let bytes = download_photo(&mut *client, &photo.url)
        .map_err(|message| format!("Download: {message}"))?;
    if service == StockPhotoService::Unsplash {
        let _ = stock.report_use(&mut *client, service, &photo);
    }
    Ok((photo, bytes))
}

fn download_photo(http: &mut dyn HttpClient, url: &str) -> Result<Vec<u8>, String> {
    let request = HttpRequest::new("GET", url.to_owned()).limits(300_000, 64 * 1024 * 1024, 4096);
    let mut response = match http.fetch(&request) {
        Ok(response) => response,
        Err(HttpError::Timeout) => return Err("The operation was aborted.".to_owned()),
        Err(HttpError::Network(message) | HttpError::TypeError(message)) => return Err(message),
        Err(HttpError::RangeError(message)) => return Err(message),
    };
    if !(200..300).contains(&response.status) {
        return Err(format!("Download {}", response.status));
    }
    match response.body.read_bounded(64 * 1024 * 1024) {
        Ok(bytes) => Ok(bytes),
        Err(desktop_media::http::BodyError::TooLarge) => Err("Download: too large".to_owned()),
        Err(desktop_media::http::BodyError::Timeout) => {
            Err("The operation was aborted.".to_owned())
        }
        Err(desktop_media::http::BodyError::Network(message)) => Err(message),
    }
}
