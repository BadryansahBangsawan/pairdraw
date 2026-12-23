use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::Value;

use crate::css::{extract_font_face_data, split_css_into_subsets};
use crate::fetch::{FetchError, FetchInit, FetchResponse, WebFontFetch};
use crate::provider::{FontSource, ProviderId, ResolveOptions};
use crate::resolver::{WebFontResolver, web_font_subsets_for_text};

const RESPONSES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/fonts/responses");
const RECORDED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../parity/fonts/recorded.json"
);

/// A fetch serving the recorded bodies, logging every URL in order, as the TS stub does.
struct StubFetch {
    root: PathBuf,
    manifest: HashMap<String, (u16, String, String)>,
    urls: Vec<String>,
}

impl StubFetch {
    fn new() -> Self {
        let root = PathBuf::from(RESPONSES);
        let manifest: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("manifest.json")).expect("the manifest reads"),
        )
        .expect("the manifest parses");
        let mut entries = HashMap::new();
        if let Some(exact) = manifest.get("exact").and_then(Value::as_object) {
            for (url, entry) in exact {
                entries.insert(
                    url.clone(),
                    (
                        entry.get("status").and_then(Value::as_u64).unwrap_or(200) as u16,
                        entry
                            .get("contentType")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                        entry
                            .get("file")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                    ),
                );
            }
        }
        Self {
            root,
            manifest: entries,
            urls: Vec::new(),
        }
    }
}

impl WebFontFetch for StubFetch {
    fn fetch(&mut self, url: &str, _init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.urls.push(url.to_owned());
        match self.manifest.get(url) {
            Some((status, content_type, file)) => {
                let body = std::fs::read(self.root.join(file))
                    .map_err(|error| FetchError(error.to_string()))?;
                Ok(FetchResponse {
                    status: *status,
                    headers: vec![("content-type".to_owned(), content_type.clone())],
                    body,
                })
            }
            None => Ok(FetchResponse::new(404, Vec::new())),
        }
    }
}

type SharedStub = Rc<RefCell<StubFetch>>;

impl WebFontFetch for SharedStub {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.borrow_mut().fetch(url, init)
    }
}

fn recorded() -> Value {
    serde_json::from_str(&std::fs::read_to_string(RECORDED).expect("the recording reads"))
        .expect("the recording parses")
}

fn recorded_urls(name: &str) -> Vec<String> {
    let records = recorded();
    let case = records
        .as_array()
        .and_then(|cases| {
            cases
                .iter()
                .find(|case| case.get("name").and_then(Value::as_str) == Some(name))
        })
        .unwrap_or_else(|| panic!("the recording has a case named {name}"));
    case.get("urls")
        .and_then(Value::as_array)
        .map(|urls| {
            urls.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn resolver(settings: &[(ProviderId, bool)]) -> (WebFontResolver, SharedStub) {
    let stub: SharedStub = Rc::new(RefCell::new(StubFetch::new()));
    let mut resolver = WebFontResolver::new();
    resolver.set_enabled(settings);
    resolver.set_remote_fetch(Some(Box::new(stub.clone())));
    (resolver, stub)
}

fn families(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn google_resolves_a_static_face_in_the_recorded_order() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Google, true)]);
    let resolved = resolver
        .fetch_font(&families(&["PT Sans"]), "Regular", "")
        .expect("a face resolves");
    assert_eq!(resolved.provider, ProviderId::Google);
    assert_eq!(
        resolved.buffers.len(),
        4,
        "the four latin/cyrillic subset files"
    );
    assert!(
        !crate::is_woff2(&resolved.buffers[0]),
        "the WOFF2 file decodes to an sfnt"
    );
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("google_static_regular_woff2")
    );
}

#[test]
fn google_asks_css2_three_times_for_the_formats_it_serves() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Google, true)]);
    resolver
        .fetch_font(&families(&["PT Sans"]), "Bold", "")
        .expect("a face resolves");
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("google_static_bold_ttf"),
        "woff2, ttf and woff each ask Google's stylesheet"
    );
}

#[test]
fn a_variable_google_face_asks_for_its_ranges() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Google, true)]);
    let resolved = resolver
        .fetch_font(&families(&["Geist"]), "Regular", "")
        .expect("a face resolves");
    assert_eq!(resolved.buffers.len(), 5, "the five Geist subset files");
    let urls = stub.borrow().urls.clone();
    assert!(
        urls.iter()
            .any(|url| url.contains("family=Geist:ital,wght@0,100..900")),
        "{urls:?}"
    );
}

#[test]
fn a_glyph_request_splits_covered_and_text_faces() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Google, true)]);
    let resolved = resolver
        .fetch_font(&families(&["Geist"]), "Regular", "Hello")
        .expect("a face resolves");
    assert_eq!(resolved.buffers.len(), 1);
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("google_glyph_subset_and_coverage_refetch")[..8],
        "a curated face covers too little, so the text subset is fetched for each format"
    );
}

#[test]
fn material_symbols_resolve_from_the_icon_catalogue() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Google, true)]);
    let resolved = resolver
        .fetch_font(&families(&["Material Symbols Rounded"]), "ExtraLight", "")
        .expect("an icon face resolves");
    assert_eq!(resolved.buffers.len(), 1);
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("google_icons_material_symbols")
    );
}

#[test]
fn fontsource_resolves_a_variable_shard_for_the_covered_subset() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Fontsource, true)]);
    let resolved = resolver
        .fetch_font(&families(&["Noto Sans Arabic"]), "Regular", "Aم")
        .expect("a face resolves");
    assert_eq!(resolved.provider, ProviderId::Fontsource);
    assert_eq!(resolved.buffers.len(), 2, "the latin and arabic shards");
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("fontsource_variable_shards_covered")
    );
}

#[test]
fn an_uncovered_character_falls_back_to_the_first_face() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Fontsource, true)]);
    let resolved = resolver
        .fetch_font(&families(&["Noto Sans Arabic"]), "Regular", "語")
        .expect("a face resolves");
    assert_eq!(resolved.buffers.len(), 1);
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("fontsource_variable_shards_uncovered_default")
    );
}

#[test]
fn fontsource_serves_a_static_italic_face() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Fontsource, true)]);
    resolver
        .fetch_font(&families(&["Aileron"]), "Bold Italic", "")
        .expect("a face resolves");
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("fontsource_static_bold_italic")
    );
}

#[test]
fn bunny_and_fontshare_serve_their_stylesheets() {
    let (mut bunny, bunny_stub) = resolver(&[(ProviderId::Bunny, true)]);
    bunny
        .fetch_font(&families(&["Alef"]), "Bold", "")
        .expect("a bunny face resolves");
    assert_eq!(bunny_stub.borrow().urls, recorded_urls("bunny_static_bold"));

    let (mut fontshare, fontshare_stub) = resolver(&[(ProviderId::Fontshare, true)]);
    fontshare
        .fetch_font(&families(&["General Sans"]), "Regular", "")
        .expect("a fontshare face resolves");
    assert_eq!(
        fontshare_stub.borrow().urls,
        recorded_urls("fontshare_variable")
    );
}

#[test]
fn a_family_google_lacks_falls_through_to_fontsource() {
    let (mut resolver, stub) =
        resolver(&[(ProviderId::Google, true), (ProviderId::Fontsource, true)]);
    let resolved = resolver
        .fetch_font(&families(&["Aileron"]), "Bold Italic", "")
        .expect("a face resolves");
    assert_eq!(resolved.provider, ProviderId::Fontsource);
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("provider_fallback_google_to_fontsource")
    );
}

#[test]
fn a_failed_family_is_not_asked_again() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Google, true)]);
    assert!(
        resolver
            .fetch_font(&families(&["No Such Family"]), "Regular", "")
            .is_none()
    );
    let first = stub.borrow().urls.clone();
    assert_eq!(
        first.len(),
        2,
        "Google's families and icon catalogues are listed once"
    );
    assert!(
        resolver
            .fetch_font(&families(&["No Such Family"]), "Regular", "")
            .is_none()
    );
    assert_eq!(stub.borrow().urls, first, "the failure is cached");
}

#[test]
fn emoji_text_resolves_no_noto_for_its_characters() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Google, true)]);
    let resolved = resolver.fetch_font(&families(&["Noto Color Emoji"]), "Regular", "😀");
    assert!(
        resolved.is_none(),
        "the real Google catalog has no matching subset for Noto Color Emoji, as TS resolves none"
    );
    assert_eq!(
        stub.borrow().urls,
        recorded_urls("noto_color_emoji_prepare")
    );
}

#[test]
fn disabled_providers_resolve_nothing() {
    let (mut resolver, stub) = resolver(&[]);
    assert!(
        resolver
            .fetch_font(&families(&["PT Sans"]), "Regular", "")
            .is_none()
    );
    assert!(stub.borrow().urls.is_empty());
}

#[test]
fn subsets_add_the_scripts_the_text_names() {
    let latin = web_font_subsets_for_text("Hello");
    assert_eq!(latin.len(), 7);
    assert!(!latin.iter().any(|subset| subset == "japanese"));
    let kana = web_font_subsets_for_text("Aボ");
    assert!(kana.iter().any(|subset| subset == "japanese"));
    let han = web_font_subsets_for_text("語");
    assert!(han.iter().any(|subset| subset == "chinese-simplified"));
    assert!(han.iter().any(|subset| subset == "japanese"));
    assert!(
        !web_font_subsets_for_text("😀")
            .iter()
            .any(|subset| subset == "japanese")
    );
}

#[test]
fn a_font_face_rule_reads_its_declarations() {
    let css = "/* latin */\n@font-face {\n  font-family: 'Geist';\n  font-style: normal;\n  font-weight: 100 900;\n  src: url(https://example.test/a.woff2) format('woff2'), url(/b.ttf) format('truetype');\n  unicode-range: U+0000-00FF, U+3000-303F;\n}\n";
    let subsets = split_css_into_subsets(css);
    assert_eq!(subsets.len(), 1);
    assert_eq!(subsets[0].subset.as_deref(), Some("latin"));
    let faces = extract_font_face_data(&subsets[0].css);
    assert_eq!(faces.len(), 1);
    assert_eq!(
        faces[0].weight,
        Some(crate::provider::FaceWeight::Range("100 900".to_owned()))
    );
    assert_eq!(
        faces[0].unicode_range.as_deref(),
        Some(&["U+0000-00FF".to_owned(), "U+3000-303F".to_owned()][..])
    );
    assert_eq!(faces[0].src.len(), 2);
    let FontSource::Remote(first) = &faces[0].src[0] else {
        panic!("the first source is a url");
    };
    assert_eq!(first.url, "https://example.test/a.woff2");
    assert_eq!(first.format.as_deref(), Some("woff2"));
}

#[test]
fn a_relative_source_resolves_against_the_stylesheet() {
    let faces = crate::providers::resolve_sources_for_test(
        "https://fonts.googleapis.com/css2?family=Stub",
        "@font-face { font-family: 'X'; src: url(/s/x.ttf) format('truetype'); }",
    );
    assert_eq!(faces.len(), 1);
    let FontSource::Remote(source) = &faces[0].src[0] else {
        panic!("a url");
    };
    assert_eq!(source.url, "https://fonts.googleapis.com/s/x.ttf");
}

type DeadlineEvent = (String, Option<std::time::Instant>);
type DeadlineLog = Rc<RefCell<Vec<DeadlineEvent>>>;

/// Records the download deadline the resolver sets around one `fetchFont` call and the deadline
/// visible to each request, proving the budget covers the whole download (TS `fetchWithin`).
struct DeadlineFetch {
    inner: SharedStub,
    deadline: Option<std::time::Instant>,
    events: DeadlineLog,
}

impl WebFontFetch for DeadlineFetch {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.events
            .borrow_mut()
            .push(("fetch".to_owned(), self.deadline));
        self.inner.fetch(url, init)
    }

    fn set_download_deadline(&mut self, deadline: Option<std::time::Instant>) {
        self.deadline = deadline;
        self.events.borrow_mut().push(("set".to_owned(), deadline));
    }
}

#[test]
fn one_deadline_covers_every_request_of_a_download() {
    let stub = Rc::new(RefCell::new(StubFetch::new()));
    let events: DeadlineLog = Rc::new(RefCell::new(Vec::new()));
    let mut resolver = WebFontResolver::new();
    resolver.set_enabled(&[
        (ProviderId::Google, true),
        (ProviderId::Fontsource, false),
        (ProviderId::Bunny, false),
        (ProviderId::Fontshare, false),
    ]);
    resolver.set_remote_fetch(Some(Box::new(DeadlineFetch {
        inner: stub,
        deadline: None,
        events: events.clone(),
    })));
    let resolved = resolver
        .fetch_font(&["Geist".to_owned()], "Regular", "Helo")
        .expect("the recorded family resolves");
    assert!(!resolved.buffers.is_empty());
    let events = events.borrow();
    let first = events
        .first()
        .cloned()
        .expect("the resolver sets a deadline first");
    assert_eq!(first.0, "set");
    let deadline = first.1.expect("a download has a deadline");
    let mut requests = 0usize;
    for (kind, value) in events.iter().skip(1) {
        if kind == "fetch" {
            requests += 1;
            assert_eq!(
                *value,
                Some(deadline),
                "every request of one download shares the same deadline"
            );
        }
    }
    assert!(requests >= 2, "metadata, CSS and the font file are bounded");
    assert_eq!(events.last().expect("the deadline is cleared").0, "set");
    assert_eq!(events.last().expect("cleared").1, None);
}

#[test]
fn google_css_parses_as_the_providers_return_it() {
    let css = std::fs::read_to_string(Path::new(RESPONSES).join("web/3e68ce7bb1dc0699.css"))
        .expect("the captured Geist text subset stylesheet reads");
    let faces = extract_font_face_data(&css);
    assert_eq!(faces.len(), 1);
    assert_eq!(
        faces[0].weight,
        Some(crate::provider::FaceWeight::Range("100 900".to_owned()))
    );
    assert_eq!(
        faces[0].unicode_range.as_deref(),
        Some(
            &[
                "U+48".to_owned(),
                "U+65".to_owned(),
                "U+6c".to_owned(),
                "U+6f".to_owned()
            ][..]
        )
    );
    let default_options = ResolveOptions::default();
    assert!(default_options.variable_axis.is_empty());
}

/// The recorded bodies, but the stylesheet stalls past the download deadline when `slow` is set.
struct SlowCssFetch {
    inner: SharedStub,
    deadline: Option<std::time::Instant>,
    slow: Rc<RefCell<bool>>,
}

impl WebFontFetch for SlowCssFetch {
    fn set_download_deadline(&mut self, deadline: Option<std::time::Instant>) {
        self.deadline = deadline;
    }

    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        if url.contains("PT Sans") && *self.slow.borrow() {
            self.inner.borrow_mut().urls.push(url.to_owned());
            let remaining = self
                .deadline
                .map(|deadline| deadline.saturating_duration_since(std::time::Instant::now()))
                .unwrap_or_default();
            std::thread::sleep(remaining + std::time::Duration::from_millis(5));
            return Err(FetchError::timed_out());
        }
        self.inner.fetch(url, init)
    }
}

#[test]
fn a_deadline_expiry_ends_the_download_without_retry_or_poisoning() {
    let stub = Rc::new(RefCell::new(StubFetch::new()));
    let slow = Rc::new(RefCell::new(true));
    let mut resolver = WebFontResolver::new();
    resolver.set_remote_fetch(Some(Box::new(SlowCssFetch {
        inner: stub.clone(),
        deadline: None,
        slow: slow.clone(),
    })));
    let timeout = std::time::Duration::from_millis(25);
    let css_url = "family=PT Sans:ital,wght@0,400";
    let resolved = resolver.fetch_font_within(&["PT Sans".to_owned()], "Regular", "", timeout);
    assert!(resolved.is_none(), "an expired download resolves nothing");
    let timeout_urls = stub.borrow().urls.clone();
    assert!(
        !timeout_urls.iter().any(|url| url.contains("fontsource")),
        "an expired download does not try the next provider: {timeout_urls:?}"
    );
    let timeout_css_hits = timeout_urls
        .iter()
        .filter(|url| url.contains(css_url))
        .count();
    assert_eq!(
        timeout_css_hits, 1,
        "the stylesheet was requested once before the timeout: {timeout_urls:?}"
    );

    // The failed key was not recorded: a later call asks Google for the stylesheet again.
    *slow.borrow_mut() = false;
    let resolved = resolver
        .fetch_font_within(&["PT Sans".to_owned()], "Regular", "", timeout)
        .expect("a later download resolves the recorded family");
    assert_eq!(resolved.provider, ProviderId::Google);
    assert!(!resolved.buffers.is_empty());
    let urls = stub.borrow().urls.clone();
    let css_hits = urls.iter().filter(|url| url.contains(css_url)).count();
    assert_eq!(
        css_hits, 4,
        "the timed-out key was not poisoned: one timed-out stylesheet request plus the three CSS requests of a successful download: {urls:?}"
    );
}

#[test]
fn a_kept_text_is_in_no_request_and_still_finds_its_files() {
    let (mut resolver, stub) = resolver(&[(ProviderId::Google, true)]);
    resolver.keep_text();
    let latin = resolver
        .fetch_font(&families(&["Geist"]), "Regular", "Secret")
        .expect("Geist");
    assert_eq!(latin.buffers.len(), 1, "the Latin file alone");
    let both = resolver
        .fetch_font(&families(&["Geist"]), "Regular", "Secret Ж")
        .expect("Geist");
    assert_eq!(both.buffers.len(), 2, "the Cyrillic file too");
    for url in &stub.borrow().urls {
        assert!(!url.contains("text=") && !url.contains("Secret"), "{url}");
    }
}

#[test]
fn a_kept_text_finds_the_numbered_files_of_a_family() {
    let css = "/* [4] */\n@font-face { font-family: 'X'; src: url(https://a.test/4.woff2) format('woff2'); unicode-range: U+4E00-4E10; }\n/* latin */\n@font-face { font-family: 'X'; src: url(https://a.test/l.woff2) format('woff2'); unicode-range: U+0-FF; }";
    let subsets = |every: bool| {
        let mut subsets = web_font_subsets_for_text("一");
        if every {
            subsets.push(crate::resolver::EVERY_SUBSET.to_owned());
        }
        crate::providers::css_faces_for_subsets(css, &subsets).len()
    };
    assert_eq!((subsets(false), subsets(true)), (1, 2));
}
