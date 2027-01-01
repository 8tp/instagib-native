//! Blackjack at the diner's counter. The cook deals out of a napkin box; the bet lies there as
//! bottle caps. What is dealt comes from outside, card by card.

mod draw;
mod layout;
mod plan;
mod window;

use aim_ui::prelude::*;

use self::layout::{SHOE, THEIRS, YOURS};
pub use self::window::Window;
use crate::bits::{Burst, UP};
use crate::scene::{Base, Scene};
use crate::spring::{Spring, clamp01, lerp, soon};
use crate::wire::Card;

/// The cook's, yours, and your second one after a split.
type HandNo = usize;
const COOK: HandNo = 0;

/// Until a card lies where it belongs.
const FLY: f32 = 0.34;
/// From the middle to each hand of two.
const SPLIT: f32 = 134.0;
const WON: &str = "WON";

struct Lying {
    hand: HandNo,
    card: Card,
    hidden: bool,
    t: f32,
    flip: f32,
    rot: f32,
    /// None until it has a place.
    at: Option<Vec2>,
    /// Since it left the counter.
    off: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pose {
    #[default]
    Idle,
    Deal,
    Win,
    Happy,
}

struct Stamp {
    hand: HandNo,
    word: &'static str,
    s: Spring,
}

struct Won {
    t: f32,
    to: i64,
    now: i64,
    word: &'static str,
    s: Spring,
}

pub struct Diner {
    base: Base<Diner>,
    cards: Vec<Lying>,
    pose: (Pose, f32),
    nod: Spring,
    /// What a hand counts, on a slip that pops up.
    slips: [(String, Spring); 3],
    stamps: Vec<Stamp>,
    /// What lies on each hand, and what was bet at first.
    bets: [i64; 3],
    one: i64,
    /// The hand that is played. 0: none.
    turn: HandNo,
    two: bool,
    drop: Spring,
    won: Option<Won>,
    /// Everything lies there, and it is somebody's turn.
    ready: bool,
}

impl Diner {
    pub fn new() -> Diner {
        Diner {
            base: Base::default(),
            cards: Vec::new(),
            pose: (Pose::Idle, 0.0),
            nod: Spring::new(0.0, 3.6, 0.32),
            slips: std::array::from_fn(|_| (String::new(), Spring::new(0.0, 4.6, 0.4))),
            stamps: Vec::new(),
            bets: [0; 3],
            one: 0,
            turn: 1,
            two: false,
            drop: Spring::new(0.0, 5.0, 0.35),
            won: None,
            ready: false,
        }
    }

    fn count(&self, hand: HandNo) -> usize {
        self.cards.iter().filter(|c| c.hand == hand && c.off.is_none()).count()
    }

    /// A new round: what lay there slides off the counter.
    fn clear(&mut self, bet: i64) {
        for c in &mut self.cards {
            c.off.get_or_insert(0.0);
        }
        for (words, s) in &mut self.slips {
            words.clear();
            s.snap(0.0);
        }
        self.won = None;
        self.stamps.clear();
        (self.two, self.turn) = (false, 1);
        (self.one, self.bets) = (bet, [0, bet, 0]);
        if self.pose.0 == Pose::Happy {
            self.pose = (Pose::Idle, 0.0);
        }
        self.caps();
    }

    /// The bet falls on the counter.
    fn caps(&mut self) {
        self.drop.x = -60.0;
        self.base.cue("cap");
    }

    fn deal(&mut self, hand: HandNo, card: Card, hidden: bool) {
        let rot = self.base.bits.rnd(-0.045, 0.045);
        let at = Some(vec2(SHOE.x - 30.0, SHOE.y - 46.0));
        self.cards.push(Lying { hand, card, hidden, t: 0.0, flip: 0.0, rot, at, off: None });
        self.pose = (Pose::Deal, 0.32);
        self.nod.kick(12.0);
        self.base.cue("deal");
    }

    /// The cook's second card, now that it may be known.
    fn show(&mut self, card: Card) {
        for c in self.cards.iter_mut().filter(|c| c.hidden) {
            (c.card, c.hidden) = (card, false);
        }
        self.base.cue("flip");
    }

    /// Two of a kind: the second one goes over, and as much again lies on it.
    fn parts(&mut self) {
        let Some(c) = self.cards.iter_mut().filter(|c| c.hand == 1 && c.off.is_none()).nth(1) else { return };
        c.hand = 2;
        self.two = true;
        self.bets = [0, self.one, self.one];
        self.slips[1].1.snap(0.0);
        self.caps();
    }

    /// Straight to how it stood, for a round that was open already.
    fn lay(&mut self, hand: HandNo, card: Card, hidden: bool) {
        let rot = self.base.bits.rnd(-0.045, 0.045);
        let flip = if hidden { 0.0 } else { 1.0 };
        self.cards.push(Lying { hand, card, hidden, t: 9.0, flip, rot, at: None, off: None });
        self.two |= hand == 2;
    }

    fn say(&mut self, hand: HandNo, total: String) {
        let (words, s) = &mut self.slips[hand];
        if *words != total {
            *words = total;
            s.to = 1.0;
            s.kick(5.0);
        }
    }

    fn lies(&mut self, hand: HandNo, bet: i64) {
        if self.bets[hand] != bet {
            self.bets[hand] = bet;
            self.caps();
        }
    }

    fn stamp(&mut self, hand: HandNo, word: &'static str) {
        self.stamps.push(Stamp { hand, word, s: Spring::on(0.0, 1.0, 5.0, 0.4) });
        if word == "BUST" {
            self.base.cue("over");
        }
    }

    fn lose(&mut self) {
        self.turn = 0;
        self.pose = (Pose::Win, 0.7);
        self.base.cue("nothing");
        self.nod.kick(-16.0);
    }

    fn even(&mut self, got: i64) {
        self.turn = 0;
        self.base.cue("back");
        self.base.paid += got;
    }

    fn win(&mut self, got: i64, word: &'static str, step: f32) {
        self.turn = 0;
        self.won = Some(Won { t: 0.0, to: got, now: 0, word, s: Spring::on(0.0, 1.0, 4.0, 0.4) });
        self.pose = (Pose::Happy, 9.0);
        self.base.shove(0.0, 50.0);
        self.base.punch(16.0);
        self.base.cue_at("win", step);
        self.base.bits.burst(Burst {
            n: 40.0,
            x: YOURS.x,
            y: YOURS.y,
            spread: 120.0,
            speed: (160.0, 620.0),
            angle: UP,
            cone: 1.3,
            colors: &[0xFFC71F, 0xFFF1C4, 0xFF5A34, 0x4FD0C4],
            size: (4.0, 9.0),
            life: (0.7, 1.4),
            g: 760.0,
            drag: 1.0,
            ..Burst::default()
        });
    }

    fn middle(&self, hand: HandNo) -> Vec2 {
        match hand {
            COOK => THEIRS,
            1 if self.two => YOURS - vec2(SPLIT, 0.0),
            _ if self.two => YOURS + vec2(SPLIT, 0.0),
            _ => YOURS,
        }
    }

    fn gap(&self, hand: HandNo, n: usize) -> f32 {
        match n {
            _ if self.two && hand != COOK => [84.0, 84.0, 70.0, 50.0, 40.0, 34.0][n.min(5)],
            0..=4 => 84.0,
            5..=6 => 62.0,
            _ => 50.0,
        }
    }

    /// Where the `i`th card lies. Those that go are a hand of their own.
    fn spot(&self, i: usize) -> Vec2 {
        let c = &self.cards[i];
        let same = |k: &Lying| k.hand == c.hand && k.off.is_none() == c.off.is_none();
        let at = self.cards[..i].iter().filter(|k| same(k)).count();
        let n = self.cards.iter().filter(|k| same(k)).count();
        let from = at as f32 - (n as f32 - 1.0) / 2.0;
        self.middle(c.hand) + vec2(from * self.gap(c.hand, n), (at % 2) as f32 * 3.0)
    }
}

impl Scene for Diner {
    fn base(&mut self) -> &mut Base<Diner> {
        &mut self.base
    }

    fn now(&self) -> &Base<Diner> {
        &self.base
    }

    fn moved(&mut self, dt: f32) {
        self.nod.step(dt);
        self.drop.step(dt);
        for (_, s) in &mut self.slips {
            s.step(dt);
        }
        for k in &mut self.stamps {
            k.s.step(dt);
        }
        self.cards.retain_mut(|c| {
            c.off = c.off.map(|t| t + dt);
            c.off.is_none_or(|t| t < 0.3)
        });
        if self.pose.1 > 0.0 {
            self.pose.1 -= dt;
            if self.pose.1 <= 0.0 {
                self.pose = (Pose::Idle, 0.0);
            }
        }
        for i in 0..self.cards.len() {
            let to = self.spot(i);
            let c = &mut self.cards[i];
            let was = c.t;
            c.t += dt;
            // Where it lies moves when others come; the way there is flown once.
            let k = if c.t < FLY { 1.0 } else { soon(14.0, dt) };
            c.at = Some(c.at.map_or(to, |at| vec2(lerp(at.x, to.x, k), lerp(at.y, to.y, k))));
            if !c.hidden && c.t > FLY * 0.55 {
                c.flip = (c.flip + dt / 0.2).min(1.0);
            }
            if was < FLY && c.t >= FLY {
                self.base.cue_at("card", c.hand as f32);
                self.base.shove(0.0, 12.0);
            }
        }
        if let Some(w) = &mut self.won {
            w.t += dt;
            w.s.step(dt);
            let v = (w.to as f32 * clamp01((w.t - 0.1) / 0.5)).round() as i64;
            if v != w.now {
                self.base.paid += v - w.now;
                w.now = v;
                self.base.cue("tick");
            }
        }
    }

    fn draw(&self, g: &mut Painter) {
        self.paint(g);
    }
}

#[cfg(test)]
impl Diner {
    fn shows(&self, round: &crate::wire::Round) {
        use crate::rules::blackjack::total;
        use crate::wire::End;
        let lie = |hand: HandNo| -> Vec<Card> {
            let here = self.cards.iter().filter(|c| c.hand == hand && c.off.is_none());
            here.filter(|c| !c.hidden).map(|c| c.card).collect()
        };
        let (house, hands) = (round.view.house.as_ref().unwrap(), round.view.hands.as_ref().unwrap());
        assert_eq!(&lie(COOK), house);
        assert_eq!(self.cards.iter().any(|c| c.hidden && c.off.is_none()), !round.done);
        assert!(self.cards.iter().all(|c| c.hidden || c.flip == 1.0));
        for (i, h) in hands.iter().enumerate() {
            assert_eq!(lie(i + 1), h.cards);
            assert_eq!(self.bets[i + 1], h.bet);
            let said = self.slips[i + 1].0.rsplit('/').next().unwrap();
            assert_eq!(said, total(&h.cards).0.to_string());
            let stamp = self.stamps.iter().find(|k| k.hand == i + 1).map(|k| k.word);
            match h.end {
                None => assert_eq!(stamp, None),
                Some(End::Even) => assert_eq!(stamp, Some("EVEN")),
                Some(End::Lost) => assert!(matches!(stamp, Some("BUST" | "LOST"))),
                // One hand that has won says it with the sum.
                Some(_) => assert_eq!(stamp, (hands.len() > 1).then_some(WON)),
            }
        }
        assert_eq!(self.two, hands.len() > 1);
        assert_eq!(self.turn as i64, if round.done { 0 } else { round.view.at.unwrap() + 1 });
    }
}
