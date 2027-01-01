//! Where every number in the corner comes from (docs/casino.md, "Fair"), and how a past round is
//! played again here: HMAC-SHA256 of the player's number, the round and a counter, under a secret
//! whose hash was known before. Nothing is asked of the server for it.

use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::rules::{Played, play};
use crate::wire::{Fair, PastRound};

// --- SHA-256 (FIPS 180-4) and HMAC (RFC 2104). Ten rounds a click: no reason for a library.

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

pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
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
            *to = u32::from_be_bytes([from[0], from[1], from[2], from[3]]);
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
        to.copy_from_slice(&from.to_be_bytes());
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
    sha256(&[secret.as_bytes()]).iter().fold(String::new(), |mut s, b| {
        // Writing into a string does not fail.
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Whole numbers from 0 to n - 1, each as likely as the others, always the same for one round.
pub struct Draw<'a> {
    secret: &'a str,
    yours: &'a str,
    n: i64,
    block: u32,
    bytes: [u8; 32],
    at: usize,
}

impl<'a> Draw<'a> {
    pub fn new(secret: &'a str, yours: &'a str, n: i64) -> Draw<'a> {
        Draw { secret, yours, n, block: 0, bytes: [0; 32], at: 32 }
    }

    fn word(&mut self) -> u32 {
        if self.at == 32 {
            let text = format!("{}:{}:{}", self.yours, self.n, self.block);
            self.bytes = hmac(self.secret.as_bytes(), text.as_bytes());
            (self.block, self.at) = (self.block + 1, 0);
        }
        let b = &self.bytes[self.at..];
        self.at += 4;
        u32::from_be_bytes([b[0], b[1], b[2], b[3]])
    }

    pub fn draw(&mut self, n: u32) -> u32 {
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

    /// `count` different ones, in the order they come. `from` is the whole pack, with the first
    /// `drawn` of it gone before.
    pub fn take<T: Copy>(&mut self, from: &mut [T], drawn: usize, count: usize) -> Vec<T> {
        for i in drawn..drawn + count {
            let j = i + self.draw((from.len() - i) as u32) as usize;
            from.swap(i, j);
        }
        from[drawn..drawn + count].to_vec()
    }
}

// --- what was promised

/// From round `from` on, until the next one in the list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Promised {
    pub from: i64,
    pub hash: String,
    pub yours: String,
}

const KEPT: usize = 200;

pub fn add_promise(list: &mut Vec<Promised>, fair: &Fair) {
    if list.last().is_some_and(|p| p.hash == fair.hash && p.yours == fair.yours) {
        return;
    }
    list.retain(|p| p.from < fair.next);
    list.push(Promised { from: fair.next, hash: fair.hash.clone(), yours: fair.yours.clone() });
    list.drain(..list.len().saturating_sub(KEPT));
}

fn promise_for(list: &[Promised], n: i64) -> Option<&Promised> {
    list.iter().rev().find(|p| p.from <= n)
}

/// What came out when a round was played again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Its secret is still in use.
    Waits,
    Same,
    /// The same, but nothing was written down here before it was played.
    Again,
    Off,
}

pub fn check(r: &PastRound, list: &[Promised]) -> Mark {
    let Some(secret) = &r.secret else { return Mark::Waits };
    let promise = promise_for(list, r.past.n);
    let kept = promise.is_none_or(|p| hash_of(secret) == p.hash && r.yours == p.yours);
    let mut draw = Draw::new(secret, &r.yours, r.past.n);
    let same = play(&mut draw, r.past.game, r.past.bet, r.past.how, &r.moves).is_some_and(|p| matches(&p, r));
    match (same && kept, promise) {
        (false, _) => Mark::Off,
        (true, Some(_)) => Mark::Same,
        (true, None) => Mark::Again,
    }
}

/// How many coins a jackpot held is the one thing that can't be worked out again.
fn matches(p: &Played, r: &PastRound) -> bool {
    let (past, mut view) = (&r.past, r.view.clone());
    view.jackpot = None;
    p.done
        && p.staked == past.staked
        && p.won == past.won - past.jackpot * 100
        && p.jackpot == (past.jackpot > 0)
        && p.view == view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hashes_are_the_known_ones() {
        assert_eq!(hash_of("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(hash_of(long), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        let mac = hmac(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(mac[..4], [0x5b, 0xdc, 0xc1, 0x46]);
    }

    #[test]
    fn a_promise_is_written_down_once() {
        let fair = |hash: &str, next| Fair { yours: "me".into(), hash: hash.into(), next };
        let mut list = Vec::new();
        for (hash, next) in [("a", 1), ("a", 4), ("b", 9)] {
            add_promise(&mut list, &fair(hash, next));
        }
        assert_eq!(list.iter().map(|p| p.from).collect::<Vec<_>>(), [1, 9]);
        assert_eq!(promise_for(&list, 8).unwrap().hash, "a");
        assert_eq!(promise_for(&list, 9).unwrap().hash, "b");
        assert!(promise_for(&list, 0).is_none());
    }
}
