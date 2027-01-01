//! The code of a match on its way from one player to another. What comes in may come from anybody.

/// What a code may look like, as the web game reads it: `invited` in `src/Shell.tsx`.
pub fn code(raw: &str) -> Option<String> {
    let fits = (3..=10).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_alphanumeric());
    fits.then(|| raw.to_ascii_uppercase())
}

const MARK: &str = "ig1:join:";

/// What Discord hands to a friend who presses Join. Only they get to see it.
pub fn secret(code: &str) -> String {
    format!("{MARK}{code}")
}

pub fn read(secret: &str) -> Option<String> {
    code(secret.strip_prefix(MARK)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_comes_back_and_nothing_else_does() {
        assert_eq!(read(&secret("KJ4PX")).as_deref(), Some("KJ4PX"));
        assert_eq!(code("kj4px").as_deref(), Some("KJ4PX"));
        for odd in ["", "KJ4PX", "ig1:join:", "ig1:join:AB", "ig1:join:ABCDEFGHIJK", "ig1:join:AB/..", "ig2:join:KJ4PX"]
        {
            assert_eq!(read(odd), None, "{odd}");
        }
    }
}
