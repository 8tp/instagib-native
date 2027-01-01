//! Compiles the part of SDL 3 that reads controllers, with the C compiler that
//! is there already: SDL's own build asks for CMake, which the machines that
//! build the app do not have. `sdl/` holds the settings, what SDL's event code
//! asks of windows it does not get, and the few functions Rust calls.

use std::path::{Path, PathBuf};

/// Files, or every C file of a folder.
const ALL: &[&str] = &[
    "SDL.c",
    "SDL_assert.c",
    "SDL_error.c",
    "SDL_guid.c",
    "SDL_hashtable.c",
    "SDL_hints.c",
    "SDL_list.c",
    "SDL_log.c",
    "SDL_properties.c",
    "SDL_utils.c",
    "atomic",
    "cpuinfo",
    "events/SDL_events.c",
    "events/SDL_eventwatch.c",
    "hidapi/SDL_hidapi.c",
    "io/SDL_iostream.c",
    "joystick",
    "joystick/hidapi",
    "joystick/virtual",
    "libm",
    "sensor/SDL_sensor.c",
    "sensor/dummy",
    "stdlib",
    "thread/SDL_thread.c",
    "time/SDL_time.c",
    "timer/SDL_timer.c",
];
const UNIX: &[&str] = &["core/unix/SDL_poll.c", "loadso/dlopen", "thread/pthread", "time/unix", "timer/unix"];
const MAC: &[&str] = &["joystick/apple", "joystick/darwin"];
const LINUX: &[&str] = &[
    "core/linux/SDL_evdev_capabilities.c",
    "core/linux/SDL_threadprio.c",
    "core/linux/SDL_udev.c",
    "joystick/linux",
];
const WINDOWS: &[&str] = &[
    "core/windows/SDL_hid.c",
    "core/windows/SDL_windows.c",
    "core/windows/SDL_xinput.c",
    "filesystem/SDL_filesystem.c",
    "filesystem/windows",
    "joystick/windows",
    "loadso/windows",
    "thread/generic/SDL_syscond.c",
    "thread/generic/SDL_sysrwlock.c",
    "thread/windows",
    "time/windows",
    "timer/windows",
];

fn main() {
    println!("cargo:rerun-if-changed=sdl");
    println!("cargo:rerun-if-changed=build.rs");
    let sdl = Path::new(sdl3_src::SOURCE_DIR);
    let src = sdl.join("src");
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let parts: Vec<&str> = match system.as_str() {
        "windows" => [ALL, WINDOWS].concat(),
        "macos" => [ALL, UNIX, MAC].concat(),
        "linux" => [ALL, UNIX, LINUX].concat(),
        other => panic!("no controllers on {other} yet"),
    };

    let mut build = cc::Build::new();
    build.include("sdl").include(sdl.join("include")).include(sdl.join("include/build_config")).include(&src);
    build.warnings(false).opt_level(2).flag_if_supported("-fvisibility=hidden");
    // The app needs what is used and nothing else of it.
    build.flag_if_supported("-ffunction-sections").flag_if_supported("-fdata-sections");
    if system == "macos" {
        build.flag("-fobjc-arc");
        for framework in ["CoreFoundation", "CoreHaptics", "Foundation", "ForceFeedback", "GameController", "IOKit"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    if system == "linux" {
        // libudev.h; the library itself is opened when the app runs.
        println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
        for folder in udev_headers() {
            build.include(folder);
        }
        build.flag("-include").flag("sdl/older_glibc.h");
    }
    build.files(["sdl/shim.c", "sdl/stubs.c"]);
    for part in parts {
        build.files(sources(&src.join(part)));
    }
    build.compile("aimsdl");
    // After it: the linker looks for what is missing from left to right.
    if system == "windows" {
        for library in ["advapi32", "cfgmgr32", "gdi32", "ole32", "oleaut32", "setupapi", "shell32", "user32", "uuid", "version", "winmm"] {
            println!("cargo:rustc-link-lib={library}");
        }
    }
}

fn sources(at: &Path) -> Vec<PathBuf> {
    if at.is_file() {
        return vec![at.into()];
    }
    let entries = std::fs::read_dir(at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    let mut files: Vec<PathBuf> = entries.map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "c" || e == "m")).collect();
    files.sort();
    files
}

fn udev_headers() -> Vec<PathBuf> {
    let asked = std::process::Command::new("pkg-config").args(["--cflags-only-I", "libudev"]).output();
    let said = asked.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    said.split_whitespace().filter_map(|word| word.strip_prefix("-I")).map(PathBuf::from).collect()
}
