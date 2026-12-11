//! A JSON value tree as a TS result holds it, written either as the parity drivers' codec
//! (`rust/parity/scene-graph/core/codec.ts`) or as `JSON.stringify` writes it. Shared by the
//! Rust ports whose results are plain data (`core-overlaps-graph`, `core-font-readiness`).

#![forbid(unsafe_code)]

/// A JSON value as the TS result holds it: numbers keep NaN, the infinities and `-0`.
#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<V>),
    Obj(Vec<(&'static str, V)>),
}

fn json_string(units: &[u16], out: &mut String) {
    out.push('"');
    let mut i = 0;
    while i < units.len() {
        let u = units[i];
        match u {
            0x22 => out.push_str("\\\""),
            0x5c => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x0c => out.push_str("\\f"),
            0x0a => out.push_str("\\n"),
            0x0d => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0..=0x1f => out.push_str(&format!("\\u{u:04x}")),
            0xd800..=0xdbff
                if units
                    .get(i + 1)
                    .is_some_and(|n| (0xdc00..=0xdfff).contains(n)) =>
            {
                out.push_str(&String::from_utf16_lossy(&units[i..i + 2]));
                i += 1;
            }
            0xd800..=0xdfff => out.push_str(&format!("\\u{u:04x}")),
            _ => out.push_str(&String::from_utf16_lossy(&[u])),
        }
        i += 1;
    }
    out.push('"');
}

impl V {
    fn write(&self, out: &mut String, codec: bool) {
        match self {
            V::Null => out.push_str("null"),
            V::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            V::Num(n) if codec => out.push_str(&sg_script::encode::enc_num(*n)),
            V::Num(n) if n.is_finite() => out.push_str(&js_json::number_to_string(*n)),
            V::Num(_) => out.push_str("null"),
            V::Str(units) if codec => out.push_str(&sg_script::encode::enc_units(units)),
            V::Str(units) => json_string(units, out),
            V::Arr(items) => {
                out.push('[');
                for (at, item) in items.iter().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    item.write(out, codec);
                }
                out.push(']');
            }
            V::Obj(members) => {
                out.push('{');
                for (at, (key, value)) in members.iter().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    json_string(&key.encode_utf16().collect::<Vec<u16>>(), out);
                    out.push(':');
                    value.write(out, codec);
                }
                out.push('}');
            }
        }
    }

    /// The parity drivers' `encode(value)` (`codec.ts`).
    pub fn codec(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, true);
        out
    }

    /// `JSON.stringify(value)`.
    pub fn json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, false);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_both_forms() {
        let v = V::Obj(vec![
            ("a", V::Num(-0.0)),
            ("b", V::Num(f64::NAN)),
            ("c", V::Str(vec![0xd800])),
        ]);
        assert_eq!(v.json(), r#"{"a":0,"b":null,"c":"\ud800"}"#);
        assert_eq!(
            v.codec(),
            r#"{"a":{"$num":"-0"},"b":{"$num":"NaN"},"c":"\ud800"}"#
        );
    }
}
