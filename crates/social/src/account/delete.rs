//! Deleting the account, for good. `src/screens/live/DeleteAccount.tsx`.

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket};
use ig_shell::Cx;
use ig_shell::kit::{self, LABEL, slab};
use serde_json::{Value, json};

use super::says;
use crate::parts::{self, entry, red};

#[derive(Default)]
pub struct Delete {
    password: String,
    wrong: Option<&'static str>,
    asked: Option<Ticket>,
    begun: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    Kept,
    Gone,
}

impl Delete {
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, name: &str) -> Option<Came> {
        if let Some(said) = self.asked.and_then(|t| cx.desk.answer::<Value>(t)) {
            self.asked = None;
            match said {
                Ok(_) => return Some(Came::Gone),
                Err(why) => self.wrong = Some(says::delete(&why)),
            }
        }
        let busy = self.asked.is_some();
        let (mut go, mut keep) = (false, false);
        let field = entry("delete-password", "Password");
        if !self.begun {
            self.begun = true;
            ui.focus(field.id());
        }
        let closed = parts::sheet(ui, "delete-account", 620.0, 26.0, |ui| {
            parts::title(ui, &format!("Delete {name}?"), 52.0);
            let gone = "Your items, coins, stats and friends are gone for good. Nobody can take the name for 30 days.";
            kit::on_picture(gone, LABEL).max_lines(4).show(ui);
            let typed = field.secret().wrong(self.wrong).show(ui, &mut self.password);
            if typed.changed {
                self.wrong = None;
            }
            row().gap(14.0).show(ui, |ui| {
                let off = self.password.is_empty();
                go = red("delete-for-good", "Delete").off(off).busy(busy).show(ui) || typed.sent;
                keep = slab("Cancel").off(busy).show(ui).clicked;
            });
        });
        if go && !busy && !self.password.is_empty() {
            self.wrong = None;
            let body = json!({ "password": self.password });
            self.asked = Some(cx.desk.send::<Value>(Method::Post, "/auth/delete", &body));
        }
        ((keep || closed) && !busy).then_some(Came::Kept)
    }
}
