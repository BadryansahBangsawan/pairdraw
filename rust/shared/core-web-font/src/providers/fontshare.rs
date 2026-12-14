//! Fontshare (`unifont`'s `fontshare`): a paged family list, its styles and axes, and one
//! stylesheet request for the numbers each variant is addressed by.

use std::collections::HashMap;

use serde_json::Value;

use crate::css::extract_font_face_data;
use crate::fetch::{FetchInit, WebFontFetch};
use crate::js_number;
use crate::provider::{Axis, FontProperties, ResolveOptions, ResolveResult, WebFontProvider};
use crate::providers::{clean_font_faces, prepare_weights, resolve_sources};

const BASE_URL: &str = "https://api.fontshare.com/v2";
const PAGE_SIZE: i64 = 100;

struct FontshareStyle {
    is_italic: bool,
    is_variable: bool,
    /// `weight.weight`.
    weight: f64,
    /// `weight.number`.
    number: f64,
}

struct FontshareFont {
    name: String,
    slug: String,
    category: String,
    axes: Vec<Axis>,
    styles: Vec<FontshareStyle>,
}

pub struct FontshareProvider {
    fonts: Vec<FontshareFont>,
    by_name: HashMap<String, usize>,
    cache: HashMap<String, ResolveResult>,
}

impl FontshareProvider {
    pub fn new(fetch: &mut dyn WebFontFetch) -> Result<Self, String> {
        let mut fonts = Vec::new();
        let mut offset = 0;
        loop {
            let url = format!("{BASE_URL}/fonts?offset={offset}&limit={PAGE_SIZE}");
            let response = fetch
                .fetch(&url, &FetchInit::none())
                .map_err(|error| error.to_string())?;
            let json = response.json().map_err(|error| error.to_string())?;
            let chunk = json.get("fonts").and_then(Value::as_array);
            if let Some(entries) = chunk {
                fonts.extend(entries.iter().filter_map(parse_font));
            }
            let has_more = json
                .get("has_more")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            offset += PAGE_SIZE;
            if !has_more {
                break;
            }
        }
        let by_name = fonts
            .iter()
            .enumerate()
            .map(|(index, font)| (font.name.clone(), index))
            .collect();
        Ok(Self {
            fonts,
            by_name,
            cache: HashMap::new(),
        })
    }

    fn font(&self, family: &str) -> Option<&FontshareFont> {
        self.by_name.get(family).map(|index| &self.fonts[*index])
    }
}

fn parse_font(entry: &Value) -> Option<FontshareFont> {
    Some(FontshareFont {
        name: entry.get("name")?.as_str()?.to_owned(),
        slug: entry.get("slug")?.as_str()?.to_owned(),
        category: entry
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        axes: entry
            .get("axes")
            .and_then(Value::as_array)
            .map(|axes| {
                axes.iter()
                    .filter_map(|axis| {
                        Some(Axis {
                            tag: axis.get("property")?.as_str()?.to_owned(),
                            min: axis.get("range_left")?.as_f64()?,
                            max: axis.get("range_right")?.as_f64()?,
                            default: axis.get("range_default")?.as_f64()?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        styles: entry
            .get("styles")
            .and_then(Value::as_array)
            .map(|styles| {
                styles
                    .iter()
                    .filter_map(|style| {
                        let weight = style.get("weight")?;
                        Some(FontshareStyle {
                            is_italic: style
                                .get("is_italic")
                                .and_then(Value::as_bool)
                                .unwrap_or(false),
                            is_variable: style
                                .get("is_variable")
                                .and_then(Value::as_bool)
                                .unwrap_or(false),
                            weight: weight.get("weight")?.as_f64()?,
                            number: weight.get("number")?.as_f64()?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    })
}

fn get_fallbacks(category: &str) -> Vec<String> {
    if category.contains("Serif") {
        return vec!["serif".to_owned()];
    }
    if category.contains("Sans") {
        return vec!["sans-serif".to_owned()];
    }
    Vec::new()
}

impl WebFontProvider for FontshareProvider {
    fn list_fonts(&mut self, _fetch: &mut dyn WebFontFetch) -> Vec<String> {
        self.fonts.iter().map(|font| font.name.clone()).collect()
    }

    fn font_properties(
        &mut self,
        _fetch: &mut dyn WebFontFetch,
        family: &str,
    ) -> Option<FontProperties> {
        let font = self.font(family)?;
        let mut styles = vec!["normal".to_owned()];
        let mut weights: Vec<String> = Vec::new();
        for style in &font.styles {
            if style.is_italic && !styles.iter().any(|held| held == "italic") {
                styles.push("italic".to_owned());
            }
            if style.is_variable {
                if let Some(axis) = font.axes.iter().find(|axis| axis.tag == "wght") {
                    let range = format!("{} {}", js_number(axis.min), js_number(axis.max));
                    if !weights.contains(&range) {
                        weights.push(range);
                    }
                }
            } else {
                let weight = js_number(style.weight);
                if !weights.contains(&weight) {
                    weights.push(weight);
                }
            }
        }
        Some(FontProperties {
            axes: font.axes.clone(),
            formats: vec!["woff2".to_owned(), "woff".to_owned(), "ttf".to_owned()],
            styles,
            subsets: Vec::new(),
            weights,
        })
    }

    fn resolve_font(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
        options: &ResolveOptions,
    ) -> Option<ResolveResult> {
        let font = self.font(family)?;
        let cache_key = format!("{family}|{}", options.cache_key());
        if let Some(cached) = self.cache.get(&cache_key) {
            return Some(cached.clone());
        }
        let has_variable = font.styles.iter().any(|style| style.is_variable);
        let axis = if has_variable {
            font.axes.iter().find(|axis| axis.tag == "wght")
        } else {
            None
        };
        let static_weights: Vec<String> = font
            .styles
            .iter()
            .filter(|style| !style.is_variable)
            .map(|style| js_number(style.weight))
            .collect();
        let axis_range =
            axis.map(|axis| format!("{} {}", js_number(axis.min), js_number(axis.max)));
        let mut weights: Vec<String> = Vec::new();
        for prepared in prepare_weights(
            &options.weights,
            has_variable && axis.is_some(),
            &static_weights,
        ) {
            if !prepared.variable {
                if !weights.contains(&prepared.weight) {
                    weights.push(prepared.weight);
                }
                continue;
            }
            let mut bounds = prepared.weight.split(' ');
            let min = bounds
                .next()
                .unwrap_or_default()
                .parse::<f64>()
                .unwrap_or(f64::NAN);
            let max = bounds
                .next()
                .unwrap_or_default()
                .parse::<f64>()
                .unwrap_or(f64::NAN);
            match axis {
                Some(axis) if min <= axis.min && max >= axis.max => {
                    if let Some(range) = &axis_range
                        && !weights.contains(range)
                    {
                        weights.push(range.clone());
                    }
                }
                _ => {
                    for static_weight in &static_weights {
                        if let Ok(value) = static_weight.parse::<f64>()
                            && value >= min
                            && value <= max
                            && !weights.contains(static_weight)
                        {
                            weights.push(static_weight.clone());
                        }
                    }
                }
            }
        }
        let mut numbers: Vec<String> = Vec::new();
        for style in &font.styles {
            if style.is_italic && !options.styles.iter().any(|held| held == "italic") {
                continue;
            }
            if !style.is_italic && !options.styles.iter().any(|held| held == "normal") {
                continue;
            }
            if style.is_variable {
                let Some(range) = &axis_range else {
                    continue;
                };
                if !weights.contains(range) {
                    continue;
                }
            } else if !weights.contains(&js_number(style.weight)) {
                continue;
            }
            numbers.push(js_number(style.number));
        }
        if numbers.is_empty() {
            return Some(ResolveResult::default());
        }
        let css_url = format!("{BASE_URL}/css?f[]={}@{}", font.slug, numbers.join(","));
        let response = fetch.fetch(&css_url, &FetchInit::none()).ok()?;
        let faces = resolve_sources(extract_font_face_data(&response.text()), &css_url);
        let result = ResolveResult {
            fonts: clean_font_faces(faces, &options.formats),
            fallbacks: get_fallbacks(&font.category),
        };
        self.cache.insert(cache_key, result.clone());
        Some(result)
    }
}
