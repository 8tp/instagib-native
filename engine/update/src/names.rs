//! All that two programs with this crate do not have in common. The rest is the same to the letter in
//! aimperion-native and instagib-native, so that what one of them learns can be copied to the other.

/// The program inside a package, and so inside the folder it was unpacked to.
pub const PROGRAM: &str = if cfg!(windows) {
    "Instagib Arena.exe"
} else if cfg!(target_os = "macos") {
    "Contents/MacOS/Instagib Arena"
} else {
    "instagib-arena"
};
/// In every package beside the program, whose folder is known by it.
pub const LICENCES: &str = "Licences.txt";

/// What a package for Linux ever had beside the program and that file. See `removal::beside`.
pub const LINUX: &[&str] = &[LICENCES, "instagib-arena.desktop", "instagib-arena.png"];

/// In the app's folder while a new version is made ready.
pub const STAGING: &str = ".instagib-update";

/// How a version speaks of itself: to the one before it, to our server, and in its messages.
pub const SAYS: &str = "instagib";

/// Told to a version whose way back has just failed.
pub const STAYS: &str = "INSTAGIB_STAYS";

/// Signed in front of the payload, so that nothing else ever signed with this key passes for one.
/// `crates/release/signer/main.swift` has the same line.
pub const PURPOSE: &[u8] = b"instagib update channel 1\n";

/// The one place new versions come from. Nothing lies there yet, and nobody asks as long as there are
/// no keys: whose server it is, the owner says with the first release (docs/RELEASES.md).
pub const ORIGIN: &str = "https://dl.instagib.win";
pub const FOLDER: &str = "app";
/// What the channel must say it is: one of ours for somebody else is none for this app.
pub const CHANNEL: &str = "public";

/// The public halves of the release key and, after it, of its spare, each with its kind: a channel of
/// a later one ends the earlier ones for good (docs/RELEASES.md).
///
/// Empty: no key was made yet. Such a program never looks for a new version, and `aim-release` and the
/// tools that pack refuse to make a release of it.
pub const KEYS: &[&str] = &[];

/// Every list that was ever in an app players have, the first one first. When `KEYS` changes, the new
/// one is added below and the old ones stay. It says which key ended which, also of those that this app
/// does not trust any more: two copies of different age may share what they know of the server.
pub const EVER: &[&[&str]] = &[];
