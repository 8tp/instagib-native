//! Whoever won, or whose play it was, in front of the picture the page has of them: up from below as soon
//! as that is down, and away again before the cut (`full` in the web's `game/replay-stage.ts`).

use aim_gpu::Gpu;
use ig_items::Slot;
use ig_render::{Figure, Renderer, Solo, people};
use ig_shell::staged::row_rules;

use super::SEED;
use crate::play::{Game, Who};
use crate::show::Show;
use crate::show::opening::Canvas;

/// Seconds: they come up, and go down.
const RISE: f32 = 0.24;
const SINK: f32 = 0.13;
/// So far below their place nothing of them is to be seen, in heights of the window.
const BELOW: f32 = 1.12;
/// The page's picture is down after so long, or has appeared.
const DOWN: [f32; 2] = [0.2, 0.1];
/// What they wear is not waited for longer than this.
const LATE: f32 = 0.9;
/// They have stood there for a while: so many steps, and how long each is.
const SETTLED: (u32, f32) = (24, 1.0 / 30.0);

struct Star {
    who: Who,
    figure: Figure,
    top: f32,
}

#[derive(Default)]
pub struct Stars {
    /// Whoever won, and whose play it is.
    all: [Option<Star>; 2],
    /// What they wear is here.
    ready: bool,
    now: Option<Now>,
}

/// One of them is on.
struct Now {
    which: usize,
    /// Of this part so many seconds had gone when they came. None: not yet.
    from: Option<f32>,
    /// How far down they are, in heights of the window, and how many times as far away.
    down: f32,
    far: f32,
}

impl Star {
    fn new(game: &Game, show: &Show, who: Who, won: bool, calm: bool) -> Star {
        let dress = show.alone(game, who, won);
        let mut figure = Figure::new(&dress, SEED, false);
        figure.close = true;
        let hero = &people().hero;
        figure.hero(Some(if calm { hero.still } else { 0.0 }));
        for _ in 0..SETTLED.0 {
            figure.stand([0.0; 3], Solo::stands(), true, calm, SETTLED.1);
        }
        let hat = show.looks(game, who).and_then(|l| l.get(Slot::Hat)).map_or("", |h| &h.id);
        Star { who: game.real(who), figure, top: row_rules().top(hat, dress.body) }
    }
}

/// How far down they are after so many seconds, a bit too far up first, with so many left.
fn down(t: f32, left: f32) -> f32 {
    if left < SINK {
        return BELOW * (1.0 - left.max(0.0) / SINK).powi(2);
    }
    let u = t / RISE;
    match u {
        ..0.67 => BELOW - 1.15 * (u / 0.67) * (2.0 - u / 0.67),
        0.67..1.0 => -0.03 * (1.0 - (u - 0.67) / 0.33),
        _ => 0.0,
    }
}

impl Stars {
    /// Once a frame. `shown`: the page has their picture on.
    pub fn step(
        &mut self,
        (game, show, shown): (&Game, &Show, bool),
        (world, gpu): (&mut Renderer, &Gpu),
        canvas: Canvas,
        dt: f32,
    ) {
        let wanted = game.portrayed();
        if wanted == [None; 2] {
            if self.all.iter().any(Option::is_some) {
                *self = Stars::default();
            }
            return;
        }
        let calm = canvas.calm;
        for (i, (star, who)) in self.all.iter_mut().zip(wanted).enumerate() {
            if star.as_ref().map(|s| s.who) != who.map(|who| game.real(who)) {
                *star = who.map(|who| Star::new(game, show, who, i == 0, calm));
            }
        }
        let dresses = self.all.iter().flatten().map(|s| s.figure.dress());
        self.ready = world.expect_solo(gpu, canvas.size, dresses);
        let Some(stands) = game.stands().filter(|_| shown) else {
            self.now = None;
            return;
        };
        let which = usize::from(!stands.won);
        if self.now.as_ref().is_none_or(|n| n.which != which) {
            self.now = Some(Now { which, from: None, down: BELOW, far: 1.0 });
        }
        let (Some(now), Some(star)) = (&mut self.now, &mut self.all[which]) else { return };
        let (since, lasts) = (stands.since as f32, stands.lasts as f32);
        // They stay below the picture until that is down and all they have on is here.
        let late = since >= LATE;
        if now.from.is_none() && since >= DOWN[usize::from(calm)] && (self.ready || late) {
            now.from = Some(since);
        }
        let t = since - now.from.unwrap_or(since);
        star.figure.hero(Some(if calm { people().hero.still } else { t }));
        star.figure.stand([0.0; 3], Solo::stands(), true, calm, dt.max(1e-4));
        (now.down, now.far) = match (now.from, calm) {
            (None, _) => (BELOW, 1.0),
            (Some(_), true) => (0.0, 1.0),
            (Some(_), false) => (down(t, lasts - since), 1.03 - 0.03 * (t / lasts).min(1.0)),
        };
    }

    /// Whoever is to be seen.
    pub fn solo(&self) -> Option<Solo<'_>> {
        let now = self.now.as_ref().filter(|n| n.from.is_some() && n.down < BELOW)?;
        let star = self.all[now.which].as_ref()?;
        Some(Solo { who: &star.figure, top: star.top, down: now.down, far: now.far })
    }

    /// Somebody is to stand there and does not yet: a picture is not complete.
    pub fn waits(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n.from.is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_come_up_a_bit_too_far_and_go_before_the_cut() {
        assert!((down(0.0, 2.0) - BELOW).abs() < 1e-6);
        let highest = (0..100).map(|i| down(i as f32 * 0.005, 2.0)).fold(9.0, f32::min);
        assert!((-0.031..-0.02).contains(&highest), "{highest}");
        assert_eq!((down(0.3, 1.0), down(2.0, 0.0), down(2.0, SINK)), (0.0, BELOW, 0.0));
        // No jump anywhere.
        let all: Vec<f32> = (0..2200).map(|i| down(i as f32 / 1000.0, 2.2 - i as f32 / 1000.0)).collect();
        assert!(all.windows(2).all(|w| (w[0] - w[1]).abs() < 0.03));
    }
}
