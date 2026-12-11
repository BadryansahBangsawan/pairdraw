//! The analyze tools (`tools/analyze/colors.ts`, `tools/analyze/typography.ts`):
//! `analyze_colors` and `analyze_typography`, walked over the current page as the TS tools do.

use js_value::JsValue;
use scene_graph::types::JsString;
use serde_json::json;

use super::args;
use super::host::Host;
use super::lint::head;
use crate::R;
use crate::e8::value::{V, node_object, obj, s, units};

/// `page.findAll(cb)` with a callback that keeps nothing: every descendant proxy, in visit order.
fn page_nodes(host: &mut Host<'_>) -> R<Vec<V>> {
    host.fresh()?;
    let page = host.current_page()?;
    match host.call(&page, "findAll", &[])? {
        V::Arr(items) => Ok(items),
        _ => Ok(Vec::new()),
    }
}

fn number(value: &V) -> f64 {
    match value {
        V::Num(n) => *n,
        _ => f64::NAN,
    }
}

fn text_of(value: &V) -> String {
    match value {
        V::Str(units_of) => String::from_utf16_lossy(units_of),
        _ => String::new(),
    }
}

fn items(value: &V) -> Vec<V> {
    match value {
        V::Arr(items) => items.clone(),
        _ => Vec::new(),
    }
}

/// `colorToHex(color)`'s input: the paint's `{r, g, b, a}` as culori's colour.
fn color_value(color: &V) -> serde_json::Value {
    json!({
        "r": number(&color.get("r")),
        "g": number(&color.get("g")),
        "b": number(&color.get("b")),
        "a": number(&color.get("a")),
    })
}

/// `figma.graph.variables.get(varId)?.name`, read from the raw layer's bindings at `path`.
fn variable_name(host: &Host<'_>, raw: &V, path: &str) -> Option<String> {
    let V::Str(id) = raw.get("boundVariables").get(path) else {
        return None;
    };
    host.g
        .vars()
        .variables()
        .get(&JsString(id))
        .map(|variable| String::from_utf16_lossy(&variable.name.0))
}

#[derive(Clone)]
struct Entry {
    hex: String,
    color: serde_json::Value,
    count: f64,
    variable_name: Option<String>,
}

/// `trackColor(colorMap, color, variableName)`.
fn track(entries: &mut Vec<Entry>, color: &V, variable_name: Option<String>) {
    let color = color_value(color);
    let hex = match sg_color::color_to_hex(color.clone()) {
        Ok(hex) => hex,
        Err(_) => return,
    };
    match entries.iter_mut().find(|entry| entry.hex == hex) {
        Some(entry) => {
            entry.count += 1.0;
            if entry.variable_name.is_none() && variable_name.is_some() {
                entry.variable_name = variable_name;
            }
        }
        None => entries.push(Entry {
            hex,
            color,
            count: 1.0,
            variable_name,
        }),
    }
}

fn by_count_desc(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        b.count
            .partial_cmp(&a.count)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

pub fn analyze_colors(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let limit = args::num(input, "limit").unwrap_or(30.0);
    let threshold = args::num(input, "threshold").unwrap_or(15.0);
    let nodes = page_nodes(host)?;
    let mut total_nodes = 0.0;
    let mut entries: Vec<Entry> = Vec::new();
    for item in nodes {
        total_nodes += 1.0;
        let V::Node(id) = item else { continue };
        let Some(layer) = host.g.node(&id) else {
            continue;
        };
        let raw = node_object(layer);
        for (index, fill) in items(&raw.get("fills")).iter().enumerate() {
            if fill.get("type").same(&s("SOLID")) && fill.get("visible").truthy() {
                let name = variable_name(host, &raw, &format!("fills/{index}/color"));
                track(&mut entries, &fill.get("color"), name);
            }
        }
        for (index, stroke) in items(&raw.get("strokes")).iter().enumerate() {
            if stroke.get("visible").truthy() {
                let name = variable_name(host, &raw, &format!("strokes/{index}/color"));
                track(&mut entries, &stroke.get("color"), name);
            }
        }
    }
    let unique = entries.len() as f64;
    by_count_desc(&mut entries);
    let colors: Vec<V> = head(&entries, limit)
        .iter()
        .map(|entry| {
            obj(vec![
                ("hex", V::Str(units(&entry.hex))),
                ("count", V::Num(entry.count)),
                (
                    "variableName",
                    entry
                        .variable_name
                        .as_ref()
                        .map_or(V::Null, |name| V::Str(units(name))),
                ),
            ])
        })
        .collect();
    let mut fields = vec![
        ("totalNodes", V::Num(total_nodes)),
        ("uniqueColors", V::Num(unique)),
        ("colors", V::Arr(colors)),
    ];
    if args::boolean(input, "show_similar").unwrap_or(false) {
        let hardcoded: Vec<&Entry> = entries
            .iter()
            .filter(|entry| entry.variable_name.is_none())
            .collect();
        let mut used = vec![false; hardcoded.len()];
        let mut clusters: Vec<(Vec<String>, f64, String)> = Vec::new();
        for (index, color) in hardcoded.iter().enumerate() {
            if used[index] {
                continue;
            }
            used[index] = true;
            let mut cluster = vec![index];
            for (other, candidate) in hardcoded.iter().enumerate() {
                if used[other] {
                    continue;
                }
                let distance =
                    sg_color::color_distance(color.color.clone(), candidate.color.clone())
                        .unwrap_or(f64::NAN);
                if distance <= threshold {
                    used[other] = true;
                    cluster.push(other);
                }
            }
            if cluster.len() > 1 {
                let hexes: Vec<String> =
                    cluster.iter().map(|i| hardcoded[*i].hex.clone()).collect();
                let total = cluster.iter().map(|i| hardcoded[*i].count).sum();
                clusters.push((hexes, total, color.hex.clone()));
            }
        }
        clusters.sort_by(|a, b| {
            b.0.len()
                .partial_cmp(&a.0.len())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        fields.push((
            "similarClusters",
            V::Arr(
                clusters
                    .into_iter()
                    .map(|(hexes, total, suggested)| {
                        obj(vec![
                            (
                                "colors",
                                V::Arr(hexes.iter().map(|hex| V::Str(units(hex))).collect()),
                            ),
                            ("totalCount", V::Num(total)),
                            ("suggestedHex", V::Str(units(&suggested))),
                        ])
                    })
                    .collect(),
            ),
        ));
    }
    Ok(obj(fields))
}

/// `formatTextLength(length)` (`scene-graph/src/text/lengths.ts`).
fn format_text_length(length: &V) -> String {
    let value = match &length.get("value") {
        V::Num(n) => js_json::number_to_string(*n),
        _ => "NaN".to_owned(),
    };
    match text_of(&length.get("unit")).as_str() {
        "PIXELS" => format!("{value}px"),
        _ => format!("{value}%"),
    }
}

#[derive(Clone)]
struct Style {
    family: String,
    size: f64,
    weight: f64,
    line_height: String,
    count: f64,
}

pub fn analyze_typography(host: &mut Host<'_>, input: &JsValue) -> R<V> {
    let limit = args::num(input, "limit").unwrap_or(30.0);
    let group_by = args::text(input, "group_by").map(|units| String::from_utf16_lossy(&units));
    let nodes = page_nodes(host)?;
    let mut total_text_nodes = 0.0;
    let mut styles: Vec<Style> = Vec::new();
    for item in nodes {
        let V::Node(id) = item else { continue };
        if !host.get(&id, "type")?.same(&s("TEXT")) {
            continue;
        }
        total_text_nodes += 1.0;
        let Some(layer) = host.g.node(&id) else {
            continue;
        };
        let raw = node_object(layer);
        let line_height = if matches!(raw.get("lineHeight"), V::Null | V::Undef) {
            "auto".to_owned()
        } else {
            format_text_length(&raw.get("lineHeight"))
        };
        let family = text_of(&raw.get("fontFamily"));
        let size = number(&raw.get("fontSize"));
        let weight = number(&raw.get("fontWeight"));
        let key = format!(
            "{family}|{}|{}|{line_height}",
            js_json::number_to_string(size),
            js_json::number_to_string(weight)
        );
        let found = styles.iter_mut().find(|style| {
            format!(
                "{}|{}|{}|{}",
                style.family,
                js_json::number_to_string(style.size),
                js_json::number_to_string(style.weight),
                style.line_height
            ) == key
        });
        match found {
            Some(style) => style.count += 1.0,
            None => styles.push(Style {
                family,
                size,
                weight,
                line_height,
                count: 1.0,
            }),
        }
    }
    styles.sort_by(|a, b| {
        b.count
            .partial_cmp(&a.count)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let Some(group_by) = group_by else {
        return Ok(obj(vec![
            ("totalTextNodes", V::Num(total_text_nodes)),
            ("uniqueStyles", V::Num(styles.len() as f64)),
            (
                "styles",
                V::Arr(
                    head(&styles, limit)
                        .iter()
                        .map(|style| {
                            obj(vec![
                                ("family", V::Str(units(&style.family))),
                                ("size", V::Num(style.size)),
                                ("weight", V::Num(style.weight)),
                                ("lineHeight", V::Str(units(&style.line_height))),
                                ("count", V::Num(style.count)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]));
    };
    // `Map` keys keep first-seen order: family and weight sort by count, size by size.
    match group_by.as_str() {
        "family" => {
            let mut by: Vec<(String, f64)> = Vec::new();
            for style in &styles {
                match by.iter_mut().find(|(family, _)| *family == style.family) {
                    Some((_, count)) => *count += style.count,
                    None => by.push((style.family.clone(), style.count)),
                }
            }
            by.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            Ok(obj(vec![
                ("totalTextNodes", V::Num(total_text_nodes)),
                (
                    "groups",
                    V::Arr(
                        by.iter()
                            .map(|(family, count)| {
                                obj(vec![
                                    ("family", V::Str(units(family))),
                                    ("count", V::Num(*count)),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ]))
        }
        "size" => {
            let mut by: Vec<(f64, f64)> = Vec::new();
            for style in &styles {
                match by.iter_mut().find(|(size, _)| *size == style.size) {
                    Some((_, count)) => *count += style.count,
                    None => by.push((style.size, style.count)),
                }
            }
            by.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            Ok(obj(vec![
                ("totalTextNodes", V::Num(total_text_nodes)),
                (
                    "groups",
                    V::Arr(
                        by.iter()
                            .map(|(size, count)| {
                                obj(vec![("size", V::Num(*size)), ("count", V::Num(*count))])
                            })
                            .collect(),
                    ),
                ),
            ]))
        }
        _ => {
            let mut by: Vec<(f64, f64)> = Vec::new();
            for style in &styles {
                match by.iter_mut().find(|(weight, _)| *weight == style.weight) {
                    Some((_, count)) => *count += style.count,
                    None => by.push((style.weight, style.count)),
                }
            }
            by.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            Ok(obj(vec![
                ("totalTextNodes", V::Num(total_text_nodes)),
                (
                    "groups",
                    V::Arr(
                        by.iter()
                            .map(|(weight, count)| {
                                obj(vec![("weight", V::Num(*weight)), ("count", V::Num(*count))])
                            })
                            .collect(),
                    ),
                ),
            ]))
        }
    }
}
