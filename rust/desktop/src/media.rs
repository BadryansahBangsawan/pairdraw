//! Real runtime for Image AI, stock photos, and vectorization (milestone 4, slice U8).
//!
//! Connects `desktop-media` (HTTP seam, provider clients, credentials, preferences) to the desktop
//! app's `LocalStorage`, keychain `CredentialStore`, Skia raster engines, and the MCP host's
//! `ImageAiApp` seam.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use desktop_media::credentials::{
    BackendError, CredentialBackend, CredentialError, CredentialErrorCode, CredentialRef,
    CredentialStatus, credential_key, credential_ref,
};
use desktop_media::http::HttpClient;
use desktop_media::image_ai::credentials::{
    image_ai_credential_ref, resolve_image_ai_credential, set_image_ai_credential,
};
use desktop_media::image_ai::preferences::ImageAiPreferences;
use desktop_media::image_ai::prepare::ImagePrepareEngine;
use desktop_media::photo_search::PHOTO_SERVICE_STORAGE_KEY;
use desktop_media::stock_photo::{StockPhotoClient, StockPhotoService};
use desktop_media::vectorize::credentials::{
    resolve_vectorize_credential, set_vectorize_credential, vectorize_credential_ref,
};
use desktop_media::vectorize::preferences::VectorizePreferences;
use desktop_media::vectorize::preprocess::{VectorizeImageEngine, preprocess_for_vectorize};
use desktop_media::vectorize::providers::VectorizeProviderId;
use desktop_media::vectorize::request::VectorizePreparer;
use desktop_services::credentials::CredentialStore;
use pairdraw_mcp_host::{
    HttpClientSource, ImageAiApp, ImageAiRuntime, LiveHttpClients, SharedImageAiRuntime,
};
use scene_graph::scene::Graph;
use scene_graph::types::{JsString, SceneNode, encode_node};
use serde_json::Value;

use crate::services::{DynCredentialBackend, SharedCredentialStore};
use crate::storage::LocalStorage;

/// Preference keys matching TS `src/app/editor/{image-ai,vectorize}/preferences.ts`.
pub const IMAGE_AI_PROVIDER_KEY: &str = "pairdraw:image-ai:provider";
pub const IMAGE_AI_BASE_URL_KEY: &str = "pairdraw:image-ai:base-url";
pub const IMAGE_AI_MODEL_KEY: &str = "pairdraw:image-ai:model";
pub const IMAGE_AI_BACKGROUND_SERVICE_KEY: &str = "pairdraw:image-ai:background-service";
pub const VECTORIZE_PROVIDER_KEY: &str = "pairdraw:vectorize:provider";
pub const STOCK_PHOTO_SERVICE_KEY: &str = PHOTO_SERVICE_STORAGE_KEY;

pub const IMAGE_MAX_DIMENSION: f64 = 4096.0;

/// Maximum raster dimensions decoded and clamped for canvas placement.
pub fn decode_raster_dimensions(bytes: &[u8]) -> Option<(f64, f64)> {
    let header = sg_images::image_header(bytes);
    let (mut width, mut height) = if let Some((_, w, h)) = header {
        // Verify the image body actually decodes (a valid header on corrupt bytes is refused).
        let _img = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(bytes))?;
        (w, h)
    } else {
        let img = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(bytes))?;
        (f64::from(img.width()), f64::from(img.height()))
    };
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return None;
    }
    if width > IMAGE_MAX_DIMENSION || height > IMAGE_MAX_DIMENSION {
        let ratio = (IMAGE_MAX_DIMENSION / width).min(IMAGE_MAX_DIMENSION / height);
        width = (width * ratio).round();
        height = (height * ratio).round();
    }
    Some((width, height))
}

/// Filename stem used when naming a placed image layer.
pub fn node_stem(name: &str) -> String {
    std::path::Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(name)
        .to_owned()
}

/// Stock photo credential refs matching TS `src/app/settings/credentials/migration.ts`.
pub fn stock_credential_ref(service: StockPhotoService) -> Option<CredentialRef> {
    match service {
        StockPhotoService::Pexels => credential_ref("pexels", "api-key", "default").ok(),
        StockPhotoService::Unsplash => credential_ref("unsplash", "access-key", "default").ok(),
    }
}

/// Reads a `StockPhotoService`'s credential status from the credential store.
pub fn stock_credential_status(
    store: &SharedCredentialStore,
    service: StockPhotoService,
) -> CredentialStatus {
    key_status(store, stock_credential_ref(service))
}

/// Whether a key is there. A refusal of this question does not pause the store.
fn key_status(store: &SharedCredentialStore, reference: Option<CredentialRef>) -> CredentialStatus {
    let status = reference.and_then(|reference| store.lock().ok()?.status(&reference).ok());
    status.unwrap_or(CredentialStatus::Missing)
}

/// Reads a `StockPhotoService`'s saved key from the credential store.
pub fn resolve_stock_credential(
    store: &SharedCredentialStore,
    service: StockPhotoService,
) -> Option<String> {
    read_stock_credential(&SharedCredentialBackend(Arc::clone(store)), service)
}

fn read_stock_credential(
    backend: &dyn CredentialBackend,
    service: StockPhotoService,
) -> Option<String> {
    let reference = stock_credential_ref(service)?;
    desktop_media::credentials::resolve_credential(backend, &reference)
        .ok()
        .flatten()
}

/// Saves (or clears when blank) a `StockPhotoService`'s key in the credential store.
pub fn set_stock_credential(
    store: &SharedCredentialStore,
    service: StockPhotoService,
    value: &str,
) -> Result<(), String> {
    let reference = stock_credential_ref(service)
        .ok_or_else(|| "Credential reference is invalid".to_owned())?;
    let backend = SharedCredentialBackend(Arc::clone(store));
    desktop_media::credentials::set_credential(&backend, &reference, value).map_err(|e| e.message)
}

pub fn load_image_ai_preferences(storage: &LocalStorage) -> ImageAiPreferences {
    let mut prefs = ImageAiPreferences::default();
    if let Some(v) = storage.get(IMAGE_AI_PROVIDER_KEY) {
        prefs.set_provider_id(&v);
    }
    if let Some(v) = storage.get(IMAGE_AI_BASE_URL_KEY) {
        prefs.set_base_url(&v);
    }
    if let Some(v) = storage.get(IMAGE_AI_MODEL_KEY) {
        prefs.set_model(&v);
    }
    if let Some(v) = storage.get(IMAGE_AI_BACKGROUND_SERVICE_KEY) {
        prefs.set_background_service_id(&v);
    }
    prefs
}

pub fn save_image_ai_preferences(storage: &mut LocalStorage, prefs: &ImageAiPreferences) {
    storage.set(IMAGE_AI_PROVIDER_KEY, &prefs.stored_provider);
    storage.set(IMAGE_AI_BASE_URL_KEY, prefs.base_url());
    storage.set(IMAGE_AI_MODEL_KEY, prefs.model());
    storage.set(
        IMAGE_AI_BACKGROUND_SERVICE_KEY,
        &prefs.stored_background_service,
    );
}

pub fn load_vectorize_preferences(storage: &LocalStorage) -> VectorizePreferences {
    let mut prefs = VectorizePreferences::default();
    if let Some(v) = storage.get(VECTORIZE_PROVIDER_KEY) {
        prefs.set_provider_id(&v);
    }
    prefs
}

pub fn save_vectorize_preferences(storage: &mut LocalStorage, prefs: &VectorizePreferences) {
    storage.set(VECTORIZE_PROVIDER_KEY, &prefs.stored_provider);
}

pub fn get_image_ai_status(store: &SharedCredentialStore, id: &str) -> CredentialStatus {
    key_status(store, image_ai_credential_ref(id).ok())
}

pub fn set_image_ai_key(
    store: &SharedCredentialStore,
    id: &str,
    value: &str,
) -> Result<(), String> {
    let backend = SharedCredentialBackend(Arc::clone(store));
    set_image_ai_credential(&backend, id, value).map_err(|e| e.message)
}

pub fn get_image_ai_key(store: &SharedCredentialStore, id: &str) -> Option<String> {
    let backend = SharedCredentialBackend(Arc::clone(store));
    resolve_image_ai_credential(&backend, id).ok().flatten()
}

pub fn get_vectorize_status(
    store: &SharedCredentialStore,
    provider: VectorizeProviderId,
) -> CredentialStatus {
    key_status(store, vectorize_credential_ref(provider).ok())
}

pub fn set_vectorize_key(
    store: &SharedCredentialStore,
    provider: VectorizeProviderId,
    value: &str,
) -> Result<(), String> {
    let backend = SharedCredentialBackend(Arc::clone(store));
    set_vectorize_credential(&backend, provider, value).map_err(|e| e.message)
}

pub fn get_vectorize_key(
    store: &SharedCredentialStore,
    provider: VectorizeProviderId,
) -> Option<String> {
    let backend = SharedCredentialBackend(Arc::clone(store));
    resolve_vectorize_credential(&backend, provider)
        .ok()
        .flatten()
}

/// Builds a `StockPhotoClient` configured with whatever Pexels/Unsplash keys exist in `store`.
pub fn configured_stock_photo_client(store: &SharedCredentialStore) -> StockPhotoClient {
    stock_photo_client(&SharedCredentialBackend(Arc::clone(store)))
}

fn stock_photo_client(backend: &dyn CredentialBackend) -> StockPhotoClient {
    let mut client = StockPhotoClient::new();
    if let Some(pexels) = read_stock_credential(backend, StockPhotoService::Pexels)
        && !pexels.trim().is_empty()
    {
        client.set_pexels_api_key(Some(&pexels));
    }
    if let Some(unsplash) = read_stock_credential(backend, StockPhotoService::Unsplash)
        && !unsplash.trim().is_empty()
    {
        client.set_unsplash_access_key(Some(&unsplash));
    }
    client
}

/// Adapter forwarding `desktop_media::credentials::CredentialBackend` to `SharedCredentialStore`.
/// Reading and changing a key goes through the store, so a keychain that refuses pauses it until
/// "Retry access" in Settings; asking whether a key is there does not.
#[derive(Clone)]
pub struct SharedCredentialBackend(pub SharedCredentialStore);

impl SharedCredentialBackend {
    /// Runs `operation` on the store for `account`, which reads `v1:<integration>:<profile>:<field>`.
    fn interactive<T>(
        &self,
        account: &str,
        operation: impl FnOnce(
            &mut CredentialStore<DynCredentialBackend>,
            &CredentialRef,
        ) -> Result<T, CredentialError>,
    ) -> Result<T, BackendError> {
        let mut parts = account.split(':').skip(1).map(str::to_owned);
        let mut part = || parts.next().ok_or(BackendError::Failed);
        let reference = CredentialRef {
            integration_id: part()?,
            profile_id: part()?,
            field: part()?,
        };
        let mut store = self.0.lock().map_err(|_| BackendError::Failed)?;
        operation(&mut store, &reference).map_err(|error| match error.code {
            CredentialErrorCode::Locked => BackendError::Locked,
            CredentialErrorCode::Unavailable => BackendError::Unavailable,
            _ => BackendError::Failed,
        })
    }
}

impl CredentialBackend for SharedCredentialBackend {
    fn exists(&self, account: &str) -> Result<bool, BackendError> {
        let guard = self.0.lock().map_err(|_| BackendError::Failed)?;
        guard.backend().exists(account)
    }

    fn read(&self, account: &str) -> Result<Option<String>, BackendError> {
        self.interactive(account, |store, reference| store.read(reference))
    }

    fn write(&self, account: &str, value: &str) -> Result<(), BackendError> {
        self.interactive(account, |store, reference| store.write(reference, value))
    }

    fn remove(&self, account: &str) -> Result<(), BackendError> {
        self.interactive(account, |store, reference| store.remove(reference))
    }
}

/// Wrapper exposing an `Arc<dyn HttpClientSource>` as a boxed `HttpClientSource`.
pub struct ArcHttpClientSource(pub Arc<dyn HttpClientSource>);

impl HttpClientSource for ArcHttpClientSource {
    fn client(&self) -> Box<dyn HttpClient + Send> {
        self.0.client()
    }
}

/// Default live `HttpClientSource` over `desktop-media`'s `UreqHttp`.
pub fn live_http_source() -> Arc<dyn HttpClientSource> {
    Arc::new(LiveHttpClients)
}

/// Shared Skia raster decode/resize/PNG-encode helper for `prepare_image_for_service` and
/// `preprocess_for_vectorize`.
fn skia_decode_size(bytes: &[u8]) -> Option<(i32, i32)> {
    let img = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(bytes))?;
    let w = img.width();
    let h = img.height();
    if w > 0 && h > 0 { Some((w, h)) } else { None }
}

fn skia_resize_png(bytes: &[u8], width: i32, height: i32) -> Option<Vec<u8>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let img = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(bytes))?;
    let mut surface = skia_safe::surfaces::raster_n32_premul((width, height))?;
    let canvas = surface.canvas();
    canvas.clear(skia_safe::Color::TRANSPARENT);
    let dst = skia_safe::Rect::from_wh(width as f32, height as f32);
    let sampling =
        skia_safe::SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::None);
    canvas.draw_image_rect_with_sampling_options(
        &img,
        None,
        dst,
        sampling,
        &skia_safe::Paint::default(),
    );
    let snap = surface.image_snapshot();
    let encoded = snap.encode(None, skia_safe::EncodedImageFormat::PNG, 100)?;
    Some(encoded.as_bytes().to_vec())
}

fn skia_encode_source_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(bytes))?;
    let encoded = img.encode(None, skia_safe::EncodedImageFormat::PNG, 100)?;
    Some(encoded.as_bytes().to_vec())
}

/// Real `ImagePrepareEngine` backed by Skia (`skia-safe`).
#[derive(Default)]
pub struct SkiaImagePrepareEngine;

impl ImagePrepareEngine for SkiaImagePrepareEngine {
    fn decode_size(&mut self, bytes: &[u8]) -> Option<(i64, i64)> {
        let (w, h) = skia_decode_size(bytes)?;
        Some((i64::from(w), i64::from(h)))
    }

    fn resize_png(&mut self, bytes: &[u8], width: i64, height: i64) -> Option<Vec<u8>> {
        let w = i32::try_from(width).ok()?;
        let h = i32::try_from(height).ok()?;
        skia_resize_png(bytes, w, h)
    }
}

/// Real `VectorizeImageEngine` backed by Skia (`skia-safe`).
#[derive(Default)]
pub struct SkiaVectorizeImageEngine;

impl VectorizeImageEngine for SkiaVectorizeImageEngine {
    fn decode_size(&mut self, bytes: &[u8]) -> Option<(f64, f64)> {
        let (w, h) = skia_decode_size(bytes)?;
        Some((f64::from(w), f64::from(h)))
    }

    fn encode_source_png(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        skia_encode_source_png(bytes)
    }

    fn resize_png(&mut self, bytes: &[u8], width: f64, height: f64) -> Option<Vec<u8>> {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return None;
        }
        skia_resize_png(bytes, width.round() as i32, height.round() as i32)
    }
}

/// Real `VectorizePreparer` wrapping `preprocess_for_vectorize` over `SkiaVectorizeImageEngine`.
#[derive(Default)]
pub struct SkiaVectorizePreparer;

impl VectorizePreparer for SkiaVectorizePreparer {
    fn preprocess_for_vectorize(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        let mut engine = SkiaVectorizeImageEngine;
        preprocess_for_vectorize(&mut engine, bytes).map(|img| img.png_bytes)
    }
}

/// The keys one `image_ai` call uses, read before it runs. The store of the system can take long: it may be stuck, or
/// ask the person first, as the one of a Mac does.
#[derive(Clone)]
pub struct ReadKeys(HashMap<String, Result<Option<String>, BackendError>>);

impl ReadKeys {
    /// Reads `accounts`, in their order.
    pub fn read(store: &SharedCredentialStore, accounts: Vec<String>) -> Self {
        let backend = SharedCredentialBackend(Arc::clone(store));
        let read = |account: String| {
            let key = backend.read(&account);
            (account, key)
        };
        Self(accounts.into_iter().map(read).collect())
    }
}

impl CredentialBackend for ReadKeys {
    fn read(&self, account: &str) -> Result<Option<String>, BackendError> {
        self.0.get(account).cloned().unwrap_or(Ok(None))
    }

    fn write(&self, _: &str, _: &str) -> Result<(), BackendError> {
        Err(BackendError::Failed)
    }

    fn remove(&self, _: &str) -> Result<(), BackendError> {
        Err(BackendError::Failed)
    }
}

/// The accounts whose keys an action of `image_ai` uses, and no other: the system may ask the person for each.
pub fn key_accounts(storage: &LocalStorage, action: &str) -> Vec<String> {
    let image = || {
        let preferences = load_image_ai_preferences(storage);
        image_ai_credential_ref(preferences.provider_id()).ok()
    };
    let vector =
        || vectorize_credential_ref(load_vectorize_preferences(storage).provider_id()).ok();
    let references = match action {
        "generate" | "replace_background" => vec![image()],
        "remove_background" => {
            let preferences = load_image_ai_preferences(storage);
            if preferences.background_service_id() == "remove-bg" {
                vec![image_ai_credential_ref("remove-bg").ok()]
            } else {
                vec![image()]
            }
        }
        "generate_svg" | "vectorize" => vec![vector()],
        "stock_photo" => vec![
            stock_credential_ref(StockPhotoService::Pexels),
            stock_credential_ref(StockPhotoService::Unsplash),
        ],
        _ => Vec::new(),
    };
    references
        .iter()
        .flatten()
        .filter_map(|reference| credential_key(reference).ok())
        .collect()
}

/// Builds a fresh `ImageAiRuntime` over the live (or injected) HTTP source, the keys that were
/// read, and stored preferences.
pub fn build_image_ai_runtime(
    storage: &LocalStorage,
    keys: ReadKeys,
    http: Arc<dyn HttpClientSource>,
) -> ImageAiRuntime {
    let stock_photo = stock_photo_client(&keys);
    ImageAiRuntime {
        http: Box::new(ArcHttpClientSource(http)),
        credentials: Box::new(keys),
        image_ai_preferences: load_image_ai_preferences(storage),
        vectorize_preferences: load_vectorize_preferences(storage),
        prepare_engine: Box::new(SkiaImagePrepareEngine),
        vectorize_preparer: Box::new(SkiaVectorizePreparer),
        stock_photo,
    }
}

/// `pairdraw_mcp_host::ImageAiApp` implementation backed by the desktop runtime.
pub struct DesktopImageAiApp {
    runtime: SharedImageAiRuntime,
}

impl DesktopImageAiApp {
    pub fn new(runtime: ImageAiRuntime) -> Self {
        Self {
            runtime: Arc::new(Mutex::new(runtime)),
        }
    }
}

impl ImageAiApp for DesktopImageAiApp {
    fn runtime(&self) -> SharedImageAiRuntime {
        Arc::clone(&self.runtime)
    }
}

/// Topmost visible image fill's `imageHash`, matching TS `vectorizableImageFill`.
pub fn vectorizable_image_fill(node: &SceneNode) -> Option<String> {
    let kind = node.type_.value().map(|t| t.as_str()).unwrap_or_default();
    if kind == "PAGE" || kind == "CANVAS" || kind == "DOCUMENT" {
        return None;
    }
    let val: Value = serde_json::from_str(&encode_node(node)).ok()?;
    let fills = val.get("fills")?.as_array()?;
    for fill in fills.iter().rev() {
        let fill_type = fill.get("type").and_then(Value::as_str);
        let visible = fill.get("visible").and_then(Value::as_bool).unwrap_or(true);
        let hash = fill.get("imageHash").and_then(Value::as_str);
        if fill_type == Some("IMAGE")
            && visible
            && let Some(hash) = hash
            && !hash.is_empty()
        {
            return Some(hash.to_owned());
        }
    }
    None
}

/// Whether `node_id` has an image fill and can be vectorized / background-edited.
pub fn node_vectorizable_image(graph: &Graph, node_id: &JsString) -> Option<(String, Vec<u8>)> {
    let node = graph.node(node_id)?;
    let hash = vectorizable_image_fill(node)?;
    let bytes = graph.images.get(&JsString::from(hash.as_str()))?.clone();
    Some((hash, bytes))
}

/// Converts provider SVG into a vector frame beside `node_id` as one undo step (`addVectorFrameBeside`).
pub fn add_vectorized_svg_beside(
    editor: &mut core_editor::Editor,
    graph: &mut Graph,
    node_id: &JsString,
    expected_hash: &str,
    svg: &str,
) -> Result<JsString, String> {
    let Some(current) = graph.node(node_id).cloned() else {
        return Err("The image changed before vectorization finished".to_owned());
    };
    if vectorizable_image_fill(&current).as_deref() != Some(expected_hash) {
        return Err("The image changed before vectorization finished".to_owned());
    }
    let width = current.width.value().copied().unwrap_or(0.0);
    let height = current.height.value().copied().unwrap_or(0.0);
    let profile = String::from_utf16_lossy(&graph.document_color_space.0);
    let vectorized_result =
        core_editor::e9::svg_to_vector_paths(svg, width, height, None, false, Some(&profile))?;
    let Some(vectorized_result) = vectorized_result.filter(|r| !r.paths.is_empty()) else {
        return Err("The vectorizer returned no editable paths".to_owned());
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
    let frame_id =
        core_editor::e5::vectorize::add_vector_frame_beside(editor, graph, node_id, &vectorized)?;
    frame_id.ok_or_else(|| "Could not add vector layers beside this image".to_owned())
}

/// Shortens a vectorize error message to 240 chars (`vectorize/action.ts:12,27`).
pub fn truncate_vectorize_error(message: &str) -> String {
    const MAX: usize = 240;
    if message.chars().count() <= MAX {
        message.to_owned()
    } else {
        let prefix: String = message.chars().take(MAX).collect();
        format!("{prefix}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skia_engines_decode_and_resize_png() {
        let bytes = include_bytes!("../../parity/flows/browser-shot.png");
        let mut prep = SkiaImagePrepareEngine;
        assert_eq!(prep.decode_size(bytes), Some((320, 200)));
        let resized = prep.resize_png(bytes, 64, 40).expect("resize png");
        assert_eq!(prep.decode_size(&resized), Some((64, 40)));

        let mut vec_prep = SkiaVectorizePreparer;
        let prepped = vec_prep
            .preprocess_for_vectorize(bytes)
            .expect("vectorize preprocess");
        let mut vec_eng = SkiaVectorizeImageEngine;
        let (w, h) = vec_eng.decode_size(&prepped).expect("decode prepped");
        assert!(w >= 256.0 && h >= 256.0);
    }
}
