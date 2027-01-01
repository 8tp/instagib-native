//! Scroll positions: wheel glide, touchpad distances and scroll-into-view.

use super::Ui;
use super::id::Id;
use crate::geom::{Rect, Vec2, vec2};

/// How fast the view closes in on its target, per second.
const GLIDE: f32 = 22.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Scroll {
    /// What is drawn now, in logical pixels.
    pub offset: Vec2,
    pub target: Vec2,
    /// The largest offset.
    pub max: Vec2,
    /// The size of the window onto the content.
    pub view: Vec2,
    /// The time it last moved, to fade the bar out.
    pub moved: f64,
    stepped: f64,
}

impl Scroll {
    /// Returns true while it still moves.
    pub(crate) fn step(&mut self, now: f64) -> bool {
        let dt = (now - self.stepped).clamp(0.0, 0.1) as f32;
        self.stepped = now;
        let clamp =
            |v: Vec2, m: Vec2| vec2(v.x.clamp(0.0, m.x.max(0.0)), v.y.clamp(0.0, m.y.max(0.0)));
        self.target = clamp(self.target, self.max);
        let left = self.target - self.offset;
        if left.length() < 0.25 {
            self.offset = self.target;
            return false;
        }
        self.offset = clamp(self.offset + left * (1.0 - (-dt * GLIDE).exp()), self.max);
        self.moved = now;
        true
    }
}

impl Ui {
    /// Moves a scroll box. Returns false when it cannot go any further that way.
    pub(crate) fn scroll_by(&mut self, id: Id, d: Vec2, smooth: bool) -> bool {
        let (now, calm) = (self.now, self.reduced_motion);
        let Some(s) = self.states.get_mut(&id).and_then(|s| s.scroll.as_mut()) else {
            return false;
        };
        let to = s.target + d;
        let to = vec2(
            to.x.clamp(0.0, s.max.x.max(0.0)),
            to.y.clamp(0.0, s.max.y.max(0.0)),
        );
        if to == s.target {
            return false;
        }
        if s.offset == s.target {
            // The time it stood still does not count: start as if a frame had just passed.
            s.stepped = now - 1.0 / 120.0;
        }
        s.target = to;
        s.moved = now;
        if !smooth || calm {
            s.offset = to;
        }
        self.dirty = true;
        true
    }

    /// Moves a scroll box to where it is at this moment, for lists that build only what is
    /// in view.
    pub(crate) fn advance_scroll(&mut self, id: Id) -> Scroll {
        let now = self.now;
        let Some(s) = self.states.get_mut(&id).and_then(|s| s.scroll.as_mut()) else {
            return self.new_scroll(id);
        };
        let moving = s.step(now);
        let s = *s;
        self.animating |= moving;
        s
    }

    pub fn scroll_state(&self, id: Id) -> Scroll {
        self.states
            .get(&id)
            .and_then(|s| s.scroll)
            .unwrap_or_else(|| self.new_scroll(id))
    }

    /// At its start, with the size it had when it was last there.
    fn new_scroll(&self, id: Id) -> Scroll {
        Scroll {
            view: self.sizes.get(&id).copied().unwrap_or(Vec2::ZERO),
            ..Scroll::default()
        }
    }

    pub(super) fn scroll_mut(&mut self, id: Id) -> &mut Scroll {
        let new = self.new_scroll(id);
        self.state_mut(id).scroll.get_or_insert(new)
    }

    /// Scrolls a box so that its content's `y` is at the top.
    pub fn scroll_to(&mut self, id: Id, offset: Vec2, smooth: bool) {
        let s = self.scroll_mut(id);
        s.target = offset;
        if !smooth {
            s.offset = offset;
        }
        self.dirty = true;
    }

    /// Scrolls just enough for a rectangle of the content to be in view.
    pub fn scroll_to_show(&mut self, id: Id, r: Rect, margin: f32) {
        let Some(s) = self.states.get_mut(&id).and_then(|s| s.scroll.as_mut()) else {
            return;
        };
        let fit = |at: f32, size: f32, off: f32, view: f32| {
            if at - margin < off {
                at - margin
            } else if at + size + margin > off + view {
                at + size + margin - view
            } else {
                off
            }
        };
        if s.offset == s.target {
            s.stepped = self.now - 1.0 / 120.0;
        }
        s.target = vec2(
            fit(r.x, r.w, s.target.x, s.view.x),
            fit(r.y, r.h, s.target.y, s.view.y),
        );
        self.dirty = true;
    }

    /// Brings a node into view in every scroll box around it.
    pub(crate) fn scroll_into_view(&mut self, id: Id) {
        let Some(hit) = self.hits.iter().rev().find(|h| h.id == id).copied() else {
            return;
        };
        let mut at = hit.parent;
        while let Some(i) = at {
            let outer = self.hits[i as usize];
            if outer.scroll != [false; 2] {
                let off = self.scroll_state(outer.id).offset;
                let r = hit.rect.translate(off - outer.rect.origin());
                self.scroll_to_show(outer.id, r, 12.0);
            }
            at = outer.parent;
        }
    }
}
