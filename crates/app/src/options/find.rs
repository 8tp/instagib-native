//! The search on the settings page: plain words, as people say them ("too bright", "cant see enemies",
//! "lag"), against what every row is called and what else it is called. `settings-find.ts`.

/// Words that say nothing about which setting it is.
const FILLER: &str = " a an the my your its it is are be i im me we you to too in of on so very really when how do \
                      does dont not no can cant cannot why get make change turn set want way there with for and or \
                      show see much more off up ";

fn words(q: &str) -> Vec<String> {
    let plain = q.to_lowercase().replace(['\'', '’'], "");
    plain.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(Into::into).collect()
}

/// A short one has to begin a word: "cs" is no part of "graphics".
fn has(text: &str, w: &str) -> bool {
    if w.chars().count() > 3 {
        return text.contains(w) || w.strip_suffix('s').is_some_and(|w| text.contains(w));
    }
    text.match_indices(w).any(|(at, _)| at == 0 || text[..at].ends_with(' '))
}

/// Every word; else every word that says something; else the rows with the most of them. Gives the places
/// of what was found.
pub fn matches(rows: &[String], q: &str) -> Vec<usize> {
    let all = words(q);
    if all.is_empty() {
        return Vec::new();
    }
    let of = |ok: &dyn Fn(&String) -> bool| (0..rows.len()).filter(|i| ok(&rows[*i])).collect::<Vec<_>>();
    let full = of(&|r| all.iter().all(|w| has(r, w)));
    if !full.is_empty() {
        return full;
    }
    let some: Vec<&String> = all.iter().filter(|w| !FILLER.contains(&format!(" {w} "))).collect();
    let points = |r: &String| some.iter().filter(|w| has(r, w)).count();
    let most = rows.iter().map(points).max().unwrap_or(0);
    if most == 0 { Vec::new() } else { of(&|r| points(r) == most) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_what_people_say() {
        let rows = [
            "video brightness map world light too dark bright gamma fullbright",
            "comfort outline enemy enemies players visibility colorblind cant see find spot",
            "video simple graphics fast mode low spec lag stutter",
            "controls same as in cs cs2 csgo valorant",
        ]
        .map(String::from);
        assert_eq!(matches(&rows, "too bright"), [0]);
        assert_eq!(matches(&rows, "I can't see enemies"), [1]);
        assert_eq!(matches(&rows, "cs"), [3], "and not graphics");
        assert_eq!(matches(&rows, "why so much LAG"), [2]);
        assert_eq!(matches(&rows, "lags"), [2]);
        assert!(matches(&rows, "the of").is_empty() && matches(&rows, "banana").is_empty());
    }
}
