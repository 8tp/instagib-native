//! Bytes as the small letters of base 16.

pub fn write(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `None` unless it is exactly `N` bytes, in small letters.
pub fn read<const N: usize>(text: &str) -> Option<[u8; N]> {
    let small = text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if text.len() != 2 * N || !small {
        return None;
    }
    let mut out = [0; N];
    for (byte, pair) in out.iter_mut().zip(text.as_bytes().as_chunks::<2>().0) {
        *byte = u8::from_str_radix(str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn there_and_back() {
        assert_eq!(super::read::<3>(&super::write(&[0, 171, 255])), Some([0, 171, 255]));
        for wrong in ["", "00ab", "00ABFF", "00abf", "00abfg", "00abff0", "+0abff"] {
            assert_eq!(super::read::<3>(wrong), None, "{wrong}");
        }
    }
}
