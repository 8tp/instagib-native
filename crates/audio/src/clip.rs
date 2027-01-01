//! One recording in memory.

/// What is heard of it between two samples is a cubic through the four around.
pub(crate) struct Clip {
    samples: Box<[i16]>,
    /// How many moments it lasts.
    pub frames: usize,
    pub stereo: bool,
    pub rate: f32,
    /// Full scale stands for this.
    pub gain: f32,
}

/// An MP3 has padding at its ends, so it cannot go round as it is: this much is dropped there, and
/// its end runs into its beginning for so long. `seamless` of `src/game/sfx/samples.ts`.
const CUT: f32 = 0.06;
const BLEND: f32 = 0.35;

impl Clip {
    pub fn silent() -> Clip {
        Clip { samples: Box::default(), frames: 0, stereo: false, rate: 48_000.0, gain: 0.0 }
    }

    /// `samples`: left and right in turn when it is stereo.
    pub fn new(samples: &[i16], stereo: bool, rate: u32, peak: f32) -> Clip {
        let frames = samples.len() / if stereo { 2 } else { 1 };
        Clip { samples: samples.into(), frames, stereo, rate: rate as f32, gain: peak / 32767.0 }
    }

    pub fn from_floats(samples: &[f32], stereo: bool, rate: u32) -> Clip {
        let peak = samples.iter().fold(1e-6f32, |p, v| p.max(v.abs()));
        let small: Vec<i16> = samples.iter().map(|v| (v / peak * 32767.0).round() as i16).collect();
        Clip::new(&small, stereo, rate, peak)
    }

    /// One that can go round without a seam, made of one that cannot.
    pub fn round(samples: &[f32], stereo: bool, rate: u32) -> Clip {
        let each = if stereo { 2 } else { 1 };
        let frames = samples.len() / each;
        let [cut, blend] = [CUT, BLEND].map(|s| (s * rate as f32) as usize);
        let Some(long) = frames.checked_sub(2 * cut + blend).filter(|n| *n >= 2 * blend) else {
            return Clip::from_floats(samples, stereo, rate);
        };
        let mut out = samples[cut * each..(cut + long) * each].to_vec();
        for (i, v) in out[..blend * each].iter_mut().enumerate() {
            let k = (i / each) as f32 / blend as f32;
            *v = *v * k.sqrt() + samples[(cut + long) * each + i] * (1.0 - k).sqrt();
        }
        Clip::from_floats(&out, stereo, rate)
    }

    pub fn seconds(&self) -> f32 {
        self.frames as f32 / self.rate
    }

    /// One ear's sample, 0 before the beginning and after the end.
    #[inline]
    fn sample(&self, i: isize, ear: usize) -> f32 {
        if i < 0 || i as usize >= self.frames {
            return 0.0;
        }
        let i = i as usize;
        f32::from(self.samples[if self.stereo { i * 2 + ear } else { i }])
    }

    #[inline]
    pub fn read_at(&self, at: f64, ear: usize) -> f32 {
        let floor = at.floor();
        let (i, t) = (floor as isize, (at - floor) as f32);
        if t == 0.0 {
            return self.sample(i, ear);
        }
        cubic([-1, 0, 1, 2].map(|k| self.sample(i + k, ear)), t)
    }

    /// The same for one that goes round from `to` back to `from`, both in its own samples.
    #[inline]
    pub fn read_round(&self, at: f64, (from, to): (isize, isize), ear: usize) -> f32 {
        let floor = at.floor();
        let (i, t) = (floor as isize, (at - floor) as f32);
        let long = (to - from).max(1);
        // Before the first time round there is what is before the loop.
        let round = |k: isize| if i + k >= to { from + (i + k - to) % long } else { i + k };
        cubic([-1, 0, 1, 2].map(|k| self.sample(round(k), ear)), t)
    }
}

#[inline]
fn cubic([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let slope = [(c - a) * 0.5, (d - b) * 0.5];
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * b + (t3 - 2.0 * t2 + t) * slope[0] + (3.0 * t2 - 2.0 * t3) * c + (t3 - t2) * slope[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_round_has_no_seam() {
        // A tone that does not fit into the length: cut anywhere it would jump.
        let rate = 44_100;
        let tone: Vec<f32> = (0..rate * 2).map(|i| (i as f32 * 0.031).sin()).collect();
        let clip = Clip::round(&tone, false, rate as u32);
        let (from, to) = (0, clip.frames as isize);
        let mut last = clip.read_round(0.0, (from, to), 0) * clip.gain;
        for i in 1..3 * clip.frames {
            let at = (i % clip.frames) as f64;
            let v = clip.read_round(at, (from, to), 0) * clip.gain;
            assert!((v - last).abs() < 0.06, "a jump of {} at {i}", v - last);
            last = v;
        }
    }
}
