//! What stands at the left of a page: our robot with the chosen thing on, or the thing itself.

use std::cell::Cell;
use std::rc::Rc;

use aim_ui::prelude::*;
use ig_items::{Loadout, Slot};
use ig_shell::staged::FilmSaid;
use ig_shell::{Cx, Doll, Shown};

use crate::known::known;
use crate::thing::Thing;

/// Our robot with this on.
pub fn try_on(worn: &Loadout, t: Option<&Thing>) -> Loadout {
    let mut looks = worn.clone();
    if let Some(t) = t
        && let Some(slot) = t.slot()
        && matches!(slot, Slot::Hat | Slot::Face | Slot::Back | Slot::Dye | Slot::Finish | Slot::Mark | Slot::Body)
    {
        looks.set(slot, Some(t.seen_look()));
    }
    looks
}

/// When the chosen thing was picked, for what is played then, and how far its film is.
pub struct Picked {
    at: f64,
    film: Rc<Cell<FilmSaid>>,
}

impl Default for Picked {
    fn default() -> Picked {
        Picked::at(f64::NEG_INFINITY)
    }
}

impl Picked {
    pub fn at(now: f64) -> Picked {
        Picked { at: now, film: Rc::default() }
    }

    /// Its film is on, or will be.
    fn films(&self, t: &Thing, now: f64) -> bool {
        match t.slot() {
            Some(Slot::Intro) => self.at.is_finite() && self.film.get() != FilmSaid::Over,
            _ => ig_shell::film_lasts(&t.id).is_some_and(|s| now - self.at < f64::from(s)),
        }
    }
}

/// Where the pointer was when it last turned the robot.
#[derive(Default)]
struct Held(Option<f32>);

/// `foot`: the middle of where it stands, and `high` how high a robot is there. `picked`: when `t`
/// was. True: a film has the window to itself, and nothing else is to be drawn (`screens/film.ts`).
pub fn stand(
    ui: &mut Ui,
    cx: &mut Cx,
    (foot, high): (Vec2, f32),
    you: &str,
    worn: &Loadout,
    t: Option<&Thing>,
    (turn, picked): (&mut f32, &mut Picked),
) -> bool {
    let at = rect(foot.x - high / 2.0, foot.y - high, high, high);
    let since = (cx.now - picked.at) as f32;
    let film = t.filter(|t| !cx.calm && picked.films(t, cx.now)).map(|t| {
        let (looks, skin, said) = (worn.clone(), known().skin(you), picked.film.clone());
        ui.again();
        (t, Shown::Film { looks, skin, name: you.to_owned(), what: t.seen_look(), since, said })
    });
    let waits = |t: &Thing| t.slot() == Some(Slot::Intro) && picked.film.get() == FilmSaid::Waits;
    if let Some((_, what)) = film.as_ref().filter(|(t, _)| !waits(t)) {
        cx.dolls.push(Doll { at, what: what.clone(), turn: *turn, near: 1.0 });
        let all = block().at(0.0, 0.0).size(pct(100.0), pct(100.0)).clickable().leaf(ui);
        // Any press ends it, and does nothing else.
        if ui.take_key(|_| true) | all.clicked {
            *picked = Picked::default();
        }
        return true;
    }
    // Dragged, it turns, wherever the picture is free: `StageView.tsx`.
    let (w, h) = (ui.window().x * 0.42, ui.window().y);
    let hold = block().at(0.0, 0.0).size(w, h).draggable().cursor(Cursor::Arrow).leaf(ui);
    if let Some(d) = hold.drag {
        let before = ui.memory::<Held>(hold.id).0.filter(|_| !d.began).unwrap_or(d.pos.x);
        *turn += (d.pos.x - before) * 0.011;
        ui.memory::<Held>(hold.id).0 = (!d.ended).then_some(d.pos.x);
    }
    let shown = match t.and_then(|t| Some((t, t.slot()?))) {
        _ if let Some((_, what)) = film => what,
        Some((t, Slot::Car)) => Shown::Car(t.seen_look()),
        Some((t, Slot::Beam | Slot::Finisher | Slot::Spawn | Slot::Trail)) if !cx.calm => {
            Shown::Plays { looks: worn.clone(), skin: known().skin(you), what: t.seen_look(), since }
        }
        _ => {
            let emote = t.filter(|t| t.slot() == Some(Slot::Emote));
            let doing = emote.map(|t| (t.id.clone(), (cx.now % 1000.0) as f32));
            Shown::Robot { looks: try_on(worn, t), skin: known().skin(you), doing }
        }
    };
    cx.dolls.push(Doll { at, what: shown, turn: *turn, near: 1.0 });
    false
}
