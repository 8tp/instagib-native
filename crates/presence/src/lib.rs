//! What Discord shows of the player: the words of every state, the friends who press Join there, and
//! Discord's local pipe on a thread of its own. After aimperion's `aim-presence`. docs/PRESENCE.md has
//! the states, the messages and how to add one.

pub mod activity;
#[doc(hidden)]
pub mod frame;
pub mod join;
mod pictures;
mod pipe;
pub mod status;
mod text;
mod worker;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub use activity::{Activity, Plain, Time};
pub use status::{Doing, Kind, Map, Match, Place, Room, Score, Shows, Status, Who};
pub use worker::{News, Pace};

use worker::{Message, Told, Worker};

/// How long closing the game may wait for the last word to Discord. Discord clears a status by itself
/// when the pipe closes.
const LEAVING: Duration = Duration::from_millis(300);

/// Where Discord is looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// Discord's own pipes. A debug build finds none there: what is tested must not show on
    /// anybody's profile.
    Discord,
    /// Another pipe, for tests. Discord's own names are not taken.
    At(PathBuf),
}

impl Route {
    fn places(self, application: &str) -> Vec<PathBuf> {
        let own = |p: &PathBuf| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(pipe::NAME));
        match self {
            Route::Discord if cfg!(debug_assertions) || !is_application(application) => Vec::new(),
            Route::Discord => pipe::places(),
            Route::At(path) => Some(path).filter(|p| !own(p)).into_iter().collect(),
        }
    }
}

/// Whether this can be the number of an application on Discord.
pub fn is_application(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

/// The clock of a match, seen from the moment it is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// After the count-in.
    pub starts_in: Duration,
    /// Since then.
    pub played: Duration,
    /// None for a match that ends when it ends.
    pub left: Option<Duration>,
}

/// The way to Discord. Nothing here waits, except the end of it for a moment.
pub struct Presence {
    tell: Sender<Message>,
    bell: pipe::Bell,
    over: Receiver<()>,
}

impl Presence {
    /// `application`: the game's number on Discord, which has its name and its icon. `news` is called on
    /// the pipe's thread.
    pub fn start(
        application: &str,
        route: Route,
        pace: Pace,
        news: impl Fn(News) + Send + 'static,
    ) -> std::io::Result<Presence> {
        let (bell, alarm) = pipe::alarm()?;
        let ((tell, inbox), (done, over)) = (channel(), channel());
        let (places, application) = (route.places(application), application.to_owned());
        std::thread::Builder::new().name("discord".into()).spawn(move || {
            aim_rt::thread::prioritize(aim_rt::thread::Role::Aside);
            Worker::new(application, places, pace, inbox, alarm, Box::new(news)).work();
            let _ = done.send(());
        })?;
        Ok(Presence { tell, bell, over })
    }

    /// Only the newest state counts. Costs a handful of small texts and a message, so call it when
    /// something has changed and not in every frame.
    ///
    /// Says which match others can come into now: [`Activity::way_in`]. Whoever asked to come into another
    /// one is not answered any more.
    pub fn show(&self, status: &Status, shows: Shows, clock: Option<Clock>) -> Option<String> {
        let activity = Activity::of(status, shows);
        let way_in = activity.as_ref().and_then(|a| a.way_in()).map(str::to_owned);
        self.say(Message::Show(activity.map(|activity| Box::new(Told { activity, clock, at: Instant::now() }))));
        way_in
    }

    /// Discord has started the game for somebody who pressed Join, and is about to say where to: it is
    /// listened to even by a player who shows nothing.
    pub fn listen(&self) {
        self.say(Message::Listen);
    }

    /// To somebody who asked to come in: [`News::Asks`]. Only as long as the line lasts on which they did,
    /// and the match they asked for.
    pub fn answer(&self, id: &str, yes: bool) {
        self.say(Message::Answer(id.into(), yes));
    }

    fn say(&self, message: Message) {
        // Fails only when the thread is gone, and then nothing is shown.
        if self.tell.send(message).is_ok() {
            self.bell.ring();
        }
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        if self.tell.send(Message::Quit).is_ok() {
            self.bell.ring();
            let _ = self.over.recv_timeout(LEAVING);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = "123456789012345678";

    #[test]
    fn a_test_never_finds_the_real_discord() {
        assert!(cfg!(not(debug_assertions)) || Route::Discord.places(OURS).is_empty());
        assert!(Route::Discord.places("").is_empty(), "without a number there is nobody to be");
        for real in [r"\\?\pipe\discord-ipc-0", "/tmp/discord-ipc-3"] {
            let named = real.replace('\\', "/");
            assert!(Route::At(named.into()).places(OURS).is_empty(), "{real}");
        }
        assert_eq!(Route::At("/tmp/x/ig-test".into()).places(OURS).len(), 1);
    }
}
