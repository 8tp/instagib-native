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
}

pub fn id_of(game: &Game, who: Who) -> String {
    match who {
        Who::Me => game.line.as_ref().and_then(|l| l.me).map_or("me".into(), |id| id.as_str().into()),
        Who::Peer(id) => id.as_str().into(),
        Who::Bot(i) => format!("bot-{i}"),
    }
}

fn ended(game: &Game) -> Ended {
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
        pays: game.line.is_some(),
        players: players.collect(),
        sides: game.teams().then(|| [0, 1].map(|t| team_kills(game, &all, t))),
        winner: Winner::Count,
        vote: None,
    }
}

impl After {
    /// Once a frame. `clock`: the server's, in milliseconds. What it gives back the pages have to hear.
    pub fn look(&mut self, game: &Game, clock: f64, starts: f64) -> Option<Value> {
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
            let mut e = ended(game);
            e.winner = match (vote.side, vote.winner) {
                (Some(team), _) => Winner::Team(team),
                (None, Some(who)) => Winner::Player(id_of(game, who)),
                (None, None) => Winner::Count,
            };
            e.vote = Some(Ballot { maps: vote.maps.clone(), by: by(), ends_at });
            return Some(e.message());
        };
        if *old == vote.by && (*ends - ends_at).abs() < 500.0 {
            return None;
        }
        (*old, *ends) = (vote.by.clone(), ends_at);
        Some(json!({ "type": "match-votes", "by": by(), "ends_at": ends_at }))
    }

    /// A ranked match has no vote: its result ends it.
    pub fn ranked(&mut self, game: &Game, result: &Value) -> Value {
        let text = |key: &str| result.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        let mut e = ended(game);
        e.winner = Winner::Player(text("winnerId"));
        let loser = text("loserId");
        if !e.players.iter().any(|p| p.id == loser) && !loser.is_empty() {
            let kills = result.get("loserFrags").and_then(Value::as_u64).unwrap_or(0) as u32;
            e.players.push(Stood { id: loser, name: text("loserName"), kills, left: true, ..Stood::default() });
        }
        e.message()
    }
}
