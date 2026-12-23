//! The controls of a headless window by their English names, whatever language it shows: the shot
//! states and their tests name them that way.

use app_documents::preferences::AVAILABLE_LOCALES;
use i_slint_backend_testing::ElementHandle;
use slint::ComponentHandle as _;
use ui_theme::messages::{MessageValue, Translation};

use crate::{Lang, MainWindow};

/// `label` and what the window may show for it: a shot names its controls in English.
pub fn said(window: &MainWindow, label: &str) -> Vec<String> {
    let mut said = vec![label.to_owned()];
    let at = usize::try_from(window.global::<Lang>().get_revision()).unwrap_or(0);
    if at == 0 {
        return said;
    }
    // A label with a name in it (`Edit {name}`) keeps the name.
    let translated = |english: &str, text: &str| {
        let Some((before, rest)) = english.split_once('{') else {
            return (english == label).then(|| text.to_owned());
        };
        let (slot, after) = rest.split_once('}')?;
        let value = label.strip_prefix(before)?.strip_suffix(after)?;
        Some(text.replace(&format!("{{{slot}}}"), value))
    };
    for namespace in ui_theme::strings_data::MESSAGES {
        for message in namespace.messages {
            if let MessageValue::Text(english) | MessageValue::Params(english) = message.value
                && let Some(Translation::Text(text)) = ui_theme::messages::translation(
                    AVAILABLE_LOCALES[at],
                    namespace.name,
                    message.key,
                )
                && let Some(text) = translated(english, text)
                && !said.contains(&text)
            {
                said.push(text);
            }
        }
    }
    said
}

/// The controls with this label, given in English, in the language the window shows.
pub fn labelled(window: &MainWindow, label: &str) -> std::vec::IntoIter<ElementHandle> {
    let found: Vec<ElementHandle> = said(window, label)
        .iter()
        .flat_map(|label| ElementHandle::find_by_accessible_label(window, label))
        .collect();
    found.into_iter()
}
