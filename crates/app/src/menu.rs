//! The pages outside of a match, and the pause. What they look like comes from the kit, what they
//! say from here; each only asks, and the stage obeys.

use aim_ui::prelude::*;
use ig_net::message::{Mode, Room as Open};

use crate::create::Create;
use crate::kit::{self, Does, Go, Symbol, Tone, What, signs, slab, symbols};
use crate::options::{Tab, Want};
use crate::people::head;
use crate::settings::auto::Card;
use crate::settings::{Action, Settings};
use crate::ship::{Press, State};
use crate::world::{MAPS, map_name};

pub use ig_shell::{Ask, Page, mode_name, mode_sym};

pub struct Menu {
    pub page: Page,
    /// The pages this one was opened from, the first one first.
    pub trail: Vec<Page>,
    pub tab: Tab,
    pub create: Create,
    /// While the server looks for a match, or lets us in.
    pub waiting: bool,
    /// Why that did not work, or why there is no line at all.
    pub trouble: Option<String>,
    /// Where a new match would be, when there is none to join.
    pub fallback: &'static str,
    /// Reports of the mouse in a second.
    pub mouse_hz: Option<f64>,
    /// Ours, when somebody has chosen one.
    pub name: Option<String>,
    pub stop: Stop,
    /// What is playing, where there is music.
    pub song: Option<Song>,
    /// A button about versions or notes of crashes was pressed.
    pub press: Option<Press>,
    /// What the settings want tried out: for the sound, and the picture.
    pub wants: Vec<Want>,
    /// The announcer's, while the settings are open.
    pub voices: Vec<(String, String)>,
    /// Our robot's colour, `#rrggbb`.
    pub robot: String,
    pub card: Card,
    /// The live picture of the settings, once there is one.
    pub street: Option<aim_ui::draw::TextureId>,
}

pub use ig_audio::Playing as Song;

/// What the pause has to know of the match.
#[derive(Default)]
pub struct Stop {
    /// The match, and the address that leads into it, when others can join.
    pub link: Option<(String, String)>,
    /// Whoever leaves now loses.
    pub ranked: bool,
    /// It is the training range: what its list of drills is called, or the board of the week.
    pub list: Option<&'static str>,
    /// It is the Drive-in.
    pub hub: bool,
    /// Its list lies over the row of keys.
    pub full: bool,
    /// Nobody else is there. Whether bots keep us company already.
    pub waiting: Option<bool>,
    /// Until when "Sure?" stands there, and "Link copied".
    sure: f64,
    copied: f64,
}

/// What the list of the training range is called.
pub const DRILLS: &str = "Drills";
/// And what the Drive-in has in the place of the scores.
const PEOPLE: &str = "People";
const SURE: f64 = 3.0;
const SAID: f64 = 2.0;

impl Default for Menu {
    fn default() -> Menu {
        Menu {
            page: Page::Home,
            trail: Vec::new(),
            tab: Tab::default(),
            create: Create::default(),
            waiting: false,
            trouble: None,
            fallback: MAPS[0].0,
            mouse_hz: None,
            name: None,
            stop: Stop::default(),
            song: None,
            press: None,
            wants: Vec::new(),
            voices: Vec::new(),
            robot: String::new(),
            card: Card::default(),
            street: None,
        }
    }
}

/// Where Play takes us: the server's own choice (`server/matchmaking.ts`), so that the picture on
/// the button is the place we get to.
pub fn next(rooms: &[Open]) -> Option<&Open> {
    let ours = |r: &&Open| r.joinable && r.players > 0 && MAPS.iter().any(|m| m.0 == r.map_id) && r.mode != Mode::Other;
    // The first of the fullest: the server sorts them so.
    rooms.iter().filter(ours).rev().max_by_key(|r| (r.players, r.capacity))
}

/// The pages themselves lie in front of a room, or of the match they were opened from.
fn behind(ui: &mut Ui, over_match: bool) {
    if over_match {
        block().cover().fill(kit::SHADE.alpha(0.86)).inert().leaf(ui);
        return;
    }
    kit::image(ui, block().cover().fill(Color::hex(0x6B4A66)), "room");
    ui.canvas(block().cover().inert(), |p, size| {
        let stops = [(0.08, 0.0), (0.26, 0.28), (1.0, 0.46)].map(|(at, a)| (at, kit::SHADE.alpha(a)));
        p.gradient(size.to_rect(), Corners::SQUARE, 90.0, &stops);
    });
}

impl Menu {
    pub fn view(
        &mut self,
        ui: &mut Ui,
        rooms: Option<&[Open]>,
        settings: &mut Settings,
        pads: Option<&mut ig_pads::Controllers>,
        ship: &State,
        asks: &mut Vec<Ask>,
    ) {
        if self.page == Page::Match {
            return;
        }
        kit::wear(&kit::MENU);
        let before = settings.clone();
        match self.page {
            Page::Home => self.home(ui, rooms, settings, asks),
            Page::Create => {
                behind(ui, false);
                let (waiting, trouble) = (self.waiting, self.trouble.as_deref());
                self.create.view(ui, rooms.unwrap_or_default(), settings, (waiting, trouble), asks);
            }
            Page::Settings => {
                // Over a match in what the kit wears there, and with a hole for the HUD's colours.
                if self.trail.contains(&Page::Pause) {
                    kit::wear_match();
                    crate::options::shade(ui);
                } else {
                    behind(ui, false);
                }
                let around = crate::options::Around {
                    mouse_hz: self.mouse_hz,
                    name: self.name.as_deref(),
                    account: self.name.is_some(),
                    ship: Some(ship),
                    pads,
                    voices: &self.voices,
                    robot: Some(self.robot.as_str()).filter(|r| !r.is_empty()),
                    street: self.street,
                };
                for want in crate::options::page(ui, &mut self.tab, settings, around) {
                    match want {
                        Want::Ship(press) => self.press = self.press.or(Some(press)),
                        Want::Browse(url) => asks.push(Ask::Browse(url)),
                        Want::Open(page) => asks.push(Ask::Open(page)),
                        Want::Feedback => asks.push(Ask::Feedback),
                        other => self.wants.push(other),
                    }
                }
                // After the page: Escape empties its search first.
                if kit::top_bar(ui, "Settings") {
                    asks.push(Ask::Back);
                }
            }
            Page::Pause => pause(ui, settings, &mut self.stop, asks),
            // One that nobody has built, or that was left out of this program.
            page => {
                behind(ui, self.trail.contains(&Page::Pause));
                if kit::top_bar(ui, page.title()) {
                    asks.push(Ask::Back);
                }
                let note = col().cover().center().inert();
                note.show(ui, |ui| _ = kit::on_picture("Not in this version yet", kit::LABEL).show(ui));
            }
        }
        if *settings != before {
            settings.settle(Some(&before), self.card);
            asks.push(Ask::Changed);
        }
    }

    fn home(&mut self, ui: &mut Ui, rooms: Option<&[Open]>, settings: &Settings, asks: &mut Vec<Ask>) {
        let at = kit::room(ui);
        ui.canvas(block().cover().inert(), |p, size| {
            let dark = |a: f32| kit::SHADE.alpha(a);
            let foot = rect(0.0, size.y * 0.74, size.x, size.y * 0.26);
            p.gradient(foot, Corners::SQUARE, 180.0, &[(0.0, dark(0.0)), (1.0, dark(0.5))]);
            let soft = Shadow::glow(size.y * 0.34, dark(0.42));
            for x in [0.0, size.x] {
                let blob = rect(x - size.x * 0.17, -size.y * 0.12, size.x * 0.34, size.y * 0.24);
                p.shadow(blob, Corners::round(size.y * 0.12), soft);
            }
        });
        kit::image(ui, block().at(at.edge, 24.0).size(330.0, 115.5), "logo");

        row().inset(Len::Auto, 28.0, at.edge, Len::Auto).gap(12.0).show(ui, |ui| {
            if slab("Create match").sym(symbols::FLAG).show(ui).clicked {
                self.create.place = crate::create::Place::Online;
                asks.push(Ask::Open(Page::Create));
            }
            if slab("Settings").sym(symbols::SETTINGS).show(ui).clicked {
                asks.push(Ask::Open(Page::Settings));
            }
            if slab("Quit").sym(symbols::LEAVE).show(ui).clicked {
                asks.push(Ask::Quit);
            }
        });
        if let Some(trouble) = &self.trouble {
            let line = row().inset(Len::Auto, 98.0, at.edge, Len::Auto);
            line.show(ui, |ui| _ = kit::on_picture(trouble, kit::TEXT).show(ui));
        }

        let all = rooms.unwrap_or_default();
        let found = next(all);
        let map = rooms.map(|_| found.map_or(self.fallback, |r| r.map_id.as_str()));
        let people = found.map(|r| format!("{} of {} players", r.players, r.capacity));
        let go = Go {
            word: "Play",
            height: Go::HOME,
            map,
            over: Some("Next match"),
            name: map_name(map.unwrap_or_default()),
            right: people.as_deref().unwrap_or_default(),
            busy: self.waiting,
        };
        if go.show(ui) {
            asks.push(Ask::Online(None));
        }

        let playing = |mode: Mode| all.iter().filter(|r| r.mode == mode).map(|r| r.players).sum::<u32>();
        let open = all.iter().filter(|r| r.joinable).count();
        let says = |n: u32, word: &str| (n > 0).then(|| format!("{n} {word}"));
        let teams = says(playing(Mode::Tdm), "playing");
        let duels = says(playing(Mode::Duel), "playing");
        let rooms = says(open as u32, "to join");
        let bots = format!("{} on {}", bots_words(settings.bots), place_words(&settings.map));
        row().inset(at.edge + 400.0, Len::Auto, Len::Auto, 44.0).gap(18.0).show(ui, |ui| {
            // Crimson and sky are the nearest to the teams' own colours.
            let one = door(ui, "Team match", symbols::TEAMS, teams.as_deref(), &[9, 4], Tone::Plum);
            if one && !self.waiting {
                asks.push(Ask::Online(Some(Mode::Tdm)));
            }
            if door(ui, "Duel", symbols::DUEL, duels.as_deref(), &[], Tone::Plum) && !self.waiting {
                asks.push(Ask::Online(Some(Mode::Duel)));
            }
            if door(ui, "With bots", symbols::ROBOT, Some(&bots), &[], Tone::Paper) {
                self.create.place = crate::create::Place::Bots;
                asks.push(Ask::Open(Page::Create));
            }
            if door(ui, "Open matches", symbols::PEOPLE, rooms.as_deref(), &[2, 6], Tone::Plum) {
                self.create.place = crate::create::Place::Open;
                asks.push(Ask::Open(Page::Create));
            }
        });
        let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
        let faint = kit::on_picture(version, kit::TINY).color(kit::palette().soft);
        row().inset(Len::Auto, Len::Auto, at.edge, 12.0).show(ui, |ui| _ = faint.show(ui));
    }
}

/// On the first page, whoever draws it: a newer version that waits, or a crash there is a note of, with
/// what can be done about it. On the left, below the ways into a match: on the right stands what is wrong
/// with the line.
pub fn ship_news(ui: &mut Ui, ship: &State) -> Option<Press> {
    let behind;
    let (words, presses): (&str, Vec<(Press, &str)>) = if ship.fault {
        let both = vec![(Press::Notes, "Show the note"), (Press::Dismiss, "Never mind")];
        ("The game broke last time, and wrote down where", both)
    } else if ship.stuck {
        ("This version does not run well here. Please fetch the game anew", vec![(Press::Fetch, "Fetch it")])
    } else if ship.behind {
        behind = format!("The server plays by newer rules. {}", ship.line);
        (&behind, ship.press.into_iter().collect())
    } else if ship.waits {
        (&ship.line, ship.press.into_iter().collect())
    } else {
        return None;
    };
    let mut pressed = None;
    row().key("ship").inset(kit::room(ui).edge, 244.0, Len::Auto, Len::Auto).gap(12.0).center().show(ui, |ui| {
        kit::on_picture(words, kit::TEXT).show(ui);
        for (press, name) in presses {
            if slab(name).small().style(kit::CONTROL).min_height(38.0).show(ui).clicked {
                pressed = Some(press);
            }
        }
    });
    pressed
}

pub fn bots_words(count: f64) -> String {
    if count < 1.5 { "1 bot".into() } else { format!("{count:.0} bots") }
}

/// The name of a map, or that any will do.
pub fn place_words(map: &str) -> &str {
    if map.is_empty() { "any map" } else { map_name(map) }
}

/// A slab at the bottom of the first page. Who is behind it stands on it.
fn door(ui: &mut Ui, name: &str, sym: Symbol, sub: Option<&str>, on_it: &[usize], tone: Tone) -> bool {
    col().key(name).show(ui, |ui| {
        if !on_it.is_empty() {
            let heads = row().inset(Len::Auto, Len::Auto, 12.0, pct(100.0)).gap(2.0).inert();
            heads.show(ui, |ui| {
                for skin in on_it {
                    kit::image(ui, block().key(skin).size(83.0, 57.0), &head(*skin));
                }
            });
        }
        slab(name).id(Id::global(("door", name))).sym(sym).two(sub).tone(tone).show(ui);
    });
    ui.peek(Id::global(("door", name))).clicked
}

/// A press beside everything of the pause, which is built after this: it goes on with the match.
pub fn beside(ui: &mut Ui) -> bool {
    block().cover().id(Id::global("go on")).clickable_only().cursor(Default::default()).leaf(ui).clicked
}

/// Beside the board, which the HUD draws.
fn pause(ui: &mut Ui, settings: &Settings, stop: &mut Stop, asks: &mut Vec<Ask>) {
    kit::wear_match();
    let at = kit::room_in_match(ui);
    if stop.waiting != Some(false) && ui.shortcut(NamedKey::Escape) {
        asks.push(Ask::Resume);
    }
    if stop.waiting.is_some() {
        let (title, style) = kit::name_big("Waiting for players", 96.0);
        row().at(at.edge, 30.0).inert().show(ui, |ui| _ = kit::on_match(&title, style, kit::BRIGHT).show(ui));
    }
    col().at(at.edge, 176.0).width(364.0).gap(28.0).show(ui, |ui| {
        let alone = stop.waiting == Some(false);
        let resume = slab(if alone { "Play bots" } else { "Resume" })
            .tone(Tone::Yellow)
            .style(kit::big(76.0))
            .pad(19.0)
            .min_height(112.0);
        if resume.show(ui).clicked {
            asks.push(if alone { Ask::Practise } else { Ask::Resume });
        }
        fn one<'a>(key: &str, name: &'a str, sym: Symbol) -> kit::Slab<'a> {
            slab(name).key(key).sym(sym).style(kit::words(23.0)).pad(18.0).min_height(56.0)
        }
        if one("settings", "Settings", symbols::SETTINGS).show(ui).clicked {
            asks.push(Ask::Open(Page::Settings));
        }
        let now = ui.now();
        if let Some((room, link)) = &stop.link {
            let (name, sym) = match now < stop.copied {
                true => ("Link copied", symbols::CHECK),
                false => ("Invite friends", symbols::PEOPLE),
            };
            if one("invite", name, sym).count(room).show(ui).clicked {
                asks.push(Ask::Copy(link.clone()));
                stop.copied = now + SAID;
            }
        }
        let sure = stop.ranked && now < stop.sure;
        let (name, tone) = if sure {
            ("Sure? You lose the match", Tone::Red)
        } else {
            (if stop.list == Some(DRILLS) { "Home" } else { "Leave" }, Tone::Plum)
        };
        if one("leave", name, symbols::LEAVE).tone(tone).show(ui).clicked {
            if sure || !stop.ranked {
                asks.push(Ask::Leave);
            } else {
                stop.sure = now + SURE;
            }
        }
    });
    if stop.waiting.is_none() && !stop.full {
        let list = if stop.hub { PEOPLE } else { stop.list.unwrap_or("Scores") };
        keys_row(ui, settings, list, (30.0, 24.0));
    }
}

/// What the keys do, at the bottom left. `tab`: what the one for the scores shows. `foot`: how far from the
/// edge.
pub fn keys_row(ui: &mut Ui, settings: &Settings, tab: &str, (foot, gap): (f32, f32)) {
    let hints = row().inset(kit::room_in_match(ui).edge, Len::Auto, Len::Auto, foot).gap(gap).inert();
    hints.show(ui, |ui| {
        // On the game itself: the same in every theme.
        kit::wear(&kit::MATCH);
        let key = |a: Action| settings.keys.first(a).map_or("none".into(), kit::key_name);
        row().gap(5.0).show(ui, |ui| {
            if !signs::instead(ui, Some(What::LeftStick), 28.0) {
                for a in [Action::Forward, Action::Left, Action::Back, Action::Right] {
                    kit::cap(ui, &key(a), 28.0);
                }
            }
            kit::on_match("Move", kit::TEXT, kit::BRIGHT).margin_left(6.0).show(ui);
        });
        // Nobody is shot at the Drive-in, and one sees oneself there.
        let hub = tab == PEOPLE;
        for (a, does, words) in [
            (Action::Jump, Does::Jump, "Jump"),
            (Action::Dash, Does::Dash, "Dash"),
            (Action::Fire, Does::Fire, "Fire"),
            (Action::Boost, Does::Boost, "Boost"),
            (Action::View, Does::Nice, "Third person"),
            (Action::Scores, Does::Scores, tab),
        ] {
            if a == Action::Fire && hub || a == Action::View && !hub {
                continue;
            }
            if signs::now().on && signs::now().sign(What::Do(does)).is_none() {
                continue;
            }
            row().key(words).gap(11.0).show(ui, |ui| {
                kit::cap_for(ui, What::Do(does), &key(a), 28.0);
                kit::on_match(words, kit::TEXT, kit::BRIGHT).show(ui);
            });
        }
        kit::wear_match();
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
            room("unknown", "of a later version", 6, 8),
            room("first", "lounge", 3, 8),
            room("second", "derrick", 3, 8),
            room("empty", "derrick", 0, 8),
        ];
        assert_eq!(next(&rooms).unwrap().id, "first");
        assert!(next(&rooms[..2]).is_none());
    }
}
