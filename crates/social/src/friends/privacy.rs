//! Who may ask us, who sees us, and who is blocked.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, GROUP, MID, slab};
use serde_json::json;

use super::list::{Act, Friends, List};
use super::person::small;
use crate::parts;

/// True once it is closed.
pub fn sheet(ui: &mut Ui, cx: &mut Cx, list: &List, friends: &mut Friends) -> bool {
    let mut done = false;
    let closed = parts::sheet(ui, "friends-privacy", 440.0, 26.0, |ui| {
        parts::title(ui, "Privacy", 52.0);
        col().show(ui, |ui| {
            let mut asked = !list.settings.refuse_requests;
            if kit::switch(ui, "Requests", &mut asked) {
                friends.set(cx, json!({ "refuseRequests": !asked }));
            }
            let mut hidden = list.settings.appear_offline;
            if kit::switch(ui, "Appear offline", &mut hidden) {
                friends.set(cx, json!({ "appearOffline": hidden }));
            }
        });
        if !list.blocked.is_empty() {
            col().gap(10.0).show(ui, |ui| {
                kit::on_picture("Blocked", GROUP).show(ui);
                parts::scroller(ui, "blocked", col().gap(6.0).max_height(260.0).pads(0.0, 0.0, 8.0, 6.0), |ui| {
                    for b in &list.blocked {
                        let line = row().key(&b.name).height(48.0).rigid().justify(Justify::Between);
                        line.show(ui, |ui| {
                            kit::on_picture(&b.name, MID).max_lines(1).show(ui);
                            if small("unblock", "Unblock").margin_top(-5.0).show(ui).clicked {
                                friends.act(cx, Act::Unblock, &b.name);
                            }
                        });
                    }
                });
            });
        }
        row().show(ui, |ui| done = slab("Done").show(ui).clicked);
    });
    done || closed
}
