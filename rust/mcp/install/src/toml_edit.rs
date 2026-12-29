//! The `[mcp_servers.<name>]` table of a Codex `config.toml`, found and edited line by line so
//! the rest of the file keeps its comments, order, and spacing. A server written in another form,
//! such as an inline table or dotted keys, is reported rather than rewritten.

use crate::utf16::{
    self, is_line_terminator, is_whitespace, join_lines, line_break, split_lines, trim, trim_end,
};

const SERVERS_TABLE: &str = "mcp_servers";
const TRIPLE_DOUBLE: [u16; 3] = [0x22, 0x22, 0x22];
const TRIPLE_SINGLE: [u16; 3] = [0x27, 0x27, 0x27];

fn basic_escape(unit: u16) -> Option<u16> {
    Some(match unit {
        0x22 => 0x22,
        0x5C => 0x5C,
        0x62 => 0x08,
        0x66 => 0x0C,
        0x6E => 0x0A,
        0x72 => 0x0D,
        0x74 => 0x09,
        _ => return None,
    })
}

fn is_bare_key_unit(unit: u16) -> bool {
    matches!(unit, 0x30..=0x39 | 0x41..=0x5A | 0x61..=0x7A | 0x5F | 0x2D)
}

fn unit_at(source: &[u16], index: usize) -> Option<u16> {
    source.get(index).copied()
}

/// A dotted TOML key, such as `mcp_servers."pairdraw".env`, as its parts.
fn parse_key_path(source: &[u16]) -> Option<Vec<Vec<u16>>> {
    let mut parts = Vec::new();
    let mut index = 0;
    loop {
        while matches!(unit_at(source, index), Some(0x20 | 0x09)) {
            index += 1;
        }
        match unit_at(source, index) {
            Some(0x22) => {
                let mut part = Vec::new();
                index += 1;
                while index < source.len() && source[index] != 0x22 {
                    if source[index] == 0x5C {
                        let escape = unit_at(source, index + 1)?;
                        part.push(basic_escape(escape)?);
                        index += 2;
                    } else {
                        part.push(source[index]);
                        index += 1;
                    }
                }
                if unit_at(source, index) != Some(0x22) {
                    return None;
                }
                index += 1;
                parts.push(part);
            }
            Some(0x27) => {
                let end = utf16::index_of_unit(source, index + 1, 0x27)?;
                parts.push(source[index + 1..end].to_vec());
                index = end + 1;
            }
            _ => {
                let start = index;
                while index < source.len() && is_bare_key_unit(source[index]) {
                    index += 1;
                }
                if index == start {
                    return None;
                }
                parts.push(source[start..index].to_vec());
            }
        }
        while matches!(unit_at(source, index), Some(0x20 | 0x09)) {
            index += 1;
        }
        if index >= source.len() {
            return Some(parts);
        }
        if source[index] != 0x2E {
            return None;
        }
        index += 1;
    }
}

/// Whether only JavaScript whitespace then an optional comment remains to the end.
fn trailing_whitespace_or_comment(rest: &[u16]) -> bool {
    let mut index = 0;
    while index < rest.len() && is_whitespace(rest[index]) {
        index += 1;
    }
    if index == rest.len() {
        return true;
    }
    if rest[index] != 0x23 {
        return false;
    }
    !rest[index + 1..].iter().any(|&u| is_line_terminator(u))
}

/// A string value written as a TOML basic or literal string on one line.
fn string_value(source: &[u16]) -> Option<Vec<u16>> {
    if source.first() == Some(&0x22) {
        let mut index = 1;
        let mut close = None;
        while index < source.len() {
            let unit = source[index];
            if unit == 0x22 {
                close = Some(index);
                break;
            }
            if unit == 0x5C {
                let next = unit_at(source, index + 1)?;
                if is_line_terminator(next) {
                    break;
                }
                index += 2;
            } else {
                index += 1;
            }
        }
        if let Some(close) = close
            && trailing_whitespace_or_comment(&source[close + 1..])
        {
            let inner = &source[1..close];
            let mut out = Vec::new();
            let mut at = 0;
            while at < inner.len() {
                if inner[at] == 0x5C && at + 1 < inner.len() {
                    match basic_escape(inner[at + 1]) {
                        Some(mapped) => out.push(mapped),
                        None => {
                            out.push(inner[at]);
                            out.push(inner[at + 1]);
                        }
                    }
                    at += 2;
                } else {
                    out.push(inner[at]);
                    at += 1;
                }
            }
            return Some(out);
        }
    }
    if source.first() == Some(&0x27) {
        let close = utf16::index_of_unit(source, 1, 0x27)?;
        if trailing_whitespace_or_comment(&source[close + 1..]) {
            return Some(source[1..close].to_vec());
        }
    }
    None
}

#[derive(Clone, Debug)]
struct TableHeader {
    path: Vec<Vec<u16>>,
}

/// What a scan of the file found about one server's entry.
#[derive(Clone, Debug)]
pub struct TomlServerScan {
    /// Line ranges `[start, end)` of the server's tables, its own and its sub-tables.
    pub blocks: Vec<(usize, usize)>,
    /// The `command` of the server's own table, when it is a one-line string.
    pub command: Option<String>,
    /// Its own table exists.
    pub table: bool,
    /// The server is written in a form other than its own table.
    pub other_form: bool,
    /// `mcp_servers` is an inline table, which cannot gain a table of its own.
    pub inline_servers: bool,
    /// Every table header, by path, to compare a file before and after an edit.
    pub headers: Vec<String>,
}

/// What is between the opening brackets and their closing brackets on a table line.
fn header_content(line: &[u16], double: bool) -> Option<Vec<u16>> {
    let mut index = 0;
    while index < line.len() && is_whitespace(line[index]) {
        index += 1;
    }
    if line.get(index) != Some(&0x5B) {
        return None;
    }
    index += 1;
    if double {
        if line.get(index) != Some(&0x5B) {
            return None;
        }
        index += 1;
    } else if line.get(index) == Some(&0x5B) {
        return None;
    }
    while index < line.len() && is_whitespace(line[index]) {
        index += 1;
    }
    let content_start = index;
    let mut close = content_start;
    while close < line.len() {
        let unit = line[close];
        if is_line_terminator(unit) {
            return None;
        }
        if double {
            if unit == 0x5D
                && line.get(close + 1) == Some(&0x5D)
                && trailing_whitespace_or_comment(&line[close + 2..])
            {
                return Some(trim_end(&line[content_start..close]).to_vec());
            }
        } else if unit == 0x5D && trailing_whitespace_or_comment(&line[close + 1..]) {
            return Some(trim_end(&line[content_start..close]).to_vec());
        }
        close += 1;
    }
    None
}

/// Where a multi-line string opened with `quote` ends on `line`, searching from `from`; `None`
/// if not on it.
fn multiline_end(line: &[u16], from: usize, quote: &[u16; 3]) -> Option<usize> {
    let mut index = from;
    while index < line.len() {
        if quote[0] == 0x22 && line[index] == 0x5C {
            index += 2;
        } else if utf16::starts_with_units(line, index, quote) {
            // Up to two more quotes right before the closing ones belong to the string.
            let mut end = index + 3;
            while end < line.len() && line[end] == quote[0] && end - index < 5 {
                end += 1;
            }
            return Some(end);
        } else {
            index += 1;
        }
    }
    None
}

/// The index just after the basic string that opens at `from`.
fn basic_string_end(line: &[u16], from: usize) -> usize {
    let mut index = from + 1;
    while index < line.len() {
        if line[index] == 0x5C {
            index += 2;
        } else if line[index] == 0x22 {
            return index + 1;
        } else {
            index += 1;
        }
    }
    index
}

/// Lines that open a table, outside multi-line strings.
fn table_headers(lines: &[Vec<u16>]) -> Vec<Option<TableHeader>> {
    let mut open: Option<&[u16; 3]> = None;
    let mut headers = Vec::with_capacity(lines.len());
    for line in lines {
        let mut header = None;
        if open.is_none() {
            let content = header_content(line, false).or_else(|| header_content(line, true));
            if let Some(path) = content.as_deref().and_then(parse_key_path) {
                header = Some(TableHeader { path });
            }
        }
        let mut index = 0;
        while index < line.len() {
            if let Some(quote) = open {
                let Some(close) = multiline_end(line, index, quote) else {
                    break;
                };
                index = close;
                open = None;
                continue;
            }
            let unit = line[index];
            if unit == 0x23 {
                break;
            }
            if utf16::starts_with_units(line, index, &TRIPLE_DOUBLE)
                || utf16::starts_with_units(line, index, &TRIPLE_SINGLE)
            {
                open = Some(if unit == 0x22 {
                    &TRIPLE_DOUBLE
                } else {
                    &TRIPLE_SINGLE
                });
                index += 3;
            } else if unit == 0x22 {
                index = basic_string_end(line, index);
            } else if unit == 0x27 {
                match utf16::index_of_unit(line, index + 1, 0x27) {
                    Some(close) => index = close + 1,
                    None => break,
                }
            } else {
                index += 1;
            }
        }
        headers.push(header);
    }
    headers
}

fn starts_with_path(path: &[Vec<u16>], prefix: &[Vec<u16>]) -> bool {
    path.len() >= prefix.len()
        && prefix
            .iter()
            .enumerate()
            .all(|(index, part)| path[index] == *part)
}

/// `KEY_VALUE_PATTERN.exec(line)`: the key source and the value source.
fn key_value(line: &[u16]) -> Option<(&[u16], &[u16])> {
    let mut start = 0;
    while start < line.len() && is_whitespace(line[start]) {
        start += 1;
    }
    let mut at = start;
    while at < line.len() && line[at] != 0x3D {
        at += 1;
    }
    if at >= line.len() {
        return None;
    }
    let raw = &line[start..at];
    if raw.is_empty() {
        return None;
    }
    if raw.iter().any(|&u| matches!(u, 0x3D | 0x23 | 0x5B | 0x5D)) {
        return None;
    }
    let key = trim_end(raw);
    let mut value_start = at + 1;
    while value_start < line.len() && is_whitespace(line[value_start]) {
        value_start += 1;
    }
    Some((key, &line[value_start..]))
}

/// `new RegExp((^|[{,\s])["']?<name>["']?\s*=).test(value)` for a literal name.
fn names_inline_server(value: &[u16], name: &[u16]) -> bool {
    if name.is_empty() {
        return false;
    }
    for at in 0..value.len() {
        let starts = at == 0
            || matches!(value[at - 1], 0x7B | 0x2C) // { or ,
            || is_whitespace(value[at - 1]);
        if !starts {
            continue;
        }
        for quoted in [true, false] {
            let mut index = at;
            if quoted {
                match unit_at(value, index) {
                    Some(0x22 | 0x27) => index += 1,
                    _ => continue,
                }
            }
            if !utf16::starts_with_units(value, index, name) {
                continue;
            }
            index += name.len();
            if let Some(0x22 | 0x27) = unit_at(value, index) {
                index += 1;
            }
            while index < value.len() && is_whitespace(value[index]) {
                index += 1;
            }
            if unit_at(value, index) == Some(0x3D) {
                return true;
            }
        }
    }
    false
}

/// `scanServer(text, name)`, with a separate name string for the inline-table check when the
/// caller passed a non-string name (strict comparison never matches a parsed table path).
pub fn scan_server_named_units(text: &[u16], name: &[u16], inline_name: &[u16]) -> TomlServerScan {
    let lines = split_lines(text);
    let headers = table_headers(&lines);
    let own = vec![utf16::units(SERVERS_TABLE), name.to_vec()];
    let mut scan = TomlServerScan {
        blocks: Vec::new(),
        command: None,
        table: false,
        other_form: false,
        inline_servers: false,
        headers: Vec::new(),
    };
    let mut current: Vec<Vec<u16>> = Vec::new();
    let mut in_block = false;
    for (number, line) in lines.iter().enumerate() {
        if let Some(header) = &headers[number] {
            if in_block && let Some(block) = scan.blocks.last_mut() {
                block.1 = number;
            }
            in_block = false;
            current = header.path.clone();
            let mut joined = Vec::new();
            for (index, part) in header.path.iter().enumerate() {
                if index > 0 {
                    joined.push(0);
                }
                joined.extend_from_slice(part);
            }
            scan.headers.push(utf16::string(&joined));
            if starts_with_path(&current, &own) {
                in_block = true;
                scan.blocks.push((number, lines.len()));
                if current.len() == own.len() {
                    scan.table = true;
                }
            }
            continue;
        }
        let Some((key_source, value_source)) = key_value(line) else {
            continue;
        };
        let Some(key) = parse_key_path(key_source) else {
            continue;
        };
        let mut path = current.clone();
        path.extend(key.iter().cloned());
        if current.len() == own.len()
            && starts_with_path(&current, &own)
            && key.len() == 1
            && key[0] == utf16::units("command")
        {
            scan.command = string_value(trim(value_source)).map(|value| utf16::string(&value));
        }
        if current.is_empty() && path.len() == 1 && path[0] == utf16::units(SERVERS_TABLE) {
            scan.inline_servers = true;
            if names_inline_server(value_source, inline_name) {
                scan.other_form = true;
            }
        }
        if current.len() < own.len() && starts_with_path(&path, &own) {
            scan.other_form = true;
        }
    }
    scan
}

/// The `command` and `args` of `[mcp_servers.<name>]`, as a TOML reader sees them.
pub fn toml_entry(text: &str, name: &str) -> Option<(String, Vec<String>)> {
    let file: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
    let entry = file.get(SERVERS_TABLE)?.get(name)?;
    let command = entry.get("command")?.as_str()?.to_owned();
    let args = entry
        .get("args")
        .and_then(toml::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    Some((command, args))
}

/// Where the one-line string or the array that starts at `line[from]` of `lines[number]` ends:
/// the line, and the offset just after the value.
fn value_end(lines: &[Vec<u16>], number: usize, from: usize) -> Option<(usize, usize)> {
    let line = lines.get(number)?;
    match line.get(from)? {
        0x22 => return Some((number, basic_string_end(line, from))),
        0x27 => return Some((number, utf16::index_of_unit(line, from + 1, 0x27)? + 1)),
        0x5B => {}
        _ => return None,
    }
    let mut depth = 0_usize;
    let mut at = from;
    for (number, line) in lines.iter().enumerate().skip(number) {
        while at < line.len() {
            match line[at] {
                0x23 => break,
                0x22 => at = basic_string_end(line, at),
                0x27 => at = utf16::index_of_unit(line, at + 1, 0x27)? + 1,
                unit => {
                    at += 1;
                    if unit == 0x5B {
                        depth += 1;
                    } else if unit == 0x5D {
                        depth = depth.checked_sub(1)?;
                        if depth == 0 {
                            return Some((number, at));
                        }
                    }
                }
            }
        }
        at = 0;
    }
    None
}

/// The file with the server's `command` replaced and its `args`, if it has them, emptied.
/// Comments on those lines, and every other line, stay. `None` when `command` is not a line of
/// the server's own table.
pub fn upgrade_server_table(text: &str, name: &str, command: &str) -> Option<String> {
    let source = utf16::units(text);
    let mut lines = split_lines(&source);
    let headers = table_headers(&lines);
    let own = [utf16::units(SERVERS_TABLE), utf16::units(name)];
    let start = headers
        .iter()
        .position(|header| header.as_ref().is_some_and(|header| header.path == own))?;
    let end = headers
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, header)| header.is_some())
        .map_or(lines.len(), |(number, _)| number);
    let mut command_repr = Vec::new();
    js_json::quote(&utf16::units(command), &mut command_repr);
    let mut replaced = false;
    // From the last line, so that a value over several lines moves nothing still to be read.
    for number in (start + 1..end).rev() {
        let Some((key, value)) = key_value(&lines[number]) else {
            continue;
        };
        let repr = if key == utf16::units("command") {
            command_repr.clone()
        } else if key == utf16::units("args") {
            utf16::units("[]")
        } else {
            continue;
        };
        let from = lines[number].len() - value.len();
        let is_command = key == utf16::units("command");
        let (last, after) = value_end(&lines, number, from)?;
        let mut line = lines[number][..from].to_vec();
        line.extend(repr);
        line.extend_from_slice(&lines[last][after..]);
        lines.splice(number..=last, [line]);
        replaced |= is_command;
    }
    replaced.then(|| utf16::string(&join_lines(&lines, &line_break(&source))))
}

fn is_blank_or_comment(line: &[u16]) -> bool {
    let trimmed = trim(line);
    trimmed.is_empty() || trimmed.first() == Some(&0x23)
}

/// The file without the server's tables; comments just above the next table stay with it.
pub fn remove_server_tables_units(text: &[u16], scan: &TomlServerScan) -> Vec<u16> {
    let mut lines = split_lines(text);
    // Collapsing blank lines can take the last lines of the block before; it ends no later.
    let mut limit = lines.len();
    for &(start, block_end) in scan.blocks.iter().rev() {
        let mut end = block_end.min(limit);
        while end > start + 1 && is_blank_or_comment(&lines[end - 1]) {
            end -= 1;
        }
        if start < end {
            lines.drain(start..end);
        }
        // Keep one blank line where the removed tables were, and none at the end of the file.
        let mut at = start;
        while at > 0
            && trim(&lines[at - 1]).is_empty()
            && (at + 1 >= lines.len() || trim(&lines[at]).is_empty())
        {
            lines.remove(at - 1);
            at -= 1;
        }
        if at == 0 {
            while lines.len() > 1 && trim(&lines[0]).is_empty() {
                lines.remove(0);
            }
        }
        limit = at;
    }
    let eol = line_break(text);
    join_lines(&lines, &eol)
}

fn ends_with_line_break(text: &[u16]) -> bool {
    text.last() == Some(&0x0A)
}

fn ends_with_two_line_breaks(text: &[u16]) -> bool {
    let mut end = text.len();
    for _ in 0..2 {
        if end == 0 || text[end - 1] != 0x0A {
            return false;
        }
        end -= 1;
        if end > 0 && text[end - 1] == 0x0D {
            end -= 1;
        }
    }
    true
}

fn is_bare_name(name: &[u16]) -> bool {
    !name.is_empty() && name.iter().all(|&u| is_bare_key_unit(u))
}

fn append_server_table_reprs(text: &[u16], name_repr: &[u16], command_repr: &[u16]) -> Vec<u16> {
    let eol = line_break(text);
    let mut header = utf16::units("[");
    header.extend(utf16::units(SERVERS_TABLE));
    header.push(0x2E);
    header.extend_from_slice(name_repr);
    header.push(0x5D);
    let mut command_line = utf16::units("command = ");
    command_line.extend_from_slice(command_repr);
    let mut table = header;
    table.extend_from_slice(&eol);
    table.extend_from_slice(&command_line);
    if trim(text).is_empty() {
        let mut out = table;
        out.extend_from_slice(&eol);
        return out;
    }
    let mut ended = text.to_vec();
    if !ends_with_line_break(&ended) {
        ended.extend_from_slice(&eol);
    }
    let mut separated = ended;
    if !ends_with_two_line_breaks(&separated) {
        separated.extend_from_slice(&eol);
    }
    separated.extend_from_slice(&table);
    separated.extend_from_slice(&eol);
    separated
}

/// The file with a table for the server appended.
pub fn append_server_table_units(text: &[u16], name: &[u16], command: &[u16]) -> Vec<u16> {
    let mut name_repr = Vec::new();
    if is_bare_name(name) {
        name_repr.extend_from_slice(name);
    } else {
        js_json::quote(name, &mut name_repr);
    }
    let mut command_repr = Vec::new();
    js_json::quote(command, &mut command_repr);
    append_server_table_reprs(text, &name_repr, &command_repr)
}

/// `appendServerTable(text, name, command)` with values as JavaScript holds them (`undefined`
/// prints as `undefined` inside the template, and `JSON.stringify` formats the rest).
pub fn append_server_table_value(
    text: &str,
    name: Option<&js_json::Json>,
    command: Option<&js_json::Json>,
) -> String {
    let name_repr = match name {
        Some(js_json::Json::Str(units)) if is_bare_name(units) => units.clone(),
        Some(value) => js_json::stringify(value),
        None => utf16::units("undefined"),
    };
    let command_repr = match command {
        Some(value) => js_json::stringify(value),
        None => utf16::units("undefined"),
    };
    utf16::string(&append_server_table_reprs(
        &utf16::units(text),
        &name_repr,
        &command_repr,
    ))
}

/// `scanServer(text, name)`.
pub fn scan_server_units(text: &[u16], name: &[u16]) -> TomlServerScan {
    scan_server_named_units(text, name, name)
}

/// `scanServer(text, name)` with JS-string coercion for the inline-table name.
pub fn scan_server_named(text: &str, name: &str, inline_name: &str) -> TomlServerScan {
    scan_server_named_units(
        &utf16::units(text),
        &utf16::units(name),
        &utf16::units(inline_name),
    )
}

/// `scanServer(text, name)`.
pub fn scan_server(text: &str, name: &str) -> TomlServerScan {
    scan_server_units(&utf16::units(text), &utf16::units(name))
}

/// The file without the server's tables.
pub fn remove_server_tables(text: &str, scan: &TomlServerScan) -> String {
    utf16::string(&remove_server_tables_units(&utf16::units(text), scan))
}

/// The file with a table for the server appended.
pub fn append_server_table(text: &str, name: &str, command: &str) -> String {
    utf16::string(&append_server_table_units(
        &utf16::units(text),
        &utf16::units(name),
        &utf16::units(command),
    ))
}
