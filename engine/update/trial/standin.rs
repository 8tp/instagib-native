//! An app without a window. Who it is and how it behaves is written at the end of its own file, so
//! that two versions of it are one program and a few letters.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use aim_update::trust::Trust;
use aim_update::{App, Life, SYSTEM, Stage, called, this_program};

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let program = this_program();
    // Another version may have the name by now. Linux opens the file that runs all the same.
    let own = if cfg!(target_os = "linux") { Path::new("/proc/self/exe") } else { &program };
    let [version, build, mood] = who(own);
    let app = |player| App {
        version: version.parse().unwrap(),
        build: if mood == "liar" { "abcdef9".into() } else { build.clone() },
        system: SYSTEM,
        trust: Trust::of_test().expect("a test starts this"),
        player,
        documents: &["settings.json", "history.json"],
    };
    let load = || {
        // The computer is shut down while a new version is looked at.
        if version != "0.0.2" && std::env::var_os("AIM_TRIAL_SHUTS").is_some() {
            shut();
        }
        std::thread::sleep(Duration::from_secs(match &*mood {
            "late" => 60,
            "sleepy" => 1,
            _ => 0,
        }));
        mood != "mute"
    };
    if let Some(code) = called(&args, app, load) {
        return code;
    }
    let player = Path::new(&args[0]).to_path_buf();
    let note = |what: &str| {
        let mut to = std::fs::File::options().append(true).create(true).open(player.join("starts.txt")).unwrap();
        // On a full disk there is no room for it.
        let _ = writeln!(to, "{version} {what}");
    };
    // As `os::front` does it.
    let running = std::fs::File::options().create(true).truncate(false).write(true).open(player.join("running"));
    let running = running.unwrap();
    if running.try_lock().is_err() {
        std::thread::sleep(Duration::from_millis(50));
        if running.try_lock().is_err() {
            note("is there already");
            return ExitCode::SUCCESS;
        }
    }
    let Some(life) = Life::begin(app(player.clone()), program, args.clone()) else {
        note("steps back");
        return ExitCode::SUCCESS;
    };
    if life.is_stuck() {
        note("has no way back");
    }
    note(&mood);
    let fine = run(life, &mood, &player, &args);
    note(if fine { "closes" } else { "failed" });
    if fine { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Ends this program as the system does it that shuts down.
fn shut() {
    #[cfg(unix)]
    // SAFETY: a signal to this very process.
    unsafe {
        libc::raise(libc::SIGTERM);
    }
    #[cfg(windows)]
    std::process::exit(0x4001_0004);
}

fn who(program: &Path) -> [String; 3] {
    let mut file = std::fs::File::open(program).unwrap();
    file.seek(SeekFrom::End(-64)).unwrap();
    let mut end = String::new();
    file.read_to_string(&mut end).expect("the last letters say who it is");
    let mut words = end.split_whitespace().map(String::from);
    std::array::from_fn(|_| words.next().unwrap())
}

/// `args`: the player's folder, then `restart` for a player who presses the button, or `match` for one who
/// begins a match as soon as it is pressed, or `slow` for one who does not close it at once, or `stays` for
/// one who closes it when there is a file `close`.
fn run(mut life: Life, mood: &str, player: &Path, args: &[std::ffi::OsString]) -> bool {
    match mood {
        "crash" => std::process::abort(),
        "ended" => std::process::exit(1),
        "fails" => return !life.end(false) && false,
        "hangs" => std::thread::sleep(Duration::from_secs(60)),
        "quick" => return life.end(true) || true,
        _ => {}
    }
    if mood == "writes" {
        std::fs::write(player.join("settings.json"), r#"{"version":2}"#).unwrap();
        return !life.end(false) && false;
    }
    let updater = life.updater(true).unwrap();
    // One turn of the app's loop.
    let turn = |seen| {
        updater.turn(seen);
        updater.set_quiet(true);
        std::thread::sleep(Duration::from_millis(4));
    };
    let start = Instant::now();
    match mood {
        // Longer than anybody looks on.
        "unseen" => {
            while start.elapsed() < Duration::from_secs(6) {
                turn(false)
            }
        }
        "freezes" => {
            (0..10).for_each(|_| turn(true));
            std::thread::sleep(Duration::from_secs(60));
        }
        // It never gets as far as its first picture, or its first turn. The player sees a black window and
        // closes it after a while, or nobody can say who sees what.
        "stuck" => std::thread::sleep(Duration::from_secs(60)),
        "dark" | "blind" => {
            if mood == "dark" {
                updater.set_in_sight(true);
            }
            while start.elapsed() < Duration::from_secs(if mood == "dark" { 60 } else { 5 }) {
                turn(false)
            }
            drop(updater);
            return life.end(true) || true;
        }
        _ => {}
    }
    let settled = |stage: &Stage| !matches!(stage, Stage::Unknown | Stage::Looking | Stage::Loading { .. });
    // A computer with much to do takes its time.
    let end = Instant::now() + Duration::from_secs(60);
    let is_over = || updater.has_looked() || settled(&updater.stage()) || player.join("close").exists();
    while Instant::now() < end && !is_over() {
        turn(true);
    }
    let _ = std::fs::write(player.join("stage.txt"), format!("{:?} {:?}", updater.stage(), updater.facts().news));
    eprintln!("{:?} after {:?}", updater.stage(), start.elapsed());
    if args.iter().any(|a| a == "slow") {
        std::thread::sleep(Duration::from_millis(400));
    }
    while args.iter().any(|a| a == "stays") && start.elapsed() < Duration::from_secs(60) {
        if player.join("close").exists() {
            break;
        }
        turn(true);
    }
    let ready = match updater.stage() {
        Stage::Ready { version, .. } => Some(version),
        _ => None,
    };
    if let Some(version) = ready.filter(|_| args.iter().any(|a| a == "restart")) {
        updater.restart(version);
        while !updater.leaves(true) && !matches!(updater.stage(), Stage::Out { .. }) {
            turn(true);
        }
        let _ = std::fs::write(player.join("stage.txt"), format!("{:?}", updater.stage()));
    }
    if let Some(version) = ready.filter(|_| args.iter().any(|a| a == "match")) {
        // Pressed in the menus, and in the turn in which all is ready the match has begun.
        updater.restart(version);
        while !matches!(updater.stage(), Stage::Restarting { .. }) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end && !matches!(updater.stage(), Stage::Ready { .. }) {
            assert!(!updater.leaves(false), "out of a match");
            std::thread::sleep(Duration::from_millis(1));
        }
        // And pressed in the match.
        updater.set_quiet(false);
        updater.restart(version);
        for _ in 0..300 {
            assert!(!updater.leaves(false), "out of a match");
            std::thread::sleep(Duration::from_millis(1));
        }
        updater.set_quiet(true);
        for _ in 0..300 {
            assert!(!updater.leaves(true), "nobody thinks of it any more");
            std::thread::sleep(Duration::from_millis(1));
        }
        let _ = std::fs::write(player.join("stage.txt"), format!("after the match: {:?}", updater.stage()));
        std::process::exit(0);
    }
    drop(updater);
    life.end(true);
    true
}
