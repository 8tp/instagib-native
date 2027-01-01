//! One picture of being there: who stands where and how, and where it is taken from. In the order of
//! the web game's `game.ts`: the two who trade, the seats, the camera, everybody else, the residents,
//! and whom we look at.

use ig_sim::{Aabb, Vec3};

use super::signs::{Lens, Signs};
use super::{Inside, Place};
use crate::battle::beats::beat_at;
use crate::battle::stand::{For, OVER_ALL, pose_of};
use crate::folk::crowd::Show;
use crate::folk::greet::{GREETING, Greet, Near};
use crate::pose::Pose;
use crate::seam::{Body, Drawn, Frame, Left, Resident, Want};
use crate::tables::{Seat, tables};
use crate::view::car::spot_before;
use crate::view::facing::{Looker, Person};
use crate::view::pair::Room;
use crate::view::seat::Sitter;
use crate::view::shoulder::Eyes;
use crate::view::trade::in_the_way;
use crate::view::{EYE, Shot, len, minus, tan};
use crate::wire::{Seen, Who, Won};

/// Positions a second the game sends, one each tick.
const TICKS: f64 = 64.0;
/// Over the heads of two who trade.
const OVER: f64 = 2.42;
/// Round one of ours that is out of the picture: its shadow may still be in it.
const BESIDE: f64 = 3.0;
/// How far into it we begin to stand with somebody and to sit, so that two don't move alike.
const OURS: [f64; 2] = [7.0, 3.0];

impl Inside {
    pub fn frame(&mut self, f: &Frame, out: &mut Drawn) {
        if self.ground.is_none() {
            return;
        }
        (self.feet, self.yaw) = (f.feet, self.looks(f));
        (self.playing, self.aspect) = (f.playing, f.size[0] / f.size[1].max(1.0));
        self.meet(f);
        self.honk(f.now);
        self.hall(f);
        self.two(f);
        self.sitting(f);
        self.picture(f, out);
        self.bodies(f, out);
        self.folk(f, out);
        self.around(f);
        self.tags(f, out);
        out.yaw = if self.pair.busy() { self.pair.yaw[0] } else { f.taunt.unwrap_or(f.yaw) };
        out.every = self.every(f.feet);
        out.wants.append(&mut self.wants);
    }

    fn looks(&mut self, f: &Frame) -> f64 {
        if f.yaw != self.yaw && self.there() {
            self.talk.awake();
        }
        f.yaw
    }

    /// Who is there, and who has gone since.
    fn meet(&mut self, f: &Frame) {
        let Inside { places, talk, corner, left, battle, pair, .. } = self;
        // Kept while their battle goes on.
        let fights = |id: &str| {
            let on = |b: &Seen| b.a.id == id || b.b.id == id;
            battle.seen.values().any(on) || pair.fighting() && pair.id == id
        };
        places.retain(|id, place| {
            if f.others.iter().any(|o| o.id == id) {
                return true;
            }
            if let Some(p) = talk.people.get(id).filter(|_| fights(id)) {
                let body = Body { feet: place.feet, yaw: place.yaw, pitch: 0.0, pose: None, plate: true, shown: true };
                left.insert(id.clone(), Left { id: id.clone(), name: p.name.clone(), looks: p.looks.clone(), body });
            }
            talk.lost(id);
            corner.lost(id);
            false
        });
        for o in f.others {
            let now = Place { feet: o.feet, yaw: o.yaw, pitch: o.pitch };
            match places.get_mut(o.id) {
                Some(place) => *place = now,
                None => {
                    left.remove(o.id);
                    places.insert(o.id.into(), now);
                }
            }
        }
        left.retain(|id, _| fights(id));
    }

    /// Where somebody really is.
    fn place_of(&self, id: &str) -> Option<Place> {
        let gone = || self.left.get(id).map(|l| Place { feet: l.body.feet, yaw: l.body.yaw, pitch: 0.0 });
        self.places.get(id).copied().or_else(gone)
    }

    /// Open or shut: the server says it, and so does the setting.
    fn hall(&mut self, f: &Frame) {
        let open = f.games && (self.corner.open || !self.there());
        if self.hall == Some(open) {
            return;
        }
        let first = self.hall.replace(open).is_none();
        self.wants.push(Want::Hall { open });
        if let Some(g) = &mut self.ground {
            g.lot.clone_from(if open { &g.open } else { &g.shut });
        }
        if open {
            return;
        }
        self.corner.stand();
        self.seat_view.swing.on = false;
        // Nobody is shut in.
        if let Some(feet) = out_of(f.feet, &self.walls().boxes).filter(|_| !first || self.there()) {
            self.wants.push(Want::Stand { feet, yaw: f.yaw });
        }
    }

    /// We and the one we trade with, from where both really are.
    fn two(&mut self, f: &Frame) {
        if !self.pair.active() {
            return;
        }
        let them = self.place_of(&self.pair.id).map(|p| p.feet);
        let here = self.places.contains_key(&self.pair.id);
        let Inside { pair, battle, ground, grounds, me, .. } = self;
        let Some(lot) = ground.as_ref().map(|g| &g.lot) else { return };
        if let Some(fight) = battle.fight.as_deref().filter(|_| !pair.fighting())
            && let Some(mine) = battle.seen.get(&fight.show.battle)
        {
            pair.fight(grounds.of(mine, lot), mine.a.id == *me);
        }
        if !here {
            if !pair.fighting() {
                pair.over();
            }
            if !pair.view.swing.active() {
                *pair = Default::default();
                return;
            }
        }
        pair.step(f.feet, them, f.dt, &lot.boxes);
        if let Some(fight) = battle.fight.as_deref().filter(|_| pair.fighting()) {
            let (show, t) = (&fight.show, battle.time());
            let n = show.rounds.len() as u32;
            let won = |ours: bool| match show.won {
                Won::Both => For::Both,
                Won::You if ours => For::Me,
                Won::They if !ours => For::Me,
                _ => For::Them,
            };
            let pose = |ours| pose_of(show.start_at, n, t, Some(won(ours)));
            let called = beat_at(show.start_at, n, t).called;
            pair.call([pose(true), pose(false)], called.then_some(show.won != Won::They));
        }
    }

    fn sitting(&mut self, f: &Frame) {
        let Inside { sitters, corner, places, me, sat_from, .. } = self;
        let at = |id: &str| if id == me { *sat_from } else { places.get(id).map(|p| (p.feet, p.yaw)) };
        sitters.step(corner, at, f.dt);
    }

    /// Where the picture is taken from, and whether we are in it.
    fn picture(&mut self, f: &Frame, out: &mut Drawn) {
        let aspect = f.size[0] / f.size[1].max(1.0);
        let eye = [f.feet[0], f.feet[1] + EYE, f.feet[2]];
        let cards = self.pair.active() && self.behind_cards(&self.pair.id, f.clock);
        let mut shot = Shot { at: eye, yaw: f.yaw, pitch: f.pitch, fov: f.fov };
        let Inside { shoulder, pair, seat_view, car_view, battle, sitters, ground, me, .. } = self;
        let Some(boxes) = ground.as_ref().map(|g| &g.lot.boxes) else { return };
        if shoulder.active() {
            let tall = tan(f.fov);
            let eyes = Eyes { at: eye, vel: f.vel, yaw: f.yaw, pitch: f.pitch, edges: [tall, tall * aspect] };
            shoulder.place(&eyes, f.dt, boxes, f.taunt.is_some(), f.calm);
            shot.at = shoulder.at;
        }
        let stands = Body {
            feet: [f.feet[0], f.feet[1] + f.lag, f.feet[2]],
            yaw: f.taunt.unwrap_or(f.yaw),
            pitch: if f.taunt.is_some() { 0.0 } else { f.pitch },
            pose: None,
            plate: false,
            shown: shoulder.seen,
        };
        out.me = shoulder.active().then_some(stands);
        out.eyes = !shoulder.active();
        if pair.active() {
            shot = pair.place(&shot, Room { boxes, aspect }, f.dt, f.calm);
            if let Some(fight) = battle.fight.as_deref().filter(|_| pair.fighting() && !f.calm) {
                let show = &fight.show;
                shot.fov *= beat_at(show.start_at, show.rounds.len() as u32, battle.time()).push();
            }
            let pose = pair.pose.map(|p| (p[0], OURS[0]));
            let plate = pair.view.swing.out >= 0.5 && !cards;
            let me = Body { feet: pair.at[0], yaw: pair.yaw[0], pitch: 0.0, pose, plate, shown: true };
            out.me = Some(Body { shown: apart(&shot, me.feet), ..me });
            out.eyes = !pair.view.swing.active() && out.eyes;
        } else if seat_view.swing.active() {
            shot = seat_view.place(&shot, boxes, f.dt, f.calm);
            if let Some(s) = sitters.of(me) {
                let body = Body {
                    feet: s.at,
                    yaw: s.yaw,
                    pitch: 0.0,
                    pose: posed(s).map(|p| (p.0, OURS[1])),
                    plate: false,
                    shown: true,
                };
                out.me = Some(Body { shown: apart(&shot, f.feet), ..body });
            }
            out.eyes = !seat_view.swing.active() && out.eyes;
        } else if car_view.swing.active() {
            shot = car_view.place(&shot, boxes, aspect, f.dt, f.calm);
            // We stand where one looks from.
            out.me = None;
            out.eyes = !car_view.swing.active() && out.eyes;
        }
        out.eyes &= f.taunt.is_none();
        (out.shot, self.shot) = (shot, shot);
    }

    /// Somebody would stand before those we look at from beside them.
    fn in_their_way(&self, feet: Vec3) -> bool {
        if self.seat_view.swing.active() {
            return self.seat_view.covers(feet);
        }
        if self.car_view.swing.active() {
            return self.car_view.covers(feet);
        }
        let Some(shot) = self.pair.view.shot.filter(|_| self.pair.view.swing.out > 0.6) else { return false };
        in_the_way(feet, &shot, self.pair.at[0], self.pair.at[1], false)
    }

    /// The cards of a battle turn before their name.
    fn behind_cards(&self, id: &str, clock: f64) -> bool {
        let covers = |start, rounds, t| beat_at(start, rounds, t).covers_names();
        if let Some(fight) = self.battle.fight.as_ref().filter(|_| self.pair.fighting() && id == self.pair.id) {
            return covers(fight.show.start_at, fight.show.rounds.len() as u32, self.battle.time());
        }
        let on = |b: &&Seen| b.a.id == id || b.b.id == id;
        self.battle.seen.values().find(on).is_some_and(|b| covers(b.start_at, b.rounds, clock))
    }

    fn body(&mut self, id: &str, at: Place, f: &Frame) -> Body {
        let plate = !self.behind_cards(id, f.clock);
        let free = Body { feet: at.feet, yaw: at.yaw, pitch: at.pitch, pose: None, plate, shown: true };
        if self.pair.active() && self.pair.id == id {
            let pose = self.pair.pose.map(|p| (p[1], 0.0));
            return Body { feet: self.pair.at[1], yaw: self.pair.yaw[1], pitch: 0.0, pose, ..free };
        }
        let Inside { stands, grounds, battle, ground, .. } = self;
        let stood = ground
            .as_ref()
            .and_then(|g| stands.place(id, at.feet, at.yaw, &battle.seen, grounds, f.clock, &g.lot, f.dt));
        let sits = self.sitters.of(id);
        let pose = match (&stood, sits) {
            (Some(s), _) => Some((s.pose, 0.0)),
            (None, Some(s)) => posed(s),
            // (With somebody, or at a car.)
            _ => self.talk.people.get(id).is_some_and(|p| p.busy).then_some((Pose::Trade, 0.0)),
        };
        let body = match (stood, sits) {
            (Some(s), _) => Body { feet: s.feet, yaw: s.yaw, pose, ..free },
            (None, Some(s)) => Body { feet: s.at, yaw: s.yaw, pitch: 0.0, pose, ..free },
            _ => Body { pose, ..free },
        };
        Body { shown: !self.posing() || !self.in_their_way(body.feet), ..body }
    }

    fn bodies(&mut self, f: &Frame, out: &mut Drawn) {
        out.others.clear();
        for o in f.others {
            let body = self.body(o.id, Place { feet: o.feet, yaw: o.yaw, pitch: o.pitch }, f);
            out.others.push(body);
        }
        out.left.clear();
        if self.left.is_empty() {
            return;
        }
        let gone: Vec<Who> = self.left.keys().cloned().collect();
        for id in gone {
            let Some(mut left) = self.left.get(&id).cloned() else { continue };
            let at = Place { feet: left.body.feet, yaw: left.body.yaw, pitch: 0.0 };
            left.body = self.body(&id, at, f);
            out.left.push(left);
        }
    }

    /// Where somebody is drawn: us, the one we trade with, anybody else. `drawn`: this frame's.
    pub fn feet_of(&self, id: &str, f: &Frame, drawn: &Drawn) -> Option<Vec3> {
        if id == self.me {
            return Some(if self.pair.active() { self.pair.at[0] } else { f.feet });
        }
        if let Some(i) = f.others.iter().position(|o| o.id == id) {
            return drawn.others.get(i).map(|b| b.feet);
        }
        drawn.left.iter().find(|l| l.id == id).map(|l| l.body.feet)
    }

    /// The battles in the lot, for our robots who gather there: around where the two are drawn.
    fn shows(&mut self, clock: f64) -> Vec<Show> {
        let Inside { battle, grounds, ground, .. } = self;
        let Some(lot) = ground.as_ref().map(|g| &g.lot) else { return Vec::new() };
        let time = battle.time();
        let show = |b: &Seen| {
            let at = grounds.of(b, lot).map_or(b.at.into(), |g| g.mid);
            // Ours may have been cut short.
            if let Some(f) = battle.fight.as_deref().filter(|f| f.show.battle == b.id) {
                let tiers = f.show.rounds.iter().map(|r| r.you.tier.max(r.they.tier)).collect();
                return Show { id: b.id, at, start: f.show.start_at, rounds: b.rounds, clock: time, tiers };
            }
            let tiers = b.drops.iter().map(|d| d.a.tier.max(d.b.tier)).collect();
            Show { id: b.id, at, start: b.start_at, rounds: b.rounds, clock, tiers }
        };
        battle.seen.values().map(show).collect()
    }

    /// Our own robots who live there.
    fn folk(&mut self, f: &Frame, out: &mut Drawn) {
        let all = &tables().places.residents;
        let sec = f.clock / 1000.0;
        let shows = if f.fine { self.shows(f.clock) } else { Vec::new() };
        let ours = if self.pair.active() { self.pair.at[0] } else { f.feet };
        let people = out.others.iter().filter(|b| b.shown).map(|b| b.feet);
        let people: Vec<Vec3> = people.chain(out.left.iter().map(|l| l.body.feet)).chain([ours]).collect();
        let Inside { crowd, ground, .. } = self;
        if let Some(g) = ground {
            crowd.step(f.dt, sec, &shows, self.shot.at, &people, &g.lot.boxes);
        }
        self.greets.resize(all.len(), Greet::default());
        out.residents.resize(all.len(), Resident::default());
        let lens = Lens { shot: self.shot, size: f.size };
        for (i, r) in all.iter().enumerate() {
            let now = self.crowd.at(i, sec);
            let mid = [now.feet[0], now.feet[1] + 1.0, now.feet[2]];
            let hidden = self.posing() && self.in_their_way(now.feet);
            let shown = lens.sees(mid, BESIDE) && !hidden;
            if !shown {
                out.residents[i] = Resident { feet: now.feet, yaw: now.yaw, ..Resident::default() };
                continue;
            }
            let person = people.iter().copied().min_by(|a, b| {
                let far = |p: &Vec3| len(minus(*p, now.feet));
                far(a).total_cmp(&far(b))
            });
            let show = self.crowd.sees(i, now.feet);
            let once = tables().motions.get(usize::from(now.motion)).is_some_and(|m| m.once.is_some());
            let greet = &mut self.greets[i];
            greet.step(&Near { feet: now.feet, yaw: now.yaw, person, show, once }, f.now, f.dt);
            let (motion, since) = match greet.greets(f.now).filter(|t| *t < GREETING) {
                Some(since) => (tables().greeting[r.habit as usize], since),
                None => (now.motion, now.since),
            };
            out.residents[i] = Resident { feet: now.feet, yaw: now.yaw, head: greet.head, motion, since, shown };
        }
    }

    /// Whom and what we look at, and where the page's boxes go.
    fn around(&mut self, f: &Frame) {
        let (posing, there) = (self.posing(), self.there());
        let Inside { facing, talk, places, crowd, ground, .. } = self;
        let Some(boxes) = ground.as_ref().map(|g| &g.lot.boxes) else { return };
        if posing {
            facing.clear();
        } else {
            let me = Looker { feet: f.feet, from: self.shot.at, yaw: f.yaw, pitch: f.pitch };
            let people = places.iter().filter(|(id, _)| talk.people.contains_key(*id));
            let people = people.map(|(id, p)| Person { id, bot: false, feet: p.feet });
            let sec = f.clock / 1000.0;
            let ours = tables().places.residents.iter().enumerate();
            let ours = ours.map(|(i, r)| Person { id: &r.name, bot: true, feet: crowd.at(i, sec).feet });
            facing.update(&me, people.chain(ours), boxes, f.dt);
        }
        // Somebody we look at comes first.
        let free = !posing && f.playing && self.facing.at.as_ref().is_none_or(|(_, bot)| *bot) && there;
        let open = free && self.hall == Some(true);
        self.seat_near = if open { self.corner.before(f.feet, f.yaw, boxes, self.seat_near) } else { None };
        let spots = &tables().places.stalls;
        self.spot_near = if free { spot_before(f.feet, f.yaw, spots, self.spot_near) } else { None };
        self.signs = self.boxes_at(f);
        let to = self.guide.to.as_ref().and_then(|id| self.places.get(id)).map(|p| p.feet);
        self.guide.step(to, f.feet, f.yaw, self.pair.active(), f.now);
    }

    fn boxes_at(&self, f: &Frame) -> Signs {
        let lens = Lens { shot: self.shot, size: f.size };
        let mut signs = Signs::default();
        if let Some(p) = self.facing.at.as_ref().and_then(|(id, _)| self.places.get(id)) {
            signs.near = lens.beside(p.feet, 1.75);
        }
        if self.pair.active() && self.pair.view.swing.out > 0.8 {
            let fights = self.pair.fighting();
            let up = if fights { OVER_ALL } else { OVER };
            signs.heads = self.pair.at.map(|at| lens.place(at, up));
            if fights {
                signs.cases = self.pair.cases().map(|at| lens.place(at, 0.78));
            }
        }
        signs.seat = self.seat_near.and_then(|n| tables().places.seats.get(n)).and_then(|s| lens.place(key_at(s), 0.0));
        signs
    }

    /// How many ticks there are between two of our positions: each one counts on the course, where the
    /// server takes the time by them.
    fn every(&self, feet: Vec3) -> u32 {
        use crate::wire::Run;
        let Some(joined) = &self.here.joined else { return 1 };
        let start = &tables().places.course.start;
        let near = (0..3).all(|i| feet[i] > start.min[i] - 1.0 && feet[i] < start.max[i] + 1.0);
        if near || matches!(self.here.run, Some(Run::Start { .. } | Run::Gate { .. })) || joined.up <= 0.0 {
            return 1;
        }
        (TICKS / joined.up).round().max(1.0) as u32
    }
}

/// Not everybody begins at the same moment.
fn posed(s: &Sitter) -> Option<(Pose, f64)> {
    Some((s.pose(), s.seat as f64 * 1.7))
}

/// The picture is not taken from inside them.
fn apart(shot: &Shot, feet: Vec3) -> bool {
    let off = minus(shot.at, feet);
    len([off[0], (off[1] - 1.8).max(0.0), off[2]]) >= 0.6
}

/// Where the key for a seat stands.
fn key_at(s: &Seat) -> Vec3 {
    match &s.screen {
        Some(screen) => [screen.at[0], screen.at[1] - 0.62, screen.at[2]],
        None => [s.at[0] - s.yaw.sin() * 0.9, s.at[1] + 1.05, s.at[2] - s.yaw.cos() * 0.9],
    }
}

/// Where somebody goes when the shutters come down. None: they are not in there.
fn out_of(p: Vec3, boxes: &[Aabb]) -> Option<Vec3> {
    let room = &tables().places.casino.room;
    let (x, z) = (p[0], p[2]);
    let inside = x >= room.min[0] && x <= room.max[0] + 0.5 && z >= room.min[2] && z <= room.max[2] + 0.5;
    if !inside || p[1] > room.max[1] {
        return None;
    }
    let x0 = x.clamp(room.min[0] + 1.5, room.max[0] - 1.5);
    let blocks = |b: &Aabb, x: f64, z: f64| {
        let across = x > b.min[0] - 0.5 && x < b.max[0] + 0.5 && z > b.min[2] - 0.5 && z < b.max[2] + 0.5;
        across && b.max[1] > 0.05 && b.min[1] < 1.9
    };
    for z in [1.6, 2.4, 3.2, 4.0] {
        for x in [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0] {
            let (x, z) = (x0 + x, room.max[2] + z);
            if !boxes.iter().any(|b| blocks(b, x, z)) {
                return Some([x, 0.001, z]);
            }
        }
    }
    Some([x0, 0.001, room.max[2] + 2.4])
}
