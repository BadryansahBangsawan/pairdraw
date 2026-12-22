//! Values written by the TypeScript functions (`stepNumberValue`, `clampNumberValue`,
//! `normalizeNumberValue`, `evaluateNumberExpression`), and the same drafts and drags here.

use super::*;

type StepCase = (f64, f64, f64, bool, bool, f64, f64, f64);

/// value, direction, step, shift, alt, min, max, result
const STEPS: &[StepCase] = &[
    (
        10.0,
        1.0,
        1.0,
        false,
        false,
        f64::NEG_INFINITY,
        f64::INFINITY,
        11.0,
    ),
    (
        10.0,
        1.0,
        1.0,
        true,
        false,
        f64::NEG_INFINITY,
        f64::INFINITY,
        20.0,
    ),
    (
        10.0,
        1.0,
        1.0,
        false,
        true,
        f64::NEG_INFINITY,
        f64::INFINITY,
        10.1,
    ),
    (
        10.0,
        1.0,
        1.0,
        true,
        true,
        f64::NEG_INFINITY,
        f64::INFINITY,
        11.0,
    ),
    (
        10.0,
        -1.0,
        1.0,
        false,
        false,
        f64::NEG_INFINITY,
        f64::INFINITY,
        9.0,
    ),
    (
        10.0,
        -1.0,
        1.0,
        true,
        false,
        f64::NEG_INFINITY,
        f64::INFINITY,
        0.0,
    ),
    (
        10.0,
        -1.0,
        1.0,
        false,
        true,
        f64::NEG_INFINITY,
        f64::INFINITY,
        9.9,
    ),
    (
        10.0,
        -1.0,
        1.0,
        true,
        true,
        f64::NEG_INFINITY,
        f64::INFINITY,
        9.0,
    ),
    (0.3, 1.0, 0.1, false, false, 0.0, 100.0, 0.4),
    (0.3, 1.0, 0.1, true, false, 0.0, 100.0, 1.3),
    (0.3, 1.0, 0.1, false, true, 0.0, 100.0, 0.31),
    (0.3, 1.0, 0.1, true, true, 0.0, 100.0, 0.4),
    (0.3, -1.0, 0.1, false, false, 0.0, 100.0, 0.2),
    (0.3, -1.0, 0.1, true, false, 0.0, 100.0, 0.0),
    (0.3, -1.0, 0.1, false, true, 0.0, 100.0, 0.29),
    (0.3, -1.0, 0.1, true, true, 0.0, 100.0, 0.2),
    (1.1, 1.0, 0.1, false, false, 0.01, f64::INFINITY, 1.2),
    (1.1, 1.0, 0.1, true, false, 0.01, f64::INFINITY, 2.1),
    (1.1, 1.0, 0.1, false, true, 0.01, f64::INFINITY, 1.11),
    (1.1, 1.0, 0.1, true, true, 0.01, f64::INFINITY, 1.2),
    (1.1, -1.0, 0.1, false, false, 0.01, f64::INFINITY, 1.0),
    (1.1, -1.0, 0.1, true, false, 0.01, f64::INFINITY, 0.1),
    (1.1, -1.0, 0.1, false, true, 0.01, f64::INFINITY, 1.09),
    (1.1, -1.0, 0.1, true, true, 0.01, f64::INFINITY, 1.0),
    (99.95, 1.0, 0.1, false, false, 0.0, 100.0, 100.0),
    (99.95, 1.0, 0.1, true, false, 0.0, 100.0, 100.0),
    (99.95, 1.0, 0.1, false, true, 0.0, 100.0, 99.96),
    (99.95, 1.0, 0.1, true, true, 0.0, 100.0, 100.0),
    (99.95, -1.0, 0.1, false, false, 0.0, 100.0, 99.85),
    (99.95, -1.0, 0.1, true, false, 0.0, 100.0, 98.95),
    (99.95, -1.0, 0.1, false, true, 0.0, 100.0, 99.94),
    (99.95, -1.0, 0.1, true, true, 0.0, 100.0, 99.85),
    (359.0, 1.0, 1.0, false, false, -360.0, 360.0, 360.0),
    (359.0, 1.0, 1.0, true, false, -360.0, 360.0, 360.0),
    (359.0, 1.0, 1.0, false, true, -360.0, 360.0, 359.1),
    (359.0, 1.0, 1.0, true, true, -360.0, 360.0, 360.0),
    (359.0, -1.0, 1.0, false, false, -360.0, 360.0, 358.0),
    (359.0, -1.0, 1.0, true, false, -360.0, 360.0, 349.0),
    (359.0, -1.0, 1.0, false, true, -360.0, 360.0, 358.9),
    (359.0, -1.0, 1.0, true, true, -360.0, 360.0, 358.0),
    (-360.0, 1.0, 1.0, false, false, -360.0, 360.0, -359.0),
    (-360.0, 1.0, 1.0, true, false, -360.0, 360.0, -350.0),
    (-360.0, 1.0, 1.0, false, true, -360.0, 360.0, -359.9),
    (-360.0, 1.0, 1.0, true, true, -360.0, 360.0, -359.0),
    (-360.0, -1.0, 1.0, false, false, -360.0, 360.0, -360.0),
    (-360.0, -1.0, 1.0, true, false, -360.0, 360.0, -360.0),
    (-360.0, -1.0, 1.0, false, true, -360.0, 360.0, -360.0),
    (-360.0, -1.0, 1.0, true, true, -360.0, 360.0, -360.0),
    (0.0, 1.0, 1.0, false, false, 0.0, f64::INFINITY, 1.0),
    (0.0, 1.0, 1.0, true, false, 0.0, f64::INFINITY, 10.0),
    (0.0, 1.0, 1.0, false, true, 0.0, f64::INFINITY, 0.1),
    (0.0, 1.0, 1.0, true, true, 0.0, f64::INFINITY, 1.0),
    (0.0, -1.0, 1.0, false, false, 0.0, f64::INFINITY, 0.0),
    (0.0, -1.0, 1.0, true, false, 0.0, f64::INFINITY, 0.0),
    (0.0, -1.0, 1.0, false, true, 0.0, f64::INFINITY, 0.0),
    (0.0, -1.0, 1.0, true, true, 0.0, f64::INFINITY, 0.0),
    (
        2.345678,
        1.0,
        1.0,
        false,
        false,
        0.0,
        f64::INFINITY,
        3.345678,
    ),
    (
        2.345678,
        1.0,
        1.0,
        true,
        false,
        0.0,
        f64::INFINITY,
        12.345678,
    ),
    (
        2.345678,
        1.0,
        1.0,
        false,
        true,
        0.0,
        f64::INFINITY,
        2.445678,
    ),
    (2.345678, 1.0, 1.0, true, true, 0.0, f64::INFINITY, 3.345678),
    (
        2.345678,
        -1.0,
        1.0,
        false,
        false,
        0.0,
        f64::INFINITY,
        1.345678,
    ),
    (2.345678, -1.0, 1.0, true, false, 0.0, f64::INFINITY, 0.0),
    (
        2.345678,
        -1.0,
        1.0,
        false,
        true,
        0.0,
        f64::INFINITY,
        2.245678,
    ),
    (
        2.345678,
        -1.0,
        1.0,
        true,
        true,
        0.0,
        f64::INFINITY,
        1.345678,
    ),
    (300.0, 1.0, 100.0, false, false, 0.0, f64::INFINITY, 400.0),
    (300.0, 1.0, 100.0, true, false, 0.0, f64::INFINITY, 1300.0),
    (300.0, 1.0, 100.0, false, true, 0.0, f64::INFINITY, 310.0),
    (300.0, 1.0, 100.0, true, true, 0.0, f64::INFINITY, 400.0),
    (300.0, -1.0, 100.0, false, false, 0.0, f64::INFINITY, 200.0),
    (300.0, -1.0, 100.0, true, false, 0.0, f64::INFINITY, 0.0),
    (300.0, -1.0, 100.0, false, true, 0.0, f64::INFINITY, 290.0),
    (300.0, -1.0, 100.0, true, true, 0.0, f64::INFINITY, 200.0),
    (
        1000000000000000.0,
        1.0,
        1.0,
        false,
        false,
        f64::NEG_INFINITY,
        f64::INFINITY,
        1000000000000000.0,
    ),
    (
        1000000000000000.0,
        1.0,
        1.0,
        true,
        false,
        f64::NEG_INFINITY,
        f64::INFINITY,
        1000000000000000.0,
    ),
    (
        1000000000000000.0,
        1.0,
        1.0,
        false,
        true,
        f64::NEG_INFINITY,
        f64::INFINITY,
        1000000000000000.0,
    ),
    (
        1000000000000000.0,
        1.0,
        1.0,
        true,
        true,
        f64::NEG_INFINITY,
        f64::INFINITY,
        1000000000000000.0,
    ),
    (
        1000000000000000.0,
        -1.0,
        1.0,
        false,
        false,
        f64::NEG_INFINITY,
        f64::INFINITY,
        1000000000000000.0,
    ),
    (
        1000000000000000.0,
        -1.0,
        1.0,
        true,
        false,
        f64::NEG_INFINITY,
        f64::INFINITY,
        999999999999990.0,
    ),
    (
        1000000000000000.0,
        -1.0,
        1.0,
        false,
        true,
        f64::NEG_INFINITY,
        f64::INFINITY,
        1000000000000000.0,
    ),
    (
        1000000000000000.0,
        -1.0,
        1.0,
        true,
        true,
        f64::NEG_INFINITY,
        f64::INFINITY,
        1000000000000000.0,
    ),
    (0.7, 1.0, 0.1, false, false, -100.0, 100.0, 0.8),
    (0.7, 1.0, 0.1, true, false, -100.0, 100.0, 1.7),
    (0.7, 1.0, 0.1, false, true, -100.0, 100.0, 0.71),
    (0.7, 1.0, 0.1, true, true, -100.0, 100.0, 0.8),
    (0.7, -1.0, 0.1, false, false, -100.0, 100.0, 0.6),
    (0.7, -1.0, 0.1, true, false, -100.0, 100.0, -0.3),
    (0.7, -1.0, 0.1, false, true, -100.0, 100.0, 0.69),
    (0.7, -1.0, 0.1, true, true, -100.0, 100.0, 0.6),
];

type ScrubCase = (f64, f64, f64, f64, f64, &'static [f64], &'static [f64]);

/// start, step, sensitivity, min, max, pointer moves, value after each
const SCRUBS: &[ScrubCase] = &[
    (
        160.0,
        1.0,
        1.0,
        0.0,
        f64::INFINITY,
        &[4.0, 4.0, 4.0, 4.0, 4.0],
        &[164.0, 168.0, 172.0, 176.0, 180.0],
    ),
    (
        10.0,
        1.0,
        1.0,
        0.0,
        f64::INFINITY,
        &[-4.0, -4.0, -4.0],
        &[6.0, 2.0, 0.0],
    ),
    (
        1.0,
        0.1,
        0.01,
        0.01,
        f64::INFINITY,
        &[3.0, 40.0, 57.0, 100.0],
        &[1.0, 1.0, 1.1, 1.2],
    ),
    (
        50.0,
        0.1,
        1.0,
        0.0,
        100.0,
        &[3.0, 3.0, 0.5, 0.25],
        &[50.3, 50.6, 50.6, 50.7],
    ),
    (
        0.25,
        1.0,
        1.0,
        f64::NEG_INFINITY,
        f64::INFINITY,
        &[3.3, 3.3, -9.0],
        &[3.25, 7.25, -1.75],
    ),
    (
        98.0,
        1.0,
        1.0,
        0.0,
        100.0,
        &[3.0, 3.0, -3.0],
        &[100.0, 100.0, 100.0],
    ),
    (
        -350.0,
        1.0,
        1.0,
        -360.0,
        360.0,
        &[-8.0, -8.0, 4.0],
        &[-358.0, -360.0, -360.0],
    ),
    (
        300.0,
        100.0,
        1.0,
        0.0,
        f64::INFINITY,
        &[3.0, -5.0, -3.0],
        &[600.0, 100.0, 0.0],
    ),
];

/// start, max, draft, committed value
const COMMITS: &[(f64, f64, &str, Option<f64>)] = &[
    (10.0, f64::INFINITY, "+5", Some(15.0)),
    (10.0, f64::INFINITY, "-5", Some(5.0)),
    (10.0, f64::INFINITY, "*2", Some(20.0)),
    (10.0, f64::INFINITY, "/4", Some(2.5)),
    (10.0, 100.0, "50%", Some(50.0)),
    (10.0, f64::INFINITY, "50%", None),
    (10.0, f64::INFINITY, "(-5)", Some(-5.0)),
    (10.0, f64::INFINITY, "1/3", Some(0.33333333333333)),
    (10.0, f64::INFINITY, "abc", None),
    (10.0, f64::INFINITY, "", None),
];

#[test]
fn keyboard_steps_match_typescript() {
    for &(value, direction, step, shift, alt, min, max, expected) in STEPS {
        assert_eq!(
            step_number_value(value, direction, step, shift, alt, min, max),
            expected,
            "{value} {direction} step {step} shift {shift} alt {alt}"
        );
    }
}

#[test]
fn scrubbing_matches_typescript() {
    for &(start, step, sensitivity, min, max, moves, expected) in SCRUBS {
        let limits = Limits {
            min,
            max,
            step,
            sensitivity,
            units: &[],
        };
        let mut field = Interaction::begin(Some(start), limits);
        let shown: Vec<f64> = moves.iter().map(|dx| field.scrub(*dx)).collect();
        assert_eq!(shown, expected, "from {start} step {step}");
    }
}

#[test]
fn typed_drafts_commit_as_typescript_does() {
    for &(start, max, draft, expected) in COMMITS {
        let mut field = Interaction::begin(Some(start), Limits { max, ..FREE });
        field.edit();
        let _ = field.typed(draft);
        let expected = expected.map_or(Outcome::Restore, |value| {
            Outcome::Commit(Change { value, unit: None })
        });
        assert_eq!(field.commit(draft), expected, "{start} {draft:?}");
    }
}

#[test]
fn an_unchanged_negative_value_is_not_an_expression() {
    let mut field = Interaction::begin(Some(-5.0), FREE);
    let draft = field.edit();
    assert_eq!(draft, "-5");
    assert_eq!(field.commit(&draft), Outcome::Restore);
    let mut field = Interaction::begin(Some(-5.0), FREE);
    let draft = field.edit();
    let (draft, change) = field.step(&draft, false, false, false);
    assert_eq!((draft.as_str(), change.value), ("-6", -6.0));
    assert_eq!(
        field.commit(&draft),
        Outcome::Commit(Change {
            value: -6.0,
            unit: None
        })
    );
}

#[test]
fn a_mixed_field_opens_empty_and_takes_only_absolute_values() {
    let mut field = Interaction::begin(None, FREE);
    assert_eq!(field.edit(), "");
    assert_eq!(field.commit(""), Outcome::Restore);
    let mut field = Interaction::begin(None, FREE);
    field.edit();
    assert_eq!(field.commit("+5"), Outcome::Restore);
    assert_eq!(field.typed("12"), Some(12.0));
    assert_eq!(
        field.commit("12"),
        Outcome::Commit(Change {
            value: 12.0,
            unit: None
        })
    );
}

#[test]
fn a_typed_unit_stays_on_the_value() {
    let mut field = Interaction::begin(Some(24.0), limits("line-height", false));
    field.edit();
    let (draft, change) = field.step("150%", true, false, false);
    assert_eq!(draft, "151%");
    assert_eq!(change.unit, Some("%"));
    assert_eq!(
        field.commit(&draft),
        Outcome::Commit(Change {
            value: 151.0,
            unit: Some("%")
        })
    );
}
