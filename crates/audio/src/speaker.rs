//! The game thread's end of the sound path.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use aim_rt::spsc::{self, Producer};

use crate::bank::{Bank, SOUNDS, Sound, Table};
use crate::mixer::{Command, Mixer, Pool, Start};
use crate::room::Room;

const QUEUE: usize = 256;

/// How a sound fades with the way to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Far {
    /// In full up to here, in metres.
    pub near: f32,
    pub falls: f32,
    /// Not heard at all from here on.
    pub ends: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub gain: f32,
    /// How much of it the room gives back.
    pub echo: f32,
    /// -1 left to 1 right, for what has no place.
    pub side: f32,
    /// Where it is, and how it carries.
    pub at: Option<([f32; 3], Far)>,
    pub pool: Pool,
}

impl Default for Play {
    fn default() -> Play {
        Play { gain: 1.0, echo: 0.0, side: 0.0, at: None, pool: Pool::Hud }
    }
}

pub struct Speaker {
    bank: Arc<Bank>,
    /// The takes that stand for each sound on this map.
    table: Table,
    /// The take of each that was heard last.
    last: [u16; SOUNDS],
    dice: u32,
    ear: [f32; 3],
    commands: Producer<Command>,
    /// Hold a few boxes and never wait, on either side.
    rooms: SyncSender<Box<Room>>,
    used: Receiver<Box<Room>>,
    rate: Arc<AtomicU32>,
}

/// The two ends of the sound path.
pub fn mixer(bank: Arc<Bank>, rate: u32) -> (Speaker, Mixer) {
    let (commands, orders) = spsc::channel(QUEUE);
    let (rooms, fresh) = sync_channel(4);
    let (back, used) = sync_channel(8);
    let shared = Arc::new(AtomicU32::new(rate));
    let table = bank.table("");
    let room = Box::new(Room::new(bank.room(""), rate));
    let mixer = Mixer::new(bank.clone(), rate, shared.clone(), orders, fresh, back, room);
    let last = [u16::MAX; SOUNDS];
    (Speaker { bank, table, last, dice: 0x9E37_79B9, ear: [0.0; 3], commands, rooms, used, rate: shared }, mixer)
}

impl Speaker {
    fn send(&mut self, command: Command) {
        // Two hundred wait already, as when no device is open: one more is no loss.
        let _ = self.commands.push(command);
    }

    fn roll(&mut self) -> u32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        self.dice
    }

    /// One of its takes, never the one before.
    fn take(&mut self, sound: Sound) -> Option<u16> {
        let i = sound.index();
        let (takes, last) = (self.table[i].clone(), self.last[i]);
        let many = takes.len() as u32;
        if many == 0 {
            return None;
        }
        let mut take = takes.start + (self.roll() % many) as u16;
        if take == last && many > 1 {
            take = takes.start + (take - takes.start + 1) % many as u16;
        }
        self.last[i] = take;
        Some(take)
    }

    /// Heard from the next buffer on. What is too far away is never sent.
    pub fn play(&mut self, sound: Sound, how: Play) {
        if let Some((at, far)) = how.at {
            let way = (0..3).map(|i| (at[i] - self.ear[i]).powi(2)).sum::<f32>().sqrt();
            if way.is_nan() || way > far.ends {
                return;
            }
        }
        let Some(clip) = self.take(sound) else { return };
        let cents = (self.roll() % 41) as f32 - 20.0;
        let alone = matches!(sound, Sound::Say(_) | Sound::Hum);
        self.send(Command::Start(Start { clip, how, cents: if alone { 0.0 } else { cents } }));
    }

    /// Ends it within a moment, without a click.
    pub fn stop(&mut self, sound: Sound) {
        let takes = self.table[sound.index()].clone();
        self.send(Command::Stop(takes.start, takes.end));
    }

    /// Where we hear from, and which way we look.
    pub fn listen(&mut self, at: [f32; 3], yaw: f32) {
        self.ear = at;
        self.send(Command::Ears(at, yaw));
    }

    /// The room, the floor and what is heard when nothing happens. Takes some milliseconds, like
    /// everything about a new map.
    pub fn map(&mut self, id: &str) {
        while self.used.try_recv().is_ok() {}
        self.table = self.bank.table(id);
        let room = Room::new(self.bank.room(id), self.rate.load(Relaxed));
        // Without a device nobody takes them; the old room will do.
        let _ = self.rooms.try_send(Box::new(room));
        let bed = self.bank.bed(id);
        self.send(Command::Bed(bed));
    }

    /// Everything, the game's sounds and the announcer, each 0 to 1.
    pub fn volume(&mut self, all: f32, game: f32, voice: f32) {
        self.send(Command::Volume([all, game, voice].map(|v| v.clamp(0.0, 1.0))));
    }

    /// Everything falls away under the blow that felled us; `false`: we are back.
    pub fn drop_all(&mut self, yes: bool) {
        self.send(Command::Drop(yes));
    }

    /// Whether there is a recording of it.
    pub fn has(&self, sound: Sound) -> bool {
        !self.table[sound.index()].is_empty()
    }

    /// The map steps back for so many seconds, and we ourselves a little.
    pub fn duck(&mut self, seconds: f32) {
        self.send(Command::Duck(seconds));
    }
}
