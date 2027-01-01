//! Letters as the server sends them, and why it will not give what is in one.
//! `src/game/items/types.ts`, `src/inbox/reward.ts`, `reasonText` in `src/economy/api.ts`.

use ig_desk::Trouble;
use ig_items::{Attrs, Instance, Quality, Tier};
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Letter {
    pub id: u64,
    pub title: String,
    pub body: String,
    /// Times are the server's, in milliseconds; 0 is never.
    pub created_at: f64,
    pub read_at: f64,
    pub claimed_at: f64,
    pub expires_at: f64,
    pub reward: Reward,
    /// One of our own pictures, by its name in the list.
    pub pic: Option<String>,
    /// Where its button leads.
    pub go: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Reward {
    pub credits: u64,
    pub rolls: u32,
    pub items: Vec<Spec>,
}

/// A thing that is not made yet.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Spec {
    pub def: String,
    pub quality: Vec<Quality>,
    pub attrs: Attrs,
    pub tier: Option<Tier>,
}

impl Reward {
    pub fn is_empty(&self) -> bool {
        self.credits == 0 && self.rolls == 0 && self.items.is_empty()
    }

    /// What is in it, as if we had it.
    pub fn things(&self) -> Vec<Instance> {
        let one = |s: &Spec| Instance {
            uid: String::new(),
            def: s.def.clone(),
            mint: 0,
            quality: s.quality.clone(),
            attrs: s.attrs.clone(),
            origin: "gift".into(),
            tradable: false,
            state: "owned".into(),
            created_at: 0.0,
            tier: s.tier,
        };
        self.items.iter().map(one).collect()
    }
}

impl Letter {
    pub fn over(&self, clock: f64) -> bool {
        self.expires_at > 0.0 && self.expires_at <= clock
    }

    /// Something in it is still to be had.
    pub fn holds(&self, clock: f64) -> bool {
        self.claimed_at == 0.0 && !self.reward.is_empty() && !self.over(clock)
    }

    /// Nobody has read it, or something in it is still to be had.
    pub fn waits(&self, clock: f64) -> bool {
        self.read_at == 0.0 || self.holds(clock)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Inbox {
    pub messages: Vec<Letter>,
}

impl Inbox {
    /// As the server counts them for the mark on the envelope: how many wait, and the newest unread.
    pub fn sum(&self, clock: f64) -> (u32, u64) {
        let waiting = self.messages.iter().filter(|m| m.waits(clock)).count() as u32;
        let newest = self.messages.iter().filter(|m| m.read_at == 0.0).map(|m| m.id).max();
        (waiting, newest.unwrap_or(0))
    }

    pub fn swap(&mut self, letter: &Letter) {
        if let Some(old) = self.messages.iter_mut().find(|m| m.id == letter.id) {
            *old = letter.clone();
        }
    }
}

/// What we really got.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Granted {
    pub credits: u64,
    pub rolls: u32,
    pub items: Vec<Instance>,
}

impl Granted {
    pub fn add(&mut self, more: &Granted) {
        self.credits += more.credits;
        self.rolls += more.rolls;
        self.items.extend(more.items.iter().cloned());
    }
}

/// The answer to collecting a letter, and to a code.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Claimed {
    pub message: Option<Letter>,
    pub granted: Granted,
}

/// 3 to 32 letters, numbers and dashes.
pub fn is_code(s: &str) -> bool {
    (3..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
}

pub const BAD_CODE: &str = "Codes have 3 to 32 letters, numbers and dashes";

/// Why not. `code`: it was typed in, and did not come as a letter.
pub fn words(e: &Trouble, code: bool) -> String {
    let why = e.more.get("reason").and_then(|r| r.as_str()).unwrap_or(&e.error);
    let said = match (why, code) {
        _ if e.no_line() => "No connection",
        ("not_found", true) => "No such code",
        ("not_found", false) => "It’s gone",
        ("expired", true) => "This code ran out",
        ("expired", false) => "This gift ran out",
        ("level", _) => {
            let need = e.more.get("need").and_then(|n| n.as_u64());
            return format!("From level {}", need.map_or("?".into(), |n| n.to_string()));
        }
        ("already_redeemed", _) => "You used this code already",
        ("used_up", _) => "This code is used up",
        ("inactive", _) => "This code is off",
        ("bad_code", _) => BAD_CODE,
        ("too_many_attempts", _) => "Too many tries. Wait a few minutes",
        ("claimed", _) => "You have it already",
        ("nothing", _) => "Nothing in it",
        ("stale_reward", _) => "This gift can’t be given any more",
        _ if e.status == 429 => "Slow down",
        _ if e.status == 401 => "Sign in first",
        _ => "That didn’t work",
    };
    said.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// From the running town, shortened.
    const TOWN: &str = r#"{ "messages": [
        { "id": 9, "kind": "gift", "title": "A hat for you", "body": "Found.", "sender": "Instagib", "createdAt": 1000,
          "readAt": 0, "claimedAt": 0, "expiresAt": 5000, "granted": [], "go": "locker", "pic": "robots",
          "reward": { "credits": 120, "rolls": 3, "items": [{ "def": "hat.tophat", "quality": ["unusual"],
          "attrs": { "effect": "fx.sunbeams" } }] } },
        { "id": 4, "kind": "gift", "title": "Collected", "body": "", "sender": "Instagib", "createdAt": 900, "readAt": 950,
          "claimedAt": 960, "expiresAt": 0, "granted": [], "reward": { "credits": 250 } },
        { "id": 2, "kind": "system", "title": "Nothing attached", "body": "a\n\nb", "sender": "Instagib",
          "createdAt": 800, "readAt": 0, "claimedAt": 0, "expiresAt": 0, "reward": {}, "granted": [] }],
        "unread": 2, "unclaimed": 1, "waiting": 2, "newest": 9 }"#;

    #[test]
    fn letters_wait_until_they_are_read_and_collected() {
        let mut inbox: Inbox = serde_json::from_str(TOWN).unwrap();
        let waits = |i: &Inbox, clock| i.messages.iter().map(|m| (m.waits(clock), m.holds(clock))).collect::<Vec<_>>();
        assert_eq!(waits(&inbox, 2000.0), [(true, true), (false, false), (true, false)]);
        assert_eq!(inbox.sum(2000.0), (2, 9), "as the server counts");
        let hat = &inbox.messages[0];
        assert_eq!((hat.reward.things()[0].base_name(), hat.go.as_deref()), ("Top Hat", Some("locker")));
        let read = Letter { read_at: 2000.0, ..hat.clone() };
        inbox.swap(&read);
        assert_eq!((inbox.sum(2000.0), inbox.sum(5000.0)), ((2, 2), (1, 2)), "what ran out waits no longer");
    }

    #[test]
    fn a_refusal_is_said_in_the_games_words() {
        let no = |status, more: serde_json::Value| {
            let error = more["error"].as_str().unwrap_or_default().to_owned();
            Trouble { status, error, more }
        };
        let level = no(400, json!({ "ok": false, "error": "level", "need": 50 }));
        assert_eq!(words(&level, true), "From level 50");
        let expired = no(400, json!({ "ok": false, "error": "expired" }));
        assert_eq!([words(&expired, true), words(&expired, false)], ["This code ran out", "This gift ran out"]);
        assert_eq!(words(&no(429, json!({ "error": "rate_limited" })), true), "Slow down");
        assert_eq!(words(&no(0, json!({})), true), "No connection");
        assert!(is_code("RAILDAY-2026") && !is_code("no") && !is_code("A B C") && !is_code("lower-1"));
    }
}
