//! The things standing on Home's slabs are awake: the dancer hops, a free case rattles, friends look
//! up when somebody comes. `src/juice/menu/home-life.ts`, `play.ts`.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_shell::podium::Podium;
use ig_shell::{Cx, kit};

use super::data::{Week, score};
use crate::parts::high_of;
use crate::parts::there;

/// A moment of a move: when, how far up in its own heights, how wide and high, how far it leans, and
/// how much of it is there.
pub type Key = (f32, f32, [f32; 2], f32, f32);

const LITTLE: [Key; 6] = hop(0.16, 0.0);
const HIGH: [Key; 6] = hop(0.42, 5.0);
const HEAD: [Key; 6] = hop(0.14, 0.0);
pub const RATTLE: [Key; 8] = [
    (0.0, 0.0, [1.0, 1.0], 0.0, 1.0),
    (0.14, 0.03, [1.0, 1.0], -2.6, 1.0),
    (0.28, 0.0, [1.0, 1.0], 2.4, 1.0),
    (0.42, 0.04, [1.0, 1.0], -1.8, 1.0),
    (0.54, 0.0, [1.03, 0.95], 0.0, 1.0),
    (0.68, 0.07, [1.0, 1.0], 2.0, 1.0),
    (0.84, 0.0, [1.05, 0.92], 0.0, 1.0),
    (1.0, 0.0, [1.0, 1.0], 0.0, 1.0),
];
pub const RISE: [Key; 4] = [
    (0.0, -0.75, [0.9, 1.05], 0.0, 0.0),
    (0.5, 0.14, [0.96, 1.06], 0.0, 1.0),
    (0.76, 0.0, [1.06, 0.9], 0.0, 1.0),
    (1.0, 0.0, [1.0, 1.0], 0.0, 1.0),
];

/// Up and down with weight.
const fn hop(high: f32, lean: f32) -> [Key; 6] {
    [
        (0.0, 0.0, [1.0, 1.0], 0.0, 1.0),
        (0.14, 0.0, [1.07, 0.88], 0.0, 1.0),
        (0.46, high, [0.96, 1.05], lean, 1.0),
        (0.74, 0.0, [1.09, 0.86], 0.0, 1.0),
        (0.88, 0.0, [0.98, 1.03], 0.0, 1.0),
        (1.0, 0.0, [1.0, 1.0], 0.0, 1.0),
    ]
}

fn pose(keys: &[Key], t: f32) -> Key {
    let next = keys.iter().position(|k| k.0 >= t).unwrap_or(keys.len() - 1).max(1);
    let (a, b) = (keys[next - 1], keys[next]);
    let k = ((t - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let mix = |a: f32, b: f32| a + (b - a) * k;
    (t, mix(a.1, b.1), [mix(a.2[0], b.2[0]), mix(a.2[1], b.2[1])], mix(a.3, b.3), mix(a.4, b.4))
}

#[derive(Clone, Copy, Default)]
struct Act {
    keys: &'static [Key],
    from: f64,
    seconds: f64,
}

/// One thing and what it does.
#[derive(Default)]
pub struct Thing(Option<Act>);

impl Thing {
    pub fn act(&mut self, cx: &Cx, keys: &'static [Key], ms: f64, delay: f64) {
        if !cx.calm {
            self.0 = Some(Act { keys, from: cx.now + delay / 1000.0, seconds: ms / 1000.0 });
        }
    }

    /// It does nothing just now.
    pub fn rests(&self, now: f64) -> bool {
        self.0.is_none_or(|a| now >= a.from + a.seconds)
    }

    /// From now on, whoever asks.
    pub fn now(&mut self, now: f64, keys: &'static [Key], ms: f64) {
        self.0 = Some(Act { keys, from: now, seconds: ms / 1000.0 });
    }

    /// The box it stands in, moved as it is just now.
    pub fn wear(&mut self, ui: &mut Ui, el: El, high: f32) -> El {
        self.wear_on(ui, el, high, [1.0, 1.0])
    }

    /// The same on a slab that is perhaps being pressed: what `kit::gives` says of it.
    pub fn wear_on(&mut self, ui: &mut Ui, el: El, high: f32, gives: [f32; 2]) -> El {
        let now = ui.now();
        self.0.take_if(|a| now >= a.from + a.seconds);
        let Some(a) = self.0 else { return el.pivot(0.5, 1.0).scale_xy(gives[0], gives[1]) };
        ui.keep_animating();
        let (_, up, [x, y], lean, here) = pose(a.keys, ((now - a.from) / a.seconds).max(0.0) as f32);
        let el = el.pivot(0.5, 1.0).scale_xy(x * gives[0], y * gives[1]);
        el.rotate(lean).offset(0.0, -up * high * gives[1]).opacity(here)
    }
}

#[derive(Default)]
pub struct Life {
    chef: Thing,
    case: Thing,
    heads: [Thing; 2],
    /// Which slab the pointer came to last.
    at: Option<&'static str>,
    friends: usize,
    /// Now and then a free case rattles by itself, or the best three show off.
    next: f64,
    turn: u32,
    /// Which week's best they are, how they stand there, and when we first saw them.
    podium: Option<(Arc<Week>, Podium, f64)>,
}

impl Life {
    /// The pointer has just come to this slab.
    fn came(&mut self, name: &'static str, hovered: bool) -> bool {
        match (hovered, self.at == Some(name)) {
            (true, false) => self.at = Some(name),
            (false, true) => self.at = None,
            _ => return false,
        }
        hovered
    }

    /// Play was pressed.
    pub fn off_we_go(&mut self, cx: &Cx) {
        self.chef.act(cx, &HIGH, 380.0, 0.0);
    }

    /// On Play, whose place this is.
    pub fn chef(&mut self, ui: &mut Ui, cx: &mut Cx, go: &Response, play: Rect) {
        if !there(ui, "ui/chef") {
            return;
        }
        let over = ui.pointer_px().is_some_and(|p| play.contains(p * (1.0 / ui.scale())));
        if self.came("play", over) {
            self.chef.act(cx, &LITTLE, 340.0, 0.0);
        }
        let id = ui.res.images.get("ui/chef");
        let high = high_of(ui, "ui/chef", 78.0);
        let el = block().at(play.right() - 14.0 - 78.0, play.y + 3.0 - high).size(78.0, high);
        let gives = kit::gives(ui, go);
        let el = self.chef.wear_on(ui, el, high, gives);
        ui.canvas(el, |p, size| p.image(id, size.to_rect(), Corners::SQUARE, 1.0));
    }
    /// Once for each picture, before the slabs. Nobody asked for what happens then, so it is without a
    /// sound. True: the crate rattles; otherwise it is the podium's turn.
    pub fn now_and_then(&mut self, cx: &Cx, free: bool) -> Option<bool> {
        if cx.now < self.next {
            return None;
        }
        // Somewhere between five seconds and eight. Not at once on a page that has just been opened.
        let first = self.next == 0.0;
        self.next = cx.now + 5.2 + 3.0 * (cx.now * 7.3).fract();
        self.turn += u32::from(!first);
        (!first).then_some(free && self.turn % 2 == 1)
    }

    /// The best three of this week, who stand on its slab.
    pub fn podium(&mut self, ui: &mut Ui, cx: &Cx, hovered: bool, week: &Arc<Week>, due: bool) -> &Podium {
        let came = self.came("weekly", hovered);
        if self.podium.as_ref().is_none_or(|p| !Arc::ptr_eq(&p.0, week)) {
            let (top, challenge, _) = week.top();
            let all = top.iter().map(|run| (run.name.as_str(), &run.looks, score(challenge, run.score)));
            self.podium = Some((week.clone(), Podium::new(all), cx.now));
        }
        let (_, podium, since) = self.podium.as_ref().expect("it was put there just now");
        // Four more pictures of the same three, once whoever opened the page has seen it. They do without
        // on a slow machine.
        if cx.fine && !cx.calm && cx.now > since + 2.5 {
            podium.prepare(ui);
            if came || due {
                podium.act(ui.now());
            }
        }
        podium
    }

    /// Standing on the slab of the cases, which this is built on.
    pub fn case(&mut self, ui: &mut Ui, cx: &mut Cx, slab: &Response, due: bool) {
        let came = self.came("case", slab.hovered);
        if came {
            cx.sound("crateRattle");
        }
        if came || due {
            self.case.act(cx, &RATTLE, 520.0, 0.0);
        }
        let id = ui.res.images.get("ui/crate");
        let high = high_of(ui, "ui/crate", 150.0);
        let el = block().inset(Len::Auto, Len::Auto, Len::Auto, 70.0).size(150.0, high);
        let gives = kit::gives(ui, slab);
        let el = self.case.wear_on(ui, el, high, gives);
        row().cover().justify(Justify::Center).show(ui, |ui| {
            ui.canvas(el, |p, size| p.image(id, size.to_rect(), Corners::SQUARE, 1.0));
        });
    }

    /// Up to two friends who are here, standing on their slab.
    pub fn friends(&mut self, ui: &mut Ui, cx: &mut Cx, slab: &Response, heads: &[String]) {
        let gives = kit::gives(ui, slab);
        if self.came("friends", slab.hovered) {
            for (i, head) in self.heads.iter_mut().enumerate() {
                head.act(cx, &HEAD, 340.0, i as f64 * 60.0);
            }
        }
        for i in self.friends..heads.len() {
            self.heads[i].act(cx, &RISE, 420.0, 0.0);
        }
        self.friends = heads.len();
        for (i, name) in heads.iter().enumerate() {
            let id = ui.res.images.get(name);
            let (w, h) = ui.res.images.size(id);
            // A hat makes the picture higher, and then the head in it smaller: it stays in its square.
            let size = vec2(w as f32, h as f32) * (78.0 / w.max(h).max(1) as f32);
            // 74 left of the middle, and 2.
            let at = row().key(i).cover().justify(Justify::Center);
            at.show(ui, |ui| {
                let el = block().inset(Len::Auto, Len::Auto, Len::Auto, pct(100.0)).size(size.x, size.y);
                let el = el.margin_left(if i == 0 { -70.0 } else { 74.0 });
                let el = self.heads[i].wear_on(ui, el, size.y, gives);
                ui.canvas(el, |p, size| p.image(id, size.to_rect(), Corners::SQUARE, 1.0));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_ends_where_it_began() {
        for keys in [&LITTLE[..], &HIGH, &HEAD, &RATTLE, &RISE] {
            let (_, up, size, lean, here) = pose(keys, 1.0);
            assert_eq!((up, size, lean, here), (0.0, [1.0, 1.0], 0.0, 1.0));
        }
        assert_eq!(pose(&HIGH, 0.46).1, 0.42);
        assert_eq!(pose(&RISE, 0.0).4, 0.0, "not there yet");
    }
}
