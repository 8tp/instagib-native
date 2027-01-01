//! What a commit is handed out as, as the pack scripts leave it in one folder: a package for each
//! system, which the app updates itself with, and an installer where people expect one.

use std::fs;
use std::path::{Path, PathBuf};

use aim_update::channel::WrittenPackage;
use aim_update::names::{LICENCES, LINUX};
use aim_update::{live, removal};

use crate::installer::{self, Files, OpenImage, mark};
use crate::{Failure, Scratch, told};

/// What an app on a Mac is none without: its list, its seal, and whose work is in it.
const BUNDLE: &[&str] =
    &["Contents/Info.plist", "Contents/_CodeSignature/CodeResources", "Contents/Resources/Licences.txt"];

/// Each system, how its package ends, where the program in it is and what has to be there besides: without
/// it the game would not know its own folder, and never change again.
pub const SYSTEMS: [(&str, &str, &str, &[&str]); 3] = [
    ("windows-x64", "zip", "Instagib Arena.exe", &[LICENCES]),
    ("macos-arm64", "zip", "Contents/MacOS/Instagib Arena", BUNDLE),
    ("linux-x64", "tar.gz", "instagib-arena", LINUX),
];

/// For the download page: the app looks for its own system only. Each with how its file ends.
const SETUP: (&str, &str) = ("windows-x64-setup", "exe");
const IMAGE: (&str, &str) = ("macos-arm64-image", "dmg");

/// Whether this is for the download page, and no app ever opens it.
pub fn is_installer(system: &str) -> bool {
    [SETUP.0, IMAGE.0].contains(&system)
}

const TRIAL: &str = "AIM_TRIAL";

#[derive(Clone, Debug)]
pub struct Build {
    pub file: PathBuf,
    pub package: WrittenPackage,
}

/// All of them or none, each package opened the way the app will open it. `marks` are in every program:
/// whose word it takes, and where it looks. One without them would be out of reach for good.
pub fn find(
    folder: &Path,
    version: &str,
    commit: &str,
    marks: &[&str],
    open_image: OpenImage,
) -> Result<Vec<Build>, Failure> {
    let [windows, mac, linux] = SYSTEMS.map(|system| one(folder, version, commit, system, marks));
    let ((windows, in_windows), (mac, in_mac), (linux, _)) = (windows?, mac?, linux?);
    let named = |file: &Path, why: Failure| format!("{}: {why}", file.display());
    let (setup, bytes) = read(folder, version, commit, SETUP.0, SETUP.1)?;
    installer::check_setup(&bytes, &in_windows).map_err(|why| named(&setup.file, why))?;
    let (image, _) = read(folder, version, commit, IMAGE.0, IMAGE.1)?;
    let inside = open_image(&image.file).map_err(|why| named(&image.file, why))?;
    installer::check_image(&inside, &in_mac).map_err(|why| named(&image.file, why))?;
    Ok(vec![windows, mac, linux, setup, image])
}

fn read(folder: &Path, version: &str, commit: &str, system: &str, end: &str) -> Result<(Build, Vec<u8>), Failure> {
    let name = format!("Instagib-Arena-{version}-{commit}-{system}.{end}");
    let file = folder.join(&name);
    let bytes = fs::read(&file).map_err(|e| told(&file, e))?;
    let package = WrittenPackage {
        system: system.into(),
        path: format!("{version}-{commit}/{name}"),
        size: bytes.len() as u64,
        sha256: mark(&bytes),
        build: commit.into(),
    };
    Ok((Build { file, package }, bytes))
}

fn one(
    folder: &Path,
    version: &str,
    commit: &str,
    (system, end, program, beside): (&str, &str, &str, &[&str]),
    marks: &[&str],
) -> Result<(Build, Files), Failure> {
    let (build, bytes) = read(folder, version, commit, system, end)?;
    let (file, name) = (&build.file, build.package.path.rsplit('/').next().unwrap_or_default());
    let scratch = Scratch::new("look")?;
    let inside = scratch.0.join("app");
    let files = live::unpacked(&bytes, &inside).map_err(|e| told(file, e))?;
    if let Some(missing) = [program].iter().chain(beside).find(|wanted| !files.iter().any(|f| f == *wanted)) {
        return Err(format!("{name} has no {missing} in it"));
    }
    // What it does not know, the app would leave behind when it is removed.
    let known =
        |file: &&String| **file == program || removal::beside(system).contains(&file.split('/').next().unwrap());
    if let Some(file) = files.iter().find(|file| !known(file)) {
        return Err(format!("{name} has {file} in it, and aim_update::removal does not know it"));
    }
    // The app says this of itself when it is asked, and nobody takes one that says otherwise.
    let program = fs::read(inside.join(program)).map_err(|e| told(file, e))?;
    let has = |text: &str| program.windows(text.len()).any(|w| w == text.as_bytes());
    if !has(commit) {
        return Err(format!("the program in {name} was not built from {commit}"));
    }
    // The name of the variable a trial build takes its keys and its server from.
    if has(TRIAL) {
        return Err(format!("the program in {name} is a trial build"));
    }
    if !marks.iter().all(|mark| has(mark)) {
        return Err(format!("the program in {name} has other keys, or looks for updates somewhere else"));
    }
    Ok((build, installer::files(&inside)?))
}
