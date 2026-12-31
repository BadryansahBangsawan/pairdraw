//! A number typed beside the choices of a list, as the web app's `PresetNumberField`: "Custom…" in
//! the list, or a stored value that is none of the choices, shows the field. What is typed applies
//! on Enter and on leaving it; a number outside the limits is refused and the old value stays.

use std::collections::{HashMap, HashSet};

use super::{Choices, Shell, fill, number, tr};
use crate::SettingsRowData;
use crate::shell::dates;

/// The value of the choice that shows the field.
pub(super) const CUSTOM: &str = "custom";

struct Limits {
    min: f64,
    max: f64,
    whole: bool,
}

/// The lists that take a typed number too, with the limits of the web app's schemas.
fn limits(id: &str) -> Option<Limits> {
    let (min, max, whole) = match id {
        "files.recentLimit" => (
            app_documents::recent::RECENT_FILES_LIMIT_MIN as f64,
            app_documents::recent::RECENT_FILES_LIMIT_MAX as f64,
            true,
        ),
        "editing.nudge.small" | "editing.nudge.large" => (0.1, 1000.0, false),
        "log.keep" => (50.0, 20_000.0, true),
        _ => return None,
    };
    Some(Limits { min, max, whole })
}

#[derive(Default)]
pub(super) struct Typed {
    /// The lists "Custom…" was chosen in.
    asked: HashSet<String>,
    /// What stands in a field and is not the stored value, and whether it was refused.
    drafts: HashMap<String, (String, bool)>,
}

/// `text` as a number. A comma is the decimal mark only where the language writes it so; nothing
/// that groups thousands, and nothing but digits, is read.
fn read(text: &str, locale: &str) -> Option<f64> {
    let mut text = text.trim().to_owned();
    if dates::decimal(".", locale) == "," && text.matches(',').count() == 1 && !text.contains('.') {
        text = text.replace(',', ".");
    }
    if !text
        .chars()
        .all(|c| c.is_ascii_digit() || ".+-eE".contains(c))
    {
        return None;
    }
    text.parse().ok().filter(|value: &f64| value.is_finite())
}

fn custom_label(id: &str) -> &'static str {
    match id {
        "files.recentLimit" => tr("settings", "recentFilesLimitCustom", "Custom…"),
        "log.keep" => tr("diagnostics", "retentionCustom", "Custom…"),
        _ => tr("settings", "nudgeCustom", "Custom…"),
    }
}

fn refusal(id: &str, limits: &Limits) -> String {
    let message = match id {
        "files.recentLimit" => tr(
            "settings",
            "recentFilesLimitRange",
            "Enter a whole number from {min} to {max}.",
        ),
        "log.keep" => tr(
            "diagnostics",
            "retentionRange",
            "Enter a whole number from {min} to {max}.",
        ),
        _ => tr(
            "settings",
            "nudgeRange",
            "Enter a number from {min} to {max}.",
        ),
    };
    fill(
        message,
        &[("min", &number(limits.min)), ("max", &number(limits.max))],
    )
}

impl Shell {
    fn stored_number(&self, id: &str) -> Option<f64> {
        if id == "log.keep" {
            Some(self.log_keeps() as f64)
        } else {
            self.preference(id).and_then(|value| value.as_f64())
        }
    }

    fn shows_field(&self, id: &str, choices: &Choices) -> bool {
        self.settings.typed.asked.contains(id)
            || !choices
                .options
                .iter()
                .any(|(value, _)| *value == choices.current)
    }

    /// Adds "Custom…" to the choices of a number, in effect while the field is shown.
    pub(super) fn with_custom(&self, id: &str, mut choices: Choices) -> Choices {
        if limits(id).is_none() {
            return choices;
        }
        let shown = self.shows_field(id, &choices);
        choices
            .options
            .push((CUSTOM.to_owned(), custom_label(id).to_owned()));
        if shown {
            choices.current = CUSTOM.to_owned();
        }
        choices
    }

    /// The field of a row whose list is at "Custom…".
    pub(super) fn with_field(
        &self,
        id: &str,
        choices: &Choices,
        mut row: SettingsRowData,
    ) -> SettingsRowData {
        let Some(limits) = limits(id) else { return row };
        if choices.current != CUSTOM {
            return row;
        }
        let stored = self.stored_number(id).map(number).unwrap_or_default();
        let draft = self.settings.typed.drafts.get(id);
        row.typed = true;
        row.typed_name = format!("{}: {}", choices.label, custom_label(id)).into();
        row.typed_text = draft.map_or(stored.as_str(), |(text, _)| text).into();
        row.typed_stored = stored.into();
        if draft.is_some_and(|(_, refused)| *refused) {
            row.typed_error = refusal(id, &limits).into();
        }
        row
    }

    /// Whether `id` takes a typed number and "Custom…" was chosen: the field comes, with the caret.
    pub(super) fn choose_custom(&mut self, id: &str, value: &str) -> bool {
        if limits(id).is_none() {
            return false;
        }
        if value != CUSTOM {
            self.forget_typed(id);
            return false;
        }
        self.settings.typed.asked.insert(id.to_owned());
        self.refresh_settings();
        self.focus_settings_row(&format!("typed:{id}"));
        true
    }

    pub(super) fn forget_typed(&mut self, id: &str) {
        self.settings.typed.asked.remove(id);
        self.settings.typed.drafts.remove(id);
    }

    pub(super) fn typed_edited(&mut self, id: &str, text: &str) {
        let refused = self
            .settings
            .typed
            .drafts
            .get(id)
            .is_some_and(|(_, refused)| *refused);
        self.settings
            .typed
            .drafts
            .insert(id.to_owned(), (text.to_owned(), refused));
    }

    /// Escape in a field: the stored number again.
    pub(super) fn typed_cancelled(&mut self, id: &str) {
        self.settings.typed.drafts.remove(id);
        self.refresh_settings();
    }

    /// Stores what was typed, or says why not. Enter, leaving the field, and whatever else is done
    /// in Settings come here, so a number is not lost to a press that moves no focus.
    pub(in crate::shell) fn apply_typed(&mut self) {
        if self.settings.typed.drafts.is_empty() {
            return;
        }
        let locale = crate::shell::locale();
        let ids: Vec<String> = self.settings.typed.drafts.keys().cloned().collect();
        for id in ids {
            let Some(limits) = limits(&id) else { continue };
            let Some((text, _)) = self.settings.typed.drafts.get(&id).cloned() else {
                continue;
            };
            let value = read(&text, &locale).filter(|value| {
                *value >= limits.min
                    && *value <= limits.max
                    && (!limits.whole || value.fract() == 0.0)
            });
            match value {
                Some(value) => {
                    self.settings.typed.drafts.remove(&id);
                    if self.stored_number(&id) != Some(value) {
                        // Stored as a choice of the list is; a number that is one of them leaves the field.
                        self.settings_choose(&id, &value.to_string());
                    }
                }
                None => {
                    self.settings.typed.drafts.insert(id, (text, true));
                }
            }
        }
        self.refresh_settings();
    }

    /// The window goes to another page or closes: the fields go, and what they held is applied or
    /// dropped as refused.
    pub(super) fn leave_typed(&mut self) {
        self.apply_typed();
        self.settings.typed = Typed::default();
    }
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn a_comma_is_a_decimal_only_where_the_language_writes_it() {
        assert_eq!(read("2,5", "id"), Some(2.5));
        assert_eq!(read(" 2.5 ", "id"), Some(2.5));
        assert_eq!(read("2,5", "en"), None);
        assert_eq!(read("1,000", "en"), None);
        for text in ["", "abc", "1,2,3", "1.000,5", "inf", "NaN", "5px"] {
            assert_eq!(read(text, "de"), None, "{text}");
        }
    }
}
