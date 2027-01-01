//! What there is to put in: our things, or theirs to say "I'd like this". Small symbols for the kinds;
//! the shelf goes along with the wheel, the mouse and the arrow keys. `screens/plaza/Bag.tsx`.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, Symbol, place, slab, symbols};

use super::{Offer, Part, Who, Window};
use crate::pages::bits::{COIN, coins, dot};
use crate::pages::goods::{Good, KINDS, Pile};
use crate::pages::purse::{BIG, STEP, wheel, why};
use crate::pages::stand::{Form, Mark, Stand, State};
use crate::pages::track::track;
use crate::talk::Talk;

/// No more than that: nothing to sort.
const FEW: usize = 8;
/// Until then it is a press and no pull.
const FAR: f32 = 6.0;
/// How fast a pulled shelf comes to rest, per second.
const SLOW: f32 = 4.5;

/// The shelf taken with the mouse.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pull {
    /// Where the pointer was last, and when, while the button is down.
    at: Option<(f32, f64)>,
    pulled: bool,
    speed: f32,
}

/// What a press on a pile means.
enum Does {
    Put(Box<ig_items::Instance>),
    Take(String),
    Wish(String),
    No,
}

fn of(pile: &Pile, here: Part, asked: impl Fn(&Pile) -> bool) -> bool {
    match here {
        Part::All | Part::Coins => true,
        Part::Wished => asked(pile),
        Part::Of(kind) => pile.good.kind == kind,
    }
}

impl Window {
    pub(super) fn bag(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        talk: &mut Talk,
        o: &Offer,
        us: Who,
        looked: &mut Option<Good>,
    ) {
        let mine = !self.theirs;
        let wished = if mine { &o.trade.you.wished } else { &o.trade.they.wished };
        // (A press in here may turn to the other one's.)
        let whose = usize::from(self.theirs);
        let piles = self.shelves[whose].piles.take();
        let all = piles.as_deref().unwrap_or(&[]);
        let asked = |p: &Pile| p.copies.iter().any(|c| wished.contains(&c.uid) && !o.inside.contains(c.uid.as_str()));
        let mut tabs: Vec<(Part, Option<Symbol>, bool)> = vec![(Part::All, Some(symbols::LOCKER), false)];
        if mine {
            tabs.push((Part::Coins, None, false));
            if all.iter().any(asked) {
                tabs.push((Part::Wished, Some(symbols::HEART), self.part != Part::Wished));
            }
        }
        if all.len() > FEW {
            let some = KINDS.iter().filter(|k| all.iter().any(|p| p.good.kind == k.0));
            tabs.extend(some.map(|k| (Part::Of(k.0), Some(k.1), false)));
        }
        let here = if tabs.iter().any(|t| t.0 == self.part) { self.part } else { Part::All };

        let mut does = None;
        let el = col().inset(0.0, Len::Auto, 246.0, 18.0).height(156.0).pads(10.0, 8.0, 10.0, 0.0).round(8.0);
        el.fill(crate::pages::known::INK.alpha(0.55)).show(ui, |ui| {
            row().height(35.0).justify(Justify::Between).gap(24.0).show(ui, |ui| {
                row().gap(7.0).show(ui, |ui| {
                    let new = self.theirs && !o.trade.you.wished.is_empty();
                    let name = o.trade.with.name.as_str();
                    let mut ids = [Id::global("whose"); 2];
                    for (theirs, label, new) in [(false, "Yours", new), (true, name, false)] {
                        let one = slab("").key(theirs).chosen(self.theirs == theirs).small().center().pad(13.0);
                        let one = one.min_height(35.0).min_width(96.0).max_width(210.0);
                        let r = one.holding(ui, |ui, cloth| {
                            line(label, kit::LABEL).color(cloth.ink).min_width(0.0).show(ui);
                            if new {
                                dot(ui);
                            }
                        });
                        ids[usize::from(theirs)] = r.id;
                        if r.clicked {
                            (self.theirs, self.part) = (theirs, Part::All);
                            cx.sound("tabSwitch");
                        }
                    }
                    if let Some(to) = place::tabs(ui, Some(usize::from(self.theirs)), &ids, false) {
                        (self.theirs, self.part) = (to == 1, Part::All);
                        cx.sound("tabSwitch");
                    }
                });
                if tabs.len() < 2 {
                    return;
                }
                row().gap(7.0).show(ui, |ui| {
                    let mut ids = Vec::with_capacity(tabs.len());
                    for (part, symbol, new) in &tabs {
                        let one = slab("").key(part).chosen(here == *part).small().center().pad(0.0);
                        let r = one.min_height(35.0).width(45.0).holding(ui, |ui, cloth| {
                            match symbol {
                                Some(s) => kit::sym(ui, *s, 23.0, cloth),
                                None => _ = icon(COIN, 23.0).show(ui),
                            }
                            if *new {
                                dot(ui);
                            }
                        });
                        ids.push(r.id);
                        if r.clicked {
                            self.part = *part;
                            cx.sound("tabSwitch");
                        }
                    }
                    let chosen = tabs.iter().position(|t| t.0 == here);
                    if let Some(to) = place::tabs(ui, chosen, &ids, false) {
                        self.part = tabs[to].0;
                        cx.sound("tabSwitch");
                    }
                });
            });
            place::content();
            if here == Part::Coins {
                return self.tray(ui, cx, talk);
            }
            let id = Id::global(("shelf", self.theirs, here));
            let most = ui.scroll_state(id);
            let (before, after) = (most.offset.x.min(6.0), (most.max.x - most.offset.x).clamp(0.0, 34.0));
            let shelf = row().id(id).height(113.0).margin_x(-4.0).scroll_x().fade_edges(before, 0.0, after, 0.0);
            let shelf = shelf.pads(6.0, 13.0, 26.0, 14.0).gap(6.0).align(Align::Start);
            let mut held = false;
            let between = shelf.draggable().show(ui, |ui| {
                let shown = all.iter().filter(|p| of(p, here, asked));
                let mut none = piles.is_some();
                for p in shown {
                    none = false;
                    let (r, what) = pile(ui, p, o, wished, mine, us.name);
                    if r.hovered || r.focus_visible {
                        *looked = Some(p.good.clone());
                    }
                    held |= r.drag.is_some_and(|d| !d.ended);
                    if r.clicked && !self.pull.pulled {
                        does = Some(what);
                    }
                }
                if none {
                    row().width(pct(100.0)).height(86.0).center().show(ui, |ui| {
                        line("Nothing to trade", kit::LABEL).color(crate::pages::known::OFF_INK).show(ui);
                    });
                }
            });
            held |= between.drag.is_some_and(|d| !d.ended);
            self.drag(ui, id, held);
        });
        self.shelves[whose].piles = piles;
        match does {
            Some(Does::Put(item)) => self.put(&item, talk, cx),
            Some(Does::Take(uid)) => {
                if talk.take(&uid) {
                    cx.sound("uiBack");
                }
            }
            Some(Does::Wish(uid)) => {
                cx.sound("uiToggle");
                talk.wish(&uid);
            }
            Some(Does::No) => cx.sound("uiError"),
            None => {}
        }
    }

    /// Taken anywhere and pulled, it goes along with the mouse; let go while it moves, and it runs on a
    /// little. `screens/plaza/use-drag.ts`.
    fn drag(&mut self, ui: &mut Ui, shelf: Id, held: bool) {
        let (now, scale) = (ui.now(), ui.scale());
        let pull = &mut self.pull;
        let Some(x) = ui.pointer_px().map(|p| p.x / scale).filter(|_| held) else {
            // (The press that ends a pull was none: it is forgotten only now, a step later.)
            let last = std::mem::take(pull);
            if last.pulled && !ui.reduced_motion() {
                let s = ui.scroll_state(shelf);
                let to = (s.offset.x + last.speed / SLOW).clamp(0.0, s.max.x);
                ui.scroll_to(shelf, vec2(to, 0.0), true);
            }
            return;
        };
        let Some((from, since)) = pull.at else {
            *pull = Pull { at: Some((x, now)), ..Pull::default() };
            return;
        };
        let by = from - x;
        if !pull.pulled && by.abs() < FAR || by == 0.0 {
            return;
        }
        if pull.pulled {
            let dt = (now - since).max(1e-3) as f32;
            pull.speed += (by / dt - pull.speed) * (1.0 - (-dt * 25.0).exp());
        }
        (pull.pulled, pull.at) = (true, Some((x, now)));
        let s = ui.scroll_state(shelf);
        ui.scroll_to(shelf, vec2((s.offset.x + by).clamp(0.0, s.max.x), 0.0), false);
    }

    /// Coins, set with anything: pull the track, press a step, turn the wheel, hold an arrow.
    fn tray(&mut self, ui: &mut Ui, cx: &mut Cx, talk: &mut Talk) {
        let (now, (most, by_day)) = (talk.half().1, talk.most());
        let top = ((most + STEP - 1) / STEP * STEP).max(STEP);
        let full = now >= most;
        let (mut by, mut to) = (0, None);
        let step = |ui: &mut Ui, label: &str, symbol: Option<Symbol>, off: bool| {
            let mut one = slab(label).key(label).small().center().off(off).style(kit::CONTROL);
            if let Some(s) = symbol {
                one = one.sym(s);
            }
            let one = if symbol.is_some() { one.pad(14.0) } else { one };
            one.min_height(52.0).min_width(58.0).show(ui).clicked
        };
        let turned = wheel(ui, block().height(113.0), Id::global("tray"), |ui| {
            let all = row().cover().gap(14.0).pad_x(8.0).align(Align::Center);
            all.show(ui, |ui| {
                if step(ui, "", Some(symbols::MINUS), now == 0) {
                    by -= STEP;
                }
                col().expand(1.0).min_width(0.0).gap(4.0).show(ui, |ui| {
                    let id = Id::global("coins we give, pulled");
                    if let Some(v) = track(ui, id, now.min(top), top, STEP, most == 0) {
                        to = Some(v.min(most));
                    }
                    let ink = if full { kit::YELLOW } else { kit::CREAM };
                    row().justify(Justify::Between).show(ui, |ui| {
                        line("0", kit::LABEL).color(ink).show(ui);
                        row().gap(10.5).align(Align::Center).show(ui, |ui| {
                            line(why(by_day), kit::LABEL).color(ink).show(ui);
                            coins(ui, most, kit::LABEL, ink, false);
                        });
                    });
                });
                ui.scope("more", |ui| {
                    if step(ui, "", Some(symbols::PLUS), full) {
                        by += STEP;
                    }
                });
                for (n, label) in [(BIG, "+100"), (500, "+500")] {
                    if step(ui, label, None, full) {
                        by += n;
                    }
                }
                if step(ui, "All", None, full) {
                    to = Some(most);
                }
            });
        });
        by += turned;
        if let Some(to) = to {
            self.typed = None;
            self.purse.set(talk, to, cx);
        } else if by != 0 {
            self.typed = None;
            self.purse.add(talk, by, cx);
        }
    }
}

fn pile(ui: &mut Ui, p: &Pile, o: &Offer, wished: &[String], mine: bool, you: &str) -> (Response, Does) {
    let inside = |uid: &str| o.inside.contains(uid);
    let out: Vec<&ig_items::Instance> = p.copies.iter().filter(|c| !inside(&c.uid)).collect();
    let last = p.copies.iter().rfind(|c| inside(&c.uid));
    let asks = |uid: &String| wished.contains(uid);
    let wish = p.copies.iter().find(|c| asks(&c.uid));
    let on = if mine { out.is_empty() } else { wish.is_some() };
    let would = mine && !on && out.iter().any(|c| asks(&c.uid));
    // It lies there already.
    let there = !mine && out.is_empty();
    let id = Id::global(("shelf", mine, &p.key));
    let mark = match () {
        () if mine && on => Mark::Check,
        () if would => Mark::Wish,
        () if !mine && on => Mark::Heart,
        () if there => Mark::Check,
        () => Mark::None,
    };
    let state = if there { State::In } else { State::Plain };
    let new = Stand::new(id, &p.good, Form::SHELF, you);
    let one = Stand { count: out.len(), paper: on, mark, state, press: true, pull: true, ..new };
    let mut r = None;
    ui.scope(&p.key, |ui| r = Some(one.show(ui)));
    let does = match () {
        () if there => Does::No,
        () if !mine => Does::Wish(wish.or(out.first().copied()).map(|c| c.uid.clone()).unwrap_or_default()),
        () if on => Does::Take(last.map(|c| c.uid.clone()).unwrap_or_default()),
        // The one they would like, if they said which.
        () => match out.iter().find(|c| asks(&c.uid)).or(out.first()) {
            Some(c) => Does::Put(Box::new((*c).clone())),
            None => Does::No,
        },
    };
    (r.expect("it was built"), does)
}
