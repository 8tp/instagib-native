//! Whoever takes a version whose updater is broken is out of reach for good. So a release needs the
//! word of `tools/try-release.sh`, one for each system: the version that is out has taken this one,
//! and this one has taken a later one.

use std::path::Path;

use aim_update::channel::Written;
use serde::Deserialize;

use crate::builds::SYSTEMS;
use crate::{Failure, told};

#[derive(Deserialize)]
struct Tried {
    /// What was tried.
    commit: String,
    /// The build that took it. Before the first release there is none.
    from: Option<String>,
}

/// `tried-<system>.json` beside the packages, about this commit and the version that is out. That
/// one comes from our record: the server may give no answer, or a wrong one.
pub fn check(folder: &Path, commit: &str, out: Option<&Written>) -> Result<(), Failure> {
    for (system, ..) in SYSTEMS {
        let file = folder.join(format!("tried-{system}.json"));
        let bytes = std::fs::read(&file).map_err(|e| format!("{}. Run tools/try-release.sh", told(&file, e)))?;
        let tried: Tried = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        if tried.commit != commit {
            return Err(format!("{} is about {}, and this is {commit}", file.display(), tried.commit));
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
