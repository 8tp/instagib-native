//! What counts as an email address, and what one that looks like a slip was meant to be.
//! `src/game/email-address.ts`, `src/screens/email-hint.ts`.

fn local(part: &str) -> bool {
    let letter = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+/=?^_`{|}~-".contains(c);
    (1..=64).contains(&part.len()) && part.split('.').all(|atom| !atom.is_empty() && atom.chars().all(letter))
}

fn domain(part: &str) -> bool {
    let inner = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let label = |l: &str| {
        let ends = [l.chars().next(), l.chars().last()];
        (1..=63).contains(&l.len()) && l.chars().all(inner) && ends.iter().flatten().all(|c| c.is_ascii_alphanumeric())
    };
    let Some((rest, last)) = part.rsplit_once('.') else { return false };
    let last = match last.strip_prefix("xn--") {
        Some(other) => (1..=59).contains(&other.len()) && other.chars().all(inner),
        None => (2..=63).contains(&last.len()) && last.chars().all(|c| c.is_ascii_alphabetic()),
    };
    last && rest.split('.').all(label)
}

/// The address as it was written, without the spaces around it. None: it is none.
pub fn clean(raw: &str) -> Option<&str> {
    let email = raw.trim();
    let (before, after) = email.rsplit_once('@')?;
    (email.len() <= 254 && local(before) && domain(after)).then_some(email)
}

/// Where most players have their mail.
const OFTEN: [&str; 8] = [
    "gmail.com",
    "googlemail.com",
    "outlook.com",
    "hotmail.com",
    "yahoo.com",
    "icloud.com",
    "proton.me",
    "protonmail.com",
];
/// There are such, though they look like a slip of one of those.
const ALSO: [&str; 14] = [
    "mail.com",
    "ymail.com",
    "email.com",
    "gmx.com",
    "gmx.net",
    "live.com",
    "me.com",
    "mac.com",
    "aol.com",
    "outlook.co",
    "hotmail.co",
    "yahoo.co",
    "pm.me",
    "googlemail.com",
];

fn mended(ending: &str) -> &str {
    match ending {
        "con" | "cmo" | "ocm" | "vom" | "xom" | "cim" | "comm" | "coom" | "cpm" => "com",
        "nte" | "ney" => "net",
        "ogr" | "orh" => "org",
        fine => fine,
    }
}

/// How many letters are missing, too many, wrong or swapped.
fn slips(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut d: Vec<Vec<usize>> = (0..=a.len()).map(|i| vec![i; b.len() + 1]).collect();
    d[0] = (0..=b.len()).collect();
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let wrong = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + wrong);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// "Did you mean nova@gmail.com?" A hint and never a no: unusual addresses exist.
pub fn meant(typed: &str) -> Option<String> {
    let (before, after) = clean(typed)?.rsplit_once('@')?;
    let domain = after.to_ascii_lowercase();
    if OFTEN.contains(&domain.as_str()) || ALSO.contains(&domain.as_str()) {
        return None;
    }
    let (name, ending) = domain.rsplit_once('.')?;
    let whole = format!("{name}.{}", mended(ending));
    let near = OFTEN.into_iter().find(|o| slips(&whole, o) <= if o.len() > 9 { 2 } else { 1 });
    let near = near.unwrap_or(&whole);
    (near != domain).then(|| format!("{before}@{near}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the web game's own `meantEmail` says to the same.
    #[test]
    fn slips_are_seen_and_real_ones_left_alone() {
        for (typed, hint) in [
            ("nova@gmial.com", "nova@gmail.com"),
            ("nova@gmail.con", "nova@gmail.com"),
            ("Nova@Gmali.COM", "Nova@gmail.com"),
            ("a@outlok.com", "a@outlook.com"),
            ("a@hotmial.com", "a@hotmail.com"),
            ("a@yahooo.com", "a@yahoo.com"),
            ("x@protonmial.com", "x@protonmail.com"),
            ("x@firma.cmo", "x@firma.com"),
            ("x@example.ogr", "x@example.org"),
            ("a@homail.co", "a@hotmail.com"),
            ("a@proton.em", "a@proton.me"),
        ] {
            assert_eq!(meant(typed).as_deref(), Some(hint), "{typed}");
        }
        for fine in ["nova@gmail.com", "x@firma.de", "x@mail.com", "x@ymail.com", "x@gmx.net", "x@gnail.co", "nova"] {
            assert_eq!(meant(fine), None, "{fine}");
        }
    }

    /// And its `cleanEmail`.
    #[test]
    fn an_address_is_one_or_not() {
        for yes in ["a@b.de", "a.b@c-d.org", "a@b.xn--p1ai", "a+b@c.de"] {
            assert_eq!(clean(&format!(" {yes} ")), Some(yes));
        }
        let long = format!("{}@b.de", "x".repeat(65));
        for no in [
            "",
            ".a@b.de",
            "a..b@c.de",
            "a@b",
            "a@-b.de",
            "a@b-.de",
            "a@b.d",
            "a@b.1de",
            "@b.de",
            "a b@c.de",
            "a@b..de",
            "ü@b.de",
            "a@b@c.de",
            &long,
        ] {
            assert_eq!(clean(no), None, "{no}");
        }
    }
}
