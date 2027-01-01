//! Turns the rate of a file into the rate of the output, on the thread that reads the files. There is
//! time enough there to do it properly.

/// Samples on either side that count for one between them.
const SIDE: usize = 16;
/// Places between two samples that the curve is known for; between those it is straight.
const PLACES: usize = 256;

pub(super) struct Resampler {
    /// How far it goes in the file with each sample that comes out.
    step: f64,
    /// For each place its weights, with one place more at the end.
    curve: Vec<[f32; 2 * SIDE]>,
    /// What came in and still counts, and how far in it we are.
    past: Vec<[f32; 2]>,
    at: f64,
}

/// A window that leaves little of what does not belong there: Kaiser's.
fn window(x: f64) -> f64 {
    let bessel = |x: f64| {
        let (mut sum, mut part) = (1.0, 1.0);
        for k in 1..24 {
            part *= (x / 2.0 / f64::from(k)).powi(2);
            sum += part;
        }
        sum
    };
    if x.abs() >= 1.0 { 0.0 } else { bessel(9.0 * (1.0 - x * x).sqrt()) / bessel(9.0) }
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Resampler {
        let step = f64::from(from) / f64::from(to.max(1));
        // What the output cannot hold has to go before it folds back.
        let edge = if step > 1.0 { 0.94 / step } else { 0.97 };
        let curve = (0..=PLACES)
            .map(|place| {
                let t = place as f64 / PLACES as f64;
                let weights: [f64; 2 * SIDE] = std::array::from_fn(|i| {
                    let x = i as f64 - (SIDE as f64 - 1.0) - t;
                    let turn = std::f64::consts::PI * x * edge;
                    window(x / SIDE as f64) * if x == 0.0 { 1.0 } else { turn.sin() / turn }
                });
                let sum: f64 = weights.iter().sum();
                weights.map(|w| (w / sum) as f32)
            })
            .collect();
        // Silence before the beginning, so that the first sample is heard where it is.
        Resampler { step, curve, past: vec![[0.0; 2]; SIDE - 1], at: 0.0 }
    }

    /// Takes what comes next in the file, and appends what comes of it.
    pub fn take(&mut self, next: &[[f32; 2]], out: &mut Vec<[f32; 2]>) {
        self.past.extend_from_slice(next);
        loop {
            let first = self.at as usize;
            let Some(near) = self.past.get(first..first + 2 * SIDE) else { break };
            let place = (self.at - first as f64) * PLACES as f64;
            let (p, t) = (place as usize, place.fract() as f32);
            let (a, b) = (&self.curve[p], &self.curve[p + 1]);
            let mut sum = [0.0f32; 2];
            for (v, (a, b)) in near.iter().zip(a.iter().zip(b)) {
                let w = a + (b - a) * t;
                sum[0] += v[0] * w;
                sum[1] += v[1] * w;
            }
            out.push(sum);
            self.at += self.step;
        }
        let gone = (self.at as usize).min(self.past.len());
        self.past.drain(..gone);
        self.at -= gone as f64;
    }

    /// The file is over: what still waits for what comes after it.
    pub fn finish(&mut self, out: &mut Vec<[f32; 2]>) {
        self.take(&[[0.0; 2]; SIDE], out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_stays_the_same_tone() {
        for (from, to, hz) in [(44_100, 48_000, 997.0), (44_100, 48_000, 15_000.0), (48_000, 44_100, 9000.0)] {
            let tone = |rate: u32, i: usize| (std::f64::consts::TAU * hz * i as f64 / f64::from(rate)).sin() as f32;
            let all: Vec<[f32; 2]> = (0..from as usize).map(|i| [tone(from, i), -tone(from, i)]).collect();
            let (mut r, mut out) = (Resampler::new(from, to), Vec::new());
            // In parts of any size, as they come out of a file.
            for part in all.chunks(577) {
                r.take(part, &mut out);
            }
            r.finish(&mut out);
            assert!(out.len().abs_diff(to as usize) <= 1, "{}", out.len());
            let wrong = (200..out.len() - 200).map(|i| (out[i][0] - tone(to, i)).abs()).fold(0.0, f32::max);
            assert!(wrong < 2e-3, "{from} to {to}, {hz} Hz: {wrong}");
            assert!(out.iter().all(|v| v[0] == -v[1]));
        }
    }
}
