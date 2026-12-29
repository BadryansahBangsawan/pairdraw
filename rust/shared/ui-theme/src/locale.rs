//! `packages/vue/src/i18n/locale.ts`: the supported UI locales and how a browser language list
//! resolves to one of them. The likely-subtags lookup covers the ten supported languages and
//! `und`; JS `Intl.Locale(...).maximize()` supplies the script.

/// `AVAILABLE_LOCALES`.
pub const AVAILABLE_LOCALES: [&str; 10] = [
    "en", "de", "es", "fr", "id", "it", "ja", "pl", "ru", "zh-CN",
];

/// `TRANSLATED_LOCALES`.
pub const TRANSLATED_LOCALES: [&str; 9] = ["de", "es", "fr", "id", "it", "ja", "pl", "ru", "zh-CN"];

/// `LOCALE_STORAGE_KEY` of the web app. This app keeps its language under
/// `app_documents::preferences::LOCALE_STORAGE_KEY`; `takeover` brings the web app's there.
pub const LOCALE_STORAGE_KEY: &str = "pairdraw-locale";

/// `LOCALE_DIR_NAMES`: the folder name under `locales/` for a locale code.
pub fn locale_dir_name(code: &str) -> Option<&'static str> {
    match code {
        "de" => Some("de"),
        "es" => Some("es"),
        "fr" => Some("fr"),
        "id" => Some("id"),
        "it" => Some("it"),
        "ja" => Some("ja"),
        "pl" => Some("pl"),
        "ru" => Some("ru"),
        "zh-CN" => Some("zh-cn"),
        _ => None,
    }
}

/// `LOCALE_LABELS`: a locale's own name.
pub fn locale_label(code: &str) -> Option<&'static str> {
    match code {
        "en" => Some("English"),
        "de" => Some("Deutsch"),
        "es" => Some("Español"),
        "fr" => Some("Français"),
        "id" => Some("Bahasa Indonesia"),
        "it" => Some("Italiano"),
        "ja" => Some("日本語"),
        "pl" => Some("Polski"),
        "ru" => Some("Русский"),
        "zh-CN" => Some("中文（简体）"),
        _ => None,
    }
}

/// A tag parsed the way `Intl.Locale` accepts it: language, optional script, region, variants
/// and extension subtags. Rejects malformed tags (`en_US`, `zh-yue`, grandfathered forms).
struct ParsedTag {
    language: String,
    script: Option<String>,
    region: Option<String>,
}

fn parse_tag(tag: &str) -> Option<ParsedTag> {
    if tag.is_empty() || !tag.is_ascii() {
        return None;
    }
    let subtags: Vec<&str> = tag.split('-').collect();
    if subtags.iter().any(|part| part.is_empty()) {
        return None;
    }
    let language = subtags[0].to_ascii_lowercase();
    let alpha = |s: &str| s.chars().all(|c| c.is_ascii_alphabetic());
    let alnum = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric());
    if !(language.len() >= 2 && language.len() <= 8 && alpha(&language) && language.len() != 4) {
        return None;
    }
    let mut index = 1;
    let mut script = None;
    let mut region = None;
    let next = subtags.get(index).copied();
    if let Some(part) = next
        && part.len() == 4
        && alpha(part)
    {
        let mut chars = part.chars();
        let first = chars.next().map(|c| c.to_ascii_uppercase()).unwrap_or('A');
        script = Some(format!("{first}{}", chars.as_str().to_ascii_lowercase()));
        index += 1;
    }
    let next = subtags.get(index).copied();
    if let Some(part) = next
        && ((part.len() == 2 && alpha(part))
            || (part.len() == 3 && part.chars().all(|c| c.is_ascii_digit())))
    {
        region = Some(part.to_ascii_uppercase());
        index += 1;
    }
    // Variants (5-8 alphanumeric, or 4 starting with a digit), then extensions (a singleton
    // followed by 2-8 alphanumeric subtags), then private use (x followed by 1-8 subtags).
    while index < subtags.len() {
        let part = subtags[index];
        index += 1;
        if !alnum(part) {
            return None;
        }
        if part.len() >= 5 && part.len() <= 8 {
            continue;
        }
        if part.len() == 4 && part.as_bytes()[0].is_ascii_digit() {
            continue;
        }
        if part.len() == 1 {
            let mut count = 0;
            while index < subtags.len() {
                let ext = subtags[index];
                if !alnum(ext) || ext.is_empty() || ext.len() > 8 {
                    return None;
                }
                index += 1;
                count += 1;
            }
            if count == 0 {
                return None;
            }
            continue;
        }
        return None;
    }
    Some(ParsedTag {
        language,
        script,
        region,
    })
}

/// The likely script of a language, or `None` where `maximize()` leaves it out (unknown or
/// several-script languages without a region hint, as for `xx` or `cmn`).
fn likely_script(language: &str, region: Option<&str>) -> Option<&'static str> {
    match language {
        "zh" => Some(match region {
            Some("TW" | "HK" | "MO") => "Hant",
            _ => "Hans",
        }),
        "ja" => Some("Jpan"),
        "ru" => Some("Cyrl"),
        "en" | "de" | "es" | "fr" | "id" | "it" | "pl" => Some("Latn"),
        _ => None,
    }
}

/// `languageScript(tag)`: `${language}-${script ?? ''}` of `new Intl.Locale(tag).maximize()`,
/// or `None` when `Intl.Locale` throws.
fn language_script(tag: &str) -> Option<String> {
    let ParsedTag {
        language,
        script,
        region,
    } = parse_tag(tag)?;
    // `und` takes its language and script from the region's likely subtags.
    let (language, script) = match language.as_str() {
        "und" => {
            let (lang, script) = match region.as_deref() {
                Some("CN" | "SG") => ("zh", "Hans"),
                Some("TW" | "HK" | "MO") => ("zh", "Hant"),
                Some("JP") => ("ja", "Jpan"),
                Some("RU") => ("ru", "Cyrl"),
                Some("DE" | "AT" | "CH") => ("de", "Latn"),
                Some("ES" | "MX" | "AR") => ("es", "Latn"),
                Some("FR" | "BE") => ("fr", "Latn"),
                Some("ID") => ("id", "Latn"),
                Some("IT") => ("it", "Latn"),
                Some("PL") => ("pl", "Latn"),
                _ => ("en", "Latn"),
            };
            (lang.to_string(), Some(script.to_string()))
        }
        // Deprecated language aliases `maximize()` canonicalizes.
        "in" => ("id".to_string(), script.or(Some("Latn".to_string()))),
        // Node's ICU canonicalizes Mandarin Chinese to zh.
        "cmn" => ("zh".to_string(), script.or(Some("Hans".to_string()))),
        "iw" => ("he".to_string(), script.or(Some("Hebr".to_string()))),
        "ji" => ("yi".to_string(), script.or(Some("Hebr".to_string()))),
        other => {
            let script =
                script.or_else(|| likely_script(other, region.as_deref()).map(str::to_string));
            (other.to_string(), script)
        }
    };
    Some(match script {
        Some(script) => format!("{language}-{script}"),
        None => format!("{language}-"),
    })
}

/// `resolveBrowserLocale(languages)`: the first browser language with a locale, matching the
/// same tag or the same language in the same script; `en` when none does.
pub fn resolve_browser_locale<S: AsRef<str>>(languages: &[S]) -> &'static str {
    for language in languages {
        let language = language.as_ref();
        let lower = language.to_lowercase();
        if let Some(code) = AVAILABLE_LOCALES
            .iter()
            .find(|code| code.to_lowercase() == lower)
        {
            return code;
        }
        let Some(script) = language_script(language) else {
            continue;
        };
        if let Some(code) = AVAILABLE_LOCALES
            .iter()
            .find(|code| language_script(code).as_deref() == Some(script.as_str()))
        {
            return code;
        }
    }
    "en"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_languages_resolve_like_intl() {
        assert_eq!(resolve_browser_locale(&["zh-TW", "en"]), "en");
        assert_eq!(resolve_browser_locale(&["zh", "en"]), "zh-CN");
        assert_eq!(resolve_browser_locale(&["zh-SG"]), "zh-CN");
        assert_eq!(resolve_browser_locale(&["zh-Hant"]), "en");
        assert_eq!(resolve_browser_locale(&["en-GB", "id-ID"]), "en");
        assert_eq!(resolve_browser_locale(&["id-ID"]), "id");
        assert_eq!(resolve_browser_locale(&["in"]), "id");
        assert_eq!(resolve_browser_locale(&["ja-JP"]), "ja");
        assert_eq!(resolve_browser_locale(&["und-CN"]), "zh-CN");
        assert_eq!(
            resolve_browser_locale(&["xx", "not a locale", "fr-CA"]),
            "fr"
        );
        assert_eq!(resolve_browser_locale::<String>(&[]), "en");
    }
}
