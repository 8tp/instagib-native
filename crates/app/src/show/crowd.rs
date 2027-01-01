//! Everybody who is in the picture, and we ourselves whenever we are to be seen: in a match, in a film of
//! it, and at the Drive-in.

use ig_items::Slot;
use ig_plaza::seam::{Body, Drawn};
use ig_render::{Figure, Now};

use super::taunt::Taunt;
use super::{Look, Show, small};
use crate::play::{Game, Who};

impl Show {
    /// Somebody begins to taunt, with the look that the server sent along; without one it is the
    /// taunt they have on.
    pub fn taunt(&mut self, game: &Game, who: Who, look: Option<&ig_items::Look>) {
        let at = self.whose.iter().position(|w| *w == who);
        let there = at.zip(game.people().iter().find(|p| p.who == who));
        if who != Who::Me && there.is_none() {
            return;
        }
        let bare = &ig_items::all().slot(Slot::Emote).bare;
        let look = look.or_else(|| self.looks(game, who)?.get(Slot::Emote));
        let which = ig_render::people().taunt(look.map_or(bare, |l| &l.id));
        let left = ig_render::people().taunt_lasts(which);
        let effect = look.and_then(|l| ig_render::effect(l.effect.as_deref()?));
        let begin = |figure: &mut Figure| {
            figure.taunt(Some(which), 0.0);
            figure.taunt_with(effect, left);
        };
        match there {
            Some((i, them)) => {
                begin(&mut self.figures[i]);
                self.taunts.retain(|t| t.who != who);
                self.taunts.push(Taunt { who, left, began: them.feet });
            }
            None => {
                self.taunted = true;
                if let Some(at) = at {
                    return begin(&mut self.figures[at]);
                }
                let dress = self.seen(who, game.team(), game.skin(who));
                let mut us = self.own.take().unwrap_or_else(|| Figure::new(&dress, self.dice.roll() as f32, false));
                begin(&mut us);
                self.own = Some(us);
            }
        }
    }

    /// The taunt of somebody who has left or is out of sight goes by all the same.
    pub(super) fn let_taunts_pass(&mut self, game: &Game, dt: f32) {
        self.taunts.retain_mut(|t| {
            let here = game.people().iter().any(|p| p.who == t.who);
            t.left -= if here { 0.0 } else { dt };
            here || t.left > 0.0
        });
    }

    /// Ourselves, who were one of the figures, if we were to be seen.
    pub(super) fn take_back(&mut self) {
        if let Some(at) = self.whose.iter().position(|w| *w == Who::Me) {
            self.whose.remove(at);
            let us = Some(self.figures.remove(at));
            match &mut self.fall {
                Some(fall) => fall.body = us,
                None => self.own = us,
            }
        }
    }

    /// Everybody else, where they are now. Whoever is still there goes on as they were.
    pub(super) fn everybody(&mut self, game: &Game, town: Option<&Drawn>, dt: f32, look: Look) {
        let star = game.death.map(|d| d.by);
        for (i, p) in game.people().iter().enumerate() {
            let dress = self.seen(p.who, p.team, p.skin);
            match self.whose[i..].iter().position(|w| *w == p.who) {
                Some(at) => {
                    self.whose.swap(i, i + at);
                    self.figures.swap(i, i + at);
                }
                None => {
                    self.whose.insert(i, p.who);
                    self.figures.insert(i, Figure::new(&dress, self.dice.roll() as f32, !look.fine));
                }
            }
            let body = town.and_then(|t| t.others.get(i));
            let (feet, yaw, pitch) = body.map_or((p.feet, p.yaw, p.pitch), |b| (b.feet, b.yaw, b.pitch));
            let now = Now { feet: small(feet), yaw: yaw as f32, pitch: pitch as f32, floor: [0.0; 2] };
            let figure = &mut self.figures[i];
            figure.safe = p.safe;
            // Neither our own team, nor whoever the camera has gone to since they got us.
            figure.outlined = town.is_none() && (p.team.is_none() || p.team != game.team()) && star != Some(p.who);
            figure.since_shot = self.shots.get(&p.who).copied().unwrap_or(9.0);
            figure.wear(&dress);
            let rim = self.rims.entry(p.who).or_default();
            figure.far = if look.lined {
                rim.none()
            } else {
                let them = (&ig_render::Worn::of(&dress), dress.forced);
                let (eye, seconds) = (self.view.eye.map(f64::from), f64::from(self.time));
                rim.frame(them, look.fine, eye, p.feet, seconds, || game.world.behind(game.seen_ms(), eye, p.feet))
            };
            if let Some(t) = self.taunts.iter().position(|t| t.who == p.who) {
                if self.taunts[t].goes_on(p.feet, dt) {
                    self.taunts[t].left -= dt;
                } else {
                    self.taunts.swap_remove(t);
                    figure.taunt(None, 0.0);
                }
            } else if let Some(body) = body {
                self.poses.entry(p.who).or_default().step(figure, body.pose);
            }
            figure.step(&now, self.view.eye, look.calm, dt);
        }
        self.let_taunts_pass(game, dt);
        self.whose.truncate(game.people().len());
        self.figures.truncate(game.people().len());
        self.in_view = self.figures.len();
        if let Some(fall) = &mut self.fall
            && let Some(body) = fall.body.take_if(|_| fall.seen)
        {
            self.whose.push(Who::Me);
            self.figures.push(body);
            self.in_view += 1;
            return;
        }
        if let Some(town) = town {
            return self.among_them(game, town, dt, look);
        }
        // Without a taunt of ours nobody sees us.
        let (Some(mut us), Some((p, seen))) = (self.own.take(), game.ourselves()) else { return };
        us.wear(&self.seen(p.who, p.team, p.skin));
        us.step(
            &Now { feet: small(p.feet), yaw: p.yaw as f32, pitch: 0.0, floor: [0.0; 2] },
            self.view.eye,
            look.calm,
            dt,
        );
        if seen {
            self.whose.push(Who::Me);
            self.figures.push(us);
            self.in_view += 1;
        } else {
            self.own = Some(us);
        }
    }

    /// The Drive-in: we are always there, if only for our shadow, and whoever is in the way of the picture is
    /// not.
    pub(super) fn among_them(&mut self, game: &Game, town: &Drawn, dt: f32, look: Look) {
        self.poses.retain(|who, _| *who == Who::Me || self.whose.contains(who));
        for i in (0..self.figures.len()).rev() {
            if town.others.get(i).is_some_and(|b| !b.shown) {
                self.in_view -= 1;
                self.whose.swap(i, self.in_view);
                self.figures.swap(i, self.in_view);
            }
        }
        let taunt = game.ourselves();
        let body = town.me.unwrap_or_else(|| {
            let feet = taunt.map_or(game.me.pos, |(p, _)| p.feet);
            let (yaw, shown) = (town.yaw, taunt.is_some_and(|t| t.1));
            Body { feet, yaw, pitch: game.me.pitch, pose: None, plate: false, shown }
        });
        let dress = self.seen(Who::Me, None, game.skin(Who::Me));
        let mut us = self.own.take().unwrap_or_else(|| Figure::new(&dress, self.dice.roll() as f32, !look.fine));
        us.wear(&dress);
        us.outlined = false;
        us.since_shot = self.shots.get(&Who::Me).copied().unwrap_or(9.0);
        if !game.taunting() && std::mem::take(&mut self.taunted) {
            us.taunt(None, 0.0);
        }
        if !self.taunted {
            self.poses.entry(Who::Me).or_default().step(&mut us, body.pose);
        }
        let now = Now { feet: small(body.feet), yaw: body.yaw as f32, pitch: body.pitch as f32, floor: [0.0; 2] };
        us.step(&now, self.view.eye, look.calm, dt);
        if body.shown {
            self.whose.insert(self.in_view, Who::Me);
            self.figures.insert(self.in_view, us);
            self.in_view += 1;
        } else {
            self.own = Some(us);
        }
    }

    /// Everybody who is in the picture, and we ourselves.
    pub fn everyone(&self) -> impl Iterator<Item = (Who, &Figure)> {
        let seen = self.whose.iter().copied().zip(&self.figures).take(self.in_view);
        seen.chain(self.own.as_ref().map(|us| (Who::Me, us)))
    }
}
