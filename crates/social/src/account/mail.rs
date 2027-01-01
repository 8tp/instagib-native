//! The address on the account: seen shortened, changed with the password. `AccountEmail.tsx`.

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket};
use ig_shell::kit::{self, CREAM, LABEL, LABEL_L, TEXT, Tone, slab};
use ig_shell::{Ask, Cx};
use serde::Deserialize;
use serde_json::{Value, json};

use super::address;
use super::form::hint;
use super::says::{self, At, Says};
use crate::parts::{self, entry, red};

const PATH: &str = "/auth/email";

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Mail {
    /// As "h…@g….com".
    pub email: Option<String>,
    /// It can bring back a lost password.
    #[serde(default)]
    pub reset: bool,
}

/// An address that is being changed.
#[derive(Default)]
pub struct Change {
    remove: bool,
    email: String,
    meant: Option<String>,
    password: String,
    wrong: Option<Says>,
    /// And what it is changed to, which the field may no longer say.
    asked: Option<(Ticket, String)>,
    begun: bool,
}

/// Nothing where an address is for nothing (admins have none), or while the server is silent. One
/// that is stored can always be taken off.
pub fn line(ui: &mut Ui, cx: &mut Cx) -> Option<Change> {
    let mail = cx.desk.get::<Mail>(PATH).now.filter(|m| m.reset || m.email.is_some())?;
    let mut change = None;
    col().gap(6.0).pads(0.0, 20.0, 0.0, 12.0).show(ui, |ui| {
        row().gap(18.0).justify(Justify::Between).show(ui, |ui| {
            kit::on_picture("Email", LABEL).show(ui);
            let now = kit::on_picture(mail.email.as_deref().unwrap_or("None"), LABEL);
            now.color(CREAM.alpha(0.85)).max_lines(1).show(ui);
        });
        if mail.email.is_none() {
            kit::on_picture("The only way back in if you forget your password.", TEXT).max_lines(2).show(ui);
        }
        row().gap(14.0).margin_top(6.0).show(ui, |ui| {
            let small = |word: &'static str| slab(word).key(word).small().min_height(38.0);
            let word = if mail.email.is_some() { "Change" } else { "Add" };
            if small(word).show(ui).clicked {
                change = Some(Change::default());
            }
            if mail.email.is_some() && small("Remove").show(ui).clicked {
                change = Some(Change { remove: true, ..Change::default() });
            }
        });
    });
    change
}

impl Change {
    fn check(&self) -> Option<Says> {
        match () {
            _ if !self.remove && address::clean(&self.email).is_none() => Some(says::BAD_EMAIL),
            _ if self.password.is_empty() => Some(says::NO_PASSWORD),
            _ => None,
        }
    }

    fn send(&mut self, cx: &mut Cx) {
        if self.asked.is_some() {
            return;
        }
        self.wrong = self.check();
        if self.wrong.is_none() {
            let email = if self.remove { "" } else { self.email.trim() };
            let body = json!({ "email": email, "password": self.password });
            self.asked = Some((cx.desk.send::<Value>(Method::Post, PATH, &body), email.to_owned()));
        }
    }

    /// True once it is over.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx) -> bool {
        if let Some(said) = self.asked.as_ref().and_then(|a| cx.desk.answer::<Value>(a.0)) {
            let email = self.asked.take().map(|a| a.1).unwrap_or_default();
            match said {
                Ok(now) => {
                    if let Ok(mail) = serde_json::from_value::<Mail>((*now).clone()) {
                        cx.desk.put(PATH, mail);
                    }
                    if !self.remove {
                        cx.ask(Ask::Tell(email));
                    }
                    return true;
                }
                Err(why) => self.wrong = Some(says::email(&why)),
            }
        }
        let before = self.wrong;
        let wrong = |at: At| before.filter(|w| w.0 == at).map(|w| w.1);
        let (mut over, mut sent) = (false, false);
        let [email, password] = ["change-email", "change-password"].map(|key| entry(key, "").id());
        let closed = parts::sheet(ui, "change-email-sheet", 480.0, 26.0, |ui| {
            parts::title(ui, if self.remove { "Remove email?" } else { "Email" }, 76.0);
            col().gap(20.0).show(ui, |ui| {
                if !self.remove {
                    let one = entry("change-email", "New email").beside().height(54.0).most(254);
                    let t = one.hint("For a lost password").wrong(wrong(At::Email)).show(ui, &mut self.email);
                    if t.changed {
                        self.meant = address::meant(&self.email);
                        self.wrong = None;
                    }
                    sent |= t.sent;
                    hint(ui, &mut self.email, &mut self.meant);
                }
                let one = entry("change-password", "Password").beside().height(54.0).secret();
                let t = one.wrong(wrong(At::Password)).show(ui, &mut self.password);
                if t.changed {
                    self.wrong = None;
                }
                sent |= t.sent;
                row().gap(14.0).margin_top(6.0).show(ui, |ui| {
                    let busy = self.asked.is_some();
                    sent |= if self.remove {
                        red("remove-email", "Remove").tall().busy(busy).show(ui)
                    } else {
                        let save = slab("Save").tone(Tone::Yellow).style(LABEL_L).center().min_height(62.0);
                        save.expand(1.0).busy(busy).show(ui).clicked
                    };
                    over = slab("Cancel").center().min_height(62.0).off(busy).show(ui).clicked;
                });
            });
        });
        if sent {
            self.send(cx);
        }
        if !self.begun {
            self.begun = true;
            ui.focus(if self.remove { password } else { email });
        }
        if self.wrong != before
            && let Some((at, _)) = self.wrong
        {
            ui.focus(if at == At::Email { email } else { password });
        }
        // While it is on its way nobody knows yet which address there is.
        (over || closed) && self.asked.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_asked_without_a_password() {
        let mut change = Change { email: "nova@example".into(), ..Change::default() };
        assert_eq!(change.check(), Some(says::BAD_EMAIL));
        change.email = " nova@example.org ".into();
        assert_eq!(change.check(), Some(says::NO_PASSWORD));
        change.password = "secret".into();
        assert_eq!(change.check(), None);
        let off = Change { remove: true, password: "secret".into(), ..Change::default() };
        assert_eq!(off.check(), None);
    }
}
