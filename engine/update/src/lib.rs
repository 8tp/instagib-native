//! New versions of the app. docs/RELEASES.md has the whole way.
//!
//! One small file on our server, the channel, says which version is out. It is signed with a key
//! that is on one computer of ours, and the app carries the public half: a stolen server can hold
//! an update back, and no more. A package counts when it has the size and the SHA-256 the channel
//! names, however it got here.
//!
//! All of it happens on one thread below all others, and only while the player is in the menus.

#[cfg(all(feature = "trial", not(debug_assertions)))]
compile_error!("a release trusts the keys of the release and nothing else: build it without `trial`");

pub mod channel;
mod disk;
mod documents;
mod fetch;
mod helper;
pub mod hex;
mod home;
mod journal;
mod known;
mod life;
pub mod live;
mod memory;
pub mod names;
mod offer;
mod process;
mod proof;
pub mod removal;
#[cfg(windows)]
mod rights;
mod swap;
#[cfg(any(test, feature = "trial"))]
pub mod testing;
pub mod trust;
mod unpack;
mod updater;
mod version;
mod web;

use std::path::PathBuf;

pub use channel::{Channel, Notes, Package};
pub use helper::called;
pub use home::this_program;
pub use life::Life;
pub use updater::{Facts, Stage, Updater};
pub use version::Version;

/// What this program is, and whose folder it works with.
#[derive(Clone, Debug)]
pub struct App {
    pub version: Version,
    /// The commit it was built from.
    pub build: String,
    pub system: &'static str,
    pub trust: trust::Trust,
    pub player: PathBuf,
    /// Files in there that a later version may write in another way.
    pub documents: &'static [&'static str],
}

impl App {
    fn updates(&self) -> PathBuf {
        self.player.join("updates")
    }

    /// The lock an app holds as long as it runs with this folder.
    fn running(&self) -> PathBuf {
        self.player.join("running")
    }

    fn build(&self) -> journal::Build {
        journal::Build::new(self.version, &self.build)
    }

    fn me(&self, memory: &memory::Memory) -> offer::Me {
        offer::Me { version: self.version, system: self.system, id: memory.id().into() }
    }
}

/// Where a test may cut the power.
#[cfg(feature = "trial")]
fn step(name: &str) {
    if std::env::var("AIM_TRIAL_DIE").is_ok_and(|n| n == name) {
        std::process::exit(99);
    }
}

#[cfg(not(feature = "trial"))]
fn step(_: &str) {}

/// How the channel calls the system this app was built for.
pub const SYSTEM: &str = match (cfg!(windows), cfg!(target_os = "macos"), cfg!(target_arch = "aarch64")) {
    (true, _, false) => "windows-x64",
    (_, true, true) => "macos-arm64",
    (false, false, false) => "linux-x64",
    _ => "no-package",
};
