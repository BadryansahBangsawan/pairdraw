//! `src/app/editor/fonts/index.ts`: the web font provider settings, their migration from the old
//! keys, and the switches the font manager is configured with, over seams for storage and host.

use crate::fonts::cache::{
    CacheHost, CacheStorage, DownloadedFontCache, clear_downloaded_font_cache,
    downloaded_font_cache_summary,
};
use core_web_font::{DEFAULT_PROVIDER_SETTINGS, ProviderId};

/// `FontProviderSettings`.
pub type FontProviderSettings = Vec<(ProviderId, bool)>;

/// The settings for every provider, defaults first.
pub fn default_provider_settings() -> FontProviderSettings {
    ProviderId::ALL
        .into_iter()
        .zip(DEFAULT_PROVIDER_SETTINGS)
        .collect()
}

/// `ONLINE_FONTS_STORAGE_KEY`.
pub const ONLINE_FONTS_STORAGE_KEY: &str = "pairdraw:online-fonts-enabled";
/// `FONT_PROVIDERS_STORAGE_KEY`.
pub const FONT_PROVIDERS_STORAGE_KEY: &str = "pairdraw:font-providers";

/// A setting moved from an old key (`RenamedSettingKey`).
#[derive(Clone, Copy, Debug)]
pub struct RenamedSettingKey {
    pub from: &'static str,
    pub to: &'static str,
}

/// `ONLINE_FONTS_KEY_RENAME`: `'true'` and `'false'` move as they are, anything else reads null.
pub const ONLINE_FONTS_KEY_RENAME: RenamedSettingKey = RenamedSettingKey {
    from: "op-online-fonts-enabled",
    to: ONLINE_FONTS_STORAGE_KEY,
};

/// `FONT_PROVIDERS_KEY_RENAME`.
pub const FONT_PROVIDERS_KEY_RENAME: RenamedSettingKey = RenamedSettingKey {
    from: "op-font-providers",
    to: FONT_PROVIDERS_STORAGE_KEY,
};

/// `migrateRenamedSettingKey(key, storage)`: local storage's get/set/remove, or nothing.
pub fn migrate_renamed_setting_key(
    key: RenamedSettingKey,
    read: impl Fn(&str) -> Option<String>,
    write: &mut dyn FnMut(&str, &str),
    remove: &mut dyn FnMut(&str),
) {
    let Some(stored) = read(key.from) else {
        return;
    };
    if read(key.to).is_none() {
        let value = if key.from == ONLINE_FONTS_KEY_RENAME.from {
            matches!(stored.as_str(), "true" | "false").then(|| stored.clone())
        } else {
            font_providers_from_stored(&stored).map(|settings| settings_json(&settings))
        };
        if let Some(value) = value {
            write(key.to, &value);
        }
    }
    remove(key.from);
}

/// The stored provider settings, as `storedFontProvidersSchema` reads them, merged over the
/// defaults: `{...DEFAULT, ...parsed}` for every known provider.
pub fn font_providers_from_stored(stored: &str) -> Option<FontProviderSettings> {
    let parsed: serde_json::Value = serde_json::from_str(stored).ok()?;
    let object = parsed.as_object()?;
    let mut settings = default_provider_settings();
    for (provider, enabled) in &mut settings {
        if let Some(value) = object
            .get(provider.label())
            .and_then(serde_json::Value::as_bool)
        {
            *enabled = value;
        }
    }
    Some(settings)
}

/// `JSON.stringify(settings)` of the settings record, providers in their order.
pub fn settings_json(settings: &FontProviderSettings) -> String {
    let mut object = serde_json::Map::new();
    for provider in ProviderId::ALL {
        let enabled = settings
            .iter()
            .find(|(id, _)| *id == provider)
            .is_some_and(|(_, enabled)| *enabled);
        object.insert(
            provider.label().to_owned(),
            serde_json::Value::Bool(enabled),
        );
    }
    serde_json::Value::Object(object).to_string()
}

/// What the font manager is told when the settings change (`setOnlineFontProviders`): when online
/// fonts are off, nothing; else every provider (Google only where the host can fetch it, i.e.
/// the desktop app or a provider other than Google).
pub fn online_font_providers(
    online_fonts_enabled: bool,
    settings: &FontProviderSettings,
    is_desktop: bool,
) -> Vec<(ProviderId, bool)> {
    if !online_fonts_enabled {
        return Vec::new();
    }
    ProviderId::ALL
        .into_iter()
        .map(|provider| {
            let enabled = settings
                .iter()
                .find(|(id, _)| *id == provider)
                .is_some_and(|(_, enabled)| *enabled);
            (
                provider,
                enabled && (is_desktop || provider != ProviderId::Google),
            )
        })
        .collect()
}

/// The cache hooks the font manager gets on the desktop (`setDownloadedFontCache`, the summary
/// and clear functions), over the cache seam.
pub fn tauri_font_cache<'a>(
    storage: &'a mut dyn CacheStorage,
    host: &'a dyn CacheHost,
) -> DownloadedFontCache<'a> {
    DownloadedFontCache::new(storage, host)
}

/// `downloadedFontCacheSummary()`: the browser has no downloaded font cache.
pub fn downloaded_font_cache_summary_for(
    is_desktop: bool,
    storage: &mut dyn CacheStorage,
) -> Result<crate::fonts::cache::DownloadedFontCacheSummary, String> {
    if !is_desktop {
        return Ok(crate::fonts::cache::DownloadedFontCacheSummary {
            count: 0.0,
            byte_length: 0.0,
            updated_at: None,
        });
    }
    downloaded_font_cache_summary(storage)
}

/// `clearDownloadedFontCache()`: nothing in the browser.
pub fn clear_downloaded_font_cache_for(
    is_desktop: bool,
    storage: &mut dyn CacheStorage,
) -> Result<(), String> {
    if !is_desktop {
        return Ok(());
    }
    clear_downloaded_font_cache(storage)
}

/// `localFontAccessState()`: the desktop app grants access; the browser reports what its font
/// manager found (`fontManager.localAccessState()`, passed in).
pub fn local_font_access_state(is_desktop: bool, browser_state: &str) -> &'static str {
    if is_desktop {
        "granted"
    } else if matches!(browser_state, "granted" | "prompt" | "denied") {
        match browser_state {
            "granted" => "granted",
            "denied" => "denied",
            _ => "prompt",
        }
    } else {
        "prompt"
    }
}

/// `preloadFonts()`: on the desktop the installed families are listed ahead; in the browser the
/// web font families preload when online fonts are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreloadFonts {
    ListHostFonts,
    PreloadWebFontFamilies,
    Nothing,
}

pub fn preload_fonts(is_desktop: bool, online_fonts_enabled: bool) -> PreloadFonts {
    if is_desktop {
        PreloadFonts::ListHostFonts
    } else if online_fonts_enabled {
        PreloadFonts::PreloadWebFontFamilies
    } else {
        PreloadFonts::Nothing
    }
}

/// The bundled font files and the HarfBuzz subsetter, by the key the font manager asks for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BundledFonts {
    /// `BUNDLED_FONT_URLS`: file name to emitted URL.
    pub urls: Vec<(String, String)>,
    /// `harfBuzzSubset`: the subsetter's URL.
    pub harfbuzz_subset: String,
}

/// `installBundledFonts()`'s locator: the emitted URL of a bundled file, else `/{file}`.
pub fn bundled_font_locator(urls: &[(String, String)], file: &str) -> String {
    urls.iter()
        .find(|(name, _)| name == file)
        .map_or_else(|| format!("/{file}"), |(_, url)| url.clone())
}

/// The interface font, as `app.css` names it, and the weights its variable files cover.
pub const INTERFACE_FONT_FAMILY: &str = "Inter";
pub const INTERFACE_FONT_WEIGHTS: &str = "100 900";

/// The interface font faces the page registers at start (`registerInterfaceFont`): the variable
/// normal and italic files, for every weight. `None` in a document-less host.
pub fn interface_font_faces(urls: &[(String, String)]) -> Vec<(String, String, String)> {
    let find = |file: &str| {
        urls.iter()
            .find(|(name, _)| name == file)
            .map(|(_, url)| url.clone())
            .unwrap_or_default()
    };
    vec![
        (
            find("InterVariable.ttf"),
            "normal".to_owned(),
            INTERFACE_FONT_WEIGHTS.to_owned(),
        ),
        (
            find("InterVariable-Italic.ttf"),
            "italic".to_owned(),
            INTERFACE_FONT_WEIGHTS.to_owned(),
        ),
    ]
}

/// The font manager hooks the desktop configures once (`configureTauriFontCache`): the fields it
/// sets, so the UI can apply them in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FontCacheConfiguration {
    pub configured: bool,
}

impl FontCacheConfiguration {
    /// The first call on the desktop configures; later ones do nothing.
    pub fn configure(&mut self, is_desktop: bool) -> bool {
        if self.configured || !is_desktop {
            return false;
        }
        self.configured = true;
        true
    }
}
