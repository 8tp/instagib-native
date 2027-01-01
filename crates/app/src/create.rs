//! A match of one's own: online, with bots, or one of those that are open.

use aim_ui::prelude::*;
use ig_net::message::{Mode, Room as Open};

use crate::kit::{self, Go, Tone, slab, symbols};
use crate::menu::{Ask, Page, mode_name, mode_sym};
use crate::settings::Settings;
use crate::world::{MAPS, map_name, plays, pool};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    Online,
    Bots,
    Open,
}

pub struct Create {
    pub place: Place,
    mode: Mode,
    /// Against bots.
    against: Mode,
    public: bool,
    players: f64,
    fill: bool,
}

impl Default for Create {
    fn default() -> Create {
        Create { place: Place::Online, mode: Mode::Ffa, against: Mode::Ffa, public: true, players: 8.0, fill: true }
    }
}

/// Any that is right for so many people, chosen anew each time.
fn any(mode: Mode, people: usize) -> &'static str {
    let maps = pool(mode, people);
    maps[aim_rt::clock::now_ns() as usize / 1000 % maps.len()]
}

impl Create {
    pub fn view(
        &mut self,
        ui: &mut Ui,
        rooms: &[Open],
        settings: &mut Settings,
        (waiting, trouble): (bool, Option<&str>),
        asks: &mut Vec<Ask>,
    ) {
        let at = kit::room(ui);
        if kit::top_bar(ui, if self.place == Place::Bots { "With bots" } else { "Create match" }) {
            asks.push(Ask::Open(Page::Home));
        }
        let places = [
            (Place::Online, symbols::PEOPLE, "Online"),
            (Place::Bots, symbols::ROBOT, "With bots"),
            (Place::Open, symbols::FLAG, "Open matches"),
        ];
        block().at(at.edge, 112.0).show(ui, |ui| _ = kit::side_tabs(ui, &mut self.place, &places));

        let page = col().inset(at.edge + 440.0, 112.0, at.edge, 0.0).gap(26.0);
        page.show(ui, |ui| match self.place {
            Place::Online => self.online(ui, settings),
            Place::Bots => self.with_bots(ui, settings),
            Place::Open => open(ui, rooms, waiting, asks),
        });

        if let Some(trouble) = trouble {
            let line = row().inset(at.edge, Len::Auto, Len::Auto, 330.0);
            line.show(ui, |ui| _ = kit::on_picture(trouble, kit::TEXT).show(ui));
        }
        let mode = if self.place == Place::Bots { self.against } else { self.mode };
        // A map this mode is not played on: any of them.
        if !plays(mode, &settings.map) {
            settings.map.clear();
        }
        let name = if settings.map.is_empty() { "Any map" } else { map_name(&settings.map) };
        let go = match self.place {
            Place::Online => Go {
                word: "Create",
                height: Go::PAGE,
                map: Some(&settings.map),
                over: None,
                name,
                right: mode_name(mode),
                busy: waiting,
            },
            Place::Bots => Go {
                word: "Play",
                height: Go::PAGE,
                map: Some(&settings.map),
                over: None,
                name,
                right: mode_name(mode),
                busy: false,
            },
            Place::Open => return,
        };
        if go.show(ui) {
            let players = if mode == Mode::Duel { 2 } else { self.players as u32 };
            asks.push(match self.place {
                Place::Bots => Ask::Bots(mode),
                _ => Ask::Create {
                    map: if settings.map.is_empty() {
                        any(mode, players as usize).into()
                    } else {
                        settings.map.clone()
                    },
                    mode,
                    public: self.public,
                    capacity: players,
                    bots: self.fill && self.mode != Mode::Duel,
                },
            });
        }
    }

    fn online(&mut self, ui: &mut Ui, settings: &mut Settings) {
        modes(ui, &mut self.mode);
        maps(ui, self.mode, settings);
        let duel = self.mode == Mode::Duel;
        grid(&[Track::Fr(1.0), Track::Fr(1.0)]).gaps(56.0, 12.0).show(ui, |ui| {
            col().gap(11.0).show(ui, |ui| {
                kit::set_row(ui, "Who can join", 51.0, |ui| {
                    kit::pick(ui, &mut self.public, &[(true, None, "Everyone"), (false, None, "Link only")]);
                });
                if !duel {
                    kit::switch(ui, "Fill with bots", &mut self.fill);
                }
            });
            if !duel {
                kit::slide("Players", 2.0..=8.0).show(ui, &mut self.players);
            }
        });
    }

    fn with_bots(&mut self, ui: &mut Ui, settings: &mut Settings) {
        modes(ui, &mut self.against);
        maps(ui, self.against, settings);
        grid(&[Track::Fr(1.0), Track::Fr(1.0)]).gaps(56.0, 12.0).show(ui, |ui| {
            col().show(ui, |ui| {
                kit::set_row(ui, "Difficulty", 51.0, |ui| {
                    kit::pick(ui, &mut settings.skill, &[(0, None, "Easy"), (1, None, "Medium"), (2, None, "Hard")]);
                });
            });
            if self.against != Mode::Duel {
                kit::slide("Bots", 1.0..=7.0).show(ui, &mut settings.bots);
            }
        });
    }
}

fn modes(ui: &mut Ui, mode: &mut Mode) {
    kit::pick(ui, mode, &Mode::PLAYED.map(|m| (m, Some(mode_sym(m)), mode_name(m))));
}

/// Cards in rows of four: the maps for this mode, and any of them.
fn maps(ui: &mut Ui, mode: Mode, settings: &mut Settings) {
    let quarter = Track::Fr(1.0);
    grid(&[quarter; 4]).gaps(14.0, 20.0).show(ui, |ui| {
        for (id, name) in MAPS.into_iter().filter(|m| plays(mode, m.0)).chain([("", "Any map")]) {
            let card = slab("").key(id).chosen(settings.map == id).pad(0.0).height(138.0);
            let r = card.holding(ui, |ui, cloth| {
                let picture = block().inset(8.0, 8.0, 8.0, Len::Auto).height(88.0);
                if id.is_empty() {
                    kit::nowhere(ui, picture, 40.0);
                } else {
                    kit::image(ui, picture, &format!("{id}.card"));
                }
                line(name, kit::CONTROL).color(cloth.ink).at(12.0, 106.0).show(ui);
            });
            if r.clicked {
                settings.map = id.into();
            }
        }
    });
}

fn open(ui: &mut Ui, rooms: &[Open], waiting: bool, asks: &mut Vec<Ask>) {
    if rooms.is_empty() {
        kit::on_picture("Nobody plays right now. Create a match and others can join.", kit::LABEL).show(ui);
        return;
    }
    let list = col().gap(19.0).expand(1.0).scroll_y().fade_edges(0.0, 0.0, 0.0, 60.0).pads(0.0, 0.0, 0.0, 70.0);
    list.show(ui, |ui| {
        for room in rooms {
            let known = MAPS.iter().any(|m| m.0 == room.map_id) && room.mode != Mode::Other;
            row().key(&room.id).height(76.0).gap(18.0).align(Align::Center).show(ui, |ui| {
                if known {
                    kit::image(ui, block().size(136.0, 76.0).round(5.0), &format!("{}.card", room.map_id));
                } else {
                    kit::nowhere(ui, row().size(136.0, 76.0).round(5.0), 30.0);
                }
                col().gap(4.0).show(ui, |ui| {
                    kit::on_picture(map_name(&room.map_id), kit::MID).show(ui);
                    let soft = kit::palette().soft;
                    row().gap(8.0).show(ui, |ui| {
                        kit::sym_on_picture(ui, mode_sym(room.mode), 20.0);
                        kit::on_picture(mode_name(room.mode), kit::TEXT).color(soft).show(ui);
                    });
                });
                spring(ui);
                let players = format!("{} of {}", room.players, room.capacity);
                kit::on_picture(&players, kit::LABEL).show(ui);
                let watch = slab("Watch").small().off(!known || room.players == 0 || waiting);
                if watch.show(ui).clicked {
                    asks.push(Ask::Watch(room.id.clone()));
                }
                let word = if !known {
                    "Not in this version"
                } else if room.joinable {
                    "Join"
                } else {
                    "Full"
                };
                let join = slab(word).tone(Tone::Paper).off(!known || !room.joinable || waiting);
                if join.show(ui).clicked {
                    asks.push(Ask::Join(room.id.clone()));
                }
            });
        }
    });
}
