//! The Rust port of `packages/scene-graph/src/order-keys.ts`, delegating to `shared/sg-order-keys`.

#![forbid(unsafe_code)]

use serde_json::Value;

/// Port of `compareOrderKeys` (`packages/scene-graph/src/order-keys.ts:13`).
pub fn compare_order_keys(a: String, b: String) -> Result<f64, String> {
    sg_order_keys::compare_order_keys(a, b)
}

/// Port of `fractionalPosition` (`packages/scene-graph/src/order-keys.ts:19`).
pub fn fractional_position(index: f64) -> Result<String, String> {
    sg_order_keys::fractional_position(index)
}

/// Port of `orderKeyBetween` (`packages/scene-graph/src/order-keys.ts:71`).
pub fn order_key_between(lo: Value, hi: Value, suffix: Value) -> Result<Value, String> {
    sg_order_keys::order_key_between(lo, hi, suffix)
}

/// Port of `hasOrderKeyBetween` (`packages/scene-graph/src/order-keys.ts:80`).
pub fn has_order_key_between(lo: Value, hi: Value) -> Result<bool, String> {
    sg_order_keys::has_order_key_between(lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js;

    fn s(text: &str) -> Value {
        Value::String(text.into())
    }

    #[test]
    fn keys_fall_between_their_bounds() {
        assert_eq!(
            order_key_between(s("a"), s("c"), js::undefined()),
            Ok(s("b"))
        );
        assert_eq!(
            order_key_between(Value::Null, Value::Null, s("")),
            Ok(s("O"))
        );
        assert_eq!(has_order_key_between(s("a"), s("a!")), Ok(false));
    }

    #[test]
    fn an_undefined_upper_bound_throws() {
        assert!(has_order_key_between(s("a"), js::undefined()).is_err());
    }

    #[test]
    fn fractional_positions_count_tildes() {
        assert_eq!(fractional_position(0.0), Ok("!".into()));
        assert_eq!(fractional_position(94.0), Ok("~!".into()));
        assert!(fractional_position(-1.0).is_err());
    }
}
