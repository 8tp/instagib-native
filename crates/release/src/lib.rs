//! What a release needs before it may go out. docs/RELEASES.md has the whole way.
// The rights on the key's file are checked the way of Unix.
#![cfg(unix)]

pub mod builds;
pub mod commit;
pub mod desk;
#[cfg(target_os = "macos")]
pub mod enclave;
pub mod installer;
pub mod keys;
pub mod outside;
pub mod parcel;
pub mod publish;
pub mod record;
pub mod seal;
pub mod tried;

use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Told to a person, who can do something about it.
pub type Failure = String;

fn told(path: &Path, why: io::Error) -> Failure {
    format!("{}: {why}", path.display())
}

/// A folder of our own that is gone when we are.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Result<Scratch, Failure> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("aim-release-{name}-{}-{count}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&path).map_err(|e| told(&path, e))?;
        Ok(Scratch(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
