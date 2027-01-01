//! Where one is on a page with a controller in the hands, and what the page has for its buttons: the frame
//! that travels from control to control, the signs on Back, on the yellow slab and at both ends of the tabs,
//! and the quiet row at the bottom right. `src/pad/ring.ts` and the second half of `src/pad/layer.ts`.
//!
//! A page says what it has while it is drawn, and [`Move::tell`](crate::Move::tell) finds it there.

use std::cell::{Cell, RefCell};

use aim_ui::input::{Event, Pad};
use aim_ui::prelude::*;

use crate::glyphs::{self, INK, Sign, Way};
use crate::setup::Button;
use crate::signs::{self, now};

const PAPER: Color = Color::hex(0xFBF0DC);
const LIP: Color = Color::hex(0xC3A184);
/// Seconds from one control to the next.
const TRAVEL: f64 = 0.13;
/// Between what it is around and the frame.
const GAP: f32 = 3.0;

/// What a press does where the frame is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Press {
    #[default]
    Select,
    Switch,
    /// Left and right do it.
    Change,
    /// In an open list. The other button closes it.
    Choose,
    Is(&'static str),
    /// Both sticks are tried out here, and only the cross leads on. It shows by itself that one is there.
    Down(&'static str),
    /// The page says it itself.
    Untold,
}

/// What the control with the focus says of itself, in every frame. One that says nothing has a frame around
/// its box and is selected.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Here {
    pub press: Press,
    /// How far a slab's lip goes down under its box: nothing while it is pressed.
    pub lip: f32,
    /// All of a slider, with its name and its number, where that is in the window. Such rows lie close, and
    /// the frame does, too.
    pub row: Option<Rect>,
    /// One of many that have the focus together: which, and where in the window.
    pub one: Option<(usize, Rect)>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Main {
    id: Option<Id>,
    large: bool,
    /// Several of the same size: then it is none of them.
    several: bool,
}

/// What was said in this frame.
#[derive(Clone, Copy, Debug, Default)]
struct Page {
    here: Here,
    scrolls: bool,
    /// The slab that leads out.
    back: Option<Id>,
    leaves: bool,
    main: Main,
    aside: Option<Id>,
    lists: usize,
    /// The first tab and the last one, and whether they lie below each other.
    ends: Option<(Id, Id, bool)>,
    /// What the page is about begins, and the first control in it.
    begun: bool,
    first: Option<Id>,
    /// The chosen tab, and the first two controls of all.
    tab: Option<Id>,
    any: [Option<Id>; 2],
    /// It was drawn to its end.
    shown: bool,
}

#[derive(Clone, Copy, Debug)]
struct Frame {
    around: (Id, usize),
    from: Rect,
    now: Rect,
    since: f64,
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::new(Page::default());
    /// The frame before.
    static HAD: RefCell<Page> = RefCell::new(Page::default());
    /// Where the tabs are to go, and those inside of them.
    static TURN: Cell<[i32; 2]> = const { Cell::new([0; 2]) };
    /// Frames until the first control of a new tab is there, and since when nothing has the focus.
    static SOON: Cell<u8> = const { Cell::new(0) };
    static LOST: Cell<u8> = const { Cell::new(0) };
    /// What was pressed last, the newest first: one of them led here, or away from here.
    static DOORS: Cell<[Option<Id>; 4]> = const { Cell::new([None; 4]) };
    /// The last direction came from the stick.
    static STICK: Cell<bool> = const { Cell::new(false) };
    static FRAME: Cell<Option<Frame>> = const { Cell::new(None) };
}

/// The toolkit may build the pages more than once for a picture: the last time counts.
fn said<R>(f: impl FnOnce(&mut Page) -> R) -> R {
    PAGE.with_borrow_mut(|p| {
        if p.shown {
            *p = Page::default();
        }
        f(p)
    })
}

fn had() -> Page {
    HAD.with_borrow(|p| *p)
}

impl Page {
    fn main(&self) -> Option<Id> {
        self.main.id.filter(|_| !self.main.several)
    }
}

/// Before the pages are built. False: nothing was drawn since the last time, and all of it stands.
pub(crate) fn begin() -> bool {
    if !PAGE.with_borrow(|p| p.shown) {
        return false;
    }
    HAD.set(PAGE.take());
    TURN.set([0; 2]);
    true
}

/// The pages are there, all of them.
pub(crate) fn drawn() {
    PAGE.with_borrow_mut(|p| p.shown = true);
}

pub(crate) fn turn(inner: bool, by: i32) {
    let mut all = TURN.get();
    all[usize::from(inner)] = by;
    TURN.set(all);
}

/// What has the focus and is there. The page may have gone on.
fn focused(ui: &Ui) -> Option<Id> {
    ui.focused().filter(|id| ui.rect_of(*id).is_some())
}

/// On in a direction. False: nothing has the focus, and it begins where a page begins.
pub(crate) fn went(ui: &mut Ui, cross: bool) -> bool {
    STICK.set(!cross);
    let there = focused(ui).is_some();
    if !there {
        wake(ui);
    }
    there
}

/// The stick goes on to what lies beside a slider; the cross changes it, as its sign says.
pub fn by_stick() -> bool {
    now().on && STICK.get()
}

/// Where one is, as the controller is taken into the hands: what has the focus, the large yellow slab, or what
/// the page begins with.
pub(crate) fn wake(ui: &mut Ui) {
    stand(ui, None, &had());
}

/// A page has opened, and as one comes back, what led away from it has the focus.
fn open(ui: &mut Ui, page: &Page) {
    let door = DOORS.get().into_iter().flatten().find(|id| ui.rect_of(*id).is_some());
    stand(ui, door, page);
}

fn stand(ui: &mut Ui, door: Option<Id>, page: &Page) {
    let begins = page.main().filter(|_| page.main.large).or(page.first).or(page.tab);
    let any = || page.any.into_iter().flatten().find(|id| Some(*id) != page.back);
    match focused(ui).or(door).or(begins).or_else(any) {
        Some(id) => ui.focus(id),
        None => ui.event(Event::Pad(Pad::Next)),
    }
}

/// What has the focus is pressed.
pub(crate) fn press(ui: &mut Ui) {
    if let Some(id) = focused(ui).filter(|id| Some(*id) != had().back) {
        let [a, b, c, _] = DOORS.get();
        DOORS.set([Some(id), a, b, c]);
    }
    ui.event(Event::Pad(Pad::Accept));
}

/// Presses the yellow slab, wherever the frame is.
pub(crate) fn go(ui: &mut Ui) {
    if let Some(id) = had().main() {
        ui.focus(id);
        press(ui);
    }
}

/// Menu: back where there is a way, else on.
pub(crate) fn menu(ui: &mut Ui) {
    if had().leaves { ui.event(Event::Pad(Pad::Back)) } else { go(ui) }
}

/// Said by the control that has the focus.
pub fn here(what: Here) {
    said(|p| p.here = what);
}

/// What a field takes, as far as a keyboard on the screen has to know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Takes {
    #[default]
    Words,
    Numbers,
    /// Nobody in the room reads along.
    Secrets,
}

thread_local! {
    /// The field with the focus, and what stands in it while it is empty.
    static FIELD: RefCell<(Option<Id>, Takes, String)> = const { RefCell::new((None, Takes::Words, String::new())) };
}

/// Said by a field. `empty`: what stands in it while nothing does.
pub fn field(ui: &Ui, id: Id, empty: &str, takes: Takes) {
    if ui.focused() != Some(id) {
        return;
    }
    FIELD.with_borrow_mut(|f| {
        if f.0 != Some(id) || f.1 != takes || f.2 != empty {
            *f = (Some(id), takes, empty.to_owned());
        }
    });
}

/// What that field said of itself.
pub fn field_of(id: Id) -> (Takes, String) {
    FIELD.with_borrow(|f| if f.0 == Some(id) { (f.1, f.2.clone()) } else { Default::default() })
}

/// What the frame is in goes on further down or up.
pub fn scrolls() {
    said(|p| p.scrolls = true);
}

/// From here on it is what the page is about: after its title and its tabs.
pub fn content() {
    said(|p| p.begun = true);
}

/// Said by every control that can be used.
pub fn control(id: Id) {
    said(|p| {
        if p.begun && p.first.is_none() {
            p.first = Some(id);
        }
        if let Some(free) = p.any.iter_mut().find(|a| a.is_none()) {
            *free = Some(id);
        }
    });
}

/// The slab that leads out of the page.
pub fn back(id: Id) {
    said(|p| p.back = Some(id));
}

/// Said by every yellow slab that can be pressed. The large one, or the only one, is X.
pub fn main(id: Id, large: bool) {
    said(|p| {
        if p.aside == Some(id) {
        } else if p.main.id.is_none() || (large && !p.main.large) {
            p.main = Main { id: Some(id), large, several: false };
        } else if large == p.main.large {
            p.main.several = true;
        }
    });
}

/// Before a yellow slab that is not what the page leads to: a key that waits to be pressed.
pub fn aside(id: Id) {
    said(|p| p.aside = Some(id));
}

/// Said by a list of tabs after them: which one is chosen, and all of them. Gives the one to go to. The first
/// list of a page belongs to the shoulders and has their signs, the next to the triggers.
pub fn tabs(ui: &mut Ui, chosen: Option<usize>, all: &[Id], down_the_side: bool) -> Option<usize> {
    let nth = said(|p| {
        if let (0, [first, .., last]) = (p.lists, all) {
            p.ends = Some((*first, *last, down_the_side));
        }
        if p.lists == 0 {
            p.tab = chosen.and_then(|c| all.get(c)).copied();
        }
        p.lists += 1;
        p.lists - 1
    });
    let mut turns = TURN.get();
    let by = std::mem::take(turns.get_mut(nth)?);
    TURN.set(turns);
    let to = usize::try_from(chosen.map_or(-1, |c| c as i32) + by).ok().filter(|to| by != 0 && *to < all.len())?;
    if ui.focused().is_some_and(|id| all.contains(&id)) {
        ui.focus(all[to]);
    } else {
        SOON.set(2);
    }
    Some(to)
}

/// The frame around where one is, the signs on what the page has, and what the buttons do here as far as no
/// sign says so. After everything else, once a frame. `leaves`: Escape leads somewhere.
pub fn show(ui: &mut Ui, leaves: bool) {
    let now = now();
    let page = said(|p| {
        p.leaves = leaves;
        *p
    });
    drawn();
    if !now.on || now.plays {
        return FRAME.set(None);
    }
    let soon = SOON.replace(SOON.get().saturating_sub(1));
    if let (1, Some(first)) = (soon, page.first) {
        ui.focus(first);
    }
    let focus = focused(ui);
    LOST.set(if focus.is_some() || now.typing { 0 } else { (LOST.get() + 1).min(3) });
    if LOST.get() == 2 {
        open(ui, &page);
    }
    let place = focus.and_then(|id| match page.here {
        Here { one: Some((nth, r)), .. } => Some(((id, nth), r.inset(-GAP), 8.0)),
        // Around all of a slider the frame would lie on the name of the next one.
        Here { row: Some(r), .. } => Some(((id, 0), rect(r.x - GAP, r.y, r.w + 2.0 * GAP, r.h - 5.0), 3.0)),
        _ if now.typing => None,
        Here { press: Press::Down(_), .. } => None,
        Here { lip, .. } => {
            let r = ui.rect_of(id)?.inset(-GAP);
            Some(((id, 0), rect(r.x, r.y, r.w, r.h + lip), 8.0))
        }
    });
    let frame = place.map(|(around, to, round)| (travel(ui, around, to), round));
    FRAME.set(frame.map(|f| f.0));
    // Nothing in here is `inert`: at the root of a layer that would keep the mouse from what lies under it.
    ui.float("controller", Level::Toast, Place::Window, false, |ui| {
        ui.canvas(block().cover(), |p, _| {
            if let Some((Frame { now, .. }, round)) = frame {
                paint(p, now, round);
            }
        });
        if !now.typing {
            badges(ui, &page, focus);
            hints(ui, &page, focus, leaves);
        }
    });
}

/// Large enough to be read from a couch, and larger on something large; their middle on a corner, but all of
/// them in the window.
fn badges(ui: &mut Ui, page: &Page, focus: Option<Id>) {
    let now = now();
    let whose = (now.family, now.model);
    let window = ui.window();
    let mut put = |button: Button, on: Option<Id>, right: bool, below: bool, out: f32| {
        let Some(r) = on.and_then(|id| ui.rect_of(id)) else { return };
        let size = (r.h * 0.3).clamp(38.0, 57.0);
        let corner = vec2(if right { r.right() } else { r.x }, if below { r.bottom() } else { r.y });
        let x = (corner.x - size * (0.5 + out)).min(window.x - size - 2.0).max(2.0);
        let y = (corner.y - size / 2.0).min(window.y - size - 2.0).max(2.0);
        let el = block().key(("badge", button)).at(x, y).size(size, size);
        ui.canvas(el, |p, size| {
            glyphs::paint(p, Sign::Button(button), whose, size.to_rect(), Way { edge: true, lit: false });
        });
    };
    put(glyphs::no(now.family), page.back, false, false, 0.0);
    // Of tabs below each other, a little further out.
    let (first, last, down) = page.ends.map_or((None, None, false), |(a, b, down)| (Some(a), Some(b), down));
    let out = if down { 0.2 } else { 0.0 };
    put(Button::Lb, first, false, false, out);
    put(Button::Rb, last, !down, down, out);
    let main = page.main();
    put(if main == focus { glyphs::yes(now.family) } else { Button::X }, main, true, false, 0.0);
}

/// A little too far, and back.
fn travel(ui: &mut Ui, around: (Id, usize), to: Rect) -> Frame {
    let time = ui.now();
    let Some(mut f) = FRAME.get() else { return Frame { around, from: to, now: to, since: f64::NEG_INFINITY } };
    if f.around != around {
        f = Frame { around, from: f.now, since: if ui.reduced_motion() { f64::NEG_INFINITY } else { time }, ..f };
    }
    let t = ((time - f.since) / TRAVEL).min(1.0) as f32 - 1.0;
    if t < 0.0 {
        ui.keep_animating();
    }
    let k = 1.0 + 2.2 * t.powi(3) + 1.2 * t.powi(2);
    let mix = |a: f32, b: f32| a + (b - a) * k;
    f.now = rect(mix(f.from.x, to.x), mix(f.from.y, to.y), mix(f.from.w, to.w), mix(f.from.h, to.h));
    f
}

/// Paper with a lip, in ink, like everything one can press. Nothing of it is inside.
fn paint(p: &mut Painter, r: Rect, round: f32) {
    const SOFT: f32 = 60.0;
    let shade = Shadow { offset: vec2(0.0, 16.0), blur: 26.0, spread: 4.0, color: Color::hex(0x1E0E2A).alpha(0.42) };
    let wide = r.w + 2.0 * SOFT;
    let sides = [
        rect(r.x - SOFT, r.y - SOFT, wide, SOFT),
        rect(r.x - SOFT, r.bottom(), wide, SOFT),
        rect(r.x - SOFT, r.y, SOFT, r.h),
        rect(r.right(), r.y, SOFT, r.h),
    ];
    for side in sides {
        p.clipped(side, Corners::SQUARE, |p| p.shadow(r, Corners::round(round), shade));
    }
    let mut ring = |out: f32, down: f32, width: f32, color: Color| {
        let r = r.inset(-out);
        let r = rect(r.x, r.y, r.w, r.h + down);
        p.shape(r, Corners::round(round + out), Fill::None, Some(Border { width, color }));
    };
    ring(8.0, 4.5, 8.0, INK);
    ring(6.0, 4.5, 6.0, LIP);
    ring(6.0, 0.0, 4.5, PAPER);
    ring(1.5, 0.0, 1.5, INK);
}

/// Quietly at the bottom right.
fn hints(ui: &mut Ui, page: &Page, focus: Option<Id>, leaves: bool) {
    let now = now();
    let (yes, no) = (Sign::Button(glyphs::yes(now.family)), Sign::Button(glyphs::no(now.family)));
    let press = match page.here.press {
        Press::Untold => return,
        _ if focus.is_none() => return,
        // Its slab has the sign.
        _ if focus == page.main() => None,
        Press::Select if ui.typing() => Some((yes, "Type")),
        Press::Select => Some((yes, "Select")),
        Press::Switch => Some((yes, "Switch")),
        Press::Change => Some((Sign::Sides, "Change")),
        Press::Choose => Some((yes, "Choose")),
        Press::Is(words) => Some((yes, words)),
        Press::Down(words) => Some((Sign::Button(Button::Down), words)),
    };
    let out = match page.here.press {
        Press::Choose => Some((no, "Close")),
        _ => (leaves && page.back.is_none()).then_some((no, "Back")),
    };
    let all = [press, out, page.scrolls.then_some((Sign::RightStick, "Scroll"))];
    if all.iter().all(Option::is_none) {
        return;
    }
    let el = row().inset(Len::Auto, Len::Auto, 44.0, 2.0).gap(20.0).pads(12.0, 1.0, 12.0, 1.0).round(5.0);
    el.fill(INK.alpha(0.72)).show(ui, |ui| {
        for (sign, words) in all.into_iter().flatten() {
            row().key(words).gap(5.0).align(Align::Center).show(ui, |ui| {
                signs::button(ui, sign, (now.family, now.model), 31.0, Way::default());
                line(words, TextStyle::new(Face::Body, 20.0, 800.0).line_height(1.1)).color(PAPER).show(ui);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Move;

    /// A page with two tabs, a control on each, and a yellow slab; `open`: it is there.
    fn frame(ui: &mut Ui, n: &mut u32, tab: &mut usize, open: bool, pressed: &mut u32) {
        signs::begin();
        *n += 1;
        ui.invalidate();
        ui.frame(f64::from(*n) / 60.0, |ui| {
            col().cover().gap(20.0).show(ui, |ui| {
                let slab = |ui: &mut Ui, name| {
                    let id = Id::global(name);
                    control(id);
                    (id, block().id(id).size(100.0, 40.0).clickable().show(ui, |_| {}).clicked)
                };
                if !open {
                    slab(ui, "elsewhere");
                    return show(ui, false);
                }
                let all = ["one", "two"].map(|name| slab(ui, name).0);
                *tab = tabs(ui, Some(*tab), &all, true).unwrap_or(*tab);
                content();
                slab(ui, ["first", "second"][*tab]);
                let (id, clicked) = slab(ui, "go");
                main(id, false);
                *pressed += u32::from(clicked);
                show(ui, true);
            });
        });
    }

    #[test]
    fn a_page_opens_on_its_first_control_turns_its_tabs_and_remembers_the_door() {
        let mut ui = Ui::new(aim_ui::Options { system_fonts: false });
        ui.set_window(800, 600, 1.0);
        let (mut n, mut tab, mut pressed) = (0, 0, 0);
        signs::set(signs::Now { on: true, ..now() });
        let mut go_on = |ui: &mut Ui, open, said: Option<Move>| {
            frame(ui, &mut n, &mut tab, open, &mut pressed);
            signs::begin();
            if let Some(said) = said {
                said.tell(ui);
            }
            for _ in 0..4 {
                frame(ui, &mut n, &mut tab, open, &mut pressed);
            }
            (ui.focused(), tab, pressed)
        };
        let at = |name| Some(Id::global(name));
        assert_eq!(go_on(&mut ui, true, None), (at("first"), 0, 0));
        assert_eq!(go_on(&mut ui, true, Some(Move::Yes)).0, at("first"), "the door");
        assert_eq!(go_on(&mut ui, false, None).0, at("elsewhere"));
        assert_eq!(go_on(&mut ui, true, None).0, at("first"), "back again");
        assert_eq!(go_on(&mut ui, true, Some(Move::Tab(1))), (at("second"), 1, 0));
        assert_eq!(go_on(&mut ui, true, Some(Move::Tab(1))).1, 1, "there is no third");
        assert_eq!(go_on(&mut ui, true, Some(Move::Main)), (at("go"), 1, 1));
    }
}
