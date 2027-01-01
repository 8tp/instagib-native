//! Where the assets are.

use std::path::{Path, PathBuf};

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

pub fn read(name: &str) -> Result<Vec<u8>, String> {
    let path = assets().join(name);
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}
