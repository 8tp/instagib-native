//! "Report Kettle": four reasons, one press, thanks. `src/screens/live/Manners.tsx`.

use aim_ui::prelude::*;
use aim_ui::ui::{Level, Place};
use ig_desk::{Method, Ticket, Trouble};
use ig_shell::kit::{self, MID, Symbol, Tone, big, name_big, slab, symbols};
use ig_shell::{Ask, Cx};
use serde_json::{Value, json};

const REASONS: [[(&str, &str, Symbol); 2]; 2] = [
    [("cheating", "Cheating", symbols::TARGET), ("name", "Name", symbols::NAME)],
    [("chat", "Chat", symbols::CHAT), ("leaving", "Leaving or stalling", symbols::LEAVE)],
];
/// How long the thanks stand there, in seconds.
const THANKS: f64 = 1.0;

#[derive(Default)]
pub struct Report {
    name: Option<String>,
    reason: Option<&'static str>,
    asked: Option<Ticket>,
    thanks: Option<f64>,
}

fn why_not(why: &Trouble) -> &'static str {
    match why.error.as_str() {
        _ if why.no_line() => "No connection",
        "limit" => "Enough reports for today",
        "gone" => "They are gone",
        _ => "Not sent",
    }
}

impl Report {
    pub fn about(&mut self, name: &str) {
        *self = Report { name: Some(name.into()), ..Report::default() };
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let Some(name) = self.name.clone() else { return };
        if let Some(said) = self.asked.and_then(|t| cx.desk.answer::<Value>(t)) {
            self.asked = None;
            match said {
                Ok(_) => {
                    cx.sound("equip");
                    self.thanks = Some(cx.now + THANKS);
                }
                Err(why) => {
                    cx.sound("uiError");
                    cx.ask(Ask::Tell(why_not(&why).into()));
                    return self.close(ui);
                }
            }
        }
        if let Some(until) = self.thanks {
            if cx.now >= until {
                return self.close(ui);
            }
            ui.wake_at(ui.now() + until - cx.now);
        }
        let mut over = false;
        ui.float("career-report", Level::Dialog, Place::Window, true, |ui| {
            over = ui.shortcut(NamedKey::Escape);
            let fade = Transition::fade(120.0);
            let shade = block().cover().fill(kit::SHADE.alpha(0.95)).block_pointer().clickable_only();
            over |= shade.cursor(Cursor::Arrow).enter(fade).exit(fade).leaf(ui).clicked;
            row().cover().center().pad(44.0).show(ui, |ui| {
                // It stays where it is when the reasons go.
                let el = col().size(620.0, 370.0).gap(26.0).block_pointer();
                el.enter(Transition::slide(0.0, 14.0, 140.0)).show(ui, |ui| {
                    if self.thanks.is_some() {
                        return thank(ui);
                    }
                    over |= self.ask(ui, cx, &name);
                });
            });
        });
        if over {
            ui.cue(Cue::Back);
            self.close(ui);
        }
    }

    fn close(&mut self, ui: &mut Ui) {
        *self = Report::default();
        ui.again();
    }

    /// True: never mind.
    fn ask(&mut self, ui: &mut Ui, cx: &mut Cx, name: &str) -> bool {
        let (words, style) = name_big(&format!("Report {name}"), 52.0);
        kit::on_picture(&words, style).show(ui);
        for pair in REASONS {
            row().key(pair[0].0).gap(14.0).margin_bottom(-6.0).show(ui, |ui| {
                for (id, word, symbol) in pair {
                    let chosen = self.reason == Some(id);
                    let tone = if chosen { Tone::Yellow } else { Tone::Plum };
                    let one = slab(word).key(id).sym(symbol).tone(tone).min_height(76.0).width(303.0);
                    if one.off(self.reason.is_some() && !chosen).show(ui).clicked && self.reason.is_none() {
                        self.reason = Some(id);
                        let body = json!({ "name": name, "reason": id });
                        self.asked = Some(cx.desk.send::<Value>(Method::Post, "/report", &body));
                    }
                }
            });
        }
        let mut no = false;
        row().margin_top(6.0).show(ui, |ui| no = slab("Cancel").show(ui).clicked);
        no
    }
}

fn thank(ui: &mut Ui) {
    kit::on_picture("Thanks", big(52.0)).show(ui);
    row().gap(16.0).show(ui, |ui| {
        let way = Transition { scale: 2.2, ..Transition::fade(220.0) };
        row().enter(way).show(ui, |ui| icon(symbols::CHECK.0[0], 52.0).color(kit::YELLOW).show(ui));
        kit::on_picture("We’ll look at it.", MID).show(ui);
    });
}
