//! Whoever takes a version whose updater is broken is out of reach for good. So a release needs the
//! word of `tools/try-release.sh`, one for each system: the version that is out has taken this one,
//! and this one has taken a later one.

use std::path::Path;

use aim_update::channel::Written;
use serde::Deserialize;

use crate::builds::{Build, SYSTEMS};
use crate::{Failure, told};

#[derive(Deserialize)]
struct Tried {
    /// What was tried.
    commit: String,
    /// The SHA-256 of the package that said who it is, on a system it is for.
    package: String,
    /// The build that took it. Before the first release there is none.
    from: Option<String>,
}

/// `tried-<system>.json` beside the packages, about this commit, these very files and the version that is
/// out. That one comes from our record: the server may give no answer, or a wrong one.
pub fn check(folder: &Path, commit: &str, builds: &[Build], out: Option<&Written>) -> Result<(), Failure> {
    for (system, ..) in SYSTEMS {
        let file = folder.join(format!("tried-{system}.json"));
        let bytes = std::fs::read(&file).map_err(|e| format!("{}. Run tools/try-release.sh", told(&file, e)))?;
        let tried: Tried = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        if tried.commit != commit {
            return Err(format!("{} is about {}, and this is {commit}", file.display(), tried.commit));
        }
        if !builds.iter().any(|b| b.package.system == system && b.package.sha256 == tried.package) {
            return Err(format!("{} is about another package than the one that lies here", file.display()));
        }
        let from = out.and_then(|c| c.packages.iter().find(|p| p.system == system)).map(|p| p.build.clone());
        if from.is_some() && tried.from != from {
            return Err(format!(
                "{}: it was taken by {}, and {} is out",
                file.display(),
                tried.from.as_deref().unwrap_or("no version"),
                from.as_deref().unwrap_or_default()
            ));
        }
    }
    Ok(())
}
