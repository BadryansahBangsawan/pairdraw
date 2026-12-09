//! `Math.sin`, `Math.cos`, `Math.tan` and `Math.acos` as V8 computes them: fdlibm 5.3
//! (`src/base/ieee754.cc`) built by clang, which fuses each `a * b + c` inside one expression
//! into a fused multiply-add (`-ffp-contract=on`). `ma` marks each place it does.

fn ma(a: f64, b: f64, c: f64) -> f64 {
    a.mul_add(b, c)
}

fn high(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32
}

fn low(x: f64) -> u32 {
    x.to_bits() as u32
}

fn with_low_zero(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xffff_ffff_0000_0000)
}

const S: [f64; 6] = [
    f64::from_bits(0xBFC5555555555549),
    f64::from_bits(0x3F8111111110F8A6),
    f64::from_bits(0xBF2A01A019C161D5),
    f64::from_bits(0x3EC71DE357B1FE7D),
    f64::from_bits(0xBE5AE5E68A2B9CEB),
    f64::from_bits(0x3DE5D93A5ACFD57C),
];

fn k_sin(x: f64, y: f64, iy: i32) -> f64 {
    if high(x) & 0x7fff_ffff < 0x3e40_0000 && x as i32 == 0 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = ma(z, ma(z, ma(z, ma(z, S[5], S[4]), S[3]), S[2]), S[1]);
    if iy == 0 {
        ma(v, ma(z, r, S[0]), x)
    } else {
        x - ma(-v, S[0], ma(z, ma(0.5, y, -(v * r)), -y))
    }
}

const C: [f64; 6] = [
    f64::from_bits(0x3FA555555555554C),
    f64::from_bits(0xBF56C16C16C15177),
    f64::from_bits(0x3EFA01A019CB1590),
    f64::from_bits(0xBE927E4F809C52AD),
    f64::from_bits(0x3E21EE9EBDB4B1C4),
    f64::from_bits(0xBDA8FAE9BE8838D4),
];

fn k_cos(x: f64, y: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix < 0x3e40_0000 && x as i32 == 0 {
        return 1.0;
    }
    let z = x * x;
    let r = z * ma(
        z,
        ma(z, ma(z, ma(z, ma(z, C[5], C[4]), C[3]), C[2]), C[1]),
        C[0],
    );
    if ix < 0x3fd3_3333 {
        return 1.0 - ma(0.5, z, -ma(z, r, -(x * y)));
    }
    let qx = if ix > 0x3fe9_0000 {
        0.28125
    } else {
        f64::from_bits(u64::from(ix - 0x0020_0000) << 32)
    };
    let hz = ma(0.5, z, -qx);
    let a = 1.0 - qx;
    a - (hz - ma(z, r, -(x * y)))
}

const T: [f64; 13] = [
    f64::from_bits(0x3FD5555555555563),
    f64::from_bits(0x3FC111111110FE7A),
    f64::from_bits(0x3FABA1BA1BB341FE),
    f64::from_bits(0x3F9664F48406D637),
    f64::from_bits(0x3F8226E3E96E8493),
    f64::from_bits(0x3F6D6D22C9560328),
    f64::from_bits(0x3F57DBC8FEE08315),
    f64::from_bits(0x3F4344D8F2F26501),
    f64::from_bits(0x3F3026F71A8D1068),
    f64::from_bits(0x3F147E88A03792A6),
    f64::from_bits(0x3F12B80F32F0A7E9),
    f64::from_bits(0xBEF375CBDB605373),
    f64::from_bits(0x3EFB2A7074BF7AD4),
];
const PIO4: f64 = f64::from_bits(0x3FE921FB54442D18);
const PIO4LO: f64 = f64::from_bits(0x3C81A62633145C07);

/// `-1 / (x + r)` computed carefully, where `w` is `x + r`.
fn minus_reciprocal(w: f64, x: f64, r: f64) -> f64 {
    let z = with_low_zero(w);
    let v = r - (z - x);
    let a = -1.0 / w;
    let t = with_low_zero(a);
    let s = ma(t, z, 1.0);
    ma(a, ma(t, v, s), t)
}

fn k_tan(mut x: f64, mut y: f64, iy: i32) -> f64 {
    let hx = high(x) as i32;
    let ix = hx & 0x7fff_ffff;
    if ix < 0x3e30_0000 && x as i32 == 0 {
        if ((ix as u32 | low(x)) | (iy + 1) as u32) == 0 {
            return 1.0 / x.abs();
        }
        if iy == 1 {
            return x;
        }
        return minus_reciprocal(x + y, x, y);
    }
    let big = ix >= 0x3fe5_9428;
    if big {
        if hx < 0 {
            x = -x;
            y = -y;
        }
        let z = PIO4 - x;
        let w = PIO4LO - y;
        x = z + w;
        y = 0.0;
    }
    let z = x * x;
    let w = z * z;
    let r = ma(
        w,
        ma(w, ma(w, ma(w, ma(w, T[11], T[9]), T[7]), T[5]), T[3]),
        T[1],
    );
    let v = z * ma(
        w,
        ma(w, ma(w, ma(w, ma(w, T[12], T[10]), T[8]), T[6]), T[4]),
        T[2],
    );
    let s = z * x;
    let r = ma(z, ma(s, r + v, y), y);
    let r = ma(T[0], s, r);
    let w = x + r;
    if big {
        let v = f64::from(iy);
        return f64::from(1 - ((hx >> 30) & 2)) * ma(-2.0, x - (w * w / (w + v) - r), v);
    }
    if iy == 1 {
        w
    } else {
        minus_reciprocal(w, x, r)
    }
}

const NPIO2_HW: [u32; 32] = [
    0x3FF921FB, 0x400921FB, 0x4012D97C, 0x401921FB, 0x401F6A7A, 0x4022D97C, 0x4025FDBB, 0x402921FB,
    0x402C463A, 0x402F6A7A, 0x4031475C, 0x4032D97C, 0x40346B9C, 0x4035FDBB, 0x40378FDB, 0x403921FB,
    0x403AB41B, 0x403C463A, 0x403DD85A, 0x403F6A7A, 0x40407E4C, 0x4041475C, 0x4042106C, 0x4042D97C,
    0x4043A28C, 0x40446B9C, 0x404534AC, 0x4045FDBB, 0x4046C6CB, 0x40478FDB, 0x404858EB, 0x404921FB,
];
const INVPIO2: f64 = f64::from_bits(0x3FE45F306DC9C883);
const PIO2_1: f64 = f64::from_bits(0x3FF921FB54400000);
const PIO2_1T: f64 = f64::from_bits(0x3DD0B4611A626331);
const PIO2_2: f64 = f64::from_bits(0x3DD0B4611A600000);
const PIO2_2T: f64 = f64::from_bits(0x3BA3198A2E037073);
const PIO2_3: f64 = f64::from_bits(0x3BA3198A2E000000);
const PIO2_3T: f64 = f64::from_bits(0x397B839A252049C1);

/// `__ieee754_rem_pio2` for |x| up to 2^19·π/2: `x` minus `n·π/2` as `y0 + y1`, and `n`.
/// `None` beyond that, where fdlibm switches to its multi-precision reduction.
fn rem_pio2(x: f64) -> Option<(i32, f64, f64)> {
    let hx = high(x) as i32;
    let ix = (hx & 0x7fff_ffff) as u32;
    if ix < 0x4002_d97c {
        let (sign, n) = if hx > 0 { (1.0, 1) } else { (-1.0, -1) };
        let mut z = x - sign * PIO2_1;
        let (t, tt) = if ix != 0x3ff9_21fb {
            (PIO2_1T, PIO2_1T)
        } else {
            z -= sign * PIO2_2;
            (PIO2_2T, PIO2_2T)
        };
        let y0 = z - sign * t;
        return Some((n, y0, (z - y0) - sign * tt));
    }
    if ix > 0x4139_21fb {
        return None;
    }
    let t = x.abs();
    let n = ma(t, INVPIO2, 0.5) as i32;
    let f = f64::from(n);
    let mut r = ma(-f, PIO2_1, t);
    let mut w = f * PIO2_1T;
    let mut y0 = r - w;
    if !(n < 32 && ix != NPIO2_HW[(n - 1) as usize]) {
        let j = (ix >> 20) as i32;
        let gap = |y: f64| j - ((high(y) >> 20) & 0x7ff) as i32;
        if gap(y0) > 16 {
            let t = r;
            w = f * PIO2_2;
            r = t - w;
            w = ma(f, PIO2_2T, -((t - r) - w));
            y0 = r - w;
            if gap(y0) > 49 {
                let t = r;
                w = f * PIO2_3;
                r = t - w;
                w = ma(f, PIO2_3T, -((t - r) - w));
                y0 = r - w;
            }
        }
    }
    let y1 = (r - y0) - w;
    Some(if hx < 0 { (-n, -y0, -y1) } else { (n, y0, y1) })
}

/// `Math.sin`.
pub fn sin(x: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return k_sin(x, 0.0, 0);
    }
    if ix >= 0x7ff0_0000 {
        // Infinity or NaN: fdlibm returns `x - x`.
        return f64::NAN;
    }
    let Some((n, y0, y1)) = rem_pio2(x) else {
        return libm::sin(x);
    };
    match n & 3 {
        0 => k_sin(y0, y1, 1),
        1 => k_cos(y0, y1),
        2 => -k_sin(y0, y1, 1),
        _ => -k_cos(y0, y1),
    }
}

/// `Math.cos`.
pub fn cos(x: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return k_cos(x, 0.0);
    }
    if ix >= 0x7ff0_0000 {
        // Infinity or NaN: fdlibm returns `x - x`.
        return f64::NAN;
    }
    let Some((n, y0, y1)) = rem_pio2(x) else {
        return libm::cos(x);
    };
    match n & 3 {
        0 => k_cos(y0, y1),
        1 => -k_sin(y0, y1, 1),
        2 => -k_cos(y0, y1),
        _ => k_sin(y0, y1, 1),
    }
}

/// `Math.tan`.
pub fn tan(x: f64) -> f64 {
    let ix = high(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return k_tan(x, 0.0, 1);
    }
    if ix >= 0x7ff0_0000 {
        // Infinity or NaN: fdlibm returns `x - x`.
        return f64::NAN;
    }
    let Some((n, y0, y1)) = rem_pio2(x) else {
        return libm::tan(x);
    };
    k_tan(y0, y1, 1 - ((n & 1) << 1))
}

const PI: f64 = f64::from_bits(0x400921FB54442D18);
const PIO2_HI: f64 = f64::from_bits(0x3FF921FB54442D18);
const PIO2_LO: f64 = f64::from_bits(0x3C91A62633145C07);
const PS: [f64; 6] = [
    f64::from_bits(0x3FC5555555555555),
    f64::from_bits(0xBFD4D61203EB6F7D),
    f64::from_bits(0x3FC9C1550E884455),
    f64::from_bits(0xBFA48228B5688F3B),
    f64::from_bits(0x3F49EFE07501B288),
    f64::from_bits(0x3F023DE10DFDF709),
];
const QS: [f64; 4] = [
    f64::from_bits(0xC0033A271C8A2D4B),
    f64::from_bits(0x40002AE59C598AC8),
    f64::from_bits(0xBFE6066C1B8D0159),
    f64::from_bits(0x3FB3B8C5B12E9282),
];

/// `p / q`, fdlibm's rational approximation of `(acos(x) - π/2 + x) / x³` in `z`.
fn acos_ratio(z: f64) -> f64 {
    let p = z * ma(
        z,
        ma(z, ma(z, ma(z, ma(z, PS[5], PS[4]), PS[3]), PS[2]), PS[1]),
        PS[0],
    );
    let q = ma(z, ma(z, ma(z, ma(z, QS[3], QS[2]), QS[1]), QS[0]), 1.0);
    p / q
}

/// `Math.acos`.
pub fn acos(x: f64) -> f64 {
    let hx = high(x) as i32;
    let ix = (hx & 0x7fff_ffff) as u32;
    if ix >= 0x3ff0_0000 {
        if (ix - 0x3ff0_0000) | low(x) == 0 {
            return if hx > 0 { 0.0 } else { ma(2.0, PIO2_LO, PI) };
        }
        return f64::NAN;
    }
    if ix < 0x3fe0_0000 {
        if ix <= 0x3c60_0000 {
            return PIO2_HI + PIO2_LO;
        }
        let r = acos_ratio(x * x);
        return PIO2_HI - (x - ma(-x, r, PIO2_LO));
    }
    if hx < 0 {
        let z = (1.0 + x) * 0.5;
        let s = z.sqrt();
        let w = ma(acos_ratio(z), s, -PIO2_LO);
        return ma(-2.0, s + w, PI);
    }
    let z = (1.0 - x) * 0.5;
    let s = z.sqrt();
    let df = with_low_zero(s);
    let c = ma(-df, df, z) / (s + df);
    let w = ma(acos_ratio(z), s, c);
    2.0 * (df + w)
}
