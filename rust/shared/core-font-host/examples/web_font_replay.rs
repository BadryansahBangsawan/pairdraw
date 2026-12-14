//! Replays `rust/parity/fonts/cases.json` against the recorded TS oracle
//! (`recorded.json`, made by `record.ts` with `setWebFontFetch` stubs and no network) and requires
//! every record to match: the URLs requested in order, the face chosen, its source, readiness and
//! the measured size of the sample text.
//!
//! `cargo run --release --manifest-path rust/shared/core-font-host/Cargo.toml --example web_font_replay`

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use core_font_host::{
    DownloadedFontCache, FaceUse, FontData, LoadedSource, WebFontManager, read_font_readiness,
    resolve_font_readiness,
};
use core_web_font::{FetchError, FetchInit, FetchResponse, ProviderId, WebFontFetch};
use scene_graph::scene::fields;
use scene_graph::types::{Field, JsString, NodeField, NodeType, SceneNode, Slot, TextAutoResize};
use serde_json::{Value, json};

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../parity/fonts")
}

/// Serves the recorded response bodies and logs each URL, as the TS stub does.
struct StubFetch {
    root: PathBuf,
    manifest: HashMap<String, (u16, String)>,
    urls: Rc<RefCell<Vec<String>>>,
}

impl StubFetch {
    fn new(urls: Rc<RefCell<Vec<String>>>) -> Self {
        let root = fonts_dir().join("responses");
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
            Some((status, file)) => {
                let body = std::fs::read(self.root.join(file))
                    .map_err(|error| FetchError(error.to_string()))?;
                Ok(FetchResponse::new(*status, body))
            }
            None => Ok(FetchResponse::new(404, Vec::new())),
        }
    }
}

/// `setDownloadedFontCache` over the recording's seeds.
struct SeedCache {
    files: HashMap<String, Vec<u8>>,
}

impl DownloadedFontCache for SeedCache {
    fn read(&mut self, family: &str, style: &str, _characters: &str) -> Option<Vec<u8>> {
        self.files.get(&format!("{family}|{style}")).cloned()
    }

    fn write(&mut self, family: &str, style: &str, data: &[u8], _characters: &str) {
        self.files
            .insert(format!("{family}|{style}"), data.to_vec());
    }
}

fn sample_node(sample: &Value) -> SceneNode {
    let mut node = fields::empty_node();
    fields::set(&mut node, NodeField::Type(Slot::Value(NodeType::Text)));
    node.text = Field::Value(JsString::from(
        sample.get("text").and_then(Value::as_str).unwrap_or(""),
    ));
    node.font_size = Field::Value(
        sample
            .get("fontSize")
            .and_then(Value::as_f64)
            .unwrap_or(16.0),
    );
    node.font_family = Field::Value(JsString::from(
        sample
            .get("family")
            .and_then(Value::as_str)
            .unwrap_or("Inter"),
    ));
    node.font_weight = Field::Value(
        sample
            .get("weight")
            .and_then(Value::as_f64)
            .unwrap_or(400.0),
    );
    node.italic = Field::Value(
        sample
            .get("italic")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    );
    if let Some(style) = sample.get("style").and_then(Value::as_str) {
        node.font_style = Field::Value(Some(JsString::from(style)));
    }
    node.text_auto_resize = Field::Value(TextAutoResize::WidthAndHeight);
    // `createNode`'s text default (node-defaults.ts:187).
    node.optical_size_from_font_size = Field::Value(true);
    node
}

fn sample_face(sample: &Value) -> FaceUse {
    FaceUse::of_text(
        sample
            .get("family")
            .and_then(Value::as_str)
            .unwrap_or("Inter"),
        sample.get("style").and_then(Value::as_str),
        sample
            .get("weight")
            .and_then(Value::as_f64)
            .unwrap_or(400.0),
        sample
            .get("italic")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    )
}

fn provider_settings(providers: &Value) -> Vec<(ProviderId, bool)> {
    ProviderId::ALL
        .into_iter()
        .map(|provider| {
            let enabled = providers
                .get(provider.label())
                .and_then(Value::as_bool)
                .unwrap_or(false);
            (provider, enabled)
        })
        .collect()
}

fn number(value: f64) -> Value {
    if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

fn run_case(case: &Value) -> Value {
    let name = case.get("name").and_then(Value::as_str).unwrap_or("");
    let sample = case.get("sample").cloned().unwrap_or(Value::Null);
    let text = sample.get("text").and_then(Value::as_str).unwrap_or("");
    let urls: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let mut manager = WebFontManager::new().expect("the bundled faces read");
    let providers = case.get("providers").cloned().unwrap_or(Value::Null);
    manager.set_online_font_providers(&provider_settings(&providers));
    manager.set_web_font_fetch(Some(Box::new(StubFetch::new(urls.clone()))));
    if let Some(seeds) = case.get("cacheSeed").and_then(Value::as_array) {
        let root = fonts_dir().join("responses");
        let mut files = HashMap::new();
        for seed in seeds {
            let family = seed.get("family").and_then(Value::as_str).unwrap_or("");
            let style = seed
                .get("style")
                .and_then(Value::as_str)
                .unwrap_or("Regular");
            let file = seed.get("file").and_then(Value::as_str).unwrap_or("");
            if let Ok(bytes) = std::fs::read(root.join(file)) {
                files.insert(format!("{family}|{style}"), bytes);
            }
        }
        manager.set_downloaded_font_cache(Some(Box::new(SeedCache { files })));
    }
    if let Some(host_catalog) = case.get("hostCatalog").and_then(Value::as_array) {
        let families: Vec<String> = host_catalog
            .iter()
            .filter_map(|entry| {
                entry
                    .get("family")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .collect();
        manager.set_host_font_families(families);
    }
    if let Some(registered) = case.get("registeredFonts").and_then(Value::as_array) {
        let root = fonts_dir().join("responses");
        for reg in registered {
            let family = reg.get("family").and_then(Value::as_str).unwrap_or("");
            let style = reg
                .get("style")
                .and_then(Value::as_str)
                .unwrap_or("Regular");
            let file = reg.get("file").and_then(Value::as_str).unwrap_or("");
            if let Ok(bytes) = std::fs::read(root.join(file)) {
                manager.mark_loaded(
                    family,
                    style,
                    FontData::Owned(std::sync::Arc::from(bytes)),
                    LoadedSource::Registered,
                );
            }
        }
    }

    let node = sample_node(&sample);
    let mut outcomes = Vec::new();
    if let Some(requests) = case.get("requests").and_then(Value::as_array) {
        for request in requests {
            let kind = request.get("kind").and_then(Value::as_str).unwrap_or("");
            let family = request
                .get("family")
                .and_then(Value::as_str)
                .or_else(|| sample.get("family").and_then(Value::as_str))
                .unwrap_or("Inter")
                .to_owned();
            if kind == "resolveFontReadiness" {
                let face = sample_face(&sample);
                resolve_font_readiness(&mut manager, std::slice::from_ref(&face), text);
                let style = request
                    .get("style")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| face.style.clone());
                outcomes.push(json!({
                    "kind": kind,
                    "family": family,
                    "style": style,
                    "loaded": manager.is_style_loaded(&family, &face.style),
                    "source": manager.loaded_font_source(&family, &face.style).map(|source| source.as_str()),
                    "renderFamily": manager.render_family(&family, &face.style),
                    "renderShardFamilies": manager.render_shard_families(&family, &face.style),
                }));
                continue;
            }
            let style = request
                .get("style")
                .and_then(Value::as_str)
                .unwrap_or("Regular")
                .to_owned();
            let characters = request
                .get("characters")
                .and_then(Value::as_str)
                .unwrap_or("");
            let data = if kind == "loadRemoteFont" {
                manager.load_remote_font(&family, &style, characters)
            } else {
                manager.load_font(&family, &style, characters)
            };
            outcomes.push(json!({
                "kind": kind,
                "family": family,
                "style": style,
                "loaded": data.is_some(),
                "source": manager.loaded_font_source(&family, &style).map(|source| source.as_str()),
                "renderFamily": manager.render_family(&family, &style),
                "renderShardFamilies": manager.render_shard_families(&family, &style),
            }));
        }
    }

    let list_families_flag = case
        .get("listFamilies")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let family_options = if list_families_flag {
        Some(manager.list_family_options())
    } else {
        None
    };
    let families = if list_families_flag {
        Some(manager.list_families())
    } else {
        None
    };

    let face = sample_face(&sample);
    let readiness = read_font_readiness(&manager, std::slice::from_ref(&face));
    let measured = manager.measure_text(&node, None);
    let mut record = json!({
        "name": name,
        "urls": urls.borrow().clone(),
        "outcomes": outcomes,
        "notoEmojiLoaded": manager.is_style_loaded(core_font_host::NOTO_COLOR_EMOJI_FAMILY, "Regular"),
        "notoEmojiSource": manager
            .loaded_font_source(core_font_host::NOTO_COLOR_EMOJI_FAMILY, "Regular")
            .map(|source| source.as_str()),
        "readiness": {
            "faithful": readiness.faithful,
            "faces": readiness.faces.iter().map(|face| json!({
                "family": face.family,
                "style": face.style,
                "name": face.name,
                "status": face.status.as_str(),
                "source": face.source,
                "substituteFamily": face.substitute_family,
            })).collect::<Vec<_>>(),
        },
        "measured": measured.map(|size| json!({
            "width": number(size.width),
            "height": number(size.height),
        })),
    });
    if let (Some(options), Some(obj)) = (family_options, record.as_object_mut()) {
        obj.insert(
            "familyOptions".to_owned(),
            Value::Array(
                options
                    .into_iter()
                    .map(|opt| {
                        json!({
                            "family": opt.family,
                            "source": opt.source.as_str(),
                        })
                    })
                    .collect(),
            ),
        );
    }
    if let (Some(families), Some(obj)) = (families, record.as_object_mut()) {
        obj.insert(
            "families".to_owned(),
            Value::Array(families.into_iter().map(Value::String).collect()),
        );
    }
    record
}

fn main() {
    let dir: &Path = &fonts_dir();
    let cases: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("cases.json")).expect("cases.json reads"),
    )
    .expect("cases.json parses");
    let recorded: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("recorded.json")).expect("recorded.json reads"),
    )
    .expect("recorded.json parses");
    let cases = cases.as_array().expect("cases is a list");
    let recorded = recorded.as_array().expect("recorded is a list");
    let mut matched = 0;
    let mut failures: Vec<String> = Vec::new();
    for case in cases {
        let name = case.get("name").and_then(Value::as_str).unwrap_or("");
        let Some(expected) = recorded
            .iter()
            .find(|record| record.get("name").and_then(Value::as_str) == Some(name))
        else {
            failures.push(format!("{name}: no recorded record"));
            continue;
        };
        let actual = run_case(case);
        if &actual == expected {
            matched += 1;
        } else {
            failures.push(format!(
                "{name}:\n  expected {}\n  actual   {}",
                serde_json::to_string(expected).unwrap_or_default(),
                serde_json::to_string(&actual).unwrap_or_default()
            ));
        }
    }
    for failure in &failures {
        println!("MISMATCH {failure}");
    }
    println!("{matched}/{} records match", cases.len());
    if !failures.is_empty() {
        std::process::exit(1);
    }
}
