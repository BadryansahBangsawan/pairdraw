//! The code view of the Code panel: colours, wrapped lines and selection over the generated code
//! (`components/code-editor`, `theme/code/editor.ts`), and the components and icon packages it
//! offers (`app/code/{generated,icons}.ts`).

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use dom_css_components::icons::{icon_packages_for, is_icon_package};
use scene_graph::scene::Graph;
use scene_graph::types::JsString;
use slint::ComponentHandle as _;

use super::panels::sync_rows;
use super::{Shell, ToastTone, text_or};
use crate::{Code, CodeBandData, CodeNumberData, CodeRunData, MainWindow, Panels};

/// `useLocalStorage('pairdraw:code-icon-package')`.
const ICON_PACKAGE_KEY: &str = "pairdraw:code-icon-package";
const LINE_HEIGHT: f32 = 19.8;
/// Lines drawn beyond the view on either side, so a scroll shows no gap.
const MARGIN: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Keyword,
    Tag,
    Text,
    Number,
    Comment,
    Punctuation,
}

// -- colours --------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    Script,
    Markup,
}

const KEYWORDS: [&str; 45] = [
    "abstract",
    "as",
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "declare",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "finally",
    "for",
    "from",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "keyof",
    "let",
    "new",
    "null",
    "of",
    "readonly",
    "return",
    "satisfies",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "type",
    "typeof",
    "var",
];
const BUILT_IN_TYPES: [&str; 8] = [
    "string",
    "number",
    "boolean",
    "void",
    "unknown",
    "any",
    "never",
    "undefined",
];

/// Where the reader of a script is, for the parts JSX nests.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Code, with the braces open in it.
    Script(usize),
    /// Between `<` and `>`; whether the tag closes an element, and whether its name is read.
    Tag { closing: bool, named: bool },
    /// The text between an element's tags.
    Children,
}

struct Reader<'a> {
    code: &'a [char],
    at: usize,
    spans: Vec<(Range<usize>, Kind)>,
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || matches!(letter, '_' | '$')
}

impl Reader<'_> {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.code.get(self.at + ahead).copied()
    }

    fn starts(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(index, letter)| self.peek(index) == Some(letter))
    }

    /// Reads `length` characters as one kind.
    fn take(&mut self, length: usize, kind: Kind) {
        let end = (self.at + length).min(self.code.len());
        if kind != Kind::Plain && end > self.at {
            self.spans.push((self.at..end, kind));
        }
        self.at = end;
    }

    /// The characters up to and with `end`, or the rest.
    fn until(&self, end: &str, from: usize) -> usize {
        let end: Vec<char> = end.chars().collect();
        let mut at = self.at + from;
        while at < self.code.len() {
            if self.code[at..].starts_with(&end) {
                return at + end.len() - self.at;
            }
            at += 1;
        }
        self.code.len() - self.at
    }

    /// A string that starts here, its escapes read over; only a template goes over lines.
    fn string(&self) -> usize {
        let quote = self.peek(0);
        let mut length = 1;
        while let Some(letter) = self.peek(length) {
            if letter == '\\' {
                length += 2;
                continue;
            }
            if letter == '\n' && quote != Some('`') {
                return length;
            }
            length += 1;
            if Some(letter) == quote {
                break;
            }
        }
        length
    }

    fn run(&self, wanted: impl Fn(char) -> bool) -> usize {
        self.code[self.at..]
            .iter()
            .take_while(|letter| wanted(**letter))
            .count()
    }

    fn word(&self, length: usize) -> String {
        self.code[self.at..(self.at + length).min(self.code.len())]
            .iter()
            .collect()
    }

    /// The last character read that is no space.
    fn before(&self) -> Option<char> {
        self.code[..self.at]
            .iter()
            .rev()
            .find(|letter| !letter.is_whitespace())
            .copied()
    }

    fn word_before(&self) -> String {
        let read = &self.code[..self.at];
        let end = read
            .iter()
            .rposition(|letter| !letter.is_whitespace())
            .map_or(0, |at| at + 1);
        let start = read[..end]
            .iter()
            .rposition(|letter| !is_word(*letter))
            .map_or(0, |at| at + 1);
        read[start..end].iter().collect()
    }

    fn line_starts(&self) -> bool {
        self.at == 0 || self.code[self.at - 1] == '\n'
    }

    /// Whether `<` opens an element here rather than comparing or taking type arguments.
    fn opens_element(&self) -> bool {
        let named = self
            .peek(1)
            .is_some_and(|next| next.is_alphabetic() || matches!(next, '>' | '/' | '_'));
        let value = self
            .before()
            .is_some_and(|last| is_word(last) || matches!(last, ')' | ']'));
        named && (!value || self.word_before() == "return")
    }

    fn script(&mut self, end: Option<&str>) {
        let mut places = vec![Place::Script(0)];
        while let Some(letter) = self.peek(0) {
            if end.is_some_and(|end| self.starts(end)) {
                return;
            }
            let place = places.last().copied().unwrap_or(Place::Script(0));
            match place {
                Place::Children => match letter {
                    '<' => self.open_tag(&mut places),
                    '{' => {
                        self.take(1, Kind::Punctuation);
                        places.push(Place::Script(0));
                    }
                    _ => self.take(1, Kind::Plain),
                },
                Place::Tag { closing, named } => self.in_tag(&mut places, letter, closing, named),
                Place::Script(open) => {
                    if self.line_starts() && self.starts("/* ") {
                        // A stylesheet follows the comment naming its file.
                        let length = self.until("*/", 2);
                        let name = self.word(length);
                        self.take(length, Kind::Comment);
                        if name.ends_with(".css */") {
                            self.style(Some("\n// "));
                        }
                        continue;
                    }
                    self.in_script(&mut places, letter, open);
                }
            }
        }
    }

    fn open_tag(&mut self, places: &mut Vec<Place>) {
        let closing = self.peek(1) == Some('/');
        self.take(if closing { 2 } else { 1 }, Kind::Punctuation);
        places.push(Place::Tag {
            closing,
            named: false,
        });
    }

    fn in_tag(&mut self, places: &mut Vec<Place>, letter: char, closing: bool, named: bool) {
        match letter {
            '>' => {
                let empty = self.code[..self.at].last() == Some(&'/');
                self.take(1, Kind::Punctuation);
                places.pop();
                if closing {
                    // The element ends: its text ends with it.
                    if places.last() == Some(&Place::Children) {
                        places.pop();
                    }
                } else if !empty {
                    places.push(Place::Children);
                }
            }
            '"' | '\'' => {
                let end = if letter == '"' { "\"" } else { "'" };
                let length = self.until(end, 1);
                self.take(length, Kind::Text);
            }
            '{' => {
                self.take(1, Kind::Punctuation);
                places.push(Place::Script(0));
            }
            _ if is_word(letter) => {
                let length = self.run(|next| is_word(next) || matches!(next, '-' | '.' | ':'));
                self.take(length, if named { Kind::Plain } else { Kind::Tag });
                if let Some(place) = places.last_mut() {
                    *place = Place::Tag {
                        closing,
                        named: true,
                    };
                }
            }
            _ if letter.is_whitespace() => self.take(1, Kind::Plain),
            _ => self.take(1, Kind::Punctuation),
        }
    }

    fn in_script(&mut self, places: &mut Vec<Place>, letter: char, open: usize) {
        match letter {
            '/' if self.starts("//") => {
                let length = self.run(|next| next != '\n');
                self.take(length, Kind::Comment);
            }
            '/' if self.starts("/*") => {
                let length = self.until("*/", 2);
                self.take(length, Kind::Comment);
            }
            '"' | '\'' | '`' => {
                let length = self.string();
                self.take(length, Kind::Text);
            }
            '<' if self.opens_element() => self.open_tag(places),
            '{' => {
                self.take(1, Kind::Punctuation);
                if let Some(place) = places.last_mut() {
                    *place = Place::Script(open + 1);
                }
            }
            '}' => {
                self.take(1, Kind::Punctuation);
                if open > 0 {
                    if let Some(place) = places.last_mut() {
                        *place = Place::Script(open - 1);
                    }
                } else if places.len() > 1 {
                    places.pop();
                }
            }
            _ if letter.is_ascii_digit() => {
                let length = self.run(|next| is_word(next) || next == '.');
                self.take(length, Kind::Number);
            }
            _ if is_word(letter) => {
                let length = self.run(is_word);
                let word = self.word(length);
                let before = self.before();
                let kind = if before == Some('.') {
                    Kind::Plain
                } else if matches!(word.as_str(), "true" | "false" | "null") {
                    Kind::Number
                } else if self.names_type(&word, before) {
                    Kind::Tag
                } else if KEYWORDS.contains(&word.as_str())
                    && self.peek(length) != Some(':')
                    && self.peek(length) != Some('?')
                {
                    Kind::Keyword
                } else {
                    Kind::Plain
                };
                self.take(length, kind);
            }
            _ if letter.is_whitespace() => self.take(1, Kind::Plain),
            _ => self.take(1, Kind::Punctuation),
        }
    }

    /// Whether a name stands for a type or a class, told by what is before it.
    fn names_type(&self, word: &str, before: Option<char>) -> bool {
        if matches!(before, Some(':' | '|' | '&' | '<')) {
            return BUILT_IN_TYPES.contains(&word) || word.starts_with(char::is_uppercase);
        }
        matches!(
            self.word_before().as_str(),
            "type" | "interface" | "class" | "extends" | "new" | "as" | "satisfies"
        ) && word.starts_with(char::is_uppercase)
    }

    fn markup(&mut self) {
        while let Some(letter) = self.peek(0) {
            if self.starts("<!--") {
                let length = self.until("-->", 4);
                self.take(length, Kind::Comment);
                continue;
            }
            let opens = letter == '<'
                && self
                    .peek(1)
                    .is_some_and(|next| next.is_alphabetic() || matches!(next, '/' | '!'));
            if !opens {
                self.take(1, Kind::Plain);
                continue;
            }
            let closing = self.peek(1) == Some('/');
            self.take(if closing { 2 } else { 1 }, Kind::Punctuation);
            let length = self.run(|next| !next.is_whitespace() && !matches!(next, '>' | '/'));
            let name = self.word(length).to_lowercase();
            self.take(length, Kind::Tag);
            let mut value = false;
            while let Some(letter) = self.peek(0) {
                match letter {
                    '>' => break,
                    '"' | '\'' => {
                        let length = self.until(if letter == '"' { "\"" } else { "'" }, 1);
                        self.take(length, Kind::Text);
                        value = false;
                    }
                    '=' | '/' => {
                        value = letter == '=';
                        self.take(1, Kind::Punctuation);
                    }
                    _ if letter.is_whitespace() => self.take(1, Kind::Plain),
                    _ => {
                        let length = self
                            .run(|next| !next.is_whitespace() && !matches!(next, '>' | '=' | '/'));
                        self.take(length.max(1), if value { Kind::Text } else { Kind::Plain });
                        value = false;
                    }
                }
            }
            self.take(1, Kind::Punctuation);
            if !closing {
                match name.as_str() {
                    "style" => self.style(Some("</style")),
                    "script" => self.script(Some("</script")),
                    _ => {}
                }
            }
        }
    }

    fn style(&mut self, end: Option<&str>) {
        // Blocks open, and whether what is read is the value of a declaration.
        let (mut open, mut value) = (0usize, false);
        while let Some(letter) = self.peek(0) {
            if end.is_some_and(|end| self.starts(end)) {
                return;
            }
            match letter {
                '/' if self.starts("/*") => {
                    let length = self.until("*/", 2);
                    self.take(length, Kind::Comment);
                }
                '"' | '\'' => {
                    let length = self.string();
                    self.take(length, Kind::Text);
                }
                '{' | '}' | ';' => {
                    match letter {
                        '{' => open += 1,
                        '}' => open = open.saturating_sub(1),
                        _ => {}
                    }
                    value = false;
                    self.take(1, Kind::Punctuation);
                }
                ':' => {
                    // `&:hover` selects; `color: red` declares.
                    value = open > 0 && self.peek(1).is_some_and(char::is_whitespace);
                    self.take(1, Kind::Punctuation);
                }
                '@' => {
                    let length = 1 + self.code[self.at + 1..]
                        .iter()
                        .take_while(|next| is_word(**next) || **next == '-')
                        .count();
                    self.take(length, Kind::Keyword);
                }
                '#' if value => {
                    let length = 1 + self.code[self.at + 1..]
                        .iter()
                        .take_while(|next| next.is_ascii_hexdigit())
                        .count();
                    self.take(length, Kind::Plain);
                }
                '.' if !value && self.peek(1).is_some_and(|next| !next.is_ascii_digit()) => {
                    self.take(1, Kind::Punctuation);
                    let length = self.run(|next| is_word(next) || matches!(next, '-' | '\\'));
                    self.take(length, Kind::Tag);
                }
                _ if letter.is_ascii_digit()
                    || (matches!(letter, '-' | '.')
                        && self.peek(1).is_some_and(|next| next.is_ascii_digit())) =>
                {
                    let length = 1 + self.code[self.at + 1..]
                        .iter()
                        .take_while(|next| next.is_ascii_digit() || **next == '.')
                        .count();
                    self.take(length, Kind::Number);
                    let unit = self.run(|next| next.is_ascii_alphabetic() || next == '%');
                    self.take(unit, Kind::Keyword);
                }
                _ if is_word(letter) || letter == '-' => {
                    let length = self.run(|next| is_word(next) || next == '-');
                    let named = self.word(length);
                    let kind = if named.starts_with("--") {
                        Kind::Plain
                    } else if value {
                        Kind::Keyword
                    } else if open == 0 {
                        Kind::Tag
                    } else {
                        Kind::Plain
                    };
                    self.take(length.max(1), kind);
                }
                _ if letter.is_whitespace() => self.take(1, Kind::Plain),
                _ => self.take(1, Kind::Punctuation),
            }
        }
    }
}

/// The coloured parts of the code, in order; what is between them is plain.
fn colours(code: &[char], language: Language) -> Vec<(Range<usize>, Kind)> {
    let mut reader = Reader {
        code,
        at: 0,
        spans: Vec::new(),
    };
    match language {
        Language::Script => reader.script(None),
        Language::Markup => reader.markup(),
    }
    reader.spans
}

// -- lines ----------------------------------------------------------------------------------------

/// The columns a character takes: two for the wide ones of East Asian scripts.
fn columns_of(letter: char) -> usize {
    match letter as u32 {
        0x1100..=0x115f
        | 0x2e80..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xfe30..=0xfe6f
        | 0xff00..=0xff60
        | 0x1f300..=0x1faff => 2,
        _ => 1,
    }
}

/// A line as drawn: its characters, and the number of the line of code it starts, if it does.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    range: Range<usize>,
    number: Option<usize>,
}

/// The code in lines of at most `columns`, broken after a space or before an opening brace, and
/// anywhere when a word is longer than the line.
fn wrap(code: &[char], columns: usize) -> Vec<Row> {
    let columns = columns.max(8);
    let mut rows = Vec::new();
    let mut start = 0;
    for (index, line) in code.split(|letter| *letter == '\n').enumerate() {
        let end = start + line.len();
        let mut number = Some(index + 1);
        let (mut from, mut at, mut width) = (start, start, 0);
        let mut place = None;
        while at < end {
            let letter = code[at];
            let taken = columns_of(letter);
            // A space may hang past the edge.
            if width + taken > columns && letter != ' ' {
                let to = place.filter(|place| *place > from).unwrap_or(at);
                rows.push(Row {
                    range: from..to,
                    number: number.take(),
                });
                from = to;
                width = code[from..at].iter().copied().map(columns_of).sum();
                place = None;
                continue;
            }
            width += taken;
            at += 1;
            let indents = code[start..at].iter().all(|before| *before == ' ');
            if (letter == ' ' && !indents) || (letter == '=' && code.get(at) == Some(&'{')) {
                place = Some(at);
            }
        }
        rows.push(Row {
            range: from..end,
            number: number.take(),
        });
        start = end + 1;
    }
    rows
}

/// The state of the view.
pub struct CodeView {
    code: Vec<char>,
    language: Language,
    spans: Vec<(Range<usize>, Kind)>,
    rows: Vec<Row>,
    /// What the view last measured: its width, height, scroll and the width of a character.
    measured: (f32, f32, f32, f32),
    /// The selection, from where it was started to where it went.
    selected: (usize, usize),
}

impl Default for CodeView {
    fn default() -> Self {
        Self {
            code: Vec::new(),
            language: Language::Script,
            spans: Vec::new(),
            rows: Vec::new(),
            measured: (203.0, 600.0, 0.0, 7.225),
            selected: (0, 0),
        }
    }
}

impl CodeView {
    fn show(&mut self, code: &str, language: Language) {
        let code: Vec<char> = code.chars().collect();
        if code == self.code && language == self.language {
            return;
        }
        self.spans = colours(&code, language);
        self.code = code;
        self.language = language;
        self.selected = (0, 0);
        self.wrap();
    }

    fn wrap(&mut self) {
        let (width, _, _, letter) = self.measured;
        self.rows = wrap(&self.code, (width / letter.max(1.0)) as usize);
    }

    fn row_of(&self, at: usize) -> usize {
        self.rows
            .partition_point(|row| row.range.start <= at)
            .saturating_sub(1)
    }

    /// The character at a place in the view, the nearest one when there is none.
    fn at(&self, line: i32, column: i32) -> usize {
        if line < 0 {
            return 0;
        }
        let Some(row) = self.rows.get(line as usize) else {
            return self.code.len();
        };
        let mut width = 0;
        for at in row.range.clone() {
            if width >= column {
                return at;
            }
            width += columns_of(self.code[at]) as i32;
        }
        row.range.end
    }

    fn selection(&self) -> Range<usize> {
        self.selected.0.min(self.selected.1)..self.selected.0.max(self.selected.1)
    }

    fn column(&self, row: &Row, at: usize) -> usize {
        self.code[row.range.start..at.clamp(row.range.start, row.range.end)]
            .iter()
            .copied()
            .map(columns_of)
            .sum()
    }

    fn visible(&self) -> Range<usize> {
        let (_, height, scroll, _) = self.measured;
        let first = (scroll.max(0.0) / LINE_HEIGHT) as usize;
        let count = (height / LINE_HEIGHT) as usize + 2;
        first.saturating_sub(MARGIN).min(self.rows.len())
            ..(first + count + MARGIN).min(self.rows.len())
    }

    /// The lines on screen of the line of code the caret is in.
    fn active(&self) -> Range<usize> {
        let row = self.row_of(self.selected.1);
        let first = self.rows[..=row.min(self.rows.len().saturating_sub(1))]
            .iter()
            .rposition(|row| row.number.is_some())
            .unwrap_or(0);
        let next = self
            .rows
            .iter()
            .skip(first + 1)
            .position(|row| row.number.is_some())
            .map_or(self.rows.len(), |more| first + 1 + more);
        first..next
    }

    fn runs(&self) -> Vec<CodeRunData> {
        let mut runs = Vec::new();
        for line in self.visible() {
            let row = &self.rows[line];
            let mut add = |range: Range<usize>, kind: Kind| {
                let text: String = self.code[range.clone()].iter().collect();
                if text.trim().is_empty() {
                    return;
                }
                runs.push(CodeRunData {
                    line: line as i32,
                    column: self.column(row, range.start) as i32,
                    text: text.into(),
                    kind: match kind {
                        Kind::Plain => 0,
                        Kind::Keyword => 1,
                        Kind::Tag => 2,
                        Kind::Text => 3,
                        Kind::Number => 4,
                        Kind::Comment => 5,
                        Kind::Punctuation => 6,
                    },
                });
            };
            let mut at = row.range.start;
            let from = self.spans.partition_point(|(span, _)| span.end <= at);
            for (span, kind) in &self.spans[from..] {
                if span.start >= row.range.end {
                    break;
                }
                let part = span.start.max(at)..span.end.min(row.range.end);
                if part.start > at {
                    add(at..part.start, Kind::Plain);
                }
                at = part.end;
                add(part, *kind);
            }
            if at < row.range.end {
                add(at..row.range.end, Kind::Plain);
            }
        }
        runs
    }

    fn draw(&self, ui: &Code<'_>) {
        ui.set_lines(self.rows.len() as i32);
        if self.rows.is_empty() {
            return;
        }
        let active = self.active();
        ui.set_active_line(active.start as i32);
        ui.set_active_lines(active.len() as i32);
        let digits = self
            .rows
            .iter()
            .rev()
            .find_map(|row| row.number)
            .unwrap_or(1)
            .to_string()
            .len();
        ui.set_gutter((digits as f32 * self.measured.3 + 12.0).max(24.0));
        sync_rows(ui.get_runs(), self.runs(), |m| ui.set_runs(m));
        let numbers = self
            .visible()
            .filter_map(|line| {
                Some(CodeNumberData {
                    line: line as i32,
                    number: self.rows[line].number? as i32,
                    active: line == active.start,
                })
            })
            .collect();
        sync_rows(ui.get_numbers(), numbers, |m| ui.set_numbers(m));
        let selection = self.selection();
        let bands = self
            .visible()
            .filter_map(|line| {
                let row = &self.rows[line];
                if selection.is_empty()
                    || selection.start > row.range.end
                    || selection.end <= row.range.start
                {
                    return None;
                }
                let from = self.column(row, selection.start);
                Some(CodeBandData {
                    line: line as i32,
                    column: from as i32,
                    columns: (self.column(row, selection.end) - from).max(1) as i32,
                })
            })
            .collect();
        sync_rows(ui.get_bands(), bands, |m| ui.set_bands(m));
    }
}

// -- components -----------------------------------------------------------------------------------

/// `ICON_PACKAGE_LABELS`: the packages by their own names, which no locale translates.
fn icon_package_label(package: &str) -> &'static str {
    match package {
        "lucide" => "Lucide",
        "heroicons" => "Heroicons",
        "react-icons" => "React Icons",
        "fontawesome" => "Font Awesome",
        _ => "Iconify",
    }
}

/// The sources of the panel, with their messages (`sourceOptions`).
pub(super) fn code_sources() -> Vec<(String, String)> {
    [
        ("design-jsx", "sourceDesignJSX", "Design JSX"),
        ("html-css", "sourceHTML", "HTML"),
        ("vue", "sourceVue", "Vue"),
        ("react", "sourceReact", "React"),
    ]
    .map(|(source, key, fallback)| (source.to_owned(), text_or("code", key, fallback)))
    .into()
}

/// `generatedCodeAsync`: components as the files a project would hold them in, or HTML with its
/// stylesheet, whose images are named as files.
pub(super) fn layer_code(
    graph: &Graph,
    ids: &[JsString],
    source: &str,
    styling: &str,
    icons: &str,
) -> Result<String, String> {
    let ids: Vec<String> = ids.iter().map(JsString::spelled).collect();
    let styling = Some(
        if styling == "tailwind" {
            "tailwind"
        } else {
            "css"
        }
        .to_owned(),
    );
    if source == "html-css" {
        let options = dom_css_layers::MarkupOptions {
            styling,
            ..dom_css_layers::MarkupOptions::default()
        };
        let markup = dom_css_layers::layer_markup(graph, &ids, &options)?;
        return Ok(if markup.css.is_empty() {
            markup.html
        } else {
            format!("<style>\n{}\n</style>\n\n{}", markup.css, markup.html)
        });
    }
    let options = dom_css_layers::ComponentOptions {
        styling,
        icons: Some(icons.to_owned()),
    };
    let components = dom_css_layers::layer_components(graph, &ids, source, &options)?;
    let files: Vec<String> = components
        .iter()
        .flat_map(|component| &component.files)
        .map(|file| {
            let (path, text) = (&file.path, &file.content);
            if path.ends_with(".vue") {
                format!("<!-- {path} -->\n{text}")
            } else if path.ends_with(".css") {
                format!("/* {path} */\n{text}")
            } else {
                format!("// {path}\n{text}")
            }
        })
        .collect();
    Ok(files.join("\n"))
}

impl Shell {
    /// `iconPackageFor(framework)`: the remembered package where it draws the framework's icons.
    pub(super) fn code_icon_package(&self) -> String {
        let stored = self.workspace.borrow().storage.get(ICON_PACKAGE_KEY);
        stored
            .filter(|package| {
                is_icon_package(package)
                    && icon_packages_for(&self.u6.code_source).contains(&package.as_str())
            })
            .unwrap_or_else(|| "iconify".to_owned())
    }

    pub(super) fn code_icon_options(&self) -> Vec<(String, String)> {
        icon_packages_for(&self.u6.code_source)
            .into_iter()
            .map(|package| (package.to_owned(), icon_package_label(package).to_owned()))
            .collect()
    }

    pub(super) fn set_code_icon_package(&mut self, package: &str) {
        if !is_icon_package(package) {
            return;
        }
        self.workspace
            .borrow_mut()
            .storage
            .set(ICON_PACKAGE_KEY, package);
        self.refresh_code_panel();
    }

    /// Shows the generated code, its colours and what the panel says about its source.
    pub(super) fn refresh_code_view(&self) {
        let Some(window) = self.window() else { return };
        let ui = window.global::<Code>();
        let source = self.u6.code_source.as_str();
        let components = matches!(source, "vue" | "react");
        ui.set_components(components);
        ui.set_icons(icon_package_label(&self.code_icon_package()).into());
        let label = match source {
            "html-css" => text_or("code", "editorHTMLCSSLabel", "HTML and CSS"),
            "vue" => text_or("code", "sourceVue", "Vue"),
            "react" => text_or("code", "sourceReact", "React"),
            _ => text_or("code", "editorDesignLabel", "Design JSX"),
        };
        ui.set_empty_detail(
            if components {
                text_or(
                    "code",
                    "noSelectionComponents",
                    "{framework} components are generated for the selected layers.",
                )
                .replace("{framework}", &label)
            } else {
                String::new()
            }
            .into(),
        );
        ui.set_label(label.into());
        let language = match source {
            "html-css" | "vue" => Language::Markup,
            _ => Language::Script,
        };
        let mut view = self.code.borrow_mut();
        view.show(&self.u6.code_text, language);
        view.draw(&ui);
    }

    fn with_code_view(&self, change: impl FnOnce(&mut CodeView)) {
        let Some(window) = self.window() else { return };
        let mut view = self.code.borrow_mut();
        change(&mut view);
        view.draw(&window.global::<Code>());
    }

    fn copy_code_selection(&mut self) {
        let text: String = {
            let view = self.code.borrow();
            view.code[view.selection()].iter().collect()
        };
        if text.is_empty() {
            return;
        }
        if let Err(error) = self.u6.os_clipboard.write_text(&text) {
            let message = text_or("code", "copyFailed", "Could not copy: {error}")
                .replace("{error}", &error.message);
            self.toast(&message, ToastTone::Error);
        }
    }
}

pub(super) fn install(window: &MainWindow, shell: &Rc<RefCell<Shell>>) {
    let weak = Rc::downgrade(shell);
    let with = move |f: &dyn Fn(&mut Shell)| {
        if let Some(shell) = weak.upgrade()
            && let Ok(mut shell) = shell.try_borrow_mut()
        {
            f(&mut shell);
        }
    };
    let ui = window.global::<Code>();
    {
        let with = with.clone();
        ui.on_measured(move |width, height, scroll, letter| {
            with(&|shell| {
                shell.with_code_view(|view| {
                    let before = view.measured;
                    view.measured = (width, height, scroll, letter);
                    if before.0 != width || before.3 != letter {
                        view.wrap();
                    }
                });
            });
        });
    }
    {
        let with = with.clone();
        ui.on_point(move |line, column, extend| {
            with(&|shell| {
                shell.with_code_view(|view| {
                    let at = view.at(line, column);
                    view.selected = (if extend { view.selected.0 } else { at }, at);
                });
            });
        });
    }
    {
        let with = with.clone();
        ui.on_select_all(move || {
            with(&|shell| shell.with_code_view(|view| view.selected = (0, view.code.len())));
        });
    }
    ui.on_copy(move || with(&|shell| shell.copy_code_selection()));
}

/// The texts that stay the same while the app runs.
pub(super) fn apply_labels(window: &MainWindow) {
    let ui = window.global::<Code>();
    ui.set_icons_label(text_or("code", "iconPackage", "Icons").into());
    ui.set_empty_label(text_or("code", "noSelection", "Select a layer to see its code").into());
    window.global::<Panels>().set_code_generated_label(
        text_or("code", "generatedReadOnly", "Generated, read only").into(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(code: &str, language: Language) -> Vec<(String, Kind)> {
        let letters: Vec<char> = code.chars().collect();
        colours(&letters, language)
            .into_iter()
            .map(|(range, kind)| (letters[range].iter().collect(), kind))
            .collect()
    }

    fn kind_of(code: &str, language: Language, part: &str) -> Kind {
        kinds(code, language)
            .into_iter()
            .find(|(text, _)| text == part)
            .map_or(Kind::Plain, |(_, kind)| kind)
    }

    #[test]
    fn design_jsx_takes_the_colours_of_its_parts() {
        let code = "<Frame name=\"Card\" x={420}>\n  <Text size={16}>Pale 12</Text>\n</Frame>";
        let script = Language::Script;
        assert_eq!(kind_of(code, script, "Frame"), Kind::Tag);
        assert_eq!(kind_of(code, script, "\"Card\""), Kind::Text);
        assert_eq!(kind_of(code, script, "420"), Kind::Number);
        assert_eq!(kind_of(code, script, "name"), Kind::Plain);
        assert_eq!(kind_of(code, script, "{"), Kind::Punctuation);
        // Text between tags is no code.
        assert_eq!(kind_of(code, script, "12"), Kind::Plain);
        assert_eq!(kind_of(code, script, "</"), Kind::Punctuation);
    }

    #[test]
    fn a_component_reads_as_script_then_as_a_stylesheet() {
        let code = "// Card.tsx\nimport { useId } from 'react'\ntype CardProps = { label?: string }\n\
                    export function Card(props: CardProps) {\n  return <div className=\"card\" />\n}\n\
                    /* Card.css */\n.card {\n  width: 320px;\n  display: flex;\n}\n// Other.tsx\nconst a = true";
        let script = Language::Script;
        assert_eq!(kind_of(code, script, "// Card.tsx"), Kind::Comment);
        assert_eq!(kind_of(code, script, "import"), Kind::Keyword);
        assert_eq!(kind_of(code, script, "CardProps"), Kind::Tag);
        assert_eq!(kind_of(code, script, "string"), Kind::Tag);
        assert_eq!(kind_of(code, script, "div"), Kind::Tag);
        assert_eq!(kind_of(code, script, "card"), Kind::Tag);
        assert_eq!(kind_of(code, script, "320"), Kind::Number);
        assert_eq!(kind_of(code, script, "px"), Kind::Keyword);
        assert_eq!(kind_of(code, script, "flex"), Kind::Keyword);
        assert_eq!(kind_of(code, script, "width"), Kind::Plain);
        assert_eq!(kind_of(code, script, "true"), Kind::Number);
    }

    #[test]
    fn markup_reads_its_style_and_script_parts() {
        let code = "<!-- a -->\n<style>\n.a { color: #fff; }\n</style>\n<div class=\"a\">1 < 2</div>\n\
                    <script setup>\nconst b = 1\n</script>";
        let markup = Language::Markup;
        assert_eq!(kind_of(code, markup, "<!-- a -->"), Kind::Comment);
        assert_eq!(kind_of(code, markup, "div"), Kind::Tag);
        assert_eq!(kind_of(code, markup, "\"a\""), Kind::Text);
        assert_eq!(kind_of(code, markup, "class"), Kind::Plain);
        assert_eq!(kind_of(code, markup, "const"), Kind::Keyword);
        let spans = kinds(code, markup);
        assert_eq!(spans.iter().filter(|(text, _)| text == "script").count(), 2);
    }

    #[test]
    fn long_lines_break_at_spaces_and_keep_their_number() {
        let code: Vec<char> = "<Frame name=\"Card\" x={420}\n</Frame>".chars().collect();
        let rows = wrap(&code, 20);
        let text = |row: &Row| code[row.range.clone()].iter().collect::<String>();
        let lines: Vec<(String, Option<usize>)> =
            rows.iter().map(|row| (text(row), row.number)).collect();
        assert_eq!(
            lines,
            [
                ("<Frame name=\"Card\" ".to_owned(), Some(1)),
                ("x={420}".to_owned(), None),
                ("</Frame>".to_owned(), Some(2)),
            ]
        );
        // A word longer than the line breaks where the line ends; no character is lost.
        let long: Vec<char> = "abcdefghijklmnopqrstuvwxyz".chars().collect();
        assert_eq!(wrap(&long, 10).len(), 3);
        assert_eq!(wrap(&[], 10).len(), 1);
    }
}
