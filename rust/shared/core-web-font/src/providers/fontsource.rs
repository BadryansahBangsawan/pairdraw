//! Fontsource (`unifont`'s `fontsource`): its font list, the per-font detail that names each
//! variant's files, and the variable axes a shard's weight range comes from.

use std::collections::HashMap;

use serde_json::Value;

use crate::fetch::{FetchInit, WebFontFetch};
use crate::js_number;
use crate::provider::{
    Axis, FaceMeta, FaceWeight, FontFace, FontProperties, FontSource, RemoteSource, ResolveOptions,
    ResolveResult, WebFontProvider,
};
use crate::providers::{clean_font_faces, filter_known_styles, prepare_weights};

const BASE_URL: &str = "https://api.fontsource.org/v1";
const CDN: &str = "https://cdn.jsdelivr.net/fontsource/fonts";

/// The axes Fontsource names in a file's slug; another axis asks for the `full` slug.
const REGISTERED_AXES: [&str; 5] = ["wght", "ital", "slnt", "wdth", "opsz"];

struct FontsourceFont {
    id: String,
    family: String,
    variable: bool,
    weights: Vec<String>,
    styles: Vec<String>,
    subsets: Vec<String>,
    def_subset: String,
    category: String,
}

pub struct FontsourceProvider {
    fonts: Vec<FontsourceFont>,
    by_name: HashMap<String, usize>,
    axes: HashMap<String, Value>,
    cache: HashMap<String, ResolveResult>,
}

impl FontsourceProvider {
    pub fn new(fetch: &mut dyn WebFontFetch) -> Result<Self, String> {
        let response = fetch
            .fetch(&format!("{BASE_URL}/fonts"), &FetchInit::none())
            .map_err(|error| error.to_string())?;
        let json = response.json().map_err(|error| error.to_string())?;
        let fonts = json
            .as_array()
            .map(|items| items.iter().filter_map(parse_font).collect::<Vec<_>>())
            .unwrap_or_default();
        let by_name = fonts
            .iter()
            .enumerate()
            .map(|(index, font)| (font.family.clone(), index))
            .collect();
        Ok(Self {
            fonts,
            by_name,
            axes: HashMap::new(),
            cache: HashMap::new(),
        })
    }

    fn font(&self, family: &str) -> Option<&FontsourceFont> {
        self.by_name.get(family).map(|index| &self.fonts[*index])
    }

    /// `getVariableAxes`: the font's variable axes, fetched once per family.
    fn variable_axes(&mut self, fetch: &mut dyn WebFontFetch, family: &str) -> Option<Value> {
        if let Some(axes) = self.axes.get(family) {
            return Some(axes.clone());
        }
        let font = self.font(family)?;
        let response = fetch
            .fetch(
                &format!("{BASE_URL}/variable/{}", font.id),
                &FetchInit::none(),
            )
            .ok()?;
        let json = response.json().ok()?;
        self.axes.insert(family.to_owned(), json.clone());
        Some(json)
    }
}

fn parse_font(entry: &Value) -> Option<FontsourceFont> {
    Some(FontsourceFont {
        id: entry.get("id")?.as_str()?.to_owned(),
        family: entry.get("family")?.as_str()?.to_owned(),
        variable: entry
            .get("variable")
            .and_then(Value::as_bool)
            .unwrap_or(false),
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
        subsets: strings(entry, "subsets"),
        def_subset: entry
            .get("defSubset")
            .and_then(Value::as_str)
            .unwrap_or("latin")
            .to_owned(),
        category: entry
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
    })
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

fn axis_number(axis: &Value, key: &str) -> Option<f64> {
    axis.get(key).and_then(|value| match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse::<f64>().ok(),
        _ => None,
    })
}

/// `pickFontsourceAxisSlug`: `wght` when only weight varies, else `standard`/`full`.
fn axis_slug(tags: &[String]) -> &'static str {
    let mut registered_extra = false;
    for tag in tags {
        if tag == "wght" || tag == "ital" {
            continue;
        }
        if !REGISTERED_AXES.contains(&tag.as_str()) {
            return "full";
        }
        registered_extra = true;
    }
    if registered_extra { "standard" } else { "wght" }
}

fn get_fallbacks(category: &str) -> Vec<String> {
    if ["sans-serif", "serif", "monospace"].contains(&category) {
        return vec![category.to_owned()];
    }
    Vec::new()
}

/// `getVariableFiles`: the file name and the `unicodeRange` key a subset's file comes from.
fn variable_files(detail: &Value, subset: &str) -> Vec<(String, String)> {
    let unicode_range = detail.get("unicodeRange").and_then(Value::as_object);
    let shards: Vec<String> = unicode_range
        .map(|ranges| ranges.keys().filter(|key| is_shard(key)).cloned().collect())
        .unwrap_or_default();
    if unicode_range.is_some_and(|ranges| ranges.contains_key(subset)) || shards.is_empty() {
        return vec![(subset.to_owned(), subset.to_owned())];
    }
    shards
        .into_iter()
        .map(|range| (range[1..range.len() - 1].to_owned(), range))
        .collect()
}

fn is_shard(key: &str) -> bool {
    let bytes = key.as_bytes();
    bytes.len() >= 3
        && bytes[0] == b'['
        && bytes[bytes.len() - 1] == b']'
        && bytes[1..bytes.len() - 1].iter().all(u8::is_ascii_digit)
}

impl WebFontProvider for FontsourceProvider {
    fn list_fonts(&mut self, _fetch: &mut dyn WebFontFetch) -> Vec<String> {
        self.fonts.iter().map(|font| font.family.clone()).collect()
    }

    fn font_properties(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
    ) -> Option<FontProperties> {
        let font = self.font(family)?;
        let mut weights = font.weights.clone();
        let styles = filter_known_styles(&font.styles);
        let subsets = font.subsets.clone();
        let variable = font.variable;
        let mut axes = Vec::new();
        if variable
            && let Some(variable) = self.variable_axes(fetch, family)
            && let Some(entries) = variable.get("axes").and_then(Value::as_object)
        {
            if let Some(wght) = entries.get("wght")
                && let (Some(min), Some(max)) = (axis_number(wght, "min"), axis_number(wght, "max"))
            {
                weights.push(format!("{} {}", js_number(min), js_number(max)));
            }
            for (tag, axis) in entries {
                axes.push(Axis {
                    tag: tag.clone(),
                    min: axis_number(axis, "min").unwrap_or(0.0),
                    max: axis_number(axis, "max").unwrap_or(0.0),
                    default: axis_number(axis, "default").unwrap_or(0.0),
                });
            }
        }
        Some(FontProperties {
            axes,
            formats: ["woff2", "woff", "ttf"]
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            styles,
            subsets,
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
        let id = font.id.clone();
        let variable = font.variable;
        let font_weights = font.weights.clone();
        let font_styles = font.styles.clone();
        let font_subsets = font.subsets.clone();
        let def_subset = font.def_subset.clone();
        let category = font.category.clone();
        let weights = prepare_weights(&options.weights, variable, &font_weights);
        let styles: Vec<String> = options
            .styles
            .iter()
            .filter(|style| font_styles.iter().any(|held| held == *style))
            .cloned()
            .collect();
        let subsets: Vec<String> = match &options.subsets {
            subsets if subsets.is_empty() => vec![def_subset],
            subsets => subsets
                .iter()
                .filter(|subset| font_subsets.iter().any(|held| held == *subset))
                .cloned()
                .collect(),
        };
        if weights.is_empty() || styles.is_empty() {
            return Some(ResolveResult::default());
        }
        let response = fetch
            .fetch(&format!("{BASE_URL}/fonts/{id}"), &FetchInit::none())
            .ok()?;
        let detail = response.json().ok()?;
        let mut faces: Vec<FontFace> = Vec::new();
        for subset in &subsets {
            for style in &styles {
                for prepared in &weights {
                    if prepared.variable {
                        let variable_axes = self.variable_axes(fetch, family)?;
                        let wght = variable_axes
                            .get("axes")
                            .and_then(Value::as_object)
                            .and_then(|axes| axes.get("wght"));
                        let Some(wght) = wght else {
                            continue;
                        };
                        let (Some(min), Some(max)) =
                            (axis_number(wght, "min"), axis_number(wght, "max"))
                        else {
                            continue;
                        };
                        let tags: Vec<String> = variable_axes
                            .get("axes")
                            .and_then(Value::as_object)
                            .map(|axes| axes.keys().cloned().collect())
                            .unwrap_or_default();
                        let slug = axis_slug(&tags);
                        for (file, range_key) in variable_files(&detail, subset) {
                            faces.push(FontFace {
                                src: vec![FontSource::Remote(RemoteSource {
                                    url: format!(
                                        "{CDN}/{id}:vf@latest/{file}-{slug}-{style}.woff2"
                                    ),
                                    format: Some("woff2".to_owned()),
                                })],
                                weight: Some(FaceWeight::Range(format!(
                                    "{} {}",
                                    js_number(min),
                                    js_number(max)
                                ))),
                                style: Some(style.clone()),
                                stretch: None,
                                display: None,
                                unicode_range: shard_range(&detail, &range_key),
                                meta: Some(FaceMeta {
                                    priority: None,
                                    subset: Some(subset.clone()),
                                }),
                            });
                        }
                        continue;
                    }
                    let Some(variant) = detail
                        .get("variants")
                        .and_then(|variants| variants.get(&prepared.weight))
                        .and_then(|weights| weights.get(style))
                        .and_then(|styles| styles.get(subset))
                    else {
                        continue;
                    };
                    let Some(urls) = variant.get("url").and_then(Value::as_object) else {
                        continue;
                    };
                    let src: Vec<FontSource> = urls
                        .iter()
                        .filter_map(|(format, url)| {
                            Some(FontSource::Remote(RemoteSource {
                                url: url.as_str()?.to_owned(),
                                format: Some(format.clone()),
                            }))
                        })
                        .collect();
                    let weight = prepared.weight.parse::<f64>().ok();
                    faces.push(FontFace {
                        src,
                        weight: weight.map(FaceWeight::Number),
                        style: Some(style.clone()),
                        stretch: None,
                        display: None,
                        unicode_range: shard_range(&detail, subset),
                        meta: Some(FaceMeta {
                            priority: None,
                            subset: Some(subset.clone()),
                        }),
                    });
                }
            }
        }
        let result = ResolveResult {
            fonts: clean_font_faces(faces, &options.formats),
            fallbacks: get_fallbacks(&category),
        };
        self.cache.insert(cache_key, result.clone());
        Some(result)
    }
}

fn shard_range(detail: &Value, subset: &str) -> Option<Vec<String>> {
    detail
        .get("unicodeRange")
        .and_then(|ranges| ranges.get(subset))
        .and_then(Value::as_str)
        .map(|range| {
            range
                .split(',')
                .map(|part| part.trim().to_owned())
                .collect()
        })
}
