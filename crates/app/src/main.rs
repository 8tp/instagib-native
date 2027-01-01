// Without a black window of text behind the game.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use ig_render::View;
use instagib::create::Place;
use instagib::link::Link;
use instagib::menu::Page;
use instagib::options::Tab;
use instagib::picture::{Bench, Shot, bench, take};
use instagib::settings::{Settings, file};
use instagib::ship::{self, Ship};
use instagib::walk::{change, walk};
use instagib::window::{Launch, Start, run};
use instagib::{discord, schemes};

const HELP: &str = "\
instagib                       play
  --bots                       at once, against bots
  --online                     at once, against people
  --link LINK                  where a link leads, as instagib://join/KJ4PX. Nothing behind it is read
  --server URL                 wss://instagib.win/ws/instagib
  --map ID                     causeway, reactor, lounge, nuketown, derrick, containeryard, library,
                               deepend, backrooms, or without matches training, plaza
  --window                     not over the whole screen
  --low                        the plain picture, for a slow machine
  --discord PIPE               a stand-in for Discord: docs/PRESENCE.md
  --hidden SECONDS             run in a window nobody sees, without the mouse
    --lose SECONDS             and throw the graphics card away after so long
  --bench SECONDS              play by itself without a window, and say what a frame costs
    --mouse-hz N               with a mouse that reports so often, 1000
    --cap N                    at most N frames a second
  --size WxH                   for --bench and --shot, 1920x1080

  --walk FILE                  go through the pages without a window, step by step as the file says,
                               and take pictures: see crates/app/src/walk.rs
  --shot FILE                  save a picture instead of opening a window
    --page PAGE                home, create, bots, open, match, pause, vote,
                               or settings, crosshair, video, hud, sound, discord, about
    --scores                   with the scoreboard
    --from x,y,z,yaw,pitch     from there, else through our own eyes
    --stand x,y,z,yaw,pitch    where we are
    --set JSON                 some of the settings, as they are in their file; for --bench, too
    --fov DEGREES              up and down, 90
    --seconds S                how long the match runs before, 0.5
    --count N                  bots in it
    --model M                  a player M metres in front of us
    --fired S                  we shot S seconds before
    --killed S                 a bot shot us S seconds before
    --inspected S              we began to look our gun over S seconds before";

fn numbers<const N: usize>(text: &str) -> Result<[f64; N], String> {
    let list: Result<Vec<f64>, _> = text.split(',').map(|v| v.trim().parse::<f64>()).collect();
    list.ok().and_then(|l| l.try_into().ok()).ok_or(format!("{text}: {N} numbers with commas between"))
}

fn play() -> Result<(), String> {
    let file = file();
    let mut settings = file.as_deref().map(Settings::load).unwrap_or_default();
    let mut args = std::env::args().skip(1).peekable();
    let linked = args.next_if(|a| a == schemes::OPTION).map(|_| args.next().unwrap_or_default());
    let linked = linked.inspect(|_| args.by_ref().for_each(drop));
    let (mut start, mut hidden, mut benched) = (Start::Menu, None, None);
    let (mut mouse_hz, mut cap, mut lose) = (1000.0, None, None);
    let mut stand_in: Option<PathBuf> = None;
    let mut picture: Option<PathBuf> = None;
    let mut walked = None;
    let mut shot = Shot {
        settings: Settings::default(),
        size: (1920, 1080),
        from: None,
        seconds: 0.5,
        bots: 0,
        fired: None,
        killed: None,
        inspected: None,
        stand: None,
        model: None,
        hud: false,
        page: Page::Match,
        tab: Tab::Controls,
        place: Place::Online,
        over: false,
        scores: false,
    };
    let mut from = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--bots" => start = Start::Bots,
            "--online" => start = Start::Online,
            "--window" => settings.fullscreen = false,
            "--low" => (settings.fine, shot.settings.fine) = (false, false),
            "--scores" => shot.scores = true,
            _ => {
                let value = args.next().ok_or(format!("{arg} needs a value, or is none of these\n{HELP}"))?;
                let number = || value.parse::<f64>().map_err(|_| format!("{arg} {value}: no number"));
                match arg.as_str() {
                    "--server" => settings.server = value,
                    "--map" => (settings.map, shot.settings.map) = (value.clone(), value),
                    "--discord" => stand_in = Some(value.into()),
                    "--hidden" => hidden = Some(Duration::from_secs_f64(number()?.clamp(0.0, 3600.0))),
                    "--lose" => lose = Some(Duration::from_secs_f64(number()?.clamp(0.0, 3600.0))),
                    "--bench" => benched = Some(number()?),
                    "--mouse-hz" => mouse_hz = number()?,
                    "--cap" => cap = Some(number()?),
                    "--shot" => picture = Some(value.into()),
                    "--walk" => walked = Some(value),
                    "--size" => {
                        let sides = value.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
                        shot.size = sides.ok_or(format!("{value} is no size"))?;
                    }
                    "--page" => {
                        shot.hud = true;
                        shot.over = value == "vote";
                        match value.as_str() {
                            "create" => shot.place = Place::Online,
                            "bots" => shot.place = Place::Bots,
                            "open" => shot.place = Place::Open,
                            "crosshair" => shot.tab = Tab::Crosshair,
                            "video" => shot.tab = Tab::Video,
                            "hud" => shot.tab = Tab::Hud,
                            "sound" => shot.tab = Tab::Sound,
                            "discord" => shot.tab = Tab::Discord,
                            "about" => shot.tab = Tab::About,
                            _ => {}
                        }
                        shot.page = match value.as_str() {
                            "home" => Page::Home,
                            "create" | "bots" | "open" => Page::Create,
                            "match" | "vote" => Page::Match,
                            "pause" => Page::Pause,
                            "settings" | "crosshair" | "video" | "hud" | "sound" | "discord" | "about" => {
                                Page::Settings
                            }
                            _ => return Err(format!("{value} is no page")),
                        };
                    }
                    "--from" => from = Some(numbers::<5>(&value)?),
                    "--stand" => shot.stand = Some(numbers::<5>(&value)?),
                    "--set" => change(&mut shot.settings, &value)?,
                    "--fov" => shot.settings.fov = number()?,
                    "--seconds" => shot.seconds = number()?,
                    "--count" => shot.bots = number()? as usize,
                    "--model" => (shot.model, shot.bots) = (Some(number()?), shot.bots.max(1)),
                    "--killed" => shot.killed = Some(number()?),
                    "--inspected" => shot.inspected = Some(number()?),
                    "--fired" => shot.fired = Some(number()?),
                    _ => return Err(format!("{arg}?\n{HELP}")),
                }
            }
        }
    }
    if let Some(to) = picture {
        let fov = (shot.settings.fov as f32).to_radians();
        shot.settings.bots = shot.bots.clamp(1, 7) as f64;
        shot.from = from.map(|[x, y, z, yaw, pitch]| View {
            eye: [x as f32, y as f32, z as f32],
            yaw: yaw as f32,
            pitch: pitch as f32,
            fov,
        });
        return take(&shot, &to);
    }
    if let Some(file) = walked {
        let steps = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
        // Nobody's own settings, so that it goes the same way everywhere.
        let settings =
            Settings { server: settings.server, map: settings.map, fine: settings.fine, ..Settings::default() };
        return walk(settings, shot.size, &steps);
    }
    if let Some(seconds) = benched {
        let settings = Settings { map: settings.map, fine: settings.fine, bots: 7.0, ..shot.settings };
        println!("{}", bench(Bench { settings, size: shot.size, seconds, mouse_hz, cap })?);
        return Ok(());
    }
    // A run nobody sees leaves no trace either, unless it is there to try the updater.
    let file = file.filter(|_| hidden.is_none() || ship::TRIAL);
    // Otherwise another copy is open and goes where the link leads, or the version before takes over.
    let folder = file.as_deref().and_then(Path::parent);
    let Some((ship, mut end)) = Ship::begin(folder, linked.as_deref()) else { return Ok(()) };
    if let Some(raw) = linked {
        start = Link::read(&raw, &discord::application()).map_or(Start::Menu, Start::At);
    }
    if hidden.is_none() && !cfg!(debug_assertions) {
        std::thread::spawn(|| {
            let done = std::env::current_exe().and_then(|us| schemes::register(&us, &discord::application()));
            done.inspect_err(|e| eprintln!("instagib: links will not lead here: {e}"))
        });
    }
    let result = run(Launch { settings, file, start, hidden, lose, discord: stand_in, ship }, &mut end);
    end.end(&result);
    result
}

fn main() -> ExitCode {
    if let Some(code) = ship::called() {
        return code;
    }
    match play() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
