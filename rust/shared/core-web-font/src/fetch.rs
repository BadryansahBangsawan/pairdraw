//! HTTP behind a trait the way TS hides it behind `setWebFontFetch`: a recording, a test, and the
//! app's real client all implement [`WebFontFetch`], and nothing in the resolver knows which.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, LazyLock, RwLock};
use std::time::{Duration, Instant};

/// A request header set, such as Google's `user-agent` that picks the format of its stylesheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FetchInit {
    pub headers: Vec<(String, String)>,
}

impl FetchInit {
    pub fn none() -> Self {
        Self::default()
    }

    /// The one header unifont sends: the user agent whose format a provider serves.
    pub fn user_agent(agent: &str) -> Self {
        Self {
            headers: vec![("user-agent".to_owned(), agent.to_owned())],
        }
    }
}

/// What a fetch returned: enough of a response for a provider to read a stylesheet or a file.
#[derive(Clone, Debug)]
pub struct FetchResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl FetchResponse {
    pub fn new(status: u16, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body,
        }
    }

    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// `res.text()`: UTF-8, replacing invalid bytes.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// `res.json()`.
    pub fn json(&self) -> Result<serde_json::Value, FetchError> {
        serde_json::from_slice(&self.body)
            .map_err(|error| FetchError(format!("Invalid JSON response: {error}")))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FetchError(pub String);

impl FetchError {
    /// The error a fetch returns when `WEB_FONT_FETCH_TIMEOUT_MS` expires (`AbortError` in TS):
    /// the download ends at once, without trying another provider or poisoning the cache.
    pub fn timed_out() -> Self {
        Self("Web font fetch timed out".to_owned())
    }

    /// Whether this error is the download's timeout.
    pub fn is_timeout(&self) -> bool {
        self.0 == "Web font fetch timed out"
    }
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FetchError {}

/// The one call the resolver and the providers make, as TS `WebFontFetch`.
pub trait WebFontFetch {
    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError>;

    /// `fetchWithin`: the deadline the whole `downloadFont` call's requests share. A fetcher
    /// that has not been given one applies [`WEB_FONT_FETCH_TIMEOUT`] to each request.
    fn set_download_deadline(&mut self, _deadline: Option<Instant>) {}
}

/// The timeout `WEB_FONT_FETCH_TIMEOUT_MS` bounds a download by.
pub const WEB_FONT_FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// A blocking `ureq` client for the app: no runtime, one pooled agent, the download's deadline.
pub struct UreqFetch {
    agent: ureq::Agent,
    deadline: Option<Instant>,
}

impl UreqFetch {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(WEB_FONT_FETCH_TIMEOUT))
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
            deadline: None,
        }
    }

    /// The time left of the download's budget, or the per-request timeout when none is set.
    fn request_timeout(&self) -> Result<Duration, FetchError> {
        match self.deadline {
            Some(deadline) => {
                let now = Instant::now();
                if now >= deadline {
                    return Err(FetchError::timed_out());
                }
                Ok(deadline.saturating_duration_since(now))
            }
            None => Ok(WEB_FONT_FETCH_TIMEOUT),
        }
    }
}

impl Default for UreqFetch {
    fn default() -> Self {
        Self::new()
    }
}

impl WebFontFetch for UreqFetch {
    fn set_download_deadline(&mut self, deadline: Option<Instant>) {
        self.deadline = deadline;
    }

    fn fetch(&mut self, url: &str, init: &FetchInit) -> Result<FetchResponse, FetchError> {
        let timeout = self.request_timeout()?;
        // As `fetch` does: providers put a family's name into the address as it is, with its spaces.
        let url = url::Url::parse(url).map_err(|error| FetchError(error.to_string()))?;
        let mut request = self.agent.get(url.as_str());
        for (name, value) in &init.headers {
            request = request.header(name.as_str(), value.as_str());
        }
        let request = request.config().timeout_global(Some(timeout)).build();
        match request.call() {
            Ok(mut response) => {
                let status = response.status().as_u16();
                let headers = response
                    .headers()
                    .iter()
                    .filter_map(|(name, value)| {
                        Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
                    })
                    .collect();
                let body = response
                    .body_mut()
                    .read_to_vec()
                    .map_err(|error| match error {
                        ureq::Error::Timeout(_) => FetchError::timed_out(),
                        other => FetchError(other.to_string()),
                    })?;
                Ok(FetchResponse {
                    status,
                    headers,
                    body,
                })
            }
            Err(ureq::Error::StatusCode(status)) => Ok(FetchResponse::new(status, Vec::new())),
            Err(ureq::Error::Timeout(_)) => Err(FetchError::timed_out()),
            Err(error) => {
                if self
                    .deadline
                    .is_some_and(|deadline| Instant::now() >= deadline)
                {
                    Err(FetchError::timed_out())
                } else {
                    Err(FetchError(error.to_string()))
                }
            }
        }
    }
}

/// The committed full Noto Color Emoji TTF the opt-in colour set records with (ADR-043).
const COLOUR_EMOJI_CSS: &str = "@font-face {\n  font-family: 'Noto Color Emoji';\n  font-style: normal;\n  font-weight: 400;\n  src: url(https://fonts.gstatic.com/s/notocoloremoji/v1/noto-emoji.ttf) format('truetype');\n}\n";

/// Whether a capture/replay asked for the recorded colour emoji face (`PAIRDRAW_COLOUR_EMOJI=1`).
fn colour_emoji_opt_in() -> bool {
    std::env::var("PAIRDRAW_COLOUR_EMOJI").is_ok_and(|value| value == "1")
}

/// The TS recorder's `NOTO_EMOJI_CSS_URL` regex: a Google CSS request for Noto Color Emoji at any
/// subset. Only the colour opt-in serves it; otherwise it is an unrecorded URL (404).
fn is_noto_emoji_css_url(url: &str) -> bool {
    for separator in [' ', '+'] {
        let prefix = format!(
            "https://fonts.googleapis.com/css2?family=Noto{separator}Color{separator}Emoji:ital,wght@0,400"
        );
        if url.starts_with(&prefix) {
            return true;
        }
    }
    false
}

/// A manifest `file` that stays inside the responses root: relative, non-empty, without `..`.
fn manifest_file_path(file: &str) -> Option<PathBuf> {
    if file.is_empty() {
        return None;
    }
    let path = Path::new(file);
    if path.is_absolute() {
        return None;
    }
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        None
    } else {
        Some(clean)
    }
}

/// The recorded provider bodies of `rust/parity/fonts` (`responses/manifest.json`), served without
/// a network exactly as the TS recorders' `setWebFontFetch` stub serves them (ADR-043).
#[derive(Clone, Debug)]
pub struct RecordedFontFetch {
    root: PathBuf,
    entries: HashMap<String, (u16, String)>,
}

impl RecordedFontFetch {
    /// The bodies of the fonts recording directory `root`.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, String> {
        let root = root.into();
        let text = std::fs::read_to_string(root.join("manifest.json"))
            .map_err(|error| format!("{}: {error}", root.display()))?;
        let manifest: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| format!("manifest.json: {error}"))?;
        let mut entries = HashMap::new();
        if let Some(exact) = manifest.get("exact").and_then(|value| value.as_object()) {
            for (url, entry) in exact {
                let status = entry
                    .get("status")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(200);
                let status = u16::try_from(status)
                    .ok()
                    .filter(|status| (100..=999).contains(status))
                    .ok_or_else(|| format!("manifest.json: invalid status {status} for {url}"))?;
                let file = entry
                    .get("file")
                    .and_then(|value| value.as_str())
                    .ok_or_else(|| format!("manifest.json: missing file for {url}"))?;
                let relative = manifest_file_path(file).ok_or_else(|| {
                    format!("manifest.json: file {file:?} for {url} leaves the responses root")
                })?;
                entries.insert(
                    url.clone(),
                    (status, relative.to_string_lossy().into_owned()),
                );
            }
        }
        Ok(Self { root, entries })
    }
}

impl WebFontFetch for RecordedFontFetch {
    fn fetch(&mut self, url: &str, _init: &FetchInit) -> Result<FetchResponse, FetchError> {
        if colour_emoji_opt_in() && is_noto_emoji_css_url(url) {
            return Ok(FetchResponse::new(
                200,
                COLOUR_EMOJI_CSS.as_bytes().to_vec(),
            ));
        }
        if colour_emoji_opt_in()
            && url == "https://fonts.google.com/metadata/fonts"
            && let Some((_, file)) = self.entries.get(url)
        {
            let text = std::fs::read_to_string(self.root.join(file))
                .map_err(|error| FetchError(error.to_string()))?;
            let mut metadata: serde_json::Value = serde_json::from_str(&text)
                .map_err(|error| FetchError(format!("metadata: {error}")))?;
            if let Some(family) = metadata
                .get_mut("familyMetadataList")
                .and_then(serde_json::Value::as_array_mut)
                .and_then(|families| {
                    families.iter_mut().find(|family| {
                        family.get("family").and_then(serde_json::Value::as_str)
                            == Some("Noto Color Emoji")
                    })
                })
                && let Some(subsets) = family
                    .get_mut("subsets")
                    .and_then(serde_json::Value::as_array_mut)
                && !subsets
                    .iter()
                    .any(|subset| subset.as_str() == Some("latin"))
            {
                subsets.push(serde_json::Value::String("latin".to_owned()));
            }
            let body = serde_json::to_vec(&metadata)
                .map_err(|error| FetchError(format!("metadata: {error}")))?;
            return Ok(FetchResponse::new(200, body));
        }
        let entry = self.entries.get(url);
        let Some((status, file)) = entry else {
            return Ok(FetchResponse::new(404, Vec::new()));
        };
        let body =
            std::fs::read(self.root.join(file)).map_err(|error| FetchError(error.to_string()))?;
        Ok(FetchResponse::new(*status, body))
    }
}

/// Where a new font host gets its web font fetcher: no network (tests and libraries), the real
/// blocking client (product paths), a recorded responses directory (parity), or a test's own.
#[derive(Clone)]
enum FetchConfig {
    Offline,
    Live,
    Recorded(PathBuf),
    Made(MakeFetch),
}

/// Makes a fetcher for each host and thread that asks for one.
type MakeFetch = Arc<dyn Fn() -> Box<dyn WebFontFetch> + Send + Sync>;

static FETCH_CONFIG: LazyLock<RwLock<FetchConfig>> =
    LazyLock::new(|| RwLock::new(FetchConfig::Offline));

fn lock_fetch_config() -> std::sync::RwLockWriteGuard<'static, FetchConfig> {
    FETCH_CONFIG
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Product paths: resolve web fonts through the real blocking HTTP client (`UreqFetch`).
pub fn configure_process_fetch_live() {
    *lock_fetch_config() = FetchConfig::Live;
}

/// Parity: resolve web fonts from a recorded responses directory through `RecordedFontFetch`.
pub fn configure_process_fetch_recorded(root: impl Into<PathBuf>) -> Result<(), String> {
    let root = root.into();
    RecordedFontFetch::new(root.clone())?;
    *lock_fetch_config() = FetchConfig::Recorded(root);
    Ok(())
}

/// Libraries and tests: no web font fetch at all.
pub fn configure_process_fetch_offline() {
    *lock_fetch_config() = FetchConfig::Offline;
}

/// Tests: every host and thread gets the fetcher `make` returns, which can count what is asked.
#[doc(hidden)]
pub fn configure_process_fetch_made(
    make: impl Fn() -> Box<dyn WebFontFetch> + Send + Sync + 'static,
) {
    *lock_fetch_config() = FetchConfig::Made(Arc::new(make));
}

/// Whether this process asks the web itself, not offline and not with recorded answers.
pub fn process_fetch_reaches_out() -> bool {
    let config = FETCH_CONFIG
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    matches!(*config, FetchConfig::Live | FetchConfig::Made(_))
}

/// Whether a fetch is configured, without making one.
pub fn process_web_fonts_online() -> bool {
    let config = FETCH_CONFIG
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    !matches!(*config, FetchConfig::Offline)
}

/// Sets the live client when no fetch was configured yet (`configure_web_fonts_from_env`).
pub fn configure_process_fetch_live_if_offline() {
    let mut config = lock_fetch_config();
    if matches!(*config, FetchConfig::Offline) {
        *config = FetchConfig::Live;
    }
}

/// The process's configured web font fetch (`FontHost::configure_*`): live `UreqFetch`, recorded
/// responses, or `None` when offline. Product icon providers use this fetch.
pub fn process_web_font_fetch() -> Option<Box<dyn WebFontFetch>> {
    let config = FETCH_CONFIG
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    match config {
        FetchConfig::Offline => None,
        FetchConfig::Live => Some(Box::new(UreqFetch::new())),
        FetchConfig::Made(make) => Some(make()),
        FetchConfig::Recorded(root) => RecordedFontFetch::new(root)
            .ok()
            .map(|fetch| Box::new(fetch) as Box<dyn WebFontFetch>),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::net::TcpListener;

    use super::{
        FetchInit, RecordedFontFetch, UreqFetch, WebFontFetch, configure_process_fetch_offline,
        configure_process_fetch_recorded, process_web_font_fetch,
    };

    #[test]
    fn a_family_of_several_words_is_asked_for_as_a_browser_does() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
        let address = listener.local_addr().expect("its address");
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().expect("a request");
            let mut first = String::new();
            BufReader::new(&socket)
                .read_line(&mut first)
                .expect("its first line");
            socket
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok")
                .expect("an answer");
            first
        });
        let url = format!("http://{address}/css2?family=Noto Sans SC:wght@400&text=%F0%9F%98%80");
        let response = UreqFetch::new().fetch(&url, &FetchInit::none());
        assert_eq!(response.expect("an answer").body, b"ok");
        assert_eq!(
            server.join().expect("the server"),
            "GET /css2?family=Noto%20Sans%20SC:wght@400&text=%F0%9F%98%80 HTTP/1.1\r\n"
        );
    }

    #[test]
    fn unrecorded_noto_color_emoji_text_css_is_404_without_the_colour_opt_in() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses");
        let mut fetch = RecordedFontFetch::new(&root).expect("the recorded root opens");
        let url = "https://fonts.googleapis.com/css2?family=Noto Color Emoji:ital,wght@0,400&text=%F0%9F%98%80";
        let response = fetch
            .fetch(url, &FetchInit::none())
            .expect("an unrecorded URL answers, never throws");
        assert_eq!(
            response.status, 404,
            "without PAIRDRAW_COLOUR_EMOJI=1 the Noto text stylesheet is not served"
        );
        assert!(response.body.is_empty());
    }

    #[test]
    fn process_recorded_fetch_serves_merged_catalogs_icons_and_404s_unrecorded() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses");
        configure_process_fetch_recorded(&root).expect("the recorded root configures");
        let mut fetch = process_web_font_fetch().expect("a recorded fetch");
        let google = fetch
            .fetch(
                "https://fonts.google.com/metadata/fonts",
                &FetchInit::none(),
            )
            .expect("the catalog reads");
        assert!(google.ok());
        let metadata: serde_json::Value = google.json().expect("json");
        let families: Vec<&str> = metadata["familyMetadataList"]
            .as_array()
            .expect("families")
            .iter()
            .filter_map(|family| family["family"].as_str())
            .collect();
        assert!(families.contains(&"Roboto"), "the real catalog is served");
        assert!(families.contains(&"Geist"));
        assert!(
            !families.iter().any(|family| family.contains("Stub")),
            "no synthetic family is in the provider catalog"
        );
        let noto: Vec<&str> = metadata["familyMetadataList"]
            .as_array()
            .expect("families")
            .iter()
            .find(|family| family["family"].as_str() == Some("Noto Color Emoji"))
            .expect("Noto Color Emoji in the real catalog")["subsets"]
            .as_array()
            .expect("subsets")
            .iter()
            .filter_map(|subset| subset.as_str())
            .collect();
        assert_eq!(
            noto,
            vec!["menu", "emoji"],
            "the real Noto Color Emoji catalog has no fake latin subset"
        );
        let icon = fetch
            .fetch(
                "https://api.iconify.design/lucide.json?icons=star",
                &FetchInit::none(),
            )
            .expect("the icon body reads");
        assert!(icon.ok());
        let missing = fetch
            .fetch(
                "https://api.iconify.design/lucide.json?icons=unrecorded",
                &FetchInit::none(),
            )
            .expect("an unrecorded URL answers, never throws");
        assert_eq!(missing.status, 404);
        assert!(missing.body.is_empty());
        configure_process_fetch_offline();
        assert!(process_web_font_fetch().is_none());
    }

    #[test]
    fn a_whole_download_share_one_deadline_budget() {
        use std::time::{Duration, Instant};

        let mut fetch = UreqFetch::new();
        // A deadline already passed fails without touching the network.
        fetch.set_download_deadline(Some(Instant::now() - Duration::from_secs(1)));
        let error = fetch
            .fetch("http://127.0.0.1:1/unreachable", &FetchInit::none())
            .expect_err("an expired budget rejects the request");
        assert_eq!(error.0, "Web font fetch timed out");
        // Clearing it returns to the per-request timeout.
        fetch.set_download_deadline(None);
        assert_eq!(
            fetch.request_timeout().expect("no deadline"),
            super::WEB_FONT_FETCH_TIMEOUT
        );
        // Two requests under one deadline see the same remaining budget, not a fresh one each.
        let deadline = Instant::now() + Duration::from_secs(5);
        fetch.set_download_deadline(Some(deadline));
        let first = fetch.request_timeout().expect("budget");
        let second = fetch.request_timeout().expect("budget");
        assert!(first <= Duration::from_secs(5));
        assert!(second <= first);
    }
}
