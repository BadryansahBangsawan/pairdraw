//! The code view of the Code panel: colours, wrapped lines and selection over the generated code
//! (`components/code-editor`, `theme/code/editor.ts`), its folded parts and the design issues of
//! its layers (`code-editor/layers/issues.ts`, `app/code/layers/issues.ts`), and the components and
//! icon packages it offers (`app/code/{generated,icons}.ts`).

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use app_design_extras::design_check::format::{DesignCheckMessages, issue_detail, rule_title};
use dom_css_components::icons::{icon_packages_for, is_icon_package};
use scene_graph::scene::Graph;
use scene_graph::types::{Color, JsString};
use serde_json::Value;
use slint::ComponentHandle as _;

use super::language::{native, tr};
use super::panels::sync_rows;
use super::{Shell, ToastTone, text_or};
use crate::{
    Code, CodeBandData, CodeMarkData, CodeNumberData, CodeRunData, CodeTipData, CodeValueData,
    MainWindow, Panels,
};

/// `useLocalStorage('pairdraw:code-icon-package')`.
const ICON_PACKAGE_KEY: &str = "pairdraw:code-icon-package";
const LINE_HEIGHT: f32 = 24.0;
/// Lines drawn beyond the view on either side, so a scroll shows no gap.
const MARGIN: usize = 12;
/// Stands for a folded part in the shown code: a private character the code itself never holds.
const FOLDED: char = '\u{e0f0}';
/// `JSX_REFERENCE`, after the note that the file is generated.
const JSX_REFERENCE_FILE: &str =
    include_str!("../../../../skills/pairdraw/references/design-authoring.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Keyword,
    Tag,
    Text,
    Number,
    Comment,
    Punctuation,
    /// The box that stands for a folded part.
    Folded,
}

// -- colours --------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    Script,
    Markup,
    Style,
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

/// A part of the code that folds: the syntax it belongs to, and what folding it hides.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fold {
    node: Range<usize>,
    hidden: Range<usize>,
}

/// An element of the code, in the order they open.
#[derive(Clone, Debug, Default)]
struct Element {
    from: usize,
    /// Empty for a fragment.
    name: Range<usize>,
    /// The end of its opening tag.
    open_to: usize,
    /// Its attributes: their names, and the whole of them.
    attributes: Vec<(Range<usize>, Range<usize>)>,
}

struct Reader<'a> {
    code: &'a [char],
    at: usize,
    spans: Vec<(Range<usize>, Kind)>,
    folds: Vec<Fold>,
    elements: Vec<Element>,
    /// The opening tags being read, and the elements still open.
    tags: Vec<usize>,
    open: Vec<usize>,
    /// Where the closing tag being read starts.
    closing: usize,
    /// The brackets open in code: where, which one and whether what is inside folds.
    brackets: Vec<(usize, char, bool)>,
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || matches!(letter, '_' | '$')
}

impl<'a> Reader<'a> {
    fn new(code: &'a [char]) -> Self {
        Self {
            code,
            at: 0,
            spans: Vec::new(),
            folds: Vec::new(),
            elements: Vec::new(),
            tags: Vec::new(),
            open: Vec::new(),
            closing: 0,
            brackets: Vec::new(),
        }
    }

    /// A `/* ... */` comment, which folds between its marks.
    fn block_comment(&mut self) {
        let (from, length) = (self.at, self.until("*/", 2));
        self.take(length, Kind::Comment);
        if length >= 4 {
            self.folds.push(Fold {
                node: from..self.at,
                hidden: from + 2..self.at - 2,
            });
        }
    }

    /// An opening bracket, whose inside folds when `folds` holds.
    fn open_bracket(&mut self, letter: char, folds: bool) {
        self.brackets.push((self.at, letter, folds));
        self.take(1, Kind::Punctuation);
    }

    fn close_bracket(&mut self, opened: char) {
        self.take(1, Kind::Punctuation);
        let Some((from, _, folds)) = self.brackets.pop_if(|(_, letter, _)| *letter == opened)
        else {
            return;
        };
        // `({ a, b }: Props)` takes an object apart, which does not fold.
        let next = self.code[self.at..]
            .iter()
            .find(|letter| !letter.is_whitespace());
        let argument = self.code[..from]
            .iter()
            .rfind(|letter| !letter.is_whitespace());
        if folds && !(argument == Some(&'(') && next == Some(&':')) {
            self.folds.push(Fold {
                node: from..self.at,
                hidden: from + 1..self.at - 1,
            });
        }
    }

    fn start_element(&mut self) {
        self.tags.push(self.elements.len());
        self.elements.push(Element {
            from: self.at,
            ..Element::default()
        });
    }

    fn tag(&mut self) -> Option<&mut Element> {
        let tag = *self.tags.last()?;
        self.elements.get_mut(tag)
    }

    /// The attribute read last goes on to here.
    fn attribute_ends(&mut self) {
        let end = self.at;
        if let Some((_, whole)) = self.tag().and_then(|tag| tag.attributes.last_mut()) {
            whole.end = end;
        }
    }

    /// The opening tag ends here, before its `>` or `/>` at `mark`.
    fn tag_ends(&mut self, mark: usize, empty: bool, folds: bool) {
        let Some(tag) = self.tags.pop() else { return };
        let end = self.at;
        let element = &mut self.elements[tag];
        element.open_to = end;
        let (from, name) = (element.from, element.name.clone());
        if !empty {
            self.open.push(tag);
        }
        if folds && !name.is_empty() {
            self.folds.push(Fold {
                node: from..end,
                hidden: name.end..mark,
            });
        }
    }

    /// The closing tag of an open element ends here.
    fn element_ends(&mut self, element: usize) {
        let element = &self.elements[element];
        self.folds.push(Fold {
            node: element.from..self.at,
            hidden: element.open_to..self.closing,
        });
    }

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
                        self.open_bracket('{', false);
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
                        self.block_comment();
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
        if closing {
            self.closing = self.at;
        } else {
            self.start_element();
        }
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
                let mark = self.at - usize::from(empty);
                self.take(1, Kind::Punctuation);
                places.pop();
                if closing {
                    if let Some(element) = self.open.pop() {
                        self.element_ends(element);
                    }
                    // The element ends: its text ends with it.
                    if places.last() == Some(&Place::Children) {
                        places.pop();
                    }
                } else {
                    self.tag_ends(mark, empty, true);
                    if !empty {
                        places.push(Place::Children);
                    }
                }
            }
            '"' | '\'' => {
                let end = if letter == '"' { "\"" } else { "'" };
                let length = self.until(end, 1);
                self.take(length, Kind::Text);
                self.attribute_ends();
            }
            '{' => {
                self.open_bracket('{', false);
                places.push(Place::Script(0));
            }
            _ if is_word(letter) => {
                let length = self.run(|next| is_word(next) || matches!(next, '-' | '.' | ':'));
                let word = self.at..self.at + length;
                self.take(length, if named { Kind::Plain } else { Kind::Tag });
                if let Some(tag) = self.tag().filter(|_| !closing) {
                    if named {
                        tag.attributes.push((word.clone(), word));
                    } else {
                        tag.name = word;
                    }
                }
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
            '/' if self.starts("/*") => self.block_comment(),
            '"' | '\'' | '`' => {
                let length = self.string();
                self.take(length, Kind::Text);
            }
            '<' if self.opens_element() => self.open_tag(places),
            '[' => self.open_bracket('[', true),
            ']' => self.close_bracket('['),
            '{' => {
                // Names taken from a module or an object are no block.
                let names = matches!(
                    self.word_before().as_str(),
                    "import" | "export" | "const" | "let" | "var"
                );
                self.open_bracket('{', !names);
                if let Some(place) = places.last_mut() {
                    *place = Place::Script(open + 1);
                }
            }
            '}' => {
                self.close_bracket('{');
                if open > 0 {
                    if let Some(place) = places.last_mut() {
                        *place = Place::Script(open - 1);
                    }
                } else if places.len() > 1 {
                    places.pop();
                    if matches!(places.last(), Some(Place::Tag { .. })) {
                        self.attribute_ends();
                    }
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
            let element = !closing && self.peek(1) != Some('!');
            if element {
                self.start_element();
            } else {
                self.closing = self.at;
            }
            self.take(if closing { 2 } else { 1 }, Kind::Punctuation);
            let length = self.run(|next| !next.is_whitespace() && !matches!(next, '>' | '/'));
            let name = self.word(length).to_lowercase();
            if let Some(tag) = self.tag().filter(|_| element) {
                tag.name = tag.from + 1..tag.from + 1 + length;
            }
            self.take(length, Kind::Tag);
            let mut value = false;
            while let Some(letter) = self.peek(0) {
                match letter {
                    '>' => break,
                    '"' | '\'' => {
                        let length = self.until(if letter == '"' { "\"" } else { "'" }, 1);
                        self.take(length, Kind::Text);
                        self.attribute_ends();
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
                        let word = self.at..self.at + length.max(1);
                        self.take(length.max(1), if value { Kind::Text } else { Kind::Plain });
                        if value {
                            self.attribute_ends();
                        } else if let Some(tag) = self.tag().filter(|_| element) {
                            tag.attributes.push((word.clone(), word));
                        }
                        value = false;
                    }
                }
            }
            let empty = self.code[..self.at].last() == Some(&'/') || is_void(&name);
            self.take(1, Kind::Punctuation);
            if element {
                self.tag_ends(self.at, empty, false);
            } else if closing {
                let elements = &self.elements;
                let named = |open: &usize| {
                    let open: String = self.code[elements[*open].name.clone()].iter().collect();
                    open.to_lowercase() == name
                };
                if let Some(place) = self.open.iter().rposition(named) {
                    let element = self.open[place];
                    self.open.truncate(place);
                    self.element_ends(element);
                }
            }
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
                '/' if self.starts("/*") => self.block_comment(),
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
                    match letter {
                        '{' => self.open_bracket('{', true),
                        '}' => self.close_bracket('{'),
                        _ => self.take(1, Kind::Punctuation),
                    }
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

/// The elements of HTML that hold nothing.
fn is_void(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "source"
            | "track"
            | "wbr"
    )
}

/// The code read: its coloured parts in order (what is between them is plain), the parts that
/// fold and its elements.
fn read(code: &[char], language: Language) -> Reader<'_> {
    let mut reader = Reader::new(code);
    match language {
        Language::Script => reader.script(None),
        Language::Markup => reader.markup(),
        Language::Style => reader.style(None),
    }
    reader
}

// -- folding --------------------------------------------------------------------------------------

/// `foldable(state, lineStart, lineEnd)`: what folding the line hides, the widest syntax that
/// starts on it and goes on after it.
fn foldable(folds: &[Fold], line: &Range<usize>) -> Option<Range<usize>> {
    let mut around: Vec<&Fold> = folds
        .iter()
        .filter(|fold| fold.node.start <= line.end && fold.node.end > line.end)
        .collect();
    around.sort_by_key(|fold| fold.node.len());
    let mut found: Option<&Fold> = None;
    for fold in around {
        if found.is_some() && fold.node.start < line.start {
            break;
        }
        if (line.start..=line.end).contains(&fold.hidden.start) && fold.hidden.end > line.end {
            found = Some(fold);
        }
    }
    found.map(|fold| fold.hidden.clone())
}

/// The code with its folded parts taken out, a [`FOLDED`] in the place of each.
#[derive(Default)]
struct Shown {
    text: Vec<char>,
    /// Where each part that is shown whole starts, in the shown text and in the code.
    parts: Vec<(usize, usize)>,
}

impl Shown {
    fn new(code: &[char], closed: &[Range<usize>]) -> Self {
        let mut closed: Vec<&Range<usize>> = closed.iter().collect();
        closed.sort_by_key(|part| (part.start, std::cmp::Reverse(part.end)));
        let mut shown = Self::default();
        let mut at = 0;
        for part in closed {
            // A fold inside a folded part shows again with it.
            if part.start < at {
                continue;
            }
            if part.start > at {
                shown.add(code, at..part.start);
            }
            shown.parts.push((shown.text.len(), part.start));
            shown.text.push(FOLDED);
            at = part.end;
        }
        shown.add(code, at..code.len());
        shown
    }

    fn add(&mut self, code: &[char], range: Range<usize>) {
        self.parts.push((self.text.len(), range.start));
        self.text.extend_from_slice(&code[range]);
    }

    /// The place in the code of a place in the shown text.
    fn source(&self, at: usize) -> usize {
        let part = self.parts.partition_point(|(shown, _)| *shown <= at);
        let (shown, source) = self.parts[part.saturating_sub(1)];
        source + (at - shown)
    }

    /// The place in the shown text of a place in the code, that of the box for a hidden one.
    fn place(&self, at: usize) -> usize {
        let part = self
            .parts
            .partition_point(|(_, source)| *source <= at)
            .saturating_sub(1);
        let (shown, source) = self.parts[part];
        let end = self
            .parts
            .get(part + 1)
            .map_or(self.text.len(), |(next, _)| *next);
        let place = shown + (at - source);
        if self.text.get(shown) == Some(&FOLDED) && place > shown {
            return shown;
        }
        place.min(end)
    }
}

/// The folds of a stylesheet shown line by line: for each line of `css`, the line and the column
/// its fold ends at, when it folds.
pub(super) fn stylesheet_folds(css: &str) -> Vec<Option<(usize, usize)>> {
    let code: Vec<char> = css.chars().collect();
    let mut reader = Reader::new(&code);
    reader.style(None);
    let mut start = 0;
    code.split(|letter| *letter == '\n')
        .map(|line| {
            let range = start..start + line.len();
            start = range.end + 1;
            let hidden = foldable(&reader.folds, &range)?;
            let before = &code[..hidden.end];
            let row = before.iter().filter(|letter| **letter == '\n').count();
            let column = before
                .iter()
                .rev()
                .take_while(|letter| **letter != '\n')
                .count();
            Some((row, column))
        })
        .collect()
}

// -- issues ---------------------------------------------------------------------------------------

/// A design issue on a layer, shown on the code that makes the layer (`LayerIssue`).
struct LayerIssue {
    node: String,
    error: bool,
    message: String,
    /// The attributes that carry the value, most specific first.
    props: &'static [&'static str],
}

/// An underlined part of the code and what is wrong with it.
struct Mark {
    range: Range<usize>,
    error: bool,
    message: String,
}

/// `designJSXProps(issue)`: what the exporter writes for the value a rule reports.
fn design_jsx_props(issue: &Value) -> &'static [&'static str] {
    let data = |key: &str| {
        issue
            .get("data")
            .and_then(|data| data.get(key))
            .and_then(Value::as_str)
    };
    match issue
        .get("ruleId")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        "color-contrast" => &["color"],
        "min-text-size" => &["size"],
        "touch-target-size" => &["w", "h"],
        "consistent-radius" => &["rounded"],
        "consistent-spacing" => match data("property") {
            Some("itemSpacing") => &["gap"],
            Some("paddingTop") => &["pt", "py", "p"],
            Some("paddingRight") => &["pr", "px", "p"],
            Some("paddingBottom") => &["pb", "py", "p"],
            Some("paddingLeft") => &["pl", "px", "p"],
            _ => &[],
        },
        "no-hardcoded-colors" if data("paint") == Some("stroke") => &["stroke"],
        "no-hardcoded-colors" => &["bg", "color"],
        "effect-style-required" => &["shadow", "blur"],
        _ => &[],
    }
}

/// `codeLayerIssues`: an issue as the code of `source` shows it.
fn layer_issue(issue: &Value, source: &str, messages: &DesignCheckMessages) -> LayerIssue {
    let text = |key: &str| issue.get(key).and_then(Value::as_str).unwrap_or_default();
    let title = rule_title(text("ruleId"), messages);
    LayerIssue {
        node: text("nodeId").to_owned(),
        error: text("severity") == "error",
        message: match issue_detail(issue, messages) {
            Some(detail) if !detail.is_empty() => format!("{title} · {detail}"),
            _ => title,
        },
        props: match source {
            "design-jsx" => design_jsx_props(issue),
            "react" => &["className"],
            _ => &["class"],
        },
    }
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
        | 0x1f300..=0x1faff
        | 0xe0f0 => 2,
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
    /// The code as it was generated, and where its lines start.
    source: Vec<char>,
    line_starts: Vec<usize>,
    source_spans: Vec<(Range<usize>, Kind)>,
    folds: Vec<Fold>,
    /// The folded parts.
    closed: Vec<Range<usize>>,
    elements: Vec<Element>,
    /// The layer each named element draws.
    layers: Vec<Option<String>>,
    issues: Vec<LayerIssue>,
    marks: Vec<Mark>,
    shown: Shown,
    /// The code as it shows, without its folded parts; the rest is about it.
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
            source: Vec::new(),
            line_starts: vec![0],
            source_spans: Vec::new(),
            folds: Vec::new(),
            closed: Vec::new(),
            elements: Vec::new(),
            layers: Vec::new(),
            issues: Vec::new(),
            marks: Vec::new(),
            shown: Shown::new(&[], &[]),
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
    fn show(&mut self, code: &str, language: Language, layers: Vec<Option<String>>) {
        let code: Vec<char> = code.chars().collect();
        if code != self.source || language != self.language {
            let read = read(&code, language);
            let (spans, folds, elements) = (read.spans, read.folds, read.elements);
            self.source_spans = spans;
            self.folds = folds;
            self.elements = elements;
            self.elements.retain(|element| !element.name.is_empty());
            self.line_starts = std::iter::once(0)
                .chain((1..=code.len()).filter(|at| code[at - 1] == '\n'))
                .collect();
            self.source = code;
            self.language = language;
            self.closed.clear();
            self.selected = (0, 0);
            self.fold();
        }
        self.layers = layers;
        self.mark();
    }

    /// Shows the code without its folded parts.
    fn fold(&mut self) {
        let selected = (
            self.shown.source(self.selected.0),
            self.shown.source(self.selected.1),
        );
        self.shown = Shown::new(&self.source, &self.closed);
        self.code.clone_from(&self.shown.text);
        self.selected = (self.shown.place(selected.0), self.shown.place(selected.1));
        self.spans.clear();
        for (part, (shown, source)) in self.shown.parts.iter().enumerate() {
            if self.code.get(*shown) == Some(&FOLDED) {
                self.spans.push((*shown..shown + 1, Kind::Folded));
                continue;
            }
            let end = self.shown.parts.get(part + 1);
            let end = source + end.map_or(self.code.len(), |(next, _)| *next) - shown;
            let from = self
                .source_spans
                .partition_point(|(span, _)| span.end <= *source);
            for (span, kind) in &self.source_spans[from..] {
                if span.start >= end {
                    break;
                }
                let range = span.start.max(*source)..span.end.min(end);
                self.spans.push((
                    range.start - source + shown..range.end - source + shown,
                    *kind,
                ));
            }
        }
        self.wrap();
    }

    fn wrap(&mut self) {
        let (width, _, _, letter) = self.measured;
        self.rows = wrap(&self.code, (width / letter.max(1.0)) as usize);
        for row in &mut self.rows {
            if row.number.is_some() {
                let at = self.shown.source(row.range.start);
                row.number = Some(self.line_starts.partition_point(|start| *start <= at));
            }
        }
    }

    /// The characters of the code on the line a row starts, over the parts folded in it.
    fn line_at(&self, row: usize) -> Range<usize> {
        let start = self.rows[row].range.start;
        let end = self.rows[row..]
            .iter()
            .skip(1)
            .take_while(|row| row.number.is_none())
            .last()
            .unwrap_or(&self.rows[row])
            .range
            .end;
        self.shown.source(start)..self.shown.source(end)
    }

    /// `findFold(state, from, to)`: the first folded part on the line.
    fn closed_on(&self, line: &Range<usize>) -> Option<usize> {
        (0..self.closed.len())
            .filter(|part| (line.start..=line.end).contains(&self.closed[*part].start))
            .min_by_key(|part| {
                (
                    self.closed[*part].start,
                    std::cmp::Reverse(self.closed[*part].end),
                )
            })
    }

    /// Folds the line the row is of, or opens it.
    fn toggle_fold(&mut self, row: i32) {
        let row = usize::try_from(row).unwrap_or_default();
        let Some(row) = (0..=row.min(self.rows.len().saturating_sub(1)))
            .rev()
            .find(|row| self.rows.get(*row).is_some_and(|row| row.number.is_some()))
        else {
            return;
        };
        let line = self.line_at(row);
        if let Some(part) = self.closed_on(&line) {
            self.closed.remove(part);
        } else if let Some(hidden) = foldable(&self.folds, &line) {
            self.closed.push(hidden);
        } else {
            return;
        }
        self.fold();
    }

    /// `diagnosticsFor(state)`: what to underline, on the attribute that causes the issue or on
    /// the element's name.
    fn mark(&mut self) {
        self.marks.clear();
        for (element, layer) in self.elements.iter().zip(&self.layers) {
            let Some(layer) = layer else { continue };
            for issue in self.issues.iter().filter(|issue| issue.node == *layer) {
                let attribute = issue.props.iter().find_map(|prop| {
                    element.attributes.iter().find(|(name, _)| {
                        self.source[name.clone()].iter().copied().eq(prop.chars())
                    })
                });
                let range = attribute.map_or(&element.name, |(_, whole)| whole).clone();
                let known = |mark: &Mark| mark.range == range && mark.message == issue.message;
                if !self.marks.iter().any(known) {
                    self.marks.push(Mark {
                        range,
                        error: issue.error,
                        message: issue.message.clone(),
                    });
                }
            }
        }
        // An error lies over a warning.
        self.marks.sort_by_key(|mark| mark.error);
    }

    /// What is wrong with the code at a place in the view.
    fn tips(&self, line: i32, column: i32) -> Vec<CodeTipData> {
        let at = self.shown.source(self.at(line, column));
        let mut marks: Vec<&Mark> = self
            .marks
            .iter()
            .filter(|mark| mark.range.contains(&at))
            .collect();
        marks.sort_by_key(|mark| mark.range.start);
        marks
            .iter()
            .map(|mark| CodeTipData {
                error: mark.error,
                text: mark.message.as_str().into(),
            })
            .collect()
    }

    fn marked(&self) -> Vec<CodeMarkData> {
        let mut out = Vec::new();
        for mark in &self.marks {
            let hides =
                |part: &Range<usize>| part.start <= mark.range.start && part.end >= mark.range.end;
            if self.closed.iter().any(hides) {
                continue;
            }
            let shown = self.shown.place(mark.range.start)..self.shown.place(mark.range.end);
            for line in self.visible() {
                let row = &self.rows[line];
                if shown.start >= row.range.end || shown.end <= row.range.start {
                    continue;
                }
                let from = self.column(row, shown.start);
                // The space a line breaks after takes no underline.
                let mut end = shown.end.min(row.range.end);
                while end > row.range.start && self.code[end - 1] == ' ' {
                    end -= 1;
                }
                out.push(CodeMarkData {
                    line: line as i32,
                    column: from as i32,
                    columns: self.column(row, end).saturating_sub(from) as i32,
                    error: mark.error,
                });
            }
        }
        out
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
                        Kind::Folded => 7,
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
                    fold: {
                        let code = self.line_at(line);
                        if self.closed_on(&code).is_some() {
                            2
                        } else {
                            i32::from(foldable(&self.folds, &code).is_some())
                        }
                    },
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
        sync_rows(ui.get_marks(), self.marked(), |m| ui.set_marks(m));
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

/// A value the shown layers use: a colour or a font.
#[derive(Clone, Debug, PartialEq)]
struct UsedValue {
    color: Option<slint::Color>,
    name: String,
    value: String,
    usage: &'static str,
}

/// So many layers are looked through, and so many values listed.
const MOST_LAYERS: usize = 400;
const MOST_VALUES: usize = 8;

/// The colours and fonts of `ids` and the layers in them, each once, in the order they come.
fn used_values(graph: &Graph, ids: &[JsString]) -> Vec<UsedValue> {
    use super::panels::{hex, kind, num, number_text, slint_color};
    let mut found: Vec<UsedValue> = Vec::new();
    let mut left = MOST_LAYERS;
    let mut waiting: Vec<&JsString> = ids.iter().rev().collect();
    while let Some(id) = waiting.pop() {
        let Some(node) = graph.node(id) else { continue };
        if left == 0 || found.len() >= MOST_VALUES {
            break;
        }
        left -= 1;
        if node.visible.value() == Some(&false) {
            continue;
        }
        let is_text = kind(node) == "TEXT";
        let named = |path: String| {
            let id = super::variables::binding::bound_id(node, &path)?;
            Some(graph.vars().variables().get(&id)?.name.spelled())
        };
        let mut add = |value: UsedValue| {
            if !found.contains(&value) {
                found.push(value);
            }
        };
        let mut color =
            |path: &str, index: usize, color: &Color, opacity: f64, usage: &'static str| {
                let code = format!("#{}", hex(color));
                add(UsedValue {
                    color: Some(slint_color(color, opacity)),
                    name: named(format!("{path}/{index}/color")).unwrap_or_else(|| code.clone()),
                    value: code,
                    usage,
                });
            };
        for (index, fill) in node.fills.value().into_iter().flatten().enumerate() {
            if fill.visible && fill.type_.as_str() == "SOLID" {
                let usage = if is_text {
                    tr("tools", "text", "Text")
                } else {
                    tr("panels", "fill", "Fill")
                };
                color("fills", index, &fill.color, fill.opacity, usage);
            }
        }
        for (index, stroke) in node.strokes.value().into_iter().flatten().enumerate() {
            if stroke.visible {
                let usage = tr("panels", "stroke", "Stroke");
                color("strokes", index, &stroke.color, stroke.opacity, usage);
            }
        }
        if is_text && let Some(family) = node.font_family.value() {
            add(UsedValue {
                color: None,
                name: family.spelled(),
                value: format!(
                    "{}, {} px",
                    number_text(num(&node.font_weight)),
                    number_text(num(&node.font_size))
                ),
                usage: "",
            });
        }
        waiting.extend(node.child_ids.value().into_iter().flatten().rev());
    }
    // Colours first, as the panel lists them.
    found.sort_by_key(|value| value.color.is_none());
    found.truncate(MOST_VALUES);
    found
}

/// What an agent gets: which layer this is, the values it uses by name, then the code.
fn for_agent(
    graph: &Graph,
    page: &str,
    ids: &[JsString],
    values: &[UsedValue],
    language: &str,
    code: &str,
) -> String {
    use super::panels::{name_of, num, number_text};
    let mut out = String::from("Pairdraw layers:\n");
    for id in ids {
        if let Some(node) = graph.node(id) {
            out.push_str(&format!(
                "- \"{}\" (id {}, {} x {}), page \"{page}\"\n",
                name_of(node),
                id.spelled(),
                number_text(num(&node.width).round()),
                number_text(num(&node.height).round()),
            ));
        }
    }
    if !values.is_empty() {
        out.push_str("\nValues in use:\n");
        for value in values {
            let usage = if value.usage.is_empty() {
                String::new()
            } else {
                format!(" ({})", value.usage)
            };
            if value.name == value.value {
                out.push_str(&format!("- {}{usage}\n", value.value));
            } else {
                out.push_str(&format!("- {}: {}{usage}\n", value.name, value.value));
            }
        }
    }
    out.push_str(&format!("\n```{language}\n{}\n```\n", code.trim_end()));
    out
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
/// stylesheet, whose images are named as files; with the layer each element draws, in order.
pub(super) fn layer_code(
    graph: &Graph,
    ids: &[JsString],
    source: &str,
    styling: &str,
    icons: &str,
) -> Result<(String, Vec<Option<String>>), String> {
    let ids: Vec<String> = ids.iter().map(JsString::spelled).collect();
    let styling = Some(
        if styling == "tailwind" {
            "tailwind"
        } else {
            "css"
        }
        .to_owned(),
    );
    if source == "html-css" || source == "css" {
        let options = dom_css_layers::MarkupOptions {
            styling,
            ..dom_css_layers::MarkupOptions::default()
        };
        let markup = dom_css_layers::layer_markup(graph, &ids, &options)?;
        if source == "css" {
            return Ok((markup.css, Vec::new()));
        }
        // The stylesheet's own element comes first and draws no layer.
        let style = (!markup.css.is_empty()).then_some(None);
        let layers = style.into_iter().chain(markup.layer_ids).collect();
        let code = if markup.css.is_empty() {
            markup.html
        } else {
            format!("<style>\n{}\n</style>\n\n{}", markup.css, markup.html)
        };
        return Ok((code, layers));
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
    let layers = components
        .iter()
        .flat_map(|component| &component.files)
        .flat_map(|file| file.layer_ids.iter().flatten().cloned())
        .collect();
    Ok((files.join("\n"), layers))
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
            "css" => Language::Style,
            "html-css" | "vue" => Language::Markup,
            _ => Language::Script,
        };
        let mut view = self.code.borrow_mut();
        view.show(&self.u6.code_text, language, self.u6.code_layers.clone());
        view.draw(&ui);
        drop(view);
        let status = if components {
            text_or("code", "generatedReadOnly", "Generated, read only")
        } else {
            text_or("code", "jsxUpToDate", "Up to date")
        };
        window
            .global::<Panels>()
            .set_code_generated_label(status.into());
        self.show_code_issues();
        self.show_code_values();
    }

    /// Underlines the code whose layers have design issues, while it shows.
    pub(super) fn show_code_issues(&self) {
        if self.u6.properties_tab != "code" {
            return;
        }
        let messages = DesignCheckMessages::new(&super::locale());
        let source = self.u6.code_source.as_str();
        let mut issues = Vec::new();
        self.page_issues(&mut |issue| issues.push(layer_issue(issue, source, &messages)));
        self.with_code_view(|view| {
            view.issues = issues;
            view.mark();
        });
    }

    /// `copyReference(JSX_REFERENCE)`: its button shows a check for two seconds.
    pub(super) fn copy_jsx_reference(&mut self) {
        let Some(window) = self.window() else { return };
        let text = JSX_REFERENCE_FILE
            .split_once("-->\n\n")
            .map_or(JSX_REFERENCE_FILE, |(_, text)| text);
        if let Err(error) = self.u6.os_clipboard.write_text(text) {
            let message = text_or("code", "copyFailed", "Could not copy: {error}")
                .replace("{error}", &error.message);
            self.toast(&message, ToastTone::Error);
            return;
        }
        window.global::<Code>().set_reference_copied(true);
        let weak = window.as_weak();
        self.reference_timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_secs(2),
            move || {
                if let Some(window) = weak.upgrade() {
                    window.global::<Code>().set_reference_copied(false);
                }
            },
        );
    }

    /// A word of the language switch: `css`, `tailwind`, `jsx`, `html`, or `again`.
    fn choose_code_language(&mut self, language: &str) {
        let (source, styling) = match language {
            "css" => ("css", "inline"),
            "tailwind" => ("html-css", "tailwind"),
            "jsx" => ("design-jsx", "inline"),
            "html" => ("html-css", "inline"),
            _ => {
                self.refresh_code_panel();
                return;
            }
        };
        styling.clone_into(&mut self.u6.code_styling);
        self.set_code_source(source);
    }

    fn show_code_values(&self) {
        let (Some(window), Some(app)) = (self.window(), self.app()) else {
            return;
        };
        let app = app.borrow();
        let rows = used_values(app.document.graph(), &app.editor.state.selected_ids)
            .into_iter()
            .map(|value| CodeValueData {
                colour: value.color.is_some(),
                swatch: value.color.unwrap_or_default(),
                name: value.name.into(),
                value: value.value.into(),
                usage: value.usage.into(),
            })
            .collect();
        let ui = window.global::<Code>();
        sync_rows(ui.get_values(), rows, |rows| ui.set_values(rows));
    }

    /// Copies the code with the layer's name, place and values, ready for an agent to build from.
    fn copy_code_for_agent(&mut self) {
        let text = {
            let Some(app) = self.app() else { return };
            let app = app.borrow();
            let graph = app.document.graph();
            let ids = &app.editor.state.selected_ids;
            let page = graph
                .node(&app.editor.state.current_page_id)
                .map(super::panels::name_of)
                .unwrap_or_default();
            let language = match self.u6.code_source.as_str() {
                "css" => "css",
                "html-css" => "html",
                "vue" => "vue",
                _ => "jsx",
            };
            for_agent(
                graph,
                &page,
                ids,
                &used_values(graph, ids),
                language,
                &self.u6.code_text,
            )
        };
        match self.u6.os_clipboard.write_text(&text) {
            Ok(()) => self.toast(native("panelCopiedForAgent"), ToastTone::Default),
            Err(error) => {
                let message = text_or("code", "copyFailed", "Could not copy: {error}")
                    .replace("{error}", &error.message);
                self.toast(&message, ToastTone::Error);
            }
        }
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
            let selected = view.selection();
            view.source[view.shown.source(selected.start)..view.shown.source(selected.end)]
                .iter()
                .collect()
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
    {
        let with = with.clone();
        ui.on_toggle_fold(move |line| {
            with(&|shell| shell.with_code_view(|view| view.toggle_fold(line)));
        });
    }
    {
        let with = with.clone();
        ui.on_hover(move |line, column| {
            with(&|shell| {
                let Some(window) = shell.window() else { return };
                let ui = window.global::<Code>();
                let tips = shell.code.borrow().tips(line, column);
                sync_rows(ui.get_tips(), tips, |m| ui.set_tips(m));
            });
        });
    }
    {
        let with = with.clone();
        ui.on_copy_reference(move || with(&|shell| shell.copy_jsx_reference()));
    }
    {
        let with = with.clone();
        ui.on_choose_language(move |language| with(&|shell| shell.choose_code_language(&language)));
    }
    {
        let with = with.clone();
        ui.on_copy_for_agent(move || with(&|shell| shell.copy_code_for_agent()));
    }
    ui.on_copy(move || with(&|shell| shell.copy_code_selection()));
}

/// The texts that stay the same while the app runs.
pub(super) fn apply_labels(window: &MainWindow) {
    let ui = window.global::<Code>();
    ui.set_icons_label(text_or("code", "iconPackage", "Icons").into());
    ui.set_empty_label(text_or("code", "noSelection", "Select a layer to see its code").into());
    ui.set_reference_label(
        text_or(
            "code",
            "copyJSXReference",
            "Copy JSX prop reference to clipboard",
        )
        .into(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(code: &str, language: Language) -> Vec<(String, Kind)> {
        let letters: Vec<char> = code.chars().collect();
        read(&letters, language)
            .spans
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
