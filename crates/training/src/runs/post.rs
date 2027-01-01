//! Sends a tape. [`ig_desk::Desk`] only sends JSON, and the server takes a tape as it is: bytes. So this
//! does the same as the desk does, with the desk's own address and cookie, for this one question.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use ig_desk::Desk;
use serde_json::Value;
use ureq::Agent;
use ureq::http::Request;
use ureq::tls::{RootCerts, TlsConfig};

/// The server's word and what it said. 0: no answer came.
pub type Reply = (u16, Value);

#[derive(Debug)]
pub struct Post {
    give: Sender<(u32, Reply)>,
    got: Receiver<(u32, Reply)>,
}

impl Default for Post {
    fn default() -> Post {
        let (give, got) = channel();
        Post { give, got }
    }
}

impl Post {
    /// Nobody's run goes nowhere: the server would say just that.
    pub fn send(&self, desk: &Desk, n: u32, ticket: &str, tape: Arc<[u8]>) {
        let Some(cookie) = desk.cookie() else {
            let _ = self.give.send((n, (401, serde_json::json!({ "error": "nobody" }))));
            return;
        };
        let (site, give) = (desk.site().to_owned(), self.give.clone());
        let url = format!("{site}/api/weekly/run?ticket={ticket}");
        let talk = move || {
            let reply = post(&url, &site, &cookie, &tape).unwrap_or_default();
            let _ = give.send((n, reply));
        };
        if std::thread::Builder::new().name("tape".into()).spawn(talk).is_err() {
            let _ = self.give.send((n, Reply::default()));
        }
    }

    pub fn next(&self) -> Option<(u32, Reply)> {
        self.got.try_recv().ok()
    }
}

fn post(url: &str, origin: &str, cookie: &str, tape: &[u8]) -> Result<Reply, Box<dyn std::error::Error>> {
    let request = Request::builder().method("POST").uri(url).header("accept", "application/json");
    let request = request.header("origin", origin).header("cookie", cookie);
    let request = request.header("content-type", "application/octet-stream").body(tape)?;
    let answer = agent().run(request)?;
    let status = answer.status().as_u16();
    let bytes = answer.into_body().with_config().limit(1024 * 1024).read_to_vec()?;
    // Something that is not the game answered, as while the server is away.
    Ok((status, serde_json::from_slice(&bytes)?))
}

/// As `crates/desk/src/ask.rs` has it, for the reasons given there.
fn agent() -> Agent {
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
        .max_redirects(0)
        .user_agent(concat!("instagib-native/", env!("CARGO_PKG_VERSION")))
        .build();
    config.into()
}
