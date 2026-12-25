//! A laid-out text node as `canvas/text/layout/index.ts` and `layout/lines.ts` compose it: one
//! native paragraph per block, stacked with paragraph and list spacing, each indented by its
//! list level and preceded by its marker, its lines read and placed as Figma places them when
//! they differ in height. `blocks::build_blocks` composes the blocks; `of_paragraph` holds a
//! text that needs no blocks of its own.

use skia_safe::textlayout::{Paragraph, RectHeightStyle, RectWidthStyle};
use skia_safe::{Canvas, Point, Rect};

use scene_graph::types::{Field, JsString, SceneNode};

use crate::fonts::Faces;
use crate::paragraph::{
    ParagraphEdges, ParagraphOptions, ShapedLine, ShapedRun, Truncation, build, slice_style_runs,
};

/// The difference below which two line positions count as the same (`LINE_EPSILON`).
const LINE_EPSILON: f64 = 0.01;

/// Steps font metrics are measured in, as rects come in float32 (`METRIC_STEPS`).
const METRIC_STEPS: f64 = 1e4;

fn metric(value: f64) -> f64 {
    (value * METRIC_STEPS).round() / METRIC_STEPS
}

/// A stretch of the paragraph's characters set at one line height, `null` for auto.
#[derive(Clone, Debug, PartialEq)]
pub struct LineHeightRun {
    pub start: usize,
    pub end: usize,
    pub line_height: Option<f64>,
}

/// One line's metrics, copied out of a paragraph: `MetricLine` borrows the paragraph's own
/// style table, so the layout keeps a plain copy of the fields it reads.
#[derive(Clone, Debug)]
pub struct MetricLine {
    pub start_index: usize,
    pub end_index: usize,
    pub end_excluding_whitespaces: usize,
    pub end_including_newline: usize,
    pub hard_break: bool,
    pub ascent: f64,
    pub descent: f64,
    pub height: f64,
    pub width: f64,
    pub left: f64,
    pub baseline: f64,
}

/// `paragraph.getMetricLine()` as the layout reads them.
pub fn metrics_of(paragraph: &Paragraph) -> Vec<MetricLine> {
    paragraph
        .get_line_metrics()
        .iter()
        .map(|line| MetricLine {
            start_index: line.start_index,
            end_index: line.end_index,
            end_excluding_whitespaces: line.end_excluding_whitespaces,
            end_including_newline: line.end_including_newline,
            hard_break: line.hard_break,
            ascent: line.ascent,
            descent: line.descent,
            height: line.height,
            width: line.width,
            left: line.left,
            baseline: line.baseline,
        })
        .collect()
}

/// A block's line heights, and how to lay one of its lines out on its own.
pub struct BlockLines {
    /// Line heights by paragraph index, lead included.
    pub heights: Vec<LineHeightRun>,
    /// The paragraph's characters from `start` as a paragraph of their own; absent when lines
    /// cannot be drawn apart from the others (`leadingTrim === 'CAP_HEIGHT'`).
    pub source: Option<LineSource>,
}

/// The node a block's lines are rebuilt from (`paragraphLines`' `build`).
pub struct LineSource {
    pub node: SceneNode,
    pub options: ParagraphOptions,
    pub justified: bool,
    pub ellipsis: Option<&'static str>,
    pub lead: usize,
    pub first_line_indent: Option<f64>,
}

impl LineSource {
    /// The paragraph's characters from `start`, holding its `lines` lines up to `end`, and
    /// ending in the ellipsis when `truncated`.
    pub fn build(
        &self,
        faces: &Faces,
        start: usize,
        end: usize,
        lines: usize,
        truncated: bool,
    ) -> Result<Paragraph, String> {
        let units = self
            .node
            .text
            .value()
            .map_or_else(Vec::new, |text| text.0.clone());
        let from = start.saturating_sub(self.lead).min(units.len());
        let to = if self.justified {
            units.len()
        } else {
            end.saturating_sub(self.lead).clamp(from, units.len())
        };
        let mut line = self.node.clone();
        line.text = Field::Value(JsString(units[from..to].to_vec()));
        line.style_runs = Field::Value(slice_style_runs(
            self.node
                .style_runs
                .value()
                .map_or(&[][..], |runs| runs.as_slice()),
            from,
            to,
        ));
        let truncation = if truncated {
            Truncation {
                max_lines: Some(lines),
                ellipsis: self.ellipsis,
            }
        } else if self.justified {
            Truncation {
                max_lines: Some(lines),
                ellipsis: None,
            }
        } else {
            Truncation::default()
        };
        let mut options = self.options.clone();
        options.truncation = Some(truncation);
        options.first_line_indent = if start == 0 {
            self.first_line_indent
        } else {
            None
        };
        build(faces, &line, &options)
    }
}

/// A list item's number or bullet, laid out on its own (`TextLayoutMarker`).
pub struct TextLayoutMarker {
    pub paragraph: Paragraph,
    /// `true` for a number, `false` for a bullet.
    pub number: bool,
    /// Font size of the list's first character, which sets the marker's distance from the text.
    pub em: f64,
    /// The face the marker is set in, for its glyph outlines.
    pub face_family: String,
    pub face_style: String,
    /// Where the marker is drawn and the line of the item it marks, set by layout.
    pub x: f64,
    pub y: f64,
    pub line_number: usize,
}

impl TextLayoutMarker {
    /// `marker.paragraph.getLineMetrics().at(0)?.baseline ?? 0`.
    pub fn baseline(&self) -> f64 {
        metrics_of(&self.paragraph)
            .first()
            .map(|line| line.baseline)
            .unwrap_or(0.0)
    }

    /// The marker paragraph's shaped lines, in its own coordinates.
    pub fn shaped_lines(&mut self) -> Vec<ShapedLine> {
        paragraph_shaped_lines(&mut self.paragraph)
    }
}

/// Rebuilds a block's paragraph to show at most `max_lines` lines (`block.rebuild`).
pub struct BlockRebuild {
    pub node: SceneNode,
    pub options: ParagraphOptions,
    pub first_line_indent: f64,
    pub ellipsis: Option<&'static str>,
    pub edges: ParagraphEdges,
}

impl BlockRebuild {
    /// `blockOptions(lines)`: the block's paragraph capped to `lines` lines.
    pub fn build(&self, faces: &Faces, lines: usize) -> Result<Paragraph, String> {
        let mut options = self.options.clone();
        options.first_line_indent =
            (self.first_line_indent > 0.0).then_some(self.first_line_indent);
        options.truncation = Some(Truncation {
            max_lines: Some(lines),
            ellipsis: self.ellipsis,
        });
        options.edges = Some(self.edges);
        build(faces, &self.node, &options)
    }
}

/// One paragraph of the text.
pub struct TextLayoutBlock {
    pub paragraph: Paragraph,
    /// The first character the block holds, as an index into the text and in UTF-8 bytes.
    pub start: usize,
    pub utf8_start: usize,
    /// Characters the block holds, not counting the newline that ends it.
    pub length: usize,
    /// Indices before the text, in UTF-16 and UTF-8, and its width: a first-line indent.
    pub lead: usize,
    pub utf8_lead: usize,
    pub lead_width: f64,
    pub empty: bool,
    /// Distance of the text from the start edge: a list item's indent.
    pub inset: f64,
    pub rtl: bool,
    /// Space above the block, from the paragraph before it.
    pub space_before: f64,
    /// What placing its lines as Figma does needs; without it they stack as the paragraph's.
    pub lines: Option<BlockLines>,
    /// Rebuilds the paragraph when a narrower layout needs fewer lines (`block.rebuild`).
    pub rebuild: Option<BlockRebuild>,
    pub marker: Option<TextLayoutMarker>,
    pub x: f64,
    pub y: f64,
    pub visible: bool,
}

/// A line of the whole text, as `collectLines` gives it.
#[derive(Clone, Debug)]
pub struct LayoutLine {
    pub start_index: usize,
    pub end_index: usize,
    pub end_excluding_whitespaces: usize,
    pub end_including_newline: usize,
    pub ascent: f64,
    pub descent: f64,
    pub height: f64,
    pub width: f64,
    pub left: f64,
    pub baseline: f64,
    pub line_number: usize,
    pub is_hard_break: bool,
}

/// Lines laid out as a paragraph of their own, and where its top left goes in its block.
pub struct LinePiece {
    pub paragraph: Paragraph,
    pub x: f64,
    pub y: f64,
}

/// A line as Figma sets it: its height, and how far its baseline stands below its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBox {
    pub height: f64,
    pub ascent: f64,
}

/// Where a block's lines go when they do not stack as its paragraph has them.
#[derive(Default)]
#[expect(dead_code, reason = "no caller asks a placed block's height yet")]
pub struct BlockPlacement {
    pub height: f64,
    /// How far each line stands below where the paragraph has it.
    pub offsets: Vec<f64>,
    pub boxes: Vec<LineBox>,
    /// Paragraphs of lines that move together, drawn in place of the block's when lines move
    /// apart.
    pub pieces: Option<Vec<LinePiece>>,
}

/// A laid-out text node: its paragraphs stacked, with the lines placed as Figma places them.
pub struct TextLayout {
    pub blocks: Vec<TextLayoutBlock>,
    max_lines: Option<usize>,
    lines: Vec<LayoutLine>,
    line_offsets: Vec<usize>,
    truncated: bool,
    placements: Vec<BlockPlacement>,
    placed_height: Option<f64>,
    /// The line cap a block's paragraph was rebuilt with, when it differs from `max_lines`.
    caps: Vec<Option<usize>>,
}

impl std::fmt::Debug for TextLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextLayout")
            .field("lines", &self.lines.len())
            .field("truncated", &self.truncated)
            .finish_non_exhaustive()
    }
}

/// `linesWithinHeight`: how many laid-out line boxes fit the fixed height, keeping the first.
pub fn lines_within_height(layout: &TextLayout, height: f64) -> usize {
    let first_overflow = layout
        .lines
        .iter()
        .position(|line| line.baseline + line.descent > height);
    first_overflow.map_or(layout.lines.len().max(1), |index| index.max(1))
}

impl TextLayout {
    /// `TextLayout.ofParagraph`: the whole text as one native paragraph, not yet laid out.
    pub fn of_paragraph(paragraph: Paragraph, length: usize, lines: Option<BlockLines>) -> Self {
        TextLayout {
            blocks: vec![TextLayoutBlock {
                paragraph,
                start: 0,
                utf8_start: 0,
                length,
                lead: 0,
                utf8_lead: 0,
                lead_width: 0.0,
                empty: false,
                inset: 0.0,
                rtl: false,
                space_before: 0.0,
                lines,
                rebuild: None,
                marker: None,
                x: 0.0,
                y: 0.0,
                visible: true,
            }],
            max_lines: None,
            lines: Vec::new(),
            line_offsets: Vec::new(),
            truncated: false,
            placements: vec![BlockPlacement::default()],
            placed_height: None,
            caps: vec![None],
        }
    }

    /// A layout of blocks already composed (`buildBlocks`).
    pub fn new(blocks: Vec<TextLayoutBlock>, max_lines: Option<usize>) -> Self {
        let count = blocks.len();
        TextLayout {
            blocks,
            max_lines,
            lines: Vec::new(),
            line_offsets: Vec::new(),
            truncated: false,
            placements: (0..count).map(|_| BlockPlacement::default()).collect(),
            placed_height: None,
            caps: (0..count).map(|_| None).collect(),
        }
    }

    fn visible_indices(&self) -> Vec<usize> {
        self.blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| block.visible)
            .map(|(index, _)| index)
            .collect()
    }

    /// `layout(width)`: lays every visible block out and places its lines.
    pub fn layout(&mut self, faces: &Faces, width: f64) -> Result<(), String> {
        let mut y = 0.0;
        let mut lines = 0usize;
        self.truncated = false;
        for placement in &mut self.placements {
            *placement = BlockPlacement::default();
        }
        self.placed_height = None;
        for index in 0..self.blocks.len() {
            let remaining = self
                .max_lines
                .map_or(f64::INFINITY, |max| max as f64 - lines as f64);
            if remaining <= 0.0 {
                self.blocks[index].visible = false;
                self.truncated = true;
                continue;
            }
            self.blocks[index].visible = true;
            let block_width = (width - self.blocks[index].inset).max(1.0);
            self.blocks[index].paragraph.layout(block_width as f32);
            // A block capped for a narrower layout gets its lines back when there is room for
            // them.
            let cap = self.caps[index]
                .or(self.max_lines)
                .map_or(f64::INFINITY, |max| max as f64);
            let overflows = metrics_of(&self.blocks[index].paragraph).len() as f64 > remaining;
            let clipped = cap < remaining && self.blocks[index].paragraph.did_exceed_max_lines();
            if (overflows || clipped)
                && let Some(rebuild) = &self.blocks[index].rebuild
            {
                let rebuilt = rebuild.build(faces, remaining as usize)?;
                self.blocks[index].paragraph = rebuilt;
                self.caps[index] = Some(remaining as usize);
                self.blocks[index].paragraph.layout(block_width as f32);
            }
            if self.blocks[index].paragraph.did_exceed_max_lines() {
                self.truncated = true;
            }
            if index > 0 {
                y += self.blocks[index].space_before;
            }
            self.blocks[index].x = if self.blocks[index].rtl {
                0.0
            } else {
                self.blocks[index].inset
            };
            self.blocks[index].y = y;
            y += f64::from(self.blocks[index].paragraph.height());
            lines += metrics_of(&self.blocks[index].paragraph).len();
        }
        if let Some(height) = self.place_lines(faces, width)? {
            self.placed_height = Some(height);
        }
        for index in self.visible_indices() {
            self.place_marker(index);
        }
        self.mark_marker_lines();
        self.collect_lines();
        Ok(())
    }

    /// `placeMarker`: a bullet centres on the middle of the indent; a number ends a third of an
    /// em before the text, so numbers of any width line up on their periods.
    fn place_marker(&mut self, index: usize) {
        let block = &mut self.blocks[index];
        let Some(marker) = block.marker.as_mut() else {
            return;
        };
        let first = metrics_of(&block.paragraph).first().cloned();
        let marker_baseline = metrics_of(&marker.paragraph)
            .first()
            .map(|line| line.baseline);
        let Some(first) = first else {
            return;
        };
        let width = f64::from(marker.paragraph.longest_line());
        if block.rtl {
            let start = block.x + first.left + first.width;
            marker.x = if marker.number {
                start + marker.em / 3.0
            } else {
                start + marker.em * 0.75 - width / 2.0
            };
        } else {
            let start = block.x + first.left;
            marker.x = if marker.number {
                start - marker.em / 3.0 - width
            } else {
                start - marker.em * 0.75 - width / 2.0
            };
        }
        marker.y = block.y + first.baseline - marker_baseline.unwrap_or(0.0);
    }

    /// `placeLines`: places the blocks' lines as Figma does, keeping the paragraphs' placement
    /// otherwise. Returns the text's own height when it placed them.
    fn place_lines(&mut self, faces: &Faces, width: f64) -> Result<Option<f64>, String> {
        let visible = self.visible_indices();
        let metrics: Vec<Vec<MetricLine>> = visible
            .iter()
            .map(|&index| metrics_of(&self.blocks[index].paragraph))
            .collect();
        let Some((placed, height)) =
            place_lines(faces, &mut self.blocks, &visible, &metrics, width)?
        else {
            return Ok(None);
        };
        for ((block_y, placement), index) in placed.into_iter().zip(visible.iter()) {
            self.blocks[*index].y = block_y;
            self.placements[*index] = placement;
        }
        Ok(Some(height))
    }

    fn line_offset(&self, block: usize, index: usize) -> f64 {
        self.placements[block]
            .offsets
            .get(index)
            .copied()
            .unwrap_or(0.0)
    }

    /// `collectLines` assigning each marker the line its block starts at.
    fn mark_marker_lines(&mut self) {
        let mut line = 0usize;
        for index in self.visible_indices() {
            let block = &mut self.blocks[index];
            if let Some(marker) = block.marker.as_mut() {
                marker.line_number = line;
            }
            line += metrics_of(&block.paragraph).len();
        }
    }

    /// The visible list markers, where layout placed them: their line number and block index.
    pub fn marker_indices(&self) -> Vec<(usize, usize)> {
        self.visible_indices()
            .into_iter()
            .filter_map(|index| {
                let marker = self.blocks[index].marker.as_ref()?;
                Some((marker.line_number, index))
            })
            .collect()
    }

    /// The marker of block `index`.
    pub fn marker_mut(&mut self, index: usize) -> Option<&mut TextLayoutMarker> {
        self.blocks.get_mut(index)?.marker.as_mut()
    }

    fn collect_lines(&mut self) {
        self.lines.clear();
        self.line_offsets.clear();
        let visible = self.visible_indices();
        for (block_index, &index) in visible.iter().enumerate() {
            self.line_offsets.push(self.lines.len());
            let block = &self.blocks[index];
            let metrics = metrics_of(&block.paragraph);
            let boxes = self.placements[index].boxes.clone();
            let block_end = block.start + block.length;
            let mut previous_end = block.start;
            for (line_index, line) in metrics.iter().enumerate() {
                let last_of_block = line_index + 1 == metrics.len();
                let ends_at_newline = last_of_block && block_index + 1 < visible.len();
                let indent = if line_index == 0 {
                    block.lead_width
                } else {
                    0.0
                };
                let box_ = boxes.get(line_index).copied();
                let to_text = |offset: usize| {
                    block.start + offset.saturating_sub(block.lead).min(block.length)
                };
                let start_index = previous_end.max(to_text(line.start_index));
                let end_including_newline = if ends_at_newline {
                    block_end + 1
                } else {
                    to_text(line.end_including_newline)
                };
                previous_end = end_including_newline;
                self.lines.push(LayoutLine {
                    start_index,
                    end_index: start_index.max(to_text(line.end_index)),
                    end_excluding_whitespaces: start_index
                        .max(to_text(line.end_excluding_whitespaces)),
                    end_including_newline,
                    ascent: box_.map_or(line.ascent, |b| b.ascent),
                    descent: box_.map_or(line.descent, |b| b.height - b.ascent),
                    height: box_.map_or(line.height, |b| b.height),
                    width: if block.empty {
                        0.0
                    } else {
                        line.width - indent
                    },
                    left: line.left + block.x + if block.rtl { 0.0 } else { indent },
                    baseline: line.baseline + block.y + self.line_offset(index, line_index),
                    line_number: self.lines.len(),
                    is_hard_break: ends_at_newline || line.hard_break,
                });
            }
        }
    }

    /// `getHeight`.
    pub fn height(&self) -> f64 {
        if let Some(placed) = self.placed_height {
            return placed;
        }
        self.visible_indices().last().map_or(0.0, |index| {
            let block = &self.blocks[*index];
            block.y + f64::from(block.paragraph.height())
        })
    }

    /// `getLongestLine`.
    pub fn longest_line(&self) -> f64 {
        let mut longest: f64 = 0.0;
        for index in self.visible_indices() {
            let block = &self.blocks[index];
            if block.empty {
                continue;
            }
            longest = longest.max(block.inset + f64::from(block.paragraph.longest_line()));
        }
        longest
    }

    /// `didExceedMaxLines`.
    pub fn did_exceed_max_lines(&self) -> bool {
        self.truncated
    }

    /// `getMetricLine`.
    pub fn lines(&self) -> &[LayoutLine] {
        self.lines.as_slice()
    }

    /// `TextLayout.draw` (`layout/index.ts`): each visible block's paragraph where the layout
    /// placed it, or the pieces of lines that moved apart, then its marker.
    pub fn draw(&self, canvas: &Canvas, x: f64, y: f64) {
        for (block, placement) in self.blocks.iter().zip(&self.placements) {
            if !block.visible {
                continue;
            }
            if let Some(pieces) = &placement.pieces {
                for piece in pieces {
                    piece.paragraph.paint(
                        canvas,
                        Point::new(
                            (x + block.x + piece.x) as f32,
                            (y + block.y + piece.y) as f32,
                        ),
                    );
                }
            } else {
                block.paragraph.paint(
                    canvas,
                    Point::new((block.x + x) as f32, (block.y + y) as f32),
                );
            }
            if let Some(marker) = &block.marker {
                marker.paragraph.paint(
                    canvas,
                    Point::new((marker.x + x) as f32, (marker.y + y) as f32),
                );
            }
        }
    }

    /// `getLineNumberAt`.
    pub fn line_number_at(&self, index: usize) -> i64 {
        let visible = self.visible_indices();
        for (order, &index_of_block) in visible.iter().enumerate() {
            let block = &self.blocks[index_of_block];
            if index > block.start + block.length {
                continue;
            }
            let local = if block.empty {
                0
            } else {
                block
                    .paragraph
                    .get_line_number_at(index - block.start + block.lead)
                    .map_or(-1, |line| line as i64)
            };
            if local < 0 {
                if order + 1 == visible.len() {
                    return local;
                }
                return (self.line_offsets[order] + metrics_of(&block.paragraph).len() - 1) as i64;
            }
            return self.line_offsets[order] as i64 + local;
        }
        -1
    }

    /// `getRectsForRange`: the glyph boxes of `[start, end)` in whole-text coordinates.
    pub fn rects_for_range(&self, start: usize, end: usize) -> Vec<Rect> {
        let mut rects = Vec::new();
        for index in self.visible_indices() {
            let block = &self.blocks[index];
            if block.empty {
                continue;
            }
            let from = start.max(block.start);
            let to = end.min(block.start + block.length);
            if to <= from {
                continue;
            }
            let local = block.paragraph.get_rects_for_range(
                from - block.start + block.lead..to - block.start + block.lead,
                RectHeightStyle::Tight,
                RectWidthStyle::Tight,
            );
            for text_box in local {
                let rect = text_box.rect;
                let mid = (f64::from(rect.top()) + f64::from(rect.bottom())) / 2.0;
                let placement = &self.placements[index];
                let offset = block
                    .paragraph
                    .get_line_metrics()
                    .iter()
                    .enumerate()
                    .find(|(_, line)| mid < line.baseline + line.descent)
                    .and_then(|(line_index, _)| placement.offsets.get(line_index))
                    .copied()
                    .unwrap_or(0.0);
                rects.push(Rect::new(
                    rect.left() + block.x as f32,
                    rect.top() + (block.y + offset) as f32,
                    rect.right() + block.x as f32,
                    rect.bottom() + (block.y + offset) as f32,
                ));
            }
        }
        rects
    }

    /// `getShapedLines()`: the runs of each line in whole-text coordinates, one per line; an
    /// empty line, which shaping leaves out, has no runs and starts where the line before ends.
    pub fn shaped_lines(&mut self) -> Vec<ShapedLine> {
        let visible = self.visible_indices();
        let mut shaped: Vec<ShapedLine> = Vec::new();
        for index in visible {
            let metrics = metrics_of(&self.blocks[index].paragraph);
            let by_line = shaped_lines_by_line(&mut self.blocks[index].paragraph);
            let block_y = self.blocks[index].y;
            let block_x = self.blocks[index].x;
            let utf8_start = self.blocks[index].utf8_start;
            let empty = self.blocks[index].empty;
            for (line_index, line) in by_line.into_iter().enumerate() {
                let line_y = block_y + self.line_offset(index, line_index);
                let Some(line) = line else {
                    let Some(metric_line) = metrics.get(line_index) else {
                        continue;
                    };
                    let start = shaped
                        .last()
                        .map_or(utf8_start, |previous| previous.text_range_last);
                    shaped.push(ShapedLine {
                        text_range_first: start,
                        text_range_last: start,
                        top: metric_line.baseline - metric_line.ascent + line_y,
                        bottom: metric_line.baseline + metric_line.descent + line_y,
                        baseline: metric_line.baseline + line_y,
                        runs: Vec::new(),
                    });
                    continue;
                };
                shaped.push(ShapedLine {
                    text_range_first: self.to_utf8(index, line.text_range_first),
                    text_range_last: self.to_utf8(index, line.text_range_last),
                    top: line.top + line_y,
                    bottom: line.bottom + line_y,
                    baseline: line.baseline + line_y,
                    runs: if empty {
                        Vec::new()
                    } else {
                        line.runs
                            .into_iter()
                            .map(|run| {
                                let positions = run
                                    .positions
                                    .iter()
                                    .enumerate()
                                    .map(|(position, value)| {
                                        value + if position % 2 == 0 { block_x } else { line_y }
                                    })
                                    .collect();
                                ShapedRun {
                                    glyphs: run.glyphs,
                                    positions,
                                    advance_x: run.advance_x,
                                    advance_y: run.advance_y,
                                    size: run.size,
                                    font_family: run.font_family,
                                    utf8_starts: run
                                        .utf8_starts
                                        .into_iter()
                                        .map(|offset| self.to_utf8(index, offset))
                                        .collect(),
                                }
                            })
                            .collect()
                    },
                });
            }
        }
        shaped
    }

    fn to_utf8(&self, block: usize, offset: usize) -> usize {
        let block = &self.blocks[block];
        if block.empty {
            return block.utf8_start;
        }
        block.utf8_start + offset.saturating_sub(block.utf8_lead)
    }

    /// Drops the paragraphs the layout holds.
    pub fn delete(&mut self) {
        self.blocks.clear();
    }
}

/// `shapedLinesByLine`: each shaped line goes to the line whose baseline is nearest its own.
pub fn shaped_lines_by_line(paragraph: &mut Paragraph) -> Vec<Option<ShapedLine>> {
    let lines = metrics_of(paragraph);
    let shaped_lines = paragraph_shaped_lines(paragraph);
    let mut by_line: Vec<Option<ShapedLine>> = (0..lines.len()).map(|_| None).collect();
    for shaped in shaped_lines {
        let mut nearest = 0usize;
        for (index, line) in lines.iter().enumerate() {
            let distance = (line.baseline - shaped.baseline).abs();
            let best = (lines[nearest].baseline - shaped.baseline).abs();
            if distance < best {
                nearest = index;
            }
        }
        if let Some(slot) = by_line.get_mut(nearest) {
            *slot = Some(shaped);
        }
    }
    by_line
}

/// One shaped line inside a paragraph, before its block places it.
pub fn paragraph_shaped_lines(paragraph: &mut Paragraph) -> Vec<ShapedLine> {
    let mut runs: Vec<(usize, ShapedRun)> = Vec::new();
    paragraph.visit(|line_index, info| {
        let Some(info) = info else { return };
        let origin = info.origin();
        // CanvasKit's positions carry one more entry than glyphs: the run's end pen, which
        // `TextLayout` shifts by the block's x like every other position.
        let mut positions = Vec::with_capacity((info.positions().len() + 1) * 2);
        for point in info.positions() {
            positions.push(f64::from(point.x + origin.x));
            positions.push(f64::from(point.y + origin.y));
        }
        let end_y = positions
            .last()
            .copied()
            .unwrap_or_else(|| f64::from(origin.y));
        positions.push(f64::from(info.advance_x()));
        positions.push(end_y);
        runs.push((
            line_index,
            ShapedRun {
                glyphs: info.glyphs().to_vec(),
                positions,
                advance_x: f64::from(info.advance_x()),
                advance_y: 0.0,
                size: f64::from(info.font().size()),
                font_family: info.font().typeface().family_name(),
                utf8_starts: info
                    .utf8_starts()
                    .iter()
                    .map(|offset| *offset as usize)
                    .collect(),
            },
        ));
    });
    let metrics = metrics_of(paragraph);
    let mut shaped: Vec<ShapedLine> = Vec::new();
    for (line_index, run) in runs {
        let Some(line) = metrics.get(line_index) else {
            continue;
        };
        let first = run.utf8_starts.first().copied().unwrap_or(0);
        let last = run.utf8_starts.last().copied().unwrap_or(0);
        match shaped.last_mut() {
            Some(previous) if previous.baseline == line.baseline => {
                previous.text_range_last = previous.text_range_last.max(last);
                previous.runs.push(run);
            }
            _ => shaped.push(ShapedLine {
                text_range_first: first,
                text_range_last: last,
                top: line.baseline - line.ascent,
                bottom: line.baseline + line.descent,
                baseline: line.baseline,
                runs: vec![run],
            }),
        }
    }
    shaped
}

/// `firstGlyph`: where a shaped line's first glyph stands.
fn first_glyph(line: Option<&ShapedLine>) -> Option<(f64, f64)> {
    let run = line?.runs.iter().find(|run| !run.glyphs.is_empty())?;
    let x = *run.positions.first()?;
    let y = *run.positions.get(1)?;
    Some((x, y))
}

/// `allSame`: whether all values are the same to within the placement precision.
pub fn all_same(values: impl IntoIterator<Item = f64>) -> bool {
    let mut iterator = values.into_iter();
    let Some(first) = iterator.next() else {
        return true;
    };
    iterator.all(|value| (value - first).abs() < LINE_EPSILON)
}

/// `lineAt`: the line a point `y` of the paragraph falls on, or the last past them all.
fn line_at(lines: &[MetricLine], y: f64) -> Option<&MetricLine> {
    lines
        .iter()
        .find(|line| y < line.baseline + line.descent)
        .or_else(|| lines.last())
}

/// `figmaLineBox`: a line's box as Figma sets it, from the tallest line height on it.
pub fn figma_line_box(
    paragraph: &Paragraph,
    line: &MetricLine,
    runs: &[LineHeightRun],
    lines: &[MetricLine],
) -> Option<LineBox> {
    let start = line.start_index;
    let end = line.end_index.max(start + 1);
    let mut height: f64 = 0.0;
    let mut natural: f64 = 0.0;
    let mut ascent: f64 = 0.0;
    for run in runs {
        let from = start.max(run.start);
        let to = end.min(run.end);
        if to <= from {
            continue;
        }
        let rects =
            paragraph.get_rects_for_range(from..to, RectHeightStyle::Tight, RectWidthStyle::Tight);
        for text_box in rects {
            let rect = text_box.rect;
            let run_natural = metric(f64::from(rect.bottom() - rect.top()));
            // A first-line indent is a placeholder with no height.
            if run_natural <= 0.0 {
                continue;
            }
            height = height.max(run.line_height.unwrap_or_else(|| run_natural.round()));
            if run_natural > natural {
                natural = run_natural;
                ascent = metric(
                    line_at(lines, f64::from(rect.top() + rect.bottom()) / 2.0)?.baseline
                        - f64::from(rect.top()),
                );
            }
        }
    }
    if natural == 0.0 {
        return None;
    }
    Some(LineBox {
        height,
        ascent: (height - natural) / 2.0 + ascent,
    })
}

/// `pieceShift`: how far glyphs a piece draws must move to land where the block's lines have
/// them, and how many lines it agrees on.
fn piece_shift(
    shaped: &[Option<ShapedLine>],
    own: &[Option<ShapedLine>],
) -> Option<(f64, f64, usize)> {
    let mut shift: Option<(f64, f64)> = None;
    for (index, line) in own.iter().enumerate() {
        let glyph = first_glyph(shaped.get(index).and_then(Option::as_ref));
        let own_glyph = first_glyph(line.as_ref());
        let (Some(glyph), Some(own_glyph)) = (glyph, own_glyph) else {
            continue;
        };
        let x = glyph.0 - own_glyph.0;
        let y = glyph.1 - own_glyph.1;
        match shift {
            None => shift = Some((x, y)),
            Some((shift_x, shift_y)) => {
                if !all_same([shift_x, x]) || !all_same([shift_y, y]) {
                    return shift.map(|(x, y)| (x, y, index));
                }
            }
        }
    }
    shift.map(|(x, y)| (x, y, own.len()))
}

/// `buildPieces`: the block's lines as paragraphs of their own, one for each run of lines that
/// move by the same offset, or one per line when not `grouped`.
fn build_pieces(
    faces: &Faces,
    block: &mut TextLayoutBlock,
    width: f64,
    offsets: &[f64],
    grouped: bool,
) -> Result<Option<Vec<LinePiece>>, String> {
    let Some(source) = block.lines.as_ref().and_then(|lines| lines.source.as_ref()) else {
        return Ok(None);
    };
    let metrics = metrics_of(&block.paragraph);
    let shaped = shaped_lines_by_line(&mut block.paragraph);
    let truncated = block.paragraph.did_exceed_max_lines();
    let text_end = block.lead + block.length;
    let mut pieces: Vec<LinePiece> = Vec::new();
    let mut from = 0usize;
    while from < metrics.len() {
        let mut to = from + 1;
        if grouped {
            while to < metrics.len() && all_same([offsets[from], offsets[to]]) {
                to += 1;
            }
        }
        let start = metrics[from].start_index;
        let end = if to == metrics.len() {
            text_end
        } else {
            metrics[to - 1].end_index
        };
        if end <= start {
            from = to;
            continue;
        }
        let count = to - from;
        let mut piece = source.build(faces, start, end, count, to == metrics.len() && truncated)?;
        piece.layout((width - block.inset).max(1.0) as f32);
        let own = if metrics_of(&piece).len() == count {
            Some(shaped_lines_by_line(&mut piece))
        } else {
            None
        };
        let shift = own
            .as_ref()
            .and_then(|own| piece_shift(&shaped[from..to], own));
        let Some((x, y, agrees)) = shift else {
            return if grouped {
                build_pieces(faces, block, width, offsets, false)
            } else {
                Ok(None)
            };
        };
        if agrees < count {
            return if grouped {
                build_pieces(faces, block, width, offsets, false)
            } else {
                Ok(None)
            };
        }
        pieces.push(LinePiece {
            paragraph: piece,
            x,
            y: y + offsets[from],
        });
        from = to;
    }
    Ok(Some(pieces))
}

/// `placeLines`: where each block's lines go, the text's height, or `None` when the paragraph's
/// placement stays.
#[expect(
    clippy::type_complexity,
    reason = "the TS returns each block's y with its placement, and the text's height"
)]
fn place_lines(
    faces: &Faces,
    blocks: &mut [TextLayoutBlock],
    visible: &[usize],
    metrics: &[Vec<MetricLine>],
    width: f64,
) -> Result<Option<(Vec<(f64, BlockPlacement)>, f64)>, String> {
    let total: usize = metrics.iter().map(Vec::len).sum();
    // A single line has none to be spaced from.
    if total < 2 {
        return Ok(None);
    }
    let mut boxes: Vec<Vec<LineBox>> = Vec::with_capacity(visible.len());
    for (order, &index) in visible.iter().enumerate() {
        let heights = match blocks[index].lines.as_ref() {
            Some(lines) => &lines.heights,
            None => return Ok(None),
        };
        let mut block_boxes = Vec::with_capacity(metrics[order].len());
        for line in &metrics[order] {
            match figma_line_box(&blocks[index].paragraph, line, heights, &metrics[order]) {
                Some(box_) => block_boxes.push(box_),
                None => return Ok(None),
            }
        }
        boxes.push(block_boxes);
    }
    let all: Vec<LineBox> = boxes.iter().flatten().copied().collect();
    let Some(first) = all.first().copied() else {
        return Ok(None);
    };
    // A paragraph steps lines by whole pixels, so lines alike at a whole-pixel height already
    // stand where Figma puts them.
    let alike = all_same(all.iter().map(|b| b.height)) && all_same(all.iter().map(|b| b.ascent));
    if alike && all_same([first.height, first.height.round()]) {
        return Ok(None);
    }
    let start = first.ascent.round();
    let mut below = 0.0f64;
    let mut baselines: Vec<Vec<f64>> = Vec::with_capacity(visible.len());
    for (order, block_boxes) in boxes.iter().enumerate() {
        let mut block_baselines = Vec::with_capacity(block_boxes.len());
        for (line, box_) in block_boxes.iter().enumerate() {
            if order > 0 || line > 0 {
                below += box_.height
                    + if line == 0 {
                        blocks[visible[order]].space_before
                    } else {
                        0.0
                    };
            }
            block_baselines.push(first.ascent + (first.ascent + below).round() - start);
        }
        baselines.push(block_baselines);
    }
    let height = match (all.first(), all.last()) {
        (Some(first), Some(last)) => first.ascent - last.ascent + below + last.height,
        _ => return Ok(None),
    };
    let mut placed: Vec<(f64, BlockPlacement)> = Vec::with_capacity(visible.len());
    for (order, &index) in visible.iter().enumerate() {
        let lines = &metrics[order];
        let block_boxes = &boxes[order];
        let block_baselines = &baselines[order];
        let (Some(last_box), Some(first_line), Some(first_baseline)) =
            (block_boxes.last(), lines.first(), block_baselines.first())
        else {
            return Ok(None);
        };
        let y = first_baseline - first_line.baseline;
        let offsets: Vec<f64> = lines
            .iter()
            .zip(block_baselines)
            .map(|(line, baseline)| baseline - y - line.baseline)
            .collect();
        let apart = !all_same(offsets.iter().copied());
        let pieces = if apart {
            build_pieces(faces, &mut blocks[index], width, &offsets, true)?
        } else {
            None
        };
        // Lines that cannot be drawn apart keep the paragraph's placement, and so does the text.
        if apart && pieces.is_none() {
            return Ok(None);
        }
        placed.push((
            y,
            BlockPlacement {
                height: block_baselines[block_baselines.len() - 1] - last_box.ascent
                    + last_box.height
                    - y,
                offsets,
                boxes: block_boxes.clone(),
                pieces,
            },
        ));
    }
    Ok(Some((placed, height)))
}

#[cfg(test)]
mod tests {
    use super::paragraph_shaped_lines;
    use crate::fonts::Faces;
    use crate::paragraph::{ParagraphOptions, build};
    use scene_graph::types::{Field, JsString, NodeType, SceneNode};

    #[test]
    fn shaped_runs_end_with_the_run_pen_position() {
        let faces = Faces::new().expect("bundled fonts load");
        let node = SceneNode {
            type_: Field::Value(NodeType::Text),
            text: Field::Value(JsString::from("Hello world")),
            font_family: Field::Value(JsString::from("Inter")),
            font_size: Field::Value(16.0),
            width: Field::Value(400.0),
            height: Field::Value(50.0),
            ..SceneNode::default()
        };
        let mut paragraph =
            build(&faces, &node, &ParagraphOptions::default()).expect("a paragraph");
        paragraph.layout(400.0);
        let lines = paragraph_shaped_lines(&mut paragraph);
        assert!(!lines.is_empty());
        for line in &lines {
            for run in &line.runs {
                assert!(!run.glyphs.is_empty());
                assert_eq!(
                    run.positions.len(),
                    (run.glyphs.len() + 1) * 2,
                    "every glyph has a next pen position and the run ends with its end pen"
                );
            }
        }
    }
}
