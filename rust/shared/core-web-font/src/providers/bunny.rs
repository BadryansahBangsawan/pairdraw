//! Bunny Fonts (`unifont`'s `bunny`): one family list, and a stylesheet request per variant.

use std::collections::HashMap;

use serde_json::Value;

use crate::css::extract_font_face_data;
use crate::fetch::{FetchInit, WebFontFetch};
use crate::js_number;
use crate::provider::{
    FaceMeta, FontFace, FontProperties, ResolveOptions, ResolveResult, WebFontProvider,
};
use crate::providers::{
    clean_font_faces, css_faces_for_subsets, filter_known_styles, prepare_weights, resolve_sources,
};

const BASE_URL: &str = "https://fonts.bunny.net";

struct BunnyFont {
    id: String,
    weights: Vec<String>,
    styles: Vec<String>,
    subsets: Vec<String>,
    category: String,
}

pub struct BunnyProvider {
    fonts: HashMap<String, BunnyFont>,
    cache: HashMap<String, ResolveResult>,
}

impl BunnyProvider {
    pub fn new(fetch: &mut dyn WebFontFetch) -> Result<Self, String> {
        let response = fetch
            .fetch(&format!("{BASE_URL}/list"), &FetchInit::none())
            .map_err(|error| error.to_string())?;
        let json = response.json().map_err(|error| error.to_string())?;
        let mut fonts = HashMap::new();
        if let Some(entries) = json.as_object() {
            for (id, entry) in entries {
                let family_name = entry
                    .get("familyName")
                    .and_then(Value::as_str)
                    .unwrap_or(id)
                    .to_owned();
                fonts.insert(
                    family_name.clone(),
                    BunnyFont {
                        id: id.clone(),
                        weights: entry
                            .get("weights")
                            .and_then(Value::as_array)
                            .map(|values| {
                                values
                                    .iter()
                                    .filter_map(|value| value.as_f64().map(js_number))
                                    .collect()
                            })
                            .unwrap_or_default(),
                        styles: strings(entry, "styles"),
                        subsets: entry
                            .get("variants")
                            .and_then(Value::as_object)
                            .map(|variants| variants.keys().cloned().collect())
                            .unwrap_or_default(),
                        category: entry
                            .get("category")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_owned(),
                    },
                );
            }
        }
        Ok(Self {
            fonts,
            cache: HashMap::new(),
        })
    }

    /// The family id a name maps to: Bunny's list key is the name, its stylesheet id the slug.
    fn id_for(&self, family: &str) -> Option<&str> {
        self.fonts.get(family).map(|font| font.id.as_str())
    }
}

fn strings(entry: &Value, key: &str) -> Vec<String> {
    entry
        .get(key)
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

impl WebFontProvider for BunnyProvider {
    fn list_fonts(&mut self, _fetch: &mut dyn WebFontFetch) -> Vec<String> {
        self.fonts.keys().cloned().collect()
    }

    fn font_properties(
        &mut self,
        _fetch: &mut dyn WebFontFetch,
        family: &str,
    ) -> Option<FontProperties> {
        let font = self.fonts.get(family)?;
        Some(FontProperties {
            axes: Vec::new(),
            formats: vec!["woff2".to_owned(), "woff".to_owned()],
            styles: filter_known_styles(&font.styles),
            subsets: font.subsets.clone(),
            weights: font.weights.clone(),
        })
    }

    fn resolve_font(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
        options: &ResolveOptions,
    ) -> Option<ResolveResult> {
        let font = self.fonts.get(family)?;
        let cache_key = format!("{family}|{}", options.cache_key());
        if let Some(cached) = self.cache.get(&cache_key) {
            return Some(cached.clone());
        }
        let id = self.id_for(family)?.to_owned();
        let weights = prepare_weights(&options.weights, false, &font.weights);
        let mut styles: Vec<String> = Vec::new();
        for style in &options.styles {
            let mapped = match style.as_str() {
                "italic" | "oblique" => "i",
                _ => "",
            };
            if !styles.iter().any(|held| held == mapped) {
                styles.push(mapped.to_owned());
            }
        }
        if weights.is_empty() || styles.is_empty() {
            return Some(ResolveResult::default());
        }
        let variants: Vec<String> = weights
            .iter()
            .flat_map(|weight| {
                styles
                    .iter()
                    .map(|style| format!("{}{style}", weight.weight))
                    .collect::<Vec<_>>()
            })
            .collect();
        let css_url = format!("{BASE_URL}/css?family={id}:{}", variants.join(","));
        let response = fetch.fetch(&css_url, &FetchInit::none()).ok()?;
        let css = response.text();
        let mut faces: Vec<FontFace> = Vec::new();
        for group in css_faces_for_subsets(&css, &options.subsets) {
            for mut face in resolve_sources(extract_font_face_data(&group.css), &css_url) {
                face.meta = Some(FaceMeta {
                    priority: None,
                    subset: group.subset.clone(),
                });
                faces.push(face);
            }
        }
        let result = ResolveResult {
            fonts: clean_font_faces(faces, &options.formats),
            fallbacks: match font.category.as_str() {
                "sans-serif" => vec!["sans-serif".to_owned()],
                "serif" => vec!["serif".to_owned()],
                "monospace" => vec!["monospace".to_owned()],
                _ => Vec::new(),
            },
        };
        self.cache.insert(cache_key, result.clone());
        Some(result)
    }
}
