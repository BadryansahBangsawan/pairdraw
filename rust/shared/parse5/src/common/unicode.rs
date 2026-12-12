//! `dist/common/unicode.js`.

/// `REPLACEMENT_CHARACTER` (`unicode.js:9`).
pub const REPLACEMENT_CHARACTER: char = '\u{FFFD}';

/// `CODE_POINTS.EOF` (`unicode.js:11`).
pub const EOF: i32 = -1;

/// The code points `CODE_POINTS` names, as constants (`unicode.js:11-48`).
pub mod code_points {
    pub const NULL: u16 = 0;
    pub const TABULATION: u16 = 9;
    pub const LINE_FEED: u16 = 10;
    pub const FORM_FEED: u16 = 12;
    pub const CARRIAGE_RETURN: u16 = 13;
    pub const SPACE: u16 = 32;
    pub const EXCLAMATION_MARK: u16 = 33;
    pub const QUOTATION_MARK: u16 = 34;
    pub const AMPERSAND: u16 = 38;
    pub const APOSTROPHE: u16 = 39;
    pub const HYPHEN_MINUS: u16 = 45;
    pub const SOLIDUS: u16 = 47;
    pub const DIGIT_0: u16 = 48;
    pub const DIGIT_9: u16 = 57;
    pub const SEMICOLON: u16 = 59;
    pub const LESS_THAN_SIGN: u16 = 60;
    pub const EQUALS_SIGN: u16 = 61;
    pub const GREATER_THAN_SIGN: u16 = 62;
    pub const QUESTION_MARK: u16 = 63;
    pub const LATIN_CAPITAL_A: u16 = 65;
    pub const LATIN_CAPITAL_Z: u16 = 90;
    pub const RIGHT_SQUARE_BRACKET: u16 = 93;
    pub const GRAVE_ACCENT: u16 = 96;
    pub const LATIN_SMALL_A: u16 = 97;
    pub const LATIN_SMALL_Z: u16 = 122;
}

/// `SEQUENCES` (`unicode.js:49-56`).
pub const DASH_DASH: &str = "--";
pub const CDATA_START: &str = "[CDATA[";
pub const DOCTYPE: &str = "doctype";
pub const SCRIPT: &str = "script";
pub const PUBLIC: &str = "public";
pub const SYSTEM: &str = "system";

/// `isSurrogate` (`unicode.js:58-60`).
pub fn is_surrogate(code: i32) -> bool {
    (55296..=57343).contains(&code)
}

/// `isSurrogatePair` (`unicode.js:61-63`).
pub fn is_surrogate_pair(code: i32) -> bool {
    (56320..=57343).contains(&code)
}

/// `getSurrogatePairCodePoint` (`unicode.js:64-66`).
pub fn get_surrogate_pair_code_point(first: i32, second: i32) -> i32 {
    (first - 55296) * 1024 + 9216 + second
}

/// `isControlCodePoint` (`unicode.js:67-72`).
pub fn is_control_code_point(code: i32) -> bool {
    (code != 0x20
        && code != 0x0a
        && code != 0x0d
        && code != 0x09
        && code != 0x0c
        && (0x01..=0x1f).contains(&code))
        || (0x7f..=0x9f).contains(&code)
}

const UNDEFINED_CODE_POINTS: &[i32] = &[
    65534, 65535, 131070, 131071, 196606, 196607, 262142, 262143, 327678, 327679, 393214, 393215,
    458750, 458751, 524286, 524287, 589822, 589823, 655358, 655359, 720894, 720895, 786430, 786431,
    851966, 851967, 917502, 917503, 983038, 983039, 1048574, 1048575, 1114110, 1114111,
];

/// `isUndefinedCodePoint` (`unicode.js:73-75`).
pub fn is_undefined_code_point(code: i32) -> bool {
    (64976..=65007).contains(&code) || UNDEFINED_CODE_POINTS.contains(&code)
}
