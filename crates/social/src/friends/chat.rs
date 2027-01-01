//! The chat of the menu, beside everybody who is online.

use aim_ui::prelude::*;
use ig_shell::kit::{self, CONTROL, CREAM, Room, Tone, slab, symbols};
use ig_shell::{Ask, Cx, Page};
use serde_json::json;

use crate::known::{skin_color, skin_of};
use crate::line::Line;
use crate::manners::Manners;
use crate::parts::entry;

/// The server takes no more.
const MOST: usize = 240;
/// Somebody who reads what came before is left alone; whoever is this near to the end follows it.
const NEAR: f32 = 40.0;
/// The game's line keeps lines of chat for its matches, so what is said here has to be asked for:
/// this often, and this soon after we said something. In seconds.
const EVERY: f64 = 5.0;
const SOON: f64 = 0.25;

pub struct Chat {
    text: String,
    /// At the newest line, so it stays there.
    low: bool,
    max: f32,
    /// When to ask what was said.
    next: f64,
}

impl Default for Chat {
    fn default() -> Chat {
        Chat { text: String::new(), low: true, max: 0.0, next: 0.0 }
    }
}

/// A colour that can be read on the dark: with a quarter of white.
fn light(c: Color) -> Color {
    c.mix(Color::WHITE, 0.28)
}

impl Chat {
    /// `us`: our name, if we have an account.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, at: Room, line: &Line, us: Option<&str>, manners: &mut Manners) {
        if cx.online && cx.now >= self.next {
            self.next = cx.now + EVERY;
            cx.ask(Ask::Say(json!({ "type": "list" })));
        }
        ui.wake_at(ui.now() + self.next - cx.now);
        let el = col().inset(at.edge + 660.0, 112.0, at.edge, 44.0).gap(16.0).justify(Justify::End);
        el.show(ui, |ui| {
            self.lines(ui, line, us, manners);
            if us.is_some() && cx.online {
                self.write(ui, cx);
            } else if us.is_none() {
                row().show(ui, |ui| {
                    if slab("Sign in").key("chat-sign-in").sym(symbols::PERSON).show(ui).clicked {
                        cx.open(Page::Account);
                    }
                });
            }
        });
    }

    fn lines(&mut self, ui: &mut Ui, line: &Line, us: Option<&str>, manners: &mut Manners) {
        let id = Id::global("people-chat");
        let s = ui.scroll_state(id);
        if s.max.y == self.max {
            self.low = s.max.y - s.offset.y < NEAR;
        } else {
            self.max = s.max.y;
        }
        if self.low {
            ui.scroll_to(id, s.max, false);
        }
        let bold = TextStyle { weight: kit::LABEL.weight, ..CONTROL };
        let flow = TextStyle { line_height: 1.35, ..CONTROL };
        col().id(id).scroll_y().min_height(0.0).pads(0.0, 0.0, 10.0, 0.0).show(ui, |ui| {
            for said in &line.chat {
                let me = us == Some(said.name.as_str());
                let color = light(skin_color(skin_of(&said.name)));
                let key = Id::global(("said", said.id));
                let on = ui.peek(key).hovered;
                let el = row().id(key).gap(8.0).rigid().pads(0.0, 4.0, 0.0, 4.0).align(Align::Center).hoverable();
                el.show(ui, |ui| {
                    let parts = [(said.name.as_str(), bold, color), ("  ", flow, CREAM), (&said.text, flow, CREAM)];
                    spans(&parts).max_lines(8).max_width(660.0).show(ui);
                    if !me && !said.guest {
                        let flag = slab("").key("flag").sym(symbols::FLAG).small().style(kit::words(13.0)).pad(6.0);
                        let see = row().opacity(if on { 1.0 } else { 0.0 });
                        see.show(ui, |ui| {
                            if flag.min_height(22.0).margin_top(-5.0).show(ui).clicked {
                                manners.report(&said.name);
                            }
                        });
                    }
                });
            }
        });
    }

    fn write(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let ready = !self.text.trim().is_empty();
        let field = entry("chat", "").hint("Say something").height(54.0).most(MOST);
        let field = field.button("Send", None, ready, Tone::Paper);
        let typed = field.show(ui, &mut self.text);
        if (typed.sent || typed.act) && ready {
            self.low = true;
            cx.ask(Ask::Say(json!({ "type": "chat", "text": self.text.trim() })));
            self.text.clear();
            self.next = cx.now + SOON;
        }
    }
}
