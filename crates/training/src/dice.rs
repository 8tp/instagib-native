//! `src/game/training/seed.ts`: all chance in a drill comes from here, so the same seed is the same
//! drill, on the server too.

const ALL: f64 = 4_294_967_296.0;

#[derive(Clone, Debug)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed)
    }

    /// 0 to 1, 1 not among them.
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ a >> 15).wrapping_mul(a | 1);
        t ^= t.wrapping_add((t ^ t >> 7).wrapping_mul(t | 61));
        f64::from(t ^ t >> 14) / ALL
    }

    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + self.roll() * (b - a)
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.roll() < p
    }

    pub fn sign(&mut self) -> f64 {
        if self.roll() < 0.5 { -1.0 } else { 1.0 }
    }

    /// A place in a list of so many.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.roll() * n as f64) as usize).min(n.saturating_sub(1))
    }

    /// Any one of them. There has to be one.
    pub fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.below(list.len())]
    }

    /// One of them, each as likely as its weight. There has to be one.
    pub fn weighted<T: Copy>(&mut self, list: &[(T, f64)]) -> T {
        let mut k = self.roll() * list.iter().fold(0.0, |n, x| n + x.1);
        for (x, weight) in list {
            k -= weight;
            if k < 0.0 {
                return *x;
            }
        }
        list[list.len() - 1].0
    }

    /// Dice of its own for one robot: what it does never depends on the others.
    pub fn fork(&mut self) -> Dice {
        Dice((self.roll() * ALL) as u32)
    }
}
