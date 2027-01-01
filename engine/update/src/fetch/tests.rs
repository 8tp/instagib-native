use super::*;
use crate::testing::{Folder, Prank, Server, Signer, noise, written};
use crate::{Channel, SYSTEM, Version, channel};

struct Bench {
    server: Server,
    web: Web,
    channel: Channel,
    folder: Folder,
    gate: Gate,
    bytes: Vec<u8>,
}

/// Over the open net: `cargo test -p aim-update -- --ignored --nocapture the_real`.
#[test]
#[ignore = "asks our server"]
fn the_real_server_is_reached() {
    let web = Web::new(crate::trust::Trust::ours(), Version(0, 0, 0));
    match web.channel(crate::web::PATIENCE) {
        Ok(bytes) => println!("{:?}", channel::open(&bytes, web.trust()).unwrap()),
        Err(why) => assert!(matches!(why, Trouble::Refused(_)), "{why}"),
    }
}

/// A package of two and a half pieces.
fn bench(name: &str) -> Bench {
    let (server, signer, bytes) = (Server::start(), Signer::new(1), noise(PIECE as usize * 5 / 2));
    let written = written(1, "0.0.2", &bytes);
    server.put(&signer, &written, &bytes);
    let web = Web::new(signer.trust(&server.origin), Version(0, 0, 1));
    let channel = channel::open(&web.channel(crate::web::PATIENCE).unwrap(), web.trust()).unwrap();
    let gate = Gate::default();
    gate.set(true);
    Bench { server, web, channel, folder: Folder::new(name), gate, bytes }
}

impl Bench {
    fn package(&self) -> &Package {
        self.channel.package(SYSTEM).or(self.channel.packages().first()).unwrap()
    }

    fn fetch(&self) -> Result<PathBuf, Trouble> {
        fetch(&self.web, self.package(), &self.folder.0, &self.gate, &mut |_| {})
    }

    fn part(&self) -> PathBuf {
        place(&self.folder.0, self.package()).with_extension("part")
    }

    /// The pieces asked for since the last call.
    fn pieces(&self) -> Vec<String> {
        let asked = std::mem::take(&mut self.server.shelf().asked);
        asked.into_iter().map(|(_, piece)| piece).filter(|p| !p.is_empty()).collect()
    }
}

#[test]
fn a_package_comes_whole_and_once() {
    let b = bench("whole");
    let file = b.fetch().unwrap();
    assert_eq!(fs::read(&file).unwrap(), b.bytes);
    assert_eq!(b.pieces(), ["0-1048575", "1048576-2097151", "2097152-2621439"]);
    assert_eq!(b.fetch().unwrap(), file);
    assert!(b.pieces().is_empty(), "it is here already");
    assert_eq!(b.folder.names().len(), 1);
}

#[test]
fn a_line_that_breaks_off_goes_on_from_there() {
    let b = bench("cut");
    b.server.prank(Prank::Cut(1_500_000));
    assert!(matches!(b.fetch(), Err(Trouble::Offline(_))));
    let have = fs::metadata(b.part()).unwrap().len();
    assert!((PIECE..1_500_001).contains(&have), "{have}");
    b.server.prank(Prank::None);
    b.pieces();
    let file = b.fetch().unwrap();
    assert!(b.pieces()[0].starts_with(&format!("{have}-")));
    assert_eq!(fs::read(file).unwrap(), b.bytes);
}

/// The file on the disk is no better known than one from the server. When the power has damaged it,
/// the player does not wait for the next start.
#[test]
fn a_part_that_was_changed_is_thrown_away() {
    let b = bench("changed");
    fs::write(b.part(), noise(100).iter().map(|x| x ^ 1).collect::<Vec<_>>()).unwrap();
    assert_eq!(fs::read(b.fetch().unwrap()).unwrap(), b.bytes);
    assert_eq!(b.pieces().iter().filter(|p| p.starts_with("0-")).count(), 1, "from the beginning, once");
    // Of another size, and of the right one.
    let whole = place(&b.folder.0, b.package());
    for bad in [vec![1; 10], vec![1; b.bytes.len()], vec![1; b.bytes.len() + 1]] {
        fs::write(&whole, bad).unwrap();
        assert_eq!(fs::read(b.fetch().unwrap()).unwrap(), b.bytes);
    }
    fs::write(b.part(), vec![1; b.bytes.len() + 1]).unwrap();
    fs::remove_file(&whole).unwrap();
    assert_eq!(fs::read(b.fetch().unwrap()).unwrap(), b.bytes, "too long to be a part of it");
}

#[test]
fn only_the_signed_file_is_kept() {
    let b = bench("spoilt");
    b.server.prank(Prank::Spoilt);
    assert_eq!(b.fetch(), Err(Trouble::Spoiled));
    assert!(b.folder.names().is_empty());
}

#[test]
fn an_answer_to_another_question_is_none() {
    let b = bench("answers");
    let elsewhere = Server::start();
    let answers = [
        Prank::Redirect(format!("{}/test/0.0.2-abcdef1/Instagib-Arena.zip", elsewhere.origin)),
        Prank::Status(404),
        Prank::Whole,
        Prank::Says(format!("bytes 0-{}/{}", PIECE - 1, b.bytes.len() + 1)),
        Prank::Says(format!("bytes 1-{}/{}", PIECE, b.bytes.len())),
        Prank::Says(String::new()),
    ];
    for prank in answers {
        b.server.prank(prank.clone());
        assert!(matches!(b.fetch(), Err(Trouble::Refused(_))), "{prank:?}");
    }
    assert!(elsewhere.shelf().asked.is_empty(), "nobody follows to another place");
}

/// Such an answer says nothing about the package, and it is asked for again.
#[test]
fn trouble_at_the_server_is_no_fault_of_the_package() {
    let b = bench("trouble");
    for status in [408, 429, 500, 503] {
        b.server.prank(Prank::Status(status));
        assert!(matches!(b.fetch(), Err(Trouble::Offline(_))), "{status}");
    }
    b.server.prank(Prank::None);
    assert_eq!(fs::read(b.fetch().unwrap()).unwrap(), b.bytes);
}

/// A run begins: what is on its way is dropped, and nothing more is asked for.
#[test]
fn a_closed_gate_stops_it_at_once() {
    let b = bench("gate");
    b.server.prank(Prank::Slow(Duration::from_millis(2)));
    std::thread::scope(|s| {
        let work = s.spawn(|| b.fetch());
        while b.server.shelf().sent < 200_000 {
            std::thread::sleep(Duration::from_millis(1));
        }
        b.gate.set(false);
        let closed = Instant::now();
        assert_eq!(work.join().unwrap(), Err(Trouble::Stopped));
        let took = closed.elapsed();
        assert!(took < Duration::from_millis(500), "{took:?}");
    });
    // The line is down as well: the server cannot get rid of the rest.
    let sent = b.server.sent();
    assert!(sent < PIECE as usize, "{sent}");
    assert_eq!(b.pieces().len(), 1);
    assert_eq!(b.fetch(), Err(Trouble::Stopped));
    assert!(b.pieces().is_empty());

    b.server.prank(Prank::None);
    b.gate.set(true);
    let have = fs::metadata(b.part()).unwrap().len();
    assert_eq!(fs::read(b.fetch().unwrap()).unwrap(), b.bytes);
    assert!(have > 0 && b.pieces()[0].starts_with(&format!("{have}-")));
}

#[test]
fn it_leaves_the_line_to_others() {
    let b = bench("pace");
    let began = Instant::now();
    b.fetch().unwrap();
    let least = b.bytes.len() as f64 / PACE;
    assert!(began.elapsed().as_secs_f64() > least * 0.9);
}

#[test]
fn earlier_packages_go() {
    let b = bench("sweep");
    for name in ["aa.package", "bb.part", "state.json", "lock"] {
        fs::write(b.folder.0.join(name), "x").unwrap();
    }
    b.fetch().unwrap();
    let names = b.folder.names();
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(names.contains(&"state.json".into()) && names.contains(&"lock".into()));
}
