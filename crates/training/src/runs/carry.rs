//! Takes what [`Runs`] wants to know to the server, and back what it says.

use ig_desk::{Desk, Method, Ticket, Trouble};
use serde_json::{Value, json};

use super::post::Post;
use super::{Board, Place, Run, Runs, Said, Start, Want};
use crate::tables::tables;

const WEEKLY: &str = "/weekly";

#[derive(Debug, Default)]
pub(crate) struct Carry {
    asked: Vec<(Want, Ticket)>,
    post: Post,
}

impl Carry {
    /// Once a frame. True: the account these runs belong to is signed out.
    pub fn step(&mut self, runs: &mut Runs, desk: &mut Desk, now: f64, clock: f64) -> bool {
        runs.at(now, clock);
        self.asked.retain(|(want, ticket)| {
            let said = match want {
                Want::Look => desk.answer::<Board>(*ticket).map(|a| Said::Board(a.ok().map(|b| (*b).clone()))),
                Want::Start(n, _) => desk.answer::<Value>(*ticket).map(|a| Said::Start(*n, start(&a))),
                Want::Guest(n) => desk.answer::<Value>(*ticket).map(|_| Said::Guest(*n)),
                Want::Run(..) => None,
                Want::Stand(n, _) => {
                    desk.answer::<Board>(*ticket).map(|a| Said::Stand(*n, a.ok().map(|b| (*b).clone())))
                }
            };
            let waits = said.is_none();
            said.into_iter().for_each(|s| runs.said(s));
            waits
        });
        while let Some((n, (status, said))) = self.post.next() {
            runs.said(Said::Run(n, run(status, &said)));
        }
        let mut signed_out = false;
        for want in runs.due() {
            let ticket = match &want {
                Want::Look => desk.send::<Board>(Method::Get, WEEKLY, &()),
                Want::Start(_, week) => {
                    let body = json!({ "week": week, "rules": tables().weekly.rules });
                    desk.send::<Value>(Method::Post, "/weekly/start", &body)
                }
                Want::Run(n, ticket, tape) => {
                    self.post.send(desk, *n, ticket, tape.clone());
                    continue;
                }
                // An account the server knows nothing of any more: what they did is not for a guest.
                Want::Guest(_) if desk.account().is_some() => {
                    signed_out = true;
                    continue;
                }
                Want::Guest(_) => desk.be_guest(""),
                Want::Stand(_, week) => desk.send::<Board>(Method::Get, &format!("{WEEKLY}?week={week}"), &()),
            };
            self.asked.push((want, ticket));
        }
        signed_out
    }
}

fn start(answer: &Result<std::sync::Arc<Value>, Trouble>) -> Start {
    let trouble = match answer {
        Ok(said) => return said["ticket"].as_str().map_or(Start::No, |t| Start::Ticket(t.into())),
        Err(trouble) => trouble,
    };
    match trouble.error.as_str() {
        _ if trouble.no_line() || trouble.stale() => Start::Later,
        "rules" => Start::Rules,
        "week" => Start::Week(trouble.more["week"].as_i64()),
        "rate_limited" => Start::Later,
        // It was not the game that answered, as while the server is away.
        _ if trouble.more.is_null() => Start::Later,
        _ => Start::No,
    }
}

pub(super) fn run(status: u16, said: &Value) -> Run {
    if let Ok(me) = serde::Deserialize::deserialize(&said["me"]) {
        let me: Place = me;
        return Run::Taken { best: said["best"] == true, paid: said["paid"].as_u64().unwrap_or(0), me };
    }
    match said["error"].as_str() {
        Some("nobody") => Run::Nobody,
        Some("rules") => Run::Rules,
        _ if status == 0 => Run::Lost,
        _ if status == 429 || status >= 500 => Run::Later,
        _ => Run::Refused,
    }
}
