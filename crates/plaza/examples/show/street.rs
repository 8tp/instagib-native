//! The other one: somebody made up, and as much of the server as a trade and a battle with them need.
//! As `MadeUp` of the web's `screens/lab/plaza-sample.ts`, with the same things and the same battles.

use std::collections::HashMap;

use serde_json::{Value, json};

/// What `tools/export/plaza-sample.ts` has written down.
pub fn sample() -> Value {
    serde_json::from_str(include_str!("sample.json")).expect("the sample")
}

pub struct Street {
    pub sample: Value,
    /// The server's clock: every answer comes a little later.
    pub clock: f64,
    due: Vec<(f64, Value)>,
    pub you: Value,
    pub they: Value,
    pub warn: Vec<Value>,
    pub purse: i64,
    no: i64,
    ready_from: f64,
    locked_at: f64,
    open: bool,
    /// The other one answers by themselves.
    pub alone: bool,
    pub big: bool,
    /// Everything somebody asked for.
    pub asked: Vec<Value>,
}

fn side(items: Vec<Value>, coins: i64) -> Value {
    json!({ "items": items, "coins": coins, "fresh": [], "taken": [], "wished": [], "ready": false, "confirmed": false })
}

fn uid(i: &Value) -> &str {
    i["uid"].as_str().unwrap_or_default()
}

fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

impl Street {
    pub fn new() -> Street {
        let sample = sample();
        let clock = sample["start"].as_f64().unwrap();
        Street {
            sample,
            clock,
            due: Vec::new(),
            you: side(Vec::new(), 0),
            they: side(Vec::new(), 0),
            warn: Vec::new(),
            purse: 1240,
            no: 1,
            ready_from: clock,
            locked_at: 0.0,
            open: false,
            alone: false,
            big: false,
            asked: Vec::new(),
        }
    }

    pub fn mine(&self, name: &str) -> Value {
        self.sample["mine"][name].clone()
    }

    pub fn theirs(&self, name: &str) -> Value {
        self.sample["theirs"][name].clone()
    }

    fn all(&self, whose: &str) -> Vec<Value> {
        let of = |v: &Value| v.as_object().into_iter().flatten().map(|(_, v)| v.clone()).collect::<Vec<_>>();
        let mut all = of(&self.sample[whose]);
        if whose == "mine" && self.big {
            all.extend(list(&self.sample["many"]));
        }
        all
    }

    /// What `/api` says here, by its path.
    pub fn api(&self) -> HashMap<String, Value> {
        let s = &self.sample;
        let worn = json!({ "hat": "lab-none", "card": "def:card.koi" });
        let mut all: HashMap<String, Value> = [
            ("/auth/me".into(), json!({ "user": { "username": "biscuit" }, "xp": 9000 })),
            (
                "/inventory?for=plaza".into(),
                json!({ "items": self.all("mine"), "equipped": worn, "looks": s["you"]["looks"], "credits": self.purse }),
            ),
            ("/players/Juniper/inventory?for=plaza".into(), json!({ "items": self.all("theirs") })),
            ("/players/Juniper/card?for=plaza".into(), json!({ "card": s["them"]["card"] })),
        ]
        .into();
        for (uid, f) in s["facts"].as_object().into_iter().flatten() {
            let last = f["last"].as_i64().map(|price| json!({ "price": price }));
            all.insert(format!("/hub/item/{uid}"), json!({ "trades": f["trades"], "last": last }));
        }
        all
    }

    /// Who is there, as the server says it to one who comes in.
    pub fn joined(&self) -> Vec<Value> {
        let s = &self.sample;
        let hub =
            json!({ "up": 16, "down": 16, "people": 32, "requests": "everyone", "gate": { "ok": true }, "stalls": 0 });
        let them = &s["them"];
        vec![
            json!({ "type": "joined", "mode": "hub", "hub": hub }),
            json!({ "type": "hub-meta", "players": [
                { "id": them["id"], "seat": 1, "name": them["name"], "looks": them["looks"], "trades": true },
                { "id": "you", "seat": 0, "name": s["you"]["name"], "looks": s["you"]["looks"] },
            ] }),
            json!({ "type": "hub-corner", "open": true, "seats": [], "pots": { "popcorn": 1842, "overcharge": 1842, "double": 1842 } }),
        ]
    }

    pub fn later(&mut self, ms: f64, message: Value) {
        self.due.push((self.clock + ms, message));
    }

    fn with(&self) -> Value {
        let t = &self.sample["them"];
        json!({ "id": t["id"], "name": t["name"], "admin": false, "verified": false, "friend": false, "card": t["card"] })
    }

    pub fn ask(&mut self, kind: &str) {
        let y = &self.sample["you"];
        // As the web's lab has it: we ask ourselves.
        let from = json!({ "id": "you", "name": y["name"], "friend": false, "card": y["card"] });
        let until = self.clock + 20_000.0;
        self.later(0.0, json!({ "type": "hub-ask", "id": 2, "kind": kind, "from": from, "until": until }));
    }

    // --- a trade

    pub fn trade(&mut self, you: (Vec<Value>, i64), they: (Vec<Value>, i64)) {
        (self.you, self.they) = (side(you.0, you.1), side(they.0, they.1));
        self.you["wished"] = json!([self.mine("viking")["uid"]]);
        (self.no, self.ready_from, self.locked_at, self.open) = (1, self.clock, 0.0, true);
        self.warn.clear();
        self.send();
    }

    pub fn send(&mut self) {
        let trade = json!({
            "type": "hub-trade", "id": 1, "no": self.no, "with": self.with(), "you": self.you, "they": self.they,
            "readyFrom": self.ready_from, "locked": self.locked_at > 0.0,
            "confirmFrom": self.locked_at + self.sample["trade"]["lookMs"].as_f64().unwrap(),
            "purse": self.purse, "coinsMax": 5000, "warn": self.warn,
        });
        self.later(30.0, trade);
    }

    pub fn change(&mut self, ours: bool, items: Vec<Value>, coins: i64) {
        let s = if ours { &mut self.you } else { &mut self.they };
        let (old, had) = (list(&s["items"]), s["coins"].as_i64().unwrap());
        let in_ = |l: &[Value], i: &Value| l.iter().any(|o| uid(o) == uid(i));
        s["fresh"] = items.iter().filter(|i| !in_(&old, i)).map(|i| i["uid"].clone()).collect();
        let out = list(&s["taken"]).into_iter().chain(old.into_iter().filter(|i| !in_(&items, i)));
        s["taken"] = out.filter(|i| !in_(&items, i)).collect();
        let top = s["coinsTop"].as_i64().unwrap_or(0).max(had);
        s["coinsWere"] = if had == coins { Value::Null } else { json!(had) };
        s["coinsTop"] = if top > coins { json!(top) } else { Value::Null };
        (s["items"], s["coins"]) = (json!(items), json!(coins));
        self.warn.retain(|w| w["kind"] != "coins_down");
        if let Some(was) = self.they["coinsTop"].as_i64() {
            self.warn.push(json!({ "kind": "coins_down", "was": was, "now": self.they["coins"] }));
        }
        self.renew();
    }

    fn renew(&mut self) {
        self.no += 1;
        self.ready_from = self.clock + self.sample["trade"]["waitMs"].as_f64().unwrap();
        self.locked_at = 0.0;
        for s in [&mut self.you, &mut self.they] {
            (s["ready"], s["confirmed"]) = (json!(false), json!(false));
        }
        self.send();
    }

    pub fn ready(&mut self, ours: bool, on: bool) {
        if !on && self.locked_at > 0.0 {
            return self.renew();
        }
        let s = if ours { &mut self.you } else { &mut self.they };
        s["ready"] = json!(on);
        if self.you["ready"] == true && self.they["ready"] == true {
            self.locked_at = self.clock;
        }
        self.send();
    }

    pub fn sure(&mut self, ours: bool) {
        let s = if ours { &mut self.you } else { &mut self.they };
        s["confirmed"] = json!(true);
        self.send();
        if self.you["confirmed"] == true && self.they["confirmed"] == true {
            let half = |s: &Value| json!({ "items": s["items"], "coins": s["coins"] });
            let end = json!({ "type": "hub-trade-end", "id": 1, "why": "done", "by": "server", "trade": 1,
                "gave": half(&self.you), "got": half(&self.they), "coins": self.purse });
            self.later(60.0, end);
            self.open = false;
        }
    }

    pub fn says(&mut self, from: &str, phrase: &str) {
        self.later(30.0, json!({ "type": "hub-trade-say", "id": 1, "from": from, "phrase": phrase }));
    }

    // --- a battle

    /// One that was written down. `into`: so many milliseconds of it are over.
    pub fn battle(&mut self, name: &str, into: f64) {
        let start = self.sample["start"].as_f64().unwrap();
        let shift = self.clock - start;
        for one in list(&self.sample["battles"][name]) {
            let mut said = one["said"].clone();
            for key in ["agreeFrom", "startAt", "endAt"] {
                if let Some(at) = said[key].as_f64() {
                    said[key] = json!(at + shift - if key == "agreeFrom" { 0.0 } else { into });
                }
            }
            self.later(one["at"].as_f64().unwrap(), said);
        }
    }

    // --- what we do

    pub fn say(&mut self, m: &Value) {
        self.asked.push(m.clone());
        let on = m["on"] == true;
        match m["type"].as_str().unwrap_or_default() {
            "hub-ask" => {
                let until = self.clock + 20_000.0;
                let name = self.sample["them"]["name"].clone();
                let mut asked = json!({ "type": "hub-asked", "id": 1, "to": m["to"], "name": name, "until": until });
                if m["kind"].is_string() {
                    asked["kind"] = m["kind"].clone();
                }
                self.later(30.0, asked);
            }
            "hub-offer" => {
                let all = self.all("mine");
                let items = list(&m["items"]);
                let items = items.iter().filter_map(|u| all.iter().find(|i| i["uid"] == *u).cloned()).collect();
                self.change(true, items, m["coins"].as_i64().unwrap_or(0));
            }
            "hub-ready" => {
                self.ready(true, on);
                if on && self.alone {
                    self.ready(false, true);
                }
            }
            "hub-confirm" => {
                self.sure(true);
                if self.alone {
                    self.sure(false);
                }
            }
            "hub-say" => self.says("you", m["phrase"].as_str().unwrap_or_default()),
            "hub-close" => {
                self.later(30.0, json!({ "type": "hub-trade-end", "id": 1, "why": "closed", "by": "you" }));
            }
            "hub-wish" => {
                let mut wished = list(&self.they["wished"]);
                wished.retain(|u| *u != m["uid"]);
                if on {
                    wished.push(m["uid"].clone());
                }
                self.they["wished"] = json!(wished);
                self.send();
            }
            "hub-battle-close" => {
                self.later(30.0, json!({ "type": "hub-battle-end", "id": 1, "why": "closed", "by": "you" }));
            }
            _ => {}
        }
    }

    pub fn heard(&mut self) -> Vec<Value> {
        let clock = self.clock;
        let (now, later) = std::mem::take(&mut self.due).into_iter().partition(|(at, _)| *at <= clock);
        self.due = later;
        let mut now: Vec<(f64, Value)> = now;
        now.sort_by(|a, b| a.0.total_cmp(&b.0));
        now.into_iter().map(|(_, m)| m).collect()
    }
}

/// The scenes of the web's lab by their names there, and what the other one does in them.
impl Street {
    pub fn start(&mut self, what: &str) {
        let (m, t) = (|n: &str| self.mine(n), |n: &str| self.theirs(n));
        let good = (vec![m("kabuto"), m("jetpack")], 400);
        let theirs = || self.all("theirs").into_iter().take(6).collect::<Vec<_>>();
        let (you, they) = match what {
            "many" => ((self.all("mine").into_iter().take(7).collect(), 1200), (theirs(), 2500)),
            "less" => (good, (vec![t("party")], 0)),
            "nothing" => ((vec![m("kabuto")], 400), (vec![], 0)),
            "limit" => ((vec![m("kabuto")], 1240), (vec![t("wizard")], 150)),
            "empty" => ((vec![], 0), (vec![], 0)),
            "fell" => (good, (vec![t("wizard"), t("midas")], 400)),
            _ => (good, (vec![t("wizard"), t("midas")], 150)),
        };
        self.trade(you, they);
        match what {
            "less" => self.warn = vec![json!({ "kind": "much_more", "give": 2860, "get": 60 })],
            "nothing" => self.warn = vec![json!({ "kind": "nothing" })],
            _ => return,
        }
        self.send();
    }

    pub fn does(&mut self, what: &str) {
        let (wizard, midas, plain) = (self.theirs("wizard"), self.theirs("midas"), self.theirs("plain"));
        let coins = self.they["coins"].as_i64().unwrap_or(0);
        match what {
            "out" => self.change(false, vec![wizard], coins),
            "fell" => self.change(false, list(&self.they["items"]), 150),
            "swap" => {
                self.change(false, vec![midas.clone()], 150);
                let swapped = json!({ "kind": "swapped", "uid": plain["uid"], "was": wizard["uid"], "quality": [], "wasQuality": ["unusual"] });
                self.warn = vec![swapped];
                self.change(false, vec![plain, midas], 150);
            }
            "ready" | "unready" => self.ready(false, what == "ready"),
            "both" => {
                self.ready(true, true);
                self.ready(false, true);
            }
            "sure" => self.sure(false),
            "done" => {
                self.sure(false);
                self.sure(true);
            }
            phrase => self.says("they", phrase),
        }
    }
}
