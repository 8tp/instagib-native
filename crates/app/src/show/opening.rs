//! Whoever the Play of the Match belongs to can have an opening of their own for it
//! (`game/intros/match.ts`, `heardOn` in `game/intros/index.ts`). What all of them need is made as soon
//! as somebody comes who has one, and the one that is shown while the final kill is on. Nothing waits
//! for it: not ready in time, or less motion wanted, and it is the opening that everybody has.

use aim_gpu::Gpu;
use ig_items::{Loadout, Slot};
use ig_render::Renderer;
use ig_render::moments::intro::{Intro, Opening, intros};

use super::{Show, linear};
use crate::ears::Ears;
use crate::people::{SKINS, worn};
use crate::play::Game;

/// The announcer begins with the first picture, and is done so long before the blow of the name, which
/// comes so long after it begins to fall: `CLEAR_SEC` and `BLOW_SEC` in `replay-cinematic.ts`.
const CLEAR: f32 = 0.15;
const BLOW: f32 = 0.1;
/// What still rings of it when the play follows, and when it is skipped.
pub const RINGS: f32 = 0.5;
pub const HUSH: f32 = 0.1;
/// Seconds from one look at who has come to the next.
const LOOKS: f32 = 1.0;

/// One of them, as somebody wears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Own {
    which: u8,
    /// They wear no hat, and one of them sounds different then.
    bare: bool,
}

impl Own {
    /// None: what everybody has, or one that this version does not know.
    pub fn of(looks: &Loadout) -> Option<Own> {
        let id = looks.id(Slot::Intro).strip_prefix("intro.")?;
        let which = intros().iter().position(|i| i.id == id)?;
        let bare = looks.id(Slot::Hat) == ig_items::all().slot(Slot::Hat).bare;
        Some(Own { which: which as u8, bare })
    }

    pub fn intro(self) -> &'static Intro {
        &intros()[usize::from(self.which)]
    }

    /// Everything that is drawn of it. `low`: on a slow machine.
    pub fn opening(self, looks: &Loadout, name: &str, skin: usize, low: bool) -> Opening {
        let worn = worn(looks, name);
        let color = linear(&format!("{:06x}", SKINS[skin % SKINS.len()].1));
        let dress = worn.seen(None, None, color);
        Opening { which: self.which, dress, beam: worn.rail.glow, calm: false, low }
    }

    pub fn load(self, ears: &mut Ears) {
        ears.intro_load(&self.intro().id, self.bare);
    }

    pub fn begin(self, ears: &mut Ears) {
        ears.intro_begin(&self.intro().id, self.bare);
    }
}

impl Show {
    fn all_looks<'a>(&'a self, game: &'a Game) -> impl Iterator<Item = &'a Loadout> {
        let here = game.line.iter().flat_map(|l| l.profiles.values().map(|p| &p.looks));
        here.chain([&self.ours])
    }
}

/// How the next picture will be drawn.
#[derive(Clone, Copy, Debug)]
pub struct Canvas {
    pub size: (u32, u32),
    pub calm: bool,
    pub fine: bool,
}

/// Those of the match.
#[derive(Default)]
pub struct Openings {
    /// Whose sounds are here or on their way.
    heard: Vec<Own>,
    next_look: f32,
    /// One is ready, or about to be.
    made: bool,
    on: Option<Own>,
}

impl Openings {
    /// Once a frame, after the match went on.
    pub fn step(
        &mut self,
        (game, show): (&mut Game, &Show),
        (world, gpu): (&mut Renderer, &Gpu),
        mut ears: Option<&mut Ears>,
        canvas: Canvas,
        dt: f32,
    ) {
        let on = game.opening().map(|o| o.0);
        if self.on != on {
            if let (Some(_), Some(ears)) = (self.on, &mut ears) {
                ears.intro_end(if game.opened() { RINGS } else { HUSH });
            }
            if let (Some(own), Some(ears)) = (on, &mut ears) {
                own.begin(ears);
                ears.announce_play(own.intro().name + BLOW - CLEAR);
            }
            self.on = on;
        }
        if on.is_some() {
            return;
        }
        let Some(star) = game.opener().filter(|_| !canvas.calm) else {
            if std::mem::take(&mut self.made) {
                world.rest_intro();
            }
            self.notice(game, show, (world, gpu), ears, canvas, dt);
            return;
        };
        let Some((own, looks)) = show.looks(game, star).and_then(|l| Some((Own::of(l)?, l))) else { return };
        let of = own.opening(looks, game.name_of(star), game.skin(star), !canvas.fine);
        self.hear(own, ears);
        self.made = true;
        let ready = world.ready_intro(gpu, &of, canvas.size);
        game.open_with(ready.then_some(own));
    }

    fn hear(&mut self, own: Own, ears: Option<&mut Ears>) {
        if !self.heard.contains(&own) {
            self.heard.push(own);
            if let Some(ears) = ears {
                own.load(ears);
            }
        }
    }

    /// Now and then during a match: somebody may have come with one.
    fn notice(
        &mut self,
        game: &Game,
        show: &Show,
        (world, gpu): (&mut Renderer, &Gpu),
        mut ears: Option<&mut Ears>,
        canvas: Canvas,
        dt: f32,
    ) {
        self.next_look -= dt;
        if self.next_look > 0.0 || canvas.calm || game.range.is_some() {
            return;
        }
        self.next_look = LOOKS;
        for own in show.all_looks(game).filter_map(Own::of) {
            world.expect_intros(gpu);
            self.hear(own, ears.as_deref_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ig_items::Look;

    #[test]
    fn what_is_worn_says_which_opening_it_is() {
        let look = |id: &str| Some(Look { id: id.into(), ..Look::default() });
        let mut looks = Loadout::default();
        assert_eq!(Own::of(&looks), None);
        looks.set(Slot::Intro, look("intro.tea"));
        let tea = Own::of(&looks).unwrap();
        assert!(tea.bare && tea.intro().id == "tea");
        looks.set(Slot::Hat, look("hat.crown"));
        assert!(!Own::of(&looks).unwrap().bare);
        for id in [ig_items::all().slot(Slot::Intro).bare.as_str(), "intro.of-next-year"] {
            looks.set(Slot::Intro, look(id));
            assert_eq!(Own::of(&looks), None, "{id}");
        }
    }
}
