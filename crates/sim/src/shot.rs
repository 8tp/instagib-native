//! What a shot runs into. The server decides who was hit; this says it at once for the eye and ear,
//! and how far the wall is, which the server is told.

use crate::boxes::{Aabb, Vec3, ray_box, ray_box_normal};
use crate::constants::*;
use crate::maths::{cos, sin};

/// Where one looks, of length 1.
pub fn view_dir(yaw: f64, pitch: f64) -> Vec3 {
    [-sin(yaw) * cos(pitch), sin(pitch), -cos(yaw) * cos(pitch)]
}

/// The first wall within the rail's range: how far, its normal and its number.
pub fn nearest_wall(from: Vec3, dir: Vec3, boxes: &[Aabb]) -> Option<(f64, Vec3, usize)> {
    let mut best: Option<(f64, Vec3, usize)> = None;
    for (i, b) in boxes.iter().enumerate() {
        if let Some((t, normal)) = ray_box_normal(from, dir, b)
            && t > 0.0
            && t < best.map_or(RAIL_RANGE, |b| b.0)
        {
            best = Some((t, normal, i));
        }
    }
    best
}

/// Somebody who can be hit, where they are drawn.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub feet: Vec3,
    pub index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub index: usize,
    pub distance: f64,
    pub headshot: bool,
}

/// The nearest target before `reach`, by the server's own box.
pub fn shoot(from: Vec3, dir: Vec3, reach: f64, targets: impl Iterator<Item = Target>) -> Option<Hit> {
    targets.filter_map(|t| meets(from, dir, reach, t)).min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// Everybody on the way, the nearest first: bodies do not stop a rail.
pub fn shoot_through(from: Vec3, dir: Vec3, reach: f64, targets: impl Iterator<Item = Target>) -> Vec<Hit> {
    let mut hits: Vec<Hit> = targets.filter_map(|t| meets(from, dir, reach, t)).collect();
    hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    hits
}

fn meets(from: Vec3, dir: Vec3, reach: f64, Target { feet: [x, y, z], index }: Target) -> Option<Hit> {
    let body = Aabb {
        min: [x - PLAYER_RADIUS, y, z - PLAYER_RADIUS],
        max: [x + PLAYER_RADIUS, y + PLAYER_HEIGHT, z + PLAYER_RADIUS],
    };
    let distance = ray_box(from, dir, &body).filter(|t| *t > 0.0 && *t < reach)?;
    let headshot = from[1] + dir[1] * distance >= y + PLAYER_HEIGHT * HEADSHOT;
    Some(Hit { index, distance, headshot })
}
