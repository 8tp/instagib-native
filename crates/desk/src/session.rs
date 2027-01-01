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

/// What is written first. It has the cookie in it as well.
fn beside(file: &Path) -> PathBuf {
    file.with_extension("new")
}

fn write(file: &Path, text: &str) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    // Beside it first, so that a crash leaves the old one.
    let beside = beside(file);
    let _ = std::fs::remove_file(&beside);
    let whole = || {
        let mut out = options.open(&beside)?;
        out.write_all(text.as_bytes())?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(&beside, file)
    };
    whole().inspect_err(|_| _ = std::fs::remove_file(&beside))
}

fn remove(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(io::Error::new(e.kind(), format!("{}: {e}", path.display())))
        }
        _ => Ok(()),
    }
}

/// Both of them, and the first that stays is named.
fn remove_all(file: &Path) -> io::Result<()> {
    let (one, other) = (remove(file), remove(&beside(file)));
    one.and(other)
}

impl Session {
    pub fn open(base: &str, file: Option<PathBuf>) -> Session {
        // The game ended while it wrote: nobody asks for that one, and it would stay after signing out.
        if let Some(Err(e)) = file.as_ref().map(|file| remove(&beside(file))) {
            eprintln!("An old sign-in is still on this computer: {e}");
        }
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
            match (write(file, &text), &self.token) {
                (Ok(()), _) => {}
                (Err(e), Some(_)) => eprintln!("The sign-in could not be kept: {e}"),
                // On a full disk the old cookie would still be there, and it opens the account. So all of
                // it goes, and whoever is signed in to another server too does that once more.
                (Err(_), None) => {
                    if let Err(e) = remove_all(file) {
                        eprintln!("The sign-in is still on this computer: {e}");
                    }
                }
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

    /// Whatever goes wrong with the disk: who signs out leaves no cookie behind.
    #[test]
    fn no_cookie_stays_after_signing_out() {
        let dir = std::env::temp_dir().join(format!("ig-session-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (file, new) = (dir.join("session.json"), dir.join("session.new"));
        let signed_in = |token: &str| {
            let mut s = Session::open("https://a/api", Some(file.clone()));
            assert!(s.heard(Some(Cookie { asked: s.token(), now: Some(token.into()) })));
            s
        };
        // The game was ended while it wrote.
        signed_in("one");
        std::fs::write(&new, r#"{"https://a/api":"half"}"#).unwrap();
        assert!(Session::open("https://a/api", Some(file.clone())).cookie().is_some());
        assert!(!new.exists());
        // Nothing can be written any more, which a folder of that name sees to.
        let mut s = signed_in("two");
        std::fs::create_dir(&new).unwrap();
        assert!(s.forget() && !file.exists());
        std::fs::remove_dir(&new).unwrap();
        // It can be written, and not be put in its place.
        std::fs::create_dir(&file).unwrap();
        let mut s = Session::open("https://a/api", Some(file.clone()));
        assert!(s.heard(Some(Cookie { asked: None, now: Some("three".into()) })));
        assert!(!new.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
