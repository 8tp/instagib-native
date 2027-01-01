//! The player's colours on everything that lies over a match, and how large it is there.

use aim_ui::prelude::Color;

use crate::kit::{self, Over};
use crate::people::{SKINS, written};
use crate::play::{Game, Who};
use crate::settings::Settings;
use crate::settings::theme::{self, Theme, Vars};

fn color(hex: &str) -> Color {
    Color::parse(hex).unwrap_or(Color::WHITE)
}

/// As the kit takes them.
fn over(v: &Vars) -> Over {
    Over {
        panel: color(&v.panel).alpha(v.opacity as f32),
        text: color(&v.text),
        dim: color(&v.dim),
        mark: color(&v.mark),
        gold: color(&v.gold),
        good: color(&v.good),
        bad: color(&v.bad),
        teams: [&v.red, &v.blue].map(|c| color(c)),
        tint: v.tint as f32,
        edged: v.edged,
        on_mark: color(&v.on_mark),
    }
}

/// The colour of our robot.
pub fn robot(game: &Game) -> u32 {
    let pointer = game.looks(Who::Me).and_then(|looks| written(looks).pointer);
    pointer.unwrap_or(SKINS[game.skin(Who::Me) % SKINS.len()].1)
}

/// Works them out only when something about them has changed.
#[derive(Default)]
pub struct Colors {
    of: Option<(Theme, u32)>,
}

impl Colors {
    pub fn follow(&mut self, s: &Settings, robot: u32) {
        let now = &theme::chosen(s).theme;
        if self.of.as_ref().is_some_and(|(theme, color)| theme == now && *color == robot) {
            return;
        }
        kit::color_match(over(&theme::vars(now, &format!("#{robot:06x}"))));
        self.of = Some((now.clone(), robot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How it comes is what the kit has without anybody's choice.
    #[test]
    fn nobody_sees_a_difference_before_choosing() {
        let first = over(&theme::vars(&theme::chosen(Settings::first()).theme, "#99df2c"));
        assert_eq!(Over { on_mark: kit::OVER.on_mark, mark: kit::OVER.mark, ..first }, kit::OVER);
    }
}
