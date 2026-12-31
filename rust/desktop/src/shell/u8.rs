//! Shell wiring for milestone 4 slice U8: Image AI prompt dialog,
//! Stock photo picker, Image fill picker, Canvas context menu (`AI image` + `Convert to vector`),
//! and Command palette `AI image` group. All labels match `packages/vue/src/i18n/messages/*`
//! (ADR-061).

use crate::shell::language::{fill as fill_slots, native, tr};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};

use app_editor_extras::images::url::ImageUrlResult;
use desktop_media::credentials::CredentialStatus;
use desktop_media::image_ai::apply::{can_hold_image_fill, orientation_for};
use desktop_media::image_ai::failure::{FailureReason, image_failure_reason};
use desktop_media::image_ai::request::{
    ImageAiOutcome, background_service_name, image_service_name, request_background_removal,
    request_background_replacement, request_image_generation, request_svg_generation,
    svg_service_name,
};
use desktop_media::image_ai::types::{ImageAIOrientation, ImageGenerationRequest};
use desktop_media::palette::{PaletteContext, palette_items};
use desktop_media::photo_search::{PHOTO_SERVICES, PhotoSearchState};
use desktop_media::stock_photo::{StockPhotoResult, StockPhotoService};
use desktop_media::vectorize::providers::VECTORIZE_PROVIDER_DEFINITIONS;
use desktop_media::vectorize::request::{VectorSvgResult, request_vector_svg};
use pairdraw_mcp_host::HttpClientSource;
use scene_graph::types::{JsString, NodePatch, decode_node_patch, encode_node};
use serde_json::{Value, json};
use slint::{ComponentHandle as _, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};

use super::settings::{KeyChecked, SettingsPage};
use super::toasts::ToastAction;
use super::{PaletteGroup, PaletteItem, Shell, ToastTone, text_or};
use crate::media::{
    STOCK_PHOTO_SERVICE_KEY, SkiaImagePrepareEngine, SkiaVectorizePreparer,
    add_vectorized_svg_beside, configured_stock_photo_client, get_vectorize_key,
    load_image_ai_preferences, load_vectorize_preferences, node_vectorizable_image,
    stock_credential_status, truncate_vectorize_error, vectorizable_image_fill,
};
use crate::media_keys::{KeyOwner, check_key};
use crate::{App, MainWindow, StockPhotoRowData, U8};

type PhotoLoadResult = Result<(Vec<StockPhotoResult>, Vec<(String, Vec<u8>)>), ()>;

/// Completed background worker results pushed onto the UI thread without polling.
enum MediaWorkerEvent {
    /// Which stock photo services have a key.
    PhotoKeys(Vec<(StockPhotoService, bool)>),
    KeyChecked(KeyChecked),
    BgEdit {
        outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
        node_id: String,
        hash: String,
        replaced: bool,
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
    /// A stock photo or an address's image for the paint picker opened as `opening`.
    PhotoDownload {
        opening: u64,
        result: Result<Vec<u8>, ()>,
    },
    PaintImage {
        opening: u64,
        result: ImageUrlResult,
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

/// Sends an image request again for the document it was for.
type Retry = Rc<dyn Fn(&mut Shell, &Rc<RefCell<App>>)>;

/// The image request in flight: its document, and how to send it again (`ImageAIRun`).
struct MediaRun {
    app: Weak<RefCell<App>>,
    retry: Retry,
}

/// A change to the background of a layer's image, as it was when the request started.
#[derive(Clone)]
struct BackgroundEdit {
    node_id: JsString,
    hash: String,
    bytes: Vec<u8>,
    /// The background to paint; `None` takes it away.
    description: Option<String>,
}

/// `notificationMessages`. The texts that send the user to Settings name the page as the web app
/// does; here it is called Images.
fn notice(key: &str) -> String {
    let page = tr("settings", "imageServices", "Image services");
    // Italian and Russian have another name for the page in one of the texts.
    [page, "Servizi immagini", "Графические сервисы"]
        .iter()
        .fold(text_or("notifications", key, key), |text, name| {
            text.replace(name, native("pageImages"))
        })
}

fn service_notice(key: &str, service: &str) -> String {
    notice(key).replace("{service}", service)
}

/// `failureReasonText`.
fn failure_reason(reason: FailureReason) -> String {
    notice(match reason {
        FailureReason::RateLimit => "imageAIRateLimited",
        FailureReason::Network => "imageAINetworkFailed",
        FailureReason::Timeout => "imageAITimedOut",
        _ => "imageAIRequestFailed",
    })
}

const LAYER_NAME_MAX_LENGTH: usize = 40;
const GENERATED_IMAGE_NAME: &str = "Generated image";

/// Shell-owned UI state for slice U8.
pub struct U8UiState {
    /// When true, HTTP requests run synchronously on the calling thread (deterministic flows/tests).
    /// GUI mode uses background worker threads + `slint::invoke_from_event_loop`.
    pub sync_io: bool,
    /// Prevents overlapping image AI / vectorize requests.
    pub running: bool,
    run: Option<MediaRun>,

    // Image AI prompt dialog
    pub prompt_open: bool,
    /// The document the prompt was opened in, which gets what it asks for (`dialog.ts`'s `store`).
    prompt_app: Weak<RefCell<App>>,
    pub prompt_mode: String,
    pub prompt_node_id: Option<String>,
    pub prompt_fill_index: Option<usize>,
    pub prompt_text: String,
    pub prompt_orientation: ImageAIOrientation,
    pub prompt_transparent: bool,

    // Stock photo picker
    pub photo_open: bool,
    /// The store has not said yet which services have a key.
    photo_keys_asked: bool,
    pub photo_search: PhotoSearchState,
    pub photo_page: i64,
    pub photo_thumbs: HashMap<String, Image>,
    pub photo_generation: u64,
    pub photo_anchor_x: f32,
    pub photo_anchor_y: f32,
    events: MediaEventQueue,
}

impl Default for U8UiState {
    fn default() -> Self {
        Self {
            sync_io: false,
            running: false,
            run: None,
            prompt_open: false,
            prompt_app: Weak::new(),
            prompt_mode: "generate-image".to_owned(),
            prompt_node_id: None,
            prompt_fill_index: None,
            prompt_text: String::new(),
            prompt_orientation: ImageAIOrientation::Square,
            prompt_transparent: false,
            photo_open: false,
            photo_keys_asked: false,
            photo_search: PhotoSearchState::new(None),
            photo_page: 1,
            photo_thumbs: HashMap::new(),
            photo_generation: 0,
            photo_anchor_x: 292.0,
            photo_anchor_y: 120.0,
            events: Arc::new(Mutex::new(VecDeque::new())),
        }
    }
}

pub(super) fn decode_image_to_slint(bytes: &[u8]) -> Option<Image> {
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

/// The image entries of the context menu.
#[derive(Default)]
pub(super) struct ImageActions {
    pub vectorize: bool,
    pub edit_background: bool,
    pub generate_fill: bool,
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
                s.open_image_services();
            });
        });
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
        false
    }

    /// Enables synchronous HTTP mode for deterministic headless flows/tests.
    pub fn set_media_sync(&mut self, sync: bool) {
        self.u8.borrow_mut().sync_io = sync;
    }

    /// Replaces the HTTP source used by Settings key tests, Image AI UI, Photo picker, and MCP.
    pub fn set_media_http(&mut self, http: Arc<dyn HttpClientSource>) {
        self.media_http = http;
        self.icons.borrow_mut().reset_sources();
    }

    /// Tries a key with its service; `key_checked` gets the answer.
    pub(super) fn try_image_key(&mut self, attempt: u64, owner: KeyOwner, key: String) {
        let http = Arc::clone(&self.media_http);
        let try_key = move || {
            let check = check_key(&mut *http.client(), &owner, &key);
            KeyChecked {
                attempt,
                key,
                check,
            }
        };
        if self.u8.borrow().sync_io {
            self.key_checked(try_key());
            return;
        }
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window) = self.window().map(|window| window.as_weak()) else {
            return;
        };
        std::thread::spawn(move || {
            send_media_event(&queue, &window, MediaWorkerEvent::KeyChecked(try_key()));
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
        let prompt_app = self.app().map(|app| Rc::downgrade(&app));
        let prompt_app = prompt_app.unwrap_or_default();
        let mut st = self.u8.borrow_mut();
        st.prompt_open = true;
        st.prompt_app = prompt_app;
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
                tr("media", "replaceBackgroundTitle", "Replace background"),
                tr(
                    "media",
                    "replaceBackgroundPlaceholder",
                    "A sunny beach at golden hour",
                ),
                tr("panels", "imageReplace", "Replace"),
                image_service_name(&prefs),
            ),
            "generate-fill" => (
                tr("media", "generateImageFillTitle", "Generate image fill"),
                tr(
                    "media",
                    "generateImagePlaceholder",
                    "A ceramic coffee cup on a wooden table, soft daylight",
                ),
                tr("media", "generate", "Generate"),
                image_service_name(&prefs),
            ),
            "generate-svg" => (
                tr("media", "generateSVGTitle", "Generate SVG"),
                tr(
                    "media",
                    "generateSVGPlaceholder",
                    "A minimal rocket icon with rounded shapes",
                ),
                tr("media", "generate", "Generate"),
                svg_service_name(&vec_prefs).to_owned(),
            ),
            _ => (
                tr("media", "generateImageTitle", "Generate image"),
                tr(
                    "media",
                    "generateImagePlaceholder",
                    "A ceramic coffee cup on a wooden table, soft daylight",
                ),
                tr("media", "generate", "Generate"),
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
        u8_g.set_prompt_note(
            fill_slots(
                tr(
                    "media",
                    "imageAIPromptNote",
                    "Your prompt is sent to {service} with your own key.",
                ),
                &[("service", &service)],
            )
            .into(),
        );
        u8_g.set_prompt_text(st.prompt_text.as_str().into());
        u8_g.set_prompt_orientation(orient);
        u8_g.set_prompt_transparent(st.prompt_transparent);
        u8_g.set_prompt_can_submit(!st.prompt_text.trim().is_empty());
    }

    pub fn submit_image_ai_prompt(&mut self) {
        let (app, mode, prompt, node_id, fill_index, orientation, transparent) = {
            let st = self.u8.borrow();
            let text = st.prompt_text.trim().to_owned();
            if !st.prompt_open || text.is_empty() {
                return;
            }
            (
                st.prompt_app.upgrade(),
                st.prompt_mode.clone(),
                text,
                st.prompt_node_id.clone(),
                st.prompt_fill_index,
                st.prompt_orientation,
                st.prompt_transparent,
            )
        };
        self.close_image_ai_prompt();
        let Some(app) = app else { return };
        let node_id = node_id.map(|id| JsString::from(id.as_str()));
        let request = |transparent: bool| ImageGenerationRequest {
            prompt: prompt.clone(),
            orientation,
            transparent,
        };
        match mode.as_str() {
            "replace-background" => {
                if let Some(id) = node_id {
                    self.run_background_edit(&app, &id, Some(prompt));
                }
            }
            "generate-fill" => {
                if let Some(id) = node_id {
                    self.start_generate_fill(&app, &id, &request(false), fill_index);
                }
            }
            "generate-svg" => self.start_generate_svg(&app, &prompt),
            _ => self.start_generate_layer(&app, &request(transparent)),
        }
    }

    // -- Image AI & Vectorize actions -------------------------------------------------------

    fn begin_media_run(&mut self, progress: &str, run: MediaRun) -> bool {
        if self.u8.borrow().running {
            self.toast(&notice("imageAIBusy"), ToastTone::Default);
            return false;
        }
        {
            let mut state = self.u8.borrow_mut();
            state.running = true;
            state.run = Some(run);
        }
        self.toast(&notice(progress), ToastTone::Default);
        self.refresh_fill_ai();
        true
    }

    fn end_media_run(&mut self) -> Option<MediaRun> {
        let run = {
            let mut state = self.u8.borrow_mut();
            state.running = false;
            state.run.take()
        };
        self.refresh_fill_ai();
        run
    }

    fn open_image_services(&mut self) {
        self.open_settings_at(SettingsPage::Images);
    }

    fn handle_media_error(
        &mut self,
        service: &str,
        err: &desktop_media::MediaError,
        run: Option<MediaRun>,
    ) {
        match image_failure_reason(err) {
            FailureReason::Authentication | FailureReason::Forbidden => {
                self.toast(
                    &service_notice("imageAICredentialRejected", service),
                    ToastTone::Error,
                );
                self.open_image_services();
            }
            FailureReason::InsufficientCredit => {
                self.toast(&notice("imageAIInsufficientCredit"), ToastTone::Error);
                self.open_image_services();
            }
            reason => {
                let message = service_notice("imageAIFailedReason", service)
                    .replace("{reason}", &failure_reason(reason));
                let Some(run) = run else {
                    self.toast(&message, ToastTone::Error);
                    return;
                };
                let retry = ToastAction {
                    label: notice("imageAIRetry"),
                    run: Rc::new(move |shell| {
                        let running = shell.u8.borrow().running;
                        if let Some(app) = run.app.upgrade().filter(|_| !running) {
                            (run.retry)(shell, &app);
                        }
                    }),
                };
                self.toast_with_action(&message, ToastTone::Error, retry);
            }
        }
    }

    fn handle_missing_setup(&mut self, service: &str, missing_base_url: bool) {
        let key = if missing_base_url {
            "imageAIBaseURLRequired"
        } else {
            "imageAICredentialRequired"
        };
        self.toast(&service_notice(key, service), ToastTone::Error);
        self.open_image_services();
    }

    pub fn run_remove_background(&mut self, node_id: &JsString) {
        let Some(app) = self.app() else { return };
        self.run_background_edit(&app, node_id, None);
    }

    pub fn run_replace_background(&mut self, node_id: &JsString, description: &str) {
        let Some(app) = self.app() else { return };
        self.run_background_edit(&app, node_id, Some(description.to_owned()));
    }

    fn run_background_edit(
        &mut self,
        app: &Rc<RefCell<App>>,
        node_id: &JsString,
        description: Option<String>,
    ) {
        let source = node_vectorizable_image(app.borrow().document.graph(), node_id);
        let Some((hash, bytes)) = source else {
            self.toast(&notice("vectorizeImageMissing"), ToastTone::Error);
            return;
        };
        let edit = BackgroundEdit {
            node_id: node_id.clone(),
            hash,
            bytes,
            description,
        };
        self.start_background_edit(app, &edit);
    }

    fn start_background_edit(&mut self, app: &Rc<RefCell<App>>, edit: &BackgroundEdit) {
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        let again = edit.clone();
        let run = MediaRun {
            app: Rc::downgrade(app),
            retry: Rc::new(move |shell, app| shell.start_background_edit(app, &again)),
        };
        let replaced = edit.description.is_some();
        let progress = if replaced {
            "imageAIReplacingBackground"
        } else {
            "imageAIRemovingBackground"
        };
        if !self.begin_media_run(progress, run) {
            return;
        }
        let (bytes, description) = (edit.bytes.clone(), edit.description.clone());
        let request = move || {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let mut engine = SkiaImagePrepareEngine;
            match &description {
                Some(description) => request_background_replacement(
                    &mut *client,
                    &prefs,
                    &backend,
                    &mut engine,
                    &bytes,
                    description,
                    &mut || {},
                ),
                None => request_background_removal(
                    &mut *client,
                    &prefs,
                    &backend,
                    &mut engine,
                    &bytes,
                    &mut || {},
                ),
            }
        };
        if sync_io {
            self.finish_bg_edit_async(request(), &edit.node_id, &edit.hash, replaced);
            return;
        }
        let node_id = edit.node_id.spelled();
        let hash = edit.hash.clone();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.end_media_run();
            return;
        };
        std::thread::spawn(move || {
            let outcome = request();
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::BgEdit {
                    outcome,
                    node_id,
                    hash,
                    replaced,
                },
            );
        });
    }

    fn finish_bg_edit_async(
        &mut self,
        outcome: Result<ImageAiOutcome<Vec<u8>>, desktop_media::MediaError>,
        node_id: &JsString,
        hash: &str,
        replaced: bool,
    ) {
        let run = self.end_media_run();
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let (fallback_service, undo_label, done) = if replaced {
            (
                image_service_name(&prefs),
                "Replace background",
                "imageAIBackgroundReplaced",
            )
        } else {
            (
                background_service_name(&prefs),
                "Remove background",
                "imageAIBackgroundRemoved",
            )
        };
        match outcome {
            Ok(ImageAiOutcome::Ok { value, .. }) => {
                let Some(app) = run.and_then(|run| run.app.upgrade()) else {
                    return;
                };
                let applied = apply_image_fill_to_node(
                    &mut app.borrow_mut(),
                    node_id,
                    &value,
                    None,
                    Some(hash),
                    undo_label,
                );
                self.report_media_result(applied, done, "imageAITargetChanged");
            }
            Ok(ImageAiOutcome::MissingKey { service }) => {
                self.handle_missing_setup(&service, false)
            }
            Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                self.handle_missing_setup(&service, true);
            }
            Err(err) => self.handle_media_error(&fallback_service, &err, run),
        }
    }

    /// Says that a result is in the document, or why it is not.
    fn report_media_result(&mut self, applied: Result<(), String>, done: &str, not_applied: &str) {
        if applied.is_ok() {
            self.toast(&notice(done), ToastTone::Default);
            self.after_panel_edit();
        } else {
            self.toast(&notice(not_applied), ToastTone::Error);
        }
    }

    pub fn run_generate_image_fill(
        &mut self,
        node_id: &JsString,
        prompt: &str,
        orientation: ImageAIOrientation,
        fill_index: Option<usize>,
    ) {
        let Some(app) = self.app() else { return };
        let request = ImageGenerationRequest {
            prompt: prompt.to_owned(),
            orientation,
            transparent: false,
        };
        self.start_generate_fill(&app, node_id, &request, fill_index);
    }

    fn start_generate_fill(
        &mut self,
        app: &Rc<RefCell<App>>,
        node_id: &JsString,
        req: &ImageGenerationRequest,
        fill_index: Option<usize>,
    ) {
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        let (id, again) = (node_id.clone(), req.clone());
        let run = MediaRun {
            app: Rc::downgrade(app),
            retry: Rc::new(move |shell, app| {
                shell.start_generate_fill(app, &id, &again, fill_index);
            }),
        };
        if !self.begin_media_run("imageAIGeneratingImage", run) {
            return;
        }
        if sync_io {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let res = request_image_generation(&mut *client, &prefs, &backend, req, &mut || {});
            self.finish_generate_fill_async(res, node_id, fill_index);
            return;
        }
        let req = req.clone();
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
        let run = self.end_media_run();
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let svc = image_service_name(&prefs);
        match outcome {
            Ok(ImageAiOutcome::Ok { value, .. }) => {
                let Some(app) = run.and_then(|run| run.app.upgrade()) else {
                    return;
                };
                let applied = apply_image_fill_to_node(
                    &mut app.borrow_mut(),
                    node_id,
                    &value,
                    fill_index,
                    None,
                    "Generate image fill",
                );
                self.report_media_result(applied, "imageAIImageGenerated", "imageAITargetChanged");
            }
            Ok(ImageAiOutcome::MissingKey { service }) => {
                self.handle_missing_setup(&service, false)
            }
            Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                self.handle_missing_setup(&service, true);
            }
            Err(err) => self.handle_media_error(&svc, &err, run),
        }
    }

    pub fn run_generate_image_layer(
        &mut self,
        prompt: &str,
        orientation: ImageAIOrientation,
        transparent: bool,
    ) {
        let Some(app) = self.app() else { return };
        let request = ImageGenerationRequest {
            prompt: prompt.to_owned(),
            orientation,
            transparent,
        };
        self.start_generate_layer(&app, &request);
    }

    fn start_generate_layer(&mut self, app: &Rc<RefCell<App>>, req: &ImageGenerationRequest) {
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        let layer_name = layer_name_from_prompt(&req.prompt, GENERATED_IMAGE_NAME);
        let again = req.clone();
        let run = MediaRun {
            app: Rc::downgrade(app),
            retry: Rc::new(move |shell, app| shell.start_generate_layer(app, &again)),
        };
        if !self.begin_media_run("imageAIGeneratingImage", run) {
            return;
        }
        if sync_io {
            let mut client = http.client();
            let backend = crate::media::SharedCredentialBackend(creds);
            let res = request_image_generation(&mut *client, &prefs, &backend, req, &mut || {});
            self.finish_generate_layer_async(res, &layer_name);
            return;
        }
        let req = req.clone();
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
        let run = self.end_media_run();
        let prefs = load_image_ai_preferences(&self.workspace.borrow().storage);
        let svc = image_service_name(&prefs);
        match outcome {
            Ok(ImageAiOutcome::Ok { value, .. }) => {
                let Some(app_rc) = run.and_then(|run| run.app.upgrade()) else {
                    return;
                };
                // `placeGeneratedImage` (`image-ai/apply.ts`): a slash would cut the name short.
                let name = format!("{}.png", layer_name.replace(['/', '\\'], "-"));
                let applied = self.place_file_in(&app_rc, &name, "image/png", &value);
                self.report_media_result(applied, "imageAIImageGenerated", "imageAIPlaceFailed");
            }
            Ok(ImageAiOutcome::MissingKey { service }) => {
                self.handle_missing_setup(&service, false)
            }
            Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                self.handle_missing_setup(&service, true);
            }
            Err(err) => self.handle_media_error(&svc, &err, run),
        }
    }

    pub fn run_generate_svg(&mut self, prompt: &str) {
        let Some(app) = self.app() else { return };
        self.start_generate_svg(&app, prompt);
    }

    fn start_generate_svg(&mut self, app: &Rc<RefCell<App>>, prompt: &str) {
        let vec_prefs = load_vectorize_preferences(&self.workspace.borrow().storage);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        let again = prompt.to_owned();
        let run = MediaRun {
            app: Rc::downgrade(app),
            retry: Rc::new(move |shell, app| shell.start_generate_svg(app, &again)),
        };
        if !self.begin_media_run("imageAIGeneratingSVG", run) {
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
        let run = self.end_media_run();
        let vec_prefs = load_vectorize_preferences(&self.workspace.borrow().storage);
        let svc = svg_service_name(&vec_prefs);
        match outcome {
            Ok(ImageAiOutcome::Ok { value, .. }) => {
                let Some(app) = run.and_then(|run| run.app.upgrade()) else {
                    return;
                };
                let name = "Generated SVG.svg";
                match self.place_file_in(&app, name, "image/svg+xml", value.as_bytes()) {
                    Ok(()) => self.toast(&notice("imageAISVGGenerated"), ToastTone::Default),
                    Err(_) => self.toast(&notice("imageAIPlaceFailed"), ToastTone::Error),
                }
            }
            Ok(ImageAiOutcome::MissingKey { service }) => {
                self.handle_missing_setup(&service, false)
            }
            Ok(ImageAiOutcome::MissingBaseUrl { service }) => {
                self.handle_missing_setup(&service, true);
            }
            Err(err) => self.handle_media_error(svc, &err, run),
        }
    }

    pub fn run_vectorize_node(&mut self, node_id: &JsString) {
        let Some(app) = self.app() else { return };
        self.start_vectorize(&app, node_id);
    }

    fn start_vectorize(&mut self, app_rc: &Rc<RefCell<App>>, node_id: &JsString) {
        let source = {
            let app = app_rc.borrow();
            node_vectorizable_image(app.document.graph(), node_id)
        };
        let Some((hash, bytes)) = source else {
            self.toast(&notice("vectorizeImageMissing"), ToastTone::Error);
            return;
        };
        let vec_prefs = load_vectorize_preferences(&self.workspace.borrow().storage);
        let provider = vec_prefs.provider_id();
        let provider_name = VECTORIZE_PROVIDER_DEFINITIONS
            .iter()
            .find(|d| d.id == provider)
            .map_or("Recraft", |d| d.name);
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let http = Arc::clone(&self.media_http);
        let sync_io = self.u8.borrow().sync_io;
        let again = node_id.clone();
        let run = MediaRun {
            app: Rc::downgrade(app_rc),
            retry: Rc::new(move |shell, app| shell.start_vectorize(app, &again)),
        };
        if !self.begin_media_run("vectorizingImage", run) {
            return;
        }
        let request = move || {
            // The store of the system may be locked, or ask the person first.
            let api_key = get_vectorize_key(&creds, provider);
            let mut client = http.client();
            let mut prep = SkiaVectorizePreparer;
            request_vector_svg(
                &mut *client,
                provider,
                api_key,
                &bytes,
                &mut prep,
                &mut || {},
            )
        };
        if sync_io {
            self.finish_vectorize_async(provider_name, request(), node_id, &hash);
            return;
        }
        let node_id_str = node_id.spelled();
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.end_media_run();
            return;
        };
        std::thread::spawn(move || {
            let result = request();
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
        let run = self.end_media_run();
        match result {
            Ok(VectorSvgResult::MissingKey) => {
                self.toast(
                    &notice("vectorizeCredentialRequired").replace("{provider}", provider_name),
                    ToastTone::Error,
                );
                self.open_image_services();
            }
            Ok(VectorSvgResult::Svg { svg }) => {
                let Some(app_rc) = run.and_then(|run| run.app.upgrade()) else {
                    return;
                };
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
                        self.toast(&notice("imageConvertedToVectors"), ToastTone::Default);
                        self.after_panel_edit();
                    }
                    Err(msg) => self.vectorize_failed(provider_name, &msg),
                }
            }
            Err(err) => {
                if err.name() == "VectorizeAuthError" {
                    self.toast(
                        &notice("vectorizeCredentialFailed").replace("{error}", err.message()),
                        ToastTone::Error,
                    );
                    self.open_image_services();
                } else {
                    self.vectorize_failed(provider_name, err.message());
                }
            }
        }
    }

    fn vectorize_failed(&mut self, provider: &str, error: &str) {
        let message = notice("vectorizeFailed")
            .replace("{provider}", provider)
            .replace("{error}", &truncate_vectorize_error(error));
        self.toast(&message, ToastTone::Error);
    }

    // -- Image fill picker ------------------------------------------------------------------

    /// What image AI the open picker offers (`ImageFillPickerAIActions.vue`).
    pub(super) fn refresh_fill_ai(&self) {
        let Some(window) = self.window() else { return };
        let fill_index = parse_picker_fill_index(self.panels_state().picker.as_deref());
        let (generates, edits) = self
            .app()
            .and_then(|app_rc| {
                let app = app_rc.try_borrow().ok()?;
                let node_id = single_selected_id(&app)?;
                let node = app.document.graph().node(&node_id)?;
                let kind = node.type_.value().map(|t| t.as_str()).unwrap_or_default();
                let fill = node.fills.value()?.get(fill_index?)?;
                let hash = fill.image_hash.value().map(JsString::spelled);
                let edits =
                    hash.is_some_and(|h| !h.is_empty() && vectorizable_image_fill(node) == Some(h));
                Some((can_hold_image_fill(kind), edits))
            })
            .unwrap_or_default();
        let u8_g = window.global::<U8>();
        u8_g.set_fill_running(self.u8.borrow().running);
        u8_g.set_fill_can_generate(generates);
        u8_g.set_fill_can_edit_bg(edits);
    }

    /// Reads an image off the main thread for the paint picker opened as `opening`.
    pub(super) fn fetch_paint_image(
        &mut self,
        opening: u64,
        read: impl FnOnce() -> ImageUrlResult + Send + 'static,
    ) {
        if self.u8.borrow().sync_io {
            self.image_url_arrived(opening, read());
            return;
        }
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            return;
        };
        std::thread::spawn(move || {
            let result = read();
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::PaintImage { opening, result },
            );
        });
    }

    // -- Stock photo picker (`PhotoPicker.vue`) ---------------------------------------------

    pub fn open_photo_picker(&mut self, x: f32, y: f32) {
        let stored_service = self.workspace.borrow().storage.get(STOCK_PHOTO_SERVICE_KEY);
        let asked = {
            let mut st = self.u8.borrow_mut();
            st.photo_open = true;
            st.photo_anchor_x = x;
            st.photo_anchor_y = y;
            if st.photo_search.photos.is_empty() && st.photo_search.query.is_empty() {
                st.photo_search = PhotoSearchState::new(stored_service.as_deref());
                st.photo_page = 1;
            }
            std::mem::replace(&mut st.photo_keys_asked, true)
        };
        self.refresh_photo_picker();
        if !asked {
            self.ask_photo_keys();
        }
    }

    /// The keys may have changed since the picker last opened. The store of the system may be locked, or ask the person
    /// first, so it is not read here.
    fn ask_photo_keys(&mut self) {
        let creds = Arc::clone(&self.workspace.borrow().credential_store);
        let read = move || {
            [StockPhotoService::Pexels, StockPhotoService::Unsplash]
                .map(|service| {
                    let status = stock_credential_status(&creds, service);
                    (service, status == CredentialStatus::Configured)
                })
                .to_vec()
        };
        if self.u8.borrow().sync_io {
            self.photo_keys_known(&read());
            return;
        }
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            self.u8.borrow_mut().photo_keys_asked = false;
            return;
        };
        std::thread::spawn(move || {
            send_media_event(&queue, &window_weak, MediaWorkerEvent::PhotoKeys(read()));
        });
    }

    fn photo_keys_known(&mut self, keys: &[(StockPhotoService, bool)]) {
        let should_load = {
            let mut st = self.u8.borrow_mut();
            st.photo_keys_asked = false;
            for (service, configured) in keys {
                st.photo_search
                    .set_service_configured(*service, *configured);
            }
            if !st.photo_search.has_key()
                && let Some(configured) = PHOTO_SERVICES
                    .iter()
                    .find(|item| st.photo_search.service_configured(item.id))
            {
                st.photo_search.set_service(configured.id);
            }
            st.photo_open && st.photo_search.has_key() && st.photo_search.photos.is_empty()
        };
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
        let Some(opening) = self.paint_opening() else {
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
            self.photo_arrived(opening, do_download());
            return;
        }
        let queue = Arc::clone(&self.u8.borrow().events);
        let Some(window_weak) = self.window().map(|w| w.as_weak()) else {
            return;
        };
        std::thread::spawn(move || {
            let result = do_download();
            send_media_event(
                &queue,
                &window_weak,
                MediaWorkerEvent::PhotoDownload { opening, result },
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
                MediaWorkerEvent::PhotoKeys(keys) => self.photo_keys_known(&keys),
                MediaWorkerEvent::KeyChecked(checked) => self.key_checked(checked),
                MediaWorkerEvent::BgEdit {
                    outcome,
                    node_id,
                    hash,
                    replaced,
                } => {
                    let id = JsString::from(node_id.as_str());
                    self.finish_bg_edit_async(outcome, &id, &hash, replaced);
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
                MediaWorkerEvent::PhotoDownload { opening, result } => {
                    self.photo_arrived(opening, result);
                }
                MediaWorkerEvent::PaintImage { opening, result } => {
                    self.image_url_arrived(opening, result);
                }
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
        u8_g.set_photo_has_key(st.photo_search.has_key() || st.photo_keys_asked);
        u8_g.set_photo_loading(st.photo_search.loading || st.photo_keys_asked);
        u8_g.set_photo_failed(st.photo_search.failed);
        u8_g.set_photo_has_more(st.photo_search.has_more);
        u8_g.set_photo_query(st.photo_search.query.as_str().into());
        u8_g.set_photo_key_heading(
            fill_slots(
                tr("panels", "photoKeyHeading", "Connect {service}"),
                &[("service", service_name)],
            )
            .into(),
        );
        u8_g.set_photo_key_description(
            fill_slots(
                tr(
                    "panels",
                    "photoKeyDescription",
                    "Add your {service} key in Settings to search free photos.",
                ),
                &[("service", service_name)],
            )
            .into(),
        );
        let empty = if st.photo_search.failed {
            fill_slots(
                tr(
                    "panels",
                    "photoSearchFailed",
                    "{service} could not be searched. Check your connection and key.",
                ),
                &[("service", service_name)],
            )
        } else if st.photo_search.loading || st.photo_keys_asked {
            tr("panels", "searchingIcons", "Searching…").to_owned()
        } else if !st.photo_search.query.trim().is_empty() {
            tr("panels", "noPhotosFound", "No photos found").to_owned()
        } else {
            fill_slots(
                tr(
                    "panels",
                    "photoSearchHint",
                    "Type to search free photos on {service}",
                ),
                &[("service", service_name)],
            )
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
                    label: fill_slots(
                        tr(
                            "panels",
                            "photoCredit",
                            "Photo by {photographer} on {service}",
                        ),
                        &[("photographer", &p.photographer), ("service", service_name)],
                    )
                    .into(),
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

    // -- Context menu -----------------------------------------------------------------------

    /// What the context menu offers for the one selected layer (`canVectorizeImageNode`,
    /// `canEditImageBackground`, `canGenerateImageFill`).
    pub(super) fn image_actions(&self, app: &crate::App) -> ImageActions {
        let Some(node) = single_selected_id(app).and_then(|id| app.document.graph().node(&id))
        else {
            return ImageActions::default();
        };
        let has_image = vectorizable_image_fill(node).is_some();
        ImageActions {
            vectorize: has_image && !self.u8.borrow().running,
            edit_background: has_image,
            generate_fill: can_hold_image_fill(node.type_.value().map_or("", |t| t.as_str())),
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
                    "generateImage" => tr("media", "generateImage", "Generate image…"),
                    "generateSVG" => tr("media", "generateSVG", "Generate SVG…"),
                    "generateImageFill" => tr("media", "generateImageFill", "Generate image fill…"),
                    "removeBackground" => tr("media", "removeBackground", "Remove background"),
                    "replaceBackground" => tr("media", "replaceBackground", "Replace background…"),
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
            label: tr("media", "aiImage", "AI image").to_owned(),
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
