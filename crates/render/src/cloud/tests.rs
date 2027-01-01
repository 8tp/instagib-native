//! Everything here rolls the same dice as the web game did when it was recorded
//! (`tools/export/clouds.ts`), so that each particle has to be where it was there.

use super::*;
use crate::math::{Mat4, placed};

#[derive(Deserialize)]
struct Run(String, f64, bool, Vec<Vec<f64>>);

#[derive(Deserialize)]
struct Told {
    shots: Vec<usize>,
    crowns: Vec<Run>,
    auras: Vec<Run>,
    eyes: Vec<Run>,
}

/// How many rows, and the sum of each column, every row a little heavier than the one before.
fn sums<const N: usize>(rows: &[[f64; N]]) -> Vec<f64> {
    let mut all = vec![rows.len() as f64];
    if !rows.is_empty() {
        all.extend((0..N).map(|c| rows.iter().enumerate().map(|(i, r)| r[c] * (1 + i % 7) as f64).sum::<f64>()));
    }
    all
}

fn told(c: &Cloud) -> Vec<f64> {
    let spark = |s: &Spark| {
        let ([x, y, z], [r, g, b]) = (s.at, s.color);
        [x, y, z, r, g, b, s.alpha, s.size, f64::from(s.cell as u8), s.turn]
    };
    let knot = |k: &Knot| [k.at[0], k.at[1], k.at[2], k.color[0], k.color[1], k.color[2], k.wide];
    let knots: Vec<[f64; 7]> = c.strips.all().flatten().map(knot).collect();
    let lists = [&c.dark, &c.light].map(|l| sums(&l.iter().map(spark).collect::<Vec<_>>()));
    [lists[0].clone(), lists[1].clone(), sums(&knots)].concat()
}

/// Seconds a picture of the recording takes.
const PICTURE: f64 = 0.0163;

/// It walks a circle and turns, as in the recording.
fn walk(i: usize, height: f64) -> Mat4 {
    let t = i as f64 * PICTURE;
    let at = [t.sin() * 2.0, height + 0.1 * (t * 5.0).sin(), t.cos() * 2.0].map(|v| v as f32);
    placed(at, [0.0, (t * 1.5) as f32, 0.0], 1.0)
}

fn compare(run: &Run, shots: &[usize], mut step: impl FnMut(usize) -> Cloud) -> Result<(), String> {
    let mut seen = shots.iter().zip(&run.3);
    let mut next = seen.next();
    for i in 1.. {
        let now = step(i);
        let Some((at, want)) = next else { break };
        if i == *at {
            let got = told(&now);
            let same =
                got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.003 + b.abs() * 2e-5);
            if !same {
                return Err(format!("{} seen at {} calm {}, step {i}:\n{got:.3?}\n{want:.3?}", run.0, run.1, run.2));
            }
            next = seen.next();
        }
    }
    Ok(())
}

#[test]
fn every_effect_is_as_in_the_web_game() {
    let all: Told = serde_json::from_str(include_str!("../../tests/clouds.json")).unwrap();
    let mood = |run: &Run| Mood { calm: run.2, low: false };
    let mut wrong = Vec::new();
    for run in &all.crowns {
        let mut crown = Crown::new(effect(&run.0).unwrap(), Dice(9));
        let seen = Some(Seen { metre: run.1, ..Seen::NEAR });
        wrong.extend(
            compare(run, &all.shots, |i| {
                crown.step(&walk(i, 1.9), seen, mood(run), PICTURE);
                crown.cloud.clone()
            })
            .err(),
        );
    }
    for run in &all.auras {
        let mut aura = Aura::new(effect(run.0.strip_prefix("aura ").unwrap()).unwrap(), Dice(9));
        aura.start(3.0);
        wrong.extend(
            compare(run, &all.shots, |i| {
                let [x, y, z, _] = walk(i, 0.0)[3].map(f64::from);
                aura.step([x, y, z], run.1, mood(run), PICTURE);
                aura.cloud.clone()
            })
            .err(),
        );
    }
    for run in &all.eyes {
        let mut eyes = Eyes::new(in_eyes(&run.0).unwrap(), Dice(9));
        let about = placed([0.0; 3], [0.0, std::f32::consts::PI, 0.0], 1.0);
        wrong.extend(
            compare(run, &all.shots, |i| {
                eyes.step(&crate::math::mul(&walk(i, 1.9), &about), 9, run.1, mood(run), PICTURE);
                eyes.cloud.clone()
            })
            .err(),
        );
    }
    assert!(wrong.is_empty(), "{} of them differ:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn an_effect_rests_while_nobody_sees_it() {
    let mut crown = Crown::new(effect("fx.hearts").unwrap(), Dice(1));
    let mood = Mood { calm: false, low: false };
    for i in 0..60 {
        crown.step(&walk(i, 1.9), Some(Seen::NEAR), mood, 0.01);
    }
    assert!(!crown.cloud.light.is_empty());
    for i in 60..90 {
        crown.step(&walk(i, 1.9), None, mood, 0.01);
    }
    assert!(crown.cloud.light.is_empty());
    crown.step(&walk(900, 1.9), Some(Seen::NEAR), mood, 0.01);
    let near = crown.cloud.light.iter().all(|s| (0..3).all(|i| (s.at[i] - crown.at[i]).abs() < 1.0));
    assert!(!crown.cloud.light.is_empty() && near, "it begins anew where they are now");
}

#[test]
fn only_who_is_faster_than_a_run_leaves_a_trail() {
    let run = |speed: f32, color| {
        let mut heels = Heels::default();
        for i in 0..60 {
            let x = i as f32 * speed / 60.0;
            heels.step([x, 0.0, 0.0], [[x, 0.1, 0.0], [x, 0.1, 0.3]], color, 1.0 / 60.0);
        }
        let knots: Vec<Knot> = heels.strips.all().flatten().copied().collect();
        knots
    };
    let red = Some([1.0, 0.0, 0.0]);
    assert!(run(10.0, red).is_empty() && run(15.0, None).is_empty() && run(90.0, red).is_empty());
    let trail = run(15.0, red);
    let long = trail[trail.len() / 2 - 1].at[0] - trail[0].at[0];
    assert!((2.8..3.4).contains(&long), "{long} m");
}
