//! The Fonts page: whether missing fonts are downloaded, and from which services.

use app_editor_extras::fonts::index::{
    FontProviderSettings, default_provider_settings, font_providers_from_stored,
    online_font_providers, settings_json,
};
use core_font_host::ProviderId;

use super::{Group, kind, native, row};
use crate::SettingsRowData;
use crate::shell::Shell;
use crate::storage::LocalStorage;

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
        vec![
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
        ]
    }

    pub(super) fn fonts_press(&mut self, id: &str) {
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
