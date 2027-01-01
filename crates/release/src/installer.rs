//! Looks into the installers. Nobody's app ever checks one, so what we sign is compared here with
//! the package beside it, which is opened the way the app will.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;

use aim_update::hex;
use lzma_rust2::LzmaReader;
use sha2::{Digest, Sha256};

use crate::{Failure, Scratch, told};

/// The files of an app by their names, each with its SHA-256.
pub type Files = BTreeMap<String, String>;

/// What a disk image has in it. Only a Mac can open one.
pub type OpenImage = fn(&Path) -> Result<Files, Failure>;

pub fn mark(bytes: &[u8]) -> String {
    hex::write(&Sha256::digest(bytes))
}

pub fn files(folder: &Path) -> Result<Files, Failure> {
    let mut all = Files::new();
    walk(folder, "", &mut all)?;
    Ok(all)
}

fn walk(folder: &Path, before: &str, all: &mut Files) -> Result<(), Failure> {
    for entry in fs::read_dir(folder).map_err(|e| told(folder, e))? {
        let entry = entry.map_err(|e| told(folder, e))?;
        let (path, name) = (entry.path(), format!("{before}{}", entry.file_name().to_string_lossy()));
        let kind = entry.file_type().map_err(|e| told(&path, e))?;
        if kind.is_dir() {
            walk(&path, &format!("{name}/"), all)?;
        } else if kind.is_file() {
            all.insert(name, mark(&fs::read(&path).map_err(|e| told(&path, e))?));
        } else {
            return Err(format!("{} is a link", path.display()));
        }
    }
    Ok(())
}

/// Every file of the package is in the setup program, byte for byte.
pub fn check_setup(setup: &[u8], package: &Files) -> Result<(), Failure> {
    let inside: Vec<String> = pieces(setup)?.iter().map(|piece| mark(piece)).collect();
    match package.iter().find(|(_, sha256)| !inside.contains(sha256)) {
        Some((name, _)) => Err(format!("its {name} is not the one in the package")),
        None => Ok(()),
    }
}

/// How NSIS marks where its own data begins, always at a multiple of 512.
const MARK: &[u8] = b"\xef\xbe\xad\xdeNullsoftInst";
/// Flags, the mark, and two lengths.
const HEAD: usize = 28;
const MOST: u64 = 1 << 30;

/// What `SetCompressor /SOLID lzma` packs: five bytes for the packer, then one stream in which each
/// piece has its length before it.
fn pieces(setup: &[u8]) -> Result<Vec<Vec<u8>>, Failure> {
    let wrong = |what: &str| format!("no setup program of ours: {what}");
    let at = (0..setup.len()).step_by(512).find(|at| setup[*at..].get(4..20) == Some(MARK));
    let data = at.and_then(|at| setup.get(at + HEAD..)).ok_or_else(|| wrong("it carries nothing"))?;
    let ([props, a, b, c, d], stream) = data.split_first_chunk().ok_or_else(|| wrong("it is cut off"))?;
    let words = u32::from_le_bytes([*a, *b, *c, *d]);
    let reader =
        LzmaReader::new_with_props(stream, u64::MAX, *props, words, None).map_err(|e| wrong(&e.to_string()))?;
    let mut all = Vec::new();
    reader.take(MOST).read_to_end(&mut all).map_err(|e| wrong(&e.to_string()))?;
    let (mut pieces, mut rest) = (Vec::new(), all.as_slice());
    while let Some((length, after)) = rest.split_first_chunk() {
        let length = u32::from_le_bytes(*length) as usize;
        let (piece, after) = after.split_at_checked(length).ok_or_else(|| wrong("a piece is cut off"))?;
        pieces.push(piece.to_vec());
        rest = after;
    }
    Ok(pieces)
}

/// The app in the image is the one in the package, and the image has no other program to open.
pub fn check_image(inside: &Files, package: &Files) -> Result<(), Failure> {
    let names = package.keys().chain(inside.keys());
    match names.into_iter().find(|name| package.get(*name) != inside.get(*name)) {
        Some(name) => Err(format!("its {name} is not the one in the package")),
        None => Ok(()),
    }
}

const APP: &str = "Instagib Arena.app";

/// Opens it where nobody sees it.
pub fn open_image(image: &Path) -> Result<Files, Failure> {
    let scratch = Scratch::new("image")?;
    let place = scratch.0.join("at");
    fs::create_dir(&place).map_err(|e| told(&place, e))?;
    hdiutil(&["attach", "-quiet", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint"], &[&place, image])?;
    let files = beside(&place).and_then(|()| files(&place.join(APP)));
    // It can be busy for a moment, when the system looks through it.
    let closed =
        hdiutil(&["detach", "-quiet"], &[&place]).or_else(|_| hdiutil(&["detach", "-quiet", "-force"], &[&place]));
    files.and_then(|files| closed.map(|()| files))
}

/// Whoever opens the image sees the app and the way to Applications, and there is nothing else.
fn beside(image: &Path) -> Result<(), Failure> {
    for entry in fs::read_dir(image).map_err(|e| told(image, e))? {
        let entry = entry.map_err(|e| told(image, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_way = || fs::read_link(entry.path()).is_ok_and(|to| to == Path::new("/Applications"));
        if !(name == APP || name.starts_with('.') || name == "Applications" && is_way()) {
            return Err(format!("it has {name} in it"));
        }
    }
    Ok(())
}

fn hdiutil(words: &[&str], paths: &[&Path]) -> Result<(), Failure> {
    let done = Command::new("hdiutil").args(words).args(paths).output().map_err(|e| format!("hdiutil: {e}"))?;
    if done.status.success() {
        Ok(())
    } else {
        Err(format!("hdiutil: {}", String::from_utf8_lossy(&done.stderr).trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_no_setup_program_is_none() {
        for bytes in [&b"MZ"[..], &[0; 2000], &[&[0; 4], MARK].concat(), &[&[0; 4], MARK, &[7; 60]].concat()] {
            assert!(pieces(bytes).unwrap_err().starts_with("no setup program of ours"));
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_image_is_opened_and_closed_again() {
        let made = |name: &str, more: Option<&str>| {
            let scratch = Scratch::new(name).unwrap();
            let from = scratch.0.join("from");
            let put = |name: &str, text: &str| {
                let place = from.join(name);
                fs::create_dir_all(place.parent().unwrap()).unwrap();
                fs::write(place, text).unwrap();
            };
            put("Instagib Arena.app/Contents/MacOS/Instagib Arena", "a program");
            more.into_iter().for_each(|name| put(name, "another"));
            let image = scratch.0.join("x.dmg");
            hdiutil(&["create", "-quiet", "-srcfolder"], &[&from, &image]).unwrap();
            (open_image(&image), scratch)
        };
        let whole = made("whole", None).0.unwrap();
        assert_eq!(whole, Files::from([("Contents/MacOS/Instagib Arena".into(), mark(b"a program"))]));
        assert_eq!(made("more", Some("Instagib 2.app/x")).0.unwrap_err(), "it has Instagib 2.app in it");
    }
}
