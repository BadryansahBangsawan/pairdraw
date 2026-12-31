//! A message with a heading, a quote, a code block, a table or a task, taken apart for the window:
//! the web app draws these with its Markdown renderer, and `StyledText` knows none of them.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Words; `marker` is the bullet or number of a list's item.
    Words,
    /// Its level, from 1.
    Heading(u8),
    Code,
    /// A table's row; the first is its head.
    Row {
        head: bool,
    },
    /// An item of a task list, done or not.
    Task(bool),
    Rule,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub kind: Kind,
    /// How many quotes it stands in.
    pub quote: usize,
    /// How many lists it stands in.
    pub indent: usize,
    pub marker: String,
    /// Inline Markdown, or the lines of a code block.
    pub text: String,
    pub cells: Vec<String>,
}

#[derive(Default)]
struct Reading {
    parts: Vec<Part>,
    quote: usize,
    /// The next number of each open list; `None` for bullets.
    lists: Vec<Option<u64>>,
    /// The inline Markdown read and not yet a part.
    words: Option<Range<usize>>,
    marker: String,
    task: Option<bool>,
    cells: Vec<String>,
    heading: Option<u8>,
    code: Option<String>,
    cell: bool,
}

impl Reading {
    fn inline(&mut self, range: Range<usize>) {
        self.words = Some(match self.words.take() {
            Some(had) => had.start.min(range.start)..had.end.max(range.end),
            None => range,
        });
    }

    /// The inline source without the quote marks and indents of its further lines.
    fn source(&mut self, text: &str) -> String {
        let source = (self.words.take()).and_then(|range| text.get(range));
        let quoted = self.quote > 0;
        let lines = source.unwrap_or_default().lines().enumerate();
        let lines: Vec<&str> = lines
            .map(|(at, line)| match at {
                0 => line,
                _ => line.trim_start_matches(|c: char| c.is_whitespace() || (quoted && c == '>')),
            })
            .collect();
        lines.join("\n").trim_end().to_owned()
    }

    fn push(&mut self, kind: Kind, text: String, cells: Vec<String>) {
        self.parts.push(Part {
            kind,
            quote: self.quote,
            indent: self.lists.len().saturating_sub(1),
            marker: std::mem::take(&mut self.marker),
            text,
            cells,
        });
    }

    /// Makes a part of the words read, where a block begins or ends.
    fn flush(&mut self, text: &str) {
        if self.words.is_none() {
            return;
        }
        let words = self.source(text);
        let kind = self.task.take().map_or(Kind::Words, Kind::Task);
        self.push(kind, words, Vec::new());
    }
}

/// `None` for a message of paragraphs and lists alone, which is drawn as it is.
pub(super) fn parts(text: &str) -> Option<Vec<Part>> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
    let options = options | Options::ENABLE_STRIKETHROUGH;
    let mut at = Reading::default();
    let mut rich = false;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough)
            | Event::Start(Tag::Link { .. } | Tag::Image { .. })
            | Event::Code(_)
            | Event::Html(_)
            | Event::InlineHtml(_)
            | Event::SoftBreak
            | Event::HardBreak => at.inline(range),
            Event::Text(words) => match &mut at.code {
                Some(code) => code.push_str(&words),
                None => at.inline(range),
            },
            Event::TaskListMarker(done) => {
                rich = true;
                at.task = Some(done);
                at.marker.clear();
            }
            Event::End(
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Image,
            ) => {}
            Event::Start(tag) => {
                at.flush(text);
                match tag {
                    Tag::Heading { level, .. } => {
                        rich = true;
                        at.heading = Some(level as u8);
                    }
                    Tag::BlockQuote(_) => {
                        rich = true;
                        at.quote += 1;
                    }
                    Tag::CodeBlock(_) => {
                        rich = true;
                        at.code = Some(String::new());
                    }
                    Tag::Table(_) => rich = true,
                    Tag::TableCell => at.cell = true,
                    Tag::List(first) => at.lists.push(first),
                    Tag::Item => {
                        at.marker = match at.lists.last_mut() {
                            Some(Some(number)) => {
                                *number = number.saturating_add(1);
                                format!("{}.", number.saturating_sub(1))
                            }
                            _ => "•".to_owned(),
                        };
                    }
                    _ => {}
                }
            }
            Event::End(end) => match end {
                TagEnd::Heading(_) => {
                    let words = at.source(text);
                    let level = at.heading.take().unwrap_or(1);
                    at.push(Kind::Heading(level), words, Vec::new());
                }
                TagEnd::CodeBlock => {
                    let code = at.code.take().unwrap_or_default();
                    at.push(
                        Kind::Code,
                        code.trim_end_matches('\n').to_owned(),
                        Vec::new(),
                    );
                }
                TagEnd::TableCell => {
                    let cell = at.source(text);
                    at.cells.push(cell);
                    at.cell = false;
                }
                TagEnd::TableHead | TagEnd::TableRow => {
                    let cells = std::mem::take(&mut at.cells);
                    let head = end == TagEnd::TableHead;
                    at.push(Kind::Row { head }, String::new(), cells);
                }
                TagEnd::BlockQuote(_) => {
                    at.flush(text);
                    at.quote = at.quote.saturating_sub(1);
                }
                TagEnd::List(_) => {
                    at.flush(text);
                    at.lists.pop();
                }
                _ => at.flush(text),
            },
            Event::Rule => {
                at.flush(text);
                at.push(Kind::Rule, String::new(), Vec::new());
            }
            _ => {}
        }
    }
    at.flush(text);
    rich.then_some(at.parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> Vec<(Kind, usize, String, String)> {
        (parts(text).expect("parts").into_iter())
            .map(|part| {
                let text = match part.kind {
                    Kind::Row { .. } => part.cells.join("|"),
                    _ => part.text,
                };
                (part.kind, part.quote, part.marker, text)
            })
            .collect()
    }

    #[test]
    fn the_blocks_of_a_message_come_apart() {
        let none = String::new;
        assert_eq!(
            shown(
                "## Plan\n\n> one **two**\n> three\n\n```\n# code\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |"
            ),
            [
                (Kind::Heading(2), 0, none(), "Plan".to_owned()),
                (Kind::Words, 1, none(), "one **two**\nthree".to_owned()),
                (Kind::Code, 0, none(), "# code".to_owned()),
                (Kind::Row { head: true }, 0, none(), "a|b".to_owned()),
                (Kind::Row { head: false }, 0, none(), "1|2".to_owned()),
            ]
        );
        assert_eq!(
            shown("- [x] done\n- [ ] not yet\n- plain"),
            [
                (Kind::Task(true), 0, none(), "done".to_owned()),
                (Kind::Task(false), 0, none(), "not yet".to_owned()),
                (Kind::Words, 0, "•".to_owned(), "plain".to_owned()),
            ]
        );
        for words in ["Just words.", "- a\n- b", "1. a\n\n2. b", "5 > 3"] {
            assert_eq!(parts(words), None, "{words}");
        }
    }
}
