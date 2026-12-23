//! The Fonts page: whether missing fonts are downloaded, and from which services.

use app_editor_extras::fonts::index::{
    FontProviderSettings, default_provider_settings, font_providers_from_stored,
    online_font_providers, settings_json,
};
use core_font_host::ProviderId;

use super::{Group, kind, native, row};
use crate::SettingsRowData;
use crate::shell::Shell;

const ONLINE_FONTS_KEY: &str = "pairdraw:online-fonts-enabled";
const FONT_PROVIDERS_KEY: &str = "pairdraw:font-providers";

impl Shell {
    fn online_fonts_enabled(&self) -> bool {
        self.stored_switch(ONLINE_FONTS_KEY, true)
    }

    /// `fontProviderSettings`: every provider, the ones never set as they are by default.
    fn font_provider_settings(&self) -> FontProviderSettings {
        let stored = self.workspace.borrow().storage.get(FONT_PROVIDERS_KEY);
        stored
            .and_then(|stored| font_providers_from_stored(&stored))
            .unwrap_or_else(default_provider_settings)
    }

    /// The switches as the fonts follow them, for every window and every agent.
    pub(in crate::shell) fn apply_font_providers(&self) {
        let providers = online_font_providers(
            self.online_fonts_enabled(),
            &self.font_provider_settings(),
            true,
        );
        core_font_host::FontHost::choose_online_font_providers(&providers);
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
