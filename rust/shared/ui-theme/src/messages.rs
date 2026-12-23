//! The UI string catalog: the English message defaults of the Vue SDK's namespaces, the app's
//! notification defaults and every translated locale, exactly as `packages/vue/src/i18n` and
//! `src/app/i18n/notifications` hold them.

use serde_json::{Map, Value, json};

/// One default message: plain text, a `params()` template, or a `count()` message with its
/// plural forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageValue {
    Text(&'static str),
    Params(&'static str),
    Count(&'static [(&'static str, &'static str)]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageDef {
    pub key: &'static str,
    pub value: MessageValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageNamespace {
    pub name: &'static str,
    pub messages: &'static [MessageDef],
}

/// One translation: plain text, or the locale's plural forms of a `count()` message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Translation {
    Text(&'static str),
    Plural(&'static [(&'static str, &'static str)]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocaleNamespace {
    pub locale: &'static str,
    pub namespace: &'static str,
    pub messages: &'static [(&'static str, Translation)],
}

/// The namespace the app's notification strings are stored under in the locale catalogs.
pub const NOTIFICATIONS_NAMESPACE: &str = "notifications";

/// The English defaults of a namespace.
pub fn message_namespace(name: &str) -> Option<&'static MessageNamespace> {
    crate::strings_data::MESSAGES
        .iter()
        .find(|namespace| namespace.name == name)
}

/// The English default of one message (`namespace` is a `messageDefaults` namespace, or
/// `notifications` for the app's notification defaults).
pub fn message(namespace: &str, key: &str) -> Option<&'static MessageValue> {
    if namespace == NOTIFICATIONS_NAMESPACE {
        return notification(key);
    }
    message_namespace(namespace)?
        .messages
        .iter()
        .find(|message| message.key == key)
        .map(|message| &message.value)
}

/// The English default of one notification message.
pub fn notification(key: &str) -> Option<&'static MessageValue> {
    crate::strings_data::NOTIFICATIONS
        .iter()
        .find(|message| message.key == key)
        .map(|message| &message.value)
}

/// A translated message: `locale` is a `TRANSLATED_LOCALES` code; the namespace `notifications`
/// is the app's notification catalog, `native` the native app's own texts, the rest are the Vue
/// SDK's namespaces.
pub fn translation(locale: &str, namespace: &str, key: &str) -> Option<&'static Translation> {
    if namespace == crate::native_messages::NAMESPACE {
        return crate::native_messages::native_message(key)?.translation(locale);
    }
    crate::locales_data::LOCALE_MESSAGES
        .iter()
        .find(|catalog| catalog.locale == locale && catalog.namespace == namespace)?
        .messages
        .iter()
        .find(|(candidate, _)| *candidate == key)
        .map(|(_, value)| value)
}

fn message_value(value: &MessageValue) -> Value {
    match value {
        MessageValue::Text(text) => json!({ "kind": "text", "text": text }),
        MessageValue::Params(template) => json!({ "kind": "params", "template": template }),
        MessageValue::Count(forms) => {
            let mut object = Map::new();
            for (form, text) in *forms {
                object.insert((*form).to_string(), Value::String((*text).to_string()));
            }
            json!({ "kind": "count", "forms": Value::Object(object) })
        }
    }
}

fn translation_value(value: &Translation) -> Value {
    match value {
        Translation::Text(text) => json!({ "kind": "text", "text": text }),
        Translation::Plural(forms) => {
            let mut object = Map::new();
            for (form, text) in *forms {
                object.insert((*form).to_string(), Value::String((*text).to_string()));
            }
            json!({ "kind": "plural", "forms": Value::Object(object) })
        }
    }
}

/// The whole catalog as the canonical JSON document the parity script compares with the TS
/// sources: `defaults`, `notifications`, `locales` and `localeInfo`.
pub fn strings_document() -> Value {
    let mut defaults = Map::new();
    for namespace in crate::strings_data::MESSAGES {
        let mut messages = Map::new();
        for message in namespace.messages {
            messages.insert(message.key.to_string(), message_value(&message.value));
        }
        defaults.insert(namespace.name.to_string(), Value::Object(messages));
    }
    let mut notifications = Map::new();
    for message in crate::strings_data::NOTIFICATIONS {
        notifications.insert(message.key.to_string(), message_value(&message.value));
    }
    let mut locales = Map::new();
    for catalog in crate::locales_data::LOCALE_MESSAGES {
        let locale = locales
            .entry(catalog.locale.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(locale) = locale.as_object_mut() else {
            continue;
        };
        let namespace = locale
            .entry(catalog.namespace.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(namespace) = namespace.as_object_mut() else {
            continue;
        };
        for (key, value) in catalog.messages {
            namespace.insert((*key).to_string(), translation_value(value));
        }
    }
    let mut dir_names = Map::new();
    let mut labels = Map::new();
    for code in crate::locale::AVAILABLE_LOCALES {
        if let Some(label) = crate::locale::locale_label(code) {
            labels.insert(code.to_string(), Value::String(label.to_string()));
        }
    }
    for code in crate::locale::TRANSLATED_LOCALES {
        if let Some(dir) = crate::locale::locale_dir_name(code) {
            dir_names.insert(code.to_string(), Value::String(dir.to_string()));
        }
    }
    json!({
        "defaults": Value::Object(defaults),
        "notifications": Value::Object(notifications),
        "locales": Value::Object(locales),
        "localeInfo": {
            "availableLocales": crate::locale::AVAILABLE_LOCALES,
            "translatedLocales": crate::locale::TRANSLATED_LOCALES,
            "localeDirNames": Value::Object(dir_names),
            "localeLabels": Value::Object(labels),
            "localeStorageKey": crate::locale::LOCALE_STORAGE_KEY,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_translations_resolve() {
        assert_eq!(
            message("common", "cancel"),
            Some(&MessageValue::Text("Cancel"))
        );
        assert_eq!(
            message("panels", "missingLibraryUsage"),
            Some(&MessageValue::Params("{assets} · {instances}"))
        );
        assert!(matches!(
            message("panels", "missingLibraryAssets"),
            Some(MessageValue::Count(forms)) if forms.len() == 2
        ));
        assert_eq!(
            message("notifications", "linkCopied"),
            Some(&MessageValue::Text("Link copied to clipboard."))
        );
        assert_eq!(
            translation("id", "common", "cancel"),
            Some(&Translation::Text("Batal"))
        );
        assert_eq!(
            translation("ru", "notifications", "layersCount"),
            Some(&Translation::Plural(&[
                ("one", "{count} слой"),
                ("few", "{count} слоя"),
                ("many", "{count} слоёв")
            ]))
        );
        assert_eq!(translation("en", "common", "cancel"), None);
    }
}
