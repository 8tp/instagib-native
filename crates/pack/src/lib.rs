//! Reads what `tools/export` takes out of the web game: maps, the player's body and its motion, the
//! gun, and the studio they reflect.
//!
//! A file is "IGPK", a version, the lengths of a JSON head and of the numbers, the head, and the
//! numbers in one zlib stream. The head says where each list of numbers lies.

use std::fmt;

use serde::Deserialize;
use serde::de::DeserializeOwned;

mod kinds;

pub use kinds::*;

/// Where a list lies in the numbers.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Part {
    at: usize,
    bytes: usize,
}

#[derive(Debug)]
pub struct PackError(String);

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PackError {}

/// A file that was read: its head, and its numbers.
pub struct Pack<T> {
    pub head: T,
    /// Four bytes each, so that a list of floats can be looked at in place.
    numbers: Vec<u32>,
}

const VERSION: u32 = 1;

impl<T: DeserializeOwned> Pack<T> {
    pub fn read(file: &[u8]) -> Result<Pack<T>, PackError> {
        let fail = |what: &str| PackError(what.to_owned());
        let word = |at: usize| -> Option<u32> { Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?)) };
        if file.get(..4) != Some(b"IGPK") || word(4) != Some(VERSION) {
            return Err(fail("not a file of this version"));
        }
        let (json, size) = word(8).zip(word(12)).ok_or_else(|| fail("cut short"))?;
        let rest = &file[16..];
        let (json, body) = rest.split_at_checked(json as usize).ok_or_else(|| fail("cut short"))?;
        let head = serde_json::from_slice(json).map_err(|e| PackError(format!("its head: {e}")))?;
        let mut numbers = vec![0u32; (size as usize).div_ceil(4)];
        let out: &mut [u8] = bytemuck::cast_slice_mut(&mut numbers);
        let got = miniz_oxide::inflate::decompress_slice_iter_to_slice(out, std::iter::once(body), true, false)
            .map_err(|e| PackError(format!("its numbers: {e:?}")))?;
        if got != size as usize {
            return Err(fail("fewer numbers than it says"));
        }
        Ok(Pack { head, numbers })
    }

    pub fn bytes(&self, part: Part) -> &[u8] {
        &bytemuck::cast_slice(&self.numbers)[part.at..part.at + part.bytes]
    }

    pub fn floats(&self, part: Part) -> &[f32] {
        bytemuck::cast_slice(self.bytes(part))
    }

    pub fn shorts(&self, part: Part) -> &[i16] {
        bytemuck::cast_slice(self.bytes(part))
    }
}
