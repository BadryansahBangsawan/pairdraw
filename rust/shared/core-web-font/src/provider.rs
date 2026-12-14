//! The provider surface the resolver talks to, as `unifont`'s providers do: what a family offers,
//! and the faces a request resolves to. Every value is already normalised (weights as strings,
//! ranges as `"min max"`), as unifont normalises them before a provider sees them.

use crate::fetch::WebFontFetch;
use crate::providers;

/// One provider setting (`WEB_FONT_PROVIDER_IDS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProviderId {
    Google,
    Fontsource,
    Bunny,
    Fontshare,
}

impl ProviderId {
    /// `WEB_FONT_PROVIDER_IDS`, in the order the resolver asks them.
    pub const ALL: [ProviderId; 4] = [
        ProviderId::Google,
        ProviderId::Fontsource,
        ProviderId::Bunny,
        ProviderId::Fontshare,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProviderId::Google => "google",
            ProviderId::Fontsource => "fontsource",
            ProviderId::Bunny => "bunny",
            ProviderId::Fontshare => "fontshare",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            ProviderId::Google => "Google Fonts",
            ProviderId::Fontsource => "Fontsource",
            ProviderId::Bunny => "Bunny Fonts",
            ProviderId::Fontshare => "Fontshare",
        }
    }

    /// `DEFAULT_WEB_FONT_PROVIDER_SETTINGS`.
    pub fn default_enabled(self) -> bool {
        matches!(self, ProviderId::Google | ProviderId::Fontsource)
    }
}

/// `DEFAULT_WEB_FONT_PROVIDER_SETTINGS`.
pub const DEFAULT_PROVIDER_SETTINGS: [bool; 4] = [true, true, false, false];

/// A face's weight: a number, or the `"min max"` range of a variable file.
#[derive(Clone, Debug, PartialEq)]
pub enum FaceWeight {
    Number(f64),
    Range(String),
}

/// `RemoteFontSource`.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteSource {
    pub url: String,
    pub format: Option<String>,
}

/// `FontFaceData.src`.
#[derive(Clone, Debug, PartialEq)]
pub enum FontSource {
    Local { name: String },
    Remote(RemoteSource),
}

/// `FontFaceData.meta`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FaceMeta {
    pub priority: Option<i64>,
    pub subset: Option<String>,
}

/// One face `resolveFont` reports.
#[derive(Clone, Debug, PartialEq)]
pub struct FontFace {
    pub src: Vec<FontSource>,
    pub weight: Option<FaceWeight>,
    pub style: Option<String>,
    pub stretch: Option<String>,
    pub display: Option<String>,
    pub unicode_range: Option<Vec<String>>,
    pub meta: Option<FaceMeta>,
}

/// `ResolveFontResult`: the faces a request resolved to, and the generic fallbacks it names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolveResult {
    pub fonts: Vec<FontFace>,
    pub fallbacks: Vec<String>,
}

/// A variation axis a provider publishes.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub tag: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
}

/// `getFontProperties`: what a family offers, before anything downloads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FontProperties {
    pub axes: Vec<Axis>,
    pub formats: Vec<String>,
    pub styles: Vec<String>,
    pub subsets: Vec<String>,
    pub weights: Vec<String>,
}

/// A `variableAxis` request value: one value, or an inclusive range.
#[derive(Clone, Debug, PartialEq)]
pub enum AxisValue {
    Single(String),
    Range(String, String),
}

/// The options the resolver asks a provider to resolve with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolveOptions {
    pub weights: Vec<String>,
    pub styles: Vec<String>,
    pub formats: Vec<String>,
    pub subsets: Vec<String>,
    pub variable_axis: Vec<(String, Vec<AxisValue>)>,
    /// `options.google.experimental.glyphs[0]`: the text a glyph subset is cut to.
    pub glyphs: Option<String>,
}

impl ResolveOptions {
    /// The options as unifont's storage keys a resolved family: the fields it hashes, in order.
    pub fn cache_key(&self) -> String {
        let axis: Vec<String> = self
            .variable_axis
            .iter()
            .map(|(tag, values)| {
                let values: Vec<String> = values
                    .iter()
                    .map(|value| match value {
                        AxisValue::Single(value) => value.clone(),
                        AxisValue::Range(min, max) => format!("{min}..{max}"),
                    })
                    .collect();
                format!("{tag}:{}", values.join(","))
            })
            .collect();
        format!(
            "{}|{}|{}|{}|{}|{}",
            self.weights.join(","),
            self.styles.join(","),
            self.formats.join(","),
            self.subsets.join(","),
            axis.join(";"),
            self.glyphs.clone().unwrap_or_default()
        )
    }
}

/// One provider as unifont's per-provider object: metadata is fetched when it is made.
pub trait WebFontProvider {
    fn list_fonts(&mut self, fetch: &mut dyn WebFontFetch) -> Vec<String>;
    fn font_properties(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
    ) -> Option<FontProperties>;
    fn resolve_font(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
        options: &ResolveOptions,
    ) -> Option<ResolveResult>;
}

/// The providers behind one setting, made on first use as `initializeProviders` does.
pub struct ProviderSet {
    id: ProviderId,
    providers: Vec<Option<Result<Box<dyn WebFontProvider>, String>>>,
}

impl ProviderSet {
    pub fn new(id: ProviderId) -> Self {
        let count = if id == ProviderId::Google { 2 } else { 1 };
        let mut providers = Vec::with_capacity(count);
        for _ in 0..count {
            providers.push(None);
        }
        Self { id, providers }
    }

    fn provider(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        index: usize,
    ) -> Option<&mut Box<dyn WebFontProvider>> {
        if self.providers[index].is_none() {
            let made = providers::create_provider(self.id, index, fetch);
            self.providers[index] = Some(made);
        }
        match &mut self.providers[index] {
            Some(Ok(provider)) => Some(provider),
            _ => None,
        }
    }

    /// The first provider of the set with an answer.
    pub fn font_properties(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
    ) -> Option<FontProperties> {
        for index in 0..self.providers.len() {
            let Some(provider) = self.provider(fetch, index) else {
                continue;
            };
            if let Some(properties) = provider.font_properties(fetch, family) {
                return Some(properties);
            }
        }
        None
    }

    /// The first provider of the set that resolves the family, its empty answer included.
    pub fn resolve_font(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
        options: &ResolveOptions,
    ) -> Option<ResolveResult> {
        for index in 0..self.providers.len() {
            let Some(provider) = self.provider(fetch, index) else {
                continue;
            };
            if let Some(result) = provider.resolve_font(fetch, family, options) {
                return Some(result);
            }
        }
        None
    }

    pub fn list_fonts(&mut self, fetch: &mut dyn WebFontFetch) -> Vec<String> {
        let mut families: Vec<String> = Vec::new();
        for index in 0..self.providers.len() {
            let Some(provider) = self.provider(fetch, index) else {
                continue;
            };
            for family in provider.list_fonts(fetch) {
                if !families.contains(&family) {
                    families.push(family);
                }
            }
        }
        families
    }
}
