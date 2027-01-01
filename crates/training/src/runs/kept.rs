//! A run that is done and not at the server yet, as a file: the program may be closed right after the last
//! shot, or end by itself. The next one sends it, if it is soon enough.

use serde::{Deserialize, Serialize};

use super::{Runs, Sent, Ticket, Try, WeekNews, until};
use crate::weekly::Weekly;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Kept {
    /// The server it is for, and who did it: [`ig_desk::Desk::mark`].
    site: String,
    who: Option<u64>,
    week: i64,
    points: i64,
    ticket: String,
    /// Two letters for each byte.
    tape: String,
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    let digits = text.bytes().map(|b| (b as char).to_digit(16)).collect::<Option<Vec<u32>>>()?;
    digits.len().is_multiple_of(2).then(|| digits.as_chunks::<2>().0.iter().map(|[a, b]| (a * 16 + b) as u8).collect())
}

impl Runs {
    /// True: [`Runs::keep`] gives something else than before. Says so once.
    pub(crate) fn changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// What is on its way.
    pub(crate) fn keep<'a>(&'a self, site: &'a str, who: Option<u64>) -> impl Iterator<Item = Kept> + 'a {
        self.open.iter().filter_map(move |t| {
            let (Ticket::Here(ticket, _), Some((tape, _))) = (&t.ticket, &t.tape) else { return None };
            Some(Kept {
                site: site.into(),
                who,
                week: t.week.week,
                points: t.points,
                ticket: ticket.clone(),
                tape: tape.iter().map(|b| format!("{b:02x}")).collect(),
            })
        })
    }

    /// Goes on with one of an earlier time. It may have arrived, so that is asked first. `clock`: as the
    /// server has it. None: somebody else's, or nothing one could read.
    pub(crate) fn back(kept: &Kept, site: &str, who: Option<u64>, clock: f64) -> Option<Runs> {
        if kept.site != site || kept.who != who {
            return None;
        }
        let tape = bytes(&kept.tape)?;
        let sound =
            until(&kept.ticket, &tape).is_some() && kept.ticket.bytes().all(|b| b.is_ascii_graphic() && b != b'&');
        let week = Weekly::of(kept.week);
        sound.then(|| Runs {
            tries: 1,
            clock,
            news: Some(WeekNews::Saving),
            open: vec![Try {
                n: 1,
                week,
                from: 0.0,
                ticket: Ticket::Here(kept.ticket.clone(), 0.0),
                tape: Some((tape.into(), Sent::Doubt(0, 0.0))),
                points: kept.points,
            }],
            ..Runs::default()
        })
    }
}
