//! Shell wiring for milestone 4 slice U8: Settings › Image services, Image AI prompt dialog,
//! Stock photo picker, Image fill picker, Canvas context menu (`AI image` + `Convert to vector`),
//! and Command palette `AI image` group. All labels match `packages/vue/src/i18n/messages/*`
//! (ADR-061).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use desktop_media::credentials::CredentialStatus;
use desktop_media::image_ai::apply::{can_hold_image_fill, orientation_for};
use desktop_media::image_ai::failure::image_failure_reason;
use desktop_media::image_ai::openai::validate_image_ai_base_url;
use desktop_media::image_ai::request::{
    ImageAiOutcome, background_service_name, image_service_name, request_background_removal,
    request_background_replacement, request_image_generation, request_svg_generation,
    svg_service_name,
};
use desktop_media::image_ai::types::{
    DEFAULT_IMAGE_AI_MODEL, IMAGE_AI_PROVIDER_DEFINITIONS, ImageAIOrientation,
    ImageGenerationRequest,
};
use desktop_media::palette::{PaletteContext, palette_items};
use desktop_media::photo_search::{PHOTO_SERVICES, PhotoSearchState};
use desktop_media::stock_photo::{StockPhotoKeyCheck, StockPhotoResult, StockPhotoService};
use desktop_media::vectorize::providers::{VECTORIZE_PROVIDER_DEFINITIONS, VectorizeProviderId};
use desktop_media::vectorize::request::{VectorSvgResult, request_vector_svg};
use pairdraw_mcp_host::HttpClientSource;
use scene_graph::types::{JsString, NodePatch, decode_node_patch, encode_node};
use serde_json::{Value, json};
use slint::{
    ComponentHandle as _, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

use super::{PaletteGroup, PaletteItem, Shell, ToastTone};
use crate::media::{
    STOCK_PHOTO_SERVICE_KEY, SkiaImagePrepareEngine, SkiaVectorizePreparer,
    add_vectorized_svg_beside, configured_stock_photo_client, failure_reason_text,
    get_image_ai_status, get_vectorize_key, get_vectorize_status, load_image_ai_preferences,
    load_vectorize_preferences, node_vectorizable_image, resolve_stock_credential,
    save_image_ai_preferences, save_vectorize_preferences, set_image_ai_key, set_stock_credential,
    set_vectorize_key, stock_credential_status, truncate_vectorize_error, vectorizable_image_fill,
};
use crate::{MainWindow, StockPhotoRowData, U8};

type PhotoLoadResult = Result<(Vec<StockPhotoResult>, Vec<(String, Vec<u8>)>), ()>;

/// Completed background worker results pushed onto the UI thread without polling.
enum MediaWorkerEvent {
    KeyCheck {
        status: i32,
        message: String,
    },
    BgEdit {
        outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
        node_id: String,
        hash: String,
        undo_label: &'static str,
        done_msg: &'static str,
    },
    GenerateFill {
        outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
        node_id: String,
        fill_index: Option<usize>,
    },
    GenerateLayer {
        outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
        layer_name: String,
    },
    GenerateSvg {
        outcome: Result<ImageAiOutcome<String>, desktop_media::MediaError>,
    },
    Vectorize {
        provider_name: &'static str,
        result: Result<VectorSvgResult, desktop_media::MediaError>,
        node_id: String,
        hash: String,
    },
    PhotoLoad {
        generation: u64,
        page: i64,
        result: PhotoLoadResult,
    },
    PhotoDownload {
        node_id: String,
        fill_index: Option<usize>,
        result: Result<Vec<u8>, ()>,
    },
}

type MediaEventQueue = Arc<Mutex<VecDeque<MediaWorkerEvent>>>;

fn send_media_event(
    queue: &MediaEventQueue,
    window_weak: &slint::Weak<MainWindow>,
    event: MediaWorkerEvent,
) {
    if let Ok(mut q) = queue.lock() {
        q.push_back(event);
    }
    let window_weak = window_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(window) = window_weak.upgrade() {
            window.global::<U8>().invoke_drain_events();
        }
    });
}

const IMAGE_SCALE_MODES: [&str; 5] = ["FILL", "FIT", "STRETCH", "CROP", "TILE"];
const IMAGE_SCALE_LABELS: [&str; 5] = ["Fill", "Fit", "Stretch", "Crop", "Tile"];
const LAYER_NAME_MAX_LENGTH: usize = 40;
const GENERATED_IMAGE_NAME: &str = "Generated image";

/// Shell-owned UI state for slice U8.
pub struct U8UiState {
    /// When true, HTTP requests run synchronously on the calling thread (deterministic flows/tests).
    /// GUI mode uses background worker threads + `slint::invoke_from_event_loop`.
    pub sync_io: bool,
    /// Prevents overlapping image AI / vectorize requests.
    pub running: bool,

    // Settings › Image services drill-in state
    pub settings_editing: String,
    pub settings_busy: bool,
    pub settings_error: String,
    pub editor_provider_id: String,
    pub editor_base_url: String,
    pub editor_base_url_error: String,
    pub editor_model: String,
    pub editor_key_draft: String,
    pub editor_clear_key: bool,
    pub editor_testing: bool,
    pub editor_test_status: i32,
    pub editor_test_message: String,

    // Image AI prompt dialog
    pub prompt_open: bool,
    pub prompt_mode: String,
    pub prompt_node_id: Option<String>,
    pub prompt_fill_index: Option<usize>,
    pub prompt_text: String,
    pub prompt_orientation: ImageAIOrientation,
    pub prompt_transparent: bool,

    // Stock photo picker
    pub photo_open: bool,
    pub photo_search: PhotoSearchState,
    pub photo_page: i64,
    pub photo_thumbs: HashMap<String, Image>,
    pub photo_generation: u64,
    pub photo_anchor_x: f32,
    pub photo_anchor_y: f32,

    // Image fill picker cached preview
    pub fill_preview_hash: String,
    pub fill_preview_image: Option<Image>,

    /// Canvas context menu
    pub ctx_open: bool,
    pub ctx_x: f32,
    pub ctx_y: f32,
    pub ctx_ai_submenu_open: bool,

    events: MediaEventQueue,
}

impl Default for U8UiState {
    fn default() -> Self {
        Self {
            sync_io: false,
            running: false,
            settings_editing: String::new(),
            settings_busy: false,
            settings_error: String::new(),
            editor_provider_id: String::new(),
            editor_base_url: String::new(),
            editor_base_url_error: String::new(),
            editor_model: String::new(),
            editor_key_draft: String::new(),
            editor_clear_key: false,
            editor_testing: false,
            editor_test_status: 0,
            editor_test_message: String::new(),
            prompt_open: false,
            prompt_mode: "generate-image".to_owned(),
            prompt_node_id: None,
            prompt_fill_index: None,
            prompt_text: String::new(),
            prompt_orientation: ImageAIOrientation::Square,
            prompt_transparent: false,
            photo_open: false,
            photo_search: PhotoSearchState::new(None),
            photo_page: 1,
            photo_thumbs: HashMap::new(),
            photo_generation: 0,
            photo_anchor_x: 292.0,
            photo_anchor_y: 120.0,
            fill_preview_hash: String::new(),
            fill_preview_image: None,
            ctx_open: false,
            ctx_x: 0.0,
            ctx_y: 0.0,
            ctx_ai_submenu_open: false,
            events: Arc::new(Mutex::new(VecDeque::new())),
        }
    }
}

fn status_label(status: CredentialStatus) -> &'static str {
    if status == CredentialStatus::Configured {
        "Configured"
    } else {
        "Not configured"
    }
}

fn decode_image_to_slint(bytes: &[u8]) -> Option<Image> {
    let img = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(bytes))?;
    let w = img.width();
    let h = img.height();
    if w <= 0 || h <= 0 {
        return None;
    }
    let info = skia_safe::ImageInfo::new(
        (w, h),
        skia_safe::ColorType::RGBA8888,
        skia_safe::AlphaType::Unpremul,
        None,
    );
    let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
    if !img.read_pixels(
        &info,
        &mut buf,
        (w as usize) * 4,
        (0, 0),
        skia_safe::image::CachingHint::Disallow,
    ) {
        return None;
    }
    let pixel_buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&buf, w as u32, h as u32);
    Some(Image::from_rgba8(pixel_buf))
}

fn layer_name_from_prompt(prompt: &str, fallback: &str) -> String {
    let collapsed = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return fallback.to_owned();
    }
    let chars: Vec<char> = collapsed.chars().collect();
    if chars.len() <= LAYER_NAME_MAX_LENGTH {
        collapsed
    } else {
        chars[..LAYER_NAME_MAX_LENGTH].iter().collect()
    }
}

fn parse_picker_fill_index(target: Option<&str>) -> Option<usize> {
    let (kind, idx) = target?.split_once(':')?;
    if kind == "fill" {
        idx.parse().ok()
    } else {
        None
    }
}

fn single_selected_id(app: &crate::App) -> Option<JsString> {
    if app.editor.state.selected_ids.len() == 1 {
        app.editor.state.selected_ids.first().cloned()
    } else {
        None
    }
}

fn fetch_thumbnail_bytes(http: &Arc<dyn HttpClientSource>, url: &str) -> Option<Vec<u8>> {
    if url.trim().is_empty() {
        return None;
    }
    let mut client = http.client();
    let req = desktop_media::http::HttpRequest::new("GET", url.to_owned()).limits(
        15_000,
        16 * 1024 * 1024,
        4096,
    );
    let mut resp = client.fetch(&req).ok()?;
    if !(200..300).contains(&resp.status) {
        return None;
    }
    resp.body.read_bounded(16 * 1024 * 1024).ok()
}

fn key_check_message(service_name: &str, check: Result<StockPhotoKeyCheck, &str>) -> (i32, String) {
    match check {
        Ok(StockPhotoKeyCheck::Ok) => (1, format!("{service_name} accepted this key.")),
        Ok(StockPhotoKeyCheck::Rejected) => {
            if service_name == "Unsplash" {
                (
                    2,
                    "Unsplash refused this key. Paste your app’s Access Key, not its Secret key."
                        .to_owned(),
                )
            } else {
                (
                    2,
                    format!("{service_name} refused this key. Check that you copied all of it."),
                )
            }
        }
        Ok(StockPhotoKeyCheck::RateLimited) => (
            2,
            format!(
                "This key has used up its {service_name} requests for this hour. Try again later."
            ),
        ),
        Ok(StockPhotoKeyCheck::Network) => (
            2,
            format!("Couldn’t reach {service_name}. Check your network connection."),
        ),
        Ok(StockPhotoKeyCheck::Failed) => (
            2,
            format!("{service_name} didn’t answer the test. Try again later."),
        ),
        Err(msg) => (2, msg.to_owned()),
    }
}

fn apply_image_fill_to_node(
    app: &mut crate::App,
    node_id: &JsString,
    bytes: &[u8],
    fill_index: Option<usize>,
    expected_hash: Option<&str>,
    label: &str,
) -> Result<(), String> {
    let node = app
        .document
        .graph()
        .node(node_id)
        .cloned()
        .ok_or_else(|| "The target layer no longer exists.".to_owned())?;
    let val: Value =
        serde_json::from_str(&encode_node(&node)).map_err(|e| format!("encode node: {e}"))?;
    let mut fills = val
        .get("fills")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    if let Some(expected) = expected_hash {
        let current = vectorizable_image_fill(&node);
        if current.as_deref() != Some(expected) {
            return Err("The image changed before the request finished.".to_owned());
        }
    }

    let hash = sg_images::compute_image_hash(bytes);
    app.document
        .graph_mut()
        .set_image(JsString::from(hash.as_str()), bytes.to_vec());

    let target_index = if let Some(idx) = fill_index {
        if idx >= fills.len() {
            return Err("The target fill no longer exists.".to_owned());
        }
        Some(idx)
    } else if expected_hash.is_some() {
        fills.iter().rposition(|f| {
            f.get("type").and_then(Value::as_str) == Some("IMAGE")
                && f.get("visible").and_then(Value::as_bool).unwrap_or(true)
        })
    } else {
        fills
            .iter()
            .rposition(|f| f.get("type").and_then(Value::as_str) == Some("IMAGE"))
    };

    if let Some(idx) = target_index {
        let mut updated = fills[idx].clone();
        if let Some(obj) = updated.as_object_mut() {
            obj.insert("type".to_owned(), json!("IMAGE"));
            obj.insert("imageHash".to_owned(), json!(hash));
            obj.entry("imageScaleMode".to_owned())
                .or_insert_with(|| json!("FILL"));
            obj.insert("visible".to_owned(), json!(true));
            obj.entry("opacity".to_owned()).or_insert_with(|| json!(1));
        }
        fills[idx] = updated;
    } else {
        fills.push(json!({
            "type": "IMAGE",
            "imageHash": hash,
            "imageScaleMode": "FILL",
            "color": { "r": 0.0, "g": 0.0, "b": 0.0, "a": 0.0 },
            "opacity": 1.0,
            "visible": true
        }));
    }

    let patch: NodePatch = decode_node_patch(&json!({ "fills": fills }).to_string())?;
    let crate::App {
        document, editor, ..
    } = app;
    editor.update_node_with_undo(document.graph_mut(), node_id, &patch, JsString::from(label))?;
    app.dirty = true;
    Ok(())
}

/// Installs all U8 Slint callbacks.
pub(super) fn install(window: &MainWindow, shell: &std::rc::Rc<std::cell::RefCell<Shell>>) {
    let u8_g = window.global::<U8>();
    let weak = std::rc::Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade() {
            f(&mut shell.borrow_mut());
        }
    };

    // Settings > Image services
    {
        let with = with.clone();
        u8_g.on_settings_edit(move |svc| with(&|s| s.media_settings_edit(&svc)));
    }
    {
        let with = with.clone();
        u8_g.on_settings_cancel(move || with(&|s| s.media_settings_cancel()));
    }
    {
        let with = with.clone();
        u8_g.on_settings_save(move || with(&|s| s.media_settings_save()));
    }
    {
        let with = with.clone();
        u8_g.on_settings_key_edited(move |val| {
            with(&|s| {
                let mut st = s.u8.borrow_mut();
                st.editor_key_draft = val.to_string();
                if !st.editor_testing {
                    st.editor_test_status = 0;
                    st.editor_test_message.clear();
                }
            });
        });
    }
    {
        let with = with.clone();
        u8_g.on_settings_clear_key(move || with(&|s| s.media_settings_clear_key()));
    }
    {
        let with = with.clone();
        u8_g.on_settings_provider_chosen(move |idx| {
            with(&|s| s.media_settings_provider_chosen(idx));
        });
    }
    {
        let with = with.clone();
        u8_g.on_settings_base_url_edited(move |val| {
            with(&|s| {
                let mut st = s.u8.borrow_mut();
                st.editor_base_url = val.to_string();
                st.editor_base_url_error.clear();
            });
        });
    }
    {
        let with = with.clone();
        u8_g.on_settings_model_edited(move |val| {
            with(&|s| {
                s.u8.borrow_mut().editor_model = val.to_string();
            });
        });
    }
    {
        let with = with.clone();
        u8_g.on_settings_test_key(move || with(&|s| s.media_settings_test_key()));
    }

    // Image AI prompt dialog
    {
        let with = with.clone();
        u8_g.on_prompt_edited(move |val| {
            with(&|s| {
                s.u8.borrow_mut().prompt_text = val.to_string();
                s.refresh_u8_prompt();
            });
        });
    }
    {
        let with = with.clone();
        u8_g.on_prompt_set_orientation(move |idx| {
            with(&|s| {
                s.u8.borrow_mut().prompt_orientation = match idx {
                    1 => ImageAIOrientation::Landscape,
                    2 => ImageAIOrientation::Portrait,
                    _ => ImageAIOrientation::Square,
                };
                s.refresh_u8_prompt();
            });
        });
    }
    {
        let with = with.clone();
        u8_g.on_prompt_toggle_transparent(move || {
            with(&|s| {
                let mut st = s.u8.borrow_mut();
                st.prompt_transparent = !st.prompt_transparent;
                drop(st);
                s.refresh_u8_prompt();
            });
        });
    }
    {
        let with = with.clone();
        u8_g.on_prompt_submit(move || with(&|s| s.submit_image_ai_prompt()));
    }
    {
        let with = with.clone();
        u8_g.on_prompt_close(move || with(&|s| s.close_image_ai_prompt()));
    }

    // Image fill picker
    {
        let with = with.clone();
        u8_g.on_fill_choose_image(move || with(&|s| s.fill_picker_choose_image()));
    }
    {
        let with = with.clone();
        u8_g.on_fill_open_stock_photo(move |x, y| {
            with(&|s| s.open_photo_picker(x, y));
        });
    }
    {
        let with = with.clone();
        u8_g.on_fill_set_scale_mode(move |idx| with(&|s| s.fill_picker_set_scale_mode(idx)));
    }
    {
        let with = with.clone();
        u8_g.on_fill_rotate_90(move || with(&|s| s.fill_picker_rotate_90()));
    }
    {
        let with = with.clone();
        u8_g.on_fill_set_tile_scale(move |text| with(&|s| s.fill_picker_set_tile_scale(&text)));
    }
    {
        let with = with.clone();
        u8_g.on_fill_set_filter(move |key, value| {
            with(&|s| s.fill_picker_set_filter(&key, f64::from(value)));
        });
    }
    {
        let with = with.clone();
        u8_g.on_fill_remove_bg(move || {
            with(&|s| {
                if let Some(id) = s.single_selected_id() {
                    s.run_remove_background(&id);
                }
            });
        });
    }
    {
        let with = with.clone();
        u8_g.on_fill_replace_bg(move || {
            with(&|s| s.open_image_ai_prompt("replace-background", None))
        });
    }
    {
        let with = with.clone();
        u8_g.on_fill_generate(move || {
            with(&|s| {
                let idx = parse_picker_fill_index(s.panels_state().picker.as_deref());
                s.open_image_ai_prompt("generate-fill", idx);
            });
        });
    }

    // Stock photo picker
    {
        let with = with.clone();
        u8_g.on_photo_close(move || with(&|s| s.close_photo_picker()));
    }
    {
        let with = with.clone();
        u8_g.on_photo_query_edited(move |val| with(&|s| s.photo_picker_query_edited(&val)));
    }
    {
        let with = with.clone();
        u8_g.on_photo_service_chosen(move |svc| with(&|s| s.photo_picker_set_service(&svc)));
    }
    {
        let with = with.clone();
        u8_g.on_photo_select(move |id| with(&|s| s.photo_picker_select(&id)));
    }
    {
        let with = with.clone();
        u8_g.on_photo_load_more(move || with(&|s| s.photo_picker_load_more()));
    }
    {
        let with = with.clone();
        u8_g.on_photo_open_settings(move || {
            with(&|s| {
                s.close_photo_picker();
                s.open_settings();
                s.settings_section_chosen("services");
            });
        });
    }

    // Canvas context menu
    {
        let with = with.clone();
        u8_g.on_ctx_close(move || with(&|s| s.close_canvas_context_menu()));
    }
    {
        let with = with.clone();
        u8_g.on_ctx_action(move |act| with(&|s| s.run_canvas_context_action(&act)));
    }
    {
        let with = with.clone();
        u8_g.on_drain_events(move || with(&|s| s.drain_media_events()));
    }
}

impl Shell {
    pub(super) fn single_selected_id(&self) -> Option<JsString> {
        let app = self.app()?;
        let app = app.borrow();
        single_selected_id(&app)
    }

    /// Closes the top-most U8 overlay on Escape.
    pub(super) fn escape_u8_overlay(&mut self) -> bool {
        if self.u8.borrow().prompt_open {
            self.close_image_ai_prompt();
            return true;
        }
        if self.u8.borrow().photo_open {
            self.close_photo_picker();
            return true;
        }
        if self.u8.borrow().ctx_open {
            self.close_canvas_context_menu();
            return true;
        }
        false
    }

    /// Enables synchronous HTTP mode for deterministic headless flows/tests.
    pub fn set_media_sync(&mut self, sync: bool) {
        self.u8.borrow_mut().sync_io = sync;
    }

    /// Replaces the HTTP source used by Settings key tests, Image AI UI, Photo picker, and MCP.
    pub fn set_media_http(&mut self, http: Arc<dyn HttpClientSource>) {
        self.media_http = http;
    }

    // -- Settings › Image services ----------------------------------------------------------

    pub fn refresh_media_settings(&self) {
        let Some(window) = self.window() else { return };
        let u8_g = window.global::<U8>();
        let (storage, creds) = {
            let ws = self.workspace.borrow();
            let prefs = load_image_ai_preferences(&ws.storage);
            let vec_prefs = load_vectorize_preferences(&ws.storage);
            ((prefs, vec_prefs), Arc::clone(&ws.credential_store))
        };
        let (img_prefs, vec_prefs) = storage;

        let pexels_status = stock_credential_status(&creds, StockPhotoService::Pexels);
        let unsplash_status = stock_credential_status(&creds, StockPhotoService::Unsplash);
        u8_g.set_settings_pexels_status(status_label(pexels_status).into());
        u8_g.set_settings_unsplash_status(status_label(unsplash_status).into());

        let vec_label = VECTORIZE_PROVIDER_DEFINITIONS
            .iter()
            .find(|d| d.id == vec_prefs.provider_id())
            .map_or("Recraft", |d| d.name);
        u8_g.set_settings_vectorize_label(vec_label.into());

        let img_label = if img_prefs.provider_id() == "openai" {
            IMAGE_AI_PROVIDER_DEFINITIONS[0].name
        } else {
            "OpenAI-compatible"
        };
        u8_g.set_settings_image_ai_label(img_label.into());

        let bg_label = if img_prefs.background_service_id() == "remove-bg" {
            "remove.bg"
        } else {
            "AI image service"
        };
        u8_g.set_settings_background_label(bg_label.into());

        let st = self.u8.borrow();
        u8_g.set_settings_editing(st.settings_editing.as_str().into());
        u8_g.set_settings_busy(st.settings_busy);
        u8_g.set_settings_error(st.settings_error.as_str().into());
        u8_g.set_editor_key_draft(st.editor_key_draft.as_str().into());
        u8_g.set_editor_base_url(st.editor_base_url.as_str().into());
        u8_g.set_editor_base_url_error(st.editor_base_url_error.as_str().into());
        u8_g.set_editor_model(st.editor_model.as_str().into());
        u8_g.set_editor_model_hint(format!("Leave empty to use {DEFAULT_IMAGE_AI_MODEL}.").into());
        u8_g.set_editor_testing(st.editor_testing);
        u8_g.set_editor_test_status(st.editor_test_status);
        u8_g.set_editor_test_message(st.editor_test_message.as_str().into());

        let editing = st.settings_editing.as_str();
        let provider_id = st.editor_provider_id.as_str();
        let clear_key = st.editor_clear_key;
        let saved_hint = "Leave empty to keep the saved key, or enter a new one to replace it.";
        let optional_hint = "Stored in your system keychain.";
        let replace_placeholder = "Saved — enter a new value to replace";

        match editing {
            "pexels" => {
                let saved = !clear_key && pexels_status == CredentialStatus::Configured;
                u8_g.set_editor_title("Pexels".into());
                u8_g.set_editor_key_label("API key".into());
                u8_g.set_editor_key_saved(saved);
                u8_g.set_editor_key_placeholder(
                    if saved { replace_placeholder } else { "" }.into(),
                );
                u8_g.set_editor_key_hint(if saved { saved_hint } else { optional_hint }.into());
                u8_g.set_editor_provider_options(ModelRc::new(VecModel::default()));
                u8_g.set_editor_show_base_url(false);
                u8_g.set_editor_show_model(false);
                u8_g.set_editor_show_test(true);
            }
            "unsplash" => {
                let saved = !clear_key && unsplash_status == CredentialStatus::Configured;
                u8_g.set_editor_title("Unsplash".into());
                u8_g.set_editor_key_label("Access key".into());
                u8_g.set_editor_key_saved(saved);
                u8_g.set_editor_key_placeholder(
                    if saved { replace_placeholder } else { "" }.into(),
                );
                u8_g.set_editor_key_hint(if saved { saved_hint } else { optional_hint }.into());
                u8_g.set_editor_provider_options(ModelRc::new(VecModel::default()));
                u8_g.set_editor_show_base_url(false);
                u8_g.set_editor_show_model(false);
                u8_g.set_editor_show_test(true);
            }
            "vectorize" => {
                let active =
                    VectorizeProviderId::parse(provider_id).unwrap_or(VectorizeProviderId::Recraft);
                let opts: Vec<SharedString> = VECTORIZE_PROVIDER_DEFINITIONS
                    .iter()
                    .map(|d| d.name.into())
                    .collect();
                let idx = VECTORIZE_PROVIDER_DEFINITIONS
                    .iter()
                    .position(|d| d.id == active)
                    .unwrap_or(0);
                let def = VECTORIZE_PROVIDER_DEFINITIONS[idx];
                let saved = !clear_key
                    && get_vectorize_status(&creds, active) == CredentialStatus::Configured;
                u8_g.set_editor_title("Image vectorization".into());
                u8_g.set_editor_provider_label("Vectorization service".into());
                u8_g.set_editor_provider_value(def.name.into());
                u8_g.set_editor_provider_options(ModelRc::new(VecModel::from(opts)));
                u8_g.set_editor_provider_index(idx as i32);
                u8_g.set_editor_key_label("API key".into());
                u8_g.set_editor_key_saved(saved);
                u8_g.set_editor_key_placeholder(
                    if saved {
                        replace_placeholder
                    } else {
                        def.key_placeholder
                    }
                    .into(),
                );
                u8_g.set_editor_key_hint(if saved { saved_hint } else { optional_hint }.into());
                u8_g.set_editor_show_base_url(false);
                u8_g.set_editor_show_model(false);
                u8_g.set_editor_show_test(false);
            }
            "image-ai" => {
                let active = if provider_id == "openai-compatible" {
                    "openai-compatible"
                } else {
                    "openai"
                };
                let idx = usize::from(active == "openai-compatible");
                let def = IMAGE_AI_PROVIDER_DEFINITIONS[idx];
                let opts: Vec<SharedString> = vec!["OpenAI".into(), "OpenAI-compatible".into()];
                let saved = !clear_key
                    && get_image_ai_status(&creds, active) == CredentialStatus::Configured;
                u8_g.set_editor_title("AI images".into());
                u8_g.set_editor_provider_label("Image service".into());
                u8_g.set_editor_provider_value(opts[idx].clone());
                u8_g.set_editor_provider_options(ModelRc::new(VecModel::from(opts)));
                u8_g.set_editor_provider_index(idx as i32);
                u8_g.set_editor_key_label("API key".into());
                u8_g.set_editor_key_saved(saved);
                u8_g.set_editor_key_placeholder(
                    if saved {
                        replace_placeholder
                    } else {
                        def.key_placeholder
                    }
                    .into(),
                );
                u8_g.set_editor_key_hint(if saved { saved_hint } else { optional_hint }.into());
                u8_g.set_editor_show_base_url(active == "openai-compatible");
                u8_g.set_editor_show_model(true);
                u8_g.set_editor_show_test(false);
            }
            "background" => {
                let active = if provider_id == "remove-bg" {
                    "remove-bg"
                } else {
                    "image-ai"
                };
                let idx = usize::from(active == "remove-bg");
                let opts: Vec<SharedString> = vec!["AI image service".into(), "remove.bg".into()];
                let saved = !clear_key
                    && get_image_ai_status(&creds, "remove-bg") == CredentialStatus::Configured;
                u8_g.set_editor_title("Background removal".into());
                u8_g.set_editor_provider_label("Background service".into());
                u8_g.set_editor_provider_value(opts[idx].clone());
                u8_g.set_editor_provider_options(ModelRc::new(VecModel::from(opts)));
                u8_g.set_editor_provider_index(idx as i32);
                u8_g.set_editor_key_label("API key".into());
                u8_g.set_editor_key_saved(saved);
                u8_g.set_editor_key_placeholder(
                    if saved {
                        replace_placeholder
                    } else {
                        "API key"
                    }
                    .into(),
                );
                u8_g.set_editor_key_hint(if saved { saved_hint } else { optional_hint }.into());
                u8_g.set_editor_show_base_url(false);
                u8_g.set_editor_show_model(false);
                u8_g.set_editor_show_test(false);
            }
            _ => {}
        }
    }

    pub fn media_settings_edit(&mut self, service: &str) {
        let (img_prefs, vec_prefs) = {
            let ws = self.workspace.borrow();
            (
                load_image_ai_preferences(&ws.storage),
                load_vectorize_preferences(&ws.storage),
            )
        };
        let mut st = self.u8.borrow_mut();
        st.settings_editing = service.to_owned();
        st.settings_error.clear();
        st.editor_base_url_error.clear();
        st.editor_key_draft.clear();
        st.editor_clear_key = false;
        st.editor_testing = false;
        st.editor_test_status = 0;
        st.editor_test_message.clear();
        match service {
            "vectorize" => st.editor_provider_id = vec_prefs.provider_id().as_str().to_owned(),
            "image-ai" => {
                st.editor_provider_id = img_prefs.provider_id().to_owned();
                st.editor_base_url = img_prefs.base_url().to_owned();
                st.editor_model = img_prefs.model().to_owned();
            }
            "background" => {
                st.editor_provider_id = img_prefs.background_service_id().to_owned();
            }
            _ => st.editor_provider_id.clear(),
        }
        drop(st);
        self.refresh_media_settings();
    }

    pub fn media_settings_cancel(&mut self) {
        let mut st = self.u8.borrow_mut();
        st.settings_editing.clear();
        st.settings_error.clear();
        st.editor_base_url_error.clear();
        st.editor_key_draft.clear();
        st.editor_clear_key = false;
        st.editor_test_status = 0;
        st.editor_test_message.clear();
        drop(st);
        if let Some(window) = self.window() {
            window.global::<U8>().set_editor_provider_menu_open(false);
        }
        self.refresh_media_settings();
    }

    pub fn media_settings_clear_key(&mut self) {
        let mut st = self.u8.borrow_mut();
        st.editor_key_draft.clear();
        st.editor_clear_key = true;
        st.editor_test_status = 0;
        st.editor_test_message.clear();
        drop(st);
        self.refresh_media_settings();
    }

    pub fn media_settings_provider_chosen(&mut self, index: i32) {
        let mut st = self.u8.borrow_mut();
        st.editor_clear_key = false;
        match st.settings_editing.as_str() {
            "vectorize" => {
                if let Some(def) = VECTORIZE_PROVIDER_DEFINITIONS.get(index.max(0) as usize) {
                    st.editor_provider_id = def.id.as_str().to_owned();
                }
            }
            "image-ai" => {
                st.editor_provider_id = if index == 1 {
                    "openai-compatible".to_owned()
                } else {
                    "openai".to_owned()
                };
                st.editor_base_url_error.clear();
            }
            "background" => {
                st.editor_provider_id = if index == 1 {
                    "remove-bg".to_owned()
                } else {
                    "image-ai".to_owned()
                };
                if st.editor_provider_id != "remove-bg" {
                    st.editor_key_draft.clear();
                }
            }
            _ => {}
        }
        drop(st);
        self.refresh_media_settings();
    }

    pub fn media_settings_save(&mut self) {
        let (editing, provider_id, base_url, model, key_draft, clear_key) = {
            let st = self.u8.borrow();
            (
                st.settings_editing.clone(),
                st.editor_provider_id.clone(),
                st.editor_base_url.clone(),
                st.editor_model.clone(),
                st.editor_key_draft.clone(),
                st.editor_clear_key,
            )
        };
        if editing.is_empty() {
            return;
        }
        if editing == "image-ai" && provider_id == "openai-compatible" {
            let trimmed = base_url.trim();
            if trimmed.is_empty() {
                self.u8.borrow_mut().editor_base_url_error = "This field is required.".to_owned();
                self.refresh_media_settings();
                return;
            }
            if validate_image_ai_base_url(trimmed).is_err() {
                self.u8.borrow_mut().editor_base_url_error =
                    "Use an HTTPS address, or HTTP only to localhost.".to_owned();
                self.refresh_media_settings();
                return;
            }
        }
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let cred_result = match editing.as_str() {
            "pexels" => {
                if clear_key && key_draft.trim().is_empty() {
                    set_stock_credential(&creds, StockPhotoService::Pexels, "")
                } else if !key_draft.trim().is_empty() {
                    set_stock_credential(&creds, StockPhotoService::Pexels, key_draft.trim())
                } else {
                    Ok(())
                }
            }
            "unsplash" => {
                if clear_key && key_draft.trim().is_empty() {
                    set_stock_credential(&creds, StockPhotoService::Unsplash, "")
                } else if !key_draft.trim().is_empty() {
                    set_stock_credential(&creds, StockPhotoService::Unsplash, key_draft.trim())
                } else {
                    Ok(())
                }
            }
            "vectorize" => {
                let provider = VectorizeProviderId::parse(&provider_id)
                    .unwrap_or(VectorizeProviderId::Recraft);
                let res = if clear_key && key_draft.trim().is_empty() {
                    set_vectorize_key(&creds, provider, "")
                } else if !key_draft.trim().is_empty() {
                    set_vectorize_key(&creds, provider, key_draft.trim())
                } else {
                    Ok(())
                };
                if res.is_ok() {
                    let mut ws = self.workspace.borrow_mut();
                    let mut prefs = load_vectorize_preferences(&ws.storage);
                    prefs.set_provider_id(provider.as_str());
                    save_vectorize_preferences(&mut ws.storage, &prefs);
                }
                res
            }
            "image-ai" => {
                let res = if clear_key && key_draft.trim().is_empty() {
                    set_image_ai_key(&creds, &provider_id, "")
                } else if !key_draft.trim().is_empty() {
                    set_image_ai_key(&creds, &provider_id, key_draft.trim())
                } else {
                    Ok(())
                };
                if res.is_ok() {
                    let mut ws = self.workspace.borrow_mut();
                    let mut prefs = load_image_ai_preferences(&ws.storage);
                    prefs.set_provider_id(&provider_id);
                    if provider_id == "openai-compatible" {
                        prefs.set_base_url(&base_url);
                    }
                    prefs.set_model(&model);
                    save_image_ai_preferences(&mut ws.storage, &prefs);
                }
                res
            }
            "background" => {
                let res = if provider_id == "remove-bg" {
                    if clear_key && key_draft.trim().is_empty() {
                        set_image_ai_key(&creds, "remove-bg", "")
                    } else if !key_draft.trim().is_empty() {
                        set_image_ai_key(&creds, "remove-bg", key_draft.trim())
                    } else {
                        Ok(())
                    }
                } else {
                    Ok(())
                };
                if res.is_ok() {
                    let mut ws = self.workspace.borrow_mut();
                    let mut prefs = load_image_ai_preferences(&ws.storage);
                    prefs.set_background_service_id(&provider_id);
                    save_image_ai_preferences(&mut ws.storage, &prefs);
                }
                res
            }
            _ => Ok(()),
        };
        match cred_result {
            Ok(()) => self.media_settings_cancel(),
            Err(err) => {
                self.u8.borrow_mut().settings_error = err;
                self.refresh_media_settings();
            }
        }
    }

    pub fn media_settings_test_key(&mut self) {
        let (editing, draft, clear_key, sync_io) = {
            let st = self.u8.borrow();
            if st.editor_testing {
                return;
            }
            (
                st.settings_editing.clone(),
                st.editor_key_draft.clone(),
                st.editor_clear_key,
                st.sync_io,
            )
        };
        let Some(service) = StockPhotoService::parse(&editing) else {
            return;
        };
        let name = if service == StockPhotoService::Unsplash {
            "Unsplash"
        } else {
            "Pexels"
        };
        let key = {
            let trimmed = draft.trim();
            if !trimmed.is_empty() {
                Some(trimmed.to_owned())
            } else if !clear_key {
                let creds = Arc::clone(&self.workspace.borrow().credential_store);
                resolve_stock_credential(&creds, service)
            } else {
                None
            }
        };
        let Some(key) = key.filter(|k| !k.is_empty()) else {
            let mut st = self.u8.borrow_mut();
            st.editor_test_status = 2;
            st.editor_test_message = "Enter or save an API key first.".to_owned();
            drop(st);
            self.refresh_media_settings();
            return;
        };
        let http = Arc::clone(&self.media_http);
        if sync_io {
            let mut client = http.client();
            let check =
                desktop_media::stock_photo::check_stock_photo_key(&mut *client, service, &key);
            let (status, msg) = key_check_message(name, Ok(check));
            let mut st = self.u8.borrow_mut();
            st.editor_test_status = status;
            st.editor_test_message = msg;
            drop(st);
            self.refresh_media_settings();
            return;
        }
        self.u8.borrow_mut().editor_testing = true;
        self.u8.borrow_mut().editor_test_message.clear();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            return;
        };
        self.refresh_media_settings();
        std::thread::spawn(move || {
            let mut client = http.client();
            let check =
                desktop_media::stock_photo::check_stock_photo_key(&mut *client, service, &key);
            let (status, message) = key_check_message(name, Ok(check));
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::KeyCheck { status, message },
            );
        });
    }

    // -- Image AI prompt dialog -------------------------------------------------------------

    pub fn open_image_ai_prompt(&mut self, mode: &str, fill_index: Option<usize>) {
        let for_layer = mode == "replace-background" || mode == "generate-fill";
        let node_id = if for_layer {
            self.single_selected_id()
        } else {
            None
        };
        if for_layer && node_id.is_none() {
            return;
        }
        let orientation = node_id
            .as_ref()
            .and_then(|id| {
                let app = self.app()?;
                let app = app.borrow();
                let node = app.document.graph().node(id)?;
                let w = node.width.value().copied().unwrap_or(0.0);
                let h = node.height.value().copied().unwrap_or(0.0);
                Some(orientation_for(w, h))
            })
            .unwrap_or(ImageAIOrientation::Square);
        let mut st = self.u8.borrow_mut();
        st.prompt_open = true;
        st.prompt_mode = mode.to_owned();
        st.prompt_node_id = node_id.map(|id| id.spelled());
        st.prompt_fill_index = if mode == "generate-fill" {
            fill_index
        } else {
            None
        };
        st.prompt_text.clear();
        st.prompt_orientation = orientation;
        st.prompt_transparent = false;
        drop(st);
        self.refresh_u8_prompt();
    }

    pub fn close_image_ai_prompt(&mut self) {
        self.u8.borrow_mut().prompt_open = false;
        self.refresh_u8_prompt();
    }

    pub fn refresh_u8_prompt(&self) {
        let Some(window) = self.window() else { return };
        let u8_g = window.global::<U8>();
        let st = self.u8.borrow();
        u8_g.set_prompt_open(st.prompt_open);
        if !st.prompt_open {
            return;
        }
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let vec_prefs = load_vectorize_preferences(&self.workspace.borrow().storage);
        let (title, placeholder, submit, service) = match st.prompt_mode.as_str() {
            "replace-background" => (
                "Replace background",
                "A sunny beach at golden hour",
                "Replace",
                image_service_name(&prefs),
            ),
            "generate-fill" => (
                "Generate image fill",
                "A ceramic coffee cup on a wooden table, soft daylight",
                "Generate",
                image_service_name(&prefs),
            ),
            "generate-svg" => (
                "Generate SVG",
                "A minimal rocket icon with rounded shapes",
                "Generate",
                svg_service_name(&vec_prefs).to_owned(),
            ),
            _ => (
                "Generate image",
                "A ceramic coffee cup on a wooden table, soft daylight",
                "Generate",
                image_service_name(&prefs),
            ),
        };
        let orient = match st.prompt_orientation {
            ImageAIOrientation::Square => 0,
            ImageAIOrientation::Landscape => 1,
            ImageAIOrientation::Portrait => 2,
        };
        u8_g.set_prompt_mode(st.prompt_mode.as_str().into());
        u8_g.set_prompt_title(title.into());
        u8_g.set_prompt_placeholder(placeholder.into());
        u8_g.set_prompt_submit_label(submit.into());
        u8_g.set_prompt_note(format!("Your prompt is sent to {service} with your own key.").into());
        u8_g.set_prompt_text(st.prompt_text.as_str().into());
        u8_g.set_prompt_orientation(orient);
        u8_g.set_prompt_transparent(st.prompt_transparent);
        u8_g.set_prompt_can_submit(!st.prompt_text.trim().is_empty());
    }

    pub fn submit_image_ai_prompt(&mut self) {
        let (mode, prompt, node_id, fill_index, orientation, transparent) = {
            let st = self.u8.borrow();
            let text = st.prompt_text.trim().to_owned();
            if !st.prompt_open || text.is_empty() {
                return;
            }
            (
                st.prompt_mode.clone(),
                text,
                st.prompt_node_id.clone(),
                st.prompt_fill_index,
                st.prompt_orientation,
                st.prompt_transparent,
            )
        };
        self.close_image_ai_prompt();
        match mode.as_str() {
            "replace-background" => {
                if let Some(id) = node_id {
                    self.run_replace_background(&JsString::from(id.as_str()), &prompt);
                }
            }
            "generate-fill" => {
                if let Some(id) = node_id {
                    self.run_generate_image_fill(
                        &JsString::from(id.as_str()),
                        &prompt,
                        orientation,
                        fill_index,
                    );
                }
            }
            "generate-svg" => self.run_generate_svg(&prompt),
            _ => self.run_generate_image_layer(&prompt, orientation, transparent),
        }
    }

    // -- Image AI & Vectorize actions -------------------------------------------------------

    fn begin_media_run(&mut self, progress_msg: &str) -> bool {
        if self.u8.borrow().running {
            self.toast("An image request is already running.", ToastTone::Default);
            return false;
        }
        self.u8.borrow_mut().running = true;
        self.toast(progress_msg, ToastTone::Default);
        self.refresh_fill_picker_ai_flags();
        true
    }

    fn end_media_run(&mut self) {
        self.u8.borrow_mut().running = false;
        self.refresh_fill_picker_ai_flags();
    }

    fn handle_media_error(&mut self, service: &str, err: &desktop_media::MediaError) {
        if err.name() == "ImageAIAuthError" || err.name() == "VectorizeAuthError" {
            self.toast(
                &format!("{service} rejected the saved API key. Update it in Settings."),
                ToastTone::Error,
            );
            self.open_settings();
            self.settings_section_chosen("services");
            return;
        }
        let reason = image_failure_reason(err);
        if matches!(
            reason,
            desktop_media::image_ai::failure::FailureReason::Authentication
                | desktop_media::image_ai::failure::FailureReason::Forbidden
        ) {
            self.toast(
                &format!("{service} rejected the saved API key. Update it in Settings."),
                ToastTone::Error,
            );
            self.open_settings();
            self.settings_section_chosen("services");
            return;
        }
        if reason == desktop_media::image_ai::failure::FailureReason::InsufficientCredit {
            self.toast(
                "Insufficient credit on the image service account.",
                ToastTone::Error,
            );
            self.open_settings();
            self.settings_section_chosen("services");
            return;
        }
        self.toast(
            &format!("{service}: {}", failure_reason_text(reason)),
            ToastTone::Error,
        );
    }

    fn handle_missing_setup(&mut self, service: &str, missing_base_url: bool) {
        if missing_base_url {
            self.toast(
                &format!("Set the {service} base URL in Settings › Image services."),
                ToastTone::Error,
            );
        } else {
            self.toast(
                &format!("Add a {service} API key in Settings › Image services."),
                ToastTone::Error,
            );
        }
        self.open_settings();
        self.settings_section_chosen("services");
    }

    pub fn run_remove_background(&mut self, node_id: &JsString) {
        let Some(app_rc) = self.app() else { return };
        let source = {
            let app = app_rc.borrow();
            node_vectorizable_image(app.document.graph(), node_id)
        };
        let Some((hash, bytes)) = source else {
            self.toast("The selected layer has no image data.", ToastTone::Error);
            return;
        };
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        let bg_service = background_service_name(&prefs);
        if !self.begin_media_run("Removing background…") {
            return;
        }
        let finish = |shell: &mut Shell,
                      outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
                      node_id: &JsString,
                      hash: &str| {
            shell.end_media_run();
            match outcome {
                Ok(ImageAiOutcome::Ok { value, .. }) => {
                    let applied = {
                        let mut app = app_rc.borrow_mut();
                        apply_image_fill_to_node(
                            &mut app,
                            node_id,
                            &value,
                            None,
                            Some(hash),
                            "Remove background",
                        )
                    };
                    match applied {
                        Ok(()) => {
                            shell.toast("Background removed", ToastTone::Default);
                            shell.after_panel_edit();
                        }
                        Err(msg) => shell.toast(&msg, ToastTone::Error),
                    }
                }
                Ok(ImageAiOutcome::MissingKey { service }) => {
                    shell.handle_missing_setup(&service, false);
                }
                Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                    shell.handle_missing_setup(&service, true);
                }
                Err(err) => shell.handle_media_error(&bg_service, &err),
            }
        };
        if sync_io {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let mut engine = SkiaImagePrepareEngine;
            let res = request_background_removal(
                &mut *client,
                &prefs,
                &backend,
                &mut engine,
                &bytes,
                &mut || {},
            );
            finish(self, res, node_id, &hash);
            return;
        }
        let node_id_str = node_id.spelled();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.end_media_run();
            return;
        };
        std::thread::spawn(move || {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let mut engine = SkiaImagePrepareEngine;
            let outcome = request_background_removal(
                &mut *client,
                &prefs,
                &backend,
                &mut engine,
                &bytes,
                &mut || {},
            );
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::BgEdit {
                    outcome,
                    node_id: node_id_str,
                    hash,
                    undo_label: "Remove background",
                    done_msg: "Background removed",
                },
            );
        });
    }

    fn finish_bg_edit_async(
        &mut self,
        outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
        node_id: &JsString,
        hash: &str,
        undo_label: &str,
        done_msg: &str,
    ) {
        self.end_media_run();
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let fallback_service = if undo_label == "Remove background" {
            background_service_name(&prefs)
        } else {
            image_service_name(&prefs)
        };
        match outcome {
            Ok(ImageAiOutcome::Ok { value, .. }) => {
                let Some(app_rc) = self.app() else { return };
                let applied = {
                    let mut app = app_rc.borrow_mut();
                    apply_image_fill_to_node(
                        &mut app,
                        node_id,
                        &value,
                        None,
                        Some(hash),
                        undo_label,
                    )
                };
                match applied {
                    Ok(()) => {
                        self.toast(done_msg, ToastTone::Default);
                        self.after_panel_edit();
                    }
                    Err(msg) => self.toast(&msg, ToastTone::Error),
                }
            }
            Ok(ImageAiOutcome::MissingKey { service }) => {
                self.handle_missing_setup(&service, false)
            }
            Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                self.handle_missing_setup(&service, true);
            }
            Err(err) => self.handle_media_error(&fallback_service, &err),
        }
    }

    pub fn run_replace_background(&mut self, node_id: &JsString, description: &str) {
        let Some(app_rc) = self.app() else { return };
        let source = {
            let app = app_rc.borrow();
            node_vectorizable_image(app.document.graph(), node_id)
        };
        let Some((hash, bytes)) = source else {
            self.toast("The selected layer has no image data.", ToastTone::Error);
            return;
        };
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        if !self.begin_media_run("Replacing background…") {
            return;
        }
        if sync_io {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let mut engine = SkiaImagePrepareEngine;
            let res = request_background_replacement(
                &mut *client,
                &prefs,
                &backend,
                &mut engine,
                &bytes,
                description,
                &mut || {},
            );
            self.finish_bg_edit_async(
                res,
                node_id,
                &hash,
                "Replace background",
                "Background replaced",
            );
            return;
        }
        let node_id_str = node_id.spelled();
        let desc = description.to_owned();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.end_media_run();
            return;
        };
        std::thread::spawn(move || {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let mut engine = SkiaImagePrepareEngine;
            let outcome = request_background_replacement(
                &mut *client,
                &prefs,
                &backend,
                &mut engine,
                &bytes,
                &desc,
                &mut || {},
            );
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::BgEdit {
                    outcome,
                    node_id: node_id_str,
                    hash,
                    undo_label: "Replace background",
                    done_msg: "Background replaced",
                },
            );
        });
    }

    pub fn run_generate_image_fill(
        &mut self,
        node_id: &JsString,
        prompt: &str,
        orientation: ImageAIOrientation,
        fill_index: Option<usize>,
    ) {
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        let req = ImageGenerationRequest {
            prompt: prompt.to_owned(),
            orientation,
            transparent: false,
        };
        if !self.begin_media_run("Generating image…") {
            return;
        }
        let finish = |shell: &mut Shell,
                      outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
                      node_id: &JsString| {
            shell.end_media_run();
            let svc = image_service_name(&prefs);
            match outcome {
                Ok(ImageAiOutcome::Ok { value, .. }) => {
                    let Some(app_rc) = shell.app() else { return };
                    let res = apply_image_fill_to_node(
                        &mut app_rc.borrow_mut(),
                        node_id,
                        &value,
                        fill_index,
                        None,
                        "Generate image fill",
                    );
                    match res {
                        Ok(()) => {
                            shell.toast("Image generated", ToastTone::Default);
                            shell.after_panel_edit();
                        }
                        Err(msg) => shell.toast(&msg, ToastTone::Error),
                    }
                }
                Ok(ImageAiOutcome::MissingKey { service }) => {
                    shell.handle_missing_setup(&service, false);
                }
                Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                    shell.handle_missing_setup(&service, true);
                }
                Err(err) => shell.handle_media_error(&svc, &err),
            }
        };
        if sync_io {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let res = request_image_generation(&mut *client, &prefs, &backend, &req, &mut || {});
            finish(self, res, node_id);
            return;
        }
        let node_id_str = node_id.spelled();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.end_media_run();
            return;
        };
        std::thread::spawn(move || {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let outcome =
                request_image_generation(&mut *client, &prefs, &backend, &req, &mut || {});
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::GenerateFill {
                    outcome,
                    node_id: node_id_str,
                    fill_index,
                },
            );
        });
    }

    fn finish_generate_fill_async(
        &mut self,
        outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
        node_id: &JsString,
        fill_index: Option<usize>,
    ) {
        self.end_media_run();
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let svc = image_service_name(&prefs);
        match outcome {
            Ok(ImageAiOutcome::Ok { value, .. }) => {
                let Some(app_rc) = self.app() else { return };
                let res = apply_image_fill_to_node(
                    &mut app_rc.borrow_mut(),
                    node_id,
                    &value,
                    fill_index,
                    None,
                    "Generate image fill",
                );
                match res {
                    Ok(()) => {
                        self.toast("Image generated", ToastTone::Default);
                        self.after_panel_edit();
                    }
                    Err(msg) => self.toast(&msg, ToastTone::Error),
                }
            }
            Ok(ImageAiOutcome::MissingKey { service }) => {
                self.handle_missing_setup(&service, false)
            }
            Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                self.handle_missing_setup(&service, true);
            }
            Err(err) => self.handle_media_error(&svc, &err),
        }
    }

    pub fn run_generate_image_layer(
        &mut self,
        prompt: &str,
        orientation: ImageAIOrientation,
        transparent: bool,
    ) {
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        let req = ImageGenerationRequest {
            prompt: prompt.to_owned(),
            orientation,
            transparent,
        };
        let layer_name = layer_name_from_prompt(prompt, GENERATED_IMAGE_NAME);
        if !self.begin_media_run("Generating image…") {
            return;
        }
        if sync_io {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let res = request_image_generation(&mut *client, &prefs, &backend, &req, &mut || {});
            self.finish_generate_layer_async(res, &layer_name);
            return;
        }
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.end_media_run();
            return;
        };
        std::thread::spawn(move || {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let outcome =
                request_image_generation(&mut *client, &prefs, &backend, &req, &mut || {});
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::GenerateLayer {
                    outcome,
                    layer_name,
                },
            );
        });
    }

    fn finish_generate_layer_async(
        &mut self,
        outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
        layer_name: &str,
    ) {
        self.end_media_run();
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let svc = image_service_name(&prefs);
        match outcome {
            Ok(ImageAiOutcome::Ok { value, .. }) => {
                let Some(app_rc) = self.app() else { return };
                let Some((w, h)) = crate::media::decode_raster_dimensions(&value) else {
                    self.toast("Could not decode the generated image.", ToastTone::Error);
                    return;
                };
                let applied: Result<(), String> = (|| {
                    let mut app = app_rc.borrow_mut();
                    let (cx, cy) = self.viewport_canvas_center(&app);
                    let parent = app.editor.state.current_page_id.clone();
                    let hash = sg_images::compute_image_hash(&value);
                    app.document
                        .graph_mut()
                        .set_image(JsString::from(hash.as_str()), value);
                    let patch: NodePatch = decode_node_patch(
                        &json!({
                            "name": layer_name,
                            "x": (cx - w / 2.0).round(),
                            "y": (cy - h / 2.0).round(),
                            "width": w,
                            "height": h,
                            "fills": [{
                                "type": "IMAGE",
                                "imageHash": hash,
                                "imageScaleMode": "FILL",
                                "color": { "r": 0.0, "g": 0.0, "b": 0.0, "a": 0.0 },
                                "opacity": 1.0,
                                "visible": true
                            }]
                        })
                        .to_string(),
                    )?;
                    let id = app
                        .document
                        .graph_mut()
                        .create_node("RECTANGLE", &parent, &patch)?;
                    app.editor.set_selected_ids(vec![id]);
                    app.dirty = true;
                    Ok(())
                })();
                match applied {
                    Ok(()) => {
                        self.toast("Image generated", ToastTone::Default);
                        self.after_panel_edit();
                    }
                    Err(msg) => self.toast(&msg, ToastTone::Error),
                }
            }
            Ok(ImageAiOutcome::MissingKey { service }) => {
                self.handle_missing_setup(&service, false)
            }
            Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                self.handle_missing_setup(&service, true);
            }
            Err(err) => self.handle_media_error(&svc, &err),
        }
    }

    pub fn run_generate_svg(&mut self, prompt: &str) {
        let vec_prefs = load_vectorize_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        if !self.begin_media_run("Generating SVG…") {
            return;
        }
        if sync_io {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let res =
                request_svg_generation(&mut *client, &vec_prefs, &backend, prompt, &mut || {});
            self.finish_generate_svg_async(res);
            return;
        }
        let prompt = prompt.to_owned();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.end_media_run();
            return;
        };
        std::thread::spawn(move || {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let outcome =
                request_svg_generation(&mut *client, &vec_prefs, &backend, &prompt, &mut || {});
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::GenerateSvg { outcome },
            );
        });
    }

    fn finish_generate_svg_async(
        &mut self,
        outcome: Result<ImageAiOutcome<String>, desktop_media::MediaError>,
    ) {
        self.end_media_run();
        let vec_prefs = load_vectorize_preferences(&self.workspace.borrow().storage);
        let svc = svg_service_name(&vec_prefs);
        match outcome {
            Ok(ImageAiOutcome::Ok { value, .. }) => {
                match self.place_file("Generated SVG.svg", "image/svg+xml", value.as_bytes()) {
                    Ok(()) => self.toast("SVG generated", ToastTone::Default),
                    Err(msg) => self.toast(&msg, ToastTone::Error),
                }
            }
            Ok(ImageAiOutcome::MissingKey { service }) => {
                self.handle_missing_setup(&service, false)
            }
            Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                self.handle_missing_setup(&service, true);
            }
            Err(err) => self.handle_media_error(svc, &err),
        }
    }

    pub fn run_vectorize_node(&mut self, node_id: &JsString) {
        let Some(app_rc) = self.app() else { return };
        let source = {
            let app = app_rc.borrow();
            node_vectorizable_image(app.document.graph(), node_id)
        };
        let Some((hash, bytes)) = source else {
            self.toast("The selected layer has no image data.", ToastTone::Error);
            return;
        };
        let vec_prefs = load_vectorize_preferences(&self.workspace.borrow().storage);
        let provider = vec_prefs.provider_id();
        let provider_name = VECTORIZE_PROVIDER_DEFINITIONS
            .iter()
            .find(|d| d.id == provider)
            .map_or("Recraft", |d| d.name);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let api_key = get_vectorize_key(&creds, provider);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        if !self.begin_media_run("Converting to vector…") {
            return;
        }
        if sync_io {
            let mut client = http.client();
            let mut prep = SkiaVectorizePreparer;
            let res = request_vector_svg(
                &mut *client,
                provider,
                api_key,
                &bytes,
                &mut prep,
                &mut || {},
            );
            self.finish_vectorize_async(provider_name, res, node_id, &hash);
            return;
        }
        let node_id_str = node_id.spelled();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.end_media_run();
            return;
        };
        std::thread::spawn(move || {
            let mut client = http.client();
            let mut prep = SkiaVectorizePreparer;
            let result = request_vector_svg(
                &mut *client,
                provider,
                api_key,
                &bytes,
                &mut prep,
                &mut || {},
            );
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::Vectorize {
                    provider_name,
                    result,
                    node_id: node_id_str,
                    hash,
                },
            );
        });
    }

    fn finish_vectorize_async(
        &mut self,
        provider_name: &str,
        result: Result<VectorSvgResult, desktop_media::MediaError>,
        node_id: &JsString,
        hash: &str,
    ) {
        self.end_media_run();
        match result {
            Ok(VectorSvgResult::MissingKey) => self.handle_missing_setup(provider_name, false),
            Ok(VectorSvgResult::Svg { svg }) => {
                let Some(app_rc) = self.app() else { return };
                let applied = {
                    let mut app = app_rc.borrow_mut();
                    let crate::App {
                        editor, document, ..
                    } = &mut *app;
                    let res = add_vectorized_svg_beside(
                        editor,
                        document.graph_mut(),
                        node_id,
                        hash,
                        &svg,
                    );
                    if res.is_ok() {
                        app.dirty = true;
                    }
                    res
                };
                match applied {
                    Ok(_) => {
                        self.toast("Image converted to vectors", ToastTone::Default);
                        self.after_panel_edit();
                    }
                    Err(msg) => self.toast(
                        &format!("{provider_name}: {}", truncate_vectorize_error(&msg)),
                        ToastTone::Error,
                    ),
                }
            }
            Err(err) => {
                if err.name() == "VectorizeAuthError" {
                    self.handle_media_error(provider_name, &err);
                } else {
                    self.toast(
                        &format!(
                            "{provider_name}: {}",
                            truncate_vectorize_error(err.message())
                        ),
                        ToastTone::Error,
                    );
                }
            }
        }
    }

    // -- Image fill picker ------------------------------------------------------------------

    pub(super) fn refresh_image_fill_picker(&self) {
        let Some(window) = self.window() else { return };
        let u8_g = window.global::<U8>();
        let target = self.panels_state().picker.clone();
        let fill_index = parse_picker_fill_index(target.as_deref());
        let info = self.app().and_then(|app_rc| {
            let app = app_rc.borrow();
            let node_id = single_selected_id(&app)?;
            let node = app.document.graph().node(&node_id)?;
            let kind = node.type_.value().map(|t| t.as_str()).unwrap_or_default();
            let can_gen = can_hold_image_fill(kind);
            let val: Value = serde_json::from_str(&encode_node(node)).ok()?;
            let fills = val.get("fills")?.as_array()?;
            let fill = fills.get(fill_index?)?;
            let hash = fill
                .get("imageHash")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let scale_mode = fill
                .get("imageScaleMode")
                .and_then(Value::as_str)
                .unwrap_or("FILL")
                .to_owned();
            let tile_scale = fill
                .get("scale")
                .and_then(Value::as_f64)
                .filter(|s| *s > 0.0)
                .unwrap_or(1.0);
            let filters = fill.get("filters");
            let fval = |k: &str| {
                filters
                    .and_then(|f| f.get(k))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0) as f32
            };
            let filter_vals = [
                fval("exposure"),
                fval("contrast"),
                fval("saturation"),
                fval("temperature"),
                fval("tint"),
                fval("highlights"),
                fval("shadows"),
            ];
            let top_hash = vectorizable_image_fill(node);
            let can_edit_bg = !hash.is_empty() && top_hash.as_deref() == Some(hash.as_str());
            let bytes = if hash.is_empty() {
                None
            } else {
                app.document
                    .graph()
                    .images
                    .get(&JsString::from(hash.as_str()))
                    .cloned()
            };
            Some((
                hash,
                scale_mode,
                tile_scale,
                filter_vals,
                can_gen,
                can_edit_bg,
                bytes,
            ))
        });

        let running = self.u8.borrow().running;
        u8_g.set_fill_running(running);

        if let Some((hash, scale_mode, tile_scale, filter_vals, can_gen, can_edit_bg, bytes)) = info
        {
            u8_g.set_fill_can_generate(can_gen);
            u8_g.set_fill_can_edit_bg(can_edit_bg);
            let scale_idx = IMAGE_SCALE_MODES
                .iter()
                .position(|m| *m == scale_mode)
                .unwrap_or(0);
            u8_g.set_fill_scale_index(scale_idx as i32);
            u8_g.set_fill_scale_mode(IMAGE_SCALE_LABELS[scale_idx].into());
            u8_g.set_fill_show_rotate(!matches!(scale_mode.as_str(), "CROP" | "STRETCH"));
            u8_g.set_fill_show_tile_scale(scale_mode == "TILE");
            u8_g.set_fill_tile_scale(format!("{}", (tile_scale * 100.0).round() as i64).into());
            u8_g.set_fill_exposure(filter_vals[0]);
            u8_g.set_fill_contrast(filter_vals[1]);
            u8_g.set_fill_saturation(filter_vals[2]);
            u8_g.set_fill_temperature(filter_vals[3]);
            u8_g.set_fill_tint(filter_vals[4]);
            u8_g.set_fill_highlights(filter_vals[5]);
            u8_g.set_fill_shadows(filter_vals[6]);

            if hash.is_empty() {
                u8_g.set_fill_has_image(false);
            } else {
                let mut st = self.u8.borrow_mut();
                if st.fill_preview_hash != hash {
                    st.fill_preview_hash = hash;
                    st.fill_preview_image = bytes.as_deref().and_then(decode_image_to_slint);
                }
                if let Some(img) = &st.fill_preview_image {
                    u8_g.set_fill_preview(img.clone());
                    u8_g.set_fill_has_image(true);
                } else {
                    u8_g.set_fill_has_image(false);
                }
            }
        } else {
            u8_g.set_fill_has_image(false);
            u8_g.set_fill_can_edit_bg(false);
            u8_g.set_fill_can_generate(false);
        }
    }

    pub(super) fn refresh_fill_picker_ai_flags(&self) {
        if let Some(window) = self.window() {
            let running = self.u8.borrow().running;
            let u8_g = window.global::<U8>();
            u8_g.set_fill_running(running);
            u8_g.set_ctx_running(running);
        }
    }

    pub(super) fn fill_picker_choose_image(&mut self) {
        let Some(path) = self.file_picker.pick_open() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            self.toast("Could not read that image file.", ToastTone::Error);
            return;
        };
        let Some(node_id) = self.single_selected_id() else {
            return;
        };
        let fill_index = parse_picker_fill_index(self.panels_state().picker.as_deref());
        let Some(app_rc) = self.app() else { return };
        let res = apply_image_fill_to_node(
            &mut app_rc.borrow_mut(),
            &node_id,
            &bytes,
            fill_index,
            None,
            "Change fills",
        );
        match res {
            Ok(()) => {
                self.refresh_image_fill_picker();
                self.after_panel_edit();
            }
            Err(msg) => self.toast(&msg, ToastTone::Error),
        }
    }

    pub(super) fn fill_picker_set_scale_mode(&mut self, index: i32) {
        let Some(mode) = IMAGE_SCALE_MODES.get(index.max(0) as usize) else {
            return;
        };
        let Some(fill_index) = parse_picker_fill_index(self.panels_state().picker.as_deref())
        else {
            return;
        };
        let Some(app_rc) = self.app() else { return };
        let Some(node_id) = single_selected_id(&app_rc.borrow()) else {
            return;
        };
        let res: Result<(), String> = (|| {
            let mut app = app_rc.borrow_mut();
            let node = app
                .document
                .graph()
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "No layer".to_owned())?;
            let val: Value =
                serde_json::from_str(&encode_node(&node)).map_err(|e| e.to_string())?;
            let mut fills = val
                .get("fills")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if let Some(obj) = fills.get_mut(fill_index).and_then(Value::as_object_mut) {
                obj.insert("imageScaleMode".to_owned(), json!(mode));
            }
            let patch: NodePatch = decode_node_patch(&json!({ "fills": fills }).to_string())?;
            let crate::App {
                document, editor, ..
            } = &mut *app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &node_id,
                &patch,
                JsString::from("Change fills"),
            )?;
            app.dirty = true;
            Ok(())
        })();
        if res.is_ok() {
            self.refresh_image_fill_picker();
            self.after_panel_edit();
        }
    }

    pub(super) fn fill_picker_rotate_90(&mut self) {
        self.mutate_picker_image_fill("Change fills", |obj| {
            let cur = obj
                .get("imageRotation")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            obj.insert("imageRotation".to_owned(), json!((cur + 90.0) % 360.0));
        });
    }

    pub(super) fn fill_picker_set_tile_scale(&mut self, text: &str) {
        let trimmed = text.trim().trim_end_matches('%').trim();
        let Ok(pct) = trimmed.parse::<f64>() else {
            return;
        };
        if pct.is_finite() && pct > 0.0 {
            self.mutate_picker_image_fill("Change fills", |obj| {
                obj.insert("scale".to_owned(), json!(pct / 100.0));
            });
        }
    }

    pub(super) fn fill_picker_set_filter(&mut self, key: &str, value: f64) {
        let clamped = value.clamp(-1.0, 1.0);
        let snapped = if clamped.abs() < 0.05 { 0.0 } else { clamped };
        let key_owned = key.to_owned();
        self.mutate_picker_image_fill("Adjust image", |obj| {
            let filters = obj
                .entry("filters")
                .or_insert_with(|| Value::Object(serde_json::Map::new()));
            if let Some(map) = filters.as_object_mut() {
                map.insert(key_owned.clone(), json!(snapped));
            }
        });
    }

    fn mutate_picker_image_fill(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut serde_json::Map<String, Value>),
    ) {
        let Some(fill_index) = parse_picker_fill_index(self.panels_state().picker.as_deref())
        else {
            return;
        };
        let Some(app_rc) = self.app() else { return };
        let Some(node_id) = single_selected_id(&app_rc.borrow()) else {
            return;
        };
        let res: Result<(), String> = (|| {
            let mut app = app_rc.borrow_mut();
            let node = app
                .document
                .graph()
                .node(&node_id)
                .cloned()
                .ok_or_else(|| "No layer".to_owned())?;
            let val: Value =
                serde_json::from_str(&encode_node(&node)).map_err(|e| e.to_string())?;
            let mut fills = val
                .get("fills")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if let Some(obj) = fills.get_mut(fill_index).and_then(Value::as_object_mut) {
                edit(obj);
            }
            let patch: NodePatch = decode_node_patch(&json!({ "fills": fills }).to_string())?;
            let crate::App {
                document, editor, ..
            } = &mut *app;
            editor.update_node_with_undo(
                document.graph_mut(),
                &node_id,
                &patch,
                JsString::from(label),
            )?;
            app.dirty = true;
            Ok(())
        })();
        if res.is_ok() {
            self.after_panel_edit();
        }
    }

    // -- Stock photo picker (`PhotoPicker.vue`) ---------------------------------------------

    pub fn open_photo_picker(&mut self, x: f32, y: f32) {
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let stored_service = self.workspace.borrow().storage.get(STOCK_PHOTO_SERVICE_KEY);
        let pexels_ok = stock_credential_status(&creds, StockPhotoService::Pexels)
            == CredentialStatus::Configured;
        let unsplash_ok = stock_credential_status(&creds, StockPhotoService::Unsplash)
            == CredentialStatus::Configured;
        let mut should_load = false;
        {
            let mut st = self.u8.borrow_mut();
            st.photo_open = true;
            st.photo_anchor_x = x;
            st.photo_anchor_y = y;
            if st.photo_search.photos.is_empty() && st.photo_search.query.is_empty() {
                st.photo_search = PhotoSearchState::new(stored_service.as_deref());
                st.photo_page = 1;
            }
            st.photo_search
                .set_service_configured(StockPhotoService::Pexels, pexels_ok);
            st.photo_search
                .set_service_configured(StockPhotoService::Unsplash, unsplash_ok);
            if !st.photo_search.has_key()
                && let Some(configured) = PHOTO_SERVICES
                    .iter()
                    .find(|item| st.photo_search.service_configured(item.id))
            {
                st.photo_search.set_service(configured.id);
            }
            if st.photo_search.has_key() && st.photo_search.photos.is_empty() {
                should_load = true;
            }
        }
        self.refresh_photo_picker();
        if should_load {
            self.photo_picker_load(1);
        }
    }

    pub fn close_photo_picker(&mut self) {
        self.u8.borrow_mut().photo_open = false;
        if let Some(window) = self.window() {
            window.global::<U8>().set_photo_service_menu_open(false);
        }
        self.refresh_photo_picker();
    }

    pub fn photo_picker_set_service(&mut self, svc: &str) {
        let Some(service) = StockPhotoService::parse(svc) else {
            return;
        };
        self.workspace
            .borrow_mut()
            .storage
            .set(STOCK_PHOTO_SERVICE_KEY, service.as_str());
        let has_key = {
            let mut st = self.u8.borrow_mut();
            st.photo_search.set_service(service);
            st.photo_generation += 1;
            st.photo_search.has_key()
        };
        self.refresh_photo_picker();
        if has_key {
            self.photo_picker_load(1);
        }
    }

    pub fn photo_picker_query_edited(&mut self, query: &str) {
        let has_key = {
            let mut st = self.u8.borrow_mut();
            st.photo_search.set_query(query);
            st.photo_generation += 1;
            st.photo_search.has_key()
        };
        self.refresh_photo_picker();
        if has_key {
            self.photo_picker_load(1);
        }
    }

    pub fn photo_picker_load_more(&mut self) {
        let (next, can) = {
            let st = self.u8.borrow();
            (
                st.photo_page + 1,
                st.photo_search.has_more && !st.photo_search.loading,
            )
        };
        if can {
            self.photo_picker_load(next);
        }
    }

    pub fn photo_picker_load(&mut self, page: i64) {
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let (service, query, sync_io, generation) = {
            let mut st = self.u8.borrow_mut();
            st.photo_search.loading = true;
            st.photo_search.failed = false;
            st.photo_generation += 1;
            (
                st.photo_search.service,
                st.photo_search.query.clone(),
                st.sync_io,
                st.photo_generation,
            )
        };
        self.refresh_photo_picker();

        let opts = desktop_media::stock_photo::StockPhotoSearchOptions {
            per_page: desktop_media::photo_search::PHOTOS_PER_PAGE,
            page: Some(page as f64),
            orientation: None,
            target_dim: desktop_media::photo_search::PLACED_PHOTO_SIZE,
        };
        let run_fetch = move || -> PhotoLoadResult {
            let mut stock = configured_stock_photo_client(&creds);
            let mut client = http.client();
            let trimmed = query.trim();
            let found = if trimmed.is_empty() {
                stock.browse(&mut *client, service, &opts)
            } else {
                stock.search(&mut *client, service, trimmed, &opts)
            }
            .map_err(|_| ())?;
            let mut thumbs = Vec::new();
            for photo in &found {
                if let Some(bytes) = fetch_thumbnail_bytes(&http, &photo.thumbnail_url) {
                    thumbs.push((photo.source_id.clone(), bytes));
                }
            }
            Ok((found, thumbs))
        };

        if sync_io {
            let res = run_fetch();
            self.finish_photo_load(generation, page, res);
            return;
        }
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            return;
        };
        std::thread::spawn(move || {
            let result = run_fetch();
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::PhotoLoad {
                    generation,
                    page,
                    result,
                },
            );
        });
    }

    fn finish_photo_load(&mut self, generation: u64, page: i64, res: PhotoLoadResult) {
        let mut st = self.u8.borrow_mut();
        if st.photo_generation != generation {
            return;
        }
        st.photo_search.loading = false;
        match res {
            Ok((found, thumbs)) => {
                let more = found.len() as f64 >= desktop_media::photo_search::PHOTOS_PER_PAGE;
                st.photo_page = page;
                if page <= 1 {
                    st.photo_search.photos = found;
                } else {
                    for p in found {
                        if !st
                            .photo_search
                            .photos
                            .iter()
                            .any(|e| e.source_id == p.source_id)
                        {
                            st.photo_search.photos.push(p);
                        }
                    }
                }
                st.photo_search.has_more = more;
                st.photo_search.failed = false;
                for (id, bytes) in thumbs {
                    if let Some(img) = decode_image_to_slint(&bytes) {
                        st.photo_thumbs.insert(id, img);
                    }
                }
            }
            Err(()) => {
                st.photo_search.failed = true;
                st.photo_search.has_more = false;
            }
        }
        drop(st);
        self.refresh_photo_picker();
    }

    pub fn photo_picker_select(&mut self, source_id: &str) {
        let (service, photo, sync_io) = {
            let st = self.u8.borrow();
            let Some(photo) = st
                .photo_search
                .photos
                .iter()
                .find(|p| p.source_id == source_id)
                .cloned()
            else {
                return;
            };
            (st.photo_search.service, photo, st.sync_io)
        };
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let fill_index = parse_picker_fill_index(self.panels_state().picker.as_deref());
        let Some(node_id) = self.single_selected_id() else {
            return;
        };
        self.close_photo_picker();

        let do_download = move || -> Result<Vec<u8>, ()> {
            let stock = configured_stock_photo_client(&creds);
            let mut client = http.client();
            let (bytes, _media_type) = stock
                .download_photo(&mut *client, service, &photo)
                .map_err(|_| ())?;
            Ok(bytes)
        };

        if sync_io {
            match do_download() {
                Ok(bytes) => {
                    if let Some(app_rc) = self.app() {
                        let applied = apply_image_fill_to_node(
                            &mut app_rc.borrow_mut(),
                            &node_id,
                            &bytes,
                            fill_index,
                            None,
                            "Change fills",
                        );
                        match applied {
                            Ok(()) => {
                                self.refresh_image_fill_picker();
                                self.after_panel_edit();
                            }
                            Err(msg) => self.toast(&msg, ToastTone::Error),
                        }
                    }
                }
                Err(()) => self.toast("Could not insert that photo.", ToastTone::Error),
            }
            return;
        }
        let node_id_str = node_id.spelled();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            return;
        };
        std::thread::spawn(move || {
            let result = do_download();
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::PhotoDownload {
                    node_id: node_id_str,
                    fill_index,
                    result,
                },
            );
        });
    }

    fn drain_media_events(&mut self) {
        let events: Vec<MediaWorkerEvent> = {
            let queue = Arc::clone(&self.u8.borrow().events);
            let Ok(mut guard) = queue.lock() else {
                return;
            };
            guard.drain(..).collect()
        };
        for event in events {
            match event {
                MediaWorkerEvent::KeyCheck { status, message } => {
                    let mut st = self.u8.borrow_mut();
                    st.editor_testing = false;
                    st.editor_test_status = status;
                    st.editor_test_message = message;
                    drop(st);
                    self.refresh_media_settings();
                }
                MediaWorkerEvent::BgEdit {
                    outcome,
                    node_id,
                    hash,
                    undo_label,
                    done_msg,
                } => {
                    let id = JsString::from(node_id.as_str());
                    self.finish_bg_edit_async(outcome, &id, &hash, undo_label, done_msg);
                }
                MediaWorkerEvent::GenerateFill {
                    outcome,
                    node_id,
                    fill_index,
                } => {
                    let id = JsString::from(node_id.as_str());
                    self.finish_generate_fill_async(outcome, &id, fill_index);
                }
                MediaWorkerEvent::GenerateLayer {
                    outcome,
                    layer_name,
                } => {
                    self.finish_generate_layer_async(outcome, &layer_name);
                }
                MediaWorkerEvent::GenerateSvg { outcome } => {
                    self.finish_generate_svg_async(outcome);
                }
                MediaWorkerEvent::Vectorize {
                    provider_name,
                    result,
                    node_id,
                    hash,
                } => {
                    let id = JsString::from(node_id.as_str());
                    self.finish_vectorize_async(provider_name, result, &id, &hash);
                }
                MediaWorkerEvent::PhotoLoad {
                    generation,
                    page,
                    result,
                } => {
                    self.finish_photo_load(generation, page, result);
                }
                MediaWorkerEvent::PhotoDownload {
                    node_id,
                    fill_index,
                    result,
                } => match result {
                    Ok(bytes) => {
                        let id = JsString::from(node_id.as_str());
                        if let Some(app_rc) = self.app() {
                            let applied = apply_image_fill_to_node(
                                &mut app_rc.borrow_mut(),
                                &id,
                                &bytes,
                                fill_index,
                                None,
                                "Change fills",
                            );
                            match applied {
                                Ok(()) => {
                                    self.refresh_image_fill_picker();
                                    self.after_panel_edit();
                                }
                                Err(msg) => self.toast(&msg, ToastTone::Error),
                            }
                        }
                    }
                    Err(()) => self.toast("Could not insert that photo.", ToastTone::Error),
                },
            }
        }
    }

    pub fn refresh_photo_picker(&self) {
        let Some(window) = self.window() else { return };
        let u8_g = window.global::<U8>();
        let st = self.u8.borrow();
        u8_g.set_photo_open(st.photo_open);
        if !st.photo_open {
            return;
        }
        let service = st.photo_search.service;
        let service_name = PHOTO_SERVICES
            .iter()
            .find(|s| s.id == service)
            .map_or("Unsplash", |s| s.name);
        u8_g.set_photo_anchor_x(st.photo_anchor_x);
        u8_g.set_photo_anchor_y(st.photo_anchor_y);
        u8_g.set_photo_service(service.as_str().into());
        u8_g.set_photo_service_label(service_name.into());
        u8_g.set_photo_has_key(st.photo_search.has_key());
        u8_g.set_photo_loading(st.photo_search.loading);
        u8_g.set_photo_failed(st.photo_search.failed);
        u8_g.set_photo_has_more(st.photo_search.has_more);
        u8_g.set_photo_query(st.photo_search.query.as_str().into());
        u8_g.set_photo_key_heading(format!("Connect {service_name}").into());
        u8_g.set_photo_key_description(
            format!("Add your {service_name} key in Settings to search free photos.").into(),
        );
        let empty = if st.photo_search.failed {
            format!("{service_name} could not be searched. Check your connection and key.")
        } else if st.photo_search.loading {
            "Searching…".to_owned()
        } else if !st.photo_search.query.trim().is_empty() {
            "No photos found".to_owned()
        } else {
            format!("Type to search free photos on {service_name}")
        };
        u8_g.set_photo_empty_label(empty.into());
        let rows: Vec<StockPhotoRowData> = st
            .photo_search
            .photos
            .iter()
            .map(|p| {
                let thumb = st.photo_thumbs.get(&p.source_id);
                StockPhotoRowData {
                    id: p.source_id.as_str().into(),
                    label: format!("Photo by {} on {service_name}", p.photographer).into(),
                    photographer: p.photographer.as_str().into(),
                    url: p.url.as_str().into(),
                    has_thumbnail: thumb.is_some(),
                    thumbnail: thumb.cloned().unwrap_or_default(),
                }
            })
            .collect();
        u8_g.set_photo_items(ModelRc::new(VecModel::from(rows)));
        u8_g.set_photo_footer_label(service_name.into());
    }

    // -- Canvas context menu (`AI image` + `Convert to vector`) -----------------------------

    pub(super) fn open_canvas_context_menu(&mut self, x: f64, y: f64) {
        let Some(app_rc) = self.app() else { return };
        let has_links = self.fill_link_menu();
        let (can_edit_bg, can_gen_fill, can_vec) = {
            let app = app_rc.borrow();
            let single = single_selected_id(&app);
            single.and_then(|id| app.document.graph().node(&id)).map_or(
                (false, false, false),
                |node| {
                    let has_img = vectorizable_image_fill(node).is_some();
                    let kind = node.type_.value().map(|t| t.as_str()).unwrap_or_default();
                    (
                        has_img,
                        can_hold_image_fill(kind),
                        has_img && !self.u8.borrow().running,
                    )
                },
            )
        };
        if !has_links && !can_edit_bg && !can_gen_fill && !can_vec {
            return;
        }
        let mut st = self.u8.borrow_mut();
        st.ctx_open = true;
        st.ctx_x = x as f32;
        st.ctx_y = (y + crate::TOP_BAR_HEIGHT) as f32;
        st.ctx_ai_submenu_open = false;
        drop(st);
        if let Some(window) = self.window() {
            let u8_g = window.global::<U8>();
            u8_g.set_ctx_open(true);
            u8_g.set_ctx_x(x as f32 + window.get_canvas_x());
            u8_g.set_ctx_y((y + crate::TOP_BAR_HEIGHT) as f32);
            u8_g.set_ctx_can_edit_bg(can_edit_bg);
            u8_g.set_ctx_can_generate_fill(can_gen_fill);
            u8_g.set_ctx_show_ai_image(can_edit_bg || can_gen_fill);
            u8_g.set_ctx_can_vectorize(can_vec);
            u8_g.set_ctx_ai_submenu_open(false);
            u8_g.set_ctx_running(self.u8.borrow().running);
        }
    }

    pub(super) fn close_canvas_context_menu(&mut self) {
        let mut st = self.u8.borrow_mut();
        st.ctx_open = false;
        st.ctx_ai_submenu_open = false;
        drop(st);
        if let Some(window) = self.window() {
            let u8_g = window.global::<U8>();
            u8_g.set_ctx_open(false);
            u8_g.set_ctx_ai_submenu_open(false);
        }
    }

    pub(super) fn run_canvas_context_action(&mut self, action: &str) {
        self.close_canvas_context_menu();
        let Some(node_id) = self.single_selected_id() else {
            return;
        };
        match action {
            "vectorize" => self.run_vectorize_node(&node_id),
            "remove-background" => self.run_remove_background(&node_id),
            "replace-background" => self.open_image_ai_prompt("replace-background", None),
            "generate-fill" => self.open_image_ai_prompt("generate-fill", None),
            _ => {}
        }
    }

    // -- Command palette (`desktop_media::palette::palette_items`) --------------------------

    pub(super) fn image_ai_palette_group(&self) -> Option<PaletteGroup> {
        let app_rc = self.app()?;
        let (selected_node_type, has_img) = {
            let app = app_rc.borrow();
            if app.editor.state.selected_ids.len() == 1 {
                let id = &app.editor.state.selected_ids[0];
                if let Some(node) = app.document.graph().node(id) {
                    (
                        node.type_.value().map(|t| t.as_str()),
                        vectorizable_image_fill(node).is_some(),
                    )
                } else {
                    (None, false)
                }
            } else {
                (None, false)
            }
        };
        let ctx = PaletteContext {
            document_tab: true,
            edits: true,
            single_selected: selected_node_type.is_some(),
            selected_node_type,
            selected_has_vectorizable_image: has_img,
        };
        let defs = palette_items(&ctx);
        if defs.is_empty() {
            return None;
        }
        let items = defs
            .into_iter()
            .map(|def| {
                let label = match def.label_key {
                    "generateImage" => "Generate image…",
                    "generateSVG" => "Generate SVG…",
                    "generateImageFill" => "Generate image fill…",
                    "removeBackground" => "Remove background",
                    "replaceBackground" => "Replace background…",
                    _ => def.id,
                };
                PaletteItem {
                    id: def.id.to_owned(),
                    label: label.to_owned(),
                    description: None,
                    keywords: def.keywords.iter().map(|s| (*s).to_owned()).collect(),
                    keys: Vec::new(),
                    icon: None,
                    disabled: self.u8.borrow().running,
                    children: Vec::new(),
                    search_only: false,
                }
            })
            .collect();
        Some(PaletteGroup {
            label: "AI image".to_owned(),
            items,
        })
    }

    pub(super) fn run_image_ai_palette_item(&mut self, id: &str) -> bool {
        match id {
            "image-ai:generate-image" => {
                self.open_image_ai_prompt("generate-image", None);
                true
            }
            "image-ai:generate-svg" => {
                self.open_image_ai_prompt("generate-svg", None);
                true
            }
            "image-ai:generate-fill" => {
                self.open_image_ai_prompt("generate-fill", None);
                true
            }
            "image-ai:remove-background" => {
                if let Some(node_id) = self.single_selected_id() {
                    self.run_remove_background(&node_id);
                }
                true
            }
            "image-ai:replace-background" => {
                self.open_image_ai_prompt("replace-background", None);
                true
            }
            _ => false,
        }
    }
}
