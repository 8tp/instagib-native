//! One of the people in a list: their head, their name, what they do, and what can be done.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, CONTROL, CREAM, MID, Slab, Symbol, TEXT, Tone, slab, symbols};

use super::list::{Act, Friend, Friends};
use super::page::Kind;
use crate::duel::Duel;
use crate::manners::Manners;
use crate::parts::{badges, flat, high_of, sure};

pub const HIGH: f32 = 64.0;
pub const GAP: f32 = 6.0;

/// Somebody as a row shows them.
pub struct Person<'a> {
    pub kind: Kind,
    pub name: &'a str,
    /// The picture of their head.
    pub head: &'a str,
    pub admin: bool,
    pub verified: bool,
    pub online: bool,
    pub in_match: bool,
    /// The match we could join: which, and where as it is said.
    pub to: Option<(&'a str, &'a str)>,
    /// A friend of ours, whatever the list.
    pub friend: bool,
    pub asked: bool,
    /// We have them in no list and could ask them.
    pub new: bool,
    pub shown: bool,
}

/// What a row can change.
pub struct With<'a> {
    pub friends: &'a mut Friends,
    pub duel: &'a mut Duel,
    pub manners: &'a mut Manners,
    /// The match to go to.
    pub join: &'a mut Option<String>,
}

pub fn small<'a>(key: &'static str, word: &'a str) -> Slab<'a> {
    slab(word).key(key).small().style(CONTROL).center().pad(12.0).min_height(36.0).min_width(40.0)
}

fn only(key: &'static str, symbol: Symbol) -> Slab<'static> {
    small(key, "").sym(symbol)
}

/// Every slab stands a little higher than the middle, for its lip is below it.
fn up(slab: Slab<'_>, ui: &mut Ui) -> bool {
    slab.margin_top(-5.0).show(ui).clicked
}

impl Person<'_> {
    fn says(&self, waiting: bool) -> &str {
        match self.kind {
            Kind::Asks => "Request",
            Kind::Sent => "Sent",
            _ if self.asked => "Request sent",
            _ if waiting => "Waiting",
            _ => match self.to {
                Some((_, place)) => place,
                None if self.in_match => "In a match",
                None if self.online => "Online",
                None => "Away",
            },
        }
    }

    /// True while the pointer is on it.
    pub fn row(&self, ui: &mut Ui, cx: &mut Cx, with: &mut With) -> bool {
        let Person { name, .. } = *self;
        let waiting = with.duel.waiting.as_ref().filter(|q| q.name == name).map(|q| q.seconds(cx.clock));
        let fill = if self.shown { CREAM.alpha(0.2) } else { Color::hex(0x241630).alpha(0.6) };
        let away = self.kind == Kind::Sent || (self.kind == Kind::Mate && !self.online);
        let faint = if away { 0.62 } else { 1.0 };
        let id = Id::global(("person", self.kind, name));
        let on = ui.peek(id).rect.contains(ui.pointer_px().map_or(vec2(-1.0, -1.0), |p| p * (1.0 / ui.scale())));
        let on = on && !ui.behind_modal();
        let row = row().id(id).height(HIGH).expand(1.0).gap(10.0).pads(0.0, 0.0, 12.0, 0.0).round(4.0).fill(fill);
        row.show(ui, |ui| {
            let high = high_of(ui, self.head, 74.0);
            let head = block().size(74.0, high).rigid().align_self(Align::End).opacity(faint);
            flat(ui, head, self.head);
            col().gap(3.0).expand(1.0).opacity(faint).show(ui, |ui| {
                row_of_name(ui, name, self.admin, self.verified);
                line(self.says(waiting.is_some()), TEXT).color(CREAM).max_lines(1).show(ui);
            });
            self.acts(ui, cx, with, waiting, on);
        });
        on
    }

    fn acts(&self, ui: &mut Ui, cx: &mut Cx, with: &mut With, waiting: Option<u32>, on: bool) {
        let name = self.name;
        match self.kind {
            Kind::Asks => {
                if up(small("yes", "Accept").tone(Tone::Paper), ui) {
                    with.friends.act(cx, Act::Accept, name);
                }
                if up(only("no", symbols::CLOSE), ui) {
                    with.friends.act(cx, Act::Decline, name);
                }
                self.ask_twice(ui, cx, with, Act::Block, symbols::BLOCK);
            }
            Kind::Mate => {
                self.join(ui, with);
                self.duel(ui, cx, with, waiting);
                self.ask_twice(ui, cx, with, Act::Remove, symbols::MINUS);
            }
            Kind::Sent => {
                if up(only("back", symbols::CLOSE), ui) {
                    with.friends.act(cx, Act::Cancel, name);
                }
            }
            Kind::Here { me } => {
                // On the row that is pointed at only.
                if !me {
                    row().opacity(if on { 1.0 } else { 0.0 }).show(ui, |ui| {
                        if up(only("flag", symbols::FLAG), ui) {
                            with.manners.report(name);
                        }
                    });
                }
                self.join(ui, with);
                if self.friend {
                    self.duel(ui, cx, with, waiting);
                }
                if self.new && up(only("add", symbols::PLUS), ui) {
                    with.friends.act(cx, Act::Add, name);
                }
            }
        }
    }

    fn ask_twice(&self, ui: &mut Ui, cx: &mut Cx, with: &mut With, what: Act, symbol: Symbol) {
        let id = Id::global(("sure", what as u8, self.name));
        row().margin_top(-5.0).show(ui, |ui| {
            if sure(ui, id, true, only("sure", symbol)) {
                with.friends.act(cx, what, self.name);
            }
        });
    }

    fn join(&self, ui: &mut Ui, with: &mut With) {
        if let Some((room, _)) = self.to
            && up(small("join", "Join").tone(Tone::Paper), ui)
        {
            *with.join = Some(room.into());
        }
    }

    fn duel(&self, ui: &mut Ui, cx: &mut Cx, with: &mut With, waiting: Option<u32>) {
        if !self.online {
            return;
        }
        if let Some(seconds) = waiting {
            ui.wake_at(ui.now() + 0.2);
            if up(small("duel", "Cancel").count(&seconds.to_string()), ui) {
                with.duel.cancel(cx);
            }
        } else if up(small("duel", "Duel").sym(symbols::DUEL).off(with.duel.waiting.is_some()), ui) {
            with.duel.ask(cx, self.name);
        }
    }
}

fn row_of_name(ui: &mut Ui, name: &str, admin: bool, verified: bool) {
    row().gap(8.0).show(ui, |ui| {
        line(name, MID).color(CREAM).max_lines(1).show(ui);
        badges(ui, admin, verified, MID.size * 0.7);
    });
}

/// How a friend stands at the right of the page.
pub fn big(ui: &mut Ui, f: &Friend, says: &str) {
    row().gap(12.0).show(ui, |ui| {
        // As they write it: the big face has only capitals.
        kit::on_picture(&f.name, kit::words(46.0)).max_lines(1).show(ui);
        badges(ui, f.admin, f.verified, 30.0);
    });
    if !says.is_empty() {
        kit::on_picture(says, MID).show(ui);
    }
}
