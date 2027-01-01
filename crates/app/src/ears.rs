//! What a match sounds like. It listens to the same news as the picture. The levels are those of
//! the web game (`src/game/sfx/engine.ts` and where `game.ts` calls it).

use std::collections::HashMap;

use ig_audio::{
    Announcer, Far, Intro, Mode, Music, Pages, Place, Play, Playing, Pool, Say, Scene, Sound, Speaker, Under, Wishes,
    Word,
};
use ig_sim::Vec3;

use crate::play::{Game, News, Who};
use crate::settings::Settings;
use crate::song::Press;
use crate::steps::Steps;
use crate::world::assets;
use ig_shell::files::{is_packed, packed};
use std::path::PathBuf;

mod around;
mod body;
mod choice;
mod film;
mod talk;
mod town;

use around::{Around, Heard, Walls};
pub use choice::{Choice, HitSound};
use talk::Talk;

/// How much of a sound the room gives back.
const LITTLE: f32 = 0.08;
const SOME: f32 = 0.2;

const RAIL: Far = Far { near: 6.0, falls: 0.85, ends: 140.0 };
const GIB: Far = Far { near: 5.0, falls: 1.2, ends: 70.0 };
const WALL: Far = Far { near: 5.0, falls: 1.2, ends: 70.0 };
const WHIP: Far = Far { near: 3.0, falls: 1.0, ends: 12.0 };

/// Somebody else's rail that goes by this close to our head whips past it.
const NEAR_MISS: f32 = 1.5;
pub struct Ears {
    speaker: Speaker,
    pages: Pages,
    /// None without the recordings.
    music: Option<Music>,
    announcer: Announcer,
    talk: Talk,
    scene: Scene,
    intro: Intro,
    walls: Walls,
    around: Around,
    choice: Choice,
    /// The announcer may be heard.
    speaks: bool,
    /// Everything, and the game's own sounds.
    volume: [f32; 2],
    /// We are in a match, and not on the menu.
    playing: bool,
    /// In the Drive-in.
    in_town: bool,
    map: String,
    /// Where we hear from.
    at: [f32; 3],
    tracks: HashMap<Who, (Steps, bool)>,
    foot: f32,
    hup: [f32; 2],
    /// Seconds since a shot of ours that seemed to hit, and ticked.
    foretold: Option<f32>,
    /// Where a shot of ours met a wall, until this frame is over and nobody was hit by it.
    missed: Option<Vec3>,
    loading: bool,
}

fn small(v: Vec3) -> [f32; 3] {
    v.map(|v| v as f32)
}

/// Where a rail was nearest to our head, if it came close and did not hit it. One that started
/// beside us, or stopped before us, doesn't pass.
fn passes(from: [f32; 3], to: [f32; 3], head: [f32; 3]) -> Option<[f32; 3]> {
    let sub = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] - b[i]) };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let way = sub(to, from);
    let far = dot(way, way).sqrt();
    let along = dot(sub(head, from), way) / far.max(1e-3);
    if along < 1.0 || along > far {
        return None;
    }
    let at: [f32; 3] = std::array::from_fn(|i| from[i] + way[i] * along / far);
    let off = sub(at, head);
    (dot(off, off).sqrt() < NEAR_MISS).then_some(at)
}

impl Ears {
    pub fn new(mut speaker: Speaker, settings: &Settings) -> Ears {
        // What is played as it was recorded lies beside the packs. None of it is in the repository.
        // A program for players has it all in itself.
        ig_audio::disk::inside(packed);
        let root = if is_packed() { PathBuf::from(ig_audio::disk::ROOT) } else { assets() };
        speaker.recordings(root.join("recorded"));
        let mut ears = Ears {
            announcer: Announcer::new(&mut speaker),
            music: Music::new(&mut speaker, &settings.sound.heard),
            pages: Pages::default(),
            speaker,
            talk: Talk::default(),
            scene: Scene::default(),
            intro: Intro::default(),
            walls: Walls::default(),
            around: Around::default(),
            choice: Choice::default(),
            speaks: true,
            volume: [0.0, 1.0],
            playing: false,
            in_town: false,
            map: String::new(),
            at: [0.0; 3],
            tracks: HashMap::new(),
            foot: 1.0,
            hup: [9.0; 2],
            foretold: None,
            missed: None,
            loading: false,
        };
        ears.pages.prepare(&mut ears.speaker, &["menu", "feat"]);
        ears.settings(settings);
        ears.place();
        ears
    }

    pub fn settings(&mut self, s: &Settings) {
        self.volume = [s.volume as f32, s.effects as f32];
        self.speaker.volume(s.volume as f32, s.effects as f32, s.announcer as f32);
        self.speaks = s.speaks && s.volume > 0.0 && s.announcer > 0.0;
        self.announcer.enable(&mut self.speaker, self.speaks);
        self.choose(&s.sound);
    }

    /// What else the player chose.
    fn choose(&mut self, choice: &Choice) {
        if self.choice.voice != choice.voice {
            self.announcer.choose(&mut self.speaker, &choice.voice);
        }
        self.choice = choice.clone();
        self.pages.quiet(!choice.pages);
        let Choice { music: mode, music_volume, shuffle, tunes, .. } = *choice;
        let wishes = Wishes { mode, volume: music_volume as f32, shuffle, tunes };
        if let Some(music) = &mut self.music {
            music.wishes(wishes, self.volume[0], self.volume[1]);
        }
        let hall = if mode == Mode::All { self.volume[0] * wishes.volume } else { 0.0 };
        self.pages.corner.music(hall);
    }

    /// A sound of a page or of a match, by the web game's name for it ([`Pages::play`] says which there
    /// are). What only the announcer has a word for, he says; `say/achievement` is his in any case.
    /// Those that nobody knows are silent.
    pub fn page(&mut self, name: &str, detail: f32) {
        let said = name.strip_prefix("say/").or_else(|| (!self.pages.knows(&self.speaker, name)).then_some(name));
        match said.and_then(Word::named) {
            Some(word) => _ = self.say(word, Say::default()),
            None => self.pages.play(&mut self.speaker, name, detail),
        }
    }

    /// Another match, perhaps on another map, or none.
    pub fn enter(&mut self, game: Option<&Game>) {
        self.playing = game.is_some();
        if self.playing {
            self.pages.prepare(&mut self.speaker, &["match", "feat", "parting", "hill"]);
        }
        self.speaker.stop(Sound::Hum);
        self.scene.enter(&mut self.speaker);
        self.intro.end(&mut self.speaker, 0.1);
        self.land(game);
        self.tracks.clear();
        (self.loading, self.foretold, self.missed) = (false, None, None);
        self.talk.enter(self.pages.now());
        self.announcer.page(!self.playing);
        self.pages.in_match(self.playing);
        self.place();
    }

    /// The map we are on now.
    fn land(&mut self, game: Option<&Game>) {
        let map = game.map(|g| &g.world.map.head);
        self.map = map.map_or("", |m| &m.id).into();
        self.speaker.map(&self.map);
        self.walls = map.map(Walls::of).unwrap_or_default();
        self.around = map.map(Around::of).unwrap_or_default();
    }

    /// Where the songs think we are.
    fn place(&mut self) {
        let place = match () {
            _ if !self.playing => Place::Menu,
            _ if self.talk.over() => Place::After,
            _ => Place::Match,
        };
        if let Some(music) = &mut self.music {
            music.place(Some(place), &self.map);
        }
    }

    fn now(&self) -> f64 {
        self.pages.now()
    }

    /// Once a frame, on every page and in every match, when all that happened in it was heard.
    pub fn frame(&mut self) {
        self.pages.step(&mut self.speaker);
        self.jackpot();
        self.speak();
        self.intro.step(&mut self.speaker, self.pages.now());
        if let Some(music) = &mut self.music {
            music.step(&mut self.speaker);
        }
    }

    /// Nobody looks at the window: no music for an empty chair.
    pub fn hide(&mut self, hidden: bool) {
        if let Some(music) = &mut self.music {
            music.hide(hidden);
        }
    }

    /// The song that plays, or would. None: there is no music here, and nothing to show of it.
    pub fn song(&self) -> Option<Playing> {
        self.music.as_ref()?.playing()
    }

    pub fn press(&mut self, press: Press) {
        let Some(music) = &mut self.music else { return };
        match press {
            Press::Last => music.back(),
            Press::StopOrPlay => music.toggle(),
            Press::Next => music.skip(),
        }
    }

    /// What was played last, for [`Choice::heard`].
    pub fn heard(&self) -> Vec<String> {
        self.music.as_ref().map_or_else(Vec::new, Music::recent)
    }

    /// The announcer's voices, by what the settings keep and what they are called. Empty: there is only
    /// the one, and nothing to choose.
    pub fn voices(&self) -> Vec<(String, String)> {
        self.announcer.voices(&self.speaker)
    }

    /// What a voice sounds like. Each time the next line.
    pub fn taste(&mut self, voice: &str) {
        self.announcer.taste(&mut self.speaker, voice);
    }

    /// A hit as it would ring with this, from the settings.
    pub fn ring(&mut self, hit: HitSound) {
        if let Some([plain, _]) = hit.sounds() {
            self.ours(plain, 0.5, 0.0, Pool::Hud);
        }
    }

    /// A robot that bursts, `loud` as the settings have it: 0 to 1.
    pub fn try_kill(&mut self, loud: f64) {
        if loud > 0.0 {
            self.ours(Sound::Gib, 0.7 * loud as f32, LITTLE, Pool::Own);
        }
    }

    fn ours(&mut self, sound: Sound, gain: f32, echo: f32, pool: Pool) {
        self.speaker.play(sound, Play { gain, echo, pool, ..Play::default() });
    }

    fn there(&mut self, sound: Sound, at: [f32; 3], gain: f32, (far, echo): (Far, f32), pool: Pool) {
        self.speaker.play(sound, Play { gain, echo, at: Some((at, far)), pool, ..Play::default() });
    }

    pub fn news(&mut self, news: &News) {
        match news {
            News::Shot { by: Who::Me, from, to, normal } => {
                self.ours(Sound::Fire, 0.55, SOME, Pool::Own);
                self.speaker.stop(Sound::Hum);
                self.ours(Sound::Hum, 1.0, 0.0, Pool::Hud);
                self.loading = true;
                self.missed = normal.map(|_| *to);
                self.splash(self.around.shot(*from, *to));
            }
            News::Shot { by, from, to, normal } => {
                let (muzzle, end) = (small(*from), small(*to));
                let loud = if matches!(by, Who::Bot(_)) { 0.2 } else { 0.25 };
                self.there(Sound::FireFar, muzzle, loud, (RAIL, 0.38), Pool::Rail);
                if normal.is_some() {
                    self.wall(*to, 0.45);
                }
                if let Some(at) = passes(muzzle, end, self.at) {
                    self.there(Sound::Whip, at, 0.6, (WHIP, 0.05), Pool::Impact);
                }
                self.splash(self.around.shot(*from, *to));
            }
            News::Hit { headshot } => {
                // Only that: whether somebody died the server says, and then it sounds like it.
                self.tick(*headshot, 0.5);
                (self.foretold, self.missed) = (Some(0.0), None);
            }
            News::Kill { victim: Who::Me, .. } => {
                if let Some(music) = &mut self.music {
                    music.under(Under::Blow, 0.2, Some(0.6));
                }
                self.loading = false;
                self.scene.death(&mut self.speaker, 1.0, self.pages.now());
            }
            News::Kill { killer: Who::Me, headshot, .. } => {
                // One rail, two kills: each has medals of its own.
                self.award();
                self.missed = None;
                let burst = if *headshot { Sound::GibHead } else { Sound::Gib };
                if self.choice.kill > 0.0 {
                    self.ours(burst, 0.7 * self.choice.kill as f32, LITTLE, Pool::Own);
                }
                if self.foretold.is_none() {
                    self.tick(*headshot, 0.5);
                }
            }
            News::Out { headshot, .. } => {
                self.missed = None;
                let burst = if *headshot { Sound::GibHead } else { Sound::Gib };
                if self.choice.kill > 0.0 {
                    self.ours(burst, 0.7 * self.choice.kill as f32, LITTLE, Pool::Own);
                }
                self.tick(*headshot, 0.5);
            }
            News::Struck { dead: true } => self.scene.death(&mut self.speaker, 1.0, self.pages.now()),
            News::Struck { dead: false } => self.hurt(),
            News::Kill { at, .. } => {
                let at = [at[0], at[1] + 0.9, at[2]];
                self.there(Sound::GibFar, small(at), 0.6, (GIB, 0.3), Pool::Impact);
            }
            News::Medal(medal, chain) => self.earned(*medal, *chain),
            News::Point => self.match_point(),
            News::Over { won } => self.ended(*won),
            News::Respawned => {
                self.back();
                self.respawned();
            }
            News::Jumped(leap) => self.jumped(*leap),
            News::Boosted(at) => {
                self.boosted();
                self.splash(self.around.boost(*at));
            }
            News::Landed(speed) => self.landed(*speed),
            News::Dashed { right, .. } => self.dashed(*right),
            News::Stepped(speed) => self.stepped(*speed),
            // The one who shows it calls `enter` as well.
            News::Map => self.back(),
            News::Chat { .. }
            | News::Said(_)
            | News::Paid(_)
            | News::Refused(_)
            | News::Taunt { .. }
            | News::Came(_)
            | News::Back(_)
            | News::Turned(_) => {}
        }
    }

    /// What the player chose to hear when they hit.
    fn tick(&mut self, headshot: bool, loud: f32) {
        if let Some([plain, head]) = self.choice.hit.sounds() {
            self.ours(if headshot { head } else { plain }, loud, 0.0, Pool::Hud);
        }
    }

    /// A rail ends in a wall.
    fn wall(&mut self, at: Vec3, loud: f32) {
        self.there(Sound::Wall(self.walls.stuff(at)), small(at), loud, (WALL, 0.3), Pool::Impact);
    }

    fn splash(&mut self, heard: impl IntoIterator<Item = Heard>) {
        for heard in heard {
            match heard {
                Heard::Splash(what, at, loud) => self.scene.water(&mut self.speaker, what, small(at), loud as f32),
                Heard::Door(what, at, loud) => self.scene.house(&mut self.speaker, what, small(at), loud as f32),
                Heard::Alarm => {
                    self.scene.alarm(&mut self.speaker);
                    if !self.talk.over() {
                        self.say(Word::WaterRising, Say::default());
                    }
                }
            }
        }
    }

    /// Once a frame, after the match. `from`: where the camera is, and which way it looks.
    pub fn step(&mut self, game: &Game, dt: f32, (eye, yaw): ([f32; 3], f32)) {
        self.speaker.listen(eye, yaw);
        self.at = eye;
        self.hup = self.hup.map(|h| h + dt);
        self.foretold = self.foretold.map(|t| t + dt).filter(|t| *t < 1.0);
        if let Some(at) = self.missed.take() {
            self.wall(at, 0.5);
        }
        if self.loading && game.reload <= 0.0 {
            self.loading = false;
            self.ours(Sound::Ready, 0.6, 0.0, Pool::Hud);
        }
        for (_, seen) in self.tracks.values_mut() {
            *seen = false;
        }
        let mut heard = Vec::new();
        for p in game.people() {
            let (steps, seen) = self.tracks.entry(p.who).or_insert((Steps::new(p.feet), true));
            *seen = true;
            steps.see(p.feet, f64::from(dt), |what, speed| heard.push((what, speed, small(p.feet))));
        }
        self.tracks.retain(|_, (_, seen)| *seen);
        for (what, speed, at) in heard {
            self.moved(what, speed, at);
        }
        self.waters(game, f64::from(dt));
        self.talk(game);
        self.frame();
    }

    /// What everybody does to the water and the doors, and the water by itself.
    fn waters(&mut self, game: &Game, dt: f64) {
        let me = game.alive().then_some((Who::Me, game.me.pos));
        let all = game.people().iter().map(|p| (p.who, p.feet)).chain(me);
        let heard = self.around.step(game.match_ms(), dt, all);
        self.splash(heard);
        let under = self.around.under(self.at.map(f64::from));
        self.scene.under(&mut self.speaker, under);
        if let Some(well) = self.around.well() {
            let [rises, drains] = self.around.rush().map(|r| r as f32);
            self.scene.pump(&mut self.speaker, small(well), rises, drains);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_rail_that_goes_by_whips() {
        let head = [0.0, 1.6, 0.0];
        assert_eq!(passes([10.0, 1.6, 1.0], [-20.0, 1.6, 1.0], head), Some([0.0, 1.6, 1.0]));
        assert!(passes([10.0, 1.6, 2.0], [-20.0, 1.6, 2.0], head).is_none(), "too far beside");
        assert!(passes([10.0, 1.6, 1.0], [3.0, 1.6, 1.0], head).is_none(), "a wall was before us");
        assert!(passes([0.5, 1.6, 1.0], [-20.0, 1.6, 1.0], head).is_none(), "it began here");
    }
}
