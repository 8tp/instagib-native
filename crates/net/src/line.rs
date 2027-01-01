//! The thread that owns the socket. It sleeps until something arrives or the game says something,
//! stamps what arrives, and connects again when the line is lost.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use aim_rt::clock::now_ns;
use aim_rt::thread::{Role, prioritize};
use polling::{Event as Readiness, Events, Poller};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};
use rustls_platform_verifier::BuilderVerifierExt;
use tungstenite::client::IntoClientRequest;
use tungstenite::http::{HeaderValue, Uri};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Bytes, Error as WsError, Message, WebSocket};

use crate::codec::{Seats, State, decode_state};
use crate::message::{FromServer, Mode};

const DIAL: Duration = Duration::from_secs(10);
/// The server answers our ping every second.
const SILENCE: Duration = Duration::from_secs(12);
const LARGEST: usize = 256 * 1024;

pub enum Say {
    Text(String),
    /// And where the stick was, when nothing else turned the view: `STICK_BYTES` in `netcodec.ts`.
    Upload([u8; crate::codec::UPLOAD_BYTES], Option<[u8; 8]>),
    /// Written out here: whoever shoots has no time for it.
    Shot(Shot),
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub from: [f64; 3],
    pub dir: [f64; 3],
    pub reach: f64,
    /// The moment of the past it was aimed in.
    pub seen: f64,
}

impl Shot {
    fn text(&self) -> String {
        let ([ox, oy, oz], [dx, dy, dz]) = (self.from, self.dir);
        serde_json::json!({
            "type": "shoot",
            "ox": ox, "oy": oy, "oz": oz,
            "dx": dx, "dy": dy, "dz": dz,
            "maxDist": self.reach,
            "renderTime": self.seen,
        })
        .to_string()
    }
}

pub enum Heard {
    Up,
    Down(String),
    State(State, u64),
    Message(Box<FromServer>, u64),
    Page(serde_json::Value),
}

enum Line {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Line {
    fn tcp(&self) -> &TcpStream {
        match self {
            Line::Plain(tcp) => tcp,
            Line::Tls(tls) => &tls.sock,
        }
    }
}

impl Read for Line {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Line::Plain(tcp) => tcp.read(buf),
            Line::Tls(tls) => tls.read(buf),
        }
    }
}

impl Write for Line {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Line::Plain(tcp) => tcp.write(buf),
            Line::Tls(tls) => tls.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Line::Plain(tcp) => tcp.flush(),
            Line::Tls(tls) => tls.flush(),
        }
    }
}

/// Until the game lets go of its end.
pub fn run(url: String, cookie: Option<String>, say: Receiver<Say>, heard: Sender<Heard>, poller: Arc<Poller>) {
    prioritize(Role::Input);
    let mut failures = 0;
    loop {
        let why = match connect(&url, cookie.as_deref()) {
            Ok(mut socket) => {
                failures = 0;
                // What was said while the line was down is about a match that is gone.
                while say.try_recv().is_ok() {}
                if heard.send(Heard::Up).is_err() {
                    return;
                }
                match talk(&mut socket, &say, &heard, &poller) {
                    Some(why) => why,
                    None => return,
                }
            }
            Err(why) => why,
        };
        let wait = Duration::from_millis(1500 * 2u64.pow(failures).min(8));
        failures = (failures + 1).min(4);
        if heard.send(Heard::Down(why)).is_err() {
            return;
        }
        let until = Instant::now() + wait;
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
            if matches!(say.try_recv(), Err(TryRecvError::Disconnected)) {
                return;
            }
        }
    }
}

/// None when the game is through with it, else why the line was lost.
fn talk(socket: &mut WebSocket<Line>, say: &Receiver<Say>, heard: &Sender<Heard>, poller: &Poller) -> Option<String> {
    // SAFETY: it is taken out of the poller below, before the caller drops the socket.
    if let Err(e) = unsafe { poller.add(socket.get_ref().tcp(), Readiness::none(0)) } {
        return Some(e.to_string());
    }
    let end = pump(socket, say, heard, poller);
    let _ = poller.delete(socket.get_ref().tcp());
    if end.is_none() {
        let _ = socket.close(None);
        let _ = socket.flush();
    }
    end
}

fn pump(socket: &mut WebSocket<Line>, say: &Receiver<Say>, heard: &Sender<Heard>, poller: &Poller) -> Option<String> {
    let mut last = Instant::now();
    let mut events = Events::new();
    let mut seats = Seats::default();
    // We are at the Drive-in, whose page has to know who else is.
    let mut hub = false;
    loop {
        loop {
            match socket.read() {
                Ok(message) => {
                    last = Instant::now();
                    let at = now_ns();
                    let news = match message {
                        Message::Binary(bytes) => decode_state(&bytes, &seats).map(|s| Heard::State(s, at)),
                        Message::Text(text) => match serde_json::from_str(&text) {
                            // Nothing of a match. Some page may know it.
                            Ok(FromServer::Unknown) => serde_json::from_str(&text).ok().map(Heard::Page),
                            // The page that searched says when we go there.
                            Ok(FromServer::Matched { ranked: true, .. }) => {
                                serde_json::from_str(&text).ok().map(Heard::Page)
                            }
                            // Somewhere to be, not to play.
                            Ok(FromServer::Joined(j)) if j.mode == Mode::Hub => {
                                hub = true;
                                serde_json::from_str(&text).ok().map(Heard::Page)
                            }
                            Ok(message) => {
                                match &message {
                                    FromServer::Joined(_) => hub = false,
                                    FromServer::Meta { players } => {
                                        seats.seat(players.iter().filter_map(|p| Some((p.seat?, p.id))));
                                    }
                                    FromServer::HubMeta { players } => {
                                        seats.more(players.iter().filter_map(|p| Some((p.seat?, p.id))));
                                    }
                                    // Of a match and of no match alike: the client knows which.
                                    FromServer::Chat { .. } | FromServer::JoinFailed { .. } => {
                                        let whole = serde_json::from_str(&text).ok().map(Heard::Page);
                                        if whole.is_some_and(|w| heard.send(w).is_err()) {
                                            return None;
                                        }
                                    }
                                    _ => {}
                                }
                                if hub && matches!(message, FromServer::Meta { .. } | FromServer::HubMeta { .. }) {
                                    let whole = serde_json::from_str::<serde_json::Value>(&text).ok();
                                    // Who is there on arriving comes as in a match.
                                    let whole = whole.map(|mut w| {
                                        w["type"] = "hub-meta".into();
                                        Heard::Page(w)
                                    });
                                    if whole.is_some_and(|w| heard.send(w).is_err()) {
                                        return None;
                                    }
                                }
                                Some(Heard::Message(Box::new(message), at))
                            }
                            Err(e) => {
                                eprintln!("a message this client cannot read: {e}");
                                None
                            }
                        },
                        Message::Close(frame) => {
                            return Some(frame.map_or("closed".into(), |f| format!("closed: {}", f.reason)));
                        }
                        // The library answers pings.
                        _ => None,
                    };
                    if let Some(news) = news
                        && heard.send(news).is_err()
                    {
                        return None;
                    }
                }
                Err(e) if would_block(&e) => break,
                Err(e) => return Some(e.to_string()),
            }
        }
        loop {
            let message = match say.try_recv() {
                Ok(Say::Text(text)) => Message::text(text),
                Ok(Say::Shot(shot)) => Message::text(shot.text()),
                Ok(Say::Upload(bytes, None)) => Message::Binary(Bytes::copy_from_slice(&bytes)),
                Ok(Say::Upload(bytes, Some(stick))) => Message::Binary([&bytes[..], &stick].concat().into()),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return None,
            };
            match socket.write(message) {
                Ok(()) => {}
                // The library keeps it.
                Err(e) if would_block(&e) => break,
                Err(e) => return Some(e.to_string()),
            }
        }
        let full = match socket.flush() {
            Ok(()) => false,
            Err(e) if would_block(&e) => true,
            Err(e) => return Some(e.to_string()),
        };
        let left = SILENCE.saturating_sub(last.elapsed());
        if left.is_zero() {
            return Some("the server went quiet".into());
        }
        events.clear();
        let waited = poller
            .modify(socket.get_ref().tcp(), Readiness::new(0, true, full))
            .and_then(|()| poller.wait(&mut events, Some(left)));
        if let Err(e) = waited
            && e.kind() != ErrorKind::Interrupted
        {
            return Some(e.to_string());
        }
    }
}

fn would_block(e: &WsError) -> bool {
    matches!(e, WsError::Io(e) if e.kind() == ErrorKind::WouldBlock)
}

fn connect(url: &str, cookie: Option<&str>) -> Result<WebSocket<Line>, String> {
    let uri: Uri = url.parse().map_err(|_| format!("{url} is no address"))?;
    let secure = uri.scheme_str() == Some("wss");
    let host = uri.host().ok_or("an address without a host")?;
    let tcp = dial(host, uri.port_u16().unwrap_or(if secure { 443 } else { 80 })).map_err(|e| e.to_string())?;
    let line = if secure { encrypt(host, tcp)? } else { Line::Plain(tcp) };
    let mut request = url.into_client_request().map_err(|e| e.to_string())?;
    // The server lets nobody in without one. `server/security.ts` knows only web pages.
    let origin =
        format!("{}://{}", if secure { "https" } else { "http" }, uri.authority().map_or(host, |a| a.as_str()));
    let agent = concat!("instagib-native/", env!("CARGO_PKG_VERSION"));
    // Who we are goes along only where nobody can read it on the way, or to this very machine.
    let cookie = cookie.filter(|_| secure || ["127.0.0.1", "localhost", "[::1]"].contains(&host)).unwrap_or_default();
    for (name, value) in [("origin", origin.as_str()), ("user-agent", agent), ("cookie", cookie)] {
        if value.is_empty() {
            continue;
        }
        if let Ok(value) = HeaderValue::from_str(value) {
            request.headers_mut().insert(name, value);
        }
    }
    let config = WebSocketConfig::default().max_message_size(Some(LARGEST)).max_frame_size(Some(LARGEST));
    let (socket, _) = tungstenite::client::client_with_config(request, line, Some(config)).map_err(|e| match e {
        tungstenite::HandshakeError::Failure(WsError::Http(r)) => format!("refused with {}", r.status()),
        tungstenite::HandshakeError::Failure(e) => e.to_string(),
        tungstenite::HandshakeError::Interrupted(_) => "timed out".into(),
    })?;
    socket.get_ref().tcp().set_nonblocking(true).map_err(|e| e.to_string())?;
    Ok(socket)
}

fn dial(host: &str, port: u16) -> io::Result<TcpStream> {
    let mut last = io::Error::from(ErrorKind::NotFound);
    for address in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, DIAL) {
            Ok(tcp) => {
                tcp.set_nodelay(true)?;
                tcp.set_read_timeout(Some(DIAL))?;
                tcp.set_write_timeout(Some(DIAL))?;
                return Ok(tcp);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn encrypt(host: &str, tcp: TcpStream) -> Result<Line, String> {
    // Reading the machine's certificates takes a while; once is enough.
    static CONFIG: OnceLock<Result<Arc<ClientConfig>, String>> = OnceLock::new();
    let config = CONFIG.get_or_init(|| {
        // Its key exchange is not post-quantum. The provider that is would need a C compiler on
        // every machine that builds this.
        #[allow(deprecated)]
        let config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .and_then(|b| b.with_platform_verifier())
            .map_err(|e| e.to_string())?;
        Ok(Arc::new(config.with_no_client_auth()))
    });
    let name = ServerName::try_from(host.to_string()).map_err(|e| e.to_string())?;
    let tls = ClientConnection::new(config.clone()?, name).map_err(|e| e.to_string())?;
    Ok(Line::Tls(Box::new(StreamOwned::new(tls, tcp))))
}
