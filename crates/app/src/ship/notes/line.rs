//! Text for a crash: on the stack, for whoever holds the memory's lock may never give it back.

/// Bytes on the stack, cut off where they no longer fit.
pub struct Bytes<const N: usize> {
    pub all: [u8; N],
    len: usize,
}

pub type Line = Bytes<512>;

impl<const N: usize> Bytes<N> {
    pub fn new() -> Bytes<N> {
        Bytes { all: [0; N], len: 0 }
    }

    /// One byte always stays zero, so it is a text for C as well.
    pub fn put(&mut self, bytes: &[u8]) -> &mut Self {
        for byte in bytes.iter().take(N - 1 - self.len) {
            self.all[self.len] = *byte;
            self.len += 1;
        }
        self
    }

    pub fn number(&mut self, mut n: u64, base: u64, width: usize) -> &mut Self {
        let mut digits = [b'0'; 20];
        let mut first = digits.len();
        while n > 0 {
            first -= 1;
            digits[first] = b"0123456789abcdef"[(n % base) as usize];
            n /= base;
        }
        self.put(&digits[first.min(digits.len() - width)..])
    }

    pub fn get(&self) -> &[u8] {
        &self.all[..self.len]
    }
}

#[test]
fn numbers_are_written_without_memory() {
    let line = |n, base, width| String::from_utf8(Line::new().number(n, base, width).get().to_vec()).expect("text");
    assert_eq!(line(0, 10, 1), "0");
    assert_eq!(line(1_798_231_436_000, 10, 13), "1798231436000");
    assert_eq!(line(42, 10, 5), "00042");
    assert_eq!(line(u64::MAX, 16, 1), "ffffffffffffffff");
    let mut short = Bytes::<4>::new();
    short.put(b"abcdef");
    assert_eq!((short.get(), short.all[3]), (&b"abc"[..], 0));
}
