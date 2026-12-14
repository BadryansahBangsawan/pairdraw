//! Google Fonts as `unifont`'s `google` provider resolves it: its family metadata, the `css2`
//! request a weight and a style build, and the glyph subset a text adds.

use std::collections::HashMap;

use serde_json::Value;

use crate::css::extract_font_face_data;
use crate::encode_uri_component;
use crate::fetch::{FetchInit, WebFontFetch};
use crate::js_number;
use crate::provider::{
    Axis, AxisValue, FontFace, FontProperties, ResolveOptions, ResolveResult, WebFontProvider,
};
use crate::providers::{clean_font_faces, css_faces_for_subsets, prepare_weights, resolve_sources};

const GOOGLE_META_URL: &str = "https://fonts.google.com/metadata/fonts";
const CSS_BASE: &str = "https://fonts.googleapis.com/css2?family=";

/// The `user-agent` whose format Google's `css2` answers with.
pub(crate) fn user_agent(format: &str) -> Option<&'static str> {
    Some(match format {
        "eot" => "Mozilla/4.0 (compatible; MSIE 8.0; Windows NT 6.1; Trident/4.0)",
        "ttf" => {
            "Mozilla/5.0 (Macintosh; U; Intel Mac OS X 10_6_8; de-at) AppleWebKit/533.21.1 \
             (KHTML, like Gecko) Version/5.0.5 Safari/533.21.1"
        }
        "woff" => "Mozilla/5.0 (Windows NT 6.1; WOW64; rv:27.0) Gecko/20100101 Firefox/27.0",
        "woff2" => {
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36"
        }
        _ => return None,
    })
}

/// One family the metadata lists.
struct GoogleFamily {
    family: String,
    subsets: Vec<String>,
    axes: Vec<Axis>,
    /// The faces' weight keys, as Google names them (`"400"`, `"400i"`).
    fonts: Vec<String>,
}

pub struct GoogleProvider {
    families: Vec<GoogleFamily>,
    by_name: HashMap<String, usize>,
    cache: HashMap<String, ResolveResult>,
}

impl GoogleProvider {
    pub fn new(fetch: &mut dyn WebFontFetch) -> Result<Self, String> {
        let response = fetch
            .fetch(GOOGLE_META_URL, &FetchInit::none())
            .map_err(|error| error.to_string())?;
        let json = response.json().map_err(|error| error.to_string())?;
        let families = parse_families(&json);
        let by_name = families
            .iter()
            .enumerate()
            .map(|(index, family)| (family.family.clone(), index))
            .collect();
        Ok(Self {
            families,
            by_name,
            cache: HashMap::new(),
        })
    }

    fn family(&self, name: &str) -> Option<&GoogleFamily> {
        self.by_name.get(name).map(|index| &self.families[*index])
    }
}

fn parse_families(json: &Value) -> Vec<GoogleFamily> {
    let Some(list) = json.get("familyMetadataList").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| {
            let family = entry.get("family")?.as_str()?.to_owned();
            let subsets = entry
                .get("subsets")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let axes = entry
                .get("axes")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(parse_axis).collect())
                .unwrap_or_default();
            let fonts = entry
                .get("fonts")
                .and_then(Value::as_object)
                .map(|fonts| fonts.keys().cloned().collect())
                .unwrap_or_default();
            Some(GoogleFamily {
                family,
                subsets,
                axes,
                fonts,
            })
        })
        .collect()
}

fn parse_axis(axis: &Value) -> Option<Axis> {
    Some(Axis {
        tag: axis.get("tag")?.as_str()?.to_owned(),
        min: axis.get("min")?.as_f64()?,
        max: axis.get("max")?.as_f64()?,
        default: axis
            .get("defaultValue")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
    })
}

/// `getAvailableStyles`.
fn available_styles(font: &GoogleFamily) -> Vec<String> {
    let mut styles = Vec::new();
    for weight in &font.fonts {
        if weight.ends_with('i') {
            if !styles.iter().any(|style| style == "italic") {
                styles.push("italic".to_owned());
            }
            if !styles.iter().any(|style| style == "oblique") {
                styles.push("oblique".to_owned());
            }
        } else if !styles.iter().any(|style| style == "normal") {
            styles.push("normal".to_owned());
        }
    }
    if font
        .axes
        .iter()
        .any(|axis| axis.tag == "ital" || axis.tag == "slnt")
    {
        for style in ["italic", "oblique"] {
            if !styles.iter().any(|held| held == style) {
                styles.push(style.to_owned());
            }
        }
    }
    styles
}

fn style_map(style: &str) -> &'static str {
    match style {
        "italic" | "oblique" => "1",
        _ => "0",
    }
}

/// `clampAxisValue`: the value clamped to the axis, `"min..max"` when it is a range.
fn clamp_axis_value(value: &AxisValue, axis: &Axis) -> Option<String> {
    match value {
        AxisValue::Single(text) => {
            let value = text.parse::<f64>().ok()?;
            Some(js_number(value.max(axis.min).min(axis.max)))
        }
        AxisValue::Range(min, max) => {
            let min = min.parse::<f64>().ok()?;
            let max = max.parse::<f64>().ok()?;
            if !min.is_finite() || !max.is_finite() || min > max {
                return None;
            }
            if max < axis.min || min > axis.max {
                return None;
            }
            let low = min.max(axis.min).min(axis.max);
            let high = max.max(axis.min).min(axis.max);
            if low == high {
                Some(js_number(low))
            } else {
                Some(format!("{}..{}", js_number(low), js_number(high)))
            }
        }
    }
}

/// `getInstancedAxes`: the requested values of the axes `css2` takes beside `wght` and `ital`.
fn instanced_axes(font: &GoogleFamily, options: &ResolveOptions) -> Vec<(String, Vec<String>)> {
    let mut instanced = Vec::new();
    for (tag, values) in &options.variable_axis {
        if tag == "wght" || tag == "ital" {
            continue;
        }
        let Some(axis) = font.axes.iter().find(|axis| &axis.tag == tag) else {
            continue;
        };
        let mut resolved: Vec<String> = Vec::new();
        for value in values {
            if let Some(text) = clamp_axis_value(value, axis)
                && !resolved.contains(&text)
            {
                resolved.push(text);
            }
        }
        if !resolved.is_empty() {
            instanced.push((tag.clone(), resolved));
        }
    }
    instanced
}

/// `googleFlavoredSorting`: a lowercase-tag axis first, then locale order.
fn google_flavored_sorting(left: &String, right: &String) -> std::cmp::Ordering {
    let left_lowercase = left
        .chars()
        .next()
        .is_some_and(|value| value.is_lowercase());
    let right_lowercase = right
        .chars()
        .next()
        .is_some_and(|value| value.is_lowercase());
    if left_lowercase != right_lowercase {
        return right_lowercase.cmp(&left_lowercase);
    }
    left.cmp(right)
}

fn build_request(
    family: &str,
    candidate_axes: &[String],
    weight_values: &[String],
    styles: &[String],
    instanced: &[(String, Vec<String>)],
) -> String {
    let mut resolved_axes: Vec<String> = Vec::new();
    let mut resolved_variants: Vec<String> = vec![String::new()];
    for axis in candidate_axes {
        let axis_value: &[String] = if axis == "wght" {
            weight_values
        } else if axis == "ital" {
            styles
        } else {
            instanced
                .iter()
                .find(|(tag, _)| tag == axis)
                .map_or(&[], |(_, values)| values)
        };
        if resolved_axes.is_empty() {
            resolved_variants = axis_value.to_vec();
        } else {
            let mut combined = Vec::new();
            for prefix in &resolved_variants {
                for item in axis_value {
                    combined.push(format!("{prefix},{item}"));
                }
            }
            combined.sort();
            resolved_variants = combined;
        }
        resolved_axes.push(axis.clone());
    }
    format!(
        "{family}:{}@{}",
        resolved_axes.join(","),
        resolved_variants.join(";")
    )
}

/// A face the glyph subset logic works on.
struct FetchedFace {
    face: FontFace,
    subset: Option<String>,
}

/// `fetchFaces`: the stylesheet's faces the requested subsets keep.
fn fetch_faces(
    fetch: &mut dyn WebFontFetch,
    url: &str,
    user_agent: &str,
    subsets: &[String],
) -> Option<Vec<FetchedFace>> {
    let response = fetch.fetch(url, &FetchInit::user_agent(user_agent)).ok()?;
    let css = response.text();
    let mut faces = Vec::new();
    for group in css_faces_for_subsets(&css, subsets) {
        for face in resolve_sources(extract_font_face_data(&group.css), url) {
            faces.push(FetchedFace {
                face,
                subset: group.subset.clone(),
            });
        }
    }
    Some(faces)
}

/// `resolveGlyphFaces`: the curated faces a glyph set covers in full, and a `text=` request for
/// the rest.
fn resolve_glyph_faces(
    fetch: &mut dyn WebFontFetch,
    glyphs: &str,
    base_url: &str,
    user_agent: &str,
    subsets: &[String],
) -> Option<Vec<FetchedFace>> {
    let mut codepoints: Vec<u32> = Vec::new();
    for character in glyphs.chars() {
        let codepoint = character as u32;
        if !codepoints.contains(&codepoint) {
            codepoints.push(codepoint);
        }
    }
    let mut covered: Vec<FetchedFace> = Vec::new();
    let mut covered_ranges: Vec<(u32, u32)> = Vec::new();
    for entry in fetch_faces(fetch, base_url, user_agent, subsets)? {
        let Some(ranges) = entry.face.unicode_range.as_ref().map(|values| {
            values
                .iter()
                .filter_map(|value| parse_unicode_range(value))
                .collect::<Vec<_>>()
        }) else {
            continue;
        };
        if ranges.len() != entry.face.unicode_range.as_ref().map_or(0, Vec::len) {
            continue;
        }
        if !ranges
            .iter()
            .all(|range| is_range_covered(*range, &codepoints))
        {
            continue;
        }
        covered.push(entry);
        covered_ranges.extend(ranges);
    }
    let remainder: Vec<u32> = codepoints
        .iter()
        .copied()
        .filter(|codepoint| {
            !covered_ranges
                .iter()
                .any(|(start, end)| codepoint >= start && codepoint <= end)
        })
        .collect();
    if remainder.is_empty() {
        return Some(covered);
    }
    let text: String = remainder
        .iter()
        .filter_map(|codepoint| char::from_u32(*codepoint))
        .collect();
    let text_url = format!("{base_url}&text={}", encode_uri_component(&text));
    let mut faces = covered;
    faces.extend(fetch_faces(fetch, &text_url, user_agent, subsets)?);
    Some(faces)
}

/// `parseUnicodeRange`: `U+3000-303F` and `U+4E??`.
fn parse_unicode_range(value: &str) -> Option<(u32, u32)> {
    let value = value.trim().to_lowercase();
    let rest = value.strip_prefix("u+")?;
    let (start, end) = match rest.split_once('-') {
        Some((start, end)) => (start, Some(end)),
        None => (rest, None),
    };
    let low = u32::from_str_radix(&start.replace('?', "0"), 16).ok()?;
    let high = match end {
        Some(end) => u32::from_str_radix(end, 16).ok()?,
        None => u32::from_str_radix(&start.replace('?', "f"), 16).ok()?,
    };
    Some((low, high))
}

fn is_range_covered((start, end): (u32, u32), codepoints: &[u32]) -> bool {
    for codepoint in start..=end {
        if !codepoints.contains(&codepoint) && !is_glyphless(codepoint) {
            return false;
        }
    }
    true
}

/// C0 controls, DEL and C1 controls, and noncharacters, none of which a font draws.
fn is_glyphless(codepoint: u32) -> bool {
    codepoint <= 31
        || (127..=159).contains(&codepoint)
        || (64976..=65007).contains(&codepoint)
        || (codepoint & 65534) == 65534
}

impl WebFontProvider for GoogleProvider {
    fn list_fonts(&mut self, _fetch: &mut dyn WebFontFetch) -> Vec<String> {
        self.families
            .iter()
            .map(|family| family.family.clone())
            .collect()
    }

    fn font_properties(
        &mut self,
        _fetch: &mut dyn WebFontFetch,
        family: &str,
    ) -> Option<FontProperties> {
        let font = self.family(family)?;
        let mut styles = vec!["normal".to_owned()];
        let mut weights: Vec<String> = Vec::new();
        for raw in &font.fonts {
            let italic = raw.ends_with('i');
            let weight = if italic {
                raw.trim_end_matches('i').to_owned()
            } else {
                raw.clone()
            };
            if italic && !styles.iter().any(|style| style == "italic") {
                styles.push("italic".to_owned());
            }
            if !weights.contains(&weight) {
                weights.push(weight);
            }
        }
        if let Some(axis) = font.axes.iter().find(|axis| axis.tag == "wght") {
            weights.push(format!("{} {}", js_number(axis.min), js_number(axis.max)));
        }
        Some(FontProperties {
            axes: font.axes.clone(),
            formats: ["woff2", "woff", "ttf", "eot"]
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            styles,
            subsets: font.subsets.clone(),
            weights,
        })
    }

    fn resolve_font(
        &mut self,
        fetch: &mut dyn WebFontFetch,
        family: &str,
        options: &ResolveOptions,
    ) -> Option<ResolveResult> {
        let font = self.family(family)?;
        let cache_key = format!("{family}|{}", options.cache_key());
        if let Some(cached) = self.cache.get(&cache_key) {
            return Some(cached.clone());
        }
        let available = available_styles(font);
        let mut styles: Vec<String> = options
            .styles
            .iter()
            .filter(|style| available.iter().any(|held| held == style.as_str()))
            .map(|style| style_map(style).to_owned())
            .collect();
        styles.sort();
        styles.dedup();
        let has_requested_subset = options.subsets.is_empty()
            || font.subsets.is_empty()
            || options
                .subsets
                .iter()
                .any(|subset| font.subsets.contains(subset));
        let glyphs = options.glyphs.clone().unwrap_or_default();
        let weight_axis = font.axes.iter().find(|axis| axis.tag == "wght");
        let mut all_weights: Vec<(String, bool)> = Vec::new();
        for prepared in prepare_weights(&options.weights, weight_axis.is_some(), &font.fonts) {
            if !prepared.variable {
                push_weight(&mut all_weights, prepared.weight, false);
                continue;
            }
            let mut bounds = prepared.weight.split(' ');
            let min = bounds.next().unwrap_or_default();
            let max = bounds.next().unwrap_or_default();
            let Some(axis) = weight_axis else {
                continue;
            };
            let Some(clamped) =
                clamp_axis_value(&AxisValue::Range(min.to_owned(), max.to_owned()), axis)
            else {
                continue;
            };
            let variable = clamped.contains("..");
            push_weight(&mut all_weights, clamped, variable);
        }
        let ranges: Vec<(f64, f64)> = all_weights
            .iter()
            .filter(|(_, variable)| *variable)
            .filter_map(|(weight, _)| {
                let (min, max) = weight.split_once("..")?;
                Some((min.parse().ok()?, max.parse().ok()?))
            })
            .collect();
        let kept: Vec<(String, bool)> = all_weights
            .iter()
            .filter(|(weight, variable)| {
                if *variable {
                    return true;
                }
                let value = weight.parse::<f64>().unwrap_or(f64::NAN);
                !ranges
                    .iter()
                    .any(|(min, max)| value >= *min && value <= *max)
            })
            .cloned()
            .collect();
        if kept.is_empty() || styles.is_empty() || !has_requested_subset {
            return Some(ResolveResult::default());
        }
        let instanced = instanced_axes(font, options);
        let mut candidate_axes: Vec<String> = vec!["wght".to_owned(), "ital".to_owned()];
        candidate_axes.extend(instanced.iter().map(|(tag, _)| tag.clone()));
        candidate_axes.sort_by(google_flavored_sorting);
        let variable_weights: Vec<String> = kept
            .iter()
            .filter(|(_, variable)| *variable)
            .map(|(weight, _)| weight.clone())
            .collect();
        let static_weights: Vec<String> = kept
            .iter()
            .filter(|(_, variable)| !*variable)
            .map(|(weight, _)| weight.clone())
            .collect();
        let requests: Vec<String> = [variable_weights, static_weights]
            .into_iter()
            .filter(|group| !group.is_empty())
            .map(|group| build_request(family, &candidate_axes, &group, &styles, &instanced))
            .collect();
        let mut faces: Vec<FontFace> = Vec::new();
        let mut priority = 0_i64;
        for format in &options.formats {
            let Some(agent) = user_agent(format) else {
                continue;
            };
            for request in &requests {
                let base_url = format!("{CSS_BASE}{request}");
                let fetched = if glyphs.is_empty() {
                    fetch_faces(fetch, &base_url, agent, &options.subsets)?
                } else {
                    resolve_glyph_faces(fetch, &glyphs, &base_url, agent, &options.subsets)?
                };
                for entry in fetched {
                    let mut face = entry.face;
                    if !instanced.iter().any(|(tag, _)| tag == "wdth")
                        && face
                            .stretch
                            .as_ref()
                            .is_some_and(|stretch| !stretch.contains(' '))
                    {
                        face.stretch = None;
                    }
                    let mut meta = face.meta.clone().unwrap_or_default();
                    meta.priority = Some(priority);
                    if entry.subset.is_some() {
                        meta.subset = entry.subset;
                    }
                    face.meta = Some(meta);
                    faces.push(face);
                }
            }
            priority += 1;
        }
        let result = ResolveResult {
            fonts: clean_font_faces(faces, &options.formats),
            fallbacks: Vec::new(),
        };
        self.cache.insert(cache_key, result.clone());
        Some(result)
    }
}

fn push_weight(weights: &mut Vec<(String, bool)>, weight: String, variable: bool) {
    if weights.iter().any(|(held, _)| *held == weight) {
        return;
    }
    weights.push((weight, variable));
}
