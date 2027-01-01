//! What we have on, as the server has it: for our robot on the street, and for matches without a server.

use std::sync::Arc;

use ig_desk::Desk;
use ig_items::{Instance, Loadout, Slot};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
struct Owned {
    #[serde(default)]
    looks: Loadout,
    #[serde(default)]
    items: Vec<Instance>,
    /// The thing in each slot, by its number.
    #[serde(default)]
    equipped: std::collections::HashMap<String, String>,
}

#[derive(Default)]
pub struct Wardrobe {
    from: Option<Arc<Owned>>,
    pub looks: Loadout,
    /// The gun we hold.
    pub gun: Option<Instance>,
}

impl Wardrobe {
    /// Once a frame. True when we wear something else now.
    pub fn look(&mut self, desk: &mut Desk) -> bool {
        let me = desk.me();
        let somebody = me.guest || me.signed_in();
        let now = if somebody { desk.get::<Owned>("/inventory").now } else { None };
        let same = match (&now, &self.from) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            // Until it has come again we wear what we wore.
            (None, Some(_)) if somebody => true,
            _ => false,
        };
        if same {
            return false;
        }
        let owned = now.as_deref();
        self.looks = owned.map(|o| o.looks.clone()).unwrap_or_default();
        let gun = owned.and_then(|o| o.equipped.get(Slot::Finish.name()).map(|uid| (o, uid)));
        self.gun = gun.and_then(|(o, uid)| o.items.iter().find(|i| i.uid == *uid)).cloned();
        self.from = now;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn we_wear_what_the_server_says_and_nothing_as_nobody() {
        let things = json!({ "looks": { "hat": { "d": "hat.crown" } }, "equipped": { "finish": "u1" },
            "items": [{ "uid": "u1", "def": "gun.dragon", "attrs": { "kills": 41 } }] });
        let me = json!({ "user": { "username": "pal" } });
        let mut desk = Desk::pretend([("/auth/me".into(), me), ("/inventory".into(), things)].into());
        let mut wardrobe = Wardrobe::default();
        assert!(!wardrobe.look(&mut desk), "nobody yet");
        desk.step();
        assert!(!wardrobe.look(&mut desk), "asked for just now");
        desk.step();
        assert!(wardrobe.look(&mut desk) && !wardrobe.look(&mut desk), "once");
        let kills = wardrobe.gun.and_then(|g| g.attrs.kills);
        assert_eq!((wardrobe.looks.id(Slot::Hat), kills), ("hat.crown", Some(41)));
    }
}
