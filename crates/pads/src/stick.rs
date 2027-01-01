//! From how far the right stick is pushed to how fast the view turns: `src/game/stick-look.ts` of the
//! web game, line by line. The server runs the same lines over what we send and compares.

use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stick {
    /// Of the stick's way: nothing inside of it …
    pub dead: f64,
    /// … and from here on it is all the way.
    pub full: f64,
    /// How much of the speed at 30 % and at 70 % of the way between the two.
    pub curve: [f64; 2],
    /// Degrees a second sideways, all the way, and up and down.
    pub turn: f64,
    pub tilt: f64,
    /// Degrees a second sideways on top, held against the edge. Up and down its share, never more.
    pub edge: f64,
    /// Seconds until that begins, and until it is all there.
    pub edge_wait: f64,
    pub edge_rise: f64,
    /// How much of all that is left, zoomed in.
    pub zoom: f64,
    /// Up is down.
    pub invert: bool,
    /// Wants the aim assist, which is not in here.
    pub assist: bool,
}

impl Stick {
    pub const DEFAULT: Stick = Stick {
        dead: 0.1,
        full: 0.92,
        curve: [0.11, 0.53],
        turn: 260.0,
        tilt: 170.0,
        edge: 160.0,
        edge_wait: 0.0,
        edge_rise: 0.25,
        zoom: 0.6,
        invert: false,
        assist: true,
    };
}

impl Default for Stick {
    fn default() -> Stick {
        Stick::DEFAULT
    }
}

/// Least, most and step of a setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub least: f64,
    pub most: f64,
    pub step: f64,
}

const fn limit(least: f64, most: f64, step: f64) -> Limit {
    Limit { least, most, step }
}

pub const DEAD: Limit = limit(0.0, 0.4, 0.01);
pub const FULL: Limit = limit(0.6, 1.0, 0.01);
pub const TURN: Limit = limit(60.0, 600.0, 10.0);
pub const TILT: Limit = limit(40.0, 480.0, 10.0);
pub const EDGE: Limit = limit(0.0, 300.0, 10.0);
pub const EDGE_WAIT: Limit = limit(0.0, 1.0, 0.05);
pub const EDGE_RISE: Limit = limit(0.0, 1.0, 0.05);
pub const ZOOM: Limit = limit(0.2, 1.0, 0.05);
/// Degrees a second. No setting turns the view faster, in no direction.
pub const MOST: f64 = TURN.most + EDGE.most;

/// The number of that name, inside of its limits. Anything else leaves what is there.
pub(crate) fn number(from: &Map<String, Value>, name: &str, limit: Limit, to: &mut f64) {
    if let Some(v) = from.get(name).and_then(Value::as_f64) {
        *to = v.clamp(limit.least, limit.most);
    }
}

pub(crate) fn switch(from: &Map<String, Value>, name: &str, to: &mut bool) {
    if let Some(v) = from.get(name).and_then(Value::as_bool) {
        *to = v;
    }
}

impl Stick {
    /// Anything at all in (typed in, saved long ago), something that works out.
    pub fn clean(s: &Map<String, Value>) -> Stick {
        let mut out = Stick::DEFAULT;
        for (name, limit, to) in [
            ("dead", DEAD, &mut out.dead),
            ("full", FULL, &mut out.full),
            ("turn", TURN, &mut out.turn),
            ("tilt", TILT, &mut out.tilt),
            ("edge", EDGE, &mut out.edge),
            ("edgeWait", EDGE_WAIT, &mut out.edge_wait),
            ("edgeRise", EDGE_RISE, &mut out.edge_rise),
            ("zoom", ZOOM, &mut out.zoom),
        ] {
            number(s, name, limit, to);
        }
        let point = |i: usize| s.get("curve")?.get(i)?.as_f64();
        if let (Some(a), Some(b)) = (point(0), point(1)) {
            let a = a.clamp(0.0, 1.0);
            out.curve = [a, b.clamp(a, 1.0)];
        }
        switch(s, "invert", &mut out.invert);
        switch(s, "assist", &mut out.assist);
        out
    }

    /// As the web game writes it, and as the server wants to hear it (`{"type":"stick"}`).
    pub fn said(&self) -> Map<String, Value> {
        let mut all = Map::new();
        for (name, v) in [
            ("dead", self.dead),
            ("full", self.full),
            ("turn", self.turn),
            ("tilt", self.tilt),
            ("edge", self.edge),
            ("edgeWait", self.edge_wait),
            ("edgeRise", self.edge_rise),
            ("zoom", self.zoom),
        ] {
            all.insert(name.into(), plain(v));
        }
        all.insert("curve".into(), Value::Array(self.curve.map(plain).to_vec()));
        all.insert("invert".into(), self.invert.into());
        all.insert("assist".into(), self.assist.into());
        all
    }
}

/// A number as JavaScript writes it: 2 and not 2.0.
pub fn plain(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 { Value::from(v as i64) } else { Value::from(v) }
}

// --- the curve

/// Where the two points of a curve are, of the way.
pub const CURVE_AT: [f64; 2] = [0.3, 0.7];

/// Through nothing, the two points and everything, without a kink and never downwards: Fritsch and
/// Carlson's monotone cubic.
pub fn curve_at([a, b]: [f64; 2], r: f64) -> f64 {
    if r <= 0.0 {
        return 0.0;
    }
    if r >= 1.0 {
        return 1.0;
    }
    let [p, q] = CURVE_AT;
    let (h0, h1, h2) = (p, q - p, 1.0 - q);
    let (d0, d1, d2) = (a / h0, (b - a) / h1, (1.0 - b) / h2);
    if r < p {
        piece(r / h0, h0, [0.0, a], [end(h0, h1, d0, d1), mid(h0, h1, d0, d1)])
    } else if r < q {
        piece((r - p) / h1, h1, [a, b], [mid(h0, h1, d0, d1), mid(h1, h2, d1, d2)])
    } else {
        piece((r - q) / h2, h2, [b, 1.0], [mid(h1, h2, d1, d2), end(h2, h1, d2, d1)])
    }
}

/// How steep it is at a point between two pieces …
fn mid(h0: f64, h1: f64, d0: f64, d1: f64) -> f64 {
    if d0 * d1 <= 0.0 { 0.0 } else { (3.0 * (h0 + h1)) / ((2.0 * h1 + h0) / d0 + (h1 + 2.0 * h0) / d1) }
}

/// … and at an end.
fn end(h0: f64, h1: f64, d0: f64, d1: f64) -> f64 {
    (((2.0 * h0 + h1) * d0 - h0 * d1) / (h0 + h1)).min(3.0 * d0).max(0.0)
}

fn piece(t: f64, h: f64, [y0, y1]: [f64; 2], [m0, m1]: [f64; 2]) -> f64 {
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * h * m0 + (3.0 * t2 - 2.0 * t3) * y1 + (t3 - t2) * h * m1
}

// --- a moment

/// 0 inside of `dead`, 1 from `full` on, the same in every direction.
pub fn push(x: f64, y: f64, dead: f64, full: f64) -> f64 {
    ((x.hypot(y) - dead) / (full - dead)).clamp(0.0, 1.0)
}

/// How long the extra speed was there after `t` seconds at the edge: its integral, so that two looks of
/// 7 ms turn exactly as far as one of 14.
fn extra(t: f64, wait: f64, rise: f64) -> f64 {
    let on = t - wait;
    if on <= 0.0 {
        0.0
    } else if on < rise {
        on * on / (2.0 * rise)
    } else {
        on - rise / 2.0
    }
}

/// How long the stick is held against the edge by now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StickLook {
    held: f64,
}

impl StickLook {
    /// How far the view turns in `dt` seconds, in radians to the right and down. `x` to the right and `y`
    /// down, -1 to 1, where the stick rests already taken off. `zoomed`: 0 not, 1 all the way in.
    pub fn step(&mut self, x: f64, y: f64, s: &Stick, zoomed: f64, dt: f64) -> [f64; 2] {
        let r = push(x, y, s.dead, s.full);
        if r == 0.0 {
            self.held = 0.0;
            return [0.0; 2];
        }
        let mut edge = 0.0;
        if r == 1.0 {
            let until = |t: f64| extra(t, s.edge_wait, s.edge_rise);
            edge = until(self.held + dt) - until(self.held);
            self.held += dt;
        } else {
            self.held = 0.0;
        }
        let far = x.hypot(y);
        let much = curve_at(s.curve, r) * dt;
        let all = (1.0 + (s.zoom - 1.0) * zoomed).to_radians();
        let up = if s.invert { -1.0 } else { 1.0 };
        [
            (x / far) * (much * s.turn + edge * s.edge) * all,
            (y / far) * (much * s.tilt + edge * s.edge * (s.tilt / s.turn).min(1.0)) * all * up,
        ]
    }
}

/// The curves that are ready to take. Any other pair of points is one of your own.
pub const CURVES: [(&str, [f64; 2]); 4] =
    [("Straight", [0.3, 0.7]), ("Smooth", [0.11, 0.53]), ("Fine", [0.03, 0.34]), ("Quick", [0.17, 0.83])];
