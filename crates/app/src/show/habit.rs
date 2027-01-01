//! What somebody has on for the moments of a match: how those they get fall apart, how they come back,
//! and what they leave on the screen of whoever they got.

use ig_items::{Loadout, Slot};

use super::parting::Parting;
use crate::fx::{Finisher, Spawn};
use crate::play::{Game, Who};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Habit {
    pub finisher: Finisher,
    pub spawn: Spawn,
    pub parting: Parting,
}

impl Habit {
    /// `who`: really, and not whose eyes we look through. The bots of a match without a server have
    /// theirs by their number, so that one sees them all.
    pub fn of(who: Who, looks: Option<&Loadout>) -> Habit {
        let worn = looks.map_or_else(Habit::default, |l| Habit {
            finisher: Finisher::of(l.id(Slot::Finisher)),
            spawn: Spawn::of(l.id(Slot::Spawn)),
            parting: Parting::of(l.id(Slot::Parting)),
        });
        match who {
            Who::Bot(i) => Habit { finisher: Finisher::of_bot(i), spawn: Spawn::of_bot(i), ..worn },
            _ => worn,
        }
    }
}

/// Who was shot and has not come back yet.
#[derive(Debug, Default)]
pub struct Away {
    who: Vec<(Who, bool)>,
}

impl Away {
    pub fn fell(&mut self, who: Who) {
        self.who.retain(|w| w.0 != who);
        self.who.push((who, false));
    }

    pub fn clear(&mut self) {
        self.who.clear();
    }

    /// Who is there again in this picture. Others are drawn a little behind the server: whoever fell
    /// has to be gone first.
    pub fn back(&mut self, game: &Game, mut each: impl FnMut(Who, [f32; 3])) {
        self.who.retain_mut(|(who, gone)| {
            let Some(p) = game.people().iter().find(|p| p.who == *who) else {
                *gone = true;
                return true;
            };
            if *gone {
                each(*who, p.feet.map(|v| v as f32));
            }
            !*gone
        });
    }
}
