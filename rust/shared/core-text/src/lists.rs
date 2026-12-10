//! How ordered list items write their numbers (scene-graph `text/lists.ts`).

/// `ListNumberFormat`: how an ordered item's number is written at its nesting level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListNumberFormat {
    Decimal,
    LowerAlpha,
    LowerRoman,
}

impl ListNumberFormat {
    /// The format a name gives; another name writes decimal, as `formatListNumber` does.
    pub fn from_name(name: &str) -> Self {
        match name {
            "LOWER_ALPHA" => Self::LowerAlpha,
            "LOWER_ROMAN" => Self::LowerRoman,
            _ => Self::Decimal,
        }
    }
}

/// `listNumberFormat(level)` (lists.ts:33): decimal, then letters, then roman numerals,
/// repeating as items nest. A fractional level reads `NUMBER_FORMATS` at no index, `undefined`,
/// which `formatListNumber` writes as decimal.
pub fn list_number_format(level: f64) -> ListNumberFormat {
    let at = (js_max(1.0, level) - 1.0) % 3.0;
    if at == 1.0 {
        ListNumberFormat::LowerAlpha
    } else if at == 2.0 {
        ListNumberFormat::LowerRoman
    } else {
        ListNumberFormat::Decimal
    }
}

/// `Math.max(a, b)`: NaN when either is.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `String.fromCharCode(code)` for a code in the letters' range: the code truncated.
fn char_code(code: f64) -> char {
    char::from_u32(code.trunc() as u32).unwrap_or('\u{fffd}')
}

/// `alphabetic(value)` (lists.ts:37): `a`..`z`, then `aa`, as spreadsheet columns count.
fn alphabetic(value: f64) -> String {
    let mut letters = Vec::new();
    let mut rest = value;
    while rest > 0.0 {
        letters.push(char_code(97.0 + (rest - 1.0) % 26.0));
        rest = ((rest - 1.0) / 26.0).floor();
    }
    letters.iter().rev().collect()
}

const ROMAN_DIGITS: [(f64, &str); 13] = [
    (1000.0, "m"),
    (900.0, "cm"),
    (500.0, "d"),
    (400.0, "cd"),
    (100.0, "c"),
    (90.0, "xc"),
    (50.0, "l"),
    (40.0, "xl"),
    (10.0, "x"),
    (9.0, "ix"),
    (5.0, "v"),
    (4.0, "iv"),
    (1.0, "i"),
];

/// `roman(value)` (lists.ts:60). A value it cannot write down whole is left over unwritten.
fn roman(value: f64) -> String {
    let mut rest = value;
    let mut numeral = String::new();
    for (amount, digits) in ROMAN_DIGITS {
        while rest >= amount {
            numeral.push_str(digits);
            rest -= amount;
        }
    }
    numeral
}

/// `formatListNumber(ordinal, format)` (lists.ts:71): an ordered item's number as its level
/// writes it, without the period. A roman numeral is one `m` per thousand, so a caller bounds the
/// ordinal.
pub fn format_list_number(ordinal: f64, format: ListNumberFormat) -> String {
    match format {
        ListNumberFormat::LowerAlpha => alphabetic(ordinal),
        ListNumberFormat::LowerRoman => roman(ordinal),
        ListNumberFormat::Decimal => js_json::number_to_string(ordinal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_numbers_per_level() {
        assert_eq!(list_number_format(1.0), ListNumberFormat::Decimal);
        assert_eq!(list_number_format(2.0), ListNumberFormat::LowerAlpha);
        assert_eq!(list_number_format(6.0), ListNumberFormat::LowerRoman);
        assert_eq!(list_number_format(2.5), ListNumberFormat::Decimal);
        assert_eq!(format_list_number(28.0, ListNumberFormat::LowerAlpha), "ab");
        assert_eq!(
            format_list_number(1994.0, ListNumberFormat::LowerRoman),
            "mcmxciv"
        );
        assert_eq!(format_list_number(0.5, ListNumberFormat::LowerAlpha), "`");
        assert_eq!(format_list_number(1.5, ListNumberFormat::Decimal), "1.5");
    }
}
