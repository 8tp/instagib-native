//! `src/game/hill/bots.ts` and `hill/spawning.ts`: where a bot wants to be in King of the Hill, and
//! where people come back in it. The rules themselves are `ig_sim::hill`.

use ig_sim::hill::{Hill, HillRules};
use ig_sim::maths::{hypot, hypot3, min, to_u32};
use ig_sim::spawns::{Place, can_see};
use ig_sim::{Arena, Vec3};

use crate::Objective;
use crate::nav::Nav;
use crate::path::{Search, Taste};

/// Metres of straight line a bot makes in a second.
const PACE: f64 = 6.5;
/// Milliseconds before a hill moves that whoever holds it leaves, and whoever fights for it.
const HOLDER_LEAVES: f64 = 1200.0;
const FIGHTER_LEAVES: f64 = 3000.0;

/// The way to the hill everybody should have, in metres; nearer than `NEAR` a spawn is on top of it; and
/// what each metre more or less than `WALK` costs.
const WALK: f64 = 32.0;
const NEAR: f64 = 14.0;
const PER_M: f64 = 0.6;

/// A hill as somewhere worth being.
pub fn objective(h: &Hill) -> Objective {
    Objective { pos: h.at, radius: min(h.size[0], h.size[1]) / 2.0, size: Some(h.size) }
}

/// No two bots decide alike: 0 to 1, the same for one bot and one hill.
fn mood(key: &str, turn: f64) -> f64 {
    let mut h = to_u32(turn * 2_654_435_761.0);
    for c in key.encode_utf16() {
        h = (h ^ u32::from(c)).wrapping_mul(16_777_619);
    }
    f64::from(h ^ h >> 13) / 4_294_967_296.0
}

/// On the hill in play, and in time on the way to the next one. Everybody but the one who holds it
/// leaves when the walk there would no longer pay; the holder stays for the last points. `now`: on the
/// clock of the rules. `key`: the web's name for the bot, `bot-0` and so on.
pub fn goal(r: &HillRules, now: f64, id: usize, side: usize, key: &str, pos: Vec3) -> Objective {
    let h = r.hill();
    let Some(next) = r.shown_next() else { return objective(h) };
    let left = r.moves_at - now;
    let leaves = if r.on.contains(&id) {
        left < match () {
            () if r.holder == Some(id) => HOLDER_LEAVES,
            () if r.side == Some(side) => f64::INFINITY,
            () => FIGHTER_LEAVES,
        }
    } else {
        let eta = (hypot(h.at[0] - pos[0], h.at[2] - pos[2]) / PACE) * 1000.0;
        left < eta + 2000.0 + mood(key, r.moves_at) * 4000.0
    };
    objective(if leaves { next } else { h })
}

/// From one spawn to one hill.
#[derive(Clone, Copy, Debug)]
struct Way {
    walk: f64,
    /// One sees the other.
    sees: bool,
}

impl Way {
    fn shut(&self) -> bool {
        self.sees || self.walk < NEAR
    }
}

/// From every spawn to every hill of a map, worked out once: make it where the [`Nav`] is made.
#[derive(Clone, Debug)]
pub struct HillWays(Vec<Vec<Way>>);

impl HillWays {
    pub fn new(arena: &Arena, nav: &Nav) -> HillWays {
        let mut search = Search::default();
        HillWays(arena.hills.iter().map(|h| ways_to(arena, nav, h, &mut search)).collect())
    }

    /// What the mode says about each spawn, for `Memory::choose_for` and [`crate::Squad::tick`]: none in
    /// sight of the hill in play or of the one that shows next, and about the same way for everybody.
    pub fn place<'a>(&'a self, r: &HillRules) -> impl Fn(usize) -> Place + use<'a> {
        let now = &self.0[r.at];
        let next = r.shows_next.then(|| &self.0[r.next]);
        move |i| Place {
            shut: now[i].shut() || next.is_some_and(|n| n[i].shut()),
            cost: min(30.0, (next.unwrap_or(now)[i].walk - WALK).abs() * PER_M),
        }
    }
}

fn ways_to(arena: &Arena, nav: &Nav, h: &Hill, search: &mut Search) -> Vec<Way> {
    let goal = nav.nearest(h.at, 4.0, true);
    let spots = [[0.0, 0.0], [0.4, 0.4], [-0.4, 0.4], [0.4, -0.4], [-0.4, -0.4]]
        .map(|[a, b]| [h.at[0] + a * h.size[0], h.at[1], h.at[2] + b * h.size[1]]);
    let way = |(s, node): (&Vec3, &Option<u32>)| {
        let found = node.zip(goal).is_some_and(|(from, to)| search.find(nav, from, to, Taste::PLAIN));
        let steps = search.path.windows(2).map(|w| {
            let (a, b) = (nav.at(w[0]), nav.at(w[1]));
            hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2])
        });
        let walk = if found { steps.fold(0.0, |sum, d| sum + d) } else { f64::INFINITY };
        let sees = spots.iter().any(|c| can_see(*c, *s, &arena.boxes) || can_see(*s, *c, &arena.boxes));
        Way { walk, sees }
    };
    arena.spawns.iter().zip(&nav.spawn_nodes).map(way).collect()
}
