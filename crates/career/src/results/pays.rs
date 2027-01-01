//! What the match paid, in one line at the top: coins fly out of our block into their number, the bar
//! of the level fills, a pip of the case meter drops into its place, and a full one drops a crate onto
//! the Locker. `playGains` in `src/screens/results/play.ts`.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{CREAM, YELLOW, big, symbols, words};

use super::flat::my_mark;
use super::gains::Gains;
use super::{on_scene, track};
use crate::art::COIN;
use crate::juice::{
    self, Air, Burst, CHIPS, Cues, LAND_HIT, Pose, SPARKS, Shape, bump, ease_out, land_in, lerp, part, pop_in, slide_in,
};
use crate::parts::INK;

const GOLD: Color = Color::hex(0xFFD95C);
/// "2x" comes down in so many seconds.
const LAND: f32 = 0.34;
/// The coins of the match itself, and then what an event puts on top of them.
const MORE: f32 = 1.15;
/// From the pip to the Locker, and from the gift to it.
const DROP: f32 = 0.46;
const INTO: f32 = 0.48;
const SPARK: [Color; 3] = [GOLD, Color::hex(0xFFF3D6), YELLOW];

#[derive(Clone, Copy, PartialEq)]
enum Cue {
    /// Coins leave: those of the match, or those of the event.
    Coins(bool),
    Coin(u32),
    Stamp,
    /// The bar begins to fill, and it stands.
    Fills,
    Filled,
    Level,
    /// It is in the Locker.
    Given,
    Pip,
    /// The crate is down.
    Crate,
}

/// One pass of the bar: the level, from where to where, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    level: u32,
    from: f32,
    to: f32,
    at: f32,
    long: f32,
}

fn share(xp: u64) -> (u32, f32) {
    let l = ig_items::all().level(xp);
    (l.level, if l.of == 0 { 1.0 } else { l.into as f32 / l.of as f32 })
}

/// The passes between two totals, one for each level that is touched.
fn runs(from: u64, to: u64, mut at: f32) -> Vec<Run> {
    let ((a, first), (b, last)) = (share(from), share(to));
    let end = |level: u32| (if level == a { first } else { 0.0 }, if level == b { last } else { 1.0 });
    let all: f32 = (a..=b).map(|l| end(l).1 - end(l).0).sum::<f32>().max(1e-6);
    (a..=b)
        .map(|level| {
            let (from, to) = end(level);
            let run = Run { level, from, to, at, long: (0.62 * (to - from) / all).max(0.16) };
            // A new level is a moment.
            at += run.long + 0.2;
            run
        })
        .collect()
}

pub struct Pays {
    pub g: Gains,
    begun: f64,
    cues: Cues<Cue>,
    runs: Vec<Run>,
    /// When each part begins.
    gift: f32,
    meter: f32,
    pip: f32,
    drop: f32,
    /// The crate is on the Locker, and everything is where it belongs.
    crate_at: f32,
    pub end: f32,
    /// How many coins, twice, and when the last ones landed, for the number.
    coins: [u32; 2],
    landed: Vec<(f32, u64)>,
    filling: bool,
}

impl Pays {
    pub fn new(g: Gains, now: f64) -> Pays {
        let mut cues = Vec::new();
        let more = g.twice.map_or(0, |t| t.coins).min(g.coins);
        let coins = [g.coins - more, more].map(|n| if n > 0 { juice::coin_count(n) } else { 0 });
        let mut end = 0.2_f32;
        if g.coins > 0 {
            cues.push((0.0, Cue::Coins(false)));
            end = 1.05;
        }
        if more > 0 {
            cues.extend([(MORE + LAND * LAND_HIT, Cue::Stamp), (MORE + LAND * LAND_HIT + 0.001, Cue::Coins(true))]);
            end = 2.2;
        }

        let mut t = 0.5;
        if g.twice.is_some_and(|t| t.xp > 0) {
            cues.push((t + LAND * LAND_HIT, Cue::Stamp));
        }
        t += 0.16;
        let runs = runs(g.from, g.to, t);
        if g.to > g.from {
            cues.push((t, Cue::Fills));
        }
        for (i, r) in runs.iter().enumerate() {
            t = r.at + r.long;
            if i + 1 < runs.len() {
                cues.push((t, Cue::Level));
                t += 0.2;
            }
        }
        cues.push((t, Cue::Filled));
        end = end.max(t);

        let gift = t + 0.05;
        let given = g.gift.is_some() && runs.len() > 1;
        let after = if given { gift + 1.3 } else { 0.0 };
        if given {
            cues.push((gift + 0.95 + INTO, Cue::Given));
            end = end.max(gift + 0.95 + INTO);
        }

        let (mut meter, mut pip, mut drop, mut crate_at) = (f32::MAX, f32::MAX, f32::MAX, f32::MAX);
        let mut pays = false;
        if let Some(m) = g.meter {
            meter = t.max(0.9);
            t = meter + 0.2;
            if m.counted && m.have > 0 {
                pip = t;
                cues.push((t + 0.2, Cue::Pip));
                t += 0.3;
                if m.full() {
                    // The full one pays: a crate comes out of it and drops on the Locker.
                    pays = true;
                    drop = t.max(after);
                    crate_at = drop + DROP;
                }
            }
            end = end.max(t);
        }
        if g.case && !pays {
            crate_at = t.max(after) + 0.15;
        }
        if crate_at < f32::MAX {
            cues.push((crate_at, Cue::Crate));
            end = end.max(crate_at);
        }
        end = end.max(after) + if g.case { 0.55 } else { 0.15 };
        let gift = if given { gift } else { f32::MAX };
        Pays {
            cues: Cues::new(cues),
            begun: now,
            runs,
            gift,
            meter,
            pip,
            drop,
            crate_at,
            end,
            coins,
            landed: Vec::new(),
            filling: false,
            g,
        }
    }

    /// Seconds since it began.
    pub fn time(&self, cx: &Cx) -> f32 {
        if cx.calm { f32::MAX } else { (cx.now - self.begun) as f32 }
    }

    /// The crate lies on the Locker. Nothing flies when it is calm, and then it is there at once.
    pub fn dropped(&self, t: f32) -> bool {
        self.g.case && t >= self.crate_at.min(self.end)
    }

    /// How the Locker takes what falls on it: pixels down, and degrees.
    pub fn knocked(&self, t: f32) -> [f32; 2] {
        let hopped = juice::hop(16.0, t - self.gift - 0.95 - INTO);
        [juice::knock(260.0, t - self.crate_at) + hopped, juice::knock(8.0, t - self.crate_at)]
    }

    /// What the number of coins says.
    fn counted(&self, t: f32) -> u64 {
        // Each coin runs in for a moment.
        let (mut shown, mut was) = (0.0, 0);
        for (at, n) in self.landed.iter().filter(|l| l.0 <= t) {
            shown = lerp(was as f32, *n as f32, ease_out(part(t, *at, 0.09)));
            was = *n;
        }
        if t >= self.end { self.g.coins } else { shown.round() as u64 }
    }

    fn act(&mut self, ui: &mut Ui, cx: &mut Cx, air: &mut Air, t: f32, mine: Color) {
        let [coin, level, pip, two, locker] = ["coin", "level-bar", "pip", "two", "locker"].map(place);
        let middle = |ui: &Ui, id: Id| ui.rect_of(id).map(Rect::center);
        while let Some(cue) = self.cues.due(t) {
            match cue {
                Cue::Coins(more) => {
                    let to = middle(ui, coin).unwrap_or(vec2(ui.window().x - 380.0, 57.0));
                    let mine = ui.rect_of(my_mark()).map(|r| vec2(r.center().x, r.y - r.h * 0.6));
                    let from = if more { middle(ui, two) } else { mine }.unwrap_or(to);
                    let n = self.coins[usize::from(more)];
                    air.coins(n, from, to, cx);
                    let (was, more) =
                        if more { (self.g.coins - self.more(), self.more()) } else { (0, self.g.coins - self.more()) };
                    let times: Vec<f32> = juice::landings(n, (to - from).length()).collect();
                    for (i, at) in times.into_iter().enumerate() {
                        self.landed.push((t + at, was + more * (i as u64 + 1) / u64::from(n.max(1))));
                        self.cues.add(t + at, Cue::Coin(i as u32));
                    }
                }
                Cue::Coin(i) => {
                    cx.sound_of("coinIn", i as f32);
                    if let Some(at) = middle(ui, coin) {
                        air.burst(SPARKS, at, &SPARK, cx);
                    }
                }
                Cue::Stamp => cx.sound("stamp"),
                Cue::Fills => self.filling = true,
                Cue::Filled => {
                    self.filling = false;
                    cx.sound("xpFill-");
                }
                Cue::Level => {
                    cx.sound("levelUp");
                    if let Some(r) = ui.rect_of(level) {
                        let (at, colors) = (vec2(r.x + r.w, r.y + r.h / 2.0), [mine, CREAM, YELLOW]);
                        let chips = Burst {
                            n: 26,
                            spread: r.h * 0.5,
                            speed: [160.0, 620.0],
                            to: [-0.25, 0.9],
                            life: [0.45, 0.95],
                            size: [5.0, 11.0],
                            falls: 1500.0,
                            drag: 1.2,
                            ..CHIPS
                        };
                        let sparks = Burst {
                            shape: Shape::Spark,
                            n: 14,
                            speed: [240.0, 760.0],
                            to: [0.0, 1.1],
                            life: [0.18, 0.4],
                            size: [2.0, 3.4],
                            drag: 4.0,
                            ..SPARKS
                        };
                        air.burst(chips, at, &colors, cx);
                        air.burst(sparks, at, &[Color::WHITE, mine, CREAM], cx);
                    }
                }
                Cue::Pip => {
                    let full = self.g.meter.is_some_and(|m| m.full());
                    let nth = self.g.meter.map_or(0, |m| m.have.saturating_sub(1));
                    cx.sound_of(if full { "pipFull" } else { "pip" }, nth as f32);
                    if let Some(at) = middle(ui, pip) {
                        let (n, fast) = if full { (16, 420.0) } else { (5, 220.0) };
                        let sparks = Burst {
                            n,
                            speed: [100.0, fast],
                            life: [0.16, 0.36],
                            size: [1.8, 3.0],
                            drag: 4.0,
                            ..SPARKS
                        };
                        air.burst(sparks, at, &[mine, Color::hex(0xFFF3D6)], cx);
                    }
                }
                Cue::Given | Cue::Crate => {
                    if cue == Cue::Crate {
                        cx.sound("crateDrop");
                    }
                    if let Some(at) = middle(ui, locker) {
                        let sparks = Burst {
                            n: 10,
                            speed: [120.0, 420.0],
                            life: [0.2, 0.42],
                            size: [2.0, 3.0],
                            drag: 4.0,
                            ..SPARKS
                        };
                        air.burst(sparks, at, &SPARK, cx);
                    }
                }
            }
        }
        if self.filling {
            let (_, _, fresh) = self.level(t);
            cx.sound_of("xpFill+", fresh);
        }
    }

    fn more(&self) -> u64 {
        self.g.twice.map_or(0, |t| t.coins).min(self.g.coins)
    }

    /// The level that is said, what the bar had, and how far it is.
    fn level(&self, t: f32) -> (u32, f32, f32) {
        let now = self.runs.iter().rposition(|r| t >= r.at).unwrap_or(0);
        let Some(r) = self.runs.get(now) else { return (1, 0.0, 0.0) };
        let k = part(t, r.at, r.long);
        if k >= 1.0 && now + 1 < self.runs.len() {
            return (r.level + 1, 0.0, 0.0);
        }
        (r.level, if now == 0 { r.from } else { 0.0 }, lerp(r.from, r.to, juice::in_out(k)))
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, air: &mut Air, edge: f32, mine: Color) {
        let t = self.time(cx);
        self.act(ui, cx, air, t, mine);
        if t < self.end + 1.0 {
            ui.keep_animating();
        }
        let line = row().inset(Len::Auto, 28.0, edge, Len::Auto).height(58.0).gap(26.0).key("paid");
        line.show(ui, |ui| {
            self.coins(ui, t);
            self.stat(ui, t);
            self.pips(ui, t);
        });
        if t < self.end {
            self.flying(ui, t);
        }
    }

    fn coins(&self, ui: &mut Ui, t: f32) {
        // It is there with the first coin.
        let first = self.landed.first().map_or(f32::MAX, |l| l.0);
        let hits: f32 =
            self.landed.iter().enumerate().map(|(i, l)| bump(if i == 0 { 1.6 } else { 0.8 }, t - l.0)).sum();
        let pose = match self.g.coins {
            0 => slide_in(part(t, 0.0, 0.2), vec2(0.0, -14.0)),
            _ if t >= first.min(1.05) => juice::HERE.scaled(1.0 + hits),
            _ => Pose { seen: 0.0, ..juice::HERE },
        };
        pose.on(row().align(Align::Center).rigid()).show(ui, |ui| {
            let words = format!("+{}", ig_items::count(self.counted(t)));
            let many = number(words, big(60.0)).color(GOLD).shadow(Shadow::glow(21.0, INK.alpha(0.6)));
            many.shadow(Shadow { offset: vec2(0.0, 3.3), ..Shadow::glow(0.0, INK) }).show(ui);
            row().id(place("coin")).margin_left(9.6).show(ui, |ui| icon(COIN, 54.0).color(CREAM).show(ui));
            if self.more() > 0 {
                let pose = land_in(part(t, MORE, LAND), 1.9);
                let el = row().id(place("two")).margin_left(9.0).margin_bottom(23.0);
                twice(ui, pose.on(el), 30.0, "2X");
            }
        });
    }

    fn stat(&self, ui: &mut Ui, t: f32) {
        let (level, had, fresh) = self.level(t);
        let up: f32 = self.runs[..self.runs.len().saturating_sub(1)].iter().map(|r| bump(1.6, t - r.at - r.long)).sum();
        let pose = slide_in(part(t, 0.5, 0.22), vec2(0.0, -14.0)).scaled(1.0 + up);
        pose.on(col().gap(8.0).rigid()).show(ui, |ui| {
            row().height(18.0).min_width(112.0).show(ui, |ui| {
                on_scene(&format!("Level {level}"), words(18.0)).show(ui);
                if self.g.twice.is_some_and(|t| t.xp > 0) {
                    spring(ui);
                    twice(ui, land_in(part(t, 0.5, LAND), 1.9).on(row()).margin_left(9.0), 19.0, "2X XP");
                }
            });
            ui.canvas(block().id(place("level-bar")).size(112.0, 9.0), |p, size| {
                track(p, size.to_rect(), had, fresh, YELLOW);
            });
            if let Some(gift) = &self.g.gift
                && t >= self.gift
                && t < self.gift + 0.95
            {
                let pose = pop_in(part(t, self.gift, 0.3));
                picture(&format!("items/{gift}"))
                    .with(|_| pose.on(block().id(place("gift")).at(-2.0, 43.0).size(116.0, 116.0)))
                    .show(ui);
            }
        });
    }

    fn pips(&self, ui: &mut Ui, t: f32) {
        let Some(m) = self.g.meter else { return };
        let left = m.of.saturating_sub(m.have);
        let pose = slide_in(part(t, self.meter, 0.22), vec2(0.0, -14.0));
        let fell = t - self.pip - 0.2;
        let knocked = if m.full() { juice::knock(120.0, fell) } else { 0.0 };
        pose.on(col().gap(8.0).rigid()).show(ui, |ui| {
            let said = if left > 0 { format!("Case in {left}") } else { "Free case".into() };
            row().height(18.0).show(ui, |ui| on_scene(&said, words(18.0)).show(ui));
            row().height(20.0).gap(6.0).offset(0.0, knocked).show(ui, |ui| {
                for i in 0..m.of {
                    let mine = m.counted && i + 1 == m.have;
                    let on = i < m.have && (!mine || t >= self.pip);
                    let mut el = block().key(i).size(24.0, 24.0).rigid().margin_top(-3.0);
                    if mine {
                        el = el.id(place("pip"));
                        let k = part(t, self.pip, 0.2);
                        el = if (0.0..1.0).contains(&k) {
                            // It falls into its place.
                            el.offset(0.0, -22.0 * (1.0 - k * k))
                                .scale_xy(1.0, 1.5 - 0.5 * k)
                                .opacity((k * 3.0).min(1.0))
                        } else {
                            let size = 1.0 + bump(1.1, fell);
                            el.offset(0.0, juice::hop(9.0, fell)).scale_xy(size, size)
                        };
                    }
                    ui.canvas(el, |p, size| pip(p, size.to_rect(), on));
                }
            });
        });
    }

    /// What leaves the line for the Locker.
    fn flying(&self, ui: &mut Ui, t: f32) {
        let way = |ui: &Ui, from: Id| Some((ui.rect_of(from)?, ui.rect_of(place("locker"))?));
        if let Some(gift) = &self.g.gift {
            let k = part(t, self.gift + 0.95, INTO);
            if (0.0..1.0).contains(&k)
                && let Some((from, to)) = way(ui, place("level-bar"))
            {
                let from = vec2(from.x + 56.0, from.y + 75.0);
                let arc = (60.0 + (to.center() - from).length() * 0.22).min(220.0);
                let (at, size) = juice::fly(from, to.center(), arc, 0.3, k);
                let el = block().at(at.x - 58.0, at.y - 58.0).size(116.0, 116.0).scale(size).rotate(14.0 * k);
                picture(&format!("items/{gift}")).with(|_| el).show(ui);
            }
        }
        let k = part(t, self.drop, DROP);
        if (0.0..1.0).contains(&k)
            && let Some((from, to)) = way(ui, place("pip"))
        {
            let (at, size) = juice::fly(from.center(), to.center(), 30.0, 1.0, k);
            let el = block().at(at.x - 36.0, at.y - 29.0).size(72.0, 58.0).scale(size);
            picture("career/crate").with(|_| el).show(ui);
        }
    }
}

/// Where something on the page is, for what flies there.
pub fn place(name: &str) -> Id {
    Id::global(("career-results", name))
}

/// A case of the meter: there, or only where one will be.
fn pip(p: &mut Painter, at: Rect, on: bool) {
    if on {
        return p.icon(symbols::CRATE.0[0], at, CREAM);
    }
    p.icon(symbols::CRATE.0[3], at, CREAM.alpha(0.42));
    let k = at.w / 26.0;
    p.fill(rect(at.x + 10.0 * k, at.y + 8.5 * k, 6.0 * k, 7.0 * k), INK.alpha(0.55));
}

/// An event doubled this.
fn twice(ui: &mut Ui, el: El, size: f32, said: &str) {
    let el = el.height(1.24 * size).pads(0.26 * size, 0.03 * size, 0.26 * size, 0.0).gap(0.16 * size);
    el.round(0.14 * size)
        .fill(YELLOW)
        .rigid()
        .show(ui, |ui| line(said, big(size).line_height(1.0)).color(INK).show(ui));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::results::gains::Meter;

    fn pays(from: u64, to: u64, have: usize, case: bool) -> Pays {
        let meter = Some(Meter { have, of: 5, counted: true });
        Pays::new(Gains { coins: 46, from, to, meter, case, gift: Some("hat.tophat".into()), ..Gains::default() }, 0.0)
    }

    #[test]
    fn the_bar_runs_through_every_level() {
        let p = pays(0, 5950, 3, false);
        let (last, full) = share(5950);
        assert_eq!((p.level(0.0).0, p.level(99.0)), (1, (last, 0.0, full)));
        assert_eq!(p.runs.len() as u32, last);
        let first = p.runs[0];
        assert_eq!(p.level(first.at + first.long + 0.1), (2, 0.0, 0.0));
    }

    #[test]
    fn a_full_meter_drops_its_crate_after_the_gift_has_gone() {
        let p = pays(4000, 5950, 5, true);
        assert!(p.gift < f32::MAX && p.drop >= p.gift + 1.3 && p.crate_at > p.drop && p.end > p.crate_at);
        assert!(!p.dropped(p.drop) && p.dropped(p.crate_at));
        // Without a new level there is no gift to look at.
        let (_, full) = share(6000);
        let p = pays(6000, 6010, 3, false);
        assert!(full < 0.9, "both are in one level");
        assert_eq!((p.gift, p.drop, p.dropped(99.0)), (f32::MAX, f32::MAX, false));
        assert_eq!(p.counted(99.0), 46);
    }
}
