//! Where the assets are: inside a program for players, beside a program of Steam's, and in the source
//! tree for everybody who builds it.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Every file by its name from `assets` on, in the order of the names.
pub type Inside = &'static [(&'static str, &'static [u8])];

static INSIDE: OnceLock<Inside> = OnceLock::new();

/// Said once at the start by a program that has them in itself. No folder counts from then on.
pub fn inside(files: Inside) {
    let _ = INSIDE.set(files);
}

/// The source tree's own. A program for players (`INSTAGIB_PACKED` while it is built) has them beside it,
/// and does not say where it was built.
const SOURCE: Option<&str> = match option_env!("INSTAGIB_PACKED") {
    Some(_) => None,
    None => Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")),
};

/// Beside the program, or in the source tree when it runs from there.
pub fn assets() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("assets")));
    match (beside, SOURCE) {
        (Some(dir), Some(source)) if !dir.is_dir() => Path::new(source).into(),
        (Some(dir), _) => dir,
        (None, source) => source.unwrap_or("assets").into(),
    }
}

/// This program has its assets in itself.
pub fn is_packed() -> bool {
    INSIDE.get().is_some()
}

/// One of those.
pub fn packed(name: &str) -> Option<&'static [u8]> {
    let files = INSIDE.get()?;
    files.binary_search_by(|(file, _)| (*file).cmp(name)).ok().map(|at| files[at].1)
}

pub fn read(name: &str) -> Result<Vec<u8>, String> {
    if let Some(files) = INSIDE.get() {
        let at = files.binary_search_by(|(file, _)| (*file).cmp(name));
        return at.map(|at| files[at].1.to_vec()).map_err(|_| format!("{name}: not in this program"));
    }
    let path = assets().join(name);
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}
