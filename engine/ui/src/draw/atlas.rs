//! Packs small bitmaps into the pages of one array texture.

use etagere::{AllocId, AtlasAllocator, size2};

/// Side of a page in texels. Every page has the same size.
pub const PAGE: u32 = 2048;
const MAX_PAGES: usize = 6;
/// Entries not drawn for this many seconds may be replaced.
const IDLE_SECONDS: f64 = 5.0;
/// What DirectX wants of a texture's rows in a buffer, and of the first of them.
const ROW_ALIGN: usize = 256;
const START_ALIGN: usize = 512;

/// A handle to a packed bitmap. It goes stale when the bitmap is evicted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotId {
    index: u32,
    generation: u32,
}

/// Where a bitmap sits: page, then x, y, width and height in texels.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot {
    pub page: u32,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

struct Slot {
    spot: Spot,
    alloc: AllocId,
    generation: u32,
    live: bool,
    last_used: f64,
}

/// Bytes waiting to be copied to the GPU.
pub struct Upload {
    pub page: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub start: usize,
    /// Bytes from one row to the next.
    pub pitch: usize,
}

pub struct Atlas {
    bytes_per_texel: usize,
    pages: Vec<AtlasAllocator>,
    slots: Vec<Slot>,
    free: Vec<u32>,
    pub now: f64,
    /// Nothing drawn at or after this time may be evicted: it can still be on screen.
    pub keep_since: f64,
    pub uploads: Vec<Upload>,
    /// The bitmaps of `uploads`, laid out so that a GPU can copy each from one buffer.
    pub bytes: Vec<u8>,
    /// Bitmaps dropped because every page was full.
    pub dropped: u64,
}

impl Atlas {
    pub fn new(bytes_per_texel: usize) -> Atlas {
        Atlas {
            bytes_per_texel,
            pages: Vec::new(),
            slots: Vec::new(),
            free: Vec::new(),
            now: 0.0,
            keep_since: 0.0,
            uploads: Vec::new(),
            bytes: Vec::new(),
            dropped: 0,
        }
    }

    pub fn page_count(&self) -> u32 {
        self.pages.len().max(1) as u32
    }

    /// Looks up a bitmap and marks it as drawn now. `None` means it was evicted.
    pub fn get(&mut self, id: SlotId) -> Option<Spot> {
        let slot = &mut self.slots[id.index as usize];
        if slot.generation != id.generation {
            return None;
        }
        slot.last_used = self.now;
        Some(slot.spot)
    }

    /// Packs a tightly stored bitmap. A one-texel empty border keeps neighbours apart.
    pub fn insert(&mut self, w: u32, h: u32, texels: &[u8]) -> Option<SlotId> {
        debug_assert_eq!(texels.len(), w as usize * h as usize * self.bytes_per_texel);
        if w + 2 > PAGE || h + 2 > PAGE {
            self.dropped += 1;
            return None;
        }
        let Some((page, alloc, x, y)) = self.allocate(w + 2, h + 2) else {
            self.dropped += 1;
            return None;
        };
        let spot = Spot {
            page,
            x: x as u16 + 1,
            y: y as u16 + 1,
            w: w as u16,
            h: h as u16,
        };
        self.queue_upload(page, x, y, w, h, texels);
        Some(self.store(spot, alloc))
    }

    fn allocate(&mut self, w: u32, h: u32) -> Option<(u32, AllocId, u32, u32)> {
        if let Some(found) = self.try_pages(w, h) {
            return Some(found);
        }
        if !self.pages.is_empty()
            && self.evict_before(self.now - IDLE_SECONDS)
            && let Some(found) = self.try_pages(w, h)
        {
            return Some(found);
        }
        if self.pages.len() == MAX_PAGES {
            // Somebody looks through large pictures quickly: what left the screen can go now.
            return if self.evict_before(self.keep_since) {
                self.try_pages(w, h)
            } else {
                None
            };
        }
        self.pages
            .push(AtlasAllocator::new(size2(PAGE as i32, PAGE as i32)));
        self.try_pages(w, h)
    }

    fn try_pages(&mut self, w: u32, h: u32) -> Option<(u32, AllocId, u32, u32)> {
        for (i, page) in self.pages.iter_mut().enumerate() {
            if let Some(a) = page.allocate(size2(w as i32, h as i32)) {
                return Some((
                    i as u32,
                    a.id,
                    a.rectangle.min.x as u32,
                    a.rectangle.min.y as u32,
                ));
            }
        }
        None
    }

    /// Drops what was last drawn before `limit` and cannot be on screen any more.
    fn evict_before(&mut self, limit: f64) -> bool {
        let limit = limit.min(self.keep_since);
        let mut any = false;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.live && slot.last_used < limit {
                slot.live = false;
                slot.generation += 1;
                self.pages[slot.spot.page as usize].deallocate(slot.alloc);
                self.free.push(i as u32);
                any = true;
            }
        }
        any
    }

    fn store(&mut self, spot: Spot, alloc: AllocId) -> SlotId {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            *slot = Slot {
                spot,
                alloc,
                generation: slot.generation,
                live: true,
                last_used: self.now,
            };
            return SlotId {
                index,
                generation: slot.generation,
            };
        }
        self.slots.push(Slot {
            spot,
            alloc,
            generation: 0,
            live: true,
            last_used: self.now,
        });
        SlotId {
            index: self.slots.len() as u32 - 1,
            generation: 0,
        }
    }

    fn queue_upload(&mut self, page: u32, x: u32, y: u32, w: u32, h: u32, texels: &[u8]) {
        let start = self.bytes.len();
        let row = ((w + 2) as usize * self.bytes_per_texel).next_multiple_of(ROW_ALIGN);
        self.bytes.resize(
            (start + row * (h + 2) as usize).next_multiple_of(START_ALIGN),
            0,
        );
        let src_row = w as usize * self.bytes_per_texel;
        for r in 0..h as usize {
            let at = start + row * (r + 1) + self.bytes_per_texel;
            self.bytes[at..at + src_row].copy_from_slice(&texels[r * src_row..(r + 1) * src_row]);
        }
        self.uploads.push(Upload {
            page,
            x,
            y,
            w: w + 2,
            h: h + 2,
            start,
            pitch: row,
        });
    }

    /// Forgets everything, for a new GPU device.
    pub fn clear(&mut self) {
        self.pages.clear();
        self.uploads.clear();
        self.bytes.clear();
        self.free.clear();
        for (i, slot) in self.slots.iter_mut().enumerate() {
            slot.live = false;
            slot.generation += 1;
            self.free.push(i as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_entries_make_room_and_their_handles_go_stale() {
        let mut a = Atlas::new(1);
        let big = vec![255u8; 1000 * 1000];
        let first = a.insert(1000, 1000, &big).expect("fits");
        a.now = 100.0;
        a.keep_since = 100.0;
        for _ in 0..4 {
            a.insert(1000, 1000, &big).expect("fits");
        }
        assert!(
            a.get(first).is_none(),
            "the idle bitmap should have been replaced"
        );
        assert_eq!(a.page_count(), 1);
    }

    #[test]
    fn a_full_atlas_drops_what_just_left_the_screen_and_nothing_on_it() {
        let mut a = Atlas::new(1);
        let big = vec![1u8; 2000 * 2000];
        let ids: Vec<_> = (0..MAX_PAGES)
            .map(|_| a.insert(2000, 2000, &big).expect("fits"))
            .collect();
        (a.now, a.keep_since) = (1.0, 0.5);
        assert!(a.get(ids[0]).is_some());
        let new = a.insert(2000, 2000, &big).expect("the others make room");
        assert!(a.get(ids[0]).is_some() && a.get(ids[1]).is_none() && a.get(new).is_some());
        (a.now, a.keep_since) = (1.2, 0.5);
        for _ in 0..MAX_PAGES - 2 {
            assert!(a.insert(2000, 2000, &big).is_some());
        }
        assert!(
            a.insert(2000, 2000, &big).is_none(),
            "everything is on screen"
        );
    }

    #[test]
    fn a_new_page_opens_when_everything_is_in_use() {
        let mut a = Atlas::new(1);
        let big = vec![1u8; 1000 * 1000];
        let ids: Vec<_> = (0..6)
            .map(|_| a.insert(1000, 1000, &big).expect("fits"))
            .collect();
        assert_eq!(a.page_count(), 2);
        assert!(ids.iter().all(|id| a.get(*id).is_some()));
    }
}
