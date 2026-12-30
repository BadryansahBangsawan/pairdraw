//! The picker's image panel (`ImageFillPicker.vue`, `ImageAdjustments.vue`): where the image comes
//! from, how it fills the layer and its adjustments.

use crate::shell::language::{fill as fill_slots, native, tr};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use app_editor_extras::images::url::{
    FetchFailed, FetchedResponse, ImageFetcher, ImageUrlFailure, ImageUrlResult,
    MAX_IMAGE_FETCH_BYTES, download_image_url,
};
use base64::Engine as _;
use desktop_media::http::HttpRequest;
use pairdraw_mcp_host::HttpClientSource;
use scene_graph::types::{Field, Fill, FillType, ImageFilters, ImageScaleMode, JsString, Matrix};
use slint::ComponentHandle as _;

use super::{Category, Edit, Target, number_text, slider_value, snapped, sync_rows};
use crate::shell::dialogs::Ask;
use crate::shell::{Shell, ToastTone};
use crate::{Paint, PaintAdjustRow, Panels};

/// The crop window that is the whole image.
const WHOLE_IMAGE: Matrix = Matrix {
    m00: 1.0,
    m01: 0.0,
    m02: 0.0,
    m10: 0.0,
    m11: 1.0,
    m12: 0.0,
};
/// A drag that ends this close to the middle lands on 0; keys still step past it.
const SNAP: f64 = 0.05;
const URL_TIMEOUT_MS: u64 = 30_000;

/// `ImageFillMode`: an image's scale modes and Stretch, a crop of the whole image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ImageMode {
    Fill,
    Fit,
    Stretch,
    Crop,
    Tile,
}

fn mode_names() -> [(ImageMode, &'static str); 5] {
    [
        (ImageMode::Fill, tr("panels", "imageModeFill", "Fill")),
        (ImageMode::Fit, tr("panels", "imageModeFit", "Fit")),
        (
            ImageMode::Stretch,
            tr("panels", "imageModeStretch", "Stretch"),
        ),
        (ImageMode::Crop, tr("panels", "imageModeCrop", "Crop")),
        (ImageMode::Tile, tr("panels", "imageModeTile", "Tile")),
    ]
}

/// The adjustments with the step of each: contrast moves the stored value, 0.3 of Figma's.
fn adjustments() -> [(&'static str, &'static str, f64); 7] {
    [
        ("exposure", tr("panels", "imageExposure", "Exposure"), 0.01),
        (
            "contrast",
            tr("panels", "imageContrast", "Contrast"),
            0.01 / 0.3,
        ),
        (
            "saturation",
            tr("panels", "imageSaturation", "Saturation"),
            0.01,
        ),
        (
            "temperature",
            tr("panels", "imageTemperature", "Temperature"),
            0.01,
        ),
        ("tint", tr("panels", "imageTint", "Tint"), 0.01),
        (
            "highlights",
            tr("panels", "imageHighlights", "Highlights"),
            0.01,
        ),
        ("shadows", tr("panels", "imageShadows", "Shadows"), 0.01),
    ]
}

/// The Image tab's place in the picker.
const IMAGE_TAB: i32 = 3;

fn extension(file: &Path) -> String {
    file.extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// The well takes PNG, JPEG and WebP (`IMAGE_TYPES`), told by name as a browser tells them.
fn fills_well(file: &Path) -> bool {
    matches!(
        extension(file).as_str(),
        "png" | "jpg" | "jpeg" | "jfif" | "webp"
    )
}

/// Whether a dragged file is an image of any kind, which is all a drag shows before the drop.
fn is_image(file: &Path) -> bool {
    fills_well(file)
        || matches!(
            extension(file).as_str(),
            "gif" | "svg" | "bmp" | "tif" | "tiff" | "avif" | "heic" | "heif" | "ico"
        )
}

/// An image and its size in pixels.
type Decoded = (slint::Image, f64, f64);

#[derive(Default)]
pub(super) struct ImageState {
    /// The mode chosen in this picker, which tells Crop from Stretch for a whole image.
    picked: Option<ImageMode>,
    pending: bool,
    error: String,
    preview: Option<(JsString, Option<Decoded>)>,
}

/// `imageFillMode(fill, picked)`.
fn mode_of(fill: &Fill, picked: Option<ImageMode>) -> ImageMode {
    match fill.image_scale_mode.value() {
        Some(ImageScaleMode::Fit) => ImageMode::Fit,
        Some(ImageScaleMode::Tile) => ImageMode::Tile,
        Some(ImageScaleMode::Crop) => {
            let whole = fill.image_transform.value() == Some(&WHOLE_IMAGE);
            if whole && picked != Some(ImageMode::Crop) {
                ImageMode::Stretch
            } else {
                ImageMode::Crop
            }
        }
        _ => ImageMode::Fill,
    }
}

/// `withImageFillMode(fill, mode, cropStart)`.
fn set_mode(fill: &mut Fill, mode: ImageMode, crop_start: Option<Matrix>) {
    fill.image_scale_mode = Field::Value(match mode {
        ImageMode::Fill => ImageScaleMode::Fill,
        ImageMode::Fit => ImageScaleMode::Fit,
        ImageMode::Tile => ImageScaleMode::Tile,
        ImageMode::Stretch | ImageMode::Crop => ImageScaleMode::Crop,
    });
    fill.key_order.saw("imageScaleMode");
    match mode {
        ImageMode::Stretch => fill.image_transform = Field::Value(WHOLE_IMAGE),
        ImageMode::Crop => {
            fill.image_transform = crop_start.map_or(Field::Undefined, Field::Value);
        }
        _ => return,
    }
    fill.key_order.saw("imageTransform");
}

/// `coverImageTransform(width, height, imageWidth, imageHeight)`.
fn cover(width: f64, height: f64, image_width: f64, image_height: f64) -> Matrix {
    let scale = (width / image_width).max(height / image_height);
    let (m00, m11) = (width / scale / image_width, height / scale / image_height);
    Matrix {
        m00,
        m01: 0.0,
        m02: (1.0 - m00) / 2.0,
        m10: 0.0,
        m11,
        m12: (1.0 - m11) / 2.0,
    }
}

fn filter(filters: Option<&ImageFilters>, key: &str) -> f64 {
    let field = filters.map(|f| match key {
        "exposure" => &f.exposure,
        "contrast" => &f.contrast,
        "saturation" => &f.saturation,
        "temperature" => &f.temperature,
        "tint" => &f.tint,
        "highlights" => &f.highlights,
        _ => &f.shadows,
    });
    field.and_then(Field::value).copied().unwrap_or(0.0)
}

fn set_filter(fill: &mut Fill, key: &str, value: f64) {
    let mut filters = fill.filters.value().cloned().unwrap_or_default();
    let field = match key {
        "exposure" => &mut filters.exposure,
        "contrast" => &mut filters.contrast,
        "saturation" => &mut filters.saturation,
        "temperature" => &mut filters.temperature,
        "tint" => &mut filters.tint,
        "highlights" => &mut filters.highlights,
        _ => &mut filters.shadows,
    };
    *field = Field::Value(value);
    fill.filters = Field::Value(filters);
    fill.key_order.saw("filters");
}

/// What the picker says about an address that gave no image.
fn failure_text(reason: ImageUrlFailure, status: Option<i64>) -> String {
    match reason {
        ImageUrlFailure::InvalidUrl => {
            tr("panels", "imageURLInvalid", "Enter a full address that starts with http:// or https://, or a data URL.").to_owned()
        }
        ImageUrlFailure::Status => fill_slots(
            tr(
                "panels",
                "imageURLStatus",
                "The server answered {status}, so no image was loaded.",
            ),
            &[("status", &status.unwrap_or(0).to_string())],
        ),
        ImageUrlFailure::TooLarge => tr("panels", "imageURLTooLarge", "That image is larger than 64 MB.").to_owned(),
        ImageUrlFailure::Unsupported => {
            tr("panels", "imageURLUnsupported", "That address serves no PNG, JPEG, GIF, or WebP image.").to_owned()
        }
        ImageUrlFailure::Unreachable => tr("panels", "imageURLUnreachable", "The image could not be loaded. Check the address and your connection; in a browser, the server must also allow it.").to_owned(),
    }
}

/// An HTTP(S) address read through the app's HTTP source.
struct WebImages(Arc<dyn HttpClientSource>);

impl ImageFetcher for WebImages {
    fn fetch(&mut self, url: &str) -> Result<FetchedResponse, FetchFailed> {
        // One byte past the most an image may have, so a larger one is told apart from a full one.
        let most = MAX_IMAGE_FETCH_BYTES + 1;
        let request =
            HttpRequest::new("GET", url.to_owned()).limits(URL_TIMEOUT_MS, most, 16 * 1024);
        let mut response = self.0.client().fetch(&request).map_err(|_| FetchFailed)?;
        let status = i64::from(response.status);
        if !(200..300).contains(&status) {
            return Ok(FetchedResponse {
                status,
                ..FetchedResponse::default()
            });
        }
        match response.body.read_bounded(most) {
            Ok(bytes) => Ok(FetchedResponse {
                ok: true,
                status,
                content_length: bytes.len() as f64,
                bytes,
            }),
            Err(desktop_media::http::BodyError::TooLarge) => Ok(FetchedResponse {
                ok: true,
                status,
                content_length: f64::INFINITY,
                bytes: Vec::new(),
            }),
            Err(_) => Err(FetchFailed),
        }
    }
}

/// A `data:` address read as the browser's `fetch` reads one.
struct DataImages;

impl ImageFetcher for DataImages {
    fn fetch(&mut self, url: &str) -> Result<FetchedResponse, FetchFailed> {
        let (head, data) = url
            .strip_prefix("data:")
            .and_then(|rest| rest.split_once(','))
            .ok_or(FetchFailed)?;
        let data = data.split('#').next().unwrap_or(data);
        let mut bytes = unescaped(data.as_bytes());
        if head.trim_end().to_ascii_lowercase().ends_with(";base64") {
            bytes.retain(|b| !b.is_ascii_whitespace());
            while bytes.last() == Some(&b'=') {
                bytes.pop();
            }
            bytes = base64::engine::general_purpose::STANDARD_NO_PAD
                .decode(&bytes)
                .map_err(|_| FetchFailed)?;
        }
        Ok(FetchedResponse {
            ok: true,
            status: 200,
            content_length: 0.0,
            bytes,
        })
    }
}

/// Percent-decoded bytes; a `%` with no code after it stays.
fn unescaped(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        let code = (byte == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(code.unwrap_or(byte));
        at += if code.is_some() { 3 } else { 1 };
    }
    out
}

impl Shell {
    pub(super) fn show_image(&self, ui: &Paint<'_>, fill: &Fill) {
        let hash = fill
            .image_hash
            .value()
            .filter(|hash| !hash.0.is_empty())
            .cloned();
        self.load_preview(hash.as_ref());
        let state = self.paint.borrow();
        let preview = state
            .image
            .preview
            .as_ref()
            .filter(|(shown, _)| Some(shown) == hash.as_ref())
            .and_then(|(_, image)| image.as_ref());
        ui.set_has_image(preview.is_some());
        ui.set_names_image(hash.is_some());
        ui.set_image(preview.map(|(image, ..)| image.clone()).unwrap_or_default());
        let mode = mode_of(fill, state.image.picked);
        let label = mode_names()
            .iter()
            .find(|(m, _)| *m == mode)
            .map_or(tr("panels", "imageModeFill", "Fill"), |(_, label)| label);
        ui.set_image_mode(label.into());
        ui.set_image_tiles(mode == ImageMode::Tile);
        ui.set_image_turns(!matches!(mode, ImageMode::Crop | ImageMode::Stretch));
        let scale = fill
            .scale
            .value()
            .copied()
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0);
        ui.set_tile_scale(number_text((scale * 100.0).round()).into());
        ui.set_url_pending(state.image.pending);
        ui.set_url_error(state.image.error.as_str().into());
        let rows: Vec<PaintAdjustRow> = adjustments()
            .iter()
            .map(|(key, label, _)| PaintAdjustRow {
                key: (*key).into(),
                label: (*label).into(),
                value: filter(fill.filters.value(), key) as f32,
            })
            .collect();
        sync_rows(ui.get_adjustments(), rows, |m| ui.set_adjustments(m));
        drop(state);
        ui.set_can_crop(hash.is_some() && self.crop_target().is_some());
        self.refresh_fill_ai();
    }

    /// Decodes the image `hash` names, once.
    fn load_preview(&self, hash: Option<&JsString>) {
        let known = self
            .paint
            .borrow()
            .image
            .preview
            .as_ref()
            .map(|(shown, _)| shown.clone());
        if known.as_ref() == hash {
            return;
        }
        let bytes = hash.and_then(|hash| {
            self.with_app(|app| app.document.graph().images.get(hash).cloned())
                .flatten()
        });
        let decoded = bytes
            .as_deref()
            .and_then(crate::shell::u8::decode_image_to_slint)
            .map(|image| {
                let size = image.size();
                (image, f64::from(size.width), f64::from(size.height))
            });
        self.paint.borrow_mut().image.preview = hash.map(|hash| (hash.clone(), decoded));
    }

    /// The layer and fill whose image the canvas can crop (`croppableLayerId`).
    fn crop_target(&self) -> Option<(JsString, usize)> {
        let Some(Target::Paint { fills: true, index }) = self.target() else {
            return None;
        };
        self.with_app(|app| {
            let [id] = app.editor.state.selected_ids.as_slice() else {
                return None;
            };
            app.editor
                .can_edit_image(app.document.graph(), id, Some(index as f64))
                .then(|| (id.clone(), index))
        })?
    }

    pub(super) fn crop_image(&mut self) {
        let Some((id, index)) = self.crop_target() else {
            return;
        };
        self.with_app(|app| {
            let crate::App {
                document, editor, ..
            } = app;
            let _ = editor.start_image_edit(document.graph_mut(), Some(&id), Some(index as f64));
        });
        (self.redraw)();
    }

    /// `fillWith(bytes)`: the image in the picker's paint, a step of its own.
    pub(super) fn fill_with(&mut self, bytes: Vec<u8>) {
        let hash = JsString::from(sg_images::compute_image_hash(&bytes).as_str());
        self.with_app(|app| app.document.graph_mut().set_image(hash.clone(), bytes));
        let step: Edit = Box::new(move |fill| {
            fill.type_ = FillType::Image;
            fill.image_hash = Field::Value(hash.clone());
            if fill.image_scale_mode.value().is_none() {
                fill.image_scale_mode = Field::Value(ImageScaleMode::Fill);
            }
            for key in ["type", "imageHash", "imageScaleMode"] {
                fill.key_order.saw(key);
            }
        });
        self.paint_step(step);
    }

    pub(super) fn choose_image(&mut self) {
        let Some(app) = self.app() else { return };
        self.ask_path(Ask::Image, move |shell, path| {
            if shell.back_to(&app) {
                shell.fill_with_file(Path::new(&path));
            }
        });
    }

    /// Whether a point of the window is on the shown image well.
    fn on_well(&self, at: Option<(f32, f32)>) -> bool {
        let (Some((x, y)), Some(window)) = (at, self.window()) else {
            return false;
        };
        let ui = window.global::<Paint>();
        let (left, top) = (ui.get_well_x(), ui.get_well_y());
        window.global::<Panels>().get_picker_open()
            && ui.get_tabs()
            && ui.get_tab() == IMAGE_TAB
            && (left..left + ui.get_well_width()).contains(&x)
            && (top..top + ui.get_well_height()).contains(&y)
    }

    /// Files are dragged over the window, the pointer at `at` (`useImageDrop`): the well shows
    /// that it takes them.
    pub fn files_dragged(&mut self, files: &[PathBuf], at: Option<(f32, f32)>) {
        let over = files.iter().any(|file| is_image(file)) && self.on_well(at);
        if let Some(window) = self.window() {
            window.global::<Paint>().set_well_dragging(over);
        }
    }

    /// The drag left the window or ended.
    pub fn files_drag_ended(&mut self) {
        if let Some(window) = self.window() {
            window.global::<Paint>().set_well_dragging(false);
        }
    }

    /// Files were dropped at `at`: the first image the well takes fills as a chosen one does.
    /// Returns the files that are left to the window.
    pub fn files_dropped(&mut self, files: &[PathBuf], at: Option<(f32, f32)>) -> Vec<PathBuf> {
        self.files_drag_ended();
        if !self.on_well(at) {
            return files.to_vec();
        }
        let (taken, left): (Vec<&PathBuf>, Vec<&PathBuf>) =
            files.iter().partition(|file| fills_well(file));
        if let Some(file) = taken.first() {
            self.fill_with_file(file);
        }
        left.into_iter().cloned().collect()
    }

    fn fill_with_file(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => self.fill_with(bytes),
            Err(_) => self.toast(native("imageUnreadable"), ToastTone::Error),
        }
    }

    /// Which opening of the picker an image being fetched is for.
    pub(in crate::shell) fn paint_opening(&self) -> Option<u64> {
        let state = self.paint.borrow();
        matches!(state.target, Some(Target::Paint { .. })).then_some(state.opening)
    }

    /// A stock photo for the picker opened as `opening`; one for a closed picker is dropped.
    pub(in crate::shell) fn photo_arrived(&mut self, opening: u64, photo: Result<Vec<u8>, ()>) {
        if self.paint_opening() != Some(opening) {
            return;
        }
        match photo {
            Ok(bytes) => self.fill_with(bytes),
            Err(()) => self.toast(
                tr(
                    "panels",
                    "insertPhotoFailed",
                    "The photo could not be inserted.",
                ),
                ToastTone::Error,
            ),
        }
    }

    /// Loads the address typed under the image.
    pub(super) fn load_image_url(&mut self, text: &str) {
        let address = text.trim().to_owned();
        let Some(opening) = self.paint_opening() else {
            return;
        };
        if address.is_empty() || self.paint.borrow().image.pending {
            return;
        }
        {
            let mut state = self.paint.borrow_mut();
            state.image.pending = true;
            state.image.error.clear();
        }
        self.show_paint();
        let http = Arc::clone(&self.media_http);
        self.fetch_paint_image(opening, move || {
            download_image_url(&address, &mut WebImages(http), &mut DataImages)
        });
    }

    pub(in crate::shell) fn image_url_arrived(&mut self, opening: u64, result: ImageUrlResult) {
        if self.paint_opening() != Some(opening) {
            return;
        }
        self.paint.borrow_mut().image.pending = false;
        match result {
            ImageUrlResult::Ok { bytes } => self.fill_with(bytes),
            ImageUrlResult::Fail { reason, status } => {
                self.paint.borrow_mut().image.error = failure_text(reason, status);
            }
        }
        self.show_paint();
    }

    pub(super) fn image_url_edited(&mut self) {
        let had = !std::mem::take(&mut self.paint.borrow_mut().image.error).is_empty();
        if had {
            self.show_paint();
        }
    }

    // -- how it fills -------------------------------------------------------------------------------

    fn image_fill(&self) -> Option<Fill> {
        let shown = self.shown()?;
        (shown.category == Category::Image).then_some(shown.fill)?
    }

    /// The `Image scale mode` options and the chosen one.
    pub(super) fn image_modes(&self) -> (Vec<(String, String)>, String) {
        let options = mode_names()
            .iter()
            .map(|(_, label)| ((*label).to_owned(), (*label).to_owned()))
            .collect();
        let picked = self.paint.borrow().image.picked;
        let mode = self
            .image_fill()
            .map_or(ImageMode::Fill, |fill| mode_of(&fill, picked));
        let chosen = mode_names()
            .iter()
            .find(|(m, _)| *m == mode)
            .map_or(tr("panels", "imageModeFill", "Fill"), |(_, label)| label);
        (options, chosen.to_owned())
    }

    pub(in crate::shell) fn set_image_mode(&mut self, label: &str) {
        let modes = mode_names();
        let Some((mode, _)) = modes.iter().find(|(_, l)| *l == label) else {
            return;
        };
        let mode = *mode;
        let Some(fill) = self.image_fill() else {
            return;
        };
        let current = mode_of(&fill, self.paint.borrow().image.picked);
        self.paint.borrow_mut().image.picked = Some(mode);
        if mode == current {
            self.show_paint();
            return;
        }
        let start = self.crop_start();
        self.paint_step(Box::new(move |fill| set_mode(fill, mode, start.clone())));
    }

    /// `cropStart()`: the Fill framing, once the one layer's and the image's sizes are known.
    fn crop_start(&self) -> Option<Matrix> {
        let (image_width, image_height) = {
            let state = self.paint.borrow();
            let (_, image) = state.image.preview.as_ref()?;
            let (_, width, height) = image.as_ref()?;
            (*width, *height)
        };
        let (width, height) = self.with_app(|app| {
            let [id] = app.editor.state.selected_ids.as_slice() else {
                return None;
            };
            let node = app.document.graph().node(id)?;
            Some((*node.width.value()?, *node.height.value()?))
        })??;
        Some(cover(width, height, image_width, image_height))
    }

    pub(super) fn set_tile_scale(&mut self, percent: f64) {
        let scale = percent.max(1.0) / 100.0;
        self.paint_step(Box::new(move |fill| {
            fill.scale = Field::Value(scale);
            fill.key_order.saw("scale");
        }));
    }

    pub(super) fn turn_image(&mut self) {
        self.paint_step(Box::new(|fill| {
            let turned = fill.image_rotation.value().copied().unwrap_or(0.0) + 90.0;
            fill.image_rotation = Field::Value(turned % 360.0);
            fill.key_order.saw("imageRotation");
        }));
    }

    // -- adjustments ----------------------------------------------------------------------------------

    fn set_adjustment(&mut self, key: &str, value: f64) {
        let Some(fill) = self.image_fill() else {
            return;
        };
        if value == filter(fill.filters.value(), key) {
            return;
        }
        let key = key.to_owned();
        self.change_paint(&move |fill| set_filter(fill, &key, value));
    }

    pub(super) fn adjust_image(&mut self, key: &str, x: f64, width: f64) {
        let adjustments = adjustments();
        let Some((.., step)) = adjustments.iter().find(|(k, ..)| *k == key) else {
            return;
        };
        // The slider's box is already inset by half a thumb on each side.
        let value = slider_value(
            x + super::THUMB / 2.0,
            width + super::THUMB,
            (-1.0, 1.0, *step),
        );
        self.set_adjustment(key, if value.abs() < SNAP { 0.0 } else { value });
    }

    pub(super) fn nudge_adjustment(&mut self, key: &str, steps: i32) {
        let adjustments = adjustments();
        let Some((.., step)) = adjustments.iter().find(|(k, ..)| *k == key) else {
            return;
        };
        let Some(fill) = self.image_fill() else {
            return;
        };
        let now = filter(fill.filters.value(), key);
        let next = (now + f64::from(steps) * step).clamp(-1.0, 1.0);
        self.set_adjustment(key, snapped(next, (-1.0, 1.0, *step)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_addresses_decode_with_and_without_base64() {
        let read = |url: &str| DataImages.fetch(url).map(|r| r.bytes);
        assert_eq!(read("data:text/plain,a%20b%"), Ok(b"a b%".to_vec()));
        assert_eq!(read("data:text/plain;base64,aGk="), Ok(b"hi".to_vec()));
        assert_eq!(read("data:text/plain;base64,aGk"), Ok(b"hi".to_vec()));
        assert_eq!(read("data:nothing"), Err(FetchFailed));
    }

    #[test]
    fn a_crop_covers_the_layer() {
        let window = cover(200.0, 100.0, 100.0, 100.0);
        assert_eq!((window.m00, window.m11), (1.0, 0.5));
        assert_eq!((window.m02, window.m12), (0.0, 0.25));
    }
}
