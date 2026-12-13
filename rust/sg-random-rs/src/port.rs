//! The Rust port of the `random.ts` driver: the three helpers on `shared/scene-graph`'s
//! `random` module, with the same seeded byte stream the driver's `crypto` stub fills.

#![forbid(unsafe_code)]

use js_value::{JsValue, ops};
use scene_graph::random;

/// The driver's LCG: 1664525, 1013904223, the top byte of each state.
fn stream(seed: f64) -> impl FnMut(&mut [u8]) {
    let mut state = ops::to_uint32(seed);
    move |bytes: &mut [u8]| {
        for byte in bytes {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            *byte = (state >> 24) as u8;
        }
    }
}

/// `randomHex(Number(bytesText))`.
pub fn random_hex_with(bytes_text: &JsValue, seed: f64) -> Result<JsValue, String> {
    let JsValue::String(text) = bytes_text else {
        return Err("TypeError: bytesText is not a string".to_owned());
    };
    let bytes = ops::string_to_number(text);
    random::random_hex(bytes, &mut stream(seed)).map(JsValue::String)
}

/// `randomInt()`.
pub fn random_int_with(seed: f64) -> JsValue {
    JsValue::Number(random::random_int(&mut stream(seed)))
}

/// `randomIndex(Number(lengthText))`.
pub fn random_index_with(length_text: &JsValue, seed: f64) -> Result<JsValue, String> {
    let JsValue::String(text) = length_text else {
        return Err("TypeError: lengthText is not a string".to_owned());
    };
    let length = ops::string_to_number(text);
    random::random_index(length, &mut stream(seed)).map(JsValue::Number)
}
