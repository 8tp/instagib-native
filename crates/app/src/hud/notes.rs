//! What is said for a moment: the strips under the clock, 3, 2, 1, Fight!, the captions, and the
//! keys for somebody new. What shows when is `src/screens/live/hud-state.ts`.

use super::*;
use crate::menu::keys_row;

const NOTE_LASTS: f32 = 2.4;
const FIGHT_LASTS: f32 = 0.7;
const HURT_LASTS: f32 = 0.5;
const OVER_LASTS: f32 = 3.0;
/// Matches after which somebody knows the keys, and how much longer they stay in the very first.
pub const ENOUGH: u8 = 3;
const LONGER: f32 = 10.0;
/// A match has begun once it has run for so long.
const SURE: f32 = 0.5;

const SHIELD: Icon = Icon::new(
    "spawn-shield",
    r##"<svg viewBox="-1 0 18 18" fill="currentColor"><path d="M8 0 16 3v6c0 4.5-3 7.5-8 9C3 16.5 0 13.5 0 9V3Z"/></svg>"##,
);

#[derive(Default)]
pub(super) struct Notes {
    /// Said once: a title, what more there is to it, and for how long.
    said: Option<(String, &'static str, f32)>,
    medal: Option<(Medal, f32)>,
    /// Won or lost, and since when.
    over: Option<(bool, f32)>,
    /// The second that is being counted, 0 for the start itself.
    count: Option<(u32, f32)>,
    /// Seconds that nobody can hit us, and how many there were.
    shield: Option<[f32; 2]>,
    map: String,
    /// Seconds this match has run, and how many had begun on this computer before.
    ran: f32,
    before: u8,
}

/// Of a word that lands: how large it is, and how much of it there is. `share`s of its time at
/// which it is smallest and has bounced back.
fn punch(k: f32, [low, high, rest]: [f32; 3]) -> (f32, f32) {
    let part = |from: f32, to: f32| ((k - from) / (to - from)).clamp(0.0, 1.0);
    if k < low {
        let t = part(0.0, low).powi(2);
        (1.7 - 0.77 * t, 0.3 + 0.7 * t)
    } else if k < high {
        (0.93 + 0.11 * (1.0 - (1.0 - part(low, high)).powi(2)), 1.0)
    } else {
        (1.04 - 0.04 * part(high, rest), 1.0)
    }
}

/// What the next kill means once the time is up.
fn overtime(game: &Game) -> Option<String> {
    // Whoever only watches is on nobody's side.
    if game.watch.is_some() || game.time_left().is_none_or(|left| left >= 0.0) {
        return None;
    }
    let (ours, theirs) = game.standing();
    let wins = if game.mode() == Mode::Hill { "Next second wins" } else { "Next kill wins" };
    Some(if ours >= theirs { wins.into() } else { format!("Tied at {theirs}") })
}

/// The server is not there.
pub fn gone(game: &Game) -> Option<&'static str> {
    let status = game.line.as_ref().map(|l| &l.status);
    matches!(status, Some(Status::Lost(_) | Status::Connecting)).then_some("Reconnecting")
}

impl Notes {
    pub fn news(&mut self, game: &Game, news: &News) {
        match news {
            News::Point => {
                let (ours, theirs) = game.standing();
                let more = match ours > theirs {
                    _ if game.mode() == Mode::Hill => "One second to win",
                    true => "One kill to win",
                    false => "Hold the line",
                };
                self.said = Some(("Match point".into(), more, 0.0));
            }
            News::Medal(medal, _) => self.medal = Some((*medal, 0.0)),
            News::Over { won } => self.over = Some((*won, 0.0)),
            _ => {}
        }
    }

    /// `begun`: matches on this computer so far. True once for each that has really begun.
    pub fn step(&mut self, game: &Game, begun: u8, dt: f32) -> bool {
        let id = &game.world.map.head.id;
        if self.map != *id {
            let more = match &game.watch {
                Some(_) => "Watching",
                None if self.map.is_empty() => "Now playing",
                None => "Next map",
            };
            *self = Notes { said: Some((map_name(id).into(), more, 0.0)), before: begun, ..Notes::default() };
            self.map.clone_from(id);
        }
        fn run<T>(what: &mut Option<(T, f32)>, lasts: f32, dt: f32) {
            what.iter_mut().for_each(|w| w.1 += dt);
            what.take_if(|w| w.1 >= lasts);
        }
        self.said.iter_mut().for_each(|s| s.2 += dt);
        self.said.take_if(|s| s.2 >= NOTE_LASTS);
        run(&mut self.medal, NOTE_LASTS, dt);
        run(&mut self.over, OVER_LASTS, dt);

        let counts = game.alive() && game.watch.is_none();
        let second = if counts { game.countdown().ceil() as u32 } else { 0 };
        self.count = match self.count {
            Some((now, age)) if now == second => (now > 0 || age + dt < FIGHT_LASTS).then_some((now, age + dt)),
            Some(_) if counts => Some((second, 0.0)),
            None if second > 0 => Some((second, 0.0)),
            _ => None,
        };
        let safe = game.shield() as f32;
        self.shield = (safe > 0.0).then(|| [safe, self.shield.map_or(safe, |s| s[1]).max(safe)]);

        let was = self.ran;
        if counts && second == 0 {
            self.ran += dt;
        }
        was < SURE && self.ran >= SURE
    }

    /// What stays under the clock until it is over.
    fn stays(&self, game: &Game) -> Option<String> {
        if let Some(words) = gone(game) {
            return Some(words.into());
        }
        if game.watch.is_none() && game.joined && game.alone() {
            let two = game.mode() == Mode::Duel;
            return Some(if two { "Waiting for opponent" } else { "Waiting for players" }.into());
        }
        overtime(game)
    }

    /// Strips, one under the other.
    pub fn strips(&self, ui: &mut Ui, game: &Game) {
        let o = kit::over();
        let strip = || row().height(32.0).pad_x(12.0).round(4.0).fill(o.panel);
        let note = |ui: &mut Ui, words: &str| {
            strip().key(words).show(ui, |ui| _ = kit::on_panel(words, kit::TEXT, o.text).show(ui));
        };
        let stays = self.stays(game);
        if let Some(stays) = &stays {
            note(ui, stays);
        }
        if let Some(watch) = &game.watch {
            let over = watch.over.then_some("Match over, they choose the next map");
            row().height(38.0).pad_x(12.0).gap(9.0).round(4.0).fill(o.panel).show(ui, |ui| {
                icon(symbols::EYE.0[0], 23.0).color(o.text).show(ui);
                let whose = if watch.who.is_some() { game.name_of(Who::Me) } else { "Nobody is playing" };
                kit::on_panel(whose, words(21.0), o.text).show(ui);
            });
            if let Some(words) = over.or(self.said.as_ref().map(|s| s.0.as_str())) {
                note(ui, words);
            }
            return;
        }
        if let Some([left, whole]) = self.shield {
            strip().key("shield").gap(7.0).clip().show(ui, |ui| {
                icon(SHIELD, 15.0).color(o.text).show(ui);
                kit::on_panel("Spawn shield", kit::TEXT, o.text).show(ui);
                let share = pct(100.0 * left / whole);
                block().inset(0.0, Len::Auto, Len::Auto, 0.0).width(share).height(4.0).fill(o.text).leaf(ui);
            });
        } else if let (None, Some((words, ..))) = (stays, &self.said) {
            note(ui, words);
        }
    }

    pub fn count(&self, ui: &mut Ui, calm: bool) {
        let Some((second, age)) = self.count else { return };
        let (grow, seen) = match second {
            0 if calm => (1.0, 1.0 - ((age - 0.55) / 0.15).clamp(0.0, 1.0)),
            _ if calm => (1.0, (age / 0.1).min(1.0)),
            0 => {
                let k = age / FIGHT_LASTS;
                let (grow, seen) = punch(k, [0.13, 0.24, 0.36]);
                let gone = ((k - 0.72) / 0.28).clamp(0.0, 1.0);
                (grow - 0.06 * gone, seen - gone)
            }
            _ => punch(age / 0.26, [0.35, 0.65, 1.0]),
        };
        let wide = row().width(pct(100.0)).justify(Justify::Center).inert().at(0.0, 94.0);
        wide.scale(grow).opacity(seen).show(ui, |ui| {
            if second == 0 {
                on_match("Fight!", big(118.0), GOLD).show(ui);
            } else {
                count_on_match(second, big(158.0), BRIGHT).show(ui);
            }
        });
    }

    /// What is heard, for whoever cannot hear it.
    fn spoken(&self, game: &Game) -> Option<String> {
        if let Some((won, _)) = self.over {
            return Some(if won { "Victory" } else { "Defeat" }.into());
        }
        if game.vote.is_some() {
            return None;
        }
        if game.watch.is_none() && game.countdown() > 0.0 {
            return Some("Match starting".into());
        }
        let with = |title: &str, more: &str| if more.is_empty() { title.into() } else { format!("{title}: {more}") };
        match (self.medal, &self.said) {
            // The newer one.
            (Some((medal, age)), said) if said.as_ref().is_none_or(|s| age <= s.2) => {
                Some(with(medal.words(), medal.more()))
            }
            (_, Some((title, more, _))) => Some(with(title, more)),
            _ => None,
        }
    }

    pub fn captions(&self, ui: &mut Ui, game: &Game) {
        let o = kit::over();
        let Some(words) = self.spoken(game) else { return };
        let wide = row().inset(0.0, Len::Auto, 0.0, 128.0).justify(Justify::Center).inert();
        wide.show(ui, |ui| {
            let el = row().pad_x(19.0).pad_y(10.0).round(4.0).fill(o.panel);
            el.show(ui, |ui| _ = kit::on_panel(&words, super::words(24.0), o.text).show(ui));
        });
    }

    /// Through 3, 2, 1, and in the very first match ten seconds longer.
    pub fn keys(&self, ui: &mut Ui, game: &Game, settings: &Settings, busy: bool) {
        let longer = self.before == 0 && self.ran > 0.0 && self.ran < LONGER;
        let counts = game.countdown() > 0.0;
        if self.before < ENOUGH && !busy && !game.ranked && game.watch.is_none() && (counts || longer) {
            keys_row(ui, settings, "Scores", (if settings.speed { 78.0 } else { 30.0 }, 17.0));
        }
    }
}

/// The edges are red for a moment.
pub(super) fn hurt(ui: &mut Ui, age: f32) {
    const NAME: &str = "hurt";
    if age >= HURT_LASTS {
        return;
    }
    let id = ui.res.images.get(NAME);
    if ui.res.images.state(id) != ImageState::Ready {
        ui.res.images.set(NAME, Some(edges()));
    }
    ui.canvas(block().cover().opacity(1.0 - age / HURT_LASTS).inert(), |p, size| {
        p.image(id, size.to_rect(), Corners::SQUARE, 1.0);
    });
}

/// Nothing in the middle, and from two fifths of the way to the corners on more and more.
fn edges() -> ImageData {
    let (w, h) = (128, 72);
    let far = |i: u32, n: u32| (i as f32 + 0.5) - n as f32 / 2.0;
    let corner = (w as f32 / 2.0).hypot(h as f32 / 2.0);
    let texel = |i: u32| {
        let share = far(i % w, w).hypot(far(i / w, h)) / corner;
        let alpha = ((share - 0.4) / 0.6).clamp(0.0, 1.0) * 0.34;
        [207, 74, 58, (alpha * 255.0).round() as u8]
    };
    ImageData::one_size(w, h, (0..w * h).flat_map(texel).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::Against;

    const DT: f32 = 0.05;

    fn run(game: &mut Game, notes: &mut Notes, begun: u8, seconds: f32) -> (Vec<String>, usize) {
        let (mut words, mut began) = (Vec::new(), 0);
        for _ in 0..(seconds / DT).round() as u32 {
            game.step_time(DT.into(), game.at + 50_000_000, &mut Default::default);
            for news in std::mem::take(&mut game.news) {
                notes.news(game, &news);
            }
            began += usize::from(notes.step(game, begun, DT));
            let now = match notes.count {
                Some((0, _)) => "Fight!".into(),
                Some((n, _)) => n.to_string(),
                None => String::new(),
            };
            if words.last() != Some(&now) {
                words.push(now);
            }
        }
        (words, began)
    }

    #[test]
    fn three_two_one_fight() {
        let mut game = Game::offline("causeway", Against { mode: Mode::Ffa, bots: 0, skill: 0 }, 1).unwrap();
        let mut notes = Notes::default();
        let (words, began) = run(&mut game, &mut notes, 0, 5.0);
        assert_eq!(words, ["3", "2", "1", "Fight!", ""]);
        assert_eq!((began, notes.before), (1, 0));
        assert_eq!(run(&mut game, &mut notes, 1, 5.0), (vec![String::new()], 0), "once for each match");
    }

    #[test]
    fn the_captions_say_the_newest() {
        let mut game = Game::offline("causeway", Against { mode: Mode::Ffa, bots: 1, skill: 0 }, 1).unwrap();
        let mut notes = Notes::default();
        run(&mut game, &mut notes, 3, 1.0);
        assert_eq!(notes.spoken(&game).as_deref(), Some("Match starting"));
        run(&mut game, &mut notes, 3, 3.0);
        assert_eq!(notes.spoken(&game), None);
        game.frags = 24;
        run(&mut game, &mut notes, 3, 0.1);
        assert_eq!(notes.spoken(&game).as_deref(), Some("Match point: One kill to win"));
        notes.news(&game, &News::Medal(Medal::DoubleKill, 2));
        assert_eq!(notes.spoken(&game).as_deref(), Some("Double Kill: ×2"));
        game.over(Who::Me);
        run(&mut game, &mut notes, 3, 0.1);
        assert_eq!(notes.spoken(&game).as_deref(), Some("Victory"));
    }

    #[test]
    fn a_word_lands_and_rests() {
        let at = |k| punch(k, [0.35, 0.65, 1.0]);
        assert_eq!(at(0.0), (1.7, 0.3));
        assert!((at(0.35).0 - 0.93).abs() < 1e-5 && (at(0.65).0 - 1.04).abs() < 1e-5);
        assert!((at(5.0).0 - 1.0).abs() < 1e-5 && at(5.0).1 == 1.0);
    }
}
