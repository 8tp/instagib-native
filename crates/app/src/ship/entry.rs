//! An entry among the programs of a Linux desktop, for a folder that was unpacked by hand.

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// `--menu-entry add` and `--menu-entry remove`.
pub fn called(what: &str) -> ExitCode {
    let Some(data) = data() else {
        eprintln!("there is no home folder");
        return ExitCode::FAILURE;
    };
    let done = match what {
        "add" => add(&data, &aim_update::this_program()),
        "remove" => remove(&data),
        _ => Err(io::Error::new(io::ErrorKind::InvalidInput, "--menu-entry wants add or remove")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Where the desktop looks for what belongs to this user.
fn data() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))
}

fn file(data: &Path) -> PathBuf {
    data.join("applications/instagib-arena.desktop")
}

/// An update leaves the program where it is, so this is done once, and again after the folder was moved.
fn add(data: &Path, program: &Path) -> io::Result<()> {
    let odd = || io::Error::new(io::ErrorKind::InvalidInput, "the folder's name cannot be written into an entry");
    let path = program.to_str().filter(|p| !p.contains(['\n', '\r'])).ok_or_else(odd)?;
    let icon = program.with_file_name("instagib-arena.png");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Instagib Arena\nComment=One shot, one kill\n\
         Exec={}\nIcon={}\nStartupWMClass=instagib-arena\nCategories=Game;\nTerminal=false\n",
        value(&quoted(path)),
        value(&icon.to_string_lossy()),
    );
    let file = file(data);
    std::fs::create_dir_all(file.parent().unwrap_or(data))?;
    std::fs::write(file, entry)
}

fn remove(data: &Path) -> io::Result<()> {
    match std::fs::remove_file(file(data)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The copy that goes takes its own entry with it, and leaves that of another.
pub fn remove_of(program: &Path) -> io::Result<()> {
    let Some(data) = data() else { return Ok(()) };
    let text = std::fs::read_to_string(file(&data)).unwrap_or_default();
    if names(&text, program) { remove(&data) } else { Ok(()) }
}

fn names(entry: &str, program: &Path) -> bool {
    program.to_str().is_some_and(|p| entry.lines().any(|line| line == format!("Exec={}", value(&quoted(p)))))
}

/// As one word of a command. A single `%` would stand for something else.
fn quoted(path: &str) -> String {
    let mut word = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => word.extend(['\\', c]),
            '%' => word.push_str("%%"),
            _ => word.push(c),
        }
    }
    word + "\""
}

/// Every text in such a file is read with its own rule for `\` first.
fn value(text: &str) -> String {
    text.replace('\\', "\\\\")
}

#[test]
fn it_comes_and_goes() {
    let data = std::env::temp_dir().join(format!("instagib-entry-{}", std::process::id()));
    remove(&data).unwrap();
    let program = Path::new("/home/a player/50% $new/instagib-arena");
    add(&data, program).unwrap();
    let text = std::fs::read_to_string(file(&data)).unwrap();
    assert!(text.contains("\nExec=\"/home/a player/50%% \\\\$new/instagib-arena\"\n"), "{text}");
    assert!(text.contains("\nIcon=/home/a player/50% $new/instagib-arena.png\n"), "{text}");
    assert!(names(&text, program) && !names(&text, Path::new("/home/a player/instagib-arena")));
    assert!(add(&data, Path::new("/home/a\nExec=b/instagib-arena")).is_err());
    remove(&data).unwrap();
    assert!(!file(&data).exists());
    std::fs::remove_dir_all(data).unwrap();
}
