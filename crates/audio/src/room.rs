//! The echo of a map: a few early reflections, then sixteen delays that feed each other. As loud
//! as the web game's, which plays the same rooms through a long recorded echo.

use ig_pack::RoomShape;

const LINES: usize = 16;
/// Prime, so that no two echoes keep falling together. At 48 kHz.
const LONG: [usize; LINES] =
    [1009, 1153, 1301, 1451, 1613, 1777, 1931, 2089, 2243, 2399, 2557, 2713, 2879, 3037, 3191, 3347];
/// When each ear hears a wall first, in milliseconds, and how loud.
const EARLY: [[(f32, f32); 6]; 2] = [
    [(5.1, 0.7), (9.7, -0.62), (15.9, 0.54), (23.3, 0.46), (31.1, -0.38), (41.9, 0.3)],
    [(6.3, -0.7), (11.9, 0.62), (17.3, 0.54), (26.1, -0.46), (34.7, 0.38), (39.1, -0.3)],
];

/// A line of memory that is read a fixed way back.
struct Line {
    kept: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(long: usize) -> Line {
        Line { kept: vec![0.0; long.max(1)], at: 0 }
    }

    /// The oldest, whose place `new` takes.
    #[inline]
    fn turn(&mut self, new: f32) -> f32 {
        let old = std::mem::replace(&mut self.kept[self.at], new);
        self.at = if self.at + 1 == self.kept.len() { 0 } else { self.at + 1 };
        old
    }

    /// What came `back` samples before the newest.
    #[inline]
    fn back(&self, back: usize) -> f32 {
        let n = self.kept.len();
        self.kept[(self.at + n - 1 - back) % n]
    }
}

pub(crate) struct Room {
    pub shape: RoomShape,
    before: Line,
    predelay: usize,
    early: [[(usize, f32); 6]; 2],
    lines: [Line; LINES],
    /// What is left of each line's sound after one turn, and how dull it gets.
    keep: [f32; LINES],
    dull: f32,
    soft: [f32; LINES],
    level: f32,
}

impl Room {
    /// Slow: it listens to itself once to learn how loud it is. Not from the audio callback.
    pub fn new(shape: RoomShape, rate: u32) -> Room {
        let hz = rate as f32;
        let late = |ms: f32| (ms * 0.001 * hz) as usize;
        let predelay = (shape.predelay * hz) as usize;
        let long = LONG.map(|n| (n as f32 * hz / 48_000.0) as usize);
        let mut room = Room {
            shape,
            before: Line::new(predelay + late(45.0) + 1),
            predelay,
            early: EARLY.map(|ear| ear.map(|(ms, gain)| (predelay + late(ms), gain))),
            lines: long.map(Line::new),
            keep: long.map(|n| 10f32.powf(-3.0 * n as f32 / (shape.seconds.max(0.1) * hz))),
            dull: 0.95 - 0.4 * shape.damp,
            soft: [0.0; LINES],
            level: 1.0,
        };
        let mut heard = 0.0f64;
        let whole = ((shape.predelay + shape.seconds) * hz) as usize;
        for i in 0..whole {
            let [l, r] = room.turn(if i == 0 { 1.0 } else { 0.0 });
            heard += f64::from(l * l + r * r) / 2.0;
        }
        // What a browser makes of an echo: 0.00125 over its mean power, at 44.1 kHz.
        let wanted = (0.00125f64 * 44.1 / 48.0).powi(2) * 48_000.0 * f64::from(shape.predelay + shape.seconds);
        room.level = (wanted / heard.max(1e-12)).sqrt() as f32 * shape.wet;
        room.lines.iter_mut().chain([&mut room.before]).for_each(|l| l.kept.fill(0.0));
        room.soft = [0.0; LINES];
        room
    }

    #[inline]
    pub fn turn(&mut self, sound: f32) -> [f32; 2] {
        self.before.turn(sound);
        let mut x = [0.0f32; LINES];
        for (x, line) in x.iter_mut().zip(&self.lines) {
            *x = line.kept[line.at];
        }
        let mut out = [0.0f32; 2];
        for (i, x) in x.iter().enumerate() {
            // Each ear hears every line, but not with the same signs.
            out[0] += if i & 1 == 0 { *x } else { -*x };
            out[1] += if i & 2 == 0 { *x } else { -*x };
        }
        out = out.map(|v| v * 0.5);
        for (out, ear) in out.iter_mut().zip(&self.early) {
            *out += ear.iter().map(|(back, gain)| self.before.back(*back) * gain).sum::<f32>();
        }
        for ((x, soft), keep) in x.iter_mut().zip(&mut self.soft).zip(&self.keep) {
            *soft += (*x - *soft) * self.dull;
            *x = *soft * keep;
        }
        // Hadamard: everything into everything, and nothing gained.
        let mut half = 1;
        while half < LINES {
            for i in 0..LINES {
                if i & half == 0 {
                    let (a, b) = (x[i], x[i | half]);
                    (x[i], x[i | half]) = (a + b, a - b);
                }
            }
            half *= 2;
        }
        let new = self.before.back(self.predelay) * 0.5;
        for (i, (line, x)) in self.lines.iter_mut().zip(x).enumerate() {
            line.turn(x * 0.25 + if i % 3 == 0 { -new } else { new });
        }
        out.map(|v| v * self.level)
    }
}

/// The echo of a map. Where it has two, somewhere between them.
pub(crate) struct Echo {
    near: Room,
    far: Option<Room>,
    /// How much of the second is heard instead of the first.
    share: f32,
}

impl Echo {
    /// As slow as [`Room::new`].
    pub fn new(near: RoomShape, far: Option<RoomShape>, rate: u32) -> Echo {
        Echo { near: Room::new(near, rate), far: far.map(|far| Room::new(far, rate)), share: 0.0 }
    }

    pub fn at(&self, rate: u32) -> Echo {
        Echo { share: self.share, ..Echo::new(self.near.shape, self.far.as_ref().map(|f| f.shape), rate) }
    }

    /// The next sample of it. `share`: where it goes, `quick`: the part of the way with each.
    #[inline]
    pub fn turn(&mut self, sound: f32, share: f32, quick: f32) -> [f32; 2] {
        let near = self.near.turn(sound);
        let Some(far) = &mut self.far else { return near };
        self.share += (share - self.share) * quick;
        let far = far.turn(sound);
        std::array::from_fn(|e| near[e] + (far[e] - near[e]) * self.share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_dies_away_as_fast_as_it_should() {
        let shape = RoomShape { seconds: 1.6, predelay: 0.02, damp: 0.0, wet: 1.0 };
        let mut room = Room::new(shape, 48_000);
        let mut loud = |from: usize, to: usize, first: &mut f32| {
            let mut sum = 0.0;
            for _ in from..to {
                let [l, r] = room.turn(std::mem::take(first));
                assert!(l.is_finite() && r.is_finite());
                sum += l * l + r * r;
            }
            10.0 * (sum / (to - from) as f32).log10()
        };
        let mut first = 1.0;
        assert!(loud(0, 900, &mut first) < -100.0, "nothing before the first wall");
        loud(900, 9600, &mut first);
        let a = loud(9600, 14400, &mut first);
        loud(14400, 48000, &mut first);
        let b = loud(48000, 52800, &mut first);
        // 0.8 s apart, so half of 60 dB. The dulling takes a little more.
        assert!((28.0..42.0).contains(&(a - b)), "{a} to {b}");
    }
}
