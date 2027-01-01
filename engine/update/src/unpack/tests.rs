use std::io::Write;
use std::path::PathBuf;

use zip::write::SimpleFileOptions;

use super::*;
use crate::testing::Folder;

type Entry<'a> = (&'a str, u32, &'a [u8]);

const FILE: u32 = 0o100_644;
const RUNS: u32 = 0o100_755;
const FOLDER: u32 = 0o040_755;
const LINK: u32 = 0o120_777;

fn zipped(entries: &[Entry]) -> Vec<u8> {
    let mut to = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, mode, bytes) in entries {
        let how = SimpleFileOptions::default().unix_permissions(mode & 0o777);
        match mode & 0o170_000 {
            0o040_000 => to.add_directory(*name, how).unwrap(),
            0o120_000 => to.add_symlink(*name, std::str::from_utf8(bytes).unwrap(), how).unwrap(),
            _ => {
                to.start_file(*name, how).unwrap();
                to.write_all(bytes).unwrap();
            }
        }
    }
    to.finish().unwrap().into_inner()
}

fn head(name: &str, mode: u32, size: usize, kind: u8) -> [u8; 512] {
    let mut head = [0; 512];
    head[..name.len()].copy_from_slice(name.as_bytes());
    head[100..108].copy_from_slice(format!("{:07o}\0", mode & 0o777).as_bytes());
    head[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
    head[156] = kind;
    head[257..263].copy_from_slice(b"ustar\0");
    head[148..156].fill(b' ');
    let sum: u32 = head.iter().map(|&b| u32::from(b)).sum();
    head[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    head
}

fn tarred(entries: &[Entry]) -> Vec<u8> {
    let mut all = Vec::new();
    for (name, mode, bytes) in entries {
        let kind = match mode & 0o170_000 {
            0o040_000 => b'5',
            0o120_000 => b'2',
            _ => b'0',
        };
        all.extend(head(name, *mode, bytes.len(), kind));
        all.extend(*bytes);
        all.resize(all.len().next_multiple_of(512), 0);
    }
    all.resize(all.len() + 1024, 0);
    packed(&all)
}

fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut to = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    to.write_all(bytes).unwrap();
    to.finish().unwrap()
}

/// Both kinds of package, each in a folder of its own.
fn both(name: &str, entries: &[Entry], look: impl Fn(io::Result<Vec<String>>, PathBuf)) {
    let folder = Folder::new(&format!("unpack-{name}"));
    for (kind, package) in [("zip", zipped(entries)), ("tar", tarred(entries))] {
        let into = folder.0.join(kind);
        look(unpack(&package, &into), into);
    }
    // Whatever it was, it stayed in there.
    assert!(folder.names().iter().all(|n| n == "zip" || n == "tar"), "{:?}", folder.names());
}

#[test]
fn a_package_is_what_lies_in_its_folder() {
    let program = crate::testing::noise(70_000);
    let entries: [Entry; 5] = [
        ("Instagib Arena/", FOLDER, b""),
        ("Instagib Arena/instagib arena", RUNS, &program),
        ("Instagib Arena/Licences.txt", FILE, b"many"),
        ("Instagib Arena/a/", FOLDER, b""),
        ("Instagib Arena/a/b/empty.txt", FILE, b""),
    ];
    both("good", &entries, |done, into| {
        assert_eq!(done.unwrap(), ["instagib arena", "Licences.txt", "a/b/empty.txt"]);
        assert_eq!(std::fs::read(into.join("instagib arena")).unwrap(), program);
        assert_eq!(std::fs::read(into.join("a/b/empty.txt")).unwrap(), b"");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |name: &str| std::fs::metadata(into.join(name)).unwrap().permissions().mode();
            assert_eq!((mode("instagib arena") & 0o111 != 0, mode("Licences.txt") & 0o111), (true, 0));
        }
        // Never over something that is there.
        assert!(unpack(&zipped(&entries), &into).is_err());
    });
}

#[test]
fn no_name_leads_out_of_the_folder_or_means_two_things() {
    let names = [
        "../b",
        "a/../../b",
        "a/..",
        "a/../b",
        "/b",
        "a//b",
        "a/./b",
        "C:/b",
        "a/C:b",
        "a\\b",
        "a/..\\b",
        "a/b:c",
        "a/b.",
        "a/b ",
        "a/ b",
        "a/b  c",
        "a/b .c",
        "a/NUL .txt",
        "a/NUL",
        "a/nul.txt",
        "a/Com1",
        "a/lpt9.exe",
        "a/aux/b",
        "a/.b",
        "a/b\u{1}",
        "a/ｂ",
        "a/b*",
        "",
        "a/b/c/d/e/f/g/h/i",
    ];
    for name in names {
        both("names", &[(name, FILE, b"x")], |done, _| assert!(done.is_err(), "{name:?}"));
    }
    let long = format!("a/{}", "b".repeat(90));
    both("names", &[(&long, FILE, b"x")], |done, _| assert!(done.is_ok()));
}

#[test]
fn two_names_for_one_file_are_none() {
    let pairs: [[Entry; 2]; 6] = [
        [("a/B", FILE, b"1"), ("a/b", FILE, b"2")],
        [("a/b", FILE, b"1"), ("a/B/c", FILE, b"2")],
        [("a/b/c", FILE, b"1"), ("a/b", FILE, b"2")],
        [("a/D/c", FILE, b"1"), ("a/d/e", FILE, b"2")],
        [("a/b/c", FILE, b"1"), ("a/B/", FOLDER, b"")],
        // Two folders around everything.
        [("a/b", FILE, b"1"), ("b/b", FILE, b"2")],
    ];
    for pair in &pairs {
        both("pairs", pair, |done, _| assert!(done.is_err(), "{pair:?}"));
    }
    let same = tarred(&[("a/b", FILE, b"1"), ("a/b", FILE, b"2")]);
    let folder = Folder::new("unpack-same");
    assert!(unpack(&same, &folder.0.join("tar")).is_err());
}

#[test]
fn only_files_and_folders_come_out() {
    both("links", &[("a/b", LINK, b"/etc/passwd")], |done, into| {
        assert!(done.unwrap_err().to_string().contains("neither"));
        assert!(!into.join("b").exists());
    });
    let folder = Folder::new("unpack-kinds");
    for kind in *b"1234677gxLK" {
        let mut bytes = head("a/b", FILE, 0, kind).to_vec();
        bytes.resize(2048, 0);
        assert!(unpack(&packed(&bytes), &folder.0.join(kind.to_string())).is_err(), "{}", kind as char);
        let _ = std::fs::remove_dir_all(folder.0.join(kind.to_string()));
    }
    both("top", &[("a", FILE, b"x")], |done, _| assert!(done.is_err(), "a file around everything"));
}

#[test]
fn a_package_that_is_too_much_is_stopped() {
    let names: Vec<String> = (0..=MOST_FILES).map(|n| format!("a/{n}")).collect();
    let many: Vec<Entry> = names.iter().map(|n| (n.as_str(), FILE, &b""[..])).collect();
    both("many", &many, |done, _| assert!(done.is_err()));
    // A small file that never ends.
    let folder = Folder::new("unpack-large");
    let into = folder.0.join("large");
    std::fs::create_dir(&into).unwrap();
    let mut place = Place { into: &into, top: None, names: HashMap::new(), files: vec![], left: 1000 };
    assert!(place.file("a/b", false, &mut &[0; 900][..]).is_ok());
    let why = place.file("a/c", false, &mut io::repeat(0)).unwrap_err();
    assert!(why.to_string().contains("too large"));
    assert_eq!(std::fs::metadata(into.join("c")).unwrap().len(), 101, "and no more is written");
}

#[test]
fn a_damaged_package_is_no_package() {
    let folder = Folder::new("unpack-damaged");
    let entries: [Entry; 2] = [("a/b", RUNS, &crate::testing::noise(3000)), ("a/c", FILE, b"text")];
    for (kind, good) in [("zip", zipped(&entries)), ("tar", tarred(&entries))] {
        for (n, cut) in (0..good.len()).step_by(97).enumerate() {
            let into = folder.0.join(format!("{kind}{n}"));
            assert!(unpack(&good[..cut], &into).is_err(), "{kind} cut at {cut}");
        }
    }
    assert!(unpack(b"<html>", &folder.0.join("page")).is_err());
}
