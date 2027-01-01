//! The flat pictures of the pages, read and unpacked on a thread of their own. A page asks for one
//! by its name and shows nothing in its place until it is there.

use std::sync::mpsc::{Receiver, Sender, channel};

use aim_ui::Ui;
use aim_ui::prelude::ImageData;

pub struct Pictures {
    ask: Sender<String>,
    got: Receiver<(String, Option<ImageData>)>,
    /// Asked for and not here yet.
    waiting: usize,
}

fn load(name: &str) -> Option<ImageData> {
    let data = crate::files::read(&format!("pictures/{name}.webp")).and_then(|bytes| ImageData::decode(&bytes));
    data.inspect_err(|e| eprintln!("The picture {name}: {e}")).ok()
}

impl Default for Pictures {
    fn default() -> Pictures {
        let (ask, asked) = channel::<String>();
        let (give, got) = channel();
        // Without the thread there are no pictures, and the pages work without them.
        let _ = std::thread::Builder::new().name("pictures".into()).spawn(move || {
            for name in asked {
                let data = load(&name);
                if give.send((name, data)).is_err() {
                    return;
                }
            }
        });
        Pictures { ask, got, waiting: 0 }
    }
}

impl Pictures {
    /// Before the pages are built. `wait`: for all of them, for a picture of a page.
    pub fn deliver(&mut self, ui: &mut Ui, wait: bool) {
        while self.waiting > 0 {
            let next = if wait { self.got.recv().ok() } else { self.got.try_recv().ok() };
            let Some((name, data)) = next else { return };
            self.waiting -= 1;
            ui.res.images.set(&name, data);
        }
    }

    /// After they are built.
    pub fn collect(&mut self, ui: &mut Ui) {
        for name in ui.res.images.take_wanted() {
            if self.ask.send(name.to_owned()).is_ok() {
                self.waiting += 1;
            }
        }
    }

    pub fn waiting(&self) -> bool {
        self.waiting > 0
    }
}
