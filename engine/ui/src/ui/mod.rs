//! The frame: run the view, lay it out, paint it, and remember what the next frame needs.
//!
//! A view is a plain function that builds the screen from scratch. It only runs when
//! something changed; in between, the last frame's picture stays valid.

pub mod id;
pub mod layout;
pub mod node;
pub(crate) mod paint;
pub mod respond;
pub mod scroll;
mod zoom;

use crate::color::Color;
use crate::draw::list::{DrawList, Mark};
use crate::draw::{Painter, Resources};
use crate::geom::{Rect, Vec2, vec2};
use crate::input::{Clipboard, Cue, Event, MemoryClipboard, Output};
use crate::motion::{Anim, Motion, Transition};
use crate::pad::Maker;
use crate::text::{Lang, TextId, TextStyle};
use crate::theme::Theme;
use hashbrown::HashMap;
use id::{Id, IdMap};
use layout::{BoxStyle, Measure, NONE, Tree};
use node::{Content, Deco, El, Fx, Node, Widget};
use respond::{Hit, Moment, Pointer};
use scroll::Scroll;
use std::any::Any;
use std::collections::VecDeque;
use std::hash::Hash;
use std::panic::Location;

/// State nobody touched for this many seconds is dropped.
const FORGET_SECONDS: f64 = 600.0;
/// So many sizes are kept, which is several times what all pages have.
const SIZES: usize = 4000;

/// What is remembered about a node between frames.
#[derive(Default)]
pub(crate) struct NodeState {
    /// Logical pixels in the window.
    pub rect: Rect,
    pub painted: u64,
    pub entered: f64,
    pub scroll: Option<Scroll>,
    used: f64,
}

struct AnimSlot {
    anim: Anim,
    used: u64,
}

/// Where a floating layer goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Covers the window; arrange the panel inside it like any other child.
    Window,
    /// Next to a node drawn earlier, flipped to the other side when there is no room.
    Beside {
        anchor: Id,
        side: Side,
        align: f32,
        gap: f32,
    },
    /// At a point in the window, in logical pixels.
    At(Vec2),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

/// How high a floating layer sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Screen,
    Dialog,
    Popover,
    Toast,
    Tooltip,
}

#[derive(Clone, Copy)]
pub(crate) struct Root {
    node: u32,
    level: Level,
    place: Place,
    modal: bool,
}

/// The settings row being built: it has the focus on behalf of the control inside.
#[derive(Clone, Copy)]
struct KeysOf {
    row: Id,
    focused: bool,
}

/// The last picture of a node that is gone, playing its exit.
pub(crate) struct Ghost {
    id: Id,
    list: DrawList,
    rect: Rect,
    how: Transition,
    start: f64,
    level: Level,
    drawn_at: f64,
}

/// A painted node that wants an exit, in case it is gone next frame.
struct Leaving {
    id: Id,
    from: Mark,
    to: Mark,
    rect: Rect,
    how: Transition,
    level: Level,
}

/// How much work was ever done, to check that a screen at rest does none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Runs of the view.
    pub builds: u64,
    pub layouts: u64,
    pub shaped: u64,
    pub rasterised: u64,
    /// Shapes in the picture now.
    pub quads: usize,
}

pub struct Options {
    /// Off gives the same text on every machine, for tests.
    pub system_fonts: bool,
}

pub struct Ui {
    pub res: Resources,
    pub output: Output,
    pub clipboard: Box<dyn Clipboard>,
    // The window.
    target: [u32; 2],
    pub(crate) scale: f32,
    pub(crate) now: f64,
    reduced_motion: bool,
    /// Whose gamepad is in the player's hands. None: keys and a mouse.
    pad: Option<Maker>,
    theme: Theme,
    /// What is built now stands on the room itself, with no panel under it.
    on_room: bool,
    // The nodes of this frame.
    tree: Tree,
    nodes: Vec<Node>,
    decos: Vec<Deco>,
    fx: Vec<Fx>,
    colors: Vec<Color>,
    chars: String,
    canvases: Vec<DrawList>,
    canvases_used: usize,
    /// The size each canvas was drawn for.
    canvas_sizes: Vec<Vec2>,
    roots: Vec<Root>,
    open: Vec<u32>,
    /// Lengths and font sizes are multiplied by this while building.
    pub(crate) zoom: f32,
    keys_of: Option<KeysOf>,
    /// The choice that is rested on, until it is asked for.
    rest: Option<usize>,
    calls: IdMap<u32>,
    // What lasts.
    states: IdMap<NodeState>,
    /// How large each drawing and each window onto a scroll box was last. A page that is opened
    /// again is right at once, and not built a second time to fit.
    pub(crate) sizes: IdMap<Vec2>,
    anims: IdMap<AnimSlot>,
    memory: HashMap<(Id, std::any::TypeId), (Box<dyn Any>, f64)>,
    // The picture.
    list: DrawList,
    last_list: DrawList,
    leaving: Vec<Leaving>,
    ghosts: Vec<Ghost>,
    layer_opacity: Vec<f32>,
    paints: u64,
    version: u64,
    last_paint: f64,
    written: Option<Vec<(String, Rect)>>,
    // Input.
    queue: VecDeque<Event>,
    pub(crate) pointer: Pointer,
    pub(crate) moment: Moment,
    pub(crate) hits: Vec<Hit>,
    hot: Vec<Id>,
    pub(crate) focus: Option<Id>,
    pub(crate) focus_ring: bool,
    /// The last key press did something, so its letter is not text.
    pub(crate) key_was_used: bool,
    /// Enter or Space is down.
    pub(crate) key_is_down: bool,
    /// What the next build should see as clicked.
    press_next: Option<Id>,
    /// Layers of the last picture, lowest first, and the topmost modal one among them.
    hit_roots: Vec<Id>,
    modal_root: u32,
    modal: Option<Id>,
    /// Open modal layers and what had the focus before each of them.
    before_modal: Vec<(Id, Option<Id>)>,
    // Scheduling.
    pub(crate) dirty: bool,
    pub(crate) again: bool,
    closing: bool,
    animating: bool,
    wake: f64,
    last_sweep: f64,
    builds: u64,
    layouts: u64,
}

impl Ui {
    pub fn new(options: Options) -> Ui {
        Ui {
            res: Resources::new(options.system_fonts),
            output: Output::default(),
            clipboard: Box::new(MemoryClipboard::default()),
            target: [1, 1],
            scale: 1.0,
            now: 0.0,
            reduced_motion: false,
            pad: None,
            theme: Theme::DOWN_RANGE,
            on_room: false,
            tree: Tree::default(),
            nodes: Vec::new(),
            decos: Vec::new(),
            fx: Vec::new(),
            colors: Vec::new(),
            chars: String::new(),
            canvases: Vec::new(),
            canvases_used: 0,
            canvas_sizes: Vec::new(),
            roots: Vec::new(),
            open: Vec::new(),
            zoom: 1.0,
            rest: None,
            keys_of: None,
            calls: IdMap::default(),
            states: IdMap::default(),
            sizes: IdMap::default(),
            anims: IdMap::default(),
            memory: HashMap::new(),
            list: DrawList::default(),
            last_list: DrawList::default(),
            leaving: Vec::new(),
            ghosts: Vec::new(),
            layer_opacity: Vec::new(),
            paints: 1,
            version: 0,
            last_paint: 0.0,
            written: None,
            queue: VecDeque::new(),
            pointer: Pointer::default(),
            moment: Moment::default(),
            hits: Vec::new(),
            hot: Vec::new(),
            focus: None,
            focus_ring: false,
            key_was_used: false,
            key_is_down: false,
            press_next: None,
            hit_roots: Vec::new(),
            modal_root: 0,
            modal: None,
            before_modal: Vec::new(),
            dirty: true,
            closing: false,
            again: false,
            animating: false,
            wake: f64::INFINITY,
            last_sweep: 0.0,
            builds: 0,
            layouts: 0,
        }
    }

    // --- settings

    /// The size of the target in device pixels, and how many of them make one logical pixel.
    pub fn set_window(&mut self, width: u32, height: u32, scale: f32) {
        let scale = scale.clamp(0.25, 8.0);
        if self.target != [width, height] || self.scale != scale {
            self.target = [width, height];
            self.scale = scale;
            self.dirty = true;
        }
    }
    pub fn set_lang(&mut self, lang: Lang) {
        self.dirty |= lang != self.lang();
        self.res.text.set_lang(lang);
    }
    pub fn lang(&self) -> Lang {
        self.res.text.lang()
    }
    /// The few words the toolkit itself says.
    pub fn either(&self, en: &'static str, ja: &'static str) -> &'static str {
        if self.lang() == Lang::Ja { ja } else { en }
    }
    /// Whose gamepad the player holds, for the signs on its buttons. None: keys and a mouse.
    pub fn set_pad(&mut self, pad: Option<Maker>) {
        self.dirty |= pad != self.pad;
        self.pad = pad;
    }
    pub fn pad(&self) -> Option<Maker> {
        self.pad
    }
    /// Turns movement into fades.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.dirty |= on != self.reduced_motion;
        self.reduced_motion = on;
    }
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }
    /// The colours and sizes everything is drawn with, from the next frame on.
    pub fn set_theme(&mut self, theme: Theme) {
        self.dirty |= theme != self.theme;
        self.theme = theme;
    }
    pub fn theme(&self) -> &Theme {
        &self.theme
    }
    /// Builds `f` in other colours, such as a piece of the run display with an ink of its own.
    pub fn in_theme(&mut self, change: impl FnOnce(&mut Theme), f: impl FnOnce(&mut Ui)) {
        let usual = self.theme;
        change(&mut self.theme);
        self.theme.wear();
        self.theme.wear_quiet(self.on_room);
        f(self);
        self.theme = usual;
        usual.wear();
        usual.wear_quiet(self.on_room);
    }
    /// Whether what comes now stands on the room itself or on a panel. The quiet inks are made for
    /// the panels, and stronger on a room that would swallow them. Returns what it was before.
    pub(crate) fn stand(&mut self, on_room: bool) -> bool {
        let before = std::mem::replace(&mut self.on_room, on_room);
        if before != on_room {
            self.theme.wear_quiet(on_room);
        }
        before
    }
    /// Says that something the view reads has changed.
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }
    /// Builds the view once more in this frame: something changed that was already built.
    pub fn again(&mut self) {
        self.again = true;
    }
    /// Uploads every glyph and picture again, for a new GPU device.
    pub fn reset_gpu(&mut self) {
        self.res.masks.clear();
        self.res.colors.clear();
        self.dirty = true;
    }

    /// The window in logical pixels.
    pub fn window(&self) -> Vec2 {
        vec2(self.target[0] as f32, self.target[1] as f32) * (1.0 / self.scale)
    }
    pub fn scale(&self) -> f32 {
        self.scale
    }
    /// Whether a string goes into `width` on so many lines, with nothing cut off.
    pub fn text_fits(&mut self, s: &str, style: TextStyle, width: f32, lines: u16) -> bool {
        let id = self.res.text.shape(&[(s, style)]);
        let tall = style.size * style.line_height * (f32::from(lines) + 0.5);
        self.res.text.widths(id).0 <= width && self.res.text.measure(id, width, 0).y < tall
    }
    pub fn now(&self) -> f64 {
        self.now
    }
    /// The window in device pixels.
    pub fn window_px(&self) -> [u32; 2] {
        self.target
    }
    pub fn stats(&self) -> Stats {
        let t = &self.res.text;
        Stats {
            builds: self.builds,
            layouts: self.layouts,
            shaped: t.shaped,
            rasterised: t.glyphs.rasterised,
            quads: self.list.instances.len(),
        }
    }
    /// Goes up with every build of the view. What was not there in the last one was away in between.
    pub fn version(&self) -> u64 {
        self.version
    }
    pub(crate) fn frame_parts(&mut self) -> (&DrawList, &mut Resources) {
        (&self.list, &mut self.res)
    }

    // --- the frame

    /// Whether `frame` would do anything at this time.
    pub fn wants_frame(&self, now: f64) -> bool {
        self.dirty
            || self.animating
            || !self.queue.is_empty()
            || now >= self.wake
            || self.res.images.changed
    }
    /// When the UI next needs a frame if nothing else happens: now, later, or never.
    pub fn next_wake(&self) -> f64 {
        if self.wants_frame(self.now) {
            self.now
        } else {
            self.wake
        }
    }

    /// Builds and paints the UI if anything changed. `now` is in seconds and never goes back.
    /// Returns false when the last picture is still right.
    pub fn frame(&mut self, now: f64, mut view: impl FnMut(&mut Ui)) -> bool {
        self.output.cue = None;
        if !self.wants_frame(now) {
            return false;
        }
        self.now = now;
        self.theme.wear();
        self.res.images.changed = false;
        loop {
            self.dispatch();
            self.step(&mut view);
            if self.queue.is_empty() {
                break;
            }
        }
        self.sweep();
        true
    }

    fn step(&mut self, view: &mut impl FnMut(&mut Ui)) {
        let oldest_ghost = self
            .ghosts
            .iter()
            .map(|g| g.drawn_at)
            .fold(self.last_paint, f64::min);
        self.res.set_time(self.now, oldest_ghost);
        // A reaction can change what was already built above it, so build again. Twice more is
        // enough for a click that opens something that takes the focus.
        for _ in 0..3 {
            self.build(view);
            self.moment.clicked = None;
            self.return_focus();
            self.default_key();
            let fits = self.canvases_fit() & self.scrolls_fit();
            if !self.again && fits {
                break;
            }
            self.moment = Moment {
                clicked: self.press_next.take(),
                ..Moment::default()
            };
        }
        self.paint();
        self.focus_in_modal();
        self.last_paint = self.now;
        self.version += 1;
    }

    /// Whether every canvas was drawn for the size the layout gave it. Notes the new sizes.
    fn canvases_fit(&mut self) -> bool {
        let mut fit = true;
        for i in 0..self.nodes.len() {
            let Content::Canvas(c) = self.nodes[i].content else {
                continue;
            };
            let size = self.tree.placed[i].size();
            if (size - self.canvas_sizes[c as usize]).length() > 0.01 {
                let id = self.nodes[i].id;
                let rect = &mut self.state_mut(id).rect;
                (rect.w, rect.h) = (size.x, size.y);
                self.note_size(id, size);
                fit = false;
            }
        }
        fit
    }

    /// Whether every scroll box has the size it had when its rows were built. Notes the new
    /// sizes, so a long list builds as many rows as it now has room for.
    fn scrolls_fit(&mut self) -> bool {
        let mut fit = true;
        for i in 0..self.nodes.len() {
            let Node { id, fx, .. } = self.nodes[i];
            if fx.is_none_or(|f| self.fx[f as usize].scroll == [false; 2]) {
                continue;
            }
            let size = self.tree.placed[i].size();
            let s = self.scroll_mut(id);
            if (s.view - size).length() > 0.01 {
                s.view = size;
                self.note_size(id, size);
                fit = false;
            }
        }
        fit
    }

    fn note_size(&mut self, id: Id, size: Vec2) {
        if self.sizes.len() >= SIZES {
            self.sizes.clear();
        }
        self.sizes.insert(id, size);
    }

    /// Gives the focus back to what had it before a modal layer that is gone now.
    fn return_focus(&mut self) {
        while let Some((modal, focus)) = self.before_modal.last().copied() {
            if self
                .roots
                .iter()
                .any(|r| r.modal && self.nodes[r.node as usize].id == modal)
            {
                return;
            }
            self.before_modal.pop();
            self.set_focus_quietly(focus);
        }
    }

    /// With keys or a gamepad, a modal layer starts out with its first control focused.
    fn focus_in_modal(&mut self) {
        let inside = self
            .focused_hit()
            .is_some_and(|h| h.root >= self.modal_root);
        if self.modal.is_some() && !inside && (self.focus_ring || self.pad.is_some()) {
            self.focus_step(1);
            self.dirty = true;
        }
    }

    fn build(&mut self, view: &mut impl FnMut(&mut Ui)) {
        self.dirty = false;
        self.again = false;
        self.animating = false;
        self.wake = f64::INFINITY;
        self.output.ime = None;
        self.tree.clear();
        self.nodes.clear();
        self.decos.clear();
        // With some to spare: a box gets one when it starts to move or to fade, and in a run that is
        // no time to allocate.
        let last = self.fx.len();
        self.fx.clear();
        if self.fx.capacity() < last + 16 {
            self.fx.reserve(last + 128);
        }
        self.colors.clear();
        self.chars.clear();
        self.canvases_used = 0;
        self.canvas_sizes.clear();
        self.roots.clear();
        self.open.clear();
        self.calls.clear();
        self.version += 1;
        let space = self.window();
        let style = BoxStyle {
            size: [space.x.into(), space.y.into()],
            ..BoxStyle::default()
        };
        self.add_root(Id::ROOT, style, Level::Screen, Place::At(Vec2::ZERO), false);
        self.stand(true);
        view(self);
        // What is painted by hand is mostly on a panel.
        self.stand(false);
        debug_assert_eq!(self.open.len(), 1, "a node was left open");
        self.builds += 1;
        self.layouts += u64::from(self.tree.solve(space, &mut self.res.text));
    }

    fn sweep(&mut self) {
        self.res.text.sweep();
        if self.now - self.last_sweep < 5.0 {
            return;
        }
        self.last_sweep = self.now;
        let (now, version) = (self.now, self.version);
        // Two seconds of frames at any rate would do; the counter only tells old from current.
        self.anims.retain(|_, a| a.used + 8 > version);
        self.states.retain(|_, s| now - s.used < FORGET_SECONDS);
        self.memory.retain(|_, m| now - m.1 < FORGET_SECONDS);
    }

    // --- building nodes

    pub(crate) fn parent_id(&self) -> Id {
        let parent = self.open.last().copied().unwrap_or(0);
        self.nodes[parent as usize].id
    }
    /// The floating layer being built: its position among this frame's layers.
    fn current_root(&self) -> usize {
        let node = self.open.first().copied().unwrap_or(0);
        self.roots.iter().position(|r| r.node == node).unwrap_or(0)
    }
    fn root_id(&self, root: usize) -> Id {
        self.nodes[self.roots[root].node as usize].id
    }
    /// What has the focus on the page itself, also while a list or a dialog is open over it.
    pub fn focused_below(&self) -> Option<Id> {
        self.before_modal.first().map_or(self.focus, |m| m.1)
    }

    /// Whether a layer that takes every click is open: a dialog, a list, a plate at a button.
    pub fn has_modal(&self) -> bool {
        self.modal.is_some()
    }

    /// True when a dialog is open and the code running now does not belong to it.
    pub fn behind_modal(&self) -> bool {
        let Some(modal) = self.modal else {
            return false;
        };
        let at = (0..self.roots.len()).position(|r| self.root_id(r) == modal);
        at.is_none_or(|at| self.current_root() < at)
    }

    /// The id a child with this key gets inside the node being built.
    pub fn id(&self, key: impl Hash) -> Id {
        self.parent_id().child(Id(1).child(key).0)
    }

    pub(crate) fn auto_id(&mut self, place: &'static Location<'static>) -> Id {
        let id = self.parent_id().at(place);
        let n = self.calls.entry(id).or_insert(0);
        *n += 1;
        id.nth(*n - 1)
    }

    /// Runs `f` with children named under `key`, so a list can be reordered safely.
    pub fn scope(&mut self, key: impl Hash, f: impl FnOnce(&mut Ui)) {
        let index = *self.open.last().unwrap_or(&0) as usize;
        let id = self.nodes[index].id;
        self.nodes[index].id = id.child(key);
        f(self);
        self.nodes[index].id = id;
    }

    pub(crate) fn add_node(&mut self, id: Id, el: El) -> u32 {
        let deco = (!el.plain_deco()).then(|| {
            self.decos.push(el.deco);
            self.decos.len() as u32 - 1
        });
        let fx = (!el.plain_fx()).then(|| {
            self.fx.push(el.fx);
            self.fx.len() as u32 - 1
        });
        let parent = self.open.last().copied().unwrap_or(NONE);
        let index = self.tree.add(parent, el.style, el.measure);
        let named = el.is_named();
        self.nodes.push(Node {
            id,
            deco,
            fx,
            content: el.content,
            flags: el.flags,
            cursor: el.cursor,
            named,
        });
        index
    }

    pub(crate) fn enter(&mut self, node: u32) {
        self.open.push(node);
    }
    pub(crate) fn leave(&mut self) {
        self.open.pop();
    }

    fn add_root(
        &mut self,
        id: Id,
        style: BoxStyle,
        level: Level,
        place: Place,
        modal: bool,
    ) -> u32 {
        let node = self.tree.add(NONE, style, Measure::None);
        self.nodes.push(Node {
            id,
            deco: None,
            fx: None,
            content: Content::None,
            flags: Default::default(),
            cursor: Default::default(),
            named: false,
        });
        self.roots.push(Root {
            node,
            level,
            place,
            modal,
        });
        self.open.push(node);
        node
    }

    /// Builds something that floats above the screen, wherever in the view it is called.
    /// A modal layer keeps input away from everything below it.
    pub fn float(
        &mut self,
        key: impl Hash,
        level: Level,
        place: Place,
        modal: bool,
        f: impl FnOnce(&mut Ui),
    ) {
        let id = self.id(key);
        let space = self.window();
        let size = match place {
            Place::Window => [space.x.into(), space.y.into()],
            _ => Default::default(),
        };
        if modal && !self.before_modal.iter().any(|m| m.0 == id) {
            self.before_modal.push((id, self.focus));
        }
        let outer = std::mem::take(&mut self.open);
        // What floats above a settings row has the keyboard for itself.
        let row = self.keys_of.take();
        self.add_root(
            id,
            BoxStyle {
                size,
                ..BoxStyle::default()
            },
            level,
            place,
            modal,
        );
        f(self);
        (self.open, self.keys_of) = (outer, row);
    }

    /// Records a drawing the size of the node from its last layout. `size` is its natural size.
    #[track_caller]
    pub fn canvas(&mut self, el: El, draw: impl FnOnce(&mut Painter, Vec2)) -> respond::Response {
        let place = Location::caller();
        let id = el.resolve_id(self, place);
        let k = self.zoom;
        let size = self.last_size(id).or(fixed_size(&el).map(|s| s * k));
        let size = size.or(self.sizes.get(&id).copied()).unwrap_or(Vec2::ZERO);
        let index = self.canvases_used;
        self.canvases_used += 1;
        self.canvas_sizes.push(size);
        if self.canvases.len() < self.canvases_used {
            self.canvases.push(DrawList::default());
        }
        let mut list = std::mem::take(&mut self.canvases[index]);
        list.clear();
        let mut p = Painter {
            list: &mut list,
            res: &mut self.res,
            scale: self.scale * k,
            now: self.now,
        };
        // Nothing to draw on until the first layout; drawings may count on a real size.
        if size.x > 0.0 && size.y > 0.0 {
            draw(&mut p, size * (1.0 / k));
        }
        self.canvases[index] = list;
        let rect = &mut self.state_mut(id).rect;
        (rect.w, rect.h) = (size.x, size.y);
        let measure = el.measure;
        el.id(id)
            .content(Content::Canvas(index as u32), measure)
            .open(self, place)
            .1
    }

    /// How large a node is that others are laid out by, or was when it was last there.
    pub fn room_of(&mut self, id: Id) -> Option<Vec2> {
        if let Some(there) = self.rect_of(id) {
            self.note_size(id, there.size());
        }
        self.sizes.get(&id).copied()
    }

    /// Of a drawing that was there in the last picture, or earlier in this frame.
    fn last_size(&self, id: Id) -> Option<Vec2> {
        self.states
            .get(&id)
            .filter(|s| s.used >= self.last_paint)
            .map(|s| s.rect.size())
    }

    // --- state and motion

    pub(crate) fn state_mut(&mut self, id: Id) -> &mut NodeState {
        let now = self.now;
        let s = self.states.entry(id).or_default();
        s.used = now;
        s
    }

    /// A value of your own that lives as long as the node keeps being built.
    pub fn memory<T: Default + 'static>(&mut self, id: Id) -> &mut T {
        let now = self.now;
        let slot = self
            .memory
            .entry((id, std::any::TypeId::of::<T>()))
            .or_insert_with(|| (Box::new(T::default()), now));
        slot.1 = now;
        // The key holds the type, so the box can only hold a `T`.
        slot.0
            .downcast_mut::<T>()
            .expect("the type is part of the key")
    }

    /// Nothing is remembered of this node any more, what was typed into it included.
    pub fn forget(&mut self, id: Id) {
        self.memory.retain(|(of, _), _| *of != id);
    }

    pub(crate) fn animate_array(&mut self, id: Id, to: [f32; 4], motion: Motion) -> [f32; 4] {
        let (now, version) = (self.now, self.version);
        let slot = self.anims.entry(id).or_insert_with(|| AnimSlot {
            anim: Anim::at(to, now),
            used: version,
        });
        // A node that was away for a while appears at its target instead of replaying.
        if slot.used + 8 < version && slot.anim.done {
            slot.anim = Anim::at(to, now);
        }
        slot.used = version;
        slot.anim.set_target(to, motion, now);
        let v = slot.anim.step(now);
        self.animating |= !slot.anim.done;
        v
    }

    /// Follows `target` with a motion. The first call starts at the target.
    pub fn animate(&mut self, id: Id, target: f32, motion: Motion) -> f32 {
        self.animate_array(id, [target, 0.0, 0.0, 0.0], motion)[0]
    }
    pub fn animate_color(&mut self, id: Id, target: Color, motion: Motion) -> Color {
        Color::from_array(self.animate_array(id, target.to_array(), motion))
    }
    pub fn animate_vec(&mut self, id: Id, target: Vec2, motion: Motion) -> Vec2 {
        let v = self.animate_array(id, [target.x, target.y, 0.0, 0.0], motion);
        vec2(v[0], v[1])
    }
    /// For positions and sizes: jumps under reduced motion.
    pub fn animate_move(&mut self, id: Id, target: f32, motion: Motion) -> f32 {
        let motion = if self.reduced_motion {
            Motion::Snap
        } else {
            motion
        };
        self.animate(id, target, motion)
    }
    /// Starts an animation again from `from`.
    pub fn restart(&mut self, id: Id, from: f32) {
        let (now, version) = (self.now, self.version);
        self.anims.insert(
            id,
            AnimSlot {
                anim: Anim::at([from, 0.0, 0.0, 0.0], now),
                used: version,
            },
        );
        self.animating = true;
    }
    pub(crate) fn has_animation(&self, id: Id) -> bool {
        self.anims.contains_key(&id)
    }
    /// Asks for another frame right after this one.
    pub fn keep_animating(&mut self) {
        self.animating = true;
    }
    /// Closes the dialog or popover whose content is being built.
    pub fn close(&mut self) {
        self.closing = true;
    }
    /// For what opened it: whether its content asked to close.
    pub(crate) fn take_close(&mut self, open: &mut bool) {
        if std::mem::take(&mut self.closing) {
            *open = false;
            self.again = true;
        }
    }
    /// A control says that its choice `i`, drawn as `id`, may be rested on.
    pub(crate) fn rest_on(&mut self, id: Id, i: usize) {
        let r = self.peek(id);
        // The pointer is where the eyes are, whatever has the keyboard.
        if r.hovered || r.focused && self.rest.is_none() {
            self.rest = Some(i);
        }
    }
    /// The choice of the last control that is under the pointer or has the keyboard, but was not
    /// pressed: to show what it would be. Asked once.
    pub fn resting(&mut self) -> Option<usize> {
        self.rest.take()
    }
    /// Asks for a frame at a later time, such as the next blink of a caret.
    pub fn wake_at(&mut self, time: f64) {
        self.wake = self.wake.min(time);
    }
    pub fn cue(&mut self, c: Cue) {
        self.output.cue = Some(c);
    }

    // --- helpers for widgets

    pub(crate) fn shape_one(&mut self, s: &str, style: TextStyle) -> TextId {
        self.res.text.shape(&[(s, style)])
    }
    pub(crate) fn add_colors(&mut self, colors: impl IntoIterator<Item = Color>) -> (u32, u32) {
        let start = self.colors.len() as u32;
        self.colors.extend(colors);
        (start, self.colors.len() as u32)
    }
    pub(crate) fn add_chars(&mut self, write: impl FnOnce(&mut String)) -> (u32, u32) {
        let start = self.chars.len() as u32;
        write(&mut self.chars);
        (start, self.chars.len() as u32)
    }
    /// Width of a number in logical pixels.
    /// The width of figures in the condensed face, before they are drawn.
    pub fn number_width(&mut self, s: &str, style: TextStyle) -> f32 {
        let face = self.res.text.number_face(style, self.scale);
        self.res.text.number_width(face, s) / self.scale
    }
    pub(crate) fn chars_width(&mut self, range: (u32, u32), style: TextStyle) -> f32 {
        let face = self.res.text.number_face(style, self.scale);
        self.res
            .text
            .number_width(face, &self.chars[range.0 as usize..range.1 as usize])
            / self.scale
    }
    /// True when the button went down somewhere outside the floating layer being built.
    pub fn pressed_outside(&self) -> bool {
        let Some(pressed) = self.moment.pressed_root else {
            return false;
        };
        let me = self.root_id(self.current_root());
        // A layer that was not on screen yet cannot have been missed.
        let Some(mine) = self.hit_roots.iter().position(|r| *r == me) else {
            return false;
        };
        // Layers opened from this one sit above it and still count as inside.
        pressed.is_none_or(|p| (p as usize) < mine)
    }
}

fn fixed_size(el: &El) -> Option<Vec2> {
    match el.style.size {
        [layout::Len::Px(w), layout::Len::Px(h)] => Some(vec2(w, h)),
        _ => None,
    }
}
