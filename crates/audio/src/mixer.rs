//! Adds the playing sounds together. The game thread starts them through a lock-free queue; the
//! audio callback owns everything else and never allocates, locks or waits.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender};

use aim_rt::spsc::Consumer;

use crate::bank::Bank;
use crate::room::Room;
use crate::speaker::{Play, Standing};

/// Who drowns out whom: each pool has so many voices, and the oldest of them makes room. Nobody
/// else's steps can cut off our own shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    /// Our death: everything else falls away under it.
    Blow,
    /// Our shot and our kill.
    Own,
    Body,
    Hud,
    Rail,
    Impact,
    Others,
    /// The announcer. A new line ends the one before.
    Voice,
}

impl Pool {
    fn voices(self) -> usize {
        match self {
            Pool::Own => 3,
            Pool::Body => 7,
            Pool::Hud | Pool::Rail | Pool::Impact => 5,
            Pool::Others => 8,
            Pool::Voice | Pool::Blow => 1,
        }
    }
}

/// Room for all pools and for those that are on their way out.
const VOICES: usize = 48;
/// Places and volumes are worked out anew this often.
const BLOCK: usize = 64;
/// How long a voice that has to go still takes.
const LEAVES: f32 = 0.012;
/// Between the ears, in seconds.
const HEAD: f32 = 0.0006;

#[derive(Clone, Copy)]
pub(crate) struct Start {
    pub clip: u16,
    pub how: Play,
    pub cents: f32,
}

#[derive(Clone, Copy)]
pub(crate) enum Command {
    Start(Start),
    /// These clips, from the first up to the second.
    Stop(u16, u16),
    Duck(f32),
}

/// What an ear gets of a voice.
#[derive(Clone, Copy, Default)]
struct Ear {
    gain: f32,
    /// Samples it comes late.
    late: f32,
    /// How much of each new sample gets through at once; 1 is all of it.
    clear: f32,
}

#[derive(Clone, Copy)]
struct Voice {
    clip: u16,
    how: Play,
    /// In the clip's own samples.
    at: f64,
    step: f64,
    ears: [Ear; 2],
    echo: f32,
    /// Two steps of a low pass for each ear.
    soft: [[f32; 2]; 2],
    /// What is left of it, and what it loses with each sample.
    left: f32,
    falls: f32,
    /// The smaller, the older.
    born: u32,
}

/// The map itself, going round.
#[derive(Clone, Copy)]
struct Bed {
    clip: u16,
    at: f64,
    level: f32,
    /// By the sample. Below 0 it is leaving.
    grows: f32,
}

pub struct Mixer {
    bank: Arc<Bank>,
    rate: u32,
    shared: Arc<AtomicU32>,
    orders: Consumer<Command>,
    standing: Arc<Standing>,
    fresh: Receiver<Box<Room>>,
    back: SyncSender<Box<Room>>,
    room: Box<Room>,
    voices: [Option<Voice>; VOICES],
    count: u32,
    beds: [Option<Bed>; 2],
    /// The bed that is wanted.
    bed: Option<u16>,
    ears: ([f32; 3], f32),
    /// Everything, the game, the announcer: where they are and where they are going.
    volume: [f32; 3],
    wanted: [f32; 3],
    /// The bed's share, and for how many samples it stays down.
    duck: (f32, u32),
    /// The share of everything but the blow, and for how many samples it has been down.
    drop: (f32, Option<u32>),
    /// The last word about it.
    dropped: u32,
    /// How loud it was lately, for the limiter.
    loud: f32,
}

/// Straight up to 0.7, then bending, never past 0.89.
#[inline]
fn bend(x: f32) -> f32 {
    let over = x.abs() - 0.7;
    if over <= 0.0 { x } else { (0.7 + 0.19 * (over / 0.19).tanh()).copysign(x) }
}

/// Over half of full scale only a sixteenth of what comes on top is let through. The whole is 3 dB
/// louder for it, as in the browser.
const KNEE: f32 = 0.501;
const MAKEUP: f32 = 1.43;

impl Mixer {
    pub(crate) fn new(
        bank: Arc<Bank>,
        rate: u32,
        shared: Arc<AtomicU32>,
        orders: Consumer<Command>,
        standing: Arc<Standing>,
        (fresh, back): (Receiver<Box<Room>>, SyncSender<Box<Room>>),
        room: Box<Room>,
    ) -> Mixer {
        Mixer {
            bank,
            rate,
            shared,
            orders,
            standing,
            fresh,
            back,
            room,
            voices: [None; VOICES],
            count: 0,
            beds: [None; 2],
            bed: None,
            ears: ([0.0; 3], 0.0),
            volume: [0.0, 1.0, 1.0],
            wanted: [0.0, 1.0, 1.0],
            duck: (1.0, 0),
            drop: (1.0, None),
            dropped: 0,
            loud: 0.0,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// For an output with another rate. Slow; not from the audio callback.
    pub fn set_rate(&mut self, rate: u32) {
        if rate != self.rate {
            *self.room = Room::new(self.room.shape, rate);
            self.voices = [None; VOICES];
            self.rate = rate;
            self.shared.store(rate, Relaxed);
        }
    }

    /// After a while without a device: what should have been heard meanwhile never is. Not from the
    /// audio callback either, which has nobody to clear up after.
    pub fn forget(&mut self) {
        while self.orders.pop().is_some() {}
        self.voices = [None; VOICES];
        self.duck = (1.0, 0);
    }

    fn start(&mut self, start: Start) {
        let Start { clip, how, cents } = start;
        let falls = 1.0 / (LEAVES * self.rate as f32);
        let same = |v: &Voice| v.how.pool == how.pool && v.falls == 0.0;
        if self.voices.iter().flatten().filter(|v| same(v)).count() >= how.pool.voices()
            && let Some(oldest) = self.voices.iter_mut().flatten().filter(|v| same(v)).min_by_key(|v| v.born)
        {
            oldest.falls = falls;
        }
        let Some(slot) = self.voices.iter().position(Option::is_none) else { return };
        let source = &self.bank.clips[usize::from(clip)];
        self.count += 1;
        let mut voice = Voice {
            clip,
            how,
            at: 0.0,
            step: f64::from(source.rate / self.rate as f32 * (cents / 1200.0).exp2()),
            ears: [Ear::default(); 2],
            echo: 0.0,
            soft: [[0.0; 2]; 2],
            left: 1.0,
            falls: 0.0,
            born: self.count,
        };
        (voice.ears, voice.echo) = self.place(&how);
        self.voices[slot] = Some(voice);
    }

    /// What each ear and the room get of it.
    fn place(&self, how: &Play) -> ([Ear; 2], f32) {
        let turn = |side: f32| {
            let turn = (side + 1.0) * std::f32::consts::FRAC_PI_4;
            [turn.cos() * std::f32::consts::SQRT_2, turn.sin() * std::f32::consts::SQRT_2]
        };
        let Some((at, far)) = how.at else {
            return (turn(how.side).map(|g| Ear { gain: g * how.gain, late: 0.0, clear: 1.0 }), how.echo * how.gain);
        };
        let (ears, yaw) = self.ears;
        let to: [f32; 3] = std::array::from_fn(|i| at[i] - ears[i]);
        let way = to.iter().map(|v| v * v).sum::<f32>().sqrt();
        let (sin, cos) = yaw.sin_cos();
        // What stands in the head has no side.
        let near = (way / 0.5).min(1.0) / way.max(1e-3);
        let side = (to[0] * cos - to[2] * sin) * near;
        let behind = ((to[0] * sin + to[2] * cos) * near).max(0.0);
        let gain = how.gain * far.near / (far.near + far.falls * (way.max(far.near) - far.near));
        let air = (19_000.0 * (-way / 24.0).exp()).clamp(1100.0, 19_000.0) * (1.0 - 0.45 * behind);
        let ear = |gain: f32, turned: f32| {
            // The ear behind the head hears it later, softer and duller.
            let hidden = (-turned).max(0.0);
            let hz = air * (1.0 - 0.6 * hidden);
            Ear {
                gain,
                late: hidden * HEAD * self.rate as f32,
                clear: 1.0 - (-std::f32::consts::TAU * hz / self.rate as f32).exp(),
            }
        };
        // Never quite silent on one side: a head is not a wall.
        let [left, right] = turn(side * 0.85).map(|g| g * gain * std::f32::consts::FRAC_1_SQRT_2);
        let echo = how.echo * how.gain * (far.near / way.max(far.near)).sqrt().max(0.3);
        ([ear(left, -side), ear(right, side)], echo)
    }

    fn orders(&mut self) {
        while let Ok(room) = self.fresh.try_recv() {
            let old = std::mem::replace(&mut self.room, room);
            if let Err(kept) = self.back.try_send(old) {
                // Nobody collects any more. Freeing memory here could stall the sound.
                std::mem::forget(kept);
            }
        }
        // First, for what starts now is heard from where we are now.
        (self.ears, self.wanted) = (self.standing.ears(), self.standing.volume());
        let dropped = self.standing.dropped();
        if dropped != self.dropped {
            self.dropped = dropped;
            self.drop.1 = (dropped % 2 == 1).then_some(0);
        }
        let clip = self.standing.bed();
        if clip != self.bed {
            self.bed = clip;
            let second = 1.0 / self.rate as f32;
            for bed in self.beds.iter_mut().flatten() {
                bed.grows = -second / 1.5;
            }
            // At most two at a time: the older one goes at once.
            self.beds.swap(0, 1);
            self.beds[0] = clip.map(|clip| Bed { clip, at: 0.0, level: 0.0, grows: second / 2.5 });
        }
        while let Some(command) = self.orders.pop() {
            match command {
                Command::Start(start) => self.start(start),
                Command::Stop(from, to) => {
                    for v in self.voices.iter_mut().flatten().filter(|v| (from..to).contains(&v.clip)) {
                        v.falls = 1.0 / (LEAVES * self.rate as f32);
                    }
                }
                Command::Duck(seconds) => self.duck.1 = (seconds * self.rate as f32) as u32,
            }
        }
    }

    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        self.orders();
        for block in out.chunks_mut(BLOCK * channels.max(1)) {
            self.block(block, channels.max(1));
        }
    }

    fn block(&mut self, out: &mut [f32], channels: usize) {
        let n = out.len() / channels;
        let share = 1.0 / n.max(1) as f32;
        let bank = self.bank.clone();
        let mut mix = [[0.0f32; 2]; BLOCK];
        let mut said = [[0.0f32; 2]; BLOCK];
        let mut blow = [[0.0f32; 2]; BLOCK];
        let mut echo = [0.0f32; BLOCK];

        for i in 0..VOICES {
            let Some(mut v) = self.voices[i] else { continue };
            let (goal, echo_goal) = self.place(&v.how);
            let clip = &bank.clips[usize::from(v.clip)];
            let lands = match v.how.pool {
                Pool::Voice => &mut said,
                Pool::Blow => &mut blow,
                _ => &mut mix,
            };
            // Our own gun and body make a little room for the announcer, other people never do.
            let ours = matches!(v.how.pool, Pool::Own | Pool::Body);
            let room = if ours { 1.0 - 0.5 * (1.0 - self.duck.0) } else { 1.0 };
            for (k, (to, wet)) in lands.iter_mut().zip(&mut echo).take(n).enumerate() {
                let t = (k + 1) as f32 * share;
                let mut middle = 0.0;
                for e in 0..2 {
                    let (a, b) = (&v.ears[e], &goal[e]);
                    let late = a.late + (b.late - a.late) * t;
                    let dry = bank.read_at(clip, v.at - f64::from(late) * v.step, e) * clip.gain * v.left * room;
                    middle += dry * 0.5;
                    let clear = a.clear + (b.clear - a.clear) * t;
                    let soft = &mut v.soft[e];
                    soft[0] += (dry - soft[0]) * clear;
                    soft[1] += (soft[0] - soft[1]) * clear;
                    to[e] += soft[1] * (a.gain + (b.gain - a.gain) * t);
                }
                *wet += middle * (v.echo + (echo_goal - v.echo) * t);
                v.at += v.step;
                v.left = (v.left - v.falls).max(0.0);
            }
            (v.ears, v.echo) = (goal, echo_goal);
            // The far ear may still be waiting for the end of it.
            let over = v.left <= 0.0 || v.at > clip.frames as f64 + 64.0;
            self.voices[i] = (!over).then_some(v);
        }

        let hz = self.rate as f32;
        let near = |seconds: f32| 1.0 - (-1.0 / (seconds * hz)).exp();
        let (down, up, slide) = (near(0.05), near(0.35), near(0.01));
        for i in 0..self.beds.len() {
            let Some(mut bed) = self.beds[i] else { continue };
            let clip = &bank.clips[usize::from(bed.clip)];
            let (long, step) = (clip.frames as f64, f64::from(clip.rate / hz));
            for to in mix.iter_mut().take(n) {
                // Each ear is at another place of it, so that it is all around.
                for (e, to) in to.iter_mut().enumerate() {
                    let at = bed.at + if e == 1 { long * 0.41 } else { 0.0 };
                    let at = if at >= long { at - long } else { at };
                    *to += bank.read_at(clip, at, 0) * clip.gain * bed.level * self.duck.0;
                }
                bed.at += step;
                if bed.at >= long {
                    bed.at -= long;
                }
                bed.level = (bed.level + bed.grows).min(1.0);
            }
            self.beds[i] = (bed.level > 0.0).then_some(bed);
        }

        let release = near(0.12);
        let (falls, rises, back) = (near(0.006), near(0.13), near(0.06));
        for (k, to) in out.chunks_exact_mut(channels).enumerate() {
            for (v, w) in self.volume.iter_mut().zip(self.wanted) {
                *v += (w - *v) * slide;
            }
            let ducked = self.duck.1 > 0;
            self.duck.1 = self.duck.1.saturating_sub(1);
            self.duck.0 += if ducked { (0.25 - self.duck.0) * down } else { (1.0 - self.duck.0) * up };

            let (to_share, quick) = match &mut self.drop.1 {
                Some(t) => {
                    *t += 1;
                    match *t as f32 / hz {
                        ..0.45 => (0.07, falls),
                        0.45..2.4 => (0.6, rises),
                        _ => (1.0, back),
                    }
                }
                None => (1.0, back),
            };
            self.drop.0 += (to_share - self.drop.0) * quick;

            let wet = self.room.turn(echo[k]);
            let [all, game, voice] = self.volume;
            let both: [f32; 2] =
                std::array::from_fn(|e| ((mix[k][e] + wet[e]) * self.drop.0 + blow[k][e]) * game + said[k][e] * voice);
            let peak = both[0].abs().max(both[1].abs());
            // At once on the way up: looking ahead instead would delay every sound.
            self.loud = if peak > self.loud { peak } else { self.loud + (peak - self.loud) * release };
            let limit = if self.loud > KNEE { (KNEE / self.loud).powf(15.0 / 16.0) } else { 1.0 };
            let [left, right] = both.map(|v| bend(v * limit * MAKEUP) * all);
            match to {
                [one] => *one = (left + right) * 0.5,
                [l, r, rest @ ..] => {
                    (*l, *r) = (left, right);
                    rest.fill(0.0);
                }
                [] => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::{Sound, Word};
    use crate::speaker::{Far, Speaker, mixer};
    use ig_pack::Pack;

    const NEAR: Far = Far { near: 6.0, falls: 0.85, ends: 140.0 };

    fn both(map: &str) -> (Speaker, Mixer) {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/sounds.pack")).unwrap();
        let bank = Bank::read(&Pack::read(&file).unwrap()).unwrap();
        let (mut speaker, mixer) = mixer(Arc::new(bank), 48_000);
        speaker.map(map);
        speaker.volume(1.0, 1.0, 1.0);
        (speaker, mixer)
    }

    /// How loud each ear is over so many seconds, and the loudest sample.
    fn hear(mixer: &mut Mixer, seconds: f32) -> ([f32; 2], f32) {
        let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
        out.chunks_mut(256).for_each(|c| mixer.render(c, 2));
        let sum = out.chunks(2).fold([0.0; 2], |s, v| [s[0] + v[0] * v[0], s[1] + v[1] * v[1]]);
        let peak = out.iter().fold(0.0f32, |p, v| p.max(v.abs()));
        (sum.map(|s| (s / out.len() as f32 * 2.0).sqrt()), peak)
    }

    #[test]
    fn a_shot_on_the_right_is_louder_there() {
        let (mut speaker, mut mixer) = both("reactor");
        speaker.listen([0.0; 3], 0.0);
        let how = Play { gain: 0.25, at: Some(([15.0, 0.0, 0.0], NEAR)), pool: Pool::Rail, ..Play::default() };
        speaker.play(Sound::FireFar, how);
        let ([left, right], _) = hear(&mut mixer, 0.5);
        assert!(right > 1.5 * left && left > 0.0, "{left} {right}");
        // The same place with our back to it.
        speaker.listen([0.0; 3], std::f32::consts::PI);
        speaker.play(Sound::FireFar, how);
        let ([left, right], _) = hear(&mut mixer, 0.5);
        assert!(left > 1.5 * right, "{left} {right}");
    }

    #[test]
    fn far_away_is_softer_and_further_is_silent() {
        let loud = |way: f32| {
            let (mut speaker, mut mixer) = both("causeway");
            mixer.beds = [None; 2];
            speaker.listen([0.0; 3], 0.0);
            let at = Some(([0.0, 0.0, -way], NEAR));
            speaker.play(Sound::FireFar, Play { at, pool: Pool::Rail, ..Play::default() });
            let mut out = [0.0; 24_000];
            mixer.orders();
            mixer.beds = [None; 2];
            mixer.render(&mut out, 2);
            out.iter().map(|v| v * v).sum::<f32>()
        };
        let [near, mid, gone] = [5.0, 60.0, 141.0].map(loud);
        assert!(near > 8.0 * mid && mid > 0.0 && gone == 0.0, "{near} {mid} {gone}");
    }

    #[test]
    fn everything_at_once_stays_within_the_limits() {
        let (mut speaker, mut mixer) = both("reactor");
        for _ in 0..200 {
            for pool in [Pool::Own, Pool::Rail, Pool::Impact, Pool::Body, Pool::Others, Pool::Hud] {
                speaker.play(Sound::Fire, Play { pool, ..Play::default() });
                speaker.play(Sound::GibHead, Play { pool, echo: 0.3, ..Play::default() });
            }
            speaker.play(Sound::Say(Word::Godlike), Play { pool: Pool::Voice, ..Play::default() });
            let (_, peak) = hear(&mut mixer, 0.01);
            assert!(peak <= 0.891, "{peak}");
            let playing = |p| mixer.voices.iter().flatten().filter(|v| v.how.pool == p && v.falls == 0.0).count();
            assert!(playing(Pool::Own) <= 3 && playing(Pool::Voice) <= 1);
        }
        let (loud, _) = hear(&mut mixer, 6.0);
        assert!(loud[0] > 0.0);
        assert!(mixer.voices.iter().all(Option::is_none), "all of them come to an end");
    }

    #[test]
    fn every_map_has_its_own_floor_and_air() {
        for map in ["causeway", "reactor", "lounge", "nuketown", "containeryard", "derrick", "library"] {
            let (mut speaker, mut mixer) = both(map);
            hear(&mut mixer, 3.0);
            let (air, _) = hear(&mut mixer, 2.0);
            // About -44 dB, as the web game has it.
            assert!((0.001..0.03).contains(&air[0]), "{map}: {air:?}");
            speaker.play(Sound::Step, Play { gain: 0.16, pool: Pool::Body, ..Play::default() });
            let (step, _) = hear(&mut mixer, 0.2);
            assert!(step[0] > air[0], "{map}: a step {step:?} over {air:?}");
        }
    }

    /// Each sound as the game plays it, for the ear and for a comparison with the web's
    /// `scripts/sfx-render.mjs`: `IG_SOUNDS=/some/folder cargo test -p ig-audio -- --ignored`.
    #[test]
    #[ignore = "writes files"]
    fn write_them_down() {
        let to = std::path::PathBuf::from(std::env::var("IG_SOUNDS").unwrap());
        let own = |gain, echo| Play { gain, echo, pool: Pool::Own, ..Play::default() };
        let at =
            |gain, echo, way: [f32; 3]| Play { gain, echo, at: Some((way, NEAR)), pool: Pool::Rail, ..own(gain, echo) };
        let all = [
            ("rail", "reactor", Sound::Fire, own(0.55, 0.2)),
            ("rail-6m", "reactor", Sound::FireFar, at(0.25, 0.38, [0.0, 0.0, -6.0])),
            ("rail-25m", "reactor", Sound::FireFar, at(0.25, 0.38, [25.0, 0.0, 0.0])),
            ("kill", "causeway", Sound::Gib, own(0.7, 0.08)),
            ("hit", "causeway", Sound::Hit, own(0.5, 0.0)),
            ("death", "causeway", Sound::Death, own(0.6, 0.08)),
            ("step", "reactor", Sound::Step, own(0.16, 0.08)),
            ("hup", "causeway", Sound::Hup, own(0.42, 0.08)),
            ("land-hard", "causeway", Sound::LandHard, own(0.5, 0.2)),
            ("dash", "causeway", Sound::Dash, own(0.4, 0.08)),
            ("boost", "causeway", Sound::Boost, own(0.42, 0.2)),
        ];
        for (name, map, sound, how) in all {
            let (mut speaker, mut mixer) = both(map);
            speaker.play(sound, how);
            let mut out = vec![0.0f32; 48_000 * 2 * 2];
            mixer.orders();
            mixer.beds = [None; 2];
            mixer.volume = [1.0; 3];
            mixer.render(&mut out, 2);
            let peak = out.iter().fold(0.0f32, |p, v| p.max(v.abs()));
            let floor = peak * 0.01;
            let end = out.iter().rposition(|v| v.abs() > floor).unwrap_or(0) + 1;
            let rms = (out[..end].iter().map(|v| v * v).sum::<f32>() / end as f32).sqrt();
            println!(
                "{name:<10} peak {:6.1} dB  rms {:6.1} dB  {:.2} s",
                20. * peak.log10(),
                20. * rms.log10(),
                end as f32 / 96e3
            );
            let body: Vec<u8> = out.iter().flat_map(|v| v.to_le_bytes()).collect();
            let head = |v: u32| v.to_le_bytes();
            let mut file = b"RIFF".to_vec();
            file.extend(
                [&head(36 + body.len() as u32)[..], b"WAVEfmt ", &head(16), &[3, 0, 2, 0], &head(48_000)].concat(),
            );
            file.extend([&head(48_000 * 8)[..], &[8, 0, 32, 0], b"data", &head(body.len() as u32)].concat());
            file.extend(body);
            std::fs::write(to.join(format!("{name}.wav")), file).unwrap();
        }
    }

    /// Nobody takes anything from the queue while no device is open. What holds is there afterwards,
    /// and what should have been heard meanwhile is not.
    #[test]
    fn without_a_device_nothing_that_matters_is_lost() {
        let (mut speaker, mut mixer) = both("causeway");
        for _ in 0..2000 {
            speaker.play(Sound::Fire, Play::default());
        }
        speaker.volume(0.5, 0.4, 0.3);
        speaker.listen([1.0, 2.0, 3.0], 4.0);
        speaker.map("reactor");
        speaker.drop_all(true);
        mixer.forget();
        mixer.render(&mut [0.0; 128], 2);
        assert!(mixer.voices.iter().all(Option::is_none));
        assert_eq!((mixer.wanted, mixer.ears), ([0.5, 0.4, 0.3], ([1.0, 2.0, 3.0], 4.0)));
        assert_eq!(mixer.beds[0].map(|b| b.clip), mixer.bank.bed("reactor"));
        assert!(mixer.drop.1.is_some());
        speaker.drop_all(false);
        mixer.render(&mut [0.0; 128], 2);
        assert!(mixer.drop.1.is_none());
        speaker.play(Sound::Fire, Play::default());
        mixer.render(&mut [0.0; 128], 2);
        assert_eq!(mixer.voices.iter().flatten().count(), 1);
    }
}
