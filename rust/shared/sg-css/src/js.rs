//! JavaScript numbers as the generated bindings' marker JSON carries them.

/// A number as marker JSON: `NaN`, the infinities and `-0` as `{"$num": ...}`, safe integers
/// without a fraction, every other value as itself.
pub fn number(n: f64) -> serde_json::Value {
    if n.is_nan() {
        serde_json::json!({ "$num": "NaN" })
    } else if n.is_infinite() {
        serde_json::json!({ "$num": if n > 0.0 { "Infinity" } else { "-Infinity" } })
    } else if n == 0.0 && n.is_sign_negative() {
        serde_json::json!({ "$num": "-0" })
    } else if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        serde_json::Value::from(n as i64)
    } else {
        serde_json::Value::from(n)
    }
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn markers() {
        assert_eq!(number(-0.0), serde_json::json!({ "$num": "-0" }));
        assert_eq!(number(3.0), serde_json::json!(3));
        assert_eq!(number(0.5), serde_json::json!(0.5));
    }
}
