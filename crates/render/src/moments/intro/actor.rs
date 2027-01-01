//! Whoever an intro is for: a robot of its own that does what the intro says, in the intro's own light.

use aim_gpu::Gpu;
use ig_pack::{Character, Gun, Rgb};

use super::script::{Coat, Head, Where};
use super::{FIRST, text};
use crate::cloud::draw::{CloudKit, Clouds, Eye};
use crate::driver::GunNow;
use crate::extras::Extras;
use crate::figure::{Dress, Figure};
use crate::figures::{FigureBatch, FigureKit};
use crate::frame::Frame;
use crate::guns::{Closeness, GunBatch, GunKit, Sparks};
use crate::looks::{self, Reader};
use crate::make::{Setting, both};
use crate::math::{Mat4, from_rows};
use crate::stock::Porter;

/// Capes hang as they would after a while in the first pose: so many steps of a sixtieth of a second.
const SETTLES: u32 = 20;
const STEP: f32 = 1.0 / 60.0;

/// Robots and guns, in a light that has colours.
pub struct Cast {
    pub figures: FigureKit,
    pub guns: GunKit,
}

impl Cast {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32, read: Reader) -> Result<Cast, String> {
        let setting = Setting { text, both_sides: true };
        let (body, gun) =
            (looks::pack::<Character>(read, "character.pack")?, looks::pack::<Gun>(read, "railgun.pack")?);
        let (figures, guns) = both(
            || FigureKit::new(gpu, frame, samples, &body, setting),
            || GunKit::new(gpu, frame, samples, false, &gun, setting),
        );
        Ok(Cast { figures, guns })
    }

    /// True when all that somebody wears is here.
    pub fn ready(&mut self, gpu: &Gpu, porter: &Porter, dress: &Dress) -> bool {
        self.figures.want(gpu, porter, dress, true);
        self.figures.want_held(gpu, porter);
        self.guns.shape(gpu, porter, dress.gun.finish);
        self.figures.sort() & self.guns.sort()
    }
}

pub struct Actor {
    dress: Dress,
    which: u8,
    calm: bool,
    figure: Figure,
    armed: bool,
    people: FigureBatch,
    gun: GunBatch,
    sparks: Sparks,
    extras: Extras,
    clouds: Clouds,
    /// There is a gun in the picture.
    holds: bool,
    /// All of it is stone.
    stone: bool,
    /// It is part of the stage now, and not only there for a photo.
    seen: bool,
    settled: u32,
}

impl Actor {
    pub fn new(
        gpu: &Gpu,
        cast: &Cast,
        clouds: &CloudKit,
        dress: &Dress,
        (which, armed): (u8, bool),
        (calm, low): (bool, bool),
    ) -> Actor {
        let mut figure = Figure::new(dress, 0.5, low);
        figure.close = true;
        Actor {
            dress: *dress,
            which,
            calm,
            figure,
            armed,
            people: cast.figures.batch(gpu, 1),
            gun: cast.guns.batch(gpu, 1),
            sparks: Sparks::new(gpu, &cast.guns, 8),
            extras: Extras::new(gpu, &cast.guns, 1),
            clouds: clouds.batch(gpu, 1),
            holds: false,
            stone: false,
            seen: false,
            settled: 0,
        }
    }

    /// One step towards how it stands when the intro begins. True when that is done.
    pub fn settle(&mut self, at: &Where, now: &[f32]) -> bool {
        if self.settled < SETTLES {
            self.settled += 1;
            self.pose(0.0, STEP, at, now, [0.0; 3]);
        }
        self.settled == SETTLES
    }

    pub fn rewind(&mut self) {
        let mut figure = Figure::new(&self.dress, 0.5, false);
        figure.close = true;
        (self.figure, self.settled) = (figure, 0);
    }

    /// `dt` seconds later, at `t` seconds.
    pub fn step(&mut self, t: f32, dt: f32, at: &Where, now: &[f32]) {
        let three = |i: usize| [now[i], now[i + 1], now[i + 2]];
        self.pose(t, dt, at, now, three(at.wind));
    }

    fn pose(&mut self, t: f32, dt: f32, at: &Where, now: &[f32], wind: [f32; 3]) {
        let f = &mut self.figure;
        let feet = [now[at.feet], now[at.feet + 1], now[at.feet + 2]];
        f.going = wind.map(|v| -v);
        f.hat_at = (now[at.loose] > 0.5).then(|| from_rows(&now[at.hat..][..12]));
        // (Standing there goes on by `dt` itself.)
        f.strike(FIRST + self.which, t - dt);
        f.stand(feet, std::f32::consts::PI, self.armed, self.calm, dt);
        f.grow(now[at.size], feet);
        let mut dress = self.dress;
        let (eyes, own) = (now[at.eyes], now[at.own]);
        let paint = &mut dress.paint;
        paint.core = paint.core.map(|v| v * eyes);
        paint.slits = paint.slits.map(|v| v * eyes);
        paint.lift *= own;
        paint.rim_strength *= own;
        f.wear(&dress);
    }

    /// How it is seen now. `photo`: one is taken of it in this picture, wherever it is.
    pub fn tell(
        &mut self,
        gpu: &Gpu,
        (cast, porter): (&mut Cast, &Porter),
        (frame, t): (&Frame, f32),
        at: &Where,
        now: &[f32],
        photo: bool,
    ) {
        self.people.clear();
        self.gun.clear();
        self.sparks.clear();
        self.extras.clear();
        self.clouds.clear();
        self.stone = now[at.coat] > 0.5;
        self.seen = now[at.body] > 0.5;
        let there = self.seen || photo;
        if there {
            self.people.add(gpu, &mut cast.figures, porter, &self.figure, true);
            self.clouds.add(&self.figure, &Eye::of(frame));
        }
        let leaning = now[at.leans] > 0.5;
        self.seen |= leaning;
        let place: Option<Mat4> =
            if leaning { Some(from_rows(&now[at.gun..][..12])) } else { self.figure.gun.filter(|_| there) };
        self.holds = place.is_some();
        if let Some(place) = place {
            let Dress { gun, rail, .. } = &self.dress;
            let mut told = GunNow::theirs(place, gun, *rail, 99.0, t, self.calm);
            // The web game has the charge of this one by hand.
            let charge = now[at.coils].clamp(0.0, 1.0);
            told.state[0] = charge;
            told.window[3] = ((charge - 0.1) / 0.88).clamp(0.0, 1.0);
            let shape = cast.guns.shape(gpu, porter, gun.finish);
            self.gun.add(shape, told);
            self.extras.theirs(&told, gun);
            self.sparks.add(&cast.guns, shape, &told, Closeness::Low, 1.0 / frame.right[3], self.calm);
        }
        self.people.write(gpu);
        self.gun.write(gpu);
        self.sparks.write(gpu);
        self.extras.write(gpu);
        self.clouds.write(gpu);
    }

    /// Whether the stage itself shows any of it.
    pub fn seen(&self) -> bool {
        self.seen
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass, cast: &Cast) {
        self.people.draw(&cast.figures, pass, true);
        self.gun.draw(&cast.guns, pass, true);
    }

    /// Everything of it that is solid.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, cast: &Cast) {
        self.people.draw(&cast.figures, pass, false);
        if self.holds {
            self.gun.draw_near(&cast.guns, pass, 0, Closeness::Low);
        }
        if !self.stone {
            self.extras.draw(&cast.guns, pass);
            self.sparks.draw(&cast.guns, pass, true);
        }
    }

    /// And what only shines. Nothing does through stone.
    pub fn draw_light(&self, pass: &mut wgpu::RenderPass, cast: &Cast, clouds: &CloudKit) {
        if !self.stone {
            self.clouds.draw(clouds, pass);
            self.sparks.draw(&cast.guns, pass, false);
        }
    }
}

/// The numbers of the stone over all of it, where the shaders look for them.
pub fn stoned(frame: &mut Frame, head: &Head, now: &[f32]) {
    let at = &head.r#where;
    let Some(Coat { color, rough }) = head.coat.filter(|_| now[at.coat] > 0.5) else { return };
    let hot: Rgb = [now[at.hot], now[at.hot + 1], now[at.hot + 2]];
    frame.lamp_at = crate::frame::with(color, rough);
    frame.line = crate::frame::with(hot, now[at.go]);
}
