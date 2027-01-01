//! The keyboard's keys for music, and the system's own panel for it: what plays, and its three buttons.
//! `navigator.mediaSession` in `src/music/here.ts`. They are ours only while there is a song of ours, so
//! whoever turns the music off keeps them for their own player.
//!
//! The system may take its time over each word, so a thread of its own does the talking. It begins with
//! the first song.

use std::sync::mpsc::{Receiver, Sender, channel};

use crate::ears::Ears;
use crate::song::Press;

/// A song's name, and whether it is heard. None: there is none of ours.
type Song = Option<(String, bool)>;

/// Frames from one look at what plays to the next: nobody notices, and its name need not be copied each time.
const LOOK: u32 = 8;

#[derive(Default)]
pub struct Media {
    /// The window they belong to, where the system asks for one.
    window: isize,
    frames: u32,
    shown: Song,
    /// None before the first song.
    line: Option<(Sender<Song>, Receiver<Press>)>,
}

impl Media {
    /// `window`: its `HWND` on Windows, and nothing elsewhere.
    pub fn new(window: isize) -> Media {
        Media { window, ..Media::default() }
    }

    /// Once a frame. Gives back what was pressed.
    pub fn step(&mut self, ears: &Ears) -> Option<Press> {
        if self.frames.is_multiple_of(LOOK) {
            self.show(ears.song().map(|now| (now.name, now.on)));
        }
        self.frames = self.frames.wrapping_add(1);
        self.line.as_ref()?.1.try_recv().ok()
    }

    fn show(&mut self, song: Song) {
        if song == self.shown {
            return;
        }
        self.shown = song;
        let window = self.window;
        let (tell, _) = self.line.get_or_insert_with(|| begin(window));
        // Without its thread there are no keys, and everything else is as before.
        let _ = tell.send(self.shown.clone());
    }
}

fn begin(window: isize) -> (Sender<Song>, Receiver<Press>) {
    let (tell, told) = channel::<Song>();
    let (press, pressed) = channel();
    let work = move || {
        let mut system = match system::Panel::new(window, press) {
            Ok(system) => system,
            Err(e) => return eprintln!("Keys for music: {e}"),
        };
        while let Ok(song) = told.recv() {
            // Only the last of several counts.
            let song = told.try_iter().last().unwrap_or(song);
            if let Err(e) = system.show(song.as_ref().map(|(name, on)| (name.as_str(), *on))) {
                eprintln!("Keys for music: {e}");
            }
        }
        // The program ends, and with it the song.
        let _ = system.show(None);
    };
    let _ = std::thread::Builder::new().name("media keys".into()).spawn(work);
    (tell, pressed)
}

#[cfg(any(target_os = "macos", windows))]
const ARTIST: &str = "Instagib Arena";

#[cfg(target_os = "macos")]
mod system {
    use std::ptr::NonNull;
    use std::sync::mpsc::Sender;

    use block2::RcBlock;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSMutableDictionary, NSString};

    use super::{ARTIST, Press};

    #[link(name = "MediaPlayer", kind = "framework")]
    unsafe extern "C" {
        static MPMediaItemPropertyTitle: &'static NSString;
        static MPMediaItemPropertyArtist: &'static NSString;
    }

    /// `MPRemoteCommandHandlerStatusSuccess`, and `MPNowPlayingPlaybackState`.
    const DONE: isize = 0;
    const PLAYING: usize = 1;
    const PAUSED: usize = 2;
    const STOPPED: usize = 3;

    pub struct Panel {
        press: Sender<Press>,
        /// Each of them with what it is taken back with. Empty: none is ours.
        ours: Vec<(Retained<AnyObject>, Retained<AnyObject>)>,
    }

    impl Panel {
        pub fn new(_: isize, press: Sender<Press>) -> Result<Panel, String> {
            Ok(Panel { press, ours: Vec::new() })
        }

        pub fn show(&mut self, song: Option<(&str, bool)>) -> Result<(), String> {
            autoreleasepool(|_| {
                match song {
                    Some(_) => self.take(),
                    None => self.let_go(),
                }
                // SAFETY: a method without arguments of a class of the framework above, which every macOS
                // we run on has; the two after it take a dictionary or nothing, and a number.
                unsafe {
                    let center: Retained<AnyObject> = msg_send![class!(MPNowPlayingInfoCenter), defaultCenter];
                    let info = song.map(|(name, _)| {
                        let info = NSMutableDictionary::<NSString, NSString>::new();
                        info.insert(MPMediaItemPropertyTitle, &*NSString::from_str(name));
                        info.insert(MPMediaItemPropertyArtist, &*NSString::from_str(ARTIST));
                        info
                    });
                    let _: () = msg_send![&center, setNowPlayingInfo: info.as_deref()];
                    let state = song.map_or(STOPPED, |(_, on)| if on { PLAYING } else { PAUSED });
                    let _: () = msg_send![&center, setPlaybackState: state];
                }
            });
            Ok(())
        }

        fn take(&mut self) {
            if !self.ours.is_empty() {
                return;
            }
            // SAFETY: the five are properties of the one center there is. The handler gets an event, which
            // we leave alone, and answers with a number; the system keeps a copy of it.
            unsafe {
                let center: Retained<AnyObject> = msg_send![class!(MPRemoteCommandCenter), sharedCommandCenter];
                let all: [(Retained<AnyObject>, Press); 5] = [
                    (msg_send![&center, playCommand], Press::StopOrPlay),
                    (msg_send![&center, pauseCommand], Press::StopOrPlay),
                    (msg_send![&center, togglePlayPauseCommand], Press::StopOrPlay),
                    (msg_send![&center, nextTrackCommand], Press::Next),
                    (msg_send![&center, previousTrackCommand], Press::Last),
                ];
                self.ours.extend(all.into_iter().map(|(command, what)| {
                    let press = self.press.clone();
                    let hear = RcBlock::new(move |_: NonNull<AnyObject>| -> isize {
                        // Fails only when the game is over.
                        let _ = press.send(what);
                        DONE
                    });
                    let target: Retained<AnyObject> = msg_send![&command, addTargetWithHandler: &*hear];
                    (command, target)
                }));
            }
        }

        fn let_go(&mut self) {
            for (command, target) in self.ours.drain(..) {
                // SAFETY: that is what it was given out for.
                let _: () = unsafe { msg_send![&command, removeTarget: &*target] };
            }
        }
    }
}

#[cfg(windows)]
mod system {
    use std::sync::mpsc::Sender;

    use windows::Foundation::TypedEventHandler;
    use windows::Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls, SystemMediaTransportControlsButton,
        SystemMediaTransportControlsButtonPressedEventArgs,
    };
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::{ISystemMediaTransportControlsInterop, RO_INIT_MULTITHREADED, RoInitialize};
    use windows::core::{HSTRING, factory};

    use super::{ARTIST, Press};

    pub struct Panel(SystemMediaTransportControls);

    impl Panel {
        pub fn new(window: isize, press: Sender<Press>) -> Result<Panel, String> {
            let panel = || -> windows::core::Result<SystemMediaTransportControls> {
                // SAFETY: this thread is ours and has not been anything yet. The window is that of the game,
                // and if it is gone we are told so.
                let all: SystemMediaTransportControls = unsafe {
                    RoInitialize(RO_INIT_MULTITHREADED)?;
                    factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?
                        .GetForWindow(HWND(window as *mut _))?
                };
                all.SetIsPlayEnabled(true)?;
                all.SetIsPauseEnabled(true)?;
                all.SetIsNextEnabled(true)?;
                all.SetIsPreviousEnabled(true)?;
                type Event = SystemMediaTransportControlsButtonPressedEventArgs;
                all.ButtonPressed(&TypedEventHandler::<_, Event>::new(move |_, event| {
                    let what = match event.ok()?.Button()? {
                        SystemMediaTransportControlsButton::Play | SystemMediaTransportControlsButton::Pause => {
                            Press::StopOrPlay
                        }
                        SystemMediaTransportControlsButton::Next => Press::Next,
                        SystemMediaTransportControlsButton::Previous => Press::Last,
                        _ => return Ok(()),
                    };
                    // Fails only when the game is over.
                    let _ = press.send(what);
                    Ok(())
                }))?;
                Ok(all)
            };
            panel().map(Panel).map_err(|e| e.to_string())
        }

        pub fn show(&mut self, song: Option<(&str, bool)>) -> Result<(), String> {
            let show = || -> windows::core::Result<()> {
                let status = match song {
                    Some((_, true)) => MediaPlaybackStatus::Playing,
                    Some(_) => MediaPlaybackStatus::Paused,
                    None => MediaPlaybackStatus::Closed,
                };
                self.0.SetPlaybackStatus(status)?;
                self.0.SetIsEnabled(song.is_some())?;
                let page = self.0.DisplayUpdater()?;
                if let Some((name, _)) = song {
                    page.SetType(MediaPlaybackType::Music)?;
                    let words = page.MusicProperties()?;
                    words.SetTitle(&HSTRING::from(name))?;
                    words.SetArtist(&HSTRING::from(ARTIST))?;
                } else {
                    page.ClearAll()?;
                }
                page.Update()
            };
            show().map_err(|e| e.to_string())
        }
    }
}

/// Linux has a bus for it, which would bring a library as large as the rest of the program.
#[cfg(not(any(target_os = "macos", windows)))]
mod system {
    use std::sync::mpsc::Sender;

    use super::Press;

    pub struct Panel;

    impl Panel {
        pub fn new(_: isize, _: Sender<Press>) -> Result<Panel, String> {
            Ok(Panel)
        }

        pub fn show(&mut self, _: Option<(&str, bool)>) -> Result<(), String> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_song_nothing_begins() {
        let mut media = Media::new(0);
        media.show(None);
        assert!(media.line.is_none());
    }

    /// It is seen in the system's panel for a moment: `cargo test -p instagib --lib media -- --ignored`.
    #[test]
    #[ignore = "takes the keys for music from whoever has them, for half a second"]
    fn the_system_takes_a_song_and_gives_it_back() {
        let (press, _pressed) = channel();
        let mut panel = system::Panel::new(0, press).unwrap();
        for song in [Some(("A song", false)), Some(("Another", false)), None, Some(("A song", false)), None] {
            panel.show(song).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}
