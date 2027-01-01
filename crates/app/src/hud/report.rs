//! Reporting whoever just got us without letting go of the mouse: a key while their card is up, then
//! 1 to 4. The list waits a few seconds, on into the next life, and takes no other key. And from the
//! board of the pause, as a question. `src/screens/live/{KillReport,Manners}.tsx`.

use aim_ui::input::{Code, NamedKey};
use aim_ui::widgets::Bind;
use ig_desk::{Desk, Method, Ticket, Trouble};
use ig_net::Id as Player;
use serde_json::{Value, json};

use super::*;
use crate::kit::{Symbol, Tone};
use crate::settings::Action;

const WAITS: f32 = 7.0;
const THANKS: f32 = 1.3;
const THANK: &str = "Thanks";
/// The first of them that does nothing else.
const KEYS: [Code; 5] = [Code::KeyR, Code::KeyT, Code::KeyU, Code::KeyP, Code::KeyN];
/// The server's word for it, and ours.
const REASONS: [(&str, &str, Symbol); 4] = [
    ("cheating", "Cheating", symbols::TARGET),
    ("name", "Name", symbols::NAME),
    ("chat", "Chat", symbols::CHAT),
    ("leaving", "Leaving or stalling", symbols::LEAVE),
];

struct Asked {
    who: Player,
    name: String,
    /// Which of the reasons, and the question on its way.
    chosen: Option<(usize, Ticket)>,
    /// What came of it.
    answer: Option<&'static str>,
    age: f32,
}

impl Asked {
    fn new(who: Player, name: String) -> Asked {
        Asked { who, name, chosen: None, answer: None, age: 0.0 }
    }

    fn choose(&mut self, nth: usize, desk: &mut Desk) {
        let ask = json!({ "id": self.who.as_str(), "reason": REASONS[nth].0 });
        self.chosen = Some((nth, desk.send::<Value>(Method::Post, "/report", &ask)));
        self.age = 0.0;
    }

    /// Whether the answer has just come.
    fn step(&mut self, desk: &mut Desk, dt: f32) -> bool {
        self.age += dt;
        if let (Some((_, ticket)), None) = (self.chosen, self.answer)
            && let Some(came) = desk.answer::<Value>(ticket)
        {
            self.answer = Some(came.map_or_else(|e| answer(&e), |_| THANK));
            self.age = 0.0;
            return true;
        }
        false
    }
}

#[derive(Default)]
pub struct Reports {
    quick: Option<Asked>,
    /// From the board.
    question: Option<Asked>,
}

pub fn report_key(settings: &Settings) -> Option<Code> {
    // The key for a drill again means something in the range only, where nobody is reported.
    KEYS.into_iter().find(|k| matches!(settings.keys.action(Bind::Key(*k)), None | Some(Action::Restart)))
}

fn answer(trouble: &Trouble) -> &'static str {
    match trouble.error.as_str() {
        _ if trouble.no_line() => "No connection",
        "limit" => "Enough reports for today",
        "gone" => "They are gone",
        _ => "Not sent",
    }
}

impl Reports {
    /// Who can be reported now: whoever got us, when they are somebody.
    pub fn whom(game: &Game) -> Option<Player> {
        match game.death?.by {
            Who::Peer(id) if !game.side(Who::Peer(id)).bot => Some(id),
            _ => None,
        }
    }

    /// True when the key was for us, and what it sounds like.
    pub fn press(&mut self, code: Code, game: &Game, settings: &Settings, desk: &mut Desk) -> Option<&'static str> {
        if Some(code) == report_key(settings) {
            return match (&self.quick, Self::whom(game)) {
                (Some(asked), _) if asked.chosen.is_some() => None,
                (Some(_), _) => {
                    self.quick = None;
                    Some("uiBack")
                }
                (None, Some(who)) => {
                    self.quick = Some(Asked::new(who, game.name(Who::Peer(who))));
                    Some("modalOpen")
                }
                (None, None) => None,
            };
        }
        let asked = self.quick.as_mut().filter(|a| a.chosen.is_none())?;
        asked.choose(nth(code).filter(|n| *n < REASONS.len())?, desk);
        Some("uiClick")
    }

    pub fn step(&mut self, desk: &mut Desk, dt: f32, asks: &mut Vec<Ask>) {
        if let Some(asked) = &mut self.quick {
            asked.step(desk, dt);
            if asked.age >= if asked.answer.is_some() { THANKS } else { WAITS } {
                self.quick = None;
            }
        }
        let Some(asked) = &mut self.question else { return };
        match (asked.step(desk, dt), asked.answer) {
            (true, Some(THANK)) => asks.push(Ask::Sound("equip", 0.0)),
            (true, Some(why)) => {
                asks.extend([Ask::Sound("uiError", 0.0), Ask::Tell(why.into())]);
                self.question = None;
            }
            (_, Some(_)) if asked.age >= THANKS => self.question = None,
            _ => {}
        }
    }

    pub fn open(&self) -> bool {
        self.quick.is_some()
    }

    /// Somebody on the board.
    pub fn ask(&mut self, who: Who, game: &Game) {
        let id = match who {
            Who::Peer(id) => id,
            Who::Me => match game.watch.as_ref().and_then(|w| w.who) {
                Some(id) => id,
                None => return,
            },
            Who::Bot(_) => return,
        };
        self.question = Some(Asked::new(id, game.name(who)));
    }

    /// Over the pause: why.
    pub fn question(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(asked) = &mut self.question else { return };
        let mut over = false;
        ui.float("report", Level::Dialog, aim_ui::ui::Place::Window, true, |ui| {
            over = ui.shortcut(NamedKey::Escape);
            let shade = block().cover().fill(NIGHT.alpha(0.95)).block_pointer().clickable_only();
            over |= shade.cursor(Default::default()).leaf(ui).clicked;
            row().cover().center().pad(44.0).show(ui, |ui| {
                // It stays where it is when the reasons go.
                let sheet = col().width(620.0).min_height(370.0).gap(26.0).block_pointer();
                sheet.show(ui, |ui| over |= asked.sheet(ui, desk));
            });
        });
        if over {
            self.question = None;
            ui.again();
        }
    }

    /// Right above the card it is about.
    pub fn view(&self, ui: &mut Ui) {
        let o = kit::over();
        let Some(asked) = &self.quick else { return };
        let at = kit::room_in_match(ui);
        let el = col().inset(at.edge, Len::Auto, Len::Auto, 246.0).min_width(230.0).gap(10.0).inert();
        el.pads(16.0, 13.0, 16.0, 14.0).round(5.0).fill(o.panel).show(ui, |ui| {
            row().gap(9.0).show(ui, |ui| {
                icon(symbols::FLAG.0[0], 21.0).color(o.dim).show(ui);
                kit::on_panel(&asked.name, words(20.0), o.text).show(ui);
            });
            if let Some(answer) = asked.answer {
                kit::on_panel(answer, words(22.5), o.gold).show(ui);
                return;
            }
            col().gap(7.0).show(ui, |ui| {
                for (i, (_, word, _)) in REASONS.iter().enumerate() {
                    let not = asked.chosen.is_some_and(|c| c.0 != i);
                    row().key(i).gap(10.0).opacity(if not { 0.3 } else { 1.0 }).show(ui, |ui| {
                        kit::cap(ui, ["1", "2", "3", "4"][i], 27.0);
                        kit::on_panel(word, kit::TEXT, o.text).show(ui);
                    });
                }
            });
        });
    }
}

impl Asked {
    /// True when that was all.
    fn sheet(&mut self, ui: &mut Ui, desk: &mut Desk) -> bool {
        let title = |ui: &mut Ui, words: &str| {
            let (words, style) = kit::name_big(words, 52.0);
            kit::on_picture(&words, style).max_lines(3).show(ui);
        };
        if self.answer.is_some() {
            title(ui, THANK);
            row().gap(16.0).show(ui, |ui| {
                let way = Transition { scale: 2.2, ..Transition::fade(220.0) };
                row().enter(way).show(ui, |ui| _ = icon(symbols::CHECK.0[0], 52.0).color(kit::YELLOW).show(ui));
                kit::on_picture("We'll look at it.", kit::MID).show(ui);
            });
            return false;
        }
        title(ui, &format!("Report {}", self.name));
        let chosen = self.chosen.map(|c| c.0);
        col().gap(20.0).show(ui, |ui| {
            for pair in [0, 2] {
                row().key(pair).gap(14.0).show(ui, |ui| {
                    for (i, (id, word, symbol)) in REASONS.iter().enumerate().skip(pair).take(2) {
                        let tone = if chosen == Some(i) { Tone::Yellow } else { Tone::Plum };
                        let one = slab(word).key(id).sym(*symbol).tone(tone).min_height(76.0).width(303.0);
                        if one.off(chosen.is_some_and(|c| c != i)).show(ui).clicked && chosen.is_none() {
                            self.choose(i, desk);
                        }
                    }
                });
            }
        });
        let mut over = false;
        row().margin_top(6.0).show(ui, |ui| over = slab("Cancel").show(ui).clicked);
        over
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::Against;
    use std::collections::HashMap;

    #[test]
    fn a_report_goes_to_the_server_once() {
        let mut settings = Settings::default();
        assert_eq!(report_key(&settings), Some(Code::KeyR));
        settings.keys.set(Action::Boost, 1, Some(Bind::Key(Code::KeyR)));
        assert_eq!(report_key(&settings), Some(Code::KeyT));
        let mut desk = Desk::pretend(HashMap::new());
        let (mut game, mut reports) =
            (Game::offline("causeway", Against { mode: Mode::Ffa, bots: 1, skill: 0 }, 1).unwrap(), Reports::default());
        let mut press = |reports: &mut Reports, game: &Game, code| reports.press(code, game, &settings, &mut desk);
        assert_eq!(press(&mut reports, &game, Code::KeyT), None, "nobody got us");
        let back = (game.me.pos, 0.0);
        game.die(Who::Bot(0), back.0, back, None);
        assert_eq!(press(&mut reports, &game, Code::KeyT), None, "a bot is not reported");
        game.die(Who::Peer(Player::new(b"them").unwrap()), back.0, back, None);
        assert_eq!(press(&mut reports, &game, Code::Digit1), None, "nothing is open");
        assert_eq!(press(&mut reports, &game, Code::KeyT), Some("modalOpen"));
        assert_eq!(press(&mut reports, &game, Code::KeyT), Some("uiBack"));
        assert_eq!(press(&mut reports, &game, Code::KeyT), Some("modalOpen"));
        game.death = None;
        assert_eq!(press(&mut reports, &game, Code::Digit5), None);
        assert_eq!(press(&mut reports, &game, Code::Digit2), Some("uiClick"), "on into the next life");
        assert_eq!(press(&mut reports, &game, Code::Digit1), None, "once is enough");
        for _ in 0..100 {
            desk.step();
            reports.step(&mut desk, 0.1, &mut Vec::new());
        }
        assert!(!reports.open());
    }
}
