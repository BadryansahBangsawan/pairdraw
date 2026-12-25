//! A layer in words: its colour, its corners and its CSS.

use scene_graph::scene::Graph;
use scene_graph::types::{Color, Effect, Field, Fill, NodeType, SceneNode, TextLength};
use serde_json::{Value, json};

use crate::document::text;

fn number(field: &Field<f64>) -> f64 {
    field
        .value()
        .copied()
        .filter(|n| n.is_finite())
        .unwrap_or(0.0)
}

fn round(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

fn pixels(n: f64) -> String {
    let n = round(n);
    if n == 0.0 {
        "0".to_owned()
    } else {
        format!("{n}px")
    }
}

fn channel(n: f64) -> u8 {
    (n.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn hex(c: &Color) -> String {
    format!(
        "{:02X}{:02X}{:02X}",
        channel(c.r),
        channel(c.g),
        channel(c.b)
    )
}

/// A plain paint keeps its alpha in its opacity, and in its colour once more; only the first is drawn.
fn plain_color(c: &Color, opacity: f64) -> String {
    css_color(
        &Color {
            a: 1.0,
            ..c.clone()
        },
        opacity,
    )
}

fn css_color(c: &Color, opacity: f64) -> String {
    let alpha = round(c.a * opacity);
    if alpha >= 1.0 {
        return format!("#{}", hex(c).to_lowercase());
    }
    format!(
        "rgb({} {} {} / {alpha})",
        channel(c.r),
        channel(c.g),
        channel(c.b)
    )
}

fn paint(fill: &Fill) -> Option<String> {
    let kind = fill.type_.as_str();
    if kind == "SOLID" {
        return Some(plain_color(&fill.color, fill.opacity));
    }
    let shape = match kind {
        "GRADIENT_RADIAL" | "GRADIENT_DIAMOND" => "radial-gradient(",
        "GRADIENT_ANGULAR" => "conic-gradient(",
        "GRADIENT_LINEAR" => "linear-gradient(",
        _ => return None,
    };
    // The transform takes the layer's box to the gradient's; its first row is the way it runs.
    let turn = fill
        .gradient_transform
        .value()
        .filter(|_| kind == "GRADIENT_LINEAR")
        .map_or(String::new(), |m| {
            format!("{}deg, ", (m.m01.atan2(m.m00).to_degrees() + 90.0).round())
        });
    let stops: Vec<String> = fill
        .gradient_stops
        .value()?
        .iter()
        .map(|stop| {
            format!(
                "{} {}%",
                css_color(&stop.color, fill.opacity),
                round(stop.position * 100.0)
            )
        })
        .collect();
    Some(format!("{shape}{turn}{})", stops.join(", ")))
}

fn corners(node: &SceneNode) -> Option<[f64; 4]> {
    let shared = number(&node.corner_radius);
    let all = if node.independent_corners.value() == Some(&true) {
        [
            &node.top_left_radius,
            &node.top_right_radius,
            &node.bottom_right_radius,
            &node.bottom_left_radius,
        ]
        .map(number)
    } else {
        [shared; 4]
    };
    let rounds = !matches!(
        node.type_.value(),
        Some(NodeType::Text | NodeType::Ellipse | NodeType::Line)
    );
    rounds.then_some(all)
}

fn joined(all: [f64; 4], write: impl Fn(f64) -> String) -> String {
    if all.iter().all(|n| *n == all[0]) {
        return write(all[0]);
    }
    all.map(write).join(" ")
}

/// A family for CSS: quoted, with what could end the text early taken out.
fn family(name: &str) -> String {
    let safe: String = name
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '\\' | ';' | '{' | '}' | '<' | '>'))
        .collect();
    format!("\"{safe}\"")
}

fn length(length: &TextLength) -> String {
    if length.unit.as_str() == "PIXELS" {
        pixels(length.value)
    } else {
        format!("{}em", (length.value * 10.0).round() / 1000.0)
    }
}

fn css(node: &SceneNode) -> String {
    let mut lines: Vec<(&str, String)> = Vec::new();
    let is_text = node.type_.value() == Some(&NodeType::Text);
    let grows = node.text_auto_resize.value().map_or("NONE", |r| r.as_str());
    if !is_text || grows != "WIDTH_AND_HEIGHT" {
        lines.push(("width", pixels(number(&node.width))));
        if !is_text || grows == "NONE" {
            lines.push(("height", pixels(number(&node.height))));
        }
    }
    if let Some(mode) = node
        .layout_mode
        .value()
        .map(|m| m.as_str())
        .filter(|m| *m != "NONE")
    {
        lines.push((
            "display",
            if mode == "GRID" { "grid" } else { "flex" }.to_owned(),
        ));
        if mode == "VERTICAL" {
            lines.push(("flex-direction", "column".to_owned()));
        }
        if node
            .layout_wrap
            .value()
            .is_some_and(|w| w.as_str() == "WRAP")
        {
            lines.push(("flex-wrap", "wrap".to_owned()));
        }
        let place = |name: &str| match name {
            "CENTER" => Some("center"),
            "MAX" => Some("flex-end"),
            "SPACE_BETWEEN" => Some("space-between"),
            "BASELINE" => Some("baseline"),
            "STRETCH" => Some("stretch"),
            _ => None,
        };
        if mode != "GRID" {
            let main = node
                .primary_axis_align
                .value()
                .and_then(|a| place(a.as_str()));
            lines.extend(main.map(|a| ("justify-content", a.to_owned())));
            let cross = node
                .counter_axis_align
                .value()
                .and_then(|a| place(a.as_str()));
            lines.push(("align-items", cross.unwrap_or("flex-start").to_owned()));
        }
        if number(&node.item_spacing) != 0.0 {
            lines.push(("gap", pixels(number(&node.item_spacing))));
        }
        let inner = [
            &node.padding_top,
            &node.padding_right,
            &node.padding_bottom,
            &node.padding_left,
        ]
        .map(number);
        if inner != [0.0; 4] {
            lines.push(("padding", joined(inner, pixels)));
        }
    }
    let fills = node.fills.value().map_or(&[][..], Vec::as_slice);
    let painted: Vec<String> = fills
        .iter()
        .rev()
        .filter(|f| f.visible)
        .filter_map(paint)
        .collect();
    if let Some(top) = painted.first() {
        let name = if is_text { "color" } else { "background" };
        lines.push((
            name,
            if is_text || painted.len() == 1 {
                top.clone()
            } else {
                painted.join(", ")
            },
        ));
    }
    if let Some(all) = corners(node).filter(|all| *all != [0.0; 4]) {
        lines.push(("border-radius", joined(all, pixels)));
    } else if node.type_.value() == Some(&NodeType::Ellipse) {
        lines.push(("border-radius", "50%".to_owned()));
    }
    let strokes = node.strokes.value().map_or(&[][..], Vec::as_slice);
    if let Some(stroke) = strokes.iter().find(|s| s.visible && !is_text) {
        let dashed = stroke.dash_pattern.value().is_some_and(|d| !d.is_empty());
        let style = if dashed { "dashed" } else { "solid" };
        lines.push((
            "border",
            format!(
                "{} {style} {}",
                pixels(stroke.weight),
                plain_color(&stroke.color, stroke.opacity)
            ),
        ));
    }
    if is_text {
        if let Some(name) = node.font_family.value() {
            lines.push(("font-family", family(&text(name))));
        }
        lines.push(("font-size", pixels(number(&node.font_size))));
        lines.push(("font-weight", number(&node.font_weight).to_string()));
        if node.italic.value() == Some(&true) {
            lines.push(("font-style", "italic".to_owned()));
        }
        if let Some(line) = node.line_height.value().and_then(Option::as_ref) {
            let written = if line.unit.as_str() == "PIXELS" {
                pixels(line.value)
            } else {
                round(line.value / 100.0).to_string()
            };
            lines.push(("line-height", written));
        }
        if let Some(spacing) = node.letter_spacing.value().filter(|l| l.value != 0.0) {
            lines.push(("letter-spacing", length(spacing)));
        }
        let align = node
            .text_align_horizontal
            .value()
            .map_or("LEFT", |a| a.as_str());
        if align != "LEFT" {
            lines.push((
                "text-align",
                if align == "JUSTIFIED" {
                    "justify".to_owned()
                } else {
                    align.to_lowercase()
                },
            ));
        }
    }
    let mut shadows = Vec::new();
    for effect in node.effects.value().map_or(&[][..], Vec::as_slice) {
        let Effect::ShadowEffect(e) = effect else {
            continue;
        };
        if !e.visible {
            continue;
        }
        let kind = e.type_.as_str();
        match kind {
            "DROP_SHADOW" | "INNER_SHADOW" => shadows.push(format!(
                "{}{} {} {} {} {}",
                if kind == "INNER_SHADOW" { "inset " } else { "" },
                pixels(e.offset.x),
                pixels(e.offset.y),
                pixels(e.radius),
                pixels(e.spread),
                css_color(&e.color, 1.0)
            )),
            "BACKGROUND_BLUR" => lines.push((
                "backdrop-filter",
                format!("blur({})", pixels(e.radius / 2.0)),
            )),
            _ => lines.push(("filter", format!("blur({})", pixels(e.radius / 2.0)))),
        }
    }
    if !shadows.is_empty() {
        lines.push(("box-shadow", shadows.join(", ")));
    }
    let opacity = node.opacity.value().copied().unwrap_or(1.0);
    if opacity < 1.0 {
        lines.push(("opacity", round(opacity).to_string()));
    }
    if number(&node.rotation) != 0.0 {
        lines.push(("rotate", format!("{}deg", round(number(&node.rotation)))));
    }
    lines
        .iter()
        .map(|(name, value)| format!("{name}: {value};"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The name the file gives a layer's colour: the last part of its token's name.
fn color_name(graph: &Graph, node: &SceneNode, index: usize) -> Option<String> {
    let bound = node
        .bound_variables
        .value()?
        .get(&format!("fills/{index}/color"))?;
    let name = text(&graph.vars().variables().get(bound)?.name);
    name.rsplit('/').next().map(str::to_owned)
}

pub fn layer(graph: &Graph, node: &SceneNode) -> Value {
    let fills = node.fills.value().map_or(&[][..], Vec::as_slice);
    let top = fills
        .iter()
        .enumerate()
        .rev()
        .find(|(_, f)| f.visible && f.type_.as_str() == "SOLID");
    json!({
        "name": node.name.value().map(text).unwrap_or_default(),
        "width": round(number(&node.width)),
        "height": round(number(&node.height)),
        "color": top.map(|(index, fill)| json!({
            "hex": hex(&fill.color),
            "alpha": round(fill.opacity),
            "name": color_name(graph, node, index),
        })),
        "corners": corners(node).map(|all| joined(all, |n| round(n).to_string())),
        "css": css(node),
    })
}
