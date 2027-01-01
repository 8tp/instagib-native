use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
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

/// How long whoever holds a socket may think about a call.
const PATIENCE: Duration = Duration::from_millis(250);

/// `UnixStream::connect`, only that it does not wait for somebody who no longer takes calls.
fn dial(path: &Path, patience: Duration) -> io::Result<UnixStream> {
    // SAFETY: for this plain struct zeroes are a value.
    let mut to: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    let name = path.as_os_str().as_bytes();
    // The last byte stays 0.
    if name.len() >= to.sun_path.len() {
        return Err(ErrorKind::InvalidInput.into());
    }
    to.sun_family = libc::AF_UNIX as libc::sa_family_t;
    to.sun_path.iter_mut().zip(name).for_each(|(to, from)| *to = *from as libc::c_char);
    // SAFETY: plain calls. Nobody else has the new number yet, and the stream closes it.
    let line = unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0);
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        UnixStream::from_raw_fd(fd)
    };
    line.set_nonblocking(true)?;
    let size = std::mem::size_of_val(&to) as libc::socklen_t;
    // SAFETY: the address is live, and this is its size.
    if unsafe { libc::connect(line.as_raw_fd(), (&raw const to).cast(), size) } == 0 {
        return Ok(line);
    }
    let why = io::Error::last_os_error();
    if why.raw_os_error() != Some(libc::EINPROGRESS) {
        return Err(why);
    }
    let mut on = libc::pollfd { fd: line.as_raw_fd(), events: libc::POLLOUT, revents: 0 };
    let until = Some(Instant::now() + patience);
    // SAFETY: one live entry.
    if unsafe { libc::poll(&raw mut on, 1, millis(until)) } <= 0 {
        return Err(ErrorKind::TimedOut.into());
    }
    line.take_error()?.map_or(Ok(line), Err)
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
        dial(path, PATIENCE).map(Line)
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
    fn who_takes_no_more_calls_is_not_waited_for() {
        let place = PathBuf::from(format!("/tmp/ig-full-{}", std::process::id()));
        let _ = std::fs::remove_file(&place);
        let hung = std::os::unix::net::UnixListener::bind(&place).unwrap();
        // SAFETY: a plain call on a live socket: only one or two may wait now.
        unsafe { libc::listen(hung.as_raw_fd(), 1) };
        let start = Instant::now();
        let calls: Vec<Line> = (0..20).map_while(|_| Line::open(&place).ok()).collect();
        assert!((1..20).contains(&calls.len()), "{}", calls.len());
        assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
        std::fs::remove_file(&place).unwrap();
        let long = PathBuf::from(format!("/tmp/{}", "x".repeat(200)));
        assert_eq!(dial(&long, PATIENCE).unwrap_err().kind(), ErrorKind::InvalidInput);
    }

    #[test]
    fn a_file_is_no_line() {
        assert!(Line::open(Path::new("/etc/hosts")).is_err());
        assert!(Line::open(Path::new("/nowhere/at/all")).is_err());
    }
}
