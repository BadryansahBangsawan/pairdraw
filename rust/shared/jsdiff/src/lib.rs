// jsdiff 8.0.4 (https://github.com/kpdecker/jsdiff, published as `diff`; `libesm/diff/base.js`,
// `libesm/diff/line.js` and `libesm/patch/create.js`), mirrored in Rust. Its license:
//
// BSD 3-Clause License
//
// Copyright (c) 2009-2015, Kevin Decker <kpdecker@gmail.com>
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//
// 1. Redistributions of source code must retain the above copyright notice, this
//    list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright notice,
//    this list of conditions and the following disclaimer in the documentation
//    and/or other materials provided with the distribution.
//
// 3. Neither the name of the copyright holder nor the names of its
//    contributors may be used to endorse or promote products derived from
//    this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
// FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
// DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
// CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
// OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

//! The part of jsdiff 8.0.4 that `createTwoFilesPatch` reaches without diff options: `diffLines`
//! (its tokenizer and jsdiff's Myers search with its own tie-breaking), `structuredPatch`,
//! `formatPatch` and the header option presets. Text is UTF-16 code units, as a JavaScript string
//! holds it, lone surrogates included.
//!
//! Left out: the line-diff options (`ignoreWhitespace`, `ignoreNewlineAtEof`, `stripTrailingCr`,
//! `newlineIsToken`, `ignoreCase`, `comparator`, `oneChangePerToken`, `maxEditLength`, `timeout`),
//! callbacks, the other diff kinds (characters, words, sentences, CSS, JSON, arrays), multi-file
//! patches, and patch parsing, applying and reversing.

#![forbid(unsafe_code)]

const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;

/// One run of the diff, as jsdiff's change objects carry it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub count: usize,
    pub added: bool,
    pub removed: bool,
    pub value: Vec<u16>,
}

/// A hunk of `structuredPatch`'s result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub old_start: i64,
    pub old_lines: i64,
    pub new_start: i64,
    pub new_lines: i64,
    pub lines: Vec<Vec<u16>>,
}

/// `structuredPatch`'s result; a header of `None` is `undefined`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructuredPatch {
    pub old_file_name: Vec<u16>,
    pub new_file_name: Vec<u16>,
    pub old_header: Option<Vec<u16>>,
    pub new_header: Option<Vec<u16>>,
    pub hunks: Vec<Hunk>,
}

/// `formatPatch`'s header options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderOptions {
    pub include_index: bool,
    pub include_underline: bool,
    pub include_file_headers: bool,
}

pub const INCLUDE_HEADERS: HeaderOptions = HeaderOptions {
    include_index: true,
    include_underline: true,
    include_file_headers: true,
};

pub const FILE_HEADERS_ONLY: HeaderOptions = HeaderOptions {
    include_index: false,
    include_underline: false,
    include_file_headers: true,
};

pub const OMIT_HEADERS: HeaderOptions = HeaderOptions {
    include_index: false,
    include_underline: false,
    include_file_headers: false,
};

/// jsdiff's `context` when the options leave it out.
pub const DEFAULT_CONTEXT: usize = 4;

/// The options of `createTwoFilesPatch` this mirror supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatchOptions {
    pub context: usize,
    /// `None` is `formatPatch`'s default, [`INCLUDE_HEADERS`].
    pub header_options: Option<HeaderOptions>,
}

impl Default for PatchOptions {
    fn default() -> Self {
        PatchOptions {
            context: DEFAULT_CONTEXT,
            header_options: None,
        }
    }
}

/// The line tokenizer: `value.split(/(\n|\r\n)/)`, the final empty piece dropped, each separator
/// merged into the line before it. Tokens are ranges of `value`.
fn tokenize(value: &[u16]) -> Vec<&[u16]> {
    let mut pieces: Vec<(usize, usize)> = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < value.len() {
        let separator = if value[i] == LF {
            1
        } else if value[i] == CR && value.get(i + 1) == Some(&LF) {
            2
        } else {
            0
        };
        if separator == 0 {
            i += 1;
            continue;
        }
        pieces.push((start, i));
        pieces.push((i, i + separator));
        i += separator;
        start = i;
    }
    pieces.push((start, value.len()));
    if pieces.last().is_some_and(|&(a, b)| a == b) {
        pieces.pop();
    }
    let mut lines: Vec<(usize, usize)> = Vec::new();
    for (index, piece) in pieces.into_iter().enumerate() {
        match lines.last_mut() {
            Some(line) if index % 2 == 1 => line.1 = piece.1,
            _ => lines.push(piece),
        }
    }
    // `removeEmpty`
    lines
        .into_iter()
        .filter(|&(a, b)| a < b)
        .map(|(a, b)| &value[a..b])
        .collect()
}

/// A change in the search's linked list, `previousComponent` as an arena index.
struct Component {
    count: usize,
    added: bool,
    removed: bool,
    previous: Option<usize>,
}

#[derive(Clone, Copy)]
struct Path {
    old_pos: isize,
    last: Option<usize>,
}

fn add_to_path(
    arena: &mut Vec<Component>,
    path: Path,
    added: bool,
    removed: bool,
    old_pos_inc: isize,
) -> Path {
    let component = match path.last.and_then(|i| arena.get(i)) {
        Some(last) if last.added == added && last.removed == removed => Component {
            count: last.count + 1,
            added,
            removed,
            previous: last.previous,
        },
        _ => Component {
            count: 1,
            added,
            removed,
            previous: path.last,
        },
    };
    arena.push(component);
    Path {
        old_pos: path.old_pos + old_pos_inc,
        last: Some(arena.len() - 1),
    }
}

fn token<'a>(tokens: &[&'a [u16]], pos: isize) -> Option<&'a [u16]> {
    usize::try_from(pos)
        .ok()
        .and_then(|p| tokens.get(p))
        .copied()
}

fn extract_common(
    arena: &mut Vec<Component>,
    base: &mut Path,
    new_tokens: &[&[u16]],
    old_tokens: &[&[u16]],
    diagonal: isize,
) -> isize {
    let (mut old_pos, mut common) = (base.old_pos, 0);
    let mut new_pos = old_pos - diagonal;
    while let (Some(a), Some(b)) = (
        token(old_tokens, old_pos + 1),
        token(new_tokens, new_pos + 1),
    ) {
        if a != b {
            break;
        }
        new_pos += 1;
        old_pos += 1;
        common += 1;
    }
    if common > 0 {
        arena.push(Component {
            count: common,
            added: false,
            removed: false,
            previous: base.last,
        });
        base.last = Some(arena.len() - 1);
    }
    base.old_pos = old_pos;
    new_pos
}

fn build_values(
    arena: &[Component],
    last: Option<usize>,
    new_tokens: &[&[u16]],
    old_tokens: &[&[u16]],
) -> Vec<Change> {
    let mut order = Vec::new();
    let mut next = last;
    while let Some(component) = next.and_then(|i| arena.get(i)) {
        order.push(component);
        next = component.previous;
    }
    order.reverse();
    let (mut new_pos, mut old_pos) = (0, 0);
    let join = |tokens: &[&[u16]], from: usize, count: usize| -> Vec<u16> {
        tokens
            .iter()
            .skip(from)
            .take(count)
            .copied()
            .collect::<Vec<_>>()
            .concat()
    };
    order
        .into_iter()
        .map(|component| {
            let value = if component.removed {
                let value = join(old_tokens, old_pos, component.count);
                old_pos += component.count;
                value
            } else {
                let value = join(new_tokens, new_pos, component.count);
                new_pos += component.count;
                if !component.added {
                    old_pos += component.count;
                }
                value
            };
            Change {
                count: component.count,
                added: component.added,
                removed: component.removed,
                value,
            }
        })
        .collect()
}

/// jsdiff's `Diff.diffWithOptionsObj` without options; `None` where jsdiff returns `undefined`
/// (only after `maxEditLength`, which is the sum of both lengths here and always suffices).
fn diff_tokens(old_tokens: &[&[u16]], new_tokens: &[&[u16]]) -> Option<Vec<Change>> {
    let new_len = isize::try_from(new_tokens.len()).ok()?;
    let old_len = isize::try_from(old_tokens.len()).ok()?;
    let max_edit_length = new_len + old_len;
    let offset = max_edit_length + 1;
    let slot = |diagonal: isize| usize::try_from(diagonal + offset).ok();
    let mut arena: Vec<Component> = Vec::new();
    let mut best: Vec<Option<Path>> = vec![None; usize::try_from(2 * offset + 1).ok()?];
    let mut seed = Path {
        old_pos: -1,
        last: None,
    };
    let new_pos = extract_common(&mut arena, &mut seed, new_tokens, old_tokens, 0);
    if seed.old_pos + 1 >= old_len && new_pos + 1 >= new_len {
        return Some(build_values(&arena, seed.last, new_tokens, old_tokens));
    }
    *best.get_mut(slot(0)?)? = Some(seed);
    let (mut min_diagonal, mut max_diagonal) = (isize::MIN, isize::MAX);
    let mut edit_length: isize = 1;
    while edit_length <= max_edit_length {
        let mut diagonal = min_diagonal.max(-edit_length);
        while diagonal <= max_diagonal.min(edit_length) {
            let remove_path = *best.get(slot(diagonal - 1)?)?;
            let add_path = *best.get(slot(diagonal + 1)?)?;
            if remove_path.is_some() {
                *best.get_mut(slot(diagonal - 1)?)? = None;
            }
            let add_path = add_path.filter(|p| (0..new_len).contains(&(p.old_pos - diagonal)));
            let remove_path = remove_path.filter(|p| p.old_pos + 1 < old_len);
            let mut base = match (remove_path, add_path) {
                (None, None) => {
                    *best.get_mut(slot(diagonal)?)? = None;
                    diagonal += 2;
                    continue;
                }
                (Some(remove), Some(add)) if remove.old_pos < add.old_pos => {
                    add_to_path(&mut arena, add, true, false, 0)
                }
                (None, Some(add)) => add_to_path(&mut arena, add, true, false, 0),
                (Some(remove), _) => add_to_path(&mut arena, remove, false, true, 1),
            };
            let new_pos = extract_common(&mut arena, &mut base, new_tokens, old_tokens, diagonal);
            if base.old_pos + 1 >= old_len && new_pos + 1 >= new_len {
                return Some(build_values(&arena, base.last, new_tokens, old_tokens));
            }
            *best.get_mut(slot(diagonal)?)? = Some(base);
            if base.old_pos + 1 >= old_len {
                max_diagonal = max_diagonal.min(diagonal - 1);
            }
            if new_pos + 1 >= new_len {
                min_diagonal = min_diagonal.max(diagonal + 1);
            }
            diagonal += 2;
        }
        edit_length += 1;
    }
    None
}

/// `diffLines(oldStr, newStr)` with no options.
pub fn diff_lines(old: &[u16], new: &[u16]) -> Option<Vec<Change>> {
    diff_tokens(&tokenize(old), &tokenize(new))
}

/// `splitLines`: the lines of `text`, each with its trailing newline where present.
fn split_lines(text: &[u16]) -> Vec<Vec<u16>> {
    let mut result: Vec<Vec<u16>> = text
        .split(|&c| c == LF)
        .map(|line| [line, &[LF]].concat())
        .collect();
    if text.last() == Some(&LF) {
        result.pop();
    } else if let Some(last) = result.last_mut() {
        last.pop();
    }
    result
}

fn prefixed(prefix: u16, line: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(line.len() + 1);
    out.push(prefix);
    out.extend_from_slice(line);
    out
}

fn to_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// `structuredPatch(oldFileName, newFileName, oldStr, newStr, oldHeader, newHeader, { context })`.
pub fn structured_patch(
    old_file_name: &[u16],
    new_file_name: &[u16],
    old: &[u16],
    new: &[u16],
    old_header: Option<&[u16]>,
    new_header: Option<&[u16]>,
    context: usize,
) -> Option<StructuredPatch> {
    let diff = diff_lines(old, new)?;
    // The empty entry jsdiff appends to make cleanup easier.
    let mut entries: Vec<(bool, bool, Vec<Vec<u16>>)> = diff
        .iter()
        .map(|change| (change.added, change.removed, split_lines(&change.value)))
        .collect();
    entries.push((false, false, Vec::new()));
    let context_lines = |lines: &[Vec<u16>]| -> Vec<Vec<u16>> {
        lines
            .iter()
            .map(|line| prefixed(u16::from(b' '), line))
            .collect()
    };
    let mut hunks = Vec::new();
    let (mut old_range_start, mut new_range_start) = (0i64, 0i64);
    let mut cur_range: Vec<Vec<u16>> = Vec::new();
    let (mut old_line, mut new_line) = (1i64, 1i64);
    for (i, (added, removed, lines)) in entries.iter().enumerate() {
        let count = to_i64(lines.len());
        if *added || *removed {
            if old_range_start == 0 {
                old_range_start = old_line;
                new_range_start = new_line;
                if let Some(prev) = i.checked_sub(1).and_then(|p| entries.get(p)) {
                    cur_range = if context > 0 {
                        context_lines(&prev.2[prev.2.len().saturating_sub(context)..])
                    } else {
                        Vec::new()
                    };
                    old_range_start -= to_i64(cur_range.len());
                    new_range_start -= to_i64(cur_range.len());
                }
            }
            let marker = u16::from(if *added { b'+' } else { b'-' });
            cur_range.extend(lines.iter().map(|line| prefixed(marker, line)));
            if *added {
                new_line += count;
            } else {
                old_line += count;
            }
        } else {
            if old_range_start != 0 {
                if lines.len() <= context.saturating_mul(2) && i + 2 < entries.len() {
                    cur_range.extend(context_lines(lines));
                } else {
                    let context_size = lines.len().min(context);
                    cur_range.extend(context_lines(&lines[..context_size]));
                    hunks.push(Hunk {
                        old_start: old_range_start,
                        old_lines: old_line - old_range_start + to_i64(context_size),
                        new_start: new_range_start,
                        new_lines: new_line - new_range_start + to_i64(context_size),
                        lines: std::mem::take(&mut cur_range),
                    });
                    old_range_start = 0;
                    new_range_start = 0;
                }
            }
            old_line += count;
            new_line += count;
        }
    }
    for hunk in &mut hunks {
        let mut lines = Vec::with_capacity(hunk.lines.len());
        for mut line in std::mem::take(&mut hunk.lines) {
            if line.last() == Some(&LF) {
                line.pop();
                lines.push(line);
            } else {
                lines.push(line);
                lines.push(units("\\ No newline at end of file"));
            }
        }
        hunk.lines = lines;
    }
    Some(StructuredPatch {
        old_file_name: old_file_name.to_vec(),
        new_file_name: new_file_name.to_vec(),
        old_header: old_header.map(<[u16]>::to_vec),
        new_header: new_header.map(<[u16]>::to_vec),
        hunks,
    })
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn file_header(marker: &str, name: &[u16], header: Option<&Vec<u16>>) -> Vec<u16> {
    let mut line = units(marker);
    line.extend_from_slice(name);
    if let Some(header) = header {
        line.push(u16::from(b'\t'));
        line.extend_from_slice(header);
    }
    line
}

/// `formatPatch(patch, headerOptions)` for one structured patch; `None` options are
/// [`INCLUDE_HEADERS`].
pub fn format_patch(patch: &StructuredPatch, header_options: Option<HeaderOptions>) -> Vec<u16> {
    let options = header_options.unwrap_or(INCLUDE_HEADERS);
    let mut ret: Vec<Vec<u16>> = Vec::new();
    if options.include_index && patch.old_file_name == patch.new_file_name {
        ret.push([units("Index: "), patch.old_file_name.clone()].concat());
    }
    if options.include_underline {
        ret.push(units(&"=".repeat(67)));
    }
    if options.include_file_headers {
        ret.push(file_header(
            "--- ",
            &patch.old_file_name,
            patch.old_header.as_ref(),
        ));
        ret.push(file_header(
            "+++ ",
            &patch.new_file_name,
            patch.new_header.as_ref(),
        ));
    }
    for hunk in &patch.hunks {
        // Unified Diff Format quirk: a hunk of size 0 starts one line lower.
        let old_start = hunk.old_start - i64::from(hunk.old_lines == 0);
        let new_start = hunk.new_start - i64::from(hunk.new_lines == 0);
        ret.push(units(&format!(
            "@@ -{old_start},{} +{new_start},{} @@",
            hunk.old_lines, hunk.new_lines
        )));
        ret.extend(hunk.lines.iter().cloned());
    }
    let mut out = ret.join(&LF);
    out.push(LF);
    out
}

/// `createTwoFilesPatch(oldFileName, newFileName, oldStr, newStr, oldHeader, newHeader, options)`.
pub fn create_two_files_patch(
    old_file_name: &[u16],
    new_file_name: &[u16],
    old: &[u16],
    new: &[u16],
    old_header: Option<&[u16]>,
    new_header: Option<&[u16]>,
    options: PatchOptions,
) -> Option<Vec<u16>> {
    let patch = structured_patch(
        old_file_name,
        new_file_name,
        old,
        new,
        old_header,
        new_header,
        options.context,
    )?;
    Some(format_patch(&patch, options.header_options))
}
