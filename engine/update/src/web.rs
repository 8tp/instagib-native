//! Our server, asked for the channel and for pieces of a package. Nothing about the player or the
//! computer goes with it but the app's version.

use std::fmt;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::channel::{MOST_BYTES, Refusal};
use crate::names::SAYS;
use crate::trust::Trust;
use crate::{Package, Version};

const CONNECT: Duration = Duration::from_secs(10);
/// A line that says nothing for so long is dead.
const SILENCE: Duration = Duration::from_secs(30);
/// For the channel, when nobody waits for it.
pub const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug, PartialEq, Eq)]
pub enum Trouble {
    /// A run has begun, or the app closes. It goes on later.
    Stopped,
    /// The server cannot be reached, broke off or has trouble of its own.
    Offline(String),
    /// It answered, and that is not to be taken.
    Refused(String),
    /// The whole package came, and it is not the signed file.
    Spoiled,
    /// Another copy of the app sees to updates.
    Busy,
    Disk(String),
    /// Nobody can say any more which channels there were.
    Damaged,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Stopped => write!(f, "stopped"),
            Trouble::Offline(why) => write!(f, "no connection: {why}"),
            Trouble::Refused(why) => write!(f, "refused: {why}"),
            Trouble::Spoiled => write!(f, "the package is not the signed file"),
            Trouble::Busy => write!(f, "another copy of the app is at it"),
            Trouble::Disk(why) => write!(f, "the disk: {why}"),
            Trouble::Damaged => write!(f, "what is known from earlier starts is damaged"),
        }
    }
}

impl From<Refusal> for Trouble {
    fn from(why: Refusal) -> Trouble {
        Trouble::Refused(why.to_string())
    }
}

pub struct Web {
    agent: Agent,
    trust: Trust,
}

impl Web {
    pub fn new(trust: Trust, version: Version) -> Web {
        // Deprecated for having no post-quantum key exchange; docs/NET.md, "Crates".
        #[allow(deprecated)]
        let crypto = Arc::new(rustls::crypto::ring::default_provider());
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(crypto)
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .user_agent(format!("{SAYS}/{version}"))
            // A piece of a packed file is a piece of another file.
            .accept_encoding("identity")
            .https_only(trust.is_https())
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .timeout_connect(Some(CONNECT))
            .timeout_recv_response(Some(SILENCE))
            .timeout_per_read(Some(SILENCE))
            .build()
            .new_agent();
        Web { agent, trust }
    }

    pub fn trust(&self) -> &Trust {
        &self.trust
    }

    /// The channel as it lies there, not looked at yet.
    pub fn channel(&self, limit: Duration) -> Result<Vec<u8>, Trouble> {
        let request = self.agent.get(self.trust.address("channel.json")).config().timeout_global(Some(limit)).build();
        let mut answer = request.call().map_err(offline)?;
        let status = answer.status().as_u16();
        if status != 200 {
            return Err(answered("the channel", status));
        }
        let mut bytes = Vec::new();
        let read = answer.body_mut().as_reader().take(MOST_BYTES as u64 + 1).read_to_end(&mut bytes);
        read.map_err(|e| Trouble::Offline(e.to_string()))?;
        Ok(bytes)
    }

    /// Whether anything lies there, past what a cache may remember of the time before.
    pub fn has(&self, path: &str) -> Result<bool, Trouble> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let address = format!("{}?look={now}", self.trust.address(path));
        let answer = self.agent.get(address).header("range", "bytes=0-0").call().map_err(offline)?;
        match answer.status().as_u16() {
            200 | 206 => Ok(true),
            404 => Ok(false),
            status => Err(answered(path, status)),
        }
    }

    /// `len` bytes of a package from `from` on, and never more.
    pub fn piece(&self, package: &Package, from: u64, len: u64) -> Result<impl Read + 'static, Trouble> {
        let last = from + len - 1;
        let request = self.agent.get(self.trust.address(&package.path)).header("range", format!("bytes={from}-{last}"));
        let answer = request.call().map_err(offline)?;
        let status = answer.status().as_u16();
        // Everything else is another file, or somewhere else.
        if status != 206 {
            return Err(answered("the package", status));
        }
        let range = answer.headers().get("content-range").and_then(|v| v.to_str().ok()).unwrap_or_default();
        if range != format!("bytes {from}-{last}/{}", package.size) {
            return Err(Trouble::Refused(format!("another piece came: {range}")));
        }
        Ok(answer.into_body().into_reader().take(len))
    }
}

/// Too much to do or a fault over there says nothing about the file.
fn answered(what: &str, status: u16) -> Trouble {
    let why = format!("{what} answered {status}");
    if matches!(status, 408 | 429 | 500..=599) { Trouble::Offline(why) } else { Trouble::Refused(why) }
}

fn offline(err: ureq::Error) -> Trouble {
    Trouble::Offline(err.to_string())
}
