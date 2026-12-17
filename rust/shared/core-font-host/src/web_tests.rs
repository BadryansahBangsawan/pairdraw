#![cfg(test)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use serde_json::Value;

use core_web_font::{FetchError, FetchInit, FetchResponse, ProviderId, WebFontFetch};
use scene_graph::scene::Graph;
use scene_graph::scene::fields;
use scene_graph::types::{
    Field, JsString, NodeField, NodePatch, NodeType, SceneNode, Slot, TextAutoResize,
};

use crate::fonts::FontData;
use crate::prepare::{FaceUse, ReadinessStatus, read_font_readiness, resolve_font_readiness};
use crate::web::{DownloadedFontCache, NOTO_COLOR_EMOJI_FAMILY, RecordedFontFetch, WebFontManager};

fn responses_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses")
}

fn temp_manifest_dir(name: &str, manifest: &Value) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "pairdraw-font-host-{}-{}-{name}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir creates");
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec(manifest).expect("manifest serializes"),
    )
    .expect("manifest writes");
    dir
}

#[test]
fn recorded_font_fetch_serves_exact_bodies_and_404s_noto_text_without_opt_in() {
    let mut fetch = RecordedFontFetch::new(responses_dir()).expect("the recording reads");
    let bare = "https://fonts.googleapis.com/css2?family=Noto Color Emoji:ital,wght@0,400";
    let response = fetch
        .fetch(bare, &FetchInit::none())
        .expect("bare Noto CSS");
    assert_eq!(response.status, 200);
    assert_eq!(
        response.text(),
        std::fs::read_to_string(responses_dir().join("css/google-noto-emoji.css"))
            .expect("the CSS reads")
    );
    // `&text=` subsets are unrecorded URLs: without the colour opt-in they answer 404, as TS's
    // blocked global fetch does.
    for url in [
        "https://fonts.googleapis.com/css2?family=Noto Color Emoji:ital,wght@0,400&text=%F0%9F%9A%80",
        "https://fonts.googleapis.com/css2?family=Noto+Color+Emoji:ital,wght@0,400&text=%31",
    ] {
        let response = fetch
            .fetch(url, &FetchInit::none())
            .expect("an unrecorded URL answers");
        assert_eq!(response.status, 404, "{url}");
        assert!(response.body.is_empty());
    }
    let missing = fetch
        .fetch(
            "https://fonts.googleapis.com/css2?family=Unknown+Family",
            &FetchInit::none(),
        )
        .expect("a missing URL is answered");
    assert_eq!(missing.status, 404);
    assert!(missing.body.is_empty());
}

#[test]
fn recorded_font_fetch_load_remote_font_loads_google_and_noto_bodies() {
    let fetch = RecordedFontFetch::new(responses_dir()).expect("the recording reads");
    assert!(
        fetch
            .load_remote_font(NOTO_COLOR_EMOJI_FAMILY, "Regular", "")
            .is_none(),
        "the real Google catalog has no matching subset for Noto Color Emoji, as TS resolves none"
    );
    assert!(
        fetch
            .load_remote_font(NOTO_COLOR_EMOJI_FAMILY, "Regular", "🚀")
            .is_none()
    );
    let sans = fetch
        .load_remote_font("PT Sans", "Regular", "")
        .expect("the recorded Google family loads");
    assert!(!sans.bytes().is_empty());
}

#[test]
fn font_host_load_font_uses_the_configured_recorded_fetch() {
    let _config = crate::web::TEST_CONFIG_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::web::reset_web_font_config_for_tests();
    crate::FontHost::configure_recorded_web_fonts(responses_dir())
        .expect("the recorded font config installs");
    let mut host = crate::FontHost::new_empty().expect("an empty host");
    assert!(
        host.load_font("Geist", "Regular", "Hello")
            .expect("the web family loads")
    );
    assert!(
        host.faces().loaded_bytes("Geist", "Regular").is_some(),
        "the downloaded face is registered on the host"
    );
    assert!(
        !host
            .load_font(NOTO_COLOR_EMOJI_FAMILY, "Regular", "🚀")
            .expect("the real catalog resolves no Noto")
    );
    assert!(
        host.faces()
            .loaded_bytes(NOTO_COLOR_EMOJI_FAMILY, "Regular")
            .is_none()
    );
}

#[test]
fn recorded_font_fetch_new_refuses_escaping_files_and_bad_status() {
    for (name, manifest) in [
        (
            "absolute",
            serde_json::json!({"exact": {"https://x/": {"status": 200, "file": "/etc/passwd"}}}),
        ),
        (
            "parent",
            serde_json::json!({"exact": {"https://x/": {"status": 200, "file": "../secret"}}}),
        ),
        (
            "empty",
            serde_json::json!({"exact": {"https://x/": {"status": 200, "file": ""}}}),
        ),
        (
            "missing",
            serde_json::json!({"exact": {"https://x/": {"status": 200}}}),
        ),
        (
            "status",
            serde_json::json!({"exact": {"https://x/": {"status": 70000, "file": "a.txt"}}}),
        ),
    ] {
        let dir = temp_manifest_dir(name, &manifest);
        assert!(
            RecordedFontFetch::new(dir.join("manifest.json").parent().expect("parent")).is_err(),
            "{name} manifest should be refused"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
    let manifest = serde_json::json!({"exact": {"https://x/": {"status": 404, "file": "a.txt"}}});
    let dir = temp_manifest_dir("valid", &manifest);
    std::fs::write(dir.join("a.txt"), b"missing").expect("body writes");
    let mut fetch = RecordedFontFetch::new(&dir).expect("a valid manifest reads");
    let response = fetch
        .fetch("https://x/", &FetchInit::none())
        .expect("fetch");
    assert_eq!(response.status, 404);
    assert_eq!(response.body, b"missing");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The recorded response bodies, served without a network, logging each URL.
struct StubFetch {
    root: PathBuf,
    manifest: HashMap<String, (u16, String)>,
    urls: Rc<RefCell<Vec<String>>>,
}

impl StubFetch {
    fn new(urls: Rc<RefCell<Vec<String>>>) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts/responses");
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
            urls,
        }
    }
}

impl WebFontFetch for StubFetch {
    fn fetch(&mut self, url: &str, _init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.urls.borrow_mut().push(url.to_owned());
        match self.manifest.get(url) {
            Some((status, file)) => Ok(FetchResponse::new(
                *status,
                std::fs::read(self.root.join(file))
                    .map_err(|error| FetchError(error.to_string()))?,
            )),
            None => Ok(FetchResponse::new(404, Vec::new())),
        }
    }
}

fn manager_with_google() -> (WebFontManager, Rc<RefCell<Vec<String>>>) {
    let urls: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let mut manager = WebFontManager::new().expect("the bundled faces read");
    manager.set_online_font_providers(&[
        (ProviderId::Google, true),
        (ProviderId::Fontsource, false),
        (ProviderId::Bunny, false),
        (ProviderId::Fontshare, false),
    ]);
    manager.set_web_font_fetch(Some(Box::new(StubFetch::new(urls.clone()))));
    (manager, urls)
}

fn text_node(family: &str, text: &str) -> SceneNode {
    let mut node = fields::empty_node();
    fields::set(&mut node, NodeField::Type(Slot::Value(NodeType::Text)));
    node.text = Field::Value(JsString::from(text));
    node.font_size = Field::Value(16.0);
    node.font_family = Field::Value(JsString::from(family));
    node.font_weight = Field::Value(400.0);
    node.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    node.optical_size_from_font_size = Field::Value(true);
    node
}

fn graph_with_text(family: &str, text: &str) -> (Graph, JsString) {
    let next_id = RefCell::new(0u32);
    let id_gen: scene_graph::scene::IdGen = Rc::new(RefCell::new(move |_: &_| {
        let mut n = next_id.borrow_mut();
        let id = format!("0:{}", *n);
        *n += 1;
        id
    }));
    let mut graph = Graph::new(id_gen).expect("graph");
    let page = graph.get_pages(false)[0].clone();
    graph
        .create_node(
            "TEXT",
            &page,
            &NodePatch(vec![
                NodeField::Text(Slot::Value(JsString::from(text))),
                NodeField::Fontfamily(Slot::Value(JsString::from(family))),
                NodeField::Fontsize(Slot::Value(16.0)),
                NodeField::Fontweight(Slot::Value(400.0)),
                NodeField::Textautoresize(Slot::Value(TextAutoResize::WidthAndHeight)),
            ]),
        )
        .expect("text");
    (graph, page)
}

#[test]
fn pen_read_demand_skips_bundled_faces_without_a_remote_fetch() {
    let (mut manager, urls) = manager_with_google();
    let mut node = text_node("Inter", "Hello");
    node.font_weight = Field::Value(700.0);
    manager.record_pen_read_demands(&node);
    let (graph, page) = graph_with_text("Inter", "Hello");
    manager
        .resolve_graph_fonts(&graph, std::slice::from_ref(&page), "", false)
        .expect("resolves");
    manager.settle_pen_demands();
    assert!(
        urls.borrow().is_empty(),
        "the bundled Inter Bold loads from the bundle, not a provider: {:?}",
        urls.borrow()
    );
    assert_eq!(
        manager.loaded_font_source("Inter", "Bold"),
        Some(crate::LoadedSource::Bundled)
    );
    assert!(
        manager.shard_data("Inter", "Bold").is_empty(),
        "no union face is replaced for a bundled face"
    );
}

#[test]
fn pen_read_demand_dedups_an_empty_last_node_before_its_text() {
    let (mut manager, urls) = manager_with_google();
    let empty = text_node("Geist", "");
    let hello = text_node("Geist", "Hello");
    // The read's layout measures the last text node first (`sizeAutoResizingText`'s stack).
    manager.record_pen_read_demands(&empty);
    manager.record_pen_read_demands(&hello);
    let (graph, page) = graph_with_text("Geist", "Hello");
    manager
        .resolve_graph_fonts(&graph, std::slice::from_ref(&page), "", false)
        .expect("resolves");
    manager.settle_pen_demands();
    let loaded = manager
        .loaded_data("Geist", "Regular")
        .expect("the face loads");
    let shards = manager.shard_data("Geist", "Regular");
    assert!(
        !shards.is_empty(),
        "the union face stays as a supplemental shard"
    );
    assert_ne!(
        loaded.as_slice(),
        shards[0].bytes(),
        "the empty-text demand replaced the union face"
    );
    let base = "https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900";
    let urls = urls.borrow();
    assert!(
        urls.iter().any(|url| url == base),
        "the empty demand fetches the no-text stylesheet instead of \"Hello\"'s: {urls:?}"
    );
}

/// `setDownloadedFontCache`: stores the bytes written and answers a read with them for any
/// characters, recording the read/write order.
struct StoreCache {
    stored: Option<Vec<u8>>,
    events: Rc<RefCell<Vec<&'static str>>>,
}

impl DownloadedFontCache for StoreCache {
    fn read(&mut self, _family: &str, _style: &str, _characters: &str) -> Option<Vec<u8>> {
        self.events.borrow_mut().push("read");
        self.stored.clone()
    }

    fn write(&mut self, _family: &str, _style: &str, data: &[u8], _characters: &str) {
        self.events.borrow_mut().push("write");
        self.stored = Some(data.to_vec());
    }
}

#[test]
fn pen_read_demand_evaluates_the_cache_candidate_when_the_demand_starts() {
    let (mut manager, _urls) = manager_with_google();
    let events = Rc::new(RefCell::new(Vec::new()));
    manager.set_downloaded_font_cache(Some(Box::new(StoreCache {
        stored: None,
        events: Rc::clone(&events),
    })));
    let geist = text_node("Geist", "Sol 543");
    // Demand starts while the cache is empty: `cache` misses and the demand chooses `remote`.
    manager.record_pen_read_demands(&geist);
    let (graph, page) = graph_with_text("Geist", "Hello");
    manager
        .resolve_graph_fonts(&graph, std::slice::from_ref(&page), "", false)
        .expect("resolves");
    // The union load wrote its face into the cache; the demand still fetches the node subset.
    manager.settle_pen_demands();
    assert_eq!(
        events.borrow().first().copied(),
        Some("read"),
        "the cache candidate is evaluated when the demand starts, before the union writes: {:?}",
        events.borrow()
    );
    assert_eq!(
        manager.loaded_font_source("Geist", "Regular"),
        Some(crate::LoadedSource::Web(ProviderId::Google)),
        "the demand fetched its subset instead of taking the union face the union wrote"
    );
    let loaded = manager
        .loaded_data("Geist", "Regular")
        .expect("the face loads");
    let shards = manager.shard_data("Geist", "Regular");
    assert_eq!(
        shards.len(),
        1,
        "the union face became the supplemental shard"
    );
    assert_ne!(
        loaded.as_slice(),
        shards[0].bytes(),
        "the node subset replaced the union face"
    );
}

#[test]
fn pen_read_demands_stay_pending_for_covered_characters() {
    let (mut manager, urls) = manager_with_google();
    let geist = text_node("Geist", "Sol 543");
    manager.record_pen_read_demands(&geist);
    let (graph, page) = graph_with_text("Geist", "Hello");
    manager
        .resolve_graph_fonts(&graph, std::slice::from_ref(&page), "", false)
        .expect("resolves");
    let union = manager
        .loaded_data("Geist", "Regular")
        .expect("the union face loads")
        .to_vec();
    assert!(manager.shard_data("Geist", "Regular").is_empty());
    let fetched = urls.borrow().len();
    // `downloadFont` returns the loaded face synchronously when the remote coverage already
    // covers the characters: no provider fetch, and the `.pen` demands stay pending.
    let loaded = manager
        .load_remote_font("Geist", "Regular", "Hello")
        .expect("the covered face returns");
    assert_eq!(
        loaded.bytes(),
        union.as_slice(),
        "covered characters return the union face"
    );
    assert!(
        manager.shard_data("Geist", "Regular").is_empty(),
        "covered characters do not settle the pending demands: shards={:?}",
        manager.shard_data("Geist", "Regular").len()
    );
    assert_eq!(
        urls.borrow().len(),
        fetched,
        "no provider fetch runs for already-covered characters"
    );
    manager.settle_pen_demands();
    assert_eq!(
        manager.shard_data("Geist", "Regular").len(),
        1,
        "the pending demand still settles on its subset when explicitly reached"
    );
}

#[test]
fn pen_read_demand_skips_a_registered_face_at_start() {
    let (mut manager, urls) = manager_with_google();
    let data = manager
        .load_font("Geist", "Regular", "")
        .expect("the face loads");
    let bytes = data.bytes().to_vec();
    manager.mark_loaded(
        "Geist",
        "Regular",
        FontData::Owned(std::sync::Arc::from(bytes)),
        crate::LoadedSource::Registered,
    );
    let count = urls.borrow().len();
    let shards_before = manager.shard_data("Geist", "Regular").len();
    let geist = text_node("Geist", "Sol 543");
    // `registered` is the first candidate: `demandFace` sees the loaded style and starts nothing.
    manager.record_pen_read_demands(&geist);
    manager.settle_pen_demands();
    assert_eq!(
        urls.borrow().len(),
        count,
        "a registered face starts and settles no demand"
    );
    assert_eq!(
        manager.loaded_font_source("Geist", "Regular"),
        Some(crate::LoadedSource::Registered),
        "settling does not replace a registered face with a node subset"
    );
    assert_eq!(
        manager.shard_data("Geist", "Regular").len(),
        shards_before,
        "settling adds no subset shard to a registered face"
    );
}

#[test]
fn pen_read_demands_settle_on_the_last_nodes_subset_and_keep_the_union_shard() {
    let (mut manager, urls) = manager_with_google();
    let jetbrains = text_node("JetBrains Mono", "—");
    let geist = text_node("Geist", "Sol 543");
    // The read's layout measures the last text node first (`sizeAutoResizingText`'s stack).
    manager.record_pen_read_demands(&jetbrains);
    manager.record_pen_read_demands(&geist);
    let (graph, page) = graph_with_text("Geist", "Hello");
    manager
        .resolve_graph_fonts(&graph, std::slice::from_ref(&page), "", false)
        .expect("resolves");
    manager.settle_pen_demands();
    let loaded = manager
        .loaded_data("Geist", "Regular")
        .expect("the face loads");
    let shards = manager.shard_data("Geist", "Regular");
    assert_eq!(
        shards.len(),
        1,
        "the union face stays as one supplemental shard"
    );
    assert_ne!(
        loaded.as_slice(),
        shards[0].bytes(),
        "the per-node demand replaced the union face with the node's own subset"
    );
    let urls = urls.borrow();
    let position = |needle: &str| {
        urls.iter()
            .position(|url| url.contains("family=Geist") && url.contains(needle))
            .unwrap_or_else(|| panic!("{needle} was not fetched: {urls:?}"))
    };
    assert!(
        position("text=Helo") < position("text=%20345Slo"),
        "the union fetch comes before the per-node subset, as the recorded TS order: {urls:?}"
    );
}

#[test]
fn web_font_measure_for_jetbrains_mono_matches_ts() {
    let _config = crate::web::TEST_CONFIG_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::web::reset_web_font_config_for_tests();
    use crate::FontHost;
    let mut host = FontHost::new_empty().expect("an empty host");
    host.set_online_font_providers(&[
        (ProviderId::Google, true),
        (ProviderId::Fontsource, true),
        (ProviderId::Bunny, false),
        (ProviderId::Fontshare, false),
    ]);
    host.set_web_font_fetch(Some(Box::new(
        RecordedFontFetch::new(responses_dir()).expect("the recording reads"),
    )));
    assert!(
        host.load_font("JetBrains Mono", "Regular", "Sol 527")
            .expect("the font loads")
    );
    let mut node = text_node("JetBrains Mono", "Sol 527");
    node.font_size = Field::Value(14.0);
    let size = host.measure_text(&node, None).expect("the text measures");
    assert_eq!(size.width, 59.0);
    assert_eq!(size.height, 18.0);
}

#[test]
fn the_bundled_default_answers_a_missing_family() {
    let manager = WebFontManager::new().expect("the bundled faces read");
    let readiness =
        read_font_readiness(&manager, &[FaceUse::of_text("PT Sans", None, 400.0, false)]);
    assert_eq!(readiness.faces.len(), 1);
    assert_eq!(readiness.faces[0].status, ReadinessStatus::Substituted);
    assert_eq!(
        readiness.faces[0].substitute_family.as_deref(),
        Some("Inter")
    );
    assert!(!readiness.faithful);
    assert!(!manager.is_loaded("PT Sans"));
}

#[test]
fn a_named_style_loads_only_when_the_variable_file_names_it() {
    let (mut manager, urls) = manager_with_google();
    assert!(manager.load_font("Geist", "Thin", "").is_some());
    assert_eq!(
        manager.loaded_font_source("Geist", "Thin"),
        Some(crate::LoadedSource::Web(ProviderId::Google))
    );
    assert!(
        manager.load_font("Geist", "NonexistentStyle", "").is_none(),
        "the file has no instance of that name"
    );
    assert_eq!(
        urls.borrow().len(),
        14,
        "the second request downloads the same files and asks no new stylesheet"
    );
}

#[test]
fn emoji_text_resolves_no_noto_and_measures_like_the_recording() {
    let (mut manager, _urls) = manager_with_google();
    let face = FaceUse::of_text("Inter", None, 400.0, false);
    let readiness = resolve_font_readiness(&mut manager, &[face], "Aa 😀");
    assert!(readiness.faithful);
    assert_eq!(
        manager.loaded_font_source(NOTO_COLOR_EMOJI_FAMILY, "Regular"),
        None,
        "the real provider catalogs resolve no Noto Color Emoji, as TS resolves none"
    );
    let measured = manager
        .measure_text(&text_node("Inter", "Aa 😀"), None)
        .expect("the text measures");
    assert_eq!((measured.width, measured.height), (41.0, 19.0));
}

#[test]
fn ts_pen_demand_fetches_union_then_the_last_nodes_subset_and_ends_on_it() {
    let (mut manager, urls) = manager_with_google();
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(responses_dir().join("manifest.json")).expect("manifest"),
    )
    .expect("manifest json");
    let font_url = |text: &str| -> (String, Vec<u8>) {
        let css_url = format!(
            "https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text={}",
            core_web_font::encode_uri_component(text)
        );
        let css_file = manifest["exact"][&css_url]["file"]
            .as_str()
            .expect("css file");
        let css = std::fs::read_to_string(responses_dir().join(css_file)).expect("css");
        let url = css
            .split("url(")
            .nth(1)
            .and_then(|rest| rest.split(')').next())
            .expect("font url")
            .to_owned();
        let file = manifest["exact"][&url]["file"].as_str().expect("font file");
        let raw = std::fs::read(responses_dir().join(file)).expect("font bytes");
        (url, core_web_font::sfnt_font(raw).expect("woff2 decodes"))
    };
    let (union_url, union_bytes) = font_url("HWdelor");
    assert!(
        manager
            .load_font("Geist", "Regular", "HelloWorld")
            .is_some(),
        "the union load loads the face"
    );
    assert_eq!(
        manager.loaded_data("Geist", "Regular").as_deref(),
        Some(union_bytes.as_slice())
    );
    let (subset_url, subset_bytes) = font_url(" 345Slo");
    assert!(
        manager
            .load_face_subset("Geist", "Regular", "Sol 543")
            .is_some(),
        "the per-node demand fetches the node's own characters"
    );
    assert_eq!(
        manager.loaded_font_source("Geist", "Regular"),
        Some(crate::LoadedSource::Web(ProviderId::Google))
    );
    let urls = urls.borrow();
    let position = |url: &str| {
        urls.iter()
            .position(|held| held == url)
            .unwrap_or_else(|| panic!("{url} was not fetched: {urls:?}"))
    };
    assert!(
        position(&union_url) < position(&subset_url),
        "the TS record's order: union first, then the last node's demand"
    );
    assert_eq!(
        manager.loaded_data("Geist", "Regular").as_deref(),
        Some(subset_bytes.as_slice()),
        "the per-node demand ends on the last node's own subset"
    );
    assert_ne!(subset_bytes, union_bytes);
}

#[test]
fn a_web_face_measures_the_recorded_size() {
    let (mut manager, _urls) = manager_with_google();
    assert!(manager.load_font("PT Sans", "Regular", "").is_some());
    let measured = manager
        .measure_text(&text_node("PT Sans", "Aa"), None)
        .expect("the text measures");
    assert_eq!((measured.width, measured.height), (18.0, 21.0));
}

struct StubLocalFonts(Vec<String>);

impl crate::LocalFontSource for StubLocalFonts {
    fn list_families(&mut self) -> Vec<String> {
        self.0.clone()
    }
}

#[test]
fn font_host_load_font_uses_its_own_providers_fetch_and_later_registrations() {
    use core_web_font::ProviderId;

    use crate::{FontHost, LoadedSource};

    let urls: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let mut host = FontHost::new_empty().expect("an empty host");
    // Providers off: no web face loads even with a fetcher installed.
    host.set_online_font_providers(&[]);
    host.set_web_font_fetch(Some(Box::new(StubFetch::new(urls.clone()))));
    assert!(
        !host
            .load_font("PT Sans", "Regular", "")
            .expect("no provider answers")
    );
    // The host's own provider list and fetch are what its manager uses (REVM High 1).
    host.set_online_font_providers(&[
        (ProviderId::Google, true),
        (ProviderId::Fontsource, false),
        (ProviderId::Bunny, false),
        (ProviderId::Fontshare, false),
    ]);
    assert!(
        host.load_font("PT Sans", "Regular", "")
            .expect("Google loads PT Sans")
    );
    assert_eq!(
        host.loaded_font_source("PT Sans", "Regular"),
        Some(LoadedSource::Web(ProviderId::Google))
    );
    assert!(
        urls.borrow()
            .iter()
            .any(|url| url.contains("fonts.googleapis.com") && url.contains("PT Sans")),
        "the host's custom fetcher got the provider request: {:?}",
        urls.borrow()
    );

    // Multi-shard face: the first load downloads the stylesheet's shards and keeps them as
    // fallback files; a later request for new characters asks the provider again (coverage).
    assert!(host.load_font("Geist", "Regular", "").expect("Geist loads"));
    assert_eq!(
        host.loaded_font_source("Geist", "Regular"),
        Some(LoadedSource::Web(ProviderId::Google))
    );
    let before = urls.borrow().len();
    assert!(
        host.load_font("Geist", "Regular", "Helo")
            .expect("new characters reload the face")
    );
    assert!(
        urls.borrow().len() > before,
        "remote coverage is fetched again for new characters"
    );

    // A face registered later is visible to the manager's own loads (shared variable face).
    let bytes = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/fonts/responses/fonts/InterVariable-Named.ttf"),
    )
    .expect("fixture font reads");
    host.register_font_file("Later Variable", "Regular", &bytes)
        .expect("document font registers");
    assert!(
        host.load_font("Later Variable", "Bold", "Hi")
            .expect("shared variable face loads the later registration")
    );
    assert!(host.is_style_loaded("Later Variable", "Bold"));
    assert_eq!(
        host.loaded_font_source("Later Variable", "Regular"),
        Some(LoadedSource::Registered)
    );
}

struct MultiShardFetch {
    css: String,
    bodies: HashMap<String, Vec<u8>>,
    urls: Rc<RefCell<Vec<String>>>,
}

impl WebFontFetch for MultiShardFetch {
    fn fetch(&mut self, url: &str, _init: &FetchInit) -> Result<FetchResponse, FetchError> {
        self.urls.borrow_mut().push(url.to_owned());
        if url.starts_with("https://fonts.googleapis.com/css2") {
            return Ok(FetchResponse::new(200, self.css.clone().into_bytes()));
        }
        if let Some(body) = self.bodies.get(url) {
            return Ok(FetchResponse::new(200, body.clone()));
        }
        if url.starts_with("https://fonts.google.com/metadata") {
            let root = responses_dir();
            let body = std::fs::read(root.join("catalog/google.json"))
                .map_err(|error| FetchError(error.to_string()))?;
            return Ok(FetchResponse::new(200, body));
        }
        Ok(FetchResponse::new(404, Vec::new()))
    }
}

#[test]
fn font_host_keeps_every_shard_of_a_multi_file_download() {
    use core_web_font::ProviderId;

    use crate::{FontHost, LoadedSource};

    let root = responses_dir().join("fonts");
    let first = std::fs::read(root.join("InterVariable-Named.ttf")).expect("first body");
    let second = std::fs::read(root.join("InterRegular-Faces.ttf")).expect("second body");
    let css = "@font-face { font-family: 'Geist'; font-style: normal; font-weight: 400; \
               src: url(https://shards.test/a.ttf) format('woff2'); unicode-range: U+0000-00FF; }\n\
               @font-face { font-family: 'Geist'; font-style: normal; font-weight: 400; \
               src: url(https://shards.test/b.ttf) format('woff2'); unicode-range: U+4E00-9FFF; }\n";
    let urls: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let mut bodies = HashMap::new();
    bodies.insert("https://shards.test/a.ttf".to_owned(), first.clone());
    bodies.insert("https://shards.test/b.ttf".to_owned(), second.clone());
    let mut host = FontHost::new_empty().expect("an empty host");
    host.set_online_font_providers(&[
        (ProviderId::Google, true),
        (ProviderId::Fontsource, false),
        (ProviderId::Bunny, false),
        (ProviderId::Fontshare, false),
    ]);
    host.set_web_font_fetch(Some(Box::new(MultiShardFetch {
        css: css.to_owned(),
        bodies,
        urls: urls.clone(),
    })));
    assert!(
        host.load_font("Geist", "Regular", "")
            .expect("the multi-shard face loads")
    );
    assert_eq!(
        host.loaded_font_source("Geist", "Regular"),
        Some(LoadedSource::Web(ProviderId::Google))
    );
    let shards = host.shard_data("Geist", "Regular");
    assert_eq!(shards.len(), 1, "the second @font-face is a shard file");
    assert_eq!(shards[0].bytes(), second.as_slice());
    assert!(
        !host
            .faces()
            .render_shard_families("Geist", "Regular")
            .is_empty(),
        "the shard has its own fallback family name"
    );
}

#[test]
fn font_host_keeps_bytes_when_registration_rejects_a_face() {
    use crate::{FontHost, LoadedSource};

    let mut host = FontHost::new_empty().expect("an empty host");
    host.register_font_file("Broken Font", "Regular", b"not a font file")
        .expect("TS markLoaded keeps the bytes and does not throw");
    assert!(host.is_style_loaded("Broken Font", "Regular"));
    assert_eq!(
        host.loaded_font_source("Broken Font", "Regular"),
        Some(LoadedSource::Registered)
    );
    assert_eq!(
        host.loaded_data("Broken Font", "Regular").as_deref(),
        Some(&b"not a font file"[..]),
        "loadedData still returns the retained bytes"
    );
}

#[test]
fn font_host_list_families_uses_providers_local_seam_and_registered_document() {
    let _config = crate::web::TEST_CONFIG_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::web::reset_web_font_config_for_tests();
    use crate::{FamilySource, FontHost, TextMeasurer};

    let mut host = FontHost::new().expect("bundled faces read");
    assert_eq!(host.list_families(), vec!["Inter".to_owned()]);

    // Enable Google + Fontsource with recorded fetch: Google wins for shared "PT Sans".
    let urls = Rc::new(RefCell::new(Vec::new()));
    host.set_online_font_providers(&[(ProviderId::Google, true), (ProviderId::Fontsource, true)]);
    host.set_web_font_fetch(Some(Box::new(StubFetch::new(urls))));
    let options = host.list_family_options();
    assert!(
        options
            .iter()
            .any(|opt| opt.family == "PT Sans"
                && opt.source == FamilySource::Web(ProviderId::Google))
    );
    assert!(
        options.iter().any(|opt| opt.family == "Aileron"
            && opt.source == FamilySource::Web(ProviderId::Fontsource))
    );

    // LocalFontSource seam overrides web family.
    host.set_local_font_source(Some(Box::new(StubLocalFonts(vec![
        "PT Sans".to_owned(),
        "System Sans".to_owned(),
    ]))));
    let options = host.list_family_options();
    assert!(
        options
            .iter()
            .any(|opt| opt.family == "PT Sans" && opt.source == FamilySource::Local)
    );
    assert!(
        options
            .iter()
            .any(|opt| opt.family == "System Sans" && opt.source == FamilySource::Local)
    );

    // Registered document font overrides local/web.
    let bytes = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/fonts/responses/fonts/InterRegular-Faces.ttf"),
    )
    .expect("fixture font reads");
    host.register_font_file("PT Sans", "Regular", &bytes)
        .expect("document font registers");
    let options = host.list_family_options();
    assert!(
        options
            .iter()
            .any(|opt| opt.family == "PT Sans" && opt.source == FamilySource::Document)
    );

    // Exposed through the TextMeasurer trait for e10::fonts::list_available_fonts.
    let listed = host.list_families();
    assert_eq!(TextMeasurer::list_families(&host), Some(listed));
}

#[test]
fn configure_calls_reset_provider_defaults_to_ts() {
    use crate::FontHost;

    let _config = crate::web::TEST_CONFIG_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::web::reset_web_font_config_for_tests();
    let root = responses_dir();
    FontHost::configure_recorded_web_fonts_without_providers(&root).expect("recorded config");
    let host = FontHost::new_empty().expect("an empty host");
    assert!(
        host.enabled_online_font_providers().is_empty(),
        "without_providers turns every provider off"
    );

    FontHost::configure_recorded_web_fonts(&root).expect("recorded config");
    let host = FontHost::new_empty().expect("an empty host");
    assert_eq!(
        host.enabled_online_font_providers(),
        vec![ProviderId::Google, ProviderId::Fontsource],
        "a later configure returns to TS's Google and Fontsource defaults"
    );

    FontHost::configure_live_web_fonts();
    let host = FontHost::new_empty().expect("an empty host");
    assert_eq!(
        host.enabled_online_font_providers(),
        vec![ProviderId::Google, ProviderId::Fontsource]
    );
    FontHost::configure_recorded_web_fonts(&root).expect("recorded config restored");
}

#[test]
fn process_font_state_is_one_per_process_and_resets() {
    use crate::{FontHost, LoadedSource, process_host, reset_process_fonts};
    let _config = crate::web::TEST_CONFIG_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    crate::web::reset_web_font_config_for_tests();

    reset_process_fonts();
    let main_host = process_host().expect("the process host");
    assert!(!main_host.borrow().is_style_loaded("Inter", "Bold"));

    let worker = std::thread::spawn(|| {
        let host = process_host().expect("the thread's handle");
        assert!(
            host.borrow_mut()
                .load_font("Inter", "Bold", "")
                .expect("the bundled face loads")
        );
        host.borrow_mut()
            .register_font_file("Shared Face", "Regular", b"not a font file")
            .expect("the registered face is kept");
    });
    worker.join().expect("the worker joins");

    // The main thread's already-created host syncs the faces another thread loaded.
    let host = process_host().expect("the process host");
    assert!(host.borrow().is_style_loaded("Inter", "Bold"));
    assert_eq!(
        host.borrow().loaded_font_source("Shared Face", "Regular"),
        Some(LoadedSource::Registered)
    );
    assert!(host.borrow().is_family_loaded("Shared Face"));
    // A local (non-process) host never publishes into the process state.
    let mut local = FontHost::new_empty().expect("a local host");
    local
        .register_font_file("Local Face", "Regular", b"local bytes")
        .expect("local registers");
    assert!(
        !process_host()
            .expect("the process host")
            .borrow()
            .is_family_loaded("Local Face")
    );

    reset_process_fonts();
    let host = process_host().expect("a fresh process host");
    assert!(!host.borrow().is_style_loaded("Inter", "Bold"));
    assert!(!host.borrow().is_family_loaded("Shared Face"));
    reset_process_fonts();
}
