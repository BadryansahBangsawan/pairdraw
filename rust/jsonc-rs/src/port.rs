//! The Rust port of `packages/pen/src/jsonc.ts`: the scanner lives in `rust/shared/pen`
//! (`pen::strip_json_comments`, on UTF-16 units), which the `.pen` reader shares.

#![forbid(unsafe_code)]

/// Port of `stripJSONComments` (`packages/pen/src/jsonc.ts:7`).
pub fn strip_json_comments(text: String) -> Result<String, String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    // A napi string holds no lone surrogate, and blanking only writes spaces, so this is exact.
    Ok(String::from_utf16_lossy(&pen::strip_json_comments(&units)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(s: &str) -> String {
        strip_json_comments(s.to_owned()).unwrap_or_default()
    }

    #[test]
    fn strips_comments_and_trailing_commas() {
        assert_eq!(strip("{\"a\":1}"), "{\"a\":1}");
        assert_eq!(strip("{\"a\":1, // x\n}"), "{\"a\":1      \n}");
        assert_eq!(strip("[1,/* 😀 */]"), "[1         ]");
        assert_eq!(strip("\"a//b\""), "\"a//b\"");
        assert_eq!(strip("[1,\u{FEFF}]"), "[1 \u{FEFF}]");
        assert_eq!(strip("/* open"), "       ");
    }
}
