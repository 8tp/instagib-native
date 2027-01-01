//! Our friends as the server has them, and what can be done about them. `src/game/friends.ts`,
//! `use-friends.ts`.

use std::sync::Arc;

use ig_desk::{Method, Seen, Ticket, Trouble};
use ig_items::Loadout;
use ig_shell::{Ask, Cx};
use serde::Deserialize;
use serde_json::{Value, json};

const PATH: &str = "/friends";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Friend {
    pub name: String,
    pub looks: Loadout,
    pub admin: bool,
    pub verified: bool,
    pub online: bool,
    pub in_match: bool,
    /// The match we could join.
    pub join: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Blocked {
    pub name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Privacy {
    pub refuse_requests: bool,
    pub appear_offline: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct List {
    /// Those who are here first, then by name.
    pub friends: Vec<Friend>,
    /// They asked us, the newest first.
    pub incoming: Vec<Friend>,
    /// We asked them.
    pub outgoing: Vec<Friend>,
    pub blocked: Vec<Blocked>,
    pub settings: Privacy,
}

impl List {
    pub fn online(&self) -> impl Iterator<Item = &Friend> {
        self.friends.iter().filter(|f| f.online)
    }

    pub fn has(&self, name: &str) -> bool {
        self.friends.iter().any(|f| f.name == name)
    }

    pub fn asked(&self, name: &str) -> bool {
        self.outgoing.iter().any(|f| f.name == name)
    }

    /// In the list in any way.
    pub fn knows(&self, name: &str) -> bool {
        self.has(name) || self.asked(name) || self.incoming.iter().any(|f| f.name == name)
    }
}

#[derive(Debug, Deserialize)]
struct Reply {
    list: List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Add,
    Accept,
    Decline,
    Cancel,
    Remove,
    Block,
    Unblock,
}

impl Act {
    fn path(self) -> &'static str {
        match self {
            Act::Add => "/friends/add",
            Act::Accept => "/friends/accept",
            Act::Decline => "/friends/decline",
            Act::Cancel => "/friends/cancel",
            Act::Remove => "/friends/remove",
            Act::Block => "/friends/block",
            Act::Unblock => "/friends/unblock",
        }
    }
}

/// Why it did not work, as the web game says it.
pub fn words(e: &Trouble) -> &'static str {
    match e.error.as_str() {
        _ if e.no_line() => "No connection",
        "guest" => "Sign in first",
        "rate_limited" => "Slow down",
        "not_found" => "No player of that name",
        "self" => "That’s you",
        "refuses" => "Takes no requests",
        "their_inbox_full" => "Try later",
        "too_many_requests" => "Too many open requests",
        "friends_full" => "Your list is full",
        "their_list_full" => "Their list is full",
        "you_blocked" => "You blocked them",
        "no_request" => "The request is gone",
        _ => "That didn’t work",
    }
}

/// A list read so short a time ago already has what the line says about it, in seconds.
const FRESH: f64 = 2.0;

/// What was sent and not answered yet.
#[derive(Default)]
pub struct Friends {
    out: Vec<Ticket>,
    /// From the field where a name is typed: its answer stands there, not on top of the page.
    adding: Option<Ticket>,
    added: Option<Result<(), &'static str>>,
    /// When the list was last asked for.
    read: f64,
}

impl Friends {
    /// Nothing at all for a guest, who has no list.
    pub fn list(&self, cx: &mut Cx) -> Option<Seen<List>> {
        cx.desk.me().signed_in().then(|| cx.desk.get::<List>(PATH))
    }

    /// Only what is known by now.
    pub fn known(&self, cx: &mut Cx) -> Option<Arc<List>> {
        self.list(cx)?.now
    }

    pub fn again(&mut self, cx: &mut Cx) {
        self.read = cx.now;
        cx.desk.refresh(PATH);
    }

    pub fn act(&mut self, cx: &mut Cx, what: Act, name: &str) {
        let ticket = cx.desk.send::<Reply>(Method::Post, what.path(), &json!({ "name": name }));
        self.out.push(ticket);
    }

    pub fn add(&mut self, cx: &mut Cx, name: &str) {
        self.added = None;
        self.adding = Some(cx.desk.send::<Reply>(Method::Post, Act::Add.path(), &json!({ "name": name })));
    }

    pub fn adding(&self) -> bool {
        self.adding.is_some()
    }

    pub fn set(&mut self, cx: &mut Cx, change: Value) {
        self.out.push(cx.desk.send::<Reply>(Method::Post, "/friends/settings", &change));
    }

    /// How it went with the name that was typed, once: nothing wrong, or this.
    pub fn added(&mut self) -> Option<Result<(), &'static str>> {
        self.added.take()
    }

    fn took(&self, cx: &mut Cx, answer: Result<Arc<Reply>, Trouble>) -> Result<(), &'static str> {
        // The list of whoever we were is not shown to whoever we are.
        if answer.as_ref().is_err_and(Trouble::stale) {
            return Ok(());
        }
        let reply = answer.map_err(|e| words(&e))?;
        cx.desk.put(PATH, reply.list.clone());
        Ok(())
    }

    pub fn step(&mut self, cx: &mut Cx) {
        if let Some(answer) = self.adding.and_then(|t| cx.desk.answer::<Reply>(t)) {
            self.adding = None;
            self.added = Some(self.took(cx, answer));
        }
        for ticket in std::mem::take(&mut self.out) {
            match cx.desk.answer::<Reply>(ticket) {
                None => self.out.push(ticket),
                Some(answer) => {
                    if let Err(why) = self.took(cx, answer) {
                        cx.sound("uiError");
                        cx.ask(Ask::Tell(why.into()));
                    }
                }
            }
        }
    }

    pub fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) -> bool {
        let text = |key: &str| message.get(key).and_then(Value::as_str);
        match kind {
            "friends" => {
                if let (Some(event), Some(name)) = (text("event"), text("name")) {
                    let words = match event {
                        "request" => format!("{name} wants to be friends"),
                        _ => format!("You and {name} are friends"),
                    };
                    cx.ask(Ask::Tell(words));
                }
                let asks = message.get("requests").and_then(Value::as_u64);
                let same = self.known(cx).is_some_and(|l| Some(l.incoming.len() as u64) == asks);
                let fresh = cx.now < self.read + FRESH;
                // Somebody may have removed us: then the number is the same and the list is not.
                if text("event").is_some() || !same || !fresh {
                    self.again(cx);
                }
            }
            // One of them came, went, or is somewhere else now.
            "friend" => {
                let (Some(known), Some(name)) = (self.known(cx), text("name")) else { return true };
                let mut list = (*known).clone();
                let flag = |key: &str| message.get(key).and_then(Value::as_bool).unwrap_or(false);
                if let Some(f) = list.friends.iter_mut().find(|f| f.name == name) {
                    (f.online, f.in_match) = (flag("online"), flag("inMatch"));
                    f.join = text("join").map(Into::into);
                    cx.desk.put(PATH, list);
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ig_desk::Desk;
    use ig_shell::{Keep, Lobby};

    fn list() -> Value {
        // Shortened from the running town.
        json!({ "ok": true,
            "friends": [
                { "name": "Ferro197", "looks": {}, "admin": false, "verified": false, "online": true, "inMatch": false, "join": null },
                { "name": "Mistral", "looks": {}, "admin": false, "verified": true, "online": false, "inMatch": false, "join": null }],
            "incoming": [{ "name": "sable131", "looks": {}, "admin": false, "verified": false }],
            "outgoing": [{ "name": "CinderAxe", "looks": {}, "admin": false, "verified": false }],
            "blocked": [], "settings": { "refuseRequests": false, "appearOffline": true } })
    }

    #[test]
    fn the_list_is_read_and_follows_what_the_line_says() {
        let me = json!({ "user": { "username": "tester" } });
        let mut desk = Desk::pretend([("/auth/me".into(), me), (PATH.into(), list())].into());
        desk.who();
        desk.step();
        let (mut asks, mut dolls, keep, lobby) = (Vec::new(), Vec::new(), Keep(None), Lobby::default());
        let (now, clock, calm, fine, online, name) = (0.0, 0.0, false, true, true, "tester");
        let (desk, asks_, dolls, keep, lobby) = (&mut desk, &mut asks, &mut dolls, &keep, &lobby);
        let mut cx = Cx { desk, asks: asks_, dolls, keep, now, clock, calm, fine, online, name, lobby };
        let mut friends = Friends::default();
        assert!(friends.known(&mut cx).is_none(), "asked for just now");
        cx.desk.step();
        let first = friends.known(&mut cx).unwrap();
        assert_eq!(first.online().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Ferro197"]);
        assert!(first.asked("CinderAxe") && first.knows("sable131") && !first.has("sable131"));
        assert!(first.settings.appear_offline && !first.settings.refuse_requests);

        let moved = json!({ "type": "friend", "name": "Mistral", "online": true, "inMatch": true, "join": "7TTDL" });
        assert!(friends.heard("friend", &moved, &mut cx));
        let then = friends.known(&mut cx).unwrap();
        let mistral = then.friends.iter().find(|f| f.name == "Mistral").unwrap();
        assert_eq!((mistral.online, mistral.in_match, mistral.join.as_deref()), (true, true, Some("7TTDL")));
        assert!(mistral.verified, "the rest of them stays as it was");

        let asked = json!({ "type": "friends", "event": "request", "name": "Nox", "requests": 2 });
        friends.heard("friends", &asked, &mut cx);
        assert_eq!(asks, [Ask::Tell("Nox wants to be friends".into())]);
    }

    #[test]
    fn refusals_have_the_web_games_words() {
        let no = |status, error: &str| Trouble { status, error: error.into(), more: Value::Null };
        assert_eq!(words(&no(404, "not_found")), "No player of that name");
        assert_eq!(words(&no(409, "their_list_full")), "Their list is full");
        assert_eq!(words(&no(500, "")), "That didn’t work");
    }
}
