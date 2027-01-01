//! Which moment of the match is on screen at each second, and how long every part takes:
//! `replay-program.ts`. The results come after it, in what is left of the break between two
//! matches, and the server makes that break fit these lengths.

/// The most all of it may take, and how long the results are up at least before the vote closes.
pub const REPLAYS: f64 = 15.0;
pub const RESULTS: f64 = 8.0;
pub const FINAL_RUN_IN: f64 = 1.5;
const FINAL_SLOW: f64 = 1.1;
pub const FINAL_STILL: f64 = 0.2;
/// The winner, full screen.
pub const WINNER: f64 = 2.2;
pub const FINAL: f64 = FINAL_RUN_IN + FINAL_SLOW + FINAL_STILL + WINNER;
pub const INTRO: f64 = 2.6;
pub const PLAY: f64 = 5.8;
pub const ORDINARY_PLAY: f64 = 2.6;
pub const OUTRO: f64 = 0.7;
pub const LEAD: f64 = 1.15;
pub const ORDINARY_LEAD: f64 = 0.95;

/// The instant the rail connects.
const SLOW: f64 = 0.3;
/// Seconds of the match before the shot at which the view leaves the eyes.
const CUT_BEFORE: f64 = 0.07;
/// Around each kill the play runs at real speed; the stretches between can hurry.
const NEAR_BEFORE: f64 = 0.6;
const NEAR_AFTER: f64 = 0.25;
const MOST_HURRY: f64 = 4.0;
/// Of slow motion on the last kill, as we see it.
const PLAY_SLOW: f64 = 0.75;
/// A change of speed glides over this much of the match.
const EASE: f64 = 0.07;
const STEP: f64 = 1.0 / 240.0;
const WALL_STEP: f64 = 1.0 / 120.0;

#[derive(Clone, Copy, Debug)]
struct Span {
    from: f64,
    to: f64,
    rate: f64,
}

#[derive(Clone, Debug)]
pub struct Program {
    /// The time of the match for every step of ours.
    at: Vec<f64>,
    pub total: f64,
    /// Seconds until the picture stands still.
    pub moving: f64,
    pub from: f64,
    pub to: f64,
    /// The moment of the match from which the camera outside has the picture.
    pub cut: Option<f64>,
}

impl Program {
    /// The whole stretch as it was, without a cut: to watch a match once more from end to end.
    pub fn plain(from: f64, to: f64) -> Program {
        Program::new(&[Span { from, to, rate: 1.0 }], 0.0, None)
    }

    fn new(spans: &[Span], hold: f64, cut: Option<f64>) -> Program {
        let (from, to) = (spans[0].from, spans[spans.len() - 1].to);
        let raw = |t: f64| spans.iter().find(|s| t < s.to).unwrap_or(&spans[spans.len() - 1]).rate;
        let rate = |t: f64| {
            let near = (-3..=3).map(|i| 1.0 / raw((t + f64::from(i) / 3.0 * EASE).min(to).max(from)));
            7.0 / near.sum::<f64>()
        };
        // Walks the match and lays down our time, in even steps of ours.
        let (mut at, mut wall, mut next, mut t) = (Vec::new(), 0.0, 0.0, from);
        while t < to {
            let d = STEP / rate(t);
            while next <= wall + d {
                at.push((t + (next - wall) / d * STEP).min(to));
                next += WALL_STEP;
            }
            wall += d;
            t += STEP;
        }
        Program { at, total: wall + hold, moving: wall, from, to, cut }
    }

    pub fn at(&self, wall: f64) -> f64 {
        if wall >= self.moving {
            return self.to;
        }
        let x = wall.max(0.0) / WALL_STEP;
        let i = x as usize;
        match self.at.get(i..i + 2) {
            Some([a, b]) => a + (b - a) * (x - i as f64),
            _ => self.to,
        }
    }
}

/// The shot that ended the match: run in at real speed through the shooter's eyes, cut to the outside
/// as they pull the trigger, slow motion through the hit, stand still. It begins no sooner than
/// `earliest`.
pub fn final_program(kill: f64, earliest: f64, outside: bool) -> Program {
    let from = earliest.max(kill - FINAL_RUN_IN);
    let slow = kill - CUT_BEFORE;
    let spans = [
        Span { from, to: slow.max(from + 0.02), rate: 1.0 },
        Span { from: slow, to: slow + FINAL_SLOW * SLOW, rate: SLOW },
    ];
    Program::new(&spans, FINAL_STILL, outside.then_some(slow))
}

/// The play: a lead-in, every kill at real speed, quicker between kills when the run is long, slow
/// motion on the last one, then the last frame held. `most`: a break that is already running out
/// allows less than [`PLAY`].
pub fn play_program(kills: &[f64], earliest: f64, good: bool, outside: bool, most: f64) -> Program {
    let (first, last) = (kills[0], kills[kills.len() - 1]);
    let budget = most.min(if good { PLAY } else { ORDINARY_PLAY });
    let from = earliest.max(first - if good { LEAD } else { ORDINARY_LEAD });
    let slow = last - CUT_BEFORE;
    // The stretches at real speed, then what is left between them.
    let mut near: Vec<(f64, f64)> = Vec::new();
    for &k in kills {
        let (a, b) = (from.max(k - NEAR_BEFORE), slow.min(k + NEAR_AFTER));
        match near.last_mut() {
            Some(prev) if a <= prev.1 + 0.1 => prev.1 = prev.1.max(b),
            _ => near.push((if k == first { from } else { a }, b)),
        }
    }
    let real: f64 = near.iter().map(|(a, b)| (b - a).max(0.0)).sum();
    let between = (slow - from - real).max(0.0);
    let room = budget - PLAY_SLOW - real;
    let hurry = if between > 0.01 { (between / room.max(0.05)).clamp(1.0, MOST_HURRY) } else { 1.0 };
    let mut spans = Vec::new();
    for (i, &(a, b)) in near.iter().enumerate() {
        if i > 0 && a > near[i - 1].1 {
            spans.push(Span { from: near[i - 1].1, to: a, rate: hurry });
        }
        if b > a {
            spans.push(Span { from: a, to: b, rate: 1.0 });
        }
    }
    // Many kills at real speed can still run over: then all of it goes a touch faster.
    let over = spans.iter().map(|s| (s.to - s.from) / s.rate).sum::<f64>() / (budget - PLAY_SLOW);
    if over > 1.0 {
        spans.iter_mut().for_each(|s| s.rate *= over);
    }
    spans.push(Span { from: slow, to: slow + PLAY_SLOW * SLOW, rate: SLOW });
    Program::new(&spans, OUTRO, outside.then_some(slow))
}
