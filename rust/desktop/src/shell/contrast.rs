//! How well a text reads on what lies under it, after WCAG 2.2: the pair a colour belongs to, its ratio, and the
//! nearest colour that reads well enough.

use scene_graph::scene::Graph;
use scene_graph::types::{Color, FillType, JsString, SceneNode};

const WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};

/// A text's colour, what is under it, and the ratio the text needs at its size.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pair {
    pub ink: Color,
    pub back: Color,
    pub needed: f64,
}

fn luminance(color: &Color) -> f64 {
    let line = |channel: f64| {
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * line(color.r) + 0.7152 * line(color.g) + 0.0722 * line(color.b)
}

/// `top` as it looks over an opaque colour.
fn over(top: &Color, back: &Color) -> Color {
    let mix = |a: f64, b: f64| a * top.a + b * (1.0 - top.a);
    Color {
        r: mix(top.r, back.r),
        g: mix(top.g, back.g),
        b: mix(top.b, back.b),
        a: 1.0,
    }
}

/// From 1, the same colour, to 21, black on white.
pub(super) fn ratio(ink: &Color, back: &Color) -> f64 {
    let (a, b) = (luminance(&over(ink, back)), luminance(back));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Pair {
    pub fn ratio(&self) -> f64 {
        ratio(&self.ink, &self.back)
    }

    pub fn reads(&self) -> bool {
        self.ratio() >= self.needed
    }

    /// The ink moved toward black or white, as little as makes it read; the side it is on already is tried
    /// first, so a brown stays a brown.
    pub fn repaired(&self) -> Color {
        let own = over(&self.ink, &self.back);
        let toward = |end: f64| {
            (1..=100)
                .map(f64::from)
                .map(|step| step / 100.0)
                .find_map(|part| {
                    let mix = |channel: f64| channel + (end - channel) * part;
                    // As it is written: whole steps of 255, so what is checked is what is kept.
                    let whole = |channel: f64| (mix(channel) * 255.0).round() / 255.0;
                    let color = Color {
                        r: whole(own.r),
                        g: whole(own.g),
                        b: whole(own.b),
                        a: 1.0,
                    };
                    (ratio(&color, &self.back) >= self.needed).then_some(color)
                })
        };
        let darker = luminance(&own) <= luminance(&self.back);
        let (first, second) = if darker { (0.0, 1.0) } else { (1.0, 0.0) };
        toward(first).or_else(|| toward(second)).unwrap_or(own)
    }
}

/// `5.6`, to one digit; one just under a limit is cut instead, so it never reads as enough.
pub(super) fn ratio_text(ratio: f64) -> String {
    let near = (ratio * 10.0).round() / 10.0;
    let crosses = [3.0, 4.5]
        .iter()
        .any(|limit| ratio < *limit && near >= *limit);
    let shown = if crosses { near - 0.1 } else { near };
    format!("{}", (shown * 10.0).round() / 10.0)
}

/// The topmost visible fill of a layer, when it is a plain colour.
pub(super) fn solid_of(node: &SceneNode) -> Option<Color> {
    let fill = node.fills.value()?.iter().rev().find(|fill| fill.visible)?;
    (fill.type_ == FillType::Solid).then(|| Color {
        a: fill.color.a * fill.opacity,
        ..fill.color.clone()
    })
}

fn is_text(node: &SceneNode) -> bool {
    node.type_
        .value()
        .is_some_and(|kind| kind.as_str() == "TEXT")
}

/// Large text needs less: from 24 px, or from 18.66 px in bold.
fn needed_by(text: &SceneNode) -> f64 {
    let size = text.font_size.value().copied().unwrap_or(14.0);
    let weight = text.font_weight.value().copied().unwrap_or(400.0);
    if size >= 24.0 || (size >= 18.66 && weight >= 700.0) {
        3.0
    } else {
        4.5
    }
}

fn parent_of(graph: &Graph, node: &SceneNode) -> Option<JsString> {
    graph
        .node(node.parent_id.value()?.as_ref()?)?
        .id
        .value()
        .cloned()
}

/// What lies under a layer: the nearest layer around it with a plain opaque fill, or the page.
fn surface_under(graph: &Graph, node: &SceneNode) -> Option<Color> {
    let mut at = parent_of(graph, node);
    while let Some(id) = at {
        let around = graph.node(&id)?;
        let painted = around
            .fills
            .value()
            .is_some_and(|fills| fills.iter().any(|fill| fill.visible));
        if painted {
            // A picture or a see-through colour has no one colour to compare with.
            return solid_of(around).filter(|color| color.a >= 1.0);
        }
        at = parent_of(graph, around);
    }
    Some(WHITE)
}

/// The first text drawn straight on this layer's own fill.
fn text_on<'g>(graph: &'g Graph, node: &SceneNode) -> Option<&'g SceneNode> {
    let children = graph.get_children(node.id.value()?);
    children
        .iter()
        .filter_map(|id| graph.node(id))
        .find_map(|child| {
            if child.visible.value() == Some(&false) {
                None
            } else if is_text(child) {
                Some(child)
            } else if child
                .fills
                .value()
                .is_some_and(|fills| fills.iter().any(|fill| fill.visible))
            {
                None
            } else {
                text_on(graph, child)
            }
        })
}

/// The pair `color` makes as the fill of `node`: with the surface under a text, or with the text on a shape.
pub(super) fn pair_of(graph: &Graph, node: &SceneNode, color: &Color) -> Option<Pair> {
    if is_text(node) {
        return Some(Pair {
            ink: color.clone(),
            back: surface_under(graph, node)?,
            needed: needed_by(node),
        });
    }
    if color.a < 1.0 {
        return None;
    }
    let text = text_on(graph, node)?;
    Some(Pair {
        ink: solid_of(text)?,
        back: color.clone(),
        needed: needed_by(text),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> Color {
        let byte =
            |at: usize| f64::from(u8::from_str_radix(&text[at..at + 2], 16).expect("hex")) / 255.0;
        Color {
            r: byte(0),
            g: byte(2),
            b: byte(4),
            a: 1.0,
        }
    }

    #[test]
    fn the_ratio_is_wcag_s() {
        assert_eq!(ratio_text(ratio(&hex("000000"), &WHITE)), "21");
        assert_eq!(ratio_text(ratio(&hex("767676"), &WHITE)), "4.5");
        assert_eq!(ratio_text(ratio(&hex("777777"), &WHITE)), "4.4");
        assert_eq!(ratio_text(ratio(&hex("22201C"), &hex("C98A4B"))), "5.6");
    }

    #[test]
    fn a_repaired_ink_reads_and_keeps_its_side() {
        let pair = Pair {
            ink: hex("B98A54"),
            back: hex("F6EFE2"),
            needed: 4.5,
        };
        assert!(!pair.reads());
        let ink = pair.repaired();
        assert!(ratio(&ink, &pair.back) >= 4.5);
        assert!(ink.r > ink.g && ink.g > ink.b, "still a brown: {ink:?}");
        let on_dark = Pair {
            ink: hex("555555"),
            back: hex("121310"),
            needed: 4.5,
        };
        assert!(luminance(&on_dark.repaired()) > luminance(&on_dark.ink));
    }

    #[test]
    fn a_colour_no_step_can_save_goes_to_the_other_side() {
        let pair = Pair {
            ink: hex("707070"),
            back: hex("808080"),
            needed: 4.5,
        };
        let ink = pair.repaired();
        assert!(ratio(&ink, &pair.back) >= 4.5, "{ink:?}");
    }
}
