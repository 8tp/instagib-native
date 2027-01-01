//! The settings: tabs down the side, two columns beside them, a search over all of it, and everything takes
//! effect at once. `src/screens/Settings.tsx` and `settings-rows.tsx` of the web game, whose words, order and
//! limits these are; Discord is ours.

mod about;
mod account;
mod codes;
mod color;
mod comfort;
mod controls;
mod cross;
mod find;
mod gun;
mod hud;
mod live;
mod own;
mod pad;
mod picks;
mod reset;
mod rows;
mod sound;
pub mod typing;
mod video;

use aim_ui::prelude::*;
use ig_pads::Controllers;

use crate::ears::HitSound;
use crate::kit::{self, Symbol, Tone, slab, symbols};
use crate::menu::{Ask, Page};
use crate::settings::Settings;
use crate::ship::{Press, State as Ship};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Controls,
    Pad,
    Crosshair,
    Video,
    Gun,
    Hud,
    Sound,
    Comfort,
    Discord,
    Account,
    About,
}

impl Tab {
    pub const ALL: [(Tab, Symbol, &str); 11] = [
        (Tab::Controls, symbols::MOUSE, "Controls"),
        (Tab::Pad, symbols::PAD, "Controller"),
        (Tab::Crosshair, symbols::CROSS, "Crosshair"),
        (Tab::Video, symbols::SCREEN, "Video"),
        (Tab::Gun, symbols::GUN, "Gun"),
        (Tab::Hud, symbols::BRUSH, "HUD"),
        (Tab::Sound, symbols::SOUND, "Sound"),
        (Tab::Comfort, symbols::EYE, "Comfort"),
        (Tab::Discord, symbols::PEOPLE, "Discord"),
        (Tab::Account, symbols::ROBOT, "Account"),
        (Tab::About, symbols::TAG, "About"),
    ];

    fn words(self) -> &'static str {
        Tab::ALL.iter().find(|t| t.0 == self).map_or("", |t| t.2)
    }
}

/// What happens in the live street, so that a change is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Zoom,
    Walk,
    Shot,
    /// Somebody else shoots.
    Other,
    Kill,
}

/// What the page cannot do itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Copy(String),
    Browse(String),
    Open(Page),
    /// The next line of this voice: `Ears::taste`.
    Taste(String),
    /// A hit as it rings then, and a robot that bursts. So loud, 0 to 1.
    Ring(HitSound, f64),
    Burst(f64),
    /// A shot on the drawn controller: the click of a slab, and a hit with the kill behind it.
    Tried(bool),
    /// The live street is drawn here, in logical pixels of the window, and into [`Around::street`].
    Street(Rect),
    Play(Act),
    /// Under "About": a new version, whose work is in the game, the notes of crashes.
    Ship(Press),
}

/// What the page has to know about everything else. All of it may be missing.
#[derive(Default)]
pub struct Around<'a> {
    /// How often the mouse reports.
    pub mouse_hz: Option<f64>,
    /// Ours, as others know it. None: a guest.
    pub name: Option<&'a str>,
    /// Somebody is signed in.
    pub account: bool,
    /// Our robot's colour, `#rrggbb`.
    pub robot: Option<&'a str>,
    /// The announcer's voices: `Ears::voices`.
    pub voices: &'a [(String, String)],
    /// The street as it is drawn with these settings.
    pub street: Option<TextureId>,
    pub pads: Option<&'a mut Controllers>,
    /// Which version this is, and whether there is a new one.
    pub ship: Option<&'a Ship>,
}

// --- a page out of rows

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Col {
    Both,
    Left,
    Right,
}

enum Pass {
    /// One column of a tab.
    Draw(Col),
    /// Only what the rows are called, for the search.
    Gather(Vec<(&'static str, String)>),
    /// These rows, of whatever column.
    Found(Vec<&'static str>),
}

/// Goes through the rows of a tab: to draw a column of it, to hear what there is, or to draw what was found.
pub struct Book<'a> {
    around: Around<'a>,
    wants: Vec<Want>,
    pass: Pass,
    /// What the group is called that is read now, for the search.
    title: &'static str,
    /// Everything as it was at the beginning of the frame, for those who only look.
    look: std::rc::Rc<Settings>,
}

impl Book<'_> {
    /// Rows under a name. Without one they stand alone.
    fn group(&mut self, ui: &mut Ui, at: Col, title: &'static str, rows: impl FnOnce(&mut Ui, &mut Self)) {
        match self.pass {
            Pass::Draw(now) if now != at => {}
            Pass::Draw(_) => {
                _ = col().key(("group", title)).show(ui, |ui| {
                    if !title.is_empty() {
                        heading(ui, title);
                    }
                    rows(ui, self);
                })
            }
            _ => {
                self.title = title;
                rows(ui, self);
            }
        }
    }

    /// `words`: what people call it, for the search.
    fn row(&mut self, ui: &mut Ui, id: &'static str, words: &str, draw: impl FnOnce(&mut Ui, &mut Self)) {
        match &mut self.pass {
            Pass::Gather(all) => all.push((id, format!("{} {words}", self.title).to_lowercase())),
            Pass::Found(ids) if !ids.contains(&id) => {}
            _ => _ = col().key(id).show(ui, |ui| draw(ui, self)),
        }
    }

    /// Something that only belongs on its own page: a live picture.
    fn here(&self) -> bool {
        matches!(self.pass, Pass::Draw(_))
    }
}

fn tab(ui: &mut Ui, tab: Tab, b: &mut Book, s: &mut Settings) {
    match tab {
        Tab::Controls => controls::view(ui, b, s),
        Tab::Pad => pad::view(ui, b, s),
        Tab::Crosshair => cross::view(ui, b, s),
        Tab::Video => video::view(ui, b, s),
        Tab::Gun => gun::view(ui, b, s),
        Tab::Hud => hud::view(ui, b, s),
        Tab::Sound => sound::view(ui, b, s),
        Tab::Comfort => comfort::view(ui, b, s),
        Tab::Discord => account::discord(ui, b, s),
        Tab::Account => account::view(ui, b, s),
        Tab::About => about::view(ui, b, s),
    }
}

// --- the page itself

/// Seconds in which a page that was put back can be had again.
const UNDO: f64 = 7.0;

#[derive(Default)]
struct State {
    text: String,
    /// What was searched for when `found` was made.
    sought: String,
    /// What was found, tab by tab, and in which column it stands.
    found: Vec<(Tab, Col, Vec<&'static str>)>,
    /// How everything was before "Reset page", and until when.
    before: Option<(Box<Settings>, f64)>,
    /// Whether the page is not as it comes, as of these settings.
    changed: Option<(Tab, Box<Settings>, bool)>,
    look: Option<std::rc::Rc<Settings>>,
}

impl State {
    /// Copied only when something has changed.
    fn look(&mut self, s: &Settings) -> std::rc::Rc<Settings> {
        if self.look.as_deref() != Some(s) {
            self.look = Some(std::rc::Rc::new(s.clone()));
        }
        self.look.clone().unwrap_or_default()
    }
}

/// As it is called today: without a controller, sound and the live street.
pub fn view(
    ui: &mut Ui,
    tab: &mut Tab,
    s: &mut Settings,
    mouse_hz: Option<f64>,
    name: Option<&str>,
    ship: &Ship,
) -> Option<Press> {
    let around = Around { mouse_hz, name, account: name.is_some(), ship: Some(ship), ..Around::default() };
    let wants = page(ui, tab, s, around);
    wants.into_iter().find_map(|w| if let Want::Ship(press) = w { Some(press) } else { None })
}

/// Between a match and this page, before it: all dark, but for the window in which the HUD's colours are tried,
/// where the match itself is seen.
pub fn shade(ui: &mut Ui) {
    let hole = ui.rect_of(hud::window_id()).zip(ui.rect_of(list_id()));
    ui.canvas(block().cover().inert(), |p, size| {
        let (all, dark) = (size.to_rect(), kit::NIGHT.alpha(0.8));
        // What has gone up under the title has no hole any more.
        let hole = hole.map(|(r, list)| (r, r.y.max(list.y))).filter(|(r, top)| r.bottom() > *top);
        let Some((r, top)) = hole else { return p.fill(all, dark) };
        p.fill(rect(0.0, 0.0, all.w, top), dark);
        p.fill(rect(0.0, r.bottom(), all.w, all.h - r.bottom()), dark);
        p.fill(rect(0.0, top, r.x, r.bottom() - top), dark);
        p.fill(rect(r.right(), top, all.w - r.right(), r.bottom() - top), dark);
    });
}

/// The whole page under its title. Gives what it wants done.
pub fn page(ui: &mut Ui, now: &mut Tab, s: &mut Settings, around: Around) -> Vec<Want> {
    let id = Id::global("settings");
    let mut state = std::mem::take(ui.memory::<State>(id));
    let mut b = Book { around, wants: Vec::new(), pass: Pass::Draw(Col::Both), title: "", look: state.look(s) };
    let at = kit::room(ui);
    search(ui, &mut state, &at);
    let sought = state.text.trim().to_lowercase();
    if sought != state.sought {
        state.found = if sought.is_empty() { Vec::new() } else { find(ui, &mut b, s, &sought) };
        state.sought = sought;
    }
    let seeks = !state.sought.is_empty();
    block().at(at.edge, 112.0).show(ui, |ui| {
        let mut chosen = (!seeks).then_some(*now);
        let tabs = Tab::ALL.map(|(t, sym, words)| (Some(t), sym, words));
        if kit::side_tabs(ui, &mut chosen, &tabs)
            && let Some(new) = chosen
        {
            (*now, state.before) = (new, None);
            state.text.clear();
        }
    });
    if !seeks {
        put_back(ui, *now, &mut state, s, &b, &at);
    }
    ig_pads::place::content();
    let body = block().key((*now, seeks)).inset(at.edge + 236.0, 92.0, at.edge - 16.0, 0.0);
    body.show(ui, |ui| match (seeks, *now) {
        (true, _) => found(ui, &state.found, &mut b, s),
        (false, Tab::Pad) => pad::page(ui, &mut b, s),
        (false, Tab::Video) => video::page(ui, &mut b, s),
        (false, one) => scroll(ui, |ui| {
            columns(ui, [500.0, 516.0], 84.0, |ui, at| {
                b.pass = Pass::Draw(at);
                tab(ui, one, &mut b, s);
            });
        }),
    });
    *ui.memory::<State>(id) = state;
    b.wants
}

/// Over a group of rows: 47.6 high with its line of 1.2 and what is above and under it.
fn heading(ui: &mut Ui, words: &str) {
    kit::on_picture(words, kit::GROUP).margin_top(6.4).margin_bottom(10.4).show(ui);
}

/// What goes up and down under the title, with soft ends.
fn scroll(ui: &mut Ui, rows: impl FnOnce(&mut Ui)) {
    let el = col().id(list_id()).cover().scroll_y().fade_edges(0.0, 12.0, 0.0, 96.0);
    el.pads(16.0, 12.0, 16.0, 100.0).show(ui, rows);
    goes_on(ui, list_id());
}

/// Where the frame of a controller is in this list, and there is more of it than one sees, a sign says so.
fn goes_on(ui: &Ui, list: Id) {
    let place = ui.focused().and_then(|id| ui.rect_of(id)).zip(ui.rect_of(list));
    if place.is_some_and(|(one, list)| one.x >= list.x) && ui.scroll_state(list).max.y > 40.0 {
        ig_pads::place::scrolls();
    }
}

/// The list one is in.
fn list_id() -> Id {
    Id::global("settings list")
}

/// Two columns of these shares beside each other.
fn columns(ui: &mut Ui, shares: [f32; 2], gap: f32, mut rows: impl FnMut(&mut Ui, Col)) {
    grid(&shares.map(Track::Fr)).gaps(gap, 0.0).show(ui, |ui| {
        for at in [Col::Left, Col::Right] {
            col().key(at as u8).min_width(0.0).gap(26.0).show(ui, |ui| rows(ui, at));
        }
    });
}

fn search(ui: &mut Ui, state: &mut State, at: &kit::Room) {
    let id = Id::global("settings search");
    if ui.take_key(|k| k.command() && k.letter("f")) {
        ui.focus(id);
    }
    // The first Escape empties it, the next one is the page's.
    if !state.text.is_empty() && ui.focused() == Some(id) && ui.take_key(|k| k.is(NamedKey::Escape)) {
        state.text.clear();
        ui.cue(Cue::Back);
    }
    let el = row().inset(Len::Auto, 34.0, at.edge, Len::Auto).size(236.0, 42.0).round(5.0);
    el.fill(kit::palette().slot).align(Align::Center).show(ui, |ui| {
        typing::empty(ui, id, "Search");
        let f = field(&mut state.text).id(id).placeholder("Search").style(kit::CONTROL).plain();
        f.with(|e| e.expand(1.0).height(42.0).pad_x(14.0)).show(ui);
        if !state.text.is_empty() {
            let r = row().size(38.0, 38.0).center().round(5.0).clickable().show(ui, |ui| {
                icon(symbols::CLOSE.0[3], 15.0).color(kit::palette().cream).show(ui);
            });
            if r.clicked {
                state.text.clear();
                ui.focus(id);
                ui.cue(Cue::Back);
            }
        }
    });
}

/// What matches, tab by tab, in two columns of about the same length.
fn find(ui: &mut Ui, b: &mut Book, s: &mut Settings, sought: &str) -> Vec<(Tab, Col, Vec<&'static str>)> {
    let (mut ids, mut texts) = (Vec::new(), Vec::new());
    for (one, _, words) in Tab::ALL {
        b.pass = Pass::Gather(Vec::new());
        tab(ui, one, b, s);
        let Pass::Gather(all) = std::mem::replace(&mut b.pass, Pass::Draw(Col::Both)) else { continue };
        for (id, text) in all {
            ids.push((one, id));
            texts.push(format!("{} {text}", words.to_lowercase()));
        }
    }
    let mut hits: Vec<(Tab, Col, Vec<&'static str>)> = Vec::new();
    for (one, id) in find::matches(&texts, sought).into_iter().map(|i| ids[i]) {
        match hits.last_mut() {
            Some(last) if last.0 == one => last.2.push(id),
            _ => hits.push((one, Col::Left, vec![id])),
        }
    }
    let all: usize = hits.iter().map(|h| h.2.len() + 1).sum();
    let mut before = 0;
    for hit in &mut hits {
        let long = hit.2.len() + 1;
        if before > 0 && 2 * before + long > all {
            hit.1 = Col::Right;
        }
        before += long;
    }
    hits
}

fn found(ui: &mut Ui, hits: &[(Tab, Col, Vec<&'static str>)], b: &mut Book, s: &mut Settings) {
    if hits.is_empty() {
        row().pads(16.0, 24.0, 0.0, 0.0).show(ui, |ui| _ = kit::on_picture("Nothing found", kit::GROUP).show(ui));
        return;
    }
    scroll(ui, |ui| {
        columns(ui, [500.0, 516.0], 84.0, |ui, at| {
            for (one, _, ids) in hits.iter().filter(|h| h.1 == at) {
                col().key(*one).show(ui, |ui| {
                    heading(ui, one.words());
                    b.pass = Pass::Found(ids.clone());
                    tab(ui, *one, b, s);
                });
            }
        });
    });
}

/// One page as the game comes, and back again if that was a mistake.
fn put_back(ui: &mut Ui, now: Tab, state: &mut State, s: &mut Settings, b: &Book, at: &kit::Room) {
    if state.before.as_ref().is_some_and(|b| ui.now() > b.1) {
        state.before = None;
    }
    let kind = b.around.pads.as_ref().map_or_else(|| ig_pads::Setup::last(&s.pad), |p| p.kind());
    // Asked again only when something has changed.
    if state.changed.as_ref().is_none_or(|c| c.0 != now || *c.1 != *s) {
        let mut fresh = s.clone();
        reset::tab(now, &mut fresh, kind);
        state.changed = Some((now, Box::new(s.clone()), fresh != *s));
    }
    let undo = state.before.is_some();
    if !undo && !state.changed.as_ref().is_some_and(|c| c.2) {
        return;
    }
    let el = row().inset(Len::Auto, 36.0, at.edge + 236.0 + 28.0, Len::Auto);
    el.show(ui, |ui| {
        let one = slab(if undo { "Undo" } else { "Reset page" }).sym(symbols::UNDO).small().style(kit::CONTROL);
        if !one.pad(13.0).min_height(38.0).show(ui).clicked {
            return;
        }
        match state.before.take() {
            Some((before, _)) => *s = *before,
            None => {
                state.before = Some((Box::new(s.clone()), ui.now() + UNDO));
                reset::tab(now, s, kind);
            }
        }
    });
    if let Some((_, until)) = state.before {
        ui.wake_at(until);
    }
}

/// A question over everything. Gives the answer, once there is one: yes, or never mind.
fn ask(ui: &mut Ui, title: &str, yes: &str) -> Option<bool> {
    let mut answer = None;
    ui.float("settings ask", Level::Dialog, Place::Window, true, |ui| {
        if ui.shortcut(NamedKey::Escape) {
            answer = Some(false);
        }
        let shade = block().cover().fill(rows::cloths().shade.alpha(0.95)).block_pointer().clickable_only();
        if shade.cursor(Cursor::Arrow).leaf(ui).clicked {
            answer = Some(false);
        }
        row().cover().center().pad(44.0).inert().show(ui, |_| {});
        row().cover().center().pad(44.0).show(ui, |ui| {
            col().width(620.0).gap(26.0).block_pointer().show(ui, |ui| {
                kit::on_picture(&title.to_uppercase(), kit::big(52.0)).show(ui);
                row().gap(20.0).show(ui, |ui| {
                    if slab(yes).tone(Tone::Red).show(ui).clicked {
                        answer = Some(true);
                    }
                    if slab("Cancel").show(ui).clicked {
                        answer = Some(false);
                    }
                });
            });
        });
    });
    answer
}

/// Slabs beside each other under a row.
fn acts(ui: &mut Ui, above: f32, slabs: impl FnOnce(&mut Ui)) {
    row().wrap().gaps(14.0, 16.0).pads(0.0, above, 0.0, 6.0).show(ui, slabs);
}

/// On a picture, with a sign as small as its letters.
fn chip(ui: &mut Ui, sym: Symbol, words: &str) -> bool {
    let one = slab("").key(words).small().pad(11.0).min_height(34.0);
    let r = one.holding(ui, |ui, cloth| {
        row().gap(8.0).align(Align::Center).show(ui, |ui| {
            kit::sym(ui, sym, 15.0, cloth);
            line(words, kit::CONTROL).color(cloth.ink).show(ui);
        });
    });
    r.clicked
}

fn small<'a>(words: &'a str) -> kit::Slab<'a> {
    slab(words).small().style(kit::CONTROL).pad(13.0).min_height(38.0)
}

impl Want {
    /// For the page that hands on what it can: the rest is the sound's and the picture's.
    pub fn ask(self) -> Option<Ask> {
        Some(match self {
            Want::Copy(code) => Ask::Copy(code),
            Want::Browse(url) => Ask::Browse(url),
            Want::Open(page) => Ask::Open(page),
            _ => return None,
        })
    }
}

fn percent(v: f64) -> String {
    format!("{:.0}%", v * 100.0)
}

fn degrees(v: f64) -> String {
    format!("{v:.0}°")
}

fn times(v: f64) -> String {
    format!("{v:.2}x")
}
