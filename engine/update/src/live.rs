//! What lies on our server, seen the way a player's app sees it. The release tool checks its work
//! with this.

use std::io;
use std::path::{Path, PathBuf};

use crate::fetch::{self, Gate};
use crate::trust::Trust;
pub use crate::web::Trouble;
use crate::web::{PATIENCE, Web};
use crate::{Channel, Package, Version, channel, unpack};

pub struct Live {
    web: Web,
    gate: Gate,
}

impl Live {
    pub fn new(trust: Trust, version: Version) -> Live {
        let gate = Gate::default();
        gate.set(true);
        Live { web: Web::new(trust, version), gate }
    }

    pub fn trust(&self) -> &Trust {
        self.web.trust()
    }

    /// The channel that is out, word for word and opened. `None`: nothing was ever released there.
    pub fn out(&self) -> Result<Option<(Vec<u8>, Channel)>, Trouble> {
        if !self.has("channel.json")? {
            return Ok(None);
        }
        let bytes = self.web.channel(PATIENCE)?;
        let channel = channel::open(&bytes, self.trust())?;
        Ok(Some((bytes, channel)))
    }

    pub fn has(&self, path: &str) -> Result<bool, Trouble> {
        self.web.has(path)
    }

    /// The whole package, a piece at a time, if it is the signed one.
    pub fn fetch(&self, package: &Package, folder: &Path) -> Result<PathBuf, Trouble> {
        fetch::fetch(&self.web, package, folder, &self.gate, &mut |_| {})
    }
}

/// Unpacks a package by the rules every app has for it, and names its files.
pub fn unpacked(package: &[u8], into: &Path) -> io::Result<Vec<String>> {
    unpack::unpack(package, into)
}
