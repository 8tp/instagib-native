//! Achievements, from the moment they are earned until somebody has seen them: at once in a match, with
//! the results what its last kill brought, and whatever is left in the menu, also after the program was
//! closed. `src/profile/feat-bus.ts`, `FeatToasts.tsx`, `use-feat-toasts.ts`, `src/notes.ts`.

use std::collections::{HashSet, VecDeque};

use aim_ui::prelude::*;
use ig_shell::kit;
use ig_shell::{Ask, Cx, Page};
use serde_json::Value;

use crate::art::medal_of;
use crate::card::medal;
use crate::known::known;

const FILE: &str = "feats";

/// In a match. Seconds one of them stays, and after how many it has been seen.
const SHOW: f64 = 4.2;
const SEEN: f64 = 1.5;
const COMES: f32 = 0.16;
const GOES: f32 = 0.3;
/// The last kill may have earned it: then the match is over before it shows.
const LAST: f64 = 0.15;

/// In the menu, as notes: once it stands, so long each, and no more of them in a row.
const BACK: f64 = 0.4;
const NOTE: f64 = 2.74;
const READ: f64 = 1.2;
const MOST: usize = 3;

/// What a message or an answer names, as `["first_frag"]` or `[{ "id": "first_frag" }]`.
fn named(list: Option<&Value>) -> impl Iterator<Item = &str> {
    let all = list.and_then(Value::as_array).into_iter().flatten();
    all.filter_map(|v| v.as_str().or_else(|| v.get("id")?.as_str()))
}

#[derive(Default)]
pub struct Earned {
    /// Whose they are: `Desk::person`, and the account they are kept under. A guest's last as long as
    /// the program runs.
    person: u32,
    name: String,
    /// The server keeps something for us.
    somebody: bool,
    /// Nobody has seen them yet.
    waiting: Vec<String>,
    /// Every one that was named: a match says it at once, and says it again when it is over.
    told: HashSet<String>,
    edge: Edge,
    notes: Notes,
}

/// In a match: one at a time, under the score. With each, from when on or since when.
#[derive(Default)]
struct Edge {
    next: VecDeque<(String, f64)>,
    now: Option<(String, f64)>,
}

/// In the menu.
#[derive(Default)]
struct Notes {
    since: Option<f64>,
    said: HashSet<String>,
    next: VecDeque<Vec<String>>,
    now: Option<(Vec<String>, f64)>,
}

impl Earned {
    /// Earned and not seen yet.
    pub fn waiting(&self) -> &[String] {
        &self.waiting
    }

    pub fn seen(&mut self, ids: &[String], cx: &Cx) {
        let before = self.waiting.len();
        self.waiting.retain(|id| !ids.contains(id));
        if self.waiting.len() != before {
            self.save(cx);
        }
    }

    fn save(&self, cx: &Cx) {
        if !self.name.is_empty() {
            cx.keep.write(FILE, &(&self.name, &self.waiting));
        }
    }

    pub fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) {
        match kind {
            "achievement" => self.hear(named(message.get("ids")), cx),
            // Those no message came for, as for the first match won. Of a match alone all of them.
            "progression" if message.get("saved") != Some(&Value::Bool(false)) => {
                self.hear(named(message.get("achievements")), cx);
            }
            _ => {}
        }
    }

    fn hear<'a>(&mut self, ids: impl Iterator<Item = &'a str>, cx: &mut Cx) {
        self.whose(cx);
        let before = self.waiting.len();
        for id in ids.filter(|id| self.somebody && known().feat(id).is_some()) {
            if self.told.insert(id.into()) {
                self.waiting.push(id.into());
                self.edge.next.push_back((id.into(), cx.now + LAST));
            }
        }
        if self.waiting.len() != before {
            self.save(cx);
        }
    }

    /// Somebody else signed in, or nobody is any more: what is left was theirs. A guest who signs up
    /// takes it along.
    fn whose(&mut self, cx: &Cx) {
        let (person, me) = (cx.desk.person(), cx.desk.me());
        if self.person != person {
            *self = Earned { person, ..Earned::default() };
        }
        self.somebody = me.signed_in() || me.guest;
        let Some(user) = me.user.as_ref().filter(|u| me.known && u.username != self.name) else { return };
        self.name.clone_from(&user.username);
        let (name, left): (String, Vec<String>) = cx.keep.read(FILE);
        let left = left.into_iter().filter(|id| name == self.name && known().feat(id).is_some());
        let old: Vec<String> = left.filter(|id| self.told.insert(id.clone())).collect();
        self.waiting.splice(0..0, old);
        self.save(cx);
    }

    pub fn step(&mut self, page: Option<Page>, cx: &mut Cx) {
        self.whose(cx);
        let answers = cx.desk.earned();
        self.hear(answers.iter().map(String::as_str), cx);
        let inside = matches!(page, Some(Page::Match | Page::Plaza | Page::Machine));
        let playing = cx.lobby.playing || inside;
        if playing && !cx.lobby.over {
            self.in_match(inside, cx);
        } else {
            self.edge = Edge::default();
        }
        if playing || page == Some(Page::Results) {
            self.notes = Notes::default();
        } else {
            self.in_menu(cx);
        }
    }

    fn in_match(&mut self, inside: bool, cx: &mut Cx) {
        if let Some((id, since)) = self.edge.now.take() {
            let seen = cx.now - since >= SEEN;
            if seen {
                self.seen(std::slice::from_ref(&id), cx);
            }
            match inside {
                true if cx.now - since < SHOW => self.edge.now = Some((id, since)),
                // The pause lies over it.
                false if !seen => self.edge.next.push_front((id, cx.now)),
                _ => {}
            }
        }
        if !inside || self.edge.now.is_some() || self.edge.next.front().is_none_or(|(_, from)| *from > cx.now) {
            return;
        }
        self.edge.now = self.edge.next.pop_front().map(|(id, _)| (id, cx.now));
        cx.sound("achievement");
        cx.sound("say/achievement");
    }

    fn in_menu(&mut self, cx: &mut Cx) {
        if cx.now - *self.notes.since.get_or_insert(cx.now) < BACK {
            return;
        }
        if let Some((ids, since)) = self.notes.now.take() {
            let read = cx.now - since >= READ;
            if read {
                self.seen(&ids, cx);
            }
            if cx.lobby.held {
                // A case is being opened, and it comes after that.
                if !read {
                    self.notes.next.push_front(ids);
                }
            } else if cx.now - since < NOTE {
                self.notes.now = Some((ids, since));
                return;
            }
        }
        if cx.lobby.held {
            return;
        }
        if self.notes.next.is_empty() {
            let said = &mut self.notes.said;
            let mut fresh: VecDeque<String> = self.waiting.iter().filter(|id| !said.contains(*id)).cloned().collect();
            said.extend(fresh.iter().cloned());
            let alone = if fresh.len() > MOST { MOST - 1 } else { fresh.len() };
            self.notes.next.extend(fresh.drain(..alone).map(|id| vec![id]));
            self.notes.next.extend((!fresh.is_empty()).then(|| fresh.into()));
        }
        let Some(ids) = self.notes.next.pop_front() else { return };
        let all = || ids.iter().filter_map(|id| known().feat(id));
        let words = match ids.as_slice() {
            [_] => all().next().map_or(String::new(), |f| f.name.clone()),
            _ => format!("+{} achievements", ids.len()),
        };
        cx.ask(Ask::Earned { words, coins: all().map(|f| f.credits).sum() });
        cx.sound("achievement");
        self.notes.now = Some((ids, cx.now));
    }

    /// The one at the left edge of the match.
    pub fn view(&self, ui: &mut Ui, page: Page, cx: &Cx) {
        let Some((id, since)) = &self.edge.now else { return };
        let (Some(feat), Some(art)) = (known().feat(id), medal_of(id, true)) else { return };
        if !matches!(page, Page::Match | Page::Plaza | Page::Machine) {
            return;
        }
        let t = (cx.now - since) as f32;
        let seen = Curve::OUT.at((t / COMES).min(1.0)) * ((SHOW as f32 - t) / GOES).clamp(0.0, 1.0);
        let (o, room) = (kit::over(), kit::room_in_match(ui));
        let plate = row().key(id).at(room.edge, 0.26 * room.h).gap(14.0).align(Align::Center);
        let plate = plate.pads(12.0, 10.0, 18.0, 10.0).corners(kit::ROUND).fill(o.panel).opacity(seen).inert();
        plate.show(ui, |ui| {
            medal(ui, art, 52.0);
            col().gap(3.8).max_width(244.0).show(ui, |ui| {
                for (words, style) in [(&feat.name, kit::MID), (&feat.how, kit::CONTROL.line_height(1.2))] {
                    let words = text(words, style).color(o.text);
                    kit::edge(style.size).into_iter().flatten().fold(words, |it, edge| it.shadow(edge)).show(ui);
                }
            });
        });
        ui.keep_animating();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ig_desk::Desk;
    use ig_shell::{Keep, Lobby};
    use serde_json::json;

    use super::*;

    struct Try {
        desk: Desk,
        keep: Keep,
        lobby: Lobby,
        now: f64,
        earned: Earned,
    }

    impl Try {
        fn new(keep: Keep) -> Try {
            let me = HashMap::from([("/auth/me".into(), json!({ "user": { "username": "vex" } }))]);
            let mut desk = Desk::pretend(me);
            desk.step();
            Try { desk, keep, lobby: Lobby::default(), now: 10.0, earned: Earned::default() }
        }

        fn with(&mut self, f: impl FnOnce(&mut Earned, &mut Cx)) -> Vec<Ask> {
            let (mut asks, mut dolls) = (Vec::new(), Vec::new());
            let mut cx = Cx {
                desk: &mut self.desk,
                asks: &mut asks,
                dolls: &mut dolls,
                keep: &self.keep,
                now: self.now,
                clock: 0.0,
                calm: false,
                fine: true,
                online: true,
                name: "vex",
                lobby: &self.lobby,
            };
            f(&mut self.earned, &mut cx);
            asks
        }

        /// So many seconds on this page, and what was said on it.
        fn run(&mut self, page: Page, seconds: f64) -> Vec<String> {
            let mut said = Vec::new();
            for _ in 0..(seconds / 0.05).round() as usize {
                self.now += 0.05;
                said.extend(self.with(|e, cx| e.step(Some(page), cx)).into_iter().filter_map(|ask| match ask {
                    Ask::Earned { words, .. } => Some(words),
                    Ask::Sound("say/achievement", _) => Some("aloud".into()),
                    _ => None,
                }));
            }
            said
        }

        fn hear(&mut self, ids: &[&str]) {
            let message = json!({ "ids": ids });
            self.with(|e, cx| e.heard("achievement", &message, cx));
        }
    }

    #[test]
    fn what_a_match_has_shown_comes_nowhere_else() {
        let mut t = Try::new(Keep(None));
        t.lobby.playing = true;
        t.hear(&["first_frag", "first_head"]);
        assert_eq!(t.run(Page::Match, 1.0), ["aloud"]);
        assert_eq!(t.earned.waiting().len(), 2, "a second is too short to see one");
        assert_eq!(t.run(Page::Match, 3.0), [""; 0]);
        assert_eq!(t.earned.waiting(), ["first_head"]);
        // The pause takes it away before it was seen, and it comes again after that.
        assert_eq!(t.run(Page::Match, 1.0), ["aloud"]);
        assert!(t.run(Page::Pause, 9.0).is_empty() && t.earned.waiting().len() == 1);
        assert_eq!(t.run(Page::Match, 2.0), ["aloud"]);
        let bill = json!({ "achievements": [{ "id": "first_frag" }, { "id": "first_head" }] });
        t.with(|e, cx| e.heard("progression", &bill, cx));
        assert!(t.earned.waiting().is_empty(), "the bill names them again");
    }

    #[test]
    fn the_last_kill_s_wait_for_the_results_and_then_for_the_menu() {
        let mut t = Try::new(Keep(None));
        t.lobby.playing = true;
        t.hear(&["first_frag"]);
        t.lobby.over = true;
        assert!(t.run(Page::Match, 3.0).is_empty());
        assert!(t.run(Page::Results, 3.0).is_empty());
        assert_eq!(t.earned.waiting(), ["first_frag"], "the results show what waits");
        t.lobby = Lobby::default();
        assert_eq!(t.run(Page::Home, 1.0), ["Contact"]);
        assert_eq!(t.earned.waiting().len(), 1);
        // A case that is opened takes it away again.
        t.lobby.held = true;
        assert!(t.run(Page::Cases, 5.0).is_empty());
        t.lobby.held = false;
        assert_eq!(t.run(Page::Cases, 3.0), ["Contact"]);
        assert!(t.earned.waiting().is_empty());
    }

    #[test]
    fn many_come_as_two_and_the_rest_and_outlast_the_program() {
        let folder = std::env::temp_dir().join(format!("ig-feats-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let keep = Keep(Some(folder.clone()));
        let ids: Vec<&str> = known().feats.all.iter().take(5).map(|f| f.id.as_str()).collect();
        let mut t = Try::new(keep.clone());
        t.hear(&[&ids[..], &["nothing.of.the.kind"]].concat());
        let mut t = Try::new(keep.clone());
        let said = t.run(Page::Home, 9.0);
        assert_eq!(said.len(), 3);
        assert_eq!((said[0].as_str(), said[2].as_str()), ("Contact", "+3 achievements"));
        let mut t = Try::new(keep);
        assert!(t.run(Page::Home, 9.0).is_empty(), "all of them were seen");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
