//! `SvgPath.prototype.round` (`lib/svgpath.js:293`) and the `Number.prototype.toFixed` it uses.

use crate::Seg;

/// `Number.prototype.toFixed(digits)` (ECMA-262 21.1.3.3): the exact decimal value of `x`, its
/// magnitude rounded half up to `digits` places (`(2.5).toFixed(0)` is `"3"`, `(0.125).toFixed(2)`
/// is `"0.13"`), with a `-` for every negative `x` (`(-0.001).toFixed(2)` is `"-0.00"`, `(-0)` has
/// none). From `1e21` on it is `String(x)`. `digits` is 0 to 100, as `toFixed` allows.
pub fn to_fixed(x: f64, digits: usize) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.abs() >= 1e21 {
        return js_json::number_to_string(x);
    }
    // 1100 places hold every finite double's decimal expansion exactly.
    let exact = format!("{:.1100}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut kept: Vec<u8> = int.bytes().chain(frac.bytes().take(digits)).collect();
    if frac.as_bytes().get(digits).is_some_and(|d| *d >= b'5') {
        let carry = kept.iter().rposition(|d| *d != b'9');
        let start = carry.map_or(0, |i| i + 1);
        kept[start..].fill(b'0');
        match carry {
            Some(i) => kept[i] += 1,
            None => kept.insert(0, b'1'),
        }
    }
    let text = String::from_utf8_lossy(&kept);
    let (int, frac) = text.split_at(text.len() - digits);
    let sign = if x < 0.0 { "-" } else { "" };
    if digits == 0 {
        format!("{sign}{int}")
    } else {
        format!("{sign}{int}.{frac}")
    }
}

/// `+x.toFixed(digits)`.
fn fixed(x: f64, digits: usize) -> f64 {
    let text: Vec<u16> = to_fixed(x, digits).encode_utf16().collect();
    js_value::ops::string_to_number(&text)
}

/// `s[i]`, NaN where the segment has no such parameter (JS reads `undefined`).
fn at(s: &Seg, i: usize) -> f64 {
    s.params.get(i.wrapping_sub(1)).copied().unwrap_or(f64::NAN)
}

/// `s[i] = value`, for a parameter the segment has.
fn set(s: &mut Seg, i: usize, value: f64) {
    if let Some(p) = s.params.get_mut(i.wrapping_sub(1)) {
        *p = value;
    }
}

/// `round(d)` over segments whose transform stack is already applied: every coordinate to `d`
/// places, the rounding error of each end point carried into the next relative segment.
pub fn round(segments: &mut [Seg], d: usize) {
    let (mut contour_dx, mut contour_dy, mut dx, mut dy) = (0.0, 0.0, 0.0, 0.0);
    for s in segments.iter_mut() {
        let relative = s.cmd.is_ascii_lowercase();
        // `s[i] - s[i].toFixed(d)` and `s[i] = +s[i].toFixed(d)`.
        let delta = |s: &Seg, i: usize| at(s, i) - fixed(at(s, i), d);
        let fix = |s: &mut Seg, i: usize, digits: usize| set(s, i, fixed(at(s, i), digits));
        match s.cmd.to_ascii_lowercase() {
            b'h' => {
                if relative {
                    set(s, 1, at(s, 1) + dx);
                }
                dx = delta(s, 1);
                fix(s, 1, d);
            }
            b'v' => {
                if relative {
                    set(s, 1, at(s, 1) + dy);
                }
                dy = delta(s, 1);
                fix(s, 1, d);
            }
            b'z' => {
                dx = contour_dx;
                dy = contour_dy;
            }
            b'm' => {
                if relative {
                    set(s, 1, at(s, 1) + dx);
                    set(s, 2, at(s, 2) + dy);
                }
                dx = delta(s, 1);
                dy = delta(s, 2);
                contour_dx = dx;
                contour_dy = dy;
                fix(s, 1, d);
                fix(s, 2, d);
            }
            b'a' => {
                if relative {
                    set(s, 6, at(s, 6) + dx);
                    set(s, 7, at(s, 7) + dy);
                }
                dx = delta(s, 6);
                dy = delta(s, 7);
                fix(s, 1, d);
                fix(s, 2, d);
                fix(s, 3, d + 2);
                fix(s, 6, d);
                fix(s, 7, d);
            }
            _ => {
                let l = s.params.len() + 1;
                if relative {
                    set(s, l - 2, at(s, l - 2) + dx);
                    set(s, l - 1, at(s, l - 1) + dy);
                }
                dx = delta(s, l - 2);
                dy = delta(s, l - 1);
                for i in 1..l {
                    fix(s, i, d);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values are what Node 26 prints for the same calls.

    #[test]
    fn to_fixed_rounds_exact_halves_up() {
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(-2.5, 0), "-3");
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(1.45, 1), "1.4");
        assert_eq!(to_fixed(9.995, 2), "9.99");
        assert_eq!(to_fixed(99.996, 2), "100.00");
        assert_eq!(to_fixed(0.5, 0), "1");
        assert_eq!(to_fixed(123.456, 4), "123.4560");
    }

    #[test]
    fn to_fixed_signs_and_limits() {
        assert_eq!(to_fixed(-0.0, 2), "0.00");
        assert_eq!(to_fixed(-0.001, 2), "-0.00");
        assert_eq!(to_fixed(f64::NAN, 2), "NaN");
        assert_eq!(to_fixed(f64::INFINITY, 2), "Infinity");
        assert_eq!(to_fixed(f64::NEG_INFINITY, 2), "-Infinity");
        assert_eq!(to_fixed(1e21, 2), "1e+21");
        assert_eq!(to_fixed(-1e21, 2), "-1e+21");
        assert_eq!(to_fixed(1e20, 2), "100000000000000000000.00");
        assert_eq!(to_fixed(5e-324, 3), "0.000");
    }

    fn seg(cmd: u8, params: &[f64]) -> Seg {
        Seg {
            cmd,
            params: params.to_vec(),
        }
    }

    fn rounded(mut segs: Vec<Seg>, d: usize) -> Vec<(char, Vec<f64>)> {
        round(&mut segs, d);
        segs.into_iter()
            .map(|s| (char::from(s.cmd), s.params))
            .collect()
    }

    #[test]
    fn round_carries_errors_into_relative_segments() {
        // svgpath('m1.004 1.006 l1.004 1.006 h0.004 v0.004 z m0.004 0').round(2).segments
        let segs = vec![
            seg(b'M', &[1.004, 1.006]),
            seg(b'l', &[1.004, 1.006]),
            seg(b'h', &[0.004]),
            seg(b'v', &[0.004]),
            seg(b'z', &[]),
            seg(b'm', &[0.004, 0.0]),
        ];
        assert_eq!(
            rounded(segs, 2),
            vec![
                ('M', vec![1.0, 1.01]),
                ('l', vec![1.01, 1.0]),
                ('h', vec![0.0]),
                ('v', vec![0.01]),
                ('z', vec![]),
                ('m', vec![0.01, 0.0]),
            ]
        );
    }

    #[test]
    fn round_keeps_arc_flags_and_rotation_precision() {
        // svgpath('M0 0A1.23456 2.34567 12.345678 1 0 3.17159 2.75828').round(1).segments
        let segs = vec![
            seg(b'M', &[0.0, 0.0]),
            seg(
                b'A',
                &[1.23456, 2.34567, 12.345678, 1.0, 0.0, 3.17159, 2.75828],
            ),
        ];
        assert_eq!(
            rounded(segs, 1),
            vec![
                ('M', vec![0.0, 0.0]),
                ('A', vec![1.2, 2.3, 12.346, 1.0, 0.0, 3.2, 2.8]),
            ]
        );
    }
}
