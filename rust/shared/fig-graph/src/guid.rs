//! Figma GUID parsing and formatting matching `packages/kiwi/src/fig/guid.ts`.

use js_value::{JsObject, JsValue};

/// A Kiwi GUID (`{ sessionID, localID }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guid {
    pub session_id: f64,
    pub local_id: f64,
}

impl Guid {
    pub fn to_js_object(self) -> JsObject {
        let mut obj = JsObject::new();
        obj.insert("sessionID", JsValue::Number(self.session_id));
        obj.insert("localID", JsValue::Number(self.local_id));
        obj
    }

    pub fn from_js_object(obj: &JsObject) -> Option<Self> {
        let session_id = match obj.get("sessionID")? {
            JsValue::Number(n) => *n,
            _ => return None,
        };
        let local_id = match obj.get("localID")? {
            JsValue::Number(n) => *n,
            _ => return None,
        };
        Some(Self {
            session_id,
            local_id,
        })
    }
}

/// `guidToString(guid)` (`packages/kiwi/src/fig/guid.ts:13`).
pub fn guid_to_string(guid: &Guid) -> String {
    format!(
        "{}:{}",
        js_json::number_to_string(guid.session_id),
        js_json::number_to_string(guid.local_id)
    )
}

fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\x0B'
            | '\x0C'
            | '\r'
            | ' '
            | '\u{00A0}'
            | '\u{FEFF}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

/// JavaScript `Number.parseInt(s, 10)`.
pub fn js_parse_int_10(input: Option<&str>) -> f64 {
    let Some(raw) = input else {
        return f64::NAN;
    };
    let s = raw.trim_start_matches(is_js_whitespace);
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        (-1.0, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (1.0, r)
    } else {
        (1.0, s)
    };
    let digits_len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits_len == 0 {
        return f64::NAN;
    }
    let digits = &rest[..digits_len];
    let value: f64 = digits.parse().unwrap_or(f64::INFINITY);
    if value == 0.0 && sign < 0.0 {
        -0.0
    } else {
        sign * value
    }
}

/// `stringToGuid(str)` (`packages/kiwi/src/fig/guid.ts:17`).
pub fn string_to_guid(s: &str) -> Guid {
    let stripped = s
        .strip_prefix("VariableID:")
        .or_else(|| s.strip_prefix("VariableCollectionId:"))
        .unwrap_or(s);
    if let Some((a, b)) = stripped.split_once(':')
        && !a.is_empty()
        && !b.is_empty()
        && a.bytes().all(|c| c.is_ascii_digit())
        && b.bytes().all(|c| c.is_ascii_digit())
    {
        return Guid {
            session_id: js_parse_int_10(Some(a)),
            local_id: js_parse_int_10(Some(b)),
        };
    }
    let mut parts = s.split(':');
    let session = parts.next();
    let local = parts.next();
    Guid {
        session_id: js_parse_int_10(session),
        local_id: js_parse_int_10(local),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_prefixed_guids() {
        assert_eq!(
            string_to_guid("1:2"),
            Guid {
                session_id: 1.0,
                local_id: 2.0
            }
        );
        assert_eq!(
            string_to_guid("VariableID:10:20"),
            Guid {
                session_id: 10.0,
                local_id: 20.0
            }
        );
        assert_eq!(
            string_to_guid("VariableCollectionId:3:4"),
            Guid {
                session_id: 3.0,
                local_id: 4.0
            }
        );
        let bad = string_to_guid("abc");
        assert!(bad.session_id.is_nan());
        assert!(bad.local_id.is_nan());
    }
}
