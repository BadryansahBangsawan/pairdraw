//! Google's Material Symbols, served from its icon catalogue (`unifont`'s `googleicons`): one
//! `css2` request with every axis, or the icon stylesheet for a family named `... Icons`.

use std::collections::HashMap;

use serde_json::Value;

use crate::css::extract_font_face_data;
use crate::fetch::{FetchInit, WebFontFetch};
use crate::provider::{FontProperties, ResolveOptions, ResolveResult, WebFontProvider};
use crate::providers::{clean_font_faces, resolve_sources};

const ICONS_META_URL: &str =
    "https://fonts.google.com/metadata/icons?key=material_symbols&incomplete=true";
const ICON_AXES: &str = "opsz,wght,FILL,GRAD@20..48,100..700,0..1,-50..200";

use super::google::user_agent;

pub struct GoogleIconsProvider {
    families: Vec<String>,
    cache: HashMap<String, ResolveResult>,
}

impl GoogleIconsProvider {
    pub fn new(fetch: &mut dyn WebFontFetch) -> Result<Self, String> {
        let response = fetch
            .fetch(ICONS_META_URL, &FetchInit::none())
            .map_err(|error| error.to_string())?;
        let text = response.text();
        let body = match text.find('\n') {
            Some(index) => &text[index + 1..],
            None => text.as_str(),
        };
        let json: Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
        let families = json
            .get("families")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            families,
            cache: HashMap::new(),
        })
    }
}

impl WebFontProvider for GoogleIconsProvider {
    fn list_fonts(&mut self, _fetch: &mut dyn WebFontFetch) -> Vec<String> {
        self.families.clone()
    }

    fn font_properties(
        &mut self,
        _fetch: &mut dyn WebFontFetch,
        family: &str,
    ) -> Option<FontProperties> {
        if !self.families.iter().any(|held| held == family) {
            return None;
        }
        Some(FontProperties {
            axes: Vec::new(),
            formats: ["woff2", "woff", "ttf", "eot"]
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            styles: vec!["normal".to_owned()],
            subsets: Vec::new(),
            weights: vec![if family.contains("Icons") {
                "400".to_owned()
            } else {
                "100 700".to_owned()
            }],
        })
    }

    fn resolve_font(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
        options: &ResolveOptions,
    ) -> Option<ResolveResult> {
        if !self.families.iter().any(|held| held == family) {
            return None;
        }
        let cache_key = format!("{family}|{}", options.cache_key());
        if let Some(cached) = self.cache.get(&cache_key) {
            return Some(cached.clone());
        }
        let icon_names = options.glyphs.as_ref().map(|glyphs| {
            let mut characters: Vec<char> = glyphs.chars().collect();
            characters.sort();
            characters.into_iter().collect::<String>()
        });
        let mut css = String::new();
        for format in &options.formats {
            let Some(agent) = user_agent(format) else {
                continue;
            };
            let url = if family.contains("Icons") {
                format!("https://fonts.googleapis.com/icon?family={family}")
            } else {
                let mut url =
                    format!("https://fonts.googleapis.com/css2?family={family}:{ICON_AXES}");
                if let Some(names) = &icon_names {
                    url.push_str("&icon_names=");
                    url.push_str(names);
                }
                url
            };
            let response = fetch.fetch(&url, &FetchInit::user_agent(agent)).ok()?;
            css.push_str(&response.text());
        }
        let faces = resolve_sources(
            extract_font_face_data(&css),
            "https://fonts.googleapis.com/",
        );
        let result = ResolveResult {
            fonts: clean_font_faces(faces, &options.formats),
            fallbacks: Vec::new(),
        };
        self.cache.insert(cache_key, result.clone());
        Some(result)
    }
}
