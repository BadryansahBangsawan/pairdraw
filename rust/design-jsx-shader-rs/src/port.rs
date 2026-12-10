//! The Rust port of the parity driver `rust/parity/design-jsx/paints.ts`: design JSX `shader` and
//! `shaderSource` (`packages/design-jsx/src/paints.ts`) with their random source as an argument,
//! fed here from the driver's seeded splitmix64 (ADR-024, update 2026-12-10).
//!
//! splitmix64, as the driver documents it: the state starts at the seed; each step adds
//! `0x9E3779B97F4A7C15`, mixes with the two multiplications below and fills the next 8 bytes,
//! least significant first. Bytes of a step a fill does not use are dropped.

#![forbid(unsafe_code)]

use js_value::{JsObject, JsValue as Js};
use serde_json::Value;

use crate::js;

mod paint;

/// The driver's splitmix64 byte source.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// `crypto.getRandomValues` on a byte array, as the driver fills it.
    fn fill(&mut self, bytes: &mut [u8]) {
        for chunk in bytes.chunks_mut(8) {
            let word = self.next().to_le_bytes();
            chunk.copy_from_slice(&word[..chunk.len()]);
        }
    }
}

/// `withSeed`'s check: a non-negative safe integer (`Number.isSafeInteger`, so not a string).
fn seeded(seed: &Value) -> Result<SplitMix64, String> {
    const MAX_SAFE: f64 = 9_007_199_254_740_991.0;
    let seed = match to_js(seed)? {
        Js::Number(n) => n,
        _ => f64::NAN,
    };
    if seed.fract() != 0.0 || !(0.0..=MAX_SAFE).contains(&seed) {
        return Err("RangeError: seed must be a non-negative safe integer".into());
    }
    // A non-negative integer up to 2^53 - 1 converts exactly.
    Ok(SplitMix64(seed as u64))
}

fn to_js(value: &Value) -> Result<Js, String> {
    js_value::from_marker_json(&value.to_string())
}

fn to_value(value: &Js) -> Result<Value, String> {
    js::from_json(&js_value::to_marker_json(value))
}

/// A paint helper's `options = {}`: `undefined` becomes `{}`; `null` stays and throws on read.
fn options_or_empty(options: &Value) -> Result<Js, String> {
    Ok(match to_js(options)? {
        Js::Undefined => Js::Object(JsObject::new()),
        o => o,
    })
}

/// Port of `seededShader` (`paints.ts:66`).
pub fn seeded_shader(
    seed: serde_json::Value,
    preset: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let mut random = seeded(&seed)?;
    let out = paint::shader(to_js(&preset)?, &options_or_empty(&options)?, &mut |b| {
        random.fill(b)
    })?;
    to_value(&out)
}

/// Port of `seededShaderSource` (`paints.ts:71`).
pub fn seeded_shader_source(
    seed: serde_json::Value,
    source: serde_json::Value,
    options: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let mut random = seeded(&seed)?;
    let out = paint::shader_source(to_js(&source)?, &options_or_empty(&options)?, &mut |b| {
        random.fill(b)
    })?;
    to_value(&out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(value: &Js, key: &str) -> Js {
        js_value::ops::get(value, key).unwrap_or(Js::Undefined)
    }

    // Expected values: `rust/parity/design-jsx/paints.ts` run once under Node.
    #[test]
    fn splitmix_matches_the_driver() {
        let out = seeded_shader(json!(1), json!([{ "type": "Aurora" }]), js::undefined()).unwrap();
        assert_eq!(out["imageHash"], "c15c0289ec2d0a9167ec8e65a18debbe5e5532fb");
        let out = seeded_shader_source(
            json!(0),
            json!("  void main(){}  "),
            json!({ "uniforms": { "a": 1 } }),
        )
        .unwrap();
        assert_eq!(
            out["shader"]["image"],
            "afcd1d7b39a820e2f465b9a16a9e786e4f450980"
        );
        assert_eq!(out["shader"]["source"], "void main(){}");
        let shader = to_js(&out["shader"]).unwrap();
        assert_eq!(
            read(&shader, "uniforms"),
            to_js(&json!({ "a": 1 })).unwrap()
        );
        for bad in [json!(-1), json!(0.5), json!("1"), js::undefined()] {
            assert!(seeded(&bad).is_err());
        }
    }
}
