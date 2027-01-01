//! What is released is a commit that everybody can look up, and nothing beside it.

use std::path::Path;
use std::process::Command;

use aim_update::channel::Notes;

use crate::{Failure, record};

#[derive(Clone, Debug)]
pub struct Head {
    /// As the packages are named after it.
    pub commit: String,
    pub version: String,
    pub notes: Notes,
}

/// The commit this checkout stands on, if all of it is on the main branch of `origin`.
pub fn head(checkout: &Path) -> Result<Head, Failure> {
    let git = |args: &[&str]| git(checkout, args);
    // The record is written by this tool, and gets its commit afterwards.
    let changes = git(&["status", "--porcelain", "--", ".", &format!(":(exclude){}", record::PLACE)])?;
    if !changes.is_empty() {
        return Err(format!("there are changes that no commit has:\n{changes}"));
    }
    git(&["fetch", "--quiet", "origin", "main"])?;
    let whole = git(&["rev-parse", "HEAD"])?;
    if git(&["merge-base", "--is-ancestor", &whole, "origin/main"]).is_err() {
        return Err(format!("{whole} is not on origin/main"));
    }
    let commit = git(&["rev-parse", "--short", "HEAD"])?;
    let version = version(&git(&["show", "HEAD:Cargo.toml"])?).ok_or("Cargo.toml names no version")?;
    let file = format!("docs/releases/{version}.json");
    let notes = git(&["show", &format!("HEAD:{file}")]).map_err(|_| format!("what is new belongs into {file}"))?;
    let notes: Notes = serde_json::from_str(&notes).map_err(|e| format!("{file}: {e}"))?;
    if notes.en.is_empty() {
        return Err(format!("{file} says nothing"));
    }
    Ok(Head { commit, version, notes })
}

/// The first one in the file, as the pack scripts read it.
fn version(manifest: &str) -> Option<String> {
    let line = manifest.lines().find_map(|l| l.strip_prefix("version = \""))?;
    line.split('"').next().map(Into::into)
}

fn git(checkout: &Path, args: &[&str]) -> Result<String, Failure> {
    let done = Command::new("git").arg("-C").arg(checkout).args(args).output().map_err(|e| format!("git: {e}"))?;
    if !done.status.success() {
        return Err(format!("git {}: {}", args[0], String::from_utf8_lossy(&done.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&done.stdout).trim_end().into())
}
