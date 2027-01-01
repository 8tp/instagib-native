//! What the pages say about versions, in words.

use aim_update::{Facts, Stage, Version};

use super::{COMMIT, VERSION};

/// What a button of a page can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Is there a newer version? Also once more, of one that did not run here.
    Look,
    /// What is known of new versions from before is damaged, and the player wants to go on without it.
    Afresh,
    /// Close, and come back as this version, which lies here.
    Restart(Version),
    /// Shows where to fetch it by hand.
    Fetch,
    /// Shows whose work is in the game.
    Licences,
    /// Shows the folder with the notes of crashes.
    Notes,
    /// The player has read that there is a note.
    Dismiss,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// "Version 0.1.0 is the newest".
    pub line: String,
    /// What can be done about it, and what its button says.
    pub press: Option<(Press, &'static str)>,
    /// A new version lies here or has to be fetched: worth a word on the first page.
    pub waits: bool,
    /// The server plays by newer rules than this version.
    pub behind: bool,
    /// When the server last said what is out, in seconds since 1970. An answer that somebody holds back
    /// shows here.
    pub answered: Option<u64>,
    /// What is new, a line each: in that version, or else in this one.
    pub news: Vec<String>,
    /// The game broke since it was last open, and there is a note of it.
    pub fault: bool,
    /// This version does not run well here, and the one before it could not come back.
    pub stuck: bool,
}

impl State {
    /// `can_be_new`: somebody can be asked whether there is a newer one.
    pub(super) fn new(can_be_new: bool) -> State {
        let line = if COMMIT == "dev" { format!("Version {VERSION}") } else { format!("Version {VERSION} ({COMMIT})") };
        let press = can_be_new.then_some((Press::Look, "Look for a newer one"));
        State { line, press, ..State::default() }
    }

    /// `can_leave`: nobody is in a match or on the way to one.
    pub(super) fn follow(&mut self, stage: &Stage, facts: &Facts, can_leave: bool) {
        let quiet = State::new(true);
        let (line, press) = match stage {
            Stage::Unknown => (quiet.line, quiet.press),
            Stage::Looking => ("Looking for a newer version".into(), None),
            Stage::Current => (format!("Version {VERSION} is the newest"), quiet.press),
            // A page puts "The server plays by newer rules" in front of it.
            Stage::Held { version } => (format!("Version {version} is held back for now"), quiet.press),
            Stage::Loading { version, percent } => (format!("Version {version} is on its way: {percent} %"), None),
            Stage::Ready { version, .. } if !can_leave => {
                (format!("Version {version} is here, and can start between two matches"), None)
            }
            Stage::Ready { version, .. } => {
                (format!("Version {version} is here"), Some((Press::Restart(*version), "Start it now")))
            }
            Stage::Found { version, .. } => (format!("Version {version} is out"), Some((Press::Look, "Get it"))),
            Stage::Out { version, .. } => (format!("Version {version} is out"), Some((Press::Fetch, "Fetch it"))),
            Stage::Restarting { version } => (format!("Version {version} starts"), None),
            Stage::GivenUp { version } => {
                (format!("Version {version} did not run here"), Some((Press::Look, "Try it again")))
            }
            Stage::NotKept => {
                ("A new version could not be kept here. Is the disk full?".into(), Some((Press::Look, "Try it again")))
            }
            Stage::Failed => ("The server did not answer".into(), Some((Press::Look, "Ask again"))),
            Stage::Damaged => {
                let line = "What was known here of new versions is damaged, so none is fetched";
                (line.into(), Some((Press::Afresh, "Begin again")))
            }
        };
        (self.line, self.press) = (line, press);
        let next = match stage {
            Stage::Ready { notes, .. } | Stage::Found { notes, .. } | Stage::Out { notes, .. } => Some(notes),
            _ => None,
        };
        self.waits = next.is_some();
        (self.behind, self.answered) = (facts.is_behind, facts.answered);
        self.news = next.or(facts.news.as_ref()).map(|notes| notes.en.clone()).unwrap_or_default();
    }
}

#[test]
fn a_page_says_what_can_be_done() {
    use aim_update::Notes;
    let (version, mut state) = (Version(9, 0, 1), State::new(true));
    let notes = |line: &str| Notes { en: vec![line.into()], ..Notes::default() };
    let facts = Facts { news: Some(notes("old")), ..Facts::default() };
    let mut after = |stage: Stage| {
        state.follow(&stage, &facts, true);
        (state.line.clone(), state.press.map(|p| p.0), state.waits, state.news[0].clone())
    };
    let ready = after(Stage::Ready { version, notes: notes("new") });
    assert_eq!(ready, ("Version 9.0.1 is here".into(), Some(Press::Restart(version)), true, "new".into()));
    let out = after(Stage::Out { version, notes: notes("new"), tried: true });
    assert_eq!(out, ("Version 9.0.1 is out".into(), Some(Press::Fetch), true, "new".into()));
    let found = after(Stage::Found { version, notes: notes("new") });
    assert_eq!(found, ("Version 9.0.1 is out".into(), Some(Press::Look), true, "new".into()));
    let loading = after(Stage::Loading { version, percent: 7 });
    assert_eq!(loading, ("Version 9.0.1 is on its way: 7 %".into(), None, false, "old".into()));
    assert_eq!(after(Stage::GivenUp { version }).1, Some(Press::Look), "the player may want it all the same");
    let full = after(Stage::NotKept);
    assert!(full.0.contains("disk") && full.1 == Some(Press::Look), "not as if nobody had answered");
    assert!(!after(Stage::Held { version }).0.contains("newest"), "it does not fit the server");
    assert_eq!(after(Stage::Damaged).1, Some(Press::Afresh), "nobody else can mend it");
    state.follow(&Stage::Ready { version, notes: notes("new") }, &facts, false);
    assert_eq!((state.press, state.waits), (None, true), "nobody is taken out of a match");
    assert_eq!(State::new(false).press, None, "nobody to ask");
}
