//! Where the assets are.

use std::path::{Path, PathBuf};

/// Beside the program, or in the source tree when it runs from there.
pub fn assets() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("assets")));
    match beside {
        Some(dir) if dir.is_dir() => dir,
        _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
    }
}

pub fn read(name: &str) -> Result<Vec<u8>, String> {
    let path = assets().join(name);
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}
