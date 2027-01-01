//! What the next levels bring, the goals of today and this week, achievements, and our numbers.
//! `src/screens/Progress.tsx`.

mod feats;
mod goals;
mod levels;
mod stats;

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket};
use ig_items::Loadout;
use ig_shell::kit::{self, symbols};
use ig_shell::{Ask, Cx};
use serde_json::json;

use crate::You;
use crate::parts::{backdrop, side_tabs, stand, waiting, why};
use crate::wire::{Claimed, FEATS, FeatsSaid, GOALS, GoalsSaid, PROFILE, ProfileSaid, SHEET, Sheet};
use feats::Feats;
use stats::Stats;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Rewards,
    Goals,
    Feats,
    Stats,
}

#[derive(Default)]
pub struct Progress {
    tab: Tab,
    /// The road was laid so that this level's next step can be seen.
    road_at: Option<u32>,
    feats: Feats,
    stats: Stats,
    /// What the robot wears beside the rewards, at this level and in these clothes of ours.
    tries: Option<((u32, u32), Option<Loadout>)>,
    /// A goal whose reward is on its way, and which.
    claim: Option<(Ticket, String)>,
    /// The goals were asked for anew because they had run out, at this time.
    turned: f64,
}

impl Progress {
    pub fn opened(&mut self, cx: &mut Cx) {
        *self = Progress { stats: Stats::default(), ..Progress::default() };
        for path in [PROFILE, GOALS, FEATS, SHEET] {
            cx.desk.refresh(path);
        }
    }

    /// The reward of a goal came, or did not.
    pub fn step(&mut self, cx: &mut Cx) {
        let Some((ticket, _)) = self.claim else { return };
        let Some(answer) = cx.desk.answer::<Claimed>(ticket) else { return };
        self.claim = None;
        match answer {
            Ok(c) => {
                cx.ask(Ask::Tell(format!("Reward claimed · +{} XP · +{} coins", c.xp_gained, c.credits_gained)));
                // Ours and those of other pages.
                for path in ["/profile", "/challenges", "/cases"] {
                    cx.desk.refresh(path);
                }
            }
            Err(t) if t.no_line() => cx.ask(Ask::Tell("Network error.".into())),
            Err(t) if t.status == 429 => cx.ask(Ask::Tell(why(&t).into())),
            Err(_) => cx.ask(Ask::Tell("Could not claim that reward.".into())),
        }
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, you: &You) {
        let kit::Room { w, h, edge } = kit::room(ui);
        backdrop(ui);
        let profile = cx.desk.get::<ProfileSaid>(PROFILE);
        let goals = cx.desk.get::<GoalsSaid>(GOALS);
        if let Some(g) = &goals.now {
            let ends = g.resets_at.daily;
            // The goals of the next day are there a moment after the last one ended.
            if ends > 0.0 && cx.clock > ends + 1500.0 && ends != self.turned {
                self.turned = ends;
                cx.desk.refresh(GOALS);
            }
        }
        if self.tab != Tab::Stats {
            let now = profile.now.as_ref().filter(|_| self.tab == Tab::Rewards);
            let tries = now.and_then(|p| {
                let of = (p.profile.level, you.turn);
                if self.tries.as_ref().is_none_or(|t| t.0 != of) {
                    self.tries = Some((of, levels::try_on(&you.looks, of.0)));
                }
                self.tries.as_ref()?.1.as_ref()
            });
            stand(ui, cx, &you.name, tries.unwrap_or(&you.looks), vec2(edge + 148.0, h - 18.0), 318.0);
        }
        if kit::top_bar(ui, "Progress") {
            cx.ask(Ask::Back);
        }
        let ready = goals.now.as_ref().map_or(0, |g| goals::ready(&g.challenges));
        block().at(edge, 112.0).show(ui, |ui| {
            let tabs = [
                (Tab::Rewards, symbols::GIFT, "Rewards", 0),
                (Tab::Goals, symbols::TARGET, "Goals", ready),
                (Tab::Feats, symbols::CROWN, "Achievements", 0),
                (Tab::Stats, symbols::BARS, "Stats", 0),
            ];
            side_tabs(ui, 212.0, &mut self.tab, &tabs);
        });

        let left = edge + 300.0;
        let main = col().at(left, 104.0).size(w - left - edge, h - 104.0);
        main.show(ui, |ui| {
            let Some(profile_now) = profile.now else {
                if waiting(ui, profile.trouble.as_ref()) {
                    cx.desk.refresh(PROFILE);
                    cx.desk.refresh(GOALS);
                }
                return;
            };
            let p = &profile_now.profile;
            match self.tab {
                Tab::Rewards => levels::view(ui, p, &you.name, &mut self.road_at, h - 104.0),
                Tab::Goals => match &goals.now {
                    Some(g) => {
                        let busy = self.claim.as_ref().map(|(_, id)| id.as_str());
                        // One after the other: each answer says what it gave.
                        let pressed = goals::view(ui, g, cx.clock, busy).filter(|_| self.claim.is_none());
                        if let Some(id) = pressed {
                            let sent = cx.desk.send::<Claimed>(Method::Post, "/challenges/claim", &json!({ "id": id }));
                            self.claim = Some((sent, id));
                        }
                    }
                    None => {
                        if waiting(ui, goals.trouble.as_ref()) {
                            cx.desk.refresh(GOALS);
                        }
                    }
                },
                Tab::Feats => {
                    let said = cx.desk.get::<FeatsSaid>(FEATS);
                    self.feats.look(said.now.as_ref());
                    if said.now.is_some() {
                        self.feats.view(ui, w - left - edge);
                    } else if waiting(ui, said.trouble.as_ref()) {
                        cx.desk.refresh(FEATS);
                    }
                }
                Tab::Stats => {
                    // Guests have no card, and the server says so.
                    let sheet = if cx.desk.me().signed_in() { cx.desk.get::<Sheet>(SHEET).now } else { None };
                    self.stats.look(sheet.as_ref(), p);
                    self.stats.view(ui);
                }
            }
        });
    }
}

/// The same answer as the one before.
pub fn same<T>(a: Option<&Arc<T>>, b: &Option<Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
