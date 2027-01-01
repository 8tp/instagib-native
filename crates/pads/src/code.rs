//! Bytes as letters that survive a chat: base64 with `-` and `_`, and no `=` at the end.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn write(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 3);
    for three in bytes.chunks(3) {
        let all = three.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..=three.len() {
            out.push(LETTERS[(all >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// None when there is anything else in it.
pub fn read(letters: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(letters.len() * 3 / 4);
    for four in letters.trim_end_matches('=').as_bytes().chunks(4) {
        if four.len() == 1 {
            return None;
        }
        let mut all = 0u32;
        for (i, letter) in four.iter().enumerate() {
            let letter = match letter {
                b'+' => b'-',
                b'/' => b'_',
                l => *l,
            };
            all |= (LETTERS.iter().position(|l| *l == letter)? as u32) << (18 - 6 * i);
        }
        out.extend((1..four.len()).map(|i| (all >> (24 - 8 * i)) as u8));
    }
    Some(out)
}
