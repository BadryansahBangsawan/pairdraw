//! Yoga's numeric helpers, ported from `yoga/numeric/Comparison.h` and
//! `yoga/numeric/FloatOptional.h` of the OpenPencil fork (grid branch `d96884e`).
//!
//! Yoga's "undefined" is a NaN `float`; every comparison here keeps that convention, because the
//! algorithms branch on it.

/// Yoga's undefined value (`YGUndefined`).
pub const UNDEFINED: f32 = f32::NAN;

/// `yoga::isUndefined`: a value is undefined when it is NaN (the C++ compares `value != value`).
#[inline]
pub fn is_undefined(value: f32) -> bool {
    value.is_nan()
}

/// `yoga::isDefined`.
#[inline]
pub fn is_defined(value: f32) -> bool {
    !is_undefined(value)
}

/// `yoga::isinf`: exact comparison with positive or negative infinity.
#[inline]
pub fn is_infinity(value: f32) -> bool {
    value.is_infinite()
}

/// `yoga::maxOrDefined`: an undefined operand yields the other one.
#[inline]
pub fn max_or_defined(a: f32, b: f32) -> f32 {
    if is_defined(a) && is_defined(b) {
        // `std::max(a, b)`, whose order matters for equal values and signed zeros.
        if a < b { b } else { a }
    } else if is_undefined(a) {
        b
    } else {
        a
    }
}

/// `yoga::minOrDefined`.
#[inline]
pub fn min_or_defined(a: f32, b: f32) -> f32 {
    if is_defined(a) && is_defined(b) {
        if b < a { b } else { a }
    } else if is_undefined(a) {
        b
    } else {
        a
    }
}

/// `yoga::inexactEquals` for `float`: within 0.0001, and both undefined counts as equal.
#[inline]
pub fn inexact_equals(a: f32, b: f32) -> bool {
    if is_defined(a) && is_defined(b) {
        (a - b).abs() < 0.0001
    } else {
        is_undefined(a) && is_undefined(b)
    }
}

/// `yoga::inexactEquals` for `double`.
#[inline]
pub fn inexact_equals_f64(a: f64, b: f64) -> bool {
    if !a.is_nan() && !b.is_nan() {
        (a - b).abs() < 0.0001
    } else {
        a.is_nan() && b.is_nan()
    }
}

/// `FloatOptional`: a float where NaN means "not set".
#[derive(Clone, Copy, Debug)]
pub struct FloatOptional(f32);

impl FloatOptional {
    /// An undefined float optional (the C++ default constructor).
    #[inline]
    pub fn undefined() -> Self {
        FloatOptional(UNDEFINED)
    }

    /// Wrap a value; NaN stays undefined.
    #[inline]
    pub fn new(value: f32) -> Self {
        FloatOptional(value)
    }

    /// The wrapped value, or NaN when undefined (the C++ `unwrap`).
    #[inline]
    pub fn unwrap(self) -> f32 {
        self.0
    }

    /// The value, or `default` when undefined.
    #[inline]
    pub fn unwrap_or(self, default: f32) -> f32 {
        if self.is_undefined() { default } else { self.0 }
    }

    #[inline]
    pub fn is_undefined(self) -> bool {
        is_undefined(self.0)
    }

    #[inline]
    pub fn is_defined(self) -> bool {
        is_defined(self.0)
    }
}

impl Default for FloatOptional {
    fn default() -> Self {
        FloatOptional::undefined()
    }
}

impl PartialEq for FloatOptional {
    /// The C++ `operator==`: equal values, or both undefined.
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 || (self.is_undefined() && other.is_undefined())
    }
}

impl PartialEq<f32> for FloatOptional {
    fn eq(&self, other: &f32) -> bool {
        *self == FloatOptional::new(*other)
    }
}

impl PartialOrd for FloatOptional {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(&other.0)
    }
}

/// `FloatOptional operator+`: the C++ adds even when one side is undefined (NaN propagates).
#[inline]
pub fn add_optional(lhs: FloatOptional, rhs: FloatOptional) -> FloatOptional {
    FloatOptional::new(lhs.unwrap() + rhs.unwrap())
}

/// `yoga::maxOrDefined` for `FloatOptional`.
#[inline]
pub fn max_or_defined_optional(lhs: FloatOptional, rhs: FloatOptional) -> FloatOptional {
    FloatOptional::new(max_or_defined(lhs.unwrap(), rhs.unwrap()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undefined_is_nan_and_nothing_else() {
        assert!(is_undefined(f32::NAN));
        assert!(!is_undefined(0.0));
        assert!(!is_undefined(f32::INFINITY));
        assert!(is_defined(f32::NEG_INFINITY));
    }

    #[test]
    fn max_and_min_prefer_the_defined_operand() {
        assert_eq!(max_or_defined(UNDEFINED, 4.0), 4.0);
        assert_eq!(max_or_defined(4.0, UNDEFINED), 4.0);
        assert!(max_or_defined(UNDEFINED, UNDEFINED).is_nan());
        assert_eq!(max_or_defined(2.0, 3.0), 3.0);
        assert_eq!(min_or_defined(UNDEFINED, 4.0), 4.0);
        assert_eq!(min_or_defined(4.0, UNDEFINED), 4.0);
        assert_eq!(min_or_defined(2.0, 3.0), 2.0);
    }

    #[test]
    fn inexact_equals_uses_the_hardcoded_epsilon() {
        assert!(inexact_equals(1.0, 1.00005));
        assert!(!inexact_equals(1.0, 1.0002));
        assert!(inexact_equals(f32::NAN, f32::NAN));
        assert!(!inexact_equals(f32::NAN, 1.0));
        assert!(inexact_equals_f64(1.0, 1.00005));
        assert!(!inexact_equals_f64(1.0, 1.0002));
    }

    #[test]
    fn float_optional_keeps_nan_undefined() {
        let value = FloatOptional::new(2.5);
        assert!(value.is_defined());
        assert_eq!(value.unwrap(), 2.5);
        let missing = FloatOptional::undefined();
        assert!(missing.is_undefined());
        assert_eq!(missing.unwrap_or(7.0), 7.0);
        assert!(FloatOptional::default().is_undefined());
        assert_eq!(missing, FloatOptional::new(f32::NAN));
        assert_ne!(missing, FloatOptional::new(0.0));
        assert_eq!(add_optional(value, FloatOptional::new(1.0)).unwrap(), 3.5);
        assert!(add_optional(value, missing).is_undefined());
        assert_eq!(max_or_defined_optional(missing, value).unwrap(), 2.5);
    }
}
