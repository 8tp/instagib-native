//! Something is sold at the market, seen by everybody near: "Sold!" over the car, the thing flies to whoever
//! bought it, coins fly to the seller. Each of the two only if they are here. `hub/sold.ts`.

use std::f32::consts::PI;

use ig_render::placed;
use ig_render::plaza::{Files, Small, Town};

use super::fly::{Flyer, GOLD, word};
use super::paper::{Paper, SOLD};
use super::space::{Eye, Spring, V3, add, light_of, long, small, times};
use crate::tables::tables;
use crate::wire::{self, Who};
use crate::words::number;

const FAR: f32 = 40.0;
/// At a time; one more, and the oldest is over.
const MOST: usize = 3;
/// Seconds: when it takes off and how long it flies, the first coin and the next ones, how long the word
/// stands there, when one reads what one has got, and the end.
const UP: f32 = 0.6;
const FLY: f32 = 0.9;
const COINS: f32 = 0.45;
const EACH: f32 = 0.045;
const WORD: f32 = 2.5;
const GOT: f32 = 1.5;
const ENDS: f32 = 3.6;
/// From whoever looks at the car to the things in it.
const TRUNK: f32 = 1.6;
const COIN: u32 = 0xff_c02e;

/// How far coin `n` is on its way, 0 to 1. None: not yet, or there.
fn coin_way(n: u32, t: f32) -> Option<f32> {
    let u = (t - COINS - n as f32 * EACH) / FLY;
    (u > 0.0 && u < 1.0).then_some(u)
}

#[derive(Debug)]
struct Sale {
    at: V3,
    t: f32,
    fly: Flyer,
    pop: Spring,
    buyer: Option<Who>,
    seller: Option<Who>,
    /// Only the seller knows.
    got: Option<String>,
}

pub struct Sales {
    sales: Vec<Sale>,
    next: usize,
    coin: u8,
    coins: u32,
}

impl Sales {
    pub fn new(files: &Files, fine: bool) -> Sales {
        Sales { sales: Vec::new(), next: 0, coin: files.small("coin").unwrap_or(0), coins: if fine { 12 } else { 6 } }
    }

    /// `seller`: whose car it is, if they are here. `name`: of whoever bought it.
    pub fn sold(&mut self, sold: &wire::Sold, seller: Option<Who>, name: Option<&str>, eye: &Eye, paper: &mut Paper) {
        let Some(spot) = tables().places.stalls.get(sold.place) else { return };
        let (at, yaw) = (small(spot.at), spot.yaw as f32);
        if eye.far([at[0], 1.4, at[2]]) > FAR {
            return;
        }
        // One word at a car, and not more than a few at all.
        let here = |s: &Sale| long(add(s.at, [at[0], 1.35, at[2]], -1.0)) < TRUNK + 0.1;
        if let Some(old) = self.sales.iter().position(here) {
            self.sales.remove(old);
        } else if self.sales.len() >= MOST {
            self.sales.remove(0);
        }
        self.next = (self.next + 1) % (MOST + 1);
        let mut fly = Flyer::new(paper, (SOLD, self.next), &sold.thing.item.def, name.unwrap_or("Name"));
        let at = [at[0] + yaw.sin() * TRUNK, 1.35, at[2] + yaw.cos() * TRUNK];
        fly.put(at, 0.0);
        fly.grow();
        self.sales.push(Sale {
            at,
            t: 0.0,
            fly,
            pop: Spring::new(0.2, 3.0, 0.45).to(1.0),
            buyer: sold.to.clone(),
            seller,
            got: sold.got.filter(|n| *n > 0).map(|n| format!("+{}", number(n))),
        });
    }

    /// `feet`: of somebody, as drawn; None: not here.
    pub fn step(
        &mut self,
        eye: &Eye,
        (dt, calm): (f32, bool),
        feet: impl Fn(&str) -> Option<V3>,
        paper: &mut Paper,
        town: &mut Town,
    ) {
        for s in &mut self.sales {
            let was = s.t;
            s.t += dt;
            let buyer = s.buyer.as_deref().and_then(&feet);
            if was < UP && s.t >= UP {
                s.fly.go(FLY, if buyer.is_some() && !calm { 1.3 } else { 0.0 }, 0.0);
            }
            let off = s.t >= UP;
            let over = [s.at[0], s.at[1] + 0.55, s.at[2]];
            let to = match buyer {
                _ if !off || calm => over,
                Some(feet) => [feet[0], feet[1] + 1.0, feet[2]],
                // The buyer is elsewhere: up and gone.
                None => [over[0], over[1] + 1.6, over[2]],
            };
            s.fly.step(dt, to, if off { 0.0 } else { 1.0 });
            s.fly.draw(&mut town.flats, paper, eye, 1.0, false);
            let pop = if calm { 1.0 } else { s.pop.step(dt) };
            let wide = 1.9 * pop * ((WORD - s.t) * 6.0).clamp(0.0, 1.0);
            word(&mut town.flats, paper, eye, ("Sold!", GOLD), [s.at[0], 3.25, s.at[2]], wide, (9, false));
            if let Some(got) = s.got.as_ref().filter(|_| s.t > GOT) {
                // Before our eyes, wherever we look.
                let at = add(add(eye.at, eye.ahead, 1.6), eye.up, -0.23);
                let wide = 0.62 * ((s.t - GOT) * 6.0).min((ENDS - s.t) * 6.0).min(1.0);
                word(&mut town.flats, paper, eye, (got, GOLD), at, wide, (9, true));
            }
            let seller = s.seller.as_deref().filter(|_| !calm).and_then(&feet);
            let Some(to) = seller else { continue };
            for i in 0..self.coins {
                let Some(u) = coin_way(i, s.t) else { continue };
                let (side, up, n) = (((i * 7) % 5) as f32 / 5.0 - 0.4, (u * PI).sin(), i as f32);
                let at = [
                    s.at[0] + (to[0] - s.at[0]) * u + side * up * 0.7,
                    s.at[1] + (to[1] + 1.0 - s.at[1]) * u + up * (1.1 + side),
                    s.at[2] + (to[2] - s.at[2]) * u,
                ];
                let at = placed(at, [n + s.t * 9.0, n * 2.0, s.t * 5.0], 1.3);
                town.small.push(Small { shape: self.coin, at, color: times(light_of(COIN), 1.25), light: false });
            }
        }
        self.sales.retain(|s| s.t < ENDS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coins_go_one_after_the_other() {
        assert_eq!((coin_way(0, 0.45), coin_way(0, 1.36)), (None, None));
        let (first, second) = (coin_way(0, 0.9).unwrap(), coin_way(1, 0.9).unwrap());
        assert!((first - 0.5).abs() < 1e-5 && (second - 0.45).abs() < 1e-5);
    }
}
