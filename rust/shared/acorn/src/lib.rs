//! acorn 8.18.0's character and token layer, ported from `acorn/dist/acorn.mjs`: the identifier
//! classification its tokenizer uses (`isIdentifierStart`, `isIdentifierChar`, `isInAstralSet`).
//! The tokenizer and parser build on these; see `rust/target/lanes/lane-M1-D.md` for the plan.

#![forbid(unsafe_code)]

pub mod lexer;
pub mod parser;
pub mod regexp;
mod regexp_tables;
pub mod token;
pub mod typescript;
pub mod unicode_tables;

use unicode_tables::{
    ASTRAL_IDENTIFIER_CODES, ASTRAL_IDENTIFIER_START_CODES, NON_ASCII_IDENTIFIER_CHAR,
    NON_ASCII_IDENTIFIER_START,
};

/// `isInAstralSet(code, set)`: the run-length, offset-encoded ranges above `0xffff`.
fn in_astral_set(code: u32, set: &[u32]) -> bool {
    let mut position = 0x10000u32;
    let mut index = 0;
    while index + 1 < set.len() {
        position += set[index];
        if position > code {
            return false;
        }
        position += set[index + 1];
        if position >= code {
            return true;
        }
        index += 2;
    }
    false
}

fn in_ranges(code: u32, ranges: &[(u32, u32)]) -> bool {
    ranges
        .binary_search_by(|(start, end)| {
            if code < *start {
                std::cmp::Ordering::Greater
            } else if code > *end {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// `isIdentifierStart(code, astral)`.
pub fn is_identifier_start(code: u32, astral: bool) -> bool {
    if code < 65 {
        return code == 36;
    }
    if code < 91 {
        return true;
    }
    if code < 97 {
        return code == 95;
    }
    if code < 123 {
        return true;
    }
    if code <= 0xffff {
        return code >= 0xaa && in_ranges(code, NON_ASCII_IDENTIFIER_START);
    }
    if !astral {
        return false;
    }
    in_astral_set(code, ASTRAL_IDENTIFIER_START_CODES)
}

/// `isIdentifierChar(code, astral)`.
pub fn is_identifier_char(code: u32, astral: bool) -> bool {
    if code < 48 {
        return code == 36;
    }
    if code < 58 {
        return true;
    }
    if code < 65 {
        return false;
    }
    if code < 91 {
        return true;
    }
    if code < 97 {
        return code == 95;
    }
    if code < 123 {
        return true;
    }
    if code <= 0xffff {
        return code >= 0xaa && in_ranges(code, NON_ASCII_IDENTIFIER_CHAR);
    }
    if !astral {
        return false;
    }
    in_astral_set(code, ASTRAL_IDENTIFIER_START_CODES)
        || in_astral_set(code, ASTRAL_IDENTIFIER_CODES)
}
