//! Every achievement with its medal, and how far we are with each.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_shell::kit::{self, CREAM, GROUP, LABEL, TEXT, pick};

use crate::art::medal_of;
use crate::card::medal;
use crate::known::known;
use crate::parts::{bar, nothing, scroller};
use crate::progress::same;
use crate::wire::FeatsSaid;

/// At most so many that are almost there.
const CLOSE: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Show {
    #[default]
    All,
    Close,
    Got,
}

/// One of them, ready to be shown.
struct One {
    id: &'static str,
    name: &'static str,
    how: &'static str,
    /// Its group, in the order the groups have.
    cat: usize,
    got: bool,
    share: f32,
    /// "3 of 10", when there is a way to go.
    far: Option<String>,
}

#[derive(Default)]
pub struct Feats {
    show: Show,
    from: Option<Arc<FeatsSaid>>,
    all: Vec<One>,
    /// "12 of 95", hidden ones counted.
    count: String,
}

impl Feats {
    pub fn look(&mut self, said: Option<&Arc<FeatsSaid>>) {
        if same(said, &self.from) {
            return;
        }
        self.from = said.cloned();
        let Some(said) = said else { return };
        self.all = said.list.iter().filter_map(|now| one(&now.id, now.have, now.at.is_some())).collect();
        let got = self.all.iter().filter(|f| f.got).count();
        self.count = format!("{got} of {}", self.all.len() + said.hidden_left);
    }

    /// Which are shown, and in what order.
    fn shown(&self) -> Vec<&One> {
        match self.show {
            Show::All => self.all.iter().collect(),
            Show::Got => self.all.iter().filter(|f| f.got).collect(),
            Show::Close => {
                let mut near: Vec<_> = self.all.iter().filter(|f| !f.got && f.share > 0.0).collect();
                near.sort_by(|a, b| b.share.total_cmp(&a.share));
                near.truncate(CLOSE);
                near
            }
        }
    }

    pub fn view(&mut self, ui: &mut Ui, wide: f32) {
        row().margin_bottom(18.0).rigid().show(ui, |ui| {
            let choices = [(Show::All, None, "All"), (Show::Close, None, "Almost there"), (Show::Got, None, "Earned")];
            if pick(ui, &mut self.show, &choices) {
                ui.scroll_to(Id::global("career-feats"), Vec2::ZERO, false);
            }
            spring(ui);
            kit::on_picture(&self.count, GROUP).show(ui);
        });
        let list = self.shown();
        if list.is_empty() {
            nothing(ui, "None yet", |_| ());
            return;
        }
        // The bar of the list stands in the margin.
        let el = col().expand(1.0).width(wide + 16.0).pads(0.0, 0.0, 16.0, 44.0);
        scroller(ui, Id::global("career-feats"), el, |ui| {
            if self.show == Show::Close {
                return group(ui, &list);
            }
            let mut first = true;
            for (n, cat) in known().feats.cats.iter().enumerate() {
                let here: Vec<&One> = list.iter().copied().filter(|f| f.cat == n).collect();
                if here.is_empty() {
                    continue;
                }
                let el = col().key(&cat.id).rigid().margin_top(if first { 0.0 } else { 28.0 }).gap(16.0);
                el.show(ui, |ui| {
                    kit::on_picture(&cat.label, GROUP).show(ui);
                    group(ui, &here);
                });
                first = false;
            }
        });
    }
}

fn one(id: &str, have: f64, got: bool) -> Option<One> {
    let known = known();
    let f = known.feat(id)?;
    let cat = known.feats.cats.iter().position(|c| c.id == f.cat)?;
    let have = have.min(f.goal);
    let far = (!got && f.goal > 1.0).then(|| format!("{} of {}", f.say(have), f.say(f.goal)));
    Some(One { id: &f.id, name: &f.name, how: &f.how, cat, got, share: (have / f.goal) as f32, far })
}

fn group(ui: &mut Ui, list: &[&One]) {
    grid_fill(300.0).gaps(26.0, 24.0).rigid().show(ui, |ui| {
        for f in list {
            row().key(f.id).gap(16.0).align(Align::Start).show(ui, |ui| {
                if let Some(art) = medal_of(f.id, f.got) {
                    medal(ui, art, 76.0);
                }
                col().expand(1.0).gap(4.0).pads(0.0, 12.0, 0.0, 0.0).show(ui, |ui| {
                    kit::on_picture(f.name, LABEL).show(ui);
                    let small = TextStyle { line_height: 1.2, ..TEXT };
                    kit::on_picture(f.how, small).color(CREAM.alpha(0.85)).max_lines(3).show(ui);
                    let Some(far) = &f.far else { return };
                    row().gap(10.0).show(ui, |ui| {
                        bar(ui, block().expand(1.0).height(9.0), f.share);
                        kit::on_picture(far, small).color(CREAM.alpha(0.85)).show(ui);
                    });
                });
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said() -> Arc<FeatsSaid> {
        // From `GET /api/achievements`, for tester.
        let text = r#"{ "list": [
            { "id": "first_frag", "at": 1798074747557, "have": 1, "share": 0.011 },
            { "id": "frags_500", "have": 423, "share": 0 },
            { "id": "acc_35", "have": 0.48, "share": 0 },
            { "id": "far_1", "have": 0, "share": 0 },
            { "id": "of_a_later_version", "have": 3 }], "hiddenLeft": 4 }"#;
        Arc::new(serde_json::from_str(text).unwrap())
    }

    #[test]
    fn what_is_almost_there_comes_by_how_far_it_is() {
        let mut f = Feats::default();
        f.look(Some(&said()));
        assert_eq!((f.all.len(), f.count.as_str()), (4, "1 of 8"));
        assert_eq!(f.all[1].far.as_deref(), Some("423 of 500"));
        let ids = |f: &Feats| f.shown().iter().map(|f| f.id).collect::<Vec<_>>();
        f.show = Show::Close;
        assert_eq!(ids(&f), ["frags_500", "acc_35"]);
        f.show = Show::Got;
        assert_eq!(ids(&f), ["first_frag"]);
    }
}
