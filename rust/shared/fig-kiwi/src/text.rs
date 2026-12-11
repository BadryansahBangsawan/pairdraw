//! JavaScript text conversions the readers use.

/// `new TextDecoder().decode(bytes)`: UTF-8 with U+FFFD for invalid sequences, and one leading
/// byte order mark dropped.
pub fn decode_utf8(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}

/// `value.toFixed(1)` for a finite non-negative number, rounding ties up as JavaScript does (Rust's
/// formatter rounds them to even). A tie is an exact `x.25` or `x.75`.
pub fn to_fixed_one(value: f64) -> String {
    let scaled = value * 10.0;
    if scaled.fract() == 0.5 && scaled < 9.0e15 {
        let n = scaled.floor() as u64 + 1;
        return format!("{}.{}", n / 10, n % 10);
    }
    format!("{value:.1}")
}

/// `${(bytes / (1024 * 1024)).toFixed(1)} MiB`.
pub fn megabytes(bytes: f64) -> String {
    let value = bytes / (1024.0 * 1024.0);
    if value.is_finite() && value >= 0.0 {
        format!("{} MiB", to_fixed_one(value))
    } else if value.is_finite() {
        format!("{value:.1} MiB")
    } else {
        format!("{} MiB", js_json::number_to_string(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_ties_up_like_to_fixed() {
        assert_eq!(to_fixed_one(0.25), "0.3");
        assert_eq!(to_fixed_one(1.25), "1.3");
        assert_eq!(to_fixed_one(2.75), "2.8");
        assert_eq!(to_fixed_one(0.0), "0.0");
        assert_eq!(to_fixed_one(1023.95), "1024.0");
        assert_eq!(megabytes(262_144.0), "0.3 MiB");
    }

    #[test]
    fn drops_one_byte_order_mark() {
        assert_eq!(decode_utf8(&[0xef, 0xbb, 0xbf, 0x61]), "a");
        assert_eq!(
            decode_utf8(&[0xef, 0xbb, 0xbf, 0xef, 0xbb, 0xbf]),
            "\u{feff}"
        );
        assert_eq!(decode_utf8(&[0x61, 0xff]), "a\u{fffd}");
    }
}
