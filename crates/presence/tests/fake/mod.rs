//! A Discord of our own under another name: a socket in the temp folder, or a Windows pipe.
//! Nothing here blocks, so a test that waits in vain says what for.
#![allow(dead_code)]

use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ig_presence::frame::{self, Frame};
use serde_json::{Value, json};

/// Long, as the machine may be busy.
const PATIENCE: Duration = Duration::from_secs(20);

pub fn path(name: &str) -> PathBuf {
    let name = format!("ig-presence-test-{}-{name}", std::process::id());
    if cfg!(windows) { format!(r"\\.\pipe\{name}").into() } else { std::env::temp_dir().join(name) }
}

pub struct Fake {
    listener: system::Listener,
}

impl Fake {
    pub fn at(path: PathBuf) -> Fake {
        Fake { listener: system::Listener::at(path) }
    }

    pub fn call(&mut self) -> Peer {
        self.call_within(PATIENCE).expect("nobody called")
    }

    pub fn call_within(&mut self, patience: Duration) -> Option<Peer> {
        let end = until(patience, || self.listener.accept())?;
        Some(Peer { end, heard: Vec::new() })
    }

    /// The whole welcome: what Discord does when all is well.
    pub fn welcome(&mut self) -> Peer {
        let mut peer = self.call();
        let hello = peer.frame();
        assert_eq!(hello.op, frame::HANDSHAKE);
        peer.ready();
        peer.subscribed();
        peer
    }
}

pub struct Peer {
    end: system::End,
    heard: Vec<u8>,
}

#[derive(Debug, PartialEq)]
pub enum Heard {
    Frame(Frame),
    Nothing,
    Gone,
}

impl Peer {
    pub fn listen(&mut self, patience: Duration) -> Heard {
        let heard = until(patience, || {
            if let Some(frame) = Frame::take(&mut self.heard).expect("a clean frame") {
                return Some(Heard::Frame(frame));
            }
            let mut piece = [0; 4096];
            match self.end.read(&mut piece) {
                Ok(0) => return Some(Heard::Gone),
                Ok(n) => self.heard.extend_from_slice(&piece[..n]),
                Err(e) if empty(&e) => {}
                Err(_) => return Some(Heard::Gone),
            }
            None
        });
        heard.unwrap_or(Heard::Nothing)
    }

    pub fn frame(&mut self) -> Frame {
        match self.listen(PATIENCE) {
            Heard::Frame(frame) => frame,
            other => panic!("a frame should come, and not: {other:?}"),
        }
    }

    /// The next status, after checking what is around it.
    pub fn status(&mut self) -> Value {
        let frame = self.frame();
        let mut body: Value = serde_json::from_slice(&frame.body).unwrap();
        assert_eq!((frame.op, &body["cmd"]), (frame::FRAME, &json!("SET_ACTIVITY")));
        assert_eq!(body["args"]["pid"], std::process::id());
        assert!(body["nonce"].as_str().is_some_and(|n| !n.is_empty()));
        assert_eq!(body.as_object().unwrap().len(), 3, "{body}");
        body["args"]["activity"].take()
    }

    /// What comes right after the handshake: both of the things it wants to hear of.
    pub fn subscribed(&mut self) {
        for what in ["ACTIVITY_JOIN", "ACTIVITY_JOIN_REQUEST"] {
            let body = self.command("SUBSCRIBE");
            assert_eq!(body["evt"], what);
        }
    }

    /// The next frame, which has to be this command.
    pub fn command(&mut self, name: &str) -> Value {
        let frame = self.frame();
        let body: Value = serde_json::from_slice(&frame.body).unwrap();
        assert_eq!((frame.op, &body["cmd"]), (frame::FRAME, &json!(name)));
        assert!(body["nonce"].as_str().is_some_and(|n| !n.is_empty()));
        body
    }

    pub fn details(&mut self) -> String {
        self.status()["details"].as_str().unwrap_or("nothing").into()
    }

    pub fn gone(&mut self) {
        assert_eq!(self.listen(PATIENCE), Heard::Gone);
    }

    pub fn ready(&mut self) {
        let user = json!({"id": "1", "username": "nobody"});
        self.say(frame::FRAME, json!({"cmd": "DISPATCH", "evt": "READY", "data": {"v": 1, "user": user}}));
    }

    pub fn say(&mut self, op: u32, body: Value) {
        self.send(&Frame::json(op, &body).bytes());
    }

    pub fn send(&mut self, mut bytes: &[u8]) {
        let sent = until(PATIENCE, || {
            match self.end.write(bytes) {
                Ok(n) => bytes = &bytes[n..],
                Err(e) if empty(&e) => {}
                // They may hang up on what we say.
                Err(_) => return Some(()),
            }
            bytes.is_empty().then_some(())
        });
        sent.expect("nobody reads");
    }
}

pub fn until<T>(patience: Duration, mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + patience;
    loop {
        if let Some(found) = look() {
            return Some(found);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Nothing there yet, or no room yet.
fn empty(e: &std::io::Error) -> bool {
    matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

#[cfg(unix)]
mod system {
    use super::*;
    use std::os::unix::net::{UnixListener, UnixStream};

    pub type End = UnixStream;
    pub struct Listener(UnixListener, PathBuf);

    impl Listener {
        pub fn at(path: PathBuf) -> Listener {
            let _ = std::fs::remove_file(&path);
            let listener = UnixListener::bind(&path).unwrap();
            listener.set_nonblocking(true).unwrap();
            Listener(listener, path)
        }

        pub fn accept(&mut self) -> Option<End> {
            let (end, _) = self.0.accept().ok()?;
            end.set_nonblocking(true).unwrap();
            Some(end)
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.1);
        }
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::fs::File;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use windows_sys::Win32::Foundation::{ERROR_NO_DATA, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_NOWAIT, PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES,
        PeekNamedPipe,
    };

    pub struct End(File);

    impl Read for End {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            let (pipe, none, mut there) = (self.0.as_raw_handle(), std::ptr::null_mut(), 0);
            // To a `File`, a pipe with nothing in it is at its end, so look first.
            // SAFETY: the pipe is live, and only the count is asked for.
            let live = unsafe { PeekNamedPipe(pipe, none, 0, none.cast(), &mut there, none.cast()) } != 0;
            match there {
                _ if !live => Err(std::io::Error::last_os_error()),
                0 => Err(ErrorKind::WouldBlock.into()),
                _ => self.0.read(into),
            }
        }
    }

    impl Write for End {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.write(bytes)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// One end is always there for the next who calls, as with Discord.
    pub struct Listener(End, Vec<u16>);

    fn end(name: &[u16]) -> End {
        let mode = PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS;
        // SAFETY: the name ends in a zero, and the handle is ours alone.
        unsafe {
            let (all, room) = (PIPE_UNLIMITED_INSTANCES, 4096);
            let pipe = CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, mode, all, room, room, 0, std::ptr::null());
            assert_ne!(pipe, INVALID_HANDLE_VALUE, "{}", std::io::Error::last_os_error());
            End(File::from_raw_handle(pipe))
        }
    }

    impl Listener {
        pub fn at(path: PathBuf) -> Listener {
            let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
            Listener(end(&name), name)
        }

        pub fn accept(&mut self) -> Option<End> {
            // SAFETY: the pipe is live, and without OVERLAPPED this answers at once.
            let come = unsafe { ConnectNamedPipe(self.0.0.as_raw_handle(), std::ptr::null_mut()) };
            let why = std::io::Error::last_os_error().raw_os_error();
            // One that came and went counts too: the reading will tell.
            let here = [ERROR_PIPE_CONNECTED as i32, ERROR_NO_DATA as i32];
            (come == 0 && why.is_some_and(|w| here.contains(&w))).then(|| std::mem::replace(&mut self.0, end(&self.1)))
        }
    }
}
