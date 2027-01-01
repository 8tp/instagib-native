//! The Drive-in between the game and its pages: where everybody is goes in, how all of it is drawn and
//! heard comes out. The place itself is `ig_plaza`.

use std::hash::{DefaultHasher, Hash, Hasher};

use aim_gpu::Gpu;
use aim_ui::input::Code;
use aim_ui::widgets::Bind;
use ig_audio::{Block, HallPlace, Stand, Won};
use ig_items::Loadout;
use ig_plaza::Plaza;
use ig_plaza::seam::{Drawn, Frame, Other, Want};
use ig_plaza::tables::tables;
use ig_plaza::wire::Shown;
use ig_plaza::world::World;
use ig_render::plaza::Caster;
use ig_render::{Dress, Renderer};
use ig_sim::constants::EYE_HEIGHT;
use ig_sim::{Aabb, Input, Vec3};

use crate::ears::Ears;
use crate::people::worn;
use crate::play::{Game, Who};
use crate::settings::Settings;
use crate::show::Show;

/// How things are in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub dt: f64,
    /// Seconds since the program began, and the server's clock in milliseconds.
    pub now: f64,
    pub clock: f64,
    /// Up and down, in degrees.
    pub fov: f64,
    /// The window in the pages' pixels.
    pub size: [f64; 2],
    /// The mouse turns us.
    pub playing: bool,
}

pub struct Town {
    pub plaza: Plaza,
    world: World,
    drawn: Drawn,
    /// As of the last frame, for what stands in the lot.
    last: Option<(Moment, [bool; 3])>,
    /// Which way we stood when our taunt began. The mouse only goes round us then.
    taunt: Option<f64>,
    hall: HallPlace,
    open: bool,
    /// The line is lost.
    cut: bool,
}

fn dressed(looks: &Loadout, name: &str, plain: [f32; 3]) -> Dress {
    worn(looks, name).seen(None, None, plain)
}

fn small(v: Vec3) -> [f32; 3] {
    v.map(|v| v as f32)
}

impl Town {
    pub fn new(plaza: Plaza) -> Town {
        let world = World::new(crate::world::read, dressed);
        let casino = &tables().places.casino;
        let block = |b: &Aabb| Block { min: small(b.min), max: small(b.max) };
        let hall = HallPlace { room: block(&casino.room), shutters: casino.shutters.iter().map(block).collect() };
        Town { plaza, world, drawn: Drawn::default(), last: None, taunt: None, hall, open: true, cut: false }
    }

    /// We are on our way: what stands there takes a moment to read.
    pub fn fetch(&mut self) {
        self.world.fetch();
    }

    /// The server has let us in.
    pub fn arrive(&mut self, game: &Game, settings: &Settings) {
        let Some(me) = game.line.as_ref().and_then(|l| l.me) else { return };
        self.plaza.arrive(&game.world.arena, me.as_str());
        self.keys(settings);
        self.drawn = Drawn::default();
    }

    /// The Drive-in's own keep off the player's.
    pub fn keys(&self, settings: &Settings) {
        let keys = settings.keys.0.as_flattened().iter().flatten();
        let keys: Vec<Code> = keys.filter_map(|b| if let Bind::Key(code) = b { Some(*code) } else { None }).collect();
        self.plaza.taken(&keys);
    }

    /// Every frame: whether the line is lost.
    pub fn line(&mut self, lost: bool) {
        if std::mem::replace(&mut self.cut, lost) != lost && lost && self.last.is_some() {
            self.plaza.lost();
        }
    }

    pub fn leave(&mut self) {
        if self.last.take().is_some() {
            self.plaza.leave();
        }
        self.world.close();
    }

    /// How all of it is drawn now. None: we are not there.
    pub fn drawn(&self) -> Option<&Drawn> {
        self.last.is_some().then_some(&self.drawn)
    }

    /// After the game's own step.
    pub fn step(&mut self, game: &mut Game, m: Moment, s: &Settings, ears: Option<&mut Ears>) {
        if !game.hub() {
            return self.leave();
        }
        // Without the games nobody could do anything there but sit.
        let hall = s.hall && cfg!(feature = "casino");
        self.last = Some((m, [hall, s.calm, s.fine]));
        self.taunt = game.taunting().then(|| self.taunt.unwrap_or(game.me.yaw));
        let Town { plaza, drawn, last, taunt, .. } = self;
        with(game, last, *taunt, |frame| plaza.frame(frame, drawn));
        game.sends = (self.drawn.every.max(1), Some(self.drawn.yaw));
        let mut heard = Vec::new();
        for want in self.drawn.wants.drain(..) {
            match want {
                Want::Stand { feet, yaw } => {
                    game.put(feet);
                    game.me.yaw = yaw;
                }
                Want::Still => game.still(),
                Want::Hall { open } => {
                    self.open = open;
                    let walls = &tables().places.casino.shutters;
                    game.world.shut(if open { &[] } else { walls });
                }
                other => heard.push(other),
            }
        }
        let Some(ears) = ears else { return };
        for want in heard {
            match want {
                Want::Cue { name, at, detail } => ears.lot(name, small(at), detail),
                Want::Won { what, game, at } => {
                    let what = match what {
                        Shown::Win => Won::Win,
                        Shown::Good => Won::Good,
                        Shown::Big => Won::Big,
                        Shown::Jackpot => Won::Jackpot,
                    };
                    ears.won(what, game, small(at));
                }
                _ => {}
            }
        }
        let hall = self.open.then_some(&self.hall);
        let stand = Stand { at: small(game.eye()), yaw: game.me.yaw as f32, hall };
        let inside = self.plaza.inside();
        ears.town(Some(stand), inside.corner.games());
    }

    /// Everything that stands there, before the picture is drawn.
    pub fn show(&mut self, gpu: &Gpu, renderer: &mut Renderer, game: &Game, show: &Show) {
        let Town { plaza, world, drawn, last, taunt, .. } = self;
        let casters: Vec<Caster> = show
            .everyone()
            .map(|(who, figure)| {
                let mut h = DefaultHasher::new();
                who.hash(&mut h);
                // (The highest are the Drive-in's own.)
                Caster { figure, key: h.finish() >> 1, ours: who == Who::Me }
            })
            .collect();
        with(game, last, *taunt, |frame| world.show((gpu, renderer), plaza, frame, drawn, &casters));
    }
}

/// Somebody wants to go.
pub fn walks(input: &Input, way: [f64; 2]) -> bool {
    input.forward || input.back || input.left || input.right || input.jump || way != [0.0; 2]
}

/// Where everybody is, as the Drive-in has to hear it.
fn with(game: &Game, last: &Option<(Moment, [bool; 3])>, taunt: Option<f64>, f: impl FnOnce(&Frame)) {
    let Some((m, [games, calm, fine])) = last else { return };
    let others: Vec<Other> = game
        .people()
        .iter()
        .map(|p| {
            let id = if let Who::Peer(id) = &p.who { id.as_str() } else { "?" };
            Other { id, feet: p.feet, yaw: p.yaw, pitch: p.pitch }
        })
        .collect();
    let eye = game.eye();
    f(&Frame {
        dt: m.dt,
        now: m.now,
        clock: m.clock,
        feet: [eye[0], eye[1] - EYE_HEIGHT, eye[2]],
        lag: game.lag(),
        vel: game.me.vel,
        yaw: game.me.yaw,
        pitch: game.me.pitch,
        fov: m.fov,
        size: m.size,
        others: &others,
        playing: m.playing,
        taunt,
        games: *games,
        calm: *calm,
        fine: *fine,
    });
}
