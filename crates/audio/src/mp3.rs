//! Reads the recordings that were left as they are, as MP3.

use std::io::Cursor;

use nanomp3::{Channels, Reader};

use crate::clip::Clip;

/// No recording of ours is longer. A file that says so is none of ours.
const LONGEST: u64 = 48_000 * 60 * 5;

/// All of a file, as a clip. `round`: it is to go round without a seam.
pub(crate) fn clip(file: &[u8], round: bool) -> Option<Clip> {
    let mut reader = Reader::<_, f32>::new(Cursor::new(file)).ok()?;
    let stereo = reader.channels()? == Channels::Stereo;
    let rate = reader.sample_rate();
    let mut all = Vec::new();
    let mut part = [0.0f32; 4096];
    while let n @ 1.. = reader.read(&mut part).ok()? {
        all.extend_from_slice(&part[..n]);
        if all.len() as u64 > 2 * LONGEST {
            return None;
        }
    }
    let make = if round { Clip::round } else { Clip::from_floats };
    (!all.is_empty()).then(|| make(&all, stereo, rate))
}
