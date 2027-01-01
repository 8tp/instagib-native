//! What stands over the replays at the end of a match: who it is about, who is about to fall, and how
//! to go on. `CinematicOverlay` of the web's `replay-cards.tsx`, with the times of `replay-cards.css`.

use aim_ui::motion::Curve;
use aim_ui::prelude::*;
use ig_items::{Loadout, Slot};
use ig_replay::finish::{Beat, LEAVE, Part};
use ig_shell::card::Plate;
use ig_shell::portrait;

use super::{crosshair, left};
use crate::board::place_on;
use crate::kit::{self, BRIGHT, CREAM, Does, What, big, on_match};
use crate::medals::Medal;
use crate::people::SKINS;
use crate::play::{Game, Showing, Who, team_name};
use crate::settings::Settings;
use crate::show::name;

mod picture;

use picture::Picture;

const HEAD: f32 = 76.0;
/// Of them fit beside each other.
const HEADS: usize = 6;
const CROSS: Icon = Icon::new(
    "struck",
    r##"<svg viewBox="0 0 40 40" fill="none"><path d="M7 7l26 26M33 7L7 33" stroke="#241630" stroke-width="11"/><path d="M8 8l24 24M32 8L8 32" stroke="#ff4d2e" stroke-width="6"/></svg>"##,
);
/// When the plate slides in: over a picture, and over a film.
const PLATE: [f32; 2] = [0.42, 0.05];
/// The name comes a moment behind it.
pub(super) const NAME: f32 = 0.1;
/// CSS's `ease`, `ease-in`, and how a plate comes in.
const EASE: Curve = Curve::Bezier(0.25, 0.1, 0.25, 1.0);
pub(super) const EASE_IN: Curve = Curve::Bezier(0.42, 0.0, 1.0, 1.0);
pub(super) const SLIDES: Curve = Curve::Bezier(0.2, 0.8, 0.3, 1.0);

/// A CSS animation: shares of its time, and what it is there.
fn keyed(share: f32, stops: &[(f32, f32)]) -> f32 {
    let share = share.clamp(0.0, 1.0);
    let next = stops.iter().position(|s| s.0 >= share).unwrap_or(stops.len() - 1);
    let (from, to) = (stops[next.saturating_sub(1)], stops[next]);
    let k = if to.0 > from.0 { (share - from.0) / (to.0 - from.0) } else { 1.0 };
    from.1 + (to.1 - from.1) * EASE.at(k)
}

/// How large something is and how much of it is to be seen, so many seconds after it begins to come. Calm:
/// it only appears.
#[derive(Clone, Copy)]
pub(super) struct Comes {
    lasts: f32,
    size: &'static [(f32, f32)],
    /// The share of its time after which all of it is there.
    there: f32,
}

pub(super) const STAMP: Comes =
    Comes { lasts: 0.3, size: &[(0.0, 2.1), (0.27, 0.9), (0.53, 1.08), (1.0, 1.0)], there: 0.2 };
const WORD: Comes = Comes { lasts: 0.18, size: &[(0.0, 1.5), (0.55, 0.96), (1.0, 1.0)], there: 0.55 };
const STRIKE: Comes = Comes { lasts: 0.18, size: &[(0.0, 2.2), (0.45, 0.86), (1.0, 1.0)], there: 0.28 };

impl Comes {
    fn at(self, t: f32, calm: bool) -> [f32; 2] {
        if calm {
            return [1.0, (t / 0.1).clamp(0.0, 1.0)];
        }
        let share = t / self.lasts;
        [keyed(share, self.size), keyed(share, &[(0.0, 0.0), (self.there, 1.0)])]
    }

    pub(super) fn on(self, el: El, t: f32, calm: bool) -> El {
        let [size, seen] = self.at(t, calm);
        el.scale(size).opacity(seen)
    }
}

/// Kills of one go, as the badge for it has them. A head alone is a smaller one without a word.
fn badge(chain: u32, headshot: bool) -> Option<Medal> {
    match chain {
        0 | 1 => headshot.then_some(Medal::Headshot),
        2 => Some(Medal::DoubleKill),
        3 => Some(Medal::TripleKill),
        4 => Some(Medal::QuadKill),
        5 => Some(Medal::PentaKill),
        6 => Some(Medal::Overload),
        7 => Some(Medal::Meltdown),
        8 => Some(Medal::Blackout),
        _ => Some(Medal::Extinction),
    }
}

/// What of somebody the replays show.
pub(super) struct Star {
    who: Who,
    pub card: ig_shell::card::Card,
    /// What their robot is painted in, and not their team.
    pub color: Color,
    head: String,
}

/// Everybody the replays are about: known as soon as the match is over, so that their pictures are there
/// before they are to be seen.
#[derive(Default)]
pub struct Cast {
    all: Vec<Star>,
    /// The last moments of the match have arrived, and nobody can be added.
    whole: bool,
}

impl Star {
    pub fn new(game: &Game, who: Who, looks: Option<&Loadout>) -> Star {
        let dye = looks.and_then(|l| ig_items::item(l.id(Slot::Dye))?.look.get("a")?.as_str());
        let own = Color::hex(SKINS[game.skin(who) % SKINS.len()].1);
        Star {
            who: game.real(who),
            card: ig_shell::card::Card::worn(game.card(who), looks, game.side(who).bot),
            color: dye.and_then(Color::parse).unwrap_or(own),
            head: match looks {
                Some(looks) => portrait::head(game.name_of(who), looks),
                None => portrait::head(game.name_of(who), &Loadout::default()),
            },
        }
    }
}

impl Cast {
    /// `looks`: what everybody wears.
    pub fn step<'a>(&mut self, game: &Game, looks: impl Fn(Who) -> Option<&'a Loadout>) {
        if !game.filming() {
            if !self.all.is_empty() {
                *self = Cast::default();
            }
            return;
        }
        let whole = game.showing().is_some();
        if self.all.is_empty() || whole != self.whole {
            self.whole = whole;
            // (Whoever is us here may be somebody else through whose eyes we look.)
            let all = game.cast().into_iter().map(|who| game.real(who));
            self.all = all.map(|who| Star::new(game, who, looks(who))).collect();
        }
    }

    fn of(&self, game: &Game, who: Who) -> Option<&Star> {
        let who = game.real(who);
        self.all.iter().find(|s| s.who == who)
    }

    /// What will be on the window in a moment is fetched, and lies where its pictures are drawn from.
    fn warm(&self, ui: &mut Ui, game: &Game) {
        for star in &self.all {
            ui.res.images.get(&star.head);
        }
        let all = game.portrayed().map(|who| self.of(game, who?));
        ui.canvas(block().cover().inert(), |p, size| {
            for star in all.into_iter().flatten() {
                p.transformed(Affine::translate(0.0, -4.0 * size.y), |p| picture::paint(p, size, &Picture::of(star)));
            }
        });
    }

    pub fn view(&self, ui: &mut Ui, game: &Game, settings: &Settings) {
        let Some(s) = &game.showing() else { return self.warm(ui, game) };
        let calm = settings.calm;
        // Seconds into this part.
        let age = (s.total - s.left) as f32;
        if let Some(intro) = s.own.filter(|_| s.part == Part::Intro).map(|o| o.intro()) {
            return name::stamp(ui, game.name_of(s.star), intro.right, age - intro.name);
        }
        let clip = matches!(s.part, Part::Final | Part::Play);
        if clip {
            over_clip(ui, s, settings);
        }
        if matches!(s.part, Part::Final | Part::Winner) {
            self.warm(ui, game);
        }
        self.pictures(ui, game, s, (age, calm));
        self.foot(ui, game, s, clip, (age, calm));
    }

    /// The one that goes, the one that is on, and the robot in front of it.
    fn pictures(&self, ui: &mut Ui, game: &Game, s: &Showing, (age, calm): (f32, bool)) {
        let of = |(part, who)| {
            let won = part == Part::Winner;
            let team = game.side(who).team.filter(|_| won);
            self.of(game, who).map(|star| Picture { team, won, ..Picture::of(star) })
        };
        let now = matches!(s.part, Part::Winner | Part::Intro).then(|| of((s.part, s.star))).flatten();
        if let Some(before) = s.before.and_then(of) {
            match &now {
                Some(_) => before.under(ui, age),
                None => before.goes(ui, age, calm),
            }
        }
        let Some(now) = now else { return };
        now.comes(ui, age, calm);
        ui.canvas(block().cover().inert(), |p, _| p.split());
        let gone = if s.beat == Beat::Leave { (LEAVE - s.left) as f32 / 0.12 } else { 0.0 };
        now.words(ui, game, (age, calm), 1.0 - gone.clamp(0.0, 1.0));
    }

    /// Who it is about and who is about to be hit, and how to go on.
    fn foot(&self, ui: &mut Ui, game: &Game, s: &Showing, clip: bool, (age, calm): (f32, bool)) {
        // From the title to the last picture of the play it stands there.
        let stood = s.part == Part::Play && s.own.is_none();
        let one = if s.part == Part::Winner { 19.0 } else { 15.0 };
        let (far, at) = (28.0 * one + 60.0, PLATE[usize::from(clip)]);
        let leaves = s.beat == Beat::Leave && s.part != Part::Play;
        let gone = if leaves { (self.leave(s) - s.left) as f32 } else { 0.0 };
        let comes = |from: f32| if stood { 1.0 } else { SLIDES.at((age - from) / 0.16) };
        let (away, seen) = match calm {
            true if leaves => ([0.0; 2], 1.0 - gone / 0.1),
            true => ([0.0; 2], if stood { 1.0 } else { (age - at) / 0.1 }),
            false if leaves => ([-far * EASE_IN.at(gone / 0.14), 0.0], 1.0),
            false => ([-far * (1.0 - comes(at)), -16.0 * one * (1.0 - comes(at + NAME))], 1.0),
        };
        let edge = kit::room(ui).edge;
        let rest = if leaves { 1.0 - gone / 0.1 } else { 1.0 }.clamp(0.0, 1.0);
        let foot = col().inset(edge, Len::Auto, Len::Auto, 44.0).gap(6.0).align(Align::Start).inert();
        foot.show(ui, |ui| {
            if clip {
                row().opacity(rest).show(ui, |ui| self.heads(ui, game, s, age, calm));
            }
            row().gap(8.0).align(Align::End).show(ui, |ui| {
                let el = row().offset(away[0], 0.0).opacity(seen.clamp(0.0, 1.0));
                el.show(ui, |ui| self.plate(ui, game, s, one, away[1]));
                let there = if stood { 1.0 } else { ((age - PLATE[0]) / 0.1).clamp(0.0, 1.0) };
                row().opacity(there.min(rest)).show(ui, |ui| skip(ui, s));
            });
        });
    }

    /// Seconds before its end from which a part leaves.
    fn leave(&self, s: &Showing) -> f64 {
        if s.part == Part::Final { ig_replay::program::FINAL_STILL } else { LEAVE }
    }

    /// Whoever it is about, with what it is under their name.
    fn plate(&self, ui: &mut Ui, game: &Game, s: &Showing, one: f32, away: f32) {
        let o = kit::over();
        let star = self.of(game, s.star);
        let under = match (s.part, game.side(s.star).team) {
            (Part::Final, _) => Some("Final kill".to_owned()),
            (Part::Winner, Some(team)) => Some(format!("Best of {}", team_name(team))),
            (Part::Play, _) => Some("Play of the game".to_owned()),
            (Part::Winner | Part::Intro, _) => star.and_then(|s| s.card.title.clone()),
        };
        let [admin, verified] = game.marks(s.star);
        let plate = Plate {
            name: game.name_of(s.star),
            color: star.map_or(CREAM, |s| s.color),
            card: star.map(|s| &s.card),
            marks: [admin, verified, false],
            count: matches!(s.part, Part::Final | Part::Winner).then(|| game.kills(s.star)),
            under: under.as_deref(),
            inks: [star.and_then(|s| s.card.ink()).map_or(o.text, |c| o.own(c)), o.text, o.dim],
            on_match: true,
            away,
        };
        plate.show(ui, row().round(0.3 * one).fill(o.panel), one);
    }

    /// Those who are about to be hit, in order. Whoever was is struck out.
    fn heads(&self, ui: &mut Ui, game: &Game, s: &Showing, age: f32, calm: bool) {
        row().gap(4.0).show(ui, |ui| {
            for (i, who) in s.targets.iter().take(HEADS).enumerate() {
                let hit = i < s.hit;
                let since = if i + 1 == s.hit { s.since as f32 } else { 9.0 };
                let comes = (age - 0.1 - i as f32 * 0.05) / if calm { 0.1 } else { 0.16 };
                let up = if calm { 0.0 } else { (1.0 - SLIDES.at(comes)) * 1.1 * HEAD };
                let shake = match hit && !calm {
                    true => swings(since / 0.24),
                    false => 0.0,
                };
                row().key(i).size(HEAD, HEAD - 2.0).clip().show(ui, |ui| {
                    let Some(star) = self.of(game, *who) else { return };
                    // (A hat may be as high as a head, and is never cut.)
                    let high = (HEAD - 5.0) / portrait::tall(&star.head);
                    let seen = if calm { comes.clamp(0.0, 1.0) } else { 1.0 } * if hit { 0.55 } else { 1.0 };
                    let el = block().cover().offset(shake, up).opacity(seen);
                    portrait::standing(ui, el, &star.head, high);
                    if hit {
                        let el = STRIKE.on(row().at(18.0, 24.0).size(40.0, 40.0), since, calm);
                        el.show(ui, |ui| _ = icon(CROSS, 40.0).show(ui));
                    }
                });
            }
        });
    }
}

/// Of a head that was hit, from side to side: `rc-shake`.
fn swings(share: f32) -> f32 {
    const STOPS: [(f32, f32); 6] = [(0.0, 0.0), (0.12, 6.0), (0.34, -4.0), (0.56, 3.0), (0.78, -1.0), (1.0, 0.0)];
    let Some(next) = STOPS.iter().position(|s| s.0 > share) else { return 0.0 };
    let (from, to) = (STOPS[next.max(1) - 1], STOPS[next.max(1)]);
    from.1 + (to.1 - from.1) * (share - from.0).max(0.0) / (to.0 - from.0)
}

fn over_clip(ui: &mut Ui, s: &Showing, settings: &Settings) {
    ui.canvas(block().cover().inert(), |p, size| {
        let dark = |a: f32| Color::BLACK.alpha(a);
        let (foot, top) = (size.y * 0.26, size.y * 0.24);
        let low = rect(0.0, size.y - foot, size.x, foot);
        p.gradient(low, Corners::SQUARE, 180.0, &[(0.0, dark(0.0)), (1.0, dark(0.34))]);
        p.gradient(rect(0.0, 0.0, size.x, top), Corners::SQUARE, 180.0, &[(0.0, dark(0.26)), (1.0, dark(0.0))]);
        if s.outside {
            return;
        }
        let c = vec2(size.x / 2.0, size.y / 2.0);
        if s.beat != Beat::Leave {
            crosshair(p, c, &settings.crosshair);
        }
        let since = s.since as f32;
        if s.hit > 0 && since < 0.42 {
            let (grow, seen) = (1.0 + 0.4 * (1.0 - super::come(since, 0.08)), (1.0 - since / 0.42).clamp(0.0, 1.0));
            let ink = if s.headshot { kit::YELLOW } else { BRIGHT };
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0_f32)] {
                let at = |d: f32| vec2(c.x + x * d * grow, c.y + y * d * grow);
                p.line(at(6.6), at(14.2), 2.6, ink.alpha(seen));
            }
        }
    });
    let Some(medal) = badge(s.chain, s.headshot).filter(|_| s.part == Part::Play && s.hit > 0 && s.since < 1.06) else {
        return;
    };
    let (since, calm) = (s.since as f32, settings.calm);
    let size = if medal.small() { 92.0 } else { 148.0 };
    let wide = || row().width(pct(100.0)).justify(Justify::Center).inert().opacity(left(since, 1.06));
    wide().at(0.0, 66.0).show(ui, |ui| {
        STAMP.on(row(), since, calm).show(ui, |ui| kit::image(ui, block().size(size, size), medal.badge()));
    });
    if !medal.small() {
        wide().at(0.0, 66.0 + size - 12.0).show(ui, |ui| {
            let (name, style) = kit::name_big(medal.words(), 54.0);
            let seen = ((since - 0.14) / 0.1).clamp(0.0, 1.0);
            let grow = if calm { 1.0 } else { 1.0 + 0.3 * (1.0 - EASE.at(seen)) };
            row().scale(grow).opacity(seen).show(ui, |ui| _ = on_match(&name, style, BRIGHT).show(ui));
        });
    }
}

fn skip(ui: &mut Ui, s: &Showing) {
    let o = kit::over();
    let el = row().height(46.0).pads(14.0, 0.0, 14.0, 0.0).gap(11.0).round(5.0).fill(o.panel).clip();
    el.align(Align::Center).show(ui, |ui| {
        kit::on_panel("Skip", kit::TEXT, o.text).show(ui);
        kit::cap_for(ui, What::Do(Does::Jump), "Space", 28.0);
        let left = (s.left / s.total.max(1e-3)).clamp(0.0, 1.0) as f32;
        block().inset(0.0, Len::Auto, Len::Auto, 0.0).width(pct(100.0 * left)).height(4.0).fill(o.text).leaf(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_in_is_there_in_the_end() {
        for comes in [STAMP, WORD, STRIKE] {
            assert!(comes.at(-1.0, false)[1] == 0.0 && comes.at(0.0, false)[0] > 1.4);
            assert_eq!((comes.at(comes.lasts, false), comes.at(9.0, false)), ([1.0, 1.0], [1.0, 1.0]));
            assert!((0..30).any(|i| comes.at(i as f32 * 0.01, false)[0] < 1.0), "a little too far first");
            assert_eq!([comes.at(0.0, true), comes.at(0.2, true)], [[1.0, 0.0], [1.0, 1.0]]);
        }
        assert_eq!([swings(0.0), swings(0.12), swings(1.0), swings(40.0)], [0.0, 6.0, 0.0, 0.0]);
    }
}
