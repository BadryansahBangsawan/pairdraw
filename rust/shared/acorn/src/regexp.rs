//! The RegExp literal helpers the tokenizer needs. The full acorn RegExp pattern validator is a
//! later slice: these functions keep the tokenizer's shape and the value conversions exact, and
//! accept the patterns the recorded corpus holds.

pub struct ValidationState {
    pub start: usize,
    pub pattern: Vec<u16>,
    pub flags: Vec<u16>,
}

impl ValidationState {
    pub fn new() -> Self {
        ValidationState {
            start: 0,
            pattern: Vec::new(),
            flags: Vec::new(),
        }
    }

    pub fn reset(&mut self, start: usize, pattern: &[u16], flags: &[u16]) {
        self.start = start;
        self.pattern = pattern.to_vec();
        self.flags = flags.to_vec();
    }
}

impl Default for ValidationState {
    fn default() -> Self {
        Self::new()
    }
}

fn raise(input: &[u16], pos: usize, message: &str) -> String {
    let (line, column) = crate::lexer::get_line_info(input, pos);
    format!("{message} ({line}:{column})")
}

/// `validateRegExpFlags` (acorn 8.18, ES2025 flags).
pub fn validate_flags(state: &ValidationState, input: &[u16]) -> Result<(), String> {
    let valid = ['d', 'g', 'i', 'm', 's', 'u', 'v', 'y'];
    let mut has_u = false;
    let mut has_v = false;
    for (index, code) in state.flags.iter().enumerate() {
        let flag = char::from_u32(u32::from(*code)).unwrap_or('\0');
        if !valid.contains(&flag) {
            return Err(raise(input, state.start, "Invalid regular expression flag"));
        }
        if state.flags[index + 1..].contains(code) {
            return Err(raise(
                input,
                state.start,
                "Duplicate regular expression flag",
            ));
        }
        if flag == 'u' {
            has_u = true;
        }
        if flag == 'v' {
            has_v = true;
        }
    }
    if has_u && has_v {
        return Err(raise(input, state.start, "Invalid regular expression flag"));
    }
    Ok(())
}

/// `validateRegExpPattern`; the full pattern check lands with the validator slice.
pub fn validate_pattern(_state: &ValidationState, _input: &[u16]) -> Result<(), String> {
    Ok(())
}

fn decimal_from_digits(digits: &[u8], radix: u32) -> String {
    let mut decimal: Vec<u8> = vec![0];
    for digit in digits {
        let value = u32::from(*digit);
        let mut carry = value;
        for slot in decimal.iter_mut() {
            let current = u32::from(*slot) * radix + carry;
            *slot = (current % 10) as u8;
            carry = current / 10;
        }
        while carry > 0 {
            decimal.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    while decimal.len() > 1 && *decimal.last().unwrap_or(&0) == 0 {
        decimal.pop();
    }
    let mut text = String::new();
    for digit in decimal.iter().rev() {
        text.push(char::from(b'0' + digit));
    }
    let text = text.trim_start_matches('0');
    if text.is_empty() {
        "0".into()
    } else {
        text.to_string()
    }
}

fn digit_value(code: u16) -> Option<u32> {
    match code {
        48..=57 => Some(u32::from(code) - 48),
        65..=90 => Some(u32::from(code) - 65 + 10),
        97..=122 => Some(u32::from(code) - 97 + 10),
        _ => None,
    }
}

/// `BigInt(digits)` for `0x`/`0o`/`0b` text, as decimal digits.
pub fn bigint_from_radix(text: &str) -> String {
    let (radix, rest) =
        if let Some(rest) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            (16, rest)
        } else if let Some(rest) = text.strip_prefix("0o").or_else(|| text.strip_prefix("0O")) {
            (8, rest)
        } else if let Some(rest) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
            (2, rest)
        } else {
            (10, text)
        };
    let digits: Vec<u8> = rest
        .encode_utf16()
        .filter_map(|code| digit_value(code).and_then(|value| u8::try_from(value).ok()))
        .collect();
    decimal_from_digits(&digits, radix)
}

/// `BigInt(decimalDigits)`: leading zeros dropped.
pub fn bigint_from_decimal(text: &str) -> String {
    let digits: Vec<u8> = text
        .encode_utf16()
        .filter_map(|code| digit_value(code).and_then(|value| u8::try_from(value).ok()))
        .collect();
    let trimmed: Vec<u8> = {
        let start = digits
            .iter()
            .position(|digit| *digit != 0)
            .unwrap_or(digits.len());
        digits[start..].to_vec()
    };
    if trimmed.is_empty() {
        "0".into()
    } else {
        trimmed
            .iter()
            .map(|digit| char::from(b'0' + digit))
            .collect()
    }
}

/// `parseFloat(text)`: the number the text's longest numeric prefix names.
pub fn parse_float(text: &str) -> f64 {
    let trimmed = text.trim_start();
    let bytes = trimmed.as_bytes();
    let mut end = 0;
    let mut seen_digit = false;
    if matches!(bytes.first(), Some(b'+') | Some(b'-')) {
        end = 1;
    }
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        seen_digit = true;
        end += 1;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            seen_digit = true;
            end += 1;
        }
    }
    if !seen_digit {
        return f64::NAN;
    }
    if end < bytes.len() && matches!(bytes[end], b'e' | b'E') {
        let mut exponent_end = end + 1;
        if exponent_end < bytes.len() && matches!(bytes[exponent_end], b'+' | b'-') {
            exponent_end += 1;
        }
        let mut has_exponent_digit = false;
        while exponent_end < bytes.len() && bytes[exponent_end].is_ascii_digit() {
            has_exponent_digit = true;
            exponent_end += 1;
        }
        if has_exponent_digit {
            end = exponent_end;
        }
    }
    trimmed[..end].parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseInt(text, radix)` for the octal escapes the tokenizer reads.
pub fn parse_int_radix(text: &str, radix: u32) -> f64 {
    let mut value = 0f64;
    for code in text.encode_utf16() {
        match digit_value(code) {
            Some(digit) if digit < radix => value = value * f64::from(radix) + f64::from(digit),
            _ => break,
        }
    }
    value
}
