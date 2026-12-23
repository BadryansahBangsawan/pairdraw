//! The words the window shows in the language in effect: `tr` for the texts Rust sends, and the
//! `Lang` global for the texts of the `.slint` files.

use std::cell::RefCell;
use std::collections::HashMap;

use slint::{ComponentHandle as _, Model as _, SharedString};
use ui_theme::locales_data::LOCALE_MESSAGES;
use ui_theme::messages::Translation;

use super::{Shell, apply_labels, locale};
use crate::{Lang, MainWindow};

type Texts = HashMap<(&'static str, &'static str), &'static str>;

thread_local! {
    /// The translated texts of the language in effect, by namespace and key; empty in English.
    static TEXTS: RefCell<Texts> = RefCell::new(Texts::new());
}

/// Reads the texts of `locale`, which `tr` answers with from here on.
pub(super) fn read_texts(locale: &str) {
    let texts = LOCALE_MESSAGES
        .iter()
        .filter(|catalog| catalog.locale == locale)
        .flat_map(|catalog| {
            catalog.messages.iter().filter_map(|(key, value)| {
                let text = match value {
                    Translation::Text(text) => text,
                    Translation::Plural(forms) => forms.first().map(|(_, text)| text)?,
                };
                Some(((catalog.namespace, *key), *text))
            })
        })
        .collect();
    TEXTS.with(|held| *held.borrow_mut() = texts);
}

/// `namespace.key` in the language in effect, else `english`. A message with `{name}` slots keeps
/// them.
pub(crate) fn tr(namespace: &str, key: &str, english: &'static str) -> &'static str {
    translated(namespace, key).unwrap_or(english)
}

fn translated(namespace: &str, key: &str) -> Option<&'static str> {
    TEXTS.with(|texts| {
        // The keys are `'static`, so a borrowed pair needs the shorter lifetime.
        let texts: &HashMap<(&str, &str), &'static str> = &texts.borrow();
        texts.get(&(namespace, key)).copied()
    })
}

/// A `count()` message in the language in effect, else `one` or `many` with its `{count}`.
pub(crate) fn tr_count(namespace: &str, key: &str, count: usize, one: &str, many: &str) -> String {
    let translated = (locale() != "en")
        .then(|| app_design_extras::text::ui_count(namespace, key, &locale(), count as f64))
        .flatten();
    translated.unwrap_or_else(|| {
        if count == 1 { one } else { many }.replace("{count}", &count.to_string())
    })
}

/// Puts `values` into the `{name}` slots of `template`, in one pass: a value that holds a slot of
/// its own stays as it is.
pub(crate) fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        filled.push_str(&rest[..open]);
        rest = &rest[open..];
        let slot = rest.find('}').and_then(|close| {
            let name = &rest[1..close];
            let (_, value) = values.iter().find(|(held, _)| *held == name)?;
            Some((close, *value))
        });
        let (taken, text) = slot.map_or((1, "{"), |(close, value)| (close + 1, value));
        filled.push_str(text);
        rest = &rest[taken..];
    }
    filled.push_str(rest);
    filled
}

/// Gives `window`'s `Lang` the language in effect. Its `revision` is what every text of the
/// `.slint` files follows; 0 is English, which asks Rust for nothing.
pub(super) fn apply(window: &MainWindow) {
    let lang = window.global::<Lang>();
    lang.on_message(
        |namespace: SharedString, key: SharedString, english: SharedString, _| {
            translated(&namespace, &key).map_or(english, SharedString::from)
        },
    );
    lang.on_counted(
        |namespace: SharedString, key: SharedString, count, english: SharedString, _| {
            app_design_extras::text::ui_count(&namespace, &key, &locale(), f64::from(count))
                .map_or(english, SharedString::from)
        },
    );
    lang.on_fill(|template: SharedString, slots| {
        let slots: Vec<SharedString> = slots.iter().collect();
        let values: Vec<(&str, &str)> = slots
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[name, value]| (name.as_str(), value.as_str()))
            .collect();
        fill(&template, &values).into()
    });
    let locale = locale();
    let at = app_documents::preferences::AVAILABLE_LOCALES
        .iter()
        .position(|code| *code == locale);
    lang.set_revision(at.map_or(0, |at| at as i32));
}

impl Shell {
    /// The language changed: every label, and what Rust writes into the views.
    pub(super) fn follow_language(&mut self) {
        if let Some(window) = self.window() {
            apply_labels(&window);
        }
        self.refresh_workspace();
        self.refresh_panels(true);
        self.refresh_sh_zoom();
        self.refresh_sh_shortcuts();
        self.refresh_sh_fonts();
        self.refresh_sh_diagnostics();
        self.refresh_settings();
        self.refresh_fonts();
        self.refresh_ui5();
        self.refresh_variables();
        self.refresh_icons();
        self.refresh_import_prompt();
        self.refresh_photo_picker();
        self.refresh_recovery_dialog();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_filled_in_one_pass() {
        let filled = fill("{a} of {b}, {c}", &[("a", "{b}"), ("b", "2")]);
        assert_eq!(filled, "{b} of 2, {c}");
    }

    #[test]
    fn texts_follow_the_language() {
        crate::shell::set_locale("id");
        assert_eq!(tr("common", "cancel", "Cancel"), "Batal");
        assert_eq!(tr("common", "no-such-key", "Cancel"), "Cancel");
        crate::shell::set_locale("en");
        assert_eq!(tr("common", "cancel", "Cancel"), "Cancel");
    }
}
