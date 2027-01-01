//! A controller in a match: once a frame, right before the frame's look goes out, what the hands did
//! since the last one. `src/pad/hands.ts` of the web game, with one difference. There everything since
//! the last frame happens at once; here each button knows when it went down, and a shot goes where the
//! stick had turned the view by then.

use crate::aim::{Sample, Trail};
use crate::assist::{Assist, Near, Part};
use crate::holds::walk;
use crate::setup::{Binds, Button, Does, GyroWhen, Setup};
use crate::stick::{StickLook, push};

/// How quickly "Center view" gets there, by the second.
const LEVEL: f64 = 22.0;

/// What is held in a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Fire,
    Boost,
    Jump,
    Dash,
    Zoom,
    Scores,
}

/// What is done once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Inspect,
    Taunt,
    /// "Good game", "Nice shot".
    Gg,
    Nice,
    Chat,
    /// The pause menu.
    Pause,
    /// The key 1 to 4 that stands on the screen right now ([`crate::signs::Shown`]) …
    Nth(u8),
    /// … Enter …
    Enter,
    /// … or the letter that this button stands for there.
    Letter(Does),
    /// Through the open list, and the line one is on.
    Up,
    Down,
    Take,
}

/// How the view stands.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    /// Radians, up is more.
    pub pitch: f64,
    /// How much slower a turn of the mouse is now that we are zoomed in; 1 without.
    pub scale: f64,
    pub zoomed: bool,
    /// How far in it is by now, 0 to 1.
    pub zoom: f64,
}

/// What a match lets a controller do, and what it asks of it.
pub trait Play {
    fn look(&self) -> Look;
    /// Who is there for the aim assist: calls `help` with them, or not at all while there is none
    /// ([`crate::assist::may_help`]).
    fn near(&self, help: &mut dyn FnMut(&Near));
    /// A list is open to choose from: the cross and the button for yes are for it.
    fn list(&self) -> bool {
        false
    }
    /// Radians, to the right and down.
    fn turn(&mut self, right: f64, down: f64);
    /// To the right and forward, at most 1 long. Once a frame.
    fn walk(&mut self, way: [f64; 2]);
    /// `at`: when, on the clock of `aim_rt`.
    fn press(&mut self, what: Press, down: bool, at: u64);
    /// Nothing that [`Play::press`] said is down is down any more.
    fn let_go(&mut self);
    fn act(&mut self, what: Act);
}

/// Something that happened since the last frame, in its order.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    pub at: u64,
    pub what: Did,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Did {
    /// Where the right stick is from now on, its rest taken off.
    Stick([f64; 2]),
    Press(Button),
    Release(Button),
    /// The whole controller, by its sensor: radians to the right and down.
    Turned([f64; 2]),
    /// The end of the frame.
    End,
}

/// How everything stands at the end of the frame.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Stand {
    pub left: [f64; 2],
    pub right: [f64; 2],
    pub down: u32,
}

pub struct Hands {
    /// Nobody plays with it now.
    asleep: bool,
    down: u32,
    /// Still down from before: the A that said "Play" is no jump.
    wait: u32,
    level: bool,
    gyro_held: bool,
    /// Where the right stick was at the end of the last frame, and how far the left one was pushed.
    stick: [f64; 2],
    walked: f64,
    look: StickLook,
    help: Assist,
    trail: Trail,
    binds: Binds,
    table: [Option<Does>; 22],
}

impl Default for Hands {
    fn default() -> Hands {
        Hands {
            asleep: true,
            down: 0,
            wait: 0,
            level: false,
            gyro_held: false,
            stick: [0.0; 2],
            walked: 0.0,
            look: StickLook::default(),
            help: Assist::default(),
            trail: Trail::default(),
            binds: Binds::DEFAULT,
            table: Binds::DEFAULT.table(),
        }
    }
}

impl Hands {
    /// Nobody plays with it from here on. What is held then belongs to something else.
    pub fn sleep(&mut self) {
        self.asleep = true;
    }

    pub fn turned_otherwise(&mut self) {
        self.trail.give_up();
    }

    /// The stick since the last time this was asked, for the server.
    pub fn took(&mut self) -> Option<Sample> {
        self.trail.take()
    }

    /// How close the aim assist sees somebody, 0 to 1.
    pub fn helped(&self) -> f64 {
        self.help.is_on()
    }

    /// `from` and `to`: the frame, on the clock of `aim_rt`. `keys`: what stands on the screen just now.
    pub(crate) fn play(
        &mut self,
        s: &Setup,
        steps: &[Step],
        stand: Stand,
        keys: crate::signs::Shown,
        (from, to): (u64, u64),
        game: &mut dyn Play,
    ) {
        if s.binds != self.binds {
            (self.binds, self.table) = (s.binds, s.binds.table());
        }
        let woke = std::mem::take(&mut self.asleep);
        if woke {
            (self.wait, self.down, self.level, self.gyro_held) = (stand.down, 0, false, false);
            (self.look, self.stick) = (StickLook::default(), stand.right);
            self.help.clear();
            game.let_go();
        }
        let way = walk(stand.left[0], stand.left[1], s.dead_move);
        game.walk(way);
        let walked = (std::mem::replace(&mut self.walked, way[0].hypot(way[1])), self.walked);

        let dt = to.saturating_sub(from) as f64 / 1e9;
        let view = game.look();
        let steps = if woke { &[] } else { steps };
        let mut helped = [0.0; 2];
        // Until when that help is good: a shot knows nothing of what the hands do after it.
        let (mut good, mut first) = (None, true);

        let mut last = from;
        let mut turned_by_stick = false;
        // Pressed in this frame, it begins with the next one.
        let level = self.level;
        for (n, step) in steps.iter().copied().chain([Step { at: to, what: Did::End }]).enumerate() {
            if good.is_none() {
                let rest = steps.get(n..).unwrap_or_default();
                let shot = rest.iter().position(|s| self.shoots(s));
                let until = shot.map_or(to, |i| rest[i].at.clamp(last, to));
                let walked = if shot.is_some() { walked.0 } else { walked.1 };
                let part = Part { took: until.saturating_sub(last) as f64 / 1e9, frame: dt, first };
                helped = self.help_of(s, &rest[..shot.unwrap_or(rest.len())], (last, until), part, walked, view, game);
                first &= part.took <= 0.0;
                good = Some(until);
            }
            let at = step.at.clamp(last, to);
            let part = (at - last) as f64 / 1e9;
            if part > 0.0 {
                let [x, y] = self.look.step(self.stick[0], self.stick[1], &s.stick, view.zoom, part);
                let (right, down) = (x + helped[0] * part, y + helped[1] * part);
                if right != 0.0 || down != 0.0 {
                    game.turn(right, down);
                }
                turned_by_stick |= y != 0.0;
                self.trail.add(self.stick, view.zoom, part, level);
                last = at;
            }
            match step.what {
                Did::End => {}
                Did::Stick(at) => self.stick = at,
                Did::Press(button) => {
                    if self.shoots(&step) {
                        good = None;
                    }
                    self.press(button, keys, at, game);
                }
                Did::Release(button) => self.release(button, at, game),
                Did::Turned([right, down]) => {
                    let now = match s.gyro_when {
                        GyroWhen::Hold => self.gyro_held,
                        GyroWhen::Always => !self.gyro_held,
                        GyroWhen::Zoom => !self.gyro_held && view.zoomed,
                    };
                    if s.gyro && now {
                        // The hand and the picture stay together, zoomed too.
                        game.turn(right * s.gyro_turn * view.scale, down * s.gyro_tilt * view.scale);
                    }
                }
            }
        }
        // By now it may be known better where it rests.
        self.stick = stand.right;
        if s.gyro {
            self.trail.give_up();
        }
        // What came and went while nobody looked.
        self.wait &= stand.down;
        if level {
            let left = game.look().pitch;
            let close = left.abs() < 0.01;
            if turned_by_stick {
                self.level = false;
            } else {
                game.turn(0.0, if close { left } else { left * (1.0 - (-LEVEL * dt).exp()) });
            }
            self.level &= !close;
        }
    }

    /// Something goes where we look right then.
    fn shoots(&self, step: &Step) -> bool {
        let Did::Press(button) = step.what else { return false };
        matches!(self.table[button as usize], Some(Does::Fire | Does::Boost))
    }

    /// What the aim assist adds to the stick from `from` to `to`, as radians a second.
    #[allow(clippy::too_many_arguments)]
    fn help_of(
        &mut self,
        s: &Setup,
        steps: &[Step],
        (from, to): (u64, u64),
        part: Part,
        walked: f64,
        view: Look,
        game: &dyn Play,
    ) -> [f64; 2] {
        let dt = part.took;
        if dt <= 0.0 {
            return [0.0; 2];
        }
        let mut helped = None;
        // Gyro aims better than any help, so it gets none.
        if s.stick.assist && !s.gyro {
            let help = &mut self.help;
            let (look, stick) = (self.look, self.stick);
            game.near(&mut |near| {
                let (mut look, mut stick, mut last, mut all) = (look, stick, from, [0.0; 2]);
                let end = Step { at: to, what: Did::End };
                for step in steps.iter().chain([&end]) {
                    let at = step.at.clamp(last, to);
                    let part = (at - last) as f64 / 1e9;
                    if part > 0.0 {
                        let [x, y] = look.step(stick[0], stick[1], &s.stick, view.zoom, part);
                        all = [all[0] + x, all[1] + y];
                    }
                    last = at;
                    if let Did::Stick(to) = step.what {
                        stick = to;
                    }
                }
                let aim = push(stick[0], stick[1], s.stick.dead, s.stick.full);
                let with = help.step(near, all, aim, walked, part);
                helped = Some([(with[0] - all[0]) / dt, (with[1] - all[1]) / dt]);
            });
        }
        if helped.is_none() {
            self.help.clear();
        }
        helped.unwrap_or_default()
    }

    fn press(&mut self, button: Button, keys: crate::signs::Shown, at: u64, game: &mut dyn Play) {
        // It was held when we came, and let go since.
        self.wait &= !button.bit();
        self.down |= button.bit();
        if game.list() {
            let through = match button {
                Button::Up => Some(Act::Up),
                Button::Down => Some(Act::Down),
                b if b == crate::glyphs::yes(crate::signs::now().family) => Some(Act::Take),
                _ => None,
            };
            if let Some(act) = through {
                return game.act(act);
            }
        }
        let nth = [Button::Left, Button::Up, Button::Right, Button::Down].iter().position(|b| *b == button);
        if let Some(n) = nth.map(|n| n as u8 + 1).filter(|n| keys.nth(*n)) {
            return game.act(Act::Nth(n));
        }
        let Some(does) = self.table[button as usize] else { return };
        if does == Does::Inspect && keys.enter() {
            return game.act(Act::Enter);
        }
        if keys.letter(does) {
            return game.act(Act::Letter(does));
        }
        match does {
            Does::Center => self.level = true,
            Does::Gyro => self.gyro_held = true,
            Does::Inspect => game.act(Act::Inspect),
            Does::Taunt => game.act(Act::Taunt),
            Does::Gg => game.act(Act::Gg),
            Does::Nice => game.act(Act::Nice),
            Does::Chat => game.act(Act::Chat),
            Does::Pause => game.act(Act::Pause),
            held => {
                if let Some(what) = held_as(held) {
                    game.press(what, true, at);
                }
            }
        }
    }

    fn release(&mut self, button: Button, at: u64, game: &mut dyn Play) {
        if self.wait & button.bit() != 0 {
            self.wait &= !button.bit();
            return;
        }
        if self.down & button.bit() == 0 {
            return;
        }
        self.down &= !button.bit();
        let Some(does) = self.table[button as usize] else { return };
        // Its other button still holds it.
        if self.binds.of(does).iter().flatten().any(|b| self.down & b.bit() != 0) {
            return;
        }
        if does == Does::Gyro {
            self.gyro_held = false;
        } else if let Some(what) = held_as(does) {
            game.press(what, false, at);
        }
    }
}

fn held_as(does: Does) -> Option<Press> {
    Some(match does {
        Does::Fire => Press::Fire,
        Does::Boost => Press::Boost,
        Does::Jump => Press::Jump,
        Does::Dash => Press::Dash,
        Does::Zoom => Press::Zoom,
        Does::Scores => Press::Scores,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assist::{Mark, PULL};
    use crate::signs::Shown;
    use crate::stick::Stick;

    /// A match without a map: somebody runs to and fro in front of us.
    struct Alone {
        yaw: f64,
        pitch: f64,
        zoom: f64,
        marks: Vec<Mark>,
        fired: Vec<f64>,
        acts: Vec<Act>,
        /// How far the helped frames turned.
        helped: bool,
    }

    impl Alone {
        fn new() -> Alone {
            Alone { yaw: 0.0, pitch: 0.0, zoom: 0.0, marks: vec![], fired: vec![], acts: vec![], helped: false }
        }
    }

    impl Play for Alone {
        fn look(&self) -> Look {
            Look { pitch: self.pitch, scale: 1.0, zoomed: self.zoom > 0.5, zoom: self.zoom }
        }
        fn near(&self, help: &mut dyn FnMut(&Near)) {
            if self.helped {
                let (eye, yaw, pitch) = ([0.0, 1.6, 0.0], self.yaw, self.pitch);
                help(&Near { eye, yaw, pitch, marks: &self.marks, strength: PULL, sees: &|_| true });
            }
        }
        fn turn(&mut self, right: f64, down: f64) {
            (self.yaw, self.pitch) = (self.yaw - right, (self.pitch - down).clamp(-1.55, 1.55));
        }
        fn walk(&mut self, _: [f64; 2]) {}
        fn press(&mut self, what: Press, down: bool, _: u64) {
            if what == Press::Fire && down {
                self.fired.push(self.yaw);
            }
        }
        fn act(&mut self, what: Act) {
            self.acts.push(what);
        }
        fn let_go(&mut self) {}
    }

    /// As `steps` leave it.
    fn after(stand: &mut Stand, steps: &[Step]) -> Stand {
        for step in steps {
            match step.what {
                Did::Stick(at) => stand.right = at,
                Did::Press(b) => stand.down |= b.bit(),
                Did::Release(b) => stand.down &= !b.bit(),
                _ => {}
            }
        }
        *stand
    }

    const MS: u64 = 1_000_000;

    fn stick(at: u64, x: f64, y: f64) -> Step {
        Step { at, what: Did::Stick([x, y]) }
    }

    #[test]
    fn a_shot_goes_where_the_stick_had_turned_by_then_at_any_frame_rate() {
        let setup = Setup { stick: Stick { edge: 0.0, ..Stick::DEFAULT }, ..Setup::DEFAULT };
        // Pushed all the way at 5 ms, fired at 42 ms, let go at 83 ms.
        let all =
            [stick(5 * MS, 1.0, 0.0), Step { at: 42 * MS, what: Did::Press(Button::Rt) }, stick(83 * MS, 0.0, 0.0)];
        for frame in [4, 7, 16, 33, 100] {
            let (mut hands, mut game) = (Hands::default(), Alone::new());
            hands.play(&setup, &[], Stand::default(), Shown::default(), (0, 0), &mut game);
            let (mut from, mut stand) = (0, Stand::default());
            while from < 100 * MS {
                let to = (from + frame * MS).min(100 * MS);
                let now: Vec<Step> = all.iter().copied().filter(|s| s.at >= from && s.at < to).collect();
                hands.play(&setup, &now, after(&mut stand, &now), Shown::default(), (from, to), &mut game);
                from = to;
            }
            let degrees = |v: f64| (-v).to_degrees();
            assert!((degrees(game.fired[0]) - 260.0 * 0.037).abs() < 1e-9, "{frame} ms: {}", degrees(game.fired[0]));
            assert!((degrees(game.yaw) - 260.0 * 0.078).abs() < 1e-9, "{frame} ms: {}", degrees(game.yaw));
        }
    }

    /// Somebody runs past. What the stick does after the shot changes nothing of where it went.
    #[test]
    fn a_shot_knows_nothing_of_what_comes_after_it() {
        let setup = Setup { stick: Stick { edge: 0.0, ..Stick::DEFAULT }, ..Setup::DEFAULT };
        let shot = Step { at: 190 * MS, what: Did::Press(Button::Rt) };
        let fired = |later: &[Step]| {
            let (mut hands, mut game, mut stand) = (Hands::default(), Alone::new(), Stand::default());
            game.helped = true;
            let mut way = 0.0;
            hands.play(&setup, &[], stand, Shown::default(), (0, 0), &mut game);
            for (n, steps) in [vec![stick(MS, 0.3, 0.0)], [&[shot], later].concat(), vec![]].iter().enumerate() {
                way += 0.4;
                game.marks = vec![Mark { who: 1, feet: [way, 0.0, -12.0] }];
                let from = n as u64 * 100 * MS;
                let stand = after(&mut stand, steps);
                hands.play(&setup, steps, stand, Shown::default(), (from, from + 100 * MS), &mut game);
            }
            (game.fired[0], game.yaw)
        };
        let (plain, end) = fired(&[]);
        let (same, other) = fired(&[stick(195 * MS, 1.0, 0.0)]);
        assert_eq!(plain, same);
        assert!(end != other && plain != 0.0);
    }

    #[test]
    fn whoever_comes_back_finds_nothing_held_and_the_stick_where_it_is() {
        struct Kept(Alone, u32);
        impl Play for Kept {
            fn look(&self) -> Look {
                self.0.look()
            }
            fn near(&self, _: &mut dyn FnMut(&Near)) {}
            fn turn(&mut self, right: f64, down: f64) {
                self.0.turn(right, down);
            }
            fn walk(&mut self, _: [f64; 2]) {}
            fn press(&mut self, _: Press, _: bool, _: u64) {}
            fn let_go(&mut self) {
                self.1 += 1;
            }
            fn act(&mut self, _: Act) {}
        }
        let (mut hands, mut game) = (Hands::default(), Kept(Alone::new(), 0));
        let setup = Setup::DEFAULT;
        let full = Stand { right: [1.0, 0.0], ..Stand::default() };
        hands.play(&setup, &[], full, Shown::default(), (0, 10 * MS), &mut game);
        assert!(game.0.yaw != 0.0 && game.1 == 1);
        // To a page and back. Somebody let go of it there.
        hands.sleep();
        let yaw = game.0.yaw;
        hands.play(&setup, &[], Stand::default(), Shown::default(), (20 * MS, 30 * MS), &mut game);
        assert_eq!((game.0.yaw, game.1), (yaw, 2));
    }

    #[test]
    fn the_cross_presses_what_stands_on_the_screen_and_the_view_comes_level() {
        let (mut hands, mut game) = (Hands::default(), Alone::new());
        let press = |b| [Step { at: 0, what: Did::Press(b) }];
        let setup = Setup::DEFAULT;
        hands.play(&setup, &[], Stand::default(), Shown::default(), (0, 0), &mut game);
        crate::signs::set(crate::signs::Now { on: true, plays: true, ..crate::signs::now() });
        crate::signs::shows(crate::signs::What::Nth(1));
        crate::place::drawn();
        crate::signs::begin();
        for button in [Button::Left, Button::Up] {
            hands.play(&setup, &press(button), Stand::default(), crate::signs::shown(), (0, MS), &mut game);
        }
        assert_eq!(game.acts, [Act::Nth(1), Act::Taunt], "1 is there, 2 is not");
        game.pitch = 0.9;
        hands.play(&setup, &press(Button::X), Stand::default(), Shown::default(), (0, MS), &mut game);
        for n in 0..200 {
            hands.play(&setup, &[], Stand::default(), Shown::default(), (n * 5 * MS, (n + 1) * 5 * MS), &mut game);
        }
        assert_eq!(game.pitch, 0.0);
    }

    /// For the web game's own check of a stick: `tests/check.mts` reads what this writes.
    #[test]
    #[ignore = "writes a file"]
    fn a_match_for_the_servers_check() {
        let mut said = Vec::new();
        for (n, fps) in [30.0, 60.0, 144.0, 360.0, 1000.0].into_iter().enumerate() {
            let setup = match n {
                1 => Setup {
                    stick: Stick { turn: 600.0, edge: 300.0, edge_rise: 1.0, ..Stick::DEFAULT },
                    ..Setup::DEFAULT
                },
                2 => Setup { stick: Stick { invert: true, curve: [0.03, 0.34], ..Stick::DEFAULT }, ..Setup::DEFAULT },
                _ => Setup::DEFAULT,
            };
            let (mut hands, mut game, mut dice) = (Hands::default(), Alone::new(), 9u64);
            game.helped = true;
            let mut roll = || {
                dice = dice * 16807 % 2_147_483_647;
                dice as f64 / 2_147_483_647.0
            };
            hands.play(&setup, &[], Stand::default(), Shown::default(), (0, 0), &mut game);
            let (mut from, mut owed, mut tick, mut change, mut looks) = (0u64, 0.0, 0u32, 0u64, Vec::new());
            let mut stand = Stand::default();
            while from < 60_000 * MS {
                let to = from + (1e9 / fps * (0.8 + 0.4 * roll())) as u64;
                let mut steps = Vec::new();
                while change < to {
                    let (way, far) = (roll() * 6.3, if roll() < 0.4 { 1.0 } else { roll() });
                    steps.push(stick(change.max(from), way.cos() * far, way.sin() * far * 0.4));
                    change += (roll() * 300.0) as u64 * MS;
                }
                if roll() < 0.3 / fps {
                    steps.push(Step { at: to, what: Did::Press(Button::X) });
                }
                let t = to as f64 / 1e9;
                let aside = (t * 0.7).sin() * 6.0;
                game.marks =
                    vec![Mark { who: 1, feet: [-game.yaw.sin() * 12.0 + aside * 0.1, 0.0, -game.yaw.cos() * 12.0] }];
                game.zoom = if t % 9.0 < 2.0 { 1.0 } else { 0.0 };
                let now = Stand { down: 0, ..after(&mut stand, &steps) };
                hands.play(&setup, &steps, now, Shown::default(), (from, to), &mut game);
                owed += (to - from) as f64 / 1e9;
                from = to;
                let before = tick;
                while owed >= 1.0 / 64.0 {
                    owed -= 1.0 / 64.0;
                    tick += 1;
                }
                if tick != before {
                    let sample = hands.took().map(|s| serde_json::json!([s.x, s.y, s.took, s.zoom, s.level]));
                    looks.push(serde_json::json!([tick, game.yaw, game.pitch, sample, tick - before]));
                }
            }
            said.push(serde_json::json!({ "fps": fps, "stick": setup.stick.said(), "looks": looks }));
        }
        std::fs::write(std::env::var("SAID").unwrap(), serde_json::Value::from(said).to_string()).unwrap();
    }
}
