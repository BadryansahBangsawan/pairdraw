//! `WebFontResolver` (`web-font/resolver.ts`): the enabled providers, the caches that keep a
//! provider's metadata, families and failures, and the faces a family or a text resolves to.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use sg_font_style::parse;

use crate::fetch::{FetchError, FetchInit, FetchResponse, WebFontFetch};
use crate::js_number;
use crate::provider::{
    Axis, AxisValue, FontFace, FontProperties, FontSource, ProviderId, ProviderSet, RemoteSource,
    ResolveOptions,
};
use crate::providers::face_weights;
use crate::subsets::script_subsets;
use crate::woff2::sfnt_font;

/// Names every file of a stylesheet, the numbered ones of a Chinese or Japanese family too.
pub(crate) const EVERY_SUBSET: &str = "*";

/// The time a family split into many files has; each request still has its own ten seconds.
const SPLIT_FONT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// The subsets every request asks for, before the text's scripts add theirs.
const DEFAULT_SUBSETS: [&str; 7] = [
    "latin",
    "latin-ext",
    "vietnamese",
    "cyrillic",
    "cyrillic-ext",
    "greek",
    "greek-ext",
];

/// One face a family has: a weight and slant, and the name its font gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct FamilyFace {
    pub weight: f64,
    pub italic: bool,
    pub style: String,
}

/// `ResolvedWebFont`: the files, and the provider that served them.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedWebFont {
    pub buffers: Vec<Vec<u8>>,
    pub provider: ProviderId,
}

/// `normalizedCoverageText`: the distinct characters, sorted by UTF-16 unit as JavaScript's `sort`
/// does, so an emoji comes before U+E000 to U+FFFF.
pub fn normalized_coverage_text(text: &str) -> String {
    let mut characters: Vec<char> = text.chars().collect();
    characters.sort_unstable_by_key(|character| {
        let mut units = [0; 2];
        character.encode_utf16(&mut units);
        units
    });
    characters.dedup();
    characters.into_iter().collect()
}

/// `webFontSubsetsForText`.
pub fn web_font_subsets_for_text(text: &str) -> Vec<String> {
    let mut subsets: Vec<String> = DEFAULT_SUBSETS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    script_subsets(text, &mut subsets);
    subsets
}

/// `preferredRemoteSource`: WOFF2, then TrueType, OpenType, WOFF, then the first source.
pub fn preferred_remote_source(face: &FontFace) -> Option<&RemoteSource> {
    let sources: Vec<&RemoteSource> = face
        .src
        .iter()
        .filter_map(|source| match source {
            FontSource::Remote(remote) => Some(remote),
            FontSource::Local { .. } => None,
        })
        .collect();
    for wanted in [
        &["woff2"][..],
        &["truetype", "ttf"][..],
        &["opentype", "otf"][..],
        &["woff"][..],
    ] {
        if let Some(source) = sources.iter().find(|source| {
            source
                .format
                .as_deref()
                .is_some_and(|format| wanted.contains(&format))
        }) {
            return Some(source);
        }
    }
    sources.first().copied()
}

/// Whether a face's `unicode-range` holds `code_point`.
fn in_unicode_range(range: &[String], code_point: u32) -> bool {
    range.iter().any(|part| {
        let part = part.trim();
        let part = part
            .strip_prefix("U+")
            .or_else(|| part.strip_prefix("u+"))
            .unwrap_or(part);
        let (start, end) = match part.split_once('-') {
            Some((start, end)) => (start, Some(end)),
            None => (part, None),
        };
        let low = u32::from_str_radix(&start.replace('?', "0"), 16).unwrap_or(0);
        let high = match end {
            Some(end) => u32::from_str_radix(end, 16).unwrap_or(low),
            None => u32::from_str_radix(&start.replace('?', "F"), 16).unwrap_or(low),
        };
        code_point >= low && code_point <= high
    })
}

/// `facesForCharacters`: the faces whose range holds a character, or the first when none does.
pub fn faces_for_characters<'a>(fonts: &'a [FontFace], characters: &str) -> Vec<&'a FontFace> {
    let code_points: Vec<u32> = characters
        .chars()
        .map(|character| character as u32)
        .collect();
    if code_points.is_empty() {
        return fonts.iter().collect();
    }
    let covering: Vec<&FontFace> = fonts
        .iter()
        .filter(|face| match &face.unicode_range {
            None => true,
            Some(range) => code_points
                .iter()
                .any(|code_point| in_unicode_range(range, *code_point)),
        })
        .collect();
    if !covering.is_empty() {
        return covering;
    }
    fonts.iter().take(1).collect()
}

/// `resolvedRemoteFaces`: the preferred source of each face at the lowest priority, once per URL.
pub fn resolved_remote_faces(fonts: &[FontFace], characters: &str) -> Vec<RemoteSource> {
    let mut candidates: Vec<(&RemoteSource, i64)> = Vec::new();
    for face in faces_for_characters(fonts, characters) {
        let Some(source) = preferred_remote_source(face) else {
            continue;
        };
        let priority = face
            .meta
            .as_ref()
            .and_then(|meta| meta.priority)
            .unwrap_or(0);
        candidates.push((source, priority));
    }
    let preferred = candidates
        .iter()
        .map(|(_, priority)| *priority)
        .min()
        .unwrap_or(0);
    let mut seen: HashSet<String> = HashSet::new();
    let mut faces = Vec::new();
    for (source, priority) in candidates {
        if priority != preferred || !seen.insert(source.url.clone()) {
            continue;
        }
        faces.push(source.clone());
    }
    faces
}

/// The weights a request asks for, and the other axes (`requestedAxes`).
fn requested_axes(
    properties: Option<&FontProperties>,
    weight: f64,
) -> (Vec<String>, Vec<(String, Vec<AxisValue>)>) {
    let Some(properties) = properties else {
        return (vec![js_number(weight)], Vec::new());
    };
    let wght = properties.axes.iter().find(|axis| axis.tag == "wght");
    let range = match wght {
        Some(axis) => Some((axis.min, axis.max)),
        None => properties.weights.iter().find_map(|value| {
            let bounds: Vec<f64> = value
                .split(' ')
                .filter_map(|part| part.parse::<f64>().ok())
                .collect();
            if bounds.len() == 2 {
                Some((bounds[0], bounds[1]))
            } else {
                None
            }
        }),
    };
    let Some((min, max)) = range else {
        return (vec![js_number(weight)], Vec::new());
    };
    if weight < min || weight > max {
        return (vec![js_number(weight)], Vec::new());
    }
    let others = properties
        .axes
        .iter()
        .filter(|axis| axis.tag != "wght" && axis.tag != "ital")
        .map(|axis| (axis.tag.clone(), vec![axis_range_value(axis)]))
        .collect();
    (
        vec![format!("{} {}", js_number(min), js_number(max))],
        others,
    )
}

fn axis_range_value(axis: &Axis) -> AxisValue {
    AxisValue::Range(js_number(axis.min), js_number(axis.max))
}

/// `familyFacesOf`: the standard faces the provider's faces cover.
fn family_faces_of(fonts: &[FontFace]) -> Vec<FamilyFace> {
    let mut faces: Vec<FamilyFace> = Vec::new();
    for font in fonts {
        let italic = font
            .style
            .as_deref()
            .is_some_and(|style| style == "italic" || style.starts_with("oblique"));
        for weight in face_weights(font.weight.as_ref()) {
            if faces
                .iter()
                .any(|face| face.weight == weight && face.italic == italic)
            {
                continue;
            }
            faces.push(FamilyFace {
                weight,
                italic,
                style: sg_font_style::standard_style_name(weight, italic),
            });
        }
    }
    faces
}

pub struct WebFontResolver {
    enabled: Vec<ProviderId>,
    sets: HashMap<ProviderId, ProviderSet>,
    families_cache: HashMap<ProviderId, Vec<String>>,
    faces_cache: HashMap<String, Vec<FamilyFace>>,
    failed: HashSet<String>,
    fetcher: Option<Box<dyn WebFontFetch>>,
    keeps_text: bool,
}

impl Default for WebFontResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl WebFontResolver {
    /// The construction defaults: Google and Fontsource on, Bunny and Fontshare off.
    pub fn new() -> Self {
        Self {
            enabled: ProviderId::ALL
                .into_iter()
                .filter(|provider| provider.default_enabled())
                .collect(),
            sets: HashMap::new(),
            families_cache: HashMap::new(),
            faces_cache: HashMap::new(),
            failed: HashSet::new(),
            fetcher: None,
            keeps_text: false,
        }
    }

    /// `setEnabled`.
    pub fn set_enabled(&mut self, settings: &[(ProviderId, bool)]) {
        self.enabled = ProviderId::ALL
            .into_iter()
            .filter(|provider| {
                settings
                    .iter()
                    .any(|(id, enabled)| id == provider && *enabled)
            })
            .collect();
        self.failed.clear();
        self.faces_cache.clear();
    }

    /// `setRemoteFetch`: a new fetcher forgets every provider it built and every answer.
    pub fn set_remote_fetch(&mut self, fetcher: Option<Box<dyn WebFontFetch>>) {
        self.fetcher = fetcher;
        self.sets.clear();
        self.families_cache.clear();
        self.faces_cache.clear();
        self.failed.clear();
    }

    /// From here on no request names a character of the text. Google cuts a file to the
    /// characters in its address; without them it lists the files a family is split into, and
    /// the ones the text needs are picked here.
    pub fn keep_text(&mut self) {
        self.keeps_text = true;
    }

    pub fn has_remote_fetch(&self) -> bool {
        self.fetcher.is_some()
    }

    /// `resetFailures`.
    pub fn reset_failures(&mut self, family: Option<&str>, style: Option<&str>) {
        self.failed.retain(|key| {
            let mut parts = key.split('|');
            let _provider = parts.next();
            let failed_family = parts.next();
            let failed_style = parts.next();
            match family {
                None => false,
                Some(family) => {
                    failed_family == Some(family)
                        && style.is_none_or(|style| failed_style == Some(style))
                }
            }
        });
    }

    pub fn enabled_providers(&self) -> Vec<ProviderId> {
        self.enabled.clone()
    }

    /// `listFamilies`: a provider's families, sorted as JS `localeCompare` sorts them.
    pub fn list_families(&mut self, provider: ProviderId) -> Vec<String> {
        if let Some(cached) = self.families_cache.get(&provider) {
            return cached.clone();
        }
        let Some(mut fetcher) = self.fetcher.take() else {
            return Vec::new();
        };
        let families = self
            .sets
            .entry(provider)
            .or_insert_with(|| ProviderSet::new(provider))
            .list_fonts(fetcher.as_mut());
        self.families_cache.insert(provider, families.clone());
        self.fetcher = Some(fetcher);
        families
    }

    /// `familyFaces`: the faces a family has at the first provider serving it.
    pub fn family_faces(&mut self, family: &str) -> Vec<FamilyFace> {
        if let Some(cached) = self.faces_cache.get(family) {
            return cached.clone();
        }
        let Some(mut fetcher) = self.fetcher.take() else {
            return Vec::new();
        };
        let mut faces = Vec::new();
        let providers = self.enabled.clone();
        for provider in providers {
            let options = ResolveOptions {
                weights: [
                    "100", "200", "300", "400", "500", "600", "700", "800", "900",
                ]
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
                styles: vec!["normal".to_owned(), "italic".to_owned()],
                formats: ["woff2", "woff", "ttf", "otf"]
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
                subsets: Vec::new(),
                variable_axis: Vec::new(),
                glyphs: None,
            };
            let result = self
                .sets
                .entry(provider)
                .or_insert_with(|| ProviderSet::new(provider))
                .resolve_font(fetcher.as_mut(), family, &options);
            if let Some(result) = result {
                faces = family_faces_of(&result.fonts);
                if !faces.is_empty() {
                    break;
                }
            }
        }
        self.fetcher = Some(fetcher);
        self.faces_cache.insert(family.to_owned(), faces.clone());
        faces
    }

    /// `fetchFont`: the files of `style` from the first enabled provider serving the family.
    pub fn fetch_font(
        &mut self,
        families: &[String],
        style: &str,
        characters: &str,
    ) -> Option<ResolvedWebFont> {
        let timeout = if self.keeps_text {
            SPLIT_FONT_TIMEOUT
        } else {
            crate::fetch::WEB_FONT_FETCH_TIMEOUT
        };
        self.fetch_font_within(families, style, characters, timeout)
    }

    /// `fetchWithin(this.webFonts.fetchFont(...), signal, ms)`: on expiry the download ends at
    /// once (no later provider is tried) and nothing is recorded in `failedFonts`.
    pub(crate) fn fetch_font_within(
        &mut self,
        families: &[String],
        style: &str,
        characters: &str,
        timeout: std::time::Duration,
    ) -> Option<ResolvedWebFont> {
        let providers = self.enabled.clone();
        if providers.is_empty() || self.fetcher.is_none() {
            return None;
        }
        // The budget covers every request of this download (metadata, stylesheet and files).
        let deadline = std::time::Instant::now() + timeout;
        if let Some(fetcher) = self.fetcher.as_mut() {
            // A split family is many small files, each with the time of one request.
            fetcher.set_download_deadline((!self.keeps_text).then_some(deadline));
        }
        let mut resolved = None;
        'families: for family in families {
            for provider in &providers {
                if std::time::Instant::now() >= deadline {
                    break 'families;
                }
                match self.fetch_from_provider(family, style, *provider, characters, deadline) {
                    ProviderFetch::Resolved(buffers) => {
                        resolved = Some(ResolvedWebFont {
                            buffers,
                            provider: *provider,
                        });
                        break 'families;
                    }
                    ProviderFetch::NotFound => {}
                    ProviderFetch::Aborted => break 'families,
                }
            }
        }
        if let Some(fetcher) = self.fetcher.as_mut() {
            fetcher.set_download_deadline(None);
        }
        resolved
    }

    fn fetch_from_provider(
        &mut self,
        family: &str,
        style: &str,
        provider: ProviderId,
        characters: &str,
        deadline: std::time::Instant,
    ) -> ProviderFetch {
        let coverage = normalized_coverage_text(characters);
        let key = format!("{}|{family}|{style}|{coverage}", provider.label());
        if self.failed.contains(&key) {
            return ProviderFetch::NotFound;
        }
        let Some(mut fetcher) = self.fetcher.take() else {
            return ProviderFetch::NotFound;
        };
        let result = self.load_from_provider(fetcher.as_mut(), family, style, provider, &coverage);
        self.fetcher = Some(fetcher);
        let Ok(result) = result else {
            return ProviderFetch::Aborted;
        };
        if std::time::Instant::now() >= deadline {
            return ProviderFetch::Aborted;
        }
        if result.is_empty() {
            self.failed.insert(key);
            ProviderFetch::NotFound
        } else {
            ProviderFetch::Resolved(result)
        }
    }

    fn load_from_provider(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
        style: &str,
        provider: ProviderId,
        characters: &str,
    ) -> Result<Vec<Vec<u8>>, ()> {
        // TS bounds the whole download with one abort signal: a timeout in metadata, stylesheet
        // or a font file ends the download at once, so remember one even when a provider turns
        // the error into "no result".
        let mut tracked = TimeoutTrackingFetch {
            inner: fetch,
            timed_out: std::cell::Cell::new(false),
        };
        let result =
            self.load_from_provider_tracked(&mut tracked, family, style, provider, characters);
        if tracked.timed_out.get() {
            return Err(());
        }
        result
    }

    fn load_from_provider_tracked(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
        style: &str,
        provider: ProviderId,
        characters: &str,
    ) -> Result<Vec<Vec<u8>>, ()> {
        let (weight, italic) = parse(style);
        let properties = self
            .sets
            .entry(provider)
            .or_insert_with(|| ProviderSet::new(provider))
            .font_properties(fetch, family);
        let (weights, variable_axis) = requested_axes(properties.as_ref(), weight);
        let mut subsets = web_font_subsets_for_text(characters);
        if self.keeps_text && provider == ProviderId::Google {
            subsets.push(EVERY_SUBSET.to_owned());
        }
        let options = ResolveOptions {
            weights,
            styles: vec![if italic { "italic" } else { "normal" }.to_owned()],
            formats: ["woff2", "ttf", "otf", "woff"]
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            subsets,
            variable_axis,
            glyphs: if provider == ProviderId::Google && !characters.is_empty() && !self.keeps_text
            {
                Some(characters.to_owned())
            } else {
                None
            },
        };
        let Some(result) = self
            .sets
            .get_mut(&provider)
            .and_then(|set| set.resolve_font(fetch, family, &options))
        else {
            return Ok(Vec::new());
        };
        let sources = resolved_remote_faces(&result.fonts, characters);
        let mut buffers = Vec::new();
        for source in sources {
            let response = match fetch.fetch(&source.url, &FetchInit::none()) {
                Ok(response) => response,
                Err(error) if error.is_timeout() => return Err(()),
                Err(_) => return Ok(Vec::new()),
            };
            if !response.ok() {
                continue;
            }
            match sfnt_font(response.body) {
                Ok(bytes) => buffers.push(bytes),
                Err(_) => return Ok(Vec::new()),
            }
        }
        Ok(buffers)
    }
}

enum ProviderFetch {
    Resolved(Vec<Vec<u8>>),
    NotFound,
    Aborted,
}

/// Records whether any request of the provider's download timed out (`AbortError` in TS).
struct TimeoutTrackingFetch<'a> {
    inner: &'a mut dyn WebFontFetch,
    timed_out: std::cell::Cell<bool>,
}

impl WebFontFetch for TimeoutTrackingFetch<'_> {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        match self.inner.fetch(url, init) {
            Ok(response) => Ok(response),
            Err(error) => {
                if error.is_timeout() {
                    self.timed_out.set(true);
                }
                Err(error)
            }
        }
    }

    fn set_download_deadline(&mut self, deadline: Option<Instant>) {
        self.inner.set_download_deadline(deadline);
    }
}

#[cfg(test)]
mod tests {
    use super::normalized_coverage_text;

    /// Results of TS `normalizedCoverageText` (`packages/core/src/text/web-font/resolver.ts`).
    #[test]
    fn coverage_text_sorts_by_utf16_unit() {
        assert_eq!(normalized_coverage_text("cab a"), " abc");
        assert_eq!(
            normalized_coverage_text("\u{fe0f}\u{1f600}\u{e000}z"),
            "z\u{1f600}\u{e000}\u{fe0f}"
        );
    }
}
