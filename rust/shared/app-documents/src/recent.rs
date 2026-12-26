//! Recent documents kept for Home and the New file tab (`src/app/recent-files`).
//!
//! Pure rules are proven through `rust/app-documents-rs`; persistence is the caller's job.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const RECENT_DOCUMENTS_STORAGE_KEY: &str = "pairdraw:recent-documents";
pub const RECENT_FILES_SORT_STORAGE_KEY: &str = "pairdraw:home-files-sort";
pub const DEFAULT_RECENT_FILES_LIMIT: i64 = 10;
pub const RECENT_FILES_LIMIT_MIN: i64 = 1;
pub const RECENT_FILES_LIMIT_MAX: i64 = 1000;
pub const RECENT_FILES_SORTS: [&str; 3] = ["last-used", "name", "created"];
pub const DEFAULT_RECENT_FILES_SORT: &str = "last-used";

/// A recently opened document: a local file, or a document kept by a storage provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum RecentDocument {
    #[serde(rename = "local", rename_all = "camelCase")]
    Local {
        id: String,
        path: String,
        name: String,
        updated_at: String,
        created_at: String,
    },
    #[serde(rename = "storage", rename_all = "camelCase")]
    Storage {
        id: String,
        provider_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        profile_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        container_id: Option<String>,
        document_id: String,
        name: String,
        updated_at: String,
        created_at: String,
    },
}

impl RecentDocument {
    pub fn id(&self) -> &str {
        match self {
            Self::Local { id, .. } | Self::Storage { id, .. } => id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Local { name, .. } | Self::Storage { name, .. } => name,
        }
    }

    pub fn updated_at(&self) -> &str {
        match self {
            Self::Local { updated_at, .. } | Self::Storage { updated_at, .. } => updated_at,
        }
    }

    pub fn created_at(&self) -> &str {
        match self {
            Self::Local { created_at, .. } | Self::Storage { created_at, .. } => created_at,
        }
    }

    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Local { path, .. } => Some(path),
            Self::Storage { .. } => None,
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Self::Local { .. } => {
                let mut map = Map::new();
                map.insert("id".into(), Value::String(self.id().into()));
                map.insert("kind".into(), Value::String("local".into()));
                map.insert(
                    "path".into(),
                    Value::String(self.path().unwrap_or_default().into()),
                );
                map.insert("name".into(), Value::String(self.name().into()));
                map.insert("updatedAt".into(), Value::String(self.updated_at().into()));
                map.insert("createdAt".into(), Value::String(self.created_at().into()));
                Value::Object(map)
            }
            Self::Storage {
                id,
                provider_id,
                profile_id,
                container_id,
                document_id,
                name,
                updated_at,
                created_at,
            } => {
                let mut map = Map::new();
                map.insert("id".into(), Value::String(id.clone()));
                map.insert("kind".into(), Value::String("storage".into()));
                map.insert("providerId".into(), Value::String(provider_id.clone()));
                if let Some(profile_id) = profile_id {
                    map.insert("profileId".into(), Value::String(profile_id.clone()));
                }
                if let Some(container_id) = container_id {
                    map.insert("containerId".into(), Value::String(container_id.clone()));
                }
                map.insert("documentId".into(), Value::String(document_id.clone()));
                map.insert("name".into(), Value::String(name.clone()));
                map.insert("updatedAt".into(), Value::String(updated_at.clone()));
                map.insert("createdAt".into(), Value::String(created_at.clone()));
                Value::Object(map)
            }
        }
    }

    /// `recentDocumentSchema`: unknown keys are dropped, a missing `createdAt` takes `updatedAt`,
    /// and an invalid entry is `None`.
    pub fn from_json(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let id = object.get("id")?.as_str()?.to_owned();
        let kind = object.get("kind")?.as_str()?;
        let name = object.get("name")?.as_str()?.to_owned();
        let updated_at = object.get("updatedAt")?.as_str()?.to_owned();
        let created_at = match object.get("createdAt") {
            Some(Value::String(text)) => text.clone(),
            Some(_) => return None,
            None => updated_at.clone(),
        };
        match kind {
            "local" => Some(Self::Local {
                id,
                path: object.get("path")?.as_str()?.to_owned(),
                name,
                updated_at,
                created_at,
            }),
            "storage" => {
                let provider_id = object.get("providerId")?.as_str()?.to_owned();
                let document_id = object.get("documentId")?.as_str()?.to_owned();
                let profile_id = match object.get("profileId") {
                    Some(Value::String(text)) => Some(text.clone()),
                    Some(_) => return None,
                    None => None,
                };
                let container_id = match object.get("containerId") {
                    Some(Value::String(text)) => Some(text.clone()),
                    Some(_) => return None,
                    None => None,
                };
                Some(Self::Storage {
                    id,
                    provider_id,
                    profile_id,
                    container_id,
                    document_id,
                    name,
                    updated_at,
                    created_at,
                })
            }
            _ => None,
        }
    }
}

/// `readStoredRecentDocuments`: invalid JSON or a non-array is an empty list; each unreadable
/// entry is dropped instead of emptying the list.
pub fn read_stored_recent_documents(raw: &str) -> Vec<RecentDocument> {
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Value::Array(entries) = value else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(RecentDocument::from_json)
        .collect()
}

/// `resolveRecentFilesLimit`: an integer from 1 to 1000, otherwise the default of 10.
pub fn resolve_recent_files_limit(value: Option<&Value>) -> i64 {
    let Some(value) = value else {
        return DEFAULT_RECENT_FILES_LIMIT;
    };
    let Some(number) = value.as_f64() else {
        return DEFAULT_RECENT_FILES_LIMIT;
    };
    if number.fract() != 0.0
        || !(number >= RECENT_FILES_LIMIT_MIN as f64 && number <= RECENT_FILES_LIMIT_MAX as f64)
    {
        return DEFAULT_RECENT_FILES_LIMIT;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checked integer in the 1..=1000 range"
    )]
    let limit = number as i64;
    limit
}

pub fn resolve_recent_files_limit_value(value: &Value) -> i64 {
    resolve_recent_files_limit(Some(value))
}

pub fn is_recent_files_sort(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|sort| RECENT_FILES_SORTS.contains(&sort))
}

fn time(value: &str) -> f64 {
    // Date.parse: ISO-8601 strings the app stores; anything else sorts as 0.
    match value.parse_iso_time_ms() {
        Some(ms) if ms.is_finite() => ms,
        _ => 0.0,
    }
}

trait ParseJsDate {
    fn parse_iso_time_ms(&self) -> Option<f64>;
}

impl ParseJsDate for str {
    fn parse_iso_time_ms(&self) -> Option<f64> {
        // Enough for the ISO-8601 forms local files store (`new Date().toISOString()` and
        // user-supplied valid dates parsed by Date.parse).
        let text = self.trim();
        if text.is_empty() {
            return None;
        }
        let (date, rest) = match text.find(['T', ' ']) {
            Some(at) => (&text[..at], &text[at + 1..]),
            None => (text, ""),
        };
        let mut date_parts = date.split('-');
        let year: i32 = date_parts.next()?.parse().ok()?;
        let month: u32 = date_parts.next()?.parse().ok()?;
        let day: u32 = date_parts.next()?.parse().ok()?;
        if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        let (time_text, zone_text) = if rest.is_empty() {
            ("00:00:00", "Z")
        } else {
            match rest.find(['Z', 'z', '+', '-']) {
                Some(at) => (&rest[..at], &rest[at..]),
                None => (rest, ""),
            }
        };
        let mut clock = time_text.split(':');
        let hour: f64 = clock.next()?.parse().ok()?;
        let minute: f64 = clock.next().unwrap_or("0").parse().ok()?;
        let second: f64 = clock.next().unwrap_or("0").parse().ok()?;
        if !(0.0..24.0).contains(&hour)
            || !(0.0..60.0).contains(&minute)
            || !(0.0..60.0).contains(&second)
        {
            return None;
        }
        let offset_minutes = if zone_text.is_empty() || zone_text.eq_ignore_ascii_case("z") {
            0.0
        } else {
            let sign = if zone_text.starts_with('-') {
                -1.0
            } else {
                1.0
            };
            let zone = &zone_text[1..];
            let (hours, minutes) = match zone.find(':') {
                Some(at) => (&zone[..at], &zone[at + 1..]),
                None if zone.len() == 4 => (&zone[..2], &zone[2..]),
                None => (zone, "0"),
            };
            let hours: f64 = hours.parse().ok()?;
            let minutes: f64 = minutes.parse().ok()?;
            sign * (hours * 60.0 + minutes)
        };
        // Days since Unix epoch, Gregorian calendar (Howard Hinnant's civil-days algorithm).
        let y = i64::from(year);
        let m = i64::from(month);
        let d = i64::from(day);
        let y_adj = if m <= 2 { y - 1 } else { y };
        let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
        let yoe = y_adj - era * 400;
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        let ms =
            days as f64 * 86_400_000.0 + hour * 3_600_000.0 + minute * 60_000.0 + second * 1000.0
                - offset_minutes * 60_000.0;
        Some(ms)
    }
}

/// Intl.Collator(locale, { numeric: true, sensitivity: 'base' }).
fn collator(locale: &str) -> Option<icu_collator::CollatorBorrowed<'static>> {
    use icu_collator::CollatorPreferences;
    use icu_collator::options::{CollatorOptions, Strength};
    use icu_collator::preferences::CollationNumericOrdering;
    let parsed = if locale.is_empty() {
        icu_locale_core::Locale::try_from_str("und").ok()?
    } else {
        icu_locale_core::Locale::try_from_str(locale).ok()?
    };
    let mut prefs = CollatorPreferences::from(&parsed);
    prefs.numeric_ordering = Some(CollationNumericOrdering::True);
    let mut options = CollatorOptions::default();
    options.strength = Some(Strength::Primary);
    icu_collator::Collator::try_new(prefs, options).ok()
}

/// `text.toLocaleLowerCase(locale)`: the Turkish/Azeri dotted and dotless I rules; otherwise
/// Unicode default lowercasing.
pub fn locale_lowercase(text: &str, locale: &str) -> String {
    let language = locale
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if language == "tr" || language == "az" {
        let mut out = String::with_capacity(text.len());
        for ch in text.chars() {
            match ch {
                'I' => out.push('ı'),
                'İ' => out.push('i'),
                other => out.extend(other.to_lowercase()),
            }
        }
        return out;
    }
    text.to_lowercase()
}

/// `Intl` accepts a well-formed BCP 47 language tag; an empty string is the default locale.
pub fn validate_language_tag(locale: &str) -> Result<(), String> {
    icu_locale_core::Locale::try_from_str(locale)
        .map(|_| ())
        .map_err(|_| format!("Invalid language tag: {locale}"))
}

/// `new Date(ms).toISOString()` for a whole number of milliseconds since the Unix epoch.
pub fn iso_from_ms(ms: f64) -> String {
    let total = if ms.is_finite() { ms.round() as i64 } else { 0 };
    let days = total.div_euclid(86_400_000);
    let rem = total.rem_euclid(86_400_000);
    let hours = rem / 3_600_000;
    let minutes = (rem % 3_600_000) / 60_000;
    let seconds = (rem % 60_000) / 1000;
    let millis = rem % 1000;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{day:02}T{hours:02}:{minutes:02}:{seconds:02}.{millis:03}Z")
}

/// `Date.parse(value)` in milliseconds: invalid and missing dates sort as 0.
pub fn date_time_ms(value: &str) -> f64 {
    time(value)
}

/// `Intl.Collator(locale, { numeric: true, sensitivity: 'base' })` name order.
pub fn compare_names(left: &str, right: &str, locale: &str) -> Ordering {
    match collator(locale) {
        Some(collator) => collator.compare(left, right),
        None => left.cmp(right),
    }
}

/// `sortRecentDocuments`: names A to Z with numbers in numeric order, or newest first for
/// `last-used`/`created`; ties keep the input order.
pub fn sort_recent_documents(
    documents: &[RecentDocument],
    sort: &str,
    locale: &str,
) -> Vec<RecentDocument> {
    let mut sorted = documents.to_vec();
    if sort == "name" {
        let collator = collator(locale);
        sorted.sort_by(|left, right| match &collator {
            Some(collator) => collator.compare(left.name(), right.name()),
            None => left.name().cmp(right.name()),
        });
        return sorted;
    }
    let field = if sort == "created" {
        RecentDocument::created_at
    } else {
        RecentDocument::updated_at
    };
    sorted.sort_by(|left, right| {
        let delta = time(field(right)) - time(field(left));
        if delta > 0.0 {
            Ordering::Greater
        } else if delta < 0.0 {
            Ordering::Less
        } else {
            Ordering::Equal
        }
    });
    sorted
}

/// `matchingRecentFiles`: the documents whose name, path or stored id holds `query`, lowercased
/// in `locale` (the caller lowercases the query).
pub fn matching_recent_files(
    documents: &[RecentDocument],
    query: &str,
    locale: &str,
) -> Vec<RecentDocument> {
    if query.is_empty() {
        return documents.to_vec();
    }
    documents
        .iter()
        .filter(|document| {
            let haystack = format!(
                "{}\n{}",
                document.name(),
                match document {
                    RecentDocument::Local { path, .. } => path.clone(),
                    RecentDocument::Storage { document_id, .. } => document_id.clone(),
                }
            );
            locale_lowercase(&haystack, locale).contains(query)
        })
        .cloned()
        .collect()
}

pub fn local_document_id(path: &str) -> String {
    format!("local:{path}")
}

pub fn storage_document_id(provider_id: &str, profile_id: &str, document_id: &str) -> String {
    if profile_id == "default" {
        format!("storage:{provider_id}:{document_id}")
    } else {
        format!("storage:{provider_id}:{profile_id}:{document_id}")
    }
}

/// What stands between the folders of a path.
const SEPARATORS: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };

/// `fileName`: `basename(path) || path`.
pub fn file_name(path: &str) -> String {
    let trimmed = path.trim_end_matches(SEPARATORS);
    if trimmed.is_empty() {
        return path.to_owned();
    }
    match trimmed.rsplit(SEPARATORS).next() {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => path.to_owned(),
    }
}

/// Puts a document first, keeping the creation date of one already listed, capped to `limit`.
pub fn remember_recent(
    documents: &[RecentDocument],
    document: RecentDocument,
    limit: usize,
) -> Vec<RecentDocument> {
    let created_at = documents
        .iter()
        .find(|recent| recent.id() == document.id())
        .map(|recent| recent.created_at().to_owned())
        .unwrap_or_else(|| document.created_at().to_owned());
    let normalized: Vec<RecentDocument> = documents.iter().take(limit).cloned().collect();
    let first_id = document.id().to_owned();
    let mut next = vec![with_created_at(document, created_at)];
    next.extend(
        normalized
            .into_iter()
            .filter(|recent| recent.id() != first_id),
    );
    next.truncate(limit);
    next
}

fn with_created_at(document: RecentDocument, created_at: String) -> RecentDocument {
    match document {
        RecentDocument::Local {
            id,
            path,
            name,
            updated_at,
            ..
        } => RecentDocument::Local {
            id,
            path,
            name,
            updated_at,
            created_at,
        },
        RecentDocument::Storage {
            id,
            provider_id,
            profile_id,
            container_id,
            document_id,
            name,
            updated_at,
            ..
        } => RecentDocument::Storage {
            id,
            provider_id,
            profile_id,
            container_id,
            document_id,
            name,
            updated_at,
            created_at,
        },
    }
}

/// `rememberRecentFile`: name `basename(path) || path`, timestamp supplied by the caller (`now`).
pub fn remember_recent_file(
    documents: &[RecentDocument],
    limit: usize,
    path: &str,
    now: &str,
) -> Vec<RecentDocument> {
    let document = RecentDocument::Local {
        id: local_document_id(path),
        path: path.to_owned(),
        name: file_name(path),
        updated_at: now.to_owned(),
        created_at: now.to_owned(),
    };
    remember_recent(documents, document, limit)
}

/// `forgetRecentDocuments`: removes ids from the normalized (limited) list.
pub fn forget_recent_documents(
    documents: &[RecentDocument],
    limit: usize,
    ids: &[String],
) -> Vec<RecentDocument> {
    documents
        .iter()
        .take(limit)
        .filter(|document| !ids.contains(&document.id().to_owned()))
        .cloned()
        .collect()
}

pub fn forget_recent_file(
    documents: &[RecentDocument],
    limit: usize,
    path: &str,
) -> Vec<RecentDocument> {
    forget_recent_documents(documents, limit, &[local_document_id(path)])
}

/// `recentLocalFilePaths`: the local paths among the normalized recent documents.
pub fn recent_local_file_paths(documents: &[RecentDocument], limit: usize) -> Vec<String> {
    documents
        .iter()
        .take(limit)
        .filter_map(RecentDocument::path)
        .map(str::to_owned)
        .collect()
}

pub fn recent_local_file_at(
    documents: &[RecentDocument],
    limit: usize,
    index: usize,
) -> Option<String> {
    let paths = recent_local_file_paths(documents, limit);
    paths.get(index).cloned()
}

/// `isCancelledOpen`: an aborted open is not an error to report.
pub fn is_cancelled_open(error_name: &str) -> bool {
    error_name == "AbortError"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_stored_documents_and_drops_bad_entries() {
        let raw = json!([
            {"id":"local:/a","kind":"local","path":"/a","name":"a","updatedAt":"2026-01-01T00:00:00.000Z"},
            {"id":"x","kind":"bad"},
            {"id":"s","kind":"storage","providerId":"p","documentId":"d","name":"d","updatedAt":"2025-01-01T00:00:00.000Z","createdAt":"2024-01-01T00:00:00.000Z","extra":1}
        ])
        .to_string();
        let docs = read_stored_recent_documents(&raw);
        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].created_at(), "2026-01-01T00:00:00.000Z");
        assert_eq!(docs[1].id(), "s");
        assert_eq!(docs[1].created_at(), "2024-01-01T00:00:00.000Z");
        assert!(read_stored_recent_documents("nope").is_empty());
        assert!(read_stored_recent_documents("{}").is_empty());
    }

    #[test]
    fn limit_and_sort_fallbacks() {
        assert_eq!(resolve_recent_files_limit(Some(&json!(3))), 3);
        assert_eq!(resolve_recent_files_limit(Some(&json!(0))), 10);
        assert_eq!(resolve_recent_files_limit(Some(&json!(1.5))), 10);
        assert_eq!(resolve_recent_files_limit(None), 10);
        assert!(is_recent_files_sort(&json!("name")));
        assert!(!is_recent_files_sort(&json!("bogus")));
    }

    #[test]
    fn remembers_dedupes_and_keeps_created_at() {
        let now = "2026-06-01T00:00:00.000Z";
        let docs = remember_recent_file(&[], 2, "/a.fig", now);
        assert_eq!(docs[0].name(), "a.fig");
        assert_eq!(docs[0].created_at(), now);
        let docs = remember_recent_file(&docs, 2, "/b.fig", now);
        let docs = remember_recent_file(&docs, 2, "/a.fig", "2026-07-01T00:00:00.000Z");
        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].id(), "local:/a.fig");
        assert_eq!(docs[0].updated_at(), "2026-07-01T00:00:00.000Z");
        assert_eq!(docs[0].created_at(), now);
    }

    #[test]
    fn sorts_and_matches() {
        let docs = vec![
            RecentDocument::Local {
                id: "b".into(),
                path: "/b".into(),
                name: "File 10".into(),
                updated_at: "2026-01-01T00:00:00.000Z".into(),
                created_at: "2025-01-01T00:00:00.000Z".into(),
            },
            RecentDocument::Local {
                id: "a".into(),
                path: "/a".into(),
                name: "file 2".into(),
                updated_at: "2026-02-01T00:00:00.000Z".into(),
                created_at: "2026-01-01T00:00:00.000Z".into(),
            },
        ];
        let sorted = sort_recent_documents(&docs, "name", "en");
        assert_eq!(sorted[0].id(), "a");
        let sorted = sort_recent_documents(&docs, "last-used", "en");
        assert_eq!(sorted[0].id(), "a");
        let sorted = sort_recent_documents(&docs, "created", "en");
        assert_eq!(sorted[0].id(), "a");
        assert_eq!(matching_recent_files(&docs, "file 1", "en").len(), 1);
        assert_eq!(matching_recent_files(&docs, "", "en").len(), 2);
    }

    #[test]
    fn parses_iso_times() {
        assert_eq!(time("1970-01-01T00:00:00.000Z"), 0.0);
        assert_eq!(
            time("2026-02-01T00:00:00.000Z") - time("2026-01-01T00:00:00.000Z"),
            31.0 * 86_400_000.0
        );
        assert_eq!(time("garbage"), 0.0);
    }
}
