//! The Rust port of `packages/scene-graph/src/order-keys.ts`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

/// Port of `compareOrderKeys` (`packages/scene-graph/src/order-keys.ts:13`).
pub fn compare_order_keys(a: String, b: String) -> Result<f64, String> {
    let _ = (&a, &b);
    unimplemented!("port `compareOrderKeys` from packages/scene-graph/src/order-keys.ts")
}

/// Port of `fractionalPosition` (`packages/scene-graph/src/order-keys.ts:19`).
pub fn fractional_position(index: f64) -> Result<String, String> {
    let _ = &index;
    unimplemented!("port `fractionalPosition` from packages/scene-graph/src/order-keys.ts")
}

/// Port of `orderKeyBetween` (`packages/scene-graph/src/order-keys.ts:71`).
pub fn order_key_between(
    lo: Option<String>,
    hi: Option<String>,
    suffix: Option<String>,
) -> Result<String, String> {
    let _ = (&lo, &hi, &suffix);
    unimplemented!("port `orderKeyBetween` from packages/scene-graph/src/order-keys.ts")
}

/// Port of `hasOrderKeyBetween` (`packages/scene-graph/src/order-keys.ts:80`).
pub fn has_order_key_between(lo: Option<String>, hi: Option<String>) -> Result<bool, String> {
    let _ = (&lo, &hi);
    unimplemented!("port `hasOrderKeyBetween` from packages/scene-graph/src/order-keys.ts")
}
