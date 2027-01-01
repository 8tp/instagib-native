//! Reporting whoever just got us without letting go of the mouse: a key while their card is up, then
//! 1 to 4. The list waits a few seconds, on into the next life, and takes no other key.
//! `src/screens/live/KillReport.tsx`.

use aim_ui::input::Code;
use aim_ui::widgets::Bind;
use ig_desk::{Desk, Method, Ticket, Trouble};
use ig_net::Id as Player;
use serde_json::{Value, json};

use super::*;

const WAITS: f32 = 7.0;
const THANKS: f32 = 1.3;
/// The first of them that does nothing else.
const KEYS: [Code; 5] = [Code::KeyR, Code::KeyT, Code::KeyU, Code::KeyP, Code::KeyN];
/// The server's word for it, and ours.
const REASONS: [(&str, &str); 4] =
    [("cheating", "Cheating"), ("name", "Name"), ("chat", "Chat"), ("leaving", "Leaving or stalling")];

struct Asked {
    who: Player,
    name: String,
    /// Which of the reasons, and the question on its way.
    chosen: Option<(usize, Ticket)>,
    /// What came of it.
    answer: Option<&'static str>,
    age: f32,
}

#[derive(Default)]
pub struct Reports(Option<Asked>);

pub fn report_key(settings: &Settings) -> Option<Code> {
    KEYS.into_iter().find(|k| settings.keys.action(Bind::Key(*k)).is_none())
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
            return match (&self.0, Self::whom(game)) {
                (Some(asked), _) if asked.chosen.is_some() => None,
                (Some(_), _) => {
                    self.0 = None;
                    Some("uiBack")
                }
                (None, Some(who)) => {
                    let name = game.name(Who::Peer(who));
                    self.0 = Some(Asked { who, name, chosen: None, answer: None, age: 0.0 });
                    Some("modalOpen")
                }
                (None, None) => None,
            };
        }
        let asked = self.0.as_mut().filter(|a| a.chosen.is_none())?;
        let nth = nth(code).filter(|n| *n < REASONS.len())?;
        let ask = json!({ "id": asked.who.as_str(), "reason": REASONS[nth].0 });
        asked.chosen = Some((nth, desk.send::<Value>(Method::Post, "/report", &ask)));
        asked.age = 0.0;
        Some("uiClick")
    }

    pub fn step(&mut self, desk: &mut Desk, dt: f32) {
        let Some(asked) = &mut self.0 else { return };
        asked.age += dt;
        if let (Some((_, ticket)), None) = (asked.chosen, asked.answer)
            && let Some(came) = desk.answer::<Value>(ticket)
        {
            asked.answer = Some(came.map_or_else(|e| answer(&e), |_| "Thanks"));
            asked.age = 0.0;
        }
        if asked.age >= if asked.answer.is_some() { THANKS } else { WAITS } {
            self.0 = None;
        }
    }

    pub fn open(&self) -> bool {
        self.0.is_some()
    }

    /// Right above the card it is about.
    pub fn view(&self, ui: &mut Ui) {
        let Some(asked) = &self.0 else { return };
        let at = kit::room_in_match(ui);
        let el = col().inset(at.edge, Len::Auto, Len::Auto, 246.0).min_width(230.0).gap(10.0).inert();
        el.pads(16.0, 13.0, 16.0, 14.0).round(5.0).fill(PANEL).show(ui, |ui| {
            row().gap(9.0).show(ui, |ui| {
                icon(symbols::FLAG.0[0], 21.0).color(DIM).show(ui);
                line(&asked.name, words(20.0)).color(BRIGHT).show(ui);
            });
            if let Some(answer) = asked.answer {
                line(answer, words(22.5)).color(GOLD).show(ui);
                return;
            }
            col().gap(7.0).show(ui, |ui| {
                for (i, (_, word)) in REASONS.iter().enumerate() {
                    let not = asked.chosen.is_some_and(|c| c.0 != i);
                    row().key(i).gap(10.0).opacity(if not { 0.3 } else { 1.0 }).show(ui, |ui| {
                        kit::cap(ui, ["1", "2", "3", "4"][i], 27.0);
                        line(word, kit::TEXT).color(BRIGHT).show(ui);
                    });
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Action;
    use std::collections::HashMap;

    #[test]
    fn a_report_goes_to_the_server_once() {
        let mut settings = Settings::default();
        assert_eq!(report_key(&settings), Some(Code::KeyR));
        settings.keys.set(Action::Boost, 1, Some(Bind::Key(Code::KeyR)));
        assert_eq!(report_key(&settings), Some(Code::KeyT));
        let mut desk = Desk::pretend(HashMap::new());
        let (mut game, mut reports) = (Game::offline("causeway", 1, 0, 1).unwrap(), Reports::default());
        let mut press = |reports: &mut Reports, game: &Game, code| reports.press(code, game, &settings, &mut desk);
        assert_eq!(press(&mut reports, &game, Code::KeyT), None, "nobody got us");
        let back = (game.me.pos, 0.0);
        game.die(Who::Bot(0), back.0, back);
        assert_eq!(press(&mut reports, &game, Code::KeyT), None, "a bot is not reported");
        game.die(Who::Peer(Player::new(b"them").unwrap()), back.0, back);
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
            reports.step(&mut desk, 0.1);
        }
        assert!(!reports.open());
    }
}
