//! The Images page: the free photo services and the paid image tools, each with its key in the
//! system's keychain. A new key is tried with its service before it is kept.

use std::sync::Arc;

use desktop_media::image_ai::{DEFAULT_IMAGE_AI_MODEL, openai::validate_image_ai_base_url};
use desktop_media::stock_photo::{StockPhotoKeyCheck, StockPhotoService};
use desktop_media::vectorize::providers::{VECTORIZE_PROVIDER_DEFINITIONS, VectorizeProviderId};
use desktop_services::credentials::CredentialStatus;
use slint::{ComponentHandle as _, SharedString};

use super::{Choices, Group, SettingsPage, button, kind, native, part, row, tr};
use crate::media::{
    get_image_ai_status, get_vectorize_status, load_image_ai_preferences,
    load_vectorize_preferences, save_image_ai_preferences, save_vectorize_preferences,
    set_image_ai_key, set_stock_credential, set_vectorize_key, stock_credential_status,
};
use crate::media_keys::KeyOwner;
use crate::shell::language::fill;
use crate::shell::{Shell, ToastTone};
use crate::{SettingsRowData, SettingsUi};

const PEXELS: &str = "key.pexels";
const UNSPLASH: &str = "key.unsplash";
const BACKGROUND: &str = "key.background";
const VECTOR: &str = "key.vector";
const IMAGES: &str = "key.images";
/// The services of the page: a row's id and its icon.
const PHOTOS: [&str; 2] = [PEXELS, UNSPLASH];
const TOOLS: [(&str, &str); 3] = [
    (BACKGROUND, "eraser"),
    (VECTOR, "spline"),
    (IMAGES, "wand-sparkles"),
];

const OPENAI: &str = "openai";
const COMPATIBLE: &str = "openai-compatible";
const REMOVE_BG: &str = "remove-bg";
/// Backgrounds are removed by the service of "Create and edit images", with its key.
const SAME_AS_IMAGES: &str = "image-ai";

/// The open form of a service. What is typed stays in the window's fields.
#[derive(Clone, Default)]
pub(in crate::shell) struct KeyForm {
    /// The row it belongs to.
    row: &'static str,
    /// The service chosen in it, where there are several.
    provider: String,
    error: String,
    /// The service refused the key.
    key_wrong: bool,
    /// The key is with the service now; what comes back from an older try is left alone.
    checking: bool,
    attempt: u64,
}

/// What came of trying a key.
pub(in crate::shell) struct KeyChecked {
    pub attempt: u64,
    pub key: String,
    pub check: StockPhotoKeyCheck,
}

fn owner(row: &str, provider: &str, address: &str) -> Option<KeyOwner> {
    Some(match row {
        PEXELS => KeyOwner::Photos(StockPhotoService::Pexels),
        UNSPLASH => KeyOwner::Photos(StockPhotoService::Unsplash),
        VECTOR => KeyOwner::Vector(VectorizeProviderId::parse(provider)?),
        BACKGROUND if provider == REMOVE_BG => KeyOwner::RemoveBg,
        IMAGES if provider == COMPATIBLE => KeyOwner::Compatible(address.to_owned()),
        IMAGES => KeyOwner::OpenAi,
        _ => return None,
    })
}

fn provider_name(row: &str, provider: &str) -> &'static str {
    match (row, provider) {
        (PEXELS, _) => "Pexels",
        (UNSPLASH, _) => "Unsplash",
        (_, REMOVE_BG) => "remove.bg",
        (BACKGROUND, _) => tr("media", "backgroundServiceImageAI", "AI image service"),
        (IMAGES, COMPATIBLE) => tr("media", "imageAIProviderCompatible", "OpenAI-compatible"),
        (IMAGES, _) => "OpenAI",
        (_, provider) => VECTORIZE_PROVIDER_DEFINITIONS
            .iter()
            .find(|definition| definition.id.as_str() == provider)
            .map_or("Recraft", |definition| definition.name),
    }
}

fn providers(row: &str) -> Vec<&'static str> {
    match row {
        BACKGROUND => vec![SAME_AS_IMAGES, REMOVE_BG],
        VECTOR => VECTORIZE_PROVIDER_DEFINITIONS
            .iter()
            .map(|definition| definition.id.as_str())
            .collect(),
        IMAGES => vec![OPENAI, COMPATIBLE],
        _ => Vec::new(),
    }
}

fn row_label(id: &str) -> &'static str {
    match id {
        PEXELS => "Pexels",
        UNSPLASH => "Unsplash",
        BACKGROUND => tr("media", "removeBackground", "Remove background"),
        VECTOR => native("imageToVector"),
        _ => native("createImages"),
    }
}

/// Why the key was not kept.
fn refusal(row: &str, name: &str, check: &StockPhotoKeyCheck) -> String {
    let text = match check {
        StockPhotoKeyCheck::Rejected if row == UNSPLASH => tr(
            "media",
            "unsplashKeyRejected",
            "Unsplash refused this key. Paste your app’s Access Key, not its Secret key.",
        ),
        StockPhotoKeyCheck::Rejected => tr(
            "media",
            "photoKeyRejected",
            "{service} refused this key. Check that you copied all of it.",
        ),
        StockPhotoKeyCheck::RateLimited => tr(
            "media",
            "photoKeyRateLimited",
            "This key has used up its {service} requests for this hour. Try again later.",
        ),
        StockPhotoKeyCheck::Network => tr(
            "media",
            "photoKeyUnreachable",
            "Couldn’t reach {service}. Check your network connection.",
        ),
        StockPhotoKeyCheck::Ok | StockPhotoKeyCheck::Failed => tr(
            "media",
            "photoKeyCheckFailed",
            "{service} didn’t answer the test. Try again later.",
        ),
    };
    fill(text, &[("service", name)])
}

impl Shell {
    /// The service in effect for a row with several.
    fn provider_in_use(&self, row: &str) -> String {
        let workspace = self.workspace.borrow();
        match row {
            BACKGROUND => load_image_ai_preferences(&workspace.storage)
                .background_service_id()
                .to_owned(),
            VECTOR => load_vectorize_preferences(&workspace.storage)
                .provider_id()
                .as_str()
                .to_owned(),
            IMAGES => load_image_ai_preferences(&workspace.storage)
                .provider_id()
                .to_owned(),
            _ => String::new(),
        }
    }

    fn key_status(&self, row: &'static str, provider: &str) -> CredentialStatus {
        let store = Arc::clone(&self.workspace.borrow().credential_store);
        match row {
            PEXELS => stock_credential_status(&store, StockPhotoService::Pexels),
            UNSPLASH => stock_credential_status(&store, StockPhotoService::Unsplash),
            VECTOR => get_vectorize_status(
                &store,
                VectorizeProviderId::parse(provider).unwrap_or(VectorizeProviderId::Recraft),
            ),
            BACKGROUND if provider != REMOVE_BG => {
                get_image_ai_status(&store, &self.provider_in_use(IMAGES))
            }
            _ => get_image_ai_status(&store, provider),
        }
    }

    /// Whether the service in effect for a row has its key, asked once while the window is open.
    fn row_key_status(&self, row: &'static str) -> CredentialStatus {
        if let Some(status) = self.settings.keys.borrow().get(row) {
            return *status;
        }
        let status = self.key_status(row, &self.provider_in_use(row));
        self.settings.keys.borrow_mut().insert(row, status);
        status
    }

    fn service_row(&self, id: &'static str, icon: &str) -> SettingsRowData {
        let status = self.row_key_status(id);
        let connected = status == CredentialStatus::Configured;
        let label = row_label(id);
        let add = native("addKey");
        SettingsRowData {
            on: connected,
            open: self
                .settings
                .form
                .as_ref()
                .is_some_and(|form| form.row == id),
            // Until the keychain refuses, saving a key is what asks to unlock it.
            off: self.keychain_notice().is_some(),
            value: if connected {
                tr("collaboration", "connected", "Connected")
            } else {
                add
            }
            .into(),
            name: format!("{add}: {label}").into(),
            button_icon: super::icon("key-round"),
            ..row(id, kind::SERVICE_KEY, icon, label)
        }
    }

    pub(super) fn images_page(&self) -> Vec<Group> {
        let mut groups: Vec<Group> = self.keychain_notice().into_iter().collect();
        let photos = PHOTOS.map(|id| self.service_row(id, "image")).to_vec();
        self.with_form(&mut groups, "photos", native("stockPhotos"), photos);
        let tools = TOOLS.map(|(id, icon)| self.service_row(id, icon)).to_vec();
        self.with_form(&mut groups, "tools", native("imageTools"), tools);
        groups
    }

    /// The rows of a group with the open form right under its row.
    fn with_form(
        &self,
        groups: &mut Vec<Group>,
        id: &'static str,
        title: &str,
        mut rows: Vec<SettingsRowData>,
    ) {
        let open = rows.iter().position(|row| row.open);
        let rest = open.map(|at| rows.split_off(at + 1)).unwrap_or_default();
        groups.push(Group::rows(id, title, rows));
        if open.is_some() {
            groups.push(Group::part("form", part::KEY_FORM));
        }
        if !rest.is_empty() {
            groups.push(Group::rows("rest", "", rest));
        }
    }

    /// The keychain refused this app, or could not be asked.
    fn keychain_notice(&self) -> Option<Group> {
        let store = Arc::clone(&self.workspace.borrow().credential_store);
        let paused = store.lock().map(|store| store.access_paused());
        let (title, action) = match paused {
            Ok(false) => return None,
            Ok(true) => (
                tr(
                    "credentials",
                    "accessPaused",
                    "Access to saved credentials is paused.",
                ),
                tr("credentials", "retryAccess", "Retry access"),
            ),
            Err(_) => (
                tr(
                    "credentials",
                    "checkFailed",
                    "Could not check access to saved credentials.",
                ),
                tr("credentials", "retryCheck", "Retry check"),
            ),
        };
        Some(Group {
            title: title.to_owned(),
            buttons: vec![crate::SettingsButtonData {
                solid: true,
                ..button("keys:retry", action, "")
            }],
            ..Group::part("keychain", part::ERROR)
        })
    }

    /// A lock another thread left broken is checked again, a paused store is asked again at the
    /// next use.
    fn retry_keychain(&mut self) {
        let store = Arc::clone(&self.workspace.borrow().credential_store);
        if store.is_poisoned() {
            store.clear_poison();
        } else if let Ok(mut store) = store.lock() {
            store.retry_access();
        }
        self.settings.keys.borrow_mut().clear();
    }

    pub(super) fn images_press(&mut self, id: &str) {
        match id {
            "keys:retry" => self.retry_keychain(),
            "form:save" => self.save_key_form(),
            "form:remove" => self.remove_key(),
            "form:cancel" => self.close_key_form(),
            _ => {
                let known = PHOTOS
                    .into_iter()
                    .chain(TOOLS.map(|(id, _)| id))
                    .find(|row| *row == id);
                if let Some(row) = known {
                    let open = self
                        .settings
                        .form
                        .as_ref()
                        .is_some_and(|form| form.row == row);
                    if open {
                        self.close_key_form();
                    } else {
                        self.open_key_form(row);
                    }
                }
            }
        }
    }

    // -- The form -------------------------------------------------------------------------------

    fn open_key_form(&mut self, row: &'static str) {
        if self.settings.page != SettingsPage::Images || !self.settings.search.is_empty() {
            self.show_settings_page(SettingsPage::Images);
        }
        let attempt = self.settings.form.take().map_or(0, |form| form.attempt) + 1;
        self.settings.form = Some(KeyForm {
            row,
            provider: self.provider_in_use(row),
            attempt,
            ..KeyForm::default()
        });
        let preferences = load_image_ai_preferences(&self.workspace.borrow().storage);
        if let Some(window) = self.window() {
            let ui = window.global::<SettingsUi>();
            ui.set_form_key(SharedString::default());
            ui.set_form_address(preferences.base_url().into());
            ui.set_form_model(preferences.model().into());
        }
    }

    /// Forgets the form and what was typed in it.
    pub(super) fn drop_key_form(&mut self) {
        if self.settings.form.take().is_some()
            && let Some(window) = self.window()
        {
            window
                .global::<SettingsUi>()
                .set_form_key(SharedString::default());
        }
    }

    /// Closes the form; its row has the focus again.
    pub(super) fn close_key_form(&mut self) {
        let row = self.settings.form.as_ref().map(|form| form.row);
        self.drop_key_form();
        self.refresh_settings();
        self.focus_canvas();
        if let Some(row) = row {
            self.focus_settings_row(row);
        }
    }

    pub(super) fn key_form_edited(&mut self) {
        if let Some(form) = &mut self.settings.form
            && !form.error.is_empty()
        {
            form.error.clear();
            form.key_wrong = false;
            self.refresh_settings();
        }
    }

    pub(super) fn form_choices(&self) -> Option<Choices> {
        let form = self.settings.form.as_ref()?;
        Some(Choices {
            label: native("service").to_owned(),
            options: providers(form.row)
                .into_iter()
                .map(|id| (id.to_owned(), provider_name(form.row, id).to_owned()))
                .collect(),
            current: form.provider.clone(),
        })
    }

    pub(super) fn form_service_chosen(&mut self, provider: &str) {
        let Some(form) = &mut self.settings.form else {
            return;
        };
        if form.checking || form.provider == provider {
            return;
        }
        form.provider = provider.to_owned();
        form.error.clear();
        form.key_wrong = false;
        if let Some(window) = self.window() {
            window
                .global::<SettingsUi>()
                .set_form_key(SharedString::default());
        }
    }

    /// Whether the service chosen in the form has a key of its own to fill in.
    fn form_has_key(form: &KeyForm) -> bool {
        form.row != BACKGROUND || form.provider == REMOVE_BG
    }

    pub(super) fn refresh_key_form(&self, ui: &SettingsUi) {
        let Some(form) = &self.settings.form else {
            return;
        };
        let has_key = Self::form_has_key(form);
        let saved =
            has_key && self.key_status(form.row, &form.provider) == CredentialStatus::Configured;
        let compatible = form.row == IMAGES && form.provider == COMPATIBLE;
        ui.set_form_services(!providers(form.row).is_empty());
        ui.set_form_service(provider_name(form.row, &form.provider).into());
        ui.set_form_has_key(has_key);
        ui.set_form_key_saved(saved);
        ui.set_form_key_hint(
            if saved {
                tr(
                    "credentials",
                    "savedReplace",
                    "Key saved — enter new to replace",
                )
            } else {
                ""
            }
            .into(),
        );
        ui.set_form_key_wrong(form.key_wrong);
        ui.set_form_has_address(compatible);
        ui.set_form_has_model(form.row == IMAGES);
        ui.set_form_model_hint(DEFAULT_IMAGE_AI_MODEL.into());
        ui.set_form_error(form.error.as_str().into());
        ui.set_form_busy(form.checking);
        ui.set_form_save(
            if form.checking {
                tr("common", "testingConnection", "Testing…")
            } else if has_key {
                native("testAndSave")
            } else {
                tr("common", "save", "Save")
            }
            .into(),
        );
    }

    fn form_failed(&mut self, error: &str, key_wrong: bool) {
        if let Some(form) = &mut self.settings.form {
            form.error = error.to_owned();
            form.key_wrong = key_wrong;
            form.checking = false;
        }
        self.refresh_settings();
    }

    fn save_key_form(&mut self) {
        let (Some(form), Some(window)) = (self.settings.form.clone(), self.window()) else {
            return;
        };
        if form.checking {
            return;
        }
        let ui = window.global::<SettingsUi>();
        let key = ui.get_form_key().trim().to_owned();
        let address = ui.get_form_address().trim().to_owned();
        if form.row == IMAGES && form.provider == COMPATIBLE {
            if address.is_empty() {
                let error = tr("settings", "requiredField", "This field is required.");
                self.form_failed(error, false);
                return;
            }
            if validate_image_ai_base_url(&address).is_err() {
                let error = tr(
                    "media",
                    "imageAIBaseURLInsecure",
                    "Use an HTTPS address, or HTTP only to localhost.",
                );
                self.form_failed(error, false);
                return;
            }
        }
        let has_key = Self::form_has_key(&form);
        if !has_key {
            self.keep_key_form(None);
            return;
        }
        if key.is_empty() {
            if self.key_status(form.row, &form.provider) == CredentialStatus::Configured {
                self.keep_key_form(None);
            } else {
                self.form_failed(native("keyNeeded"), true);
            }
            return;
        }
        let Some(owner) = owner(form.row, &form.provider, &address) else {
            return;
        };
        let attempt = form.attempt + 1;
        if let Some(form) = &mut self.settings.form {
            form.attempt = attempt;
            form.checking = true;
            form.error.clear();
            form.key_wrong = false;
        }
        self.refresh_settings();
        self.try_image_key(attempt, owner, key);
    }

    /// The service answered for a key that was tried.
    pub(in crate::shell) fn key_checked(&mut self, checked: KeyChecked) {
        let Some(form) = &mut self.settings.form else {
            return;
        };
        if !form.checking || form.attempt != checked.attempt {
            return;
        }
        form.checking = false;
        if checked.check == StockPhotoKeyCheck::Ok {
            self.keep_key_form(Some(&checked.key));
            return;
        }
        let name = provider_name(form.row, &form.provider);
        let error = refusal(form.row, name, &checked.check);
        let wrong = checked.check == StockPhotoKeyCheck::Rejected;
        self.form_failed(&error, wrong);
    }

    fn store_key(&self, form: &KeyForm, key: &str) -> Result<(), String> {
        let store = Arc::clone(&self.workspace.borrow().credential_store);
        match form.row {
            PEXELS => set_stock_credential(&store, StockPhotoService::Pexels, key),
            UNSPLASH => set_stock_credential(&store, StockPhotoService::Unsplash, key),
            VECTOR => set_vectorize_key(
                &store,
                VectorizeProviderId::parse(&form.provider).unwrap_or(VectorizeProviderId::Recraft),
                key,
            ),
            _ => set_image_ai_key(&store, &form.provider, key),
        }
        .map_err(|error| {
            native(match error.as_str() {
                "The system credential store is locked" => "keychainLocked",
                "The system credential store is unavailable" => "keychainUnavailable",
                _ => "keyNotSaved",
            })
            .to_owned()
        })
    }

    /// Keeps the key, when there is a new one, and what else the form holds, and closes it.
    fn keep_key_form(&mut self, key: Option<&str>) {
        let (Some(form), Some(window)) = (self.settings.form.clone(), self.window()) else {
            return;
        };
        if let Some(key) = key
            && let Err(error) = self.store_key(&form, key)
        {
            self.settings.keys.borrow_mut().clear();
            self.form_failed(&error, false);
            return;
        }
        let ui = window.global::<SettingsUi>();
        {
            let mut workspace = self.workspace.borrow_mut();
            match form.row {
                VECTOR => {
                    let mut preferences = load_vectorize_preferences(&workspace.storage);
                    preferences.set_provider_id(&form.provider);
                    save_vectorize_preferences(&mut workspace.storage, &preferences);
                }
                BACKGROUND => {
                    let mut preferences = load_image_ai_preferences(&workspace.storage);
                    preferences.set_background_service_id(&form.provider);
                    save_image_ai_preferences(&mut workspace.storage, &preferences);
                }
                IMAGES => {
                    let mut preferences = load_image_ai_preferences(&workspace.storage);
                    preferences.set_provider_id(&form.provider);
                    if form.provider == COMPATIBLE {
                        preferences.set_base_url(ui.get_form_address().trim());
                    }
                    preferences.set_model(ui.get_form_model().trim());
                    save_image_ai_preferences(&mut workspace.storage, &preferences);
                }
                _ => {}
            }
        }
        self.settings.keys.borrow_mut().clear();
        self.close_key_form();
    }

    fn remove_key(&mut self) {
        let Some(form) = self.settings.form.clone() else {
            return;
        };
        self.settings.keys.borrow_mut().clear();
        match self.store_key(&form, "") {
            Ok(()) => {
                self.close_key_form();
            }
            Err(error) => {
                self.toast(&error, ToastTone::Error);
                self.form_failed(&error, false);
            }
        }
    }
}
