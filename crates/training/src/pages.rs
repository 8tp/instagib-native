//! [`Training`]: the page that leads into the range, what the range shows over the match, and the errands
//! of both: the small file with the bests, and the server.

use aim_ui::input::KeyPress;
use aim_ui::prelude::*;
use aim_ui::widgets::Bind;
use ig_shell::{Ask, Cx, Page, Pages};

use crate::hud::{self, Hud};
use crate::link::{Link, Shared, told};
use crate::range::Way;

/// Another page may say here what the range is to begin with, before it opens this one: "first", for
/// somebody who has never played.
const WAY: &str = "training-way";

#[derive(Debug, Default)]
pub struct Training {
    link: Link,
    hud: Hud,
    /// The page before this one.
    last: Option<Page>,
}

impl Training {
    /// For whoever runs the match. Take it before the pages are put away in their box.
    pub fn link(&self) -> Link {
        self.link.clone()
    }

    fn lead(&self, cx: &mut Cx, way: Way) {
        let mut shared = self.link.0.borrow_mut();
        // One that is open goes on, as from the menu of the match.
        match (&mut shared.range, way) {
            (Some(range), Way::Drill(drill)) if range.weekly.is_none() => range.start(drill),
            (Some(range), Way::Hub) if range.weekly.is_none() => range.to_hub(),
            _ => shared.wanted = Some(way),
        }
        cx.ask(Ask::Resume);
    }
}

impl Pages for Training {
    fn has(&self, page: Page) -> bool {
        page == Page::Training
    }

    fn view(&mut self, _page: Page, ui: &mut Ui, cx: &mut Cx) {
        let chosen = self.link.0.borrow().store().and_then(|store| hud::page(ui, cx, store));
        if let Some(drill) = chosen {
            self.lead(cx, drill.map_or(Way::Hub, Way::Drill));
        }
    }

    fn over(&mut self, page: Page, ui: &mut Ui, _cx: &mut Cx) {
        if page != Page::Match {
            return;
        }
        if let Some(range) = &self.link.0.borrow().range {
            self.hud.view(ui, range);
        }
    }

    fn key(&mut self, press: &KeyPress, _cx: &mut Cx) -> bool {
        let mut shared = self.link.0.borrow_mut();
        let Some(range) = shared.range.as_mut().filter(|_| press.down && !press.repeat) else { return false };
        range.press(Bind::Key(press.code))
    }

    fn step(&mut self, _dt: f32, cx: &mut Cx) {
        self.link.0.borrow_mut().step(cx);
    }

    fn opened(&mut self, page: Page, cx: &mut Cx) {
        self.link.0.borrow_mut().look(cx);
        let last = self.last.replace(page);
        if page != Page::Training {
            return;
        }
        let way: String = cx.keep.read(WAY);
        if !way.is_empty() {
            cx.keep.write(WAY, &"");
        }
        if way == "first" {
            self.lead(cx, Way::First);
        } else if last == Some(Page::Weekly) {
            self.lead(cx, Way::Weekly);
        }
    }
}

impl Shared {
    /// What the next range begins with.
    fn look(&mut self, cx: &mut Cx) {
        self.load(cx.keep);
        self.clock = cx.clock;
        let me = cx.desk.me();
        let name = me.name().filter(|_| me.signed_in()).unwrap_or_default();
        if self.name != name {
            self.name = name.into();
        }
    }

    fn step(&mut self, cx: &mut Cx) {
        self.look(cx);
        self.sort_runs(cx.keep, cx.desk, cx.now, cx.clock);
        // A run that was sent as we left arrives all the same.
        let (mut ended, mut signed_out) = (false, false);
        self.left.retain_mut(|(runs, carry)| {
            signed_out |= carry.step(runs, cx.desk, cx.now, cx.clock);
            if !runs.is_sending() {
                ended = true;
                cx.asks.extend(runs.news().and_then(told).map(Ask::Tell));
            }
            runs.is_sending()
        });
        if std::mem::take(&mut self.save)
            && let Some(store) = self.store()
        {
            store.save(cx.keep);
        }
        if let Some(range) = &mut self.range {
            range.clock = cx.clock;
            if let Some(weekly) = &mut range.weekly {
                weekly.call(&self.name);
                signed_out |= self.carry.step(weekly, cx.desk, cx.now, cx.clock);
                if weekly.again() {
                    range.start_weekly();
                }
            }
        }
        if signed_out {
            self.signed_out(cx.desk);
        }
        self.keep_runs(cx.keep, cx.now, ended);
        let Some(range) = &mut self.range else { return };
        let errands = std::mem::take(&mut range.errands);
        if errands.save {
            range.store.save(cx.keep);
        }
        if errands.sign_up {
            cx.open(Page::Account);
        }
    }
}
