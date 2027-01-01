//! What the pages ask of the server: `/api`, as the web game's own pages do.
//!
//! Nothing here waits. [`Desk::get`] gives what is known of an address by now and asks for it if
//! nobody did; [`Desk::send`] does something and hands out a [`Ticket`], and [`Desk::answer`] says
//! how it went once that is known. Three threads do the talking, [`Desk::step`] takes what they bring.
//!
//! Who we are is a cookie, as in a browser, in a small file of its own. It is sent to nobody but
//! the server it came from.

mod ask;
mod me;
mod session;

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;

use ask::{Answer, Asker, Parse, Parsed};
pub use me::{Me, Sign, Standing, User};
use session::Session;

pub use ask::Method;

/// Why something did not work.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    /// 0 when no answer came at all.
    pub status: u16,
    /// The server's own word for it, as "rate_limited", or what went wrong on the way.
    pub error: String,
    /// The rest of its answer.
    pub more: serde_json::Value,
}

impl Trouble {
    fn lost(why: impl Into<String>) -> Trouble {
        Trouble { status: 0, error: why.into(), more: serde_json::Value::Null }
    }

    /// The server could not be reached.
    pub fn no_line(&self) -> bool {
        self.status == 0
    }

    /// We have become somebody else since it was sent: how it went is nobody's business any more.
    pub fn stale(&self) -> bool {
        self.error == STALE
    }
}

/// What is known of an address.
#[derive(Debug)]
pub struct Seen<T> {
    /// What came last. It stays while something newer is on its way.
    pub now: Option<Arc<T>>,
    pub busy: bool,
    /// Why the last attempt failed.
    pub trouble: Option<Trouble>,
}

/// For something that was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

struct Kept {
    /// Two crates may read the same address, each in a type of its own.
    kind: TypeId,
    now: Option<Parsed>,
    trouble: Option<Trouble>,
    /// The number of the question that is on its way.
    asked: Option<u64>,
    at: Instant,
    parse: Parse,
}

#[derive(Clone, Copy)]
struct Sent {
    turn: u32,
    /// Somebody has a ticket for it.
    ticket: bool,
    /// It makes a guest of nobody, or an account of a guest: a new cookie for the same person.
    grows: bool,
}

const AGAIN: Duration = Duration::from_secs(5);
/// An answer that nobody fetched for so long has nobody waiting for it.
const FETCHED: Duration = Duration::from_secs(60);
const STALE: &str = "sent as somebody else";

fn stale() -> Trouble {
    Trouble { status: 409, ..Trouble::lost(STALE) }
}

pub struct Desk {
    /// As "https://instagib.win/api".
    base: String,
    asker: Asker,
    session: Session,
    kept: HashMap<String, Vec<Kept>>,
    /// What is on its way, and who we were when it left.
    sent: HashMap<u64, Sent>,
    done: HashMap<u64, (Instant, Result<Parsed, Trouble>)>,
    next: u64,
    /// How many questions are on their way.
    out: u32,
    /// Achievements that answers named, until somebody takes them.
    earned: Vec<String>,
    me: Me,
    /// The server has said that of the cookie we have now.
    sure: bool,
    asking: Option<Ticket>,
    /// When we last asked who we are and heard nothing.
    lost: Option<Instant>,
    /// Goes up when we become somebody else.
    turn: u32,
    /// The same, but not when a guest signs up and keeps what they have.
    person: u32,
}

/// The pages' address for that of the game's socket.
fn base(socket: &str) -> String {
    let (kind, rest) = socket.split_once("://").unwrap_or(("wss", socket));
    let host = rest.split('/').next().unwrap_or_default();
    format!("{}://{host}/api", if kind == "ws" { "http" } else { "https" })
}

fn parse<T: DeserializeOwned + Send + Sync + 'static>(bytes: &[u8]) -> Result<Parsed, String> {
    // A DELETE or the like may answer with nothing.
    let bytes = if bytes.is_empty() { b"null" } else { bytes };
    serde_json::from_slice::<T>(bytes).map(|v| Arc::new(v) as Parsed).map_err(|e| e.to_string())
}

fn typed<T: Send + Sync + 'static>(any: &Parsed) -> Option<Arc<T>> {
    (any.clone() as Arc<dyn Any + Send + Sync>).downcast().ok()
}

impl Desk {
    /// `socket`: the game's, as `wss://instagib.win/ws/instagib`. `file`: where the cookie is kept.
    pub fn new(socket: &str, file: Option<PathBuf>) -> Desk {
        let base = base(socket);
        let session = Session::open(&base, file);
        let asker = Asker::start(&base, session.token());
        Desk::with(base, session, asker)
    }

    /// One that asks no server, for pictures and tests. `said`: what it is to answer, by address.
    /// Every other address stays on its way for ever.
    pub fn pretend(said: HashMap<String, serde_json::Value>) -> Desk {
        let base = "https://instagib.win/api".to_owned();
        let session = Session::open(&base, None);
        Desk::with(base, session, Asker::pretend(said))
    }

    fn with(base: String, session: Session, asker: Asker) -> Desk {
        let mut desk = Desk {
            asker,
            base,
            session,
            kept: HashMap::new(),
            sent: HashMap::new(),
            done: HashMap::new(),
            next: 0,
            out: 0,
            earned: Vec::new(),
            me: Me::default(),
            sure: false,
            asking: None,
            lost: None,
            turn: 0,
            person: 0,
        };
        desk.who();
        desk
    }

    /// The server's address without a path, for links into the browser.
    pub fn site(&self) -> &str {
        self.base.strip_suffix("/api").unwrap_or(&self.base)
    }

    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// What this address says, as far as it is known. Asked for the first time, it is fetched; after
    /// that only [`Desk::refresh`], [`Desk::forget`] or [`Desk::get_within`] bring something newer.
    /// Call it every frame. `path` begins with a slash and may have a query.
    pub fn get<T: DeserializeOwned + Send + Sync + 'static>(&mut self, path: &str) -> Seen<T> {
        self.get_within(path, Duration::MAX)
    }

    /// The same, and fetched anew once it is older than `age`.
    pub fn get_within<T: DeserializeOwned + Send + Sync + 'static>(&mut self, path: &str, age: Duration) -> Seen<T> {
        let kind = TypeId::of::<T>();
        let due = match self.known(path, kind) {
            None => true,
            Some(k) if k.asked.is_some() => false,
            // After a failure it tries by itself, but not sixty times a second.
            Some(k) if k.trouble.as_ref().is_some_and(Trouble::no_line) => k.at.elapsed() > AGAIN,
            Some(k) => k.trouble.is_none() && k.at.elapsed() > age,
        };
        if due {
            self.fetch(path, kind, parse::<T>);
        }
        let Some(kept) = self.known(path, kind) else { return Seen { now: None, busy: true, trouble: None } };
        Seen { now: kept.now.as_ref().and_then(typed), busy: kept.asked.is_some(), trouble: kept.trouble.clone() }
    }

    fn known(&self, path: &str, kind: TypeId) -> Option<&Kept> {
        self.kept.get(path)?.iter().find(|k| k.kind == kind)
    }

    /// Takes the place of what is known in the same type.
    fn keep(&mut self, path: &str, kept: Kept) {
        let all = self.kept.entry(path.into()).or_default();
        match all.iter_mut().find(|k| k.kind == kept.kind) {
            Some(old) => *old = kept,
            None => all.push(kept),
        }
    }

    fn fetch(&mut self, path: &str, kind: TypeId, parse: Parse) {
        let id = self.number();
        let now = self.known(path, kind).and_then(|k| k.now.clone());
        self.keep(path, Kept { kind, now, trouble: None, asked: Some(id), at: Instant::now(), parse });
        self.out += 1;
        self.sent.insert(id, Sent { turn: self.turn, ticket: false, grows: false });
        self.asker.ask(id, Method::Get, path, None, parse);
    }

    /// Asks again for every known address that begins like this. What is known stays until then.
    pub fn refresh(&mut self, prefix: &str) {
        self.ask_again(|path, _| path.starts_with(prefix));
    }

    fn ask_again(&mut self, which: impl Fn(&str, TypeId) -> bool) {
        let all = self.kept.iter().flat_map(|(path, all)| all.iter().map(move |k| (path, k)));
        let due = all.filter(|(path, k)| which(path, k.kind)).map(|(path, k)| (path.clone(), k.kind, k.parse));
        for (path, kind, parse) in due.collect::<Vec<_>>() {
            self.fetch(&path, kind, parse);
        }
    }

    /// Nothing is known any more of the addresses that begin like this.
    pub fn forget(&mut self, prefix: &str) {
        self.kept.retain(|path, _| !path.starts_with(prefix));
    }

    /// An answer that came another way, as with the one to a purchase. Whoever reads the address in
    /// another type gets it from the server. An answer that is on its way may be older than this one and
    /// may know something else that is new: it is not waited for, and the address is asked anew.
    pub fn put<T: DeserializeOwned + Send + Sync + 'static>(&mut self, path: &str, value: T) {
        let (kind, now) = (TypeId::of::<T>(), Some(Arc::new(value) as Parsed));
        let busy = self.known(path, kind).is_some_and(|k| k.asked.is_some());
        self.keep(path, Kept { kind, now, trouble: None, asked: None, at: Instant::now(), parse: parse::<T> });
        self.ask_again(|other, of| other == path && (busy || of != kind));
    }

    /// Does something. `T` is what the server answers; `serde_json::Value` if that does not matter.
    pub fn send<T: DeserializeOwned + Send + Sync + 'static>(
        &mut self,
        method: Method,
        path: &str,
        body: &impl Serialize,
    ) -> Ticket {
        let id = self.number();
        // A page's own types, which have no reason to fail.
        let body = serde_json::to_vec(body).unwrap_or_default();
        self.out += 1;
        let grows = matches!(path, "/auth/guest" | "/auth/register" | "/auth/claim");
        self.sent.insert(id, Sent { turn: self.turn, ticket: true, grows });
        self.asker.ask(id, method, path, Some(body), parse::<T>);
        Ticket(id)
    }

    /// How it went, once. None until then. `T` must be the one it was sent with.
    pub fn answer<T: Send + Sync + 'static>(&mut self, ticket: Ticket) -> Option<Result<Arc<T>, Trouble>> {
        let (_, done) = self.done.remove(&ticket.0)?;
        Some(done.and_then(|any| typed(&any).ok_or_else(|| Trouble::lost("an answer of another kind"))))
    }

    /// The achievements that the answers since the last time named, by their ids.
    pub fn earned(&mut self) -> Vec<String> {
        std::mem::take(&mut self.earned)
    }

    /// Nothing is on its way.
    pub fn idle(&self) -> bool {
        self.out == 0
    }

    /// Who we are, as far as we know.
    pub fn me(&self) -> &Me {
        &self.me
    }

    /// Goes up when we become somebody else: the game's line has to be opened anew then, for it
    /// belongs to whoever opened it.
    pub fn turn(&self) -> u32 {
        self.turn
    }

    /// Goes up when what is ours is no longer theirs: a guest who signs up is still the same.
    pub fn person(&self) -> u32 {
        self.person
    }

    /// Whose account this is, once the server has said so of the cookie we have now: [`Desk::me`] goes on with
    /// the last name for a moment after somebody else signed in.
    pub fn account(&self) -> Option<&str> {
        self.me.user.as_ref().filter(|_| self.sure).map(|u| u.username.as_str())
    }

    /// The same number for as long as this server knows us by the same cookie, which cannot be read from it.
    /// None: we are nobody.
    pub fn mark(&self) -> Option<u64> {
        let mut hash = std::hash::DefaultHasher::new();
        (&self.base, self.session.token()?).hash(&mut hash);
        Some(hash.finish())
    }

    /// What the game's line has to send along, to be ours.
    pub fn cookie(&self) -> Option<String> {
        self.session.cookie()
    }

    /// Asks the server who we are.
    pub fn who(&mut self) {
        self.asking = Some(self.send::<Me>(Method::Get, "/auth/me", &()));
    }

    /// Once a frame.
    pub fn step(&mut self) {
        while let Some(Answer { id, result, feats, cookie }) = self.asker.next() {
            self.out -= 1;
            let sent = self.sent.remove(&id);
            // An answer to who we were. The one that makes us somebody else is none of those.
            let stale = sent.is_none_or(|s| s.turn != self.turn);
            if !stale {
                self.earned.extend(feats);
            }
            // Nobody is signed in by an answer that comes after they have signed out.
            // A cookie the server knows nothing of any more is as good as none.
            let over = self.sure && self.me.user.is_none() && !self.me.guest;
            let nobody = over || self.session.token().is_none();
            if self.session.heard(cookie.filter(|_| !stale)) {
                let same = sent.is_some_and(|s| s.grows) && (nobody || self.me.guest);
                self.person += u32::from(!same || self.session.token().is_none());
                self.become_somebody();
            }
            if let Some(kept) = self.kept.values_mut().flatten().find(|k| k.asked == Some(id)) {
                (kept.asked, kept.at) = (None, Instant::now());
                match result {
                    Ok(now) => (kept.now, kept.trouble) = (Some(now), None),
                    Err(e) => kept.trouble = Some(e),
                }
            } else if sent.is_some_and(|s| s.ticket) {
                let result = if stale { Err(self::stale()) } else { result };
                self.done.insert(id, (Instant::now(), result));
            }
            // Anything else was about what has been forgotten or asked again since.
        }
        self.done.retain(|_, (at, _)| at.elapsed() < FETCHED);
        if let Some(ticket) = self.asking
            && let Some(answer) = self.answer::<Me>(ticket)
        {
            self.asking = None;
            match answer {
                Ok(me) => {
                    (self.me, self.lost) = (Me { known: true, ..(*me).clone() }, None);
                    self.sure = true;
                }
                Err(e) => {
                    self.lost = e.no_line().then(Instant::now);
                    self.me.trouble = Some(e);
                }
            }
        }
        if self.lost.is_some_and(|at| at.elapsed() > AGAIN) {
            self.lost = None;
            self.who();
        }
    }

    /// The cookie is another one, or none.
    fn become_somebody(&mut self) {
        self.asker.wear(self.session.token());
        self.turn += 1;
        self.sure = false;
        // All of it may look different to somebody else, and none of it is theirs.
        self.kept.clear();
        self.earned.clear();
        for (_, unread) in self.done.values_mut() {
            *unread = Err(stale());
        }
        // Without a cookie we are nobody, whatever the server says. With a new one a name that was
        // there stays until it has said who that is.
        self.me = match self.session.token() {
            None => Me { known: true, ..Me::default() },
            Some(_) => Me { standing: Default::default(), ..self.me.clone() },
        };
        self.who();
    }

    /// We are nobody any more, on this computer and at once.
    pub fn forget_us(&mut self) {
        if self.session.forget() {
            self.person += 1;
            self.become_somebody();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_asked_once_and_known_from_then_on() {
        let said = [("/auth/me", r#"{ "user": { "username": "vex" }, "xp": 5 }"#), ("/list", "[1, 2]")];
        let mut desk = Desk::pretend(said.map(|(p, v)| (p.into(), serde_json::from_str(v).unwrap())).into());
        assert!(desk.get::<Vec<u8>>("/list").busy);
        assert!(!desk.me().known);
        desk.step();
        let seen = desk.get::<Vec<u8>>("/list");
        assert_eq!((seen.now.as_deref(), seen.busy), (Some(&vec![1, 2]), false));
        assert_eq!((desk.me().name(), desk.me().standing["xp"].as_u64()), (Some("vex"), Some(5)));
        desk.refresh("/li");
        let seen = desk.get::<Vec<u8>>("/list");
        assert!(seen.busy && seen.now.is_some(), "what was known stays until then");
        desk.step();
        desk.put("/list", vec![3u8]);
        assert_eq!(desk.get::<Vec<u8>>("/list").now.as_deref(), Some(&vec![3]));
        let sent = desk.send::<Vec<u8>>(Method::Post, "/list", &());
        assert!(desk.answer::<Vec<u8>>(sent).is_none());
        desk.step();
        assert_eq!(*desk.answer::<Vec<u8>>(sent).unwrap().unwrap(), [1, 2]);
        assert!(desk.answer::<Vec<u8>>(sent).is_none(), "once");
        assert!(desk.earned().is_empty());
        assert!(desk.get::<u8>("/nowhere").busy);
        // Another crate may read the same in its own way.
        assert!(desk.get::<Vec<f64>>("/list").busy);
        desk.step();
        assert_eq!(desk.get::<Vec<f64>>("/list").now.as_deref(), Some(&vec![1.0, 2.0]));
        assert_eq!(desk.get::<Vec<u8>>("/list").now.as_deref(), Some(&vec![3]));
        desk.put("/list", vec![4u8]);
        let (ours, theirs) = (desk.get::<Vec<u8>>("/list").busy, desk.get::<Vec<f64>>("/list").busy);
        assert_eq!((ours, theirs), (false, true), "theirs is asked for anew");
    }

    #[test]
    fn nothing_of_one_account_reaches_the_next() {
        let said = [("/auth/me", r#"{ "user": { "username": "vex" } }"#), ("/friends/add", "[1]")];
        let mut desk = Desk::pretend(said.map(|(p, v)| (p.into(), serde_json::from_str(v).unwrap())).into());
        desk.step();
        desk.session = Session::known("one");
        let sent = desk.send::<Vec<u8>>(Method::Post, "/friends/add", &());
        desk.put("/friends", vec![7u8]);
        desk.forget_us();
        assert!(desk.me().known && desk.me().user.is_none() && desk.cookie().is_none(), "at once");
        assert_eq!((desk.turn(), desk.kept.len()), (1, 0));
        desk.step();
        assert!(desk.answer::<Vec<u8>>(sent).unwrap().unwrap_err().stale());

        // One that was there already, and that nobody had read.
        desk.session = Session::known("two");
        let sent = desk.send::<Vec<u8>>(Method::Post, "/friends/add", &());
        desk.step();
        desk.forget_us();
        assert!(desk.answer::<Vec<u8>>(sent).unwrap().unwrap_err().stale());
    }

    #[test]
    fn a_late_sign_in_does_not_undo_a_sign_out() {
        let said = [("/auth/login", "{}"), ("/auth/me", r#"{ "user": null }"#)];
        let mut desk = Desk::pretend(said.map(|(p, v)| (p.into(), serde_json::from_str(v).unwrap())).into());
        desk.step();
        // Two were on their way, and one of them came and was taken back before the other.
        let late = desk.sign_in(&Sign::default());
        desk.session = Session::known("one");
        desk.forget_us();
        let cookie = || Some(ask::Cookie { asked: None, now: Some("two".into()) });
        desk.asker.cookie_for(late.0, cookie());
        desk.step();
        assert_eq!((desk.cookie(), desk.turn()), (None, 1));
        // The same answer in time does sign in.
        let now = desk.sign_in(&Sign::default());
        desk.asker.cookie_for(now.0, cookie());
        desk.step();
        assert!(desk.cookie().is_some() && desk.turn() == 2);
        assert!(desk.answer::<serde_json::Value>(now).unwrap().is_ok(), "the one that did it is no old one");
    }

    #[test]
    fn a_guest_who_signs_up_is_the_same_person_and_nobody_else_is() {
        let said = [
            ("/auth/me", r#"{ "user": null, "guest": true }"#),
            ("/auth/guest", "{}"),
            ("/auth/register", "{}"),
            ("/auth/login", "{}"),
        ];
        let mut desk = Desk::pretend(said.map(|(p, v)| (p.into(), serde_json::from_str(v).unwrap())).into());
        desk.step();
        let become_one = |desk: &mut Desk, sent: Ticket, old: Option<&str>, new: &str| {
            desk.asker.cookie_for(sent.0, Some(ask::Cookie { asked: old.map(Into::into), now: Some(new.into()) }));
            desk.step();
            desk.step();
            (desk.turn(), desk.person())
        };
        assert_eq!(desk.mark(), None);
        let sent = desk.be_guest("");
        assert_eq!(become_one(&mut desk, sent, None, "one"), (1, 0));
        let guest = desk.mark();
        assert!(guest.is_some() && desk.me().guest);
        let sent = desk.sign_up(&Sign::default());
        assert_eq!(become_one(&mut desk, sent, Some("one"), "two"), (2, 0));
        assert_ne!(desk.mark(), guest);
        let sent = desk.sign_in(&Sign::default());
        assert_eq!(become_one(&mut desk, sent, Some("two"), "three"), (3, 1));
        desk.forget_us();
        assert_eq!((desk.person(), desk.mark()), (2, None));
    }

    #[test]
    fn whoever_has_a_cookie_that_ran_out_is_nobody_and_becomes_a_guest_as_such() {
        let said = [("/auth/me", r#"{ "user": null }"#), ("/auth/guest", "{}"), ("/auth/login", "{}")];
        let mut desk = Desk::pretend(said.map(|(p, v)| (p.into(), serde_json::from_str(v).unwrap())).into());
        desk.session = Session::known("old");
        desk.step();
        let cookie = |old: &str, new: &str| Some(ask::Cookie { asked: Some(old.into()), now: Some(new.into()) });
        let sent = desk.be_guest("");
        desk.asker.cookie_for(sent.0, cookie("old", "new"));
        desk.step();
        assert_eq!((desk.turn(), desk.person()), (1, 0));
        // Whose account it was before is not whose it is now.
        desk.me.user = Some(User { username: "vex".into(), ..User::default() });
        desk.sure = true;
        assert_eq!(desk.account(), Some("vex"));
        let sent = desk.be_guest("");
        desk.asker.cookie_for(sent.0, cookie("new", "other"));
        desk.step();
        assert_eq!(desk.person(), 1, "it ran out, and a guest is not them");
        (desk.me.user, desk.sure) = (Some(User { username: "vex".into(), ..User::default() }), true);
        desk.become_somebody();
        assert_eq!((desk.me().name(), desk.account()), (Some("vex"), None), "until the server says who that is");
    }

    #[test]
    fn what_nobody_waits_for_is_not_kept() {
        let mut desk = Desk::pretend([("/list".into(), serde_json::json!([1]))].into());
        for _ in 0..50 {
            desk.get::<Vec<u8>>("/list");
            desk.refresh("/list");
            desk.put("/list", vec![2u8]);
            desk.step();
        }
        assert!(desk.done.is_empty() && desk.sent.len() <= 1, "{}", desk.sent.len());
        desk.refresh("/list");
        desk.put("/list", vec![2u8]);
        let seen = desk.get::<Vec<u8>>("/list");
        assert_eq!((seen.now.as_deref(), seen.busy), (Some(&vec![2]), true), "what is new there is still asked for");
    }

    #[test]
    fn the_pages_are_where_the_game_is() {
        assert_eq!(base("wss://instagib.win/ws/instagib"), "https://instagib.win/api");
        assert_eq!(base("ws://127.0.0.1:8788/ws/instagib"), "http://127.0.0.1:8788/api");
    }
}
