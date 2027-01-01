//! What stands on the picture during a match. It listens to the match's news and remembers what
//! fades; everything else it reads from the match each frame.
//!
//! People aim through this. Nothing stands within 270 of the crosshair but its own marks, and the
//! bottom right belongs to the gun.

use aim_ui::input::Code;
use aim_ui::prelude::*;
use aim_ui::widgets::Bind;
use ig_net::Status;
use ig_net::message::Mode;
use ig_render::View;
use ig_shell::names::{self, NameFont};
use ig_sim::constants::{DASH_COOLDOWN, PLAYER_HEIGHT, RAIL_COOLDOWN};
use ig_sim::{Vec3, body_in_sight};

use crate::board::{self, Line, place, place_of, team_color, team_kills};
use crate::kit::{self, BRIGHT, DIM, Does, GOLD, NIGHT, What, big, count_on_match, on_match, slab, symbols, words};
use crate::medals::Medal;
use crate::menu::Ask;
use crate::people::{SKINS, Written, head, written};
use crate::play::{Game, News, Person, Side, Who};
use crate::settings::looks::{Badge, Hit, HitMark};
use crate::settings::{Crosshair, Settings, Shape};
use crate::world::map_name;

mod film;
mod hill;
mod notes;
mod report;
mod watch;

pub use notes::ENOUGH;
use notes::{Notes, hurt};
pub use report::{Reports, report_key};

const FEED: usize = 4;
const FEED_LASTS: f32 = 3.6;
const CHAT_LASTS: f32 = 9.0;
const BADGE_LASTS: f32 = 1.6;
const PAID_LASTS: f32 = 1.4;
const MARK_LASTS: f32 = 0.34;
const FADE: f32 = 0.3;
/// How often the places are counted again.
const BOARD_EVERY: f32 = 0.25;
/// How often to look who stands behind a wall, as the web game does.
const SIGHT_EVERY: f32 = 0.1;
/// Words that come and go.
const SLIDE: f32 = 0.16;

struct Fell {
    names: [String; 2],
    fonts: [Option<&'static NameFont>; 2],
    sides: [Side; 2],
    ours: [bool; 2],
    headshot: bool,
    age: f32,
}

struct Said {
    name: String,
    text: String,
    age: f32,
}

#[derive(Default)]
pub struct Hud {
    feed: Vec<Fell>,
    chat: Vec<Said>,
    /// Seconds since our last hit.
    mark: Option<f32>,
    /// And since a robot of the training range hit us.
    struck: Option<f32>,
    badge: Option<(Medal, f32)>,
    paid: Option<(u32, f32)>,
    notes: Notes,
    pub hill: hill::HillView,
    /// Seconds since we were shot, and how many it takes from there to be back.
    down: Option<(f32, f64)>,
    lines: Vec<Line>,
    counted: f32,
    /// Frames in the last half second, and what came of the one before.
    frames: (u32, f32, u32),
    /// What is being written.
    pub writing: Option<String>,
    pub scores: bool,
    /// Who was chosen on the board to be reported.
    pub accused: Option<Who>,
    /// Whose name may be seen, and for how long that holds.
    seen: (Vec<Who>, f32),
    tags: Vec<Tag>,
    /// Of whoever we watch: its code, and what that means.
    crosshair: (String, Option<Crosshair>),
}

/// A name over somebody.
struct Tag {
    who: Who,
    deep: f32,
    at: Vec2,
    letter: f32,
    color: Color,
    written: Written,
}

/// Where things are on the picture that is taken from there.
struct Camera {
    eye: Vec3,
    yaw: [f32; 2],
    pitch: [f32; 2],
    /// From the middle to the upper edge, one metre ahead.
    half: f32,
}

impl Camera {
    fn new(view: &View) -> Camera {
        let (yaw, pitch) = (view.yaw.sin_cos(), view.pitch.sin_cos());
        Camera { eye: view.eye.map(f64::from), yaw: yaw.into(), pitch: pitch.into(), half: (view.fov / 2.0).tan() }
    }

    /// How far a point is to the right, above and ahead.
    fn sees(&self, at: Vec3) -> [f32; 3] {
        let d: [f32; 3] = std::array::from_fn(|i| (at[i] - self.eye[i]) as f32);
        let ([sy, cy], [sp, cp]) = (self.yaw, self.pitch);
        let right = d[0] * cy - d[2] * sy;
        let above = d[0] * sy * sp + d[1] * cp + d[2] * cy * sp;
        [right, above, -d[0] * cp * sy + d[1] * sp - d[2] * cp * cy]
    }
}

/// What the HUD is told each frame besides the match.
pub struct Seen<'a> {
    pub settings: &'a Settings,
    /// Where the picture is taken from.
    pub view: View,
    /// Behind a page.
    pub quiet: bool,
    /// That page is the pause, which shares the screen with the board.
    pub paused: bool,
    /// Pixels of the screen for one of the crosshair's: the system's own scale.
    pub dpr: f32,
    /// The key that reports whoever got us, when that can be done.
    pub report: Option<Code>,
    /// The list of reasons for it is there.
    pub reporting: bool,
}

fn cut<T>(list: &mut Vec<T>, most: usize) {
    if list.len() > most {
        list.drain(..list.len() - most);
    }
}

/// 1 until it begins to go.
fn left(age: f32, lasts: f32) -> f32 {
    ((lasts - age) / FADE).clamp(0.0, 1.0)
}

/// How far something that comes in has got, quick at first.
fn come(age: f32, takes: f32) -> f32 {
    let k = (age / takes).clamp(0.0, 1.0);
    1.0 - (1.0 - k).powi(3)
}

fn clock(seconds: f64) -> String {
    let s = seconds.ceil().max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Hud {
    pub fn news(&mut self, game: &Game, news: &News) {
        self.notes.news(game, news);
        match news {
            News::Hit { .. } | News::Out { .. } => self.hit(),
            News::Struck { .. } => self.struck = Some(0.0),
            News::Kill { killer, victim, names, sides, headshot, .. } => {
                let ours = [killer, victim].map(|w| *w == Who::Me && game.watch.is_none());
                let fonts = [*killer, *victim].map(|who| names::font_of(game.looks(who)?));
                let (names, headshot) = (names.clone(), *headshot);
                self.feed.insert(0, Fell { names, fonts, sides: *sides, ours, headshot, age: 0.0 });
                self.feed.truncate(FEED);
                if ours[0] && !ours[1] {
                    self.hit();
                }
                self.counted = BOARD_EVERY;
            }
            News::Medal(medal, _) => self.badge = Some((*medal, 0.0)),
            News::Paid(xp) => self.paid = Some((*xp, 0.0)),
            News::Chat { name, text } => self.say(name.clone(), text.clone()),
            News::Said(text) | News::Refused(text) => self.say(String::new(), text.clone()),
            News::Map => (self.badge, self.paid) = (None, None),
            _ => {}
        }
    }

    /// The server's word for a hit comes a moment after our own guess, and is no second hit.
    fn hit(&mut self) {
        self.mark.get_or_insert(0.0);
    }

    /// The last line of the chat: who said it, and what.
    pub fn heard(&self) -> Option<(&str, &str)> {
        self.chat.last().map(|s| (s.name.as_str(), s.text.as_str()))
    }

    fn say(&mut self, name: String, text: String) {
        self.chat.push(Said { name, text, age: 0.0 });
        cut(&mut self.chat, 8);
    }

    /// `begun`: matches on this computer so far. True once for each that has really begun.
    pub fn step(&mut self, game: &Game, begun: u8, dt: f32) -> bool {
        let began = self.notes.step(game, begun, dt);
        self.hill.step(game, dt);
        self.feed.iter_mut().for_each(|f| f.age += dt);
        self.feed.retain(|f| f.age < FEED_LASTS);
        self.chat.iter_mut().for_each(|c| c.age += dt);
        self.mark.iter_mut().for_each(|m| *m += dt);
        self.mark.take_if(|m| *m >= MARK_LASTS);
        self.struck.iter_mut().for_each(|s| *s += dt);
        self.struck.take_if(|s| *s >= 1.0);
        self.badge.iter_mut().for_each(|b| b.1 += dt);
        self.badge.take_if(|b| b.1 >= BADGE_LASTS);
        self.paid.iter_mut().for_each(|p| p.1 += dt);
        self.paid.take_if(|p| p.1 >= PAID_LASTS);
        let (count, time, _) = &mut self.frames;
        (*count, *time) = (*count + 1, *time + dt);
        if *time >= 0.5 {
            self.frames = (0, 0.0, (*count as f32 / *time).round() as u32);
        }
        self.down = match (&game.death, self.down) {
            (None, _) => None,
            (Some(death), None) => Some((0.0, death.left.max(0.1))),
            (Some(_), Some((age, takes))) => Some((age + dt, takes)),
        };
        self.counted += dt;
        if self.counted >= BOARD_EVERY {
            self.counted = 0.0;
            self.lines = board::lines(game);
        }
        self.seen.1 -= dt;
        if !game.alive() || game.lens().is_some() {
            // Who could be seen then is no word about whom our own eyes see: looked at anew with the first
            // picture out of them.
            self.seen = (Vec::new(), dt);
            return began;
        }
        if self.seen.1 <= 0.0 {
            self.seen.1 = SIGHT_EVERY;
            self.seen.0.clear();
            let eye = game.eye();
            // A name must not tell of anybody behind a wall, but a team knows of each other.
            let may = |p: &&Person| game.side(p.who).mate || body_in_sight(eye, p.feet, &game.world.walls);
            self.seen.0.extend(game.people().iter().filter(may).map(|p| p.who));
        }
        began
    }

    fn time(&self, game: &Game) -> Option<String> {
        game.time_left().map(|t| if t < 0.0 { "Overtime".into() } else { clock(t) })
    }

    pub fn view(&mut self, ui: &mut Ui, game: &mut Game, seen: &Seen, asks: &mut Vec<Ask>) {
        kit::wear_match();
        if game.watch.is_some() {
            return self.watching(ui, game, seen, asks);
        }
        let captions = seen.settings.captions;
        // Who won, and where the next one is, says a page of its own.
        if game.vote.is_some() {
            if !seen.quiet {
                if let Some(showing) = game.showing() {
                    film::view(ui, game, &showing, seen.settings);
                }
                self.talk(ui, game, seen, 16.0);
                if captions {
                    self.notes.captions(ui, game);
                }
            }
            return;
        }
        let time = self.time(game);
        if !seen.quiet {
            if !seen.settings.calm
                && let Some(age) = self.down.map(|d| d.0).or(self.struck)
            {
                hurt(ui, age);
            }
            shades(ui);
            if game.alive() {
                self.names(ui, game, seen);
            }
            self.aim(ui, game, seen);
        } else {
            block().cover().fill(NIGHT.alpha(0.55)).inert().leaf(ui);
        }
        if seen.paused && game.waiting() {
            return;
        }
        if game.range.is_some() {
            // What else there is to see the range shows itself.
            if !seen.quiet {
                self.marks(ui, seen.settings.hud.badge);
                self.numbers(ui, game, seen.settings);
            }
            return;
        }
        let board = self.scores || seen.quiet;
        if self.scores && !seen.quiet {
            block().cover().fill(NIGHT.alpha(kit::veil())).inert().leaf(ui);
        }
        self.standing(ui, game);
        if board {
            self.accused = board::view(ui, game, &self.lines, time, (seen.paused, seen.settings.hud.ping), asks)
                .or(self.accused.take());
            if !seen.quiet {
                self.talk(ui, game, seen, 26.0);
            }
            return;
        }
        self.top(ui, game, time.as_deref());
        if game.alive() {
            self.hill.way(ui, game, &seen.view);
            if !seen.settings.stood {
                self.hill.hint(ui, game);
            }
        }
        if seen.settings.hud.feed {
            self.fallen(ui);
        }
        self.marks(ui, seen.settings.hud.badge);
        self.numbers(ui, game, seen.settings);
        // Over our speed, over the plate of who got us, or over the list above that.
        let foot = match self.down {
            _ if seen.reporting => 486.0,
            Some(_) => 182.0,
            None => 150.0,
        };
        self.talk(ui, game, seen, foot);
        self.notes.count(ui, seen.settings.calm);
        self.shot(ui, game, seen.report);
        self.notes.keys(ui, game, seen.settings, self.down.is_some() || self.writing.is_some());
        if captions {
            self.notes.captions(ui, game);
        }
    }

    /// The names over those we can see. Of two over each other only the nearer one shows.
    fn names(&mut self, ui: &mut Ui, game: &Game, seen: &Seen) {
        /// Metres: over the head, the letters' own height, and who is near.
        const ABOVE: f64 = 0.24;
        const LETTER: f32 = 0.22;
        const NEAR: f64 = 15.0;
        let (size, camera) = (ui.window(), Camera::new(&seen.view));
        let (names, near) = (seen.settings.names, seen.settings.hud.near);
        let tags = &mut self.tags;
        tags.clear();
        for p in game.people().iter().filter(|p| self.seen.0.contains(&p.who)) {
            let tip = [p.feet[0], p.feet[1] + PLAYER_HEIGHT + ABOVE, p.feet[2]];
            let [x, y, deep] = camera.sees(tip);
            let far = (0..3).map(|i| (p.feet[i] - camera.eye[i]).powi(2)).sum::<f64>().sqrt();
            // Our own team's always show.
            if deep < 0.5 || !(game.side(p.who).mate || names && (!near || far < NEAR)) {
                continue;
            }
            let k = size.y / 2.0 / camera.half / deep;
            let at = vec2(size.x / 2.0 + x * k, size.y / 2.0 - y * k);
            let letter = (LETTER * k).min(19.0).round();
            if letter < 7.0 || at.x < 0.0 || at.x > size.x {
                continue;
            }
            let written = game.looks(p.who).map(written).unwrap_or_default();
            let own = Color::hex(written.pointer.unwrap_or(SKINS[p.skin % SKINS.len()].1));
            let color = game.side(p.who).team.map_or(own, team_color);
            tags.push(Tag { who: p.who, deep, at, letter, color, written });
        }
        tags.sort_unstable_by(|a, b| a.deep.total_cmp(&b.deep));
        ui.canvas(block().cover().inert(), |p, _| {
            let mut taken: Vec<Rect> = Vec::new();
            for Tag { who, at, letter, color, written, .. } in tags.iter() {
                let (name, side) = (game.name_of(*who), game.side(*who));
                let k = letter / 32.0;
                let mut id = p.res.text.shape(&[(name, words(*letter))]);
                let mut wide = p.res.text.measure(id, f32::INFINITY, 0);
                if let Some(font) = written.font {
                    let theirs = font.style(&mut p.res.text, name, words(*letter));
                    id = p.res.text.shape(&[(name, theirs)]);
                    wide.x = p.res.text.measure(id, f32::INFINITY, 0).x;
                }
                let bot = side.bot.then(|| {
                    let id = p.res.text.shape(&[("Bot", words((21.0 * k).round()))]);
                    (id, p.res.text.measure(id, f32::INFINITY, 0))
                });
                let mark = if side.mate { 27.0 * k } else { 0.0 };
                let word = bot.map_or(0.0, |b| b.1.x + 7.0 * k);
                let all = mark + word + wide.x;
                let tip = letter * 0.42;
                let r = rect(at.x - all / 2.0, at.y - tip * 1.5 - wide.y, all, wide.y);
                if taken.iter().any(|t| t.x < r.x + r.w && r.x < t.x + t.w && t.y < r.y + r.h && r.y < t.y + t.h) {
                    continue;
                }
                taken.push(r);
                let edge = Shadow { spread: letter * 0.07, ..Shadow::glow(0.0, NIGHT) };
                let said = rect(r.x + mark + word, r.y, wide.x, wide.y);
                p.text_shadow(id, said, 0.0, 0, edge);
                let ink = written.color.map_or(BRIGHT, Color::hex);
                p.shaped_text(id, said, 0.0, 0, &[if side.team.is_some() { *color } else { ink }]);
                if let Some((id, size)) = bot {
                    // On the same line as the name.
                    let r = rect(r.x + mark, r.y + (wide.y - size.y) * 0.76, size.x, size.y);
                    p.text_shadow(id, r, 0.0, 0, edge);
                    p.shaped_text(id, r, 0.0, 0, &[DIM]);
                }
                if side.mate {
                    let shield = rect(r.x, r.y + (wide.y - 22.5 * k) / 2.0, 22.5 * k, 22.5 * k);
                    let (grow, wider) = (2.0 * k + 0.5, 4.0 * k + 1.0);
                    p.icon(MATE, rect(shield.x - grow, shield.y - grow, shield.w + wider, shield.h + wider), NIGHT);
                    p.icon(MATE, shield, *color);
                }
                // Points at the head, in the colour of the robot.
                for (grow, ink) in [(1.5, NIGHT), (0.0, *color)] {
                    let (w, y) = (tip + grow, at.y - tip);
                    let point = [vec2(at.x - w, y - grow), vec2(at.x + w, y - grow), vec2(at.x, y + tip + grow * 1.4)];
                    triangle(p, point, ink);
                }
            }
        });
    }

    /// Everything around the crosshair.
    fn aim(&self, ui: &mut Ui, game: &Game, seen: &Seen) {
        if !game.alive() {
            return;
        }
        let ready = (1.0 - game.reload / RAIL_COOLDOWN).clamp(0.0, 1.0) as f32;
        let dash = (1.0 - game.me.dash_cooldown / DASH_COOLDOWN).clamp(0.0, 1.0) as f32;
        let near = game.me.boost_in_range;
        let (look, hit) = (&seen.settings.crosshair, &seen.settings.hit);
        let scale = ui.scale();
        let calm = seen.settings.calm;
        ui.canvas(block().cover().inert(), |p, size| {
            let c = vec2(size.x / 2.0, size.y / 2.0);
            // It always lies around the crosshair.
            let r = (look.reach() as f32 * seen.dpr / scale + 7.0).max(23.0);
            if ready < 1.0 {
                p.arc(c, r + 1.0, 5.0, 0.0, 1.0, NIGHT.alpha(0.5));
                p.arc(c, r, 3.0, 0.0, ready, BRIGHT);
            }
            if dash < 1.0 {
                let bar = rect(c.x - 14.0, c.y + r + 7.0, 28.0, 6.0);
                p.shape(bar.inset(-1.0), Corners::round(4.0), NIGHT.alpha(0.5), None);
                kit::bar(p, bar, dash, Color::TRANSPARENT, BRIGHT);
            }
            if near {
                // Brackets on both sides: there is something to push off from.
                let k = (3.04 * r + 10.0) / 80.0;
                for (width, ink) in [(7.5, NIGHT.alpha(0.5)), (4.0, BRIGHT)] {
                    for side in [-1.0, 1.0] {
                        let at = |x: f32, y: f32| c + vec2(side * (40.0 - x) * k, (y - 10.0) * k);
                        p.strand(&[at(9.5, 1.5), at(5.0, 10.0), at(9.5, 18.5)], width * k, ink);
                    }
                }
            }
            cross_at(p, c, look, seen.dpr, scale);
            if let Some(age) = self.mark {
                let k = age / MARK_LASTS;
                let grow = match k {
                    _ if calm => 1.0,
                    k if k < 0.15 => 1.5 - 0.5 * k / 0.15,
                    k if k < 0.6 => 1.0 + 0.08 * (k - 0.15) / 0.45,
                    k => 1.08 + 0.12 * (k - 0.6) / 0.4,
                };
                let seen = if k < 0.6 { 1.0 } else { 1.0 - (k - 0.6) / 0.4 };
                hit_mark(p, c, 3.48 * r / 80.0 * grow, hit, seen);
            }
        });
    }

    /// The clock and what else hangs from the top edge.
    fn top(&self, ui: &mut Ui, game: &Game, time: Option<&str>) {
        let o = kit::over();
        let middle = || col().width(pct(100.0)).align(Align::Center).inert();
        middle().at(0.0, 0.0).show(ui, |ui| {
            if let Some(time) = time {
                let last = game.time_left().is_some_and(|t| t <= 10.0);
                let foot = Corners([Corner::Square, Corner::Square, Corner::Round(6.0), Corner::Round(6.0)]);
                let el = row().min_width(132.0).height(52.0).pad_x(18.0).corners(foot).fill(o.panel).center();
                el.show(ui, |ui| {
                    kit::count_on_panel(time, big(38.0), if last { o.bad } else { o.text }).show(ui);
                });
            }
        });
        self.hill.tags(ui, game);
        // At the same place where no clock runs.
        middle().at(0.0, 62.0).gap(6.0).show(ui, |ui| self.notes.strips(ui, game));
    }

    /// At the top left: our place, our kills, and the one to beat.
    fn standing(&self, ui: &mut Ui, game: &Game) {
        let at = kit::room_in_match(ui);
        let limit = game.frag_limit().max(1) as f32;
        let teams = game.teams();
        let mine = game.team().unwrap_or(0);
        let ours = if teams { team_kills(game, &self.lines, mine) } else { game.frags.into() };
        let own = self.lines.iter().position(Line::me).unwrap_or(0);
        let nth = self.lines.get(own).map_or(1, |l| place_of(l, &self.lines));
        // The one to catch, or right behind us.
        let rival = if nth > 1 { own.checked_sub(1) } else { Some(own + 1) };
        let rival = rival.filter(|_| !teams).and_then(|i| self.lines.get(i));
        let theirs = if teams { team_kills(game, &self.lines, 1 - mine) } else { rival.map_or(0, |r| r.kills) };

        block().at(at.edge, 26.0).size(400.0, 180.0).inert().show(ui, |ui| {
            if teams {
                self.sides(ui, [(mine, ours), (1 - mine, theirs)], limit);
                return;
            }
            if self.lines.len() > 1 {
                block().at(0.0, 0.0).show(ui, |ui| place(ui, nth, 116.0, false));
            }
            row().at(128.0, 0.0).align(Align::End).gap(5.0).show(ui, |ui| {
                count_on_match(ours, big(66.0), kit::over().on_mark).show(ui);
                if game.frag_limit() > 0 {
                    count_on_match(format_args!("/{limit}"), big(30.0), BRIGHT).margin_bottom(5.0).show(ui);
                }
            });
            let head_at = (theirs as f32 / limit).clamp(0.0, 1.0) * 236.0;
            ui.canvas(block().at(126.0, 90.0).size(240.0, 16.0), |p, size| {
                p.shape(size.to_rect(), Corners::round(7.0), NIGHT, None);
                let track = rect(2.0, 2.0, 236.0, 12.0);
                kit::bar(p, track, ours as f32 / limit, Color::hex(0x484846), kit::over().on_mark);
            });
            if let Some(rival) = rival {
                // Stands on the bar where they are, and the name ends under it.
                let right = (head_at + 21.0).clamp(42.0, 236.0);
                kit::image(ui, block().at(86.0 + right, 75.0).size(42.0, 29.0), &head(rival.skin));
                let name = row().at(128.0, 110.0).min_width(right).justify(Justify::End).gap(8.0);
                name.show(ui, |ui| {
                    let font = game.looks(rival.who).and_then(names::font_of);
                    let style = names::style(&mut ui.res.text, &rival.name, font, words(19.0));
                    on_match(&rival.name, style, BRIGHT).show(ui);
                    count_on_match(rival.kills, words(19.0), BRIGHT).show(ui);
                });
            }
        });
        let streak = game.medals.streak;
        if streak >= 3 && game.alive() {
            block().at(at.edge, 26.0).size(200.0, 180.0).inert().show(ui, |ui| {
                row().at(38.0, 124.0).gap(8.0).show(ui, |ui| {
                    icon(symbols::FLAME.0[0], 30.0).color(GOLD).show(ui);
                    count_on_match(streak, big(34.0), GOLD).show(ui);
                });
            });
        }
    }

    /// Both teams' kills, ours first, and how far each is on the way.
    fn sides(&self, ui: &mut Ui, teams: [(u8, u32); 2], limit: f32) {
        let o = kit::over();
        row().at(0.0, 0.0).gap(6.0).show(ui, |ui| {
            for (team, kills) in teams {
                row().key(team).size(115.0, 58.0).center().round(5.0).fill(o.panel).show(ui, |ui| {
                    kit::count_on_panel(kills, big(52.0), o.teams[usize::from(team).min(1)]).show(ui);
                });
            }
        });
        ui.canvas(block().at(-2.0, 64.0).size(240.0, 24.0), |p, _| {
            p.shape(rect(0.0, 4.0, 240.0, 16.0), Corners::round(7.0), NIGHT, None);
            kit::bar(
                p,
                rect(2.0, 6.0, 236.0, 12.0),
                teams[0].1 as f32 / limit,
                Color::hex(0x484846),
                team_color(teams[0].0),
            );
            let x = 2.0 + (teams[1].1 as f32 / limit).clamp(0.0, 1.0) * 236.0;
            p.shape(rect(x - 5.0, 0.0, 10.0, 24.0), Corners::round(4.0), NIGHT, None);
            p.shape(rect(x - 3.0, 2.0, 6.0, 20.0), Corners::round(2.0), team_color(teams[1].0), None);
        });
    }

    fn fallen(&self, ui: &mut Ui) {
        let o = kit::over();
        let at = kit::room_in_match(ui);
        let column = col().inset(Len::Auto, 28.0, at.edge, Len::Auto).align(Align::End).gap(6.0).inert();
        column.show(ui, |ui| {
            for (i, f) in self.feed.iter().enumerate() {
                let us = f.ours[0] || f.ours[1];
                let ink = if us { o.text } else { o.dim };
                let in_from = (1.0 - come(f.age, SLIDE)) * 300.0;
                let el = row().key(i).height(32.0).round(4.0).gap(9.0).fill(o.panel).offset(in_from, 0.0);
                el.pads(if f.ours[0] { 16.0 } else { 11.0 }, 0.0, 11.0, 0.0).opacity(left(f.age, FEED_LASTS)).show(
                    ui,
                    |ui| {
                        if f.ours[0] {
                            block().at(0.0, 0.0).size(5.0, 32.0).fill(o.mark).leaf(ui);
                        }
                        fell(ui, (&f.names[0], f.fonts[0]), f.sides[0], ink);
                        icon(GUN, 66.0).color(ink).show(ui);
                        if f.headshot {
                            kit::image(ui, block().size(20.0, 20.0), "headshot");
                        }
                        fell(ui, (&f.names[1], f.fonts[1]), f.sides[1], ink);
                    },
                );
            }
        });
    }

    /// Who got us: large over the hit itself, then on a plate at the side, along which runs the time
    /// until we are back.
    fn shot(&self, ui: &mut Ui, game: &Game, report: Option<Code>) {
        let o = kit::over();
        /// Seconds the large words last, and when the plate slides in.
        const CARD: f32 = 0.9;
        const PLATE: f32 = 0.95;
        let (Some(death), Some((age, takes))) = (&game.death, self.down) else { return };
        let name = game.name(death.by);
        let font = game.looks(death.by).and_then(names::font_of);
        let long = name.chars().count();
        let color = match game.people().iter().find(|p| p.who == death.by).and_then(|p| p.team) {
            Some(team) => team_color(team),
            None => Color::hex(SKINS[game.skin(death.by) % SKINS.len()].1),
        };
        if age < CARD {
            let pop = match age / CARD {
                t if t < 0.07 => 1.3 - 0.33 * t / 0.07,
                t if t < 0.1 => 0.97 + 0.03 * (t - 0.07) / 0.03,
                _ => 1.0,
            };
            let gone = ((age / CARD - 0.86) / 0.14).clamp(0.0, 1.0);
            let wide = row().width(pct(100.0)).justify(Justify::Center).inert().at(0.0, pct(13.0));
            wide.opacity(1.0 - gone).show(ui, |ui| {
                let el = col().align(Align::Center).pads(30.0, 12.0, 30.0, 14.0).round(5.0).fill(o.panel).clip();
                el.scale(pop).show(ui, |ui| {
                    kit::on_panel("Killed by", words(26.0).line_height(1.0), o.dim).show(ui);
                    let style = words(if long > 9 { 60.0 } else { 84.0 });
                    kit::on_panel(&name, names::style(&mut ui.res.text, &name, font, style), o.text).show(ui);
                    block().inset(0.0, Len::Auto, 0.0, 0.0).height(6.0).fill(color).leaf(ui);
                });
            });
        }
        if age < PLATE {
            return;
        }
        // Long names get smaller, so the plate stays a plate.
        let fit = match long {
            16.. => 0.55,
            13.. => 0.64,
            10.. => 0.74,
            8.. => 0.82,
            _ => 0.89,
        };
        let at = kit::room_in_match(ui);
        let away = (1.0 - come(age - PLATE, SLIDE)) * -460.0;
        let el = row().inset(at.edge, Len::Auto, Len::Auto, 60.0).height(108.8).offset(away, 0.0).inert();
        el.pads(27.0, 0.0, 30.0, 0.0).gap(24.0).round(5.0).fill(o.panel).clip().show(ui, |ui| {
            block().at(0.0, 0.0).size(6.4, 108.8).fill(color).leaf(ui);
            icon(kit::symbols::ROBOT.0[0], 57.6).color(o.text).show(ui);
            kit::on_panel(&name, words(62.4 * fit), o.text).show(ui);
            let left = (death.left / takes).clamp(0.0, 1.0) as f32;
            block().inset(0.0, Len::Auto, Len::Auto, 0.0).width(pct(100.0 * left)).height(4.0).fill(o.text).leaf(ui);
            if let Some(code) = report {
                kit::on_panel("Report", kit::TEXT, o.dim).show(ui);
                kit::cap_for(ui, What::Letter(Does::Center), &kit::key_name(Bind::Key(code)), 28.0);
            }
        });
    }

    /// What our last kill was worth: the badge up here, the points under the crosshair.
    fn marks(&self, ui: &mut Ui, place: Badge) {
        let wide = || row().width(pct(100.0)).justify(Justify::Center).inert();
        if let Some((medal, age)) = self.badge.filter(|_| place != Badge::Off) {
            let (size, middle) = if medal.small() { (86.0, 126.0) } else { (133.0, 139.0) };
            // Low, and left of the middle.
            let (size, middle, aside) = match place {
                Badge::Low => (size * 1.2, ui.window().y - 198.0, -290.0),
                _ => (size, middle, 0.0),
            };
            let wide = || wide().offset(aside, 0.0);
            // It lands: larger than it is, then its size.
            let grow = 1.0 + 0.6 * (1.0 - come(age, 0.18));
            let seen = left(age, BADGE_LASTS) * come(age, 0.08);
            wide().at(0.0, middle - size / 2.0).opacity(seen).scale(grow).show(ui, |ui| {
                kit::image(ui, block().size(size, size), medal.badge());
            });
            if !medal.small() {
                wide().at(0.0, middle + size / 2.0 - 4.0).opacity(seen).show(ui, |ui| {
                    let (name, style) = kit::name_big(medal.words(), 49.0);
                    on_match(&name, style, BRIGHT).show(ui);
                });
            }
        }
        if let Some((xp, age)) = self.paid {
            let y = ui.window().y / 2.0 + 92.0;
            wide().at(0.0, y).opacity(left(age, PAID_LASTS)).show(ui, |ui| {
                count_on_match(format_args!("+{xp}"), big(37.0), GOLD).show(ui);
            });
        }
    }

    fn numbers(&self, ui: &mut Ui, game: &Game, settings: &Settings) {
        let at = kit::room_in_match(ui);
        // On the course everything hangs on it.
        if (settings.speed || game.range.is_some()) && game.alive() {
            row().inset(at.edge, Len::Auto, Len::Auto, 26.0).gap(6.0).align(Align::End).inert().show(ui, |ui| {
                let speed = game.me.vel[0].hypot(game.me.vel[2]);
                count_on_match(format_args!("{speed:.1}"), big(40.0), BRIGHT).show(ui);
                on_match("m/s", words(16.0), DIM).margin_bottom(4.0).show(ui);
            });
        }
        if settings.numbers {
            row().inset(at.edge, Len::Auto, Len::Auto, 8.0).gap(12.0).inert().show(ui, |ui| {
                let small = words(14.0);
                count_on_match(format_args!("{} fps", self.frames.2), small, DIM).room_for("0000 fps").show(ui);
                if let Some(line) = &game.line {
                    count_on_match(format_args!("{:.0} ms", line.clock.rtt()), small, DIM).show(ui);
                }
            });
        }
    }

    /// `foot`: this far from the bottom. Low down there is room for the newest two lines only.
    fn talk(&mut self, ui: &mut Ui, game: &Game, seen: &Seen, foot: f32) {
        if !seen.settings.hud.chat {
            return;
        }
        let at = kit::room_in_match(ui);
        let writing = self.writing.is_some();
        let column = col().inset(at.edge, Len::Auto, Len::Auto, foot).width(440.0).gap(5.0);
        let o = kit::over();
        column.show(ui, |ui| {
            let skip = if foot < 100.0 { self.chat.len().saturating_sub(2) } else { 0 };
            for (i, c) in self.chat.iter().enumerate().skip(skip) {
                let seen = if writing { 1.0 } else { left(c.age, CHAT_LASTS) };
                if seen <= 0.0 {
                    continue;
                }
                let said = [
                    (c.name.as_str(), kit::TEXT, o.dim),
                    (if c.name.is_empty() { "" } else { "  " }, kit::TEXT, o.dim),
                    (c.text.as_str(), kit::TEXT, o.text),
                ];
                let el = row().key(i).pad_x(11.0).pad_y(6.0).round(4.0).fill(o.panel).opacity(seen);
                el.align_self(Align::Start).show(ui, |ui| {
                    _ = {
                        let words = spans(&said);
                        let edges = kit::edge(kit::TEXT.size).into_iter().flatten();
                        edges.fold(words, |it, edge| it.shadow(edge)).show(ui)
                    }
                });
            }
            let Some(text) = &mut self.writing else { return };
            let id = Id::global("chat");
            ig_pads::place::field(ui, id, SAY, Default::default());
            let mut done = false;
            row().height(38.0).round(4.0).fill(o.panel).show(ui, |ui| {
                let el = field(text).placeholder(SAY).max_chars(120).id(id).style(kit::TEXT).plain();
                done = el.with(|e| e.grow(1.0).height(38.0).pad_x(11.0)).show(ui).submitted;
            });
            ui.focus(id);
            if done {
                let text = self.writing.take().unwrap_or_default();
                if let Some(line) = game.line.as_ref().filter(|_| !text.trim().is_empty()) {
                    line.chat(text.trim());
                }
            }
        });
    }
}

/// A name in the list of kills: in the colour of its team, and a shield before one of ours.
fn fell(ui: &mut Ui, (name, font): (&str, Option<&'static NameFont>), side: Side, ink: Color) {
    let ink = side.team.map_or(ink, |t| kit::over().teams[usize::from(t).min(1)]);
    row().gap(5.0).show(ui, |ui| {
        if side.mate {
            icon(MATE, 15.0).color(ink).show(ui);
        }
        let style = names::style(&mut ui.res.text, name, font, kit::TEXT);
        kit::on_panel(name, style, ink).show(ui);
        if side.bot {
            kit::on_panel("Bot", kit::TINY, ink.alpha(0.8)).show(ui);
        }
    });
}

/// Colour alone wouldn't tell everybody whose side it is. `src/screens/match/name-tag.ts`.
const MATE: Icon = Icon::new(
    "team-mate",
    r##"<svg viewBox="-1 0 18 18" fill="currentColor"><path d="M8 0 16 3v6c0 4.5-3 7.5-8 9C3 16.5 0 13.5 0 9V3Z"/></svg>"##,
);

/// The railgun from the side, between who shot and who fell. `src/screens/KillGun.tsx`.
const GUN: Icon = Icon::new(
    "kill-gun",
    r##"<svg viewBox="0 -50 138 138" fill="currentColor"><path fill-rule="evenodd" d="M0 4h6v1h13V3.500h50V13h6.500v9.500H60V17H45.500L39.500 38H27l5.500-21H26L6 21.500V26H0zM6 10v6.500l15-3.300V10z"/><path d="M71 6h8.500V.5H86V6h3.500V.5H96V6h3.500V.5h6.500V6h3.500V.5h6.500V6h4V3h18v3.500h-6.500v6H138V16h-18v-3h-4v5.500h-6.500V13H106v5.500h-6.500V13H96v5.500h-6.500V13H86v5.500h-6.500V13H71z"/></svg>"##,
);

/// The corners the numbers stand in are a little darker.
fn shades(ui: &mut Ui) {
    ui.canvas(block().cover().inert(), |p, size| {
        for (x, a) in [(0.0, 0.42), (size.x, 0.3)] {
            let (w, h) = (size.x * 0.17, size.y * 0.18);
            let blob = rect(x - w * 0.8, -h * 0.8, w * 1.6, h * 1.6);
            p.shadow(blob, Corners::round(h * 0.8), Shadow::glow(size.y * 0.2, NIGHT.alpha(a)));
        }
    });
}

/// Of rows a pixel high, for it moves with every frame and a path would be drawn anew each time.
fn triangle(p: &mut Painter, [a, b, c]: [Vec2; 3], ink: Color) {
    let step = 1.0;
    let mut y = a.y;
    while y < c.y {
        let k = (y - a.y) / (c.y - a.y);
        let (x0, x1) = (a.x + (c.x - a.x) * k, b.x + (c.x - b.x) * k);
        p.fill(rect(x0, y, x1 - x0, step), ink);
        y += step;
    }
}

/// What a hit of ours draws round the crosshair, on a square of 80 by 80 that is `s` times as large.
pub fn hit_mark(p: &mut Painter<'_>, c: Vec2, s: f32, hit: &Hit, seen: f32) {
    const CORNERS: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    let color = Color::parse(&hit.color).unwrap_or(Color::WHITE);
    for (width, ink) in [(9.0, NIGHT.alpha(seen)), (5.0, color.alpha(seen))] {
        match hit.mark {
            HitMark::Cross => {
                for (x, y) in CORNERS {
                    let at = |v: f32| c + vec2(x * v * s, y * v * s);
                    p.line(at(9.0), at(19.0), width * s, ink);
                }
            }
            HitMark::Ring => p.arc(c, 31.0 * s, width * s, 0.0, 1.0, ink),
            HitMark::Dots => {
                let wide = (width + 5.0) * s;
                for (x, y) in CORNERS {
                    let dot = rect(c.x + x * 16.0 * s - wide / 2.0, c.y + y * 16.0 * s - wide / 2.0, wide, wide);
                    p.shape(dot, Corners::round(wide / 2.0), ink, None);
                }
            }
            HitMark::Off => {}
        }
    }
}

/// In the middle of something, at the size it has in a match on a plain screen.
pub fn crosshair(p: &mut Painter<'_>, c: Vec2, look: &Crosshair) {
    let scale = p.scale;
    cross_at(p, c, look, scale, scale);
}

/// `dpr`: pixels of the screen for one of the crosshair's. All of it lies on whole ones, and its
/// halves are equal.
fn cross_at(p: &mut Painter<'_>, c: Vec2, look: &Crosshair, dpr: f32, scale: f32) {
    let [color, edge_color] = [&look.color, &look.outline_color].map(|c| Color::parse(c));
    let (color, edge_color) = (color.unwrap_or(Color::WHITE), edge_color.unwrap_or(Color::BLACK));
    let whole = |v: f64| if v > 0.0 { (v as f32 * dpr).round().max(1.0) } else { 0.0 };
    let [size, thick, gap] = [look.size, look.thickness, look.gap].map(whole);
    let dot = whole(look.dot_radius() * 2.0);
    let edge = whole(look.outline_width);
    // The middle lies between two pixels when the crosshair is an even number of them wide.
    let middle = |v: f32, wide: f32| (v * scale - wide / 2.0).round();
    let (x, y) = (middle(c.x, thick), middle(c.y, thick));
    let mut bars = [Rect::ZERO; 4];
    if look.arms() && size > 0.0 && thick > 0.0 {
        let half = (thick / 2.0).floor();
        let (up, left) = (y + half, x + half);
        let far = thick - 2.0 * half;
        bars[0] = rect(x, up - gap - size, thick, size);
        bars[1] = rect(x, up + far + gap, thick, size);
        bars[2] = rect(left - gap - size, y, size, thick);
        bars[3] = rect(left + far + gap, y, size, thick);
    }
    let real = |r: Rect| rect(r.x / scale, r.y / scale, r.w / scale, r.h / scale);
    if look.outline {
        for bar in bars.iter().filter(|b| b.w > 0.0) {
            p.fill(real(bar.inset(-edge)), edge_color);
        }
    }
    for bar in bars.iter().filter(|b| b.w > 0.0) {
        p.fill(real(*bar), color);
    }
    if look.style == Shape::Circle {
        p.arc(c, (gap + size) / scale, thick / scale, 0.0, 1.0, color);
    }
    if dot > 0.0 {
        let middle = rect(middle(c.x, dot), middle(c.y, dot), dot, dot);
        let round = |r: Rect| Corners::round(r.w / 2.0);
        if look.outline {
            let around = real(middle.inset(-edge));
            p.shape(around, round(around), edge_color, None);
        }
        p.shape(real(middle), round(real(middle)), color, None);
    }
}

/// In the line one writes into.
const SAY: &str = "Say something";

/// The keys of the ballot.
pub fn nth(code: Code) -> Option<usize> {
    use aim_ui::input::Code::*;
    [Digit1, Digit2, Digit3, Digit4, Digit5].iter().position(|c| *c == code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::{Against, Stand};

    #[test]
    fn a_name_does_not_tell_of_anybody_behind_a_wall() {
        let mut game = Game::offline("causeway", Against { mode: Mode::Ffa, bots: 1, skill: 0 }, 1).unwrap();
        let eye = game.eye();
        let step = |game: &mut Game, feet: Vec3| {
            game.solo.as_mut().unwrap().put(0, Stand { feet, ..Stand::default() });
            game.step_time(0.0, 0, &mut Default::default);
            let mut hud = Hud::default();
            hud.step(game, 3, 0.001);
            hud.seen.0.contains(&Who::Bot(0))
        };
        // Right before a wall, and right behind it.
        let yaw = (0..64).map(|i| f64::from(i) * 0.1).find(|yaw| {
            let dir = ig_sim::view_dir(*yaw, 0.0);
            let wall = ig_sim::nearest_wall(eye, dir, &game.world.walls);
            wall.is_some_and(|w| {
                let b = game.world.walls[w.2];
                (3.0..20.0).contains(&w.0) && b.max[1] > eye[1] + 1.5 && b.min[1] < eye[1] - 1.5
            })
        });
        let dir = ig_sim::view_dir(yaw.expect("a wall about us"), 0.0);
        let far = ig_sim::nearest_wall(eye, dir, &game.world.walls).unwrap().0;
        let feet = |d: f64| [eye[0] + dir[0] * d, eye[1] - 1.6, eye[2] + dir[2] * d];
        assert!(step(&mut game, feet(far - 1.0)));
        assert!(!step(&mut game, feet(far + 1.0)));
    }
}
