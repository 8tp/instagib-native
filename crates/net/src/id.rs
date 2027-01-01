//! The server's name for a player. It comes with every snapshot, so it is a value and not a string.

use std::fmt;

use serde::{Deserialize, Deserializer, de::Error};

/// The server's are 32 letters long.
const MOST: usize = 47;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id {
    len: u8,
    bytes: [u8; MOST],
}

impl Id {
    /// None when it is too long to be one.
    pub fn new(name: &[u8]) -> Option<Id> {
        let mut bytes = [0; MOST];
        bytes.get_mut(..name.len())?.copy_from_slice(name);
        Some(Id { len: name.len() as u8, bytes })
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("?")
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Id, D::Error> {
        let name = std::borrow::Cow::<str>::deserialize(from)?;
        Id::new(name.as_bytes()).ok_or_else(|| D::Error::custom("an id that long"))
    }
}
