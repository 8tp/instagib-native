//! `instagib --walk FILE`: goes through the pages without a window as somebody with a mouse and a
//! keyboard would, and takes pictures on the way. For looking at our own work, and for trying
//! what needs a server: a click is a click, and the answer is the server's.
//!
//! One step on each line:
//!
//! ```text
//! sign NAME PASSWORD      as this account; the cookie is kept for the next walk
//! afresh                  as somebody who never was here
//! page market             opens it, as a link would
//! player NAME             the card of somebody
//! link instagib://play    as if the system had handed it over
//! click Buy now           in the middle of these words; "click Buy #2" is the second place
//! click 640,400           there, in pixels of the picture
//! move Buy now            only goes there
//! drag 100,200 400,200    with the button down
//! scroll 3                notches of the wheel, towards the end
//! type hello              as on a keyboard
//! key Enter               by its name: Escape, Tab, ArrowDown, F1 ...
//! hold KeyW 1.5           a key of the game, for so many seconds; without them it stays down
//! look 400 0              moves the mouse of a match by so many counts
//! press 1.5 Hold to trade the button stays down that long
//! down Play               the button goes down there and stays; "up" lets go
//! stand -5.8 24 3.14     in the Drive-in: over to there, whatever is in between
//! say {"type":"list"}     over the game's line, once it is up
//! hear {"type":"now"}     as if the server had said it; "@12" in it is so many seconds from now
//! calm yes                the game as somebody has it who wants nothing to fly about
//! time 4                  what a frame costs, over so many seconds
//! nearly 2                a match with bots: one of them is so many points from winning
//! slow 3 60               each frame of a minute that takes the processor over 3 ms, and what in it does;
//!                         "slow 3 4 market" opens that page first
//! set {"hud":{"size":1.2}}  settings, by their names in the file they are kept in
//! wait 2                  seconds
//! until results           until this page is there
//! film winner 1.5         until the end of a match has come to this: final, winner, intro or play, and so
//!                         many seconds into it
//! settle                  until the server has answered and everything stands still
//! words                   prints what is written on the page, and where
//! pad plug xbox           a controller made of code; then "unplug", "tap a", "hold rt", "let rt",
//!                         "stick left 0 -1"
//! wild 500 7              so many things nobody in their senses would do, the same ones for the same second
//!                         number; prints each. For finding what makes the program fall over.
//!                         "wild 500 7 market cases" stays on these pages, "plaza machine" goes from one
//!                         machine of the casino to the next
//! shot FILE               a picture, as it is now
//! ```
//!
//! Every step but the last four is followed by a `settle` of its own.
//!
//! Only on a server of one's own (`tools/town`): nobody who plays for real meets a program. For the
//! same reason no step aims or shoots at anybody.

use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, Instant};

use aim_rt::clock::now_ns;
use aim_ui::geom::{Rect, Vec2, vec2};
use aim_ui::input::{Code, Event, Key, KeyPress, MouseButton, NamedKey};
use ig_desk::{Desk, Sign};
use ig_net::message::Mode;

use crate::link::Link;
use crate::menu::{Ask, Page};
use crate::others::Others;
use crate::picture::stage;
use crate::settings::Settings;
use crate::stage::Stage;

const DT: f64 = 1.0 / 60.0;
/// The server has this long.
const PATIENCE: Duration = Duration::from_secs(15);
/// Whatever moves on a page has come to rest after so many seconds.
const REST: f64 = 0.8;

struct Walk {
    stage: Stage,
    mouse: aim_input::Sender,
    /// Runs ahead of the clock on the wall where nothing has to be waited for.
    now: u64,
    pad: Option<ig_pads::made::Made>,
}

pub fn walk(settings: Settings, size: (u32, u32), steps: &str) -> Result<(), String> {
    if settings.server == crate::settings::SERVER {
        return Err("not on the real server: see --server".into());
    }
    let (mut stage, mouse) = stage(settings, size)?;
    stage.settings.settle(None, stage.menu.card);
    stage.meet(Others::new(Desk::new(&stage.settings.server, None), None));
    stage.lobby = true;
    stage.ui.written();
    let mut walk = Walk { stage, mouse, now: now_ns(), pad: None };
    walk.settle()?;
    for (n, line) in steps.lines().enumerate() {
        let line = line.trim();
        if !line.is_empty() && !line.starts_with('#') {
            walk.step(line).map_err(|e| format!("line {}, {line}: {e}", n + 1))?;
        }
    }
    Ok(())
}

fn place(text: &str) -> Option<Vec2> {
    let (x, y) = text.trim().split_once(',')?;
    Some(vec2(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

impl Walk {
    fn step(&mut self, line: &str) -> Result<(), String> {
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        let number = |text: &str| text.trim().parse::<f64>().map_err(|_| format!("{text} is no number"));
        match word {
            "sign" => self.sign(rest)?,
            "afresh" => self.afresh()?,
            "page" => {
                let page = Page::named(rest).ok_or("no such page")?;
                self.stage.obey(Ask::Open(page))?;
            }
            "player" => self.stage.obey(Ask::Player(rest.into()))?,
            "link" => {
                let link = Link::read(rest, &crate::discord::application()).ok_or("no such link")?;
                self.stage.follow(link)?;
            }
            "bots" => self.stage.obey(Ask::Bots(Mode::Ffa))?,
            "online" => self.stage.obey(Ask::Online(None))?,
            "move" => self.go(rest)?,
            "click" => {
                self.go(rest)?;
                self.button(true)?;
                self.button(false)?;
            }
            "down" => {
                self.go(rest)?;
                self.button(true)?;
            }
            "up" => self.button(false)?,
            "press" => {
                let (seconds, what) = rest.split_once(char::is_whitespace).ok_or("for how long, and what?")?;
                self.go(what)?;
                self.button(true)?;
                self.wait(number(seconds)?)?;
                self.button(false)?;
            }
            "drag" => {
                let (from, to) = rest.split_once(char::is_whitespace).ok_or("from where to where?")?;
                let (from, to) = place(from).zip(place(to)).ok_or("two places, as 10,20 30,40")?;
                self.point(from)?;
                self.button(true)?;
                for i in 1..=8 {
                    self.point(from + (to - from) * (i as f32 / 8.0))?;
                }
                self.button(false)?;
            }
            "scroll" => self.event(Event::WheelLines(vec2(0.0, number(rest)? as f32)))?,
            "type" => {
                for letter in rest.chars() {
                    self.event(Event::Text(letter.into()))?;
                }
            }
            "key" => {
                self.key(rest)?;
            }
            "hold" => {
                // Without a time it stays down.
                let (key, seconds) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                let code = Code::from_str(key).map_err(|_| "no such key")?;
                let press = KeyPress { code, ..KeyPress::named(NamedKey::Unidentified) };
                self.event(Event::Key(press.clone()))?;
                if seconds.is_empty() {
                    return Ok(());
                }
                self.wait(number(seconds)?)?;
                self.event(Event::Key(KeyPress { down: false, ..press }))?;
            }
            "look" => {
                let (x, y) = rest.split_once(char::is_whitespace).ok_or("how far, and how far down?")?;
                let (dx, dy) = (number(x)? as i32, number(y)? as i32);
                self.mouse.motion(now_ns(), f64::from(dx), f64::from(dy));
                self.stage.read_mouse(now_ns());
            }
            "stand" => {
                let at: Vec<f64> = rest.split_whitespace().map(number).collect::<Result<_, _>>()?;
                let [x, z, yaw] = at[..] else { return Err("where, and which way: x z yaw".into()) };
                self.over_to(x, z, yaw)?;
            }
            "say" => self.stage.obey(Ask::Say(serde_json::from_str(rest).map_err(|e| e.to_string())?))?,
            "hear" => {
                // `@12` is so many seconds from now.
                let now = crate::others::clock() + self.stage.others.now.ahead;
                let mut words: Vec<String> = rest.split('@').map(Into::into).collect();
                for w in words.iter_mut().skip(1) {
                    let n = w.find(|c: char| !c.is_ascii_digit() && c != '-').unwrap_or(w.len());
                    let at = now + w[..n].parse::<f64>().unwrap_or(0.0) * 1000.0;
                    *w = format!("{at:.0}{}", &w[n..]);
                }
                let message = serde_json::from_str(&words.concat()).map_err(|e| e.to_string())?;
                self.stage.told(&message);
                return self.tick();
            }
            "until" => {
                let page = Page::named(rest).ok_or("no such page")?;
                let begun = Instant::now();
                while self.stage.menu.page != page {
                    if begun.elapsed().as_secs() > 40 {
                        return Err("it did not come".into());
                    }
                    self.tick()?;
                    std::thread::sleep(Duration::from_secs_f64(DT));
                }
                return Ok(());
            }
            "pad" => return self.pad(rest),
            "calm" => self.stage.settings.calm = rest != "no",
            "set" => {
                change(&mut self.stage.settings, rest)?;
                self.stage.obey(Ask::Changed)?;
            }
            "wait" => return self.wait(number(rest)?),
            "settle" => {}
            "time" => return self.time(number(rest)?),
            "nearly" => {
                let limit = self.stage.game.frag_limit();
                let solo = self.stage.game.solo.as_mut().ok_or("no match with bots")?;
                let first = solo.squad.bots.first_mut().ok_or("no bots")?;
                first.frags = limit.saturating_sub(number(rest)? as u32);
                return Ok(());
            }
            "film" => {
                let (part, age) = rest.split_once(char::is_whitespace).unwrap_or((rest, "0"));
                return self.film(part, number(age)?);
            }
            "slow" => {
                let (ms, rest) = rest.split_once(char::is_whitespace).ok_or("over how many ms, for how long?")?;
                let (seconds, page) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                if !page.is_empty() {
                    let page = Page::named(page.trim()).ok_or("no such page")?;
                    self.stage.obey(Ask::Open(page))?;
                }
                return self.slow(number(ms)?, number(seconds)?);
            }
            "words" => {
                for (words, r) in self.stage.ui.written() {
                    println!("{:5.0},{:<5.0} {words}", r.x + r.w / 2.0, r.y + r.h / 2.0);
                }
                return Ok(());
            }
            "wild" => {
                let mut words = rest.split_whitespace();
                let (count, seed) = words.next().zip(words.next()).ok_or("how many, and which?")?;
                let pages: Option<Vec<Page>> = words.map(Page::named).collect();
                let pages = pages.ok_or("no such page")?;
                return self.wild(number(count)? as u32, number(seed)? as u64, &pages);
            }
            "shot" => return self.shot(Path::new(rest)),
            _ => return Err("no such step".into()),
        }
        self.settle()
    }

    fn pad(&mut self, words: &str) -> Result<(), String> {
        let words: Vec<&str> = words.split_whitespace().collect();
        if let ["plug", kind] = words[..] {
            self.stage.pads.listen();
            for _ in 0..100 {
                self.pad = ig_pads::made::Made::plug(kind);
                if self.pad.is_some() {
                    return self.wait(0.4);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            return Err("no such controller".into());
        }
        let pad = self.pad.ok_or("none is plugged in")?;
        let done = match words[..] {
            ["unplug"] => {
                pad.unplug();
                true
            }
            ["tap", name] => {
                let down = pad.button(name, true);
                self.wait(0.08)?;
                down && pad.button(name, false)
            }
            ["hold", name] => pad.button(name, true),
            ["let", name] => pad.button(name, false),
            ["stick", side, x, y] => {
                let n = |v: &str| v.parse::<f32>().map_err(|e| e.to_string());
                pad.stick(side == "right", n(x)?, n(y)?)
            }
            _ => false,
        };
        if !done {
            return Err("no such thing on a controller".into());
        }
        self.wait(0.15)
    }

    fn tick(&mut self) -> Result<(), String> {
        self.now += (DT * 1e9) as u64;
        // What happens on a page that has not changed is not built anew by itself.
        self.stage.ui.invalidate();
        self.stage.read_pads(now_ns());
        self.stage.step(DT, self.now)?;
        // Pictures reach the graphics card only on the way to one.
        self.stage.gpu.check().map_err(|e| e.to_string())
    }

    /// As long as it says, for the server's clock runs as fast as ours.
    fn wait(&mut self, seconds: f64) -> Result<(), String> {
        let begun = Instant::now();
        while begun.elapsed().as_secs_f64() < seconds {
            let next = Instant::now() + Duration::from_secs_f64(DT);
            self.tick()?;
            if self.stage.game.hub() {
                // What moves in the Drive-in moves from picture to picture, and its signs are painted one a picture.
                let frame = self.stage.presenter.begin().map_err(|e| e.to_string())?.ok_or("no picture to draw on")?;
                self.stage.draw(frame);
            }
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
        Ok(())
    }

    /// What a frame costs here, drawn one after the other as fast as it goes.
    fn time(&mut self, seconds: f64) -> Result<(), String> {
        self.stage.policy(aim_gpu::Policy::Uncapped { cap: None });
        self.stage.measure();
        let begun = Instant::now();
        let mut warm = false;
        while begun.elapsed().as_secs_f64() < seconds + 1.0 {
            if !warm && begun.elapsed().as_secs_f64() > 1.0 {
                warm = true;
                self.stage.times.clear();
                self.stage.parts.iter_mut().for_each(aim_rt::histogram::Histogram::clear);
            }
            let frame = self.stage.wait()?;
            self.stage.frame(frame)?;
            self.stage.gpu.check().map_err(|e| e.to_string())?;
        }
        let t = &self.stage.times;
        let named = [
            ("whole", &t.interval),
            ("processor", &t.cpu),
            ("step", &self.stage.parts[0]),
            ("writing", &self.stage.parts[1]),
            ("handing", &self.stage.parts[2]),
            ("card", &t.gpu),
        ];
        let ms = |h: &aim_rt::histogram::Histogram, q: f64| h.quantile(q) as f64 / 1e6;
        let words = named.map(|(name, h)| format!("{name} {:.2} ({:.2})", ms(h, 0.5), ms(h, 0.99)));
        println!("a frame in ms, and 1 of 100: {}", words.join(", "));
        self.now = now_ns();
        Ok(())
    }

    /// Clicks, keys and letters without any sense, on any page, with pictures in between.
    /// As fast as the server lets somebody run, and through the walls.
    fn over_to(&mut self, x: f64, z: f64, yaw: f64) -> Result<(), String> {
        loop {
            let feet = self.stage.game.me.pos;
            let (dx, dz) = (x - feet[0], z - feet[2]);
            let step = (0.2 / dx.hypot(dz).max(1e-6)).min(1.0);
            self.stage.game.put([feet[0] + dx * step, 0.05, feet[2] + dz * step]);
            self.stage.game.me.yaw = yaw;
            self.wait(DT)?;
            if step == 1.0 || self.stage.menu.page != Page::Plaza {
                return Ok(());
            }
        }
    }

    fn wild(&mut self, count: u32, seed: u64, only: &[Page]) -> Result<(), String> {
        const KEYS: [&str; 30] = [
            "Escape",
            "Escape",
            "Enter",
            "Tab",
            "Space",
            "Backspace",
            "Delete",
            "ArrowUp",
            "ArrowDown",
            "ArrowLeft",
            "ArrowRight",
            "Home",
            "End",
            "PageUp",
            "PageDown",
            "F1",
            "F3",
            "F11",
            "KeyW",
            "KeyA",
            "KeyS",
            "KeyD",
            "KeyR",
            "KeyT",
            "KeyF",
            "KeyG",
            "KeyM",
            "KeyB",
            "Digit1",
            "Digit9",
        ];
        const LETTERS: [&str; 10] = [
            "a",
            "-1",
            "0",
            "99999999999999999999",
            "1e9",
            "'\"<b>%s\\",
            "\u{1F916}\u{200D}\u{1F525}",
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD}",
            "a\u{301}\u{301}\u{301}",
            "The quick brown fox jumps over the lazy dog, and then over every other dog in the street",
        ];
        use Page::*;
        const PAGES: [Page; 20] = [
            Home, Create, Settings, Account, Locker, Market, Cases, Shelf, Trades, Progress, Weekly, Ladder, Ranked,
            Friends, Mail, News, Results, Training, Pause, Match,
        ];
        let pages = if only.is_empty() { &PAGES } else { only };
        let mut away = 0;
        const SIZES: [(u32, u32); 6] = [(960, 540), (1280, 720), (1024, 768), (2560, 1080), (640, 400), (900, 1400)];
        // xorshift64*; never nought.
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut up_to = move |n: usize| -> usize {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n.max(1)
        };
        let first = self.stage.presenter.size();
        let mut size = first;
        for n in 0..count {
            let mut spot = |size: (u32, u32)| vec2(up_to(size.0 as usize) as f32, up_to(size.1 as usize) as f32);
            let (here, there) = (spot(size), spot(size));
            let page = self.stage.menu.page;
            away = if pages.contains(&page) { 0 } else { away + 1 };
            // Long enough somewhere else.
            let to_sit = page == Plaza && pages.contains(&Machine) && up_to(4) == 0;
            let what = if away > 6 || to_sit { 90 } else { up_to(100) };
            match what {
                0..46 => {
                    let written = self.stage.ui.written();
                    let Some((words, r)) = written.get(up_to(written.len())) else { continue };
                    println!("{n} {page:?}: click {words}");
                    let middle = vec2(r.x + r.w / 2.0, r.y + r.h / 2.0);
                    self.point(middle)?;
                    for _ in 0..1 + up_to(8) / 7 {
                        self.button(true)?;
                        self.button(false)?;
                    }
                }
                46..60 => {
                    println!("{n} {page:?}: click {},{}", here.x, here.y);
                    self.point(here)?;
                    self.button(true)?;
                    self.button(false)?;
                }
                60..65 => {
                    println!("{n} {page:?}: drag {},{} {},{}", here.x, here.y, there.x, there.y);
                    self.point(here)?;
                    self.button(true)?;
                    self.point((here + there) * 0.5)?;
                    self.point(there)?;
                    self.button(false)?;
                }
                65..70 => {
                    let by = up_to(41) as f32 - 20.0;
                    println!("{n} {page:?}: scroll {by}");
                    self.event(Event::WheelLines(vec2(0.0, by)))?;
                }
                70..82 => {
                    let key = KEYS[up_to(KEYS.len())];
                    println!("{n} {page:?}: key {key}");
                    self.key(key)?;
                }
                82..87 => {
                    let words = LETTERS[up_to(LETTERS.len())];
                    println!("{n} {page:?}: type {words}");
                    self.event(Event::Text(words.into()))?;
                }
                87..92 => {
                    let to = pages[up_to(pages.len())];
                    // To a machine one has to go.
                    let to = if to == Machine && !matches!(page, Plaza | Machine) { Plaza } else { to };
                    if to == Machine {
                        let seats = &ig_plaza::tables::tables().places.seats;
                        let seat = &seats[up_to(seats.len())];
                        println!("{n} {page:?}: over to {}", seat.game);
                        if page == Machine {
                            self.stage.obey(Ask::Say(serde_json::json!({ "type": "hub-stand" })))?;
                            self.wait(0.3)?;
                        }
                        self.over_to(seat.at[0], seat.at[2], seat.yaw)?;
                        self.key("KeyE")?;
                        self.wait(0.3)?;
                    } else {
                        println!("{n} {page:?}: page {to:?}");
                        self.stage.obey(Ask::Open(to))?;
                    }
                }
                92..94 if only.is_empty() => {
                    println!("{n} {page:?}: bots");
                    self.stage.obey(Ask::Bots(Mode::Ffa))?;
                }
                94..96 => {
                    let (dx, dy) = (up_to(20001) as f64 - 10000.0, up_to(4001) as f64 - 2000.0);
                    println!("{n} {page:?}: look {dx} {dy}");
                    self.mouse.motion(now_ns(), dx, dy);
                    self.stage.read_mouse(now_ns());
                }
                96..98 => {
                    size = if size == first { SIZES[up_to(SIZES.len())] } else { first };
                    println!("{n} {page:?}: size {size:?}");
                    self.stage.resize(size.0, size.1, 1.0);
                }
                _ => {
                    println!("{n} {page:?}: wait");
                    self.wait(0.5)?;
                }
            }
            for _ in 0..1 + up_to(12) {
                self.tick()?;
            }
            if n % 4 == 0 {
                let frame = self.stage.presenter.begin().map_err(|e| e.to_string())?.ok_or("no picture to draw on")?;
                self.stage.draw(frame);
            }
        }
        self.stage.resize(first.0, first.1, 1.0);
        self.settle()
    }

    /// As fast as a good screen shows them. What is done for the first time is what stands out.
    fn slow(&mut self, over: f64, seconds: f64) -> Result<(), String> {
        self.stage.policy(aim_gpu::Policy::Uncapped { cap: Some(144.0) });
        let begun = Instant::now();
        while begun.elapsed().as_secs_f64() < seconds {
            self.stage.parts.iter_mut().for_each(aim_rt::histogram::Histogram::clear);
            let frame = self.stage.wait()?;
            self.stage.frame(frame)?;
            self.stage.gpu.check().map_err(|e| e.to_string())?;
            let [step, writing, handing] = [0, 1, 2].map(|i| self.stage.parts[i].quantile(1.0) as f64 / 1e6);
            if step + writing + handing > over {
                let (page, part) = (self.stage.menu.page, self.stage.game.showing().map(|s| s.part));
                let at = begun.elapsed().as_secs_f64();
                println!("{at:7.2} s: step {step:.1}, writing {writing:.1}, handing {handing:.1}; {page:?} {part:?}");
            }
        }
        self.now = now_ns();
        Ok(())
    }

    /// Plays on, as on a screen, until the films after a match are so far.
    fn film(&mut self, part: &str, age: f64) -> Result<(), String> {
        self.stage.policy(aim_gpu::Policy::Uncapped { cap: Some(60.0) });
        let begun = Instant::now();
        loop {
            let frame = self.stage.wait()?;
            self.stage.frame(frame)?;
            self.stage.gpu.check().map_err(|e| e.to_string())?;
            let there = self
                .stage
                .game
                .showing()
                .is_some_and(|s| format!("{:?}", s.part).eq_ignore_ascii_case(part) && s.total - s.left >= age);
            if there {
                self.now = now_ns();
                return Ok(());
            }
            if begun.elapsed().as_secs() > 60 {
                return Err("it did not come".into());
            }
        }
    }

    fn settle(&mut self) -> Result<(), String> {
        let begun = Instant::now();
        // An answer may bring the next question.
        let mut quiet = 0.0;
        while quiet < REST {
            self.tick()?;
            if self.stage.others.desk.idle() && !self.stage.menu.waiting {
                quiet += DT;
            } else if begun.elapsed() > PATIENCE {
                return Err("the server does not answer".into());
            } else {
                quiet = 0.0;
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        Ok(())
    }

    fn event(&mut self, event: Event) -> Result<(), String> {
        self.stage.event(event);
        self.tick()
    }

    /// Down and up again, by its name.
    fn key(&mut self, name: &str) -> Result<(), String> {
        let press = match NamedKey::from_str(name) {
            Ok(named) => {
                KeyPress { code: Code::from_str(name).unwrap_or(Code::Unidentified), ..KeyPress::named(named) }
            }
            Err(_) => KeyPress {
                code: Code::from_str(name).unwrap_or(Code::Unidentified),
                key: Key::Character(name.trim_start_matches("Key").trim_start_matches("Digit").to_lowercase()),
                ..KeyPress::named(NamedKey::Unidentified)
            },
        };
        self.event(Event::Key(press.clone()))?;
        self.event(Event::Key(KeyPress { down: false, ..press }))
    }

    fn point(&mut self, at: Vec2) -> Result<(), String> {
        self.event(Event::PointerMoved(at))
    }

    fn button(&mut self, down: bool) -> Result<(), String> {
        let left = MouseButton::Left;
        self.event(if down { Event::PointerDown(left) } else { Event::PointerUp(left) })
    }

    /// To a place, or to words.
    fn go(&mut self, to: &str) -> Result<(), String> {
        if let Some(at) = place(to) {
            return self.point(at);
        }
        let (words, nth) = match to.rsplit_once('#') {
            Some((words, n)) if n.parse::<usize>().is_ok() => (words.trim(), n.parse::<usize>().unwrap_or(1)),
            _ => (to, 1),
        };
        let written = self.stage.ui.written();
        let same = |w: &&(String, Rect)| w.0.eq_ignore_ascii_case(words);
        let found = written.iter().filter(same).nth(nth.saturating_sub(1)).map(|w| w.1);
        let found = found.ok_or_else(|| {
            let all: Vec<&str> = written.iter().map(|w| w.0.as_str()).collect();
            format!("not there. What is: {}", all.join(" | "))
        })?;
        self.point(vec2(found.x + found.w / 2.0, found.y + found.h / 2.0))
    }

    fn become_(&mut self, session: Option<PathBuf>, folder: &Path) -> Result<(), String> {
        let stage = &mut self.stage;
        stage.meet(Others::new(Desk::new(&stage.settings.server, session), Some(folder)));
        // The line belongs to whoever opened it.
        stage.game.line = None;
        self.settle()
    }

    fn afresh(&mut self) -> Result<(), String> {
        let folder = std::env::temp_dir().join(format!("instagib-walk-afresh-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        self.become_(None, &folder)
    }

    fn sign(&mut self, who: &str) -> Result<(), String> {
        let (name, password) = who.split_once(char::is_whitespace).ok_or("a name and a password")?;
        let folder = std::env::temp_dir().join("instagib-walk");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        self.become_(Some(folder.join(format!("{name}.json"))), &folder)?;
        let desk = &mut self.stage.others.desk;
        if desk.me().user.as_ref().is_some_and(|u| u.username.eq_ignore_ascii_case(name)) {
            return Ok(());
        }
        let ticket = desk.sign_in(&Sign { username: name.into(), password: password.trim().into(), email: None });
        self.settle()?;
        match self.stage.others.desk.answer::<serde_json::Value>(ticket) {
            Some(Ok(_)) => Ok(()),
            Some(Err(e)) => Err(format!("{e:?}")),
            None => Err("no answer".into()),
        }
    }

    fn shot(&mut self, to: &Path) -> Result<(), String> {
        let begun = Instant::now();
        loop {
            self.stage.complete = true;
            let done = self.tick();
            self.stage.complete = false;
            done?;
            let stage = &mut self.stage;
            let frame = stage.presenter.begin().map_err(|e| e.to_string())?.ok_or("no picture to draw on")?;
            stage.draw(frame);
            // What they wear comes from files, on a thread of its own, and so does the street of the settings,
            // which the page shows once it was drawn.
            if stage.dressed && !stage.street_missing() || begun.elapsed() > PATIENCE {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let stage = &mut self.stage;
        stage.gpu.check().map_err(|e| e.to_string())?;
        let target = stage.presenter.offscreen_target().ok_or("no picture")?;
        target.save_png(&stage.gpu, to).map_err(|e| e.to_string())
    }
}

/// Every value of `more` in the place it has in `all`.
/// Some of the settings, as in their file: `{"picture":{"scale":0.5}}`.
pub fn change(settings: &mut Settings, some: &str) -> Result<(), String> {
    let wrong = |e: serde_json::Error| e.to_string();
    let mut all = serde_json::to_value(&*settings).map_err(wrong)?;
    over(&mut all, serde_json::from_str(some).map_err(wrong)?);
    *settings = serde_json::from_value(all).map_err(wrong)?;
    Ok(())
}

fn over(all: &mut serde_json::Value, more: serde_json::Value) {
    use serde_json::Value;
    match (all, more) {
        (Value::Object(all), Value::Object(more)) => {
            for (name, value) in more {
                over(all.entry(name).or_insert(Value::Null), value);
            }
        }
        (all, more) => *all = more,
    }
}
