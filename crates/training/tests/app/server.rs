//! A server of a test's own, whose answers are those of the real one.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};

/// In the week of the course.
pub const BOARD: &str = r#"{"now":1798778582351,"week":2973,"id":"course","rules":1,"ends":1799020800000,"board":[
    {"id":"demo-0031","name":"Deadeye_Dee","score":17.5,"medal":4,"admin":0,"verified":0,"looks":{}},
    {"id":"demo-0178","name":"Ember178","score":48,"medal":4,"admin":0,"verified":0,"looks":{}}],
    "me":null,"before":null,"last":null,"older":null}"#;
pub const TAKEN: (u16, &str) =
    (200, r#"{"best":true,"paid":0,"me":{"points":-17484,"score":17.484,"medal":4,"place":1,"of":3,"guest":true}}"#);

pub struct Heard {
    pub what: String,
    pub cookie: Option<String>,
    pub body: Vec<u8>,
}

/// A ticket of this board's week, a second after its clock.
fn ticket(board: &str) -> String {
    let board: serde_json::Value = serde_json::from_str(board).unwrap_or_default();
    format!("{}.{}.G8YEwuU9a", board["week"], board["now"].as_f64().unwrap_or(0.0) + 1000.0)
}

/// One question, one answer. Nobody is somebody after `/auth/guest`, and only then a run is taken. "vex" has an
/// account, and a password that says how their runs fare: "busy", "over" for a session that the server has
/// forgotten as soon as a run comes, or anything else.
fn answer(mut line: TcpStream, board: &str, taken: (u16, &str), tell: &Sender<Heard>) -> Option<()> {
    let mut from = BufReader::new(line.try_clone().ok()?);
    let mut first = String::new();
    from.read_line(&mut first).ok()?;
    let mut heads = HashMap::new();
    loop {
        let mut head = String::new();
        from.read_line(&mut head).ok()?;
        let Some((name, value)) = head.trim().split_once(": ") else { break };
        heads.insert(name.to_ascii_lowercase(), value.to_owned());
    }
    let mut body = vec![0; heads.get("content-length").and_then(|n| n.parse().ok()).unwrap_or(0)];
    from.read_exact(&mut body).ok()?;
    let what = first.rsplit_once(' ')?.0.replace("/api", "");
    let cookie = heads.remove("cookie");
    let start = format!(r#"{{"ticket":"{}"}}"#, ticket(board));
    let signed: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let signed = format!("set-cookie: igsession=vex-{}; Path=/\r\n", signed["password"].as_str().unwrap_or_default());
    let has = |word: &str| cookie.as_ref().is_some_and(|c| c.contains(word));
    let (status, more, said) = match what.split('?').next()? {
        "POST /auth/login" => (200, signed.as_str(), "{}"),
        "GET /auth/me" if has("vex-") => (200, "", r#"{"user":{"username":"vex"}}"#),
        "POST /weekly/run" if has("-busy") => (503, "", r#"{"error":"busy"}"#),
        "POST /weekly/run" if has("-over") => (401, "", r#"{"error":"nobody"}"#),
        "GET /weekly" => (200, "", board),
        "POST /weekly/start" => (200, "", start.as_str()),
        "POST /auth/guest" => (200, "set-cookie: igsession=guest-1; Path=/; HttpOnly\r\n", r#"{"ok":true}"#),
        "POST /weekly/run" if cookie.is_none() => (401, "", r#"{"error":"nobody"}"#),
        "POST /weekly/run" => (taken.0, "", taken.1),
        _ => (200, "", r#"{"user":null}"#),
    };
    let length = said.len();
    write!(line, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n{more}content-length: {length}\r\nconnection: close\r\n\r\n{said}").ok()?;
    tell.send(Heard { what, cookie, body }).ok()
}

/// `taken`: its word and what it says to a run. Gives its address, and what it heard.
pub fn server(board: String, taken: (u16, &str)) -> (String, Receiver<Heard>) {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("ws://{}/ws/instagib", door.local_addr().unwrap());
    let (tell, heard) = channel();
    let said = taken.1.to_owned();
    std::thread::spawn(move || {
        for line in door.incoming().flatten() {
            let _ = answer(line, &board, (taken.0, &said), &tell);
        }
    });
    (at, heard)
}
