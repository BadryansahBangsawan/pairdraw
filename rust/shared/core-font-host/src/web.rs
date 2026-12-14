//! `FontManager`'s remote paths (`packages/core/src/text/font/manager.ts`): the downloaded-only
//! front of the font host. A load takes the same route TS takes (loaded, installed, shared
//! variable file, bundled, downloaded cache, provider), registers the file the same way, keeps
//! the coverage a glyph subset was cut to, and names the files a family was split across as
//! `renderFamily` and `renderShardFamilies` do.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use core_web_font::{ProviderId, WebFontFetch, WebFontResolver, normalized_coverage_text};
use sg_font_style::{names_weight, normalize_font_family, parse};

use crate::fonts::{DEFAULT_FONT_FAMILY, Faces, FontData, bundled_data};
use crate::variation::{axes_of, has_named_instance};

/// `NOTO_COLOR_EMOJI_FAMILY` (`text/emoji.ts:11`).
pub const NOTO_COLOR_EMOJI_FAMILY: &str = "Noto Color Emoji";

/// A host's store of downloaded files, as TS `setDownloadedFontCache` takes one.
pub trait DownloadedFontCache {
    fn read(&mut self, family: &str, style: &str, characters: &str) -> Option<Vec<u8>>;
    fn write(&mut self, family: &str, style: &str, data: &[u8], characters: &str);
}

/// Where a loaded face's file came from, as `FontLoadedSource`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadedSource {
    Local,
    Bundled,
    Fallback,
    Document,
    Web(ProviderId),
    Cache,
    Registered,
}

impl LoadedSource {
    pub fn as_str(self) -> &'static str {
        match self {
            LoadedSource::Local => "local",
            LoadedSource::Bundled => "bundled",
            LoadedSource::Fallback => "fallback",
            LoadedSource::Document => "document",
            LoadedSource::Web(ProviderId::Google) => "google",
            LoadedSource::Web(ProviderId::Fontsource) => "fontsource",
            LoadedSource::Web(ProviderId::Bunny) => "bunny",
            LoadedSource::Web(ProviderId::Fontshare) => "fontshare",
            LoadedSource::Cache => "cache",
            LoadedSource::Registered => "registered",
        }
    }
}

/// The families a CSS generic keyword draws in a host with no installed fonts.
fn generic_family_class(keyword: &str) -> Option<&'static str> {
    match keyword.trim().to_lowercase().as_str() {
        "sans-serif" | "ui-sans-serif" | "system-ui" | "-apple-system" | "blinkmacsystemfont" => {
            Some(DEFAULT_FONT_FAMILY)
        }
        _ => None,
    }
}

fn is_generic_family(family: &str) -> bool {
    const GENERIC: [&str; 15] = [
        "serif",
        "sans-serif",
        "monospace",
        "cursive",
        "fantasy",
        "system-ui",
        "ui-serif",
        "ui-sans-serif",
        "ui-monospace",
        "ui-rounded",
        "-apple-system",
        "blinkmacsystemfont",
        "math",
        "emoji",
        "fangsong",
    ];
    GENERIC
        .iter()
        .any(|keyword| keyword.eq_ignore_ascii_case(family.trim()))
}

fn key(family: &str, style: &str) -> String {
    format!("{family}|{style}")
}

/// The font manager a headless host runs: the bundled faces of `loadFonts`, and the provider
/// downloads behind a stubbed fetch.
pub struct WebFontManager {
    faces: Faces,
    resolver: WebFontResolver,
    cache: Option<Box<dyn DownloadedFontCache>>,
    loaded: HashMap<String, FontData>,
    loaded_family_names: HashSet<String>,
    sources: HashMap<String, LoadedSource>,
    coverage: HashMap<String, BTreeSet<char>>,
    supplemental: HashMap<String, Vec<FontData>>,
    replaced_files: HashMap<String, Vec<FontData>>,
    replaced_families: HashSet<String>,
    file_names: Vec<(FontData, String)>,
}

impl WebFontManager {
    /// `loadFonts`: the provider and the bundled faces, with the provider settings TS starts
    /// with (Google and Fontsource on).
    pub fn new() -> Result<Self, String> {
        let mut manager = Self {
            faces: Faces::new()?,
            resolver: WebFontResolver::new(),
            cache: None,
            loaded: HashMap::new(),
            loaded_family_names: HashSet::new(),
            sources: HashMap::new(),
            coverage: HashMap::new(),
            supplemental: HashMap::new(),
            replaced_files: HashMap::new(),
            replaced_families: HashSet::new(),
            file_names: Vec::new(),
        };
        // `loadFonts` loads these three through `fontManager.loadFont`, so the manager knows
        // their files and their source before any other face asks for them.
        for (family, style) in [
            (DEFAULT_FONT_FAMILY, "Regular"),
            (crate::fonts::EMOJI_METRICS_FAMILY, "Regular"),
            (crate::fonts::SECTION_TITLE_FONT_FAMILY, "SemiBold"),
        ] {
            if let Some(data) = bundled_data(family, style) {
                manager
                    .loaded
                    .insert(key(family, style), FontData::Static(data));
                manager.loaded_family_names.insert(family.to_owned());
                manager
                    .sources
                    .insert(key(family, style), LoadedSource::Bundled);
            }
        }
        Ok(manager)
    }

    pub fn faces(&self) -> &Faces {
        &self.faces
    }

    /// `measureTextNode(node, maxWidth)` against the faces this manager registered.
    pub fn measure_text(
        &self,
        node: &scene_graph::types::SceneNode,
        max_width: Option<f64>,
    ) -> Option<crate::TextSize> {
        crate::measure::measure_text(&self.faces, node, max_width)
            .ok()
            .flatten()
    }

    /// `setOnlineFontProviders`.
    pub fn set_online_font_providers(&mut self, settings: &[(ProviderId, bool)]) {
        self.resolver.set_enabled(settings);
    }

    /// `setWebFontFetch`.
    pub fn set_web_font_fetch(&mut self, fetcher: Option<Box<dyn WebFontFetch>>) {
        self.resolver.set_remote_fetch(fetcher);
    }

    /// `setDownloadedFontCache`.
    pub fn set_downloaded_font_cache(&mut self, cache: Option<Box<dyn DownloadedFontCache>>) {
        self.cache = cache;
    }

    /// `resetWebFontFailures`.
    pub fn reset_web_font_failures(&mut self, family: Option<&str>, style: Option<&str>) {
        self.resolver.reset_failures(family, style);
    }

    /// `loadFont(family, style, characters)`: the file a text draws in, from whatever source has
    /// it, or `None` when none does.
    pub fn load_font(&mut self, family: &str, style: &str, characters: &str) -> Option<FontData> {
        if is_generic_family(family) {
            return self.load_generic_font(family, style);
        }
        let loaded = self.loaded.get(&key(family, style)).cloned();
        if let Some(loaded) = loaded {
            return self.with_remote_coverage(family, style, loaded, characters);
        }
        if let Some(shared) = self.shared_variable_face(family, style) {
            return self.with_remote_coverage(family, style, shared, characters);
        }
        if let Some(bundled) = self.load_bundled_font(family, style) {
            return Some(bundled);
        }
        if let Some(cached) = self.load_cached_font(family, style, characters) {
            return Some(cached);
        }
        self.load_remote_font(family, style, characters)
    }

    /// `loadRemoteFont(family, style, characters)`: one provider download, or `None`.
    pub fn load_remote_font(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Option<FontData> {
        self.download_font(family, style, characters)
    }

    /// `loadCachedFont`: the downloaded file the host's cache kept.
    pub fn load_cached_font(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Option<FontData> {
        let cached = self.read_downloaded_font(family, style, characters)?;
        let loaded_coverage = self.coverage.entry(key(family, style)).or_default();
        for character in normalized_coverage_text(characters).chars() {
            loaded_coverage.insert(character);
        }
        let data = FontData::Owned(Arc::from(cached));
        Some(self.register_and_cache(family, style, data, Some(LoadedSource::Cache)))
    }

    /// `loadedFontSource`.
    pub fn loaded_font_source(&self, family: &str, style: &str) -> Option<LoadedSource> {
        self.sources.get(&key(family, style)).copied()
    }

    pub fn is_style_loaded(&self, family: &str, style: &str) -> bool {
        self.loaded.contains_key(&key(family, style))
    }

    /// `isLoaded(family)`.
    pub fn is_loaded(&self, family: &str) -> bool {
        self.loaded_family_names.contains(family)
    }

    /// Whether the face draws `character`: its typeface maps it to a glyph.
    pub fn has_glyph(&self, family: &str, style: &str, character: char) -> bool {
        self.faces
            .typeface(family, style)
            .is_some_and(|typeface| typeface.unichar_to_glyph(character as i32) != 0)
    }

    /// `renderFamily`.
    pub fn render_family(&mut self, family: &str, style: &str) -> String {
        let loaded = self.loaded.get(&key(family, style)).cloned();
        let Some(data) = loaded else {
            return family.to_owned();
        };
        if self.family_file_count(family) < 2 && !self.replaced_families.contains(family) {
            return family.to_owned();
        }
        let name = self.file_family(family, &data);
        let supplemental = self
            .supplemental
            .get(&key(family, style))
            .cloned()
            .unwrap_or_default();
        let replaced = self
            .replaced_files
            .get(&key(family, style))
            .cloned()
            .unwrap_or_default();
        for shard in supplemental {
            if !replaced.iter().any(|file| file.same_identity(&shard)) {
                self.faces.register_named(&name, &shard);
            }
        }
        name
    }

    /// `renderShardFamilies`.
    pub fn render_shard_families(&mut self, family: &str, style: &str) -> Vec<String> {
        let supplemental = self
            .supplemental
            .get(&key(family, style))
            .cloned()
            .unwrap_or_default();
        supplemental
            .iter()
            .map(|shard| self.file_family(family, shard))
            .collect()
    }

    /// `withRemoteCoverage`: a web file, fetched again for characters it was not cut to.
    fn with_remote_coverage(
        &mut self,
        family: &str,
        style: &str,
        data: FontData,
        characters: &str,
    ) -> Option<FontData> {
        let coverage = self.coverage.get(&key(family, style)).cloned();
        let missing = !characters.is_empty()
            && coverage.is_some_and(|coverage| {
                characters
                    .chars()
                    .any(|character| !coverage.contains(&character))
            });
        if !missing {
            return Some(data);
        }
        self.load_remote_font(family, style, characters)
            .or(Some(data))
    }

    /// `sharedVariableFace`: the family's variable file for another style of the same slant.
    fn shared_variable_face(&mut self, family: &str, style: &str) -> Option<FontData> {
        let (weight, italic) = parse(style);
        let named = !names_weight(style);
        let prefix = format!("{family}|");
        let candidates: Vec<(String, FontData)> = self
            .loaded
            .iter()
            .filter(|(held, _)| held.starts_with(&prefix))
            .map(|(held, data)| (held.clone(), data.clone()))
            .collect();
        for (held, data) in candidates {
            let loaded_style = &held[prefix.len()..];
            if parse(loaded_style).1 != italic {
                continue;
            }
            if named && !has_named_instance(data.bytes(), style) {
                continue;
            }
            let Some(wght) = axes_of(data.bytes())
                .and_then(|axes| axes.into_iter().find(|axis| axis.tag == "wght"))
            else {
                continue;
            };
            if !named && (weight < wght.min || weight > wght.max) {
                continue;
            }
            if let Some(coverage) = self.coverage.get(&held).cloned() {
                self.coverage.insert(key(family, style), coverage);
            }
            let source = self.sources.get(&held).copied();
            return Some(self.register_and_cache(family, style, data, source));
        }
        None
    }

    /// `downloadFont`: the provider fetch, its named-instance check, and its cache write.
    fn download_font(&mut self, family: &str, style: &str, characters: &str) -> Option<FontData> {
        let coverage = self.coverage.get(&key(family, style)).cloned();
        if !characters.is_empty()
            && coverage.as_ref().is_some_and(|coverage| {
                characters
                    .chars()
                    .all(|character| coverage.contains(&character))
            })
        {
            return self.loaded.get(&key(family, style)).cloned();
        }
        let mut requested = coverage
            .as_ref()
            .map(|coverage| coverage.iter().collect::<String>())
            .unwrap_or_default();
        requested.push_str(characters);
        let requested = normalized_coverage_text(&requested);
        let normalized = normalize_font_family(family);
        let families = if normalized == family {
            vec![family.to_owned()]
        } else {
            vec![family.to_owned(), normalized]
        };
        let resolved = self.resolver.fetch_font(&families, style, &requested)?;
        let primary = resolved.buffers.first()?.clone();
        let data = FontData::Owned(Arc::from(primary));
        if !names_weight(style) && !has_named_instance(data.bytes(), style) {
            return None;
        }
        self.write_downloaded_font(family, style, data.bytes(), &requested);
        let registered = self.register_and_cache(
            family,
            style,
            data,
            Some(LoadedSource::Web(resolved.provider)),
        );
        let loaded_coverage = self.coverage.entry(key(family, style)).or_default();
        for character in requested.chars() {
            loaded_coverage.insert(character);
        }
        for supplemental in resolved.buffers.iter().skip(1) {
            self.register_supplemental(
                family,
                style,
                FontData::Owned(Arc::from(supplemental.clone())),
            );
        }
        Some(registered)
    }

    /// `loadGenericFont`: a CSS keyword draws a bundled face of its class.
    fn load_generic_font(&mut self, keyword: &str, style: &str) -> Option<FontData> {
        let candidate = generic_family_class(keyword)?;
        let data = self.register_and_cache(
            candidate,
            style,
            FontData::Static(bundled_data(candidate, style)?),
            Some(LoadedSource::Bundled),
        );
        Some(self.register_and_cache(keyword, style, data, Some(LoadedSource::Bundled)))
    }

    /// `loadBundledFont`.
    fn load_bundled_font(&mut self, family: &str, style: &str) -> Option<FontData> {
        let data = bundled_data(family, style)?;
        Some(self.register_and_cache(
            family,
            style,
            FontData::Static(data),
            Some(LoadedSource::Bundled),
        ))
    }

    /// `registerAndCache`: the file becomes the style's, replacing (and keeping as a fallback)
    /// the file it had.
    fn register_and_cache(
        &mut self,
        family: &str,
        style: &str,
        data: FontData,
        source: Option<LoadedSource>,
    ) -> FontData {
        let held = key(family, style);
        let existing = self.loaded.get(&held).cloned();
        if let Some(existing) = existing {
            if existing.same_bytes(&data) {
                if let Some(source) = source {
                    self.sources.insert(held, source);
                }
                return existing;
            }
            let kept = self.register_supplemental(family, style, existing);
            self.replaced_files
                .entry(held.clone())
                .or_default()
                .push(kept);
            self.replaced_families.insert(family.to_owned());
        }
        self.loaded.insert(held.clone(), data.clone());
        self.loaded_family_names.insert(family.to_owned());
        if let Some(source) = source {
            self.sources.insert(held, source);
        }
        let _ = self.faces.register_data(family, style, &data);
        data
    }

    /// `registerSupplemental`: a file after the style's own, registered under the family's name.
    fn register_supplemental(&mut self, family: &str, style: &str, data: FontData) -> FontData {
        let held = key(family, style);
        let supplemental = self.supplemental.get(&held).cloned().unwrap_or_default();
        if let Some(kept) = supplemental.iter().find(|file| file.same_bytes(&data)) {
            return kept.clone();
        }
        self.supplemental
            .entry(held)
            .or_default()
            .push(data.clone());
        self.faces.register_named(family, &data);
        data
    }

    /// `fileFamily`: the name one file of a family draws under.
    fn file_family(&mut self, family: &str, data: &FontData) -> String {
        if let Some((_, name)) = self
            .file_names
            .iter()
            .find(|(held, _)| held.same_identity(data))
        {
            return name.clone();
        }
        let name = font_face_render_family(family, &format!("file {}", self.file_names.len() + 1));
        self.faces.register_named(&name, data);
        self.file_names.push((data.clone(), name.clone()));
        name
    }

    /// `familyFileCount`: the distinct files the family's loaded styles come from.
    fn family_file_count(&self, family: &str) -> usize {
        let prefix = format!("{family}|");
        let mut files: Vec<&FontData> = Vec::new();
        for (held, data) in &self.loaded {
            if !held.starts_with(&prefix) {
                continue;
            }
            if !files.iter().any(|file| file.same_identity(data)) {
                files.push(data);
            }
        }
        files.len()
    }

    fn read_downloaded_font(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Option<Vec<u8>> {
        let cache = self.cache.as_mut()?;
        cache.read(family, style, characters)
    }

    fn write_downloaded_font(&mut self, family: &str, style: &str, data: &[u8], characters: &str) {
        if let Some(cache) = self.cache.as_mut() {
            cache.write(family, style, data, characters);
        }
    }
}

/// `fontFaceRenderFamily` (`text/font/faces.ts:94`).
pub(crate) fn font_face_render_family(family: &str, style: &str) -> String {
    fn render_part(value: &str) -> String {
        let mut out = String::with_capacity(value.len());
        let mut in_run = false;
        for character in value.chars() {
            if character.is_ascii_alphanumeric() || character == '_' || character == '-' {
                out.push(character);
                in_run = false;
            } else if !in_run {
                out.push('_');
                in_run = true;
            }
        }
        out
    }
    format!(
        "__pairdraw_font__{}__{}",
        render_part(family),
        render_part(style)
    )
}
