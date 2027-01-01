//! What everybody wears, and how we see them in it.

use ig_items::Loadout;
use ig_render::Dress;

use super::habit::Habit;
use super::{GONE, Show, TEAMS};
use crate::fx::Finisher;
use crate::people::{Worn, bot, worn};
use crate::play::{Game, Who};

impl Show {
    /// What somebody wears, bots and ourselves without a server included.
    pub fn looks<'a>(&'a self, game: &'a Game, who: Who) -> Option<&'a Loadout> {
        match game.real(who) {
            Who::Bot(_) => bot(game.name_of(who)),
            Who::Me => game.looks(who).or(Some(&self.ours)),
            Who::Peer(_) => game.looks(who),
        }
    }

    /// What everybody wears: of those who are new, and of one more in every frame, for the server
    /// may say at any time that somebody changed.
    pub(super) fn dressed(&mut self, game: &Game) {
        let all = || std::iter::once(Who::Me).chain(game.people().iter().map(|p| p.who));
        self.turn = (self.turn + 1) % (game.people().len() + 1);
        self.forget_gone(game);
        for (i, who) in all().enumerate() {
            if i == self.turn || !self.worn.contains_key(&who) {
                let name = game.name_of(who);
                let nothing = || worn(&Loadout::default(), name);
                let looks = self.looks(game, who);
                let habit = Habit::of(game.real(who), looks);
                let looks = looks.map_or_else(nothing, |l| worn(l, name));
                self.worn.insert(who, looks);
                self.habits.insert(who, habit);
            }
        }
    }

    /// Robots of the range and players come and go for as long as one likes.
    fn forget_gone(&mut self, game: &Game) {
        let most = game.people().len() + 1 + GONE;
        if self.worn.len().max(self.habits.len()).max(self.shots.len()).max(self.rims.len()) > most {
            let here = |who: &Who| *who == Who::Me || game.people().iter().any(|p| p.who == *who);
            self.worn.retain(|who, _| here(who));
            self.habits.retain(|who, _| here(who));
            self.shots.retain(|who, _| here(who));
            self.rims.retain(|who, _| here(who));
        }
    }

    pub(super) fn worn(&self, who: Who) -> Worn {
        let mut worn = self.worn.get(&who).copied().unwrap_or_else(|| worn(&Loadout::default(), ""));
        let streaks = if self.filming { &self.again } else { &self.streaks };
        worn.dress.gun.streak = streaks.get(&who).copied().unwrap_or(0);
        if who == Who::Me {
            worn.dress.gun.kills = self.counted.map(|before| before + self.kills);
        }
        worn
    }

    pub(super) fn habit(&self, who: Who) -> Habit {
        self.habits.get(&who).copied().unwrap_or_default()
    }

    /// Somebody alone over the window: in their own colours, and whoever won with the streak they ended on.
    pub fn alone(&self, game: &Game, who: Who, won: bool) -> Dress {
        let (bare, name) = (Loadout::default(), game.name_of(who));
        let worn = worn(self.looks(game, who).unwrap_or(&bare), name);
        let mut dress = worn.seen(None, None, self.color(game.skin(who)));
        dress.gun.streak = self.streaks.get(&game.real(who)).copied().filter(|_| won).unwrap_or(0);
        dress
    }

    /// How those fall apart who somebody gets.
    pub fn finisher(&self, game: &Game, who: Who) -> Finisher {
        game.finisher(who).unwrap_or(self.habit(who).finisher)
    }

    /// How we see somebody. Whoever the killcam is with wears their own colours.
    pub(super) fn seen(&self, who: Who, team: Option<u8>, skin: usize) -> Dress {
        let bright = self.bright.filter(|_| who != Who::Me && self.fall.as_ref().is_none_or(|f| f.by != who));
        self.worn(who).seen(team.map(|t| TEAMS[usize::from(t).min(1)]), bright, self.color(skin))
    }

    pub(super) fn color(&self, skin: usize) -> [f32; 3] {
        self.skins[skin % self.skins.len()]
    }
}
