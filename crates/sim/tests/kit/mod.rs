//! The other half of `tools/export/vectors-kit.ts`: the same dice, the same running hash, and a tape
//! that says at which step a walk of ours left the web game's.
#![allow(dead_code)]

use ig_pack::{Map, Pack};
use ig_sim::Arena;
use serde_json::Value;

/// mulberry32.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed)
    }

    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ a >> 15).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ t >> 7).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ t >> 14) / 4_294_967_296.0
    }

    /// A whole number below `n`, as `Math.floor(roll() * n)`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.roll() * n as f64) as usize
    }
}

pub struct Hash(u32);

impl Default for Hash {
    fn default() -> Hash {
        Hash(0x811c_9dc5)
    }
}

impl Hash {
    pub fn add(&mut self, numbers: &[f64]) -> &mut Hash {
        for v in numbers {
            let bits = if *v == 0.0 { 0 } else { v.to_bits() };
            self.0 = (self.0 ^ bits as u32).wrapping_mul(16_777_619);
            self.0 = (self.0 ^ self.0 >> 15 ^ (bits >> 32) as u32).wrapping_mul(16_777_619);
        }
        self
    }

    pub fn hex(&self) -> String {
        format!("{:08x}", self.0 ^ self.0 >> 13)
    }
}

/// Holds our steps against a recorded tape.
pub struct Tape<'a> {
    at: String,
    of: &'a Value,
    every: usize,
    hashes: &'a str,
    states: &'a [Value],
    hash: Hash,
    n: usize,
}

impl<'a> Tape<'a> {
    pub fn new(at: String, of: &'a Value) -> Tape<'a> {
        let every = of["every"].as_u64().expect("every") as usize;
        let hashes = of["hashes"].as_str().expect("hashes");
        let states = of["states"].as_array().expect("states");
        Tape { at, of, every, hashes, states, hash: Hash::default(), n: 0 }
    }

    pub fn step(&mut self, numbers: &[f64]) {
        if let Some(state) = self.states.iter().find(|s| s[0].as_u64() == Some(self.n as u64)) {
            let want: Vec<f64> = state.as_array().unwrap()[1..].iter().map(|v| v.as_f64().unwrap()).collect();
            assert_eq!(numbers, want, "{}: step {}", self.at, self.n);
        }
        self.hash.add(numbers);
        self.n += 1;
        if self.n.is_multiple_of(self.every) {
            let at = (self.n / self.every - 1) * 8;
            let want = &self.hashes[at..at + 8];
            let from = self.n - self.every;
            assert_eq!(self.hash.hex(), want, "{}: between steps {from} and {}", self.at, self.n);
        }
    }

    /// Nothing is missing. How many steps there were.
    pub fn end(self) -> usize {
        assert_eq!(Some(self.n as u64), self.of["steps"].as_u64(), "{}: as many steps", self.at);
        assert_eq!(Some(self.hash.hex().as_str()), self.of["last"].as_str(), "{}: the last steps", self.at);
        self.n
    }
}

pub fn numbers<const N: usize>(v: &Value) -> [f64; N] {
    let list = v.as_array().expect("a list");
    std::array::from_fn(|i| list[i].as_f64().expect("a number"))
}

pub fn arena(id: &str) -> Arena {
    let path = format!("{}/../../assets/maps/{id}.map", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    Pack::<Map>::read(&file).unwrap_or_else(|e| panic!("{path}: {e}")).head.arena()
}
