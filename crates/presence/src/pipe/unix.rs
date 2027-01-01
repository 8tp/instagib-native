use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{NAME, PIECE, millis};

pub struct Bell(UnixStream);
pub struct Alarm(UnixStream);

pub fn alarm() -> io::Result<(Bell, Alarm)> {
    let (bell, alarm) = UnixStream::pair()?;
    bell.set_nonblocking(true)?;
    alarm.set_nonblocking(true)?;
    Ok((Bell(bell), Alarm(alarm)))
}

impl Bell {
    pub fn ring(&self) {
        // Refused when it has rung thousands of times and nobody came: it still rings.
        let _ = (&self.0).write(&[1]);
    }
}

impl Alarm {
    /// Sleeps until the bell rings, the line has something to say or is gone, or `until`.
    pub fn wait(&self, line: Option<&Line>, until: Option<Instant>) {
        let watch = |s: &UnixStream| libc::pollfd { fd: s.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // A negative one is passed over.
        let nobody = libc::pollfd { fd: -1, events: 0, revents: 0 };
        poll([watch(&self.0), line.map_or(nobody, |l| watch(&l.0))], until);
        while (&self.0).read(&mut [0; 64]).is_ok_and(|n| n == 64) {}
    }
}

/// Woken early or not at all, the caller looks and waits again.
fn poll<const N: usize>(mut on: [libc::pollfd; N], until: Option<Instant>) {
    // SAFETY: the array is live and its length is given.
    unsafe { libc::poll(on.as_mut_ptr(), N as libc::nfds_t, millis(until)) };
}

pub struct Line(UnixStream);

impl Line {
    /// Only a socket of the same user counts: anybody may leave one in `/tmp`.
    pub fn open(path: &Path) -> io::Result<Line> {
        let there = std::fs::symlink_metadata(path)?;
        // SAFETY: a plain call that cannot fail.
        if !there.file_type().is_socket() || there.uid() != unsafe { libc::geteuid() } {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let line = UnixStream::connect(path)?;
        line.set_nonblocking(true)?;
        Ok(Line(line))
    }

    /// Adds what has come. 0 when nothing has.
    pub fn read(&mut self, into: &mut Vec<u8>) -> io::Result<usize> {
        let mut piece = [0; PIECE];
        match self.0.read(&mut piece) {
            Ok(0) => Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                into.extend_from_slice(&piece[..n]);
                Ok(n)
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => Ok(0),
            Err(e) => Err(e),
        }
    }

    /// An error when the other side has not made room for all of it in time.
    pub fn write(&mut self, mut bytes: &[u8], patience: Duration) -> io::Result<()> {
        let until = Instant::now() + patience;
        while !bytes.is_empty() {
            match self.0.write(bytes) {
                Ok(n) => bytes = &bytes[n..],
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    if Instant::now() >= until {
                        return Err(ErrorKind::TimedOut.into());
                    }
                    let room = libc::pollfd { fd: self.0.as_raw_fd(), events: libc::POLLOUT, revents: 0 };
                    poll([room], Some(until));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

/// Everywhere Discord may have its socket, the likeliest first.
pub fn places() -> Vec<PathBuf> {
    let named = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut roots: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].into_iter().filter_map(named).collect();
    if cfg!(target_os = "linux") {
        // SAFETY: a plain call that cannot fail.
        roots.push(format!("/run/user/{}", unsafe { libc::getuid() }).into());
    }
    roots.push("/tmp".into());
    let mut places = Vec::new();
    for folder in roots.iter().flat_map(|root| FOLDERS.iter().map(move |f| root.join(f))) {
        places.extend((0..10).map(|n| folder.join(format!("{NAME}{n}"))));
    }
    let mut seen = std::collections::HashSet::new();
    places.retain(|place| seen.insert(place.clone()));
    places
}

/// Flatpak and Snap keep Discord's socket further down.
#[cfg(target_os = "linux")]
const FOLDERS: [&str; 4] =
    ["", "app/com.discordapp.Discord", "snap.discord", ".flatpak/com.discordapp.Discord/xdg-run"];
#[cfg(not(target_os = "linux"))]
const FOLDERS: [&str; 1] = [""];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_does_not_read_is_not_waited_for() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let (mut line, start) = (Line(ours), Instant::now());
        let much = vec![7; 8 << 20];
        let why = line.write(&much, Duration::from_millis(80)).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::TimedOut);
        assert!((80..1000).contains(&start.elapsed().as_millis()), "{:?}", start.elapsed());
        drop(theirs);
        assert!(line.write(&much, Duration::from_millis(80)).is_err());
    }

    #[test]
    fn the_bell_wakes_and_does_not_ring_on() {
        let (bell, alarm) = alarm().unwrap();
        (0..100_000).for_each(|_| bell.ring());
        let start = Instant::now();
        alarm.wait(None, None);
        assert!(start.elapsed() < Duration::from_secs(1));
        alarm.wait(None, Some(Instant::now() + Duration::from_millis(40)));
        assert!(start.elapsed() >= Duration::from_millis(40), "it rang on");
    }

    #[test]
    fn places_are_known_and_come_once() {
        let places = places();
        assert!(places.contains(&PathBuf::from("/tmp/discord-ipc-0")));
        let mut once = places.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), places.len());
    }

    #[test]
    fn a_file_is_no_line() {
        assert!(Line::open(Path::new("/etc/hosts")).is_err());
        assert!(Line::open(Path::new("/nowhere/at/all")).is_err());
    }
}
