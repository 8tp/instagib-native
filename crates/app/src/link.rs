//! Links that lead into the game: `instagib://join/KJ4PX`, and the web game's own. Any page of the web
//! may hold one and any program may hand it over, so only what is written here is understood. The worst
//! that one can do is what the player can do with a click in the menu.

use std::path::Path;

use ig_net::message::Mode;
use ig_presence::join::code;
use ig_shell::Page;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// Only come forward.
    Front,
    /// The fullest match of this kind, or of any.
    Play(Option<Mode>),
    Join(String),
    Watch(String),
    /// The card of somebody.
    Player(String),
    Open(Page),
    /// Discord started us for somebody who pressed Join there. Where to, it says by itself.
    Discord,
}

/// Pages that somebody may be sent to. None of them does anything by being opened.
const PAGES: [(&str, Page); 15] = [
    ("locker", Page::Locker),
    ("market", Page::Market),
    ("cases", Page::Cases),
    ("top-shelf", Page::Shelf),
    ("trades", Page::Trades),
    ("progress", Page::Progress),
    ("weekly", Page::Weekly),
    ("leaderboard", Page::Ladder),
    ("ranked", Page::Ranked),
    ("friends", Page::Friends),
    ("mail", Page::Mail),
    ("news", Page::News),
    ("training", Page::Training),
    ("drive-in", Page::Plaza),
    ("settings", Page::Settings),
];
const SITES: [&str; 2] = ["https://instagib.win/", "https://www.instagib.win/"];
/// No link of ours is nearly as long.
const MOST: usize = 200;

/// As the server wants the names of accounts: `server/account-names.ts`.
fn name(raw: &str) -> Option<String> {
    let fits = (3..=20).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    fits.then(|| raw.to_owned())
}

/// What follows, whether its beginning is written in large letters or small ones.
fn after<'a>(raw: &'a str, start: &str) -> Option<&'a str> {
    raw.get(..start.len()).filter(|s| s.eq_ignore_ascii_case(start)).map(|_| &raw[start.len()..])
}

impl Link {
    /// `discord`: the game's number there.
    pub fn read(raw: &str, discord: &str) -> Option<Link> {
        let raw = raw.trim();
        if raw.len() > MOST {
            return None;
        }
        // It comes with and without something behind the colon.
        if ig_presence::is_application(discord) && after(raw, &format!("discord-{discord}:")).is_some() {
            return Some(Link::Discord);
        }
        if let Some(query) = SITES.iter().find_map(|site| after(raw, site)) {
            let pairs = query.strip_prefix('?')?.split('#').next()?.split('&');
            let join = pairs.filter_map(|pair| pair.split_once('=')).find(|(key, _)| *key == "join");
            return code(join?.1).map(Link::Join);
        }
        // Some systems put a third stroke there, and some one at the end.
        let rest = after(raw, "instagib:")?.trim_matches('/');
        let mut steps = rest.split('/');
        let (what, which) = (steps.next()?.to_ascii_lowercase(), steps.next());
        if steps.next().is_some() {
            return None;
        }
        match (what.as_str(), which) {
            ("", None) => Some(Link::Front),
            ("play", None) => Some(Link::Play(None)),
            ("play", Some(mode)) => Mode::PLAYED.into_iter().find(|m| m.name() == mode).map(|m| Link::Play(Some(m))),
            ("join", Some(room)) => code(room).map(Link::Join),
            ("watch", Some(room)) => code(room).map(Link::Watch),
            ("player", Some(who)) => name(who).map(Link::Player),
            (page, None) => PAGES.iter().find(|p| p.0 == page).map(|p| Link::Open(p.1)),
            _ => None,
        }
    }
}

const FILE: &str = "link";

/// A second start leaves its link to the copy that runs, in the player's own folder.
pub fn leave(folder: &Path, raw: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let new = folder.join("link.new");
    std::fs::write(&new, raw)?;
    std::fs::rename(new, folder.join(FILE))
}

/// The one that was left, once.
pub fn take(folder: &Path) -> Option<String> {
    let file = folder.join(FILE);
    let raw = std::fs::read(&file).ok();
    let _ = std::fs::remove_file(&file);
    String::from_utf8(raw?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISCORD: &str = "123456789012345678";

    fn read(raw: &str) -> Option<Link> {
        Link::read(raw, DISCORD)
    }

    #[test]
    fn what_a_link_may_say() {
        for (raw, wanted) in [
            ("instagib://", Link::Front),
            ("instagib:", Link::Front),
            ("instagib://play", Link::Play(None)),
            ("instagib://play/duel/", Link::Play(Some(Mode::Duel))),
            ("instagib://join/kj4px", Link::Join("KJ4PX".into())),
            ("INSTAGIB://Join/KJ4PX/", Link::Join("KJ4PX".into())),
            ("instagib:///join/KJ4PX", Link::Join("KJ4PX".into())),
            ("instagib://watch/KJ4PX", Link::Watch("KJ4PX".into())),
            ("instagib://player/Some_body7", Link::Player("Some_body7".into())),
            ("instagib://market", Link::Open(Page::Market)),
            ("https://instagib.win/?join=kj4px", Link::Join("KJ4PX".into())),
            ("https://instagib.win/?from=x&join=KJ4PX#top", Link::Join("KJ4PX".into())),
            ("discord-123456789012345678://", Link::Discord),
            ("discord-123456789012345678:///", Link::Discord),
        ] {
            assert_eq!(read(raw), Some(wanted), "{raw}");
        }
    }

    #[test]
    fn nothing_else_is_understood() {
        let long = format!("instagib://join/{}", "A".repeat(4000));
        for raw in [
            "",
            "join/KJ4PX",
            "http://instagib.win/?join=KJ4PX",
            "https://instagib.win.example/?join=KJ4PX",
            "https://instagib.win/",
            "https://instagib.win/?join=../../x",
            "instagib://join",
            "instagib://join/AB",
            "instagib://join/KJ4PX/extra",
            "instagib://join/KJ4PX?x=1",
            "instagib://join/K%2F4PX",
            "instagib://player/some body",
            "instagib://play/hub",
            "instagib://quit",
            "instagib://é",
            "discord-999999999999999999://",
            "--server=ws://elsewhere",
            &long,
        ] {
            assert_eq!(read(raw), None, "{raw}");
        }
        assert_eq!(Link::read("discord-://", ""), None);
    }

    #[test]
    fn a_link_is_left_and_taken_once() {
        let folder = std::env::temp_dir().join(format!("instagib-link-{}", std::process::id()));
        assert_eq!(take(&folder), None);
        leave(&folder, "instagib://join/OLD1").unwrap();
        leave(&folder, "instagib://join/KJ4PX").unwrap();
        assert_eq!(take(&folder).as_deref(), Some("instagib://join/KJ4PX"));
        assert_eq!(take(&folder), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
