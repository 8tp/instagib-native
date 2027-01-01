//! `src/game/sim-math.ts`: sine, cosine and their kin made of + - * / and the square root alone, which
//! every machine and language rounds alike. With them a walk here ends on the same last bit as in the
//! browser and on the server.

const HALF_PI: f64 = std::f64::consts::FRAC_PI_2;
// Half of pi in two pieces, the first so short that a multiple of it is exact.
const HALF_PI_A: f64 = 1.570_796_326_734_125_6;
const HALF_PI_B: f64 = 6.077_100_506_506_192e-11;

fn sin_near(r: f64) -> f64 {
    let q = r * r;
    r + r
        * q
        * (-1.0 / 6.0
            + q * (1.0 / 120.0
                + q * (-1.0 / 5040.0
                    + q * (1.0 / 362_880.0
                        + q * (-1.0 / 39_916_800.0 + q * (1.0 / 6_227_020_800.0 + q * (-1.0 / 1_307_674_368_000.0)))))))
}

fn cos_near(r: f64) -> f64 {
    let q = r * r;
    1.0 - (q * 0.5
        - q * q
            * (1.0 / 24.0
                + q * (-1.0 / 720.0
                    + q * (1.0 / 40320.0
                        + q * (-1.0 / 3_628_800.0
                            + q * (1.0 / 479_001_600.0 + q * (-1.0 / 87_178_291_200.0 + q / 20_922_789_888_000.0)))))))
}

fn quarters(x: f64) -> (i64, f64) {
    let k = (x / HALF_PI + 0.5).floor();
    (k as i64 & 3, x - k * HALF_PI_A - k * HALF_PI_B)
}

/// An angle from -π to π: as the web's own, turn by turn, which rounds as that does. For a number so large that a
/// whole turn is nothing to it, that would never end.
pub fn wrap(a: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    let mut a = if a.abs() < 1e4 { a } else { a % TAU };
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

#[cfg(test)]
#[test]
fn every_angle_has_an_end() {
    use std::f64::consts::PI;
    assert_eq!((wrap(PI), wrap(-PI), wrap(0.5)), (PI, -PI, 0.5));
    assert!((wrap(1000.0 * PI + 0.25) - 0.25).abs() < 1e-9);
    for a in [1e5, -1e20, f64::from(f32::MAX), f64::MIN] {
        assert!(wrap(a).abs() <= PI);
    }
    assert!(wrap(f64::NAN).is_nan() && wrap(f64::INFINITY).is_nan());
}

pub fn sin(x: f64) -> f64 {
    let (quarter, r) = quarters(x);
    let v = if quarter & 1 == 1 { cos_near(r) } else { sin_near(r) };
    if quarter & 2 == 2 { -v } else { v }
}

pub fn cos(x: f64) -> f64 {
    let (quarter, r) = quarters(x);
    let v = if quarter & 1 == 1 { sin_near(r) } else { cos_near(r) };
    if quarter == 1 || quarter == 2 { -v } else { v }
}

pub fn tan(x: f64) -> f64 {
    sin(x) / cos(x)
}

/// The angle of 0, 1/8 … 1: from the nearest of them the rest is a short series.
const ATAN: [f64; 9] = [
    0.0,
    0.124_354_994_546_761_44,
    0.244_978_663_126_864_14,
    0.358_770_670_270_572_25,
    0.463_647_609_000_806_1,
    0.558_599_315_343_562_4,
    0.643_501_108_793_284_4,
    0.718_829_999_621_624_5,
    std::f64::consts::FRAC_PI_4,
];

/// `x` from 0 to 1.
fn atan_near(x: f64) -> f64 {
    let k = (x * 8.0 + 0.5).floor();
    let c = k / 8.0;
    let r = (x - c) / (1.0 + x * c);
    let q = r * r;
    ATAN.get(k as usize).copied().unwrap_or(f64::NAN)
        + (r + r
            * q
            * (-1.0 / 3.0 + q * (1.0 / 5.0 + q * (-1.0 / 7.0 + q * (1.0 / 9.0 + q * (-1.0 / 11.0 + q / 13.0))))))
}

pub fn atan2(y: f64, x: f64) -> f64 {
    let (w, h) = (x.abs(), y.abs());
    let mut a = if h <= w { if w == 0.0 { 0.0 } else { atan_near(h / w) } } else { HALF_PI - atan_near(w / h) };
    // A zero has a sign here, as in the web's `1 / x < 0`.
    if x < 0.0 || (x == 0.0 && x.is_sign_negative()) {
        a = std::f64::consts::PI - a;
    }
    if y < 0.0 || (y == 0.0 && y.is_sign_negative()) { -a } else { a }
}

pub fn atan(x: f64) -> f64 {
    atan2(x, 1.0)
}

pub fn asin(x: f64) -> f64 {
    atan2(x, ((1.0 - x) * (1.0 + x)).sqrt())
}

pub fn acos(x: f64) -> f64 {
    atan2(((1.0 - x) * (1.0 + x)).sqrt(), x)
}

const LN2_A: f64 = 0.693_147_180_485_539_1;
const LN2_B: f64 = 7.440_617_110_012_397e-11;

/// For decay over time: beyond e^±44 it stops at 0 and infinity.
pub fn exp(x: f64) -> f64 {
    if x < -44.0 {
        return 0.0;
    }
    if x > 44.0 {
        return f64::INFINITY;
    }
    if x.is_nan() {
        return x;
    }
    let k = (x / std::f64::consts::LN_2 + 0.5).floor();
    let r = x - k * LN2_A - k * LN2_B;
    let mut v = 1.0;
    for n in (1..=13).rev() {
        v = 1.0 + (v * r) / f64::from(n);
    }
    // 2^k, k from -64 to 64.
    v * f64::from_bits(((1023 + k as i64) as u64) << 52)
}

/// Not `f64::hypot`, which rounds in its own way.
pub fn hypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

pub fn hypot3(x: f64, y: f64, z: f64) -> f64 {
    (x * x + y * y + z * z).sqrt()
}

// The next three are JavaScript's. Rust's `max` and `min` pass over a NaN and do not say which zero
// they give back, and its `round` takes a half away from zero.

pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || a > b || (a == b && a.is_sign_positive()) { a } else { b }
}

pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || a < b || (a == b && a.is_sign_negative()) { a } else { b }
}

/// A half goes up.
pub fn round(x: f64) -> f64 {
    let low = x.floor();
    let whole = if x - low >= 0.5 { low + 1.0 } else { low };
    if whole == 0.0 && x.is_sign_negative() { -0.0 } else { whole }
}

/// `x || 1`.
pub fn or_one(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 1.0 } else { x }
}

/// What JavaScript makes of a number before it works on its bits: the whole part, modulo 2^32.
pub fn to_u32(x: f64) -> u32 {
    const ALL: f64 = 4_294_967_296.0;
    if x.is_finite() { x.trunc().rem_euclid(ALL) as u32 } else { 0 }
}
