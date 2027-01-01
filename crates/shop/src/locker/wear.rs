//! Putting things on: on at once, and taken back if the server says no. The newest click counts.
//! `wear` of `src/screens/live/LockerPage.tsx`.

use std::collections::HashMap;

use ig_desk::{Desk, Method, Ticket, Trouble};
use ig_items::{Loadout, all};
use serde_json::json;

use crate::reason::unsure;
use crate::thing::Thing;
use crate::wire::{INVENTORY, Inventory, Worn};

struct Sent {
    ticket: Ticket,
    turn: u64,
    equipped: HashMap<String, String>,
    looks: Loadout,
}

#[derive(Default)]
pub struct Wear {
    turn: u64,
    sent: Vec<Sent>,
}

impl Wear {
    /// `token`: what the server puts on for it. None: nothing any more.
    pub fn put(&mut self, desk: &mut Desk, t: &Thing, token: Option<&str>) {
        let (Some(slot), Some(now)) = (t.slot(), desk.get::<Inventory>(INVENTORY).now) else { return };
        let ticket = desk.send::<Worn>(Method::Post, "/inventory/equip", &json!({ "slot": slot.name(), "uid": token }));
        self.turn += 1;
        let (equipped, looks) = (now.equipped.clone(), now.looks.clone());
        self.sent.push(Sent { ticket, turn: self.turn, equipped, looks });
        let mut next = Inventory::clone(&now);
        next.looks.set(slot, token.map(|_| t.seen_look()));
        let on = token.map_or_else(|| format!("def:{}", all().slot(slot).bare), str::to_owned);
        next.equipped.insert(slot.name().into(), on);
        desk.put(INVENTORY, next);
    }

    /// Once a frame: what became of one of them.
    pub fn step(&mut self, desk: &mut Desk) -> Option<Result<(), Trouble>> {
        let (i, answer) = self.sent.iter().enumerate().find_map(|(i, s)| Some((i, desk.answer::<Worn>(s.ticket)?)))?;
        let sent = self.sent.remove(i);
        let newest = sent.turn == self.turn;
        if let (true, Some(now)) = (newest, desk.get::<Inventory>(INVENTORY).now) {
            let mut next = Inventory::clone(&now);
            match &answer {
                Ok(r) => {
                    // It tells all of it, or only what was asked for.
                    if r.equipped.len() > 1 {
                        next.looks = r.looks.clone();
                    } else {
                        r.looks.iter().for_each(|(slot, look)| next.looks.set(slot, Some(look.clone())));
                    }
                    next.equipped.extend(r.equipped.clone());
                    desk.put(INVENTORY, next);
                }
                Err(t) if unsure(t) => desk.refresh(INVENTORY),
                Err(_) => {
                    (next.equipped, next.looks) = (sent.equipped, sent.looks);
                    desk.put(INVENTORY, next);
                }
            }
        }
        Some(answer.map(|_| ()))
    }
}

#[cfg(test)]
mod tests {
    use ig_items::Slot;
    use serde_json::Value;

    use super::*;
    use crate::town::{Reply, town, until};

    #[test]
    fn a_hat_is_on_at_once_and_off_again_when_the_server_says_no() {
        let inv = json!({ "ok": true, "items": [], "equipped": { "hat": "def:hat.none" }, "looks": {}, "credits": 0 });
        // Of two clicks the first is refused late, and the second goes through.
        let (mut desk, posts) = town(move |path, body| match (path, body.and_then(|b| b["uid"].as_str())) {
            (INVENTORY, _) => Reply::Say(200, inv.clone()),
            (_, Some("u-cap")) => Reply::Say(
                200,
                json!({ "ok": true, "equipped": { "hat": "u-cap" },
                "looks": { "hat": { "id": "hat.cap" } } }),
            ),
            _ => Reply::Say(403, json!({ "ok": false, "error": "not_owned" })),
        });
        let look = |d: &mut Desk| d.get::<Inventory>(INVENTORY).now;
        until(&mut desk, look);
        let hat = |desk: &mut Desk| look(desk).unwrap().looks.id(Slot::Hat).to_owned();
        let bare = hat(&mut desk);
        let (crown, cap) = (Thing::item("hat.crown"), Thing::item("hat.cap"));
        let mut wear = Wear::default();

        wear.put(&mut desk, &crown, Some("u-crown"));
        assert_eq!(hat(&mut desk), "hat.crown");
        assert!(until(&mut desk, |d| wear.step(d)).is_err());
        assert_eq!(hat(&mut desk), bare);

        wear.put(&mut desk, &crown, Some("u-crown"));
        wear.put(&mut desk, &cap, Some("u-cap"));
        let went = [until(&mut desk, |d| wear.step(d)).is_ok(), until(&mut desk, |d| wear.step(d)).is_ok()];
        assert!(went.contains(&true) && went.contains(&false));
        assert_eq!(hat(&mut desk), "hat.cap");
        let posts = posts.lock().unwrap();
        assert_eq!(posts[0], ("/inventory/equip".to_string(), json!({ "slot": "hat", "uid": "u-crown" })));
        assert!(posts.iter().all(|(_, body): &(String, Value)| body["slot"] == "hat"));
    }
}
