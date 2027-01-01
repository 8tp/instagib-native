//! What a program knows of itself: its version and its commit, its assets when it is packed for
//! players, and what Windows wants to find in a program: an icon, a name and a manifest.
//!
//! - `INSTAGIB_COMMIT`: the commit it is built from. Without it nobody has packed it: "dev".
//! - `INSTAGIB_PACKED`: the assets go into the program, and it looks for none anywhere else. Of our
//!   recordings exactly those that the commit names, or none: tools/recordings.sh.
//! - `INSTAGIB_TRIAL_VERSION`: with the feature `trial`, so that two versions can be made in a minute.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const ASSETS: &str = "../../assets";
const RECORDINGS: &str = "../../tools/recordings.sha256";
const ICON: &str = "src/ship/icon/instagib.ico";

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
  </windowsSettings></application>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=src/ship/build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    for name in ["INSTAGIB_COMMIT", "INSTAGIB_PACKED", "INSTAGIB_TRIAL_VERSION"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let commit = std::env::var("INSTAGIB_COMMIT").unwrap_or_else(|_| "dev".into());
    let is_trial = std::env::var_os("CARGO_FEATURE_TRIAL").is_some();
    let trial = std::env::var("INSTAGIB_TRIAL_VERSION").ok().filter(|_| is_trial);
    let version = trial.unwrap_or_else(|| env!("CARGO_PKG_VERSION").into());
    println!("cargo:rustc-env=INSTAGIB_COMMIT={commit}");
    println!("cargo:rustc-env=INSTAGIB_VERSION={version}");

    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"));
    let table = if std::env::var_os("INSTAGIB_PACKED").is_some() { table() } else { "None".into() };
    std::fs::write(out.join("assets.rs"), table).expect("OUT_DIR is ours");

    let of = |name: &str| std::env::var(name).unwrap_or_default();
    if of("CARGO_CFG_TARGET_OS") == "windows" && of("CARGO_CFG_TARGET_ENV") == "gnu" {
        resources(&out, &commit);
    }
}

/// Every asset a player needs, by name.
fn table() -> String {
    println!("cargo:rerun-if-changed={ASSETS}");
    println!("cargo:rerun-if-changed={RECORDINGS}");
    let assets = Path::new(ASSETS).canonicalize().expect("the assets lie in the repository");
    let mut all = Vec::new();
    list(&assets, "", &mut all);
    all.sort();
    let is_recorded = |name: &str| name == "recorded.pack" || name.starts_with("recorded/");
    let ours: Vec<&str> = all.iter().map(|(name, _)| name.as_str()).filter(|name| is_recorded(name)).collect();
    if !ours.is_empty() {
        let wanted = std::fs::read_to_string(RECORDINGS).expect("the list lies in the repository");
        let wanted: Vec<&str> = wanted.lines().filter_map(|line| line.split_whitespace().nth(1)).collect();
        // Whoever packs has looked at what is in them. This is for a file too much, which nobody has agreed to.
        if let Some(odd) = ours.iter().find(|name| !wanted.contains(name)) {
            panic!("assets/{odd} is not in tools/recordings.sha256, and must not get into a program");
        }
        if let Some(none) = wanted.iter().find(|name| !ours.contains(name)) {
            panic!("assets/{none} is missing, which tools/recordings.sha256 has");
        }
        // With the recordings nobody hears the other sounds.
        all.retain(|(name, _)| name != "sounds.pack");
    }
    let mut text = String::from("Some(&[\n");
    for (name, path) in all {
        writeln!(text, "({name:?}, include_bytes!({path:?})),").expect("a text");
    }
    text + "])"
}

/// The typefaces of the pages are in the program already; those for names are read when it starts.
const NOT_READ: &str = "fonts/";

fn list(folder: &Path, before: &str, all: &mut Vec<(String, PathBuf)>) {
    for entry in std::fs::read_dir(folder).expect("a folder of the repository") {
        let entry = entry.expect("a folder of the repository");
        let (path, kind) = (entry.path(), entry.file_type().expect("a folder of the repository"));
        let name = path.file_name().and_then(|n| n.to_str()).expect("names are plain");
        if name.starts_with('.') {
            continue;
        }
        let name = format!("{before}{name}");
        // What a link leads to is not in the repository.
        assert!(kind.is_dir() || kind.is_file(), "assets/{name} is a link, and must not get into a program");
        if kind.is_dir() {
            list(&path, &format!("{name}/"), all);
        } else if before != NOT_READ {
            all.push((name, path));
        }
    }
}

/// Compiles the resources into the program. A build for players needs them; one that only checks the
/// code may go without the tool.
fn resources(out: &Path, commit: &str) {
    let (source, object) = (out.join("app.rc"), out.join("app.res.o"));
    let manifest = out.join("app.manifest");
    std::fs::write(&manifest, MANIFEST).expect("OUT_DIR is ours");
    std::fs::write(&source, script(commit, &manifest)).expect("OUT_DIR is ours");
    let tool = std::env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    match Command::new(&tool).arg(&source).arg("-O").arg("coff").arg("-o").arg(&object).status() {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg-bins={}", object.display()),
        Ok(status) => panic!("{tool}: {status}"),
        Err(e) if std::env::var_os("INSTAGIB_PACKED").is_some() => panic!("{tool}: {e}"),
        Err(_) => {}
    }
}

fn script(commit: &str, manifest: &Path) -> String {
    let version = std::env::var("CARGO_PKG_VERSION").expect("cargo sets it");
    let numbers = format!("{},0", version.replace('.', ","));
    let icon = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it")).join(ICON);
    let path = |p: &Path| p.display().to_string().replace('\\', "/");
    let details = [
        ("CompanyName", "Instagib Arena"),
        ("FileDescription", "Instagib Arena"),
        ("FileVersion", &format!("{version} ({commit})")),
        ("InternalName", "instagib"),
        ("OriginalFilename", "Instagib Arena.exe"),
        ("ProductName", "Instagib Arena"),
        ("ProductVersion", &version),
    ];
    let details: String = details.iter().map(|(k, v)| format!("      VALUE \"{k}\", \"{v}\"\n")).collect();
    format!(
        "1 ICON \"{icon}\"\n1 24 \"{manifest}\"\n\
         1 VERSIONINFO\nFILEVERSION {numbers}\nPRODUCTVERSION {numbers}\nFILEOS 0x40004\nFILETYPE 1\n\
         BEGIN\n  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040904b0\"\n    BEGIN\n{details}    END\n  END\n\
         \x20 BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x409, 1200\n  END\nEND\n",
        icon = path(&icon),
        manifest = path(manifest),
    )
}
