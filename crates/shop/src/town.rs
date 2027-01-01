//! A small server for the tests, which keeps what was asked of it and can lose an answer after it
//! did what was wanted. Only so can it be tried what the pages do then.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ig_desk::Desk;
use serde_json::{Value, json};

pub enum Reply {
    Say(u16, Value),
    /// The line breaks before anything comes back.
    Lost,
}

/// What was done, and not only asked for: address and body.
pub type Posts = Arc<Mutex<Vec<(String, Value)>>>;

/// `answer` gets the address, and the body of what is to be done. None: it is only a question.
pub fn town(mut answer: impl FnMut(&str, Option<&Value>) -> Reply + Send + 'static) -> (Desk, Posts) {
    let line = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = line.local_addr().expect("it has one").port();
    let posts = Posts::default();
    let kept = posts.clone();
    std::thread::spawn(move || {
        for stream in line.incoming().flatten() {
            let Some((post, path, body)) = read(&stream) else { continue };
            if post {
                kept.lock().unwrap().push((path.clone(), body.clone()));
            }
            let reply = match path.as_str() {
                "/auth/me" => Reply::Say(401, json!({ "ok": false, "error": "guest" })),
                path => answer(path, post.then_some(&body)),
            };
            if let Reply::Say(status, said) = reply {
                let said = said.to_string();
                let head =
                    format!("HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", said.len());
                let _ = (&stream).write_all((head + &said).as_bytes());
            }
        }
    });
    (Desk::new(&format!("ws://127.0.0.1:{port}/ws/instagib"), None), posts)
}

fn read(stream: &TcpStream) -> Option<(bool, String, Value)> {
    let mut lines = BufReader::new(stream);
    let mut first = String::new();
    lines.read_line(&mut first).ok()?;
    let mut words = first.split(' ');
    let (post, path) = (words.next()? == "POST", words.next()?.strip_prefix("/api")?.to_owned());
    let mut long = 0;
    loop {
        let mut line = String::new();
        lines.read_line(&mut line).ok()?;
        match line.trim().split_once(':') {
            Some((name, value)) if name.eq_ignore_ascii_case("content-length") => long = value.trim().parse().ok()?,
            Some(_) => {}
            None => break,
        }
    }
    let mut body = vec![0; long];
    lines.read_exact(&mut body).ok()?;
    Some((post, path, serde_json::from_slice(&body).unwrap_or_default()))
}

/// Goes on as the game does, frame by frame, until `done` has something.
pub fn until<T>(desk: &mut Desk, mut done: impl FnMut(&mut Desk) -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        desk.step();
        if let Some(t) = done(desk) {
            return t;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "nothing came of it");
        std::thread::sleep(Duration::from_millis(1));
    }
}
