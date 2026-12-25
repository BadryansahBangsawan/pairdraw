//! What a press on Fix does to a problem the linter has no fix of its own for, and both sides of any fix for the
//! picture at the layer.

use app_design_extras::text::{number_at, string_at};
use core_editor::e7::fixes::LintFix;
use scene_graph::scene::Graph;
use scene_graph::types::{
    Color, Fill, JsString, LayoutMode, NodeField, NodePatch, SceneNode, Slot,
};
use serde_json::Value;

use crate::shell::contrast::{Pair, ratio_text};
use crate::shell::language::{fill, native};
use crate::shell::u4::parse_hex_color;

/// One side of a change: words, and the colours they stand in.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Side {
    pub text: String,
    pub note: String,
    /// The text's colour and the one under it.
    pub colors: Option<(Color, Color)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Sides {
    pub before: Side,
    pub after: Side,
    pub needed: String,
}

fn rule_of(issue: &Value) -> &str {
    issue["ruleId"].as_str().unwrap_or_default()
}

fn color_at(issue: &Value, key: &str) -> Option<Color> {
    parse_hex_color(&string_at(issue, key)?)
}

fn pair_of(issue: &Value) -> Option<Pair> {
    Some(Pair {
        ink: color_at(issue, "foreground")?,
        back: color_at(issue, "background")?,
        needed: number_at(issue, "minRatio")?,
    })
}

/// The paints with the topmost visible one, or the one at `index`, in another opaque colour.
fn repainted(paints: &[Fill], index: Option<usize>, color: &Color) -> Option<Vec<Fill>> {
    let index = index.or_else(|| paints.iter().rposition(|paint| paint.visible))?;
    let mut next = paints.to_vec();
    let paint = next.get_mut(index)?;
    paint.color = color.clone();
    paint.opacity = 1.0;
    Some(next)
}

/// `fills/0/color` as its list and place.
fn paint_place(path: &str) -> Option<(&str, usize)> {
    let (list, index) = path.strip_suffix("/color")?.split_once('/')?;
    Some((list, index.parse().ok()?))
}

/// The fix of a problem the linter only names: a text's colour until it reads, the size a finger needs, and the
/// nearest colour of the rules.
pub(super) fn repair(graph: &Graph, issue: &Value) -> Option<LintFix> {
    let node = graph.node(&JsString::from(issue["nodeId"].as_str()?))?;
    let set = |fields: Vec<NodeField>| Some(LintFix::Set(NodePatch(fields)));
    match rule_of(issue) {
        "color-contrast" => {
            let ink = pair_of(issue)?.repaired();
            let fills = repainted(node.fills.value()?, None, &ink)?;
            set(vec![NodeField::Fills(Slot::Value(fills))])
        }
        "touch-target-size" => {
            let least = number_at(issue, "minSize")?;
            set(grown(node, least))
        }
        "design-memory-colors" => {
            let (list, index) = paint_place_of(issue)?;
            if list != "fills" {
                return None;
            }
            let nearest = color_at(issue, "nearest")?;
            let fills = repainted(node.fills.value()?, Some(index), &nearest)?;
            set(vec![NodeField::Fills(Slot::Value(fills))])
        }
        _ => None,
    }
}

fn paint_place_of(issue: &Value) -> Option<(String, usize)> {
    let path = string_at(issue, "path")?;
    let (list, index) = paint_place(&path)?;
    Some((list.to_owned(), index))
}

/// Both sides at least `least` long. A layer that lays its children out grows by its smallest size, so it still fits
/// what is in it.
fn grown(node: &SceneNode, least: f64) -> Vec<NodeField> {
    let lays_out = node
        .layout_mode
        .value()
        .is_some_and(|mode| *mode != LayoutMode::None);
    if lays_out {
        return vec![
            NodeField::Minwidth(Slot::Value(Some(least))),
            NodeField::Minheight(Slot::Value(Some(least))),
        ];
    }
    let size = |value: Option<&f64>| value.copied().unwrap_or(0.0).max(least);
    vec![
        NodeField::Width(Slot::Value(size(node.width.value()))),
        NodeField::Height(Slot::Value(size(node.height.value()))),
    ]
}

/// The words of a text layer, short enough for the picture.
fn words_of(node: &SceneNode) -> String {
    let text = node.text.value().map(JsString::spelled).unwrap_or_default();
    let line = text.lines().next().unwrap_or_default().trim();
    if line.is_empty() {
        "Aa".to_owned()
    } else if line.chars().count() > 14 {
        line.chars().take(13).chain(['…']).collect()
    } else {
        line.to_owned()
    }
}

fn number(value: f64) -> String {
    format!("{}", (value * 100.0).round() / 100.0)
}

/// Both sides of the fix; nothing for one whose change has no picture, such as a deleted layer.
pub(super) fn sides(graph: &Graph, issue: &Value) -> Option<Sides> {
    let node = graph.node(&JsString::from(issue["nodeId"].as_str()?))?;
    let plain = |text: String| Side {
        text,
        ..Side::default()
    };
    let code = |color: &Color| {
        let byte = |channel: f64| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!(
            "#{:02X}{:02X}{:02X}",
            byte(color.r),
            byte(color.g),
            byte(color.b)
        )
    };
    match rule_of(issue) {
        "color-contrast" => {
            let pair = pair_of(issue)?;
            let ink = pair.repaired();
            let fixed = Pair {
                ink: ink.clone(),
                ..pair.clone()
            };
            let side = |pair: &Pair| Side {
                text: words_of(node),
                note: fill(
                    native("contrastRatio"),
                    &[("ratio", &ratio_text(pair.ratio()))],
                ),
                colors: Some((pair.ink.clone(), pair.back.clone())),
            };
            Some(Sides {
                before: side(&pair),
                after: side(&fixed),
                needed: fill(native("valueNeeded"), &[("value", &number(pair.needed))]),
            })
        }
        "touch-target-size" => {
            let (width, height) = (number_at(issue, "width")?, number_at(issue, "height")?);
            let least = number_at(issue, "minSize")?;
            let size = |w: f64, h: f64| format!("{} × {}", number(w), number(h));
            Some(Sides {
                before: plain(size(width, height)),
                after: plain(size(width.max(least), height.max(least))),
                ..Sides::default()
            })
        }
        "design-memory-colors" => {
            let (from, to) = (color_at(issue, "value")?, color_at(issue, "nearest")?);
            let side = |color: &Color, note: String| Side {
                text: code(color),
                note,
                colors: Some((readable_on(color), color.clone())),
            };
            Some(Sides {
                before: side(&from, String::new()),
                after: side(&to, string_at(issue, "nearestName").unwrap_or_default()),
                ..Sides::default()
            })
        }
        "design-memory-font-sizes" | "design-memory-spacing" | "design-memory-radius" => {
            let (from, to) = (number_at(issue, "value")?, number_at(issue, "nearest")?);
            Some(Sides {
                before: plain(format!("{} px", number(from))),
                after: plain(format!("{} px", number(to))),
                ..Sides::default()
            })
        }
        "min-text-size" => {
            let (from, to) = (number_at(issue, "fontSize")?, number_at(issue, "minSize")?);
            Some(Sides {
                before: plain(format!("{} px", number(from))),
                after: plain(format!("{} px", number(to))),
                ..Sides::default()
            })
        }
        _ => None,
    }
}

fn readable_on(back: &Color) -> Color {
    let ink = |channel: f64| Color {
        r: channel,
        g: channel,
        b: channel,
        a: 1.0,
    };
    let (black, white) = (ink(0.0), ink(1.0));
    let reads = |ink: &Color| crate::shell::contrast::ratio(ink, back);
    if reads(&black) >= reads(&white) {
        black
    } else {
        white
    }
}

/// What the card says under the kind of problem: the layer and where it is, or the value and how many have it.
pub(super) fn summary(graph: &Graph, issues: &[&Value], layers: &str) -> String {
    let Some(first) = issues.first() else {
        return String::new();
    };
    if issues.len() > 1 {
        let value = string_at(first, "value").filter(|value| {
            issues
                .iter()
                .all(|issue| string_at(issue, "value").as_ref() == Some(value))
        });
        return value.map_or_else(|| layers.to_owned(), |value| format!("{value}, {layers}"));
    }
    let node = graph.node(&JsString::from(
        first["nodeId"].as_str().unwrap_or_default(),
    ));
    let name_of = |node: &SceneNode| node.name.value().map(JsString::spelled).unwrap_or_default();
    let Some(node) = node else {
        return first["nodeName"].as_str().unwrap_or_default().to_owned();
    };
    let name = name_of(node);
    if rule_of(first) == "touch-target-size"
        && let (Some(width), Some(height), Some(least)) = (
            number_at(first, "width"),
            number_at(first, "height"),
            number_at(first, "minSize"),
        )
    {
        let size = fill(
            native("sizeOf"),
            &[
                ("value", &number(width.min(height))),
                ("needed", &number(least)),
            ],
        );
        return format!("{name}, {size}");
    }
    let around = node
        .parent_id
        .value()
        .and_then(Option::as_ref)
        .and_then(|id| graph.node(id))
        .filter(|parent| {
            parent
                .type_
                .value()
                .is_none_or(|kind| kind.as_str() != "CANVAS")
        });
    around.map_or(name.clone(), |parent| {
        fill(
            native("layerIn"),
            &[("layer", &name), ("parent", &name_of(parent))],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hex(text: &str) -> Color {
        parse_hex_color(text).expect("a colour")
    }

    #[test]
    fn a_paint_keeps_its_place_and_turns_opaque() {
        assert_eq!(paint_place("fills/2/color"), Some(("fills", 2)));
        assert_eq!(paint_place("cornerRadius"), None);
        let faint = Fill {
            opacity: 0.4,
            ..core_html_import::style::solid_fill(hex("#C08A50"))
        };
        let paints = [core_html_import::style::solid_fill(hex("#FFFFFF")), faint];
        let next = repainted(&paints, None, &hex("#8A5A24")).expect("paints");
        assert_eq!(next[0], paints[0]);
        assert_eq!(
            (next[1].color.clone(), next[1].opacity),
            (hex("#8A5A24"), 1.0)
        );
        assert!(repainted(&paints, Some(5), &hex("#000000")).is_none());
    }

    #[test]
    fn the_pair_of_a_contrast_issue_is_what_the_linter_saw() {
        let issue = json!({ "ruleId": "color-contrast", "data": { "foreground": "#B98A54", "background": "#F6EFE2", "minRatio": 4.5, "ratio": 2.7 } });
        let pair = pair_of(&issue).expect("a pair");
        assert!(!pair.reads());
        assert_eq!(pair.back, hex("#F6EFE2"));
    }
}
