//! Home: Play at the left, four doors along the bottom with the thing each is about standing on it,
//! and who we are at the right. `src/screens/Home.tsx`, `home.css`, `live/Menu.tsx`.

pub mod data;
mod doors;
mod envelope;
mod event;
pub mod life;

use aim_ui::prelude::*;
use ig_shell::kit::{self, CREAM, Go, Room, SHADE, TINY, slab, symbols, words};
use ig_shell::{Ask, Cx, Mode, Page, Room as Open, mode_name};

use crate::known::known;
use crate::line::Line;
use crate::parts::{self, coins, dot, ready};
use crate::when;
use data::{Data, Known};
use envelope::Envelope;
use life::Life;

use crate::friends::list::List;

/// What was pressed that is more than another page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    Page(Page),
    /// A case is opened as somebody: a guest is somebody, a stranger is not.
    Cases,
    /// Why, and until when.
    Suspended,
}

#[derive(Default)]
pub struct Home {
    pub data: Data,
    life: Life,
    envelope: Envelope,
    /// Whose kept files were read since Home was opened.
    read: Option<String>,
}

/// What Home is built from besides its own.
pub struct Around<'a> {
    pub line: &'a Line,
    pub friends: Option<&'a List>,
    /// A version whose page nobody opened yet.
    pub news: bool,
    /// We may not play on the server for now.
    pub suspended: bool,
}

/// Where Play takes us: the server's own choice (`server/matchmaking.ts`), so that the picture on
/// the button is the place we get to.
fn next(rooms: &[Open]) -> Option<&Open> {
    let ours = |r: &&Open| r.joinable && r.players > 0 && known().playable(&r.map_id) && r.mode != Mode::Other;
    // The first of the fullest: the server sorts them so.
    rooms.iter().filter(ours).rev().max_by_key(|r| (r.players, r.capacity))
}

/// The dark a page over the street needs for its words.
fn shades(ui: &mut Ui) {
    ui.canvas(block().cover(), |p, size| {
        let dark = |a: f32| SHADE.alpha(a);
        let foot = rect(0.0, size.y * 0.74, size.x, size.y * 0.26);
        p.gradient(foot, Corners::SQUARE, 180.0, &[(0.0, dark(0.0)), (1.0, dark(0.5))]);
        let soft = Shadow::glow(size.y * 0.34, dark(0.42));
        for x in [0.0, size.x] {
            let blob = rect(x - size.x * 0.17, -size.y * 0.12, size.x * 0.34, size.y * 0.24);
            p.shadow(blob, Corners::round(size.y * 0.12), soft);
        }
    });
}

impl Home {
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, around: &Around) -> Option<Door> {
        kit::wear(&kit::MENU);
        let at = kit::room(ui);
        let mut door = None;
        self.read(cx);
        shades(ui);
        kit::image(ui, block().at(at.edge, 24.0).size(330.0, 115.5), "logo");
        let known = self.data.known(cx);
        // Without a line, or while we may not, Play is what it is without a server.
        let away = around.suspended || (!cx.online && cx.lobby.trouble.is_some());
        quick(ui, cx, at, away, &mut door);
        self.play(ui, cx, at, away, &known);
        let fresh = self.data.fresh(cx);
        doors::along(ui, cx, at, (&known, around, fresh), &mut self.life, &mut door);
        top(ui, cx, at, away, around, &mut door);
        side(ui, cx, at, (&known, around), &mut self.envelope, &mut door);
        let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
        let faint = kit::on_picture(version, TINY).color(kit::palette().soft);
        row().inset(Len::Auto, Len::Auto, at.edge, 12.0).show(ui, |ui| _ = faint.show(ui));
        door
    }

    fn play(&mut self, ui: &mut Ui, cx: &mut Cx, at: Room, away: bool, known: &Known) {
        let rooms = cx.lobby.rooms.as_deref();
        let found = next(rooms.unwrap_or_default()).filter(|_| !away);
        let alone = cx.lobby.map.as_str();
        let map = match (away, rooms) {
            (true, _) => Some(alone),
            (false, rooms) => rooms.map(|_| found.map_or(cx.lobby.fallback, |r| r.map_id.as_str())),
        };
        let people = found.map(|r| format!("{} of {} players", r.players, r.capacity));
        let over = match found {
            _ if away => "With bots",
            Some(r) if r.mode != Mode::Ffa => mode_name(r.mode),
            _ => "Next match",
        };
        let name = map.map_or("", |m| if m.is_empty() { "Any map" } else { crate::known::known().map(m) });
        let right = people.as_deref().unwrap_or_default();
        let busy = cx.lobby.waiting;
        if let Some(says) = known.events.as_ref().and_then(|e| event::says(&e.events, cx.clock)) {
            event::tab(ui, &says, at.edge, 44.0 + if map.is_some() { Go::HOME } else { 128.0 });
        }
        let go = Go { word: "Play", height: Go::HOME, map, over: Some(over), name, right, busy };
        if go.show(ui) {
            self.life.off_we_go(cx);
            cx.sound("go");
            cx.ask(if away { Ask::Bots(Mode::Ffa) } else { Ask::Online(None) });
        }
        if map.is_some() {
            self.life.chef(ui, cx, rect(at.edge, at.h - 44.0 - Go::HOME, 380.0, Go::HOME));
        }
    }

    pub fn opened(&mut self, cx: &mut Cx) {
        self.data.opened(cx);
        self.read = None;
    }

    /// Once whenever Home is opened or somebody else plays. Nobody tells us of the first Home.
    fn read(&mut self, cx: &mut Cx) {
        let name = cx.desk.me().name().unwrap_or_default();
        if self.read.as_deref() != Some(name) {
            self.read = Some(name.to_owned());
            self.data.read_seen(cx);
            self.envelope.opened(cx);
        }
    }

    pub fn step(&mut self, cx: &mut Cx) {
        let known = self.data.known(cx);
        self.data.step(&known, cx);
    }
}

/// One kind of match, or the computer: what this program's first Home had and the web game's has on
/// other pages. They stand where that one says which song is on.
fn quick(ui: &mut Ui, cx: &mut Cx, at: Room, away: bool, door: &mut Option<Door>) {
    let rooms = cx.lobby.rooms.as_deref().unwrap_or_default();
    let playing = |mode: Mode| rooms.iter().filter(|r| r.mode == mode).map(|r| r.players).sum::<u32>();
    let some = |n: u32| (n > 0).then(|| n.to_string());
    let counts = [some(playing(Mode::Tdm)), some(playing(Mode::Duel))];
    let waiting = cx.lobby.waiting || away;
    let small = |name: &'static str, symbol| slab(name).key(name).sym(symbol).small().style(kit::CONTROL).pad(11.0);
    row().at(at.edge, 158.0).gap(10.0).show(ui, |ui| {
        let all = [(Mode::Tdm, symbols::TEAMS), (Mode::Duel, symbols::DUEL)];
        for ((mode, symbol), count) in all.into_iter().zip(&counts) {
            let mut one = small(mode_name(mode), symbol).min_height(38.0).off(away);
            if let Some(n) = count {
                one = one.count(n);
            }
            if one.show(ui).clicked && !waiting {
                cx.ask(Ask::Online(Some(mode)));
            }
        }
        if small("With bots", symbols::ROBOT).min_height(38.0).show(ui).clicked {
            *door = Some(Door::Page(Page::Create));
        }
    });
}

fn top(ui: &mut Ui, cx: &mut Cx, at: Room, away: bool, around: &Around, door: &mut Option<Door>) {
    let plaza = around.line.presence.as_ref().and_then(|p| p.hub).filter(|_| cx.online && !away);
    row().inset(Len::Auto, 28.0, at.edge, Len::Auto).gap(12.0).show(ui, |ui| {
        if let Some(there) = plaza {
            let count = there.to_string();
            let one = slab(known().plaza()).sym(symbols::STALL);
            let one = if there > 0 { one.count(&count) } else { one };
            if one.show(ui).clicked {
                *door = Some(Door::Page(Page::Plaza));
            }
        }
        let since = around.line.ranked.map(|since| when::since(since, cx.clock));
        let ranked = slab("Ranked").sym(symbols::RANKED);
        let ranked = match &since {
            Some(since) => ranked.tone(kit::Tone::Paper).count(since),
            None => ranked,
        };
        if since.is_some() {
            ui.wake_at(ui.now() + 0.2);
        }
        if ranked.show(ui).clicked {
            *door = Some(Door::Page(Page::Ranked));
        }
        for (name, symbol, page) in [
            ("Training", symbols::TARGET, Page::Training),
            ("Create match", symbols::FLAG, Page::Create),
            ("Leaderboard", symbols::BARS, Page::Ladder),
            ("Settings", symbols::SETTINGS, Page::Settings),
        ] {
            if slab(name).key(name).sym(symbol).show(ui).clicked {
                *door = Some(Door::Page(page));
            }
        }
        if slab("Quit").sym(symbols::LEAVE).show(ui).clicked {
            cx.ask(Ask::Quit);
        }
    });
}

/// Level, coins and mail, and who we are.
fn side(
    ui: &mut Ui,
    cx: &mut Cx,
    at: Room,
    (known, around): (&Known, &Around),
    envelope: &mut Envelope,
    door: &mut Option<Door>,
) {
    let me = cx.desk.me();
    let account = me.user.as_ref().map(|u| u.username.clone());
    let who = me.known;
    let stat = words(22.0);
    let small = |label: &'static str| slab(label).small().style(kit::CONTROL).pad(12.0).min_height(40.0);
    let column = col().inset(Len::Auto, if who { 94.0 } else { 98.0 }, at.edge, Len::Auto).gap(16.0).align(Align::End);
    column.show(ui, |ui| {
        row().gap(26.0).show(ui, |ui| {
            let (level, share) =
                known.me.as_ref().map_or((1, 0.0), |m| (m.level, m.xp_into_level / m.xp_for_next.max(1.0)));
            let goals = known.goals.as_ref().map_or(0, |g| g.ready());
            let r = small("").key("level").holding(ui, |ui, _| {
                line(&format!("Level {level}"), stat).color(CREAM).show(ui);
                ui.canvas(block().size(92.0, 9.0), |p, size| {
                    p.fill(size.to_rect(), parts::INK.alpha(0.55));
                    p.fill(rect(0.0, 0.0, size.x * (share as f32).clamp(0.0, 1.0), size.y), kit::YELLOW);
                });
                ready(ui, goals);
            });
            if r.clicked {
                *door = Some(Door::Page(Page::Progress));
            }
            coins(ui, known.coins(), stat);
            let mail = envelope.view(ui, cx, (account.as_deref(), known.mail.newest), |ui| {
                if known.mail.waiting > 0 {
                    ready(ui, known.mail.waiting);
                } else if around.news {
                    dot(ui);
                }
            });
            if mail {
                *door = Some(Door::Page(if account.is_some() { Page::Mail } else { Page::News }));
            }
            if who {
                let label = account.as_deref().unwrap_or("Sign in");
                let person = slab(label).key("who").small().style(kit::CONTROL).sym(symbols::PERSON).pad(12.0);
                if person.min_height(40.0).margin_left(-8.0).show(ui).clicked {
                    *door = Some(Door::Page(Page::Account));
                }
            }
        });
        if around.suspended && slab("Suspended").sym(symbols::BLOCK).small().show(ui).clicked {
            *door = Some(Door::Suspended);
        }
        if let Some(trouble) = cx.lobby.trouble.as_ref().filter(|_| !around.suspended) {
            kit::on_picture(trouble, kit::TEXT).right().max_lines(3).max_width(420.0).show(ui);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_goes_where_the_server_would_send_us() {
        let room = |id: &str, map: &str, players, capacity| Open {
            id: id.into(),
            name: String::new(),
            mode: Mode::Ffa,
            map_id: map.into(),
            players,
            bots: 0,
            capacity,
            joinable: players < capacity,
        };
        let rooms = [
            room("full", "reactor", 8, 8),
            room("not ours", "backrooms", 6, 8),
            room("first", "lounge", 3, 8),
            room("second", "derrick", 3, 8),
            room("empty", "derrick", 0, 8),
        ];
        assert_eq!(next(&rooms).unwrap().id, "first");
        assert!(next(&rooms[..2]).is_none());
    }
}
