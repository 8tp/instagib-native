//! The web game's kit: `src/kit` and `src/screens/match/theme.css`, in the same measures. One
//! logical pixel here is one of its `u`, a 1440th of the window's width or an 810th of its height.
//!
//! One rule for all of it: a solid slab can be pressed, and nothing else can. Words that cannot be
//! pressed stand on the picture itself.

pub mod symbols;
mod tags;

use std::cell::Cell;
use std::ops::RangeInclusive;
use std::panic::Location;

use aim_ui::prelude::*;
pub use ig_pads::Does;
pub use ig_pads::place;
use ig_pads::place::Here;
pub use ig_pads::signs::{self, What};

pub use symbols::Symbol;
pub use tags::{tag, tagged};

/// Device pixels for a `u`.
pub fn scale(width: u32, height: u32) -> f32 {
    (width as f32 / 1440.0).min(height as f32 / 810.0).max(0.69)
}

/// The big face, which has capitals only. For figures and single words.
pub const fn big(size: f32) -> TextStyle {
    TextStyle { tabular: true, ..TextStyle::new(Face::Display, size, 400.0).line_height(1.0) }
}

/// The face everything else is set in.
pub const fn words(size: f32) -> TextStyle {
    TextStyle { tabular: true, ..TextStyle::new(Face::Body, size, 800.0).line_height(1.1) }
}

pub const GROUP: TextStyle = words(28.0);
pub const LABEL_L: TextStyle = words(29.0);
pub const LABEL: TextStyle = words(21.0);
pub const MID: TextStyle = words(26.0);
pub const CONTROL: TextStyle = words(19.0);
pub const TEXT: TextStyle = words(18.0);
pub const TINY: TextStyle = words(15.5);

pub const ROUND: Corners = Corners::round(5.0);

/// `public/ui/coin.svg`, its ellipses written as curves.
pub const COIN: Icon = Icon::new(
    "coin",
    r##"<svg viewBox="0 0 286 300"><g transform="rotate(-12 143 150)"><path d="M11 150a131 139 0 1 0 262 0a131 139 0 1 0 -262 0z" fill="#cf8f0c" stroke="#241630" stroke-width="13"/><path d="M16 150a121 138.5 0 1 0 242 0a121 138.5 0 1 0 -242 0z" fill="#f5b91f"/><path d="M38 152a93 106 0 1 0 186 0a93 106 0 1 0 -186 0z" fill="#e09800"/></g><path d="M146 58 58 166l49 11-6 74 94-109-52-10Z" fill="#fbf0dc"/></svg>"##,
);

/// What a slab is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloth {
    pub face: Color,
    hover: Color,
    lip: Color,
    pub ink: Color,
    /// Which of a symbol's drawings.
    accent: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    plum: Cloth,
    paper: Cloth,
    yellow: Cloth,
    /// What is yours.
    you: Cloth,
    off: Cloth,
    /// Words on the picture, and those that matter less.
    pub cream: Color,
    pub soft: Color,
    /// A hole for something: under a slider, a field.
    pub slot: Color,
    /// What fills it.
    pub fill: Color,
    /// Around words on the picture.
    edge: Color,
    /// Under a slab.
    shade: Color,
}

pub const INK: Color = Color::hex(0x241630);
pub const CREAM: Color = Color::hex(0xFBF0DC);
pub const YELLOW: Color = Color::hex(0xFFC71F);
pub const SHADE: Color = Color::hex(0x2E183C);
const UNDER: Color = Color::hex(0x1E0E2A);

/// Before something is gone.
const RED_CLOTH: Cloth =
    Cloth { face: Color::hex(0xC03E2F), hover: Color::hex(0xCF4A3A), lip: Color::hex(0x7D2116), ink: CREAM, accent: 0 };
const YELLOW_CLOTH: Cloth =
    Cloth { face: YELLOW, hover: Color::hex(0xFFD95C), lip: Color::hex(0xC67C00), ink: INK, accent: 1 };

pub static MENU: Palette = Palette {
    plum: Cloth {
        face: Color::hex(0x432D57),
        hover: Color::hex(0x5F447A),
        lip: Color::hex(0x23142F),
        ink: CREAM,
        accent: 0,
    },
    paper: Cloth { face: CREAM, hover: Color::hex(0xFFFAF0), lip: Color::hex(0xC3A184), ink: INK, accent: 2 },
    yellow: YELLOW_CLOTH,
    you: Cloth {
        face: Color::hex(0xA4DD2B),
        hover: Color::hex(0xB4E351),
        lip: Color::hex(0x718D2D),
        ink: INK,
        accent: 1,
    },
    off: Cloth {
        face: Color::hex(0x3B2A4A),
        hover: Color::hex(0x3B2A4A),
        lip: Color::hex(0x2A1E35),
        ink: Color::hex(0xB3A3BD),
        accent: 3,
    },
    cream: CREAM,
    soft: Color::hex(0xD9C8CF),
    slot: INK.alpha(0.5),
    fill: YELLOW,
    edge: INK,
    shade: UNDER,
};

/// Near black: what lies over a match.
pub const NIGHT: Color = Color::hex(0x0C0C0E);
/// Words over a match, and those that matter less there.
pub const BRIGHT: Color = Color::hex(0xF5F1E8);
pub const DIM: Color = Color::hex(0xAAA7A2);
pub const GOLD: Color = Color::hex(0xFFD95C);
pub const GOOD: Color = Color::hex(0x8CC3F5);
pub const BAD: Color = Color::hex(0xFF8F7D);
pub const PANEL: Color = NIGHT.alpha(0.8);

pub static MATCH: Palette = Palette {
    plum: Cloth {
        face: Color::hex(0x2D2C2D),
        hover: Color::hex(0x464545),
        lip: Color::hex(0x131213),
        ink: BRIGHT,
        accent: 0,
    },
    paper: Cloth { face: BRIGHT, hover: Color::hex(0xF9F7F1), lip: Color::hex(0x989590), ink: NIGHT, accent: 2 },
    yellow: Cloth { ink: NIGHT, ..YELLOW_CLOTH },
    you: Cloth { face: BRIGHT, hover: Color::hex(0xF7F4ED), lip: Color::hex(0xA19BA2), ink: NIGHT, accent: 1 },
    off: Cloth {
        face: Color::hex(0x1F1E1F),
        hover: Color::hex(0x1F1E1F),
        lip: Color::hex(0x161616),
        ink: DIM,
        accent: 3,
    },
    cream: BRIGHT,
    soft: DIM,
    slot: Color::hex(0x3F3E3E),
    fill: BRIGHT,
    edge: NIGHT,
    shade: UNDER,
};

/// The colours of what stands on a panel over a match: the player's own theme, `theme.css`. Words on the
/// game itself are [`BRIGHT`], [`DIM`] and [`GOLD`] on [`NIGHT`] in every one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Over {
    /// As much of it as there is.
    pub panel: Color,
    pub text: Color,
    /// Words that matter less.
    pub dim: Color,
    /// What is yours.
    pub mark: Color,
    pub gold: Color,
    pub good: Color,
    pub bad: Color,
    /// The teams, as words.
    pub teams: [Color; 2],
    /// How much darker somebody's own colour is on a light panel.
    pub tint: f32,
    /// There is too little panel to read on: words get a hard edge.
    pub edged: bool,
    /// Your score on the game itself.
    pub on_mark: Color,
}

pub const OVER: Over = Over {
    panel: PANEL,
    text: BRIGHT,
    dim: DIM,
    mark: BRIGHT,
    gold: GOLD,
    good: GOOD,
    bad: BAD,
    teams: [BAD, GOOD],
    tint: 0.0,
    edged: false,
    on_mark: BRIGHT,
};

/// As CSS mixes them: of the coded values.
fn mixed(a: Color, b: Color, k: f32) -> Color {
    a.mix(b, k)
}

impl Over {
    /// The panel with nothing to be seen through it.
    pub fn solid(&self) -> Color {
        Color { a: 1.0, ..self.panel }
    }

    /// The colour somebody chose for their name.
    pub fn own(&self, color: Color) -> Color {
        mixed(color, self.text, self.tint)
    }

    pub fn palette(&self) -> Palette {
        if *self == OVER {
            return MATCH;
        }
        let (solid, text) = (self.solid(), self.text);
        let (black, white) = (Color::BLACK, Color::WHITE);
        let plum = mixed(solid, text, 0.14);
        let accent = MATCH.plum.accent;
        let paper = |face: Color, accent| Cloth {
            face,
            hover: mixed(face, white, 0.4),
            lip: mixed(face, black, 0.38),
            ink: solid,
            accent,
        };
        let off = mixed(solid, text, 0.08);
        Palette {
            plum: Cloth {
                face: plum,
                hover: mixed(solid, text, 0.25),
                lip: mixed(plum, black, 0.58),
                ink: text,
                accent,
            },
            paper: paper(text, MATCH.paper.accent),
            yellow: MATCH.yellow,
            you: paper(self.mark, MATCH.you.accent),
            off: Cloth { face: off, hover: off, lip: mixed(off, black, 0.3), ink: self.dim, accent: MATCH.off.accent },
            cream: text,
            soft: self.dim,
            slot: mixed(solid, text, 0.22),
            fill: self.mark,
            edge: solid,
            shade: UNDER,
        }
    }
}

thread_local! {
    static NOW: Cell<Palette> = const { Cell::new(MENU) };
    static THEME: Cell<(Over, Palette)> = const { Cell::new((OVER, MATCH)) };
}

/// What is built from here on is made of this.
pub fn wear(palette: &Palette) {
    NOW.set(*palette);
}

/// And of what lies over a match, in the player's colours.
pub fn wear_match() {
    NOW.set(THEME.get().1);
}

/// The player's colours from now on.
pub fn color_match(over: Over) {
    if THEME.get().0 != over {
        THEME.set((over, over.palette()));
    }
}

pub fn over() -> Over {
    THEME.get().0
}

/// How dark the match gets behind the board, held up over it.
pub fn veil() -> f32 {
    if over().edged { 0.72 } else { 0.3 }
}

pub fn palette() -> Palette {
    NOW.get()
}

/// What is built now lies over a match.
pub fn is_match() -> bool {
    NOW.get() == THEME.get().1
}

/// Words on a panel over a match, to be read however little of it there is.
pub fn on_panel(s: &str, style: TextStyle, ink: Color) -> Text<'_> {
    reads(line(s, style).color(ink), style.size)
}

fn reads(words: Text<'_>, size: f32) -> Text<'_> {
    edge(size).into_iter().flatten().fold(words, |it, edge| it.shadow(edge))
}

/// What words of this size need around them on a panel.
pub fn edge(size: f32) -> [Option<Shadow>; 2] {
    let over = over();
    if over.edged { hard_in(size, over.solid()).map(Some) } else { [None; 2] }
}

pub fn count_on_panel<T: std::fmt::Display>(value: T, style: TextStyle, ink: Color) -> Number<T> {
    edge(style.size).into_iter().flatten().fold(number(value, style).color(ink), |it, edge| it.shadow(edge))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plum,
    Paper,
    Yellow,
    You,
    /// "Sure?"
    Red,
}

pub fn cloth(tone: Tone) -> Cloth {
    let p = palette();
    match tone {
        Tone::Plum => p.plum,
        Tone::Paper => p.paper,
        Tone::Yellow => p.yellow,
        Tone::You => p.you,
        Tone::Red => RED_CLOTH,
    }
}

/// The colours the toolkit's own parts take from the theme: rings, carets, scroll bars, fields.
pub fn theme() -> theme::Theme {
    theme::Theme {
        signal: CREAM,
        on_signal: INK,
        fg: CREAM,
        fg_dim: MENU.soft,
        fg_faint: MENU.soft,
        room_dim: MENU.soft,
        room_faint: MENU.soft,
        field: Color::TRANSPARENT,
        field_focus: Color::TRANSPARENT,
        seam: Color::TRANSPARENT,
        seam_strong: Color::TRANSPARENT,
        row: Color::TRANSPARENT,
        blur: 0.0,
        ..theme::Theme::DOWN_RANGE
    }
}

// --- words

/// Words that stand on the picture.
pub fn on_picture(s: &str, style: TextStyle) -> Text<'_> {
    let p = palette();
    let near = Shadow { offset: vec2(0.0, 1.0), ..Shadow::glow(2.0, p.edge.alpha(0.75)) };
    line(s, style).color(p.cream).shadow(Shadow::glow(18.0, p.edge.alpha(0.6))).shadow(near)
}

/// The same with the hard edge of a match, whose picture never stands still.
pub fn hard(size: f32) -> [Shadow; 2] {
    let below = Shadow { offset: vec2(0.0, 0.055 * size), ..Shadow::glow(0.0, NIGHT) };
    [Shadow::glow(0.35 * size, NIGHT.alpha(0.7)), below]
}

/// Where there is next to no panel.
fn hard_in(size: f32, edge: Color) -> [Shadow; 2] {
    let below = Shadow { offset: vec2(0.0, 0.055 * size), ..Shadow::glow(0.1 * size, edge) };
    [Shadow { spread: 0.07 * size, ..Shadow::glow(0.3 * size, edge) }, Shadow { spread: 0.04 * size, ..below }]
}

pub fn on_match(s: &str, style: TextStyle, color: Color) -> Text<'_> {
    let [soft, below] = hard(style.size);
    line(s, style).color(color).shadow(soft).shadow(below)
}

pub fn count_on_match<T: std::fmt::Display>(value: T, style: TextStyle, color: Color) -> Number<T> {
    let [soft, below] = hard(style.size);
    number(value, style).color(color).shadow(soft).shadow(below)
}

/// A name in the big face, or in the other as a whole when the big one lacks one of its letters.
pub fn name_big(s: &str, size: f32) -> (String, TextStyle) {
    let has =
        |c: char| matches!(c, ' '..='~' | '\u{a0}' | '°' | '·' | '×' | '–' | '—' | '‘' | '’' | '“' | '”' | '•' | '…');
    (s.to_uppercase(), if s.chars().all(has) { big(size) } else { words(size) })
}

/// A symbol as it looks on this cloth.
#[track_caller]
pub fn sym(ui: &mut Ui, symbol: Symbol, size: f32, on: Cloth) {
    icon(symbol.0[on.accent], size).color(on.ink).show(ui);
}

/// A symbol on the picture.
#[track_caller]
pub fn sym_on_picture(ui: &mut Ui, symbol: Symbol, size: f32) {
    icon(symbol.0[0], size).color(palette().cream).show(ui);
}

// --- slabs

pub struct Slab<'a> {
    /// What can be pressed. Its size, not its padding.
    el: El,
    /// Left, top, right and bottom of what stands on it.
    pads: [f32; 4],
    label: &'a str,
    sym: Option<Symbol>,
    sub: Option<&'a str>,
    count: Option<&'a str>,
    tone: Tone,
    style: TextStyle,
    lip: f32,
    center: bool,
    off: bool,
    busy: bool,
    /// It is where you are already: it neither lights up nor moves.
    here: bool,
}

pub fn slab(label: &str) -> Slab<'_> {
    Slab {
        el: row().min_height(46.0),
        pads: [14.0, 0.0, 14.0, 0.0],
        label,
        sym: None,
        sub: None,
        count: None,
        tone: Tone::Plum,
        style: LABEL,
        lip: 7.0,
        center: false,
        off: false,
        busy: false,
        here: false,
    }
}

impl Widget for Slab<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

/// How a slab stands just now.
#[derive(Clone, Copy)]
struct Stand {
    cloth: Cloth,
    face: Color,
    sink: f32,
    lip: f32,
    ring: bool,
    /// Switched off things lie flat.
    flat: bool,
}

impl Stand {
    /// Lip, face and shadow, in a box as large as the face.
    fn draw(&self, p: &mut Painter, size: Vec2) {
        let r = size.to_rect();
        if !self.flat {
            let up = 1.0 - self.sink / self.lip;
            let soft = if self.lip > 5.0 { (16.0, 26.0, 0.34) } else { (10.0, 18.0, 0.3) };
            let shade = Shadow {
                offset: vec2(0.0, self.lip + 4.0 + (soft.0 - self.lip - 4.0) * up),
                blur: 10.0 + (soft.1 - 10.0) * up,
                spread: 0.0,
                color: palette().shade.alpha(soft.2),
            };
            p.shadow(r, ROUND, shade);
        }
        p.shape(r.translate(vec2(0.0, self.lip)), ROUND, self.cloth.lip, None);
        let face = r.translate(vec2(0.0, self.sink));
        p.shape(face, ROUND, self.face, None);
        if self.ring {
            let edge = aim_ui::draw::Border { width: 4.0, color: palette().cream };
            p.shape(face.inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
        }
    }
}

impl<'a> Slab<'a> {
    pub fn sym(mut self, symbol: Symbol) -> Self {
        self.sym = Some(symbol);
        self
    }
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }
    pub fn pad(mut self, x: f32) -> Self {
        self.pads = [x, 0.0, x, 0.0];
        self
    }
    pub fn pads(mut self, l: f32, t: f32, r: f32, b: f32) -> Self {
        self.pads = [l, t, r, b];
        self
    }
    /// A thinner one, for rows and small things.
    pub fn small(mut self) -> Self {
        self.lip = 5.0;
        self
    }
    pub fn center(mut self) -> Self {
        self.center = true;
        self
    }
    /// At the far end.
    pub fn count(mut self, words: &'a str) -> Self {
        self.count = Some(words);
        self
    }
    /// Tall, with a second line when there is news.
    pub fn two(mut self, sub: Option<&'a str>) -> Self {
        (self.sub, self.style) = (sub, LABEL_L);
        self.el = self.el.min_height(76.0);
        self.pad(16.0)
    }
    pub fn off(mut self, yes: bool) -> Self {
        self.off = yes;
        self
    }
    /// It is working on it, and stays down.
    pub fn busy(mut self, yes: bool) -> Self {
        self.busy = yes;
        self
    }
    /// One of several, and the chosen one.
    pub fn chosen(mut self, yes: bool) -> Self {
        (self.here, self.tone) = (yes, if yes { Tone::Paper } else { Tone::Plum });
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> Response {
        self.holding(ui, |_, _| {})
    }

    /// With more on it than a label. `more` gets the slab's cloth; what it adds moves with it.
    #[track_caller]
    pub fn holding(mut self, ui: &mut Ui, more: impl FnOnce(&mut Ui, Cloth)) -> Response {
        let el = std::mem::replace(&mut self.el, row());
        let id = el.resolve_id(ui, Location::caller());
        let state = ui.peek(id);
        let live = !self.off && !self.busy && !self.here;
        let cloth = if self.off { palette().off } else { cloth(self.tone) };
        let face = if live && (state.hovered || state.pressed) { cloth.hover } else { cloth.face };
        let face = ui.animate_color(id.child("face"), face, Motion::linear(90.0));
        let down = self.busy || (live && state.pressed);
        let way = if down { 80.0 } else { 120.0 };
        let sink = ui.animate(id.child("sink"), f32::from(u8::from(down)) * self.lip, Motion::curve(way, Curve::OUT));
        let ring = state.focus_visible && !signs::now().on;
        let stand = Stand { cloth, face, sink, lip: self.lip, ring, flat: self.off };
        if state.focused {
            let lip = if down || self.off { 0.0 } else { self.lip };
            place::here(Here { lip, ..Here::default() });
        }

        let mut el = el.id(id).rigid().quiet_focus();
        if !self.off && !self.busy {
            el = el.clickable();
        }
        let mut r = el.align(Align::Stretch).show(ui, |ui| {
            ui.canvas(block().cover().inert(), |p, size| stand.draw(p, size));
            let [l, t, r, b] = self.pads;
            let mut inner = row().gap(11.0).expand(1.0).offset(0.0, sink).pads(l, t, r, b);
            if self.center {
                inner = inner.justify(Justify::Center);
            }
            inner.show(ui, |ui| {
                self.label(ui, cloth);
                more(ui, cloth);
            });
        });
        if live && ui.reaches(id) {
            place::control(id);
            if self.tone == Tone::Yellow {
                place::main(id, self.lip > 5.0);
            }
        }
        if r.clicked {
            ui.cue(Cue::Select);
        }
        r.clicked &= live;
        r
    }

    fn label(&self, ui: &mut Ui, cloth: Cloth) {
        let tall = self.style == LABEL_L;
        let size = if tall { 30.0 } else { (self.style.size * 1.3).round() };
        if let (true, Some(s)) = (self.sub.is_some(), self.sym) {
            col().gap(8.0).rigid().show(ui, |ui| {
                row().gap(12.0).align(Align::Center).show(ui, |ui| {
                    sym(ui, s, size, cloth);
                    line(self.label, self.style).color(cloth.ink).show(ui);
                });
                line(self.sub.unwrap_or(""), TEXT).color(cloth.ink).margin_left(size + 12.0).show(ui);
            });
            return;
        }
        if let Some(s) = self.sym {
            sym(ui, s, size, cloth);
        }
        if !self.label.is_empty() {
            line(self.label, self.style).color(cloth.ink).show(ui);
        }
        if let Some(count) = self.count {
            spring(ui);
            line(count, TEXT).color(cloth.ink.fade(0.85)).show(ui);
        }
    }
}

// --- choices

/// The tabs of a page for the shoulders of a controller: it is told of each while they are drawn, and says
/// after them where the shoulders lead. What comes after the first of them is what the page is about.
#[derive(Default)]
pub struct Shoulders {
    ids: [Option<Id>; 16],
    n: usize,
    chosen: Option<usize>,
}

impl Shoulders {
    pub fn one(&mut self, id: Id, chosen: bool) {
        if let Some(free) = self.ids.get_mut(self.n) {
            *free = Some(id);
            self.chosen = if chosen { Some(self.n) } else { self.chosen };
            self.n += 1;
        }
    }

    /// The tab to go to now. `side`: they stand below each other.
    pub fn lead(self, ui: &mut Ui, side: bool) -> Option<usize> {
        let first = self.ids[0]?;
        // Under a question nothing can be reached.
        let to = ui.reaches(first).then(|| {
            let ids = self.ids.map(|id| id.unwrap_or(first));
            place::tabs(ui, self.chosen, &ids[..self.n], side)
        });
        place::content();
        let to = to.flatten();
        if to.is_some() {
            ui.cue(Cue::Select);
        }
        to
    }
}

/// Down the side of a page. True when another one was chosen.
pub fn side_tabs<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, tabs: &[(T, Symbol, &str)]) -> bool {
    let before = *value;
    col().gap(11.0).width(200.0).show(ui, |ui| {
        let mut shoulders = Shoulders::default();
        for (i, (tab, symbol, label)) in tabs.iter().enumerate() {
            let one = slab(label).key(i).sym(*symbol).chosen(*tab == *value);
            let r = one.pad(13.0).small().min_height(42.0).show(ui);
            if r.clicked {
                *value = *tab;
            }
            shoulders.one(r.id, *tab == before);
        }
        if let Some(to) = shoulders.lead(ui, true) {
            *value = tabs[to].0;
        }
    });
    *value != before
}

/// A few choices, all of them in one row.
#[track_caller]
pub fn pick<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, choices: &[(T, Option<Symbol>, &str)]) -> bool {
    let before = *value;
    row().gap(10.0).key(Location::caller()).show(ui, |ui| {
        for (i, (one, symbol, label)) in choices.iter().enumerate() {
            let mut s = slab(label).key(i).small().chosen(*one == *value);
            s.sym = *symbol;
            if s.pad(13.0).show(ui).clicked {
                *value = *one;
            }
        }
    });
    *value != before
}

// --- what is set

/// A name on the left and what it sets on the right.
#[track_caller]
pub fn set_row<R>(ui: &mut Ui, name: &str, height: f32, control: impl FnOnce(&mut Ui) -> R) {
    let el = row().key((Location::caller(), name)).min_height(height).gap(18.0).align(Align::Center);
    el.show(ui, |ui| {
        on_picture(name, LABEL).show(ui);
        spring(ui);
        control(ui);
    });
}

#[track_caller]
pub fn switch(ui: &mut Ui, name: &str, on: &mut bool) -> bool {
    switch_in(ui, name, 51.0, on)
}

pub fn switch_in(ui: &mut Ui, name: &str, height: f32, on: &mut bool) -> bool {
    let id = Id::global(("switch", name));
    let state = ui.peek(id);
    let cloth = cloth(if *on { Tone::Yellow } else { Tone::Plum });
    let face = if state.hovered { cloth.hover } else { cloth.face };
    let at = ui.animate(id.child("at"), f32::from(u8::from(*on)), Motion::curve(100.0, Curve::OUT));
    let word = if *on { "On" } else { "Off" };
    let mut clicked = false;
    set_row(ui, name, height, |ui| {
        let el = row().id(id).size(88.0, 38.0).rigid().clickable().quiet_focus().round(5.0).fill(palette().slot);
        let r = el.show(ui, |ui| {
            // 44 wide, 3 from either end, and 2 from the top with its lip above the slot's floor.
            let x = 3.0 + at * 38.0;
            let stand = Stand { cloth, face, sink: 0.0, lip: 5.0, ring: false, flat: true };
            ui.canvas(block().at(x, 2.0).size(44.0, 29.0).inert(), |p, size| stand.draw(p, size));
            row().at(x, 2.0).size(44.0, 29.0).center().inert().show(ui, |ui| {
                line(word, words(17.0)).color(cloth.ink).show(ui);
            });
            if state.focused {
                place::here(Here { press: place::Press::Switch, ..Here::default() });
            }
            if state.focus_visible {
                ring(ui);
            }
        });
        clicked = r.clicked;
    });
    if clicked {
        *on = !*on;
        ui.cue(if *on { Cue::Select } else { Cue::Off });
        ui.again();
    }
    clicked
}

/// Around a box that has the keyboard.
fn ring(ui: &mut Ui) {
    // A controller has a frame of its own.
    if signs::now().on {
        return;
    }
    ui.canvas(block().cover().inert(), |p, size| {
        let edge = aim_ui::draw::Border { width: 4.0, color: palette().cream };
        p.shape(size.to_rect().inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
    });
}

/// The text while a value is typed.
#[derive(Default)]
struct Typing(Option<String>);

/// A number that can be typed, in a box this wide and high. `slot`: it always stands in one, not only
/// while it is pointed at.
pub fn typed(
    ui: &mut Ui,
    id: Id,
    (width, height, slot): (f32, f32, bool),
    value: &mut f64,
    range: &RangeInclusive<f64>,
    show: &str,
) -> bool {
    let kept = ui.memory::<Typing>(id).0.take();
    let focused = ui.focused() == Some(id);
    let mut text = kept.filter(|_| focused).unwrap_or_else(|| show.to_owned());
    let fill = if slot || focused || ui.peek(id).hovered { palette().slot } else { Color::TRANSPARENT };
    let before = *value;
    // A plain one is flush with what is under it, and its slot reaches further.
    let (pad, out) = if slot { (12.0, 0.0) } else { (4.0, 6.0) };
    let around = row().size(width, height).fill(fill).round(5.0).rigid().offset(out, 0.0);
    let (mut changed, mut submitted, mut typing) = (false, false, false);
    around.show(ui, |ui| {
        let f = field(&mut text)
            .id(id)
            .style(LABEL)
            .accept(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
            .max_chars(8)
            .plain()
            .right()
            .whole()
            .with(|e| e.size(width, height).pad_x(pad))
            .show(ui);
        (changed, submitted, typing) = (f.changed, f.submitted, f.focused);
    });
    if changed || submitted {
        // "-" alone waits for the rest.
        if let Ok(v) = text.replace(',', ".").parse::<f64>() {
            *value = v.clamp(*range.start(), *range.end());
        }
    }
    if typing && !submitted {
        ui.memory::<Typing>(id).0 = Some(text);
    }
    if submitted {
        ui.blur();
    }
    before != *value
}

pub struct Slide<'a> {
    name: &'a str,
    note: Option<String>,
    range: RangeInclusive<f64>,
    step: f64,
    log: bool,
    words: Option<fn(f64) -> String>,
}

/// A slot that fills up, with its name and its value over it. The value can be typed, too.
pub fn slide(name: &str, range: RangeInclusive<f64>) -> Slide<'_> {
    Slide { name, note: None, range, step: 1.0, log: false, words: None }
}

impl Slide<'_> {
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }
    /// Each centimetre multiplies by the same.
    pub fn log(mut self) -> Self {
        self.log = true;
        self
    }
    pub fn note(mut self, words: String) -> Self {
        self.note = Some(words);
        self
    }
    /// Shown instead of the plain number.
    pub fn words(mut self, f: fn(f64) -> String) -> Self {
        self.words = Some(f);
        self
    }

    fn share(&self, v: f64) -> f64 {
        let (a, b) = (*self.range.start(), *self.range.end());
        if self.log { (v / a).ln() / (b / a).ln() } else { (v - a) / (b - a) }.clamp(0.0, 1.0)
    }

    fn value(&self, share: f64) -> f64 {
        let (a, b) = (*self.range.start(), *self.range.end());
        let v = if self.log { a * (b / a).powf(share) } else { a + (b - a) * share };
        (((v - a) / self.step).round() * self.step + a).clamp(a, b)
    }

    pub fn show(self, ui: &mut Ui, value: &mut f64) -> bool {
        let id = Id::global(("slide", self.name));
        let before = *value;
        let track = id.child("track");
        if let Some(share) = dragged(ui, track) {
            // The thumb's middle goes from 10 inside one end to 10 inside the other.
            let w = f64::from(ui.peek(track).rect.w.max(21.0));
            *value = self.value(((f64::from(share) * w - 10.0) / (w - 20.0)).clamp(0.0, 1.0));
        }
        let state = ui.peek(track);
        if state.focused {
            place::here(Here { press: place::Press::Change, row: ui.rect_of(id), ..Here::default() });
            let step = if self.log { (*value * 0.02).max(self.step) } else { self.step };
            let mut to = *value;
            ui.take_key(|k| {
                let far = if k.shift() { 10.0 } else { 1.0 };
                to += match () {
                    () if place::by_stick() => return false,
                    () if k.is(NamedKey::ArrowLeft) => -step * far,
                    () if k.is(NamedKey::ArrowRight) => step * far,
                    () => return false,
                };
                true
            });
            *value = to.clamp(*self.range.start(), *self.range.end());
        }
        let at = self.share(*value) as f32;
        let decimals = (0..3).find(|d| (self.step * 10f64.powi(*d)).fract().abs() < 1e-6).unwrap_or(3) as usize;
        let shown = self.words.map_or_else(|| format!("{:.*}", decimals, *value), |f| f(*value));
        col().id(id).height(72.0).justify(Justify::Center).show(ui, |ui| {
            row().align(Align::Center).gap(14.0).height(36.0).show(ui, |ui| {
                on_picture(self.name, LABEL).show(ui);
                spring(ui);
                if let Some(note) = &self.note {
                    let quiet = palette().cream.alpha(0.8);
                    on_picture(note, TEXT).color(quiet).margin_top(1.0).show(ui);
                }
                typed(ui, id.child("typed"), (109.0, 36.0, false), value, &self.range, &shown);
            });
            let p = palette();
            let (thumb, slot, fill) = (cloth(Tone::Paper), p.slot, p.fill);
            let hot = state.hovered || state.pressed;
            let ring = state.focus_visible && !signs::now().on;
            let el = block().id(track).height(34.0).draggable().quiet_focus().cursor(Cursor::Hand);
            ui.canvas(el, |p, size| {
                let r = rect(0.0, 12.0, size.x, 10.0);
                let x = 10.0 + at * (size.x - 20.0);
                p.shape(r, ROUND, slot, None);
                p.shape(rect(0.0, 12.0, x, 10.0), ROUND, fill, None);
                let face = if hot { thumb.hover } else { thumb.face };
                let stand = Stand { cloth: thumb, face, sink: 0.0, lip: 5.0, ring, flat: true };
                p.transformed(Affine::translate(x - 10.0, 1.0), |p| stand.draw(p, vec2(20.0, 28.0)));
            });
        });
        let changed = *value != before;
        if changed {
            ui.again();
        }
        changed
    }
}

/// A key and, once pressed, a wait for the next one. Escape keeps the old, Delete clears it.
pub fn key(ui: &mut Ui, id: Id, bind: &mut Option<Bind>) -> bool {
    let (still, heard) = listen(ui, id);
    let name = match (still, *bind) {
        (true, _) => "Press a key".to_owned(),
        (_, Some(b)) => key_name(b),
        (_, None) => "+".to_owned(),
    };
    let tone = if still { Tone::Yellow } else { Tone::Plum };
    place::aside(id);
    let one = slab(&name).id(id).small().center().tone(tone).style(CONTROL);
    let one = one.pad(13.0).with(|e| {
        let e = e.min_height(34.0).min_width(if still { 141.0 } else { 44.0 });
        if still { e.typing() } else { e }
    });
    let r = one.show(ui);
    settle(ui, id, r.clicked, still, heard, bind)
}

/// As the web game writes it.
pub fn key_name(bind: Bind) -> String {
    use aim_ui::input::{Code, MouseButton};
    match bind {
        Bind::Mouse(MouseButton::Left) => "Left click".into(),
        Bind::Mouse(MouseButton::Right) => "Right click".into(),
        Bind::Mouse(MouseButton::Middle) => "Middle click".into(),
        Bind::Key(Code::ShiftLeft) => "Shift".into(),
        Bind::Key(Code::ControlLeft) => "Ctrl".into(),
        Bind::Key(Code::AltLeft) => "Alt".into(),
        other => other.name(),
    }
}

/// A key and what it does, for reading only.
///
/// With a controller in the hands it is the button that does the same, or nothing where none does. For
/// other keys than these: [`cap_for`].
pub fn cap(ui: &mut Ui, name: &str, height: f32) {
    cap_for(ui, What::named(name), name, height);
}

/// A button's sign, of the letters that a key would have.
pub const SIGN: f32 = 1.75;

/// The key called `name`, which does this.
pub fn cap_for(ui: &mut Ui, what: impl Into<Option<What>>, name: &str, height: f32) {
    if signs::instead(ui, what.into(), SIGN * 16.0) {
        return;
    }
    let paper = cloth(Tone::Paper);
    let el = row().key(name).min_width(1.9 * 16.0).height(height).pad_x(0.7 * 16.0 - 2.0).center().rigid();
    el.round(5.0).fill(paper.face).show(ui, |ui| {
        line(name, words(16.0)).color(paper.ink).show(ui);
    });
}

/// The list of a [`select`] is open.
#[derive(Default)]
struct Opened(bool);

/// A slab with an arrow; the others are slabs under it.
pub fn select<T: Copy + PartialEq>(ui: &mut Ui, id: Id, width: f32, value: &mut T, all: &[(T, &str)]) -> bool {
    let before = *value;
    let now = all.iter().find(|(v, _)| *v == *value).map_or("", |(_, name)| *name);
    let open = ui.memory::<Opened>(id).0;
    let r = slab("").id(id).small().width(width).min_height(38.0).holding(ui, |ui, cloth| {
        line(now, CONTROL).color(cloth.ink).show(ui);
        spring(ui);
        sym(ui, symbols::DOWN, 13.0, cloth);
    });
    let mut open = open ^ r.clicked;
    if open {
        let place = Place::Beside { anchor: id, side: Side::Below, align: 0.0, gap: 8.0 };
        let mut chosen = None;
        ui.float(id.child("list"), Level::Popover, place, false, |ui| {
            col().width(width).gap(11.0).show(ui, |ui| {
                for (i, (v, name)) in all.iter().enumerate() {
                    let one = slab(name).key(i).small().style(CONTROL).tone(Tone::Plum);
                    if one.pad(13.0).min_height(36.0).show(ui).clicked {
                        chosen = Some(*v);
                    }
                }
            });
        });
        if let Some(v) = chosen {
            (*value, open) = (v, false);
        } else if (ui.pressed_outside() && !r.pressed) || ui.shortcut(NamedKey::Escape) {
            open = false;
        }
    }
    ui.memory::<Opened>(id).0 = open;
    *value != before
}

/// A bar that fills up.
pub fn bar(p: &mut Painter, r: Rect, share: f32, slot: Color, fill: Color) {
    let round = Corners::round(r.h / 2.0);
    p.shape(r, round, slot, None);
    let w = (r.w * share.clamp(0.0, 1.0)).max(0.0);
    if w > 0.5 {
        p.clipped(rect(r.x, r.y, w, r.h), Corners::SQUARE, |p| p.shape(r, round, fill, None));
    }
}

// --- pages

/// The window, and how far from its sides the page begins: wide windows keep it together.
#[derive(Clone, Copy)]
pub struct Room {
    pub w: f32,
    pub h: f32,
    pub edge: f32,
}

pub fn room(ui: &Ui) -> Room {
    let Vec2 { x: w, y: h } = ui.window();
    Room { w, h, edge: (w / 2.0 - 840.0).max(44.0) }
}

/// Over a match everything is a little nearer to the sides.
pub fn room_in_match(ui: &Ui) -> Room {
    Room { edge: (ui.window().x / 2.0 - 848.0).max(36.0), ..room(ui) }
}

/// The room a page lies in front of. Whatever the page asked to be drawn in three dimensions stands in
/// it, before everything that follows.
pub fn room_behind(ui: &mut Ui) {
    image(ui, block().cover().fill(Color::hex(0x6B4A66)), "room");
    ui.canvas(block().cover().inert(), |p, _| p.split());
}

/// A flat picture, by the name of its file.
#[track_caller]
pub fn image(ui: &mut Ui, el: El, name: &str) {
    picture(name).with(|_| el).show(ui);
}

/// Back, and what this page is.
pub fn top_bar(ui: &mut Ui, title: &str) -> bool {
    let Room { edge, .. } = room(ui);
    let mut back = ui.shortcut(NamedKey::Escape);
    row().at(edge, 32.0).height(46.0).gap(28.0).show(ui, |ui| {
        let id = ui.id("back");
        let one = slab("Back").sym(symbols::BACK).with(|e| e.id(id));
        back |= one.show(ui).clicked;
        if ui.reaches(id) {
            place::back(id);
        }
        on_picture(title, big(52.0)).show(ui);
    });
    back
}

/// The large yellow slab at the bottom left: where it takes us, and what is known about it.
pub struct Go<'a> {
    pub word: &'a str,
    /// The size of the word, and where the picture and the lines under it are.
    pub height: f32,
    pub map: Option<&'a str>,
    /// Over the name of the map, when there is something to say.
    pub over: Option<&'a str>,
    pub name: &'a str,
    pub right: &'a str,
    pub busy: bool,
}

impl Go<'_> {
    pub const HOME: f32 = 288.0;
    pub const PAGE: f32 = 268.0;

    pub fn show(self, ui: &mut Ui) -> bool {
        self.answer(ui).clicked
    }

    /// The same for whoever wants to know more than that.
    pub fn answer(self, ui: &mut Ui) -> Response {
        let Room { edge, .. } = room(ui);
        let tall = self.height == Go::HOME;
        let (word, at, top, high) = if tall { (118.0, 2.0, 112.0, 110.0) } else { (76.0, 12.0, 92.0, 114.0) };
        let height = if self.map.is_some() { self.height } else { 128.0 };
        let el = slab("").key("go").tone(Tone::Yellow).busy(self.busy).pad(0.0).size(380.0, height);
        let el = el.with(|e| e.inset(edge, Len::Auto, Len::Auto, 44.0));
        el.holding(ui, |ui, cloth| {
            line(self.word, big(word)).color(cloth.ink).at(18.0, at).show(ui);
            let Some(map) = self.map else { return };
            let picture = block().at(12.0, top).size(356.0, high);
            if map.is_empty() {
                nowhere(ui, picture, 40.0);
            } else {
                image(ui, picture, map);
            }
            let foot = row().inset(18.0, Len::Auto, 16.0, if tall { 10.0 } else { 14.0 }).align(Align::End);
            foot.show(ui, |ui| {
                col().gap(2.0).show(ui, |ui| {
                    if let Some(over) = self.over {
                        line(over, TEXT).color(cloth.ink).show(ui);
                    }
                    line(self.name, MID).color(cloth.ink).show(ui);
                });
                spring(ui);
                line(self.right, TEXT).color(cloth.ink).margin_bottom(3.0).show(ui);
            });
            if self.busy {
                strip(ui, height);
            }
        })
    }
}

/// What stands on a slab gives when that is pressed: how wide and how high it is just now. `.k-obj`
pub fn gives(ui: &mut Ui, slab: &Response) -> [f32; 2] {
    let way = if slab.pressed { 80.0 } else { 160.0 };
    let way = Motion::curve(way, Curve::Bezier(0.3, 1.5, 0.5, 1.0));
    let down = ui.animate(slab.id.child("gives"), f32::from(u8::from(slab.pressed)), way);
    [1.0 + 0.06 * down, 1.0 - 0.12 * down]
}

/// In place of a map's picture where any map will do.
#[track_caller]
pub fn nowhere(ui: &mut Ui, el: El, size: f32) {
    el.fill(Color::hex(0x2C1A3A)).center().show(ui, |ui| {
        icon(symbols::DICE.0[0], size).color(CREAM).show(ui);
    });
}

/// Runs along the lower edge while we wait.
fn strip(ui: &mut Ui, height: f32) {
    ui.keep_animating();
    let t = (ui.now() / 1.1).fract() as f32;
    ui.canvas(block().at(0.0, height - 8.0).size(380.0, 8.0).inert(), |p, size| {
        let w = size.x * 0.3;
        let x = t * (size.x + w) - w;
        p.clipped(size.to_rect(), ROUND, |p| p.shape(rect(x, 0.0, w, size.y), Corners::round(4.0), INK, None));
    });
}
