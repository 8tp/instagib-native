//! The pages with what is written and shown in the lot: signs over the cars, tags, names, sums, the board
//! at the gate, pictures of things. Painted with the pages' own brush whenever something on one is new, one
//! page a frame, and laid on a sheet the renderer takes them from.

use std::collections::HashMap;
use std::rc::Rc;

use aim_gpu::Gpu;
use aim_ui::prelude::*;
use aim_ui::{Options, Ui};
use ig_render::plaza::{PAGE, Plaza, Sheet};
use ig_shell::kit::{self, words};
use ig_shell::pictures::Pictures;

use super::boards::{self, Booth};
use super::gate::{self, Face};
use super::space::Cut;
use crate::pages::known::{INK, laid, size_of};

/// Pages: four booths on each of the first three, then the board at the gate, words, what was sold, and one
/// for each battle there can be at a time.
pub const BOOTHS: u8 = 0;
pub const GATE: u8 = 3;
const WORDS: u8 = 4;
pub const SOLD: u8 = 5;
pub const BATTLES: u8 = 6;
pub const MOST_BATTLES: usize = 4;
const PAGES: usize = BATTLES as usize + MOST_BATTLES;

/// Pixels of a page with words, and of a word on it.
const WORD: [f32; 2] = [256.0, 96.0];
const WORDS_ACROSS: usize = 4;
const WORDS_DOWN: usize = 5;
/// Pictures on a page, and how large they are.
pub const THINGS_ACROSS: usize = 5;
pub const THING: f32 = 204.0;
/// So much of its place the longer side of one takes, and of what [`Paper::thing`] cuts out of it.
const PART: f32 = 0.96;
pub const WHOLE: f32 = PART * THING / (THING - 4.0);
/// How wide words are for their height.
pub const LONG: f32 = WORD[0] / WORD[1];

/// What is to be seen in one place of a page.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Booth(Rc<Booth>),
    Face(Rc<Face>),
    /// One word with an edge around it, as large as fits.
    Word(Rc<str>, Color),
    /// A thing by its id, in the middle.
    Thing(Rc<str>),
}

#[derive(Clone, Debug)]
struct Cell {
    at: Rect,
    what: What,
    /// It is painted, with its picture.
    there: bool,
}

#[derive(Debug, Default)]
struct Page {
    size: [f32; 2],
    cells: Vec<Option<Cell>>,
    /// To be painted anew.
    new: bool,
    /// One of its pictures was not there yet.
    waits: bool,
}

pub struct Paper {
    ui: Ui,
    brush: Option<aim_ui::Renderer>,
    pictures: Pictures,
    pages: [Page; PAGES],
    /// Half as large on a slow machine.
    k: f32,
    /// The words there are, and when each was last asked for.
    words: HashMap<(Rc<str>, u32), (usize, u64)>,
    turn: u64,
    brought: bool,
}

impl Paper {
    pub fn new(fine: bool) -> Paper {
        Paper {
            ui: Ui::new(Options { system_fonts: false }),
            brush: None,
            pictures: Pictures::default(),
            pages: std::array::from_fn(|_| Page::default()),
            k: if fine { 1.0 } else { 0.5 },
            words: HashMap::new(),
            turn: 0,
            brought: false,
        }
    }

    /// The renderer is another one, or has forgotten them.
    pub fn forget(&mut self) {
        self.brush = None;
        self.pages.iter_mut().for_each(|p| p.new = !p.cells.is_empty());
    }

    /// Puts something in a place. Nothing happens if it is that already.
    pub fn put(&mut self, page: u8, cell: usize, at: Rect, size: [f32; 2], what: What) {
        let page = &mut self.pages[usize::from(page)];
        page.size = size;
        if page.cells.len() <= cell {
            page.cells.resize(cell + 1, None);
        }
        if page.cells[cell].as_ref().is_some_and(|c| c.what == what) {
            return;
        }
        page.cells[cell] = Some(Cell { at, what, there: false });
        page.new = true;
    }

    /// Where the nth thing of such a page is.
    pub fn thing_at(cell: usize) -> Rect {
        let (x, y) = (cell % THINGS_ACROSS, cell / THINGS_ACROSS);
        rect(x as f32 * THING, y as f32 * THING, THING, THING)
    }

    /// The picture of a thing, in the nth place of a page for those.
    pub fn thing(&mut self, page: u8, cell: usize, id: &Rc<str>) -> (Sheet, Cut) {
        let at = Paper::thing_at(cell);
        let size = [THING * THINGS_ACROSS as f32; 2];
        self.put(page, cell, at, size, What::Thing(id.clone()));
        (Sheet::Page(page), cut(at, size, 2.0))
    }

    /// Words in the place of a thing's picture.
    pub fn named(&mut self, page: u8, cell: usize, name: &Rc<str>, color: Color) -> (Sheet, Cut) {
        let at = Paper::thing_at(cell);
        let size = [THING * THINGS_ACROSS as f32; 2];
        let (w, h) = (THING * PART, THING * PART * WORD[1] / WORD[0]);
        let inside = rect(at.x + (THING - w) / 2.0, at.y + (THING - h) / 2.0, w, h);
        self.put(page, cell, inside, size, What::Word(name.clone(), color));
        (Sheet::Page(page), cut(at, size, 2.0))
    }

    /// All of the nth place of a page for things, as the cards take it: from the top left, and how much.
    pub fn whole(cell: usize) -> [f32; 4] {
        let (at, size) = (Paper::thing_at(cell), THING * THINGS_ACROSS as f32);
        [at.x / size, at.y / size, at.w / size, at.h / size]
    }

    /// What is in this place can be looked at.
    pub fn there(&self, page: u8, cell: usize) -> bool {
        self.pages[usize::from(page)].cells.get(cell).and_then(Option::as_ref).is_some_and(|c| c.there)
    }

    /// A word in a colour, 256 wide for 96 high.
    pub fn word(&mut self, text: &str, color: Color) -> (Sheet, Cut) {
        let size = [WORD[0] * WORDS_ACROSS as f32, WORD[1] * WORDS_DOWN as f32];
        let key: (Rc<str>, u32) = (text.into(), color.to_hex());
        let cell = match self.words.get_mut(&key) {
            Some((cell, used)) => {
                *used = self.turn;
                *cell
            }
            None => {
                // The one nobody has asked for the longest makes room.
                let cell = if self.words.len() < WORDS_ACROSS * WORDS_DOWN {
                    self.words.len()
                } else {
                    let old = self.words.iter().min_by_key(|(_, (_, used))| *used).map(|(k, v)| (k.clone(), v.0));
                    old.map_or(0, |(key, cell)| {
                        self.words.remove(&key);
                        cell
                    })
                };
                self.words.insert(key, (cell, self.turn));
                cell
            }
        };
        let (x, y) = (cell % WORDS_ACROSS, cell / WORDS_ACROSS);
        let at = rect(x as f32 * WORD[0], y as f32 * WORD[1], WORD[0], WORD[1]);
        self.put(WORDS, cell, at, size, What::Word(text.into(), color));
        (Sheet::Page(WORDS), cut(at, size, 0.5))
    }

    /// Once a frame, when everything is in its place.
    pub fn step(&mut self, gpu: &Gpu, plaza: &mut Plaza) {
        self.turn += 1;
        let before = self.pictures.waiting();
        self.pictures.deliver(&mut self.ui, false);
        if before && !self.pictures.waiting() {
            // All that were asked for have come.
            self.pages.iter_mut().for_each(|p| p.new |= p.waits);
        }
        if let Some(which) = self.pages.iter().position(|p| p.new) {
            self.paint(gpu, plaza, which);
            self.pictures.collect(&mut self.ui);
        }
    }

    /// Everything is as it should be.
    pub fn done(&self) -> bool {
        !self.pictures.waiting() && !self.pages.iter().any(|p| p.new)
    }

    fn paint(&mut self, gpu: &Gpu, plaza: &mut Plaza, which: usize) {
        if !std::mem::replace(&mut self.brought, true) {
            ig_shell::names::bring(&mut self.ui.res.text);
        }
        let Paper { ui, brush, pages, k, .. } = self;
        let (page, k) = (&mut pages[which], *k);
        page.new = false;
        let size = page.size.map(|v| (v * k).ceil() as u32);
        ui.set_window(size[0], size[1], 1.0);
        ui.invalidate();
        // Twice: what is written for the first time is measured first.
        for _ in 0..2 {
            ui.frame(0.0, |ui| {
                ui.canvas(block().cover(), |p, _| {
                    for cell in page.cells.iter_mut().flatten() {
                        cell.there = !draw(p, cell, k);
                    }
                });
            });
        }
        page.waits = page.cells.iter().flatten().any(|c| !c.there);
        let brush = brush.get_or_insert_with(|| aim_ui::Renderer::new(&gpu.device, PAGE));
        plaza.paint(
            gpu,
            (which as u8, size),
            &mut (brush, ui),
            |(brush, ui), encoder| brush.prepare(&gpu.device, &gpu.queue, encoder, ui),
            |(brush, _), pass| brush.render(pass),
        );
    }
}

/// A little inside of each picture, so that its neighbour never shows at the edge.
pub fn cut(at: Rect, size: [f32; 2], edge: f32) -> Cut {
    [(at.x + edge) / size[0], (at.y + edge) / size[1], (at.x + at.w - edge) / size[0], (at.y + at.h - edge) / size[1]]
}

/// True: a picture is missing.
fn draw(p: &mut Painter, cell: &Cell, k: f32) -> bool {
    let at = rect(cell.at.x * k, cell.at.y * k, cell.at.w * k, cell.at.h * k);
    let mut waits = false;
    p.clipped(at, Corners::SQUARE, |p| match &cell.what {
        What::Booth(booth) => waits = boards::paint(p, booth, at.origin(), k),
        What::Face(face) => gate::paint(p, face, at, k),
        What::Word(text, color) => word(p, text, *color, at),
        What::Thing(id) => waits = thing(p, id, at, PART),
    });
    waits
}

/// A picture by its name. True: it is missing, and still on its way.
pub fn picture(p: &mut Painter, name: &str, at: Rect) -> bool {
    let picture = p.res.images.get(name);
    let state = p.res.images.state(picture);
    if state == ImageState::Ready {
        p.image(picture, at, Corners::SQUARE, 1.0);
    }
    state == ImageState::Loading
}

/// The picture of a thing, in the middle and as large as fits into so much of a box.
fn thing(p: &mut Painter, id: &str, at: Rect, part: f32) -> bool {
    let (w, h) = (at.w * part, at.h * part);
    let high = h.min(w / size_of(id).map_or(1.0, |s| s.2));
    picture(p, &format!("items/{id}"), laid(id, (w, h), at.x + at.w / 2.0, at.y + (at.h + high) / 2.0))
}

/// One word in the middle, with a dark edge: `write` of `battle-show.ts`.
fn word(p: &mut Painter, text: &str, color: Color, at: Rect) {
    let one = at.h / WORD[1];
    let mut style = TextStyle { weight: 700.0, tabular: false, ..words(78.0 * one).line_height(1.0) };
    let most = at.w * 236.0 / WORD[0];
    let (mut id, mut size);
    loop {
        id = p.res.text.shape(&[(text, style)]);
        size = p.res.text.measure(id, f32::INFINITY, 1);
        if size.x <= most || style.size <= 20.0 * one {
            break;
        }
        style.size -= 6.0 * one;
    }
    let middle = at.y + at.h / 2.0 + 4.0 * one;
    let to = rect(at.x + (at.w - size.x) / 2.0, middle - size.y / 2.0, size.x, size.y);
    let edge = Shadow { spread: 7.5 * one, ..Shadow::glow(0.0, INK) };
    p.text_shadow(id, to, 0.0, 1, edge);
    p.shaped_text(id, to, 0.0, 1, &[color]);
}

/// Words of at most this width, set smaller if they have to be. Where: their left edge, or so much of their
/// width further right; the height of their middle, and how far they hang below it, in parts of their
/// size. Gives how wide they are.
pub fn written(p: &mut Painter, text: &str, style: TextStyle, at: [f32; 3], most: f32, side: f32, ink: Color) -> f32 {
    let mut style = TextStyle { tabular: false, ..style.line_height(1.0) };
    let mut id = p.res.text.shape(&[(text, style)]);
    let mut size = p.res.text.measure(id, f32::INFINITY, 1);
    if size.x > most {
        style.size *= most / size.x;
        id = p.res.text.shape(&[(text, style)]);
        size = p.res.text.measure(id, f32::INFINITY, 1);
    }
    let [x, y, low] = at;
    let to = rect(x - size.x * side, y + low * style.size - size.y / 2.0, size.x, size.y);
    p.shaped_text(id, to, 0.0, 1, &[ink]);
    size.x
}

pub fn big(size: f32) -> TextStyle {
    kit::big(size)
}
