//! What somebody aims with, as the server passes it on and a small mark beside the name shows it:
//! `src/game/aim-kind.ts`. And where the stick was since the last upload, which the server compares with
//! how the view turned: `src/pad/trail.ts`.

/// Nothing but the stick for so many seconds: it is a controller.
const SURE: f64 = 3.0;

/// Times are seconds of any clock that goes on.
#[derive(Clone, Copy, Debug)]
pub struct AimWatch {
    by_pad: bool,
    /// The last mouse or key.
    other: f64,
    /// The first turn with a controller after that.
    since: Option<f64>,
}

impl Default for AimWatch {
    fn default() -> AimWatch {
        AimWatch { by_pad: false, other: f64::NEG_INFINITY, since: None }
    }
}

impl AimWatch {
    /// The mouse turned the view.
    pub fn mouse(&mut self, now: f64) {
        self.by_pad = false;
        self.other(now);
    }

    /// A key or a click. Who types a line in the chat still aims with their controller.
    pub fn other(&mut self, now: f64) {
        (self.other, self.since) = (now, None);
    }

    /// The controller turned the view.
    pub fn pad(&mut self, now: f64) {
        if !self.by_pad {
            self.by_pad = now - *self.since.get_or_insert(now) >= SURE;
        }
    }

    pub fn by_pad(&self) -> bool {
        self.by_pad
    }

    pub fn since_other(&self, now: f64) -> f64 {
        now - self.other
    }

    /// For the server: `{"type":"aim","kind":…}`.
    pub fn kind(&self) -> &'static str {
        if self.by_pad { "pad" } else { "keys" }
    }
}

/// Where the stick was, on average, over the frames since the last upload.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// To the right and down, -1 to 1, where it rests taken off.
    pub x: f64,
    pub y: f64,
    /// Seconds.
    pub took: f64,
    /// How far in, 0 to 1.
    pub zoom: f64,
    /// "Center view" was on its way: up and down without the stick.
    pub level: bool,
}

impl Sample {
    /// What stands behind the 26 bytes of an upload: `encodePosTick` in `src/game/netcodec.ts`.
    pub fn bytes(&self) -> [u8; 8] {
        // A half goes up, as JavaScript rounds.
        let round = |v: f64| (v + 0.5).floor();
        let stick = |v: f64| (round(v * 32767.0).clamp(-32768.0, 32767.0) as i16).to_le_bytes();
        let took = (round(self.took * 1e5).clamp(0.0, 65535.0) as u16).to_le_bytes();
        let ([a, b], [c, d]) = (stick(self.x), stick(self.y));
        [a, b, c, d, took[0], took[1], round(self.zoom.clamp(0.0, 1.0) * 255.0) as u8, u8::from(self.level)]
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Trail {
    sum: Sample,
    on: bool,
    /// Something else turned the view since the last upload.
    broken: bool,
}

impl Trail {
    pub fn add(&mut self, [x, y]: [f64; 2], zoom: f64, dt: f64, level: bool) {
        self.on = true;
        let s = &mut self.sum;
        s.x += x * dt;
        s.y += y * dt;
        s.zoom += zoom * dt;
        s.took += dt;
        s.level |= level;
    }

    /// Something else may have turned the view: nothing is said about it.
    pub fn give_up(&mut self) {
        (self.on, self.broken) = (false, true);
    }

    /// For an upload. None: nothing to say. Two uploads in one frame: the second took no time.
    pub fn take(&mut self) -> Option<Sample> {
        let s = std::mem::take(&mut self.sum);
        let by = if s.took > 0.0 { 1.0 / s.took } else { 0.0 };
        let tells = self.on && !std::mem::take(&mut self.broken);
        tells.then_some(Sample { x: s.x * by, y: s.y * by, zoom: s.zoom * by, ..s })
    }
}
