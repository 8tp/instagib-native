//! When a match is over, its page has to hear of it: who was there, every vote, and that the next one
//! is on. `ig_career::Ended`.

use ig_career::{Ballot, Ended, Stood, Winner};
use serde_json::{Value, json};

use crate::board::{lines, team_kills};
use crate::play::{Game, Who};

/// What the page was told last.
#[derive(Default)]
pub struct After {
    told: Option<(Vec<(Who, String)>, f64)>,
    /// A ranked match is over, and nothing comes after it.
    ranked: bool,
    /// Who was against us in one: they may leave before it is over.
    them: Option<Stood>,
}

pub fn id_of(game: &Game, who: Who) -> String {
    match who {
        Who::Me => game.line.as_ref().and_then(|l| l.me).map_or("me".into(), |id| id.as_str().into()),
        Who::Peer(id) => id.as_str().into(),
        Who::Bot(i) => format!("bot-{i}"),
    }
}

/// `pays`: the server may give something for a match alone, too.
fn ended(game: &Game, pays: bool) -> Ended {
    let all = lines(game);
    let profiles = game.line.as_ref().map(|l| &l.profiles);
    let players = all.iter().map(|l| {
        let id = id_of(game, l.who);
        let looks = profiles.and_then(|p| p.values().find(|p| p.id.as_str() == id)).map(|p| p.looks.clone());
        Stood {
            name: l.name.clone(),
            kills: l.kills,
            deaths: l.deaths,
            me: l.me(),
            bot: l.bot,
            left: false,
            team: l.team,
            looks: looks.unwrap_or_default(),
            id,
        }
    });
    Ended {
        map: game.world.map.head.id.clone(),
        mode: game.mode(),
        online: game.line.is_some(),
        ranked: game.ranked,
        pays: game.line.is_some() || pays,
        players: players.collect(),
        sides: game.teams().then(|| [0, 1].map(|t| team_kills(game, &all, t))),
        winner: Winner::Count,
        vote: None,
    }
}

impl After {
    /// The match is over, and its page belongs on the screen.
    pub fn over(&self) -> bool {
        self.told.is_some() || self.ranked
    }

    /// Who is against us, once a frame of a ranked match.
    fn meet(&mut self, game: &Game) {
        let Some(line) = game.line.as_ref().filter(|_| game.ranked && !self.ranked) else { return };
        let them = line.profiles.values().find(|p| Some(p.id) != line.me);
        let Some(p) = them.filter(|p| self.them.as_ref().is_none_or(|t| t.id != p.id.as_str() || t.looks != p.looks))
        else {
            return;
        };
        let name = crate::people::plain_name(&p.name).into();
        self.them = Some(Stood { id: p.id.as_str().into(), name, looks: p.looks.clone(), ..Stood::default() });
    }

    /// Once a frame. `clock`: the server's, in milliseconds. What it gives back the pages have to hear.
    pub fn look(&mut self, game: &Game, clock: f64, starts: f64, pays: bool) -> Option<Value> {
        self.meet(game);
        // The replays come first.
        if game.filming() {
            return None;
        }
        let Some(vote) = game.vote.as_ref().filter(|_| game.watch.is_none()) else {
            self.told.take()?;
            return Some(json!({ "type": "match-next", "map": game.world.map.head.id, "starts": starts }));
        };
        let ends_at = clock + vote.left * 1000.0;
        let by = || vote.by.iter().map(|(who, map)| (id_of(game, *who), map.clone())).collect::<Vec<_>>();
        let Some((old, ends)) = &mut self.told else {
            self.told = Some((vote.by.clone(), ends_at));
            let mut e = ended(game, pays);
            e.winner = match (vote.side, vote.winner) {
                (Some(team), _) => Winner::Team(team),
                (None, Some(who)) => Winner::Player(id_of(game, who)),
                (None, None) => Winner::Count,
            };
            // Alone there is nothing to vote on: one plays again, or not.
            e.vote = game.line.is_some().then(|| Ballot { maps: vote.maps.clone(), by: by(), ends_at });
            return Some(e.message());
        };
        if game.line.is_none() || *old == vote.by && (*ends - ends_at).abs() < 500.0 {
            return None;
        }
        (*old, *ends) = (vote.by.clone(), ends_at);
        Some(json!({ "type": "match-votes", "by": by(), "ends_at": ends_at }))
    }

    /// A ranked match has no vote: its result ends it.
    pub fn ranked(&mut self, game: &Game, result: &Value) -> Value {
        self.ranked = true;
        let text = |key: &str| result.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        let count = |of: &Value, key: &str| of.get(key).and_then(Value::as_u64).unwrap_or(0) as u32;
        let mut e = ended(game, false);
        let winner = text("winnerId");
        for (id, name, kills) in
            [(winner.clone(), "winnerName", "winnerFrags"), (text("loserId"), "loserName", "loserFrags")]
        {
            if id.is_empty() {
                continue;
            }
            if !e.players.iter().any(|p| p.id == id) {
                // They have gone already, and are as we saw them last.
                let them = self.them.take_if(|t| t.id == id).unwrap_or_default();
                e.players.push(Stood { id: id.clone(), name: text(name), left: true, ..them });
            }
            // The last kill of it may be in no snapshot yet.
            let Some(p) = e.players.iter_mut().find(|p| p.id == id) else { continue };
            p.kills = count(result, kills);
            let all = result.get("standings").and_then(Value::as_array).into_iter().flatten();
            if let Some(s) = all.into_iter().find(|s| s["id"] == p.id.as_str()) {
                (p.kills, p.deaths) = (count(s, "frags"), count(s, "deaths"));
            }
        }
        e.winner = Winner::Player(winner);
        e.message()
    }
}
