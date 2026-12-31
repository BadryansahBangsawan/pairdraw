//! The Fonts page: whether missing fonts are downloaded, from which services, and the ones kept.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use app_editor_extras::fonts::index::{
    FontProviderSettings, default_provider_settings, font_providers_from_stored,
    online_font_providers, settings_json,
};
use chrono::{DateTime, Local, Utc};
use core_font_host::ProviderId;

use super::{Group, icon, kind, native, row};
use crate::SettingsRowData;
use crate::font_cache::{self, Summary};
use crate::shell::language::{fill, tr, tr_count};
use crate::shell::{Shell, dates, locale, windows};
use crate::storage::LocalStorage;
use crate::web_fonts;

const ONLINE_FONTS_KEY: &str = "pairdraw:online-fonts-enabled";
const FONT_PROVIDERS_KEY: &str = "pairdraw:font-providers";

fn online_fonts_enabled(storage: &LocalStorage) -> bool {
    storage.get(ONLINE_FONTS_KEY).as_deref() != Some("false")
}

/// `fontProviderSettings`: every provider, the ones never set as they are by default.
fn font_provider_settings(storage: &LocalStorage) -> FontProviderSettings {
    storage
        .get(FONT_PROVIDERS_KEY)
        .and_then(|stored| font_providers_from_stored(&stored))
        .unwrap_or_else(default_provider_settings)
}

/// The providers the switches allow (`watch([onlineFontsEnabled, fontProviderSettings])`,
/// `editor/fonts/index.ts`).
pub(crate) fn online_font_settings(storage: &LocalStorage) -> Vec<(ProviderId, bool)> {
    online_font_providers(
        online_fonts_enabled(storage),
        &font_provider_settings(storage),
        true,
    )
}

// -- the downloaded fonts ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Busy {
    Reading,
    Clearing,
    Downloading,
}

/// How the last action ended.
#[derive(Clone, Copy, Debug)]
enum Said {
    Cleared,
    NotCleared,
    Downloaded,
    NotDownloaded,
}

impl Said {
    fn text(self) -> &'static str {
        let (key, english) = match self {
            Self::Cleared => (
                "downloadedFontCacheCleared",
                "Downloaded font cache cleared.",
            ),
            Self::NotCleared => (
                "downloadedFontCacheClearFailed",
                "Could not clear downloaded font cache.",
            ),
            Self::Downloaded => ("fallbackDownloaded", "Fallback fonts downloaded."),
            Self::NotDownloaded => (
                "fallbackDownloadFailed",
                "Could not download fallback fonts.",
            ),
        };
        tr("fonts", key, english)
    }
}

/// What the page knows of the folder, the same in every window.
#[derive(Default)]
struct Downloaded {
    /// None until the folder was read once; an error when it could not be.
    summary: Option<Result<Summary, ()>>,
    busy: Option<Busy>,
    said: Option<Said>,
}

thread_local! {
    static DOWNLOADED: RefCell<Downloaded> = RefCell::default();
}

/// What the thread that worked in the folder brings back.
static ANSWER: Mutex<Option<Downloaded>> = Mutex::new(None);

fn answer(folder: &std::path::Path, said: Option<Said>) {
    let now = Downloaded {
        summary: Some(font_cache::summary(folder).map_err(|_| ())),
        busy: None,
        said,
    };
    *ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = Some(now);
    let _ = slint::invoke_from_event_loop(deliver_downloaded);
}

/// Takes what arrived and shows it.
pub fn deliver_downloaded() {
    if web_fonts::busy() {
        slint::Timer::single_shot(Duration::from_millis(50), deliver_downloaded);
        return;
    }
    let Some(now) = ANSWER.lock().unwrap_or_else(PoisonError::into_inner).take() else {
        return;
    };
    let said = now.said;
    DOWNLOADED.with(|state| *state.borrow_mut() = now);
    // Documents that drew a substitute find the packs now.
    if matches!(said, Some(Said::Downloaded | Said::NotDownloaded)) {
        web_fonts::forget_failures();
    }
    for window in windows::all() {
        window.shell.borrow().refresh_settings();
    }
}

/// Marks the page busy and hands the work to a thread; nothing while another runs.
fn work(busy: Busy, run: impl FnOnce(PathBuf)) {
    let Some(folder) = web_fonts::folder() else {
        return;
    };
    let free = DOWNLOADED.with(|state| {
        let mut state = state.borrow_mut();
        let free = state.busy.is_none();
        if free {
            state.busy = Some(busy);
            state.said = None;
        }
        free
    });
    if free {
        run(folder);
    }
}

/// Reads the folder again, as when the page opens (`refreshSummary`).
pub(super) fn read_downloaded() {
    DOWNLOADED.with(|state| state.borrow_mut().said = None);
    work(Busy::Reading, |folder| {
        std::thread::spawn(move || answer(&folder, None));
    });
}

fn clear_downloaded() {
    work(Busy::Clearing, |folder| {
        std::thread::spawn(move || {
            let said = match font_cache::clear(&folder) {
                Ok(()) => Said::Cleared,
                Err(_) => Said::NotCleared,
            };
            answer(&folder, Some(said));
        });
    });
}

fn download_packs() {
    work(Busy::Downloading, |folder| {
        web_fonts::download_packs(folder.clone(), move |all| {
            let said = if all {
                Said::Downloaded
            } else {
                Said::NotDownloaded
            };
            answer(&folder, Some(said));
        });
    });
}

/// `cacheSize`.
fn size(bytes: f64) -> String {
    if bytes == 0.0 {
        return "0 MB".to_owned();
    }
    dates::decimal(&format!("{:.1} MB", bytes / 1024.0 / 1024.0), &locale())
}

fn downloaded_group(online: bool) -> Option<Group> {
    web_fonts::folder()?;
    // The search lists the page before anyone opened it.
    if DOWNLOADED.with(|state| state.borrow().summary.is_none()) {
        work(Busy::Reading, |folder| {
            std::thread::spawn(move || answer(&folder, None));
        });
    }
    DOWNLOADED.with(|state| {
        let state = state.borrow();
        let busy = state.busy.is_some();
        let (label, date, empty) = match state.summary {
            Some(Ok(summary)) => {
                let fonts = tr_count(
                    "fonts",
                    "cachedFontCount",
                    summary.fonts,
                    "{count} font",
                    "{count} fonts",
                );
                let date = summary
                    .updated_at
                    .and_then(|at| DateTime::<Utc>::from_timestamp_millis(at as i64))
                    .map(|at| dates::date_time(at.with_timezone(&Local), &locale()));
                let label = format!("{fonts} · {}", size(summary.bytes));
                (label, date, summary.fonts == 0)
            }
            Some(Err(())) => (native("fontCacheUnreadable").to_owned(), None, false),
            None => ("…".to_owned(), None, true),
        };
        let date = date.unwrap_or_else(|| tr("common", "never", "Never").to_owned());
        let cache = SettingsRowData {
            detail: format!("{}: {date}", tr("common", "lastUpdated", "Last updated")).into(),
            value: tr("fonts", "clearCache", "Clear cache").into(),
            button_icon: icon("trash-2"),
            off: busy || empty,
            busy: state.busy == Some(Busy::Clearing),
            ..row("fonts.cache.clear", kind::BUTTON, "", &label)
        };
        let packs = tr("fonts", "fallbackPacks", "Fallback packs");
        let download = tr("common", "download", "Download");
        let packs = SettingsRowData {
            detail: tr(
                "fonts",
                "downloadFallbackPacksDescription",
                "Download CJK and Arabic fallbacks before opening files that need them.",
            )
            .into(),
            value: download.into(),
            name: fill(
                "{action}: {packs}",
                &[("action", download), ("packs", packs)],
            )
            .into(),
            button_icon: icon("download"),
            off: busy || !online,
            busy: state.busy == Some(Busy::Downloading),
            ..row("fonts.cache.download", kind::BUTTON, "", packs)
        };
        let mut rows = vec![cache, packs];
        if let Some(said) = state.said {
            rows.push(row("fonts.cache.said", kind::LINE, "", said.text()));
        }
        Some(Group {
            refresh: tr("common", "refresh", "Refresh").to_owned(),
            busy: state.busy == Some(Busy::Reading),
            ..Group::rows(
                "fonts-cache",
                tr("fonts", "downloadedCache", "Downloaded cache"),
                rows,
            )
        })
    })
}

impl Shell {
    fn online_fonts_enabled(&self) -> bool {
        online_fonts_enabled(&self.workspace.borrow().storage)
    }

    fn font_provider_settings(&self) -> FontProviderSettings {
        font_provider_settings(&self.workspace.borrow().storage)
    }

    /// The switches as the fonts follow them, for every window and every agent.
    fn apply_font_providers(&self) {
        crate::web_fonts::follow_settings(&self.workspace.borrow().storage);
    }

    pub(super) fn fonts_page(&self) -> Vec<Group> {
        let online = self.online_fonts_enabled();
        let providers = self.font_provider_settings();
        let provider_row = |id: ProviderId| SettingsRowData {
            on: providers.contains(&(id, true)),
            off: !online,
            ..row(
                &format!("fonts.from.{}", id.label()),
                kind::SWITCH,
                "",
                id.display_label(),
            )
        };
        let download = SettingsRowData {
            on: online,
            ..row(
                "fonts.online",
                kind::SWITCH,
                "download",
                native("downloadFonts"),
            )
        };
        let mut groups = vec![
            Group::rows("online", native("onlineFonts"), vec![download]),
            Group::rows(
                "sources",
                native("downloadFrom"),
                [
                    ProviderId::Google,
                    ProviderId::Fontsource,
                    ProviderId::Bunny,
                    ProviderId::Fontshare,
                ]
                .map(provider_row)
                .to_vec(),
            ),
        ];
        groups.extend(downloaded_group(web_fonts::may_download()));
        groups
    }

    pub(super) fn fonts_press(&mut self, id: &str) {
        match id {
            "fonts.cache.clear" => return clear_downloaded(),
            "fonts.cache.download" => return download_packs(),
            "refresh:fonts-cache" => return read_downloaded(),
            _ => {}
        }
        if id == "fonts.online" {
            let next = !self.online_fonts_enabled();
            self.store_switch(ONLINE_FONTS_KEY, next);
        } else if let Some(provider) = id.strip_prefix("fonts.from.") {
            let mut settings = self.font_provider_settings();
            let Some((_, enabled)) = settings
                .iter_mut()
                .find(|(known, _)| known.label() == provider)
            else {
                return;
            };
            *enabled = !*enabled;
            self.workspace
                .borrow_mut()
                .storage
                .set(FONT_PROVIDERS_KEY, &settings_json(&settings));
        }
        self.apply_font_providers();
    }
}
