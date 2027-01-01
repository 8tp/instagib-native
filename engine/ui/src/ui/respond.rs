//! Input: from events to hovered, pressed, clicked and focused nodes.

use super::Ui;
use super::id::Id;
use super::layout::NONE;
use super::node::{Content, Flags};
use crate::draw::list::Ctx;
use crate::geom::{Affine, Corner, Corners, Rect, Vec2, vec2};
use crate::input::{Cue, Cursor, Event, Key, KeyPress, MouseButton, NamedKey, Pad};

/// Two clicks closer than this count as a double click.
const DOUBLE_CLICK: f64 = 0.35;
/// One wheel notch, in logical pixels.
const NOTCH: f32 = 100.0;

/// What happened to a node, known before its children are built.
#[derive(Clone, Copy, Debug)]
pub struct Response {
    pub id: Id,
    /// Where it was drawn last, in logical pixels of the window.
    pub rect: Rect,
    pub hovered: bool,
    pub pressed: bool,
    /// Has the keyboard.
    pub focused: bool,
    /// Has the keyboard and should show it: the last input was a key or a gamepad.
    pub focus_visible: bool,
    pub clicked: bool,
    pub double_clicked: bool,
    pub right_clicked: bool,
    pub drag: Option<Drag>,
}

/// A press that may move. Positions are in the node's own box, undoing any transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub start: Vec2,
    pub pos: Vec2,
    pub began: bool,
    pub ended: bool,
}

/// A node the pointer or the focus can land on, as it was drawn.
#[derive(Clone, Copy)]
pub(crate) struct Hit {
    pub id: Id,
    /// The nearest enclosing hit.
    pub parent: Option<u32>,
    /// Logical pixels, before the context's transform.
    pub rect: Rect,
    pub corners: Corners,
    pub ctx: Ctx,
    pub flags: Flags,
    pub scroll: [bool; 2],
    pub cursor: Cursor,
    pub root: u32,
}

impl Hit {
    fn local(&self, p: Vec2, scale: f32) -> Vec2 {
        self.ctx.affine().inverse().apply(p) * (1.0 / scale)
    }
    pub fn contains(&self, p: Vec2, scale: f32) -> bool {
        let q = self.local(p, scale) - self.rect.origin();
        self.ctx.clip_rect().contains(p)
            && inside_shape(q, self.rect.size(), self.corners)
            && self.in_shaped_clip(p, scale)
    }
    /// The nearest shaped clip counts; panels don't nest their cuts deeper than that.
    fn in_shaped_clip(&self, p: Vec2, scale: f32) -> bool {
        if self.ctx.shaped == 0 {
            return true;
        }
        let [a, b, c, d] = self.ctx.shape_m;
        let m = Affine {
            a,
            b,
            c,
            d,
            tx: self.ctx.shape_t[0],
            ty: self.ctx.shape_t[1],
        };
        let q = m.apply(p) - vec2(self.ctx.shape[0], self.ctx.shape[1]);
        let corners = Corners(self.ctx.shape_corners.map(|c| {
            if c < 0.0 {
                Corner::Cut(-c / scale * 0.5)
            } else {
                Corner::Round(c / scale)
            }
        }));
        inside_shape(
            q * (1.0 / scale),
            vec2(self.ctx.shape[2], self.ctx.shape[3]) * (1.0 / scale),
            corners,
        )
    }
    /// The box in target pixels, clipped or not.
    pub fn target_rect(&self, scale: f32) -> Rect {
        self.ctx.affine().apply_rect(self.rect.scale(scale))
    }
}

fn inside_shape(p: Vec2, size: Vec2, corners: Corners) -> bool {
    if !crate::geom::rect(0.0, 0.0, size.x, size.y).contains(p) {
        return false;
    }
    let q = size - p;
    let from_corner = [p, vec2(q.x, p.y), q, vec2(p.x, q.y)];
    corners.0.iter().zip(from_corner).all(|(c, d)| match *c {
        Corner::Square => true,
        Corner::Cut(w) => 2.0 * d.x + d.y >= 2.0 * w,
        Corner::Round(r) => d.x >= r || d.y >= r || (vec2(r, r) - d).length() <= r,
    })
}

#[derive(Default)]
pub(crate) struct Pointer {
    /// Target pixels; `None` outside the window.
    pub pos: Option<Vec2>,
    pub press: Option<Id>,
    press_at: Vec2,
    pub button: Option<MouseButton>,
    last_click: Option<(f64, Id)>,
    moved: bool,
}

/// What the current step delivers. Cleared before the next one.
#[derive(Default)]
pub(crate) struct Moment {
    pub clicked: Option<Id>,
    pub double: bool,
    pub right_clicked: Option<Id>,
    pub key: Option<KeyPress>,
    /// The key came from a gamepad: text fields must not swallow the arrows.
    pub from_pad: bool,
    pub text: Option<String>,
    pub ime: Option<(String, Option<(usize, usize)>)>,
    pub drag_began: bool,
    pub drag_ended: Option<Id>,
    /// Where the button went down, for closing popovers.
    pub pressed_root: Option<Option<u32>>,
    pub pressed_button: Option<MouseButton>,
    pub wheel: bool,
    /// Somebody did something, whether or not anything came of it.
    pub used: bool,
}

impl Moment {
    fn is_empty(&self) -> bool {
        self.clicked.is_none()
            && self.right_clicked.is_none()
            && self.key.is_none()
            && self.text.is_none()
            && self.ime.is_none()
            && self.drag_ended.is_none()
            && self.pressed_root.is_none()
    }
}

/// Whether a key presses what has the focus.
fn presses(k: &KeyPress, h: &Hit, pad: bool) -> bool {
    k.letter(" ") || (k.is(NamedKey::Enter) && (pad || !h.flags.leaves_enter))
}

impl Ui {
    /// Queues an input event. It takes effect in the next `frame`.
    pub fn event(&mut self, e: Event) {
        if let (Event::PointerMoved(_), Some(Event::PointerMoved(last))) =
            (&e, self.queue.back_mut())
        {
            if let Event::PointerMoved(p) = e {
                *last = p;
            }
            return;
        }
        self.queue.push_back(e);
    }

    /// Applies queued events up to and including the first that a view can react to.
    pub(super) fn dispatch(&mut self) {
        self.moment = Moment::default();
        while let Some(e) = self.queue.pop_front() {
            self.apply(e);
            if !self.moment.is_empty() {
                break;
            }
        }
        self.update_hover();
        if std::mem::take(&mut self.pointer.moved) && self.pointer.press.is_none() {
            self.focus_follows_pointer();
        }
    }

    /// The pointer and the focus are one cursor: moving onto a control brings the focus along.
    /// A field that is being typed in keeps it, and a field never takes it this way.
    fn focus_follows_pointer(&mut self) {
        let over = self.ancestor(self.hit_at_pointer(), |h| h.flags.focus);
        let Some(target) = over.map(|i| self.hits[i as usize]) else {
            return;
        };
        let typing = self.focused_hit().is_some_and(|h| h.flags.typing);
        if !typing && !target.flags.typing && self.focus != Some(target.id) {
            self.focus = Some(target.id);
            self.focus_ring = false;
        }
    }

    fn apply(&mut self, e: Event) {
        self.moment.used |= match &e {
            Event::PointerMoved(p) => self.pointer.pos != Some(*p),
            Event::Key(k) => k.down,
            Event::PointerLeft | Event::WindowFocus(_) => false,
            _ => true,
        };
        match e {
            Event::PointerMoved(p) => {
                self.pointer.pos = Some(p);
                self.pointer.moved = true;
            }
            Event::PointerLeft => self.pointer.pos = None,
            Event::PointerDown(b) => self.pointer_down(b),
            Event::PointerUp(b) => self.pointer_up(b),
            Event::WheelLines(d) => self.wheel(d * NOTCH, true),
            Event::WheelPixels(d) => self.wheel(d * (1.0 / self.scale), false),
            Event::Key(k) => {
                if !k.repeat && (k.is(NamedKey::Enter) || k.letter(" ")) {
                    self.key_is_down = k.down;
                }
                if k.down {
                    self.key_was_used = false;
                    self.key_down(k, false);
                }
            }
            // The letter of a shortcut must not also be typed into the field it opened.
            Event::Text(_) if self.key_was_used => {}
            Event::Text(t) | Event::ImeCommit(t) => self.moment.text = Some(t),
            Event::ImePreedit(t, caret) => self.moment.ime = Some((t, caret)),
            Event::Pad(p) => self.key_down(pad_key(p), true),
            Event::WindowFocus(true) => {}
            Event::WindowFocus(false) => {
                self.moment.drag_ended = self.pointer.press.take();
                self.pointer.button = None;
                self.key_is_down = false;
            }
        }
    }

    fn key_down(&mut self, k: KeyPress, pad: bool) {
        self.moment.from_pad = pad;
        if self.focus_ring || pad {
            let target = self
                .focused_hit()
                .filter(|h| h.flags.click && h.root >= self.modal_root);
            if let Some(h) = target.filter(|h| !k.repeat && presses(&k, h, pad)) {
                self.moment.clicked = Some(h.id);
                self.key_was_used = true;
                return;
            }
        }
        // Working a control with the keys shows where they go.
        let arrow = [
            NamedKey::ArrowUp,
            NamedKey::ArrowDown,
            NamedKey::ArrowLeft,
            NamedKey::ArrowRight,
        ];
        self.focus_ring |=
            arrow.iter().any(|a| k.is(*a)) && self.focused_hit().is_some_and(|h| !h.flags.typing);
        self.moment.key = Some(k);
    }

    fn pointer_down(&mut self, b: MouseButton) {
        let over = self.hit_at_pointer();
        self.moment.pressed_root = Some(over.map(|h| self.hits[h as usize].root));
        self.moment.pressed_button = Some(b);
        self.focus_ring = false;
        if b != MouseButton::Left || self.pointer.button.is_some() {
            return;
        }
        self.pointer.button = Some(b);
        self.pointer.press_at = self.pointer.pos.unwrap_or_default();
        let wants = |f: Flags| f.click || f.drag || f.focus;
        let target = self
            .ancestor(over, |h| wants(h.flags))
            .map(|i| self.hits[i as usize]);
        self.pointer.press = target.map(|h| h.id);
        self.moment.drag_began = target.is_some();
        let keyboard = self
            .ancestor(over, |h| h.flags.focus)
            .map(|i| self.hits[i as usize].id);
        self.set_focus_quietly(keyboard);
    }

    fn pointer_up(&mut self, b: MouseButton) {
        let over = self.hit_at_pointer();
        if b == MouseButton::Right {
            self.moment.right_clicked = self
                .ancestor(over, |h| h.flags.click)
                .map(|i| self.hits[i as usize].id);
            return;
        }
        if b != MouseButton::Left {
            return;
        }
        self.pointer.button = None;
        let Some(press) = self.pointer.press.take() else {
            return;
        };
        self.moment.drag_ended = Some(press);
        let Some(i) = self.ancestor(over, |h| h.id == press && h.flags.click) else {
            return;
        };
        let id = self.hits[i as usize].id;
        self.moment.clicked = Some(id);
        let last = self.pointer.last_click.take();
        self.moment.double = last.is_some_and(|(t, l)| l == id && self.now - t < DOUBLE_CLICK);
        self.pointer.last_click = (!self.moment.double).then_some((self.now, id));
    }

    fn wheel(&mut self, d: Vec2, smooth: bool) {
        self.moment.wheel |= d != Vec2::ZERO;
        self.scroll_from(self.hit_at_pointer(), d, smooth);
    }

    /// Scrolls the nearest box around a hit that can still go that way. False: none can.
    fn scroll_from(&mut self, mut at: Option<u32>, d: Vec2, smooth: bool) -> bool {
        while let Some(i) = at {
            let hit = self.hits[i as usize];
            // A wheel over a sideways strip scrolls it sideways.
            let d = if hit.scroll == [true, false] && d.x == 0.0 {
                vec2(d.y, 0.0)
            } else {
                d
            };
            if hit.scroll != [false; 2] && self.scroll_by(hit.id, d, smooth) {
                return true;
            }
            at = hit.parent;
        }
        false
    }

    /// For a controller, which points at nothing: scrolls what the focus is in, or the largest
    /// box on the page that goes up and down. In logical pixels.
    pub fn scroll_page(&mut self, down: f32) {
        let d = vec2(0.0, down);
        let focus = self.focus.and_then(|id| self.hits.iter().rposition(|h| h.id == id));
        let goes = |i: u32| {
            let h = &self.hits[i as usize];
            h.scroll[1] && h.root >= self.modal_root && self.scroll_state(h.id).max.y > 0.0
        };
        let around = self.ancestor(focus.map(|i| i as u32), |h| {
            h.scroll[1] && self.scroll_state(h.id).max.y > 0.0
        });
        let size = |i: &u32| {
            let r = self.hits[*i as usize].rect;
            (r.w * r.h) as u32
        };
        let largest = || (0..self.hits.len() as u32).filter(|i| goes(*i)).max_by_key(size);
        self.scroll_from(around.or_else(largest), d, false);
    }

    /// The topmost node under the pointer. Nothing behind a modal panel can be reached. An inert
    /// group is as if it were not there: what lies beneath gets the pointer, be it the box around
    /// the group or a button that a message happens to lie on.
    pub(crate) fn hit_at_pointer(&self) -> Option<u32> {
        let p = self.pointer.pos?;
        let there = |i: &usize| {
            let h = &self.hits[*i];
            let inert = |h: &Hit| h.flags.inert;
            h.flags.any() && h.contains(p, self.scale) && self.ancestor(Some(*i as u32), inert).is_none()
        };
        let found = (0..self.hits.len()).rev().find(there)?;
        (self.hits[found].root >= self.modal_root).then_some(found as u32)
    }

    fn ancestor(&self, from: Option<u32>, want: impl Fn(&Hit) -> bool) -> Option<u32> {
        let mut at = from;
        while let Some(i) = at {
            if want(&self.hits[i as usize]) {
                return Some(i);
            }
            at = self.hits[i as usize].parent;
        }
        None
    }

    fn update_hover(&mut self) {
        self.hot.clear();
        let mut at = self.hit_at_pointer();
        self.output.cursor = Cursor::Arrow;
        while let Some(i) = at {
            let h = &self.hits[i as usize];
            self.hot.push(h.id);
            if self.output.cursor == Cursor::Arrow {
                self.output.cursor = h.cursor;
            }
            at = h.parent;
        }
    }

    pub(crate) fn focused_hit(&self) -> Option<Hit> {
        let id = self.focus?;
        self.hits.iter().rev().find(|h| h.id == id).copied()
    }
    /// Where the pointer is, in pixels of the window. None while it is outside.
    pub fn pointer_px(&self) -> Option<Vec2> {
        self.pointer.pos
    }

    /// Where the pointer is inside a hovered node, as fractions of its box.
    pub fn pointer_in(&self, id: Id) -> Option<Vec2> {
        let p = self.pointer.pos.filter(|_| self.hot.contains(&id))?;
        let hit = self.hits.iter().rev().find(|h| h.id == id)?;
        let at = hit.local(p, self.scale) - hit.rect.origin();
        Some(vec2(
            at.x / hit.rect.w.max(1e-3),
            at.y / hit.rect.h.max(1e-3),
        ))
    }

    /// Whether the wheel has just turned, either way and also where nothing scrolls.
    pub fn wheel_turned(&self) -> bool {
        self.moment.wheel
    }

    /// The figures inside a node of the last picture, in the order they were made, for tests.
    #[doc(hidden)]
    pub fn figures_in(&self, id: Id) -> Vec<String> {
        let figure = |content| match content {
            Content::Number { chars, .. } => {
                Some(self.chars[chars.0 as usize..chars.1 as usize].to_string())
            }
            _ => None,
        };
        self.inside(id).into_iter().filter_map(figure).collect()
    }

    /// The names of the icons there, for tests.
    #[doc(hidden)]
    pub fn icons_in(&self, id: Id) -> Vec<&'static str> {
        let name = |content| match content {
            Content::Icon(icon, _) => Some(icon.name),
            _ => None,
        };
        self.inside(id).into_iter().filter_map(name).collect()
    }

    /// The words there, for tests.
    #[doc(hidden)]
    pub fn words_in(&self, id: Id) -> Vec<&str> {
        let words = |content| match content {
            Content::Text { id, .. } => Some(self.res.text.words(id)),
            _ => None,
        };
        self.inside(id).into_iter().filter_map(words).collect()
    }

    /// Every word of the last picture and where it is, in pixels of the window, for tests that
    /// click at words. Nothing the first time: from then on they are noted.
    #[doc(hidden)]
    pub fn written(&mut self) -> &[(String, Rect)] {
        self.written.get_or_insert_default()
    }

    /// What is inside a node, in the order it was made.
    fn inside(&self, id: Id) -> Vec<Content> {
        let top = (0..self.nodes.len()).find(|i| self.nodes[*i].id == id);
        let (mut left, mut found) = (Vec::from_iter(top.map(|i| i as u32)), Vec::new());
        while let Some(i) = left.pop() {
            found.push(self.nodes[i as usize].content);
            let first = left.len();
            let mut child = self.tree.links[i as usize].first;
            while child != NONE {
                left.push(child);
                child = self.tree.links[child as usize].next;
            }
            left[first..].reverse();
        }
        found
    }

    /// Where a node is in the last picture, in logical pixels of the window.
    pub fn rect_of(&self, id: Id) -> Option<Rect> {
        let there = self.states.get(&id).filter(|s| s.painted == self.paints);
        there.map(|s| s.rect).filter(|r| !r.is_empty())
    }

    /// Whether the pointer and the keys get there: no modal layer lies over it.
    pub fn reaches(&self, id: Id) -> bool {
        self.modal.is_none() || self.hits.iter().any(|h| h.id == id && h.root >= self.modal_root)
    }

    /// The state of a node that may not have been built yet this frame.
    pub fn peek(&mut self, id: Id) -> Response {
        self.respond(id, Flags::default())
    }

    pub(crate) fn respond(&mut self, id: Id, flags: Flags) -> Response {
        let mut r = Response {
            id,
            rect: self.states.get(&id).map_or(Rect::ZERO, |s| s.rect),
            hovered: false,
            pressed: false,
            focused: self.focus == Some(id),
            focus_visible: self.focus == Some(id) && self.focus_ring,
            clicked: self.moment.clicked == Some(id),
            double_clicked: false,
            right_clicked: self.moment.right_clicked == Some(id),
            drag: None,
        };
        r.hovered = self.hot.contains(&id);
        r.pressed = self.pointer.press == Some(id) && (r.hovered || flags.drag);
        r.double_clicked = r.clicked && self.moment.double;
        if self.pointer.press == Some(id) || self.moment.drag_ended == Some(id) {
            r.drag = self.drag_of(id);
        }
        if r.clicked || r.right_clicked || self.moment.drag_ended == Some(id) {
            self.again = true;
        }
        r
    }

    fn drag_of(&self, id: Id) -> Option<Drag> {
        let hit = self.hits.iter().rev().find(|h| h.id == id)?;
        let local = |p: Vec2| hit.local(p, self.scale) - hit.rect.origin();
        Some(Drag {
            start: local(self.pointer.press_at),
            pos: local(self.pointer.pos.unwrap_or(self.pointer.press_at)),
            began: self.moment.drag_began,
            ended: self.moment.drag_ended == Some(id),
        })
    }

    // --- keys

    /// Builds the control of a settings row. While the row has the focus, the control gets the
    /// keys as if it had it itself.
    pub(crate) fn with_keys_of<R>(&mut self, row: Id, focused: bool, f: impl FnOnce(&mut Ui) -> R) {
        self.keys_of = Some(super::KeysOf { row, focused });
        f(self);
        self.keys_of = None;
        if focused {
            // At the end of a range the focus must not wander off sideways.
            self.take_key(|k| k.is(NamedKey::ArrowLeft) || k.is(NamedKey::ArrowRight));
        }
    }

    pub(crate) fn has_keys(&self, id: Id) -> bool {
        self.focus == Some(id) || self.keys_of.is_some_and(|k| k.focused)
    }

    /// A settings row has the focus and lends its keys to the control being built.
    pub(crate) fn keys_go_to_control(&self) -> bool {
        self.keys_of.is_some_and(|k| k.focused)
    }

    /// Enter or Space on a focused settings row, for the first control that asks.
    pub(crate) fn takes_enter(&mut self) -> bool {
        self.keys_go_to_control() && self.take_enter()
    }

    /// The same for a control that can also stand alone, and has the focus itself then.
    pub(crate) fn takes_enter_at(&mut self, id: Id) -> bool {
        self.has_keys(id) && self.take_enter()
    }

    fn take_enter(&mut self) -> bool {
        self.take_key(|k| !k.repeat && (k.is(NamedKey::Enter) || k.letter(" ")))
    }

    /// Left or Right for a switch in a settings row: off or on.
    pub(crate) fn takes_sideways(&mut self, id: Id) -> Option<bool> {
        if self.focus == Some(id) || !self.has_keys(id) {
            return None;
        }
        let mut to = None;
        self.take_key(|k| {
            to = match () {
                () if k.is(NamedKey::ArrowLeft) => Some(false),
                () if k.is(NamedKey::ArrowRight) => Some(true),
                () => None,
            };
            to.is_some()
        });
        to
    }

    /// Inside a settings row only the row can have the focus, except while typing.
    pub(super) fn borrow_focus(&mut self, id: Id, mut flags: Flags) -> Flags {
        let Some(k) = self.keys_of.filter(|_| flags.focus) else {
            return flags;
        };
        if flags.typing {
            flags.passed_by = true;
            return flags;
        }
        if self.focus == Some(id) {
            self.set_focus_quietly(Some(k.row));
        }
        if flags.click && self.takes_enter() {
            self.moment.clicked = Some(id);
        }
        flags.focus = false;
        flags
    }

    /// Where the focus goes when a field is done with it.
    pub(crate) fn release_focus(&mut self) {
        self.set_focus_quietly(self.keys_of.map(|k| k.row));
    }

    /// Hands the current key to `f`; when it returns true nobody else sees the key. Behind a
    /// dialog there are no keys, not even for a control that still has the focus.
    pub fn take_key(&mut self, f: impl FnOnce(&KeyPress) -> bool) -> bool {
        if self.behind_modal() {
            return false;
        }
        let taken = self.moment.key.as_ref().is_some_and(f);
        if taken {
            self.moment.key = None;
            self.key_was_used = true;
            self.again = true;
        }
        taken
    }

    /// A key for the whole screen, such as Escape or `/`. Quiet while the player types in a
    /// field, and while a dialog that does not contain this call is open.
    pub fn shortcut(&mut self, key: impl Into<Shortcut>) -> bool {
        let typing = self.focused_hit().is_some_and(|h| h.flags.typing);
        let want = key.into();
        self.take_key(|k| match want {
            Shortcut::Named(n) => k.is(n) && !(typing && n != NamedKey::Escape),
            Shortcut::Letter(c) => !typing && k.mods.is_empty() && k.letter(c),
            Shortcut::Command(c) => k.command() && k.letter(c),
        })
    }

    /// Whether a key like this was pressed that nothing has taken. It is left there.
    pub fn sees_key(&self, f: impl FnOnce(&KeyPress) -> bool) -> bool {
        !self.behind_modal() && self.moment.key.as_ref().is_some_and(f)
    }

    /// Whether Enter or Space is down, for what has to be held. A press says so only as it begins.
    pub fn key_is_down(&self) -> bool {
        self.key_is_down
    }

    /// More has happened than what this build knows of, and it is built once more for that. Whatever
    /// counts on something being held waits until then: it may have been let go long ago.
    pub fn is_behind(&self) -> bool {
        !self.queue.is_empty()
    }

    /// Whether somebody did something in this step: a click, a key, the wheel, or moved the pointer.
    /// A pointer that lies still is nobody.
    pub fn is_used(&self) -> bool {
        self.moment.used
    }

    /// Whether typed keys belong to a field now, and not to the screen.
    pub fn typing(&self) -> bool {
        self.focused_hit().is_some_and(|h| h.flags.typing)
    }

    /// Text was typed that no field has claimed.
    pub(crate) fn loose_text(&self) -> bool {
        let typing = self.focused_hit().is_some_and(|h| h.flags.typing);
        let printable = |t: &String| t.chars().any(|c| !c.is_control() && c != ' ');
        !typing && !self.behind_modal() && self.moment.text.as_ref().is_some_and(printable)
    }

    pub(super) fn default_key(&mut self) {
        let Some(k) = self.moment.key.take() else {
            return;
        };
        let dir = match &k.key {
            Key::Named(NamedKey::Tab) => return self.focus_step(if k.shift() { -1 } else { 1 }),
            Key::Named(NamedKey::ArrowUp) => vec2(0.0, -1.0),
            Key::Named(NamedKey::ArrowDown) => vec2(0.0, 1.0),
            Key::Named(NamedKey::ArrowLeft) => vec2(-1.0, 0.0),
            Key::Named(NamedKey::ArrowRight) => vec2(1.0, 0.0),
            // Nobody claimed Enter: it presses what the pointer brought the focus to.
            _ if (k.is(NamedKey::Enter) || k.letter(" ")) && !k.repeat => {
                let target = self
                    .focused_hit()
                    .filter(|h| h.flags.click && h.root >= self.modal_root);
                let target = target.filter(|h| presses(&k, h, false));
                self.press_next = target.map(|h| h.id);
                self.key_was_used |= target.is_some();
                self.again |= target.is_some();
                return;
            }
            Key::Named(NamedKey::Escape) if self.focus.is_some() => {
                self.set_focus_quietly(None);
                self.again = true;
                return;
            }
            _ => return,
        };
        self.focus_towards(dir);
    }

    // --- focus

    /// The node that has the keyboard.
    pub fn focused(&self) -> Option<Id> {
        self.focus
    }
    /// Gives a node the keyboard and shows it.
    pub fn focus(&mut self, id: Id) {
        self.set_focus_quietly(Some(id));
        self.focus_ring = true;
        self.scroll_into_view(id);
    }
    /// Gives a node the keyboard as a screen opens. The ring shows only if keys or a gamepad
    /// brought the player here.
    pub fn focus_quietly(&mut self, id: Id) {
        self.set_focus_quietly(Some(id));
    }
    pub fn blur(&mut self) {
        self.set_focus_quietly(None);
    }
    pub(crate) fn set_focus_quietly(&mut self, id: Option<Id>) {
        if self.focus != id {
            self.focus = id;
            self.again = true;
        }
    }

    fn focusable(&self) -> impl Iterator<Item = &Hit> {
        self.hits
            .iter()
            .filter(|h| h.flags.focus && !h.flags.passed_by && h.root >= self.modal_root)
    }

    pub(super) fn focus_step(&mut self, step: i32) {
        let ids: Vec<Id> = self.focusable().map(|h| h.id).collect();
        if ids.is_empty() {
            return;
        }
        let n = ids.len() as i32;
        let at = ids.iter().position(|i| Some(*i) == self.focus);
        let next = match at {
            Some(i) => (i as i32 + step).rem_euclid(n),
            None if step > 0 => 0,
            None => n - 1,
        };
        self.move_focus(ids[next as usize]);
    }

    /// Moves to the nearest focusable node in a direction, preferring ones straight ahead.
    fn focus_towards(&mut self, dir: Vec2) {
        let Some(from) = self.focused_hit().map(|h| h.target_rect(self.scale)) else {
            return self.focus_step(if dir.x + dir.y > 0.0 { 1 } else { -1 });
        };
        let score = |r: Rect| {
            let (ahead, aside) = if dir.x != 0.0 {
                let gap = if dir.x > 0.0 {
                    r.x - from.right()
                } else {
                    from.x - r.right()
                };
                (
                    gap,
                    gap_between(
                        from.y,
                        from.bottom(),
                        r.y,
                        r.bottom(),
                        from.center().y - r.center().y,
                    ),
                )
            } else {
                let gap = if dir.y > 0.0 {
                    r.y - from.bottom()
                } else {
                    from.y - r.bottom()
                };
                (
                    gap,
                    gap_between(
                        from.x,
                        from.right(),
                        r.x,
                        r.right(),
                        from.center().x - r.center().x,
                    ),
                )
            };
            // Sideways the same row comes first, however far it goes: rows line up.
            let beside = if dir.x != 0.0 && r.y.max(from.y) >= r.bottom().min(from.bottom()) {
                ANOTHER_ROW * self.scale
            } else {
                0.0
            };
            // A little overlap is allowed: rows may touch or share a border.
            (ahead > -2.0 * self.scale).then_some(ahead.max(0.0) + aside * 2.5 + beside)
        };
        let best = self
            .focusable()
            .filter(|h| Some(h.id) != self.focus)
            .filter_map(|h| score(h.target_rect(self.scale)).map(|s| (s, h.id)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id)) = best {
            self.move_focus(id);
        }
    }

    fn move_focus(&mut self, id: Id) {
        self.focus(id);
        self.cue(Cue::Move);
    }
}

/// Added sideways to what stands higher or lower than the control it starts from.
const ANOTHER_ROW: f32 = 4000.0;

/// Distance between two spans, or a small tie-breaker when they overlap.
fn gap_between(a0: f32, a1: f32, b0: f32, b1: f32, centers: f32) -> f32 {
    let gap = (b0 - a1).max(a0 - b1);
    if gap > 0.0 {
        gap + 1.0
    } else {
        centers.abs() * 0.01
    }
}

fn pad_key(p: Pad) -> KeyPress {
    let mut k = KeyPress::named(match p {
        Pad::Up => NamedKey::ArrowUp,
        Pad::Down => NamedKey::ArrowDown,
        Pad::Left => NamedKey::ArrowLeft,
        Pad::Right => NamedKey::ArrowRight,
        Pad::Next | Pad::Previous => NamedKey::Tab,
        Pad::Accept => NamedKey::Enter,
        Pad::Back => NamedKey::Escape,
    });
    if p == Pad::Previous {
        k.mods = crate::input::Modifiers::SHIFT;
    }
    k
}

/// A key a screen listens for.
#[derive(Clone, Copy, Debug)]
pub enum Shortcut {
    Named(NamedKey),
    /// A bare letter or sign, such as `"/"`.
    Letter(&'static str),
    /// With Ctrl, or Command on a Mac.
    Command(&'static str),
}

impl From<NamedKey> for Shortcut {
    fn from(k: NamedKey) -> Shortcut {
        Shortcut::Named(k)
    }
}
impl From<&'static str> for Shortcut {
    fn from(k: &'static str) -> Shortcut {
        Shortcut::Letter(k)
    }
}
