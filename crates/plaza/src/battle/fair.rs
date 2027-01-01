//! Works a battle out again here, from the numbers its show came with. Nothing is asked of the server:
//! that is the point. And nothing of what was agreed to is taken from the show: we keep that ourselves
//! when we say Agree.

use ig_items::{Attrs, Item, Quality, Slot, Tier};

use crate::tables::{CaseKind, tables};
use crate::wire::{BattleShow, Drop, Side, Won};

// SHA-256 (FIPS 180-4) and HMAC (RFC 2104), as in the casino.

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut text: Vec<u8> = parts.concat();
    let bits = text.len() as u64 * 8;
    text.push(0x80);
    while text.len() % 64 != 56 {
        text.push(0);
    }
    text.extend(bits.to_be_bytes());
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    for block in text.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (to, from) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *to = u32::from_be_bytes(*from);
        }
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3);
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let choice = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(choice).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let most = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            v.rotate_right(1);
            v[4] = v[4].wrapping_add(t1);
            v[0] = t1.wrapping_add(s0).wrapping_add(most);
        }
        for (to, from) in h.iter_mut().zip(v) {
            *to = to.wrapping_add(from);
        }
    }
    let mut out = [0; 32];
    for (to, from) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *to = from.to_be_bytes();
    }
    out
}

fn hmac(key: &[u8], text: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(&[key]));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let inner = sha256(&[&block.map(|b| b ^ 0x36), text]);
    sha256(&[&block.map(|b| b ^ 0x5c), &inner])
}

pub fn hash_of(secret: &str) -> String {
    sha256(&[secret.as_bytes()]).iter().map(|b| format!("{b:02x}")).collect()
}

/// Whole numbers from 0 to n - 1, each as likely as the others.
struct Draw<'a> {
    secret: &'a str,
    yours: &'a str,
    n: i64,
    block: u32,
    words: std::array::IntoIter<u32, 8>,
}

impl<'a> Draw<'a> {
    fn new(secret: &'a str, yours: &'a str, n: i64) -> Draw<'a> {
        let mut words = [0; 8].into_iter();
        words.by_ref().for_each(drop);
        Draw { secret, yours, n, block: 0, words }
    }

    fn word(&mut self) -> u32 {
        loop {
            if let Some(w) = self.words.next() {
                return w;
            }
            let text = format!("{}:{}:{}", self.yours, self.n, self.block);
            let bytes = hmac(self.secret.as_bytes(), text.as_bytes());
            let mut words = [0; 8];
            for (to, from) in words.iter_mut().zip(bytes.as_chunks::<4>().0) {
                *to = u32::from_be_bytes(*from);
            }
            (self.block, self.words) = (self.block + 1, words.into_iter());
        }
    }

    fn draw(&mut self, n: u32) -> u32 {
        const ALL: u64 = 1 << 32;
        // What is over a whole number of times n would make the small ones likelier.
        let fair = ALL - ALL % u64::from(n);
        loop {
            let w = self.word();
            if u64::from(w) < fair {
                return w % n;
            }
        }
    }

    fn pick<'b, T>(&mut self, list: &'b [T]) -> &'b T {
        &list[self.draw(list.len() as u32) as usize]
    }

    fn chance(&mut self, p: f64) -> bool {
        self.draw(PPM) < ppm(p)
    }
}

const PPM: u32 = 1_000_000;

fn ppm(p: f64) -> u32 {
    (p * f64::from(PPM)).round() as u32
}

/// What comes out of a case: `rollCase` of `src/game/items/roll.ts`.
#[derive(Clone, Debug, PartialEq)]
struct Roll {
    def: &'static str,
    tier: Tier,
    quality: Vec<Quality>,
    attrs: Attrs,
}

fn roll(case: &CaseKind, draw: &mut Draw) -> Option<Roll> {
    let odds = case.odds.map(ppm);
    let mut r = draw.draw(odds.iter().sum());
    let mut at = 0;
    for (i, o) in odds.iter().enumerate() {
        if r < *o {
            at = i;
            break;
        }
        r -= o;
    }
    // An empty tier falls to the nearest lower one that has something, then the nearest higher.
    let at = (0..=at).rev().chain(at + 1..odds.len()).find(|i| !case.by_tier[*i].is_empty())?;
    let def = *draw.pick(&case.by_tier[at]);
    let tier = ig_items::all().tiers()[at].id;
    let (quality, attrs) = qualities(def, tier, draw);
    Some(Roll { def: &def.id, tier, quality, attrs })
}

fn qualities(def: &Item, tier: Tier, draw: &mut Draw) -> (Vec<Quality>, Attrs) {
    let (mut quality, mut attrs) = (Vec::new(), Attrs::default());
    let t = tables();
    let odds = &t.quality_odds;
    match def.slot {
        Slot::Hat => {
            let p = if tier >= Tier::Legendary { odds.unusual_hat_legendary_plus } else { odds.unusual_hat };
            if draw.chance(p) {
                quality.push(Quality::Unusual);
                attrs.effect = Some(draw.pick(&t.drop_effects).clone());
            }
        }
        Slot::Emote => {
            if draw.chance(odds.unusual_emote) {
                quality.push(Quality::Unusual);
                attrs.effect = Some(draw.pick(&t.taunt_effects).clone());
            }
        }
        Slot::Finish | Slot::Beam | Slot::Finisher => {
            if draw.chance(odds.strange) {
                quality.push(Quality::Strange);
                attrs.kills = Some(0);
            }
            if def.slot == Slot::Finish {
                let r = draw.draw(PPM);
                if r < ppm(odds.professional) {
                    quality.extend([Quality::Killstreak, Quality::Professional]);
                    attrs.sheen = Some(draw.pick(&t.sheens).clone());
                    attrs.ks_effect = Some(draw.pick(&t.drop_streaks).clone());
                } else if r < ppm(odds.killstreak) {
                    quality.push(Quality::Killstreak);
                    attrs.sheen = Some(draw.pick(&t.sheens).clone());
                }
                attrs.seed = Some(draw.draw(1000));
            }
        }
        _ => {}
    }
    (quality, attrs)
}

/// The terms page as it stood when we agreed, and the number we sent with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Agreed {
    pub case_id: String,
    pub rounds: u32,
    pub first: bool,
    pub hash: String,
    pub mine: String,
}

/// What held when it was worked out again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checked {
    /// This case, so many rounds, and the one draw there is for a battle.
    pub terms: bool,
    /// The server's number is the one it had promised.
    pub hash: bool,
    /// The number from here went into the draw, at its place.
    pub yours: bool,
    /// Everything that came out, and who won, follows from them.
    pub rounds: bool,
}

impl Checked {
    pub fn all(self) -> bool {
        self.terms && self.hash && self.yours && self.rounds
    }
}

/// Each battle has a secret of its own, and this is its one draw.
const BATTLE_N: i64 = 1;

pub fn check(s: &BattleShow, agreed: &Agreed) -> Checked {
    let numbers: Vec<&str> = s.fair.yours.split('-').collect();
    Checked {
        terms: s.fair.n == BATTLE_N && s.case_id == agreed.case_id && s.rounds.len() == agreed.rounds as usize,
        hash: hash_of(&s.fair.secret) == agreed.hash,
        yours: numbers.len() == 2 && numbers[usize::from(!agreed.first)] == agreed.mine,
        rounds: same_rounds(s, agreed).unwrap_or(false),
    }
}

fn same_rounds(s: &BattleShow, agreed: &Agreed) -> Option<bool> {
    let case = tables().cases.iter().find(|c| c.id == agreed.case_id)?;
    let mut draw = Draw::new(&s.fair.secret, &s.fair.yours, BATTLE_N);
    // For each round the case of who asked, then the other one's.
    let order = if agreed.first { [Side::You, Side::They] } else { [Side::They, Side::You] };
    let mut sum = [0, 0];
    let mut same = s.rounds.len() == agreed.rounds as usize;
    for i in 0..agreed.rounds as usize {
        for side in order {
            let rolled = roll(case, &mut draw)?;
            sum[side as usize] += i64::from(ig_items::all().tier(rolled.tier).salvage);
            same &= s.rounds.get(i).is_some_and(|r| shown(r.of(side), &rolled));
        }
    }
    let [you, they] = sum;
    let won = match you.cmp(&they) {
        std::cmp::Ordering::Greater => Won::You,
        std::cmp::Ordering::Less => Won::They,
        std::cmp::Ordering::Equal => Won::Both,
    };
    Some(same && s.sum.you == you && s.sum.they == they && s.won == won)
}

fn shown(d: &Drop, r: &Roll) -> bool {
    d.item.def == r.def
        && d.tier == r.tier
        && d.value == i64::from(ig_items::all().tier(r.tier).salvage)
        && d.item.quality == r.quality
        && d.item.attrs == r.attrs
}
