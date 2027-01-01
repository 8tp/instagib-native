//! Decoded pictures. Decoding is plain CPU work, meant for a worker thread.

use super::atlas::{Atlas, PAGE, SlotId, Spot};
use hashbrown::HashMap;

/// A decoded picture with its smaller copies, ready to hand to the UI thread.
#[derive(Clone)]
pub struct ImageData {
    /// Premultiplied RGBA, largest first, each half the size of the one before.
    levels: Vec<Level>,
}

#[derive(Clone)]
struct Level {
    w: u32,
    h: u32,
    texels: Vec<u8>,
}

impl ImageData {
    /// Decodes PNG, JPEG or WebP. Slow: call it on a worker.
    pub fn decode(bytes: &[u8]) -> Result<ImageData, String> {
        let img = image::load_from_memory(bytes)
            .map_err(|e| format!("image: {e}"))?
            .to_rgba8();
        let (w, h) = img.dimensions();
        Ok(ImageData::from_rgba(w, h, img.into_raw()))
    }

    /// Takes straight-alpha sRGB texels.
    pub fn from_rgba(w: u32, h: u32, texels: Vec<u8>) -> ImageData {
        let mut levels = ImageData::one_size(w, h, texels).levels;
        while let Some(last) = levels.last() {
            if last.w <= 8 || last.h <= 8 {
                break;
            }
            let next = halve(last);
            levels.push(next);
        }
        levels.retain(|l| l.w + 2 <= PAGE && l.h + 2 <= PAGE);
        ImageData { levels }
    }

    /// Decodes a picture to fill `w` by `h`, like CSS `object-fit: cover`, and keeps that size
    /// alone: for one that is always drawn as large as this. It is never made larger than it is.
    pub fn decode_to(bytes: &[u8], w: u32, h: u32) -> Result<ImageData, String> {
        let img = image::load_from_memory(bytes)
            .map_err(|e| format!("image: {e}"))?
            .to_rgba8();
        let (iw, ih) = img.dimensions();
        let k = (f64::from(iw) / f64::from(w)).min(f64::from(ih) / f64::from(h));
        let (cw, ch) = (
            (f64::from(w) * k).round() as u32,
            (f64::from(h) * k).round() as u32,
        );
        let cut =
            image::imageops::crop_imm(&img, (iw - cw.min(iw)) / 2, (ih - ch.min(ih)) / 2, cw, ch);
        let (w, h) = if k < 1.0 { (cw, ch) } else { (w, h) };
        let img = image::imageops::resize(&*cut, w, h, image::imageops::FilterType::Triangle);
        Ok(ImageData::one_size(w, h, img.into_raw()))
    }

    /// The same as `from_rgba` without the smaller copies, for a picture that is drawn at its size.
    pub fn one_size(w: u32, h: u32, mut texels: Vec<u8>) -> ImageData {
        for p in texels.as_chunks_mut::<4>().0 {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
        ImageData {
            levels: vec![Level { w, h, texels }],
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.levels.first().map_or((0, 0), |l| (l.w, l.h))
    }

    /// What it takes in memory, with its smaller copies.
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(|l| l.texels.len()).sum()
    }

    /// The smallest copy that is not smaller than the drawn size.
    fn level_for(&self, w: f32, h: f32) -> usize {
        let fits = |l: &Level| l.w as f32 >= w - 0.5 && l.h as f32 >= h - 0.5;
        self.levels.iter().rposition(fits).unwrap_or(0)
    }
}

fn halve(src: &Level) -> Level {
    let (w, h) = ((src.w / 2).max(1), (src.h / 2).max(1));
    let mut texels = Vec::with_capacity((w * h * 4) as usize);
    let at = |x: u32, y: u32, c: usize| {
        src.texels[((y.min(src.h - 1) * src.w + x.min(src.w - 1)) * 4) as usize + c] as u32
    };
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let sum = at(2 * x, 2 * y, c)
                    + at(2 * x + 1, 2 * y, c)
                    + at(2 * x, 2 * y + 1, c)
                    + at(2 * x + 1, 2 * y + 1, c);
                texels.push(((sum + 2) / 4) as u8);
            }
        }
    }
    Level { w, h, texels }
}

/// Of a picture that was let go of nothing is left, also where another one has its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageId {
    at: u32,
    age: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageState {
    Loading,
    Ready,
    Failed,
}

struct Entry {
    key: String,
    /// How many had this place before.
    age: u32,
    /// The turn it was last asked for in.
    used: u64,
    state: ImageState,
    data: Option<ImageData>,
    slots: Vec<Option<SlotId>>,
}

/// Pictures by key (a URL or a name). Unknown keys are queued for the app to load.
#[derive(Default)]
pub struct Images {
    by_key: HashMap<String, u32>,
    entries: Vec<Entry>,
    /// The places of those that were let go of.
    free: Vec<u32>,
    wanted: Vec<u32>,
    /// Counts the calls of `take_wanted`, one for each picture of the window.
    turn: u64,
    pub(crate) changed: bool,
}

impl Images {
    /// Finds a picture, asking the app for it the first time it is seen.
    pub fn get(&mut self, key: &str) -> ImageId {
        if let Some(&at) = self.by_key.get(key) {
            let entry = &mut self.entries[at as usize];
            entry.used = self.turn;
            return ImageId { at, age: entry.age };
        }
        let free = self.free.pop();
        let at = free.unwrap_or(self.entries.len() as u32);
        let age = free.map_or(0, |at| self.entries[at as usize].age + 1);
        let entry = Entry {
            key: key.to_owned(),
            age,
            used: self.turn,
            state: ImageState::Loading,
            data: None,
            slots: Vec::new(),
        };
        match free {
            Some(at) => self.entries[at as usize] = entry,
            None => self.entries.push(entry),
        }
        self.by_key.insert(key.to_owned(), at);
        self.wanted.push(at);
        ImageId { at, age }
    }

    fn entry(&self, id: ImageId) -> Option<&Entry> {
        let entry = self.entries.get(id.at as usize);
        entry.filter(|e| e.age == id.age)
    }

    /// The keys asked for since the last call. The app loads them on a worker.
    pub fn take_wanted(&mut self) -> impl Iterator<Item = &str> {
        self.turn += 1;
        let wanted = std::mem::take(&mut self.wanted);
        wanted
            .into_iter()
            .map(|i| self.entries[i as usize].key.as_str())
    }

    /// Delivers a loaded picture, or `None` when loading failed.
    pub fn set(&mut self, key: &str, data: Option<ImageData>) {
        let id = self.get(key);
        self.wanted.retain(|i| *i != id.at);
        let entry = &mut self.entries[id.at as usize];
        entry.state = if data.is_some() {
            ImageState::Ready
        } else {
            ImageState::Failed
        };
        entry.slots = vec![None; data.as_ref().map_or(0, |d| d.levels.len())];
        entry.data = data;
        self.changed = true;
    }

    /// Lets go of pictures whose key is one of `which`, until they take no more than `most` bytes: those
    /// that were not asked for the longest, and none of this turn or the last. Returns their keys.
    pub fn forget_oldest(&mut self, most: usize, which: impl Fn(&str) -> bool) -> Vec<String> {
        let all = self.by_key.values().map(|i| (self.entries[*i as usize].used, *i));
        let mut all: Vec<_> = all
            .filter(|(_, i)| which(&self.entries[*i as usize].key))
            .collect();
        all.sort_unstable();
        let bytes = |i: u32| {
            self.entries[i as usize]
                .data
                .as_ref()
                .map_or(0, ImageData::bytes)
        };
        let mut left: usize = all.iter().map(|(_, i)| bytes(*i)).sum();
        all.retain(|(used, i)| {
            let goes = left > most && used + 1 < self.turn;
            left -= if goes { bytes(*i) } else { 0 };
            goes
        });
        let forget = |(_, i): &(u64, u32)| {
            let entry = &mut self.entries[*i as usize];
            (entry.data, entry.state) = (None, ImageState::Loading);
            entry.slots.clear();
            self.free.push(*i);
            self.by_key.remove(&entry.key);
            std::mem::take(&mut entry.key)
        };
        all.iter().map(forget).collect()
    }

    /// Asks for a failed picture again.
    pub fn retry(&mut self, key: &str) {
        let id = self.get(key);
        let entry = &mut self.entries[id.at as usize];
        if entry.state == ImageState::Failed {
            entry.state = ImageState::Loading;
            self.wanted.push(id.at);
        }
    }

    pub fn state(&self, id: ImageId) -> ImageState {
        self.entry(id).map_or(ImageState::Loading, |e| e.state)
    }

    /// The picture itself, for another `Ui`.
    pub fn data(&self, id: ImageId) -> Option<&ImageData> {
        self.entry(id)?.data.as_ref()
    }

    pub fn size(&self, id: ImageId) -> (u32, u32) {
        self.data(id).map_or((0, 0), ImageData::size)
    }

    /// Every copy at once.
    pub(crate) fn pack(&mut self, id: ImageId, atlas: &mut Atlas) {
        for i in 0..self.entry(id).map_or(0, |e| e.slots.len()) {
            self.level(id, i, atlas);
        }
    }

    /// The packed copy that suits a drawn size in device pixels.
    pub(crate) fn spot(&mut self, id: ImageId, w: f32, h: f32, atlas: &mut Atlas) -> Option<Spot> {
        let level = self.data(id)?.level_for(w, h);
        self.level(id, level, atlas)
    }

    fn level(&mut self, id: ImageId, i: usize, atlas: &mut Atlas) -> Option<Spot> {
        let entry = self.entries.get_mut(id.at as usize)?;
        if entry.age != id.age {
            return None;
        }
        if let Some(spot) = entry.slots[i].and_then(|s| atlas.get(s)) {
            return Some(spot);
        }
        let level = entry.data.as_ref()?.levels.get(i)?;
        let slot = atlas.insert(level.w, level.h, &level.texels)?;
        entry.slots[i] = Some(slot);
        atlas.get(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_can_be_taken_along_once_it_is_there() {
        let mut images = Images::default();
        let id = images.get("face");
        assert!(images.data(id).is_none());
        images.set("face", Some(ImageData::from_rgba(2, 1, vec![255; 8])));
        assert_eq!(images.data(id).map(ImageData::size), Some((2, 1)));
        images.set("face", None);
        assert!(images.data(id).is_none(), "it failed");
    }

    #[test]
    fn those_nobody_looked_at_for_the_longest_go() {
        let mut images = Images::default();
        for key in ["b1", "a1", "a2", "a3"] {
            images.set(key, Some(ImageData::from_rgba(1, 1, vec![255; 4])));
            images.take_wanted().for_each(drop);
        }
        let first = images.get("a1");
        let ours = |key: &str| key.starts_with('a');
        assert!(images.forget_oldest(12, ours).is_empty());
        assert_eq!(images.forget_oldest(11, ours), ["a2"]);
        assert!(images.forget_oldest(1, ours).is_empty(), "the others are of the last turns");
        assert!(images.data(first).is_some());
        let again = images.get("a2");
        assert_eq!(images.state(again), ImageState::Loading);
        assert_eq!(images.take_wanted().collect::<Vec<_>>(), ["a2"]);
    }

    #[test]
    fn the_next_one_takes_the_place_and_not_the_name() {
        let mut images = Images::default();
        let mut last = None;
        for key in ["a", "b"].into_iter().cycle().take(50) {
            images.set(key, Some(ImageData::from_rgba(1, 1, vec![255; 4])));
            let id = images.get(key);
            assert!(images.data(id).is_some());
            let before = last.replace(id).map(|last| (images.state(last), images.size(last)));
            assert!(matches!(before, None | Some((ImageState::Loading, (0, 0)))));
            images.take_wanted().for_each(drop);
            images.take_wanted().for_each(drop);
            assert_eq!(images.forget_oldest(0, |_| true), [key]);
        }
        assert_eq!(images.entries.len(), 1);
    }
}
