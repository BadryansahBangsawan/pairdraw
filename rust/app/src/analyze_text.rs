//! What the `analyze` commands print without `--json`
//! (`packages/cli/src/commands/analyze/*.ts`), from the same result `--json` prints.

use serde_json::Value;

use crate::Out;
use crate::cmds::fmt_list;
use crate::jsjson::{number as js, slice_end, to_fixed};
use crate::rpc::{HistogramItem, count_text, histogram, items, js_round, summary};

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn num(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

/// `commands/analyze/colors.ts`.
pub fn colors(data: &Value, limit: f64, similar: bool, out: &mut Out) {
    let colors = items(&data["colors"]);
    if colors.is_empty() {
        out.line("No colors found.");
        return;
    }
    out.line("");
    out.line("  Colors by usage");
    out.line("");
    let shown: Vec<HistogramItem> = colors[..slice_end(colors.len(), limit)]
        .iter()
        .map(|color| HistogramItem {
            label: text(&color["hex"]).to_owned(),
            value: num(&color["count"]),
            tag: color["variableName"]
                .as_str()
                .filter(|name| !name.is_empty())
                .map(|name| format!("${name}")),
            ..HistogramItem::default()
        })
        .collect();
    out.line(&histogram(&shown, "×"));
    let bound = colors
        .iter()
        .filter(|color| !text(&color["variableName"]).is_empty())
        .count();
    out.line("");
    out.line(&summary([
        ("unique colors", colors.len() as f64),
        ("from variables", bound as f64),
        ("hardcoded", (colors.len() - bound) as f64),
    ]));
    let clusters = items(&data["clusters"]);
    if similar && !clusters.is_empty() {
        out.line("");
        out.line("  Similar colors (consider merging)");
        out.line("");
        let list: Vec<_> = clusters
            .iter()
            .take(10)
            .map(|cluster| {
                let hexes: Vec<&str> = items(&cluster["colors"])
                    .iter()
                    .map(|color| text(&color["hex"]))
                    .collect();
                (
                    hexes.join(", "),
                    vec![
                        ("suggest".into(), text(&cluster["suggestedHex"]).to_owned()),
                        (
                            "total".into(),
                            format!("{}×", count_text(&cluster["totalCount"])),
                        ),
                    ],
                )
            })
            .collect();
        out.line(&fmt_list(&list, false));
    }
    out.line("");
}

/// `commands/analyze/spacing.ts`: `grid` marks the values off it.
pub fn spacing(data: &Value, grid: f64, out: &mut Out) {
    let gaps = items(&data["gaps"]);
    let paddings = items(&data["paddings"]);
    let off_grid = |entry: &&Value| num(&entry["value"]) % grid != 0.0;
    out.line("");
    for (title, values) in [("  Gap values", gaps), ("  Padding values", paddings)] {
        if values.is_empty() {
            continue;
        }
        out.line(title);
        out.line("");
        let shown: Vec<HistogramItem> = values
            .iter()
            .take(15)
            .map(|entry| HistogramItem {
                label: format!("{:>4}px", count_text(&entry["value"])),
                value: num(&entry["count"]),
                marked: off_grid(&entry),
                ..HistogramItem::default()
            })
            .collect();
        out.line(&histogram(&shown, "×"));
        out.line("");
    }
    if gaps.is_empty() && paddings.is_empty() {
        out.line("No auto-layout nodes with spacing found.");
        out.line("");
        return;
    }
    out.line(&summary([
        ("gap values", gaps.len() as f64),
        ("padding values", paddings.len() as f64),
    ]));
    let off = |values: &[Value]| -> Vec<String> {
        values
            .iter()
            .filter(off_grid)
            .map(|entry| format!("{}px", count_text(&entry["value"])))
            .collect()
    };
    let (off_gaps, off_paddings) = (off(gaps), off(paddings));
    if !off_gaps.is_empty() || !off_paddings.is_empty() {
        out.line("");
        let grid = if grid.is_nan() {
            "NaN".to_owned()
        } else {
            js(grid)
        };
        out.line(&format!("  ⚠ Off-grid values (not ÷{grid}px)"));
        if !off_gaps.is_empty() {
            out.line(&format!("Gaps: {}", off_gaps.join(", ")));
        }
        if !off_paddings.is_empty() {
            out.line(&format!("Paddings: {}", off_paddings.join(", ")));
        }
    }
    out.line("");
}

fn weight_name(weight: f64) -> &'static str {
    match weight {
        w if w <= 100.0 => "Thin",
        w if w <= 200.0 => "ExtraLight",
        w if w <= 300.0 => "Light",
        w if w <= 400.0 => "Regular",
        w if w <= 500.0 => "Medium",
        w if w <= 600.0 => "SemiBold",
        w if w <= 700.0 => "Bold",
        w if w <= 800.0 => "ExtraBold",
        _ => "Black",
    }
}

/// The text layers of each value of `key`, in the order the values first appear.
fn styles_by<'a>(styles: &'a [Value], key: &str) -> Vec<(&'a Value, f64)> {
    let mut groups: Vec<(&Value, f64)> = Vec::new();
    for style in styles {
        let count = num(&style["count"]);
        match groups.iter_mut().find(|(value, _)| *value == &style[key]) {
            Some(group) => group.1 += count,
            None => groups.push((&style[key], count)),
        }
    }
    groups
}

/// `commands/analyze/typography.ts`.
pub fn typography(data: &Value, group_by: Option<&str>, limit: f64, out: &mut Out) {
    let styles = items(&data["styles"]);
    if styles.is_empty() {
        out.line("No text nodes found.");
        return;
    }
    let by_count = |groups: &mut Vec<(&Value, f64)>| groups.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (title, shown): (&str, Vec<(String, f64)>) = match group_by {
        Some("family") => {
            let mut groups = styles_by(styles, "family");
            by_count(&mut groups);
            let label = |(family, count): (&Value, f64)| (text(family).to_owned(), count);
            ("  Font families", groups.into_iter().map(label).collect())
        }
        Some("size") => {
            let mut groups = styles_by(styles, "size");
            groups.sort_by(|a, b| num(a.0).total_cmp(&num(b.0)));
            let label = |(size, count): (&Value, f64)| (format!("{}px", count_text(size)), count);
            ("  Font sizes", groups.into_iter().map(label).collect())
        }
        Some("weight") => {
            let mut groups = styles_by(styles, "weight");
            by_count(&mut groups);
            let label = |(weight, count): (&Value, f64)| {
                let name = weight_name(num(weight));
                (format!("{} {name}", count_text(weight)), count)
            };
            ("  Font weights", groups.into_iter().map(label).collect())
        }
        _ => {
            let label = |style: &Value| {
                let height = match text(&style["lineHeight"]) {
                    "auto" => String::new(),
                    height => format!(" / {height}"),
                };
                let label = format!(
                    "{} {}px {}{height}",
                    text(&style["family"]),
                    count_text(&style["size"]),
                    weight_name(num(&style["weight"]))
                );
                (label, num(&style["count"]))
            };
            let styles = &styles[..slice_end(styles.len(), limit)];
            (
                "  Typography styles",
                styles.iter().map(label).collect::<Vec<_>>(),
            )
        }
    };
    let shown: Vec<HistogramItem> = shown
        .into_iter()
        .map(|(label, value)| HistogramItem {
            label,
            value,
            ..HistogramItem::default()
        })
        .collect();
    out.line("");
    out.line(title);
    out.line("");
    out.line(&histogram(&shown, "×"));
    out.line("");
    out.line(&summary([
        ("unique styles", styles.len() as f64),
        ("text nodes", num(&data["totalTextNodes"])),
    ]));
    out.line("");
}

/// `INSTANCE` as `Instance`.
fn sentence_case(kind: &str) -> String {
    let mut letters = kind.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{first}{}", letters.as_str().to_lowercase())
    })
}

/// `formatSignature`: `FRAME:200x40|TEXT:2` as `Frame > [Text×2]`.
fn structure(signature: &str) -> String {
    let (kind, children) = signature.split_once('|').unwrap_or((signature, ""));
    let kind = kind.split(':').next().unwrap_or_default();
    if kind.is_empty() {
        return signature.to_owned();
    }
    if children.is_empty() {
        return sentence_case(kind);
    }
    let children: Vec<String> = children
        .split(',')
        .map(|child| match child.split_once(':') {
            Some((kind, count)) if count != "1" => format!("{}×{count}", sentence_case(kind)),
            Some((kind, _)) => sentence_case(kind),
            None => sentence_case(child),
        })
        .collect();
    format!("{} > [{}]", sentence_case(kind), children.join(", "))
}

/// `calcClusterConfidence`: how alike the layers are, as a percentage.
fn confidence(nodes: &[Value]) -> f64 {
    let Some((base, rest)) = nodes.split_first().filter(|(_, rest)| !rest.is_empty()) else {
        return 100.0;
    };
    let off = |node: &Value, key: &str| (num(&node[key]) - num(&base[key])).abs();
    let mut score = 0.0;
    for node in rest {
        let size = off(node, "width") + off(node, "height");
        let children = off(node, "childCount");
        score += if size <= 4.0 && children == 0.0 {
            1.0
        } else if size <= 10.0 && children <= 1.0 {
            0.8
        } else if size <= 20.0 && children <= 2.0 {
            0.6
        } else {
            0.4
        };
    }
    js_round(score / rest.len() as f64 * 100.0)
}

/// `commands/analyze/clusters.ts`.
pub fn clusters(data: &Value, out: &mut Out) {
    let clusters = items(&data["clusters"]);
    if clusters.is_empty() {
        out.line("No repeated patterns found.");
        return;
    }
    let mut clustered = 0;
    let list: Vec<_> = clusters
        .iter()
        .map(|cluster| {
            let nodes = items(&cluster["nodes"]);
            clustered += nodes.len();
            let side = |key: &str| {
                let values: Vec<f64> = nodes.iter().map(|node| num(&node[key])).collect();
                let least = values.iter().copied().fold(f64::INFINITY, f64::min);
                let most = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                (js_round(mean), most - least)
            };
            let ((width, width_range), (height, height_range)) = (side("width"), side("height"));
            let mut size = format!("{}×{}", js(width), js(height));
            if width_range > 4.0 || height_range > 4.0 {
                size.push_str(&format!(" (±{}px)", js(width_range.max(height_range))));
            }
            let first = nodes.first().unwrap_or(&Value::Null);
            let examples: Vec<&str> = nodes.iter().take(3).map(|node| text(&node["id"])).collect();
            (
                format!(
                    "{}× {} \"{}\" ({}% match)",
                    nodes.len(),
                    text(&first["type"]).to_lowercase(),
                    text(&first["name"]),
                    js(confidence(nodes))
                ),
                vec![
                    ("size".into(), size),
                    ("structure".into(), structure(text(&cluster["signature"]))),
                    ("examples".into(), examples.join(", ")),
                ],
            )
        })
        .collect();
    out.line("");
    out.line("  Repeated patterns");
    out.line("");
    out.line(&fmt_list(&list, false));
    out.line("");
    out.line(&summary([
        ("clusters", clusters.len() as f64),
        ("total nodes", num(&data["totalNodes"])),
        ("clustered", clustered as f64),
    ]));
    out.line("");
}

/// `commands/analyze/overlaps.ts`.
pub fn overlaps(data: &Value, out: &mut Out) {
    let found = &data["summary"];
    let total = num(&found["overlapCount"]);
    if total == 0.0 {
        out.line("status: No overlaps found");
        out.line(&summary([("analyzed nodes", num(&found["analyzedNodes"]))]));
        return;
    }
    let overlaps = items(&data["overlaps"]);
    let shown = if overlaps.len() as f64 == total {
        String::new()
    } else {
        format!(" ({} shown)", overlaps.len())
    };
    out.line("");
    out.line(&format!("  Overlaps — {} found{shown}", js(total)));
    out.line("");
    let layer = |node: &Value| {
        format!(
            "{} \"{}\" ({})",
            text(&node["type"]),
            text(&node["name"]),
            text(&node["id"])
        )
    };
    let list: Vec<_> = overlaps
        .iter()
        .map(|overlap| {
            (
                format!(
                    "[{}] {}",
                    text(&overlap["severity"]),
                    text(&overlap["category"])
                ),
                vec![
                    ("message".into(), text(&overlap["message"]).to_owned()),
                    ("area".into(), format!("{}px", count_text(&overlap["area"]))),
                    (
                        "ratio".into(),
                        format!("{}%", to_fixed(num(&overlap["ratio"]) * 100.0, 1)),
                    ),
                    ("a".into(), layer(&overlap["nodeA"])),
                    ("b".into(), layer(&overlap["nodeB"])),
                    ("suggestion".into(), text(&overlap["suggestion"]).to_owned()),
                ],
            )
        })
        .collect();
    out.line(&fmt_list(&list, false));
    out.line("");
    out.line(&summary([
        ("analyzed nodes", num(&found["analyzedNodes"])),
        ("total nodes", num(&found["totalNodes"])),
    ]));
    let by = |key: &str| {
        let counts: Vec<String> = found[key]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, count)| num(count) > 0.0)
            .map(|(name, count)| format!("{name}: {}", count_text(count)))
            .collect();
        if counts.is_empty() {
            "none".to_owned()
        } else {
            counts.join(", ")
        }
    };
    out.line(&format!("by category: {}", by("byCategory")));
    out.line(&format!("by severity: {}", by("bySeverity")));
    out.line("");
}
