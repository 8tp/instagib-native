//! The flat pictures of the pages, read and unpacked on a thread of their own. A page asks for one
//! by its name and shows nothing in its place until it is there. Those of [`portrait`](crate::portrait)
//! the game draws itself: [`Pictures::to_draw`] says which, and [`Pictures::drawn`] takes them.

use std::sync::mpsc::{Receiver, Sender, channel};

use aim_ui::Ui;
use aim_ui::prelude::ImageData;

use crate::portrait::{self, Drawn, Portrait};

/// So many bytes of those that were drawn are kept, and whoever was not looked at for the longest goes.
/// A page full of heads takes about 5 MB, and a podium that moves 18.
const KEPT: usize = 64 << 20;

pub struct Pictures {
    /// What it is asked for as, and the file.
    ask: Sender<(String, String)>,
    got: Receiver<(String, Option<ImageData>)>,
    /// Asked for and not here yet.
    waiting: usize,
    to_draw: Vec<String>,
}

fn load(name: &str) -> Option<ImageData> {
    let data = crate::files::read(&format!("pictures/{name}.webp")).and_then(|bytes| ImageData::decode(&bytes));
    data.inspect_err(|e| eprintln!("The picture {name}: {e}")).ok()
}

impl Default for Pictures {
    fn default() -> Pictures {
        let (ask, asked) = channel::<(String, String)>();
        let (give, got) = channel();
        // Without the thread there are no pictures, and the pages work without them.
        let _ = std::thread::Builder::new().name("pictures".into()).spawn(move || {
            for (name, file) in asked {
                let data = load(&file);
                if give.send((name, data)).is_err() {
                    return;
                }
            }
        });
        Pictures { ask, got, waiting: 0, to_draw: Vec::new() }
    }
}

impl Pictures {
    /// Before the pages are built. `wait`: for all of them, for a picture of a page.
    pub fn deliver(&mut self, ui: &mut Ui, wait: bool) {
        while self.waiting > 0 {
            let next = if wait { self.got.recv().ok() } else { self.got.try_recv().ok() };
            let Some((name, data)) = next else { return };
            self.waiting -= 1;
            // What stands in for one that was drawn meanwhile comes too late.
            if portrait::part(&name).is_none() {
                ui.res.images.set(&name, data);
            }
        }
    }

    /// After they are built.
    pub fn collect(&mut self, ui: &mut Ui) {
        for name in ui.res.images.take_wanted() {
            let file = match Portrait::read(name) {
                Some((flat, _)) => {
                    self.to_draw.push(name.to_owned());
                    flat
                }
                None => name,
            };
            if self.ask.send((name.to_owned(), file.to_owned())).is_ok() {
                self.waiting += 1;
            }
        }
    }

    /// What the game has to draw, in the order it was asked for: [`Portrait::read`] says what it is. Each
    /// name comes once.
    pub fn to_draw(&mut self) -> std::vec::Drain<'_, String> {
        self.to_draw.drain(..)
    }

    /// One of those. It takes the place of its stand-in.
    pub fn drawn(&mut self, ui: &mut Ui, name: &str, drawn: Drawn) {
        portrait::tell(name, Some(&drawn));
        ui.res.images.set(name, Some(drawn.picture));
        for old in ui.res.images.forget_oldest(KEPT, Portrait::is) {
            portrait::tell(&old, None);
        }
    }

    pub fn waiting(&self) -> bool {
        self.waiting > 0
    }
}
