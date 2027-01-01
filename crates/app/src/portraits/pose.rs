//! Who or what one of the small pictures shows, and how: `Studio.make` and `Studio.item` of the web game.
//! Where its cameras stand, and when a taunt looks most like itself, is in `portraits.json`, which our
//! exporter writes (`tools/export/portraits.ts`).

use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::LazyLock;

use ig_items::{Loadout, Look, Slot};
use ig_render::moments::{Block, Played};
use ig_render::{Camera, Figure, GunLook, Mat4, Now, Number, Posed, Still, Subject, Thing, Trigger, people, placed};
use ig_shell::portrait::{Person, Portrait};
use serde::Deserialize;

use super::cut::Form;
use crate::fx::{Fx, Ground, Much, Spawn, V3};
use crate::people::worn;
use crate::show::linear;

#[derive(Deserialize)]
struct Table {
    views: HashMap<String, View>,
    /// Seconds into each taunt.
    taunts: HashMap<String, f32>,
    /// Seconds after somebody came.
    spawn: f32,
    /// How the gun lies whose marks are to be seen, and how a car stands.
    gun: [f32; 16],
    car: f32,
    podium: [Place; 3],
    boxes: Vec<Box3>,
    /// Where the numbers are, and how large.
    planes: Vec<[f32; 4]>,
    ink: V3,
    name_half: f32,
}

/// A picture in the pixels of the web game, and its camera.
#[derive(Clone, Copy, Deserialize)]
struct View {
    w: u32,
    h: u32,
    look: V3,
    dist: f32,
    #[serde(default)]
    up: f32,
    fov: f32,
    /// How far whoever it shows is turned away from us.
    #[serde(default)]
    turn: f32,
    #[serde(default)]
    long: bool,
    /// So many sixtieths of a second what somebody wears has swung by then.
    steps: u32,
}

#[derive(Deserialize)]
struct Place {
    at: V3,
    yaw: f32,
    taunt: String,
    t: f32,
}

#[derive(Deserialize)]
struct Box3 {
    middle: V3,
    size: V3,
    color: V3,
}

static ALL: LazyLock<Table> =
    LazyLock::new(|| serde_json::from_str(include_str!("../portraits.json")).expect("our exporter writes it"));

/// None has a longer side than this.
const LONGEST: f32 = 1280.0;
const STEP: f32 = 1.0 / 60.0;
/// So finely the web game goes on with what flies about.
const FINE: f32 = 1.0 / 120.0;
/// A robot holds its gun a little down.
const PITCH: f32 = -0.05;
/// Where what moves by itself is, in seconds.
const TIME: f32 = 0.0;
const SEED: f32 = 0.3;
const HERE: V3 = [0.0; 3];

/// How many times as fine as the web game's: as large as the pages show it on a 4K screen, where the web
/// game's are stretched. All that were drawn stay in memory, so none is finer than that.
fn finer(what: &Portrait) -> f32 {
    match what {
        Portrait::Head(_) => 1.0,
        Portrait::Item { .. } => 1.25,
        Portrait::Podium { .. } => 1.17,
        Portrait::Bust(_) | Portrait::Robot { .. } => 1.5,
    }
}

/// Everything one of them takes, made once. What is on it may still have to be fetched.
pub struct Sitter {
    pub form: Form,
    size: (u32, u32),
    camera: Camera,
    what: What,
}

enum What {
    Robot { who: Box<Figure>, body: bool },
    Came { who: Box<Figure>, fx: Box<Fx> },
    Gun(GunLook),
    Car(String, V3),
    Podium { people: Vec<Figure>, blocks: Vec<Block>, numbers: Vec<Number> },
}

fn hex(color: u32) -> V3 {
    linear(&format!("{color:06x}"))
}

fn figure(who: &Person) -> Figure {
    let mut dress = worn(&who.looks, "").seen(None, None, hex(who.color));
    // As `people::own_spots`.
    dress.spots = who.spots as f32 / 9973.0;
    let mut new = Figure::new(&dress, SEED, false);
    new.close = true;
    new
}

fn plain(color: u32, looks: Loadout) -> Person {
    Person { looks, color, spots: 0 }
}

/// Without a gun.
fn stands(who: &mut Figure, view: &View) {
    (0..view.steps).for_each(|_| who.stand(HERE, view.yaw(), false, false, STEP));
}

/// Frozen so many seconds into a taunt, while what they wear swings.
fn strikes(who: &mut Figure, (taunt, at): (&str, f32), steps: u32, feet: V3, yaw: f32) {
    let which = people().taunt(taunt);
    let armed = Figure::armed_for(which);
    for _ in 0..steps {
        who.strike(which, at);
        who.stand(feet, yaw, armed, false, STEP);
    }
    who.strike(which, at);
    who.stand(feet, yaw, armed, false, 0.0);
}

impl View {
    fn named(name: &str) -> View {
        // A test asks for every one of them.
        ALL.views[name]
    }

    fn of(slot: Slot, look: &Look) -> Option<View> {
        Some(View::named(match slot {
            Slot::Back if ALL.views.contains_key(&look.id) => &look.id,
            Slot::Back => "back",
            Slot::Hat => "hat",
            Slot::Face => "face",
            Slot::Spawn => "spawn",
            Slot::Emote => "emote",
            Slot::Car => "car",
            Slot::Mark => "mark",
            _ => return None,
        }))
    }

    fn camera(&self, roll: f32) -> Camera {
        let View { look, dist, up, fov, .. } = *self;
        Camera { look, dist, up, fov: fov.to_radians(), roll }
    }

    fn yaw(&self) -> f32 {
        PI + self.turn
    }
}

impl Sitter {
    /// `roll`: as the last one of it asked for. None: nothing that is ever drawn here.
    pub fn of(what: &Portrait, roll: f32) -> Option<Sitter> {
        let finer = finer(what);
        let mut over = None;
        let (view, what) = match what {
            Portrait::Head(who) | Portrait::Bust(who) => {
                let view = View::named(if matches!(what, Portrait::Head(_)) { "head" } else { "bust" });
                let mut who = Box::new(figure(who));
                stands(&mut who, &view);
                (view, What::Robot { who, body: true })
            }
            Portrait::Robot { who, taunt, turn, px } => {
                let view = View { turn: *turn, w: *px, h: *px, ..View::named("robot") };
                let mut who = Box::new(figure(who));
                match taunt {
                    Some((id, at)) => strikes(&mut who, (id, *at), View::named("emote").steps, HERE, view.yaw()),
                    None => {
                        let now = Now { feet: HERE, yaw: view.yaw(), pitch: PITCH, floor: [0.0; 2] };
                        (0..view.steps).for_each(|_| who.step(&now, HERE, false, STEP));
                    }
                }
                (view, What::Robot { who, body: true })
            }
            Portrait::Podium { three, beat } => {
                let view = View::named("podium");
                let camera = view.camera(0.0);
                let at = |x: f32| camera.sees([x, 1.6, 0.0], view.w as f32 / view.h as f32)[0];
                over = Some(
                    ALL.podium.each_ref().map(|p| [0.0, -ALL.name_half, ALL.name_half].map(|by| at(p.at[0] + by))),
                );
                let stand = |(place, who): (&Place, &Option<Person>)| {
                    let mut who = figure(who.as_ref()?);
                    strikes(&mut who, (&place.taunt, place.t + beat), view.steps, place.at, place.yaw);
                    Some(who)
                };
                let people = ALL.podium.iter().zip(three).filter_map(stand).collect();
                let blocks = ALL.boxes.iter().map(|b| Block::new(b.middle, b.size, b.color)).collect();
                let number =
                    |(i, [x, y, z, size]): (usize, &[f32; 4])| Number::new(i + 1, [*x, *y, *z], *size, ALL.ink);
                let numbers = ALL.planes.iter().enumerate().map(number).collect();
                (view, What::Podium { people, blocks, numbers })
            }
            Portrait::Item { slot, look, color, on } => {
                let view = View::of(*slot, look)?;
                let mut looks = Loadout::default();
                looks.set(*slot, Some(look.clone()));
                let what = match slot {
                    Slot::Mark => {
                        looks.set(Slot::Finish, on.as_ref().map(|id| Look { id: id.clone(), ..Look::default() }));
                        What::Gun(worn(&looks, "").dress.gun)
                    }
                    Slot::Car => What::Car(look.id.clone(), hex(*color)),
                    Slot::Emote => {
                        let mut who = Box::new(figure(&plain(*color, Loadout::default())));
                        let at = ALL.taunts.get(&look.id).copied().unwrap_or(0.8);
                        strikes(&mut who, (&look.id, at), view.steps, HERE, view.yaw());
                        What::Robot { who, body: true }
                    }
                    Slot::Spawn => {
                        let mut who = Box::new(figure(&plain(*color, Loadout::default())));
                        stands(&mut who, &view);
                        let much = Much { calm: false, fine: true };
                        let mut fx = Box::new(Fx::new(much));
                        fx.came(Spawn::of(&look.id), HERE, false);
                        let eye = [view.look[0], view.look[1] + view.up, view.look[2] + view.dist];
                        let steps = (ALL.spawn / FINE).round() as u32;
                        (0..steps).for_each(|_| fx.go_on(Ground::PAGE, eye, much, FINE));
                        What::Came { who, fx }
                    }
                    _ => {
                        let mut who = Box::new(figure(&plain(*color, looks)));
                        stands(&mut who, &view);
                        What::Robot { who, body: false }
                    }
                };
                (view, what)
            }
        };
        let fine = finer.min(LONGEST / view.w.max(view.h) as f32).max(1.0);
        let size = [view.w, view.h].map(|v| (v as f32 * fine).round() as u32);
        let form = Form { long: view.long && roll == 0.0, over };
        Some(Sitter { form, size: size.into(), camera: view.camera(roll), what })
    }

    pub fn still(&self) -> Still<'_> {
        let what = match &self.what {
            What::Robot { who, body } => Posed::One(Subject::Robot { who, body: *body }),
            What::Came { who, fx } => Posed::One(Subject::Played(Played {
                who: Some(who),
                beams: fx.beams(),
                wrecks: fx.wrecks(),
                paper: fx.paper(),
                moments: fx.moments(),
            })),
            What::Gun(look) => {
                let place: Mat4 = std::array::from_fn(|c| std::array::from_fn(|r| ALL.gun[c * 4 + r]));
                // It has just been fired: a gun that is told it has no charge takes it for that.
                let trigger = Trigger { charge: 0.0, since_shot: 0.0, ..Trigger::READY };
                Posed::One(Subject::Gun { place, look: *look, trigger })
            }
            What::Car(id, color) => {
                let place = placed(HERE, [0.0, ALL.car, 0.0], 1.0);
                Posed::One(Subject::Thing { place, what: Thing::Car(id, *color) })
            }
            What::Podium { people, blocks, numbers } => Posed::Podium { people, blocks, numbers },
        };
        Still { size: self.size, camera: self.camera, what, time: TIME }
    }
}
