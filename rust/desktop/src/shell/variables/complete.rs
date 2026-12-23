//! Which rows a formula field's completion list holds and when it is open: the sources of
//! `formula-field/dialects` and what CodeMirror's `autocompletion` does with them.

use std::cmp::Ordering;

use dom_css_tokens::{ValueTokenKind, value_tokens};
use scene_graph::scene::components::locale_compare;
use scene_graph::scene::variables::formula::tokens::{Token, TokenKind, tokens};

/// What a match loses for the way it matches (`Penalty`).
const NOT_FULL: i64 = -100;
const BY_WORD: i64 = -100;
const CASE_FOLD: i64 = -200;
const NOT_START: i64 = -700;
const GAP: i64 = -1100;
/// How far apart two sections stand, more than any two matches.
const SECTION: i64 = 100_000;
/// Only the start of a long label is searched, in UTF-16 units.
const SEARCHED: usize = 200;
/// The rows drawn at once; the arrows bring the next ones.
const DRAWN: usize = 100;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn is(unit: Option<&u16>, sign: u8) -> bool {
    unit == Some(&u16::from(sign))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Syntax {
    Formula,
    Css,
}

/// A variable the field can name or a function it can call.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Offer {
    pub label: String,
    /// The heading it stands under; empty for none.
    pub section: String,
    pub detail: String,
    pub insert: String,
    pub function: bool,
}

/// The matched parts of a label, in UTF-16 units.
type Matched = Vec<(usize, usize)>;

/// One row of the list, and the text it puts in place of `from..to`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CompletionOption {
    pub label: String,
    pub section: String,
    pub detail: String,
    pub insert: String,
    pub from: usize,
    pub to: usize,
    /// The parts of the label the typed text matched, in UTF-16 units.
    pub matched: Vec<(usize, usize)>,
}

/// What happened in the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Typed,
    Backspace,
    /// The list was asked for.
    Asked,
    /// Anything else: a paste, a deletion forward, a line break.
    Other,
}

/// Where the typed text starts, which filters the list, and where a chosen row replaces from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Range {
    from: usize,
    replace: usize,
    /// Inside braces or `var(`, where no function goes.
    variables_only: bool,
}

/// The list while the text at the caret still belongs to it. It outlives a moment without a match.
#[derive(Clone, Debug)]
struct Source {
    syntax: Syntax,
    range: Range,
    offers: Vec<Offer>,
    asked: bool,
    /// Deleting back past it closes the list.
    limit: usize,
    /// The text before the range, which stays as it was.
    before: Vec<u16>,
    at: usize,
}

/// The completion list under a formula field.
#[derive(Clone, Debug, Default)]
pub(super) struct Completion {
    pub key: String,
    source: Option<Source>,
    pub options: Vec<CompletionOption>,
    pub current: usize,
}

impl Completion {
    /// The list after a change of the field `key`, whose caret is at `at`.
    pub fn after(
        self,
        key: &str,
        (syntax, source): (Syntax, &str),
        at: usize,
        change: Change,
        offers: impl FnOnce() -> Vec<Offer>,
    ) -> Completion {
        let source = units(source);
        let at = at.min(source.len());
        let held = self
            .source
            .filter(|held| self.key == key && held.syntax == syntax);
        let next = match change {
            Change::Other => None,
            Change::Asked => Source::open(syntax, &source, at, true, offers),
            Change::Typed | Change::Backspace => match held {
                None if change == Change::Backspace => None,
                None => Source::open(syntax, &source, at, false, offers),
                Some(held) => {
                    let from = held.range.from;
                    let stays = at >= from && source.get(..from) == Some(held.before.as_slice());
                    let left = change == Change::Backspace && (held.at == from || at < held.limit);
                    if left || (!stays && change == Change::Backspace) {
                        None
                    } else if !stays {
                        Source::open(syntax, &source, at, false, offers)
                    } else if reads_on(syntax, held.range.variables_only, &source[from..at]) {
                        Some(Source { at, ..held })
                    } else {
                        Source::open(syntax, &source, at, held.asked, offers)
                    }
                }
            },
        };
        Completion {
            key: key.to_owned(),
            options: next
                .as_ref()
                .map(|next| next.options(&source))
                .unwrap_or_default(),
            source: next,
            current: 0,
        }
    }

    /// The caret after `by` steps from the chosen row, which goes round at the ends.
    pub fn step(&mut self, forward: bool) {
        let last = self.options.len().saturating_sub(1);
        self.current = match (forward, self.current) {
            (true, at) if at >= last => 0,
            (true, at) => at + 1,
            (false, 0) => last,
            (false, at) => at - 1,
        };
    }

    /// A page of `rows` up or down, which stops at the ends.
    pub fn page(&mut self, forward: bool, rows: usize) {
        let last = self.options.len().saturating_sub(1);
        self.current = if forward {
            (self.current + rows).min(last)
        } else {
            self.current.saturating_sub(rows)
        };
    }

    /// The rows drawn: a hundred around the chosen one (`rangeAroundSelected`).
    pub fn drawn(&self) -> std::ops::Range<usize> {
        let total = self.options.len();
        if total <= DRAWN {
            0..total
        } else if self.current <= total / 2 {
            let page = self.current / DRAWN;
            page * DRAWN..(page + 1) * DRAWN
        } else {
            let page = (total - self.current) / DRAWN;
            total - (page + 1) * DRAWN..total - page * DRAWN
        }
    }
}

impl Source {
    fn open(
        syntax: Syntax,
        source: &[u16],
        at: usize,
        asked: bool,
        offers: impl FnOnce() -> Vec<Offer>,
    ) -> Option<Source> {
        let range = match syntax {
            Syntax::Formula => formula_range(source, at, asked),
            Syntax::Css => css_range(source, at, asked),
        }?;
        let mut offers = offers();
        offers.retain(|offer| !(range.variables_only && offer.function));
        Some(Source {
            syntax,
            range,
            offers,
            asked,
            limit: at.min(range.from + usize::from(!asked)),
            before: source[..range.from].to_vec(),
            at,
        })
    }

    fn options(&self, source: &[u16]) -> Vec<CompletionOption> {
        let Range {
            from,
            replace,
            variables_only,
        } = self.range;
        let at = self.at;
        let next = source.get(at);
        let closes = variables_only
            && match self.syntax {
                Syntax::Formula => is(next, b'}'),
                Syntax::Css => is(next, b')'),
            };
        matching(&self.offers, &text(&source[from..at]))
            .into_iter()
            .map(|(offer, matched)| CompletionOption {
                label: offer.label.clone(),
                section: offer.section.clone(),
                detail: offer.detail.clone(),
                // A formula's call whose `(` is already there takes its name alone.
                insert: if self.syntax == Syntax::Formula && offer.function && is(next, b'(') {
                    offer.label.clone()
                } else {
                    offer.insert.clone()
                },
                from: replace,
                to: at + usize::from(closes),
                matched,
            })
            .collect()
    }
}

/// Whether the text still filters the same list (`validFor`).
fn reads_on(syntax: Syntax, braced: bool, typed: &[u16]) -> bool {
    text(typed).chars().all(|c| match syntax {
        Syntax::Css => c.is_ascii_alphanumeric() || c == '_' || c == '-',
        Syntax::Formula if braced => c != '{' && c != '}',
        Syntax::Formula => c.is_alphanumeric() || matches!(c, '_' | '$' | '/'),
    })
}

/// The offers the typed text matches with the matched parts: those without a section first, then
/// by section, the best match first (`sortOptions`).
fn matching<'a>(offers: &'a [Offer], query: &str) -> Vec<(&'a Offer, Matched)> {
    let mut matcher = Matcher::new(query);
    let mut found: Vec<(i64, &Offer, Matched)> = offers
        .iter()
        .filter_map(|offer| {
            matcher
                .score(&offer.label)
                .map(|(score, matched)| (score, offer, matched))
        })
        .collect();
    let mut sections: Vec<Vec<u16>> = found
        .iter()
        .filter(|(_, offer, _)| !offer.section.is_empty())
        .map(|(_, offer, _)| units(&offer.section))
        .collect();
    sections.sort();
    sections.dedup();
    for (score, offer, _) in &mut found {
        if let Ok(place) = sections.binary_search(&units(&offer.section)) {
            *score -= SECTION * i64::try_from(place + 1).unwrap_or(i64::MAX / SECTION);
        }
    }
    found.sort_by(|(a, left, _), (b, right, _)| {
        b.cmp(a).then_with(|| {
            locale_compare(&units(&left.label), &units(&right.label))
                .partial_cmp(&0.0)
                .unwrap_or(Ordering::Equal)
        })
    });
    found
        .into_iter()
        .map(|(_, offer, matched)| (offer, matched))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Letter {
    None,
    Upper,
    Lower,
}

/// CodeMirror's `FuzzyMatcher`.
struct Matcher {
    pattern: Vec<u16>,
    chars: Vec<char>,
    folded: Vec<char>,
    /// Kept between labels, as the original keeps it: once a label had a letter at the start of a
    /// word, a gap between matched words counts for every label after it.
    by_word: Vec<usize>,
}

impl Matcher {
    fn new(pattern: &str) -> Matcher {
        let fold = |c: char| {
            let upper: String = c.to_uppercase().collect();
            if upper == String::from(c) {
                c.to_lowercase().next().unwrap_or(c)
            } else {
                upper.chars().next().unwrap_or(c)
            }
        };
        Matcher {
            pattern: units(pattern),
            chars: pattern.chars().collect(),
            folded: pattern.chars().map(fold).collect(),
            by_word: Vec::new(),
        }
    }

    /// How well the label matches, higher is better, and which parts of it do.
    fn score(&mut self, label: &str) -> Option<(i64, Matched)> {
        if self.pattern.is_empty() {
            return Some((NOT_FULL, Vec::new()));
        }
        let word = units(label);
        let length = i64::try_from(word.len()).unwrap_or(i64::MAX / 2);
        let typed = self.pattern.len();
        if word.len() < typed {
            return None;
        }
        let count = self.chars.len();
        // One character matches only at the start.
        if count == 1 {
            let first = label.chars().next()?;
            let size = first.len_utf16();
            let full = if size == word.len() { 0 } else { NOT_FULL };
            let fold = if first == self.chars[0] {
                0
            } else if first == self.folded[0] {
                CASE_FOLD
            } else {
                return None;
            };
            return Some((full + fold, vec![(0, size)]));
        }
        let direct = word
            .windows(typed)
            .position(|part| part == self.pattern.as_slice());
        if direct == Some(0) {
            let full = if word.len() == typed { 0 } else { NOT_FULL };
            return Some((full, vec![(0, typed)]));
        }
        let mut places = Vec::with_capacity(label.len());
        let mut at = 0;
        for c in label.chars() {
            if at >= word.len().min(SEARCHED) {
                break;
            }
            places.push((at, c));
            at += c.len_utf16();
        }
        let fits = |index: usize, c: char| {
            self.chars.get(index) == Some(&c) || self.folded.get(index) == Some(&c)
        };
        let mut any = Vec::new();
        if direct.is_none() {
            for &(at, c) in &places {
                if fits(any.len(), c) {
                    any.push(at);
                }
            }
            if any.len() < count {
                return None;
            }
        }

        let has_lower = word
            .iter()
            .any(|unit| (u16::from(b'a')..=u16::from(b'z')).contains(unit));
        let (mut words, mut words_folded, mut words_touch) = (0, false, true);
        let (mut run, mut run_start, mut run_end) = (0, 0, 0);
        let mut previous = Letter::None;
        for &(at, c) in &places {
            if words == count {
                break;
            }
            if direct.is_none() && run < count {
                if fits(run, c) {
                    if run == 0 {
                        run_start = at;
                    }
                    run_end = at + 1;
                    run += 1;
                } else {
                    run = 0;
                }
            }
            let kind = letter(c);
            if at == 0
                || kind == Letter::Upper && has_lower
                || previous == Letter::None && kind != Letter::None
            {
                if fits(words, c) {
                    words_folded |= self.chars[words] != c;
                    if words < self.by_word.len() {
                        self.by_word[words] = at;
                    } else {
                        self.by_word.push(at);
                    }
                    words += 1;
                } else if !self.by_word.is_empty() {
                    words_touch = false;
                }
            }
            previous = kind;
        }

        let fold = if words_folded { CASE_FOLD } else { 0 };
        let places = |found: &[usize]| {
            let mut parts: Matched = Vec::new();
            for &at in found {
                let size = char::decode_utf16(word[at..].iter().copied())
                    .next()
                    .and_then(Result::ok)
                    .map_or(1, char::len_utf16);
                match parts.last_mut() {
                    Some(last) if last.1 == at => last.1 = at + size,
                    _ => parts.push((at, at + size)),
                }
            }
            parts
        };
        if words == count && self.by_word[0] == 0 && words_touch {
            return Some((BY_WORD + fold - length, places(&self.by_word)));
        }
        if run == count && run_start == 0 {
            let full = if run_end == word.len() { 0 } else { NOT_FULL };
            return Some((CASE_FOLD - length + full, vec![(0, run_end)]));
        }
        if let Some(direct) = direct {
            return Some((NOT_START - length, vec![(direct, direct + typed)]));
        }
        if run == count {
            return Some((CASE_FOLD + NOT_START - length, vec![(run_start, run_end)]));
        }
        if words == count {
            let gap = if words_touch { 0 } else { GAP };
            return Some((
                BY_WORD + fold + NOT_START + gap - length,
                places(&self.by_word),
            ));
        }
        if count == 2 {
            return None;
        }
        let start = if any[0] == 0 { 0 } else { NOT_START };
        Some((start + CASE_FOLD + GAP - length, places(&any)))
    }
}

fn letter(c: char) -> Letter {
    if u32::from(c) < 0xff {
        return match c {
            '0'..='9' | 'a'..='z' => Letter::Lower,
            'A'..='Z' => Letter::Upper,
            _ => Letter::None,
        };
    }
    if !c.to_lowercase().eq([c]) {
        Letter::Upper
    } else if !c.to_uppercase().eq([c]) {
        Letter::Lower
    } else {
        Letter::None
    }
}

/// Variables and functions complete wherever an operand goes; inside braces only variables do.
fn formula_range(source: &[u16], at: usize, asked: bool) -> Option<Range> {
    let plain = |from| Range {
        from,
        replace: from,
        variables_only: false,
    };
    let all = tokens(source);
    let Some(index) = all.iter().rposition(|token| token.from < at) else {
        return Some(plain(at));
    };
    let last = &all[index];
    // An open reference runs to the line's end while it is typed.
    if last.kind == TokenKind::Reference && !source[last.from..at].contains(&u16::from(b'}')) {
        return Some(Range {
            from: last.from + 1,
            replace: last.from,
            variables_only: true,
        });
    }
    if last.to >= at
        && let Some(from) = path_start(&all, index)
    {
        return Some(plain(from));
    }
    let operand = match last.kind {
        TokenKind::Operator | TokenKind::Comma => true,
        // A logic word must be finished, with a space after it, before it takes an operand.
        TokenKind::Keyword => last.to < at,
        TokenKind::Paren => last.text == [u16::from(b'(')],
        _ => false,
    };
    (operand || asked).then(|| plain(at))
}

/// The start of a path being typed, such as `space/ba`, which reads as names joined by `/`, or of
/// a function's name without its `(`.
fn path_start(all: &[Token], index: usize) -> Option<usize> {
    let part = |token: &Token| {
        token.kind == TokenKind::Name
            || token.kind == TokenKind::Operator && token.text == [u16::from(b'/')]
    };
    if all[index].kind == TokenKind::Function {
        return Some(all[index].from);
    }
    if !part(&all[index]) {
        return None;
    }
    let mut first = index;
    while first > 0 && all[first - 1].to == all[first].from && part(&all[first - 1]) {
        first -= 1;
    }
    (all[first].kind == TokenKind::Name).then(|| all[first].from)
}

/// Token names complete while a name or `var(` is typed and wherever a value goes.
fn css_range(source: &[u16], at: usize, asked: bool) -> Option<Range> {
    let plain = |from| Range {
        from,
        replace: from,
        variables_only: false,
    };
    let all = value_tokens(&text(source));
    let Some(index) = all.iter().rposition(|token| token.from < at) else {
        return Some(plain(at));
    };
    let token = &all[index];
    let ends = token.to >= at;
    // A `-` at the caret may be the start of a custom property.
    let minus = token.kind == ValueTokenKind::Operator && token.text == "-";
    let typed = ends
        && (minus
            || matches!(
                token.kind,
                ValueTokenKind::Property | ValueTokenKind::Keyword
            ));
    let paren = if token.kind == ValueTokenKind::Property && ends {
        index.checked_sub(1)
    } else {
        Some(index)
    };
    let open_var = paren.and_then(|index| {
        let (name, paren) = (all.get(index.checked_sub(1)?)?, all.get(index)?);
        (paren.text == "("
            && name.kind == ValueTokenKind::Function
            && name.to == paren.from
            && name.text == "var")
            .then_some(name.from)
    });
    if let Some(replace) = open_var {
        return Some(Range {
            from: if typed { token.from } else { at },
            replace,
            variables_only: true,
        });
    }
    if typed {
        return Some(plain(token.from));
    }
    let operand = matches!(
        token.kind,
        ValueTokenKind::Separator | ValueTokenKind::Operator
    ) || token.text == "(";
    (operand || asked).then(|| plain(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(label: &str, section: &str, insert: &str, function: bool) -> Offer {
        Offer {
            label: label.to_owned(),
            section: section.to_owned(),
            detail: String::new(),
            insert: insert.to_owned(),
            function,
        }
    }

    fn offers() -> Vec<Offer> {
        vec![
            offer("space/md", "Tokens", "{space/md}", false),
            offer("space/lg", "Tokens", "{space/lg}", false),
            offer("if", "Functions", "if(", true),
        ]
    }

    fn typed(syntax: Syntax, source: &str, offers: Vec<Offer>) -> Vec<CompletionOption> {
        let at = units(source).len();
        Completion::default()
            .after("k", (syntax, source), at, Change::Typed, || offers)
            .options
    }

    fn formula(source: &str) -> Vec<(String, usize, usize)> {
        typed(Syntax::Formula, source, offers())
            .into_iter()
            .map(|option| (option.insert, option.from, option.to))
            .collect()
    }

    fn labels(offers: &[(&str, &str)], query: &str) -> Vec<String> {
        let offers: Vec<Offer> = offers
            .iter()
            .map(|(label, section)| offer(label, section, label, false))
            .collect();
        matching(&offers, query)
            .into_iter()
            .map(|(offer, _)| offer.label.clone())
            .collect()
    }

    #[test]
    fn formula_completes_where_an_operand_goes() {
        assert_eq!(formula("16"), []);
        assert_eq!(formula("16 + ").len(), 3);
        assert_eq!(formula("16 + space/m"), [("{space/md}".to_owned(), 5, 12)]);
        assert_eq!(formula("{sp").len(), 2);
        assert_eq!(formula("{space/l")[0], ("{space/lg}".to_owned(), 0, 8));
        assert_eq!(formula("i")[0].0, "if(");
        assert_eq!(formula("{space/md}"), []);
    }

    #[test]
    fn css_completes_inside_an_open_var() {
        let offers = || {
            vec![
                offer("calc", "", "calc(", true),
                offer("--space-md", "Tokens", "var(--space-md)", false),
            ]
        };
        let inside = typed(Syntax::Css, "calc(var(--sp", offers());
        assert_eq!(inside.len(), 1);
        assert_eq!((inside[0].from, inside[0].to), (5, 13));
        assert_eq!(typed(Syntax::Css, "ca", offers())[0].insert, "calc(");
        assert_eq!(typed(Syntax::Css, "16px", offers()), []);
    }

    /// Two sections stand in the order of their names and two equal matches in the order of
    /// theirs, whatever the order in the document.
    #[test]
    fn an_empty_query_sorts_by_section_and_name() {
        let rows = [
            ("z", "Tokens"),
            ("a", "Tokens"),
            ("if", "Functions"),
            ("calc", ""),
        ];
        assert_eq!(labels(&rows, ""), ["calc", "if", "a", "z"]);
    }

    #[test]
    fn a_list_follows_what_is_typed_and_deleted() {
        let step = |held: Completion, source: &str, change| {
            held.after(
                "k",
                (Syntax::Formula, source),
                units(source).len(),
                change,
                offers,
            )
        };
        let shown = |list: &Completion| list.options.len();
        let list = step(Completion::default(), "s", Change::Typed);
        assert_eq!(shown(&list), 2);
        let list = step(list, "sx", Change::Typed);
        assert_eq!(shown(&list), 0);
        // The mistyped letter goes and the list is back.
        let list = step(list, "s", Change::Backspace);
        assert_eq!(shown(&list), 2);
        let list = step(list, "", Change::Backspace);
        assert_eq!(shown(&list), 0);
        // Deleting opens no list, asking for it does, also where no operand goes.
        assert_eq!(shown(&step(list, "16 + ", Change::Backspace)), 0);
        assert_eq!(shown(&step(Completion::default(), "16", Change::Asked)), 3);
        assert_eq!(shown(&step(Completion::default(), "s", Change::Other)), 0);
    }

    #[test]
    fn a_long_list_draws_the_rows_around_the_chosen_one() {
        let many = (0..250)
            .map(|at| offer(&format!("v{at}"), "", "", false))
            .collect::<Vec<_>>();
        let mut list =
            Completion::default().after("k", (Syntax::Formula, "v"), 1, Change::Typed, || many);
        assert_eq!(list.drawn(), 0..100);
        list.step(false);
        assert_eq!((list.current, list.drawn()), (249, 150..250));
        list.step(true);
        list.page(true, 7);
        assert_eq!(list.current, 7);
    }

    /// The rows of `ORIGINAL`, in the order of a document.
    const ROWS: &[(&str, &str)] = &[
        ("space/md", "Tokens"),
        ("space/lg", "Tokens"),
        ("Space/Gap", "Tokens"),
        ("color/brand", "Theme"),
        ("color/brand-dark", "Theme"),
        ("colorBrand", "Theme"),
        ("card-width", "Sizes"),
        ("Ärger/größe", "Sizes"),
        ("m", "Tokens"),
        ("md", "Tokens"),
        ("if", "Functions"),
        ("text", "Functions"),
        ("truthy", "Functions"),
        ("text/body", "Theme"),
        ("--space-md", "Zoo"),
        ("calc", ""),
        ("clamp", ""),
        ("日本語/色", "Theme"),
        ("Dark Brand", "brand"),
        ("xspace", "Tokens"),
    ];

    type Shown = (&'static str, &'static [(usize, usize)]);

    /// What `sortOptions` of `@codemirror/autocomplete` 6.20.3 gives for each typed text: the
    /// labels in order, each with the parts it matched.
    const ORIGINAL: &[(&str, &[Shown])] = &[
        (
            "",
            &[
                ("calc", &[]),
                ("clamp", &[]),
                ("if", &[]),
                ("text", &[]),
                ("truthy", &[]),
                ("Ärger/größe", &[]),
                ("card-width", &[]),
                ("color/brand", &[]),
                ("color/brand-dark", &[]),
                ("colorBrand", &[]),
                ("text/body", &[]),
                ("日本語/色", &[]),
                ("m", &[]),
                ("md", &[]),
                ("Space/Gap", &[]),
                ("space/lg", &[]),
                ("space/md", &[]),
                ("xspace", &[]),
                ("--space-md", &[]),
                ("Dark Brand", &[]),
            ],
        ),
        (
            "s",
            &[
                ("space/lg", &[(0, 1)]),
                ("space/md", &[(0, 1)]),
                ("Space/Gap", &[(0, 1)]),
            ],
        ),
        (
            "S",
            &[
                ("Space/Gap", &[(0, 1)]),
                ("space/lg", &[(0, 1)]),
                ("space/md", &[(0, 1)]),
            ],
        ),
        (
            "sp",
            &[
                ("space/lg", &[(0, 2)]),
                ("space/md", &[(0, 2)]),
                ("Space/Gap", &[(0, 2)]),
                ("xspace", &[(1, 3)]),
                ("--space-md", &[(2, 4)]),
            ],
        ),
        (
            "SP",
            &[
                ("space/lg", &[(0, 2)]),
                ("space/md", &[(0, 2)]),
                ("Space/Gap", &[(0, 2)]),
                ("xspace", &[(1, 3)]),
                ("--space-md", &[(2, 4)]),
            ],
        ),
        (
            "space",
            &[
                ("space/lg", &[(0, 5)]),
                ("space/md", &[(0, 5)]),
                ("Space/Gap", &[(0, 5)]),
                ("xspace", &[(1, 6)]),
                ("--space-md", &[(2, 7)]),
            ],
        ),
        (
            "space/",
            &[
                ("space/lg", &[(0, 6)]),
                ("space/md", &[(0, 6)]),
                ("Space/Gap", &[(0, 6)]),
            ],
        ),
        (
            "md",
            &[
                ("md", &[(0, 2)]),
                ("space/md", &[(6, 8)]),
                ("--space-md", &[(8, 10)]),
            ],
        ),
        ("m", &[("m", &[(0, 1)]), ("md", &[(0, 1)])]),
        ("gap", &[("Space/Gap", &[(6, 9)])]),
        ("g", &[]),
        (
            "cb",
            &[
                ("color/brand", &[(0, 1), (6, 7)]),
                ("color/brand-dark", &[(0, 1), (6, 7)]),
                ("colorBrand", &[(0, 1), (5, 6)]),
            ],
        ),
        (
            "cB",
            &[
                ("colorBrand", &[(0, 1), (5, 6)]),
                ("color/brand", &[(0, 1), (6, 7)]),
                ("color/brand-dark", &[(0, 1), (6, 7)]),
            ],
        ),
        (
            "brand",
            &[
                ("color/brand", &[(6, 11)]),
                ("color/brand-dark", &[(6, 11)]),
                ("colorBrand", &[(5, 10)]),
                ("Dark Brand", &[(5, 10)]),
            ],
        ),
        (
            "colorbrand",
            &[
                ("colorBrand", &[(0, 10)]),
                ("color/brand", &[(0, 5), (6, 11)]),
                ("color/brand-dark", &[(0, 5), (6, 11)]),
            ],
        ),
        (
            "co/br",
            &[
                ("color/brand", &[(0, 2), (5, 8)]),
                ("color/brand-dark", &[(0, 2), (5, 8)]),
            ],
        ),
        ("tx", &[]),
        ("te", &[("text", &[(0, 2)]), ("text/body", &[(0, 2)])]),
        ("ttx", &[]),
        ("rd", &[("card-width", &[(2, 4)])]),
        (
            "cdk",
            &[("color/brand-dark", &[(0, 1), (10, 11), (15, 16)])],
        ),
        ("ä", &[("Ärger/größe", &[(0, 1)])]),
        ("är", &[("Ärger/größe", &[(0, 2)])]),
        ("gr", &[("Ärger/größe", &[(6, 8)])]),
        ("größe", &[("Ärger/größe", &[(6, 11)])]),
        ("色", &[]),
        ("日", &[("日本語/色", &[(0, 1)])]),
        ("--sp", &[("--space-md", &[(0, 4)])]),
        ("-", &[("--space-md", &[(0, 1)])]),
        (
            "dark",
            &[("color/brand-dark", &[(12, 16)]), ("Dark Brand", &[(0, 4)])],
        ),
        ("space/x", &[]),
        ("clp", &[("clamp", &[(0, 2), (4, 5)])]),
        (
            "spmd",
            &[
                ("space/md", &[(0, 2), (6, 8)]),
                ("--space-md", &[(2, 4), (8, 10)]),
            ],
        ),
        (
            "ace",
            &[
                ("xspace", &[(3, 6)]),
                ("space/lg", &[(2, 5)]),
                ("space/md", &[(2, 5)]),
                ("Space/Gap", &[(2, 5)]),
                ("--space-md", &[(4, 7)]),
            ],
        ),
    ];

    #[test]
    fn rows_match_and_sort_as_in_the_original() {
        let offers: Vec<Offer> = ROWS
            .iter()
            .map(|(label, section)| offer(label, section, label, false))
            .collect();
        for (query, expected) in ORIGINAL {
            let found: Vec<(&str, Matched)> = matching(&offers, query)
                .into_iter()
                .map(|(offer, matched)| (offer.label.as_str(), matched))
                .collect();
            let expected: Vec<(&str, Matched)> = expected
                .iter()
                .map(|(label, matched)| (*label, matched.to_vec()))
                .collect();
            assert_eq!(found, expected, "{query:?}");
        }
    }
}
