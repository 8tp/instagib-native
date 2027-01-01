//! A package becomes a folder. Its bytes are the ones we signed by now, and still nothing in it
//! can reach outside of that folder or lie there under a name that some system reads otherwise.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{self, Cursor, Read};
use std::path::Path;

use crate::disk;

const MOST_FILES: usize = 200;
const MOST_BYTES: u64 = 1 << 30;
const MOST_DEPTH: usize = 8;

/// Unpacks a zip or a tar.gz into `into`, which must not be there yet, without the one folder
/// everything in it lies in. Returns the files, named from there.
pub fn unpack(package: &[u8], into: &Path) -> io::Result<Vec<String>> {
    std::fs::create_dir(into)?;
    let mut place = Place { into, top: None, names: HashMap::new(), files: Vec::new(), left: MOST_BYTES };
    if package.starts_with(b"PK") {
        zip(package, &mut place)?
    } else {
        tar(package, &mut place)?
    }
    place.sync()?;
    Ok(place.files)
}

fn odd(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("the package: {why}"))
}

struct Place<'a> {
    into: &'a Path,
    top: Option<String>,
    /// Each name in small letters, as it was written first, and whether it is a file.
    names: HashMap<String, (String, bool)>,
    files: Vec<String>,
    left: u64,
}

impl Place<'_> {
    /// The name without the folder around everything. `None`: it is that folder.
    fn inside<'n>(&mut self, name: &'n str) -> io::Result<Option<&'n str>> {
        let name = name.strip_suffix('/').unwrap_or(name);
        if !stays_inside(name) {
            return Err(odd("a strange name"));
        }
        let (top, rest) = name.split_once('/').map_or((name, None), |(top, rest)| (top, Some(rest)));
        if self.top.get_or_insert_with(|| top.into()) != top {
            return Err(odd("more than one folder"));
        }
        Ok(rest)
    }

    /// Two names that some system takes for one are none, whichever of them is a folder.
    fn note(&mut self, name: &str, is_file: bool) -> io::Result<()> {
        for (end, _) in name.match_indices('/').chain([(name.len(), "")]) {
            let (part, whole) = (&name[..end], end == name.len());
            let new = (part.to_string(), whole && is_file);
            if let Some(before) = self.names.get(&part.to_ascii_lowercase()) {
                if *before != new || new.1 {
                    return Err(odd("two names for one file"));
                }
                continue;
            }
            self.names.insert(part.to_ascii_lowercase(), new);
        }
        if self.names.len() > MOST_FILES { Err(odd("too many files")) } else { Ok(()) }
    }

    fn folder(&mut self, name: &str) -> io::Result<()> {
        let Some(name) = self.inside(name)? else { return Ok(()) };
        self.note(name, false)?;
        std::fs::create_dir_all(self.into.join(name))
    }

    fn file(&mut self, name: &str, runs: bool, from: &mut dyn Read) -> io::Result<()> {
        let name = self.inside(name)?.ok_or_else(|| odd("a file around everything"))?;
        self.note(name, true)?;
        let path = self.into.join(name);
        std::fs::create_dir_all(path.parent().ok_or_else(|| odd("a file nowhere"))?)?;
        let mut file = with_rights(OpenOptions::new().write(true).create_new(true), runs).open(path)?;
        let done = io::copy(&mut from.take(self.left + 1), &mut file)?;
        self.left = self.left.checked_sub(done).ok_or_else(|| odd("too large"))?;
        self.files.push(name.into());
        file.sync_all()
    }

    fn sync(&self) -> io::Result<()> {
        let folders = self.names.values().filter(|(_, is_file)| !is_file);
        folders.map(|(name, _)| self.into.join(name)).try_for_each(|p| disk::sync_folder(&p))?;
        disk::sync_folder(self.into)
    }
}

/// Whether this path, from the folder everything lies in, stays in there on every system.
pub fn stays_inside(path: &str) -> bool {
    path.split('/').count() <= MOST_DEPTH && path.split('/').all(is_plain)
}

/// Letters, digits and little else: no way up, no drive, no second stream, and no name Windows
/// keeps for itself. A space only between two others: Windows drops it from an end, also from the
/// one before a dot when it looks whether it keeps the name.
fn is_plain(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let numbered = |of: &str| stem.strip_prefix(of).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    let kept = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT");
    let plain = name.split(' ').all(|w| {
        !w.is_empty() && !w.starts_with('.') && w.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    });
    (1..=120).contains(&name.len()) && plain && !kept && !name.starts_with('.') && !name.ends_with('.')
}

#[cfg(unix)]
fn with_rights(options: &mut OpenOptions, runs: bool) -> &mut OpenOptions {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(if runs { 0o755 } else { 0o644 })
}

#[cfg(not(unix))]
fn with_rights(options: &mut OpenOptions, _: bool) -> &mut OpenOptions {
    options
}

fn zip(package: &[u8], place: &mut Place) -> io::Result<()> {
    let mut all = zip::ZipArchive::new(Cursor::new(package)).map_err(io::Error::other)?;
    if all.len() > MOST_FILES {
        return Err(odd("too many files"));
    }
    for i in 0..all.len() {
        let mut one = all.by_index(i).map_err(io::Error::other)?;
        let name = one.name().to_string();
        let mode = one.unix_mode().unwrap_or(0);
        match mode & 0o170_000 {
            0o040_000 | 0 if one.is_dir() => place.folder(&name)?,
            0o100_000 | 0 if !one.is_dir() => place.file(&name, mode & 0o100 != 0, &mut one)?,
            _ => return Err(odd("neither a file nor a folder")),
        }
    }
    Ok(())
}

/// As `tools/pack-linux.sh` writes it: files and folders with short names, and nothing else.
fn tar(package: &[u8], place: &mut Place) -> io::Result<()> {
    let mut from = flate2::read::GzDecoder::new(package);
    let mut head = [0; 512];
    loop {
        from.read_exact(&mut head)?;
        if head.iter().all(|&b| b == 0) {
            // It is read to the end, where the check of the whole lies.
            return io::copy(&mut from.take(1 << 20), &mut io::sink()).map(drop);
        }
        let sum: u32 = head.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { 32 } else { b.into() }).sum();
        if number(&head[148..156])? != u64::from(sum) {
            return Err(odd("a damaged head"));
        }
        let (mode, size) = (number(&head[100..108])?, number(&head[124..136])?);
        let (name, before) = (text(&head[..100])?, text(&head[345..500])?);
        let name = if before.is_empty() { name.into() } else { format!("{before}/{name}") };
        match head[156] {
            b'5' if size == 0 => place.folder(&name)?,
            b'0' | 0 if !name.ends_with('/') => {
                let mut file = (&mut from).take(size);
                place.file(&name, mode & 0o100 != 0, &mut file)?;
                if file.limit() > 0 {
                    return Err(odd("it breaks off"));
                }
                io::copy(&mut (&mut from).take(size.wrapping_neg() % 512), &mut io::sink())?;
            }
            _ => return Err(odd("neither a file nor a folder")),
        }
    }
}

fn text(field: &[u8]) -> io::Result<&str> {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    std::str::from_utf8(&field[..end]).map_err(|_| odd("a strange name"))
}

fn number(field: &[u8]) -> io::Result<u64> {
    let digits = text(field)?.trim_matches(' ');
    u64::from_str_radix(digits, 8).map_err(|_| odd("a strange number"))
}

#[cfg(test)]
mod tests;
