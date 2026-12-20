//! JavaScript string facts: UTF-16 code units, whitespace, line terminators and offsets.

/// A Rust string as JavaScript indexes it: UTF-16 code units.
pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// UTF-16 code units as a Rust string; a lone surrogate becomes U+FFFD.
pub fn string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// JavaScript `\s` (WhiteSpace and LineTerminator).
pub fn is_whitespace(unit: u16) -> bool {
    matches!(
        unit,
        0x0009 | 0x000A | 0x000B | 0x000C | 0x000D | 0x0020 | 0x00A0 | 0x1680 | 0x2000
            ..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

/// JavaScript line terminators: `\n`, `\r`, U+2028 and U+2029.
pub fn is_line_terminator(unit: u16) -> bool {
    matches!(unit, 0x000A | 0x000D | 0x2028 | 0x2029)
}

pub fn trim_start(units: &[u16]) -> &[u16] {
    let mut start = 0;
    while start < units.len() && is_whitespace(units[start]) {
        start += 1;
    }
    &units[start..]
}

pub fn trim_end(units: &[u16]) -> &[u16] {
    let mut end = units.len();
    while end > 0 && is_whitespace(units[end - 1]) {
        end -= 1;
    }
    &units[..end]
}

pub fn trim(units: &[u16]) -> &[u16] {
    trim_end(trim_start(units))
}

/// Whether `pattern` (ASCII) starts at `at`.
pub fn starts_with(units: &[u16], at: usize, pattern: &str) -> bool {
    let pat = units_of_ascii(pattern);
    starts_with_units(units, at, &pat)
}

pub fn starts_with_units(units: &[u16], at: usize, pattern: &[u16]) -> bool {
    at <= units.len() && units.get(at..at + pattern.len()) == Some(pattern)
}

fn units_of_ascii(text: &str) -> Vec<u16> {
    text.chars().map(|c| c as u16).collect()
}

/// JavaScript `indexOf(pattern, from)` for an ASCII pattern.
pub fn index_of(units: &[u16], from: usize, pattern: &str) -> Option<usize> {
    let pat = units_of_ascii(pattern);
    if pat.is_empty() {
        return (from <= units.len()).then_some(from);
    }
    if from > units.len() || units.len() < pat.len() {
        return None;
    }
    (from..=units.len() - pat.len()).find(|&at| starts_with_units(units, at, &pat))
}

pub fn index_of_unit(units: &[u16], from: usize, unit: u16) -> Option<usize> {
    if from >= units.len() {
        return None;
    }
    (from..units.len()).find(|&at| units[at] == unit)
}

/// JavaScript `text.split(/\r?\n/)`.
pub fn split_lines(text: &[u16]) -> Vec<Vec<u16>> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < text.len() {
        if text[at] == 0x0D && text.get(at + 1) == Some(&0x0A) {
            lines.push(text[start..at].to_vec());
            at += 2;
            start = at;
        } else if text[at] == 0x0A {
            lines.push(text[start..at].to_vec());
            at += 1;
            start = at;
        } else {
            at += 1;
        }
    }
    lines.push(text[start..].to_vec());
    lines
}

/// Joins lines with `\r\n` when `text` used it, else `\n`.
pub fn join_lines(lines: &[Vec<u16>], eol: &[u16]) -> Vec<u16> {
    let mut out = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            out.extend_from_slice(eol);
        }
        out.extend_from_slice(line);
    }
    out
}

/// The line break `text` uses: `\r\n` when it contains one, else `\n`.
pub fn line_break(text: &[u16]) -> Vec<u16> {
    if index_of(text, 0, "\r\n").is_some() {
        vec![0x0D, 0x0A]
    } else {
        vec![0x0A]
    }
}
