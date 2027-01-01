//! The game's side of the range, and nothing of it that the range itself has: what whoever runs the match
//! does with a [`Link`], a player and a gun.
#![allow(dead_code)]

#[path = "../../../sim/tests/kit/mod.rs"]
pub mod kit;
pub mod server;

use aim_ui::input::{Code, Key, KeyPress, Modifiers};
use ig_desk::Desk;
use ig_shell::{Ask, Cx, Doll, Keep, Lobby, Page, Pages};
use ig_sim::constants::{EYE_HEIGHT, RAIL_RANGE, RAIL_START, TICK_DT};
use ig_sim::{Arena, Input, Player, Vec3, ray_box, view_dir};
use ig_training::range::{Kill, News, Range};
use ig_training::shots::{Aim, aim_at, between, wrap};
use ig_training::tables::Drill;
use ig_training::{Link, Training};

/// Turns the player and presses keys. True: the trigger.
pub trait Hands: FnMut(&Range, &mut Player, &mut Input) -> bool {}
impl<F: FnMut(&Range, &mut Player, &mut Input) -> bool> Hands for F {}

pub struct App {
    pub pages: Training,
    pub link: Link,
    pub map: Arena,
    pub desk: Desk,
    pub keep: Keep,
    pub asks: Vec<Ask>,
    /// Seconds since the program began, and what the clock said then.
    pub now: f64,
    pub clock: f64,
    pub me: Player,
    pub gun: f64,
    pub news: Vec<News>,
    pub kills: Vec<Kill>,
    dolls: Vec<Doll>,
    lobby: Lobby,
}

impl App {
    pub fn new(desk: Desk, keep: Keep, clock: f64) -> App {
        let pages = Training::default();
        App {
            link: pages.link(),
            pages,
            map: kit::arena("training"),
            desk,
            keep,
            asks: Vec::new(),
            now: 0.0,
            clock,
            me: Player::new([0.0; 3]),
            gun: 0.0,
            news: Vec::new(),
            kills: Vec::new(),
            dolls: Vec::new(),
            lobby: Lobby::default(),
        }
    }

    /// The page, and what lies over it.
    pub fn draw(&mut self, page: Page, ui: &mut aim_ui::Ui) {
        self.pages(|p, cx| {
            if p.has(page) {
                p.view(page, ui, cx);
            }
            p.over(page, ui, cx);
        });
    }

    fn pages<T>(&mut self, f: impl FnOnce(&mut Training, &mut Cx) -> T) -> T {
        let mut cx = Cx {
            desk: &mut self.desk,
            asks: &mut self.asks,
            dolls: &mut self.dolls,
            keep: &self.keep,
            now: self.now,
            clock: self.clock + self.now * 1000.0,
            calm: false,
            fine: true,
            online: true,
            name: "",
            lobby: &self.lobby,
        };
        f(&mut self.pages, &mut cx)
    }

    pub fn open(&mut self, page: Page) {
        self.pages(|p, cx| p.opened(page, cx));
        for ask in std::mem::take(&mut self.asks) {
            assert_eq!(ask, Ask::Resume);
            assert!(self.link.wanted().is_some());
            self.link.enter(&self.map, &mut self.me, &mut self.gun);
            self.pages(|p, cx| p.opened(Page::Match, cx));
        }
    }

    /// Once for every picture.
    pub fn frame(&mut self) {
        self.desk.step();
        self.pages(|p, cx| p.step(0.0, cx));
    }

    /// True: it was for the range.
    pub fn press(&mut self, code: Code) -> bool {
        let key = Key::Character(String::new());
        let press = KeyPress { code, key, mods: Modifiers::empty(), down: true, repeat: false };
        let taken = self.pages(|p, cx| p.key(&press, cx));
        if let Some(mut range) = self.link.range() {
            range.settle(&mut self.me, &mut self.gun);
        }
        taken
    }

    pub fn tick(&mut self, hands: &mut impl Hands) {
        let App { map, me, gun, .. } = self;
        let Some(mut range) = self.link.range() else { return };
        let before = me.pos;
        let mut input = Input::default();
        let fire = hands(&range, me, &mut input);
        range.hands(&mut input, me, gun, self.now * 1000.0);
        me.step(input, TICK_DT, &map.boxes, range.frozen());
        *gun = (*gun - TICK_DT).max(0.0);
        range.tick(TICK_DT, me, gun);
        self.news.extend(range.news());
        if fire && range.may_fire() && (*gun == 0.0 || range.free_fire()) {
            let moved = (0..3).any(|a| (me.pos[a] - before[a]).abs() > 1.0);
            // As drawn half a tick after the last one.
            let feet = if moved { me.pos } else { [0, 1, 2].map(|a| (before[a] + me.pos[a]) / 2.0) };
            let aim = Aim { yaw: me.yaw, pitch: me.pitch };
            let reach = reach(map, feet, aim);
            self.kills.extend(range.shot(me, gun, feet, aim, reach));
            self.news.extend(range.news());
        }
        drop(range);
        self.now += TICK_DT;
        self.frame();
    }

    /// Until the drill is over.
    pub fn drill(&mut self, hands: &mut impl Hands) {
        let ended = |range: &Range| range.result().is_some();
        for _ in 0..64 * 200 {
            self.tick(hands);
            if self.link.range().is_none_or(|r| ended(&r)) {
                return;
            }
        }
        panic!("the drill does not end");
    }

    pub fn sounds(&self, name: &str) -> usize {
        self.news.iter().filter(|n| **n == News::Sound(name2(name))).count()
    }
}

fn name2(name: &str) -> &'static str {
    ["uiClick", "uiConfirm", "sting.objective", "sting.victory", "sting.reward"]
        .into_iter()
        .find(|n| *n == name)
        .expect("a sound of the range")
}

/// To the first wall, from where the rail begins.
fn reach(map: &Arena, feet: Vec3, aim: Aim) -> f64 {
    let dir = view_dir(aim.yaw, aim.pitch);
    let eye = [feet[0], feet[1] + EYE_HEIGHT, feet[2]];
    let from = [0, 1, 2].map(|a| eye[a] + dir[a] * RAIL_START);
    map.boxes.iter().filter_map(|b| ray_box(from, dir, b)).filter(|t| *t > 0.0).fold(RAIL_RANGE, f64::min)
}

/// Turns to the nearest robot, a part of the way each tick, and shoots once it is there.
pub fn steady(range: &Range, me: &mut Player, _: &mut Input) -> bool {
    let aim = Aim { yaw: me.yaw, pitch: me.pitch };
    let off = |at: Vec3| between(aim, aim_at(me.pos, at));
    // Some fall only to a shot in the head, which is so much above the middle.
    let up = if range.drill() == Some(Drill::Heads) { 0.65 } else { 0.0 };
    let near =
        range.robots().map(|r| [r.feet[0], r.feet[1] + up, r.feet[2]]).min_by(|a, b| off(*a).total_cmp(&off(*b)));
    let Some(near) = near else { return false };
    let goal = aim_at(me.pos, near);
    me.yaw += wrap(goal.yaw - me.yaw) * 0.3;
    me.pitch += (goal.pitch - me.pitch) * 0.3;
    between(Aim { yaw: me.yaw, pitch: me.pitch }, goal) < 0.8
}

/// Waits for the gun, turns nine tenths of the way at once, and shoots: too slow a mouse.
pub fn short() -> impl Hands {
    let (mut wait, mut from) = (0, None);
    move |range: &Range, me: &mut Player, _: &mut Input| {
        wait += 1;
        let Some(to) = range.robots().next().map(|r| aim_at(me.pos, r.feet)) else { return false };
        if wait < 110 {
            return false;
        }
        let (yaw, pitch) = *from.get_or_insert((me.yaw, me.pitch));
        let part = 0.3 * f64::from(wait - 109);
        (me.yaw, me.pitch) = (yaw + wrap(to.yaw - yaw) * part, pitch + (to.pitch - pitch) * part);
        if part < 0.89 {
            return false;
        }
        (wait, from) = (0, None);
        true
    }
}

pub fn idle(_: &Range, _: &mut Player, _: &mut Input) -> bool {
    false
}

/// Keys that were written down: how far the view turned, and what was pressed. As
/// `tools/export/vectors-training.ts` writes them.
pub fn played(keys: Vec<i64>) -> impl Hands {
    let (mut keys, mut yaw, mut pitch) = (keys.into_iter(), 0, 0);
    let steps = |v: i64| v as f64 / 262_144.0;
    move |_: &Range, me: &mut Player, input: &mut Input| {
        let Some(turn) = keys.next() else { return false };
        let mut next = || keys.next().unwrap_or_default();
        yaw += turn;
        pitch += next();
        (me.yaw, me.pitch) = (steps(yaw), steps(pitch));
        let k = next();
        (input.forward, input.jump, input.dash) = (true, k & 1 != 0, k & 2 != 0);
        if k & 4 != 0 {
            input.boost = true;
            input.boost_aim = Some([steps(next()), steps(next())]);
        }
        false
    }
}

/// A folder of its own for the small files of one test.
pub fn folder(name: &str) -> Keep {
    let at = option_env!("CARGO_TARGET_TMPDIR").map_or_else(std::env::temp_dir, Into::into).join("training").join(name);
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(&at).expect("a folder for the test");
    Keep(Some(at))
}
