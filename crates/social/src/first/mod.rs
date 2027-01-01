//! The first visit: what to call us, our robot and its colour, a case, and off. Enter goes on, Escape
//! skips the rest. `src/screens/live/FirstVisit.tsx`, `src/screens/Welcome.tsx`.
//!
//! Somebody who only looks around leaves nothing behind: the guest is made when the case is opened,
//! or at "Yes, play" for a name to play under, and what is kept of them is said beside both.

mod ask;
mod case;
mod offer;

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket};
use ig_items::{Loadout, Look, Slot};
use ig_shell::kit;
use ig_shell::{Ask, Cx, Doll, Shown};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::account::says::{self, At};
use crate::known::{known, skin, skin_color};
use crate::parts::{self, flat, high_of, there};
use case::Case;
pub use offer::{Box, Offer};

const KEPT: &str = "welcome";
/// What the server has to offer by then is offered, in seconds.
const PATIENCE: f64 = 4.0;

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    seen: bool,
    /// The robot and the colour of somebody the server does not know, by their slots: they go along once
    /// it does. `src/economy/saved-look.ts`.
    #[serde(default)]
    looks: Vec<(String, String)>,
}

/// The server has just got to know them: what was chosen here before goes along.
pub fn bring_along(cx: &mut Cx) {
    let kept = cx.keep.read::<Kept>(KEPT);
    if kept.looks.is_empty() {
        return;
    }
    for (slot, id) in &kept.looks {
        wear(cx, slot, &format!("def:{id}"));
    }
    cx.keep.write(KEPT, &Kept { looks: Vec::new(), ..kept });
    cx.desk.refresh("/inventory");
    cx.ask(Ask::Loadout);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Name,
    Look,
    Case,
    Go,
}

/// How it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Play,
    WarmUp,
    Skip,
}

/// What waits for us being somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    Open,
    Go(End),
}

/// Becoming somebody, and putting on what was chosen.
enum Becoming {
    Guest(Ticket, Then),
    Dressing(Vec<Ticket>, Then),
}

#[derive(Default)]
pub struct First {
    /// It was here before, or nobody could remember that it was. None: not looked up yet.
    seen: Option<bool>,
    /// When it came up, in seconds.
    since: Option<f64>,
    /// They had a name when it began.
    named: bool,
    offer: Option<Offer>,
    at: usize,
    name: String,
    typed: String,
    wrong: Option<&'static str>,
    /// Could they have this name?
    asked: Option<Ticket>,
    /// They could, and the offer is still on its way.
    fits: bool,
    becoming: Option<Becoming>,
    /// Chosen here, or had before.
    looks: Loadout,
    picked: Vec<(Slot, String)>,
    case: Case,
    /// The step the cursor was last put for.
    shown: Option<Step>,
}

impl First {
    /// It is shown in place of Home.
    pub fn due(&mut self, cx: &mut Cx) -> bool {
        // Where nothing can be kept it would come every time.
        let seen = *self.seen.get_or_insert_with(|| cx.keep.0.is_none() || cx.keep.read::<Kept>(KEPT).seen);
        if seen {
            return false;
        }
        // Somebody with an account has been here, only not in this program.
        if cx.desk.me().signed_in() {
            if self.since.is_some() {
                self.leave(cx);
            }
            return false;
        }
        true
    }

    /// Never again.
    pub fn leave(&mut self, cx: &Cx) {
        let looks = self.picked.iter().map(|(slot, id)| (slot.name().to_owned(), id.clone())).collect();
        cx.keep.write(KEPT, &Kept { seen: true, looks });
        *self = First { seen: Some(true), ..First::default() };
    }

    fn steps(&self) -> Vec<Step> {
        let offer = self.offer.as_ref();
        let look = offer.is_some_and(|o| o.bodies.len() > 1 || o.colors.len() > 1);
        let case = offer.is_some_and(|o| o.case.is_some());
        let all = [(Step::Name, !self.named), (Step::Look, look), (Step::Case, case), (Step::Go, true)];
        all.into_iter().filter(|(_, there)| *there).map(|(step, _)| step).collect()
    }

    fn step(&self) -> Step {
        let steps = self.steps();
        steps[self.at.min(steps.len() - 1)]
    }

    fn next(&mut self) {
        self.at = (self.at + 1).min(self.steps().len() - 1);
    }

    fn known(cx: &Cx) -> bool {
        let me = cx.desk.me();
        me.guest || me.signed_in()
    }

    /// `offer`: what the server has for somebody new, once it has said so. `worn`: what we have on.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, offer: Option<Offer>, worn: &Loadout) -> Option<End> {
        kit::wear(&kit::MENU);
        let me = cx.desk.me();
        if !me.known && me.trouble.is_none() {
            parts::behind(ui);
            return None;
        }
        if self.since.is_none() {
            self.since = Some(cx.now);
            self.name = me.name().unwrap_or_default().to_owned();
            self.named = !self.name.is_empty();
            self.looks = worn.clone();
            let skins = known().skins();
            if !Self::known(cx) && !skins.is_empty() {
                // Nobody has no name to have a colour by: they are given one.
                let one = &skins[cx.clock as usize / 7 % skins.len()].id;
                self.pick(cx, Slot::Dye, one);
            }
        }
        if self.offer.is_none() {
            let late = self.since.is_some_and(|since| cx.now > since + PATIENCE);
            self.offer = offer.or_else(|| late.then(Offer::default));
            if self.offer.is_none() {
                ui.wake_at(ui.now() + 0.1);
            }
        }
        if let Some(end) = self.heard(cx) {
            return Some(end);
        }
        // Nothing to ask yet: their name is known and the rest is on its way.
        if self.named && self.offer.is_none() {
            parts::behind(ui);
            return None;
        }
        let step = self.step();
        let came = self.shown != Some(step);
        self.shown = Some(step);
        if step == Step::Case {
            return self.case(ui, cx);
        }
        parts::behind(ui);
        self.stand(ui, cx, step);
        self.ask(ui, cx, step, came)
    }

    /// The answers of the server to what we asked here.
    fn heard(&mut self, cx: &mut Cx) -> Option<End> {
        if let Some(said) = self.asked.and_then(|t| cx.desk.answer::<Value>(t)) {
            self.asked = None;
            // Without a server any name will do.
            let said = said.ok().and_then(|v| v["name"].as_str().map(str::to_owned));
            match said.as_deref() {
                Some("taken") => self.wrong = Some("Taken"),
                Some("not_allowed") => self.wrong = Some("Pick another name"),
                _ => self.fits = true,
            }
        }
        if self.fits && self.offer.is_some() {
            self.fits = false;
            self.next();
        }
        let then = match &mut self.becoming {
            None => return None,
            Some(Becoming::Guest(ticket, then)) => {
                let (said, then) = (cx.desk.answer::<Value>(*ticket)?, *then);
                self.becoming = None;
                match said {
                    Ok(_) => return self.dress(cx, then),
                    Err(why) => {
                        let (at, words) = says::sign_in(&why);
                        // It was fine at first and isn't now: back to it.
                        if at == At::Name {
                            (self.at, self.wrong) = (0, Some(words));
                            self.named = false;
                            self.typed = self.name.clone();
                            return None;
                        }
                        if then == Then::Open {
                            self.case.failed();
                            cx.sound("uiError");
                        }
                    }
                }
                then
            }
            Some(Becoming::Dressing(tickets, then)) => {
                tickets.retain(|t| cx.desk.answer::<Value>(*t).is_none());
                if !tickets.is_empty() {
                    return None;
                }
                let then = *then;
                self.becoming = None;
                cx.ask(Ask::Loadout);
                if then == Then::Open {
                    self.case.open(cx);
                }
                then
            }
        };
        match then {
            // Without a server they play all the same.
            Then::Go(end) => Some(end),
            Then::Open => None,
        }
    }

    /// From here on the server knows them.
    fn become_one(&mut self, cx: &mut Cx, then: Then) -> Option<End> {
        if self.becoming.is_some() {
            return None;
        }
        if Self::known(cx) || self.name.is_empty() {
            return self.dress(cx, then);
        }
        self.becoming = Some(Becoming::Guest(cx.desk.be_guest(&self.name), then));
        None
    }

    fn dress(&mut self, cx: &mut Cx, then: Then) -> Option<End> {
        let all = std::mem::take(&mut self.picked);
        let put = |(slot, id): (Slot, String)| wear(cx, slot.name(), &format!("def:{id}"));
        self.becoming = Some(Becoming::Dressing(all.into_iter().map(put).collect(), then));
        // Nothing to put on, and nothing to wait for.
        self.heard(cx)
    }

    /// At once here, and on the server as soon as there is somebody.
    fn pick(&mut self, cx: &mut Cx, slot: Slot, id: &str) {
        self.looks.set(slot, Some(Look { id: id.into(), ..Look::default() }));
        self.picked.retain(|(s, _)| *s != slot);
        if Self::known(cx) {
            wear(cx, slot.name(), &format!("def:{id}"));
        } else {
            self.picked.push((slot, id.into()));
        }
    }

    fn who(&self) -> &str {
        if self.name.is_empty() { "Guest" } else { &self.name }
    }

    fn body(&self) -> &str {
        self.looks.id(Slot::Body)
    }

    /// Our robot at the left, which shows every choice at once.
    fn stand(&self, ui: &mut Ui, cx: &mut Cx, step: Step) {
        let at = kit::room(ui);
        let (middle, high, foot) = (at.w / 2.0 - 390.0, 560.0, 42.0);
        let skin = skin(self.who(), &self.looks);
        if crate::DOLLS {
            let what = Shown::Robot { looks: self.looks.clone(), skin, doing: None };
            let place = rect(middle - high / 2.0, at.h - foot - high, high, high);
            cx.dolls.push(Doll { at: place, what, turn: 0.0, near: 1.0 });
        } else {
            let picture = robot(self.body(), skin);
            if there(ui, &picture) {
                let wide = high / high_of(ui, &picture, 1.0);
                // Its gun reaches out to the left.
                let el = block().at(middle - 0.72 * wide, at.h - foot - high).size(wide, high);
                flat(ui, el, &picture);
            }
        }
        if step != Step::Name && !self.name.is_empty() {
            row().at(middle - 250.0, 96.0).width(500.0).center().show(ui, |ui| {
                kit::on_picture(&self.name, kit::GROUP).show(ui);
            });
        }
    }
}

fn wear(cx: &mut Cx, slot: &str, token: &str) -> Ticket {
    cx.desk.send::<Value>(Method::Post, "/inventory/equip", &json!({ "slot": slot, "uid": token }))
}

/// The picture of a free robot in one of the ten colours: `tools/pictures.mjs`.
fn robot(body: &str, skin: usize) -> String {
    format!("people/{body}-{:06x}", skin_color(skin).to_hex())
}

/// Two short words and a number: free almost every time.
fn throw(dice: u64) -> String {
    let [first, second] = known().dice();
    // Every throw another one, though the clock has hardly moved.
    let mut n = dice.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut one = |of: usize| {
        n = (n ^ (n >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        (n >> 33) as usize % of.max(1)
    };
    let word = |all: &[String], i: usize| all.get(i).cloned().unwrap_or_default();
    format!("{}_{}{}", word(first, one(first.len())), word(second, one(second.len())), 10 + one(90))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::known::{Body, Skin};

    #[test]
    fn only_what_there_is_to_choose_is_asked() {
        let skins: &'static [Skin] = known().skins();
        let bodies: Vec<&'static Body> = known().bodies().iter().collect();
        let all = Offer { case: Some(offer::Box::default()), bodies: bodies.clone(), colors: skins.iter().collect() };
        let first = |named, offer| First { named, offer, ..First::default() }.steps();
        assert_eq!(first(false, None), [Step::Name, Step::Go], "no server");
        assert_eq!(first(false, Some(all)), [Step::Name, Step::Look, Step::Case, Step::Go]);
        let one = Offer { bodies: bodies[..1].to_vec(), ..Offer::default() };
        assert_eq!(first(true, Some(one)), [Step::Go], "a guest with a name, and nothing to choose from");
    }

    #[test]
    fn the_dice_throw_names_one_can_have() {
        let all: Vec<String> = (0..500).map(throw).collect();
        assert!(all.iter().all(|n| says::name_fits(n) && n.contains('_')), "{all:?}");
        let different: std::collections::HashSet<&String> = all.iter().collect();
        assert!(different.len() > 480, "{}", different.len());
    }
}
