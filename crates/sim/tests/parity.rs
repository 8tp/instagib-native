//! Holds the port against walks and rays recorded from the web game's own code by
//! `tools/export/vectors.ts`.

use ig_sim::constants::{RAIL_RANGE, TICK_DT};
use ig_sim::{Aabb, Input, Player, nearest_wall};
use serde_json::Value;

fn numbers<const N: usize>(v: &Value) -> [f64; N] {
    let list = v.as_array().expect("a list");
    std::array::from_fn(|i| list[i].as_f64().expect("a number"))
}

fn recorded() -> Vec<Value> {
    serde_json::from_str(include_str!("moves.json")).expect("the exporter writes JSON")
}

fn boxes(walk: &Value) -> Vec<Aabb> {
    walk["boxes"].as_array().expect("boxes").iter().map(|b| Aabb::from_six(numbers(b))).collect()
}

#[test]
fn walks_like_the_web_game() {
    let mut ticks = 0;
    for map in recorded() {
        let boxes = boxes(&map);
        for (nth, walk) in map["walks"].as_array().unwrap().iter().enumerate() {
            let mut player = Player::new(numbers(&walk["spawn"]));
            let (inputs, states) = (walk["input"].as_array().unwrap(), walk["states"].as_array().unwrap());
            for (i, (input, state)) in inputs.iter().zip(states).enumerate() {
                step(&mut player, numbers(input), &boxes);
                let at = format!("{} walk {nth} tick {i}", map["map"]);
                let want: [f64; 8] = numbers(state);
                assert_eq!(player.pos, want[..3], "{at}: place");
                assert_eq!(player.vel, want[3..6], "{at}: speed");
                assert_eq!(flags(&player), want[6] as u32, "{at}");
                assert_eq!(player.events.stepped, want[7], "{at}: ledge");
                ticks += 1;
            }
        }
    }
    println!("{ticks} ticks, the same to the last bit");
}

fn step(player: &mut Player, [bits, yaw, pitch]: [f64; 3], boxes: &[Aabb]) {
    let bit = |n: u32| bits as u32 >> n & 1 == 1;
    (player.yaw, player.pitch, player.hold_to_hop) = (yaw, pitch, bit(8));
    let input = Input {
        forward: bit(0),
        back: bit(1),
        left: bit(2),
        right: bit(3),
        jump: bit(4),
        dash: bit(5),
        boost: bit(6),
        boost_aim: None,
        jump_held: bit(7),
    };
    player.step(input, TICK_DT, boxes, false);
}

fn flags(player: &Player) -> u32 {
    let e = player.events;
    [
        player.on_ground,
        e.jumped,
        e.air_jumped,
        e.wall_jumped,
        e.boosted.is_some(),
        e.dashed.is_some(),
        e.landed.is_some(),
        player.boost_in_range,
    ]
    .iter()
    .enumerate()
    .fold(0, |sum, (n, on)| sum | u32::from(*on) << n)
}

#[test]
fn a_shot_stops_at_the_same_wall() {
    for walk in recorded() {
        let boxes = boxes(&walk);
        for ray in walk["rays"].as_array().unwrap() {
            let [ox, oy, oz, dx, dy, dz, want] = numbers(ray);
            let have = nearest_wall([ox, oy, oz], [dx, dy, dz], &boxes).map_or(RAIL_RANGE, |w| w.0);
            // The web times its shots with a division where we multiply.
            assert!((have - want).abs() < 1e-12, "{}: {have} is not {want}", walk["map"]);
        }
    }
}
