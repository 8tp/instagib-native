//! An intro in the Locker and the Market, with our own robot: for its few seconds it has the window to
//! itself, as in a match. What it needs is made while the page goes on. `screens/stage/intro.ts` and
//! `screens/IntroFilm.tsx`; nobody calls it out here.

use std::cell::Cell;
use std::rc::Rc;

use aim_gpu::Gpu;
use ig_items::{Loadout, Look, Slot};
use ig_render::Renderer;
use ig_render::moments::intro::Opening;
use ig_shell::staged::FilmSaid;

use crate::show::Cue;
use crate::show::opening::{HUSH, Own, RINGS};

/// It cannot be had: then nobody waits any longer.
const PATIENCE: f32 = 20.0;

pub struct OnPage {
    own: Own,
    of: Opening,
    said: Rc<Cell<FilmSaid>>,
    waited: f32,
}

/// What a page wants to be played: of which item, worn by whom, and where it is told how far that is.
pub struct Wanted<'a> {
    pub what: &'a Look,
    pub looks: &'a Loadout,
    pub skin: usize,
    pub said: &'a Rc<Cell<FilmSaid>>,
}

/// Once a frame, with what the page wants now.
pub fn step(here: &mut Option<OnPage>, wanted: Option<Wanted>, cues: &mut Vec<Cue>, dt: f32, fine: bool) {
    if let (Some(on), Some(w)) = (&mut *here, &wanted)
        && Rc::ptr_eq(&on.said, w.said)
    {
        match on.said.get() {
            FilmSaid::On(t) if t + dt < on.own.intro().sec => on.said.set(FilmSaid::On(t + dt)),
            FilmSaid::On(_) => {
                cues.push(Cue::Opened(RINGS));
                on.said.set(FilmSaid::Over);
            }
            FilmSaid::Waits if on.waited > PATIENCE => on.said.set(FilmSaid::Over),
            FilmSaid::Waits => on.waited += dt,
            FilmSaid::Over => {}
        }
        return;
    }
    if here.take().is_some_and(|on| matches!(on.said.get(), FilmSaid::On(_))) {
        cues.push(Cue::Opened(HUSH));
    }
    let Some(w) = wanted.filter(|w| w.said.get() == FilmSaid::Waits) else { return };
    let mut looks = w.looks.clone();
    looks.set(Slot::Intro, Some(w.what.clone()));
    *here = Own::of(&looks).map(|own| {
        cues.push(Cue::Soon(own));
        OnPage { own, of: own.opening(&looks, "", w.skin, !fine), said: w.said.clone(), waited: 0.0 }
    });
    if here.is_none() {
        w.said.set(FilmSaid::Over);
    }
}

impl OnPage {
    pub fn waits(&self) -> bool {
        self.said.get() == FilmSaid::Waits
    }

    /// Everything on `to`. False while the page is still to be seen, and a little more of it is made.
    pub fn draw(
        &self,
        (world, gpu): (&mut Renderer, &Gpu),
        encoder: &mut wgpu::CommandEncoder,
        (to, size): (&wgpu::TextureView, (u32, u32)),
        cues: &mut Vec<Cue>,
    ) -> bool {
        match self.said.get() {
            FilmSaid::Waits => {
                if world.ready_intro(gpu, &self.of, size) {
                    self.said.set(FilmSaid::On(0.0));
                    cues.push(Cue::Opens(self.own));
                }
                false
            }
            FilmSaid::On(t) => world.draw_intro(gpu, encoder, to, size, t),
            FilmSaid::Over => false,
        }
    }
}
