//! `src/app/comments/format.ts`: Figma's comment formatting, written as Markdown into the plain
//! text a comment stores.

use serde_json::Value;

/// `CommentFormat` (`format.ts:5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentFormat {
    Bold,
    Italic,
    Strikethrough,
    Link,
    Numbered,
    Bulleted,
}

impl CommentFormat {
    /// Parses the format name the panel passes.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "bold" => Self::Bold,
            "italic" => Self::Italic,
            "strikethrough" => Self::Strikethrough,
            "link" => Self::Link,
            "numbered" => Self::Numbered,
            "bulleted" => Self::Bulleted,
            _ => return None,
        })
    }
}

/// `CommentEdit` (`format.ts:7`).
#[derive(Clone, Debug, PartialEq)]
pub struct CommentEdit {
    pub value: String,
    pub start: f64,
    pub end: f64,
}

/// A key press, as `commentFormatForKey` reads it (`format.ts:22`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormatKeyEvent<'a> {
    pub code: &'a str,
    pub shift_key: bool,
    pub alt_key: bool,
    pub mod_key: bool,
}

/// The format a key press asks for, with Figma's shortcuts; `mod` is Cmd on a Mac, Ctrl elsewhere.
pub fn comment_format_for_key(event: &FormatKeyEvent<'_>) -> Option<CommentFormat> {
    if !event.mod_key || event.alt_key {
        return None;
    }
    if event.shift_key {
        return match event.code {
            "KeyX" => Some(CommentFormat::Strikethrough),
            "Digit7" => Some(CommentFormat::Numbered),
            "Digit8" => Some(CommentFormat::Bulleted),
            _ => None,
        };
    }
    match event.code {
        "KeyB" => Some(CommentFormat::Bold),
        "KeyI" => Some(CommentFormat::Italic),
        "KeyK" => Some(CommentFormat::Link),
        _ => None,
    }
}

/// JS `String.prototype.slice` for integer bounds over UTF-16 code units (`start`/`end` are
/// indexes of the string).
fn slice(value: &str, start: f64, end: f64) -> String {
    utf16::slice(value, start, end)
}

mod utf16 {
    /// The UTF-16 length of a UTF-8 string, as JS `.length` reads it.
    pub fn len(value: &str) -> usize {
        value.encode_utf16().count()
    }

    /// The UTF-16 code units of `value` sliced as JS `String.prototype.slice` does with integer
    /// bounds given as `f64` (non-finite, fractional and negative bounds handled as JS).
    pub fn slice(value: &str, start: f64, end: f64) -> String {
        let units: Vec<u16> = value.encode_utf16().collect();
        let length = units.len() as f64;
        let norm = |bound: f64| -> usize {
            if bound.is_nan() {
                return 0;
            }
            let integer = if bound.is_infinite() {
                bound
            } else {
                bound.trunc()
            };
            let relative = if integer < 0.0 {
                length + integer
            } else {
                integer
            };
            if relative <= 0.0 {
                0
            } else if relative >= length {
                units.len()
            } else {
                relative as usize
            }
        };
        let from = norm(start);
        let to = norm(end);
        if to <= from {
            return String::new();
        }
        String::from_utf16_lossy(&units[from..to])
    }

    /// JS `value[at] === '*'` over UTF-16 code units.
    pub fn is_star(value: &str, at: f64) -> bool {
        let units: Vec<u16> = value.encode_utf16().collect();
        if !at.is_finite() || at < 0.0 || at.fract() != 0.0 {
            return false;
        }
        let index = at as usize;
        units
            .get(index)
            .is_some_and(|unit| *unit == u16::from(b'*'))
    }

    /// The UTF-16 length as `f64`.
    pub fn length(value: &str) -> f64 {
        len(value) as f64
    }
}

/// JS whitespace (`\s` with the `u` flag).
fn is_js_space(unit: u16) -> bool {
    matches!(
        unit,
        0x0009..=0x000D
            | 0x0020
            | 0x00A0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
            | 0xFEFF
    )
}

/// The units after the leading JS whitespace.
fn trim_start_units(units: &[u16]) -> usize {
    units.iter().take_while(|unit| is_js_space(**unit)).count()
}

/// The units of a string.
fn units_of(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}

/// A string from its UTF-16 units (lossy for lone surrogates, which JSON cannot carry here
/// either).
fn string_of(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn line_start(value: &str, at: f64) -> f64 {
    let at_units = units_of(value);
    if at_units.is_empty() {
        return 0.0;
    }
    // `value.lastIndexOf('\n', at - 1) + 1`: search from `at - 1` downwards.
    let search_at = at - 1.0;
    if search_at < 0.0 {
        return 0.0;
    }
    let from = if search_at.is_finite() {
        (search_at as usize).min(at_units.len() - 1)
    } else {
        at_units.len() - 1
    };
    for index in (0..=from).rev() {
        if at_units[index] == u16::from(b'\n') {
            return (index + 1) as f64;
        }
    }
    0.0
}

fn line_end(value: &str, at: f64) -> f64 {
    let at_units = units_of(value);
    let from = if at.is_finite() && at >= 0.0 {
        (at as usize).min(at_units.len())
    } else {
        0
    };
    if let Some((index, _)) = at_units
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, unit)| **unit == u16::from(b'\n'))
    {
        return index as f64;
    }
    at_units.len() as f64
}

fn stars_before(value: &str, at: f64) -> f64 {
    let mut count = 0.0;
    while utf16::is_star(value, at - count - 1.0) {
        count += 1.0;
    }
    count
}

fn stars_after(value: &str, at: f64) -> f64 {
    let mut count = 0.0;
    while utf16::is_star(value, at + count) {
        count += 1.0;
    }
    count
}

fn wrap(edit: &CommentEdit, mark: &str) -> CommentEdit {
    let selected = slice(&edit.value, edit.start, edit.end);
    let before = slice(&edit.value, edit.start - mark.len() as f64, edit.start);
    let after = slice(&edit.value, edit.end, edit.end + mark.len() as f64);
    let wrapped = if mark == "*" {
        let ahead = stars_before(&edit.value, edit.start);
        let behind = stars_after(&edit.value, edit.end);
        (ahead.min(behind) % 2.0) == 1.0
    } else {
        before == mark && after == mark
    };
    if wrapped {
        return CommentEdit {
            value: format!(
                "{}{}{}",
                slice(&edit.value, 0.0, edit.start - mark.len() as f64),
                selected,
                slice(
                    &edit.value,
                    edit.end + mark.len() as f64,
                    utf16::length(&edit.value)
                )
            ),
            start: edit.start - mark.len() as f64,
            end: edit.end - mark.len() as f64,
        };
    }
    CommentEdit {
        value: format!(
            "{}{}{}{}{}",
            slice(&edit.value, 0.0, edit.start),
            mark,
            selected,
            mark,
            slice(&edit.value, edit.end, utf16::length(&edit.value))
        ),
        start: edit.start + mark.len() as f64,
        end: edit.end + mark.len() as f64,
    }
}

fn link(edit: &CommentEdit) -> CommentEdit {
    let text = slice(&edit.value, edit.start, edit.end);
    if text.is_empty() {
        return CommentEdit {
            value: format!(
                "{}<url>{}",
                slice(&edit.value, 0.0, edit.start),
                slice(&edit.value, edit.end, utf16::length(&edit.value))
            ),
            start: edit.start + 1.0,
            end: edit.start + 4.0,
        };
    }
    let inserted = format!("[{text}](url)");
    let url = edit.start + utf16::length(&text) + 3.0;
    CommentEdit {
        value: format!(
            "{}{}{}",
            slice(&edit.value, 0.0, edit.start),
            inserted,
            slice(&edit.value, edit.end, utf16::length(&edit.value))
        ),
        start: url,
        end: url + 3.0,
    }
}

/// One line's `LIST_ITEM` match: `^(\s*)(?:(\d+)\.|[-*])\s`.
fn list_item(line: &str) -> Option<(usize, usize, Option<f64>)> {
    let units = units_of(line);
    let indent = trim_start_units(&units);
    if indent >= units.len() {
        return None;
    }
    let (marker_len, number) =
        if units[indent] == u16::from(b'-') || units[indent] == u16::from(b'*') {
            (indent + 1, None)
        } else {
            let mut cursor = indent;
            while cursor < units.len() && (48..=57).contains(&units[cursor]) {
                cursor += 1;
            }
            if cursor == indent || units.get(cursor) != Some(&u16::from(b'.')) {
                return None;
            }
            let digits = string_of(&units[indent..cursor]);
            (cursor + 1, Some(digits.parse::<f64>().unwrap_or(f64::NAN)))
        };
    if !units.get(marker_len).is_some_and(|unit| is_js_space(*unit)) {
        return None;
    }
    let matched = marker_len + 1;
    Some((indent, matched, number))
}

fn list(edit: &CommentEdit, numbered: bool) -> CommentEdit {
    let from = line_start(&edit.value, edit.start);
    let to = line_end(&edit.value, edit.end);
    let span = slice(&edit.value, from, to);
    let lines: Vec<&str> = span.split('\n').collect();
    let listed = lines.iter().all(|line| list_item(line).is_some());
    let same_kind = listed
        && lines.iter().all(|line| {
            let units = units_of(line);
            let indent = trim_start_units(&units);
            let mut cursor = indent;
            while cursor < units.len() && (48..=57).contains(&units[cursor]) {
                cursor += 1;
            }
            let decimal = cursor > indent && units.get(cursor) == Some(&u16::from(b'.'));
            decimal == numbered
        });
    let next: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let bare = match list_item(line) {
                Some((indent, matched, _)) => {
                    let units = units_of(line);
                    format!(
                        "{}{}",
                        string_of(&units[..indent]),
                        string_of(&units[matched..])
                    )
                }
                None => (*line).to_owned(),
            };
            if same_kind {
                bare
            } else if numbered {
                format!("{}. {}", index + 1, bare)
            } else {
                format!("- {bare}")
            }
        })
        .collect();
    let text = next.join("\n");
    let result = format!(
        "{}{}{}",
        slice(&edit.value, 0.0, from),
        text,
        slice(&edit.value, to, utf16::length(&edit.value))
    );
    if edit.start == edit.end && lines.len() == 1 {
        let caret = from.max(edit.start + utf16::length(&text) - (to - from));
        return CommentEdit {
            value: result,
            start: caret,
            end: caret,
        };
    }
    let text_len = utf16::length(&text);
    CommentEdit {
        value: result,
        start: from,
        end: from + text_len,
    }
}

/// Applies a format to the text and selection of a comment being written.
pub fn format_comment(edit: &CommentEdit, format: CommentFormat) -> CommentEdit {
    match format {
        CommentFormat::Link => link(edit),
        CommentFormat::Numbered => list(edit, true),
        CommentFormat::Bulleted => list(edit, false),
        CommentFormat::Bold => wrap(edit, "**"),
        CommentFormat::Italic => wrap(edit, "*"),
        CommentFormat::Strikethrough => wrap(edit, "~~"),
    }
}

/// Shift+Enter inside a list item starts the next item, as in Figma; on an empty item it ends the
/// list instead. Returns null outside a list, where Shift+Enter is a plain line break.
pub fn continue_list(edit: &CommentEdit) -> Option<CommentEdit> {
    let from = line_start(&edit.value, edit.start);
    let span = slice(&edit.value, from, line_end(&edit.value, edit.start));
    let (indent, matched, number) = list_item(&span)?;
    let span_units = units_of(&span);
    if span_units.len() == matched {
        return Some(CommentEdit {
            value: format!(
                "{}{}",
                slice(&edit.value, 0.0, from),
                slice(
                    &edit.value,
                    from + matched as f64,
                    utf16::length(&edit.value)
                )
            ),
            start: from,
            end: from,
        });
    }
    // `Number.parseInt(marker, 10)` reads the digits of a numbered marker; a bullet is NaN.
    let indent_units = units_of(&slice(&span, 0.0, indent as f64));
    let indent_text = string_of(&indent_units);
    let next_marker = match number {
        Some(value) if !value.is_nan() => format!("{}{}. ", indent_text, value + 1.0),
        _ => format!("{indent_text}- "),
    };
    let inserted = format!("\n{next_marker}");
    let inserted_len = utf16::length(&inserted);
    let at = edit.start + inserted_len;
    Some(CommentEdit {
        value: format!(
            "{}{}{}",
            slice(&edit.value, 0.0, edit.start),
            inserted,
            slice(&edit.value, edit.end, utf16::length(&edit.value))
        ),
        start: at,
        end: at,
    })
}

/// A comment's text without its Markdown, for the one-paragraph preview in the comments list.
pub fn comment_preview(text: &str) -> String {
    let linked = strip_links(text);
    let formatted = strip_emphasis(&linked);
    let unlisted = strip_list_markers(&formatted);
    let joined = collapse_newlines(&unlisted);
    js_trim(&joined)
}

fn js_trim(text: &str) -> String {
    let units = units_of(text);
    let start = trim_start_units(&units);
    let end = units
        .iter()
        .rposition(|unit| !is_js_space(*unit))
        .map_or(start, |index| index + 1);
    if start >= end {
        String::new()
    } else {
        string_of(&units[start..end])
    }
}

/// `/\[([^\]]*)\]\([^)]*\)/gu` replaced with `$1`.
fn strip_links(text: &str) -> String {
    let units = units_of(text);
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut index = 0;
    while index < units.len() {
        if units[index] == u16::from(b'[') {
            let mut close = index + 1;
            while close < units.len() && units[close] != u16::from(b']') {
                close += 1;
            }
            if close < units.len() && units.get(close + 1) == Some(&u16::from(b'(')) {
                let mut paren = close + 2;
                while paren < units.len() && units[paren] != u16::from(b')') {
                    paren += 1;
                }
                if paren < units.len() {
                    out.extend_from_slice(&units[index + 1..close]);
                    index = paren + 1;
                    continue;
                }
            }
        }
        out.push(units[index]);
        index += 1;
    }
    string_of(&out)
}

fn is_non_space(unit: u16) -> bool {
    !is_js_space(unit)
}

/// `.` in JS (without the `s` flag) does not match line terminators.
fn is_line_terminator(unit: u16) -> bool {
    matches!(unit, 0x000A | 0x000D | 0x2028 | 0x2029)
}

fn mark_at(units: &[u16], index: usize, mark: &[u16]) -> bool {
    index + mark.len() <= units.len() && units[index..index + mark.len()] == mark[..]
}

/// `/(\*\*|~~|\*|~)(\S(?:.*?\S)?)\1/gu` replaced with `$2`, as JS `replace` with a global regex
/// scans left to right without rescanning replaced text. The optional `(?:.*?\S)?` is greedy, so
/// the engine first tries a body longer than one character, extending the lazy `.*?` until the
/// backreference matches, and only then tries a single-character body.
fn strip_emphasis(text: &str) -> String {
    let units = units_of(text);
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut index = 0;
    'outer: while index < units.len() {
        if is_line_terminator(units[index]) {
            out.push(units[index]);
            index += 1;
            continue;
        }
        for mark in ["**", "~~", "*", "~"] {
            let mark_units = units_of(mark);
            let len = mark_units.len();
            if !mark_at(&units, index, &mark_units) {
                continue;
            }
            let body_start = index + len;
            let Some(&first) = units.get(body_start) else {
                continue;
            };
            if !is_non_space(first) {
                continue;
            }
            let after_first = body_start + 1;
            // Optional group present: `.*?` spans `after_first..candidate`, `\S` at `candidate`.
            let mut candidate = after_first;
            while candidate < units.len() {
                if candidate > after_first && is_line_terminator(units[candidate - 1]) {
                    break;
                }
                if is_non_space(units[candidate]) {
                    let close = candidate + 1;
                    if mark_at(&units, close, &mark_units) {
                        out.extend_from_slice(&units[body_start..close]);
                        index = close + len;
                        continue 'outer;
                    }
                }
                candidate += 1;
            }
            // Optional group absent: the body is the single non-space character.
            if mark_at(&units, after_first, &mark_units) {
                out.push(first);
                index = after_first + len;
                continue 'outer;
            }
        }
        out.push(units[index]);
        index += 1;
    }
    string_of(&out)
}

/// `/^\s*(?:\d+\.|[-*])\s+/gmu` removed (each line's leading list marker).
fn strip_list_markers(text: &str) -> String {
    let units = units_of(text);
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut index = 0;
    let mut at_line_start = true;
    while index < units.len() {
        if at_line_start {
            // `^\s*`: JS `\s` includes newlines, so a run of whitespace is skipped whole.
            let mut cursor = index;
            while cursor < units.len() && is_js_space(units[cursor]) {
                cursor += 1;
            }
            let digits_start = cursor;
            while cursor < units.len() && (48..=57).contains(&units[cursor]) {
                cursor += 1;
            }
            let marker_end = if cursor > digits_start && units.get(cursor) == Some(&u16::from(b'.'))
            {
                Some(cursor + 1)
            } else if matches!(units.get(digits_start), Some(unit) if *unit == u16::from(b'-') || *unit == u16::from(b'*'))
            {
                Some(digits_start + 1)
            } else {
                None
            };
            if let Some(end) = marker_end {
                let mut space = end;
                while space < units.len() && is_js_space(units[space]) {
                    space += 1;
                }
                if space > end {
                    index = space;
                    at_line_start = false;
                    continue;
                }
            }
        }
        let unit = units[index];
        at_line_start = unit == u16::from(b'\n');
        out.push(unit);
        index += 1;
    }
    string_of(&out)
}

/// `/\s*\n\s*/gu` replaced with a single space.
fn collapse_newlines(text: &str) -> String {
    let units = units_of(text);
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut index = 0;
    while index < units.len() {
        if units[index] == u16::from(b'\n') {
            // Remove trailing whitespace already written before the newline, consume the newline
            // and the whitespace after it.
            while out.last().is_some_and(|unit| is_js_space(*unit)) {
                out.pop();
            }
            let mut after = index + 1;
            while after < units.len() && is_js_space(units[after]) {
                after += 1;
            }
            out.push(u16::from(b' '));
            index = after;
            continue;
        }
        out.push(units[index]);
        index += 1;
    }
    string_of(&out)
}

/// Reads a `CommentEdit` from a JSON object.
pub fn edit_from_json(value: &Value) -> Option<CommentEdit> {
    let object = value.as_object()?;
    Some(CommentEdit {
        value: object.get("value")?.as_str()?.to_owned(),
        start: object.get("start")?.as_f64()?,
        end: object.get("end")?.as_f64()?,
    })
}

/// Writes a `CommentEdit` as a JSON object.
pub fn edit_to_json(edit: &CommentEdit) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("value".into(), Value::String(edit.value.clone()));
    map.insert(
        "start".into(),
        serde_json::Number::from_f64(edit.start).map_or(Value::Null, Value::Number),
    );
    map.insert(
        "end".into(),
        serde_json::Number::from_f64(edit.end).map_or(Value::Null, Value::Number),
    );
    Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(value: &str, start: f64, end: f64) -> CommentEdit {
        CommentEdit {
            value: value.to_owned(),
            start,
            end,
        }
    }

    #[test]
    fn wraps_and_unwraps_bold() {
        let wrapped = format_comment(&edit("hello", 0.0, 5.0), CommentFormat::Bold);
        assert_eq!(wrapped.value, "**hello**");
        let unwrapped = format_comment(&wrapped, CommentFormat::Bold);
        assert_eq!(unwrapped.value, "hello");
    }

    #[test]
    fn lists_and_continues() {
        let listed = format_comment(&edit("one\ntwo", 0.0, 7.0), CommentFormat::Bulleted);
        assert_eq!(listed.value, "- one\n- two");
        let next = continue_list(&edit("- one", 5.0, 5.0)).expect("list item");
        assert_eq!(next.value, "- one\n- ");
    }

    #[test]
    fn previews_markdown() {
        assert_eq!(
            comment_preview("**bold** and [link](https://x.test)\n- item"),
            "bold and link item"
        );
    }

    #[test]
    fn shortcuts() {
        assert_eq!(
            comment_format_for_key(&FormatKeyEvent {
                code: "KeyB",
                shift_key: false,
                alt_key: false,
                mod_key: true,
            }),
            Some(CommentFormat::Bold)
        );
        assert_eq!(
            comment_format_for_key(&FormatKeyEvent {
                code: "Digit7",
                shift_key: true,
                alt_key: false,
                mod_key: true,
            }),
            Some(CommentFormat::Numbered)
        );
    }
}
