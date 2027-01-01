//! Stable names for nodes, so state survives from one frame to the next.

use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::panic::Location;

/// Names one node. Equal ids in two frames mean the same node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id(pub(crate) u64);

impl Hash for Id {
    fn hash<H: Hasher>(&self, h: &mut H) {
        h.write_u64(self.0);
    }
}

impl Id {
    pub(crate) const ROOT: Id = Id(0x9E37_79B9_7F4A_7C15);

    /// An id that does not depend on where the node is, for shared elements.
    pub fn global(key: impl Hash) -> Id {
        Id::ROOT.child(key)
    }
    pub fn child(self, key: impl Hash) -> Id {
        let mut h = Mixer(self.0);
        key.hash(&mut h);
        Id(h.finish())
    }
    pub(crate) fn at(self, place: &'static Location<'static>) -> Id {
        // One call site is one address for the life of the process.
        Id(mix(self.0 ^ (std::ptr::from_ref(place) as usize as u64)))
    }
    pub(crate) fn nth(self, n: u32) -> Id {
        if n == 0 {
            self
        } else {
            Id(mix(self.0 ^ (n as u64) << 32))
        }
    }
}

fn mix(v: u64) -> u64 {
    let v = (v ^ (v >> 32)).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    let v = (v ^ (v >> 32)).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    v ^ (v >> 32)
}

struct Mixer(u64);

impl Hasher for Mixer {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut b = [0u8; 8];
            b[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(b) ^ (chunk.len() as u64) << 56);
        }
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = mix(self.0.rotate_left(5) ^ v);
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64);
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }
}

/// Ids are already well mixed, so the map can use them as they are.
#[derive(Default)]
pub(crate) struct PassThrough(u64);

impl Hasher for PassThrough {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        debug_assert!(false, "only ids go through this hasher");
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = v;
    }
}

pub(crate) type IdMap<V> = hashbrown::HashMap<Id, V, BuildHasherDefault<PassThrough>>;
