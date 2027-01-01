//! The Top Shelf: what has to be earned before it can be bought. Everything stands there in full,
//! whoever looks; under it is what it wants, and how far one is. `live/TopShelf.tsx`.

use std::sync::{Arc, OnceLock};

use aim_ui::prelude::*;
use ig_desk::{Desk, Method, Trouble};
use ig_items::{Slot, count};
use ig_shell::kit::{self, Tone, symbols};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::bits::{Coins, Sure, buy_face, sure};
use crate::counter::same;
use crate::known::known;
use crate::thing::Thing;
use crate::tile::{Form, Looks, NOTE, PLUM_LIP, Plate, note, ware};
use crate::wall::{Laid, Wall};
use crate::wire::{SHELF, TopShelf};

/// What stands there, whoever looks: the part `shelf` of `content.json`.
#[derive(Clone, Debug, Deserialize)]
struct Want {
    id: String,
    price: u32,
    /// What is counted, and how much of it is needed.
    stat: String,
    goal: f64,
    how: String,
}

fn wants() -> &'static [Want] {
    static ALL: OnceLock<Vec<Want>> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| ig_items::all().part("shelf").expect("content.json has the Top Shelf"))
}

/// Whether this is one of them.
pub fn stands(id: &str) -> bool {
    wants().iter().any(|w| w.id == id)
}

pub struct Row {
    want: &'static Want,
    have: f64,
    own: bool,
    fresh: bool,
    thing: Thing,
    /// Under it: the price, or how far one is.
    far: String,
}

impl Row {
    fn earned(&self) -> bool {
        self.have >= self.want.goal
    }

    /// Just earned, then what can be bought, then the nearest; what one has stands last.
    fn rank(&self) -> u8 {
        match (self.own, self.earned(), self.fresh) {
            (true, ..) => 0,
            (_, false, _) => 1,
            (_, _, false) => 2,
            _ => 3,
        }
    }

    fn share(&self) -> f64 {
        self.have / self.want.goal
    }

    /// A gift has a row to itself, a gun lies across two places.
    fn form(&self) -> Form {
        if self.thing.slot() == Some(Slot::Finish) { Form::LONG } else { Form::SHELF }
    }
}

/// "0 of 1", "You are level 31", "34 of 60 min".
fn how_far(w: &Want, have: f64) -> String {
    match w.stat.as_str() {
        "level" | "levelOrMaster" => format!("You are level {have}"),
        // The lowest is 1, and stands last.
        "rankedTier" => match known().ranked.iter().rev().nth((have as usize).wrapping_sub(1)) {
            Some(rank) => format!("You are {}", rank.name),
            None => "Not ranked yet".into(),
        },
        "hillSeconds" => format!("{} of {} min", (have / 60.0).floor(), w.goal / 60.0),
        _ => format!("{} of {}", count(have as u64), count(w.goal as u64)),
    }
}

/// What a press on it asks for.
pub enum Act {
    Pick(String),
    Buy(String),
    Poor,
}

#[derive(Default)]
pub struct Shelf {
    from: Option<Arc<TopShelf>>,
    pub rows: Option<Vec<Row>>,
    pub trouble: Option<Trouble>,
    laid: Laid,
    /// What was new when the page was opened keeps its mark until it is left.
    told: bool,
}

impl Shelf {
    /// Once a frame on the page, whatever is shown of it.
    pub fn look(&mut self, desk: &mut Desk) {
        let seen = desk.get::<TopShelf>(SHELF);
        self.trouble = seen.trouble;
        if same(&seen.now, &self.from) {
            return;
        }
        self.from = seen.now;
        let Some(now) = &self.from else { return };
        let old = self.rows.take().unwrap_or_default();
        let was_new = |id: &str| old.iter().any(|o| o.want.id == id && o.fresh);
        let mut rows: Vec<Row> = now
            .list
            .iter()
            .filter_map(|r| {
                let want = wants().iter().find(|w| w.id == r.id)?;
                let thing = Thing { own: r.own, ..Thing::item(&r.id) };
                let far = how_far(want, r.have);
                Some(Row { want, have: r.have, own: r.own, fresh: r.fresh || was_new(&r.id), thing, far })
            })
            .collect();
        // What was just bought stays where it stood.
        let place = |r: &Row| old.iter().position(|o| o.want.id == r.want.id).unwrap_or(usize::MAX);
        rows.sort_by(|a, b| {
            place(a).cmp(&place(b)).then_with(|| {
                let by = b.rank().cmp(&a.rank()).then_with(|| b.share().total_cmp(&a.share()));
                by.then_with(|| a.want.price.cmp(&b.want.price))
            })
        });
        self.laid = laid_out(&rows);
        self.rows = Some(rows);
    }

    /// Something was earned and not looked at yet.
    pub fn news(&self) -> bool {
        self.rows.iter().flatten().any(|r| r.fresh && !r.own)
    }

    /// It is looked at: the server need not say so again.
    pub fn seen(&mut self, desk: &mut Desk) {
        if self.news() && !self.told {
            self.told = true;
            desk.send::<Value>(Method::Post, "/shelf/seen", &json!({}));
        }
    }

    pub fn thing(&self, id: &str) -> Option<&Thing> {
        self.rows.iter().flatten().map(|r| &r.thing).find(|t| t.id == id)
    }

    /// The shelf itself, in something that scrolls.
    pub fn show(
        &self,
        ui: &mut Ui,
        scroll: Id,
        you: &str,
        coins: u64,
        picked: Option<&str>,
        busy: bool,
    ) -> Option<Act> {
        let rows = self.rows.as_deref().unwrap_or_default();
        let id = |i: usize| Id::global(("top-shelf", &rows[i].want.id));
        let open = rows.iter().position(|r| picked == Some(r.want.id.as_str())).map(|i| (i, id(i)));
        let mut act = None;
        let wall = Wall { scroll, top: 8.0, laid: &self.laid, open };
        wall.show(ui, |ui, i, at| {
            let chosen = open.is_some_and(|(o, _)| o == i);
            act = one(ui, (id(i), at), &rows[i], self.laid.spots[i].w, you, coins, chosen, busy).or(act.take());
        });
        act
    }
}

/// Where each stands: guns take two places, gifts a row, and smaller things fill what is left.
fn laid_out(rows: &[Row]) -> Laid {
    const COLUMNS: usize = 4;
    let (cell, gap) = (184.0, 11.9);
    let mut taken: Vec<[bool; COLUMNS]> = Vec::new();
    let mut places = Vec::new();
    for r in rows {
        let span = match r.want.price {
            0 => COLUMNS,
            _ if r.form() == Form::LONG => 2,
            _ => 1,
        };
        let mut at = (0, 0);
        loop {
            if at.0 == taken.len() {
                taken.push([false; COLUMNS]);
            }
            let free = at.1 + span <= COLUMNS && !taken[at.0][at.1..at.1 + span].contains(&true);
            if free {
                break;
            }
            at = if at.1 + 1 == COLUMNS { (at.0 + 1, 0) } else { (at.0, at.1 + 1) };
        }
        taken[at.0][at.1..at.1 + span].fill(true);
        places.push((at, span, r.form().high));
    }
    let mut high = vec![0.0_f32; taken.len()];
    for ((row, _), _, h) in &places {
        high[*row] = high[*row].max(*h);
    }
    let top = |row: usize| high[..row].iter().sum::<f32>();
    let spots = places.iter().map(|((row, column), span, h)| {
        rect(*column as f32 * (cell + gap), top(*row), *span as f32 * (cell + gap) - gap, *h)
    });
    Laid { spots: spots.collect(), size: vec2(COLUMNS as f32 * (cell + gap) - gap, top(high.len())) }
}

#[expect(clippy::too_many_arguments)]
fn one(
    ui: &mut Ui,
    place: (Id, Vec2),
    r: &Row,
    wide: f32,
    you: &str,
    coins: u64,
    open: bool,
    busy: bool,
) -> Option<Act> {
    let price = r.want.price;
    let gift = price == 0;
    let mut looks = Looks::plain(&r.thing, Form { wide, ..r.form() }, open, you);
    looks.center = gift;
    if !open && !r.own && !r.earned() {
        let lip = looks.plate.lip;
        let dark = Plate::locked();
        looks.plate = Plate { lip: if lip == PLUM_LIP { dark.lip } else { lip }, ..dark };
    }
    let mut act = None;
    let tile = ware(ui, place, &r.thing, looks, |ui, plate| {
        if r.own {
            note(ui, |ui| {
                line("Yours", NOTE).color(plate.ink).show(ui);
                spring(ui);
                let (sym, ink) = if open { (2, plate.ink) } else { (0, kit::YELLOW) };
                icon(symbols::CHECK.0[sym], 15.0).color(ink).show(ui);
            });
        } else if !r.earned() {
            want(ui, r, plate, open);
        } else if !open || gift {
            note(ui, |ui| {
                if gift {
                    line(&r.want.how, NOTE).color(plate.ink).show(ui);
                } else {
                    Coins::on(price.into(), NOTE, plate.ink).show(ui);
                }
                if r.fresh && !gift {
                    spring(ui);
                    new(ui);
                }
            });
        }
        if open && r.earned() && !r.own {
            let poor = coins < price.into();
            let words = format!("Buy for {}?", count(price.into()));
            let tone = if poor { Tone::Plum } else { Tone::Yellow };
            let what = (if poor { "poor" } else { "buy" }, price);
            let s = Sure::on_tile(what, !gift && !poor, &words, tone, busy);
            let yes = sure(ui, place.0.child("buy"), s, |ui, cloth| {
                if gift {
                    line("Take it", kit::LABEL).color(cloth.ink).show(ui);
                } else {
                    buy_face(ui, cloth, price, true);
                }
            });
            if yes {
                act = Some(if poor { Act::Poor } else { Act::Buy(r.want.id.clone()) });
            }
        }
    });
    act.or_else(|| tile.clicked.then(|| Act::Pick(r.want.id.clone())))
}

/// What it wants, a bar, and the numbers once it is chosen.
fn want(ui: &mut Ui, r: &Row, plate: Plate, open: bool) {
    let center = r.want.price == 0;
    let around = col().gap(7.0).margin_top(6.0).align(if center { Align::Center } else { Align::Stretch });
    around.show(ui, |ui| {
        let style = TextStyle { line_height: 1.1, ..kit::TEXT };
        text(&r.want.how, style).color(plate.ink).show(ui);
        let share = r.share() as f32;
        ui.canvas(block().width(Len::Pct(100.0)).height(7.0), |p, size| {
            let r = size.to_rect();
            p.fill(r, Color::hex(0x241630).alpha(0.55));
            p.fill(rect(0.0, 0.0, r.w * share.clamp(0.0, 1.0), r.h), kit::YELLOW);
        });
        if open {
            let side = if center { Justify::Center } else { Justify::Between };
            row().wrap().gaps(8.0, 6.0).justify(side).margin_bottom(3.0).show(ui, |ui| {
                line(&r.far, kit::TEXT).color(plate.ink).show(ui);
                if r.want.price > 0 {
                    Coins::on(r.want.price.into(), kit::TEXT, plate.ink).show(ui);
                }
            });
        }
    });
}

/// "New", on yellow.
pub fn new(ui: &mut Ui) {
    let ink = kit::cloth(Tone::Yellow).ink;
    row().pads(7.0, 3.0, 7.0, 3.0).round(3.0).fill(kit::YELLOW).rigid().show(ui, |ui| {
        line("New", NOTE).color(ink).show(ui);
    });
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn shelf(list: Value) -> Shelf {
        let mut desk =
            Desk::pretend(HashMap::from([(SHELF.into(), json!({ "ok": true, "credits": 0, "list": list }))]));
        let mut s = Shelf::default();
        for _ in 0..50 {
            desk.step();
            s.look(&mut desk);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        s
    }

    #[test]
    fn what_was_just_earned_stands_first_and_what_is_ours_last() {
        let s = shelf(json!([
            { "id": "hat.colander", "have": 0 },
            { "id": "gun.pencil", "have": 1, "own": true },
            { "id": "hat.beehive", "have": 1e9, "fresh": true },
            { "id": "hat.nightcap", "have": 1e9 },
            { "id": "not.known.here", "have": 1 },
        ]));
        let ids: Vec<_> = s.rows.as_ref().unwrap().iter().map(|r| r.want.id.as_str()).collect();
        assert_eq!(ids, ["hat.beehive", "hat.nightcap", "hat.colander", "gun.pencil"]);
        assert!(s.news());
        // The gun takes two places, and the next row.
        let spots = &s.laid.spots;
        assert_eq!((spots[2].x.round(), spots[2].y), (392.0, 0.0));
        assert_eq!((spots[3].x, spots[3].y, spots[3].w.round()), (0.0, 238.0, 380.0));
    }

    #[test]
    fn how_far_one_is_depends_on_what_is_counted() {
        let want = |stat: &str, goal| Want { id: String::new(), price: 1, stat: stat.into(), goal, how: String::new() };
        assert_eq!(how_far(&want("level", 50.0), 31.0), "You are level 31");
        assert_eq!(how_far(&want("rankedTier", 5.0), 0.0), "Not ranked yet");
        assert_eq!(how_far(&want("rankedTier", 5.0), 3.0), "You are Gold");
        assert_eq!(how_far(&want("hillSeconds", 3600.0), 2075.0), "34 of 60 min");
        assert_eq!(how_far(&want("kills", 10000.0), 1234.0), "1,234 of 10,000");
        assert_eq!(wants().len(), 23);
    }
}
