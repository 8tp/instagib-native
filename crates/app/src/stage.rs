//! The game thread's things: the match, its picture, the pages and the mouse, one frame after the
//! other. It knows no window, so tests and pictures play it as a person does.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use aim_gpu::{Frame, FrameTimes, Given, Gpu, GpuTimer, Policy, Presenter};
use aim_input::{Kind, Receiver, Report};
use aim_rt::clock::now_ns;
use aim_rt::histogram::Histogram;
use aim_ui::input::{Event, KeyPress, MouseButton, NamedKey};
use aim_ui::widgets::Bind;
use aim_ui::{Options, Ui};
use ig_net::message::Mode;
use ig_net::{Client, Event as Told, Status};
use ig_presence::{Doing, Who as Player};
use ig_render::{Assets, Outline, Quality, Renderer, View};
use ig_sim::Input;
use ig_training::range::News as OfRange;
use ig_training::runs::WeekNews;

use crate::bots::{Against, Dice};
use crate::discord::{self, Came, Discord, Entered, Runs};
use crate::dolls::{Dolls, RowShow};
use crate::ears::Ears;
use crate::front::Front;
use crate::fx::Much;
use crate::hud::{ENOUGH, Hud, Reports, Seen, report_key};
use crate::keys::Held;
use crate::kit;
use crate::link::Link;
use crate::live::{Like, Live, On};
use crate::media::Media;
use crate::menu::{Ask, Menu, Page};
use crate::others::{Now, Others};
use crate::people::worn;
use crate::pictures::Pictures;
use crate::plate;
use crate::play::{Game, Heard, News, Sight, Who};
use crate::portraits::Portraits;
use crate::renewal::{Renewal, Wanted};
use crate::settings::auto::{Card, Sharp};
use crate::settings::{Action, Settings};
use crate::ship::{Ship, Turn};
use crate::show::opening::{Canvas, Openings};
use crate::show::{Cue, Look, Show, Taste, linear};
use crate::town::{Moment, Town};
use crate::wardrobe::Wardrobe;
use crate::world::{self, MAPS, plays, pool, ready};
use ig_audio::Word;

/// Kept back until the window's thread takes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// Take the mouse, or give it back.
    Hold(bool),
    /// Only listen to how it moves, while the pointer stays the system's.
    Watch(bool),
    Fullscreen(bool),
    Cursor(aim_ui::input::Cursor),
    /// Show this address in the system's browser.
    Browse(String),
    /// Before all other windows: somebody came from outside.
    Front,
    Quit,
}

/// Seconds that a ranked match is kept for somebody who does not come: 45 on the server, and the way.
const KEPT: f64 = 50.0;
/// Whoever holds the key for the list this long wants to see it only meanwhile.
const LISTS: f64 = 0.35;
/// What we know of our own card may be this old.
const OUR_CARD: Duration = Duration::from_secs(600);

/// The match we wait for.
#[derive(Clone, Debug, PartialEq)]
enum Want {
    Any(Option<Mode>),
    This(String),
    /// The Drive-in, which is no match.
    Hub,
    /// A ranked match: [`Stage::promised`].
    Duel(String),
    /// This very one, only to look on.
    Watch(String),
    Ours {
        map: String,
        mode: Mode,
        public: bool,
        capacity: u32,
        bots: bool,
    },
}

pub struct Stage {
    pub gpu: Gpu,
    pub presenter: Presenter,
    world: Renderer,
    renewal: Renewal,
    /// Somebody sees it: nothing may keep them waiting.
    pub(crate) watched: bool,
    assets: Arc<Assets>,
    /// How a robot moves, for those that fall apart.
    pub ui: Ui,
    paint: aim_ui::Renderer,
    timer: Option<GpuTimer>,
    pub times: FrameTimes,
    /// What it takes to read the mouse, in a frame.
    pub reading: Histogram,
    /// Of our own work on a frame: the match, writing down what is to be drawn, and handing it over.
    pub parts: [Histogram; 3],
    pub settings: Settings,
    /// Where they are kept. None: nowhere.
    pub file: Option<PathBuf>,
    pub game: Game,
    show: Show,
    /// None where nobody listens.
    pub ears: Option<Ears>,
    /// The keys for music. None where there is no window.
    pub media: Option<Media>,
    pub hud: Hud,
    reports: Reports,
    /// What the announcer will have a word for.
    signs: Vec<News>,
    pub menu: Menu,
    pub others: Others,
    town: Town,
    /// When the key for the scores opened the list of who is at the Drive-in. Held, it closes with it.
    listing: Option<f64>,
    /// Newer versions of us, and notes of crashes.
    pub ship: Ship,
    #[cfg(feature = "career")]
    after: crate::after::After,
    runs: crate::runs::Runs,
    dolls: Dolls,
    openings: Openings,
    /// There was one on a page, or nearly.
    opens: bool,
    live: Live,
    /// In a match, when the game looks after the picture itself.
    sharp: Option<Sharp>,
    /// When the page was last built.
    built: f64,
    /// Everything on the dolls is here: a picture of the page can be taken.
    pub dressed: bool,
    wardrobe: Wardrobe,
    boards: crate::signs::Signs,
    /// Who the line to the server speaks for: `Desk::turn` when it was opened.
    spoke_for: u32,
    pictures: Pictures,
    /// Draws those of them that show somebody as they look.
    portraits: Portraits,
    /// Pages are drawn with all their pictures, however long that takes.
    pub complete: bool,
    /// Behind the menu, as long as no match runs.
    front: Option<Front>,
    held: Held,
    pub pads: ig_pads::Controllers,
    /// For who has no keys: it lies over whatever has a field.
    pub keyboard: crate::options::typing::Keyboard,
    colors: crate::themed::Colors,
    /// What turns the view, for the server and for the aim assist.
    aim: ig_pads::AimWatch,
    /// How the stick is set, and the same as the server wants to hear it.
    stick: Option<(ig_pads::stick::Stick, serde_json::Value)>,
    /// Nobody uses another window now.
    focused: bool,
    /// The mouse is ours.
    holding: bool,
    /// What the window heard since the last frame, and when.
    heard: VecDeque<(u64, Event)>,
    pub mouse: Option<Receiver>,
    last: u64,
    refresh: f64,
    /// Pixels of the screen for one of the system's.
    dpr: f32,
    pub wishes: Vec<Wish>,
    asks: Vec<Ask>,
    cursor: aim_ui::input::Cursor,
    /// Talks to the server while no match runs, to show who plays and to be quick when it is time.
    pub lobby: bool,
    /// The server sends us its list of matches.
    listed: bool,
    wanted: Option<Want>,
    /// None where nobody is to see what is played.
    pub discord: Option<Discord>,
    /// The line to the server while we play without it.
    aside: Option<Client>,
    /// We wait for others in our match, with nobody to keep us company.
    alone: bool,
    entered: Entered,
    /// Since when we are in this match, or look for one.
    since: f64,
    /// The server knows.
    asked: bool,
    /// So long a ranked match waits for us.
    until: f64,
    /// One match is over and the next one is on, and we have not gone there yet.
    between: bool,
    save_due: Option<f64>,
    /// Is writing the settings down.
    saving: Option<JoinHandle<()>>,
    begun: u64,
    /// Seconds since then, as of this frame.
    now: f64,
    dice: Dice,
    /// For pictures: from here, whatever happens.
    pub from: Option<View>,
    /// And with nothing on it.
    pub bare: bool,
}

/// The player's keys, as far as the range speaks of them.
fn range_keys(s: &Settings) -> ig_training::Keys {
    let of = |action: Action| s.keys.first(action);
    ig_training::Keys {
        forward: of(Action::Forward),
        jump: of(Action::Jump),
        dash: of(Action::Dash),
        boost: of(Action::Boost),
        fire: of(Action::Fire),
        list: of(Action::Scores),
        restart: of(Action::Restart),
    }
}

fn same_room(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn look(s: &Settings) -> Look {
    let zoom_fov = (s.zoom_fov.min(s.fov) as f32).to_radians();
    Look { fov: (s.fov as f32).to_radians(), zoom_fov, calm: s.calm, fine: s.fine, lined: s.others.outline }
}

fn quality(s: &Settings) -> Quality {
    let p = &s.picture;
    if !s.fine {
        return Quality { plain_water: p.plain_water, calm: s.calm, ..Quality::LOW };
    }
    // Whoever has the picture drawn much smaller does not need the finest shadows.
    let fine = if p.scale < 0.75 { Quality::HIGH.shadows / 2 } else { Quality::HIGH.shadows };
    Quality {
        samples: if p.smooth { Quality::HIGH.samples } else { 1 },
        shadows: if p.shadows { fine } else { 0 },
        corners: p.corners && !s.walls.flat,
        calm: s.calm,
        ..Quality::HIGH
    }
}

/// How many pixels are drawn for a logical one, as the web game has it: a slow machine is spared those
/// that only a fine screen has.
/// `sharp`: how much of them a slow machine is left, when the game looks after that itself.
fn ratio(s: &Settings, dpr: f32, sharp: Option<&Sharp>) -> f32 {
    let [cap, most] = if s.fine { [2.0, 3.0] } else { [1.0, 1.5] };
    let scale = (s.picture.scale * sharp.map_or(1.0, Sharp::scale)).max(0.4);
    (dpr.min(cap) * scale as f32).min(most)
}

/// Seconds, as the system counts them.
fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

/// The page of the web game that takes whoever opens it into a match.
fn invitation(server: &str, room: &str) -> String {
    let host = server.split("://").nth(1).and_then(|s| s.split('/').next()).unwrap_or("instagib.win");
    let safe = if server.starts_with("ws://") { "http" } else { "https" };
    format!("{safe}://{host}/?join={room}")
}

impl Stage {
    /// `shown`: somebody waits for it, and sees something from then on. That may be before it is all there.
    pub fn new(
        gpu: Gpu,
        mut presenter: Presenter,
        assets: Assets,
        settings: Settings,
        mouse: Receiver,
        (refresh, seed): (f64, u64),
        shown: Option<&dyn Fn()>,
    ) -> Result<Stage, String> {
        let (begun, format, quality) = (Instant::now(), presenter.format(), quality(&settings));
        let (world, paint, ui) = std::thread::scope(|s| {
            let world = s.spawn(|| Renderer::new(&gpu, format, &assets, quality));
            let mut paint = aim_ui::Renderer::new(&gpu.device, format);
            let mut ui = Ui::new(Options { system_fonts: true });
            ig_shell::names::bring(&mut ui.res.text);
            ui.set_theme(kit::theme());
            ui.set_reduced_motion(settings.calm);
            let (w, h) = presenter.size();
            ui.set_window(w, h, kit::scale(w, h));
            if let Some(shown) = shown {
                while !world.is_finished() && begun.elapsed() < plate::SOON {
                    std::thread::sleep(Duration::from_millis(2));
                }
                // A card that is lost by now is missed by the first frame, too.
                if !world.is_finished() && plate::show(&gpu, &mut presenter, (&mut ui, &mut paint)).is_ok() {
                    shown();
                }
            }
            (world.join().unwrap_or_else(|why| std::panic::resume_unwind(why)), paint, ui)
        });
        presenter.set_policy(settings.policy(refresh));
        let now = now_ns();
        let mut dice = Dice::new(seed);
        let menu = Menu { fallback: dice.pick(&MAPS).0, card: Card::of(&gpu.info), ..Menu::default() };
        let others = Others::default();
        let mut stage = Stage {
            town: Town::new(others.plaza.clone()),
            listing: None,
            timer: None,
            times: FrameTimes::default(),
            reading: Histogram::new(),
            parts: Default::default(),
            show: Show::new(&assets.body.head.skins, look(&settings)),
            renewal: Renewal::default(),
            watched: shown.is_some(),
            assets: Arc::new(assets),
            front: None,
            gpu,
            presenter,
            world,
            ui,
            paint,
            settings,
            file: None,
            game: Game::idle()?,
            ears: None,
            media: None,
            hud: Hud::default(),
            reports: Reports::default(),
            signs: Vec::new(),
            menu,
            others,
            ship: Ship::default(),
            dolls: Dolls::default(),
            openings: Openings::default(),
            opens: false,
            live: Live::default(),
            sharp: None,
            built: 0.0,
            dressed: true,
            wardrobe: Wardrobe::default(),
            boards: Default::default(),
            #[cfg(feature = "career")]
            after: Default::default(),
            runs: Default::default(),
            spoke_for: 0,
            pictures: Pictures::default(),
            portraits: Portraits::default(),
            complete: false,
            held: Held::default(),
            pads: Default::default(),
            keyboard: Default::default(),
            colors: Default::default(),
            aim: Default::default(),
            stick: None,
            focused: true,
            holding: false,
            heard: VecDeque::new(),
            mouse: Some(mouse),
            last: now,
            refresh,
            dpr: 1.0,
            wishes: Vec::new(),
            asks: Vec::new(),
            cursor: Default::default(),
            lobby: false,
            listed: false,
            wanted: None,
            discord: None,
            aside: None,
            alone: false,
            entered: Entered::default(),
            since: 0.0,
            asked: false,
            until: 0.0,
            between: false,
            save_due: None,
            saving: None,
            begun: now,
            now: 0.0,
            dice,
            from: None,
            bare: false,
        };
        stage.pads.set(&stage.settings.pad);
        stage.shine();
        stage.enter(true);
        Ok(stage)
    }

    /// Time every frame on the graphics card, too.
    pub fn measure(&mut self) {
        self.timer = GpuTimer::new(&self.gpu);
    }

    /// We have something else on.
    fn wear(&mut self) {
        let Wardrobe { looks, gun, .. } = &self.wardrobe;
        self.show.dress(looks);
        self.show.holds(gun.as_ref());
        if let Some(front) = &mut self.front {
            let skin = self.game.skin(Who::Me);
            let color = self.assets.body.head.skins.get(skin).map_or([1.0; 3], |s| linear(s));
            front.dress(&worn(looks, self.game.name_of(Who::Me)).seen(None, None, color));
        }
    }

    /// Another graphics card, or the same one started again. Everything that lay on the old one is made
    /// anew.
    pub fn new_gpu(&mut self, gpu: Gpu, presenter: Presenter) {
        let format = presenter.format();
        self.renewal.finish();
        self.menu.card = Card::of(&gpu.info);
        self.settings.settle(None, self.menu.card);
        self.world = Renderer::new(&gpu, format, &self.assets, quality(&self.settings));
        self.world.load(&gpu, &self.game.world.map);
        self.paint = aim_ui::Renderer::new(&gpu.device, format);
        self.ui.reset_gpu();
        self.live.forget();
        self.ui.invalidate();
        self.boards.forget();
        self.portraits.new_gpu();
        let timed = self.timer.take().is_some();
        (self.gpu, self.presenter) = (gpu, presenter);
        // It writes to the card by now.
        self.shine();
        self.presenter.set_policy(self.settings.policy(self.refresh));
        self.presenter.set_ceiling(self.front.is_some().then_some(self.refresh));
        if timed {
            self.measure();
        }
    }

    /// The updater's turn, in every turn of the loop. True: we close, and come back as a newer version.
    pub fn make_way(&mut self, drawn: bool) -> bool {
        // Nothing is fetched or changed while somebody plays, or is about to.
        let quiet = self.front.is_some() && self.wanted.is_none() && !self.others.is_promised();
        match self.ship.tick(quiet, self.settings.updates, drawn) {
            Turn::Same => {}
            Turn::News => self.ui.invalidate(),
            Turn::Leave => return true,
        }
        false
    }

    /// The match is another one, or none.
    fn enter(&mut self, idle: bool) {
        if !self.game.hub() {
            self.town.leave();
        }
        self.since = self.now;
        self.show = Show::new(&self.assets.body.head.skins, look(&self.settings));
        (self.hud, self.reports) = (Hud::default(), Reports::default());
        self.held.clear();
        if self.game.range.is_none() {
            // The weekly run was not taken, for the server plays by other rules by now.
            if self.others.range.range().is_some_and(|r| r.week_news() == Some(&WeekNews::OldGame)) {
                self.ship.refresh();
            }
            self.others.range.leave();
        }
        self.between = false;
        self.runs.begin();
        #[cfg(feature = "career")]
        {
            self.after = Default::default();
        }
        self.front = idle.then(Front::default);
        self.look_after(!idle);
        self.wear();
        self.world.load(&self.gpu, &self.game.world.map);
        if let Some(ears) = &mut self.ears {
            ears.enter((!idle).then_some(&self.game));
        }
        // Behind a menu nobody needs more frames than the screen shows.
        self.presenter.set_ceiling(idle.then_some(self.refresh));
    }

    /// The next page, and the way back from it.
    fn open(&mut self, page: Page) {
        let from = self.menu.page;
        if from == page {
            return;
        }
        // One that is already on the way is returned to, so that nobody walks in circles.
        match self.menu.trail.iter().position(|p| *p == page) {
            Some(i) => self.menu.trail.truncate(i),
            None => self.menu.trail.push(from),
        }
        self.page(page);
    }

    /// The match is over, and what came of it is on a page of its own.
    fn over(&self) -> bool {
        #[cfg(feature = "career")]
        return self.after.over();
        #[cfg(not(feature = "career"))]
        false
    }

    pub fn page(&mut self, page: Page) {
        // There the match is a page of its own.
        let page = if page == Page::Match && self.game.hub() { Page::Plaza } else { page };
        // Whoever was in the settings when it ended gets to see it, too.
        let page = if matches!(page, Page::Match | Page::Pause) && self.over() { Page::Results } else { page };
        if matches!(page, Page::Home | Page::Match | Page::Plaza | Page::Pause) {
            self.menu.trail.clear();
        }
        // The page that says how often the mouse reports has to hear it.
        let watch = (page == Page::Settings) != (self.menu.page == Page::Settings)
            && !matches!(page, Page::Match | Page::Plaza);
        self.listing = None;
        self.menu.page = page;
        self.pads.ask(None);
        self.grip();
        if watch {
            self.wishes.push(Wish::Watch(page == Page::Settings));
        }
        self.hud.scores = false;
        self.dolls.clear();
        self.others.opened(page, &mut self.asks);
        self.ui.invalidate();
    }

    /// Nothing lies over the world, and nobody needs the mouse to click.
    fn plays(&self) -> bool {
        match self.menu.page {
            Page::Match => true,
            Page::Plaza => !self.others.plaza.points(),
            _ => false,
        }
    }

    /// The mouse is ours while we play. For the choice of the next map it is a pointer again, and so it
    /// is for whoever only watches.
    fn grip(&mut self) {
        let hold = self.plays() && self.game.vote.is_none() && self.game.watch.is_none();
        if hold != self.holding {
            self.holding = hold;
            self.wishes.push(Wish::Hold(hold));
            self.held.clear();
        }
    }

    pub fn with_bots(&mut self, mode: Mode) -> Result<(), String> {
        if self.keeps_word() {
            return Ok(());
        }
        let bots = if mode == Mode::Duel { 1 } else { self.settings.bots as usize };
        let against = Against { mode, bots, skill: self.settings.skill };
        let any = *self.dice.pick(&pool(mode, bots + 1));
        let chosen = self.settings.map.as_str();
        // Once more is once more on the same.
        let again = self.front.is_none() && self.game.line.is_none() && self.game.vote.is_some();
        let here = self.game.world.map.head.id.clone();
        let map = match chosen {
            _ if again && self.game.mode() == mode => here.as_str(),
            "" => any,
            map if !plays(mode, map) => any,
            map => map,
        };
        let seed = (self.dice.roll() * 1e15) as u64;
        // The server may go on looking for a ranked match, and friends may ask us for a duel.
        let game = Game::offline(map, against, seed)?;
        self.runs.hand_in(&self.game, &mut self.others.desk);
        // The server may be about to let us in somewhere, where nobody would play then.
        if self.wanted.is_some()
            && let Some(line) = &mut self.game.line
        {
            line.leave();
        }
        self.aside = self.server().filter(|_| self.lobby);
        self.game = game;
        self.still();
        self.enter(false);
        self.page(Page::Match);
        Ok(())
    }

    /// Nothing is waited for any more.
    fn still(&mut self) {
        (self.wanted, self.asked, self.menu.waiting) = (None, false, false);
    }

    /// A line to the server, if there is none yet.
    fn connect(&mut self) -> Result<(), String> {
        // A line belongs to whoever opened it. In a match the old one goes on to the end.
        let desk = &self.others.desk;
        if desk.turn() != self.spoke_for && self.front.is_some() && self.wanted.is_none() {
            self.game.line = None;
        }
        if self.game.line.is_none() {
            let ours = ready();
            self.spoke_for = desk.turn();
            let line = Client::connect(&self.settings.server, &ours, desk.cookie());
            self.game.line = Some(line.map_err(|e| e.to_string())?);
            self.listed = false;
        }
        if let Some(line) = &mut self.game.line {
            line.crosshair(self.settings.crosshair.code());
        }
        Ok(())
    }

    /// To the Drive-in, or back into it.
    fn drive_in(&mut self) -> Result<(), String> {
        if self.game.hub() {
            self.page(Page::Plaza);
            return Ok(());
        }
        self.town.fetch();
        self.want(Want::Hub)
    }

    pub fn online(&mut self, mode: Option<Mode>) -> Result<(), String> {
        self.want(Want::Any(mode))
    }

    /// Two are to meet, and whoever does not come has lost: until we are in, or nobody waits for us any
    /// more, we go nowhere else.
    fn promised(&self) -> bool {
        matches!(self.wanted, Some(Want::Duel(_))) && self.now < self.until
    }

    /// True: we have to be somewhere else, and it was said.
    fn keeps_word(&mut self) -> bool {
        let promised = self.promised();
        if promised {
            self.others.tell("Your ranked match is about to begin".into());
        }
        promised
    }

    /// Into the ranked match that was made for us. The server may say twice where that is.
    fn duel(&mut self, room: String) -> Result<(), String> {
        let there = self.front.is_none() && self.game.joined;
        let there = there && self.game.line.as_ref().and_then(Client::room).is_some_and(|r| same_room(r, &room));
        let waits = matches!(&self.wanted, Some(Want::Duel(r)) if same_room(r, &room));
        if there || waits {
            return Ok(());
        }
        self.still();
        self.until = self.now + KEPT;
        self.want(Want::Duel(room))
    }

    /// Somebody signed in, or out, during this match: it goes on for who we were.
    fn somebody_else(&self) -> bool {
        self.front.is_none() && self.game.line.is_some() && self.others.desk.turn() != self.spoke_for
    }

    /// Into the training range, for whatever the page led to.
    fn train(&mut self) -> Result<(), String> {
        if self.keeps_word() {
            return Ok(());
        }
        self.runs.hand_in(&self.game, &mut self.others.desk);
        if self.wanted.is_some()
            && let Some(line) = &mut self.game.line
        {
            line.leave();
        }
        self.aside = self.server().filter(|_| self.lobby);
        let link = self.others.range.clone();
        link.settings(range_keys(&self.settings), self.settings.sensitivity);
        self.game = Game::training(&link)?;
        self.still();
        self.enter(false);
        self.page(Page::Match);
        Ok(())
    }

    /// What the range asks of whoever has the pages and the settings.
    fn hear_range(&mut self) {
        let Some(range) = &mut self.game.range else { return };
        for told in std::mem::take(&mut range.told) {
            match told {
                OfRange::Sound(name) => self.asks.push(Ask::Sound(name, 0.0)),
                OfRange::Play => self.asks.push(Ask::Online(None)),
                OfRange::Sensitivity(to) => {
                    self.settings.sensitivity = to;
                    self.asks.push(Ask::Changed);
                }
                // The match has had those.
                OfRange::Moved | OfRange::Beam { .. } | OfRange::Hurt { .. } | OfRange::Arrive(_) => {}
            }
        }
    }

    /// Back into the match.
    fn resume(&mut self) -> Result<(), String> {
        if self.others.range.wanted().is_some() {
            return self.train();
        }
        let room = self.game.line.as_ref().and_then(Client::room).map(str::to_owned);
        // Between two matches: the next one is played as who we are now, in by the same door once more.
        let between = std::mem::take(&mut self.between) && !self.game.ranked;
        if let Some(room) = room.filter(|_| between && self.somebody_else()) {
            return self.want(Want::This(room));
        }
        self.page(Page::Match);
        Ok(())
    }

    fn want(&mut self, want: Want) -> Result<(), String> {
        if self.keeps_word() {
            return Ok(());
        }
        // From a match straight into another, as when a friend says yes to a duel.
        if self.front.is_none() {
            self.leave()?;
        }
        // One that was lost waits before it tries again; we do not. And what is still to come on this one
        // answers another question.
        if self.game.line.as_ref().is_some_and(|l| l.owes() || matches!(l.status, Status::Lost(_))) {
            self.game.line = None;
        }
        self.connect()?;
        self.since = self.now;
        (self.wanted, self.asked) = (Some(want), false);
        (self.menu.waiting, self.menu.trouble) = (true, None);
        Ok(())
    }

    /// The line to the server, whoever has it.
    fn server(&mut self) -> Option<Client> {
        self.game.line.take().or(self.aside.take())
    }

    /// What the server says while we play alone.
    fn hear_aside(&mut self) {
        // It belongs to whoever opened it.
        if self.others.desk.turn() != self.spoke_for {
            self.aside = None;
        }
        let Some(line) = &mut self.aside else { return };
        let mut events = Vec::new();
        line.poll(&mut events);
        for event in events {
            match event {
                Told::Page(message) => self.game.said.push(message),
                Told::Rooms(rooms) => self.game.rooms = Some(rooms),
                _ => {}
            }
        }
    }

    fn leave(&mut self) -> Result<(), String> {
        self.runs.hand_in(&self.game, &mut self.others.desk);
        let mut line = self.server().filter(|_| self.lobby);
        if let Some(line) = &mut line {
            line.leave();
        }
        self.still();
        // The pages have not heard it all yet: why we had to leave may be among it.
        let said = std::mem::take(&mut self.game.said);
        (self.game, self.listed) = (Game::idle()?, false);
        (self.game.line, self.game.said) = (line, said);
        self.menu.fallback = self.dice.pick(&MAPS).0;
        self.enter(true);
        self.page(Page::Home);
        Ok(())
    }

    /// The line's news while there is no match yet.
    fn wait_for_match(&mut self) -> Result<(), String> {
        if self.front.is_none() {
            return Ok(());
        }
        if self.lobby {
            self.connect()?;
        }
        let promised = self.promised();
        let Some(line) = &mut self.game.line else { return Ok(()) };
        match &line.status {
            Status::Connecting => {}
            Status::Online => {
                if !std::mem::replace(&mut self.listed, true) {
                    line.list_rooms();
                }
                if let Some(want) = self.wanted.as_ref().filter(|_| !self.asked) {
                    self.asked = true;
                    match want {
                        Want::Any(mode) => line.quick_match(*mode, self.menu.fallback),
                        Want::This(room) | Want::Duel(room) => line.join(room),
                        Want::Hub => line.drive_in(None),
                        Want::Watch(room) => line.watch(room),
                        Want::Ours { map, mode, public, capacity, bots } => {
                            line.create(map, *mode, *public, *capacity, *bots);
                        }
                    }
                }
            }
            Status::Lost(why) => {
                self.listed = false;
                // It tries again by itself, and a ranked match is worth waiting for.
                if self.wanted.is_some() && !promised {
                    self.menu.trouble = Some(format!("The server cannot be reached: {why}"));
                    self.still();
                }
                self.game.rooms = None;
            }
        }
        if self.game.joined || self.game.watch.is_some() {
            let ours = self.wanted.take();
            self.entered = self.entered_by(ours.as_ref());
            self.still();
            self.enter(false);
            self.page(if self.game.waiting() { Page::Pause } else { Page::Match });
            if let Some(Want::Ours { public: false, .. }) = ours
                && let Some(room) = self.game.line.as_ref().and_then(Client::room)
            {
                self.ui.clipboard.set(invitation(&self.settings.server, room));
                let said = "The link to this match is copied. Send it to whoever should join";
                self.hud.news(&self.game, &News::Said(said.into()));
            }
        }
        Ok(())
    }

    /// Alone in a match that others may join, there is what one can do until they come. Then it goes on.
    fn wait_for_others(&mut self) {
        let alone = self.front.is_none() && self.game.waiting() && !self.game.practising();
        if alone == std::mem::replace(&mut self.alone, alone) {
            return;
        }
        match self.menu.page {
            Page::Match if alone => self.page(Page::Pause),
            Page::Pause if !alone => self.page(Page::Match),
            _ => {}
        }
    }

    /// Whether others find this match by themselves, and how many it holds.
    fn entered_by(&self, want: Option<&Want>) -> Entered {
        let room = self.game.line.as_ref().and_then(Client::room);
        let listed = self.game.rooms.iter().flatten().find(|r| Some(r.id.as_str()) == room);
        match want {
            Some(Want::Ours { public, capacity, .. }) => Entered { open: *public, seats: Some(*capacity) },
            // The server sends nobody into a private one.
            Some(Want::Any(_)) => Entered { open: true, seats: listed.map(|r| r.capacity) },
            _ => Entered { open: listed.is_some(), seats: listed.map(|r| r.capacity) },
        }
    }

    /// Where a link leads, whatever we are doing. Only a ranked match is not left for one.
    pub fn follow(&mut self, link: Link) -> Result<(), String> {
        self.wishes.push(Wish::Front);
        let playing = self.front.is_none();
        let ask = match link {
            Link::Front => return Ok(()),
            Link::Discord => {
                self.discord.iter().for_each(Discord::listen);
                return Ok(());
            }
            Link::Join(room) | Link::Watch(room)
                if playing && self.game.line.as_ref().and_then(Client::room) == Some(&room) =>
            {
                return Ok(());
            }
            Link::Join(room) => Ask::Join(room),
            Link::Watch(room) => Ask::Watch(room),
            Link::Play(mode) => Ask::Online(mode),
            Link::Player(name) => Ask::Player(name),
            Link::Open(page) => Ask::Open(page),
        };
        if self.keeps_word() {
            return Ok(());
        }
        if playing && self.game.ranked && !self.over() && self.game.watch.is_none() {
            self.others.tell("Finish your ranked match first".into());
            return Ok(());
        }
        if playing {
            self.leave()?;
        }
        if matches!(ask, Ask::Join(_) | Ask::Watch(_) | Ask::Online(_)) {
            // There it says that it waits, and why it did not work.
            self.page(Page::Home);
        }
        self.obey(ask)
    }

    /// What came in through Discord.
    fn hear_discord(&mut self) -> Result<(), String> {
        while let Some(came) = self.discord.as_mut().and_then(|d| d.hear(self.now)) {
            match came {
                Came::Join(room) => self.follow(Link::Join(room))?,
                Came::Guest => self.asks.push(Ask::Sound("matchOn", 0.0)),
            }
        }
        Ok(())
    }

    fn tell_discord(&mut self) {
        let Some(discord) = &mut self.discord else { return };
        let playing = self.front.is_none();
        let theirs = self.settings.server == crate::settings::SERVER || discord.stand_in;
        let (doing, runs) = if playing {
            let runs = match self.game.time_left() {
                _ if self.game.vote.is_some() => Runs::Not,
                Some(left) if left > 0.0 => Runs::Until(self.now + left),
                _ => Runs::Since(self.since),
            };
            (discord::in_match(&self.game), runs)
        } else if self.others.searching {
            (Doing::Seeking { ranked: true }, Runs::Since(self.since))
        } else if self.wanted.is_some() {
            (discord::in_menu(self.menu.page, true), Runs::Since(self.since))
        } else {
            (discord::in_menu(self.menu.page, false), Runs::Not)
        };
        let room = if playing && theirs { discord::room(&self.game, self.entered) } else { None };
        let who = Player { name: self.others.desk.me().name(), level: self.others.level };
        let status = ig_presence::Status { who, doing, room };
        discord.follow(&status, self.settings.discord, runs, (self.now, self.since));
    }

    /// `dpr`: what the system multiplies sizes with on this screen.
    pub fn resize(&mut self, width: u32, height: u32, dpr: f32) {
        self.dpr = dpr;
        self.shine();
        self.presenter.resize(width, height);
        self.ui.set_window(width, height, kit::scale(width, height));
    }

    pub fn screen(&mut self, refresh: f64) {
        self.refresh = refresh;
        self.presenter.set_policy(self.settings.policy(refresh));
        self.presenter.set_ceiling(self.front.is_some().then_some(refresh));
    }

    /// The window is there to be seen, or not. The server sends its list only to those who look.
    pub fn seen(&mut self, yes: bool) {
        let line = self.game.line.as_ref().or(self.aside.as_ref());
        if let Some(line) = line.filter(|l| l.status == Status::Online) {
            line.visible(yes);
            self.listed &= !yes;
        }
        if let Some(ears) = &mut self.ears {
            ears.hide(!yes);
        }
        self.ship.seen(yes);
    }

    /// Another window is in front, or ours again: what a controller does there is not meant for us.
    pub fn focus(&mut self, ours: bool) {
        self.focused = ours;
    }

    /// The mouse is no longer ours, or never became it.
    pub fn lost_hold(&mut self) {
        self.holding = false;
        if matches!(self.menu.page, Page::Match | Page::Plaza) {
            self.menu.page = Page::Pause;
            self.held.clear();
            self.ui.invalidate();
        }
    }

    /// Something the window heard at `t`. It is done with the next frame, in turn with what the mouse
    /// did.
    pub fn hear(&mut self, event: Event, t: u64) {
        self.heard.push_back((t, event));
    }

    /// The same, now.
    pub fn event(&mut self, event: Event) {
        self.event_at(event, self.game.at);
    }

    /// A key or a click, wherever: the controller is laid down, and the aim assist waits.
    fn by_hand(&mut self, t: u64) {
        self.pads.other();
        self.aim.other(t as f64 / 1e9);
    }

    fn event_at(&mut self, event: Event, t: u64) {
        match &event {
            Event::Key(press) if press.down => self.by_hand(t),
            Event::PointerDown(_) => self.by_hand(t),
            Event::WheelLines(_) | Event::WheelPixels(_) => _ = self.pads.other(),
            Event::PointerMoved(to) if !self.holding => {
                let by = (*to - self.ui.pointer_px().unwrap_or(*to)) * (1.0 / self.ui.scale());
                self.pads.mouse(f64::from(by.x.abs() + by.y.abs()));
            }
            _ => {}
        }
        self.meant(event, t);
    }

    /// What it does. A controller presses keys, too: those that stand on the screen.
    fn meant(&mut self, event: Event, t: u64) {
        let writing = self.hud.writing.is_some();
        if let (Event::Key(press), Some(since)) = (&event, self.listing)
            && self.settings.keys.action(Bind::Key(press.code)) == Some(Action::Scores)
        {
            // Pressed it stays until the next press, held it goes with the key.
            if press.down && !press.repeat || !press.down && self.now - since > LISTS {
                self.page(Page::Match);
            } else if !press.down {
                self.listing = Some(f64::INFINITY);
            }
            return;
        }
        if !self.plays() || writing {
            if let Event::Key(press) = &event
                && writing
                && press.down
                && press.is(NamedKey::Escape)
            {
                self.hud.writing = None;
                return;
            }
            return self.ui.event(event);
        }
        let Event::Key(press) = event else {
            if !self.holding {
                self.ui.event(event);
            }
            return;
        };
        if press.repeat {
            return;
        }
        if press.down && press.code == aim_ui::input::Code::Space && self.game.filming() {
            return self.game.skip_reel();
        }
        if press.down && self.others.key(&press, &mut self.asks) {
            self.game.settle();
            return self.ui.invalidate();
        }
        if press.down && press.is(NamedKey::Escape) {
            return self.page(Page::Pause);
        }
        if self.game.watch.is_some() && !press.down {
            return;
        }
        if self.game.watch.is_some() && self.hud.watch_key(&mut self.game, press.code) {
            return self.ui.invalidate();
        }
        if press.down {
            let desk = &mut self.others.desk;
            if let Some(sound) = self.reports.press(press.code, &self.game, &self.settings, desk) {
                return self.asks.push(Ask::Sound(sound, 0.0));
            }
        }
        if let Some(action) = self.settings.keys.action(Bind::Key(press.code)) {
            self.act(action, press.down, t);
        }
    }

    fn act(&mut self, action: Action, down: bool, t: u64) {
        match action {
            Action::Fire if down && !(self.game.hub() && self.others.plaza.holds()) => _ = self.game.fire_at(t),
            Action::View if down && self.game.hub() => _ = self.others.plaza.switch(),
            // Its buttons need the mouse, so it is a page.
            Action::Scores if self.game.hub() => {
                if down {
                    self.page(Page::Pause);
                    self.listing = Some(self.now);
                }
                return;
            }
            Action::Boost if down => self.held.aim_boost(self.game.me.yaw, self.game.me.pitch),
            Action::Scores => {
                self.held.set(action, down);
                self.hud.scores = self.held.is(Action::Scores);
                return;
            }
            Action::Taunt if down => _ = self.taunt(),
            Action::Inspect if down => _ = self.inspect(),
            Action::NextSong if down => {
                if let Some(ears) = &mut self.ears {
                    ears.press(crate::song::Press::Next);
                }
            }
            Action::Chat if down && self.game.line.is_some() && self.settings.hud.chat => {
                self.held.clear();
                (self.hud.writing, self.hud.scores) = (Some(String::new()), false);
                // Nothing of it is held any more, this key neither.
                return;
            }
            _ => {}
        }
        self.held.set(action, down);
    }

    /// The pages, with an account or without. The Drive-in is the same one there and in the world.
    pub fn meet(&mut self, others: Others) {
        self.town.plaza = others.plaza.clone();
        self.others = others;
    }

    /// We look our gun over. False: not now.
    pub fn inspect(&mut self) -> bool {
        self.show.inspect(&self.game, look(&self.settings))
    }

    /// Begins the taunt we have on. False: not now.
    pub fn taunt(&mut self) -> bool {
        self.held.taunt(&mut self.game, &self.wardrobe.looks)
    }

    /// What the mouse and the keys did, in their order: a shot goes where the mouse was when the
    /// button went down, and so does one by a key.
    pub fn read_mouse(&mut self, now: u64) {
        let s = &self.settings;
        let zoom = self.show.look_scale(look(s), s.zoom_sensitivity);
        let flip = if s.flip { -1.0 } else { 1.0 };
        let (left, up) = (s.turn() * zoom, s.turn() * zoom * s.vertical * flip);
        // Taken out for the time, for what it says changes the rest of us.
        let Some(mut mouse) = self.mouse.take() else { return };
        mouse.drain(now, |report| {
            self.until(report.t);
            self.report(report, [left, up]);
        });
        self.until(u64::MAX);
        self.menu.mouse_hz = mouse.stats().rate().map(|r| f64::from(r.hz));
        self.mouse = Some(mouse);
    }

    /// A match begins or ends, or the setting for it is another one: who sees to it that frames are fast.
    fn look_after(&mut self, plays: bool) {
        if let Some(sharp) = self.sharp.take() {
            let kept = self.settings.sharp;
            if sharp.end(&mut self.settings, self.menu.card, today()) {
                self.asks.push(Ask::Changed);
            } else if self.settings.sharp != kept {
                self.save_due = Some(self.now);
            }
        }
        if plays && self.settings.automatic() {
            self.sharp = Some(Sharp::new(self.settings.sharp, today()));
        }
        self.shine();
    }

    /// What may change at any time in the picture.
    fn shine(&mut self) {
        let s = &self.settings;
        let drawn = ratio(s, self.dpr, self.sharp.as_ref());
        self.world.scale = drawn / self.dpr;
        self.world.bloom = if s.picture.bloom { s.picture.bloom_strength as f32 } else { 0.0 };
        let o = &s.others;
        self.show.highlight(o.bright.then(|| linear(&o.color)));
        // Never thinner than a pixel, or it would glitter.
        let width = (o.outline_width as f32 * drawn).max(1.0);
        self.world.outline = o.outline.then(|| Outline { color: linear(&o.outline_color), width });
        self.hud.hill.foe = world::foe(s);
        self.hang();
    }

    /// The walls look as the settings want them, of this map and of those to come.
    fn hang(&mut self) {
        let look = world::look(&self.settings);
        self.world.set_walls(&self.gpu, look);
        self.game.world.wear(&look);
    }

    /// This takes another renderer.
    fn renew(&mut self, quality: Quality) {
        let format = self.presenter.format();
        if self.watched {
            let (walls, map) = (world::look(&self.settings), self.game.world.map.head.id.clone());
            let plays = self.front.is_none();
            self.renewal.begin(&self.gpu, &self.assets, Wanted { format, quality, walls, map, plays });
        } else {
            self.world = Renderer::new(&self.gpu, format, &self.assets, quality);
            self.world.load(&self.gpu, &self.game.world.map);
            self.boards.forget();
        }
    }

    /// What is drawn with at this moment.
    pub fn quality(&self) -> Quality {
        self.world.quality()
    }

    /// It is there, or still on its way.
    fn renewed(&mut self) {
        let Some((world, map)) = self.renewal.take() else { return };
        self.renewal.put_away(std::mem::replace(&mut self.world, world));
        if map.as_ref() != Some(&self.game.world.map.head.id) {
            self.world.load(&self.gpu, &self.game.world.map);
        }
        self.boards.forget();
        self.shine();
        // The settings may have changed once more.
        let quality = quality(&self.settings);
        if !self.world.change(&self.gpu, quality) {
            self.renew(quality);
        }
    }

    /// The live picture of the settings goes on.
    fn street(&mut self, dt: f32) {
        let on = match self.menu.page {
            Page::Settings if self.front.is_some() => On::Street,
            Page::Settings => On::Match,
            // Most of the time: nothing of it is made ready.
            _ => {
                self.live.end(look(&self.settings).fov);
                self.live.put_away(&self.gpu, &mut self.paint);
                return self.world.alone();
            }
        };
        let o = &self.settings.others;
        let like = Like {
            look: look(&self.settings),
            ours: &self.wardrobe.looks,
            color: &self.menu.robot,
            bright: o.bright.then(|| linear(&o.color)),
            walls: world::look(&self.settings),
        };
        self.live.step(on, dt, &like);
    }

    /// The page still shows a photograph where the live picture will be.
    pub fn street_missing(&self) -> bool {
        self.live.wanted() && self.menu.street.is_none()
    }

    /// The settings sound like what they do.
    fn try_out(&mut self, want: crate::options::Want) {
        use crate::options::Want;
        match want {
            Want::Street(at) => {
                let k = self.ui.scale();
                return self.live.show(at, k);
            }
            Want::Play(act) => return self.live.play(act, look(&self.settings)),
            _ => {}
        }
        let Some(ears) = &mut self.ears else { return };
        match want {
            Want::Taste(voice) => ears.taste(&voice),
            Want::Ring(hit, _) => ears.ring(hit),
            Want::Burst(loud) => ears.try_kill(loud),
            Want::Tried(hit) => {
                ears.page("slabPress", 0.0);
                if hit {
                    ears.ring(self.settings.sound.hit);
                    ears.try_kill(self.settings.sound.kill);
                }
            }
            _ => {}
        }
    }

    /// A controller in the hands shakes with it.
    fn feel(&mut self, news: &News) {
        use ig_pads::Feel;
        let (what, much) = match news {
            News::Shot { by: Who::Me, .. } => (Feel::Shot, 1.0),
            News::Hit { .. } => (Feel::Hit, 1.0),
            News::Kill { killer: Who::Me, .. } | News::Out { .. } => (Feel::Kill, 1.0),
            News::Kill { victim: Who::Me, .. } | News::Struck { .. } => (Feel::Hurt, 1.0),
            News::Dashed { .. } => (Feel::Dash, 1.0),
            News::Boosted(_) => (Feel::Boost, 1.0),
            News::Landed(speed) if *speed > 13.0 => (Feel::Boost, 0.6),
            _ => return,
        };
        self.pads.feel(what, much);
    }

    /// What a controller did, in a match and on the pages. After the mouse, so that what was used last counts.
    pub fn read_pads(&mut self, now: u64) {
        use ig_pads::{Act, For, News as Gone, assist};
        let plays = self.plays() && self.hud.writing.is_none() && self.game.vote.is_none() && self.game.watch.is_none();
        ig_pads::signs::begin();
        self.pads.hear(
            now,
            if !self.focused {
                For::Nothing
            } else if plays {
                For::Play
            } else {
                For::Menus
            },
        );
        match self.pads.news() {
            Some(Gone::Gone) => self.page(Page::Pause),
            Some(Gone::Again) if self.menu.page == Page::Pause => self.page(Page::Match),
            _ => {}
        }
        let seconds = now as f64 / 1e9;
        if plays {
            let look = look(&self.settings);
            let line = self.game.line.as_ref();
            let strength = line.map_or(assist::PULL, |l| assist::Strength::read(l.assist.as_ref()));
            let moment = assist::Moment {
                strength,
                by_pad: self.aim.by_pad(),
                since_other: self.aim.since_other(seconds),
                ranked: self.game.ranked,
                // Until a drill is there nobody knows.
                counted: self.game.range.is_some() && self.others.range.range().is_none_or(|r| r.counts()),
                watching: !self.game.alive() || self.game.taunting(),
            };
            let mut did = Vec::new();
            let mut hands = crate::keys::ByPad {
                look: ig_pads::Look {
                    pitch: 0.0,
                    scale: self.show.look_scale(look, self.settings.zoom_sensitivity),
                    zoomed: self.held.is(Action::Zoom),
                    zoom: f64::from(self.show.zoomed(look)),
                },
                help: assist::may_help(&moment).then_some(strength),
                list: self.game.range.is_some() && self.others.range.range().is_some_and(|r| r.choosing()),
                game: &mut self.game,
                held: &mut self.held,
                worn: &self.wardrobe.looks,
                did: &mut did,
                turned: false,
            };
            self.pads.play(&mut hands);
            if hands.turned {
                self.aim.pad(seconds);
            }
            for did in did {
                match did {
                    crate::keys::Did::Scores(down) if self.game.range.is_some() => {
                        if let Some(mut range) = self.others.range.range().filter(|_| down) {
                            range.toggle_list();
                        }
                    }
                    // There it is a page, which stays until one goes back.
                    crate::keys::Did::Scores(down) if self.game.hub() => {
                        if down {
                            self.act(Action::Scores, true, now);
                            self.listing = Some(f64::INFINITY);
                        }
                    }
                    // A key may hold it open as well.
                    crate::keys::Did::Scores(_) => self.hud.scores = self.held.is(Action::Scores),
                    crate::keys::Did::Act(act @ (Act::Up | Act::Down | Act::Take)) => {
                        if let Some(mut range) = self.others.range.range() {
                            range.step_list(match act {
                                Act::Up => -1,
                                Act::Down => 1,
                                _ => 0,
                            });
                        }
                    }
                    crate::keys::Did::Act(Act::Pause) => self.page(Page::Pause),
                    crate::keys::Did::Act(Act::Chat) => {
                        self.act(Action::Chat, true, now);
                        // Alone, or with the chat off, there is nobody to write to.
                        if self.hud.writing.is_some() {
                            self.keyboard.open(&mut self.ui, aim_ui::prelude::Id::global("chat"));
                        }
                    }
                    crate::keys::Did::Act(Act::Taunt) => {}
                    crate::keys::Did::Act(Act::Inspect) => {
                        self.act(Action::Inspect, true, now);
                        self.act(Action::Inspect, false, now);
                    }
                    // Nobody shoots anybody there.
                    crate::keys::Did::Act(Act::Nice) if self.game.hub() => _ = self.others.plaza.switch(),
                    crate::keys::Did::Act(what @ (Act::Gg | Act::Nice)) => {
                        if let Some(line) = &self.game.line {
                            line.chat(if what == Act::Gg { "Good game" } else { "Nice shot!" });
                        }
                    }
                    crate::keys::Did::Act(Act::Nth(n)) => {
                        use aim_ui::input::Code::{Digit1, Digit2, Digit3, Digit4};
                        let code = [Digit1, Digit2, Digit3, Digit4][usize::from(n - 1).min(3)];
                        let key = aim_ui::input::Key::Character(n.to_string());
                        self.meant(Event::Key(KeyPress { code, key, ..KeyPress::named(NamedKey::Enter) }), now);
                    }
                    crate::keys::Did::Act(Act::Enter) => {
                        let code = aim_ui::input::Code::Enter;
                        self.meant(Event::Key(KeyPress { code, ..KeyPress::named(NamedKey::Enter) }), now);
                    }
                    crate::keys::Did::Act(Act::Letter(does)) if self.game.hub() => {
                        let [ask, fight] = self.others.plaza.keys();
                        let code = if does == ig_pads::Does::Center { fight } else { ask };
                        self.meant(Event::Key(KeyPress { code, ..KeyPress::named(NamedKey::Enter) }), now);
                    }
                    // What a drill offers, and reporting who got us: [`Does::Center`] has nothing to do then.
                    crate::keys::Did::Act(Act::Letter(_)) => {
                        if self.game.range.is_some() {
                            if let Some(mut range) = self.others.range.range() {
                                range.restart();
                            }
                        } else if let Some(code) = report_key(&self.settings) {
                            self.meant(Event::Key(KeyPress { code, ..KeyPress::named(NamedKey::Enter) }), now);
                        }
                    }
                }
            }
        } else {
            for said in self.pads.moves().collect::<Vec<_>>() {
                if !self.keyboard.take(&mut self.ui, said) {
                    said.tell(&mut self.ui);
                }
            }
        }
        self.pads.typing(self.keyboard.is_open());
        // What is pressed: where the frame is, or the yellow slab.
        let presses = ig_pads::glyphs::yes(self.pads.family()).bit() | ig_pads::Button::X.bit();
        self.others.plaza.grips(self.pads.reading().is_some_and(|r| r.down & presses != 0));
        if let Some(line) = &mut self.game.line {
            line.aims(self.aim.kind());
            // Gyro turns the view, too: then nothing is said about the stick.
            if self.game.joined && self.pads.is_on() && !self.pads.setup().gyro {
                let now = self.pads.setup().stick;
                let (_, said) = match &mut self.stick {
                    Some(known) if known.0 == now => known,
                    known => known.insert((now, now.said().into())),
                };
                line.stick(said);
            }
        }
    }

    /// What the window heard up to then.
    fn until(&mut self, t: u64) {
        while self.heard.front().is_some_and(|h| h.0 <= t) {
            let Some((t, event)) = self.heard.pop_front() else { return };
            self.event_at(event, t);
        }
    }

    fn report(&mut self, report: Report, [left, up]: [f64; 2]) {
        // Nor does whoever writes turn round or shoot.
        if !self.plays() || self.hud.writing.is_some() {
            return;
        }
        match report.kind {
            Kind::Motion { dx, dy } => {
                // A mouse on a shaking table neither turns nor counts.
                if self.pads.is_on() && !self.pads.mouse(f64::from(dx).abs() + f64::from(dy).abs()) {
                    return;
                }
                self.aim.mouse(report.t as f64 / 1e9);
                self.pads.turned_otherwise();
                self.game.look(-f64::from(dx) * left, -f64::from(dy) * up);
            }
            Kind::Button { button, down } => {
                let button = match button {
                    aim_input::LEFT => MouseButton::Left,
                    aim_input::RIGHT => MouseButton::Right,
                    aim_input::MIDDLE => MouseButton::Middle,
                    n => MouseButton::Other(n + 1),
                };
                if down
                    && self.game.range.is_some()
                    && self.others.range.range().is_some_and(|mut r| r.press(Bind::Mouse(button)))
                {
                    return self.game.settle();
                }
                if down {
                    self.by_hand(report.t);
                }
                if let Some(action) = self.settings.keys.action(Bind::Mouse(button)) {
                    self.act(action, down, report.t);
                }
            }
            Kind::Wheel { .. } => _ = self.pads.other(),
            Kind::Place { .. } => {}
        }
    }

    /// Everything but the picture, for `dt` seconds.
    pub fn step(&mut self, dt: f64, now: u64) -> Result<(), String> {
        let playing = self.plays() && self.hud.writing.is_none();
        // Alone nobody waits for us: behind a page the match stands still, but not the choice of the next.
        let alone = self.front.is_none() && self.game.line.is_none() && self.game.vote.is_none();
        let stands = alone && self.menu.page != Page::Match;
        if stands {
            self.game.rest(now);
        } else {
            let held = &mut self.held;
            self.game.me.hold_to_hop = self.settings.hop;
            let (w, h) = self.presenter.size();
            let aspect = f64::from(w) / f64::from(h.max(1));
            self.game.sight = Sight { fov: self.settings.fov, calm: self.settings.calm, aspect };
            let (pads, stick) = (&mut self.pads, self.game.stick.clone());
            let (town, held_still) = (&self.town, self.game.hub() && self.others.plaza.holds());
            let mut walks = false;
            self.game.step_time(dt, now, &mut || {
                let sample = pads.took().map_or(u64::MAX, |s| u64::from_le_bytes(s.bytes()));
                stick.store(sample, std::sync::atomic::Ordering::Relaxed);
                let (input, way) = held.take_apart();
                walks |= playing && crate::town::walks(&input, way);
                if playing && !held_still { Input { way, ..input } } else { Input::default() }
            });
            if walks && held_still {
                town.plaza.walks();
            }
        }
        if let Some(why) = self.game.ended.take() {
            match self.front {
                Some(_) => self.still(),
                None => self.leave()?,
            }
            self.menu.trouble = Some(why);
        }
        self.grip();
        let zoom = playing && self.held.is(Action::Zoom);
        if std::mem::take(&mut self.game.swapped) {
            self.show.changed();
        }
        if std::mem::take(&mut self.game.cut) {
            // Another moment of the match: what hangs in the air is not of it.
            self.show.news(&self.game, &News::Map);
        }
        let filming = self.game.filming();
        self.show.obey(Taste::from(&self.settings));
        self.show.flight(self.game.flight());
        let mut later = Vec::new();
        for news in std::mem::take(&mut self.game.news) {
            if let News::Refused(why) = &news
                && self.front.is_some()
                && !self.promised()
            {
                self.menu.trouble = Some(why.clone());
                self.still();
            }
            if self.front.is_some() {
                continue;
            }
            if matches!(news, News::Map) {
                self.since = self.now;
                self.world.load(&self.gpu, &self.game.world.map);
                self.hang();
                if let Some(ears) = &mut self.ears {
                    ears.enter(Some(&self.game));
                }
            }
            match &news {
                News::Back(who) => self.show.back(&self.game, *who),
                News::Turned(by) => self.show.turned(*by),
                news => self.show.news(&self.game, news),
            }
            if let Some((at, way)) = self.world.life().and_then(|life| world::happened(life, &news)) {
                self.show.splash(at, way);
            }
            if !filming {
                self.feel(&news);
            }
            // A replay has its own signs and sounds, and nothing in it counts.
            if filming && matches!(news, News::Shot { .. } | News::Kill { .. }) {
                continue;
            }
            if let Some(ears) = &mut self.ears {
                ears.news(&news);
                // These come up when the announcer gets to them.
                if matches!(news, News::Medal(..) | News::Point) {
                    later.push(news);
                    continue;
                }
            }
            self.hud.news(&self.game, &news);
        }
        if self.front.is_none() && self.game.vote.is_some() {
            self.runs.hand_in(&self.game, &mut self.others.desk);
        }
        self.hear_range();
        self.hear_reel();
        if !self.dolls.films() {
            let canvas = Canvas { size: self.presenter.size(), calm: self.settings.calm, fine: self.settings.fine };
            let (shown, world) = ((&mut self.game, &self.show), (&mut self.world, &self.gpu));
            self.openings.step(shown, world, self.ears.as_mut(), canvas, dt as f32);
        }
        let canvas = Canvas { size: self.presenter.size(), calm: self.settings.calm, fine: self.settings.fine };
        let told = (&self.game, &self.show, self.pictured());
        self.dolls.alone(told, (&mut self.world, &self.gpu), canvas, dt as f32);
        if !later.is_empty() {
            self.signs = later;
        }
        self.wait_for_match()?;
        self.wait_for_others();
        self.be_there(f64::from(dt as f32), playing);
        self.hear_discord()?;
        let dt = dt as f32;
        self.ask_around(dt);
        // After what was said before it: a trade that was done is done.
        let lost = self.game.line.as_ref().is_none_or(|l| matches!(l.status, Status::Lost(_)));
        self.town.line(lost);
        if self.wardrobe.look(&mut self.others.desk) {
            self.wear();
        }
        if self.game.line.is_none() {
            let desk = &mut self.others.desk;
            let of = desk.me().signed_in().then(|| desk.get_within("/card?for=match", OUR_CARD));
            self.game.ours = of.and_then(|seen| seen.now);
        }
        if let Some(front) = &mut self.front {
            let (w, h) = self.presenter.size();
            let color = self.assets.body.head.skins.get(self.game.skin(Who::Me)).map_or([1.0; 3], |s| linear(s));
            let much = Much { calm: self.settings.calm, fine: self.settings.fine };
            front.step(&self.game.world, dt, w as f32 / h as f32, color, much);
            self.hear_on();
            return self.pages(now);
        }
        if stands {
            self.hear_on();
            return self.pages(now);
        }
        let (time, look) = (dt * self.game.pace() as f32, look(&self.settings));
        self.show.step_in((&self.game, self.town.drawn()), time, look, zoom);
        for cue in self.show.cues() {
            match (&mut self.ears, cue) {
                (Some(ears), Cue::Parting(kind)) => ears.parting(kind),
                (Some(ears), Cue::Burst) => ears.burst(),
                // (Those are of pages.)
                (_, Cue::Soon(_) | Cue::Opens(_) | Cue::Opened(_)) | (None, _) => {}
            }
        }
        let wears = |who| self.show.looks(&self.game, who);
        if self.hud.step(&self.game, wears, self.settings.begun, dt) && self.settings.begun < ENOUGH {
            self.settings.begun += 1;
            self.save_due = Some(self.now + 0.5);
        }
        let colors = self.hud.hill.colors(&self.game);
        if let Some(life) = self.world.life() {
            world::follow(life, &self.game, colors);
        }
        if self.hud.hill.here && !self.settings.stood {
            self.settings.stood = true;
            self.save_due = Some(self.now + 0.5);
        }
        self.asks.extend(self.hud.hill.heard.drain(..).map(|name| Ask::Sound(name, 0.0)));
        self.reports.step(&mut self.others.desk, dt, &mut self.asks);
        if let Some(from) = self.from {
            self.show.look_from(from);
        }
        if let Some(ears) = &mut self.ears {
            let view = self.show.scene().view;
            ears.step(&self.game, dt, (view.eye, view.yaw));
        }
        self.hear_on();
        self.pages(now)
    }

    /// At the Drive-in: who is where, and how all of it is drawn.
    fn be_there(&mut self, dt: f64, playing: bool) {
        if std::mem::take(&mut self.game.arrived) {
            self.town.arrive(&self.game, &self.settings);
        }
        if !self.game.hub() {
            return;
        }
        let (w, h) = self.presenter.size();
        let scale = f64::from(self.ui.scale());
        let clock = self.game.line.as_ref().map_or(0.0, Client::server_now);
        let fov = f64::from(self.show.fov()).to_degrees();
        let size = [f64::from(w) / scale, f64::from(h) / scale];
        let moment = Moment { dt, now: self.now, clock, fov, size, playing };
        self.town.step(&mut self.game, moment, &self.settings, self.ears.as_mut());
    }

    /// What is heard of a flight or a film.
    fn hear_reel(&mut self) {
        let heard = std::mem::take(&mut self.game.heard);
        let Some(ears) = &mut self.ears else { return };
        let small = |v: [f64; 3]| v.map(|v| v as f32);
        for heard in heard {
            match heard {
                Heard::Zoom(seconds) => ears.zoom(seconds),
                Heard::Begin(speed, fade) => ears.replay_begin(speed, fade),
                Heard::Title(within) => {
                    ears.replay_title();
                    ears.announce_play(within);
                }
                Heard::Shot { from, star, struck } => ears.replay_shot(small(from), star, struck.map(small)),
                Heard::Kill { by, at, headshot, star, chain, says } => {
                    ears.replay_kill(
                        small(at),
                        self.show.finisher(&self.game, by).id(),
                        headshot,
                        star,
                        chain as usize,
                        says,
                    );
                }
                Heard::End(fade) => ears.replay_end(fade),
            }
        }
    }

    /// The end of everything that is heard in a frame, on every page. What the announcer says comes up
    /// on the screen with his voice.
    fn hear_on(&mut self) {
        let Some(ears) = &mut self.ears else { return };
        ears.frame();
        if let Some(press) = self.media.as_mut().and_then(|keys| keys.step(ears)) {
            ears.press(press);
        }
        while let Some(word) = ears.banner() {
            let is = |news: &News| match news {
                News::Medal(medal, _) => medal.said() == word,
                _ => word == Word::MatchPoint,
            };
            if let Some(i) = self.signs.iter().position(is) {
                let news = self.signs.remove(i);
                self.hud.news(&self.game, &news);
            }
        }
    }

    /// What the other pages have to know, and what the server said to them.
    fn ask_around(&mut self, dt: f32) {
        self.hear_aside();
        let line = self.game.line.as_ref().or(self.aside.as_ref()).filter(|l| l.status == Status::Online);
        let (s, others) = (&self.settings, &mut self.others);
        others.now = Now {
            seconds: self.now,
            ahead: line.map_or(0.0, |l| l.server_now() - crate::others::clock()),
            calm: s.calm,
            fine: s.fine,
            online: line.is_some(),
            name: self.game.name(Who::Me),
        };
        let lobby = &mut others.lobby;
        (lobby.waiting, lobby.fallback, lobby.bots) = (self.menu.waiting, self.menu.fallback, s.bots as u32);
        (lobby.playing, lobby.over) = (self.front.is_none(), self.game.vote.is_some());
        if lobby.trouble != self.menu.trouble {
            lobby.trouble.clone_from(&self.menu.trouble);
        }
        if lobby.map != s.map {
            lobby.map.clone_from(&s.map);
        }
        if let Some(message) = self.runs.hear(&mut self.others.desk) {
            self.others.heard(&message, &mut self.asks);
        }
        for message in std::mem::take(&mut self.game.said) {
            self.others.heard(&message, &mut self.asks);
            if message["type"] == "ranked-result" && self.game.watch.is_some() {
                // Nothing comes after it there.
                let who = message["winnerName"].as_str().unwrap_or_default();
                self.others.tell(if who.is_empty() { "The match is over".into() } else { format!("{who} won") });
                self.asks.push(Ask::Leave);
            }
            #[cfg(feature = "career")]
            if message.get("type").is_some_and(|t| t == "ranked-result")
                && self.game.ranked
                && self.game.watch.is_none()
            {
                let ended = self.after.ranked((&self.game, &self.show), &message);
                self.others.heard(&ended, &mut self.asks);
                self.page(Page::Results);
            }
        }
        #[cfg(feature = "career")]
        {
            let clock = crate::others::clock() + self.others.now.ahead;
            let starts = clock + self.game.countdown() * 1000.0;
            if let Some(message) = self.after.look((&self.game, &self.show), clock, starts, self.others.now.online) {
                self.others.heard(&message, &mut self.asks);
                // Out of the settings, too: what came of it is gone when the next one begins. Only somebody
                // who is signing in gets to the end of that.
                match message["type"].as_str() {
                    Some("match-ended") if self.menu.page != Page::Account => self.page(Page::Results),
                    Some("match-next") => self.between = true,
                    _ => {}
                }
            }
        }
        self.others.step(dt, &mut self.asks);
    }

    /// A page with a picture of its own lies over everything.
    fn covered(&self) -> bool {
        let through = matches!(self.menu.page, Page::Home | Page::Match | Page::Pause | Page::Plaza | Page::Machine);
        self.front.is_some() && !through || self.pictured() && self.game.covered()
    }

    /// The pictures of the replays are to be seen, if there are any.
    fn pictured(&self) -> bool {
        self.front.is_none() && self.menu.page == Page::Match && !self.bare
    }

    /// The player's colours, and the size of what stands on the picture, which pages over it do not take.
    fn fit(&mut self) {
        let robot = crate::themed::robot(&self.game);
        self.colors.follow(&self.settings, robot);
        if self.menu.page != Page::Settings {
            self.menu.voices.clear();
        } else if self.menu.voices.is_empty() {
            self.menu.voices = self.ears.as_ref().map(Ears::voices).unwrap_or_default();
            self.menu.robot = format!("#{robot:06x}");
        }
        let (w, h) = self.presenter.size();
        let alone = self.menu.page == Page::Match && self.front.is_none();
        let scale = kit::scale(w, h) * if alone { self.settings.hud.size as f32 } else { 1.0 };
        if (self.ui.scale() - scale).abs() > 1e-4 {
            self.ui.set_window(w, h, scale);
        }
    }

    fn pages(&mut self, now: u64) -> Result<(), String> {
        self.fit();
        let seconds = now.saturating_sub(self.begun) as f64 / 1e9;
        self.now = seconds;
        let street = self.live.picture();
        if self.menu.street != street {
            self.menu.street = street;
            self.ui.invalidate();
        }
        let mut built = false;
        loop {
            self.pictures.deliver(&mut self.ui, self.complete);
            let Stage {
                ui,
                hud,
                reports,
                menu,
                others,
                settings,
                game,
                asks,
                front,
                bare,
                show,
                dpr,
                discord,
                ship,
                ears,
                pads,
                keyboard,
                ..
            } = self;
            let mut song = None;
            let points = menu.page == Page::Plaza && others.plaza.points();
            let quiet = !matches!(menu.page, Page::Match | Page::Plaza) || points;
            if front.is_none() || menu.page == Page::Home {
                ui.invalidate();
            }
            if menu.name.as_deref() != others.desk.me().name() {
                menu.name = others.desk.me().name().map(Into::into);
            }
            if let Some(ears) = ears {
                menu.song = ears.song();
            }
            if front.is_none() && menu.page == Page::Pause {
                let open = !game.ranked && game.mode() != Mode::Duel && !game.hub();
                let room = game.line.as_ref().and_then(Client::room).filter(|_| open);
                menu.stop.link = room.map(|room| (room.to_owned(), invitation(&settings.server, room)));
                menu.stop.ranked = game.ranked;
                menu.stop.waiting = game.waiting().then(|| game.practising());
                menu.stop.hub = game.hub();
                menu.stop.full = game.hub() && others.plaza.full();
                menu.stop.list = game.range.as_ref().and_then(|_| {
                    let weekly = others.range.range()?.week().is_some();
                    Some(if weekly { "Leaderboard" } else { crate::menu::DRILLS })
                });
            }
            // A page may be built more than once in a frame. What it asked for the first time counts.
            ui.frame(seconds, |ui| {
                built = true;
                if *bare {
                    return;
                }
                if front.is_none() && !matches!(menu.page, Page::Settings | Page::Results) {
                    let report = Reports::whom(game).and_then(|_| report_key(settings));
                    let (view, reporting, paused) = (show.scene().view, reports.open(), menu.page == Page::Pause);
                    if paused && !game.waiting() && crate::menu::beside(ui) {
                        asks.push(Ask::Resume);
                    }
                    // The crosshair grows with the rest.
                    let dpr = *dpr * settings.hud.size as f32;
                    let seen = Seen { settings, view, quiet, paused, dpr, report, reporting };
                    if game.hub() {
                        others.plaza.names(ui);
                    }
                    hud.view(ui, game, &seen, asks);
                    if !quiet && game.vote.is_none() {
                        show.plate(ui);
                    }
                    if let Some(who) = hud.accused.take() {
                        reports.ask(who, game);
                    }
                    if !quiet && !hud.scores && game.vote.is_none() {
                        reports.view(ui);
                    }
                }
                others.lobby.rooms = game.rooms.take();
                if !others.has(menu.page) {
                    menu.view(ui, others.lobby.rooms.as_deref(), settings, Some(&mut *pads), ship.state(), asks);
                }
                if game.hub() && menu.page == Page::Pause {
                    others.people(ui, asks);
                    if let (Some(id), Some(line)) = (others.plaza.reported(), &game.line)
                        && let Some(id) = line.profiles.keys().find(|p| p.as_str() == id)
                    {
                        reports.ask(Who::Peer(*id), game);
                    }
                }
                if front.is_none() && menu.page == Page::Pause {
                    reports.question(ui, &mut others.desk);
                }
                others.view(menu.page, ui, asks);
                if let Some(words) = pads.words() {
                    ig_pads::signs::say(ui, words);
                }
                if let Some(field) = keyboard.field() {
                    let text = ui.written_in(field);
                    keyboard.view(ui, &text);
                }
                crate::dolls::words(ui, &others.dolls);
                ig_pads::place::show(ui, quiet && menu.page != Page::Home);
                if menu.page == Page::Home {
                    menu.press = menu.press.or(crate::menu::ship_news(ui, ship.state()));
                }
                if let Some(now) = &menu.song {
                    let plays = !game.waiting() && !game.filming() && game.vote.is_none();
                    song = crate::song::view(ui, menu.page, now, plays, settings.calm).or(song);
                }
                if let Some(discord) = discord {
                    discord.view(ui, menu.page, seconds, settings.calm);
                }
                game.rooms = others.lobby.rooms.take();
            });
            if let (Some(press), Some(ears)) = (song, ears) {
                ears.press(press);
            }
            self.pictures.collect(&mut self.ui);
            self.portraits.want(self.pictures.to_draw());
            if self.complete {
                self.portraits.finish(&mut self.world, &self.gpu);
            } else {
                let aims = self.front.is_none() && self.menu.page == Page::Match && self.game.alive();
                // (Nobody aims past the scoreboard, and it is all heads.)
                let may = !aims || self.game.hub() || self.hud.scores;
                self.portraits.step(&mut self.world, &self.gpu, may);
            }
            let mut news = false;
            for (name, drawn) in self.portraits.done() {
                self.pictures.drawn(&mut self.ui, &name, drawn);
                news = true;
            }
            if !self.complete || !(news || self.pictures.waiting()) {
                break;
            }
        }
        let dt = (seconds - std::mem::replace(&mut self.built, seconds)).clamp(0.0, 0.1) as f32;
        let much = Much { calm: self.settings.calm, fine: self.settings.fine };
        self.dolls.step(&self.others.dolls, dt, much);
        if self.opens && !self.dolls.films() {
            self.world.rest_intro();
        }
        self.opens = self.dolls.films();
        for cue in self.dolls.cues() {
            let Some(ears) = &mut self.ears else { continue };
            match cue {
                Cue::Parting(kind) => ears.parting(kind),
                Cue::Burst => {}
                Cue::Soon(own) => own.load(ears),
                Cue::Opens(own) => own.begin(ears),
                Cue::Opened(fade) => ears.intro_end(fade),
            }
        }
        if self.ui.output.cursor != self.cursor {
            self.cursor = self.ui.output.cursor;
            self.wishes.push(Wish::Cursor(self.cursor));
        }
        for ask in std::mem::take(&mut self.asks) {
            self.obey(ask)?;
        }
        if built {
            self.live.hide();
        }
        for want in std::mem::take(&mut self.menu.wants) {
            self.try_out(want);
        }
        self.street(dt);
        if let Some(press) = self.menu.press.take() {
            self.ship.press(press);
            self.ui.invalidate();
        }
        if self.save_due.is_some_and(|due| seconds >= due) {
            self.save();
        }
        self.tell_discord();
        Ok(())
    }

    /// As if the server had said it.
    pub fn told(&mut self, message: &serde_json::Value) {
        self.others.heard(message, &mut self.asks);
    }

    pub fn obey(&mut self, ask: Ask) -> Result<(), String> {
        match ask {
            Ask::Online(mode) => self.online(mode)?,
            Ask::Join(room) => self.want(Want::This(room))?,
            Ask::Duel(room) => self.duel(room)?,
            Ask::Watch(room) => self.want(Want::Watch(room))?,
            Ask::Create { map, mode, public, capacity, bots } => {
                self.want(Want::Ours { map, mode, public, capacity, bots })?;
            }
            Ask::Bots(mode) => self.with_bots(mode)?,
            Ask::Practise => {
                self.game.practise();
                self.page(Page::Match);
            }
            Ask::Resume => self.resume()?,
            Ask::Leave => {
                if !self.keeps_word() {
                    self.leave()?;
                }
            }
            Ask::Open(Page::Plaza) => self.drive_in()?,
            Ask::Open(page) => self.open(page),
            Ask::Back => {
                let page = self.menu.trail.pop().unwrap_or(Page::Home);
                // Nothing more comes of a ranked match, and the line it was played on is not ours now.
                if page == Page::Results && self.game.ranked && self.somebody_else() {
                    self.leave()?;
                } else {
                    self.page(page);
                }
            }
            Ask::Player(name) => {
                self.others.player(&name);
                self.open(Page::Player);
            }
            Ask::Trade(name) => {
                self.others.trade(&name);
                self.open(Page::Trades);
            }
            Ask::Feedback => self.others.feedback(),
            Ask::Sound(name, detail) => {
                if let Some(ears) = &mut self.ears {
                    ears.page(name, detail);
                }
            }
            Ask::Say(message) => {
                if self.game.line.is_none() && message["type"] == "vote" {
                    self.game.want(message["mapId"].as_str().unwrap_or_default());
                } else if let Some(line) = self.game.line.as_ref().or(self.aside.as_ref()) {
                    line.say(message);
                }
            }
            Ask::Loadout => {
                // (The one beside a match with bots is played on next.)
                if let Some(line) = self.game.line.as_mut().or(self.aside.as_mut()) {
                    line.dressed();
                }
            }
            Ask::Tell(words) => self.others.tell(words),
            Ask::Earned { words, coins } => self.others.tell_earned(words, coins),
            Ask::Copy(words) => _ = self.ui.clipboard.set(words),
            Ask::Browse(url) => {
                // A page may have it from the server, and the server from anybody.
                if url
                    .strip_prefix(self.others.desk.site())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                {
                    self.wishes.push(Wish::Browse(url));
                }
            }
            Ask::Quit => self.wishes.push(Wish::Quit),
            Ask::Changed => {
                self.pads.set(&self.settings.pad);
                self.settings = std::mem::take(&mut self.settings).checked();
                if let Some(line) = &mut self.game.line {
                    line.crosshair(self.settings.crosshair.code());
                }
                if self.game.hub() {
                    self.town.keys(&self.settings);
                }
                self.others.range.settings(range_keys(&self.settings), self.settings.sensitivity);
                let quality = quality(&self.settings);
                if !self.world.change(&self.gpu, quality) {
                    self.renew(quality);
                }
                if self.front.is_none() && self.settings.automatic() != self.sharp.is_some() {
                    self.look_after(true);
                }
                self.shine();
                self.presenter.set_policy(self.settings.policy(self.refresh));
                self.presenter.set_ceiling(self.front.is_some().then_some(self.refresh));
                self.ui.set_reduced_motion(self.settings.calm);
                if let Some(ears) = &mut self.ears {
                    ears.settings(&self.settings);
                }
                self.wishes.push(Wish::Fullscreen(self.settings.fullscreen));
                // A slider that is being pulled is not written down sixty times a second.
                self.save_due = Some(self.now + 0.5);
            }
        }
        self.ui.invalidate();
        Ok(())
    }

    /// Writes the settings down, on a thread of its own: a disk may take longer than a frame.
    fn save(&mut self) {
        let Some(file) = self.file.clone() else {
            self.save_due = None;
            return;
        };
        // Two at once would write over each other.
        if self.saving.as_ref().is_some_and(|s| !s.is_finished()) {
            return;
        }
        self.save_due = None;
        if let Some(ears) = &self.ears {
            self.settings.sound.heard = ears.heard();
        }
        let settings = self.settings.clone();
        self.saving = Some(std::thread::spawn(move || {
            if let Err(e) = settings.save(&file) {
                eprintln!("The settings could not be saved: {e}");
            }
        }));
    }

    /// The program ends: what is not written down yet is, and the server hears that we go.
    pub fn close(&mut self) {
        if let Some(saving) = self.saving.take() {
            let _ = saving.join();
        }
        self.save();
        if let Some(saving) = self.saving.take() {
            let _ = saving.join();
        }
        if let Some(line) = self.game.line.take() {
            line.close();
        }
        // A weekly run that was just finished gets a moment to arrive. It is on the disk as well, and an answer
        // the next start hears is as good.
        let until = Instant::now() + Duration::from_secs(2);
        self.others.step(0.0, &mut Vec::new());
        while self.others.range.is_arriving() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
            self.others.now.seconds += 0.005;
            self.others.step(0.0, &mut Vec::new());
        }
        self.others.finish();
        self.renewal.finish();
    }

    /// Waits until it is the next frame's turn. Whatever is heard during the wait still counts for
    /// that frame, so the keys are read after this, and the mouse last of all.
    pub fn wait(&mut self) -> Result<Option<Frame>, String> {
        self.presenter.begin().map_err(|e| e.to_string())
    }

    /// One frame, after its [`Stage::wait`]. False when there is nothing to draw on just now.
    pub fn frame(&mut self, frame: Option<Frame>) -> Result<bool, String> {
        let now = now_ns();
        let since = now.saturating_sub(self.last) as f64 / 1e9;
        let dt = since.min(0.1);
        self.last = now;
        self.renewed();
        self.times.interval.record((dt * 1e9) as u64);
        // How fast a window behind others is drawn, or the picture behind a vote, says nothing of the match.
        let plays =
            frame.is_some() && self.focused && self.holding && matches!(self.menu.page, Page::Match | Page::Plaza);
        if !plays {
            self.sharp.iter_mut().for_each(Sharp::pause);
        } else {
            let most = match self.settings.policy(self.refresh) {
                Policy::VSync { refresh } => Some(refresh),
                other => other.cap(),
            };
            let limit = most.map_or(0.0, |fps| 1e3 / fps);
            if self.sharp.as_mut().is_some_and(|s| s.frame(since * 1e3, limit)) {
                self.shine();
            }
        }
        self.read_mouse(now);
        self.read_pads(now);
        self.reading.record(now_ns() - now);
        self.step(dt, now)?;
        self.parts[0].record(now_ns() - now);
        let Some(frame) = frame else { return Ok(false) };
        self.draw(frame);
        Ok(true)
    }

    pub fn draw(&mut self, frame: Frame) {
        let (started, begun) = (frame.started, now_ns());
        let gpu = &self.gpu;
        let mut over = self.front.is_none().then(|| self.show.scene());
        // Alone the match stands still meanwhile, but what one sees of it is a setting.
        if let Some(over) = over.as_mut().filter(|_| self.game.line.is_none() && self.game.alive()) {
            over.view.fov = self.live.fov();
        }
        if let Some((to, size, scene)) = self.live.scene(gpu, &mut self.paint, self.presenter.format(), over) {
            self.world.beside(gpu, to, size, &scene);
        }
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let covered = self.covered();
        match self.others.range.range().filter(|_| self.game.range.is_some()) {
            Some(range) => {
                let eye = self.show.scene().view.eye.map(f64::from);
                self.boards.see(gpu, &mut self.world.boards, &range, eye, self.game.me.pos);
            }
            None => self.boards.clear(gpu, &mut self.world.boards),
        }
        if !covered {
            if self.town.drawn().is_some() {
                self.town.show(gpu, &mut self.world, &self.game, &self.show);
            }
            let row = self.dolls.row(&self.game.world.map.head.id).filter(|_| self.front.is_none());
            if self.game.vote.is_some() && self.front.is_none() {
                self.world.expect_row(gpu);
            }
            let here = self.world.line_up(gpu, row.map(RowShow::row), self.now as f32);
            if let Some(row) = row.filter(|_| here) {
                row.dressed();
            }
            let moments = self.front.as_ref().map_or_else(|| self.show.moments(), Front::moments);
            self.world.moments.tell(gpu, moments);
            let scene = self.front.as_ref().map_or_else(|| self.show.scene(), Front::scene);
            // (Under the row lies the map, and nothing of the match that was.)
            let aspect = frame.size.0 as f32 / frame.size.1.max(1) as f32;
            let stands = row.filter(|r| r.row().seen).map(|r| r.scene(aspect, scene.time));
            let scene = stands.unwrap_or(scene);
            let opening = self.game.opening().map(|o| o.1 as f32);
            let opens =
                opening.is_some_and(|t| self.world.draw_intro(gpu, &mut encoder, &frame.encoded, frame.size, t));
            if !opens {
                self.world.draw(gpu, &mut encoder, &frame.encoded, frame.size, &scene, self.timer.as_ref());
            }
        }
        self.paint.prepare(&gpu.device, &gpu.queue, &mut encoder, &mut self.ui);
        let (paint, black) = (&self.paint, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
        let pages = |encoder: &mut wgpu::CommandEncoder, load, draw: &dyn Fn(&mut wgpu::RenderPass)| {
            draw(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pages"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.encoded,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            }));
        };
        let load = if covered { black } else { wgpu::LoadOp::Load };
        if !self.dolls.any() {
            pages(&mut encoder, load, &|pass| paint.render(pass));
            self.dressed = true;
        } else {
            // What the page lies in front of, then whoever stands there, then the page.
            debug_assert!(paint.is_split(), "{:?} covers whoever stands on it: `room_behind`", self.menu.page);
            pages(&mut encoder, load, &|pass| paint.render_behind(pass));
            let scale = self.ui.scale();
            self.dressed = self.dolls.draw(&mut self.world, gpu, &mut encoder, &frame.encoded, frame.size, scale);
            pages(&mut encoder, wgpu::LoadOp::Load, &|pass| paint.render_before(pass));
        }
        if let Some(timer) = &self.timer {
            timer.resolve(&mut encoder);
        }
        let commands = encoder.finish();
        let written = now_ns();
        let submitted = self.presenter.finish(frame, commands);
        self.parts[1].record(written - begun);
        self.parts[2].record(submitted - written);
        if let Some(timer) = &mut self.timer {
            let times = &mut self.times;
            timer.collect(Given { submitted, report: None }, |seen| times.see(seen));
        }
        self.times.cpu.record(submitted - started);
    }

    pub fn policy(&mut self, policy: Policy) {
        self.presenter.set_policy(policy);
        self.presenter.set_ceiling(None);
    }
}
