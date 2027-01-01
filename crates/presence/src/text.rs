//! Names and titles come from other people. They are cleaned here, and cut to what Discord takes.

/// Discord counts as JavaScript does: in UTF-16 units.
const LINE: usize = 128;
/// One name or title. Two of them and the words between fit in a line.
const PIECE: usize = 48;

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Cannot be seen, or turns the text around it: zero-width and direction marks, soft hyphens, tags.
/// The joiner stays, because emoji are made with it.
fn unseen(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200c}' | '\u{200e}' | '\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{feff}'
        | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
        || c.is_control() && !c.is_whitespace()
}

/// At most `most` units, with a mark where something was cut off.
fn cut(text: &str, most: usize) -> String {
    if units(text) <= most {
        return text.into();
    }
    let mut left = most - 1;
    let fits = |c: &char| {
        let fits = c.len_utf16() <= left;
        left = left.saturating_sub(c.len_utf16());
        fits
    };
    let kept: String = text.chars().take_while(fits).collect();
    format!("{}…", kept.trim_end_matches([' ', '\u{200d}']))
}

/// A name or a title from outside. None when there is nothing to see in it.
pub fn piece(raw: &str) -> Option<String> {
    let seen: String = raw.chars().filter(|c| !unseen(*c)).collect();
    let words: Vec<&str> = seen.split_whitespace().collect();
    let text = cut(&words.join(" "), PIECE);
    text.chars().any(|c| c != '\u{200d}').then_some(text)
}

/// A whole line. Discord refuses one with a single character, so that stands in quotes.
pub fn line(text: &str) -> String {
    if units(text) < 2 { format!("“{text}”") } else { cut(text, LINE) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_loses_what_cannot_be_seen() {
        assert_eq!(piece(" Tile\n\tFrenzy\u{0} ").as_deref(), Some("Tile Frenzy"));
        assert_eq!(piece("\u{202e}lliuQ\u{200b}").as_deref(), Some("lliuQ"));
        assert_eq!(piece("狙い 撃ち").as_deref(), Some("狙い 撃ち"));
        for nothing in ["", "   ", "\u{200b}\u{feff}", "\u{3164}", "\u{200d}", "\u{7}"] {
            assert_eq!(piece(nothing), None, "{nothing:?}");
        }
    }

    #[test]
    fn long_ones_are_cut_between_characters() {
        let long = piece(&"x".repeat(500)).unwrap();
        assert_eq!((units(&long), long.ends_with('…')), (PIECE, true));
        // Two units each: 47 are left before the mark, so 23 fit.
        let emoji = piece(&"🎯".repeat(100)).unwrap();
        assert_eq!(emoji, format!("{}…", "🎯".repeat(23)));
        assert_eq!(piece(&"x".repeat(PIECE)).unwrap(), "x".repeat(PIECE));
        assert_eq!(units(&line(&"ab ".repeat(200))), LINE);
    }

    #[test]
    fn a_line_has_two_characters_at_least() {
        assert_eq!(line("X"), "“X”");
        assert_eq!(line("1v"), "1v");
    }
}
