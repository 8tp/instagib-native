//! Three players on their blocks, with their name and number over their heads. `src/screens/Podium.tsx`,
//! and `src/juice/menu/PodiumShow.tsx`: how they show off.

use std::cell::Cell;

use aim_ui::prelude::*;
use ig_items::Loadout;

use crate::kit::{CREAM, LABEL, MID, tag};
use crate::portrait;

/// A little earlier and later in what they do: seconds from how they stand there.
const BEATS: [f32; 4] = [0.22, 0.44, -0.22, -0.44];
/// Which picture when; 0 is the one that always stands there.
const ORDER: [usize; 13] = [0, 1, 2, 1, 0, 3, 4, 3, 0, 1, 2, 1, 0];
/// Seconds each of them is there.
const FRAME: f64 = 0.085;

pub struct Podium {
    /// As they stand, and then the beats.
    pictures: [String; 1 + BEATS.len()],
    names: Vec<[String; 2]>,
    began: Cell<Option<f64>>,
}

/// Nobody on it.
impl Default for Podium {
    fn default() -> Podium {
        Podium::new([])
    }
}

impl Podium {
    /// Everybody's name, looks and number; more than three do not fit.
    pub fn new<'a>(all: impl IntoIterator<Item = (&'a str, &'a Loadout, String)>) -> Podium {
        let three: Vec<_> = all.into_iter().take(3).collect();
        let picture = |beat| match &three[..] {
            [] => portrait::BLOCKS.into(),
            some => portrait::podium(some.iter().map(|(name, looks, _)| (*name, *looks)), beat),
        };
        let pictures = std::array::from_fn(|i| picture(if i == 0 { 0.0 } else { BEATS[i - 1] }));
        let names = three.into_iter().map(|(name, _, big)| [name.into(), big]).collect();
        Podium { pictures, names, began: Cell::new(None) }
    }

    /// How many stand there.
    pub fn people(&self) -> usize {
        self.names.len()
    }

    /// Has the pictures made that showing off takes: for when there is nothing else to draw.
    pub fn prepare(&self, ui: &mut Ui) {
        for name in &self.pictures[1..] {
            ui.res.images.get(name);
        }
    }

    /// They do for a second what they can, once all of it is drawn.
    pub fn act(&self, now: f64) {
        let ready = self.pictures.iter().all(|name| portrait::tops(name).is_some());
        if ready && self.began.get().is_none() {
            self.began.set(Some(now));
        }
    }

    /// The picture there is at this moment.
    fn now(&self, now: f64) -> usize {
        let Some(began) = self.began.get() else { return 0 };
        ORDER.get(((now - began) / FRAME).max(0.0) as usize).copied().unwrap_or_else(|| {
            self.began.set(None);
            0
        })
    }

    /// `el`: where it stands, by its lower edge; it is as high as it is `wide`. `word`: on a step under it.
    pub fn show(&self, ui: &mut Ui, el: El, wide: f32, word: Option<&str>) {
        let which = self.now(ui.now());
        if self.began.get().is_some() {
            ui.keep_animating();
        }
        el.size(wide, wide).show(ui, |ui| {
            let picture = &self.pictures[which];
            ui.canvas(block().cover(), |p, size| {
                let id = p.res.images.get(picture);
                if p.res.images.state(id) == ImageState::Ready {
                    let (w, h) = p.res.images.size(id);
                    let high = size.x * h as f32 / w.max(1) as f32;
                    p.image(id, rect(0.0, size.y - high, size.x, high), Corners::SQUARE, 1.0);
                }
            });
            if let Some(word) = word.filter(|_| !self.names.is_empty()) {
                let edge = 0.046 * wide;
                let step = row().inset(edge, wide - 1.0, edge, Len::Auto).height(25.0).center();
                step.fill(Color::hex(0x5F447A)).show(ui, |ui| line(word, LABEL).color(CREAM).show(ui));
            }
            // Nobody's name stands over an empty block.
            let Some(tops) = portrait::tops(&self.pictures[0]) else { return };
            for (i, ([name, big], [x, y])) in self.names.iter().zip(tops).enumerate() {
                let room = wide * 0.273;
                let el = col().key(i).inset(x * wide - room / 2.0, Len::Auto, Len::Auto, y * wide + 5.0);
                el.width(room).align(Align::Center).show(ui, |ui| {
                    tag(ui, name, LABEL, CREAM, room);
                    tag(ui, big, MID, CREAM, room);
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::portrait::{Drawn, Portrait};

    #[test]
    fn they_show_off_once_everything_for_it_is_drawn_and_stand_again() {
        let looks = Loadout::default();
        let four = ["Ada", "Bo", "Cy", "Di"].map(|name| (name, &looks, "3".to_owned()));
        let podium = Podium::new(four);
        assert_eq!(podium.people(), 3);
        let Some((flat, Portrait::Podium { three, beat })) = Portrait::read(&podium.pictures[2]) else { panic!() };
        assert!(three.iter().all(Option::is_some) && beat == 0.44);
        assert!(crate::files::read(&format!("pictures/{flat}.webp")).is_ok());
        let tell = |name: &str| {
            let picture = ImageData::from_rgba(1, 1, vec![255; 4]);
            portrait::tell(name, Some(&Drawn { picture, size: [1.0, 0.8], tops: [[0.5; 2]; 3] }));
        };
        podium.pictures[..4].iter().for_each(|name| tell(name));
        podium.act(10.0);
        assert_eq!((podium.now(10.1), podium.began.get()), (0, None), "one is not drawn yet");
        tell(&podium.pictures[4]);
        podium.act(10.0);
        let seen: Vec<usize> = (0..13).map(|i| podium.now(10.0 + (f64::from(i) + 0.5) * FRAME)).collect();
        assert_eq!(seen, ORDER);
        podium.act(10.5);
        assert_eq!(podium.began.get(), Some(10.0), "not from the start while they are at it");
        assert_eq!((podium.now(11.2), podium.began.get()), (0, None));
        assert_eq!(Podium::default().pictures[3], portrait::BLOCKS);
    }
}
