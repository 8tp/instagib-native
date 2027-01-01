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

/// The one place new versions come from, and the owner's (docs/RELEASES.md). Nobody asks as long as there are no
/// keys.
pub const ORIGIN: &str = "https://dl.instagib.win";
pub const FOLDER: &str = "app";
/// What the channel must say it is: one of ours for somebody else is none for this app.
pub const CHANNEL: &str = "public";

/// The public halves of the release key and, after it, of its spare, each with its kind: a channel of
/// a later one ends the earlier ones for good (docs/RELEASES.md).
///
/// Without any a program never looks for a new version, and `aim-release` and the tools that pack refuse to make a
/// release of it.
pub const KEYS: &[&str] = &[
    "p256:0458e0098840e9af59497a69ad4e586da3c76317bd3e518018c609027295c3b81e6f23852bd99042c0f8584d6e96db18407780f5dff9cb3cbdc3a51ab56bee4739",
    "ed25519:01ed331ccebf7fdd8c4390f57005c4ce2409b49225bb7a860a0ba2c9d0a4e56a",
];

/// Every list that was ever in an app players have, the first one first. When `KEYS` changes, the new
/// one is added below and the old ones stay. It says which key ended which, also of those that this app
/// does not trust any more: two copies of different age may share what they know of the server.
pub const EVER: &[&[&str]] = &[&[
    "p256:0458e0098840e9af59497a69ad4e586da3c76317bd3e518018c609027295c3b81e6f23852bd99042c0f8584d6e96db18407780f5dff9cb3cbdc3a51ab56bee4739",
    "ed25519:01ed331ccebf7fdd8c4390f57005c4ce2409b49225bb7a860a0ba2c9d0a4e56a",
]];
