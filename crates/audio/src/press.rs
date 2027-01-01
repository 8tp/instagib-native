//! WebAudio's compressor, as Chrome has it: it holds back what is loud, and makes the whole of it
//! louder for that. The web game's levels were set by ear behind it, so ours need the same one.
//! It looks 6 ms ahead, which for a button is nothing. A match has a [`Limit`] with the same curve and
//! the same way back, but without any delay.

const AHEAD: f32 = 0.006;
/// The gain is thought over anew after so many samples.
const STEP: usize = 32;

fn db(v: f32) -> f32 {
    20.0 * v.max(1e-10).log10()
}

fn linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// What comes out for what goes in: straight up to `from`, bent over the knee, then flat.
#[derive(Clone, Copy)]
struct Curve {
    from: f32,
    /// How quickly it bends.
    k: f32,
    /// The end of the knee, going in and coming out, in decibels.
    knee: [f32; 2],
    slope: f32,
}

impl Curve {
    /// Threshold and knee in decibels.
    pub fn new(threshold: f32, knee: f32, ratio: f32) -> Curve {
        let mut curve = Curve { from: linear(threshold), k: 5.0, knee: [threshold + knee; 2], slope: 1.0 / ratio };
        // The bend that is as steep as the flat part where the two meet.
        let x = linear(threshold + knee);
        let (mut low, mut high) = (0.1f32, 10_000.0f32);
        for _ in 0..15 {
            let steep = (db(curve.bend(x * 1.001)) - db(curve.bend(x))) / (db(x * 1.001) - db(x));
            if steep < curve.slope {
                high = curve.k;
            } else {
                low = curve.k;
            }
            curve.k = (low * high).sqrt();
        }
        curve.knee[1] = db(curve.bend(x));
        curve
    }

    fn bend(&self, x: f32) -> f32 {
        if x < self.from { x } else { self.from + (1.0 - (-self.k * (x - self.from)).exp()) / self.k }
    }

    fn at(&self, x: f32) -> f32 {
        if db(x) < self.knee[0] { self.bend(x) } else { linear(self.knee[1] + self.slope * (db(x) - self.knee[0])) }
    }

    /// The share of it that comes out.
    #[inline]
    pub fn share(&self, x: f32) -> f32 {
        if x <= self.from { 1.0 } else { self.at(x) / x }
    }

    /// How much louder it makes the whole.
    pub fn makeup(&self) -> f32 {
        (1.0 / self.at(1.0)).powf(0.6)
    }
}

/// How loud it is, as the share that the curve lets through of it. That falls at once, and comes back
/// within 2.5 ms for what it is above.
#[derive(Clone, Copy)]
struct Ear {
    curve: Curve,
    rate: f32,
    share: f32,
}

impl Ear {
    fn new(threshold: f32, knee: f32, ratio: f32, rate: f32) -> Ear {
        Ear { curve: Curve::new(threshold, knee, ratio), rate, share: 1.0 }
    }

    #[inline]
    fn hear(&mut self, loud: f32) -> f32 {
        let share = self.curve.share(loud);
        if share > self.share {
            let step = linear((-db(share)).max(2.0) / (0.0025 * self.rate)) - 1.0;
            self.share = (self.share + (share - self.share) * step).min(1.0);
        } else {
            self.share = share;
        }
        self.share
    }
}

/// The gain is not let through as it is, but bent, so that it comes and goes softly.
fn bent(share: f32) -> f32 {
    share.clamp(1e-5, 1.0).asin() / std::f32::consts::FRAC_PI_2
}

fn straight(gain: f32) -> f32 {
    (gain * std::f32::consts::FRAC_PI_2).sin()
}

/// What the gain grows by with each sample on its way back: the further it has to go, the faster,
/// along a curve through four points. `off`: in decibels, below 0; `long`: the release in samples.
fn back(off: f32, long: f32) -> f32 {
    let x = 0.25 * (off.clamp(-12.0, 0.0) + 12.0);
    linear(5.0 / smooth([0.09, 0.16, 0.42, 0.98].map(|part| part * long), x).max(1.0))
}

/// Holds back at once what is too loud: looking ahead instead would delay every sound of a match.
pub(crate) struct Limit {
    ear: Ear,
    makeup: f32,
    long: f32,
    nth: usize,
    gain: f32,
    grows: f32,
}

impl Limit {
    /// Threshold and knee in decibels, release in seconds.
    pub fn new(threshold: f32, knee: f32, ratio: f32, release: f32, rate: u32) -> Limit {
        let ear = Ear::new(threshold, knee, ratio, rate as f32);
        Limit { ear, makeup: ear.curve.makeup(), long: release * rate as f32, nth: 0, gain: 1.0, grows: 1.0 }
    }

    /// What to take a sample by that is so loud.
    #[inline]
    pub fn gain(&mut self, loud: f32) -> f32 {
        let share = self.ear.hear(loud);
        if share >= 1.0 && self.gain >= 1.0 {
            return self.makeup;
        }
        let goal = bent(share);
        if self.nth.is_multiple_of(STEP) {
            self.grows = back(db(self.gain / goal), self.long);
        }
        self.nth = (self.nth + 1) % STEP;
        self.gain = (self.gain * self.grows).min(goal);
        self.makeup * straight(self.gain)
    }
}

pub(crate) struct Press {
    ear: Ear,
    makeup: f32,
    attack: f32,
    release: f32,
    /// What it will be told to let out next.
    late: Box<[[f32; 2]]>,
    nth: usize,
    gain: f32,
    /// What the gain does with each sample: below 1 it goes towards `goal`, above it grows.
    change: f32,
    goal: f32,
}

impl Press {
    /// Threshold and knee in decibels, attack and release in seconds.
    pub fn new(threshold: f32, knee: f32, ratio: f32, attack: f32, release: f32, rate: u32) -> Press {
        let rate = rate as f32;
        let ear = Ear::new(threshold, knee, ratio, rate);
        Press {
            ear,
            makeup: ear.curve.makeup(),
            attack: attack * rate,
            release: release * rate,
            late: vec![[0.0; 2]; (AHEAD * rate) as usize].into(),
            nth: 0,
            gain: 1.0,
            change: 1.0,
            goal: 1.0,
        }
    }

    fn think(&mut self) {
        self.goal = bent(self.ear.share);
        let off = db(self.gain / self.goal);
        self.change = if self.goal > self.gain {
            back(off, self.release)
        } else {
            let x = 0.25 / off.max(0.5);
            1.0 - x.powf(1.0 / self.attack.max(1.0))
        };
    }

    #[inline]
    pub fn pass(&mut self, v: [f32; 2]) -> [f32; 2] {
        if self.nth.is_multiple_of(STEP) {
            self.think();
        }
        let n = self.nth % self.late.len();
        self.nth = (self.nth + 1) % (self.late.len() * STEP);
        let out = std::mem::replace(&mut self.late[n], v);
        self.ear.hear(v[0].abs().max(v[1].abs()));
        if self.change < 1.0 {
            self.gain += (self.goal - self.gain) * self.change;
        } else {
            self.gain = (self.gain * self.change).min(1.0);
        }
        let gain = self.makeup * straight(self.gain);
        out.map(|v| v * gain)
    }
}

/// How many samples the way back takes, `x` being 0 to 3: through these four.
fn smooth(y: [f32; 4], x: f32) -> f32 {
    let mut sum = 0.0;
    for (i, yi) in y.iter().enumerate() {
        let others = (0..4).filter(|j| *j != i);
        sum += yi * others.map(|j| (x - j as f32) / (i as f32 - j as f32)).product::<f32>();
    }
    sum
}
