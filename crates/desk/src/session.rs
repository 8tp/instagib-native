//! The cookie that says who we are. Whoever has it is us, so the file it lies in is for this
//! user's eyes only, and it is printed nowhere.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::ask::Cookie;

pub const NAME: &str = "igsession";

pub struct Session {
    /// One for every server we have been to.
    all: BTreeMap<String, String>,
    base: String,
    token: Option<Arc<str>>,
    file: Option<PathBuf>,
}

/// `Set-Cookie`, if it is about ours: its new value, or None when it is taken away.
pub fn from_header(header: &str) -> Option<Option<String>> {
    let mut parts = header.split(';').map(str::trim);
    let value = parts.next()?.strip_prefix(NAME)?.strip_prefix('=')?;
    let over = parts.any(|p| {
        let p = p.to_ascii_lowercase();
        p == "max-age=0" || p.starts_with("expires=thu, 01 jan 1970")
    });
    // It is put into a header again.
    let sound = !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.%~".contains(&b));
    Some((sound && !over).then(|| value.to_owned()))
}

fn write(file: &Path, text: &str) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    // Beside it first, so that a crash leaves the old one.
    let beside = file.with_extension("new");
    let _ = std::fs::remove_file(&beside);
    let mut out = options.open(&beside)?;
    out.write_all(text.as_bytes())?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(&beside, file)
}

impl Session {
    pub fn open(base: &str, file: Option<PathBuf>) -> Session {
        let text = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let all: BTreeMap<String, String> = serde_json::from_str(&text).unwrap_or_default();
        let token = all.get(base).map(|t| t.as_str().into());
        Session { all, base: base.into(), token, file }
    }

    pub fn token(&self) -> Option<Arc<str>> {
        self.token.clone()
    }

    pub fn cookie(&self) -> Option<String> {
        self.token.as_ref().map(|t| format!("{NAME}={t}"))
    }

    /// True if there was anything to forget.
    pub fn forget(&mut self) -> bool {
        let asked = self.token.clone();
        asked.is_some() && self.heard(Some(Cookie { asked, now: None }))
    }

    #[cfg(test)]
    pub fn known(token: &str) -> Session {
        Session { all: BTreeMap::new(), base: String::new(), token: Some(token.into()), file: None }
    }

    /// True when we are somebody else now.
    pub fn heard(&mut self, cookie: Option<Cookie>) -> bool {
        let Some(Cookie { asked, now }) = cookie else { return false };
        // An answer to who we were before says nothing about who we are.
        if asked != self.token || now.as_deref() == self.token.as_deref() {
            return false;
        }
        match &now {
            Some(token) => _ = self.all.insert(self.base.clone(), token.clone()),
            None => _ = self.all.remove(&self.base),
        }
        self.token = now.map(Into::into);
        if let Some(file) = &self.file {
            let text = serde_json::to_string(&self.all).unwrap_or_default();
            if let Err(e) = write(file, &text) {
                eprintln!("The sign-in could not be kept: {e}");
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_cookie_counts() {
        let set = "igsession=abc-123; Max-Age=7776000; Path=/; Expires=Thu, 01 Apr 2027 00:00:00 GMT; HttpOnly";
        assert_eq!(from_header(set), Some(Some("abc-123".into())));
        let gone = "igsession=; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT; HttpOnly; SameSite=Lax";
        assert_eq!(from_header(gone), Some(None));
        assert_eq!(from_header("other=1; Path=/"), None);
        assert_eq!(from_header("igsession2=1"), None);
        assert_eq!(from_header("igsession=a b"), Some(None));
    }

    #[test]
    fn it_is_kept_for_its_server_and_for_us_alone() {
        let dir = std::env::temp_dir().join(format!("ig-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("session.json");
        let mut s = Session::open("https://a/api", Some(file.clone()));
        assert_eq!(s.cookie(), None);
        let new = |asked: Option<&str>, now: Option<&str>| {
            Some(Cookie { asked: asked.map(Into::into), now: now.map(str::to_owned) })
        };
        assert!(s.heard(new(None, Some("one"))));
        assert!(!s.heard(new(Some("one"), Some("one"))), "renewed, and still us");
        assert!(!s.heard(new(None, Some("two"))), "an answer to whoever we were");
        assert_eq!(Session::open("https://a/api", Some(file.clone())).cookie().as_deref(), Some("igsession=one"));
        assert_eq!(Session::open("https://b/api", Some(file.clone())).cookie(), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(s.heard(new(Some("one"), None)));
        assert_eq!(Session::open("https://a/api", Some(file)).cookie(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
