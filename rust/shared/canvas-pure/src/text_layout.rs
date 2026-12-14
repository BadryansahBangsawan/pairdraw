//! Port of `packages/core/src/canvas/text/layout/lines.ts` (`allSame`).

const LINE_EPSILON: f64 = 0.01;

/// `allSame` (`text/layout/lines.ts:122`).
pub fn all_same(values: &[f64]) -> bool {
    let Some(&first) = values.first() else {
        return true;
    };
    values.iter().all(|&v| (v - first).abs() < LINE_EPSILON)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_all_same() {
        assert!(all_same(&[]));
        assert!(all_same(&[10.0, 10.005, 9.995]));
        assert!(!all_same(&[10.0, 10.02]));
    }
}
