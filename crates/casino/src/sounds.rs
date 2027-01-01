//! What is heard at a machine. What a moment sounds like is the ears' to know, and so is what a cue
//! means at this machine: we say at which one we sit, and then the moments by their own names in
//! `src/game/hub/corner-sounds.ts`. The buttons around it have the pages' sounds.

use crate::wire::Game;

/// A button that leads somewhere, and one that leads back.
pub const CLICK: &str = "uiClick";
pub const BACK: &str = "uiBack";

/// Somebody sits down, or is up again and it is quiet at once: the reels' loop, a film's music.
pub fn sits(game: Option<Game>) -> &'static str {
    match game {
        None => "sit/",
        Some(Game::Popcorn) => "sit/popcorn",
        Some(Game::Overcharge) => "sit/overcharge",
        Some(Game::Double) => "sit/double",
        Some(Game::Blackjack) => "sit/blackjack",
        Some(Game::Poker) => "sit/poker",
        Some(Game::Mines) => "sit/mines",
        Some(Game::Drop) => "sit/drop",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_machine_is_called_as_the_server_calls_it() {
        for game in Game::ALL {
            assert_eq!(sits(Some(game)), format!("sit/{}", game.name()));
        }
    }
}
