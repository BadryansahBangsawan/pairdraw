//! Text edits that add, replace, or remove one member of a JSON with comments document, written
//! in the indentation the document already uses and leaving every other character as it was.

use js_json::Json;

use crate::json_tree::{JsonMember, JsonNode, find_member, parse_json_tree};
use crate::utf16::{self, line_break, trim};

const DEFAULT_INDENT: &[u16] = &[0x20, 0x20];
const UNDEFINED_REPLACE: &str = "Cannot read properties of undefined (reading 'replaceAll')";

fn units_text(text: &str) -> Vec<u16> {
    utf16::units(text)
}

/// JavaScript `String(value)` for `ToPropertyKey` on a computed property name.
fn property_key_units(value: Option<&Json>) -> Vec<u16> {
    match value {
        None => units_text("undefined"),
        Some(Json::Str(units)) => units.clone(),
        Some(Json::Null) => units_text("null"),
        Some(Json::Bool(value)) => units_text(if *value { "true" } else { "false" }),
        Some(Json::Num(value)) => units_text(&js_json::number_to_string(*value)),
        Some(Json::Arr(items)) => {
            let mut out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(0x2C);
                }
                match item {
                    Json::Null => {}
                    other => out.extend(property_key_units(Some(other))),
                }
            }
            out
        }
        Some(Json::Obj(_)) => units_text("[object Object]"),
    }
}

/// `JSON.stringify(value)` as a template literal interpolates it: `undefined` for missing.
fn template_json(value: Option<&Json>) -> Vec<u16> {
    match value {
        None => units_text("undefined"),
        Some(value) => js_json::stringify(value),
    }
}

fn strict_units(value: Option<&Json>) -> Option<&[u16]> {
    match value {
        Some(Json::Str(units)) => Some(units),
        _ => None,
    }
}

/// The indentation of the document's first indented member line, or two spaces.
fn indent_unit(text: &[u16]) -> Vec<u16> {
    for at in 0..=text.len() {
        if at > 0 && !utf16::is_line_terminator(text[at - 1]) {
            continue;
        }
        let mut end = at;
        while end < text.len() && matches!(text[end], 0x20 | 0x09) {
            end += 1;
        }
        if end > at
            && text
                .get(end)
                .is_some_and(|&u| matches!(u, 0x22 | 0x7D | 0x5D))
        {
            return text[at..end].to_vec();
        }
    }
    DEFAULT_INDENT.to_vec()
}

/// JavaScript `text.lastIndexOf('\n', position - 1) + 1`.
fn line_start(text: &[u16], position: usize) -> usize {
    if text.is_empty() {
        return 0;
    }
    let from = if position == 0 { 0 } else { position - 1 };
    let from = from.min(text.len() - 1);
    for index in (0..=from).rev() {
        if text[index] == 0x0A {
            return index + 1;
        }
    }
    0
}

/// The whitespace that starts the line holding `position`.
fn line_indent(text: &[u16], position: usize) -> Vec<u16> {
    let start = line_start(text, position);
    let mut end = start;
    while end < text.len() && matches!(text[end], 0x20 | 0x09) {
        end += 1;
    }
    text[start..end].to_vec()
}

/// Whether only spaces and tabs come before `position` on its line.
fn starts_its_line(text: &[u16], position: usize) -> bool {
    let start = line_start(text, position);
    text[start..position]
        .iter()
        .all(|&u| u == 0x20 || u == 0x09)
}

/// Whether `position` is at a line break or the end of the text.
fn ends_line(text: &[u16], position: usize) -> bool {
    position >= text.len() || matches!(text[position], 0x0A | 0x0D)
}

/// Skips whitespace and comments from `position`.
fn skip_blank(text: &[u16], position: usize) -> usize {
    let mut index = position;
    loop {
        while index < text.len() && utf16::is_whitespace(text[index]) {
            index += 1;
        }
        if utf16::starts_with(text, index, "//") {
            index = match utf16::index_of_unit(text, index, 0x0A) {
                Some(end) => end,
                None => text.len(),
            };
        } else if utf16::starts_with(text, index, "/*") {
            index = match utf16::index_of(text, index + 2, "*/") {
                Some(end) => end + 2,
                None => text.len(),
            };
        } else {
            return index;
        }
    }
}

/// Where the line that `position` is on ends, when only spaces and comments follow `position` on
/// it; otherwise `position` itself.
fn line_end_after(text: &[u16], position: usize) -> usize {
    let mut index = position;
    loop {
        while text.get(index).is_some_and(|&u| u == 0x20 || u == 0x09) {
            index += 1;
        }
        if utf16::starts_with(text, index, "//") {
            return match utf16::index_of_unit(text, index, 0x0A) {
                Some(end) => end,
                None => text.len(),
            };
        }
        if utf16::starts_with(text, index, "/*") {
            let Some(end) = utf16::index_of(text, index + 2, "*/") else {
                return position;
            };
            if text[index..end].contains(&0x0A) {
                return position;
            }
            index = end + 2;
            continue;
        }
        if ends_line(text, index) {
            return index;
        }
        return position;
    }
}

/// Past the line break at `position`, if there is one there.
fn through_line_break(text: &[u16], position: usize) -> usize {
    if utf16::starts_with(text, position, "\r\n") {
        position + 2
    } else if text.get(position) == Some(&0x0A) {
        position + 1
    } else {
        position
    }
}

/// `JSON.stringify(value, null, gap)` for a clipped gap string.
fn stringify_pretty(value: &Json, gap: &[u16]) -> Vec<u16> {
    if gap.is_empty() {
        return js_json::stringify(value);
    }
    let mut out = Vec::new();
    write_pretty(value, gap, 0, &mut out);
    out
}

fn write_pretty(value: &Json, gap: &[u16], level: usize, out: &mut Vec<u16>) {
    match value {
        Json::Null => out.extend("null".encode_utf16()),
        Json::Bool(true) => out.extend("true".encode_utf16()),
        Json::Bool(false) => out.extend("false".encode_utf16()),
        Json::Num(number) if number.is_finite() => {
            out.extend(js_json::number_to_string(*number).encode_utf16());
        }
        Json::Num(_) => out.extend("null".encode_utf16()),
        Json::Str(text) => js_json::quote(text, out),
        Json::Arr(items) => {
            if items.is_empty() {
                out.extend("[]".encode_utf16());
                return;
            }
            out.push(0x5B);
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(0x2C);
                }
                newline(out, gap, level + 1);
                write_pretty(item, gap, level + 1, out);
            }
            newline(out, gap, level);
            out.push(0x5D);
        }
        Json::Obj(entries) => {
            if entries.is_empty() {
                out.extend("{}".encode_utf16());
                return;
            }
            out.push(0x7B);
            for (index, (key, item)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push(0x2C);
                }
                newline(out, gap, level + 1);
                js_json::quote(key, out);
                out.extend(": ".encode_utf16());
                write_pretty(item, gap, level + 1, out);
            }
            newline(out, gap, level);
            out.push(0x7D);
        }
    }
}

fn newline(out: &mut Vec<u16>, gap: &[u16], level: usize) {
    out.push(0x0A);
    for _ in 0..level {
        out.extend_from_slice(gap);
    }
}

/// `value` as JSON, its continuation lines indented under a member at `indent`.
fn format_value(
    value: Option<&Json>,
    unit: &[u16],
    indent: &[u16],
    eol: &[u16],
) -> Result<Vec<u16>, String> {
    let Some(value) = value else {
        return Err(UNDEFINED_REPLACE.to_owned());
    };
    let clipped = &unit[..unit.len().min(10)];
    let printed = stringify_pretty(value, clipped);
    let mut out = Vec::with_capacity(printed.len());
    for unit in printed {
        if unit == 0x0A {
            out.extend_from_slice(eol);
            out.extend_from_slice(indent);
        } else {
            out.push(unit);
        }
    }
    Ok(out)
}

fn member_text(
    key: Option<&Json>,
    value: Option<&Json>,
    unit: &[u16],
    indent: &[u16],
    eol: &[u16],
) -> Result<Vec<u16>, String> {
    let mut out = template_json(key);
    out.extend(": ".encode_utf16());
    out.extend(format_value(value, unit, indent, eol)?);
    Ok(out)
}

fn splice(text: &[u16], start: usize, end: usize, insert: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(text.len() - (end - start) + insert.len());
    out.extend_from_slice(&text[..start]);
    out.extend_from_slice(insert);
    out.extend_from_slice(&text[end..]);
    out
}

/// Adds `key` as the last member of `object`.
fn insert_member(
    text: &[u16],
    object: &JsonNode,
    key: Option<&Json>,
    value: Option<&Json>,
    unit: &[u16],
) -> Result<Vec<u16>, String> {
    let close = object.end - 1;
    let eol = line_break(text);
    let members = object.members().unwrap_or(&[]);
    let Some(last) = members.last() else {
        let outer = line_indent(text, object.start);
        let mut indent = outer.clone();
        indent.extend_from_slice(unit);
        let inside = utf16::trim_end(&text[object.start + 1..close]);
        let mut insert = inside.to_vec();
        insert.extend_from_slice(&eol);
        insert.extend_from_slice(&indent);
        insert.extend(member_text(key, value, unit, &indent, &eol)?);
        insert.extend_from_slice(&eol);
        insert.extend_from_slice(&outer);
        return Ok(splice(text, object.start + 1, close, &insert));
    };
    let after_value = skip_blank(text, last.value.end);
    let trailing_comma = text.get(after_value) == Some(&0x2C);
    let multiline = text[object.start..last.key_start].contains(&0x0A);
    if !multiline {
        let mut member = template_json(key);
        member.extend(": ".encode_utf16());
        member.extend(template_json(value));
        if trailing_comma {
            let mut insert = vec![0x20];
            insert.extend_from_slice(&member);
            insert.push(0x2C);
            return Ok(splice(text, after_value + 1, after_value + 1, &insert));
        }
        let mut insert = vec![0x2C, 0x20];
        insert.extend_from_slice(&member);
        return Ok(splice(text, last.value.end, last.value.end, &insert));
    }
    let indent = line_indent(text, last.key_start);
    let member = member_text(key, value, unit, &indent, &eol)?;
    if trailing_comma {
        let end = line_end_after(text, after_value + 1);
        let mut insert = Vec::new();
        insert.extend_from_slice(&eol);
        insert.extend_from_slice(&indent);
        insert.extend_from_slice(&member);
        insert.push(0x2C);
        return Ok(splice(text, end, end, &insert));
    }
    let end = line_end_after(text, last.value.end);
    let mut insert = Vec::new();
    insert.extend_from_slice(&eol);
    insert.extend_from_slice(&indent);
    insert.extend_from_slice(&member);
    let with_member = splice(text, end, end, &insert);
    Ok(splice(
        &with_member,
        last.value.end,
        last.value.end,
        &[0x2C],
    ))
}

/// Replaces the value of `member`, keeping its key and everything around it.
fn replace_member_value(
    text: &[u16],
    member: &JsonMember,
    value: Option<&Json>,
    unit: &[u16],
) -> Result<Vec<u16>, String> {
    let multiline = starts_its_line(text, member.key_start);
    let formatted = if multiline {
        let indent = line_indent(text, member.key_start);
        let eol = line_break(text);
        format_value(value, unit, &indent, &eol)?
    } else {
        template_json(value)
    };
    Ok(splice(
        text,
        member.value.start,
        member.value.end,
        &formatted,
    ))
}

/// Removes the only member of `object` with its own lines, keeping the comments around it; an
/// object left with nothing but whitespace closes up to `{}`.
fn remove_only_member(text: &[u16], object: &JsonNode, member: &JsonMember) -> Vec<u16> {
    let after_value = skip_blank(text, member.value.end);
    let value_end = if text.get(after_value) == Some(&0x2C) {
        after_value + 1
    } else {
        member.value.end
    };
    let end = line_end_after(text, value_end);
    let own_lines = starts_its_line(text, member.key_start) && ends_line(text, end);
    let mut spaces_after = value_end;
    while text
        .get(spaces_after)
        .is_some_and(|&u| u == 0x20 || u == 0x09)
    {
        spaces_after += 1;
    }
    let without = if own_lines {
        splice(
            text,
            line_start(text, member.key_start),
            through_line_break(text, end),
            &[],
        )
    } else {
        splice(text, member.key_start, spaces_after, &[])
    };
    let close = object.end - 1 - (text.len() - without.len());
    if close > object.start && trim(&without[object.start + 1..close]).is_empty() {
        splice(&without, object.start + 1, close, &[])
    } else {
        without
    }
}

/// Removes `member` from `object` with its separating comma and, on its own lines, its lines.
fn remove_member(text: &[u16], object: &JsonNode, index: usize, member: &JsonMember) -> Vec<u16> {
    let members = object.members().unwrap_or(&[]);
    if index >= members.len() {
        return text.to_vec();
    }
    if members.len() == 1 {
        return remove_only_member(text, object, member);
    }
    let after_value = skip_blank(text, member.value.end);
    let trailing_comma = text.get(after_value) == Some(&0x2C);
    if let Some(next) = members.get(index + 1) {
        let line_end = line_end_after(text, after_value + 1);
        let own_lines =
            trailing_comma && starts_its_line(text, member.key_start) && ends_line(text, line_end);
        return if own_lines {
            splice(
                text,
                line_start(text, member.key_start),
                through_line_break(text, line_end),
                &[],
            )
        } else {
            splice(text, member.key_start, next.key_start, &[])
        };
    }
    let previous = &members[index - 1];
    if starts_its_line(text, member.key_start) {
        let break_start = line_start(text, member.key_start).wrapping_sub(1);
        let mut end = line_end_after(
            text,
            if trailing_comma {
                after_value + 1
            } else {
                member.value.end
            },
        );
        let mut from = if break_start > 0 && text[break_start - 1] == 0x0D {
            break_start - 1
        } else {
            break_start
        };
        if !ends_line(text, end) {
            from = member.key_start;
            while text.get(end).is_some_and(|&u| u == 0x20 || u == 0x09) {
                end += 1;
            }
        }
        let without = splice(text, from, end, &[]);
        if trailing_comma {
            return without;
        }
        let comma = skip_blank(&without, previous.value.end);
        return if without.get(comma) == Some(&0x2C) {
            splice(&without, comma, comma + 1, &[])
        } else {
            without
        };
    }
    let comma = skip_blank(text, previous.value.end);
    let end = if trailing_comma {
        after_value + 1
    } else {
        member.value.end
    };
    if text.get(comma) == Some(&0x2C) && !trailing_comma {
        splice(text, comma, end, &[])
    } else {
        splice(text, member.key_start, end, &[])
    }
}

/// A new document holding only `container.key`.
fn new_document(container: Option<&Json>, key: Option<&Json>, value: Option<&Json>) -> Vec<u16> {
    let mut inner = Vec::new();
    if let Some(value) = value {
        js_json::set_key(&mut inner, property_key_units(key), value.clone());
    }
    let mut outer = Vec::new();
    js_json::set_key(&mut outer, property_key_units(container), Json::Obj(inner));
    let mut out = stringify_pretty(&Json::Obj(outer), DEFAULT_INDENT);
    out.push(0x0A);
    out
}

/// The text with `container.key` set to `value`, with JS values (an absent `container`, `key` or
/// `value` is `undefined`). `Err` carries the TypeError text the original throws.
pub fn set_nested_member_value(
    text: &[u16],
    container: Option<&Json>,
    key: Option<&Json>,
    value: Option<&Json>,
) -> Result<Option<Vec<u16>>, String> {
    if trim(text).is_empty() {
        return Ok(Some(new_document(container, key, value)));
    }
    let Some(root) = parse_json_tree(text) else {
        return Ok(None);
    };
    let Some(root_members) = root.members() else {
        return Ok(None);
    };
    let unit = indent_unit(text);
    let holder_index = match strict_units(container) {
        Some(name) => find_member(&root, name),
        None => None,
    };
    let Some(holder_index) = holder_index else {
        let mut inner = Vec::new();
        if let Some(value) = value {
            js_json::set_key(&mut inner, property_key_units(key), value.clone());
        }
        let holder_value = Json::Obj(inner);
        return Ok(Some(insert_member(
            text,
            &root,
            container,
            Some(&holder_value),
            &unit,
        )?));
    };
    let Some(holder) = root_members.get(holder_index) else {
        return Ok(None);
    };
    let Some(holder_members) = holder.value.members() else {
        return Ok(None);
    };
    let existing = match strict_units(key) {
        Some(name) => find_member(&holder.value, name),
        None => None,
    };
    if let Some(existing) = existing {
        let member = &holder_members[existing];
        return Ok(Some(replace_member_value(text, member, value, &unit)?));
    }
    Ok(Some(insert_member(text, &holder.value, key, value, &unit)?))
}

/// The text with `container.key` set to `value`, or `None` when the document is not an object of
/// objects there. An empty document becomes a new one.
pub fn set_nested_member(
    text: &[u16],
    container: &[u16],
    key: &[u16],
    value: &Json,
) -> Option<Vec<u16>> {
    let container = Json::Str(container.to_vec());
    let key = Json::Str(key.to_vec());
    set_nested_member_value(text, Some(&container), Some(&key), Some(value))
        .ok()
        .flatten()
}

/// The text with the value of `container.entry.member` replaced, which must exist.
pub fn replace_entry_member(
    text: &[u16],
    container: &[u16],
    entry: &[u16],
    member: &[u16],
    value: &Json,
) -> Option<Vec<u16>> {
    let root = parse_json_tree(text)?;
    let holder = &root.members()?[find_member(&root, container)?].value;
    let server = &holder.members()?[find_member(holder, entry)?].value;
    let old = &server.members()?[find_member(server, member)?];
    replace_member_value(text, old, Some(value), &indent_unit(text)).ok()
}

/// The text without any `container.key`, with JS values for the keys (a non-string key never
/// matches a parsed object's string key).
pub fn remove_nested_member_value(
    text: &[u16],
    container: Option<&Json>,
    key: Option<&Json>,
) -> Option<Vec<u16>> {
    let mut current = text.to_vec();
    loop {
        let root = parse_json_tree(&current)?;
        root.members()?;
        let Some(container_units) = strict_units(container) else {
            return Some(current);
        };
        let Some(holder_index) = find_member(&root, container_units) else {
            return Some(current);
        };
        let holder = &root.members()?[holder_index];
        if holder.value.members().is_none() {
            return Some(current);
        }
        let Some(key_units) = strict_units(key) else {
            return Some(current);
        };
        let Some(member_index) = find_member(&holder.value, key_units) else {
            return Some(current);
        };
        let member = &holder.value.members()?[member_index];
        let removed = remove_member(&current, &holder.value, member_index, member);
        if removed == current {
            return None;
        }
        current = removed;
    }
}

/// The text without any `container.key`, or `None` when the document is not an object.
pub fn remove_nested_member(text: &[u16], container: &[u16], key: &[u16]) -> Option<Vec<u16>> {
    let container = Json::Str(container.to_vec());
    let key = Json::Str(key.to_vec());
    remove_nested_member_value(text, Some(&container), Some(&key))
}
