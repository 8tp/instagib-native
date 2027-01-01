//! The trade window, over a Drive-in that goes on: what each of the two gives, our things below it, and
//! the last page. `screens/plaza/Trade.tsx`, its places from `trade.css`.

mod acts;
mod bag;
mod counter;
mod last;
mod look;

use std::collections::{HashMap, HashSet};

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::{Ask, Cx, kit};

use super::bits::Hands;
use super::data::Shelf;
use super::goods::{Good, Kind, lesser, worst};
use super::purse::Purse;
use crate::tables::tables;
use crate::talk::{Talk, Theirs};
use crate::wire::{Trade, Warning};

pub use look::{Warned, warns};

/// How high it all is, from the lower edge.
pub const HIGH: f32 = 315.0;

/// Which things lie on the shelf.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Part {
    #[default]
    All,
    Coins,
    /// What they would like.
    Wished,
    Of(Kind),
}

/// Somebody as the window shows them.
#[derive(Clone, Copy, Debug)]
pub struct Who<'a> {
    pub name: &'a str,
    pub looks: &'a Loadout,
}

#[derive(Debug)]
pub struct Window {
    /// Of the trade it is about.
    pub id: i64,
    hands: Hands,
    locked: bool,
    theirs: bool,
    part: Part,
    /// The pointer or the focus is on it, and since when.
    look: Option<(Good, f64)>,
    /// When they took Ready back.
    off: Option<f64>,
    purse: Purse,
    /// The number of coins as it is typed.
    typed: Option<String>,
    /// The phrases are up.
    saying: bool,
    shelves: [Shelf; 2],
    pull: bag::Pull,
}

/// What is asked about the offer over and over.
struct Offer<'a> {
    trade: &'a Trade,
    better: HashMap<String, Good>,
    tricks: Vec<&'a Warning>,
    /// Lies on the counter of one of them.
    inside: HashSet<&'a str>,
    /// Milliseconds until Ready counts.
    wait: f64,
}

impl Window {
    pub fn new(id: i64, now: f64) -> Window {
        Window {
            id,
            hands: Hands::fresh(now),
            locked: false,
            theirs: false,
            part: Part::All,
            look: None,
            off: None,
            purse: Purse::default(),
            typed: None,
            saying: false,
            shelves: [Shelf::default(), Shelf::default()],
            pull: bag::Pull::default(),
        }
    }

    /// What they do is heard, too: we may be looking at our own things.
    pub fn theirs(&mut self, what: Theirs, cx: &mut Cx) {
        if what == Theirs::Unready {
            self.off = Some(cx.now);
        }
        cx.sound(match what {
            Theirs::In => "equip",
            Theirs::Out | Theirs::Less => "uiError",
            Theirs::More | Theirs::Confirmed => "uiToggle",
            Theirs::Ready => "uiConfirm",
            Theirs::Unready => "uiBack",
        });
    }

    /// `ends`: neither Enter nor Space is down, nor a controller's button.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, talk: &mut Talk, (us, them): (Who, Who), ends: bool) {
        let Some(trade) = talk.trade.clone() else { return };
        self.agrees(talk);
        self.shelves[0].ours(cx.desk);
        self.shelves[1].theirs(cx.desk, &trade.with.name);
        if self.locked != trade.locked {
            // A new page: nothing on it takes a key that was already down. Back from there it begins
            // with our things.
            (self.locked, self.part, self.look) = (trade.locked, Part::All, None);
            self.hands = Hands::fresh(cx.now);
        }
        self.hands.keys(ui);
        self.keys(ui, cx, talk, &trade);
        if talk.trade.is_none() {
            return;
        }
        let room = kit::room(ui);
        let box_ = block().inset(0.0, Len::Auto, 0.0, 0.0).height(HIGH).id(Id::global("trade"));
        box_.show(ui, |ui| {
            ui.canvas(block().cover(), |p, size| {
                let shade = |at: f32, a: f32| (at, kit::SHADE.alpha(a));
                let dark = [shade(0.0, 0.0), shade(0.3, 0.62), shade(1.0, 0.9)];
                p.gradient(size.to_rect(), Corners::SQUARE, 180.0, &dark);
            });
            let inner = block().inset(room.edge, 0.0, room.edge, 0.0);
            inner.show(ui, |ui| {
                if trade.locked {
                    last::view(ui, cx, talk, &trade, (us, them), ends);
                } else {
                    self.offer(ui, cx, talk, &trade, (us, them));
                }
            });
        });
        self.hands.cover(ui);
    }

    fn keys(&mut self, ui: &mut Ui, cx: &mut Cx, talk: &mut Talk, trade: &Trade) {
        if self.saying && ui.take_key(|k| k.is(NamedKey::Escape)) {
            self.saying = false;
            return;
        }
        let writes = ui.typing();
        let number = ui.focused() == Some(counter::number_id());
        // (A pointer that only lies there is nobody.)
        if ui.is_used() {
            talk.awake();
        }
        // In the number Escape only leaves that.
        if !number && ui.take_key(|k| k.is(NamedKey::Escape) && !k.repeat) {
            cx.sound("uiBack");
            return if trade.locked { talk.ready(false) } else { talk.close() };
        }
        if trade.locked || writes && !number {
            return;
        }
        let plain = |k: &aim_ui::input::KeyPress, c: &str| k.letter(c) && !k.repeat && !k.command();
        // There are no letters in the number.
        if ui.take_key(|k| plain(k, "r")) {
            let some = some(talk, trade);
            if trade.you.ready || some && talk.until_ready() <= 0.0 && talk.mine.is_none() {
                cx.sound(if trade.you.ready { "uiBack" } else { "uiConfirm" });
                talk.ready(!trade.you.ready);
            }
        } else if ui.take_key(|k| plain(k, "c")) {
            (self.theirs, self.part) = (false, Part::Coins);
            ui.focus(counter::number_id());
        } else if !number {
            for (i, phrase) in tables().phrases.iter().enumerate() {
                let key = ["1", "2", "3", "4", "5", "6", "7", "8", "9"][i.min(8)];
                if ui.take_key(|k| plain(k, key)) {
                    self.saying = false;
                    cx.sound(if talk.say(&phrase.id) { "uiClick" } else { "uiError" });
                }
            }
        }
    }

    fn offer(&mut self, ui: &mut Ui, cx: &mut Cx, talk: &mut Talk, trade: &Trade, (us, them): (Who, Who)) {
        let mine: Vec<Good> = talk.half().0.iter().map(Good::of).collect();
        let their: Vec<Good> = trade.they.items.iter().map(Good::of).collect();
        let o = Offer {
            trade,
            better: lesser(trade),
            tricks: worst(&trade.warn)
                .into_iter()
                .filter(|w| matches!(w, Warning::Swapped { .. } | Warning::CoinsDown { .. }))
                .collect(),
            inside: mine.iter().chain(&their).map(|g| g.uid.as_str()).collect(),
            wait: 1000.0 * talk.until_ready(),
        };
        let waits = o.wait > 0.0;
        if waits {
            ui.keep_animating();
        }
        // They took something back: large, for as long as nobody can be ready.
        let out = waits && talk.mine.is_none() && (talk.fell || !talk.gone.is_empty());
        if !o.tricks.is_empty() && !out {
            warns(ui, &o.tricks, trade, us.name, Warned::Beside);
        }
        if out {
            let coins = talk.fell.then(|| (trade.they.coins_top.unwrap_or(0), trade.they.coins));
            look::out(ui, talk.gone.last().map(Good::of).as_ref(), coins, us.name);
        } else if let Some((good, since)) = &self.look {
            let small = !o.tricks.is_empty();
            look::look(ui, cx, good, *since, us.name, small);
        }
        let mut looked = None;
        let coins = talk.half().1;
        grid(&[Track::Fr(1.0); 2]).width(pct(100.0)).gap(12.0).height(139.0).show(ui, |ui| {
            let side = counter::Side {
                title: "You give",
                who: us,
                things: &mine,
                coins,
                was: None,
                fell: false,
                ready: trade.you.ready,
                taken: &[],
                fresh: &[],
                better: None,
                mine: true,
                you: us.name,
            };
            let did = side.show(ui, None, |ui| self.field(ui, cx, talk), &mut looked);
            if let Some(uid) = did.filter(|uid| talk.take(uid)) {
                cx.sound("uiBack");
                self.look = self.look.take().filter(|(g, _)| g.uid != uid);
            }
            let side = counter::Side {
                title: "You get",
                who: them,
                things: &their,
                coins: trade.they.coins,
                was: trade.they.coins_top,
                fell: talk.fell && waits,
                ready: trade.they.ready,
                taken: &trade.they.taken,
                fresh: &trade.they.fresh,
                better: Some(&o.better),
                mine: false,
                you: us.name,
            };
            side.show(ui, self.off, |_| {}, &mut looked);
        });
        self.bag(ui, cx, talk, &o, us, &mut looked);
        self.acts(ui, cx, talk, &o);
        // (Gone while it was looked at: then it is not, any more.)
        match (looked, &self.look) {
            (Some(g), Some((old, _))) if g.uid == old.uid => {}
            (Some(g), _) => {
                self.look = Some((g, cx.now));
                ui.again();
            }
            (None, Some(_)) => {
                self.look = None;
                ui.again();
            }
            _ => {}
        }
    }

    /// Puts one in, if there is room.
    fn put(&mut self, item: &ig_items::Instance, talk: &mut Talk, cx: &mut Cx) {
        if talk.put(item) {
            return cx.sound("equip");
        }
        cx.sound("uiError");
        let most = tables().most_things;
        if talk.half().0.len() >= most {
            cx.ask(Ask::Tell(format!("{most} things at most")));
        }
    }
}

/// Anything at all lies in it.
fn some(talk: &Talk, trade: &Trade) -> bool {
    let (items, coins) = talk.half();
    !items.is_empty() || !trade.they.items.is_empty() || coins + trade.they.coins > 0
}
