//! A port of `xspattern` 3.1.0, the XSD/XPath regular expression engine fontoxpath's
//! `fn:matches` compiles its patterns with (`language: 'xpath'`).
//!
//! The grammar, the error texts and the character sets are the package's own: its
//! `src/parser.ts` (parse errors with the farthest offset and its merged expectation list), the
//! `prsc` combinators that shape those errors, `src/compiler.ts` (the jump program), `src/sets.ts`
//! (character sets from the Unicode tables in `generated/`) and `src/basic-sets.ts`.
//!
//! The program runs over codepoints with the sentinels `-1` (start) and `-2` (end) around the
//! input, so `^` and `$` match only the ends, as `xspattern` compiles them for XPath.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

use super::xpattern_data::{BLOCK_LENGTHS, BLOCK_NAMES, CATEGORIES_PACKED, CATEGORY_NAMES};

const INPUT_START_SENTINEL: i32 = -1;
const INPUT_END_SENTINEL: i32 = -2;
const MAX_CODEPOINT: i32 = 0x10_FFFF;

// Character sets.

/// A union of inclusive codepoint ranges, sorted and merged. The start and end sentinels are
/// outside the Unicode range, so only the two `^`/`$` sets contain negative values.
#[derive(Clone, Debug)]
struct Set {
    ranges: Vec<(i32, i32)>,
}

impl Set {
    fn from_ranges(ranges: &[(i32, i32)]) -> Set {
        let mut sorted = ranges.to_vec();
        sorted.sort_unstable();
        let mut merged: Vec<(i32, i32)> = Vec::with_capacity(sorted.len());
        for (first, last) in sorted {
            match merged.last_mut() {
                Some((_, merged_last)) if first <= *merged_last + 1 => {
                    *merged_last = (*merged_last).max(last);
                }
                _ => merged.push((first, last)),
            }
        }
        Set { ranges: merged }
    }

    fn empty() -> Set {
        Set { ranges: Vec::new() }
    }

    /// Every codepoint, sentinels included: the compiler's `() => true` tests.
    fn everything() -> Set {
        Set {
            ranges: vec![(i32::MIN, i32::MAX)],
        }
    }

    fn single(codepoint: i32) -> Set {
        Set {
            ranges: vec![(codepoint, codepoint)],
        }
    }

    fn range(first: i32, last: i32) -> Set {
        Set {
            ranges: vec![(first, last)],
        }
    }

    fn union(&self, other: &Set) -> Set {
        let mut ranges = Vec::with_capacity(self.ranges.len() + other.ranges.len());
        ranges.extend_from_slice(&self.ranges);
        ranges.extend_from_slice(&other.ranges);
        Set::from_ranges(&ranges)
    }

    fn union_all(sets: &[Set]) -> Set {
        let mut ranges = Vec::new();
        for set in sets {
            ranges.extend_from_slice(&set.ranges);
        }
        Set::from_ranges(&ranges)
    }

    /// Everything in the Unicode range that is not in this set; the sentinels never complement.
    fn complement(&self) -> Set {
        let mut ranges = Vec::new();
        let mut next = 0;
        for (first, last) in &self.ranges {
            if *first > next {
                ranges.push((next, first - 1));
            }
            next = last.saturating_add(1);
        }
        if next <= MAX_CODEPOINT {
            ranges.push((next, MAX_CODEPOINT));
        }
        Set::from_ranges(&ranges)
    }

    fn difference(&self, other: &Set) -> Set {
        let mut ranges = Vec::new();
        for (first, last) in &self.ranges {
            let mut next = *first;
            for (other_first, other_last) in &other.ranges {
                if *other_last < next {
                    continue;
                }
                if *other_first > *last {
                    break;
                }
                if *other_first > next {
                    ranges.push((next, other_first - 1));
                }
                next = next.max(other_last + 1);
                if next > *last {
                    break;
                }
            }
            if next <= *last {
                ranges.push((next, *last));
            }
        }
        Set::from_ranges(&ranges)
    }

    fn contains(&self, codepoint: i32) -> bool {
        let mut low = 0;
        let mut high = self.ranges.len();
        while low < high {
            let middle = (low + high) / 2;
            let (first, last) = self.ranges[middle];
            if codepoint < first {
                high = middle;
            } else if codepoint > last {
                low = middle + 1;
            } else {
                return true;
            }
        }
        false
    }
}

fn base64_value(unit: u16) -> Option<u32> {
    match unit {
        0x41..=0x5A => Some(u32::from(unit - 0x41)),
        0x61..=0x7A => Some(u32::from(unit - 0x61) + 26),
        0x30..=0x39 => Some(u32::from(unit - 0x30) + 52),
        0x2B => Some(62),
        0x2F => Some(63),
        _ => None,
    }
}

/// `unpackCategories` (`src/unpack.ts`): the packed mapping becomes one set per category and one
/// per single-letter prefix.
static CATEGORY_SETS: LazyLock<HashMap<String, Set>> = LazyLock::new(|| {
    let packed: Vec<u16> = CATEGORIES_PACKED.encode_utf16().collect();
    let mut parts: Vec<Vec<(i32, i32)>> = CATEGORY_NAMES.iter().map(|_| Vec::new()).collect();
    let mut first: i32 = 0;
    let mut index = 0;
    while index < packed.len() {
        let Some(encoded) = base64_value(packed[index]) else {
            break;
        };
        let category_index = (encoded & 0b1_1111) as i32 - 2;
        let Some(length_value) = packed.get(index + 1).and_then(|unit| base64_value(*unit)) else {
            break;
        };
        let mut length = 1 + length_value as i32;
        if encoded & 0b10_0000 != 0 {
            for shift in 0..3 {
                length += packed
                    .get(index + 2 + shift)
                    .and_then(|unit| base64_value(*unit))
                    .map_or(0, |value| (value as i32) << (6 * (shift + 1)));
            }
            index += 5;
        } else {
            index += 2;
        }
        match category_index {
            -2 => {
                let mut actual = 0;
                for codepoint in first..first + length {
                    if let Some(entry) = parts.get_mut(actual) {
                        entry.push((codepoint, codepoint));
                    }
                    actual = (actual + 1) % 2;
                }
            }
            -1 => {}
            index => {
                if let Some(entry) = parts.get_mut(index as usize) {
                    entry.push((first, first + length - 1));
                }
            }
        }
        first += length;
    }
    let mut sets = HashMap::new();
    for (index, name) in CATEGORY_NAMES.iter().enumerate() {
        let set = parts
            .get(index)
            .map_or_else(Set::empty, |ranges| Set::from_ranges(ranges));
        sets.insert((*name).to_owned(), set);
    }
    for prefix in ['L', 'M', 'N', 'P', 'Z', 'S', 'C'] {
        let mut union = Set::empty();
        for name in CATEGORY_NAMES
            .iter()
            .filter(|name| name.starts_with(prefix))
        {
            if let Some(set) = sets.get(*name) {
                union = union.union(set);
            }
        }
        sets.insert(prefix.to_string(), union);
    }
    sets
});

fn category_sets() -> &'static HashMap<String, Set> {
    &CATEGORY_SETS
}

/// `unpackBlocks`: every block name maps to its codepoint range; aliases share one set.
static BLOCK_SETS: LazyLock<HashMap<String, Set>> = LazyLock::new(|| {
    let mut by_name: HashMap<String, Vec<(i32, i32)>> = HashMap::new();
    let mut first: i32 = 0;
    for (index, name) in BLOCK_NAMES.iter().enumerate() {
        let length = BLOCK_LENGTHS.get(index).copied().unwrap_or(0) as i32;
        if let Some(name) = name {
            for alias in name.split('|') {
                by_name
                    .entry(alias.to_owned())
                    .or_default()
                    .push((first, first + length - 1));
            }
        }
        first += length;
    }
    by_name
        .into_iter()
        .map(|(name, ranges)| (name, Set::from_ranges(&ranges)))
        .collect()
});

fn block_sets() -> &'static HashMap<String, Set> {
    &BLOCK_SETS
}

fn unicode_category(identifier: &str) -> Result<Set, String> {
    category_sets()
        .get(identifier)
        .cloned()
        .ok_or_else(|| format!("{identifier} is not a valid unicode category"))
}

/// `unicodeBlock(identifier, false)`: an unknown block is an error in the XPath language.
fn unicode_block(identifier: &str) -> Result<Set, String> {
    block_sets()
        .get(identifier)
        .cloned()
        .ok_or_else(|| format!("The unicode block identifier \"{identifier}\" is not known."))
}

fn whitespace_set() -> Set {
    Set::from_ranges(&[(0x9, 0xa), (0xd, 0xd), (0x20, 0x20)])
}

/// The XML 1.1 `NameStartChar` ranges, as `src/sets.ts` lists them.
fn name_start_set() -> Set {
    let c = |character: char| character as i32;
    Set::from_ranges(&[
        (c(':'), c(':')),
        (c('A'), c('Z')),
        (c('_'), c('_')),
        (c('a'), c('z')),
        (0xC0, 0xD6),
        (0xD8, 0xF6),
        (0xF8, 0x2FF),
        (0x370, 0x37D),
        (0x37F, 0x1FFF),
        (0x200C, 0x200D),
        (0x2070, 0x218F),
        (0x2C00, 0x2FEF),
        (0x3001, 0xD7FF),
        (0xF900, 0xFDCF),
        (0xFDF0, 0xFFFD),
        (0x10000, 0xEFFFF),
    ])
}

fn name_set() -> Set {
    name_start_set().union(&Set::from_ranges(&[
        ('-' as i32, '-' as i32),
        ('.' as i32, '.' as i32),
        ('0' as i32, '9' as i32),
        (0xB7, 0xB7),
        (0x300, 0x36F),
        (0x203F, 0x2040),
    ]))
}

fn wildcard_set() -> Set {
    Set::range(0, MAX_CODEPOINT).difference(&Set::from_ranges(&[(0xA, 0xA), (0xD, 0xD)]))
}

fn multi_char(character: char) -> Option<Set> {
    let whitespace = whitespace_set();
    Some(match character {
        's' => whitespace,
        'S' => whitespace.complement(),
        'i' => name_start_set(),
        'I' => name_start_set().complement(),
        'c' => name_set(),
        'C' => name_set().complement(),
        'd' => unicode_category("Nd").unwrap_or_else(|_| Set::empty()),
        'D' => unicode_category("Nd")
            .map(|set| set.complement())
            .unwrap_or_else(|_| Set::empty()),
        'w' => {
            let mut excluded = Set::empty();
            for category in ["P", "Z", "C"] {
                if let Ok(set) = unicode_category(category) {
                    excluded = excluded.union(&set);
                }
            }
            Set::range(0, MAX_CODEPOINT).difference(&excluded)
        }
        'W' => {
            let mut excluded = Set::empty();
            for category in ["P", "Z", "C"] {
                if let Ok(set) = unicode_category(category) {
                    excluded = excluded.union(&set);
                }
            }
            Set::range(0, MAX_CODEPOINT)
                .difference(&excluded)
                .complement()
        }
        _ => return None,
    })
}

// The parse result and its combinators (`prsc/src/parser-combinators.ts`).

#[derive(Clone, Debug)]
enum Fail {
    Expected {
        offset: usize,
        expected: Vec<String>,
        fatal: bool,
    },
    Thrown(String),
}

type Res<T> = Result<(usize, T), Fail>;
type P<'a, T> = Rc<dyn Fn(&[u16], usize) -> Res<T> + 'a>;

fn expected<T>(offset: usize, names: &[&str]) -> Res<T> {
    Err(Fail::Expected {
        offset,
        expected: names.iter().map(|name| (*name).to_owned()).collect(),
        fatal: false,
    })
}

fn read_codepoint(input: &[u16], offset: usize) -> Option<(u32, usize)> {
    let first = *input.get(offset)?;
    if let Some(second) = input.get(offset + 1)
        && (0xD800..=0xDBFF).contains(&first)
        && (0xDC00..=0xDFFF).contains(second)
    {
        let codepoint =
            0x10000 + ((u32::from(first) - 0xD800) << 10) + (u32::from(*second) - 0xDC00);
        return Some((codepoint, 2));
    }
    Some((u32::from(first), 1))
}

fn token<'a>(text: &'static str) -> P<'a, ()> {
    let want: Vec<u16> = text.encode_utf16().collect();
    Rc::new(move |input, offset| {
        let end = offset + want.len();
        if end <= input.len() && input[offset..end] == want[..] {
            Ok((end, ()))
        } else {
            expected(offset, &[text])
        }
    })
}

fn one_codepoint<'a>() -> P<'a, u32> {
    Rc::new(|input, offset| match read_codepoint(input, offset) {
        Some((codepoint, length)) => Ok((offset + length, codepoint)),
        None => expected(offset, &["any character"]),
    })
}

fn map<'a, T: 'a, U: 'a>(parser: P<'a, T>, mapper: impl Fn(T) -> U + 'a) -> P<'a, U> {
    Rc::new(move |input, offset| {
        let (end, value) = parser(input, offset)?;
        Ok((end, mapper(value)))
    })
}

fn filter<'a, T: 'a>(
    parser: P<'a, T>,
    predicate: impl Fn(&T) -> bool + 'a,
    names: &'static [&'static str],
) -> P<'a, T> {
    Rc::new(move |input, offset| {
        let (end, value) = parser(input, offset)?;
        if predicate(&value) {
            Ok((end, value))
        } else {
            expected(offset, names)
        }
    })
}

fn or_<'a, T: 'a>(
    parsers: Vec<P<'a, T>>,
    override_expected: Option<&'static [&'static str]>,
) -> P<'a, T> {
    Rc::new(move |input, offset| {
        let mut last: Option<Fail> = None;
        for parser in &parsers {
            match parser(input, offset) {
                Ok(value) => return Ok(value),
                Err(Fail::Thrown(message)) => return Err(Fail::Thrown(message)),
                Err(Fail::Expected {
                    offset: fail_offset,
                    expected: names,
                    fatal,
                }) => {
                    if fatal {
                        return Err(Fail::Expected {
                            offset: fail_offset,
                            expected: names,
                            fatal: true,
                        });
                    }
                    let replace = match &last {
                        None => true,
                        Some(Fail::Expected {
                            offset: last_offset,
                            ..
                        }) => fail_offset > *last_offset,
                        Some(Fail::Thrown(_)) => true,
                    };
                    if replace {
                        last = Some(Fail::Expected {
                            offset: fail_offset,
                            expected: names,
                            fatal,
                        });
                    } else if override_expected.is_none()
                        && let Some(Fail::Expected {
                            offset: last_offset,
                            expected: last_names,
                            ..
                        }) = &mut last
                        && fail_offset == *last_offset
                    {
                        last_names.extend(names);
                    }
                }
            }
        }
        match last {
            Some(Fail::Expected {
                offset: fail_offset,
                mut expected,
                fatal,
            }) => {
                if let Some(names) = override_expected {
                    expected = names.iter().map(|name| (*name).to_owned()).collect();
                }
                Err(Fail::Expected {
                    offset: fail_offset,
                    expected,
                    fatal,
                })
            }
            Some(Fail::Thrown(message)) => Err(Fail::Thrown(message)),
            None => expected(offset, override_expected.unwrap_or(&[])),
        }
    })
}

fn optional<'a, T: 'a>(parser: P<'a, T>) -> P<'a, Option<T>> {
    Rc::new(move |input, offset| match parser(input, offset) {
        Ok((end, value)) => Ok((end, Some(value))),
        Err(Fail::Expected { fatal: false, .. }) => Ok((offset, None)),
        Err(error) => Err(error),
    })
}

fn star<'a, T: 'a>(parser: P<'a, T>) -> P<'a, Vec<T>> {
    Rc::new(move |input, offset| {
        let mut values = Vec::new();
        let mut next = offset;
        loop {
            match parser(input, next) {
                Ok((end, value)) => {
                    values.push(value);
                    if end == next {
                        break;
                    }
                    next = end;
                }
                Err(Fail::Expected { fatal: false, .. }) => break,
                Err(error) => return Err(error),
            }
        }
        Ok((next, values))
    })
}

fn then<'a, T1: 'a, T2: 'a, T: 'a>(
    first: P<'a, T1>,
    second: P<'a, T2>,
    join: impl Fn(T1, T2) -> T + 'a,
) -> P<'a, T> {
    Rc::new(move |input, offset| {
        let (first_end, first_value) = first(input, offset)?;
        let (second_end, second_value) = second(input, first_end)?;
        Ok((second_end, join(first_value, second_value)))
    })
}

fn then_try<'a, T1: 'a, T2: 'a, T: 'a>(
    first: P<'a, T1>,
    second: P<'a, T2>,
    join: impl Fn(T1, T2) -> Result<T, String> + 'a,
) -> P<'a, T> {
    Rc::new(move |input, offset| {
        let (first_end, first_value) = first(input, offset)?;
        let (second_end, second_value) = second(input, first_end)?;
        match join(first_value, second_value) {
            Ok(value) => Ok((second_end, value)),
            Err(message) => Err(Fail::Thrown(message)),
        }
    })
}

fn preceded<'a, TBefore: 'a, T: 'a>(before: P<'a, TBefore>, parser: P<'a, T>) -> P<'a, T> {
    then(before, parser, |_, value| value)
}

fn followed<'a, T: 'a, TAfter: 'a>(parser: P<'a, T>, after: P<'a, TAfter>) -> P<'a, T> {
    then(parser, after, |value, _| value)
}

fn plus<'a, T: 'a>(parser: P<'a, T>) -> P<'a, Vec<T>> {
    let rest = star(parser.clone());
    then(parser, rest, |first, mut values| {
        values.insert(0, first);
        values
    })
}

fn recognize<'a, T: 'a>(parser: P<'a, T>) -> P<'a, String> {
    Rc::new(move |input, offset| {
        let (end, _) = parser(input, offset)?;
        Ok((end, String::from_utf16_lossy(&input[offset..end])))
    })
}

fn peek<'a, T: 'a>(parser: P<'a, T>) -> P<'a, T> {
    Rc::new(move |input, offset| {
        let (_, value) = parser(input, offset)?;
        Ok((offset, value))
    })
}

fn not<'a>(parser: P<'a, ()>, names: &'static [&'static str]) -> P<'a, ()> {
    Rc::new(move |input, offset| match parser(input, offset) {
        Ok(_) => expected(offset, names),
        Err(Fail::Expected { fatal: false, .. }) => Ok((offset, ())),
        Err(error) => Err(error),
    })
}

fn cut<'a, T: 'a>(parser: P<'a, T>) -> P<'a, T> {
    Rc::new(move |input, offset| match parser(input, offset) {
        Ok(value) => Ok(value),
        Err(Fail::Expected {
            offset: fail_offset,
            expected: names,
            ..
        }) => Err(Fail::Expected {
            offset: fail_offset,
            expected: names,
            fatal: true,
        }),
        Err(error) => Err(error),
    })
}

fn delimited<'a, TOpen: 'a, T: 'a, TClose: 'a>(
    open: P<'a, TOpen>,
    inner: P<'a, T>,
    close: P<'a, TClose>,
    cut_after_open: bool,
) -> P<'a, T> {
    let rest = followed(inner, close);
    let rest = if cut_after_open { cut(rest) } else { rest };
    preceded(open, rest)
}

fn complete<'a, T: 'a>(parser: P<'a, T>) -> P<'a, T> {
    let end: P<'a, ()> = Rc::new(|input, offset| {
        if input.len() == offset {
            Ok((offset, ()))
        } else {
            expected(offset, &["end of input"])
        }
    });
    then(parser, end, |value, _| value)
}

fn indirect<'a, T: 'a>(cell: &Rc<RefCell<Option<P<'a, T>>>>) -> P<'a, T> {
    let cell = cell.clone();
    Rc::new(move |input, offset| {
        let parser = cell.borrow().clone();
        match parser {
            Some(parser) => parser(input, offset),
            None => Err(Fail::Thrown("xspattern parser is incomplete".to_owned())),
        }
    })
}

// Grammar.

#[derive(Clone, Debug)]
enum Atom {
    Predicate(Set),
    RegExp(RegExp),
}

#[derive(Clone, Debug)]
struct RegExp(Vec<Branch>);

type Branch = Vec<Piece>;

#[derive(Clone, Debug)]
struct Piece {
    atom: Atom,
    min: usize,
    max: Option<usize>,
}

fn parse(pattern: &str) -> Result<RegExp, String> {
    let input: Vec<u16> = pattern.encode_utf16().collect();

    let regexp_cell: Rc<RefCell<Option<P<'_, RegExp>>>> = Rc::new(RefCell::new(None));
    let parts_cell: Rc<RefCell<Option<P<'_, Vec<Set>>>>> = Rc::new(RefCell::new(None));
    let parts_hyphen_cell: Rc<RefCell<Option<P<'_, Vec<Set>>>>> = Rc::new(RefCell::new(None));
    let class_expr_cell: Rc<RefCell<Option<P<'_, Set>>>> = Rc::new(RefCell::new(None));

    // Single Character Escape.
    let single_char_esc: P<'_, u32> = {
        static ESCAPE_TARGETS: [(&str, char); 15] = [
            ("\\", '\\'),
            ("|", '|'),
            (".", '.'),
            ("-", '-'),
            ("^", '^'),
            ("?", '?'),
            ("*", '*'),
            ("+", '+'),
            ("{", '{'),
            ("}", '}'),
            ("$", '$'),
            ("(", '('),
            (")", ')'),
            ("[", '['),
            ("]", ']'),
        ];
        let characters = or_(
            ESCAPE_TARGETS
                .iter()
                .map(|(text, character)| map(token(text), move |_| *character))
                .collect(),
            None,
        );
        let inside = or_(
            vec![
                map(token("n"), |_| 0xa_u32),
                map(token("r"), |_| 0xd),
                map(token("t"), |_| 0x9),
                map(characters, |character| character as u32),
            ],
            None,
        );
        preceded(token("\\"), inside)
    };

    // The category escape's secondary letters, as its expectation list.
    let secondary_expected = |secondaries: &'static str| -> &'static [&'static str] {
        match secondaries {
            "ultmo" => &["u", "l", "t", "m", "o"],
            "nce" => &["n", "c", "e"],
            "dlo" => &["d", "l", "o"],
            "cdseifo" => &["c", "d", "s", "e", "i", "f", "o"],
            "slp" => &["s", "l", "p"],
            "mcko" => &["m", "c", "k", "o"],
            "cfon" => &["c", "f", "o", "n"],
            _ => &[],
        }
    };

    // Category identifier: `L` + an optional secondary letter, e.g. `Lu`.
    let category_identifier = |primary: &'static str, secondaries: &'static str| -> P<'_, Set> {
        let secondary = optional(filter(
            one_codepoint(),
            move |codepoint| secondaries.contains(char::from_u32(*codepoint).unwrap_or('\0')),
            secondary_expected(secondaries),
        ));
        then(token(primary), secondary, move |_, second| {
            let name = match second {
                Some(codepoint) => {
                    format!("{primary}{}", char::from_u32(codepoint).unwrap_or('\0'))
                }
                None => primary.to_owned(),
            };
            unicode_category(&name).unwrap_or_else(|_| Set::empty())
        })
    };

    let is_category = or_(
        vec![
            category_identifier("L", "ultmo"),
            category_identifier("M", "nce"),
            category_identifier("N", "dlo"),
            category_identifier("P", "cdseifo"),
            category_identifier("Z", "slp"),
            category_identifier("S", "mcko"),
            category_identifier("C", "cfon"),
        ],
        None,
    );

    let is_block_identifier_char: P<'_, ()> = map(
        filter(
            one_codepoint(),
            |codepoint| matches!(*codepoint, 0x61..=0x7A | 0x41..=0x5A | 0x30..=0x39 | 0x2D),
            &["block identifier"],
        ),
        |_| (),
    );
    let is_block: P<'_, Set> = {
        let identifier = recognize(plus(is_block_identifier_char));
        let body = map(identifier, |identifier| identifier);
        let known = body.clone();
        let _ = body;
        let resolved = Rc::new(move |input: &[u16], offset: usize| {
            let (end, identifier) = known(input, offset)?;
            match unicode_block(&identifier) {
                Ok(set) => Ok((end, set)),
                Err(message) => Err(Fail::Thrown(message)),
            }
        });
        preceded(token("Is"), resolved)
    };

    let char_prop = or_(vec![is_category, is_block], None);
    let cat_esc = delimited(token("\\p{"), char_prop.clone(), token("}"), true);
    let compl_esc = map(
        delimited(token("\\P{"), char_prop, token("}"), true),
        |set| set.complement(),
    );

    // Multi-character escape.
    let multi_char_esc: P<'_, Set> = map(
        preceded(
            token("\\"),
            or_(
                vec![
                    map(token("s"), |_| multi_char('s')),
                    map(token("S"), |_| multi_char('S')),
                    map(token("i"), |_| multi_char('i')),
                    map(token("I"), |_| multi_char('I')),
                    map(token("c"), |_| multi_char('c')),
                    map(token("C"), |_| multi_char('C')),
                    map(token("d"), |_| multi_char('d')),
                    map(token("D"), |_| multi_char('D')),
                    map(token("w"), |_| multi_char('w')),
                    map(token("W"), |_| multi_char('W')),
                ],
                None,
            ),
        ),
        |set| set.unwrap_or_else(Set::empty),
    );

    let wildcard_esc = map(token("."), |_| wildcard_set());
    let char_class_esc = or_(vec![multi_char_esc, cat_esc, compl_esc], None);

    let single_char_no_esc = filter(
        one_codepoint(),
        |codepoint| !matches!(*codepoint, 0x5B..=0x5D),
        &["unescaped character"],
    );
    let single_char = or_(
        vec![single_char_esc.clone(), single_char_no_esc.clone()],
        None,
    );

    // Character range.
    let single_char_hyphen_as_null: P<'_, Option<u32>> = or_(
        vec![map(token("-"), |_| None), map(single_char.clone(), Some)],
        None,
    );
    let char_range: P<'_, Set> = then_try(
        single_char_hyphen_as_null.clone(),
        preceded(token("-"), single_char_hyphen_as_null),
        |first, last| match (first, last) {
            (Some(first), Some(last)) => {
                if last < first {
                    Err("character range is in the wrong order".to_owned())
                } else {
                    Ok(Set::range(first as i32, last as i32))
                }
            }
            _ => Err("unescaped hyphen may not be used as a range endpoint".to_owned()),
        },
    );

    let assert_end_of_char_group: P<'_, Vec<Set>> =
        map(peek(or_(vec![token("]"), token("-[")], None)), |_| {
            Vec::new()
        });

    let single_char_hyphen_with_hyphen_rules = map(
        followed(
            followed(token("-"), not(token("["), &["not ["])),
            assert_end_of_char_group.clone(),
        ),
        |_| '-' as u32,
    );
    let single_char_with_hyphen_rules = or_(
        vec![
            single_char_hyphen_with_hyphen_rules,
            preceded(not(token("-"), &["not -"]), single_char.clone()),
        ],
        None,
    );

    let parts_hyphen = indirect(&parts_hyphen_cell);
    let parts_plain = indirect(&parts_cell);
    let char_group_parts_with_hyphen_rules: P<'_, Vec<Set>> = or_(
        vec![
            then(
                map(single_char_with_hyphen_rules, |codepoint| {
                    Set::single(codepoint as i32)
                }),
                or_(
                    vec![parts_hyphen.clone(), assert_end_of_char_group.clone()],
                    None,
                ),
                cons,
            ),
            then(
                or_(vec![char_range.clone(), char_class_esc.clone()], None),
                or_(
                    vec![parts_plain.clone(), assert_end_of_char_group.clone()],
                    None,
                ),
                cons,
            ),
        ],
        None,
    );
    *parts_hyphen_cell.borrow_mut() = Some(char_group_parts_with_hyphen_rules.clone());

    let char_group_parts: P<'_, Vec<Set>> = or_(
        vec![
            then(
                map(single_char.clone(), |codepoint| {
                    Set::single(codepoint as i32)
                }),
                or_(
                    vec![
                        char_group_parts_with_hyphen_rules.clone(),
                        assert_end_of_char_group.clone(),
                    ],
                    None,
                ),
                cons,
            ),
            then(
                or_(vec![char_range.clone(), char_class_esc.clone()], None),
                or_(
                    vec![parts_plain.clone(), assert_end_of_char_group.clone()],
                    None,
                ),
                cons,
            ),
        ],
        None,
    );
    *parts_cell.borrow_mut() = Some(char_group_parts.clone());

    let positive_char_group = map(char_group_parts, |parts| Set::union_all(&parts));
    let negative_char_group = map(preceded(token("^"), positive_char_group.clone()), |set| {
        set.complement()
    });
    let char_class_expr_indirect = indirect(&class_expr_cell);
    let char_group: P<'_, Set> = then(
        or_(
            vec![
                preceded(not(token("^"), &["not ^"]), positive_char_group),
                negative_char_group,
            ],
            None,
        ),
        optional(preceded(token("-"), char_class_expr_indirect)),
        |set, except| match except {
            Some(except) => set.difference(&except),
            None => set,
        },
    );
    let char_class_expr = delimited(token("["), char_group, token("]"), true);
    *class_expr_cell.borrow_mut() = Some(char_class_expr.clone());

    let char_class = or_(
        vec![
            map(single_char_esc.clone(), |codepoint| {
                Set::single(codepoint as i32)
            }),
            char_class_esc.clone(),
            char_class_expr,
            wildcard_esc,
            map(token("^"), |_| Set::single(INPUT_START_SENTINEL)),
            map(token("$"), |_| Set::single(INPUT_END_SENTINEL)),
        ],
        None,
    );

    let normal_char = filter(
        one_codepoint(),
        |codepoint| {
            !matches!(
                char::from_u32(*codepoint).unwrap_or('\0'),
                '.' | '\\' | '?' | '*' | '+' | '{' | '}' | '(' | ')' | '|' | '^' | '$' | '[' | ']'
            )
        },
        &["NormalChar"],
    );

    let back_reference: P<'_, Atom> = {
        let digits_tail = star(filter(
            one_codepoint(),
            |codepoint| matches!(*codepoint, 0x30..=0x39),
            &["digit"],
        ));
        let number = then(
            filter(
                one_codepoint(),
                |codepoint| matches!(*codepoint, 0x31..=0x39),
                &["digit"],
            ),
            digits_tail,
            |first, _| first,
        );
        let body = preceded(token("\\"), number);
        Rc::new(move |input, offset| {
            let (_, _) = body(input, offset)?;
            Err(Fail::Thrown(
                "Backreferences in XPath patterns are not yet implemented.".to_owned(),
            ))
        })
    };

    let regexp_indirect = indirect(&regexp_cell);
    let atom: P<'_, Atom> = or_(
        vec![
            map(normal_char, |codepoint| {
                Atom::Predicate(Set::single(codepoint as i32))
            }),
            map(char_class, Atom::Predicate),
            map(
                delimited(
                    token("("),
                    preceded(optional(token("?:")), regexp_indirect),
                    token(")"),
                    true,
                ),
                Atom::RegExp,
            ),
            back_reference,
        ],
        None,
    );

    let quant_exact: P<'_, usize> = map(
        plus(filter(
            one_codepoint(),
            |codepoint| matches!(*codepoint, 0x30..=0x39),
            &["digit"],
        )),
        |digits| {
            digits
                .into_iter()
                .fold(0_usize, |value, digit| value * 10 + (digit - 0x30) as usize)
        },
    );
    let quant_range = then_try(
        quant_exact.clone(),
        preceded(token(","), quant_exact.clone()),
        |min, max| {
            if max < min {
                Err("quantifier range is in the wrong order".to_owned())
            } else {
                Ok((min, Some(max)))
            }
        },
    );
    let quant_min = then(quant_exact.clone(), token(","), |min, _| (min, None));
    let quantity = or_(
        vec![
            quant_range,
            quant_min,
            map(quant_exact, |exact| (exact, Some(exact))),
        ],
        None,
    );
    let quantifier: P<'_, (usize, Option<usize>)> = then(
        or_(
            vec![
                map(token("?"), |_| (0, Some(1))),
                map(token("*"), |_| (0, None)),
                map(token("+"), |_| (1, None)),
                delimited(token("{"), quantity, token("}"), true),
            ],
            None,
        ),
        optional(token("?")),
        |quantifier, _| quantifier,
    );
    let piece: P<'_, Piece> = then(atom, optional(quantifier), |atom, quantifier| {
        let (min, max) = quantifier.unwrap_or((1, Some(1)));
        Piece { atom, min, max }
    });
    let branch = star(piece);
    let regexp = then(
        branch.clone(),
        star(preceded(token("|"), cut(branch))),
        |first, rest| {
            let mut branches = vec![first];
            branches.extend(rest);
            RegExp(branches)
        },
    );
    *regexp_cell.borrow_mut() = Some(regexp.clone());

    match complete(regexp)(&input, 0) {
        Ok((_, regexp)) => Ok(regexp),
        Err(Fail::Thrown(message)) => {
            Err(format!("Error parsing pattern \"{pattern}\": {message}"))
        }
        Err(Fail::Expected {
            offset, expected, ..
        }) => {
            let quoted: Vec<String> = expected.iter().map(|name| format!("\"{name}\"")).collect();
            let listed = if quoted.len() > 1 {
                format!("one of {}", quoted.join(", "))
            } else {
                quoted.first().cloned().unwrap_or_default()
            };
            let found = input
                .get(offset)
                .map_or_else(String::new, |unit| String::from_utf16_lossy(&[*unit]));
            Err(format!(
                "Error parsing pattern \"{pattern}\" at offset {offset}: expected {listed} but found \"{found}\""
            ))
        }
    }
}

fn cons<T>(first: T, mut rest: Vec<T>) -> Vec<T> {
    rest.insert(0, first);
    rest
}

// The compiled program and its execution.

#[derive(Clone, Debug)]
enum Inst {
    Test(Set),
    Jump(Vec<usize>),
    Accept,
}

pub(crate) struct Pattern {
    program: Vec<Inst>,
}

fn compile_atom(program: &mut Vec<Inst>, atom: &Atom) {
    match atom {
        Atom::Predicate(set) => program.push(Inst::Test(set.clone())),
        Atom::RegExp(regexp) => compile_regexp(program, regexp, false),
    }
}

fn compile_piece(program: &mut Vec<Inst>, piece: &Piece) {
    match piece.max {
        None => {
            if piece.min > 0 {
                for _ in 0..piece.min - 1 {
                    compile_atom(program, &piece.atom);
                }
                let start = program.len();
                compile_atom(program, &piece.atom);
                let jump = program.len();
                program.push(Inst::Jump(vec![start]));
                let after = program.len();
                if let Inst::Jump(targets) = &mut program[jump] {
                    targets.push(after);
                }
            } else {
                let start = program.len();
                let fork = program.len();
                program.push(Inst::Jump(Vec::new()));
                let target = program.len();
                compile_atom(program, &piece.atom);
                program.push(Inst::Jump(vec![start]));
                let after = program.len();
                if let Inst::Jump(targets) = &mut program[fork] {
                    targets.push(target);
                    targets.push(after);
                }
            }
        }
        Some(max) => {
            for _ in 0..piece.min {
                compile_atom(program, &piece.atom);
            }
            for _ in piece.min..max {
                let fork = program.len();
                program.push(Inst::Jump(Vec::new()));
                let target = program.len();
                compile_atom(program, &piece.atom);
                let skip = program.len();
                if let Inst::Jump(targets) = &mut program[fork] {
                    targets.push(target);
                    targets.push(skip);
                }
            }
        }
    }
}

fn compile_regexp(program: &mut Vec<Inst>, regexp: &RegExp, match_substring: bool) {
    let start = program.len();
    let fork = program.len();
    program.push(Inst::Jump(Vec::new()));
    if match_substring {
        let target = program.len();
        program.push(Inst::Test(Set::everything()));
        program.push(Inst::Jump(vec![start]));
        if let Inst::Jump(targets) = &mut program[fork] {
            targets.push(target);
        }
    }
    let mut joins = Vec::new();
    for branch in &regexp.0 {
        let target = program.len();
        if let Inst::Jump(targets) = &mut program[fork] {
            targets.push(target);
        }
        for piece in branch {
            compile_piece(program, piece);
        }
        joins.push(program.len());
        program.push(Inst::Jump(Vec::new()));
    }
    let after = program.len();
    for join in joins {
        if let Inst::Jump(targets) = &mut program[join] {
            targets.push(after);
        }
    }
    if match_substring {
        let before_fork = program.len();
        let fork_for_end = program.len();
        program.push(Inst::Jump(Vec::new()));
        let target = program.len();
        program.push(Inst::Test(Set::everything()));
        program.push(Inst::Jump(vec![before_fork]));
        let skip = program.len();
        if let Inst::Jump(targets) = &mut program[fork_for_end] {
            targets.push(target);
            targets.push(skip);
        }
    }
}

impl Pattern {
    fn is_match(&self, text: &str) -> bool {
        let mut input: Vec<i32> = Vec::with_capacity(text.chars().count() + 2);
        input.push(INPUT_START_SENTINEL);
        input.extend(text.chars().map(|character| character as i32));
        input.push(INPUT_END_SENTINEL);
        if self.program.is_empty() {
            return true;
        }
        let mut visited: HashSet<(usize, usize)> = HashSet::new();
        let mut stack = vec![(0_usize, 0_usize)];
        while let Some((pc, index)) = stack.pop() {
            if !visited.insert((pc, index)) {
                continue;
            }
            match self.program.get(pc) {
                Some(Inst::Test(set))
                    if input
                        .get(index)
                        .is_some_and(|codepoint| set.contains(*codepoint)) =>
                {
                    stack.push((pc + 1, index + 1));
                }
                Some(Inst::Jump(targets)) => {
                    for target in targets {
                        stack.push((*target, index));
                    }
                }
                Some(Inst::Accept) if index == input.len() => return true,
                Some(_) | None => {}
            }
        }
        false
    }
}

/// Compiles an XPath-language pattern; the error is `xspattern`'s text, without fontoxpath's
/// `FORX0002: ` prefix.
pub(crate) fn compile(pattern: &str) -> Result<Pattern, String> {
    let regexp = parse(pattern).map_err(|message| format!("Error: {message}"))?;
    let mut program = Vec::new();
    compile_regexp(&mut program, &regexp, true);
    program.push(Inst::Accept);
    Ok(Pattern { program })
}

/// `fn:matches` semantics: whether the pattern matches a substring of `text`.
pub(crate) fn matches(pattern: &str, text: &str) -> Result<bool, String> {
    Ok(compile(pattern)?.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_and_empty_matches() {
        assert_eq!(check("^", "a"), Ok(true));
        assert_eq!(check("$", "a"), Ok(true));
        assert_eq!(check("^a$", "a\n"), Ok(false));
        assert_eq!(check("a$", "a\n"), Ok(false));
        assert_eq!(check("[^a]", "\u{0}"), Ok(true));
        assert_eq!(check("\\p{L}+", "Ünïcode"), Ok(true));
        assert_eq!(check(".", "\u{1F600}"), Ok(true));
    }

    fn check(pattern: &str, text: &str) -> Result<bool, String> {
        matches(pattern, text)
    }

    #[test]
    fn literals_and_substrings() {
        assert_eq!(check("abc", "xxabcxx"), Ok(true));
        assert_eq!(check("abc", "xxabx"), Ok(false));
        assert_eq!(check("", "anything"), Ok(true));
        assert_eq!(check("a|b", "zzb"), Ok(true));
        assert_eq!(check("^(abc)$", "abc"), Ok(true));
        assert_eq!(check("^(abc)$", "abcd"), Ok(false));
        assert_eq!(check("a.c", "a\nc"), Ok(false));
        assert_eq!(check("a.c", "a c"), Ok(true));
    }

    #[test]
    fn classes_and_escapes() {
        assert_eq!(check("\\d+", "x42y"), Ok(true));
        assert_eq!(check("\\D", "123"), Ok(false));
        assert_eq!(check("[a-c]+", "zabz"), Ok(true));
        assert_eq!(check("[^a-c]", "abcz"), Ok(true));
        assert_eq!(check("[a-c-[b]]", "b"), Ok(false));
        assert_eq!(check("\\p{Lu}", "aA"), Ok(true));
        assert_eq!(check("\\p{IsBasicLatin}", "é"), Ok(false));
        assert_eq!(check("\\P{L}", "a"), Ok(false));
        assert_eq!(check("\\w+", "a-b c"), Ok(true));
    }

    #[test]
    fn quantifiers() {
        assert_eq!(check("a{2,3}", "a"), Ok(false));
        assert_eq!(check("a{2,3}", "aa"), Ok(true));
        assert_eq!(check("a*", ""), Ok(true));
        assert_eq!(check("a+?", "aaa"), Ok(true));
    }

    #[test]
    fn parse_errors() {
        assert_eq!(
            check("(", "x"),
            Err(
                "Error: Error parsing pattern \"(\" at offset 1: expected \")\" but found \"\""
                    .to_owned()
            )
        );
        assert_eq!(
            check("[z-a]", "x"),
            Err(
                "Error: Error parsing pattern \"[z-a]\": character range is in the wrong order"
                    .to_owned()
            )
        );
        assert_eq!(
            check("\\p{IsNope}", "x"),
            Err(
                "Error: Error parsing pattern \"\\p{IsNope}\": The unicode block identifier \"Nope\" is not known."
                    .to_owned()
            )
        );
        assert_eq!(
            check("\\1", "x"),
            Err(
                "Error: Error parsing pattern \"\\1\": Backreferences in XPath patterns are not yet implemented."
                    .to_owned()
            )
        );
    }
}
