//! `js-base64`'s `isValid`, `toUint8Array` and `decode`, for the Base64 data URLs HTML carries
//! (`import/scene-graph.ts`, `import/background-pictures.ts`).

use js_value::ops::is_js_space;

/// `isValid(text)`: the alphabet is standard or URL-safe, whitespace ignored, up to two trailing
/// `=` allowed.
pub fn valid(text: &str) -> bool {
    let mut kept: Vec<char> = text.chars().filter(|c| !is_js_space(*c)).collect();
    for _ in 0..2 {
        if kept.last() == Some(&'=') {
            kept.pop();
        }
    }
    let standard = |c: &char| c.is_ascii_alphanumeric() || *c == '+' || *c == '/';
    let url_safe = |c: &char| c.is_ascii_alphanumeric() || *c == '-' || *c == '_';
    kept.iter().all(standard) || kept.iter().all(url_safe)
}

/// `toUint8Array(text)`; a single trailing sextet is a `SyntaxError`.
pub fn to_bytes(text: &str) -> Result<Vec<u8>, String> {
    let mut sextets = Vec::new();
    for character in text.chars() {
        let mapped = match character {
            '-' => '+',
            '_' => '/',
            other => other,
        };
        let value = match mapped {
            'A'..='Z' => mapped as u8 - b'A',
            'a'..='z' => mapped as u8 - b'a' + 26,
            '0'..='9' => mapped as u8 - b'0' + 52,
            '+' => 62,
            '/' => 63,
            _ => continue,
        };
        sextets.push(value);
    }
    if sextets.len() % 4 == 1 {
        return Err(
            "SyntaxError: The base64 input terminates with a single character, excluding padding (=)."
                .to_owned(),
        );
    }
    let mut out = Vec::with_capacity(sextets.len() / 4 * 3);
    for chunk in sextets.chunks(4) {
        let mut bits = 0_u32;
        for (index, value) in chunk.iter().enumerate() {
            bits |= u32::from(*value) << (18 - 6 * index);
        }
        let bytes = [(bits >> 16) as u8, (bits >> 8) as u8, bits as u8];
        out.extend_from_slice(&bytes[..chunk.len() - 1]);
    }
    Ok(out)
}

/// `decode(text)`: UTF-8 bytes of a valid Base64 text, replacement characters for bad sequences.
pub fn decode_text(text: &str) -> String {
    match to_bytes(text) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_standard_and_url_safe() {
        assert_eq!(to_bytes("aGVsbG8="), Ok(b"hello".to_vec()));
        assert_eq!(to_bytes("aGVsbG8"), Ok(b"hello".to_vec()));
        assert_eq!(to_bytes("_-8="), Ok(vec![0xff, 0xef]));
        assert!(valid("aGVs bG8="));
        assert!(!valid("aGVsbG8*"));
        assert!(to_bytes("abcde").is_err());
        assert_eq!(decode_text("aGVsbG8="), "hello");
    }
}
