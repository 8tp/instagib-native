//! Something to type into, with its name above and what is wrong beside it.

use aim_ui::input::KeyPress;
use aim_ui::prelude::*;
use ig_shell::kit::place::Takes;
use ig_shell::kit::{self, CREAM, LABEL, LABEL_L, Symbol, TEXT, Tone, symbols};

use super::{WRONG, ring};

const TOMATO: Color = Color::hex(0xFF4D2E);

/// The passwords on the page, now and when it was built last.
#[derive(Default)]
struct Secrets {
    now: Vec<Id>,
    before: Vec<Id>,
}

/// Once a page is built: a password that is no longer on it is forgotten, and so is that one could
/// see it. The next one who opens the sheet begins with an empty field and dots.
pub fn forget_secrets(ui: &mut Ui) {
    let id = Id::global("secrets");
    let Secrets { now, before } = std::mem::take(ui.memory::<Secrets>(id));
    for gone in before.iter().filter(|id| !now.contains(id)) {
        ui.forget(*gone);
        ui.forget(gone.child("eye"));
    }
    ui.memory::<Secrets>(id).before = now;
}

/// From one dot to the next.
const PITCH: f32 = 10.0;
/// A secret is set so small that nothing of it shows, and so far apart that a caret between two of
/// its letters is between two dots.
const HIDDEN: TextStyle =
    TextStyle { tracking: PITCH / 0.1, ..TextStyle::new(Face::Body, 0.1, 800.0).line_height(250.0) };

pub struct Entry<'a> {
    id: Id,
    label: &'a str,
    hint: &'a str,
    wrong: Option<&'a str>,
    height: f32,
    most: usize,
    /// A password, and the field whose eye shows it.
    secret: Option<Id>,
    act: Option<Act<'a>>,
    busy: bool,
    beside: bool,
    large: bool,
    lines: usize,
}

/// A slab inside a field, at its end.
struct Act<'a> {
    word: &'a str,
    symbol: Option<Symbol>,
    ready: bool,
    tone: Tone,
}

/// What came of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    pub changed: bool,
    /// Enter was pressed.
    pub sent: bool,
    /// The small slab at its end was.
    pub act: bool,
}

pub fn entry<'a>(key: &str, label: &'a str) -> Entry<'a> {
    Entry {
        id: Id::global(("people-field", key)),
        label,
        hint: "",
        wrong: None,
        height: 46.0,
        most: 200,
        secret: None,
        act: None,
        busy: false,
        beside: false,
        large: false,
        lines: 1,
    }
}

impl<'a> Entry<'a> {
    pub fn hint(mut self, words: &'a str) -> Self {
        self.hint = words;
        self
    }
    /// A red edge, and the words, if there are any.
    pub fn wrong(mut self, words: Option<&'a str>) -> Self {
        self.wrong = words;
        self
    }
    /// What is wrong stands beside the name instead of under the field: nothing moves.
    pub fn beside(mut self) -> Self {
        self.beside = true;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
    /// The only one of its page.
    pub fn large(mut self) -> Self {
        (self.large, self.height) = (true, 70.0);
        self
    }
    /// Room for so many lines. Enter begins the next one, and Ctrl or Cmd with Enter sends.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self.height = lines as f32 * LABEL.size * LABEL.line_height + 20.0;
        self
    }
    pub fn most(mut self, letters: usize) -> Self {
        self.most = letters;
        self
    }
    /// A password, with an eye to look at it.
    pub fn secret(mut self) -> Self {
        self.secret = Some(self.id);
        self
    }
    /// One that is seen when that other one is.
    pub fn secret_as(mut self, other: &str) -> Self {
        self.secret = Some(Id::global(("people-field", other)));
        self
    }
    /// A slab inside, at the end. It can be pressed once there is something to send.
    pub fn button(mut self, word: &'a str, symbol: Option<Symbol>, ready: bool, tone: Tone) -> Self {
        self.act = Some(Act { word, symbol, ready, tone });
        self
    }
    /// It is on its way.
    pub fn busy(mut self, yes: bool) -> Self {
        self.busy = yes;
        self
    }
    pub fn id(&self) -> Id {
        self.id
    }

    pub fn show(self, ui: &mut Ui, value: &mut String) -> Typed {
        let mut typed = Typed::default();
        let wrong = self.wrong.filter(|w| !w.is_empty());
        col().key(self.id).gap(8.0).show(ui, |ui| {
            if !self.label.is_empty() {
                row().gap(14.0).justify(Justify::Between).show(ui, |ui| {
                    kit::on_picture(self.label, LABEL).show(ui);
                    if let Some(w) = wrong.filter(|_| self.beside) {
                        kit::on_picture(w, LABEL).color(WRONG).show(ui);
                    }
                });
            }
            typed = self.slot(ui, value);
            if let Some(w) = wrong.filter(|_| !self.beside) {
                kit::on_picture(w, TEXT).max_lines(3).color(WRONG).show(ui);
            }
        });
        typed
    }

    fn slot(&self, ui: &mut Ui, value: &mut String) -> Typed {
        let mut typed = Typed::default();
        let eye = self.secret.unwrap_or(self.id).child("eye");
        let open = *ui.memory::<bool>(eye);
        let hidden = self.secret.is_some() && !open;
        let own = self.secret == Some(self.id);
        let here = ui.focused() == Some(self.id);
        if self.secret.is_some() {
            ui.memory::<Secrets>(Id::global("secrets")).now.push(self.id);
        }
        if hidden && here {
            // Nobody takes a password out of a field they cannot read.
            ui.take_key(|k: &KeyPress| k.command() && (k.letter("c") || k.letter("x")));
        }
        let (left, right) = if self.large { (20.0, 12.0) } else { (14.0, 6.0) };
        let around = row().height(self.height).pads(left, 0.0, right, 0.0).gap(8.0).round(5.0);
        around.fill(kit::palette().slot).show(ui, |ui| {
            let high = self.height;
            let clear = |t: &mut theme::Theme| {
                if hidden {
                    (t.fg, t.fg_dim) = (Color::TRANSPARENT, Color::TRANSPARENT);
                }
            };
            let letters = value.chars().count();
            let takes = if hidden { Takes::Secrets } else { Takes::Words };
            kit::place::field(ui, self.id, self.hint, takes);
            // The toolkit's own line under a field is cut off: the ring is enough.
            row().expand(1.0).height(high).clip().show(ui, |ui| {
                ui.in_theme(clear, |ui| {
                    let style = match () {
                        _ if hidden => HIDDEN,
                        _ if self.large => LABEL_L,
                        _ => LABEL,
                    };
                    let one = field(value).id(self.id).style(style).max_chars(self.most);
                    let one = one.plain().placeholder(if hidden { "" } else { self.hint });
                    let one = if self.lines > 1 { one.lines(self.lines) } else { one };
                    let f = one.with(|e| e.expand(1.0).height(high + 8.0).pad_x(0.0)).show(ui);
                    (typed.changed, typed.sent) = (f.changed, f.submitted);
                });
                if hidden {
                    ui.canvas(block().cover(), |p, size| {
                        // The field shows the end of what does not fit.
                        let over = (letters as f32 * PITCH + 2.0 - size.x).max(0.0);
                        p.clipped(size.to_rect(), Corners::SQUARE, |p| {
                            for i in 0..letters {
                                let x = i as f32 * PITCH + 1.0 - over;
                                p.shape(rect(x, size.y / 2.0 - 3.5, 7.0, 7.0), Corners::round(3.5), CREAM, None);
                            }
                        });
                    });
                }
            });
            if own {
                typed.act = self.eye(ui, eye, open);
            } else if let Some(act) = &self.act {
                let one = kit::slab(act.word).id(self.id.child("act")).small().style(kit::CONTROL).tone(act.tone);
                let one = act.symbol.into_iter().fold(one, |one, symbol| one.sym(symbol));
                let one = match () {
                    _ if self.large => one.style(LABEL).center().min_width(48.0).min_height(46.0),
                    _ => one.min_height(high - if high > 50.0 { 16.0 } else { 12.0 }),
                };
                let one = one.margin_top(-5.0);
                typed.act = one.off(!act.ready).busy(self.busy).show(ui).clicked;
            }
            if here {
                ring(ui);
            }
            if self.wrong.is_some() {
                let foot =
                    block().inset(0.0, Len::Auto, 0.0, 0.0).height(4.0).fill(TOMATO).corners(Corners::round(2.0));
                foot.leaf(ui);
            }
        });
        if typed.act && own {
            *ui.memory::<bool>(eye) = !open;
            ui.focus_quietly(self.id);
            ui.again();
            typed.act = false;
        }
        typed
    }

    /// Flat, for it is no slab: it only shows what is there.
    fn eye(&self, ui: &mut Ui, id: Id, open: bool) -> bool {
        let fill = if open { CREAM.alpha(0.16) } else { Color::TRANSPARENT };
        let el = row().id(id).size(50.0, 50.0_f32.min(self.height - 4.0)).center().rigid().round(5.0).fill(fill);
        let el = el.clickable().opacity(if open { 1.0 } else { 0.75 });
        el.show(ui, |ui| kit::sym_on_picture(ui, symbols::EYE, 27.0)).clicked
    }
}
