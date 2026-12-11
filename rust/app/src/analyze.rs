//! `packages/core/src/rpc/analyze-commands.ts` on the Rust graph: `analyze colors`,
//! `typography`, `spacing` and `clusters` with `--json`. Their text output, and `overlaps`, are
//! declined.

use serde_json::{Value, json};

use crate::doc::{self, Doc, kind, name, num};
use crate::jsjson;
use crate::rpc::js_round;
use scene_graph::scene::Graph;
use scene_graph::scene::variables::VarValue;
use scene_graph::types::{Color, Effect, Field, SceneNode};

/// `orderBy(items, [key], ['desc'])`: stable, highest first.
fn order_desc<T>(items: &mut [T], key: impl Fn(&T) -> usize) {
    items.sort_by_key(|item| std::cmp::Reverse(key(item)));
}

fn color_json(c: &Color) -> Value {
    json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a })
}

fn hex(c: &Color) -> Result<String, String> {
    Ok(sg_color::color_to_hex(color_json(c))?.to_lowercase())
}

fn not_canvas(graph: &Graph) -> impl Iterator<Item = &SceneNode> {
    graph.nodes().filter(|n| kind(n) != "CANVAS")
}

fn list<T: Clone>(field: &Field<Vec<T>>) -> Vec<T> {
    field.value().cloned().unwrap_or_default()
}

struct ColorInfo {
    hex: String,
    color: Color,
    count: usize,
    variable_name: Option<String>,
}

fn effect_color(effect: &Effect) -> Option<(&Color, bool)> {
    match effect {
        Effect::ShadowEffect(e) => Some((&e.color, e.visible)),
        Effect::NoiseEffect(e) => Some((&e.color, e.visible)),
        Effect::TextureEffect(e) => Some((&e.color, e.visible)),
        Effect::ShaderEffect(_) => None,
    }
}

pub fn colors(doc: &Doc, similar: bool, threshold: f64) -> Result<Value, String> {
    let graph = doc.graph();
    let mut colors: Vec<ColorInfo> = Vec::new();
    let mut total = 0usize;
    let add = |colors: &mut Vec<ColorInfo>, c: &Color| -> Result<(), String> {
        let hex = hex(c)?;
        match colors.iter_mut().find(|e| e.hex == hex) {
            Some(existing) => existing.count += 1,
            None => colors.push(ColorInfo {
                hex,
                color: c.clone(),
                count: 1,
                variable_name: None,
            }),
        }
        Ok(())
    };
    for node in not_canvas(graph) {
        total += 1;
        for fill in list(&node.fills) {
            if fill.visible && fill.type_.as_str() == "SOLID" {
                add(&mut colors, &fill.color)?;
            }
        }
        for stroke in list(&node.strokes) {
            if stroke.visible {
                add(&mut colors, &stroke.color)?;
            }
        }
        for effect in list(&node.effects) {
            if let Some((color, true)) = effect_color(&effect) {
                add(&mut colors, color)?;
            }
        }
        if let Some(bound) = node.bound_variables.value() {
            for (field, var_id) in &bound.0 {
                let field = doc::text(field);
                if !field.contains("fill") && !field.contains("stroke") && !field.contains("color")
                {
                    continue;
                }
                let Some(variable) = graph.vars().variables().get(var_id) else {
                    continue;
                };
                if let Some(VarValue::Color(c)) = graph.resolve_variable(var_id, None, None) {
                    let hex = hex(&c)?;
                    if let Some(existing) = colors.iter_mut().find(|e| e.hex == hex) {
                        existing.variable_name = Some(doc::text(&variable.name));
                    }
                }
            }
        }
    }
    let info = |c: &ColorInfo| {
        json!({
            "hex": c.hex,
            "color": color_json(&c.color),
            "count": c.count,
            "variableName": c.variable_name,
        })
    };
    let mut clusters: Vec<(Vec<usize>, String, usize)> = Vec::new();
    if similar {
        let mut sorted: Vec<usize> = (0..colors.len())
            .filter(|i| colors[*i].variable_name.is_none())
            .collect();
        order_desc(&mut sorted, |i| colors[*i].count);
        let mut used: Vec<&str> = Vec::new();
        for &i in &sorted {
            if used.contains(&colors[i].hex.as_str()) {
                continue;
            }
            let mut members = vec![i];
            let mut count = colors[i].count;
            used.push(&colors[i].hex);
            for &j in &sorted {
                if used.contains(&colors[j].hex.as_str()) {
                    continue;
                }
                let distance = sg_color::color_distance(
                    color_json(&colors[i].color),
                    color_json(&colors[j].color),
                )?;
                if distance <= threshold {
                    members.push(j);
                    count += colors[j].count;
                    used.push(&colors[j].hex);
                }
            }
            if members.len() > 1 {
                clusters.push((members, colors[i].hex.clone(), count));
            }
        }
        order_desc(&mut clusters, |c| c.0.len());
    }
    let clusters: Vec<Value> = clusters
        .iter()
        .map(|(members, suggested, count)| {
            json!({
                "colors": members.iter().map(|i| info(&colors[*i])).collect::<Vec<_>>(),
                "suggestedHex": suggested,
                "totalCount": count,
            })
        })
        .collect();
    let mut order: Vec<usize> = (0..colors.len()).collect();
    order_desc(&mut order, |i| colors[*i].count);
    Ok(json!({
        "colors": order.iter().map(|i| info(&colors[*i])).collect::<Vec<_>>(),
        "totalNodes": total,
        "clusters": clusters,
    }))
}

pub fn typography(doc: &Doc) -> Value {
    let graph = doc.graph();
    let mut styles: Vec<(String, Value, usize)> = Vec::new();
    let mut total = 0usize;
    for node in graph.nodes().filter(|n| kind(n) == "TEXT") {
        total += 1;
        let line_height = match node.line_height.value() {
            Some(Some(length)) => {
                let unit = if length.unit.as_str() == "PIXELS" {
                    "px"
                } else {
                    "%"
                };
                format!("{}{unit}", jsjson::number(length.value))
            }
            _ => "auto".to_string(),
        };
        let family = node.font_family.value().map(doc::text).unwrap_or_default();
        let size = num(&node.font_size);
        let weight = num(&node.font_weight);
        let key = format!(
            "{family}|{}|{}|{line_height}",
            jsjson::number(size),
            jsjson::number(weight)
        );
        match styles.iter_mut().find(|s| s.0 == key) {
            Some(style) => style.2 += 1,
            None => styles.push((
                key,
                json!({ "family": family, "size": size, "weight": weight, "lineHeight": line_height }),
                1,
            )),
        }
    }
    order_desc(&mut styles, |s| s.2);
    let styles: Vec<Value> = styles
        .into_iter()
        .map(|(_, mut style, count)| {
            style["count"] = json!(count);
            style
        })
        .collect();
    json!({ "styles": styles, "totalTextNodes": total })
}

fn bump(map: &mut Vec<(f64, usize)>, value: f64) {
    match map.iter_mut().find(|(v, _)| *v == value) {
        Some(entry) => entry.1 += 1,
        None => map.push((value, 1)),
    }
}

pub fn spacing(doc: &Doc) -> Value {
    let graph = doc.graph();
    let mut gaps: Vec<(f64, usize)> = Vec::new();
    let mut paddings: Vec<(f64, usize)> = Vec::new();
    let mut total = 0usize;
    for node in not_canvas(graph) {
        if node.layout_mode.value().map(|m| m.as_str()) == Some("NONE") {
            continue;
        }
        total += 1;
        for gap in [num(&node.item_spacing), num(&node.counter_axis_spacing)] {
            if gap > 0.0 {
                bump(&mut gaps, gap);
            }
        }
        for pad in [
            num(&node.padding_top),
            num(&node.padding_right),
            num(&node.padding_bottom),
            num(&node.padding_left),
        ] {
            if pad > 0.0 {
                bump(&mut paddings, pad);
            }
        }
    }
    let values = |mut map: Vec<(f64, usize)>| {
        order_desc(&mut map, |e| e.1);
        map.into_iter()
            .map(|(value, count)| json!({ "value": value, "count": count }))
            .collect::<Vec<_>>()
    };
    json!({ "gaps": values(gaps), "paddings": values(paddings), "totalNodes": total })
}

fn signature(graph: &Graph, node: &SceneNode) -> String {
    let mut child_types: Vec<(String, usize)> = Vec::new();
    for child in doc::children(node) {
        let Some(child) = graph.node(child) else {
            continue;
        };
        let k = kind(child);
        match child_types.iter_mut().find(|(t, _)| *t == k) {
            Some(entry) => entry.1 += 1,
            None => child_types.push((k, 1)),
        }
    }
    child_types.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let child_part: Vec<String> = child_types
        .iter()
        .map(|(t, c)| format!("{t}:{c}"))
        .collect();
    let w = js_round(num(&node.width) / 10.0) * 10.0;
    let h = js_round(num(&node.height) / 10.0) * 10.0;
    format!(
        "{}:{}x{}|{}",
        kind(node),
        jsjson::number(w),
        jsjson::number(h),
        child_part.join(",")
    )
}

pub struct ClusterArgs {
    pub limit: f64,
    pub min_size: f64,
    pub min_count: f64,
}

pub fn clusters(doc: &Doc, args: &ClusterArgs) -> Result<Value, String> {
    if let Some(gap) = &doc.layout_gap {
        return Err(gap.clone());
    }
    if !args.limit.is_finite() || args.limit < 0.0 {
        return Err("analyze clusters with an unusual --limit".into());
    }
    let graph = doc.graph();
    let mut groups: Vec<(String, Vec<Value>)> = Vec::new();
    let mut total = 0usize;
    for node in not_canvas(graph) {
        total += 1;
        let (width, height) = (num(&node.width), num(&node.height));
        if width < args.min_size || height < args.min_size {
            continue;
        }
        let kids = doc::children(node);
        if kids.is_empty() {
            continue;
        }
        let sig = signature(graph, node);
        let entry = json!({
            "id": doc::id(node),
            "name": name(node),
            "type": kind(node),
            "width": js_round(width),
            "height": js_round(height),
            "childCount": kids.len(),
        });
        match groups.iter_mut().find(|(s, _)| *s == sig) {
            Some(group) => group.1.push(entry),
            None => groups.push((sig, vec![entry])),
        }
    }
    let mut clusters: Vec<(String, Vec<Value>)> = groups
        .into_iter()
        .filter(|(_, nodes)| nodes.len() as f64 >= args.min_count)
        .collect();
    order_desc(&mut clusters, |c| c.1.len());
    clusters.truncate(args.limit as usize);
    let clusters: Vec<Value> = clusters
        .into_iter()
        .map(|(signature, nodes)| json!({ "signature": signature, "nodes": nodes }))
        .collect();
    Ok(json!({ "clusters": clusters, "totalNodes": total }))
}
