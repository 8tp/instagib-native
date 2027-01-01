//! `instagib --shot out.png`: a picture of a match without a window, for looking at our own work
//! and for comparing it with the web game's. And `--bench`, which counts instead of looking.

use std::path::Path;
use std::sync::Arc;

use aim_gpu::{Gpu, Policy, Presenter};
use ig_audio::Bank;
use ig_net::message::Mode;
use ig_pack::Pack;
use ig_render::{Assets, View};

use crate::bots::Stand;
use crate::create::Place;
use crate::ears::Ears;
use crate::menu::Page;
use crate::options::Tab;
use crate::play::Who;
use crate::settings::Settings;
use crate::stage::Stage;
use crate::world::read;

pub struct Shot {
    pub settings: Settings,
    pub size: (u32, u32),
    /// Where from; else through our own eyes.
    pub from: Option<View>,
    /// How long the match runs before.
    pub seconds: f64,
    pub bots: usize,
    /// Shoots this long before the picture.
    pub fired: Option<f64>,
    /// A bot got us this many seconds before the picture.
    pub killed: Option<f64>,
    /// We began to look the gun over so many seconds before.
    pub inspected: Option<f64>,
    /// Where we stand and look: feet, yaw, pitch.
    pub stand: Option<[f64; 5]>,
    /// A player in front of us, this far.
    pub model: Option<f64>,
    /// With what stands on the picture.
    pub hud: bool,
    pub page: Page,
    pub tab: Tab,
    pub place: Place,
    /// Of a match that is over: the choice of the next map.
    pub over: bool,
    pub scores: bool,
}

pub fn assets() -> Result<Assets, String> {
    let fail = |e: ig_pack::PackError| format!("The game's files are damaged: {e}");
    let assets = Assets {
        env: Pack::read(&read("env.pack")?).map_err(fail)?,
        body: Pack::read(&read("character.pack")?).map_err(fail)?,
        gun: Pack::read(&read("railgun.pack")?).map_err(fail)?,
    };
    assets.env.check().and(assets.body.check()).and(assets.gun.check()).map_err(fail)?;
    Ok(assets)
}

pub fn sounds() -> Result<Bank, String> {
    // The one with the recordings is not in the repository, only in what players download.
    let sounds = read("recorded.pack").or_else(|_| read("sounds.pack"))?;
    Bank::read(&Pack::read(&sounds).map_err(|e| e.to_string())?)
}

/// Opens the speakers. Without any, or without the recordings, the game is silent and no more.
pub fn ears(settings: &Settings) -> Result<(ig_audio::Audio, Ears), String> {
    let (audio, speaker) = ig_audio::open(Arc::new(sounds()?), None).map_err(|e| e.to_string())?;
    Ok((audio, Ears::new(speaker, settings)))
}

/// A stage that no window shows.
pub fn stage(settings: Settings, size: (u32, u32)) -> Result<(Stage, aim_input::Sender), String> {
    let gpu = Gpu::headless().map_err(|e| e.to_string())?;
    let presenter = Presenter::offscreen(&gpu, size, Policy::Uncapped { cap: None });
    let (sender, mouse) = aim_input::queue();
    let mut stage = Stage::new(gpu, presenter, assets()?, settings, mouse, (60.0, 5), None)?;
    stage.policy(Policy::Uncapped { cap: None });
    Ok((stage, sender))
}

pub fn take(shot: &Shot, to: &Path) -> Result<(), String> {
    let (mut stage, _mouse) = stage(shot.settings.clone(), shot.size)?;
    stage.complete = true;
    (stage.menu.tab, stage.menu.create.place) = (shot.tab, shot.place);
    if matches!(shot.page, Page::Match | Page::Pause) {
        stage.with_bots(Mode::Ffa)?;
        stage.game.solo.iter_mut().for_each(|s| s.only(shot.bots));
    }
    stage.page(shot.page);
    stage.hud.scores = shot.scores;
    if shot.over {
        stage.game.over(Who::Me);
    }
    if let Some([x, y, z, yaw, pitch]) = shot.stand {
        stage.game.put([x, y, z]);
        (stage.game.me.yaw, stage.game.me.pitch) = (yaw, pitch);
    }
    stage.bare = !shot.hud;
    stage.from = shot.from;

    let dt = 1.0 / 120.0;
    let frames = (shot.seconds / dt) as u64;
    let fire_at = shot.fired.map(|s| frames.saturating_sub((s / dt) as u64));
    let killed_at = shot.killed.map(|s| frames.saturating_sub((s / dt) as u64));
    let inspected_at = shot.inspected.map(|s| frames.saturating_sub((s / dt) as u64));
    let start = aim_rt::clock::now_ns();
    // Nobody can shoot us out of our own picture.
    stage.game.spared = !shot.hud || shot.fired.or(shot.inspected).is_some();
    let frames = frames.max(2);
    for i in 0..frames {
        stage.step(dt, start + (i as f64 * dt * 1e9) as u64)?;
        if let Some(far) = shot.model {
            let game = &mut stage.game;
            let free = |yaw: f64| {
                let wall = ig_sim::nearest_wall(game.me.eye(), ig_sim::view_dir(yaw, 0.0), &game.world.walls);
                wall.map_or(100.0, |w| w.0)
            };
            if i == 0 && shot.stand.is_none() {
                let all = (0..32).map(|k| f64::from(k) * std::f64::consts::TAU / 32.0);
                game.me.yaw = all.max_by(|a, b| free(*a).total_cmp(&free(*b))).unwrap_or(0.0);
            }
            let dir = ig_sim::view_dir(game.me.yaw, 0.0);
            let (feet, yaw) = (game.me.pos, game.me.yaw);
            if let Some(solo) = game.solo.as_mut().filter(|s| !s.squad.bots.is_empty()) {
                solo.put(
                    0,
                    Stand { feet: std::array::from_fn(|k| feet[k] + dir[k] * far), yaw: yaw + 2.6, pitch: 0.0 },
                );
            }
        }
        if Some(i) == fire_at {
            stage.game.fire();
        }
        if Some(i) == inspected_at {
            stage.inspect();
        }
        if Some(i) == killed_at {
            stage.game.fall_to(Who::Bot(0));
        }
        // Water and doors move only in pictures: a wave takes this long to settle.
        if frames - i < (3.0 / dt) as u64 && i % 2 == 0 {
            let frame = stage.presenter.begin().map_err(|e| e.to_string())?.ok_or("no picture to draw on")?;
            stage.draw(frame);
        }
    }
    let frame = stage.presenter.begin().map_err(|e| e.to_string())?.ok_or("no picture to draw on")?;
    stage.draw(frame);
    stage.gpu.check().map_err(|e| e.to_string())?;
    let target = stage.presenter.offscreen_target().ok_or("no picture")?;
    target.save_png(&stage.gpu, to).map_err(|e| e.to_string())
}

/// What `--bench` measures, and with what.
pub struct Bench {
    pub settings: Settings,
    pub size: (u32, u32),
    pub seconds: f64,
    /// Reports of the mouse in a second.
    pub mouse_hz: f64,
    /// Frames in a second at most.
    pub cap: Option<f64>,
}

/// Plays with bots in real time. A mouse that is none sweeps to and fro and clicks whenever the gun
/// is ready, on a thread of its own as a real one would. Says what a frame costs, how long a report
/// waits, and whether every count and every click arrived where they belong.
pub fn bench(b: Bench) -> Result<String, String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let (mut stage, sender) = stage(b.settings, b.size)?;
    stage.policy(Policy::Uncapped { cap: b.cap });
    let asked = aim_rt::clock::now_ns();
    // As the window has it, or a system that saves power would be what is measured.
    aim_rt::thread::prepare_process();
    aim_rt::thread::prioritize(aim_rt::thread::Role::Game);
    stage.with_bots(Mode::Ffa)?;
    // Whoever is dead does not turn.
    stage.game.spared = true;
    // The third frame is waited for until the first is through the graphics card.
    for _ in 0..3 {
        let frame = stage.wait()?;
        stage.frame(frame)?;
    }
    let begun = aim_rt::clock::now_ns();
    let entered = (begun - asked) as f64 / 1e6;
    stage.measure();
    let stop = Arc::new(AtomicBool::new(false));
    // Where the mouse was at each press, in counts.
    let (tell, pressed) = std::sync::mpsc::channel::<f64>();
    let every = ig_sim::constants::RAIL_COOLDOWN + 0.1;
    let hand = move |t: f64| aim_input::synthetic::Hand {
        // Up to 24,000 counts a second, a hard flick at 1600 dpi.
        x: 6000.0 * (t * 4.0).sin(),
        y: 300.0 * (t * 9.0).sin(),
        buttons: u8::from(t > 4.0 && t % every < 0.06),
    };
    let script = aim_input::synthetic::Script { rate_hz: b.mouse_hz.max(1.0), jitter: 0.5, seed: 3, hand };
    let mut at = 0.0;
    let reports = script.reports().inspect(move |r| match r.kind {
        aim_input::Kind::Motion { dx, .. } => at += f64::from(dx),
        // Fails only when nobody counts any more.
        aim_input::Kind::Button { down: true, .. } => drop(tell.send(at)),
        _ => {}
    });
    let from = stage.game.me.yaw;
    let player = aim_input::synthetic::play(reports, sender, begun, stop.clone());

    let (mut warm, mut late) = (false, 0.0_f64);
    let (mut delay, mut shots) = (Vec::new(), Vec::new());
    let mut said = stage.mouse.as_ref().map(|m| *m.stats().live());
    let seconds = || (aim_rt::clock::now_ns() - begun) as f64 / 1e9;
    while seconds() < b.seconds + 4.0 {
        if !warm && seconds() > 4.0 {
            warm = true;
            stage.times.clear();
            stage.reading.clear();
            stage.parts.iter_mut().for_each(aim_rt::histogram::Histogram::clear);
        }
        let frame = stage.wait()?;
        stage.frame(frame)?;
        stage.gpu.check().map_err(|e| e.to_string())?;
        if let Some((yaw, left)) = stage.game.shot.take() {
            shots.push(yaw - from);
            late = late.max((left - yaw).abs());
        }
        let live = stage.mouse.as_ref().map(|m| *m.stats().live());
        if live != said {
            said = live;
            delay.extend(live.filter(|_| warm));
        }
    }
    stop.store(true, Ordering::Relaxed);
    player.join().map_err(|_| "the mouse's thread broke")?;
    stage.read_mouse(aim_rt::clock::now_ns());
    let mouse = stage.mouse.as_ref().ok_or("no mouse")?;

    let turn = stage.settings.turn();
    let sent = mouse.stats().turned()[0];
    let turned = (from - stage.game.me.yaw) / turn;
    let clicks: Vec<f64> = pressed.try_iter().collect();
    let off = clicks.iter().zip(&shots).map(|(x, yaw)| (yaw + x * turn).abs().to_degrees()).fold(0.0, f64::max);

    let t = &stage.times;
    let ms = |h: &aim_rt::histogram::Histogram, q: f64| h.quantile(q) as f64 / 1e6;
    let frames = t.interval.count();
    let fps = frames as f64 / b.seconds;
    let mut words = format!(
        "{}x{}, {frames} frames, {fps:.0} a second, {entered:.0} ms from the click into the match",
        b.size.0, b.size.1
    );
    for (name, h) in [
        ("whole frame", &t.interval),
        ("processor", &t.cpu),
        ("  the match", &stage.parts[0]),
        ("  writing it down", &stage.parts[1]),
        ("  handing it over", &stage.parts[2]),
        ("graphics card", &t.gpu),
        ("mouse, controller", &stage.reading),
    ] {
        // Not every graphics card says how long it took.
        words += &match h.count() {
            0 => format!("\n{name:18} not known"),
            _ => format!("\n{name:18} {:7.3} ms, 1 of 100 {:7.3} ms", ms(h, 0.5), ms(h, 0.99)),
        };
    }
    let middle = |f: fn(&aim_input::LiveStats) -> u64| {
        let mut all: Vec<u64> = delay.iter().map(f).collect();
        all.sort_unstable();
        all.get(all.len() / 2).copied().unwrap_or(0) as f64 / 1e6
    };
    let rate = mouse.stats().rate().map_or("unknown".into(), |r| format!("{} Hz", r.hz));
    words += &format!(
        "\nthe mouse: {rate}, {:.0} reports a second\n\
         a report waits      {:7.3} ms, 1 of 100 {:7.3} ms\n\
         counts: {sent:.0} from the mouse, {turned:.3} turned, {} reports joined\n\
         {} clicks, {} shots, at most {off:.6} degrees beside where the mouse was; by the frame's end {:.2}",
        middle(|s| s.reports_per_s.into()) * 1e6,
        middle(|s| s.delay_p50),
        middle(|s| s.delay_p99),
        mouse.stats().live().coalesced,
        clicks.len(),
        shots.len(),
        late.to_degrees(),
    );
    Ok(words)
}
