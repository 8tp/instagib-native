//! After a match: everyone on a block, the more kills the higher. Above them what it paid, below them
//! the vote, the Locker and the way out. The app says that a match is over with [`Ended`]; what it was
//! worth the server tells us itself. `src/screens/results` of the web game.

use std::collections::HashSet;

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::kit::{self, CREAM, Tone, slab};
use ig_shell::{Ask, Cx, Mode, Page};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::You;
use crate::earned::Earned;
use crate::juice::Air;
use crate::known::{paint, slab_color};
use crate::line::RankedLine;
use crate::parts::INK;
use crate::report::Report;
use crate::wire::{CASES, CasesSaid};

mod flat;
mod gains;
mod go;
mod news;
mod pays;
mod peek;
mod raised;
mod rated;
mod row;
mod vote;

// --- what the page is told

/// A match that has just ended, for us.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Ended {
    pub map: String,
    pub mode: Mode,
    /// It was played on a server. Otherwise there is "Play again" where no vote is.
    pub online: bool,
    pub ranked: bool,
    /// The server will say what it was worth: a `progression` is waited for.
    pub pays: bool,
    /// Everybody who was there at the end, and of a duel also whoever left it.
    pub players: Vec<Stood>,
    /// What the teams had, red and blue, with the kills of those who had left.
    pub sides: Option<[u32; 2]>,
    pub winner: Winner,
    pub vote: Option<Ballot>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stood {
    /// As the server calls them: the votes name it.
    pub id: String,
    pub name: String,
    /// On the hill: their seconds.
    pub kills: u32,
    pub deaths: u32,
    pub me: bool,
    pub bot: bool,
    /// They went away before the end.
    pub left: bool,
    /// 0 is red.
    pub team: Option<u8>,
    /// They aim with a controller.
    pub pad: bool,
    pub looks: Loadout,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Winner {
    /// Nobody said: the kills do.
    #[default]
    Count,
    Nobody,
    /// By their id.
    Player(String),
    Team(u8),
}

/// The vote for the next map.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Ballot {
    pub maps: Vec<(String, Mode)>,
    /// Who wants which map.
    pub by: Vec<(String, String)>,
    /// By the server's clock, in milliseconds.
    pub ends_at: f64,
}

impl Ballot {
    fn votes(&self, map: &str) -> usize {
        self.by.iter().filter(|(_, m)| m == map).count()
    }
}

impl Ended {
    /// The same for `Pages::heard`, for whoever has the pages only as such.
    pub fn message(&self) -> Value {
        let who = |p: &Stood| {
            let looks: serde_json::Map<String, Value> = p
                .looks
                .iter()
                .filter_map(|(slot, look)| {
                    Some((serde_json::to_value(slot).ok()?.as_str()?.to_owned(), serde_json::to_value(look).ok()?))
                })
                .collect();
            json!({
                "id": p.id, "name": p.name, "kills": p.kills, "deaths": p.deaths,
                "me": p.me, "bot": p.bot, "left": p.left, "team": p.team, "looks": looks,
            })
        };
        let winner = match &self.winner {
            Winner::Count => json!("count"),
            Winner::Nobody => json!("nobody"),
            Winner::Player(id) => json!({ "player": id }),
            Winner::Team(team) => json!({ "team": team }),
        };
        let vote = self.vote.as_ref().map(|v| {
            let maps: Vec<_> = v.maps.iter().map(|(map, mode)| (map, mode.name())).collect();
            json!({ "maps": maps, "by": v.by, "ends_at": v.ends_at })
        });
        json!({
            "type": "match-ended", "map": self.map, "mode": self.mode.name(), "online": self.online,
            "ranked": self.ranked, "pays": self.pays, "players": self.players.iter().map(who).collect::<Vec<_>>(),
            "sides": self.sides, "winner": winner, "vote": vote,
        })
    }
}

// --- the page

/// So long the page waits for what the match paid, after the row has come up.
const WAIT: f64 = 6.0;
/// So long the map that won is seen.
const CROWN: f64 = 1.5;
/// Heads beside a map on the small vote, ours with them.
const VOTERS: usize = 5;
/// A photo that has not come yet, and what lies over it.
const DUSK: Color = Color::hex(0x342146);

/// The next match, on this map.
struct Next {
    map: String,
    starts: f64,
    /// Since when the map that won is shown, and whether that was heard.
    since: Option<f64>,
    heard: bool,
}

/// Somebody who wants a map, and the picture of their head.
struct Voter {
    id: String,
    me: bool,
    head: String,
}

#[derive(Default)]
pub struct Results {
    ended: Option<Ended>,
    row: Option<flat::Flat>,
    /// It on the map that was played. Without this it is the flat one over a photo, and stays so.
    raised: Option<raised::Raised>,
    /// Which page is shown.
    page: Option<Page>,
    /// When the row began to come up. None: it has not been looked at yet.
    begun: Option<f64>,
    /// Our colour, for slabs, and our head.
    color: Color,
    head: String,

    // What the server said. It may come before the match is said to be over.
    gains: Option<Option<gains::Gains>>,
    result: Option<Value>,

    moved: Option<rated::Moved>,
    pays: Option<pays::Pays>,
    /// Nothing came in time: what comes now is not shown any more.
    late: bool,
    news: news::News,
    air: Air,

    /// The vote is open, and has just been opened.
    voting: bool,
    fresh_vote: bool,
    mine: Option<String>,
    hops: vote::Hops,
    next: Option<Next>,

    /// The case page was opened from here, and no free one was left on it.
    at_cases: bool,
    emptied: bool,
    peek: peek::Peek,
    /// The first button is to have the keyboard.
    fresh: bool,
}

impl Results {
    pub fn ended(&mut self, ended: Ended) {
        // What the server said of it may already be here.
        let (gains, result) = (self.gains.take(), self.result.take());
        *self = Results { gains, result, page: self.page, fresh: true, ..Results::default() };
        if let Some(me) = ended.players.iter().find(|p| p.me) {
            self.color = slab_color(paint(&me.name, &me.looks));
            self.head = ig_shell::portrait::head(&me.name, &me.looks);
            let by = ended.vote.iter().flat_map(|v| &v.by);
            self.mine = by.filter(|(who, _)| *who == me.id).map(|(_, map)| map.clone()).next_back();
        }
        let row = row::row_of(&ended);
        self.raised = raised::Raised::new(&row, &ended.map);
        self.row = Some(flat::Flat::new(row));
        self.ended = Some(ended);
    }

    /// Somebody voted. Alone the time gets shorter with it.
    pub fn votes(&mut self, by: Vec<(String, String)>, ends_at: f64) {
        let Some(ended) = &mut self.ended else { return };
        let me = ended.players.iter().find(|p| p.me).map(|p| &p.id);
        if let Some((_, map)) = by.iter().find(|(who, _)| Some(who) == me) {
            self.mine = Some(map.clone());
        }
        if let Some(vote) = &mut ended.vote {
            (vote.by, vote.ends_at) = (by, ends_at);
        }
    }

    /// The next match is on. Whoever votes sees the map first, and a case is opened to its end: the page
    /// asks for the match itself, with `Ask::Resume`.
    pub fn next_map(&mut self, map: &str, starts: f64) {
        if self.ended.is_some() {
            self.next = Some(Next { map: map.into(), starts, since: None, heard: false });
        }
    }

    pub fn heard(&mut self, kind: &str, message: &Value) {
        match kind {
            "match-ended" => {
                if let Ok(ended) = Ended::deserialize(message) {
                    self.ended(ended);
                }
            }
            "match-votes" => {
                let by = message.get("by").map(Vec::deserialize).and_then(Result::ok).unwrap_or_default();
                let now = self.ballot().map_or(0.0, |b| b.ends_at);
                self.votes(by, message.get("ends_at").and_then(Value::as_f64).unwrap_or(now));
            }
            "match-next" => {
                let map = message.get("map").and_then(Value::as_str).unwrap_or_default();
                self.next_map(map, message.get("starts").and_then(Value::as_f64).unwrap_or(0.0));
            }
            "progression" => {
                if let Some(gains) = gains::gains(message) {
                    self.gains = Some(gains);
                }
            }
            "ranked-result" => self.result = Some(message.clone()),
            _ => {}
        }
    }

    pub fn opened(&mut self, page: Page, cx: &mut Cx) {
        self.page = Some(page);
        self.peek.shut();
        self.air.clear();
        if page == Page::Match || page == Page::Home {
            // Another match, or none.
            *self = Results { page: Some(page), ..Results::default() };
        } else if page == Page::Cases {
            self.at_cases = true;
        } else if page == Page::Results {
            self.fresh = true;
            if self.at_cases {
                cx.desk.refresh(CASES);
            }
        }
    }

    pub fn step(&mut self, cx: &mut Cx) {
        let Some(next) = &mut self.next else { return };
        let go = match self.page {
            // Whoever opens a case or signs in gets to the end of it.
            Some(Page::Cases) => !cx.lobby.held,
            Some(Page::Account) => false,
            Some(Page::Results) if self.voting => {
                let since = *next.since.get_or_insert(cx.now);
                cx.now - since >= CROWN
            }
            _ => true,
        };
        if go {
            self.next = None;
            cx.ask(Ask::Resume);
        }
    }

    fn ballot(&self) -> Option<&Ballot> {
        self.ended.as_ref()?.vote.as_ref().filter(|v| !v.maps.is_empty())
    }

    /// The maps of the vote are not all of one mode: then it is said.
    fn several(&self) -> bool {
        self.ballot().is_some_and(|b| b.maps.iter().map(|m| m.1).collect::<HashSet<_>>().len() > 1)
    }

    /// Who wants this map: we first, then those who stand in the row.
    fn voters(&self, map: &str) -> Vec<Voter> {
        let players = self.ended.iter().flat_map(|e| &e.players);
        let mine =
            (self.mine.as_deref() == Some(map)).then(|| Voter { id: "me".into(), me: true, head: self.head.clone() });
        let by = |id: &str| self.ballot().is_some_and(|b| b.by.iter().any(|(who, m)| who == id && m == map));
        let others = players.filter(|p| !p.me && by(&p.id));
        let head = |p: &Stood| Voter { id: p.id.clone(), me: false, head: ig_shell::portrait::head(&p.name, &p.looks) };
        mine.into_iter().chain(others.map(head)).collect()
    }

    pub fn view(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        you: &You,
        line: &mut RankedLine,
        report: &mut Report,
        earned: &mut Earned,
    ) {
        kit::wear_match();
        let edge = kit::room(ui).edge;
        line.said = !self.voting && self.ended.as_ref().is_some_and(|e| e.ranked && e.vote.is_none());
        let voting = self.voting && self.ballot().is_some();
        // (The vote lies over the photo.)
        let ready = match self.raised.as_mut().filter(|_| !voting).map(|r| r.ready(ui, cx)) {
            Some(Ok(ready)) => ready,
            Some(Err(())) => {
                self.raised = None;
                true
            }
            None => true,
        };
        if self.raised.is_some() && !voting {
            raised::shade(ui);
        } else {
            block().cover().fill(DUSK).leaf(ui);
            if let Some(ended) = &self.ended {
                kit::image(ui, block().cover(), &ended.map);
            }
            block().cover().fill(DUSK.alpha(0.55)).leaf(ui);
        }
        if voting {
            self.vote(ui, cx, edge);
            return;
        }
        if let Some(sides) = self.row.as_ref().and_then(|r| r.row.sides) {
            flat::score(ui, sides);
        }
        if ready {
            self.stand(ui, cx, (you, line, earned), edge);
        }
        self.go(ui, cx, line, edge);
        self.peek.view(ui, cx, report);
        self.air.show(ui, cx.now);
        if std::mem::take(&mut self.fresh) {
            ui.focus_quietly(go::first());
        }
    }

    /// The row, and what the match was worth above it.
    fn stand(&mut self, ui: &mut Ui, cx: &mut Cx, of: (&You, &RankedLine, &mut Earned), edge: f32) {
        if self.begun.is_none()
            && let Some(row) = self.row.take()
        {
            self.row = Some(row.timed(self.raised.is_some() && !cx.fine));
        }
        let begun = *self.begun.get_or_insert(cx.now);
        let t = if cx.calm { f32::MAX } else { (cx.now - begun) as f32 };
        if let Some(row) = &mut self.row {
            row.hear(ui, cx, &mut self.air, t);
            let pressed = match &mut self.raised {
                Some(raised) => raised.view(ui, cx, row, t),
                None => row.view(ui, t),
            };
            if let Some(who) = pressed.map(|i| &row.row.spots[i].who) {
                self.peek.open(who, ui, cx);
            }
        }
        self.worth(ui, cx, of, edge, begun, t);
    }

    /// Everything above the row, one after another: the rating, the coins, the medals.
    fn worth(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        (you, line, earned): (&You, &RankedLine, &mut Earned),
        edge: f32,
        begun: f64,
        t: f32,
    ) {
        let (Some(ended), Some(row)) = (&self.ended, &self.row) else { return };
        let (ranked, teams, pays) = (ended.ranked, row.row.sides.is_some(), ended.pays);
        let up = t >= row.up;
        // For medals.
        let room = if teams || ranked { 2 } else { 3 };
        // Since the row stands.
        let since = cx.now - begun - if cx.calm { 0.0 } else { f64::from(row.up) };
        let waited = since > WAIT;

        if let (true, None, Some(said)) = (up && ranked, &self.moved, &self.result) {
            let text = |key: &str| said.get(key).and_then(Value::as_str).unwrap_or_default();
            let me = ended.players.iter().find(|p| p.me);
            let won = me.map_or(text("winnerName") == you.name, |me| {
                text("winnerId") == me.id || text("winnerName") == me.name
            });
            self.moved = gains::rated(said, won).map(|r| rated::Moved::new(r, cx.now));
        }
        // The rating stands: now the coins.
        let told = match &self.moved {
            Some(moved) => moved.time(cx) >= moved.end,
            None => !ranked || waited,
        };
        self.late |= up && self.gains.is_none() && waited;
        if let (true, None, Some(Some(g))) = (up && told && !self.late, &self.pays, &self.gains) {
            self.pays = Some(pays::Pays::new(g.clone(), cx.now));
        }
        let landed = self.pays.as_ref().is_some_and(|p| p.time(cx) >= p.end);
        let nothing = !pays || matches!(self.gains, Some(None));
        if up && told && (landed || self.late || nothing) {
            if !earned.waiting().is_empty() {
                let seen = self.news.feats(earned.waiting(), cx.now, room);
                earned.seen(&seen, cx);
            }
            if let Some(Some(g)) = self.gains.as_ref().filter(|_| !nothing) {
                self.news.shelf(&g.shelf, cx.now);
            }
        }
        if up && !(landed || self.late || nothing) {
            // Something is still to come.
            ui.wake_at(ui.now() + 0.1);
        }

        if let Some(moved) = &mut self.moved {
            let again = line.rematch.as_ref().filter(|(_, off)| off.is_none());
            let again = again.map_or("", |(f, _)| crate::known::known().worth(f.counts));
            moved.view(ui, cx, &mut self.air, edge, again);
        }
        if let Some(pays) = &mut self.pays {
            pays.view(ui, cx, &mut self.air, edge, self.color);
        } else if matches!(self.gains, Some(None)) && !you.signed {
            let one = slab("Register to earn coins").tone(Tone::Paper).min_height(50.0);
            row_at_top(edge).show(ui, |ui| {
                if one.show(ui).clicked {
                    cx.open(Page::Account);
                }
            });
        }
        self.news.view(ui, cx, &mut self.air, edge, room);
    }

    /// What is left to open was asked for again when they came back.
    fn cases(&mut self, cx: &mut Cx) {
        if self.at_cases
            && let Some(said) = cx.desk.get::<CasesSaid>(CASES).now
        {
            self.emptied = said.free_rolls == 0 && !said.daily_available;
        }
    }
}

fn row_at_top(edge: f32) -> El {
    row().inset(Len::Auto, 28.0, edge, Len::Auto).height(58.0)
}

/// Words on the scene, which is never as quiet as the menu's room.
fn on_scene(s: &str, style: TextStyle) -> Text<'_> {
    let below = Shadow { offset: vec2(0.0, 0.08 * style.size), ..Shadow::glow(0.0, INK) };
    line(s, style).color(CREAM).shadow(Shadow::glow(0.3 * style.size, INK.alpha(0.7))).shadow(below)
}

/// A bar that was already so full, and what came with this match.
fn track(p: &mut Painter, at: Rect, had: f32, fresh: f32, color: Color) {
    let part = |k: f32| Rect { w: at.w * k.clamp(0.0, 1.0), ..at };
    p.fill(at, Color::hex(0x75638A));
    p.fill(part(fresh), color);
    p.fill(part(had), CREAM);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended() -> Ended {
        let one = |id: &str, me: bool| Stood { id: id.into(), name: id.into(), me, kills: 7, ..Stood::default() };
        let maps = vec![("causeway".into(), Mode::Ffa), ("lounge".into(), Mode::Tdm)];
        Ended {
            map: "derrick".into(),
            mode: Mode::Ffa,
            online: true,
            pays: true,
            players: vec![one("a", true), one("b", false)],
            winner: Winner::Player("a".into()),
            vote: Some(Ballot { maps, by: vec![("b".into(), "lounge".into())], ends_at: 5.0 }),
            ..Ended::default()
        }
    }

    #[test]
    fn the_message_says_the_same() {
        let all = [ended(), Ended { winner: Winner::Team(1), sides: Some([3, 4]), ..ended() }, Ended::default()];
        for e in all {
            assert_eq!(Ended::deserialize(e.message()).unwrap(), e);
        }
    }

    #[test]
    fn what_was_said_before_the_end_is_not_lost() {
        let mut r = Results::default();
        let paid = json!({ "xpGained": 5, "saved": true, "progression": { "totalXp": 50 } });
        r.heard("progression", &paid);
        r.heard("match-ended", &ended().message());
        assert!(r.gains.is_some() && r.several());
        // We change our mind, and the server says so.
        r.votes(vec![("a".into(), "causeway".into()), ("b".into(), "causeway".into())], 9.0);
        let who: Vec<_> = r.voters("causeway").into_iter().map(|v| v.me).collect();
        assert_eq!((who, r.voters("lounge").len(), r.ballot().unwrap().ends_at), (vec![true, false], 0, 9.0));
    }
}
