//! `FontManager`'s remote paths (`packages/core/src/text/font/manager.ts`): the downloaded-only
//! front of the font host. A load takes the same route TS takes (loaded, installed, shared
//! variable file, bundled, downloaded cache, provider), registers the file the same way, keeps
//! the coverage a glyph subset was cut to, and names the files a family was split across as
//! `renderFamily` and `renderShardFamilies` do.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use core_web_font::{
    FetchError, FetchInit, FetchResponse, ProviderId, WebFontFetch, WebFontResolver,
    normalized_coverage_text, process_web_font_fetch,
};
use scene_graph::scene::components::locale_compare;
use scene_graph::types::{NodeType, SceneNode};
use sg_font_style::{names_weight, normalize_font_family, parse};

use crate::fonts::{DEFAULT_FONT_FAMILY, Faces, FontData, bundled_data};
use crate::variation::{axes_of, has_named_instance};

/// `NOTO_COLOR_EMOJI_FAMILY` (`text/emoji.ts:11`).
pub const NOTO_COLOR_EMOJI_FAMILY: &str = "Noto Color Emoji";

/// The recorded provider bodies of `rust/parity/fonts` (`responses/manifest.json`), with the
/// remote-loading helper core uses over a [`WebFontManager`].
#[derive(Clone, Debug)]
pub struct RecordedFontFetch {
    inner: core_web_font::RecordedFontFetch,
}

impl RecordedFontFetch {
    /// The bodies of the fonts recording directory `root`.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, String> {
        Ok(Self {
            inner: core_web_font::RecordedFontFetch::new(root)?,
        })
    }

    /// `loadRemoteFont(family, style, characters)` answered from the recording: the same metadata,
    /// stylesheet and file the TS recorder's stub fetch returns.
    pub fn load_remote_font(
        &self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Option<FontData> {
        let mut manager = WebFontManager::new().ok()?;
        manager.set_online_font_providers(&[
            (ProviderId::Google, true),
            (ProviderId::Fontsource, true),
        ]);
        manager.set_web_font_fetch(Some(Box::new(self.clone())));
        manager.load_remote_font(family, style, characters)
    }
}

impl WebFontFetch for RecordedFontFetch {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.inner.fetch(url, init)
    }
}

#[doc(hidden)]
pub static TEST_CONFIG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Restores the process's startup web-font configuration for tests that change it.
#[doc(hidden)]
pub fn reset_web_font_config_for_tests() {
    core_web_font::configure_process_fetch_offline();
    provider_config()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    CHOSEN_PROVIDERS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
}

/// Resets the provider defaults to TS's: Google and Fontsource on.
fn reset_provider_defaults() {
    provider_config()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
}

impl crate::FontHost {
    /// `fontManager.setOnlineFontProviders` for the app, whose switches count for every thread's
    /// host, those that exist and those to come, whatever is configured after them.
    pub fn choose_online_font_providers(settings: &[(ProviderId, bool)]) {
        {
            let mut chosen = CHOSEN_PROVIDERS
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if chosen.as_deref() == Some(settings) {
                return;
            }
            chosen.replace(settings.to_vec());
        }
        crate::apply_process_font_config();
    }

    /// Product paths: resolve web fonts through the real blocking HTTP client (`UreqFetch`).
    pub fn configure_live_web_fonts() {
        core_web_font::configure_process_fetch_live();
        reset_provider_defaults();
        crate::apply_process_font_config();
    }

    /// Parity: resolve web fonts from a recorded responses directory through `RecordedFontFetch`.
    pub fn configure_recorded_web_fonts(root: impl AsRef<Path>) -> Result<(), String> {
        core_web_font::configure_process_fetch_recorded(root.as_ref().to_path_buf())?;
        reset_provider_defaults();
        crate::apply_process_font_config();
        Ok(())
    }

    /// Parity for the MCP recorder (`record.ts` calls `installHermeticFonts`: providers off and
    /// no web fetch; recorded responses stay configured for a test that enables a provider).
    pub fn configure_recorded_web_fonts_without_providers(
        root: impl AsRef<Path>,
    ) -> Result<(), String> {
        core_web_font::configure_process_fetch_recorded(root.as_ref().to_path_buf())?;
        provider_config()
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .replace(Vec::new());
        crate::apply_process_font_config();
        Ok(())
    }

    /// Product default: live fetch unless `PAIRDRAW_RUST_FONT_RESPONSES` names a recorded responses
    /// directory (the parity harnesses set it for the CLI binary). A fetch a test already
    /// configured (recorded) is left alone.
    pub fn configure_web_fonts_from_env() -> Result<(), String> {
        if let Some(path) = std::env::var_os("PAIRDRAW_RUST_FONT_RESPONSES") {
            let path = PathBuf::from(path);
            if !path.as_os_str().is_empty() {
                return Self::configure_recorded_web_fonts(path);
            }
        }
        core_web_font::configure_process_fetch_live_if_offline();
        reset_provider_defaults();
        crate::apply_process_font_config();
        Ok(())
    }
}

/// The online providers a new manager starts with: TS's default (Google and Fontsource on)
/// unless a process (the MCP recorder's `installHermeticFonts`) turned them all off.
type ProviderDefaults = std::sync::RwLock<Option<Vec<(ProviderId, bool)>>>;

static PROVIDER_DEFAULTS: LazyLock<ProviderDefaults> =
    LazyLock::new(|| std::sync::RwLock::new(None));

/// What the app's settings chose, which wins over the defaults.
static CHOSEN_PROVIDERS: ProviderDefaults = std::sync::RwLock::new(None);

fn provider_config() -> &'static ProviderDefaults {
    &PROVIDER_DEFAULTS
}

/// TS's `DEFAULT_WEB_FONT_PROVIDER_SETTINGS` (`resolver.ts:33-38`).
const DEFAULT_PROVIDER_SETTINGS: [(ProviderId, bool); 4] = [
    (ProviderId::Google, true),
    (ProviderId::Fontsource, true),
    (ProviderId::Bunny, false),
    (ProviderId::Fontshare, false),
];

fn apply_provider_defaults(resolver: &mut WebFontResolver) {
    let chosen = CHOSEN_PROVIDERS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(settings) = chosen.as_ref() {
        resolver.set_enabled(settings);
        return;
    }
    let defaults = provider_config()
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match defaults.as_ref() {
        Some(settings) => resolver.set_enabled(settings),
        None => resolver.set_enabled(&DEFAULT_PROVIDER_SETTINGS),
    }
}

/// A host's store of downloaded files, as TS `setDownloadedFontCache` takes one.
pub trait DownloadedFontCache {
    fn read(&mut self, family: &str, style: &str, characters: &str) -> Option<Vec<u8>>;
    fn write(&mut self, family: &str, style: &str, data: &[u8], characters: &str);
}

/// Seam for the desktop app (milestone 4) to supply installed system font families
/// (`localFonts.list()` / `localFonts.read()` in TS). Headless hosts install none.
pub trait LocalFontSource {
    fn list_families(&mut self) -> Vec<String>;

    /// Loads the font bytes for an installed system face (`localFonts.read(family, style)` in
    /// TS), or `None` when the host only lists names or lacks the face.
    fn load_face(&mut self, _family: &str, _style: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Where a listed family comes from (`FontFamilySource` in `text/font/sources.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FamilySource {
    Local,
    Bundled,
    Fallback,
    Document,
    Web(ProviderId),
}

impl FamilySource {
    pub fn as_str(self) -> &'static str {
        match self {
            FamilySource::Local => "local",
            FamilySource::Bundled => "bundled",
            FamilySource::Fallback => "fallback",
            FamilySource::Document => "document",
            FamilySource::Web(ProviderId::Google) => "google",
            FamilySource::Web(ProviderId::Fontsource) => "fontsource",
            FamilySource::Web(ProviderId::Bunny) => "bunny",
            FamilySource::Web(ProviderId::Fontshare) => "fontshare",
        }
    }
}

/// One family entry returned by `list_family_options` (`FontFamilyOption`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFamilyOption {
    pub family: String,
    pub source: FamilySource,
}

fn cmp_locale(a: &str, b: &str) -> std::cmp::Ordering {
    let a_units: Vec<u16> = a.encode_utf16().collect();
    let b_units: Vec<u16> = b.encode_utf16().collect();
    locale_compare(&a_units, &b_units)
        .partial_cmp(&0.0)
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// Shared merge of `FontManager.listFamilyOptions` (`packages/core/src/text/font/manager.ts:378-398`):
/// bundled default, enabled online providers (first provider wins), local/host families (override
/// web and bundled), and registered document families (override everything), sorted by
/// `localeCompare`.
fn merge_family_options(
    resolver: &mut WebFontResolver,
    local_families: Vec<String>,
    host_families: &[String],
    registered: Vec<FontFamilyOption>,
) -> Vec<FontFamilyOption> {
    let providers = resolver.enabled_providers();
    let deferred = crate::defer::asker().is_some();
    let web_families: Vec<(ProviderId, Vec<String>)> = providers
        .into_iter()
        .map(|provider| {
            let families = if deferred {
                crate::defer::kept_catalog(provider)
            } else {
                resolver.list_families(provider)
            };
            (provider, families)
        })
        .collect();

    let mut by_family: HashMap<String, FontFamilyOption> = HashMap::new();
    by_family.insert(
        DEFAULT_FONT_FAMILY.to_owned(),
        FontFamilyOption {
            family: DEFAULT_FONT_FAMILY.to_owned(),
            source: FamilySource::Bundled,
        },
    );
    for (provider, families) in web_families {
        for family in families {
            by_family
                .entry(family.clone())
                .or_insert_with(|| FontFamilyOption {
                    family,
                    source: FamilySource::Web(provider),
                });
        }
    }
    for family in local_families
        .into_iter()
        .chain(host_families.iter().cloned())
    {
        by_family.insert(
            family.clone(),
            FontFamilyOption {
                family,
                source: FamilySource::Local,
            },
        );
    }
    for option in registered {
        by_family.insert(option.family.clone(), option);
    }
    let mut options: Vec<FontFamilyOption> = by_family.into_values().collect();
    options.sort_by(|a, b| cmp_locale(&a.family, &b.family));
    options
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

const SANS_SERIF_CANDIDATES: &[&str] = &[DEFAULT_FONT_FAMILY];
const SERIF_CANDIDATES: &[&str] = &[
    "Georgia",
    "Times New Roman",
    "Times",
    "DejaVu Serif",
    "Liberation Serif",
    "Noto Serif",
];
const MONOSPACE_CANDIDATES: &[&str] = &[
    "Menlo",
    "SF Mono",
    "Consolas",
    "Courier New",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Ubuntu Mono",
];

/// `GENERIC_FONT_FAMILY_CLASS` + `GENERIC_FONT_FAMILIES_BY_CLASS`
/// (`packages/scene-graph/src/css/text.ts:135-162`).
fn generic_family_candidates(keyword: &str) -> Option<&'static [&'static str]> {
    match keyword.trim().to_lowercase().as_str() {
        "sans-serif" | "ui-sans-serif" | "system-ui" | "-apple-system" | "blinkmacsystemfont" => {
            Some(SANS_SERIF_CANDIDATES)
        }
        "serif" | "ui-serif" => Some(SERIF_CANDIDATES),
        "monospace" | "ui-monospace" => Some(MONOSPACE_CANDIDATES),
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

/// The process-wide part of a manager's state: what the shared module `fontManager` keeps
/// across sessions in TS. Skia collections stay per thread; only this data moves.
#[derive(Clone, Debug, Default)]
pub(crate) struct ManagerState {
    loaded: Vec<(String, String, Option<LoadedSource>, FontData)>,
    coverage: HashMap<String, BTreeSet<char>>,
    supplemental: HashMap<String, Vec<FontData>>,
    replaced_files: HashMap<String, Vec<FontData>>,
    replaced_families: Vec<String>,
    letter_fallbacks: Vec<String>,
    cjk_fallbacks: Vec<String>,
    exhausted_faces: HashSet<String>,
    host_families: Vec<String>,
}

impl ManagerState {
    /// The shared handle of a loaded face, as `fontManager.loadedData` gives it: cloning the
    /// shared file handle keeps the bytes without copying them.
    pub(crate) fn loaded_data(&self, family: &str, style: &str) -> Option<FontData> {
        let wanted = key(family, style);
        self.loaded
            .iter()
            .find(|(f, st, _, _)| key(f, st) == wanted)
            .map(|(_, _, _, data)| data.clone())
    }

    /// Unions another snapshot into this one; the later writer wins for one face's bytes.
    pub(crate) fn merge(&mut self, other: &ManagerState) {
        for (family, style, source, data) in &other.loaded {
            let held = key(family, style);
            if let Some(slot) = self
                .loaded
                .iter_mut()
                .find(|(known_family, known_style, _, _)| key(known_family, known_style) == held)
            {
                if !slot.3.same_bytes(data) {
                    *slot = (family.clone(), style.clone(), *source, data.clone());
                } else if slot.2.is_none() && source.is_some() {
                    slot.2 = *source;
                }
            } else {
                self.loaded
                    .push((family.clone(), style.clone(), *source, data.clone()));
            }
        }
        for (held, chars) in &other.coverage {
            self.coverage
                .entry(held.clone())
                .or_default()
                .extend(chars.iter().copied());
        }
        for (held, files) in &other.supplemental {
            let slot = self.supplemental.entry(held.clone()).or_default();
            for data in files {
                if !slot.iter().any(|file| file.same_bytes(data)) {
                    slot.push(data.clone());
                }
            }
        }
        for (held, files) in &other.replaced_files {
            let slot = self.replaced_files.entry(held.clone()).or_default();
            for data in files {
                if !slot.iter().any(|file| file.same_bytes(data)) {
                    slot.push(data.clone());
                }
            }
        }
        for family in &other.replaced_families {
            if !self.replaced_families.contains(family) {
                self.replaced_families.push(family.clone());
            }
        }
        for family in &other.letter_fallbacks {
            if !self.letter_fallbacks.contains(family) {
                self.letter_fallbacks.push(family.clone());
            }
        }
        for family in &other.cjk_fallbacks {
            if !self.cjk_fallbacks.contains(family) {
                self.cjk_fallbacks.push(family.clone());
            }
        }
        for held in &other.exhausted_faces {
            if !self
                .loaded
                .iter()
                .any(|(family, style, _, _)| key(family, style) == *held)
            {
                self.exhausted_faces.insert(held.clone());
            }
        }
        self.exhausted_faces.retain(|held| {
            !self
                .loaded
                .iter()
                .any(|(family, style, _, _)| key(family, style) == *held)
        });
        if !other.host_families.is_empty() {
            self.host_families = other.host_families.clone();
        }
    }
}

/// Which `productionFontLoader` candidate wins for a `.pen` read's demand, decided when the
/// demand starts (as TS's resolver evaluates `registered` -> `local` -> `cache` -> `remote` then).
#[derive(Clone, Debug)]
enum PenDemandChoice {
    /// A bundled/local file draws the face.
    Local,
    /// The host's downloaded-font cache held these bytes when the demand started.
    Cache(Vec<u8>),
    /// The node's characters are fetched from a provider when the demand settles.
    Remote,
}

/// One face the `.pen` read's `measureTextNode` demanded (`demandFace`), kept until the union
/// fetch resolves so its own subset replaces the union face.
#[derive(Clone, Debug)]
struct PenDemand {
    key: String,
    family: String,
    style: String,
    characters: String,
    choice: PenDemandChoice,
}

/// The font manager a headless host runs: the bundled faces of `loadFonts`, and the provider
/// downloads behind a stubbed fetch.
pub struct WebFontManager {
    faces: Faces,
    resolver: RefCell<WebFontResolver>,
    cache: Option<Box<dyn DownloadedFontCache>>,
    local_fonts: RefCell<Option<Box<dyn LocalFontSource>>>,
    host_families: Vec<String>,
    loaded: HashMap<String, FontData>,
    loaded_family_names: HashSet<String>,
    sources: HashMap<String, LoadedSource>,
    coverage: HashMap<String, BTreeSet<char>>,
    supplemental: HashMap<String, Vec<FontData>>,
    replaced_files: HashMap<String, Vec<FontData>>,
    replaced_families: HashSet<String>,
    file_names: Vec<(FontData, String)>,
    letter_fallbacks: Vec<String>,
    cjk_fallbacks: Vec<String>,
    exhausted_faces: HashSet<String>,
    pen_demands: Vec<PenDemand>,
    /// Whether a font resolution has run while `pen_demands` was pending, so the demands' fetch
    /// requests are in flight (TS's convert: union loaded, demands settle at the next real await).
    pen_demands_armed: bool,
    /// `registrationGeneration` (`manager.ts:124`): bumped when a face is registered with the
    /// provider, so cached text pictures and missing emoji images refresh.
    registration_generation: u64,
}

impl WebFontManager {
    /// `loadFonts`: the provider and the bundled faces, with the provider settings TS starts
    /// with (Google and Fontsource on).
    pub fn new() -> Result<Self, String> {
        let mut manager = Self::with_faces(Faces::new()?);
        // `loadFonts` loads these three through `fontManager.loadFont`, so the manager knows
        // their files and their source before any other face asks for them.
        for (family, style) in [
            (DEFAULT_FONT_FAMILY, "Regular"),
            (crate::fonts::EMOJI_METRICS_FAMILY, "Regular"),
            (crate::fonts::SECTION_TITLE_FONT_FAMILY, "SemiBold"),
        ] {
            if let Some(data) = bundled_data(family, style) {
                let held = key(family, style);
                manager.loaded.insert(held.clone(), FontData::Static(data));
                manager.loaded_family_names.insert(family.to_owned());
                manager.sources.insert(held, LoadedSource::Bundled);
                manager.registration_generation = manager.registration_generation.wrapping_add(1);
            }
        }
        manager.refresh_faces_metadata();
        Ok(manager)
    }

    /// An empty manager (`FontHost::load_font` over a host that starts with no faces).
    pub fn new_empty() -> Result<Self, String> {
        Ok(Self::with_faces(Faces::new_empty()?))
    }

    /// A manager whose fetch comes from the process configuration (product paths use `UreqFetch`).
    pub fn new_for_product() -> Result<Self, String> {
        let mut manager = Self::new()?;
        manager.apply_configured_fetch();
        Ok(manager)
    }

    /// An empty manager with the configured fetch (`FontHost::load_font`).
    pub fn new_empty_for_product() -> Result<Self, String> {
        let mut manager = Self::new_empty()?;
        manager.apply_configured_fetch();
        Ok(manager)
    }

    fn with_faces(faces: Faces) -> Self {
        let mut resolver = WebFontResolver::new();
        apply_provider_defaults(&mut resolver);
        Self {
            faces,
            resolver: RefCell::new(resolver),
            cache: None,
            local_fonts: RefCell::new(None),
            host_families: Vec::new(),
            loaded: HashMap::new(),
            loaded_family_names: HashSet::new(),
            sources: HashMap::new(),
            coverage: HashMap::new(),
            supplemental: HashMap::new(),
            replaced_files: HashMap::new(),
            replaced_families: HashSet::new(),
            file_names: Vec::new(),
            letter_fallbacks: Vec::new(),
            cjk_fallbacks: Vec::new(),
            exhausted_faces: HashSet::new(),
            pen_demands: Vec::new(),
            pen_demands_armed: false,
            registration_generation: 0,
        }
    }

    /// A manager adopting faces another host already registered.
    pub fn from_faces(faces: Faces) -> Self {
        let loaded = faces.loaded_faces();
        let mut manager = Self::with_faces(faces);
        for (family, style, data) in loaded {
            let held = key(&family, &style);
            if manager.loaded.contains_key(&held) {
                continue;
            }
            // The snapshot already registered every face in its provider and recorded the
            // render names the layout asks for; adopting them must not recompute those names
            // (a replaced family draws under its own file name, as TS's `renderFamily` returns).
            manager.loaded.insert(held.clone(), data);
            manager.loaded_family_names.insert(family.clone());
            manager.sources.insert(held, LoadedSource::Bundled);
        }
        manager
    }

    pub(crate) fn apply_configured_fetch(&mut self) {
        if let Some(fetch) = process_web_font_fetch() {
            self.set_web_font_fetch(Some(fetch));
        }
    }

    /// Re-applies the process fetch and provider defaults after a process-wide configuration.
    pub(crate) fn apply_process_config(&mut self) {
        apply_provider_defaults(&mut self.resolver.borrow_mut());
        // `Offline` clears a fetch a previous configuration installed.
        let fetch = process_web_font_fetch();
        self.set_web_font_fetch(fetch);
    }

    /// A fresh `Faces` with every face this manager loaded, its shards, render names and
    /// fallback families (the renderer's snapshot of the manager's state).
    pub fn snapshot_faces(&mut self) -> Result<Faces, String> {
        let mut faces = Faces::new_empty()?;
        let entries = self.loaded_entries();
        for (family, style, _, data) in &entries {
            let _ = faces.register_data(family, style, data);
        }
        let named = self.faces.named_files().to_vec();
        for (name, data) in named {
            faces.register_named(&name, &data);
        }
        let metadata = self.render_metadata();
        apply_render_metadata(&mut faces, metadata);
        Ok(faces)
    }

    /// Re-records render names and fallbacks on the shared faces after a load.
    pub(crate) fn refresh_faces_metadata(&mut self) {
        self.copy_render_metadata();
    }

    /// Marks a face as tried and exhausted by font resolution (`prepare.ts:116`).
    pub(crate) fn mark_face_exhausted(&mut self, family: &str, style: &str) {
        let held = key(family, style);
        if !self.loaded.contains_key(&held) {
            self.exhausted_faces.insert(held);
        }
    }

    /// The manager's state for the process-wide store.
    pub(crate) fn export_state(&self) -> ManagerState {
        ManagerState {
            loaded: self.loaded_entries(),
            coverage: self.coverage.clone(),
            supplemental: self.supplemental.clone(),
            replaced_files: self.replaced_files.clone(),
            replaced_families: self.replaced_families.iter().cloned().collect(),
            letter_fallbacks: self.letter_fallbacks.clone(),
            cjk_fallbacks: self.cjk_fallbacks.clone(),
            exhausted_faces: self.exhausted_faces.clone(),
            host_families: self.host_families.clone(),
        }
    }

    /// Merges state another session loaded into this manager.
    pub(crate) fn import_state(&mut self, state: &ManagerState) {
        let mut changed = false;
        for (family, style, source, data) in &state.loaded {
            let held = key(family, style);
            if self
                .loaded
                .get(&held)
                .is_some_and(|existing| existing.same_bytes(data))
            {
                if let Some(source) = source {
                    self.sources.insert(held, *source);
                }
                self.loaded_family_names.insert(family.clone());
                continue;
            }
            if let Some(source) = source {
                self.mark_loaded(family, style, data.clone(), *source);
            } else {
                self.register_and_cache(family, style, data.clone(), None);
            }
            self.loaded_family_names.insert(family.clone());
            changed = true;
        }
        for (held, chars) in &state.coverage {
            self.coverage
                .entry(held.clone())
                .or_default()
                .extend(chars.iter().copied());
        }
        for (held, files) in &state.supplemental {
            let Some((family, style)) = held.rsplit_once('|') else {
                continue;
            };
            for data in files {
                self.register_supplemental(family, style, data.clone());
            }
        }
        for (held, files) in &state.replaced_files {
            let slot = self.replaced_files.entry(held.clone()).or_default();
            for data in files {
                if !slot.iter().any(|file| file.same_bytes(data)) {
                    slot.push(data.clone());
                    changed = true;
                }
            }
        }
        for family in &state.replaced_families {
            if self.replaced_families.insert(family.clone()) {
                changed = true;
            }
        }
        for family in &state.letter_fallbacks {
            if !self.letter_fallbacks.iter().any(|known| known == family) {
                self.letter_fallbacks.push(family.clone());
                changed = true;
            }
        }
        for family in &state.cjk_fallbacks {
            if !self.cjk_fallbacks.iter().any(|known| known == family) {
                self.cjk_fallbacks.push(family.clone());
                changed = true;
            }
        }
        for held in &state.exhausted_faces {
            if !self.loaded.contains_key(held) && self.exhausted_faces.insert(held.clone()) {
                changed = true;
            }
        }
        if !state.host_families.is_empty() && self.host_families != state.host_families {
            self.host_families = state.host_families.clone();
        }
        if changed {
            self.refresh_faces_metadata();
        }
    }

    /// Every face this manager holds loaded, with its source.
    pub fn loaded_entries(&self) -> Vec<(String, String, Option<LoadedSource>, FontData)> {
        self.loaded
            .iter()
            .filter_map(|(held, data)| {
                let (family, style) = held.rsplit_once('|')?;
                Some((
                    family.to_owned(),
                    style.to_owned(),
                    self.sources.get(held).copied(),
                    data.clone(),
                ))
            })
            .collect()
    }

    /// `shardData(family, style)`: the files after the style's own.
    pub fn shard_data(&self, family: &str, style: &str) -> Vec<FontData> {
        self.supplemental
            .get(&key(family, style))
            .cloned()
            .unwrap_or_default()
    }

    /// `loadedData(family, style)`: the bytes loaded for the style, even when the provider
    /// rejected the face (`registerAndCache` keeps them like TS's `loadedFamilies`).
    pub fn loaded_data(&self, family: &str, style: &str) -> Option<Vec<u8>> {
        self.loaded
            .get(&key(family, style))
            .map(|data| data.bytes().to_vec())
    }

    fn render_metadata(&mut self) -> RenderMetadata {
        let keys: Vec<String> = self.loaded.keys().cloned().collect();
        let mut metadata = RenderMetadata::default();
        for held in keys {
            let Some((family, style)) = held.rsplit_once('|') else {
                continue;
            };
            let family = family.to_owned();
            let style = style.to_owned();
            let render = self.render_family(&family, &style);
            let shards = self.render_shard_families(&family, &style);
            metadata.render_names.push((family, style, render, shards));
        }
        metadata.letter = self.letter_fallbacks.clone();
        metadata.cjk = self.cjk_fallbacks.clone();
        metadata.exhausted = self
            .exhausted_faces
            .iter()
            .filter_map(|held| {
                let (family, style) = held.rsplit_once('|')?;
                Some((family.to_owned(), style.to_owned()))
            })
            .collect();
        metadata
    }

    fn copy_render_metadata(&mut self) {
        let metadata = self.render_metadata();
        apply_render_metadata(&mut self.faces, metadata);
    }

    /// The faces this manager loaded, ready for a renderer and paragraph builder.
    pub fn into_faces(mut self) -> Faces {
        self.copy_render_metadata();
        self.faces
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
        self.resolver.borrow_mut().set_enabled(settings);
    }

    /// `enabledOnlineFontProviders`.
    pub fn enabled_online_font_providers(&self) -> Vec<ProviderId> {
        self.resolver.borrow().enabled_providers()
    }

    /// `setWebFontFetch`.
    pub fn set_web_font_fetch(&mut self, fetcher: Option<Box<dyn WebFontFetch>>) {
        self.resolver.borrow_mut().set_remote_fetch(fetcher);
    }

    /// `setDownloadedFontCache`.
    pub fn set_downloaded_font_cache(&mut self, cache: Option<Box<dyn DownloadedFontCache>>) {
        self.cache = cache;
    }

    /// `resetWebFontFailures`.
    pub fn reset_web_font_failures(&mut self, family: Option<&str>, style: Option<&str>) {
        self.resolver.borrow_mut().reset_failures(family, style);
    }

    /// `setHostFontCatalog` (family names): the system font families a desktop host lists.
    pub fn set_host_font_families(&mut self, families: Vec<String>) {
        self.host_families = families;
    }

    /// Installs the desktop local-font source seam (`localFonts.list()`).
    pub fn set_local_font_source(&mut self, source: Option<Box<dyn LocalFontSource>>) {
        *self.local_fonts.borrow_mut() = source;
    }

    /// `markLoaded(family, style, data, source)`: registers a font file the caller already has.
    pub fn mark_loaded(
        &mut self,
        family: &str,
        style: &str,
        data: FontData,
        source: LoadedSource,
    ) -> FontData {
        let loaded = self.register_and_cache(family, style, data, Some(source));
        self.refresh_faces_metadata();
        loaded
    }

    /// `registeredFamilyOptions`: families loaded from font files (`LoadedSource::Registered`),
    /// reported with source `Document`, sorted by `localeCompare`.
    pub fn registered_family_options(&self) -> Vec<FontFamilyOption> {
        let mut options: Vec<FontFamilyOption> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for held in self.loaded.keys() {
            let Some(sep) = held.rfind('|') else {
                continue;
            };
            let family = &held[..sep];
            if seen.contains(family) || self.sources.get(held) != Some(&LoadedSource::Registered) {
                continue;
            }
            seen.insert(family);
            options.push(FontFamilyOption {
                family: family.to_owned(),
                source: FamilySource::Document,
            });
        }
        options.sort_by(|a, b| cmp_locale(&a.family, &b.family));
        options
    }

    /// `listFamilyOptions` (`packages/core/src/text/font/manager.ts:378-398`).
    pub fn list_family_options(&self) -> Vec<FontFamilyOption> {
        let local_families = self
            .local_fonts
            .borrow_mut()
            .as_mut()
            .map(|source| source.list_families())
            .unwrap_or_default();
        let registered = self.registered_family_options();
        let mut resolver = self.resolver.borrow_mut();
        merge_family_options(
            &mut resolver,
            local_families,
            &self.host_families,
            registered,
        )
    }

    /// `listFamilies` (`packages/core/src/text/font/manager.ts:355-358`).
    pub fn list_families(&self) -> Vec<String> {
        self.list_family_options()
            .into_iter()
            .map(|option| option.family)
            .collect()
    }

    /// `loadFont(family, style, characters)`: the file a text draws in, from whatever source has
    /// it, or `None` when none does.
    pub fn load_font(&mut self, family: &str, style: &str, characters: &str) -> Option<FontData> {
        let loaded = self.find_font(family, style, characters);
        self.refresh_faces_metadata();
        loaded
    }

    fn find_font(&mut self, family: &str, style: &str, characters: &str) -> Option<FontData> {
        if is_generic_family(family) {
            return self.load_generic_font(family, style);
        }
        let loaded = self.loaded.get(&key(family, style)).cloned();
        if let Some(loaded) = loaded {
            return self.with_remote_coverage(family, style, loaded, characters);
        }
        if let Some(installed) = self.load_installed_font(family, style) {
            return Some(installed);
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
        let loaded = self.download_font(family, style, characters);
        self.refresh_faces_metadata();
        loaded
    }

    /// `loadBundledFont` (the bundled files draw this face).
    pub fn load_bundled_face(&mut self, family: &str, style: &str) -> bool {
        let loaded = self.load_bundled_font(family, style).is_some();
        self.refresh_faces_metadata();
        loaded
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
    /// `generation()` (`manager.ts:227`): the registration generation of the loaded faces.
    pub fn generation(&self) -> u64 {
        self.registration_generation
    }

    /// `isLoaded(family)`.
    pub fn is_loaded(&self, family: &str) -> bool {
        self.loaded_family_names.contains(family)
    }

    /// The loaded script fallback families, letter scripts then CJK.
    pub(crate) fn fallback_families(&self) -> (&[String], &[String]) {
        (&self.letter_fallbacks, &self.cjk_fallbacks)
    }

    pub(crate) fn push_letter_fallback(&mut self, family: &str) {
        if !self.letter_fallbacks.iter().any(|known| known == family) {
            self.letter_fallbacks.push(family.to_owned());
            self.refresh_faces_metadata();
        }
    }

    pub(crate) fn push_cjk_fallback(&mut self, family: &str) {
        if !self.cjk_fallbacks.iter().any(|known| known == family) {
            self.cjk_fallbacks.push(family.to_owned());
            self.refresh_faces_metadata();
        }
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
            // A family that came in several files covers its text with all of them.
            if crate::defer::asker().is_some() {
                for shard in self.supplemental.get(&held).cloned().unwrap_or_default() {
                    self.register_supplemental(family, style, shard);
                }
            }
            let source = self.sources.get(&held).copied();
            return Some(self.register_and_cache(family, style, data, source));
        }
        None
    }

    /// `downloadFont`: the provider fetch, its named-instance check, and its cache write.
    fn download_font(&mut self, family: &str, style: &str, characters: &str) -> Option<FontData> {
        self.download_font_in(family, style, characters, true)
    }

    /// Records the faces a text node demands while a `.pen` read lays out on read: TS's
    /// `measureTextNode` -> `isNodeFontLoaded` -> `requiredFacesReadiness` -> `demandFace` runs
    /// before `if (!node.text)`, deduplicates by the resolver's face key, and skips a face
    /// already loaded (`isStyleLoaded`).
    #[doc(hidden)]
    pub fn record_pen_read_demands(&mut self, node: &SceneNode) {
        if node.type_.value() != Some(&NodeType::Text) {
            return;
        }
        let characters = node
            .text
            .value()
            .map(|text| String::from_utf16_lossy(&text.0))
            .unwrap_or_default();
        let mut faces: Vec<(String, String)> = Vec::new();
        let (family, style) = crate::text_font_face(node, None);
        faces.push((family, style));
        if let Some(runs) = node.style_runs.value() {
            for run in runs {
                let (family, style) = crate::text_font_face(node, Some(&run.style));
                if !faces.iter().any(|(f, s)| f == &family && s == &style) {
                    faces.push((family, style));
                }
            }
        }
        for (family, style) in faces {
            // `registered`: `demandFace` returns before starting a demand when the style is loaded,
            // and the resolver's first candidate (`isStyleLoaded`) would answer true as well.
            if self.is_style_loaded(&family, &style) {
                continue;
            }
            let demand_key = format!(
                "face:{}:{}",
                family.trim().to_lowercase(),
                style.to_lowercase()
            );
            if self
                .pen_demands
                .iter()
                .any(|demand| demand.key == demand_key)
            {
                continue;
            }
            // `local` -> `cache` -> `remote`, evaluated now, when the demand starts (REVV 5):
            // a union fetch that writes the cache before settlement must not change this choice.
            let choice = if bundled_data(&family, &style).is_some() {
                PenDemandChoice::Local
            } else if let Some(bytes) = self.read_downloaded_font(&family, &style, "") {
                PenDemandChoice::Cache(bytes)
            } else {
                PenDemandChoice::Remote
            };
            self.pen_demands.push(PenDemand {
                key: demand_key,
                family,
                style,
                characters: characters.clone(),
                choice,
            });
        }
    }

    /// Settles the demands recorded during a `.pen` read once the union faces have loaded, as
    /// TS's pending `demandFace` resolutions land after the union fetch under the recorded fetch:
    /// the candidate order is registered (false when the demand started), local (installed or
    /// bundled), cache, then remote with the node's own text, which replaces the union face and
    /// keeps it as a supplemental shard.
    #[doc(hidden)]
    pub fn settle_pen_demands(&mut self) {
        self.pen_demands_armed = false;
        let demands = std::mem::take(&mut self.pen_demands);
        if demands.is_empty() {
            return;
        }
        let mut changed = false;
        for demand in demands {
            match demand.choice {
                PenDemandChoice::Local => {
                    if !self.is_style_loaded(&demand.family, &demand.style)
                        && self
                            .load_bundled_font(&demand.family, &demand.style)
                            .is_some()
                    {
                        changed = true;
                    }
                }
                PenDemandChoice::Cache(bytes) => {
                    let data = FontData::Owned(Arc::from(bytes));
                    self.register_and_cache(
                        &demand.family,
                        &demand.style,
                        data,
                        Some(LoadedSource::Cache),
                    );
                    changed = true;
                }
                PenDemandChoice::Remote => {
                    if self
                        .load_face_subset(&demand.family, &demand.style, &demand.characters)
                        .is_some()
                    {
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.refresh_faces_metadata();
        }
    }

    /// A font resolution ran while the `.pen` read's demands were pending: TS's demand fetches
    /// are now in flight, so the next real await settles them (convert after `measureDocumentText`).
    pub(crate) fn arm_pen_demands(&mut self) {
        if !self.pen_demands.is_empty() {
            self.pen_demands_armed = true;
        }
    }

    /// Settles the `.pen` read's pending demands only when a font resolution has run since the
    /// read (the demands' requests are then in flight, as TS's convert leaves them after
    /// `measureDocumentText`): a fig write with no resolved faces leaves them for the preview.
    pub(crate) fn settle_pen_demands_if_armed(&mut self) {
        if self.pen_demands_armed {
            self.settle_pen_demands();
        }
    }

    /// `demandFace` over a face already loaded: the per-node demand TS starts while it lays out
    /// the `.pen` read, whose fetch resolved after the union load and replaced the union face
    /// with this node's own subset.
    pub fn load_face_subset(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
    ) -> Option<FontData> {
        let loaded = self.download_font_in(family, style, characters, false);
        self.refresh_faces_metadata();
        loaded
    }

    fn download_font_in(
        &mut self,
        family: &str,
        style: &str,
        characters: &str,
        merge_coverage: bool,
    ) -> Option<FontData> {
        let coverage = self.coverage.get(&key(family, style)).cloned();
        if merge_coverage
            && !characters.is_empty()
            && coverage.as_ref().is_some_and(|coverage| {
                characters
                    .chars()
                    .all(|character| coverage.contains(&character))
            })
        {
            return self.loaded.get(&key(family, style)).cloned();
        }
        // A `.pen` read's pending demands were requested before this new provider fetch; TS's
        // fetch await lets their responses settle first (REVV 4: set_text's new face replaces
        // the demand's subset, keeping the union and the subset as shards).
        if self.pen_demands_armed && !self.pen_demands.is_empty() {
            self.settle_pen_demands();
        }
        let requested = if merge_coverage {
            let mut requested = coverage
                .as_ref()
                .map(|coverage| coverage.iter().collect::<String>())
                .unwrap_or_default();
            requested.push_str(characters);
            normalized_coverage_text(&requested)
        } else {
            normalized_coverage_text(characters)
        };
        if let Some(ask) = crate::defer::asker() {
            let loaded = self.loaded.get(&key(family, style)).cloned();
            // A whole file draws more than the characters it was asked for.
            let drawn = loaded.is_some()
                && requested.chars().all(|character| {
                    character.is_control()
                        || coverage
                            .as_ref()
                            .is_some_and(|coverage| coverage.contains(&character))
                        || self.has_glyph(family, style, character)
                });
            let online = {
                let resolver = self.resolver.borrow();
                resolver.has_remote_fetch() && !resolver.enabled_providers().is_empty()
            };
            if merge_coverage && !drawn && (online || crate::defer::keeps()) {
                ask(crate::WantedFont {
                    family: family.to_owned(),
                    style: style.to_owned(),
                    characters: requested.clone(),
                });
            }
            if !drawn {
                return None;
            }
            if let Some(coverage) = self.coverage.get_mut(&key(family, style)) {
                coverage.extend(requested.chars());
            }
            return loaded;
        }
        let normalized = normalize_font_family(family);
        let families = if normalized == family {
            vec![family.to_owned()]
        } else {
            vec![family.to_owned(), normalized]
        };
        let resolved = self
            .resolver
            .borrow_mut()
            .fetch_font(&families, style, &requested)?;
        self.keep_web_font(family, style, &requested, resolved)
    }

    /// The face a deferred download brought.
    pub(crate) fn accept_web_font(
        &mut self,
        wanted: &crate::WantedFont,
        resolved: core_web_font::ResolvedWebFont,
    ) -> bool {
        let requested = normalized_coverage_text(&wanted.characters);
        let kept = self
            .keep_web_font(&wanted.family, &wanted.style, &requested, resolved)
            .is_some();
        self.refresh_faces_metadata();
        kept
    }

    /// `downloadFont` after its fetch: the named-instance check, the cache write, the faces.
    fn keep_web_font(
        &mut self,
        family: &str,
        style: &str,
        requested: &str,
        resolved: core_web_font::ResolvedWebFont,
    ) -> Option<FontData> {
        let primary = resolved.buffers.first()?.clone();
        let data = FontData::Owned(Arc::from(primary));
        if !names_weight(style) && !has_named_instance(data.bytes(), style) {
            return None;
        }
        self.write_downloaded_font(family, style, data.bytes(), requested);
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

    /// `loadInstalledFont`: asks the desktop local-font source for `family`/`style` and
    /// registers its bytes under `LoadedSource::Local`.
    fn load_installed_font(&mut self, family: &str, style: &str) -> Option<FontData> {
        let bytes = self
            .local_fonts
            .borrow_mut()
            .as_mut()?
            .load_face(family, style)?;
        let data = FontData::Owned(Arc::from(bytes));
        Some(self.register_and_cache(family, style, data, Some(LoadedSource::Local)))
    }

    /// `loadGenericFont`: a CSS keyword draws the first concrete family of its class the host
    /// has, else a bundled one (`packages/core/src/text/font/manager.ts:545-555`).
    fn load_generic_font(&mut self, keyword: &str, style: &str) -> Option<FontData> {
        let candidates = generic_family_candidates(keyword)?;
        for candidate in candidates {
            if let Some(installed) = self.load_installed_font(candidate, style) {
                return Some(self.register_and_cache(
                    keyword,
                    style,
                    installed,
                    Some(LoadedSource::Local),
                ));
            }
            if let Some(bundled) = self.load_bundled_font(candidate, style) {
                return Some(self.register_and_cache(
                    keyword,
                    style,
                    bundled,
                    Some(LoadedSource::Bundled),
                ));
            }
        }
        None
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
        self.exhausted_faces.remove(&held);
        self.registration_generation = self.registration_generation.wrapping_add(1);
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
        self.registration_generation = self.registration_generation.wrapping_add(1);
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
        self.registration_generation = self.registration_generation.wrapping_add(1);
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

#[derive(Default)]
struct RenderMetadata {
    render_names: Vec<(String, String, String, Vec<String>)>,
    letter: Vec<String>,
    cjk: Vec<String>,
    exhausted: Vec<(String, String)>,
}

fn apply_render_metadata(target: &mut Faces, metadata: RenderMetadata) {
    for (family, style, render, shards) in metadata.render_names {
        target.set_render_family(&family, &style, render);
        target.set_shard_families(&family, &style, shards);
    }
    target.set_fallback_families(metadata.letter, metadata.cjk);
    target.set_exhausted_faces(metadata.exhausted);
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
