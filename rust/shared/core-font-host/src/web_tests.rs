#![cfg(test)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use serde_json::Value;

use core_web_font::{FetchError, FetchInit, FetchResponse, ProviderId, WebFontFetch};
use scene_graph::scene::fields;
use scene_graph::types::{Field, JsString, NodeField, NodeType, SceneNode, Slot, TextAutoResize};

use crate::prepare::{FaceUse, ReadinessStatus, read_font_readiness, resolve_font_readiness};
use crate::web::{NOTO_COLOR_EMOJI_FAMILY, WebFontManager};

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

#[test]
fn the_bundled_default_answers_a_missing_family() {
    let manager = WebFontManager::new().expect("the bundled faces read");
    let readiness = read_font_readiness(
        &manager,
        &[FaceUse::of_text("Stub Sans", None, 400.0, false)],
    );
    assert_eq!(readiness.faces.len(), 1);
    assert_eq!(readiness.faces[0].status, ReadinessStatus::Substituted);
    assert_eq!(
        readiness.faces[0].substitute_family.as_deref(),
        Some("Inter")
    );
    assert!(!readiness.faithful);
    assert!(!manager.is_loaded("Stub Sans"));
}

#[test]
fn a_named_style_loads_only_when_the_variable_file_names_it() {
    let (mut manager, urls) = manager_with_google();
    assert!(manager.load_font("Stub Named", "Thin", "").is_some());
    assert_eq!(
        manager.loaded_font_source("Stub Named", "Thin"),
        Some(crate::LoadedSource::Web(ProviderId::Google))
    );
    assert!(
        manager
            .load_font("Stub Named", "NonexistentStyle", "")
            .is_none(),
        "the file has no instance of that name"
    );
    assert_eq!(
        urls.borrow().len(),
        6,
        "the second request downloads the same file and asks no new stylesheet"
    );
}

#[test]
fn emoji_text_loads_noto_and_measures_like_the_recording() {
    let (mut manager, _urls) = manager_with_google();
    let face = FaceUse::of_text("Inter", None, 400.0, false);
    let readiness = resolve_font_readiness(&mut manager, &[face], "Aa 😀");
    assert!(readiness.faithful);
    assert_eq!(
        manager.loaded_font_source(NOTO_COLOR_EMOJI_FAMILY, "Regular"),
        Some(crate::LoadedSource::Web(ProviderId::Google))
    );
    let measured = manager
        .measure_text(&text_node("Inter", "Aa 😀"), None)
        .expect("the text measures");
    assert_eq!((measured.width, measured.height), (41.0, 19.0));
}

#[test]
fn a_web_face_measures_the_recorded_size() {
    let (mut manager, _urls) = manager_with_google();
    assert!(manager.load_font("Stub Sans", "Regular", "").is_some());
    let measured = manager
        .measure_text(&text_node("Stub Sans", "Aa"), None)
        .expect("the text measures");
    assert_eq!((measured.width, measured.height), (20.0, 19.0));
}

struct StubLocalFonts(Vec<String>);

impl crate::LocalFontSource for StubLocalFonts {
    fn list_families(&mut self) -> Vec<String> {
        self.0.clone()
    }
}

#[test]
fn font_host_list_families_uses_providers_local_seam_and_registered_document() {
    use crate::{FamilySource, FontHost, TextMeasurer};

    let mut host = FontHost::new().expect("bundled faces read");
    assert_eq!(host.list_families(), vec!["Inter".to_owned()]);

    // Enable Google + Fontsource with stubbed fetch: Google wins for shared "Stub Sans".
    let urls = Rc::new(RefCell::new(Vec::new()));
    host.set_online_font_providers(&[(ProviderId::Google, true), (ProviderId::Fontsource, true)]);
    host.set_web_font_fetch(Some(Box::new(StubFetch::new(urls))));
    let options = host.list_family_options();
    assert!(options.iter().any(
        |opt| opt.family == "Stub Sans" && opt.source == FamilySource::Web(ProviderId::Google)
    ));
    assert!(options.iter().any(|opt| opt.family == "Stub Source VF"
        && opt.source == FamilySource::Web(ProviderId::Fontsource)));

    // LocalFontSource seam overrides web family.
    host.set_local_font_source(Some(Box::new(StubLocalFonts(vec![
        "Stub Sans".to_owned(),
        "System Sans".to_owned(),
    ]))));
    let options = host.list_family_options();
    assert!(
        options
            .iter()
            .any(|opt| opt.family == "Stub Sans" && opt.source == FamilySource::Local)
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
    host.register_font_file("Stub Sans", "Regular", &bytes)
        .expect("document font registers");
    let options = host.list_family_options();
    assert!(
        options
            .iter()
            .any(|opt| opt.family == "Stub Sans" && opt.source == FamilySource::Document)
    );

    // Exposed through the TextMeasurer trait for e10::fonts::list_available_fonts.
    let listed = host.list_families();
    assert_eq!(TextMeasurer::list_families(&host), Some(listed));
}
