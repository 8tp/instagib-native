//! The threads that talk to the server.

use std::any::Any;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use ureq::Agent;
use ureq::http::{HeaderMap, Request};
use ureq::tls::{RootCerts, TlsConfig};

use crate::Trouble;
use crate::session::{NAME, from_header};

/// The market's longest page is a tenth of this.
const LARGEST: u64 = 8 * 1024 * 1024;
const THREADS: usize = 3;

pub type Parsed = Arc<dyn Any + Send + Sync>;
pub type Parse = fn(&[u8]) -> Result<Parsed, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

impl Method {
    fn name(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
        }
    }
}

struct Question {
    id: u64,
    method: Method,
    url: String,
    body: Option<Vec<u8>>,
    /// Who was asking.
    token: Option<Arc<str>>,
    parse: Parse,
}

/// What the server did to our cookie.
#[derive(Clone, Debug, PartialEq)]
pub struct Cookie {
    /// Who had asked.
    pub asked: Option<Arc<str>>,
    /// None: it took it away.
    pub now: Option<String>,
}

pub struct Answer {
    pub id: u64,
    pub result: Result<Parsed, Trouble>,
    /// The achievements it names: buying, opening or putting something on can earn one.
    pub feats: Vec<String>,
    pub cookie: Option<Cookie>,
}

pub struct Asker {
    base: String,
    token: Option<Arc<str>>,
    ask: Sender<Question>,
    got: Receiver<Answer>,
    /// Without a server: what it would have said, and the way back.
    pretend: Option<(HashMap<String, Value>, Sender<Answer>)>,
}

impl Asker {
    /// Asks nobody. Addresses that are not in `said` stay on their way for ever.
    pub fn pretend(said: HashMap<String, Value>) -> Asker {
        let (ask, _) = channel();
        let (give, got) = channel();
        Asker { base: String::new(), token: None, ask, got, pretend: Some((said, give)) }
    }

    pub fn start(base: &str, token: Option<Arc<str>>) -> Asker {
        let (ask, asked) = channel::<Question>();
        let (give, got) = channel();
        let asked = Arc::new(Mutex::new(asked));
        let agent = agent();
        let origin = base.strip_suffix("/api").unwrap_or(base).to_owned();
        for _ in 0..THREADS {
            let (asked, give, agent, origin) = (asked.clone(), give.clone(), agent.clone(), origin.clone());
            // Without the thread nothing is ever answered, and the pages go on saying that they wait.
            let _ = std::thread::Builder::new().name("desk".into()).spawn(move || {
                loop {
                    let next = asked.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(question) = next else { return };
                    if give.send(talk(&agent, &origin, question)).is_err() {
                        return;
                    }
                }
            });
        }
        Asker { base: base.into(), token, ask, got, pretend: None }
    }

    /// From now on as somebody else.
    pub fn wear(&mut self, token: Option<Arc<str>>) {
        self.token = token;
    }

    pub fn ask(&self, id: u64, method: Method, path: &str, body: Option<Vec<u8>>, parse: Parse) {
        if let Some((said, give)) = &self.pretend {
            if let Some(said) = said.get(path) {
                let said = said.to_string();
                let result = parse(said.as_bytes()).map_err(Trouble::lost);
                let feats = if method == Method::Get { Vec::new() } else { feats(said.as_bytes()) };
                let _ = give.send(Answer { id, result, feats, cookie: None });
            }
            return;
        }
        let url = format!("{}{path}", self.base);
        let _ = self.ask.send(Question { id, method, url, body, token: self.token.clone(), parse });
    }

    /// The answer to this one, which is there but not fetched, does that to our cookie.
    #[cfg(test)]
    pub fn cookie_for(&self, id: u64, cookie: Option<Cookie>) {
        let all: Vec<Answer> = self.got.try_iter().collect();
        for a in all {
            let cookie = if a.id == id { cookie.clone() } else { a.cookie };
            self.pretend.as_ref().unwrap().1.send(Answer { cookie, ..a }).unwrap();
        }
    }

    pub fn next(&self) -> Option<Answer> {
        self.got.try_recv().ok()
    }
}

fn agent() -> Agent {
    // The same one the line to the match has, for the reason given there.
    #[allow(deprecated)]
    let ring = rustls::crypto::ring::default_provider();
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(ring))
        .build();
    let config = Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        // The cookie goes to one server only.
        .max_redirects(0)
        .user_agent(concat!("instagib-native/", env!("CARGO_PKG_VERSION")))
        .build();
    config.into()
}

fn talk(agent: &Agent, origin: &str, q: Question) -> Answer {
    let Question { id, method, url, body, token, parse } = q;
    let mut request = Request::builder().method(method.name()).uri(&url).header("accept", "application/json");
    if method != Method::Get {
        // The server asks for both, as of every page that changes something.
        request = request.header("origin", origin).header("content-type", "application/json");
    }
    if let Some(token) = &token {
        request = request.header("cookie", format!("{NAME}={token}"));
    }
    let body = if method == Method::Get { Vec::new() } else { body.unwrap_or_default() };
    let (mut cookie, mut earned) = (None, Vec::new());
    let result = (|| {
        let lost = |e: &dyn std::fmt::Display| Trouble::lost(e.to_string());
        let request = request.body(body).map_err(|e| lost(&e))?;
        let response = agent.run(request).map_err(|e| lost(&e))?;
        let status = response.status().as_u16();
        cookie = told(response.headers()).map(|now| Cookie { asked: token, now });
        let bytes = response.into_body().with_config().limit(LARGEST).read_to_vec().map_err(|e| lost(&e))?;
        if method != Method::Get {
            earned = feats(&bytes);
        }
        if !(200..300).contains(&status) {
            let more: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
            let error = more.get("error").and_then(|e| e.as_str()).unwrap_or("unknown").to_owned();
            return Err(Trouble { status, error, more });
        }
        parse(&bytes).map_err(|e| Trouble { status, error: format!("unreadable: {e}"), more: Default::default() })
    })();
    Answer { id, result, feats: earned, cookie }
}

/// `feats` of an answer, as `["first_frag"]` or `[{ "id": "first_frag" }]`.
fn feats(bytes: &[u8]) -> Vec<String> {
    #[derive(Deserialize)]
    struct Said {
        #[serde(default)]
        feats: Value,
    }
    let said = serde_json::from_slice::<Said>(bytes).map(|s| s.feats).unwrap_or_default();
    let all = said.as_array().into_iter().flatten();
    all.filter_map(|v| v.as_str().or_else(|| v.get("id")?.as_str())).map(Into::into).collect()
}

/// What an answer does to our cookie, if anything.
fn told(headers: &HeaderMap) -> Option<Option<String>> {
    headers.get_all("set-cookie").iter().filter_map(|v| from_header(v.to_str().ok()?)).next_back()
}
