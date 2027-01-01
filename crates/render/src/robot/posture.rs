//! A pose in few words, and the bones that follow from it: what the walk, the aim and a taunt write
//! down, and what turns it into a body (`character/pose.ts`).

use serde::Deserialize;

use super::People;
use super::rig::{BONES, Rig, bone};
use crate::math::{Quat, STILL, V3, about, both, long, minus, mixed, plus, slerp, turned, undone, yxz};

/// How a hand is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HandTurn {
    /// Bent at the wrist, as `turns` says.
    Bent,
    /// Turned like this in the space the hands are in.
    Held(Quat),
    /// The same as angles, as a taunt writes them.
    Angles(V3),
}

/// Left and right go in this order.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Angles of the middle bones; of a hand from its arm; of a foot from the ground.
    pub turns: [V3; BONES],
    pub root: V3,
    pub hips: V3,
    pub hand: [V3; 2],
    pub elbow: [V3; 2],
    pub foot: [V3; 2],
    pub knee: [V3; 2],
    /// The hands are told from `anchor`, a point of the chest, along the aim. Else they ride the
    /// chest, told as on the resting body.
    pub aimed: bool,
    pub aim: f32,
    pub anchor: V3,
    pub hand_turn: [HandTurn; 2],
    /// How much the left hand goes where the right one takes it, and its place there.
    pub ride: f32,
    pub ride_at: V3,
    pub ride_turn: Quat,
}

/// As the exporter writes it.
#[derive(Debug, Deserialize)]
pub struct Written {
    turns: Vec<f32>,
    root: V3,
    hips: V3,
    hand: [V3; 2],
    elbow: [V3; 2],
    foot: [V3; 2],
    knee: [V3; 2],
}

impl Spec {
    pub fn new(w: &Written) -> Spec {
        Spec {
            turns: std::array::from_fn(|b| std::array::from_fn(|i| w.turns[b * 3 + i])),
            root: w.root,
            hips: w.hips,
            hand: w.hand,
            elbow: w.elbow,
            foot: w.foot,
            knee: w.knee,
            aimed: false,
            aim: 0.0,
            anchor: [0.0; 3],
            hand_turn: [HandTurn::Bent; 2],
            ride: 0.0,
            ride_at: [0.0; 3],
            ride_turn: STILL,
        }
    }

    pub fn add(&mut self, bone: usize, by: V3) {
        self.turns[bone] = plus(self.turns[bone], by, 1.0);
    }

    fn hands_frame(&self, chest: Quat) -> Quat {
        if self.aimed { about([1.0, 0.0, 0.0], self.aim) } else { chest }
    }

    fn wrist(&self, people: &People, side: usize, (at, turn): (V3, Quat)) -> V3 {
        let hand = self.hand[side];
        if self.aimed {
            let from = plus(at, turned(turn, self.anchor), 1.0);
            plus(from, turned(self.hands_frame(turn), hand), 1.0)
        } else {
            plus(at, turned(turn, minus(hand, people.rest[bone::CHEST])), 1.0)
        }
    }

    fn hand(&self, rig: &Rig, side: usize, chest: Quat) -> Quat {
        match self.hand_turn[side] {
            HandTurn::Angles(e) => both(self.hands_frame(chest), yxz(e)),
            HandTurn::Held(q) => both(self.hands_frame(chest), q),
            HandTurn::Bent => both(rig.now.turn[bone::HAND[side] - 1], yxz(self.turns[bone::HAND[side]])),
        }
    }
}

const MIDDLE: [usize; 8] =
    [bone::ROOT, bone::HIPS, bone::SPINE, bone::CHEST, bone::NECK, bone::HEAD, bone::CLAVICLE[0], bone::CLAVICLE[1]];

/// Puts the bones where `a` says, or as far on the way from there to another as `to` says.
pub fn solve(people: &People, rig: &mut Rig, a: &Spec, to: Option<(&Spec, f32)>) {
    let to = to.map(|(b, k)| (b, k.clamp(0.0, 1.0))).filter(|(_, k)| *k > 0.0);
    let turn = |i: usize| {
        let q = yxz(a.turns[i]);
        to.map_or(q, |(b, k)| slerp(q, yxz(b.turns[i]), k))
    };
    let part = |of: fn(&Spec) -> V3| to.map_or(of(a), |(b, k)| mixed(of(a), of(b), k));
    let side = |of: fn(&Spec) -> [V3; 2], s: usize| to.map_or(of(a)[s], |(b, k)| mixed(of(a)[s], of(b)[s], k));

    rig.turns = [STILL; BONES];
    for i in MIDDLE {
        rig.turns[i] = turn(i);
    }
    rig.root = part(|p| p.root);
    rig.hips = part(|p| p.hips);
    rig.solve(people, 0..BONES);
    let chest = (rig.now.at[bone::CHEST], rig.now.turn[bone::CHEST]);
    let (root, hips) = (rig.now.turn[bone::ROOT], rig.now.turn[bone::HIPS]);

    for s in 0..2 {
        let target = plus(rig.now.at[bone::ROOT], turned(root, side(|p| p.foot, s)), 1.0);
        let pole = turned(hips, side(|p| p.knee, s));
        rig.reach(people, bone::THIGH[s], target, pole, 1.0);
        let foot = bone::FOOT[s];
        rig.stand(people, foot, both(root, turn(foot)));
        rig.solve(people, foot..foot + 1);
    }

    let mut target: [V3; 2] = std::array::from_fn(|s| {
        let at = a.wrist(people, s, chest);
        to.map_or(at, |(b, k)| mixed(at, b.wrist(people, s, chest), k))
    });
    // The left hand goes along with the right one, which is on the gun in both poses.
    let mut ridden = None;
    if let Some((b, k)) = to.filter(|(b, _)| b.ride > 0.0) {
        let mut q = b.hand(rig, 1, chest.1);
        if matches!(a.hand_turn[1], HandTurn::Held(_)) {
            q = slerp(q, a.hand(rig, 1, chest.1), 1.0 - k);
        }
        target[0] = mixed(target[0], plus(target[1], turned(q, b.ride_at), 1.0), b.ride);
        ridden = Some((both(q, b.ride_turn), b.ride));
    }
    // Shoulders follow raised arms.
    let chest_back = undone(chest.1);
    for s in 0..2 {
        let way = turned(chest_back, minus(target[s], rig.now.at[bone::UPPER_ARM[s]]));
        let far = long(way);
        if far < 1e-4 {
            continue;
        }
        let lift = way[1].atan2(way[0].hypot(way[2]));
        let shrug = ((lift + 0.35) * 0.45).clamp(0.0, 0.62);
        let ahead = (-way[2] / far * 0.2).clamp(0.0, 0.22);
        let sign = if s == 0 { -1.0 } else { 1.0 };
        let i = bone::CLAVICLE[s];
        rig.turns[i] = both(rig.turns[i], yxz([0.0, sign * ahead, sign * shrug]));
        rig.solve(people, i..i + 2);
    }
    for (s, target) in target.into_iter().enumerate() {
        let pole = turned(chest.1, side(|p| p.elbow, s));
        rig.reach(people, bone::UPPER_ARM[s], target, pole, -1.0);
        let mut hand = a.hand(rig, s, chest.1);
        if let Some((b, k)) = to {
            hand = slerp(hand, b.hand(rig, s, chest.1), k);
            if let (0, Some((q, ride))) = (s, ridden) {
                hand = slerp(hand, q, ride);
            }
        }
        let i = bone::HAND[s];
        rig.stand(people, i, hand);
        rig.solve(people, i..i + 1);
    }
}
