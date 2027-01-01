//! A run that is done and not at the server yet, as a file: the program may be closed right after the last
//! shot, or end by itself. The next one sends it, if it is soon enough, and if whoever did it is here.

use std::sync::Arc;

use ig_desk::Desk;
use serde::{Deserialize, Serialize};

use super::{GRACE, Runs, Sent, Ticket, Try, WeekNews, length, over};
use crate::weekly::Weekly;

/// Who did it, and for which server.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Owner {
    pub(super) site: String,
    /// [`Desk::mark`]. None: nobody yet.
    pub(super) who: Option<u64>,
    /// Of their account: that is still theirs when they sign in anew, and the cookie is another one then.
    pub(super) name: Option<String>,
}

impl Owner {
    pub fn of(desk: &Desk) -> Owner {
        Owner { site: desk.site().into(), who: desk.mark(), name: desk.account().map(Into::into) }
    }

    /// The same one, and nothing new is known of them.
    pub fn is(&self, desk: &Desk) -> bool {
        self.who == desk.mark() && self.name.as_deref() == desk.account() && self.site == desk.site()
    }

    /// One with an account is known by that alone, and only once the server has said whose the cookie is.
    fn did(&self, kept: &Kept) -> bool {
        self.site == kept.site && if kept.name.is_some() { self.name == kept.name } else { self.who == kept.who }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub(crate) struct Kept {
    site: String,
    who: Option<u64>,
    #[serde(default)]
    name: Option<String>,
    week: i64,
    points: i64,
    /// Empty: the server had given none yet.
    ticket: String,
    #[serde(with = "letters")]
    tape: Arc<[u8]>,
}

/// Two letters for each byte.
mod letters {
    use std::sync::Arc;

    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(tape: &Arc<[u8]>, to: S) -> Result<S::Ok, S::Error> {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut text = String::with_capacity(tape.len() * 2);
        for b in tape.iter() {
            text.extend([b >> 4, b & 15].map(|d| DIGITS[usize::from(d)] as char));
        }
        to.serialize_str(&text)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Arc<[u8]>, D::Error> {
        read(&String::deserialize(from)?).ok_or_else(|| D::Error::custom("not a tape"))
    }

    fn read(text: &str) -> Option<Arc<[u8]>> {
        let digits = text.bytes().map(|b| (b as char).to_digit(16)).collect::<Option<Vec<u32>>>()?;
        let pairs = digits.len().is_multiple_of(2).then(|| digits.as_chunks::<2>().0)?;
        Some(pairs.iter().map(|[a, b]| (a * 16 + b) as u8).collect())
    }
}

impl Kept {
    /// None: that one is still going on.
    pub(super) fn of(t: &Try, owner: &Owner) -> Option<Kept> {
        let Owner { site, who, name } = owner.clone();
        let (tape, _) = t.tape.as_ref()?;
        let ticket = match &t.ticket {
            Ticket::Here(ticket, _) => ticket.clone(),
            Ticket::None => return None,
            Ticket::Due(..) | Ticket::Asked(_) => String::new(),
        };
        Some(Kept { site, who, name, week: t.week.week, points: t.points, ticket, tape: tape.clone() })
    }

    /// Nothing in it that the server would not have written.
    pub fn is_sound(&self) -> bool {
        let ticket = self.ticket.bytes().all(|b| b.is_ascii_graphic() && b != b'&')
            && (self.ticket.is_empty() || over(&self.ticket, &self.tape).is_some());
        ticket && self.tape.len() >= 5 && (0..1_000_000).contains(&self.week)
    }

    /// The server does not take it longer than that: `now` is seconds since the program began, and it was over
    /// before that. Without a ticket there is no end to it but that of the week, which the server sees to.
    pub fn until(&self, now: f64) -> f64 {
        if self.ticket.is_empty() { f64::MAX } else { now + length(&self.tape).max(0.0) + GRACE }
    }

    pub fn is_of(&self, owner: &Owner) -> bool {
        owner.did(self)
    }

    /// One that waits for its ticket belongs to a week that is long over.
    pub fn is_old(&self, week: i64) -> bool {
        (self.week - week).abs() > 1
    }
}

impl Runs {
    /// True: [`Runs::keep`] gives something else than before. Says so once.
    pub(crate) fn changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// What is on its way.
    pub(crate) fn keep<'a>(&'a self, owner: &'a Owner) -> impl Iterator<Item = Kept> + 'a {
        self.open.iter().filter_map(move |t| Kept::of(t, owner))
    }

    /// Goes on with one that was put away. It may have arrived, so that is asked first, from `at` on.
    /// `until`: what [`Kept::until`] said then. `clock`: as the server has it.
    pub(crate) fn back(kept: &Kept, until: f64, at: f64, clock: f64) -> Runs {
        let (ticket, sent) = if kept.ticket.is_empty() {
            (Ticket::Due(0, at), Sent::Waits)
        } else {
            let came = until - GRACE - length(&kept.tape);
            (Ticket::Here(kept.ticket.clone(), came), Sent::Doubt(0, at))
        };
        let lost = !kept.ticket.is_empty();
        let tape = Some((kept.tape.clone(), sent));
        let open = vec![Try { n: 1, week: Weekly::of(kept.week), ticket, tape, points: kept.points, lost }];
        Runs { tries: 1, now: at, clock, news: Some(WeekNews::Saving), open, ..Runs::default() }
    }
}
