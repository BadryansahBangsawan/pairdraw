//! Sets a text in lines with [`Letters`], for text the file saved without outlines.

use core_text::measure::{TextMeasurer, TextSize};
use scene_graph::scene::geometry::text_overflow::text_vertical_offset;
use scene_graph::types::{CharacterStyleOverride, DerivedTextGlyph, Field, SceneNode, TextLength};

use crate::letters::{Letter, Letters};

/// The room a character the face lacks is given, in ems.
fn unknown_advance(c: char) -> f64 {
    if ideograph(c) || c >= '\u{2300}' {
        1.0
    } else {
        0.5
    }
}

/// The style of a character, from its run or the text itself.
#[derive(Clone, PartialEq)]
struct Style {
    size: f64,
    weight: f64,
    /// The optical size the letters are cut for.
    optical: f64,
    italic: bool,
    spacing: f64,
    line: Option<f64>,
}

fn pixels(length: &TextLength, size: f64) -> f64 {
    if length.unit.as_str() == "PIXELS" {
        length.value
    } else {
        length.value * size / 100.0
    }
}

fn style_of(node: &SceneNode, run: Option<&CharacterStyleOverride>) -> Style {
    let pick = |own: Option<&Field<f64>>, base: &Field<f64>, fallback: f64| {
        own.and_then(Field::value)
            .or(base.value())
            .copied()
            .filter(|n| n.is_finite() && *n > 0.0)
            .unwrap_or(fallback)
    };
    let size = pick(run.map(|r| &r.font_size), &node.font_size, 14.0);
    let spacing = run
        .and_then(|r| r.letter_spacing.value())
        .or(node.letter_spacing.value());
    let line = run
        .and_then(|r| r.line_height.value())
        .or(node.line_height.value());
    let follows = run
        .and_then(|r| r.optical_size_from_font_size.value())
        .or(node.optical_size_from_font_size.value());
    Style {
        size,
        weight: pick(run.map(|r| &r.font_weight), &node.font_weight, 400.0).clamp(100.0, 900.0),
        // 14 is the size Inter is cut for unless the text asks for its own.
        optical: if follows == Some(&true) {
            size.clamp(14.0, 32.0)
        } else {
            14.0
        },
        italic: run
            .and_then(|r| r.italic.value())
            .or(node.italic.value())
            .copied()
            .unwrap_or(false),
        spacing: spacing.map_or(0.0, |length| pixels(length, size)),
        line: line
            .and_then(Option::as_ref)
            .map(|length| pixels(length, size)),
    }
}

/// A glyph on its way to a line.
#[derive(Clone)]
struct Placed {
    letter: Letter,
    /// The UTF-16 index of its character in the node's text.
    character: usize,
    glyph: char,
    style: usize,
    advance: f64,
}

impl Placed {
    /// Whether the face has no letter for it.
    fn unknown(&self) -> bool {
        self.letter.id == 0 && !self.glyph.is_control()
    }
}

struct Line {
    glyphs: Vec<Placed>,
    width: f64,
    ascent: f64,
    height: f64,
}

/// A text set in lines.
pub struct Setting {
    lines: Vec<Line>,
    styles: Vec<Style>,
    pub width: f64,
    pub height: f64,
}

fn breaks_after(c: char) -> bool {
    c == ' ' || c == '-' || c == '\u{2013}' || c == '\u{2014}' || c == '\t' || ideograph(c)
}

fn ideograph(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

/// How many glyphs from the start are one run the face lacks, spaces inside it included.
fn unknown_run(glyphs: &[Placed]) -> usize {
    let mut length = 0;
    for (i, glyph) in glyphs.iter().enumerate() {
        if glyph.style != glyphs[0].style || !(glyph.unknown() || glyph.glyph == ' ' && length > 0)
        {
            break;
        }
        if glyph.unknown() {
            length = i + 1;
        }
    }
    length
}

/// The characters behind `run`, a stretch of `line`, in reading order.
fn characters_of(node: &SceneNode, line: &[Placed], run: &[Placed]) -> Vec<f64> {
    let units = node.text.value().map_or(&[][..], |t| &t.0);
    let first = run.iter().map(|g| g.character).min().unwrap_or(0);
    let last = run.iter().map(|g| g.character).max().unwrap_or(0);
    // A glyph may stand for several characters, so the run reaches up to the next glyph's.
    let after = line.iter().map(|g| g.character).filter(|c| *c > last).min();
    let rest = units
        .get(first..after.unwrap_or(units.len()))
        .unwrap_or(&[]);
    let text = String::from_utf16_lossy(rest);
    text.split('\n')
        .next()
        .unwrap_or("")
        .chars()
        .map(|c| f64::from(u32::from(c)))
        .collect()
}

impl Letters {
    fn styles(node: &SceneNode, length: usize) -> (Vec<Style>, Vec<usize>) {
        let mut styles = vec![style_of(node, None)];
        let mut of = vec![0; length];
        for run in node.style_runs.value().map_or(&[][..], Vec::as_slice) {
            let style = style_of(node, Some(&run.style));
            let index = styles.iter().position(|s| *s == style).unwrap_or_else(|| {
                styles.push(style);
                styles.len() - 1
            });
            let start = (run.start.max(0.0) as usize).min(length);
            let end = ((run.start + run.length).max(0.0) as usize).min(length);
            if start < end {
                of[start..end].fill(index);
            }
        }
        (styles, of)
    }

    /// The glyphs of one paragraph, before it is broken into lines.
    fn paragraph(&self, text: &str, at: usize, styles: &[Style], of: &[usize]) -> Vec<Placed> {
        let mut glyphs = Vec::new();
        let mut rest: Vec<(usize, char)> = Vec::new();
        let mut index = at;
        for c in text.chars() {
            rest.push((index, c));
            index += c.len_utf16();
        }
        let style_at = |i: usize| of.get(i).copied().unwrap_or(0);
        for stretch in rest.chunk_by(|a, b| style_at(a.0) == style_at(b.0)) {
            let style = style_at(stretch[0].0);
            let Style {
                size,
                weight,
                optical,
                spacing,
                ..
            } = styles[style];
            let run: String = stretch.iter().map(|(_, c)| *c).collect();
            let mut starts = Vec::with_capacity(run.len());
            for (i, c) in stretch {
                starts.extend(std::iter::repeat_n((*i, *c), c.len_utf8()));
            }
            for letter in self.shape(&run, weight, optical) {
                let (character, glyph) = starts.get(letter.byte).copied().unwrap_or((at, ' '));
                let em = if letter.id == 0 && !glyph.is_control() {
                    unknown_advance(glyph)
                } else {
                    letter.advance
                };
                glyphs.push(Placed {
                    advance: em * size + spacing,
                    letter,
                    character,
                    glyph,
                    style,
                });
            }
        }
        glyphs
    }

    fn line(&self, glyphs: Vec<Placed>, styles: &[Style], fallback: usize) -> Line {
        let used: Vec<usize> = if glyphs.is_empty() {
            vec![fallback]
        } else {
            glyphs.iter().map(|g| g.style).collect()
        };
        let (mut above, mut below) = (0.0_f64, 0.0_f64);
        for style in used.into_iter().map(|i| &styles[i]) {
            let (ascent, descent) = (self.ascent * style.size, self.descent * style.size);
            let spare = style.line.map_or(0.0, |line| line - ascent - descent) / 2.0;
            above = above.max(ascent + spare);
            below = below.max(descent + spare);
        }
        let shown = glyphs
            .iter()
            .rposition(|g| g.glyph != ' ')
            .map_or(0, |i| i + 1);
        let width = glyphs[..shown].iter().map(|g| g.advance).sum();
        Line {
            glyphs,
            width,
            ascent: above,
            height: above + below,
        }
    }

    /// Sets `text`, wrapped at `width` when one is given.
    pub fn set(&self, node: &SceneNode, width: Option<f64>) -> Setting {
        let units = node.text.value().map_or(&[][..], |t| &t.0);
        let text = String::from_utf16_lossy(units);
        let (styles, of) = Self::styles(node, units.len());
        let mut lines = Vec::new();
        let mut at = 0;
        for paragraph in text.split('\n') {
            let style = of.get(at).copied().unwrap_or(0);
            let mut glyphs = self.paragraph(paragraph, at, &styles, &of);
            at += paragraph.encode_utf16().count() + 1;
            while let Some(limit) = width {
                let mut reach = 0.0;
                // Half a hundredth of a pixel of slack: a text measured at its own width stays on one line.
                let Some(over) = glyphs.iter().position(|g| {
                    reach += g.advance;
                    g.glyph != ' ' && reach > limit + 0.005
                }) else {
                    break;
                };
                let cut = glyphs[..over]
                    .iter()
                    .rposition(|g| breaks_after(g.glyph))
                    .map_or(over, |i| i + 1)
                    .max(1);
                if cut >= glyphs.len() {
                    break;
                }
                let next = glyphs.split_off(cut);
                lines.push(self.line(std::mem::replace(&mut glyphs, next), &styles, style));
            }
            lines.push(self.line(glyphs, &styles, style));
        }
        let limit = node
            .max_lines
            .value()
            .copied()
            .flatten()
            .filter(|n| *n >= 1.0);
        if let Some(limit) = limit {
            lines.truncate(limit as usize);
        }
        Setting {
            width: lines.iter().map(|l| l.width).fold(0.0, f64::max),
            height: lines.iter().map(|l| l.height).sum(),
            lines,
            styles,
        }
    }

    /// The glyphs of a text as a `.fig` saves them. A run the face cannot draw has no outline and
    /// names its characters instead, as saved emoji do; as one run, so the system can join them.
    pub fn glyphs(&self, node: &SceneNode) -> Vec<DerivedTextGlyph> {
        let width = node.width.value().copied().unwrap_or(0.0);
        let grows = node
            .text_auto_resize
            .value()
            .is_some_and(|r| r.as_str() == "WIDTH_AND_HEIGHT");
        let setting = self.set(node, (!grows).then_some(width));
        let mut top = text_vertical_offset(node, setting.height);
        let align = node
            .text_align_horizontal
            .value()
            .map_or("LEFT", |a| a.as_str());
        let mut out = Vec::new();
        for line in setting.lines {
            let mut x = match align {
                "CENTER" => (width - line.width) / 2.0,
                "RIGHT" => width - line.width,
                _ => 0.0,
            };
            let mut next = 0;
            while let Some(first) = line.glyphs.get(next) {
                let run = unknown_run(&line.glyphs[next..]);
                let run = &line.glyphs[next..next + run];
                let Style {
                    size,
                    weight,
                    optical,
                    italic,
                    ..
                } = setting.styles[first.style];
                let characters = if run.is_empty() {
                    Vec::new()
                } else {
                    characters_of(node, &line.glyphs, run)
                };
                let start = run
                    .iter()
                    .map(|g| g.character)
                    .min()
                    .unwrap_or(first.character);
                out.push(DerivedTextGlyph {
                    advance: Field::Value(first.advance / size),
                    commands_blob: if first.letter.id == 0 {
                        Vec::new()
                    } else {
                        self.outline(first.letter.id, weight, optical, italic)
                    },
                    emoji_code_points: if characters.is_empty() {
                        Field::Absent
                    } else {
                        Field::Value(characters)
                    },
                    emoji_image_set: Field::Absent,
                    first_character: Field::Value(start as f64),
                    font_size: size,
                    rotation: Field::Absent,
                    scale_x: Field::Absent,
                    scale_y: Field::Absent,
                    x: x + first.letter.offset.0 * size,
                    y: top + line.ascent - first.letter.offset.1 * size,
                });
                let taken = run.len().max(1);
                x += line.glyphs[next..next + taken]
                    .iter()
                    .map(|g| g.advance)
                    .sum::<f64>();
                next += taken;
            }
            top += line.height;
        }
        out
    }
}

/// Sizes text for the layout as the viewer draws it.
pub struct Measurer(pub std::rc::Rc<Letters>);

impl TextMeasurer for Measurer {
    fn measure(&self, node: &SceneNode, max_width: Option<f64>) -> Option<TextSize> {
        let setting = self.0.set(node, max_width);
        Some(TextSize {
            width: setting.width.ceil(),
            height: setting.height.ceil(),
        })
    }
}
