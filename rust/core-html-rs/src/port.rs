//! The Rust port of `packages/core/src/io/formats/html/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use js_value::ops::is_js_space;

/// `CLASS_ATTRIBUTE` from the `class` (or `className`) at `k`: the attribute value and where the
/// match ends, or `None` when the pattern fails there.
fn class_value(chars: &[char], k: usize) -> Option<(String, usize)> {
    let starts = |at: usize, word: &str| {
        word.chars()
            .enumerate()
            .all(|(n, c)| chars.get(at + n) == Some(&c))
    };
    if !starts(k, "class") {
        return None;
    }
    let mut at = k + 5;
    if starts(at, "Name") {
        at += 4;
    }
    let skip_spaces = |mut at: usize| {
        while chars.get(at).is_some_and(|c| is_js_space(*c)) {
            at += 1;
        }
        at
    };
    at = skip_spaces(at);
    if chars.get(at) != Some(&'=') {
        return None;
    }
    at = skip_spaces(at + 1);
    match chars.get(at)? {
        quote @ ('"' | '\'') => {
            let close = chars[at + 1..].iter().position(|c| c == quote)? + at + 1;
            Some((chars[at + 1..close].iter().collect(), close + 1))
        }
        _ => {
            let run = chars[at..]
                .iter()
                .take_while(|c| !is_js_space(**c) && !"\"'=<>`".contains(**c))
                .count();
            (run > 0).then(|| (chars[at..at + run].iter().collect(), at + run))
        }
    }
}

/// Port of `htmlClassNames` (`packages/core/src/io/formats/html/layers.ts:38`).
pub fn html_class_names(html: String) -> Result<Vec<String>, String> {
    let chars: Vec<char> = html.chars().collect();
    let mut names: Vec<String> = Vec::new();
    let mut pos = 0;
    while pos <= chars.len() {
        // `(?:^|\s)`: the start of the input, or one whitespace character.
        let found = if pos == 0 {
            class_value(&chars, 0)
        } else {
            None
        }
        .or_else(|| {
            chars
                .get(pos)
                .filter(|c| is_js_space(**c))
                .and_then(|_| class_value(&chars, pos + 1))
        });
        let Some((value, end)) = found else {
            pos += 1;
            continue;
        };
        for name in value.split(is_js_space).filter(|n| !n.is_empty()) {
            if !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        }
        pos = end;
    }
    Ok(names)
}

/// Port of `htmlElementCount` (`packages/core/src/io/formats/html/layers.ts:51`).
pub fn html_element_count(html: String) -> Result<f64, String> {
    // `/<[A-Za-z][\w.:-]*/g`: the tail never holds `<`, so every `<` before an ASCII letter
    // starts its own match.
    let count = html
        .as_bytes()
        .windows(2)
        .filter(|w| w[0] == b'<' && w[1].is_ascii_alphabetic())
        .count();
    Ok(count as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_class_attributes() {
        assert_eq!(
            html_class_names("<div class=\"a b\"><p className='c a' data-class=\"x\">".into()),
            Ok(vec!["a".into(), "b".into(), "c".into()])
        );
        assert_eq!(
            html_class_names("class=x <i class = y>".into()),
            Ok(vec!["x".into(), "y".into()])
        );
        assert_eq!(html_class_names("<i class=\"open>".into()), Ok(vec![]));
    }

    #[test]
    fn counts_opening_tags() {
        assert_eq!(html_element_count("<a><b-c></b-c><1>".into()), Ok(2.0));
        assert_eq!(html_element_count("".into()), Ok(0.0));
    }
}
