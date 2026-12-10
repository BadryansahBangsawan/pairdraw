//! The Rust port of `packages/drawio/src/read.ts`, delegating to `shared/drawio-read`.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `parseDrawIOFile` (`packages/drawio/src/read.ts:163`). The caller's budget is
/// charged in place; `undefined` gets a fresh default one.
pub fn parse_draw_io_file(source: String, budget: &mut Value) -> Result<Value, String> {
    drawio_read::parse_draw_io_file(source, budget)
}

#[cfg(test)]
mod tests {
    use drawio_read::{is_valid_base64, parse_float, parse_style, percent_decoded, to_uint8_array};
    use serde_json::json;

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn parses_floats_as_javascript_does() {
        for (text, n) in [
            (" 12px", 12.0),
            ("1e3", 1e3),
            (".5", 0.5),
            ("+.5e-2", 0.005),
            ("0x10", 0.0),
            ("1e", 1.0),
        ] {
            assert_eq!(parse_float(&units(text)), n, "{text}");
        }
        assert!(parse_float(&units("abc")).is_nan());
        assert_eq!(parse_float(&units("-Infinity")), f64::NEG_INFINITY);
    }

    #[test]
    fn decodes_base64_loosely() {
        assert!(is_valid_base64(" QUJD== "));
        assert!(!is_valid_base64("QUJD==="));
        assert_eq!(to_uint8_array("QUI"), Some(b"AB".to_vec()));
        assert_eq!(to_uint8_array("QUJDR"), None);
    }

    #[test]
    fn keeps_stray_percents() {
        assert_eq!(percent_decoded("50% done%20%E2%82%AC"), "50% done €");
        assert_eq!(percent_decoded("%41 %FF"), "A %FF");
    }

    #[test]
    fn orders_style_keys_as_an_object() {
        let style = parse_style(&units(" b=1 ;; name;1=x;0=y;__proto__=z;b=2"));
        assert_eq!(
            style,
            json!({ "names": ["name"], "values": { "0": "y", "1": "x", "b": "2" } })
        );
    }
}
