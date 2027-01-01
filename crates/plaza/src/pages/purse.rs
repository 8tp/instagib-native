//! The coins we give, however they are set: typed, with the wheel, the arrow keys, the track or the
//! steps. At the limit it says so, and why. `screens/plaza/coins.ts`.

use aim_ui::prelude::*;
use ig_shell::Cx;

use crate::talk::Talk;

pub const STEP: i64 = 10;
pub const BIG: i64 = 100;
/// Steps closer together than that climb in pitch. Seconds.
const RUN: f64 = 0.7;

#[derive(Clone, Copy, Debug, Default)]
pub struct Purse {
    /// When more was wanted than there is, and how often.
    pub bump: (f64, u32),
    run: (f64, u32),
}

impl Purse {
    pub fn set(&mut self, talk: &mut Talk, coins: i64, cx: &mut Cx) {
        let was = talk.half().1;
        let over = coins > talk.most().0;
        let moved = talk.coins(coins.max(0));
        let quick = cx.now - self.run.0 < RUN;
        self.run = (cx.now, if quick { self.run.1 + 1 } else { 0 });
        if over {
            self.bump = (cx.now, self.bump.1 + 1);
            cx.sound("coinNo");
        } else if moved {
            cx.sound_of(if coins > was { "coinIn" } else { "coinOut" }, self.run.1 as f32);
        }
    }

    pub fn add(&mut self, talk: &mut Talk, more: i64, cx: &mut Cx) {
        if more != 0 {
            let now = talk.half().1;
            self.set(talk, (now + more).max(0), cx);
        }
    }
}

/// What the limit is.
pub fn why(by_day: bool) -> &'static str {
    if by_day { "Most for today" } else { "All you have" }
}

#[derive(Default)]
struct Wheel {
    at: Option<f32>,
    kept: f32,
}

/// A place over which the wheel sets the coins: 10 a notch, however finely it is reported. To be built
/// over what it is for, as a box of its own; presses go through to what is in `body`.
#[track_caller]
pub fn wheel(ui: &mut Ui, el: El, id: Id, body: impl FnOnce(&mut Ui)) -> i64 {
    // It scrolls a long empty box, and is put back to its middle.
    const MIDDLE: f32 = 5000.0;
    let inner = id.child("wheel");
    let to = ui.scroll_state(inner).target.y;
    let w = ui.memory::<Wheel>(inner);
    let mut steps = 0;
    if let Some(at) = w.at {
        w.kept += at - to;
        let n = (w.kept / 40.0).trunc();
        w.kept -= n * 40.0;
        steps = (n as i64).clamp(-5, 5) * STEP;
    }
    let moved = w.at != Some(MIDDLE) || to != MIDDLE;
    w.at = Some(MIDDLE);
    if moved {
        ui.scroll_to(inner, vec2(0.0, MIDDLE), false);
    }
    el.show(ui, |ui| {
        let all = block().id(inner).cover().scroll_y();
        all.show(ui, |ui| _ = block().size(1.0, 2.0 * MIDDLE).leaf(ui));
        body(ui);
    });
    steps
}
