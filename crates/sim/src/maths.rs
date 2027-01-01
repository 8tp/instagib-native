//! `src/game/sim-math.ts`: sine and cosine made of + - * / alone, which every machine and language
//! rounds alike. With them a walk here ends on the same last bit as in the browser and on the server.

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

/// Not `f64::hypot`, which rounds in its own way.
pub fn hypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}
