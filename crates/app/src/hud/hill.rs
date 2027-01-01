//! King of the Hill on the screen: beside the clock whose it is and for how long it stays there, a chip
//! that says which way it is while one cannot see it, and what to do there for somebody new.
//! `src/screens/match/HillTag.tsx`, `src/game/hill/{client,pointer}.ts`.

use ig_net::message::Place;
use ig_sim::nearest_wall;

use super::*;
use crate::play::Hill;

const WAY: Icon = Icon::new(
    "which-way",
    r##"<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 1.500 21 21l-9-5.200L3 21z"/></svg>"##,
);
/// How often the walls between us and the hill are asked.
const LOOK_EVERY: f32 = 0.12;
/// Points from the end every one of them ticks.
const LAST: u32 = 10;
/// For these last seconds the chip points to where the hill will be.
const MOVING: f64 = 4.0;
/// Of half the window: an oval clear of the crosshair, the gun, the score and the kills.
const OVAL: Vec2 = vec2(0.8, 0.6);
/// Radians. The middle of the top belongs to the clock and to the badge.
const BESIDE: f32 = 0.42;
const WHITE: Color = Color::hex(0xFFFFFF);

#[derive(Default)]
pub struct HillView {
    /// Which one it was, whether ours, and whether contested.
    was: Option<(String, bool, bool)>,
    best: u32,
    /// Any of it is to be seen, and for how long that holds.
    seen: (bool, f32),
    /// Which side the chip was on last, so that it does not jump while the hill is straight ahead.
    left: bool,
    /// We stand on it.
    pub here: bool,
    /// What there was to hear: sounds by their name, and what the announcer says.
    pub heard: Vec<&'static str>,
    /// The colour all enemies have on this screen, if they have one.
    pub foe: Option<Color>,
}

/// A jump on it still counts, a ledge below it does not.
fn on(hill: &Place, feet: Vec3) -> bool {
    (feet[0] - hill.x).abs() <= hill.w / 2.0
        && (feet[2] - hill.z).abs() <= hill.d / 2.0
        && (-0.7..=3.7).contains(&(feet[1] - hill.y))
}

fn ours(game: &Game, hill: &Hill) -> bool {
    match hill.team {
        Some(team) => game.team() == Some(team),
        None => hill.by == Some(Who::Me) && game.watch.is_none(),
    }
}

/// The two halves of everything about it. White is nobody's, and an enemy's has the colour that enemies
/// have here.
fn colors(game: &Game, hill: &Hill, here: bool, foe: Option<Color>) -> [Color; 2] {
    if game.teams() {
        return match hill.team {
            _ if hill.contested => [team_color(0), team_color(1)],
            team => [team.map_or(WHITE, team_color); 2],
        };
    }
    let foe = foe.filter(|_| game.watch.is_none());
    let own = |who: Who| Color::hex(SKINS[game.skin(who) % SKINS.len()].1);
    let of = |who: Option<Who>| match who {
        Some(Who::Me) => own(Who::Me),
        Some(who) => foe.unwrap_or_else(|| own(who)),
        None => WHITE,
    };
    if !hill.contested {
        return [of(hill.by); 2];
    }
    let (by, vs, me) = (hill.by, hill.vs, Some(Who::Me));
    if game.watch.is_none() && (here || by == me || vs == me) {
        return [of(me), of(if by == me { vs } else { by.or(vs) })];
    }
    let [a, b] = [of(by), of(vs)];
    [a, if a == b { WHITE } else { b }]
}

/// Any of it on the screen and not behind a wall.
fn in_sight(hill: &Place, top: f64, camera: &Camera, aspect: f32, walls: &[ig_sim::Aabb]) -> bool {
    let eye = camera.eye;
    if on(hill, [eye[0], eye[1] - 1.6, eye[2]]) {
        return true;
    }
    let (w, d) = (hill.w * 0.35, hill.d * 0.35);
    let spots =
        [[-w, 0.3, -d], [w, 0.3, -d], [-w, 0.3, d], [w, 0.3, d], [0.0, 6.0, 0.0], [0.0, 14.0, 0.0], [0.0, top, 0.0]];
    spots.into_iter().any(|[x, up, z]| {
        let to = [hill.x + x, hill.y + up, hill.z + z];
        let [right, above, ahead] = camera.sees(to);
        let edge = ahead * camera.half * 0.96;
        if ahead <= 0.0 || right.abs() > edge * aspect || above.abs() > edge {
            return false;
        }
        let way: Vec3 = std::array::from_fn(|i| to[i] - eye[i]);
        let far = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        nearest_wall(eye, way.map(|v| v / far), walls).is_none_or(|w| w.0 >= far * 0.995)
    })
}

/// Where the chip stands, from the middle in parts of half the window. Straight ahead is up, beside us
/// the side, and behind us the lower half of it.
fn place_on_oval(turn: f32, left: bool) -> Vec2 {
    let a = (turn.abs() * 1.35).clamp(BESIDE, 1.9) * if left { -1.0 } else { 1.0 };
    vec2(a.sin() * OVAL.x, -a.cos() * OVAL.y)
}

/// Under the name and under the chip: the line that is on the floor.
fn floor_line(ui: &mut Ui, [a, b]: [Color; 2], high: f32) {
    ui.canvas(block().inset(0.0, Len::Auto, 0.0, 0.0).height(high).inert(), |p, size| {
        let half = (size.x / 2.0).round();
        p.fill(rect(0.0, -1.0, size.x, 1.0), Color::hex(0).alpha(0.45));
        p.fill(rect(0.0, 0.0, half, size.y), a);
        p.fill(rect(half, 0.0, size.x - half, size.y), b);
    });
}

impl HillView {
    /// The two halves of whose it is, for the hill in the world.
    pub fn colors(&self, game: &Game) -> [Color; 2] {
        game.hill_seen().map_or([WHITE; 2], |hill| colors(game, &hill, self.here, self.foe))
    }

    pub fn step(&mut self, game: &Game, dt: f32) {
        self.seen.1 -= dt;
        let hill = game.hill().filter(|_| game.vote.is_none());
        let Some(hill) = hill else {
            (self.was, self.best, self.here) = (None, 0, false);
            return;
        };
        self.here = game.watch.is_none() && game.alive() && on(hill.now, game.me.pos);
        let mine = ours(game, &hill);
        let (own, others) = game.standing();
        let (top, limit) = (own.max(others), game.frag_limit());
        if top > self.best && self.best > 0 && limit > top && limit - top < LAST {
            self.heard.push("hill-tick");
        }
        self.best = top;
        let Some((id, was_mine, was_contested)) = &mut self.was else {
            self.was = Some((hill.now.id.clone(), mine, hill.contested));
            return;
        };
        let was = (std::mem::replace(was_mine, mine), std::mem::replace(was_contested, hill.contested));
        if *id != hill.now.id {
            id.clone_from(&hill.now.id);
            self.heard.push("hill-moved");
            return;
        }
        if mine && !was.0 {
            self.heard.extend(["hill-capture", "hill-captured"]);
        } else if was.0 && !mine {
            self.heard.push("hill-lost");
        }
        if hill.contested && !was.1 && (mine || self.here) {
            self.heard.push("hill-contested");
        }
    }

    /// On both sides of the clock.
    pub(super) fn tags(&self, ui: &mut Ui, game: &Game) {
        let o = kit::over();
        let Some(hill) = game.hill() else { return };
        let middle = ui.window().x / 2.0;
        let holder = match (hill.team, hill.by) {
            _ if hill.contested => Some("Contested"),
            (Some(team), _) => Some(board::team_name(team)),
            (None, Some(Who::Me)) if game.watch.is_none() => Some("You"),
            (None, by) => by.map(|who| game.name_of(who)),
        };
        let foot = Corners([Corner::Square, Corner::Square, Corner::Round(6.0), Corner::Round(6.0)]);
        let tag = || row().height(42.0).pad_x(14.0).gap(8.0).corners(foot).fill(o.panel).clip();
        if let Some(holder) = holder {
            row().at(0.0, 0.0).width(middle - 72.0).justify(Justify::End).inert().show(ui, |ui| {
                tag().max_width(232.0).show(ui, |ui| {
                    kit::on_panel(holder, words(22.0), o.text).yields().show(ui);
                    floor_line(ui, colors(game, &hill, self.here, self.foe), 6.0);
                });
            });
        }
        let seconds = hill.moves_in.ceil().max(0.0) as u32;
        let ink = if seconds <= 10 { o.gold } else { o.text };
        row().at(middle + 72.0, 0.0).inert().show(ui, |ui| {
            tag().show(ui, |ui| {
                icon(symbols::HILL.0[0], 26.0).color(ink).show(ui);
                kit::count_on_panel(seconds, big(27.0), ink).show(ui);
            });
        });
    }

    /// Which way it is, and how far, as long as it cannot be seen.
    pub(super) fn way(&mut self, ui: &mut Ui, game: &Game, view: &View) {
        let o = kit::over();
        let Some(hill) = game.hill() else { return };
        let next = hill.next.filter(|_| hill.moves_in < MOVING);
        let to = next.unwrap_or(hill.now);
        let (size, camera) = (ui.window(), Camera::new(view));
        if self.seen.1 <= 0.0 {
            let top = if next.is_some() { 14.0 } else { 26.0 };
            self.seen = (in_sight(to, top, &camera, size.x / size.y, &game.world.walls), LOOK_EVERY);
        }
        if self.seen.0 {
            return;
        }
        let at = [to.x, to.y + 1.0, to.z];
        let [right, _, ahead] = camera.sees(at);
        let far = (0..3).map(|i| (at[i] - camera.eye[i]).powi(2)).sum::<f64>().sqrt();
        let turn = right.atan2(ahead);
        if turn.abs() > 0.08 {
            self.left = turn < 0.0;
        }
        let place = place_on_oval(turn, self.left);
        let (x, y) = (size.x / 2.0 * (1.0 + place.x), size.y / 2.0 * (1.0 + place.y));
        let ink = if next.is_some() { o.gold } else { o.text };
        let line = if next.is_some() { [o.gold; 2] } else { colors(game, &hill, self.here, self.foe) };
        row().at(x - 120.0, y - 20.0).width(240.0).justify(Justify::Center).inert().show(ui, |ui| {
            let el = row().height(40.0).gap(7.0).pads(9.0, 0.0, 11.0, 5.0).round(5.0).fill(o.panel).clip();
            el.show(ui, |ui| {
                icon(symbols::HILL.0[0], 25.0).color(ink).show(ui);
                row().size(21.5, 21.5).rotate(turn.to_degrees()).show(ui, |ui| _ = icon(WAY, 21.5).color(ink).show(ui));
                row().min_width(27.5).show(ui, |ui| _ = kit::count_on_panel(far.round(), big(25.0), ink).show(ui));
                floor_line(ui, line, 5.0);
            });
        });
    }

    /// Once in a player's life.
    pub(super) fn hint(&self, ui: &mut Ui, game: &Game) {
        if self.here || game.hill().is_none() {
            return;
        }
        let wide = row().at(0.0, 262.0).width(pct(100.0)).gap(12.0).center().inert();
        wide.show(ui, |ui| {
            kit::sym_on_picture(ui, symbols::HILL, 35.0);
            on_match("Stand on the hill", big(38.0), BRIGHT).show(ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hill() -> Place {
        Place { id: "north-gate".into(), x: 0.0, y: 6.0, z: -24.0, w: 7.0, d: 6.0 }
    }

    #[test]
    fn a_jump_on_it_counts() {
        assert!(on(&hill(), [3.4, 9.0, -21.1]));
        assert!(!on(&hill(), [3.6, 6.0, -24.0]) && !on(&hill(), [0.0, 5.0, -24.0]));
    }

    /// As `hill/client.ts` has it: `foe` is never for ourselves, and two of one colour are told apart.
    #[test]
    fn an_enemy_on_it_has_the_colour_enemies_have() {
        use crate::bots::Against;
        let alone = Against { mode: Mode::Hill, bots: 2, skill: 0 };
        let game = Game::offline("causeway", alone, 3).unwrap();
        let (now, pink) = (hill(), Color::hex(0xFF2D95));
        let of = |by, vs: Option<Who>, here, foe| {
            let contested = vs.is_some();
            let hill = Hill { now: &now, next: None, moves_in: 20.0, by, vs, team: None, contested };
            colors(&game, &hill, here, foe)
        };
        let own = |who| Color::hex(SKINS[game.skin(who) % SKINS.len()].1);
        let (me, a, b) = (Who::Me, Who::Bot(0), Who::Bot(1));
        assert_eq!(of(Some(a), None, false, None), [own(a); 2]);
        assert_eq!(of(Some(a), None, false, Some(pink)), [pink; 2]);
        assert_eq!(of(Some(me), None, true, Some(pink)), [own(me); 2]);
        assert_eq!(of(Some(a), Some(me), true, Some(pink)), [own(me), pink]);
        assert_eq!(of(Some(a), Some(b), false, Some(pink)), [pink, WHITE]);
        assert_eq!(of(None, None, false, Some(pink)), [WHITE; 2]);
    }

    #[test]
    fn the_chip_stays_out_of_the_middle() {
        for i in -31..=31 {
            let turn = i as f32 / 10.0;
            let at = place_on_oval(turn, turn < 0.0);
            assert!((at.x / OVAL.x).hypot(at.y / OVAL.y) > 0.99);
            assert!(at.x.abs() > 0.3 && (at.x > 0.0) == (turn >= 0.0), "{turn}: {at:?}");
        }
        assert!(place_on_oval(3.0, false).y > 0.0, "behind us is down");
    }

    #[test]
    fn a_wall_hides_it() {
        let hill = hill();
        let sees = |eye: [f32; 3], yaw: f32, walls: &[ig_sim::Aabb]| {
            let camera = Camera::new(&View { eye, yaw, pitch: 0.0, fov: 1.5 });
            in_sight(&hill, 26.0, &camera, 16.0 / 9.0, walls)
        };
        let wall = ig_sim::Aabb { min: [-50.0, 0.0, -10.0], max: [50.0, 90.0, -9.0] };
        assert!(sees([0.0, 7.6, 10.0], 0.0, &[]));
        assert!(!sees([0.0, 7.6, 10.0], 0.0, &[wall]));
        assert!(!sees([0.0, 7.6, 10.0], std::f32::consts::PI, &[]), "behind us");
        assert!(sees([0.0, 7.6, -24.0], 2.0, &[wall]), "under our feet");
    }
}
