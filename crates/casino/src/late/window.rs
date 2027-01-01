//! The Late Show in its window: a bet turns the reels, and when a show opens, the film somebody picks
//! goes out as a move. Whatever comes back is played; nothing is known before.

use aim_ui::prelude::*;
use ig_shell::kit::Tone;

use super::LateShow;
use super::feature::Phase;
use super::plan;
use super::posters;
use crate::book::tables;
use crate::frame::{self, Frame, Go, Part};
use crate::hall::{Cabinet, Hall};
use crate::wire::{Asked, Choice, Film, Game, No, Round};

const GAME: Game = Game::Double;
/// A film that was picked and not taken is sent again after so long: it stays that one.
const AGAIN: f32 = 1.2;
/// And so often in all. After that the server is asked where we are.
const TRIES: u32 = 4;
const FASTER: &str = "M2 4.500C2 2 4.500.800 6.600 2.200L22 13.500V4.500C22 2 24.500.800 26.600 2.200L43.500 15.800C45.700 17.500 45.700 20.500 43.500 22.200L26.600 35.800C24.500 37.200 22 36 22 33.500V24.500L6.600 35.800C4.500 37.200 2 36 2 33.500Z";

pub struct Window {
    scene: LateShow,
    busy: bool,
    /// The whole show, until the posters are there.
    film: Option<(Round, i64)>,
    last: Option<Film>,
    again: Option<f32>,
    /// How often it was refused.
    refused: u32,
}

impl Window {
    pub fn new() -> Window {
        Window { scene: LateShow::new(), busy: false, film: None, last: None, again: None, refused: 0 }
    }

    fn roll(&mut self, hall: &mut Hall, round: &Round, got: i64) {
        self.busy = true;
        hall.keep_bet(GAME, round.bet);
        self.scene.begin(plan::first(round, got));
    }

    fn showing(&self) -> bool {
        self.scene.phase() != Phase::Off
    }

    /// The film was picked here, or by the server, when nobody did.
    fn play(&mut self) {
        if matches!(self.scene.phase(), Phase::Pick | Phase::Starting)
            && let Some((round, got)) = self.film.take()
            && let Some(plan) = plan::show(&round, got)
        {
            self.scene.start(plan);
        }
    }

    fn pick(&mut self, hall: &mut Hall, f: Film) {
        if self.scene.phase() == Phase::Pick && hall.make(format!("film:{}", f.name())) {
            (self.last, self.refused) = (Some(f), 0);
            self.scene.pick(f);
        }
    }
}

/// The posters are painted; these only take the press. Returns which one is looked at, and which was
/// pressed.
fn posters(ui: &mut Ui) -> (Option<Film>, Option<Film>) {
    let (mut at, mut pressed) = (None, None);
    for f in Film::ALL {
        let r = posters::place(f);
        let el = block().at(r.x, r.y).size(r.w, r.h).quiet_focus().id(poster(f)).clickable();
        let r = el.leaf(ui);
        if r.hovered || r.focus_visible {
            at = Some(f);
        }
        if r.clicked {
            pressed = Some(f);
        }
    }
    (at, pressed)
}

fn poster(f: Film) -> Id {
    Id::global("casino poster").child(f.name())
}

impl Cabinet for Window {
    fn round(&mut self, hall: &mut Hall, round: &Round, got: i64) {
        if round.view.show.as_ref().is_none_or(|s| s.film.is_none()) {
            return self.roll(hall, round, got);
        }
        self.film = Some((round.clone(), got));
        self.play();
    }

    /// A show was open: the roll that opened it once more.
    fn back(&mut self, hall: &mut Hall, round: &Round) {
        self.roll(hall, round, 0);
    }

    fn no(&mut self, hall: &mut Hall, no: &No) {
        if !self.showing() {
            self.busy = false;
        } else if no.what == Asked::Move && self.last.is_some() {
            self.refused += 1;
            if self.refused < TRIES {
                self.again = Some(AGAIN);
            } else {
                hall.lost = true;
            }
        }
    }

    fn pot(&mut self, coins: i64) {
        self.scene.set_pot(coins);
    }

    fn step(&mut self, hall: &mut Hall, dt: f32) {
        if let Some(left) = &mut self.again {
            *left -= dt;
            if *left <= 0.0 {
                self.again = None;
                if let Some(f) = self.last {
                    hall.make(format!("film:{}", f.name()));
                }
            }
        }
        if hall.run(&mut self.scene, dt) {
            self.busy = false;
        }
        self.play();
    }

    fn view(&mut self, ui: &mut Ui, hall: &mut Hall) {
        let bets = tables().bets(GAME, Choice::default());
        let bet = hall.bet_of(GAME, bets);
        let why = hall.why(bet).filter(|_| !self.busy);
        let (phase, busy) = (self.scene.phase(), self.busy);
        let (showing, mut pressed) = (self.showing(), false);
        let (mut looked, mut picked) = (None, None);
        let calm = matches!(phase, Phase::Starting | Phase::Rolling);
        let frame = Frame { back: "late-show", why: why.as_deref(), calm };
        frame::show(ui, hall, &self.scene, frame, |ui, hall, part| match part {
            Part::Pick if phase == Phase::Pick => (looked, picked) = posters(ui),
            Part::Over if showing => {
                let all = block().at(0.0, 0.0).size(1440.0, 690.0).key("faster").clickable_only();
                pressed |= all.leaf(ui).clicked;
            }
            Part::Over | Part::Pick => {}
            Part::Desk if matches!(phase, Phase::Pick | Phase::Opening) => {}
            Part::Desk => {
                if let Some(bet) = frame::counter(ui, hall, "Bet", bet, bets, busy, true) {
                    hall.keep_bet(GAME, bet);
                }
            }
            Part::Go if phase == Phase::Pick => {}
            Part::Go if showing => {
                let go = Go { words: "", tone: Tone::Yellow, wide: 108.0, off: false, down: false };
                pressed |= frame::go_with(ui, go, faster);
            }
            Part::Go => {
                let down = hall.down();
                let off = (busy && !down) || why.is_some();
                pressed = frame::go(ui, Go { words: "Roll it", tone: Tone::Yellow, wide: 214.0, off, down });
            }
        });
        if pressed {
            self.go(hall);
        }
        if phase == Phase::Pick {
            self.scene.look(looked);
            if let Some(f) = picked {
                self.pick(hall, f);
            }
        }
    }

    fn go(&mut self, hall: &mut Hall) {
        if self.scene.phase() == Phase::Pick {
            return;
        }
        if self.showing() {
            self.scene.hurry();
        } else if !self.busy && hall.bet(GAME, Choice::default()) {
            self.busy = true;
            hall.press();
        }
    }

    /// At the posters only the arrows lead to one, so nobody who hurries picks a film without wanting to.
    fn key(&mut self, ui: &mut Ui, _hall: &mut Hall) {
        if self.scene.phase() != Phase::Pick {
            return;
        }
        for (key, f) in [(NamedKey::ArrowLeft, Film::Western), (NamedKey::ArrowRight, Film::Monster)] {
            if ui.shortcut(key) {
                ui.focus(poster(f));
            }
        }
    }

    #[cfg(test)]
    fn rests(&self) -> bool {
        !self.busy || self.scene.phase() == Phase::Pick
    }

    #[cfg(test)]
    fn shows(&self, round: &Round) {
        crate::reel::tests::stand(&self.scene.reels, round);
        if let Some(show) = round.view.show.as_ref().filter(|s| s.film.is_some()) {
            let got = crate::till::brought(round) - round.view.jackpot.unwrap_or(0);
            assert_eq!((self.scene.feature.total, self.scene.feature.stage.is_none()), (got, true), "{show:?}");
        }
    }
}

fn faster(ui: &mut Ui, ink: Color) {
    thread_local! {
        static ARROWS: Path = Path::svg(FASTER);
    }
    ui.canvas(block().size(46.0, 38.0).inert(), |g, _| {
        ARROWS.with(|a| g.path(a, Vec2::ZERO, Ink::Fill, ink));
    });
}
