//! The live picture on the settings page when no match runs: what one would see in one, on the street,
//! with the settings as they are. Two robots, our gun and hands, and our shot when something about it
//! changes (`src/screens/stage/view.ts`). Over a match it is the match.

use std::thread::JoinHandle;

use aim_ui::draw::TextureId;
use aim_ui::geom::Rect;
use ig_items::Loadout;
use ig_render::{Clips, Scene, WallLook};
use ig_sim::constants::{EYE_HEIGHT, RAIL_COOLDOWN};
use ig_sim::{Vec3, nearest_wall, view_dir};

use crate::front::MAP;
use crate::options::Act;
use crate::play::{Game, News, Person, Who};
use crate::show::{Look, Show};
use crate::world::World;

const EYE: (Vec3, f64, f64) = ([-42.0, 0.0, -15.0], 3.5, -0.03);
/// Where the two stand, how far they are turned from facing us, and their colours.
const ROBOTS: [(Vec3, f64, &str); 2] = [([-38.9, 0.0, -11.6], 0.6, "#5a86b0"), ([-38.02, 0.0, -3.68], -0.5, "#e3bd80")];
/// Where in the picture the shot of somebody else ends, -1 to 1.
const HIT: [f64; 2] = [0.3, 0.05];
/// How far somebody sees who sees no wall.
const FAR: f64 = 80.0;
const WALK: f64 = 7.5;
/// The page comes in first.
const WAIT: f32 = 0.25;
/// Seconds from one picture to the next, at least. It is small, and nobody aims in it.
const EVERY: f32 = 1.0 / 75.0;

/// What lies behind the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    /// The settings are not open.
    Nothing,
    Street,
    Match,
}

/// How it looks there: what the settings say, and what we wear.
pub struct Like<'a> {
    pub look: Look,
    pub ours: &'a Loadout,
    /// Our robot's, `#rrggbb`.
    pub color: &'a str,
    /// Everybody else's, if the settings say one.
    pub bright: Option<[f32; 3]>,
    pub walls: WallLook,
}

struct Canvas {
    view: wgpu::TextureView,
    size: (u32, u32),
}

#[derive(Default)]
pub struct Live {
    street: Option<Street>,
    /// Where the page shows it, in pixels; `None` while it does not.
    at: Option<Rect>,
    canvas: Option<Canvas>,
    /// The same one for as long as the program runs: the pages' renderer forgets none.
    id: Option<TextureId>,
    drawn: bool,
    /// The pages' renderer still holds the last picture.
    kept: bool,
    /// Seconds since it was drawn.
    since: f32,
    /// A match that stands still behind the page does not zoom by itself: seconds it is zoomed in, and how far
    /// one sees up and down by now.
    zooms: f32,
    fov: f32,
}

enum Street {
    Waits(f32),
    Loads(JoinHandle<Result<World, String>>),
    Runs(Box<Running>),
    /// The photograph stays.
    Failed,
}

struct Running {
    game: Game,
    show: Show,
    /// Seconds each act still goes on.
    left: [f32; 5],
    /// Which of the colours the first of the two has. The other has the next one.
    skin: usize,
}

/// How long an act goes on.
fn lasts(act: Act) -> f32 {
    match act {
        Act::Shot | Act::Other => 1.4,
        Act::Walk => 1.8,
        Act::Zoom => 1.1,
        Act::Kill => 1.6,
    }
}

impl Running {
    fn new(game: Game, like: &Like) -> Running {
        // Ours is the colour that goes with our name here.
        let skin = game.skin(Who::Me) + 1;
        let mut skins = vec![like.color.to_owned(); skin];
        skins.extend(ROBOTS.map(|r| r.2.to_owned()));
        let mut show = Show::new(&skins, like.look);
        show.dress(like.ours);
        let mut it = Running { game, show, left: [0.0; 5], skin };
        it.stand(0);
        it
    }

    /// All of them but the first so many.
    fn stand(&mut self, without: usize) {
        let one = |i: usize| Person {
            who: Who::Bot(i),
            feet: ROBOTS[i].0,
            vel: [0.0; 3],
            yaw: EYE.1 + std::f64::consts::PI + ROBOTS[i].1,
            pitch: 0.0,
            skin: self.skin + i,
            air: 0.0,
            safe: false,
            team: None,
            run: 0.0,
        };
        let people = (without..ROBOTS.len()).map(one).collect();
        self.game.pose(EYE, people);
    }

    /// Where a look from our eye meets a wall, and which way that wall faces.
    fn wall(&self, dir: Vec3) -> (Vec3, Option<Vec3>) {
        let from = self.game.eye();
        let wall = nearest_wall(from, dir, &self.game.world.walls);
        let far = wall.map_or(FAR, |w| w.0);
        (std::array::from_fn(|i| from[i] + dir[i] * far), wall.map(|w| w.1))
    }

    fn play(&mut self, act: Act, look: Look) {
        self.left[act as usize] = lasts(act);
        match act {
            Act::Zoom | Act::Walk => {}
            Act::Shot => {
                let (to, normal) = self.wall(view_dir(EYE.1, EYE.2));
                let shot = News::Shot { by: Who::Me, from: self.game.eye(), to, normal };
                self.show.news(&self.game, &shot);
                self.game.reload = RAIL_COOLDOWN;
            }
            Act::Other => {
                let half = (f64::from(look.fov) / 2.0).tan();
                let (right, up) = ((HIT[0] * half * 16.0 / 9.0).atan(), (HIT[1] * half).atan());
                let (to, normal) = self.wall(view_dir(EYE.1 - right, EYE.2 + up));
                let [x, y, z] = ROBOTS[0].0;
                let shot = News::Shot { by: Who::Bot(0), from: [x, y + EYE_HEIGHT, z], to, normal };
                self.show.news(&self.game, &shot);
            }
            Act::Kill => {
                let (names, sides) = Default::default();
                let skins = [self.skin - 1, self.skin];
                let (killer, victim, at) = (Who::Me, Who::Bot(0), ROBOTS[0].0);
                let news = News::Kill { killer, victim, names, sides, skins, headshot: false, at };
                self.show.news(&self.game, &news);
                self.stand(1);
            }
        }
    }

    fn step(&mut self, clips: &Clips, dt: f32, like: &Like) {
        let gone = self.left[Act::Kill as usize] > 0.0;
        self.left.iter_mut().for_each(|t| *t = (*t - dt).max(0.0));
        if gone && self.left[Act::Kill as usize] == 0.0 {
            self.stand(0);
        }
        self.game.reload = (self.game.reload - f64::from(dt)).max(0.0);
        // Only the gun and the hands walk: a few steps, and to a stop.
        let left = f64::from(self.left[Act::Walk as usize]);
        let (ahead, right) = if left > 0.0 { (WALK, WALK * 0.4 * (left * 3.5).sin()) } else { (0.0, 0.0) };
        let (sin, cos) = EYE.1.sin_cos();
        self.game.me.vel = [cos * right - sin * ahead, 0.0, -sin * right - cos * ahead];
        self.show.highlight(like.bright);
        self.game.world.wear(&like.walls);
        self.show.step(&self.game, clips, dt, like.look, self.left[Act::Zoom as usize] > 0.25);
    }
}

impl Live {
    /// The page shows it here, in its own pixels, of which each is `scale` of the window's.
    pub fn show(&mut self, at: Rect, scale: f32) {
        self.at = Some(Rect::from_edges(at.x * scale, at.y * scale, (at.x + at.w) * scale, (at.y + at.h) * scale));
    }

    /// The page was built, and may not show it any more.
    pub fn hide(&mut self) {
        self.at = None;
    }

    pub fn play(&mut self, act: Act, look: Look) {
        if let Some(Street::Runs(r)) = &mut self.street {
            r.play(act, look);
        }
        if act == Act::Zoom {
            self.zooms = lasts(act);
        }
    }

    /// The picture is gone, and the page that showed it.
    pub fn put_away(&mut self, gpu: &aim_gpu::Gpu, paint: &mut aim_ui::Renderer) {
        if let Some(id) = self.id.filter(|_| std::mem::take(&mut self.kept)) {
            paint.set_texture(&gpu.device, id, None);
        }
    }

    /// For a match that stands still: what the settings say now.
    pub fn fov(&self) -> f32 {
        self.fov
    }

    pub fn wanted(&self) -> bool {
        self.at.is_some() && !matches!(self.street, Some(Street::Failed))
    }

    /// What the page shows there, once there is something.
    pub fn picture(&self) -> Option<TextureId> {
        self.id.filter(|_| self.drawn)
    }

    /// Once a frame. False when nothing of it is needed now.
    pub fn step(&mut self, on: On, clips: &Clips, dt: f32, like: &Like) -> bool {
        if on == On::Nothing {
            (self.street, self.at, self.canvas, self.drawn) = (None, None, None, false);
            (self.zooms, self.fov) = (0.0, like.look.fov);
            return false;
        }
        self.since += dt;
        self.zooms = (self.zooms - dt).max(0.0);
        let fov = if self.zooms > 0.25 { like.look.zoom_fov } else { like.look.fov };
        self.fov += (fov - self.fov) * (1.0 - (-18.0 * dt).exp());
        if on == On::Street {
            self.street = match self.street.take() {
                None if self.at.is_some() => Some(Street::Waits(WAIT)),
                Some(Street::Waits(t)) if t > dt => Some(Street::Waits(t - dt)),
                Some(Street::Waits(_)) => Some(Street::Loads(std::thread::spawn(|| World::load(MAP)))),
                Some(Street::Loads(job)) if job.is_finished() => match job.join() {
                    Ok(Ok(world)) => Some(Street::Runs(Box::new(Running::new(Game::on(world), like)))),
                    _ => Some(Street::Failed),
                },
                as_it_is => as_it_is,
            };
        }
        if let Some(Street::Runs(r)) = &mut self.street {
            r.step(clips, dt, like);
        }
        true
    }

    /// What to draw now, where and how large, if it is time for that. `over`: the match that runs behind
    /// the page.
    pub fn scene<'a>(
        &'a mut self,
        gpu: &aim_gpu::Gpu,
        paint: &mut aim_ui::Renderer,
        format: wgpu::TextureFormat,
        over: Option<Scene<'a>>,
    ) -> Option<(&'a wgpu::TextureView, (u32, u32), Scene<'a>)> {
        let at = self.at.filter(|_| !self.drawn || self.since >= EVERY)?;
        let scene = match &self.street {
            _ if over.is_some() => over?,
            Some(Street::Runs(r)) => r.show.scene(),
            _ => return None,
        };
        let [w, h] = [at.w, at.h].map(|v| (v.round() as u32).clamp(1, 4096));
        if self.canvas.as_ref().is_none_or(|c| c.size != (w, h)) {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("live picture"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            match self.id {
                Some(id) => paint.set_texture(&gpu.device, id, Some(&view)),
                None => self.id = Some(paint.add_texture(&gpu.device, &view)),
            }
            self.canvas = Some(Canvas { view, size: (w, h) });
        }
        (self.drawn, self.kept, self.since) = (true, true, 0.0);
        self.canvas.as_ref().map(|c| (&c.view, c.size, scene))
    }

    /// The graphics card is another one, or the pages' renderer: what was made for the last one is gone.
    pub fn forget(&mut self) {
        (self.canvas, self.id, self.drawn, self.kept) = (None, None, false, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::linear;

    #[test]
    fn a_change_is_acted_out_and_then_it_is_as_before() {
        let clips = Clips::new(&crate::picture::assets().unwrap().body);
        let look = Look { fov: 1.2, zoom_fov: 0.6, calm: false, fine: true, lined: false };
        let bright = linear("#ff00ff");
        let like = Like {
            look,
            ours: &Loadout::default(),
            color: "#3b82f6",
            bright: Some(bright),
            walls: WallLook::default(),
        };
        let mut it = Running::new(Game::on(World::load(MAP).unwrap()), &like);
        let steps = |it: &mut Running, seconds: f32| {
            (0..(seconds * 60.0) as u32).for_each(|_| it.step(&clips, 1.0 / 60.0, &like));
        };
        steps(&mut it, 0.1);
        let scene = it.show.scene();
        assert_eq!(scene.people.len(), 2);
        // The bright colour is theirs alone.
        assert_eq!(scene.people[0].dress().paint, ig_render::Paint::bright(bright));
        let ours = scene.hands.unwrap().owner.unwrap().dress;
        assert_eq!(ours.paint, ig_render::Paint::plain(linear("#3b82f6")));

        for act in [Act::Shot, Act::Other] {
            it.play(act, look);
            steps(&mut it, 0.05);
            assert_eq!(it.show.scene().beams.len(), 1, "{act:?}");
            steps(&mut it, 1.5);
            assert!(it.show.scene().beams.is_empty());
        }
        it.play(Act::Zoom, look);
        steps(&mut it, 0.5);
        assert!(it.show.scene().view.fov < 0.7);
        steps(&mut it, 1.0);
        assert!(it.show.scene().view.fov > 1.19);

        it.play(Act::Kill, look);
        steps(&mut it, 0.1);
        assert_eq!((it.show.scene().people.len(), it.show.scene().wrecks.len()), (1, 1));
        steps(&mut it, 1.6);
        assert_eq!(it.show.scene().people.len(), 2);
    }
}
