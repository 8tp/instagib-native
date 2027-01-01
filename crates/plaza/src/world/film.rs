//! The film on the big screen: unpacked picture by picture on a thread of its own, as long as somebody is
//! here to see it. Everybody sees the same of it at the same time, for it goes by the clock.

use std::sync::mpsc::{Receiver, Sender, channel};

use ig_pack::{Pack, Part};
use serde::Deserialize;

/// What the thread is asked for instead of a picture.
const STILL: usize = usize::MAX;

#[derive(Debug, Deserialize)]
struct Head {
    /// Pictures a second.
    rate: f64,
    still: Part,
    frames: Vec<Part>,
}

/// As in its file: RGBA, rows from the top.
pub struct Picture {
    pub still: bool,
    pub size: [u32; 2],
    pub pixels: Vec<u8>,
}

struct Told {
    rate: f64,
    count: usize,
}

pub struct Film {
    ask: Sender<usize>,
    got: Receiver<Picture>,
    about: Receiver<Told>,
    told: Option<Told>,
    asked: usize,
    /// The first picture of it is there.
    pub runs: bool,
    still: bool,
}

fn unpacked(bytes: &[u8], still: bool) -> Result<Picture, String> {
    let image = image::load_from_memory(bytes).map_err(|e| format!("the film: {e}"))?.into_rgba8();
    Ok(Picture { still, size: [image.width(), image.height()], pixels: image.into_raw() })
}

fn work(
    read: ig_render::Reader,
    about: &Sender<Told>,
    asked: &Receiver<usize>,
    give: &Sender<Picture>,
) -> Result<(), String> {
    let film = Pack::<Head>::read(&read("plaza/film.pack")?).map_err(|e| format!("the film: {e}"))?;
    let head = &film.head;
    let ends = "nobody looks any more";
    about.send(Told { rate: head.rate, count: head.frames.len() }).map_err(|_| ends)?;
    while let Ok(mut which) = asked.recv() {
        // Only the last one counts, but for the still, which is asked for once.
        for next in asked.try_iter() {
            if which == STILL {
                give.send(unpacked(film.bytes(head.still), true)?).map_err(|_| ends)?;
            }
            which = next;
        }
        let part = if which == STILL { Some(&head.still) } else { head.frames.get(which) };
        if let Some(part) = part {
            give.send(unpacked(film.bytes(*part), which == STILL)?).map_err(|_| ends)?;
        }
    }
    Ok(())
}

impl Film {
    pub fn new(read: ig_render::Reader) -> Film {
        let (ask, asked) = channel();
        let (give, got) = channel();
        let (tell, about) = channel();
        // Without the thread the screen stays dark, and everything else goes on.
        let _ = std::thread::Builder::new().name("film".into()).spawn(move || {
            if let Err(e) = work(read, &tell, &asked, &give)
                && !e.starts_with("nobody")
            {
                eprintln!("{e}");
            }
        });
        // The thread answers once it has read the file.
        _ = ask.send(STILL);
        Film { ask, got, about, told: None, asked: STILL, runs: false, still: false }
    }

    /// Whoever had its pictures has forgotten them.
    pub fn forget(&mut self) {
        if self.still {
            _ = self.ask.send(STILL);
        }
        self.runs = false;
    }

    /// There is something to see on the screen.
    pub fn shown(&self) -> bool {
        self.still
    }

    /// Once a frame. `clock`: the server's, in milliseconds. `plays`: not calm, and not on a slow machine.
    /// The pictures that have come since, in their order.
    pub fn step(&mut self, clock: f64, plays: bool) -> impl Iterator<Item = Picture> {
        if self.told.is_none() {
            self.told = self.about.try_recv().ok();
        }
        if let Some(told) = self.told.as_ref().filter(|t| plays && t.count > 0) {
            let frame = (clock / 1000.0 * told.rate).rem_euclid(told.count as f64) as usize % told.count;
            if frame != self.asked {
                self.asked = frame;
                _ = self.ask.send(frame);
            }
        }
        let new: Vec<Picture> = self.got.try_iter().collect();
        self.still |= new.iter().any(|p| p.still);
        self.runs = plays && (self.runs || new.iter().any(|p| !p.still));
        new.into_iter()
    }
}
